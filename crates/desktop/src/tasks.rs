use crate::app::App;
use eframe::egui::{self, Color32, RichText};
use focusflow_application::{Command, Form, FormKind};
use focusflow_domain::{Task, TaskCategory};

#[derive(Default)]
pub struct Tasks {
    pub filter: Option<String>,
    pub category: TaskCategory,
    pub categories_open: bool,
    delete_task: Option<i64>,
    delete_category: Option<String>,
}

fn pick_category(
    ui: &mut egui::Ui,
    id: &str,
    selected: &mut Option<String>,
    categories: &[TaskCategory],
    empty: &str,
) {
    let name = categories
        .iter()
        .find(|category| Some(&category.id) == selected.as_ref())
        .map_or(empty, |category| category.name.as_str());
    egui::ComboBox::from_id_salt(id)
        .width(128.)
        .selected_text(name)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, None, empty);
            for category in categories {
                ui.selectable_value(selected, Some(category.id.clone()), &category.name);
            }
        });
}

impl App {
    pub fn reconcile_task_selection(&mut self) {
        for value in [&mut self.task_ui.filter, &mut self.task.category_id] {
            if value.as_ref().is_some_and(|id| {
                !self
                    .workspace
                    .task_categories
                    .iter()
                    .any(|category| &category.id == id)
            }) {
                *value = None;
            }
        }
    }

    pub fn task_category_filter(&mut self, ui: &mut egui::Ui) {
        pick_category(
            ui,
            "filter",
            &mut self.task_ui.filter,
            &self.workspace.task_categories,
            "All categories",
        );
    }

    pub fn visible_tasks(&self) -> impl Iterator<Item = &Task> {
        self.workspace.tasks.iter().filter(|task| {
            self.task_ui
                .filter
                .as_ref()
                .is_none_or(|id| task.category_id.as_ref() == Some(id))
        })
    }

