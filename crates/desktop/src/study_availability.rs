use crate::app::App;
use chrono::NaiveDate;
use eframe::egui::{self, RichText};
use flowstate_application::{Form, FormKind};
use flowstate_domain::{
    local_day,
    study::{StudyAvailability, StudyStep},
};
use std::collections::HashMap;

#[derive(Default)]
pub struct AvailabilityEditor {
    draft: Option<AvailabilityDraft>,
    date: String,
    minutes: u16,
    error: Option<String>,
}

struct AvailabilityDraft {
    expected: StudyAvailability,
    value: StudyAvailability,
}

impl App {
    pub fn study_availability_controls(&mut self, ui: &mut egui::Ui) {
        let saved = &self.workspace.study_availability;
        let editor = &mut self.learning.availability;
        if editor
            .draft
            .as_ref()
            .is_some_and(|draft| draft.value == *saved || draft.value == draft.expected)
        {
            editor.draft = None;
        }

        let heading = if saved.enabled {
            "Availability · weekly limits"
        } else {
            "Availability"
        };
        let pending = self.pending_forms.contains(&FormKind::StudyAvailability);
        let mut form = None;
        egui::CollapsingHeader::new(heading)
            .id_salt("study-availability")
            .show(ui, |ui| {
                ui.add_enabled_ui(!pending, |ui| {
                    let mut draft = editor.draft.take().unwrap_or_else(|| AvailabilityDraft {
                        expected: saved.clone(),
                        value: saved.clone(),
                    });
                    let conflict = draft.expected != *saved;
                    if conflict {
                        ui.label(
                            RichText::new("Saved availability has changed.")
                                .color(ui.visuals().warn_fg_color),
                        );
                    }
                    ui.add_enabled_ui(!conflict, |ui| {
                        ui.checkbox(&mut draft.value.enabled, "Use weekly availability");
                        if draft.value.enabled {
                            ui.label("Set a day to 0 minutes to leave it free.");
                            ui.horizontal_wrapped(|ui| {
                                for (name, minutes) in
                                    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                                        .into_iter()
                                        .zip(&mut draft.value.weekdays)
                                {
                                    ui.vertical(|ui| {
                                        ui.label(name);
                                        ui.add(egui::DragValue::new(minutes).range(0..=480))
                                            .on_hover_text(format!("Minutes available on {name}"));
                                    });
                                }
                            });
                            date_overrides(
                                ui,
                                &mut draft.value,
                                &mut editor.date,
                                &mut editor.minutes,
                                &mut editor.error,
                            );
                        }
                    });
                    if draft.value != *saved {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(!conflict, egui::Button::new("Save availability"))
                                .clicked()
                            {
                                form = Some(Form::StudyAvailability {
                                    expected: draft.expected.clone(),
                                    value: draft.value.clone(),
                                });
                            }
                            if ui.button("Discard changes").clicked() {
                                draft.value = saved.clone();
                                editor.error = None;
                            }
                        });
                        if !conflict {
                            ui.small("Study planning uses the saved limits.");
                        }
                    }
                    editor.draft = (draft.value != *saved).then_some(draft);
                });
            });
        if let Some(form) = form {
            self.submit_form(form);
        }
    }
}

fn date_overrides(
    ui: &mut egui::Ui,
    availability: &mut StudyAvailability,
    date: &mut String,
    minutes: &mut u16,
    error: &mut Option<String>,
) {
    ui.collapsing("Date overrides", |ui| {
        ui.horizontal_wrapped(|ui| {
            let date_input = ui.add(
                crate::widgets::field(date)
                    .hint_text("YYYY-MM-DD")
                    .desired_width(112.),
            );
            ui.add(egui::DragValue::new(minutes).range(0..=480).suffix(" min"));
            if ui.button("Add or update date").clicked()
                || (date_input.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter)))
            {
                match NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d") {
                    Ok(day) => {
                        availability.overrides.insert(day, *minutes);
                        date.clear();
                        *error = None;
                    }
                    Err(_) => *error = Some("Use YYYY-MM-DD for the override date.".into()),
                }
            }
        });
        if let Some(error) = error {
            ui.colored_label(ui.visuals().error_fg_color, error.as_str());
        }
        let mut remove = None;
        egui::ScrollArea::vertical()
            .id_salt("study-date-overrides")
            .max_height(158.)
            .show_rows(
                ui,
                ui.spacing().interact_size.y,
                availability.overrides.len(),
                |ui, rows| {
                    for (day, minutes) in availability
                        .overrides
                        .iter_mut()
                        .skip(rows.start)
                        .take(rows.len())
                    {
                        ui.push_id(*day, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(day.format("%a, %b %-d, %Y").to_string());
                                ui.add(egui::DragValue::new(minutes).range(0..=480).suffix(" min"));
                                if crate::widgets::small_button(ui, "Remove").clicked() {
                                    remove = Some(*day);
                                }
                            });
                        });
                    }
                },
            );
        if let Some(day) = remove {
            availability.overrides.remove(&day);
        }
    });
}

pub fn overbooked_dates(
    steps: &[StudyStep],
    availability: &StudyAvailability,
) -> HashMap<NaiveDate, (i64, i64)> {
    if !availability.enabled {
        return HashMap::new();
    }
    let mut workload = HashMap::new();
    for step in steps.iter().filter(|step| !step.completed) {
        if let Some(day) = local_day(&step.date) {
            let (booked, _) = workload
                .entry(day)
                .or_insert_with(|| (0_i64, availability.budget_on(day, 0)));
            *booked = booked.saturating_add(step.minutes.max(0));
        }
    }
    workload.retain(|_, (used, limit)| used > limit);
    workload
}
