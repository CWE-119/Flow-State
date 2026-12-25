use crate::{
    app::{App, Page},
    shortcuts::{self, Action},
    theme,
    widgets::{Icon, icon_button},
};
use chrono::{Datelike, Duration as Days, Local, NaiveDate, Utc};
use eframe::egui::{self, Color32, RichText};
use flowstate_application::{Command, Form, FormKind};
use flowstate_domain::{FeaturePlugin, Reminder};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlanningCard {
    Tasks,
    Reminders,
}

#[derive(Default)]
pub struct Dashboard {
    pub expanded: Option<PlanningCard>,
    pub quick_task: String,
    focus_task: bool,
    focus_reminder: bool,
    scroll_to_card: bool,
    pub(crate) delete_reminder: Option<i64>,
    reminders_all: bool,
    /// Bring the chosen day's details into view once.
    scroll_to_day: bool,
}

enum ReminderAction {
    Edit(Reminder),
    Delete(i64),
}

/// The name of a page that has no tab of its own in the header.
fn secondary_title(page: Page) -> Option<&'static str> {
    match page {
        Page::Features => Some("Features"),
        Page::Tour => Some("Editor tour"),
        Page::Diagrams => Some("ASCII diagrams"),
        Page::Tasks => Some("Tasks"),
        Page::Sharing => Some("Share & backups"),
        Page::Plugins => Some("Plugins"),
        Page::Settings => Some("Settings"),
        Page::Help => Some("Help"),
        Page::Glossary => Some("Glossary"),
        Page::Templates => Some("Templates"),
        Page::Handwriting => Some("Handwriting"),
        Page::Trash => Some("Trash"),
        Page::Home | Page::Notes | Page::Graph | Page::Study | Page::Canvas | Page::Learning => {
            None
        }
    }
}