    pub fn tasks(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tasks");
        ui.horizontal_wrapped(|ui| {
            self.task_category_filter(ui);
            if ui.button("Manage categories").clicked() {
                self.task_ui.categories_open = true;
            }
        });
        ui.add_space(8.);
        crate::theme::card(ui, 12).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.task.title)
                    .hint_text("Task title").desired_width(250.));
                ui.add(egui::TextEdit::singleline(&mut self.task.due_date)
                    .hint_text("Due YYYY-MM-DD").desired_width(155.))
                    .on_hover_text("Use a date or ISO timestamp. Recurring tasks need a due date to schedule their next occurrence.");
                pick_category(ui, "task-category", &mut self.task.category_id, &self.workspace.task_categories, "No category");
            });
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("priority")
                    .selected_text(&self.task.priority)
                    .show_ui(ui, |ui| {
                        for value in ["low", "medium", "high"] {
                            ui.selectable_value(&mut self.task.priority, value.into(), value);
                        }
                    });
                egui::ComboBox::from_id_salt("recurrence")
                    .selected_text(if self.task.repeat_type == "none" { "Does not repeat" } else { &self.task.repeat_type })
                    .show_ui(ui, |ui| {
                        for (value, label) in [
                            ("none", "Does not repeat"), ("daily", "Daily"), ("weekly", "Weekly"),
                            ("monthly", "Monthly"), ("yearly", "Yearly"),
                        ] {
                            ui.selectable_value(&mut self.task.repeat_type, value.into(), label);
                        }
                    });
                let button = if self.task.id == 0 { "Add task" } else { "Save task" };
                if ui.add_enabled(!self.pending_forms.contains(&FormKind::Task), egui::Button::new(button)).clicked() {
                    self.submit_form(Form::Task(self.task.clone()));
                }
                if self.task.id != 0 && ui.button("Cancel").clicked() {
                    self.task = Task::default();
                }
            });
            if self.task.repeat_type != "none" {
                recurrence_options(ui, &mut self.task);
            }
        });
        ui.add_space(10.);
        let mut edit = None;
        let mut delete = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for task in self.visible_tasks() {
                ui.push_id(("task", task.id), |ui| {
                    ui.horizontal(|ui| {
                        let mut completed = task.completed;
                        if ui
                            .checkbox(&mut completed, "")
                            .on_hover_text("Toggle task completion")
                            .changed()
                        {
                            self.send(Command::SetTaskCompleted {
                                id: task.id,
                                completed,
                            });
                        }
                        let title = RichText::new(&task.title);
                        let title = if task.completed {
                            title.strikethrough().weak()
                        } else {
                            title
                        };
                        let right = if ui.available_width() > 510. {
                            275.
                        } else {
                            53.
                        };
                        ui.add_sized(
                            [(ui.available_width() - right).max(40.), 30.],
                            egui::Label::new(title).halign(egui::Align::Min).truncate(),
                        )
                        .on_hover_text(&task.title);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.menu_button("⋯", |ui| {
                                if ui.button("Edit").clicked() {
                                    edit = Some(task.clone());
                                    ui.close();
                                }
                                if ui.button("Delete task…").clicked() {
                                    delete = Some(task.id);
                                    ui.close();
                                }
                            })
                            .response
                            .on_hover_text("Task actions");
                            if right > 53. {
                                if let Some(day) = task.due_day() {
                                    ui.label(RichText::new(day.to_string()).small().weak());
                                }
                                if let Some(category) =
                                    self.workspace.task_categories.iter().find(|category| {
                                        Some(&category.id) == task.category_id.as_ref()
                                    })
                                {
                                    let color = Color32::from_hex(&category.color)
                                        .unwrap_or(ui.visuals().weak_text_color());
                                    ui.colored_label(color, "●").on_hover_text(&category.name);
                                    ui.add(
                                        egui::Label::new(RichText::new(&category.name).small())
                                            .truncate(),
                                    );
                                }
                            }
                        });
                    });
                    ui.separator();
                });
            }
        });
        if let Some(task) = edit {
            self.task = task;
        }
        if delete.is_some() {
            self.task_ui.delete_task = delete;
        }
    }

    pub fn task_dialogs(&mut self, ctx: &egui::Context) {
        if self.task_ui.categories_open {
            self.category_dialog(ctx);
        }
        if let Some(id) = self.task_ui.delete_task {
            let title = self
                .workspace
                .tasks
                .iter()
                .find(|task| task.id == id)
                .map(|task| task.title.clone());
            if let Some(title) = title {
                egui::Window::new("Delete task?")
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label(title);
                        ui.horizontal(|ui| {
                            if ui.button("Cancel").clicked() {
                                self.task_ui.delete_task = None;
                            }
                            if ui.button("Delete").clicked() {
                                self.send(Command::DeleteTask(id));
                                self.task_ui.delete_task = None;
                                if self.task.id == id {
                                    self.task = Task::default();
                                }
                            }
                        });
                    });
            } else {
                self.task_ui.delete_task = None;
            }
        }
    }

    fn category_dialog(&mut self, ctx: &egui::Context) {
        let mut open = self.task_ui.categories_open;
        egui::Window::new("Task categories")
            .open(&mut open)
            .default_width(365.)
            .collapsible(false)
            .show(ctx, |ui| {
                let form = ui
                    .horizontal_wrapped(|ui| {
                        let category = &mut self.task_ui.category;
                        ui.add(
                            egui::TextEdit::singleline(&mut category.name)
                                .hint_text("Category name")
                                .desired_width(160.),
                        );
                        let mut color = Color32::from_hex(&category.color)
                            .unwrap_or(Color32::from_rgb(92, 168, 224));
                        if egui::color_picker::color_edit_button_srgba(
                            ui,
                            &mut color,
                            egui::color_picker::Alpha::Opaque,
                        )
                        .changed()
                        {
                            category.color =
                                format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
                        }
                        let label = if category.id.is_empty() {
                            "Add"
                        } else {
                            "Save"
                        };
                        if ui
                            .add_enabled(
                                !self.pending_forms.contains(&FormKind::TaskCategory),
                                egui::Button::new(label),
                            )
                            .clicked()
                        {
                            if category.color.is_empty() {
                                category.color = "#5ca8e0".into();
                            }
                            Some(Form::TaskCategory(category.clone()))
                        } else {
                            None
                        }
                    })
                    .inner;
                if let Some(form) = form {
                    self.submit_form(form);
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(230.)
                    .show(ui, |ui| {
                        for category in &self.workspace.task_categories {
                            ui.push_id(&category.id, |ui| {
                                ui.horizontal(|ui| {
                                    let color = Color32::from_hex(&category.color)
                                        .unwrap_or(ui.visuals().weak_text_color());
                                    ui.colored_label(color, "●");
                                    ui.label(&category.name);
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Remove…").clicked() {
                                                self.task_ui.delete_category =
                                                    Some(category.id.clone());
                                            }
                                            if ui.small_button("Edit").clicked() {
                                                self.task_ui.category = category.clone();
                                            }
                                        },
                                    );
                                });
                            });
                        }
                    });
                if let Some(id) = self.task_ui.delete_category.clone() {
                    ui.separator();
                    ui.label("Remove this category? Its tasks will become uncategorized.");
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.task_ui.delete_category = None;
                        }
                        if ui.button("Remove category").clicked() {
                            self.send(Command::DeleteTaskCategory(id.clone()));
                            self.task_ui.delete_category = None;
                            if self.task_ui.category.id == id {
                                self.task_ui.category = TaskCategory::default();
                            }
                        }
                    });
                }
            });
        self.task_ui.categories_open = open;
        if !open {
            self.task_ui.delete_category = None;
        }
    }
}

