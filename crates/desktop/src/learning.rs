use crate::{
    app::{App, Page},
    theme,
};
use chrono::{Local, NaiveDate, Utc};
use eframe::egui::{self, RichText};
use flowstate_application::{Command, Form, FormKind};
use flowstate_domain::{
    Card, Deadline, local_day,
    study::{
        MoveStudyBlock, NextAction, PlanRequest, Project, Reading, StudyItem, StudyLink,
        StudyResources, StudyStep, next_action,
    },
};

#[derive(Default)]
pub struct Learning {
    pub selected: String,
    pub project: Project,
    pub reading: Reading,
    pub source_query: String,
    pub citation_lookup: crate::study_sources::CitationLookup,
    pub plan_title: String,
    pub plan_start: String,
    pub plan_end: String,
    pub plan_deadline: Option<String>,
    pub plan_minutes: i64,
    pub daily_budget: i64,
    pub note_ids: Vec<i64>,
    pub tab: usize,
    pub resources: StudyResources,
    pub recall_workspace: Option<String>,
    pub card_workspace: Option<String>,
    pub card_edit: Option<Card>,
    pub block_move: Option<MoveStudyBlock>,
    pub week: crate::study_week::WeeklyReview,
    pub availability: crate::study_availability::AvailabilityEditor,
    pub manage_cards: bool,
    resource_query: String,
    resources_open: bool,
    pub(crate) remove: Option<(StudyItem, String)>,
    pub coach: crate::coach::Coach,
}

pub fn pick_workspace(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut Option<String>,
    projects: &[Project],
    empty: &str,
) {
    let label = projects
        .iter()
        .find(|p| Some(&p.id) == value.as_ref())
        .map_or(empty, |p| p.name.as_str());
    egui::ComboBox::from_id_salt(id)
        .selected_text(label)
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, empty);
            for project in projects {
                ui.selectable_value(value, Some(project.id.clone()), &project.name);
            }
        });
}

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn linked_deadline(step: &StudyStep, deadlines: &[Deadline]) -> Option<chrono::NaiveDate> {
    let id = step.deadline_id.as_deref()?;
    deadlines.iter().find(|item| item.id == id)?.due_day()
}

fn deadline_changed(step: &StudyStep, deadlines: &[Deadline]) -> bool {
    step.deadline_id.is_some() && linked_deadline(step, deadlines) != local_day(&step.target_end)
}

fn move_request(step: &StudyStep, budget: i64) -> MoveStudyBlock {
    let today = Local::now().date_naive();
    MoveStudyBlock {
        id: step.id.clone(),
        original_date: step.date.clone(),
        date: local_day(&step.date)
            .map_or(today, |date| date.max(today))
            .to_string(),
        budget: budget.clamp(15, 480),
    }
}