impl App {
    pub fn workspace_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("workspace_header")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(14, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let notes = matches!(self.page, Page::Notes | Page::Graph);
                    let back = format!("Back ({})", shortcuts::hint(ctx, Action::Back));
                    if ui
                        .add_enabled_ui(!self.history.is_empty(), |ui| {
                            icon_button(ui, Icon::Back, &back)
                        })
                        .inner
                        .clicked()
                    {
                        self.go_back();
                    }
                    if !self.future.is_empty() {
                        let forward =
                            format!("Forward ({})", shortcuts::hint(ctx, Action::Forward));
                        if icon_button(ui, Icon::Forward, &forward).clicked() {
                            self.go_forward();
                        }
                    }
                    let show_study = self.plugin_enabled(FeaturePlugin::LearningIntelligence)
                        || self.plugin_enabled(FeaturePlugin::AcademicPlanner);
                    let show_canvas = self.plugin_enabled(FeaturePlugin::DrawingCanvas);
                    for (page, label, selected, visible) in [
                        (Page::Home, "Focus", self.page == Page::Home, true),
                        (Page::Notes, "Notes", notes, true),
                        (
                            Page::Learning,
                            "Study",
                            matches!(self.page, Page::Learning | Page::Study),
                            show_study,
                        ),
                        (
                            Page::Canvas,
                            "Canvas",
                            self.page == Page::Canvas,
                            show_canvas,
                        ),
                    ] {
                        if !visible {
                            continue;
                        }
                        if ui
                            .add(egui::Button::new(label).selected(selected).frame(selected))
                            .clicked()
                        {
                            self.page = page;
                        }
                        if notes && page == Page::Notes {
                            self.compact_explorer_button(ui);
                        }
                    }
                    // Pages outside the main tabs show where you are, with a way back.
                    if let Some(title) = secondary_title(self.page)
                        && ctx.content_rect().width() >= 700.
                    {
                        ui.separator();
                        ui.add(egui::Button::new(title).selected(true));
                        if icon_button(ui, Icon::Close, &format!("Close {title}")).clicked() {
                            if self.history.is_empty() {
                                self.page = Page::Home;
                            } else {
                                self.go_back();
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let compact = ctx.content_rect().width() < 580.;
                        let quit =
                            format!("Quit Flow State ({})", shortcuts::hint(ctx, Action::Quit));
                        if icon_button(ui, Icon::Power, &quit).clicked() {
                            self.quit(ctx);
                        }
                        ui.menu_button("More", |ui| {
                            self.tools_menu(ui);
                            self.theme_menu(ui);
                            if compact {
                                ui.separator();
                                if self.plugin_enabled(FeaturePlugin::AiAssistant)
                                    && ui.button("Assistant").clicked()
                                {
                                    self.assistant.open = !self.assistant.open;
                                    ui.close();
                                }
                                if notes && ui.button("Note graph").clicked() {
                                    self.page = Page::Graph;
                                    ui.close();
                                }
                            }
                        });
                        if compact {
                            return;
                        }
                        self.update_badge(ui);
                        let settings =
                            format!("Settings ({})", shortcuts::hint(ctx, Action::Settings));
                        if icon_button(ui, Icon::Settings, &settings).clicked() {
                            if self.page == Page::Settings {
                                self.go_back();
                            } else {
                                self.page = Page::Settings;
                            }
                        }
                        if self.plugin_enabled(FeaturePlugin::AiAssistant)
                            && ui
                                .add(
                                    egui::Button::new("AI")
                                        .selected(self.assistant.open)
                                        .frame(self.assistant.open),
                                )
                                .clicked()
                        {
                            self.assistant.open = !self.assistant.open;
                        }
                        if notes && icon_button(ui, Icon::Graph, "Note graph").clicked() {
                            self.page = if self.page == Page::Graph {
                                Page::Notes
                            } else {
                                Page::Graph
                            };
                        }
                        let search = search_box(ui, &shortcuts::hint(ctx, Action::Commands));
                        self.command_palette.anchor = Some(search.rect);
                        if search.clicked() {
                            self.open_palette(false);
                        }
                    });
                });
                let border = ui.visuals().widgets.noninteractive.bg_stroke;
                ui.painter()
                    .hline(ui.max_rect().x_range(), ui.min_rect().bottom() + 7., border);
            });
    }
    fn tools_menu(&mut self, ui: &mut egui::Ui) {
        let show_study = self.plugin_enabled(FeaturePlugin::AcademicPlanner);
        let show_recall = self.plugin_enabled(FeaturePlugin::LearningIntelligence);
        let show_canvas = self.plugin_enabled(FeaturePlugin::DrawingCanvas);
        let show_diagrams = self.plugin_enabled(FeaturePlugin::TechnicalDiagrams);
        for (label, page, visible) in [
            ("Features", Page::Features, true),
            ("Study & research", Page::Learning, show_study),
            ("Active recall", Page::Study, show_recall),
            ("Canvas", Page::Canvas, show_canvas),
            ("ASCII diagrams", Page::Diagrams, show_diagrams),
            ("Tasks", Page::Tasks, true),
            ("Glossary", Page::Glossary, true),
            ("Share & backups", Page::Sharing, true),
            ("Plugins", Page::Plugins, true),
        ] {
            if !visible {
                continue;
            }
            if ui.button(label).clicked() {
                self.page = page;
                ui.close();
            }
        }
        if ui
            .add(
                egui::Button::new("Commands & shortcuts")
                    .shortcut_text(shortcuts::hint(ui.ctx(), Action::Commands)),
            )
            .clicked()
        {
            self.open_palette(false);
            ui.close();
        }
        if ui
            .add(egui::Button::new("Help").shortcut_text(shortcuts::hint(ui.ctx(), Action::Help)))
            .clicked()
        {
            self.page = Page::Help;
            ui.close();
        }
        if ui.button("Daily note").clicked() {
            let title = format!("Daily {}", Local::now().format("%Y-%m-%d"));
            if let Some(n) = self.workspace.notes.iter().find(|n| n.title == title) {
                self.open_note(n.id);
            } else if self.can_replace_editor() {
                self.open_note(0);
                self.editor.title = title;
                self.editor.content = "## Focus\n- \n\n## Notes\n\n## Tasks\n- [ ] ".into();
            }
            ui.close();
        }
        ui.separator();
        if ui
            .add(
                egui::Button::new("Settings")
                    .shortcut_text(shortcuts::hint(ui.ctx(), Action::Settings)),
            )
            .clicked()
        {
            self.page = Page::Settings;
            ui.close();
        }
        if ui.button("Check for updates").clicked() {
            self.check_for_updates(ui.ctx());
            ui.close();
        }
        if ui
            .add(
                egui::Button::new("Quit Flow State")
                    .shortcut_text(shortcuts::hint(ui.ctx(), Action::Quit)),
            )
            .clicked()
        {
            self.quit(ui.ctx());
            ui.close();
        }
    }
    pub fn quick_add_task(&mut self) {
        self.page = Page::Home;
        if self.dashboard.expanded == Some(PlanningCard::Reminders) {
            self.dashboard.expanded = Some(PlanningCard::Tasks);
        }
        self.dashboard.focus_task = true;
    }

    pub fn submit_quick_task(&mut self) {
        self.submit_form(flowstate_application::Form::QuickTask {
            title: self.dashboard.quick_task.clone(),
            category_id: self.task_ui.filter.clone(),
        });
    }

    fn expand_planning_card(&mut self, card: PlanningCard) {
        self.dashboard.expanded = if self.dashboard.expanded == Some(card) {
            None
        } else {
            Some(card)
        };
        self.dashboard.scroll_to_card = true;
    }

    pub fn home(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let compact = ui.clip_rect().height() < 700.;
        let padding = if width >= 1350. {
            56
        } else if width >= 1050. {
            36
        } else {
            24
        };
        egui::ScrollArea::vertical()
            .id_salt("dashboard")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(
                        padding,
                        if compact { 16 } else { 28 },
                    ))
                    .show(ui, |ui| {
                        ui.label(theme::display(
                            "FOCUS",
                            if compact {
                                58.
                            } else if width >= 1200. {
                                106.
                            } else {
                                80.
                            },
                        ));
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                theme::accent("Track your productivity", 21.)
                                    .color(ui.visuals().weak_text_color()),
                            );
                            if ui
                                .add(egui::Button::new("Open notes →").frame(false))
                                .clicked()
                            {
                                self.page = Page::Notes;
                            }
                        });
                        ui.add_space(if compact { 12. } else { 24. });
                        let available = ui.available_width();
                        if available >= 845. {
                            // Size each column from the visible viewport, even inside the vertical scroll area.
                            let top = ui.cursor().min;
                            let gap = 20.;
                            let left = (available - gap) * 5. / 12.;
                            let mut left_ui = dashboard_column(ui, "focus-column", top, left);
                            self.timer_card(&mut left_ui);
                            left_ui.add_space(12.);
                            self.clock_card(&mut left_ui);
                            left_ui.add_space(12.);
                            self.audio_card(&mut left_ui);
                            let mut right_ui = dashboard_column(
                                ui,
                                "planning-column",
                                top + egui::vec2(left + gap, 0.),
                                available - left - gap,
                            );
                            self.planning_cards(&mut right_ui, false);
                            ui.advance_cursor_after_rect(
                                left_ui.min_rect().union(right_ui.min_rect()),
                            );
                        } else {
                            self.timer_card(ui);
                            ui.add_space(12.);
                            self.clock_card(ui);
                            ui.add_space(12.);
                            self.planning_cards(ui, true);
                            ui.add_space(12.);
                            self.audio_card(ui);
                        }
                        ui.add_space(20.);
                        self.activity_grid(ui);
                        ui.add_space(12.);
                        self.study_schedule(ui);
                    });
            });
    }
    fn planning_cards(&mut self, ui: &mut egui::Ui, compact: bool) {
        let height = (ui.clip_rect().height() - 110.).clamp(360., 780.);
        match self.dashboard.expanded {
            Some(PlanningCard::Tasks) => self.task_card(ui, height),
            Some(PlanningCard::Reminders) => self.reminder_card(ui, height),
            None => {
                self.task_card(ui, if compact { 280. } else { 350. });
                ui.add_space(12.);
                self.reminder_card(ui, if compact { 246. } else { 340. });
                ui.add_space(12.);
                self.stats_cards(ui);
            }
        }
    }
    fn study_schedule(&mut self, ui: &mut egui::Ui) {
        let now = Utc::now();
        let today = Local::now().format("%Y-%m-%d").to_string();
        let due_cards = self
            .workspace
            .cards
            .iter()
            .filter(|card| card.is_due(now))
            .count();
        let mut blocks = self
            .workspace
            .study_steps
            .iter()
            .filter(|step| !step.completed && step.date <= today)
            .peekable();
        let next = blocks.peek().map(|step| step.workspace_id.clone());
        let (count, minutes) = blocks.fold((0, 0), |(count, minutes), step| {
            (count + 1, minutes + step.minutes)
        });
        theme::card(ui, 18).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.strong("Study schedule");
                ui.label(
                    RichText::new(format!(
                        "{count} blocks · {minutes} min · {due_cards} cards due"
                    ))
                    .weak(),
                );
                if ui.button("Study next").clicked() {
                    if let Some(id) = next {
                        self.learning.selected = id.clone();
                        self.learning.tab = 1;
                        self.page = Page::Learning;
                        self.send(Command::ProjectNotes(id));
                    } else if due_cards > 0 {
                        self.page = Page::Study;
                    } else {
                        self.learning.tab = 1;
                        self.page = Page::Learning;
                    }
                }
                if ui.link("Review cards").clicked() {
                    self.page = Page::Study;
                }
            });
        });
    }
    pub fn timer_seconds(&self) -> u64 {
        (self.timer_elapsed + self.timer_started.map(|t| t.elapsed()).unwrap_or_default()).as_secs()
    }

    pub fn toggle_timer(&mut self) {
        if self.session_saving || !self.ready {
            return;
        }
        if let Some(start) = self.timer_started.take() {
            self.timer_elapsed += start.elapsed();
        } else {
            if self.timer_elapsed.is_zero()
                && self.page == Page::Notes
                && self.has_editor
                && self.editor.id > 0
            {
                self.timer_note = Some((self.editor.id, self.editor.title.clone()));
            }
            self.timer_started = Some(Instant::now());
        }
    }

    pub fn save_timer(&mut self) {
        let seconds = self.timer_seconds();
        if seconds == 0 || self.session_saving || !self.ready {
            return;
        }
        if let Some(start) = self.timer_started.take() {
            self.timer_elapsed += start.elapsed();
        }
        self.session_saving = true;
        let seconds = seconds.min(86400) as i64;
        let workspace = self.timer_workspace.clone();
        self.send(if let Some(note) = self.timer_note.clone() {
            Command::SaveNoteSession {
                seconds,
                workspace,
                note,
            }
        } else {
            Command::SaveSession { seconds, workspace }
        });
    }

    pub fn timer_indicator(&mut self, ui: &mut egui::Ui) {
        let seconds = self.timer_seconds();
        if self.timer_started.is_some() || !self.timer_elapsed.is_zero() {
            let state = if self.timer_started.is_some() {
                "Running"
            } else {
                "Paused"
            };
            let time = if seconds >= 3600 {
                format!(
                    "{}:{:02}:{:02}",
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60
                )
            } else {
                format!("{:02}:{:02}", seconds / 60, seconds % 60)
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(format!("{state}  {time}")).small())
                        .frame(false),
                )
                .on_hover_text("Open focus timer")
                .clicked()
            {
                self.page = Page::Home;
            }
        }
    }

    fn timer_card(&mut self, ui: &mut egui::Ui) {
        let compact = ui.clip_rect().height() < 700.;
        theme::card(ui, if compact { 24 } else { 32 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(if compact { 170. } else { 228. });
            ui.horizontal(|ui| {
                theme::tracking(ui, "SESSION TIMER", 12., 1.2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8., 8.), egui::Sense::hover());
                    ui.painter().circle_filled(
                        r.center(),
                        4.,
                        if self.timer_started.is_some() {
                            Color32::from_rgb(34, 197, 94)
                        } else {
                            ui.visuals().weak_text_color()
                        },
                    );
                });
            });
            let seconds = self.timer_seconds();
            if let Some(project) = self
                .workspace
                .projects
                .iter()
                .find(|p| Some(&p.id) == self.timer_workspace.as_ref())
            {
                ui.label(RichText::new(&project.name).small());
            }
            ui.add_space(if compact { 6. } else { 18. });
            let clock_size = (ui.available_width() / 5.1).clamp(32., 72.);
            ui.label(theme::display(
                format!(
                    "{:02}:{:02}:{:02}",
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60
                ),
                clock_size,
            ));
            ui.add_space(if compact { 12. } else { 30. });
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 120.).max(100.);
                let label = if self.timer_started.is_some() {
                    "Ⅱ   PAUSE"
                } else {
                    "▷   START"
                };
                if ui
                    .add_enabled(
                        !self.session_saving,
                        egui::Button::new(RichText::new(label).size(14.))
                            .min_size(egui::vec2(w, 48.)),
                    )
                    .on_hover_text(shortcuts::hint(ui.ctx(), Action::Timer))
                    .clicked()
                {
                    self.toggle_timer();
                }
                if ui
                    .add_enabled_ui(seconds > 0 && !self.session_saving, |ui| {
                        let r = icon_button(
                            ui,
                            Icon::Save,
                            &format!(
                                "Save focus session · {}",
                                shortcuts::hint(ui.ctx(), Action::SaveTimer)
                            ),
                        );
                        r.clicked()
                    })
                    .inner
                {
                    self.save_timer();
                }
                if !self.session_saving && icon_button(ui, Icon::Reset, "Reset timer").clicked() {
                    self.timer_workspace = None;
                    self.timer_note = None;
                    self.timer_started = None;
                    self.timer_elapsed = Duration::ZERO;
                }
            });
        });
    }
    fn clock_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui,24).show(ui,|ui|{
            ui.set_width(ui.available_width());ui.set_min_height(310.);
            ui.horizontal(|ui|{theme::tracking(ui,"CURRENT TIME",12.,1.2);ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{theme::tracking(ui,&format!("{} UPCOMING",self.workspace.deadlines.len()),10.,1.);});});
            ui.add_space(10.);ui.label(theme::display(Local::now().format("%H:%M").to_string(),48.));ui.label(theme::accent(Local::now().format("%A, %B %-d").to_string(),18.).color(ui.visuals().weak_text_color()));
            ui.add_space(12.);ui.separator();ui.horizontal(|ui|{theme::tracking(ui,"END DATES",10.,1.);ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.add(egui::Button::new("Connections").frame(false)).clicked(){self.open_calendar_settings();}});});
            egui::ScrollArea::vertical().id_salt("end_dates").max_height(132.).show(ui,|ui|{
                if self.workspace.deadlines.is_empty(){ui.add_space(26.);ui.label(RichText::new("No upcoming dates. Add a connection to import your calendar and assignments.").size(12.).color(ui.visuals().weak_text_color()));}
                for deadline in self.workspace.deadlines.clone().into_iter().filter(|d|d.due_at().is_some_and(|at|at>Utc::now()-Days::days(7))).take(50){
                    let delta=deadline.due_at().map(|at|at-Utc::now()).unwrap_or_default();let when=if delta.num_seconds()<0{"Overdue".into()}else if delta.num_hours()<24{format!("Due in {}h",delta.num_hours().max(1))}else{format!("Due in {}d",delta.num_days())};
                    let color=if delta.num_hours()<24{Color32::from_rgb(180,65,45)}else{ui.visuals().text_color()};
                    if ui.add(egui::Button::new(RichText::new(format!("{}  ·  {}",deadline.title,when)).size(12.).color(color)).frame(false)).clicked() && let Some(day) = deadline.due_day() {self.open_activity_day(day.to_string());}
                    ui.label(RichText::new(&deadline.context).size(10.).color(ui.visuals().weak_text_color()));
                }
            });
        });
    }
    fn audio_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, 16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(186.);
            ui.horizontal(|ui| {
                theme::tracking(ui, "AUDIO VISUALIZER", 12., 1.2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        if self.audio.running() {
                            Icon::Pause
                        } else {
                            Icon::Play
                        },
                        "Start / stop audio input",
                    )
                    .clicked()
                    {
                        if self.audio.running() {
                            self.audio.stop();
                        } else if let Err(e) = self.audio.start() {
                            self.audio.error = e.to_string();
                        }
                    }
                    if crate::widgets::small_button(
                        ui,
                        if self.audio.fire { "Bars" } else { "ASCII" },
                    )
                    .clicked()
                    {
                        self.audio.fire = !self.audio.fire;
                    }
                    if icon_button(ui, Icon::Settings, "Audio input settings").clicked() {
                        self.page = Page::Settings;
                    }
                });
            });
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 135.), egui::Sense::hover());
            if self.audio.running() {
                let values = self.audio.spectrum();
                let width = rect.width() / 32.;
                for (i, v) in values.iter().enumerate() {
                    if self.audio.fire {
                        for y in 0..(*v * 10.) as usize {
                            ui.painter().text(
                                egui::pos2(
                                    rect.left() + i as f32 * width,
                                    rect.bottom() - y as f32 * 12.,
                                ),
                                egui::Align2::CENTER_BOTTOM,
                                if y % 2 == 0 { "*" } else { "#" },
                                egui::FontId::monospace(12.),
                                ui.visuals().hyperlink_color,
                            );
                        }
                    } else {
                        let bar = egui::Rect::from_min_max(
                            egui::pos2(
                                rect.left() + i as f32 * width,
                                rect.bottom() - v * rect.height(),
                            ),
                            egui::pos2(rect.left() + (i + 1) as f32 * width - 3., rect.bottom()),
                        );
                        ui.painter()
                            .rect_filled(bar, 0., ui.visuals().hyperlink_color);
                    }
                }
                ui.ctx().request_repaint_after(Duration::from_millis(40));
            } else {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Click play to visualize your selected audio input",
                    egui::FontId::proportional(12.),
                    ui.visuals().weak_text_color(),
                );
            }
            if !self.audio.error.is_empty() {
                ui.colored_label(Color32::from_rgb(180, 65, 45), &self.audio.error);
            }
        });
    }
    fn task_card(&mut self, ui: &mut egui::Ui, height: f32) {
        theme::card(ui, 24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(height - 50.);
            let (done, total) = self.visible_tasks().fold((0, 0), |(done, total), task| {
                (done + usize::from(task.completed), total + 1)
            });
            ui.horizontal(|ui| {
                theme::tracking(ui, "TODAY'S TASKS", 12., 1.2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.planning_toggle(ui, PlanningCard::Tasks);
                    ui.label(
                        RichText::new(format!("{done}/{total}"))
                            .size(12.)
                            .color(ui.visuals().weak_text_color()),
                    );
                });
            });
            self.task_category_filter(ui);
            egui::ScrollArea::vertical()
                .id_salt("dashboard_tasks")
                .max_height(height - 168.)
                .show(ui, |ui| {
                    ui.set_min_height(height - 168.);
                    if total == 0 {
                        ui.add_space(28.);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(if self.task_ui.filter.is_some() {
                                    "No tasks in this category"
                                } else {
                                    "No tasks yet"
                                })
                                .color(ui.visuals().weak_text_color()),
                            );
                        });
                    }
                    for task in self.visible_tasks() {
                        self.task_row(ui, task, None);
                    }
                });
            ui.add_space(8.);
            ui.horizontal(|ui| {
                let response = ui.add_sized(
                    [ui.available_width() - 80., 38.],
                    crate::widgets::field(&mut self.dashboard.quick_task)
                        .hint_text("Quick add task…")
                        .vertical_align(egui::Align::Center)
                        .margin(egui::Margin::symmetric(12, 4)),
                );
                if std::mem::take(&mut self.dashboard.focus_task) {
                    response.request_focus();
                    response.scroll_to_me(Some(egui::Align::Center));
                }
                if icon_button(ui, Icon::Plus, "Add task").clicked()
                    || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.submit_quick_task();
                }
                if icon_button(ui, Icon::Settings, "Task options").clicked() {
                    self.page = Page::Tasks;
                }
            });
        });
    }
    fn reminder_card(&mut self, ui: &mut egui::Ui, height: f32) {
        let mut action = None;
        theme::card(ui, 24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(height - 50.);
            ui.horizontal(|ui| {
                theme::tracking(ui, "REMINDERS", 12., 1.2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.planning_toggle(ui, PlanningCard::Reminders);
                    let filter = if self.dashboard.reminders_all {
                        "All dates"
                    } else {
                        "Next 7 days"
                    };
                    if crate::widgets::small_button(ui, filter)
                        .on_hover_text("Switch reminder date filter")
                        .clicked()
                    {
                        self.dashboard.reminders_all = !self.dashboard.reminders_all;
                    }
                });
            });
            let today = Local::now().date_naive();
            let through = today + Days::days(6);
            let reminders: Vec<_> = self
                .workspace
                .reminders
                .iter()
                .filter(|reminder| {
                    self.dashboard.reminders_all
                        || reminder.due_day().is_some_and(|day| {
                            day <= through && (!reminder.completed || day >= today)
                        })
                })
                .collect();
            // The form takes its room from the list, so the card keeps its size.
            let form = if self.reminder_open { 148. } else { 0. };
            let list = (height - 126. - form).max(40.);
            egui::ScrollArea::vertical()
                .id_salt("dashboard_reminders")
                .max_height(list)
                .show(ui, |ui| {
                    ui.set_min_height(list);
                    if reminders.is_empty() {
                        ui.add_space(32.);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("No upcoming reminders")
                                    .color(ui.visuals().weak_text_color()),
                            );
                        });
                    }
                    for reminder in reminders {
                        self.reminder_row(ui, reminder, &mut action);
                    }
                });
            if self.reminder_open {
                self.reminder_form(ui);
            } else if ui
                .add_sized(
                    [ui.available_width(), 36.],
                    egui::Button::new("+  Add Reminder"),
                )
                .clicked()
            {
                self.open_new_reminder();
            }
        });
        self.handle_reminder_action(action);
    }

    /// Adds or changes a reminder, inside the reminders card.
    fn reminder_form(&mut self, ui: &mut egui::Ui) {
        let editing = self.reminder.id != 0;
        let mut save = false;
        let mut close = false;
        let width = ui.available_width();
        ui.label(
            RichText::new(if editing {
                "Edit reminder"
            } else {
                "New reminder"
            })
            .strong(),
        );
        let title = ui.add(
            crate::widgets::field(&mut self.reminder.title)
                .hint_text("What to remember")
                .desired_width(width - 16.),
        );
        if std::mem::take(&mut self.dashboard.focus_reminder) {
            title.request_focus();
            title.scroll_to_me(Some(egui::Align::Center));
        }
        save |= title.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            ui.add(
                crate::widgets::field(&mut self.reminder.due_date)
                    .hint_text("Due YYYY-MM-DD")
                    .desired_width((width - 230.).clamp(96., 190.)),
            )
            .on_hover_text("A date, or an ISO timestamp for an exact time");
            let today = Local::now().date_naive();
            for (label, days) in [("Today", 0), ("Tomorrow", 1), ("Next week", 7)] {
                let day = (today + Days::days(days)).to_string();
                if ui
                    .add(
                        egui::Button::new(RichText::new(label).small())
                            .selected(self.reminder.due_date == day),
                    )
                    .clicked()
                {
                    self.reminder.due_date = day;
                }
            }
        });
        ui.add(
            egui::TextEdit::multiline(&mut self.reminder.description)
                .hint_text("Details")
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            let ready = !self.pending_forms.contains(&FormKind::Reminder);
            save |= ui
                .add_enabled(ready, egui::Button::new("Save reminder"))
                .clicked()
                && ready;
            close = ui.button("Cancel").clicked();
        });
        if save {
            self.submit_form(Form::Reminder(self.reminder.clone()));
        }
        if close {
            self.reminder_open = false;
        }
    }

    pub fn open_new_reminder(&mut self) {
        if !self.reminder_open {
            if self.reminder.id != 0 {
                self.reminder = Reminder::default();
            }
            self.reminder_open = true;
        }
        self.page = Page::Home;
        if self.dashboard.expanded == Some(PlanningCard::Tasks) {
            self.dashboard.expanded = None;
        }
        self.dashboard.focus_reminder = true;
    }

    /// Calendar and assignment connections live in Settings.
    fn open_calendar_settings(&mut self) {
        self.page = Page::Settings;
        self.settings_state.search.clear();
        self.settings_section = crate::views::SettingsSection::Calendars;
    }

    fn reminder_row(
        &self,
        ui: &mut egui::Ui,
        reminder: &Reminder,
        action: &mut Option<ReminderAction>,
    ) {
        ui.push_id(("reminder", reminder.id), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.;
                let mut completed = reminder.completed;
                let hint = if reminder.completed {
                    "Mark as not done"
                } else {
                    "Mark as done"
                };
                if crate::widgets::check(ui, &mut completed, hint).changed() {
                    self.send(Command::SetReminderCompleted {
                        id: reminder.id,
                        completed,
                    });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    crate::widgets::more_menu(ui, "Reminder actions", |ui| {
                        if ui.button("Edit").clicked() {
                            *action = Some(ReminderAction::Edit(reminder.clone()));
                            ui.close();
                        }
                        if ui.button("Delete reminder…").clicked() {
                            *action = Some(ReminderAction::Delete(reminder.id));
                            ui.close();
                        }
                    });
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        let title = RichText::new(&reminder.title);
                        let title = if reminder.completed {
                            title.strikethrough().weak()
                        } else {
                            title
                        };
                        ui.add(egui::Label::new(title).truncate())
                            .on_hover_text(&reminder.title);
                        let today = Local::now().date_naive();
                        let overdue = !reminder.completed
                            && reminder.due_day().is_some_and(|day| day < today);
                        let when = crate::widgets::friendly_when(&reminder.due_date, today)
                            .unwrap_or_else(|| reminder.due_date.clone());
                        let color = if overdue {
                            ui.visuals().error_fg_color
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.;
                            crate::widgets::inline_icon(ui, crate::widgets::Icon::Clock, color);
                            let label = if overdue {
                                format!("Overdue · {when}")
                            } else {
                                when
                            };
                            ui.add(
                                egui::Label::new(RichText::new(label).small().color(color))
                                    .truncate(),
                            );
                        });
                    });
                });
            });
            ui.add_space(4.);
        });
    }

    fn handle_reminder_action(&mut self, action: Option<ReminderAction>) {
        match action {
            Some(ReminderAction::Edit(reminder)) => {
                if self.reminder_open {
                    self.info("Finish the open reminder before editing another.");
                } else {
                    self.reminder = reminder;
                    self.reminder_open = true;
                    self.dashboard.focus_reminder = true;
                }
            }
            Some(ReminderAction::Delete(id)) => self.dashboard.delete_reminder = Some(id),
            None => {}
        }
    }
    fn planning_toggle(&mut self, ui: &mut egui::Ui, card: PlanningCard) {
        let expanded = self.dashboard.expanded == Some(card);
        let (icon, label) = if expanded {
            (Icon::Close, "Collapse · Esc")
        } else {
            (Icon::Expand, "Expand")
        };
        let response = icon_button(ui, icon, label);
        if expanded && std::mem::take(&mut self.dashboard.scroll_to_card) {
            response.scroll_to_me(Some(egui::Align::TOP));
        }
        if response.clicked() {
            self.expand_planning_card(card);
            ui.ctx().request_repaint();
        }
    }
    fn stats_cards(&self, ui: &mut egui::Ui) {
        let today = Local::now().date_naive();
        let today_key = today.to_string();
        let week = (today - Days::days(today.weekday().num_days_from_sunday() as i64)).to_string();
        let today_minutes = self
            .workspace
            .activity
            .iter()
            .find(|d| d.date == today_key)
            .map(|d| d.minutes)
            .unwrap_or(0);
        let week_count: i64 = self
            .workspace
            .activity
            .iter()
            .filter(|d| d.date >= week && d.date <= today_key)
            .map(|d| d.sessions)
            .sum();
        let mut streak = 0;
        while self
            .workspace
            .activity
            .iter()
            .any(|d| d.date == (today - Days::days(streak)).to_string() && d.sessions > 0)
        {
            streak += 1;
        }
        let average = if self.workspace.sessions > 0 {
            self.workspace.focus_minutes / self.workspace.sessions
        } else {
            0
        };
        ui.columns(4, |cols| {
            for (col, (label, value, sub)) in cols.iter_mut().zip([
                (
                    "TODAY",
                    format!("{}h {}m", today_minutes / 60, today_minutes % 60),
                    "focused",
                ),
                ("SESSIONS", week_count.to_string(), "this week"),
                ("STREAK", streak.to_string(), "days"),
                ("AVERAGE", format!("{average}m"), "per session"),
            ]) {
                theme::card(col, 16).show(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(88.);
                    theme::tracking(ui, label, 10., 1.);
                    ui.add_space(3.);
                    ui.label(theme::display(value, 30.));
                    ui.label(
                        RichText::new(sub)
                            .size(12.)
                            .color(ui.visuals().weak_text_color()),
                    );
                });
            }
        });
    }
    fn activity_grid(&mut self, ui: &mut egui::Ui) {
        let mut markers: HashMap<_, (usize, usize)> = HashMap::new();
        for day in self
            .workspace
            .deadlines
            .iter()
            .filter_map(|item| item.due_day())
        {
            markers.entry(day).or_default().0 += 1;
        }
        for day in self
            .workspace
            .reminders
            .iter()
            .filter(|item| !item.completed)
            .filter_map(|item| item.due_day())
        {
            markers.entry(day).or_default().1 += 1;
        }
        let activity: HashMap<_, _> = self
            .workspace
            .activity
            .iter()
            .map(|day| (day.date.clone(), day.minutes))
            .collect();
        theme::card(ui, 24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::tracking(ui, "ACTIVITY", 12., 1.2);
                ui.add_space(100.);
                if crate::widgets::small_button(ui, "‹").clicked() {
                    self.activity_year -= 1;
                }
                ui.label(self.activity_year.to_string());
                if crate::widgets::small_button(ui, "›").clicked() {
                    self.activity_year += 1;
                }
            });
            ui.add_space(20.);
            let cols = if ui.available_width() > 900. { 6 } else { 3 };
            let months = [
                "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
            ];
            for row in 0..12 / cols {
                ui.columns(cols, |columns| {
                    for (i, col) in columns.iter_mut().enumerate() {
                        let month = row * cols + i + 1;
                        theme::tracking(col, months[month - 1], 11., 1.2);
                        let (rect, _) =
                            col.allocate_exact_size(egui::vec2(108., 80.), egui::Sense::hover());
                        if let Some(first) =
                            NaiveDate::from_ymd_opt(self.activity_year, month as u32, 1)
                        {
                            for day in 0..31 {
                                let date = first + Days::days(day);
                                if date.month() != month as u32 {
                                    break;
                                }
                                let offset = day + first.weekday().num_days_from_sunday() as i64;
                                let x = offset / 7;
                                let y = offset % 7;
                                let key = date.to_string();
                                let minutes = activity.get(&key).copied().unwrap_or(0);
                                let palette = self.appearance.palette();
                                let color = if minutes == 0 {
                                    palette.muted
                                } else {
                                    palette.activity[if minutes < 30 {
                                        0
                                    } else if minutes < 90 {
                                        1
                                    } else if minutes < 180 {
                                        2
                                    } else {
                                        3
                                    }]
                                };
                                let cell = egui::Rect::from_min_size(
                                    rect.min + egui::vec2(x as f32 * 16., y as f32 * 11.),
                                    egui::vec2(12., 8.),
                                );
                                col.painter().rect_filled(cell, 0., color);
                                let (deadlines, reminders) = markers.get(&date).copied().unwrap_or_default();
                                if deadlines > 0 {
                                    col.painter().circle_filled(cell.left_center() + egui::vec2(3., 0.), 1.5, col.visuals().warn_fg_color);
                                }
                                if reminders > 0 {
                                    col.painter().circle_filled(cell.right_center() - egui::vec2(3., 0.), 1.5, col.visuals().hyperlink_color);
                                }
                                if self.selected_date.as_ref() == Some(&key) {
                                    col.painter().rect_stroke(
                                        cell.expand(1.5),
                                        1.,
                                        egui::Stroke::new(1.5_f32, col.visuals().text_color()),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                                let response = col
                                    .interact(
                                        cell,
                                        egui::Id::new(("day", &key)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_text(format!("{key}\n{minutes} focused minutes · {deadlines} deadlines · {reminders} open reminders"));
                                if response.clicked() {
                                    self.open_activity_day(key);
                                }
                            }
                        }
                    }
                });
                ui.add_space(12.);
            }
            self.activity_day(ui);
        });
    }

    /// The chosen day's sessions, deadlines and reminders, under the heat map.
    fn activity_day(&mut self, ui: &mut egui::Ui) {
        let Some(date) = self.selected_date.clone() else {
            return;
        };
        let selected = NaiveDate::parse_from_str(&date, "%Y-%m-%d").ok();
        let mut action = None;
        ui.separator();
        ui.horizontal(|ui| {
            let title = selected.map_or_else(
                || date.clone(),
                |day| day.format("%A, %B %-d, %Y").to_string(),
            );
            let title = ui.label(RichText::new(title).strong().size(16.));
            if std::mem::take(&mut self.dashboard.scroll_to_day) {
                title.scroll_to_me(Some(egui::Align::Center));
            }
            let minutes = self
                .workspace
                .activity
                .iter()
                .find(|day| day.date == date)
                .map_or(0, |day| day.minutes);
            ui.label(RichText::new(format!("{minutes} focused minutes")).weak());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Close, "Close day").clicked() {
                    self.selected_date = None;
                }
            });
        });
        let mut empty = true;
        for session in &self.day_sessions {
            empty = false;
            ui.label(format!("{} · {} min", session.title, session.minutes));
        }
        for deadline in self
            .workspace
            .deadlines
            .iter()
            .filter(|item| item.due_day().is_some_and(|day| Some(day) == selected))
        {
            empty = false;
            ui.horizontal_wrapped(|ui| {
                crate::widgets::inline_icon(ui, Icon::Calendar, ui.visuals().weak_text_color());
                ui.strong(&deadline.title);
                ui.label(RichText::new(format!("{} · {}", deadline.context, deadline.end)).weak());
                if let Some(url) = &deadline.url {
                    ui.hyperlink_to("Open source", url);
                }
            });
        }
        for reminder in self
            .workspace
            .reminders
            .iter()
            .filter(|item| item.due_day().is_some_and(|day| Some(day) == selected))
        {
            empty = false;
            self.reminder_row(ui, reminder, &mut action);
        }
        if empty {
            ui.label(RichText::new("Nothing recorded or due on this day.").weak());
        }
        self.handle_reminder_action(action);
    }

    fn open_activity_day(&mut self, day: String) {
        self.dashboard.scroll_to_day = true;
        self.day_sessions.clear();
        self.selected_date = Some(day.clone());
        self.send(Command::DaySessions(day));
    }
}

