//! Phase 4 — Academic Planning UI (gated by `FeaturePlugin::AcademicPlanner`).
//!
//! Adds two tabs inside `Page::Learning` (`Study & research`):
//! - **Capacity & routine**: Fixed commitments, protected sleep schedule, academic workload
//!   estimator, constraint-based daily capacity solver, and adaptive routine generator.
//! - **Knowledge debt**: Live tracking of unprocessed notes, unresolved concepts, overdue
//!   reviews, open mistakes, overdue study blocks, and realistic daily recovery allocation.

use crate::{
    app::{App, Page},
    intelligence::StudySubTab,
    learning::pick_workspace,
    theme,
};
use chrono::{Duration, Local, Utc};
use eframe::egui::{self, Color32, Rect, RichText, Vec2};
use flowstate_application::{Command, Form};
use flowstate_domain::{
    FeaturePlugin,
    planner::{
        ACADEMIC_PLANNER_KEY, AcademicPlannerStore, Commitment, CommitmentKind, RoutineCategory,
        SyllabusGoal, compute_knowledge_debt, estimate_workloads, format_clock,
        generate_adaptive_routine, parse_clock,
    },
    study::{PlanRequest, StudyAvailability},
};

const WEEKDAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub struct PlannerUi {
    pub store: AcademicPlannerStore,
    sleep_start_text: String,
    sleep_end_text: String,

    // New commitment draft
    new_c_title: String,
    new_c_kind: CommitmentKind,
    new_c_start: String,
    new_c_end: String,
    new_c_days: [bool; 7],

    // New syllabus goal draft
    new_g_title: String,
    new_g_workspace: Option<String>,
    new_g_deadline: String,
    new_g_hours: f64,
    new_g_done_hours: f64,
    new_g_importance: u8,
    new_g_mastery: f64,
    new_g_prereqs: u16,

    horizon_days: usize,
}

impl Default for PlannerUi {
    fn default() -> Self {
        let store = AcademicPlannerStore::default();
        let sleep_start_text = format_clock(store.profile.sleep_start_min);
        let sleep_end_text = format_clock(store.profile.sleep_end_min);
        let default_deadline = (Local::now().date_naive() + Duration::days(14))
            .format("%Y-%m-%d")
            .to_string();
        Self {
            store,
            sleep_start_text,
            sleep_end_text,
            new_c_title: String::new(),
            new_c_kind: CommitmentKind::University,
            new_c_start: "09:00".into(),
            new_c_end: "15:00".into(),
            new_c_days: [true, true, true, true, true, false, false],
            new_g_title: String::new(),
            new_g_workspace: None,
            new_g_deadline: default_deadline,
            new_g_hours: 12.0,
            new_g_done_hours: 0.0,
            new_g_importance: 4,
            new_g_mastery: 40.0,
            new_g_prereqs: 0,
            horizon_days: 7,
        }
    }
}

impl PlannerUi {
    pub fn load(&mut self, raw: &str) {
        self.store = AcademicPlannerStore::from_json(raw);
        self.sleep_start_text = format_clock(self.store.profile.sleep_start_min);
        self.sleep_end_text = format_clock(self.store.profile.sleep_end_min);
    }
}

fn category_color(cat: RoutineCategory, visuals: &egui::Visuals) -> Color32 {
    match cat {
        RoutineCategory::Conceptual => visuals.hyperlink_color,
        RoutineCategory::ProblemSolving => Color32::from_rgb(70, 155, 100),
        RoutineCategory::ActiveRecall => Color32::from_rgb(175, 115, 220),
        RoutineCategory::MockExam => visuals.warn_fg_color,
        RoutineCategory::DebtRecovery => Color32::from_rgb(215, 110, 75),
    }
}