fn recurrence_options(ui: &mut egui::Ui, task: &mut Task) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Interval");
        ui.add(egui::DragValue::new(&mut task.repeat_interval).range(1..=u32::MAX));
        if task.repeat_type == "weekly" {
            for (day, label) in (0_u8..).zip(["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]) {
                let selected = task.repeat_days.contains(&day);
                if ui.selectable_label(selected, label).clicked() {
                    if selected {
                        task.repeat_days.retain(|value| *value != day);
                    } else {
                        task.repeat_days.push(day);
                    }
                }
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut limited = task.repeat_limit.is_some();
        if ui.checkbox(&mut limited, "Limit occurrences").changed() {
            task.repeat_limit = limited.then_some(5);
        }
        if let Some(limit) = &mut task.repeat_limit {
            ui.add(egui::DragValue::new(limit).range(1..=u32::MAX));
        }
        ui.add(
            egui::TextEdit::singleline(&mut task.repeat_end_date)
                .hint_text("Stop after YYYY-MM-DD")
                .desired_width(155.),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::App as _;
    use std::time::{Duration, Instant};

    #[test]
    fn quick_add_keeps_the_full_editor_draft_and_uses_the_current_category() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tasks.db");
        {
            let mut store = focusflow_storage::Store::open(&path).unwrap();
            store
                .save_task(&Task {
                    title: "Existing".into(),
                    ..Default::default()
                })
                .unwrap();
        }
        let ctx = egui::Context::default();
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), path);
        let mut frame = eframe::Frame::_new_kittest();
        let mut wait_for = |app: &mut App, done: fn(&App) -> bool| {
            let started = Instant::now();
            while !done(app) {
                assert!(
                    started.elapsed() < Duration::from_secs(5),
                    "task worker did not respond"
                );
                let _ = ctx.run(egui::RawInput::default(), |ctx| app.update(ctx, &mut frame));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait_for(&mut app, |app| app.ready && !app.workspace.tasks.is_empty());
        let existing_id = app.workspace.tasks[0].id;
        app.task = app.workspace.tasks[0].clone();
        app.task.title = "Unsaved changes in Tasks".into();
        app.task_ui.filter = Some("cat-study".into());
        app.dashboard.quick_task = "Read paper".into();
        app.submit_quick_task();
        wait_for(&mut app, |app| app.pending_forms.is_empty());
        assert_eq!(app.task.id, existing_id);
        assert_eq!(app.task.title, "Unsaved changes in Tasks");
        assert!(app.dashboard.quick_task.is_empty());
        assert_eq!(app.workspace.tasks.len(), 2);
        let mut visible = app.visible_tasks();
        assert_eq!(visible.next().unwrap().title, "Read paper");
        assert!(visible.next().is_none());
        assert!(
            app.workspace
                .tasks
                .iter()
                .any(|task| task.id == existing_id && task.title == "Existing")
        );
    }
}
