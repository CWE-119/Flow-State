use crate::{app::App, theme};
use chrono::{Datelike, Days, Local, NaiveDate};
use eframe::egui::{self, Align2, Color32, FontId, RichText, Stroke};
use flowstate_application::Command;
use flowstate_domain::study::StudyWeek;

#[derive(Default)]
pub struct WeeklyReview {
    monday: Option<NaiveDate>,
    requested: Option<WeekRequest>,
    result: Option<Result<StudyWeek, String>>,
}

struct WeekRequest {
    id: u128,
    monday: NaiveDate,
    today: NaiveDate,
    workspace: String,
}

impl WeeklyReview {
    pub fn invalidate(&mut self) {
        self.requested = None;
        self.result = None;
    }

    pub fn receive(&mut self, request: u128, result: Result<StudyWeek, String>) {
        if self
            .requested
            .as_ref()
            .is_some_and(|entry| request == entry.id)
        {
            self.result = Some(result);
        }
    }
}

impl App {
    pub fn study_week_view(&mut self, ui: &mut egui::Ui) {
        let today = Local::now().date_naive();
        let current = today - Days::new(u64::from(today.weekday().num_days_from_monday()));
        let week = &mut self.learning.week;
        let mut monday = week.monday.unwrap_or(current).min(current);
        ui.heading("Weekly review");
        ui.horizontal_wrapped(|ui| {
            if crate::widgets::small_button(ui, "‹")
                .on_hover_text("Previous week")
                .clicked()
                && let Some(previous) = monday.checked_sub_days(Days::new(7))
            {
                monday = previous;
            }
            if ui
                .add_enabled(monday < current, egui::Button::new("›").small())
                .on_hover_text("Next week")
                .clicked()
            {
                monday = monday + Days::new(7);
            }
            let sunday = monday + Days::new(6);
            ui.strong(format!(
                "{} – {}",
                monday.format("%b %-d"),
                sunday.format("%b %-d, %Y")
            ));
            if monday < current && crate::widgets::small_button(ui, "This week").clicked() {
                monday = current;
            }
        });
        week.monday = (monday != current).then_some(monday);
        let selected = &self.learning.selected;
        if !week.requested.as_ref().is_some_and(|entry| {
            entry.monday == monday && entry.today == today && &entry.workspace == selected
        }) {
            let request = uuid::Uuid::new_v4().as_u128();
            week.requested = Some(WeekRequest {
                id: request,
                monday,
                today,
                workspace: selected.clone(),
            });
            week.result = self
                .worker
                .commands
                .send(Command::StudyWeek {
                    request,
                    workspace: (!selected.is_empty()).then(|| selected.clone()),
                    monday,
                })
                .err()
                .map(|_| Err("Workspace worker stopped".into()));
        }
        ui.add_space(10.);
        match &week.result {
            Some(Ok(stats)) => show_week(ui, monday, stats),
            Some(Err(error)) => {
                ui.label(error);
                if ui.button("Retry weekly review").clicked() {
                    week.invalidate();
                }
            }
            None => {
                ui.spinner();
            }
        }
    }
}

fn show_week(ui: &mut egui::Ui, monday: NaiveDate, stats: &StudyWeek) {
    let planned: i64 = stats.days.iter().map(|day| day.planned).sum();
    let completed: i64 = stats.days.iter().map(|day| day.completed).sum();
    let focused: i64 = stats.days.iter().map(|day| day.focus).sum();
    let reviews: i64 = stats.grades.iter().sum();
    let focus_color = ui.visuals().hyperlink_color;
    let plan_color = ui.visuals().weak_text_color();
    theme::card(ui, 12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{planned} min planned")).color(plan_color));
            ui.label(RichText::new(format!("{focused} min focused")).color(focus_color));
        });
        if planned > 0 || focused > 0 {
            week_bars(ui, monday, stats, plan_color, focus_color);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{completed} / {planned} planned minutes complete"));
            if stats.overdue > 0 {
                ui.label(
                    RichText::new(format!("{} overdue blocks", stats.overdue))
                        .color(ui.visuals().warn_fg_color),
                );
            }
        });
        ui.separator();
        if reviews == 0 {
            ui.label("No recall reviews this week");
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{reviews} recall reviews"));
                for (grade, count) in ["Again", "Hard", "Good", "Easy"]
                    .into_iter()
                    .zip(stats.grades)
                {
                    ui.label(format!("{grade} {count}"));
                }
            });
        }
    });
}

fn week_bars(
    ui: &mut egui::Ui,
    monday: NaiveDate,
    stats: &StudyWeek,
    plan: Color32,
    focus: Color32,
) {
    let max = stats
        .days
        .iter()
        .map(|day| day.planned.max(day.focus))
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 105.), egui::Sense::hover());
    let width = rect.width() / 7.;
    let base = rect.bottom() - 19.;
    ui.painter().hline(
        rect.x_range(),
        base,
        Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
    for (index, day) in stats.days.iter().enumerate() {
        let date = monday + Days::new(index as u64);
        let x = rect.left() + width * (index as f32 + 0.5);
        let bar = (width / 4.).min(18.);
        for (value, color, left) in [
            (day.planned, plan, x - bar - 2.),
            (day.focus, focus, x + 2.),
        ] {
            let height = (value as f32 / max).clamp(0., 1.) * 79.;
            if height > 0. {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(left, base - height),
                        egui::vec2(bar, height),
                    ),
                    2.,
                    color,
                );
            }
        }
        ui.painter().text(
            egui::pos2(x, rect.bottom()),
            Align2::CENTER_BOTTOM,
            date.format("%a").to_string(),
            FontId::proportional(12.),
            ui.visuals().text_color(),
        );
        let cell = egui::Rect::from_min_size(
            egui::pos2(x - width / 2., rect.top()),
            egui::vec2(width, rect.height()),
        );
        let description = format!(
            "{}\n{} min planned · {} marked complete · {} focused",
            date.format("%A, %b %-d"),
            day.planned,
            day.completed,
            day.focus
        );
        let response = ui.interact(
            cell,
            ui.id().with(date),
            egui::Sense::focusable_noninteractive(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), &description)
        });
        if response.has_focus() {
            ui.painter().rect_stroke(
                cell,
                2.,
                Stroke::new(1.0_f32, focus),
                egui::StrokeKind::Inside,
            );
        }
        response.on_hover_text(description);
    }
}
