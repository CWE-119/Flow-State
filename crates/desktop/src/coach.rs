//! The Exam coach tab on the Study page: a profile of how you study, a plan to an exam
//! with protected revision time, warnings, and advice from the local AI.

use crate::app::App;
use chrono::{Duration, Local, NaiveDate, Utc};
use eframe::egui::{self, Color32, RichText};
use flowstate_application::Command;
use flowstate_domain::coach::{self, ExamPlan, ExamRequest, Profile, Warning};
use flowstate_domain::study::PlanRequest;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Coach {
    pub deadline: Option<String>,
    pub title: String,
    pub exam: String,
    pub learn_hours: f64,
    pub revision_months: i64,
    pub revision_days: i64,
    /// Set once the user picks their own window instead of the recommended one.
    pub custom_window: bool,
    pub hours: Option<[i64; 24]>,
    requested: bool,
    advice: Arc<Mutex<Advice>>,
    cancel: flowstate_ai::Cancellation,
    setup: bool,
}

#[derive(Default)]
struct Advice {
    text: String,
    running: bool,
    error: String,
}

pub fn learn_title(title: &str) -> String {
    format!("Learn · {}", title.trim())
}

pub fn revise_title(title: &str) -> String {
    format!("Revise · {}", title.trim())
}

fn hour_label(hour: u32) -> String {
    format!("{hour:02}:00")
}

pub fn warning_text(warning: &Warning) -> String {
    match warning {
        Warning::BehindPace { needed, realistic } => format!(
            "Learning needs about {needed} min per study day, but lately you've managed about \
             {realistic}. Start earlier, trim the material, or plan more time each day."
        ),
        Warning::NoLearningTime => "There's no study time left before revision starts. Shorten \
                                    the revision window or add availability."
            .into(),
        Warning::ShortRevision { days, recommended } => format!(
            "The revision window is {days} days; {recommended} days are recommended for an \
             exam this far away."
        ),
        Warning::MissedStreak(days) => format!(
            "You've missed your study blocks {days} days in a row. Rebalance to spread the \
             missed work over the coming days."
        ),
        Warning::Overdue(minutes) => format!("{minutes} min of study blocks are overdue."),
        Warning::Overloaded {
            date,
            minutes,
            limit,
        } => format!("{date} has {minutes} min planned but only {limit} min available."),
        Warning::WeakCards { count, days_left } => format!(
            "{count} recall cards are still weak with {days_left} days to go. Practise them now."
        ),
        Warning::Unplanned { title, date } => {
            format!("“{title}” on {date} has no study plan yet.")
        }
        Warning::ExamPassed => "This exam date has passed.".into(),
    }
}