/// The header's search box. It looks like a field and opens the search list in its place.
/// Narrow windows show only the magnifier.
fn search_box(ui: &mut egui::Ui, keys: &str) -> egui::Response {
    const HINT: &str = "Find a command or note";
    let room = ui.available_width() - 14.;
    if room < 170. {
        return icon_button(ui, Icon::Search, HINT);
    }
    let size = egui::vec2(room.min(300.), 30.);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), HINT));
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let ink = visuals.text_color();
        let weak = visuals.weak_text_color();
        let hot = response.hovered() || response.has_focus();
        let painter = ui.painter();
        painter.rect(
            rect,
            7.,
            theme::surface(visuals.panel_fill, ink, if hot { 0.05 } else { 0.025 }),
            visuals.widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let icon = egui::Rect::from_center_size(
            rect.left_center() + egui::vec2(16., 0.),
            egui::vec2(14., 14.),
        );
        crate::widgets::draw(ui, icon, Icon::Search, weak);
        let keys = painter.text(
            rect.right_center() - egui::vec2(10., 0.),
            egui::Align2::RIGHT_CENTER,
            keys,
            egui::FontId::proportional(11.),
            weak,
        );
        let words = egui::Rect::from_min_max(
            rect.left_top() + egui::vec2(30., 0.),
            egui::pos2(keys.left() - 6., rect.bottom()),
        );
        painter.with_clip_rect(words).text(
            words.left_center(),
            egui::Align2::LEFT_CENTER,
            "Search notes and commands",
            egui::FontId::proportional(13.),
            weak,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::Text)
        .on_hover_text(HINT)
}