impl App {
    pub fn learning_view(&mut self, ui: &mut egui::Ui) {
        let planner_on = self.plugin_enabled(flowstate_domain::FeaturePlugin::AcademicPlanner);
        let learning_on =
            self.plugin_enabled(flowstate_domain::FeaturePlugin::LearningIntelligence);
        if !planner_on && !learning_on {
            ui.heading("Study & research");
            ui.label(
                RichText::new(
                    "Both the Academic Planner and Learning Intelligence plugins are disabled for this workspace.",
                )
                .weak(),
            );
            if ui.button("Enable Academic Planner plugin").clicked() {
                self.feature_plugins
                    .set_enabled(flowstate_domain::FeaturePlugin::AcademicPlanner, true);
                self.save_feature_plugins();
            }
            return;
        }
        ui.heading("Study & research");
        ui.horizontal_wrapped(|ui| {
            for (index, name, enabled) in [
                (0, "Workspaces", planner_on),
                (1, "Study plan", planner_on),
                (2, "Reading & sources", planner_on),
                (3, "Progress", planner_on),
                (4, "Exam coach", learning_on),
                (5, "Capacity & routine", planner_on),
                (6, "Knowledge debt", planner_on),
            ] {
                if enabled {
                    ui.selectable_value(&mut self.learning.tab, index, name);
                }
            }
        });
        if !planner_on && self.learning.tab != 4 {
            self.learning.tab = 4;
        }
        // The Workspaces, Capacity & routine, and Knowledge debt views work across all workspaces.
        if matches!(self.learning.tab, 1..=4) {
            let mut project =
                (!self.learning.selected.is_empty()).then(|| self.learning.selected.clone());
            pick_workspace(
                ui,
                "study-project",
                &mut project,
                &self.workspace.projects,
                "All workspaces",
            );
            self.select_learning_workspace(project.unwrap_or_default());
        }
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| match self.learning.tab {
            0 => self.project_settings(ui),
            1 => self.study_plan(ui),
            2 => self.study_readings(ui),
            4 => self.exam_coach(ui),
            5 => self.capacity_and_routine_view(ui),
            6 => self.knowledge_debt_view(ui),
            _ => self.study_progress(ui),
        });
    }

    fn project_settings(&mut self, ui: &mut egui::Ui) {
        let wide = ui.available_width() >= 720.;
        if wide {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(260., 0.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(260.);
                        self.workspace_list(ui);
                    },
                );
                ui.add_space(16.);
                ui.vertical(|ui| self.workspace_detail(ui));
            });
        } else {
            self.workspace_list(ui);
            ui.add_space(12.);
            self.workspace_detail(ui);
        }
    }

    /// Workspace picker and the create/edit form, like the web's left column.
    fn workspace_list(&mut self, ui: &mut egui::Ui) {
        ui.label(crate::theme::display("Course & research workspaces", 19.));
        ui.add_space(6.);
        let mut choose = None;
        let mut edit = None;
        for project in &self.workspace.projects {
            let selected = project.id == self.learning.selected;
            ui.horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                let chip = crate::widgets::chip_width(ui, &project.kind, false);
                let width = ui.available_width() - chip - 40. - spacing * 2.;
                let response = crate::widgets::list_row(ui, selected, &project.name, width);
                if response.clicked() {
                    choose = Some(if selected {
                        String::new()
                    } else {
                        project.id.clone()
                    });
                }
                crate::widgets::chip(ui, &project.kind, None, false, egui::Sense::hover());
                if ui
                    .add(
                        egui::Button::new(RichText::new("Edit").small()).frame_when_inactive(false),
                    )
                    .on_hover_text(format!("Edit {}", project.name))
                    .clicked()
                {
                    edit = Some(project.clone());
                }
            });
        }
        if let Some(project) = edit {
            self.learning.project = project;
        }
        if self.workspace.projects.is_empty() {
            ui.label(RichText::new("No workspaces yet.").weak());
        }
        if let Some(id) = choose {
            self.select_learning_workspace(id);
        }
        ui.add_space(10.);
        crate::theme::card(ui, 12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let editing = !self.learning.project.id.is_empty();
            ui.label(crate::theme::display(
                if editing {
                    "Edit workspace"
                } else {
                    "New workspace"
                },
                15.,
            ));
            ui.add(
                crate::widgets::field(&mut self.learning.project.name)
                    .hint_text("Biology 101")
                    .desired_width(f32::INFINITY),
            );
            if self.learning.project.kind.is_empty() {
                self.learning.project.kind = "course".into();
            }
            egui::ComboBox::from_id_salt("project-kind")
                .width(ui.available_width())
                .selected_text(capitalize(&self.learning.project.kind))
                .show_ui(ui, |ui| {
                    for kind in ["course", "research", "engineering"] {
                        ui.selectable_value(
                            &mut self.learning.project.kind,
                            kind.into(),
                            capitalize(kind),
                        );
                    }
                });
            ui.add(
                egui::TextEdit::multiline(&mut self.learning.project.description)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("Goals, syllabus, or research question"),
            );
            let saving = self.pending_forms.contains(&FormKind::Project);
            ui.add_enabled_ui(
                !saving && !self.learning.project.name.trim().is_empty(),
                |ui| {
                    let label = if editing {
                        "Save workspace"
                    } else {
                        "Create workspace"
                    };
                    if crate::widgets::primary_button(ui, label).clicked() {
                        if self.learning.project.id.is_empty() {
                            self.learning.project.id = uuid::Uuid::new_v4().to_string();
                        }
                        self.submit_form(Form::Project(self.learning.project.clone()));
                    }
                },
            );
            if editing && ui.button("Cancel").clicked() {
                self.learning.project = Default::default();
            }
        });
    }

    fn select_learning_workspace(&mut self, id: String) {
        if id != self.learning.selected {
            self.learning.selected = id;
            self.learning.note_ids.clear();
            self.learning.resources = StudyResources::default();
            self.send(Command::ProjectNotes(self.learning.selected.clone()));
            self.send(Command::ProjectResources(self.learning.selected.clone()));
        }
    }

    fn workspace_detail(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self
            .workspace
            .projects
            .iter()
            .find(|p| p.id == self.learning.selected)
            .cloned()
        else {
            let width = ui.available_width();
            let response = egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(24, 28))
                .show(ui, |ui| {
                    ui.set_width(width - 48.);
                    ui.label(
                        RichText::new(
                            "Create or select a workspace to bring its notes, assignments, readings, and focus sessions together.",
                        )
                        .weak(),
                    );
                })
                .response;
            crate::widgets::dashed_rect(
                ui.painter(),
                response.rect,
                ui.visuals().widgets.noninteractive.bg_stroke.color,
            );
            return;
        };
        crate::theme::card(ui, 16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(crate::theme::display(&project.name, 24.));
                crate::widgets::chip(ui, &project.kind, None, false, egui::Sense::hover());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    crate::widgets::more_menu(ui, "Workspace actions", |ui| {
                        if ui.button("Edit").clicked() {
                            self.learning.project = project.clone();
                            ui.close();
                        }
                        if ui.button("Remove workspace…").clicked() {
                            self.learning.remove = Some((
                                StudyItem::Workspace(project.id.clone()),
                                project.name.clone(),
                            ));
                            ui.close();
                        }
                    });
                    if ui.button("Linked items").clicked() {
                        self.learning.resources_open = true;
                        self.send(Command::ProjectNotes(project.id.clone()));
                        self.send(Command::ProjectResources(project.id.clone()));
                    }
                });
            });
            if !project.description.trim().is_empty() {
                ui.label(RichText::new(&project.description).weak());
            }
            ui.add_space(8.);
            ui.label(RichText::new("Linked notes").small().weak());
            if self.learning.note_ids.is_empty() {
                ui.label(
                    RichText::new("No notes linked yet. Use Linked items to connect notes.").weak(),
                );
            }
            let mut open = None;
            for id in &self.learning.note_ids {
                if let Some(note) = self.workspace.notes.iter().find(|note| note.id == *id)
                    && ui.link(&note.title).clicked()
                {
                    open = Some(*id);
                }
            }
            if let Some(id) = open {
                self.open_note(id);
            }
        });
    }

    fn study_plan(&mut self, ui: &mut egui::Ui) {
        if self.learning.plan_minutes == 0 {
            self.learning.plan_minutes = 120;
            self.learning.daily_budget = 60;
        }
        self.next_study_action(ui);
        ui.heading("Plan from a deadline");
        ui.label("Unfinished blocks across workspaces count against your daily budget.");
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::widgets::field(&mut self.learning.plan_title).hint_text("Study goal"));
            ui.add(
                crate::widgets::field(&mut self.learning.plan_start)
                    .hint_text("Earliest start YYYY-MM-DD")
                    .desired_width(175.),
            );
            ui.add(
                crate::widgets::field(&mut self.learning.plan_end)
                    .hint_text("Deadline YYYY-MM-DD")
                    .desired_width(175.),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.learning.plan_minutes)
                    .range(1..=60000)
                    .suffix(" minutes total"),
            );
            if !self.workspace.study_availability.enabled {
                ui.add(
                    egui::DragValue::new(&mut self.learning.daily_budget)
                        .range(15..=480)
                        .suffix(" minutes/day"),
                );
            }
        });
        self.study_availability_controls(ui);
        egui::ComboBox::from_id_salt("study-deadline")
            .selected_text(
                self.workspace
                    .deadlines
                    .iter()
                    .find(|d| Some(&d.id) == self.learning.plan_deadline.as_ref())
                    .map_or("Choose an imported deadline", |d| d.title.as_str()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.learning.plan_deadline, None, "Use a manual date");
                for deadline in &self.workspace.deadlines {
                    if ui
                        .selectable_value(
                            &mut self.learning.plan_deadline,
                            Some(deadline.id.clone()),
                            &deadline.title,
                        )
                        .clicked()
                    {
                        self.learning.plan_title.clone_from(&deadline.title);
                        self.learning.plan_end = deadline
                            .due_day()
                            .map(|day| day.to_string())
                            .unwrap_or_default();
                    }
                }
            });
        if ui
            .add_enabled(
                !self.learning.selected.is_empty()
                    && !self.pending_forms.contains(&FormKind::StudyAvailability),
                egui::Button::new("Generate study blocks"),
            )
            .clicked()
        {
            self.send(Command::PlanStudyWindow(PlanRequest {
                workspace: self.learning.selected.clone(),
                deadline: self.learning.plan_deadline.clone(),
                title: self.learning.plan_title.clone(),
                start: (!self.learning.plan_start.trim().is_empty())
                    .then(|| self.learning.plan_start.trim().to_owned()),
                end: self.learning.plan_end.trim().to_owned(),
                minutes: self.learning.plan_minutes,
                budget: self.learning.daily_budget,
            }));
        }
        ui.separator();
        let mut focus = None;
        let can_start = self.can_start_study_focus();
        let mut overbooked = crate::study_availability::overbooked_dates(
            &self.workspace.study_steps,
            &self.workspace.study_availability,
        );
        for step in self.workspace.study_steps.iter().filter(|step| {
            self.learning.selected.is_empty() || step.workspace_id == self.learning.selected
        }) {
            ui.push_id(&step.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut done = step.completed;
                    if ui
                        .checkbox(
                            &mut done,
                            format!("{} · {} · {} min", step.date, step.title, step.minutes),
                        )
                        .changed()
                    {
                        let _ = self.worker.commands.send(Command::CompleteStep {
                            id: step.id.clone(),
                            completed: done,
                        });
                    }
                    if ui
                        .add_enabled(can_start, egui::Button::new("Focus"))
                        .clicked()
                    {
                        focus = Some(step.workspace_id.clone());
                    }
                    crate::widgets::more_menu(ui, "Block actions", |ui| {
                        if ui
                            .add_enabled(
                                !step.completed,
                                egui::Button::new("Move to another date…"),
                            )
                            .clicked()
                        {
                            self.learning.block_move =
                                Some(move_request(step, self.learning.daily_budget));
                            ui.close();
                        }
                        if ui.button("Remove…").clicked() {
                            self.learning.remove =
                                Some((StudyItem::Step(step.id.clone()), step.title.clone()));
                            ui.close();
                        }
                    });
                });
                if !step.completed && deadline_changed(step, &self.workspace.deadlines) {
                    ui.label(RichText::new("Linked deadline changed. Review this block.").weak());
                }
                if !overbooked.is_empty()
                    && !step.completed
                    && let Some(day) = local_day(&step.date)
                    && let Some((booked, limit)) = overbooked.remove(&day)
                {
                    ui.label(
                        RichText::new(format!("Over capacity · {booked} of {limit} min booked"))
                            .color(ui.visuals().warn_fg_color),
                    );
                }
            });
        }
        if let Some(id) = focus {
            self.start_study_focus(id);
        }
    }

    fn next_study_action(&mut self, ui: &mut egui::Ui) {
        let today = Local::now().date_naive();
        let selected =
            (!self.learning.selected.is_empty()).then_some(self.learning.selected.as_str());
        let Some(action) = next_action(
            &self.workspace.study_steps,
            &self.workspace.cards,
            selected,
            today,
            Utc::now(),
        ) else {
            return;
        };
        let mut start = None;
        let mut recall = false;
        let can_start = self.can_start_study_focus();
        theme::card(ui, 12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong("Next study action");
            match action {
                NextAction::Block(step, date) => {
                    let when = if date < today {
                        "Overdue"
                    } else if date == today {
                        "Today"
                    } else {
                        "Upcoming"
                    };
                    ui.label(format!("{} · {} min", step.title, step.minutes));
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{when} · {}", date.format("%a, %b %-d"))).weak(),
                        );
                        if deadline_changed(step, &self.workspace.deadlines) {
                            if ui.button("Review changed deadline").clicked() {
                                self.learning.block_move =
                                    Some(move_request(step, self.learning.daily_budget));
                            }
                        } else if ui
                            .add_enabled(can_start, egui::Button::new("Start focus"))
                            .clicked()
                        {
                            start = Some(step.workspace_id.clone());
                        }
                    });
                }
                NextAction::Recall(count) => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(if count == 1 {
                            "1 recall card due".into()
                        } else {
                            format!("{count} recall cards due")
                        });
                        recall = ui.button("Review cards").clicked();
                    });
                }
            }
        });
        if let Some(workspace) = start {
            self.start_study_focus(workspace);
        }
        if recall {
            self.open_scoped_recall();
        }
        ui.add_space(12.);
    }

    fn can_start_study_focus(&self) -> bool {
        !self.session_saving && self.timer_started.is_none() && self.timer_elapsed.is_zero()
    }

    fn start_study_focus(&mut self, workspace: String) {
        if self.can_start_study_focus() {
            self.timer_note = None;
            self.timer_workspace = Some(workspace);
            self.page = Page::Home;
            self.toggle_timer();
        }
    }

    fn open_scoped_recall(&mut self) {
        self.learning.recall_workspace =
            (!self.learning.selected.is_empty()).then(|| self.learning.selected.clone());
        self.reveal_card = false;
        self.page = Page::Study;
    }

    fn study_progress(&mut self, ui: &mut egui::Ui) {
        self.study_week_view(ui);
        if ui.button("Review recall cards").clicked() {
            self.open_scoped_recall();
        }
        ui.collapsing("All-time totals", |ui| self.study_totals(ui));
    }

    fn study_totals(&self, ui: &mut egui::Ui) {
        let (planned, completed) = self
            .workspace
            .study_steps
            .iter()
            .filter(|step| {
                self.learning.selected.is_empty() || step.workspace_id == self.learning.selected
            })
            .fold((0, 0), |(planned, completed), step| {
                (
                    planned + step.minutes,
                    completed + if step.completed { step.minutes } else { 0 },
                )
            });
        let focused = if self.learning.selected.is_empty() {
            self.workspace.focus_minutes
        } else {
            self.workspace
                .project_minutes
                .get(&self.learning.selected)
                .copied()
                .unwrap_or(0)
        };
        ui.label(format!("{focused} minutes of recorded focus"));
        ui.label(theme::display(
            format!("{completed} / {planned} planned minutes complete"),
            28.,
        ));
        ui.add(egui::ProgressBar::new(if planned > 0 {
            completed as f32 / planned as f32
        } else {
            0.
        }));
    }

    pub fn study_dialogs(&mut self, ctx: &egui::Context) {
        self.citation_lookup_window(ctx);
        self.move_study_dialog(ctx);
        if self.learning.resources_open && !self.learning.selected.is_empty() {
            self.study_resources_window(ctx);
        }
        if self.learning.manage_cards {
            self.card_library(ctx);
        }
        if let Some((item, name)) = self.learning.remove.clone() {
            egui::Window::new("Remove study item?").collapsible(false).resizable(false).show(ctx, |ui| {
                ui.label(name);
                if matches!(&item, StudyItem::Workspace(_)) {
                    ui.label("Readings and planned blocks in this workspace will be removed. Source notes and recorded focus sessions stay available.");
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.learning.remove = None;
                    }
                    if ui.button("Remove").clicked() {
                        if let StudyItem::Workspace(id) = &item && *id == self.learning.selected {
                            self.learning.selected.clear();
                            self.learning.resources_open = false;
                            self.learning.note_ids.clear();
                        }
                        self.send(Command::RemoveStudyItem(item));
                        self.learning.remove = None;
                    }
                });
            });
        }
    }

    fn move_study_dialog(&mut self, ctx: &egui::Context) {
        let Some(request) = self.learning.block_move.as_mut() else {
            return;
        };
        let mut open = true;
        let mut submitted = None;
        let pending = self.pending_forms.contains(&FormKind::MoveStudyBlock)
            || self.pending_forms.contains(&FormKind::StudyAvailability);
        let availability = &self.workspace.study_availability;
        egui::Window::new("Move study block")
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                if let Some(step) = self
                    .workspace
                    .study_steps
                    .iter()
                    .find(|step| step.id == request.id)
                {
                    ui.strong(&step.title);
                    ui.label(format!(
                        "{} minutes · Planned for {}",
                        step.minutes, step.date
                    ));
                    let deadline = linked_deadline(step, &self.workspace.deadlines)
                        .or_else(|| local_day(&step.target_end));
                    if let Some(deadline) = deadline {
                        ui.label(format!("Schedule before {}", deadline.format("%b %-d, %Y")));
                    }
                }
                ui.add_enabled_ui(!pending, |ui| {
                    ui.label("New study date");
                    ui.add(crate::widgets::field(&mut request.date).hint_text("YYYY-MM-DD"));
                    if availability.enabled {
                        if let Ok(day) = NaiveDate::parse_from_str(request.date.trim(), "%Y-%m-%d")
                        {
                            let key = day.to_string();
                            let used = self
                                .workspace
                                .study_steps
                                .iter()
                                .filter(|step| {
                                    !step.completed && step.id != request.id && step.date == key
                                })
                                .map(|step| step.minutes.max(0))
                                .fold(0_i64, i64::saturating_add);
                            let free = (availability.budget_on(day, request.budget) - used).max(0);
                            ui.label(format!("{free} minutes available on this date"));
                        }
                    } else {
                        ui.add(
                            egui::DragValue::new(&mut request.budget)
                                .range(15..=480)
                                .suffix(" min/day"),
                        );
                    }
                    if ui.button("Save date").clicked() {
                        submitted = Some(request.clone());
                    }
                });
            });
        if let Some(request) = submitted {
            self.submit_form(Form::MoveStudyBlock(request));
        } else if !open {
            self.learning.block_move = None;
        }
    }

    fn study_resources_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut change = None;
        egui::Window::new("Linked study items")
            .open(&mut open)
            .default_width(500.)
            .show(ctx, |ui| {
                ui.add(
                    crate::widgets::field(&mut self.learning.resource_query)
                        .hint_text("Filter linked items"),
                );
                let query = self.learning.resource_query.to_lowercase();
                let matches = |text: &str| text.to_lowercase().contains(&query);
                egui::ScrollArea::vertical()
                    .max_height(420.)
                    .show(ui, |ui| {
                        ui.collapsing("Notes", |ui| {
                            for note in self
                                .workspace
                                .notes
                                .iter()
                                .filter(|note| matches(&note.title))
                            {
                                let mut linked = self.learning.note_ids.contains(&note.id);
                                if ui.checkbox(&mut linked, &note.title).changed() {
                                    change = Some((StudyLink::Note(note.id), linked));
                                }
                            }
                        });
                        ui.collapsing("Deadlines", |ui| {
                            for deadline in self
                                .workspace
                                .deadlines
                                .iter()
                                .filter(|deadline| matches(&deadline.title))
                            {
                                let mut linked =
                                    self.learning.resources.deadlines.contains(&deadline.id);
                                if ui.checkbox(&mut linked, &deadline.title).changed() {
                                    change =
                                        Some((StudyLink::Deadline(deadline.id.clone()), linked));
                                }
                            }
                        });
                        ui.collapsing("Recent focus sessions", |ui| {
                            for session in self
                                .learning
                                .resources
                                .recent_sessions
                                .iter()
                                .filter(|session| matches(&session.title) || matches(&session.date))
                            {
                                let mut linked =
                                    self.learning.resources.sessions.contains(&session.id);
                                if ui
                                    .checkbox(
                                        &mut linked,
                                        format!(
                                            "{} · {} · {} min",
                                            session.date, session.title, session.minutes
                                        ),
                                    )
                                    .changed()
                                {
                                    change = Some((StudyLink::Session(session.id), linked));
                                }
                            }
                        });
                    });
            });
        self.learning.resources_open = open;
        if let Some((target, linked)) = change {
            self.send(Command::LinkStudyItem {
                workspace: self.learning.selected.clone(),
                target,
                linked,
            });
        }
    }

    fn card_library(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut edit = None;
        egui::Window::new("Manage recall cards")
            .open(&mut open)
            .default_width(490.)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(190.)
                    .show(ui, |ui| {
                        for card in self.workspace.cards.iter().filter(|card| {
                            self.learning
                                .recall_workspace
                                .as_ref()
                                .is_none_or(|project| card.workspace_id.as_ref() == Some(project))
                        }) {
                            if ui.link(&card.question).clicked() {
                                edit = Some(card.clone());
                            }
                        }
                    });
                if let Some(card) = edit.take() {
                    self.learning.card_edit = Some(card);
                }
                if let Some(card) = &mut self.learning.card_edit {
                    ui.separator();
                    ui.add(
                        egui::TextEdit::multiline(&mut card.question)
                            .hint_text("Question")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut card.answer)
                            .hint_text("Answer")
                            .desired_width(f32::INFINITY),
                    );
                    pick_workspace(
                        ui,
                        "edit-card-workspace",
                        &mut card.workspace_id,
                        &self.workspace.projects,
                        "No workspace",
                    );
                    let id = card.id.clone();
                    let revision = card.revision;
                    let title = card.question.clone();
                    let button = ui.add_enabled(
                        !self.pending_forms.contains(&FormKind::Card),
                        egui::Button::new("Save card"),
                    );
                    if button.clicked() {
                        let card = card.clone();
                        self.submit_form(Form::RecallCard(card));
                    }
                    if ui.button("Delete card…").clicked() {
                        self.learning.remove = Some((StudyItem::Card { id, revision }, title));
                    }
                }
            });
        self.learning.manage_cards = open;
    }
}