impl App {
    pub fn save_planner(&mut self) {
        match self.planner.store.to_json() {
            Ok(value) => self.send(Command::SetSetting {
                key: ACADEMIC_PLANNER_KEY.into(),
                value,
            }),
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn capacity_and_routine_view(&mut self, ui: &mut egui::Ui) {
        let today = Local::now().date_naive();
        let now = Utc::now();
        ui.heading("Capacity, commitments & adaptive routine");
        ui.label(
            RichText::new(
                "Protect sleep and fixed commitments first, estimate workload from syllabus and mastery, \
                 and generate realistic clock-slotted study routines without overload.",
            )
            .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(8.);

        let mut changed = false;

        // 1) Sleep & Capacity Constraints
        theme::card(ui, 12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.strong("Protected sleep & daily constraints");
                let sleep_h = f64::from(self.planner.store.profile.sleep_duration_min()) / 60.0;
                ui.label(
                    RichText::new(format!("{sleep_h:.1} h protected sleep / night"))
                        .small()
                        .color(ui.visuals().hyperlink_color),
                );
            });
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui| {
                ui.label("Sleep start:");
                if ui
                    .add(
                        crate::widgets::field(&mut self.planner.sleep_start_text)
                            .hint_text("23:00")
                            .desired_width(64.),
                    )
                    .changed()
                    && let Some(min) = parse_clock(&self.planner.sleep_start_text)
                {
                    self.planner.store.profile.sleep_start_min = min % 1440;
                    changed = true;
                }
                ui.label("Wake:");
                if ui
                    .add(
                        crate::widgets::field(&mut self.planner.sleep_end_text)
                            .hint_text("07:00")
                            .desired_width(64.),
                    )
                    .changed()
                    && let Some(min) = parse_clock(&self.planner.sleep_end_text)
                {
                    self.planner.store.profile.sleep_end_min = min % 1440;
                    changed = true;
                }
                ui.label("Max study:");
                if ui
                    .add(
                        egui::DragValue::new(&mut self.planner.store.profile.max_daily_study_min)
                            .range(30..=720)
                            .speed(5)
                            .suffix(" min/d"),
                    )
                    .changed()
                {
                    changed = true;
                }
                ui.label("Session:");
                if ui
                    .add(
                        egui::DragValue::new(&mut self.planner.store.profile.session_duration_min)
                            .range(15..=120)
                            .speed(5)
                            .suffix(" min"),
                    )
                    .changed()
                {
                    changed = true;
                }
                ui.label("Buffer:");
                if ui
                    .add(
                        egui::DragValue::new(
                            &mut self.planner.store.profile.contingency_buffer_min,
                        )
                        .range(0..=240)
                        .speed(5)
                        .suffix(" min"),
                    )
                    .changed()
                {
                    changed = true;
                }
                ui.label("Overload warn:");
                if ui
                    .add(
                        egui::DragValue::new(
                            &mut self.planner.store.profile.overload_threshold_pct,
                        )
                        .range(50..=100)
                        .suffix("%"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Rest days:");
                for (idx, name) in WEEKDAY_NAMES.iter().enumerate() {
                    if ui
                        .checkbox(&mut self.planner.store.profile.rest_days[idx], *name)
                        .changed()
                    {
                        changed = true;
                    }
                }
            });
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui| {
                for (idx, name) in WEEKDAY_NAMES.iter().enumerate() {
                    let cap = self.planner.store.daily_capacity_min(idx);
                    let comm = self.planner.store.committed_minutes(idx);
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .fill(ui.visuals().faint_bg_color)
                        .corner_radius(6)
                        .show(ui, |ui| {
                            ui.label(RichText::new(*name).small().strong());
                            ui.label(
                                RichText::new(if cap == 0 {
                                    "Rest".into()
                                } else {
                                    format!("{cap}m free")
                                })
                                .small()
                                .color(if cap == 0 {
                                    ui.visuals().weak_text_color()
                                } else {
                                    ui.visuals().hyperlink_color
                                }),
                            );
                            if comm > 0 {
                                ui.label(RichText::new(format!("{comm}m fixed")).small().weak());
                            }
                        });
                }
            });
            ui.add_space(6.);
            if ui
                .button("Sync weekly capacity to Study Availability")
                .on_hover_text(
                    "Updates weekly Study Availability limits from your sleep and fixed commitments",
                )
                .clicked()
            {
                let mut next: StudyAvailability = self.workspace.study_availability.clone();
                next.enabled = true;
                next.weekdays = self.planner.store.weekly_capacity_array();
                self.submit_form(Form::StudyAvailability {
                    expected: self.workspace.study_availability.clone(),
                    value: next,
                });
                self.info("Synced constraint capacity into Study Availability");
            }
        });

        ui.add_space(10.);

        // 2) Fixed Commitments
        egui::CollapsingHeader::new(format!(
            "Fixed commitments ({})",
            self.planner.store.commitments.len()
        ))
        .default_open(self.planner.store.commitments.is_empty())
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    crate::widgets::field(&mut self.planner.new_c_title)
                        .hint_text("e.g. Lectures, Part-time shift, Commute")
                        .desired_width(210.),
                );
                egui::ComboBox::from_id_salt("new-commitment-kind")
                    .selected_text(self.planner.new_c_kind.label())
                    .show_ui(ui, |ui| {
                        for kind in CommitmentKind::ALL {
                            ui.selectable_value(&mut self.planner.new_c_kind, kind, kind.label());
                        }
                    });
                ui.add(
                    crate::widgets::field(&mut self.planner.new_c_start)
                        .hint_text("09:00")
                        .desired_width(64.),
                );
                ui.label("–");
                ui.add(
                    crate::widgets::field(&mut self.planner.new_c_end)
                        .hint_text("15:00")
                        .desired_width(64.),
                );
            });
            ui.horizontal_wrapped(|ui| {
                for (idx, name) in WEEKDAY_NAMES.iter().enumerate() {
                    ui.checkbox(&mut self.planner.new_c_days[idx], *name);
                }
                if crate::widgets::primary_button(ui, "Add commitment").clicked() {
                    match (
                        parse_clock(&self.planner.new_c_start),
                        parse_clock(&self.planner.new_c_end),
                    ) {
                        (Some(start_min), Some(end_min)) => {
                            let c = Commitment {
                                id: uuid::Uuid::new_v4().to_string(),
                                title: self.planner.new_c_title.trim().to_owned(),
                                kind: self.planner.new_c_kind,
                                weekdays: self.planner.new_c_days,
                                start_min,
                                end_min,
                            };
                            match self.planner.store.add_commitment(c) {
                                Ok(()) => {
                                    self.planner.new_c_title.clear();
                                    changed = true;
                                    self.info("Fixed commitment added");
                                }
                                Err(e) => self.fail(e.to_string()),
                            }
                        }
                        _ => self.fail("Use 24-hour HH:MM times (e.g. 09:00 and 15:00)"),
                    }
                }
            });

            if !self.planner.store.commitments.is_empty() {
                ui.add_space(6.);
                let mut remove_c = None;
                for c in &self.planner.store.commitments {
                    let days_str = WEEKDAY_NAMES
                        .iter()
                        .enumerate()
                        .filter_map(|(i, n)| c.applies_on(i).then_some(*n))
                        .collect::<Vec<_>>()
                        .join(" ");
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&c.title);
                        ui.label(
                            RichText::new(format!("[{}]", c.kind.label()))
                                .small()
                                .weak(),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}–{} ({} min) · {days_str}",
                                format_clock(c.start_min),
                                format_clock(c.end_min),
                                c.duration_min()
                            ))
                            .small(),
                        );
                        if crate::widgets::small_button(ui, "Remove").clicked() {
                            remove_c = Some(c.id.clone());
                        }
                    });
                }
                if let Some(id) = remove_c {
                    self.planner.store.commitments.retain(|c| c.id != id);
                    changed = true;
                }
            }
        });

        ui.add_space(10.);

        // 3) Academic Workload Estimator
        let workloads = estimate_workloads(
            &self.planner.store,
            &self.intelligence.store,
            &self.workspace.deadlines,
            today,
            now,
        );

        egui::CollapsingHeader::new(format!("Workload estimation ({} active)", workloads.len()))
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        crate::widgets::field(&mut self.planner.new_g_title)
                            .hint_text("Exam / syllabus goal (e.g. Signals & Systems Midterm)")
                            .desired_width(240.),
                    );
                    pick_workspace(
                        ui,
                        "new-goal-ws",
                        &mut self.planner.new_g_workspace,
                        &self.workspace.projects,
                        "Any workspace",
                    );
                    ui.add(
                        crate::widgets::field(&mut self.planner.new_g_deadline)
                            .hint_text("YYYY-MM-DD")
                            .desired_width(112.),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Scope:");
                    ui.add(
                        egui::DragValue::new(&mut self.planner.new_g_hours)
                            .range(0.5..=500.0)
                            .speed(0.5)
                            .suffix(" h"),
                    );
                    ui.label("Done:");
                    ui.add(
                        egui::DragValue::new(&mut self.planner.new_g_done_hours)
                            .range(0.0..=500.0)
                            .speed(0.5)
                            .suffix(" h"),
                    );
                    ui.label("Mastery:");
                    ui.add(
                        egui::DragValue::new(&mut self.planner.new_g_mastery)
                            .range(0.0..=100.0)
                            .suffix("%"),
                    );
                    ui.label("Importance:");
                    ui.add(egui::DragValue::new(&mut self.planner.new_g_importance).range(1..=5));
                    ui.label("Pending prereqs:");
                    ui.add(egui::DragValue::new(&mut self.planner.new_g_prereqs).range(0..=20));
                    if crate::widgets::primary_button(ui, "Add goal").clicked() {
                        let goal = SyllabusGoal {
                            id: uuid::Uuid::new_v4().to_string(),
                            title: self.planner.new_g_title.trim().to_owned(),
                            workspace_id: self.planner.new_g_workspace.clone(),
                            deadline_date: self.planner.new_g_deadline.trim().to_owned(),
                            syllabus_hours: self.planner.new_g_hours,
                            completed_hours: self.planner.new_g_done_hours,
                            importance: self.planner.new_g_importance,
                            manual_mastery_pct: self.planner.new_g_mastery,
                            pending_prerequisites: self.planner.new_g_prereqs,
                        };
                        match self.planner.store.add_goal(goal) {
                            Ok(()) => {
                                self.planner.new_g_title.clear();
                                changed = true;
                                self.info("Syllabus goal added");
                            }
                            Err(e) => self.fail(e.to_string()),
                        }
                    }
                });

                ui.add_space(6.);
                let mut remove_goal = None;
                for w in &workloads {
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(&w.title);
                                ui.label(
                                    RichText::new(format!(
                                        "Due {} ({}d · {} study days) · Mastery {:.0}%",
                                        w.deadline,
                                        w.days_left,
                                        w.available_study_days,
                                        w.effective_mastery_pct
                                    ))
                                    .small()
                                    .weak(),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{:.1} h left · {} min/study day",
                                        w.remaining_minutes as f64 / 60.0,
                                        w.required_daily_minutes
                                    ))
                                    .small()
                                    .strong()
                                    .color(ui.visuals().hyperlink_color),
                                );
                                if !w.goal_id.starts_with("deadline:")
                                    && crate::widgets::small_button(ui, "Remove").clicked()
                                {
                                    remove_goal = Some(w.goal_id.clone());
                                }
                            });
                            ui.label(
                                RichText::new(format!(
                                    "Allocation: Conceptual {}m · Problem solving {}m · Active recall {}m · Mock exam {}m",
                                    w.conceptual_minutes,
                                    w.problem_solving_minutes,
                                    w.recall_minutes,
                                    w.mock_exam_minutes
                                ))
                                .small()
                                .weak(),
                            );
                        });
                    ui.add_space(3.);
                }
                if let Some(id) = remove_goal {
                    self.planner.store.goals.retain(|g| g.id != id);
                    changed = true;
                }
            });

        ui.add_space(10.);

        // 4) Constraint-based schedule & adaptive routine
        let debt = compute_knowledge_debt(
            &self.workspace.notes,
            &self.workspace.cards,
            &self.workspace.study_steps,
            &self.intelligence.store,
            &self.planner.store.profile,
            today,
            now,
        );
        let schedule = generate_adaptive_routine(
            &self.planner.store,
            &workloads,
            &debt,
            &self.workspace.study_steps,
            today,
            self.planner.horizon_days,
        );

        ui.horizontal_wrapped(|ui| {
            ui.strong("Adaptive routine schedule");
            ui.selectable_value(&mut self.planner.horizon_days, 7, "7 days");
            ui.selectable_value(&mut self.planner.horizon_days, 14, "14 days");
            let target_ws = (!self.learning.selected.is_empty())
                .then(|| self.learning.selected.clone())
                .or_else(|| self.workspace.projects.first().map(|p| p.id.clone()));
            let has_blocks = schedule.days.iter().any(|d| !d.blocks.is_empty());
            if ui
                .add_enabled(
                    has_blocks && target_ws.is_some(),
                    egui::Button::new("Apply routine to Study Plan"),
                )
                .on_disabled_hover_text("Create a workspace and add a goal or knowledge debt first")
                .clicked()
                && let Some(default_ws) = target_ws
            {
                let mut created = 0usize;
                for day in &schedule.days {
                    let Some(end_day) = day.date.succ_opt() else {
                        continue;
                    };
                    for block in &day.blocks {
                        let ws = block
                            .workspace_id
                            .clone()
                            .unwrap_or_else(|| default_ws.clone());
                        let title = format!(
                            "{}–{} {}",
                            format_clock(block.start_min),
                            format_clock(block.end_min),
                            block.title
                        );
                        self.send(Command::PlanStudyWindow(PlanRequest {
                            workspace: ws,
                            deadline: None,
                            title,
                            start: Some(day.date.format("%Y-%m-%d").to_string()),
                            end: end_day.format("%Y-%m-%d").to_string(),
                            minutes: i64::from(block.minutes),
                            budget: i64::from(day.capacity_min.max(block.minutes)).clamp(15, 480),
                        }));
                        created += 1;
                    }
                }
                self.info(format!("Applied {created} routine blocks to Study Plan"));
            }
        });

        if !schedule.warnings.is_empty() {
            ui.add_space(4.);
            theme::card(ui, 10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Capacity & feasibility warnings")
                        .strong()
                        .color(ui.visuals().warn_fg_color),
                );
                for w in &schedule.warnings {
                    ui.label(RichText::new(format!("• {w}")).small());
                }
            });
        }

        ui.add_space(6.);
        for day in &schedule.days {
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(day.date.format("%a, %b %-d").to_string());
                        if day.capacity_min == 0 {
                            ui.label(
                                RichText::new("Rest day · protected recovery")
                                    .small()
                                    .weak(),
                            );
                        } else {
                            let used = day.existing_booked_min + day.scheduled_min;
                            let col = if day.overloaded {
                                ui.visuals().warn_fg_color
                            } else {
                                ui.visuals().hyperlink_color
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{used} / {} min ({:.0}%)",
                                    day.capacity_min, day.load_pct
                                ))
                                .small()
                                .color(col),
                            );
                        }
                    });
                    if day.capacity_min > 0 {
                        let bar_w = (ui.available_width() - 12.).clamp(100., 360.);
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(bar_w, 5.), egui::Sense::hover());
                        let track = theme::surface(
                            ui.visuals().panel_fill,
                            ui.visuals().text_color(),
                            0.08,
                        );
                        ui.painter().rect_filled(rect, 2.5, track);
                        let frac = (day.load_pct / 100.0).clamp(0.0, 1.0);
                        if frac > 0.0 {
                            let fill = if day.overloaded {
                                ui.visuals().warn_fg_color
                            } else {
                                ui.visuals().hyperlink_color
                            };
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    rect.min,
                                    Vec2::new((rect.width() * frac).max(4.), rect.height()),
                                ),
                                2.5,
                                fill,
                            );
                        }
                    }
                    if day.blocks.is_empty() && day.capacity_min > 0 {
                        ui.label(
                            RichText::new("No routine blocks needed on this day.")
                                .small()
                                .weak(),
                        );
                    }
                    for block in &day.blocks {
                        let col = category_color(block.category, ui.visuals());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}–{}",
                                    format_clock(block.start_min),
                                    format_clock(block.end_min)
                                ))
                                .monospace()
                                .small()
                                .color(col),
                            );
                            ui.label(RichText::new(&block.title).small());
                            ui.label(
                                RichText::new(format!("({} min)", block.minutes))
                                    .small()
                                    .weak(),
                            );
                        });
                    }
                });
            ui.add_space(4.);
        }

        if changed {
            self.save_planner();
        }
    }

    pub fn knowledge_debt_view(&mut self, ui: &mut egui::Ui) {
        let today = Local::now().date_naive();
        let now = Utc::now();
        ui.heading("Knowledge debt");
        ui.label(
            RichText::new(
                "Tracks unprocessed notes, unresolved concepts, overdue reviews, and open mistakes — \
                 scheduling a realistic daily recovery allocation instead of piling on endless tasks.",
            )
            .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(8.);

        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Daily debt recovery budget:");
            if ui
                .add(
                    egui::DragValue::new(&mut self.planner.store.profile.daily_debt_recovery_min)
                        .range(15..=180)
                        .speed(5)
                        .suffix(" min/day"),
                )
                .changed()
            {
                changed = true;
            }
        });

        let debt = compute_knowledge_debt(
            &self.workspace.notes,
            &self.workspace.cards,
            &self.workspace.study_steps,
            &self.intelligence.store,
            &self.planner.store.profile,
            today,
            now,
        );
        ui.add_space(6.);

        let hours = debt.recovery_minutes as f64 / 60.0;
        ui.horizontal_wrapped(|ui| {
            for (val, label) in [
                (format!("{hours:.1} h"), "Recovery effort"),
                (
                    format!("{} d", debt.estimated_clear_days),
                    "At daily budget",
                ),
                (debt.unprocessed_notes.to_string(), "Unprocessed notes"),
                (debt.unresolved_concepts.to_string(), "Unresolved concepts"),
                (
                    (debt.overdue_cards + debt.overdue_questions).to_string(),
                    "Overdue reviews",
                ),
                (debt.open_mistakes.to_string(), "Open mistakes"),
            ] {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(8)
                    .show(ui, |ui| {
                        ui.set_min_width(104.);
                        ui.label(theme::display(&val, 20.));
                        ui.label(RichText::new(label).small().weak());
                    });
            }
        });

        ui.add_space(10.);
        theme::card(ui, 12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if debt.recovery_minutes == 0 {
                ui.label(
                    RichText::new("Zero academic debt — all notes, concepts, reviews, and mistakes are current.")
                        .color(Color32::from_rgb(65, 160, 95)),
                );
            } else {
                ui.strong("Recovery plan");
                ui.label(format!(
                    "Estimated {} min ({hours:.1} h) to clear current debt. At {} min/day, \
                     the adaptive routine reserves a daily recovery slot for {} study day(s).",
                    debt.recovery_minutes,
                    debt.daily_recovery_budget_min,
                    debt.estimated_clear_days
                ));
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Open adaptive routine").clicked() {
                        self.learning.tab = 5;
                    }
                    if self.plugin_enabled(FeaturePlugin::LearningIntelligence) {
                        if debt.unresolved_concepts > 0
                            && ui.button("Review weak concepts").clicked()
                        {
                            self.intelligence.tab = StudySubTab::ConceptMastery;
                            self.page = Page::Study;
                        }
                        if debt.open_mistakes > 0 && ui.button("Open mistake journal").clicked() {
                            self.intelligence.tab = StudySubTab::MistakeJournal;
                            self.page = Page::Study;
                        }
                        if debt.overdue_cards + debt.overdue_questions > 0
                            && ui.button("Clear overdue reviews").clicked()
                        {
                            self.intelligence.tab = StudySubTab::Recall;
                            self.page = Page::Study;
                        }
                    }
                    if debt.overdue_study_minutes > 0
                        && ui.button("Inspect overdue study blocks").clicked()
                    {
                        self.learning.tab = 1;
                    }
                });
            }
        });

        if !debt.unprocessed_note_ids.is_empty() {
            ui.add_space(10.);
            ui.strong(format!(
                "Unprocessed notes (Captured / Processing · {})",
                debt.unprocessed_note_ids.len()
            ));
            let mut open_id = None;
            for (nid, title) in debt.unprocessed_note_ids.iter().take(20) {
                ui.horizontal(|ui| {
                    if ui.link(title).clicked() {
                        open_id = Some(*nid);
                    }
                    ui.label(RichText::new("· refine & advance stage").small().weak());
                });
            }
            if let Some(id) = open_id {
                self.open_note(id);
            }
        }

        if changed {
            self.save_planner();
        }
    }
}