/// What the AI coach sees: numbers only, no note text and no titles.
fn summary(profile: &Profile, plan: &ExamPlan, exam: NaiveDate, learn_hours: f64) -> String {
    let completion = profile
        .completion
        .map_or("not enough history yet".into(), |c| {
            format!("{:.0} %", c * 100.)
        });
    let hours = if profile.best_hours.is_empty() {
        "unknown".to_string()
    } else {
        profile
            .best_hours
            .iter()
            .map(|h| hour_label(*h))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let warnings = if plan.warnings.is_empty() {
        "none".to_string()
    } else {
        plan.warnings
            .iter()
            .map(warning_text)
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "Exam on {exam} ({} days away). Protected revision window: {} days, from {}.\n\
         Learning left: {learn_hours:.1} h over {} study days before revision, about {} min per \
         study day.\nRevision practice planned: {} min over {} days.\n\
         Last four weeks: {:.0} focus minutes per day, on {} of 28 days; sessions average \
         {:.0} min; completed {} of {} planned minutes ({completion}); missed-day streak {}; \
         overdue {} min.\nBest study hours: {hours}.\nRecall cards: {} in total, {} due, {} weak.\n\
         Warnings: {warnings}",
        plan.days_left,
        (exam - plan.revision_start).num_days(),
        plan.revision_start,
        plan.learn_days,
        plan.learn_daily,
        plan.revise_minutes,
        plan.revise_days,
        profile.focus_per_day,
        profile.active_days,
        profile.session_minutes,
        profile.completed,
        profile.planned,
        profile.missed_streak,
        profile.overdue,
        profile.cards,
        profile.due_cards,
        profile.weak_cards,
    )
}

const COACH_PROMPT: &str = "You are a supportive, practical study coach. You only know the \
numbers below about the student. Write two short sections in Markdown:\n\
1. **This week**: a routine for the next 7 days, one line per day with a time of day, the \
minutes, and whether it is learning or revision practice. Use the best study hours.\n\
2. **Advice**: three to five specific tips based on these numbers.\n\
Rules: learning must be finished before the revision window starts. The revision window is \
only for practice, past papers, recall cards and mock exams, never for new material. Keep \
daily minutes realistic for this student's recent completion rate.\n\n";

impl App {
    pub fn exam_coach(&mut self, ui: &mut egui::Ui) {
        if !self.learning.coach.requested {
            self.learning.coach.requested = true;
            self.send(Command::StudyHabits);
        }
        let today = Local::now().date_naive();
        let now = Utc::now();
        ui.heading("Exam coach");
        ui.label(
            RichText::new(
                "Plan to an exam with protected revision time. Learning finishes before the \
                 revision window; the window is only for practice, past papers, recall and mock \
                 exams.",
            )
            .weak(),
        );
        ui.add_space(6.);
        let coach = &mut self.learning.coach;
        let deadlines: Vec<_> = self
            .workspace
            .deadlines
            .iter()
            .filter(|d| d.due_day().is_some_and(|day| day > today))
            .collect();
        egui::ComboBox::from_id_salt("coach-deadline")
            .selected_text(
                deadlines
                    .iter()
                    .find(|d| Some(&d.id) == coach.deadline.as_ref())
                    .map_or("Choose an imported exam or deadline", |d| d.title.as_str()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut coach.deadline, None, "Enter the date myself");
                for deadline in &deadlines {
                    let label = format!(
                        "{} · {}",
                        deadline.title,
                        deadline
                            .due_day()
                            .map(|d| d.to_string())
                            .unwrap_or_default()
                    );
                    if ui
                        .selectable_value(&mut coach.deadline, Some(deadline.id.clone()), label)
                        .clicked()
                    {
                        coach.title.clone_from(&deadline.title);
                        coach.exam = deadline
                            .due_day()
                            .map(|day| day.to_string())
                            .unwrap_or_default();
                        coach.custom_window = false;
                    }
                }
            });
        ui.horizontal_wrapped(|ui| {
            ui.label("Exam");
            ui.add(crate::widgets::field(&mut coach.title).hint_text("e.g. Physics II"));
            ui.label("Date");
            if ui
                .add(
                    crate::widgets::field(&mut coach.exam)
                        .hint_text("YYYY-MM-DD")
                        .desired_width(170.),
                )
                .changed()
            {
                coach.custom_window = false;
            }
        });
        let exam = NaiveDate::parse_from_str(coach.exam.trim(), "%Y-%m-%d").ok();
        let days_left = exam.map_or(0, |e| (e - today).num_days());
        let recommended = coach::recommended_revision_days(days_left);
        if !coach.custom_window {
            coach.revision_months = recommended / 30;
            coach.revision_days = recommended % 30;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Learning still to do");
            ui.add(
                egui::DragValue::new(&mut coach.learn_hours)
                    .range(0.0..=2000.0)
                    .speed(0.5)
                    .suffix(" h"),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Revision window");
            let months = ui.add(
                egui::DragValue::new(&mut coach.revision_months)
                    .range(0..=6)
                    .suffix(" months"),
            );
            let days = ui.add(
                egui::DragValue::new(&mut coach.revision_days)
                    .range(0..=60)
                    .suffix(" days"),
            );
            if months.changed() || days.changed() {
                coach.custom_window = true;
            }
            if exam.is_some() {
                ui.label(
                    RichText::new(format!(
                        "Recommended: {} days ({} weeks)",
                        recommended,
                        recommended / 7
                    ))
                    .small()
                    .weak(),
                );
                if coach.custom_window
                    && crate::widgets::small_button(ui, "Use recommended").clicked()
                {
                    coach.custom_window = false;
                }
            }
        });
        if !self.workspace.study_availability.enabled {
            if self.learning.daily_budget == 0 {
                self.learning.daily_budget = 60;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Study time per day");
                ui.add(
                    egui::DragValue::new(&mut self.learning.daily_budget)
                        .range(15..=480)
                        .suffix(" min"),
                );
                ui.label(
                    RichText::new("Set weekly availability in Study plan for per-day limits.")
                        .small()
                        .weak(),
                );
            });
        } else {
            ui.label(
                RichText::new("Uses your weekly availability.")
                    .small()
                    .weak(),
            );
        }
        let coach = &self.learning.coach;
        let hours = coach.hours.unwrap_or([0; 24]);
        let profile = coach::profile(
            today,
            now,
            &self.workspace.activity,
            &self.workspace.study_steps,
            &self.workspace.cards,
            &hours,
        );
        ui.add_space(8.);
        crate::theme::card(ui, 14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("How you study (last 4 weeks)").strong());
            let completion = profile.completion.map_or(
                "not enough history yet".to_string(),
                |c| format!("{:.0} % of planned time done", c * 100.),
            );
            for line in [
                format!(
                    "Focus: {:.0} min a day on average, on {} of 28 days; sessions average {:.0} min.",
                    profile.focus_per_day, profile.active_days, profile.session_minutes
                ),
                format!(
                    "Study blocks: {} of {} planned minutes ({completion}).",
                    profile.completed, profile.planned
                ),
                if profile.best_hours.is_empty() {
                    "Best hours: not known yet; focus sessions will show them.".into()
                } else {
                    format!(
                        "Best hours: {}.",
                        profile
                            .best_hours
                            .iter()
                            .map(|h| hour_label(*h))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                },
                format!(
                    "Recall: {} cards, {} due, {} weak.",
                    profile.cards, profile.due_cards, profile.weak_cards
                ),
            ] {
                ui.label(RichText::new(line).small());
            }
        });
        let Some(exam) = exam else {
            ui.add_space(6.);
            ui.label(RichText::new("Choose an exam or enter its date to see a plan.").weak());
            return;
        };
        let coach = &self.learning.coach;
        let request = ExamRequest {
            today,
            exam,
            learn_minutes: (coach.learn_hours * 60.).round() as i64,
            revision_days: coach.revision_months * 30 + coach.revision_days,
            daily_budget: self.learning.daily_budget.max(15),
        };
        let plan = coach::plan_exam(
            &request,
            &profile,
            &self.workspace.study_steps,
            &self.workspace.study_availability,
            &self.workspace.deadlines,
        );
        ui.add_space(8.);
        crate::theme::card(ui, 14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("Plan · {} days to go", plan.days_left.max(0))).strong());
            timeline(ui, today, plan.revision_start, exam);
            if request.learn_minutes > 0 {
                ui.label(RichText::new(format!(
                    "Learn: today to {}, {} study days, about {} min each.",
                    plan.revision_start - Duration::days(1),
                    plan.learn_days,
                    plan.learn_daily
                )).small());
            }
            ui.label(RichText::new(format!(
                "Revise: {} to {}, {} days, {} min of practice in all (about {} min a day): past papers, recall cards and mock exams only.",
                plan.revision_start,
                exam - Duration::days(1),
                plan.revise_days,
                plan.revise_minutes,
                plan.revise_daily
            )).small());
            if let Some(best) = profile.best_hours.first() {
                ui.label(
                    RichText::new(format!(
                        "When: around {}, when you focus best.",
                        hour_label(*best)
                    ))
                    .small(),
                );
            }
            if profile.completion.is_some() {
                ui.label(
                    RichText::new(format!(
                        "At your recent completion rate, a study day yields about {} min.",
                        plan.realistic_daily
                    ))
                    .small()
                    .weak(),
                );
            }
        });
        if !plan.warnings.is_empty() {
            ui.add_space(6.);
            for warning in &plan.warnings {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("⚠").color(Color32::from_rgb(217, 119, 6)));
                    ui.label(RichText::new(warning_text(warning)).small());
                });
            }
        }
        ui.add_space(8.);
        let workspace = self.learning.selected.clone();
        let title = if coach.title.trim().is_empty() {
            format!("Exam {exam}")
        } else {
            coach.title.trim().to_string()
        };
        let missed_learning = self.workspace.study_steps.iter().any(|s| {
            s.workspace_id == workspace
                && s.title == learn_title(&title)
                && !s.completed
                && s.date.as_str() < today.to_string().as_str()
        });
        let budget_for = |daily: i64| daily.clamp(15, 480);
        let mut apply = false;
        let mut rebalance = false;
        let mut ask = false;
        ui.horizontal_wrapped(|ui| {
            apply = ui
                .add_enabled(
                    !workspace.is_empty() && plan.days_left > 0,
                    egui::Button::new("Apply plan"),
                )
                .on_hover_text("Adds Learn and Revise study blocks to the selected workspace")
                .on_disabled_hover_text("Choose a workspace at the top and a future exam date")
                .clicked();
            rebalance = ui
                .add_enabled(
                    missed_learning,
                    egui::Button::new("Rebalance missed learning"),
                )
                .on_hover_text("Moves missed Learn blocks into the days before revision starts")
                .clicked();
            ask = ui
                .add_enabled(
                    !self.learning.coach.advice.lock().is_ok_and(|a| a.running),
                    egui::Button::new("Ask the coach"),
                )
                .on_hover_text(
                    "The AI gets only these numbers, no notes, and suggests a week's routine",
                )
                .clicked();
        });
        if workspace.is_empty() {
            ui.label(
                RichText::new("Choose a workspace at the top to apply the plan.")
                    .small()
                    .weak(),
            );
        }
        if apply {
            let deadline = self.learning.coach.deadline.clone();
            if request.learn_minutes > 0 && plan.learn_days > 0 {
                self.send(Command::PlanStudyWindow(PlanRequest {
                    workspace: workspace.clone(),
                    deadline: deadline.clone(),
                    title: learn_title(&title),
                    start: Some(today.to_string()),
                    end: plan.revision_start.to_string(),
                    minutes: request.learn_minutes.min(60_000),
                    budget: budget_for(plan.learn_daily),
                }));
            }
            if plan.revise_minutes > 0 {
                self.send(Command::PlanStudyWindow(PlanRequest {
                    workspace: workspace.clone(),
                    deadline,
                    title: revise_title(&title),
                    start: Some(plan.revision_start.max(today).to_string()),
                    end: exam.to_string(),
                    minutes: plan.revise_minutes.min(60_000),
                    budget: budget_for(plan.revise_daily),
                }));
            }
            self.info("Added the plan to your study blocks");
        }
        if rebalance {
            self.send(Command::RebalanceStudy {
                workspace: workspace.clone(),
                title: learn_title(&title),
                until: plan.revision_start.to_string(),
                budget: budget_for(plan.learn_daily.max(plan.realistic_daily)),
            });
        }
        if ask {
            let prompt = format!(
                "{COACH_PROMPT}{}",
                summary(&profile, &plan, exam, self.learning.coach.learn_hours)
            );
            self.ask_coach(ui.ctx(), prompt);
        }
        self.coach_advice(ui);
    }

    fn ask_coach(&mut self, ctx: &egui::Context, prompt: String) {
        let local = self.assistant.local;
        let provider = if local {
            self.local_ai.chat_provider()
        } else {
            self.assistant
                .providers
                .get(self.assistant.selected)
                .cloned()
        };
        let Some(provider) = provider else {
            self.learning.coach.setup = true;
            return;
        };
        self.learning.coach.setup = false;
        let key = if local {
            String::new()
        } else {
            self.assistant.session_key.clone()
        };
        let cancel = flowstate_ai::Cancellation::default();
        self.learning.coach.cancel = cancel.clone();
        let advice = self.learning.coach.advice.clone();
        if let Ok(mut advice) = advice.lock() {
            *advice = Advice {
                running: true,
                ..Advice::default()
            };
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let request = flowstate_ai::Request {
                prompt,
                context: String::new(),
                max_tokens: 1500,
            };
            let result = flowstate_ai::generate(&provider, &request, &key, &cancel, |event| {
                if let flowstate_ai::Event::Text(text) = event
                    && let Ok(mut advice) = advice.lock()
                {
                    advice.text.push_str(&text);
                }
                ctx.request_repaint();
            });
            if let Ok(mut advice) = advice.lock() {
                advice.running = false;
                if let Err(error) = result {
                    advice.error = error.to_string();
                }
            }
            ctx.request_repaint();
        });
    }

    fn coach_advice(&mut self, ui: &mut egui::Ui) {
        if self.learning.coach.setup {
            ui.add_space(6.);
            if crate::local_ai::setup_card(ui, &mut self.local_ai, false) {
                self.learning.coach.setup = false;
            }
        }
        let advice = self.learning.coach.advice.clone();
        let Ok(advice) = advice.lock() else {
            return;
        };
        if !advice.running && advice.text.is_empty() && advice.error.is_empty() {
            return;
        }
        ui.add_space(8.);
        crate::theme::card(ui, 14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Coach").strong());
                if advice.running {
                    ui.spinner();
                    if crate::widgets::small_button(ui, "Stop").clicked() {
                        self.learning.coach.cancel.cancel();
                    }
                } else if !advice.text.is_empty()
                    && crate::widgets::small_button(ui, "Copy").clicked()
                {
                    ui.ctx().copy_text(advice.text.clone());
                }
            });
            if !advice.error.is_empty() {
                ui.label(
                    RichText::new(&advice.error)
                        .small()
                        .color(ui.visuals().error_fg_color),
                );
            }
            if !advice.text.is_empty() {
                ui.label(&advice.text);
            }
        });
    }
}

