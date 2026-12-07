use crate::app::{App, Background};
use eframe::egui::{self, Color32, RichText};
use focusflow_application::Command;
use focusflow_domain::*;
use std::thread;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SettingsSection {
    #[default]
    Appearance,
    Ai,
    Calendars,
    Audio,
}

impl App {
    pub fn tasks(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tasks");
        ui.label(
            RichText::new("Plan the next step. Keep the list manageable.")
                .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(12.);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.task.title)
                    .hint_text("What needs doing?")
                    .desired_width(280.),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.task.due_date)
                    .hint_text("YYYY-MM-DD")
                    .desired_width(120.),
            );
            egui::ComboBox::from_id_salt("priority")
                .selected_text(&self.task.priority)
                .show_ui(ui, |ui| {
                    for p in ["low", "medium", "high"] {
                        ui.selectable_value(&mut self.task.priority, p.into(), p);
                    }
                });
            egui::ComboBox::from_id_salt("recurrence")
                .selected_text(&self.task.repeat_type)
                .show_ui(ui, |ui| {
                    for p in ["none", "daily", "weekly", "monthly"] {
                        ui.selectable_value(&mut self.task.repeat_type, p.into(), p);
                    }
                });
            if ui
                .button(if self.task.id == 0 {
                    "Add task"
                } else {
                    "Save task"
                })
                .clicked()
            {
                self.submit_form(focusflow_application::Form::Task(self.task.clone()));
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for mut task in self.workspace.tasks.clone() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut task.completed, "").changed() {
                            self.send(Command::SaveTask(task.clone()));
                        }
                        ui.label(if task.completed {
                            RichText::new(&task.title)
                                .strikethrough()
                                .color(ui.visuals().weak_text_color())
                        } else {
                            RichText::new(&task.title)
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Edit").clicked() {
                                self.task = task.clone();
                            }
                            ui.label(
                                RichText::new(&task.due_date)
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            );
                            ui.label(RichText::new(&task.priority).small().color(
                                if task.priority == "high" {
                                    Color32::LIGHT_RED
                                } else {
                                    ui.visuals().hyperlink_color
                                },
                            ));
                        });
                    });
                });
            }
        });
    }
    pub fn study(&mut self, ui: &mut egui::Ui) {
        ui.heading("Active recall");
        ui.label(
            RichText::new("Practice remembering, not just rereading.")
                .color(ui.visuals().weak_text_color()),
        );
        let open = std::mem::take(&mut self.open_recall_form).then_some(true);
        egui::CollapsingHeader::new("Create a recall card")
            .open(open)
            .show(ui, |ui| {
                if self.has_editor && self.editor.id != 0 {
                    ui.label(
                        RichText::new(format!("Source: {}", self.editor.title))
                            .small()
                            .weak(),
                    );
                }
                ui.add(
                    egui::TextEdit::multiline(&mut self.question)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text("Question"),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut self.answer)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("Answer"),
                );
                if ui.button("Create card").clicked() {
                    self.submit_form(focusflow_application::Form::Card {
                        question: self.question.clone(),
                        answer: self.answer.clone(),
                        note_id: if self.has_editor && self.editor.id != 0 {
                            Some(self.editor.id)
                        } else {
                            None
                        },
                    });
                }
            });
        ui.add_space(20.);
        let now = chrono::Utc::now();
        let due: Vec<_> = self
            .workspace
            .cards
            .iter()
            .filter(|c| {
                chrono::DateTime::parse_from_rfc3339(&c.due_at)
                    .map(|d| d <= now)
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        ui.label(
            RichText::new(format!(
                "{} due  ·  {} total cards",
                due.len(),
                self.workspace.cards.len()
            ))
            .color(ui.visuals().hyperlink_color),
        );
        if let Some(card) = due.first() {
            egui::Frame::group(ui.style())
                .inner_margin(24.)
                .show(ui, |ui| {
                    ui.heading(&card.question);
                    ui.add_space(24.);
                    if self.reveal_card {
                        crate::notes::markdown(ui, &card.answer);
                        ui.add_space(24.);
                        ui.horizontal(|ui| {
                            for (label, grade) in [
                                ("Again", Grade::Again),
                                ("Hard", Grade::Hard),
                                ("Good", Grade::Good),
                                ("Easy", Grade::Easy),
                            ] {
                                if ui.button(label).clicked() {
                                    self.send(Command::ReviewCard {
                                        id: card.id.clone(),
                                        revision: card.revision,
                                        grade,
                                    });
                                    self.reveal_card = false;
                                }
                            }
                        });
                    } else if ui.button("Reveal answer").clicked() {
                        self.reveal_card = true;
                    }
                });
        } else {
            ui.add_space(40.);
            ui.heading("You're caught up.");
            ui.label("Your next review will appear here when it is due.");
        }
    }
    pub fn sharing(&mut self, ui: &mut egui::Ui) {
        ui.heading("Share & backups");
        ui.label(
            RichText::new("Take your work with you. Choose exactly what to share.")
                .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(12.);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Select all notes").clicked() {
                self.selected_shares = self.workspace.notes.iter().map(|n| n.id).collect();
            }
            if ui.button("Clear selection").clicked() {
                self.selected_shares.clear();
            }
            if ui
                .add_enabled(
                    !self.selected_shares.is_empty(),
                    egui::Button::new("Export share bundle"),
                )
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("workspace.focusflow.json")
                    .save_file()
            {
                self.send(Command::ExportBundle {
                    ids: self.selected_shares.iter().copied().collect(),
                    path,
                });
            }
            if ui
                .add_enabled(
                    !self.selected_shares.is_empty(),
                    egui::Button::new("Export Markdown"),
                )
                .clicked()
                && let Some(parent) = rfd::FileDialog::new().pick_folder()
            {
                let path = parent.join(format!(
                    "focusflow-export-{}",
                    chrono::Utc::now().format("%Y%m%d-%H%M%S")
                ));
                self.send(Command::ExportMarkdown {
                    ids: self.selected_shares.iter().copied().collect(),
                    path,
                });
            }
            if ui.button("Import share bundle").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("FocusFlow share", &["json"])
                    .pick_file()
            {
                self.send(Command::ImportBundle(path));
            }
        });
        ui.label(RichText::new("Bundles contain selected note text, tags, and annotations. External images remain URLs. Credentials are excluded. Duplicate titles stop the import without partial writes.").small().color(ui.visuals().weak_text_color()));
        egui::ScrollArea::vertical()
            .max_height(240.)
            .show(ui, |ui| {
                for note in &self.workspace.notes {
                    let mut selected = self.selected_shares.contains(&note.id);
                    if ui.checkbox(&mut selected, &note.title).changed() {
                        if selected {
                            self.selected_shares.insert(note.id);
                        } else {
                            self.selected_shares.remove(&note.id);
                        }
                    }
                }
            });
        ui.separator();
        ui.heading("Protect your workspace");
        ui.label("Full database backups preserve all tables, including data from the existing app. Keep backups private.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Create verified backup").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!(
                        "focusflow-{}.db",
                        chrono::Utc::now().format("%Y%m%d-%H%M%S")
                    ))
                    .save_file()
            {
                self.send(Command::Backup(path));
            }
            if ui.button("Migrate / restore to a new workspace").clicked()
                && let Some(source) = rfd::FileDialog::new()
                    .add_filter("Workspace database", &["db", "sqlite", "sqlite3"])
                    .pick_file()
                && let Some(destination) = rfd::FileDialog::new()
                    .set_file_name("focusflow-native.db")
                    .save_file()
            {
                let tx = self.background_tx.clone();
                let ctx = ui.ctx().clone();
                thread::spawn(move || {
                    let result = focusflow_storage::migrate_copy(&source, &destination)
                        .map(|r| {
                            format!(
                                "Verified workspace ready: {}. Use Open workspace to open it.",
                                r.destination.display()
                            )
                        })
                        .map_err(|e| e.to_string());
                    let _ = tx.send(Background::Migration(result));
                    ctx.request_repaint();
                });
            }
            if ui.button("Open workspace").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Native database", &["db", "sqlite"])
                    .pick_file()
            {
                match std::env::current_exe().and_then(|exe| {
                    std::process::Command::new(exe)
                        .arg("--db")
                        .arg(path)
                        .spawn()
                }) {
                    Ok(_) => self.info("Opened workspace in a new window"),
                    Err(e) => self.fail(e.to_string()),
                }
            }
        });
        ui.add_space(16.);
        ui.heading("Recent changes");
        if ui.button("Refresh history").clicked() {
            self.send(Command::Changes);
        }
        egui::ScrollArea::vertical()
            .id_salt("change_history")
            .max_height(220.)
            .show(ui, |ui| {
                for change in &self.changes {
                    ui.label(format!(
                        "{} · {} {} · {}",
                        change.at, change.entity, change.entity_id, change.action
                    ));
                }
            });
    }
    pub fn plugin_view(&mut self, ui: &mut egui::Ui) {
        ui.heading("Plugins");
        ui.label(
            RichText::new("Small extensions. Explicit input. Reviewable output.")
                .color(ui.visuals().weak_text_color()),
        );
        ui.label("Text-transform plugins run in a WebAssembly sandbox. They receive only the text you select below, with no disk, network, or credential access.");
        if ui.button("Add plugin manifest").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Plugin manifest", &["json"])
                .pick_file()
        {
            match focusflow_plugins::Plugin::load(&path) {
                Ok(plugin) => {
                    if !self.plugin_paths.contains(&path) {
                        self.plugin_paths.push(path);
                        self.plugins.push(plugin);
                        self.save_plugin_paths();
                    }
                }
                Err(e) => self.fail(e.to_string()),
            }
        }
        for (i, p) in self.plugins.clone().iter().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.heading(&p.manifest.name);
                ui.label(&p.manifest.description);
                ui.label(
                    RichText::new(format!(
                        "v{} · API {} · selected-text",
                        p.manifest.version, p.manifest.api_version
                    ))
                    .small()
                    .color(ui.visuals().weak_text_color()),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.plugin_busy && self.has_editor,
                            egui::Button::new("Run on current note → preview"),
                        )
                        .clicked()
                    {
                        let plugin = p.clone();
                        let input = self.editor.content.clone();
                        let tx = self.background_tx.clone();
                        let ctx = ui.ctx().clone();
                        self.plugin_busy = true;
                        self.plugin_output.clear();
                        thread::spawn(move || {
                            let result = plugin.transform(&input).map_err(|e| e.to_string());
                            let _ = tx.send(Background::Plugin(result));
                            ctx.request_repaint();
                        });
                    }
                    if ui.button("Remove").clicked() {
                        self.plugin_paths.remove(i);
                        self.reload_plugins();
                        self.save_plugin_paths();
                    }
                });
            });
        }
        if self.plugin_busy {
            ui.spinner();
        }
        if !self.plugin_output.is_empty() {
            ui.separator();
            ui.heading("Preview output");
            ui.horizontal(|ui| {
                if ui.button("Copy output").clicked() {
                    ui.ctx().copy_text(self.plugin_output.clone());
                }
                if ui
                    .add_enabled(
                        self.can_replace_editor() && !self.saving,
                        egui::Button::new("Create note from output"),
                    )
                    .clicked()
                {
                    self.open_note(0);
                    self.editor.title = "Plugin output".into();
                    self.editor.content = self.plugin_output.clone();
                    self.changed();
                }
            });
            egui::ScrollArea::both().show(ui, |ui| {
                ui.monospace(&self.plugin_output);
            });
        }
    }
    fn save_plugin_paths(&self) {
        if let Ok(value) = serde_json::to_string(&self.plugin_paths) {
            self.send(Command::SetSetting {
                key: "plugin.paths".into(),
                value,
            });
        }
    }
    pub fn settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Settings");
        ui.horizontal_wrapped(|ui| {
            for (section, label) in [
                (SettingsSection::Appearance, "Appearance"),
                (SettingsSection::Ai, "AI connections"),
                (SettingsSection::Calendars, "Calendars"),
                (SettingsSection::Audio, "Audio"),
            ] {
                ui.selectable_value(&mut self.settings_section, section, label);
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(12.);
            match self.settings_section {
                SettingsSection::Appearance => {
                    crate::theme::card(ui, 16).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| { ui.label("Theme"); self.theme_menu(ui); });
                        ui.horizontal(|ui| {
                            ui.label("Editor font size");
                            ui.add(egui::Slider::new(&mut self.font_size, 12.0..=26.0));
                        });
                        ui.add_space(8.);
                        ui.strong("Workspace database");
                        ui.label(RichText::new(self.path.display().to_string()).small().weak());
                    });
                    ui.add_space(10.);
                    ui.collapsing("Keyboard shortcuts", |ui| {
                        for (key, action) in [("Ctrl/Cmd+N", "New note"), ("Ctrl/Cmd+S", "Save"), ("Ctrl/Cmd+E", "Focus editor"), ("Ctrl/Cmd+K", "Commands"),
                            ("Ctrl/Cmd+P", "Open note"),
                            ("Ctrl/Cmd+B", "Toggle Explorer"), ("Ctrl/Cmd+J", "Assistant"), ("Ctrl/Cmd+Shift+B", "Canvas")] {
                            ui.horizontal(|ui| { ui.monospace(key); ui.label(action); });
                        }
                    });
                }
                SettingsSection::Ai => self.provider_settings(ui),
                SettingsSection::Calendars => self.connection_settings(ui),
                SettingsSection::Audio => {
                    ui.heading("Audio input");
                    if ui.button("Find audio devices").clicked() { self.audio.refresh(); }
                    egui::ComboBox::from_id_salt("audio_device").selected_text(self.audio.devices.get(self.audio.selected).map(String::as_str).unwrap_or("Default input")).show_ui(ui, |ui| {
                        for (index, name) in self.audio.devices.iter().enumerate() {
                            ui.selectable_value(&mut self.audio.selected, index, name);
                        }
                    });
                    ui.label("The dashboard visualizer starts capturing audio when you press Play. Samples stay on this device.");
                }
            }
        });
    }
}