fn dashboard_column(ui: &mut egui::Ui, id: &str, top: egui::Pos2, width: f32) -> egui::Ui {
    let region = egui::Rect::from_min_size(top, egui::vec2(width, ui.available_height()));
    let mut column = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(region)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    column.set_clip_rect(ui.clip_rect().intersect(egui::Rect::from_min_max(
        egui::pos2(region.left(), ui.clip_rect().top()),
        egui::pos2(region.right(), ui.clip_rect().bottom()),
    )));
    column.set_width(width);
    column
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::App as _;

    #[test]
    fn dashboard_reflows_without_clipping_card_headers() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            dir.path().join("layout.db"),
        );
        let mut frame = eframe::Frame::_new_kittest();
        for (width, height) in [(780., 1500.), (900., 516.), (1360., 1500.)] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| app.update(ctx, &mut frame),
            );
            let location = |text: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(galley) if galley.galley.job.text == text => {
                            let rect = galley.galley.rect.translate(galley.pos.to_vec2());
                            assert!(
                                rect.left() >= 0. && rect.right() <= width,
                                "{text} spills outside the {width}px viewport"
                            );
                            assert!(
                                rect.left() >= shape.clip_rect.left()
                                    && rect.right() <= shape.clip_rect.right() + 1.,
                                "{text} is clipped at {width}px"
                            );
                            Some(rect.min)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {text} at {width}px"))
            };
            assert!(location("▷   START").y < height - 45.);
            let timer = location("SESSION TIMER");
            let tasks = location("TODAY'S TASKS");
            if width < 900. {
                assert!(tasks.y > timer.y);
            } else {
                assert!(tasks.x > timer.x + 100.);
                assert!((tasks.y - timer.y).abs() < 24.);
            }
        }
    }
}