/// A bar from today to the exam: learning, then the protected revision window.
fn timeline(ui: &mut egui::Ui, today: NaiveDate, revision: NaiveDate, exam: NaiveDate) {
    let total = (exam - today).num_days().max(1) as f32;
    let split = ((revision - today).num_days().max(0) as f32 / total).clamp(0., 1.);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 34.), egui::Sense::hover());
    let bar = egui::Rect::from_min_size(rect.min + egui::vec2(0., 4.), egui::vec2(width, 10.));
    let middle = bar.left() + bar.width() * split;
    let painter = ui.painter();
    let learn = Color32::from_rgb(59, 130, 246);
    let revise = Color32::from_rgb(217, 119, 6);
    painter.rect_filled(
        egui::Rect::from_min_max(bar.min, egui::pos2(middle, bar.bottom())),
        3,
        learn,
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(middle, bar.top()), bar.max),
        3,
        revise,
    );
    let small = egui::FontId::proportional(11.);
    let ink = ui.visuals().weak_text_color();
    painter.text(
        bar.left_bottom() + egui::vec2(0., 3.),
        egui::Align2::LEFT_TOP,
        "Today · learn",
        small.clone(),
        ink,
    );
    painter.text(
        egui::pos2(
            middle.clamp(bar.left() + 90., bar.right() - 90.),
            bar.bottom() + 3.,
        ),
        egui::Align2::CENTER_TOP,
        format!("Revise from {revision}"),
        small.clone(),
        ink,
    );
    painter.text(
        bar.right_bottom() + egui::vec2(0., 3.),
        egui::Align2::RIGHT_TOP,
        format!("Exam {exam}"),
        small,
        ink,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_coach_summary_holds_numbers_but_no_titles() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        let exam = today + Duration::days(60);
        let profile = coach::profile(today, Utc::now(), &[], &[], &[], &[0; 24]);
        let plan = coach::plan_exam(
            &ExamRequest {
                today,
                exam,
                learn_minutes: 600,
                revision_days: 14,
                daily_budget: 60,
            },
            &profile,
            &[],
            &Default::default(),
            &[],
        );
        let text = summary(&profile, &plan, exam, 10.);
        assert!(text.contains("Exam on 2027-02-14 (60 days away)"), "{text}");
        assert!(text.contains("Protected revision window: 14 days"));
        assert!(text.contains("Best study hours: unknown"));
        assert_eq!(learn_title(" Physics "), "Learn · Physics");
        assert!(warning_text(&Warning::MissedStreak(3)).contains("3 days in a row"));
    }
}
