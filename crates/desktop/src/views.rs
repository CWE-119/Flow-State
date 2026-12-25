use crate::app::{App, Background};
use eframe::egui::{self, RichText};
use flowstate_application::Command;
use flowstate_domain::*;
use std::thread;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SettingsSection {
    #[default]
    Appearance,
    Notes,
    Editor,
    Ai,
    Calendars,
    Audio,
    Updates,
}

/// A titled card on a page of several.
fn section(ui: &mut egui::Ui, title: &str, blurb: &str, add: impl FnOnce(&mut egui::Ui)) {
    crate::theme::card(ui, 16).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).strong().size(16.));
        if !blurb.is_empty() {
            ui.label(RichText::new(blurb).small().weak());
        }
        ui.add_space(6.);
        add(ui);
    });
    ui.add_space(8.);
}

impl App {
    pub fn study(&mut self, ui: &mut egui::Ui) {
        if !self.plugin_enabled(FeaturePlugin::LearningIntelligence) {
            ui.heading("Learning intelligence");
            ui.label(
                RichText::new(
                    "The Learning Intelligence plugin is currently disabled for this workspace.",
                )
                .weak(),
            );
            if ui.button("Enable Learning Intelligence plugin").clicked() {
                self.feature_plugins
                    .set_enabled(FeaturePlugin::LearningIntelligence, true);
                self.save_feature_plugins();
            }
            return;
        }
        self.study_subtabs(ui);
        egui::ScrollArea::vertical()
            .id_salt("study-page")
            .auto_shrink([false, false])
            .show(ui, |ui| match self.intelligence.tab {
                crate::intelligence::StudySubTab::Recall => {
                    self.recall(ui);
                    let cards: Vec<Card> = self
                        .workspace
                        .cards
                        .iter()
                        .filter(|card| {
                            self.learning
                                .recall_workspace
                                .as_ref()
                                .is_none_or(|workspace| {
                                    card.workspace_id.as_ref() == Some(workspace)
                                })
                        })
                        .cloned()
                        .collect();
                    self.practice(ui, cards);
                }
                crate::intelligence::StudySubTab::QuestionBank => self.question_bank_view(ui),
                crate::intelligence::StudySubTab::ConceptMastery => self.concept_mastery_view(ui),
                crate::intelligence::StudySubTab::MistakeJournal => self.mistake_journal_view(ui),
                crate::intelligence::StudySubTab::PrerequisiteGraph => {
                    self.prerequisite_graph_view(ui)
                }
            });
    }

    fn recall(&mut self, ui: &mut egui::Ui) {
        ui.heading("Active recall");
        ui.label(
            RichText::new("Practice remembering, not just rereading.")
                .color(ui.visuals().weak_text_color()),
        );
        ui.horizontal_wrapped(|ui| {
            let before = self.learning.recall_workspace.clone();
            crate::learning::pick_workspace(
                ui,
                "recall-filter",
                &mut self.learning.recall_workspace,
                &self.workspace.projects,
                "All workspaces",
            );
            if before != self.learning.recall_workspace {
                self.reveal_card = false;
            }
            if ui
                .selectable_label(self.learning.manage_cards, "Manage cards")
                .clicked()
            {
                self.learning.manage_cards = !self.learning.manage_cards;
            }
        });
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
                crate::learning::pick_workspace(
                    ui,
                    "new-card-workspace",
                    &mut self.learning.card_workspace,
                    &self.workspace.projects,
                    "No workspace",
                );
                if ui.button("Create card").clicked() {
                    self.submit_form(flowstate_application::Form::RecallCard(Card {
                        question: self.question.clone(),
                        answer: self.answer.clone(),
                        note_id: if self.has_editor && self.editor.id != 0 {
                            Some(self.editor.id)
                        } else {
                            None
                        },
                        workspace_id: self.learning.card_workspace.clone(),
                        ..Default::default()
                    }));
                }
            });
        ui.add_space(20.);
        let now = chrono::Utc::now();
        let mut total = 0;
        let mut due = 0;
        let mut next = None;
        for card in self.workspace.cards.iter().filter(|card| {
            self.learning
                .recall_workspace
                .as_ref()
                .is_none_or(|workspace| card.workspace_id.as_ref() == Some(workspace))
        }) {
            total += 1;
            if card.is_due(now) {
                due += 1;
                next.get_or_insert(card);
            }
        }
        ui.label(
            RichText::new(format!("{due} due  ·  {total} total cards"))
                .color(ui.visuals().hyperlink_color),
        );
        if let Some(card) = next.cloned() {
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
        ui.add_space(10.);
        egui::ScrollArea::vertical()
            .id_salt("sharing-page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(980.));
                section(
                    ui,
                    "Share notes",
                    "Bundles contain selected note text, tags, and annotations. External images remain URLs. Credentials are excluded. Duplicate titles stop the import without partial writes.",
                    |ui| self.share_notes(ui),
                );
                section(
                    ui,
                    "Encrypted backups & sync",
                    "Snapshots on this device, portable files, and a private GitHub repository when you ask for one.",
                    |ui| self.backups(ui),
                );
                section(
                    ui,
                    "Whole workspace",
                    "Full database backups preserve all tables, including data from the existing app. Keep backups private.",
                    |ui| self.database_backups(ui),
                );
                section(ui, "Recent changes", "", |ui| {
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
                });
            });
    }

    fn share_notes(&mut self, ui: &mut egui::Ui) {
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
                    .set_file_name("workspace.flowstate.json")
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
                    "flowstate-export-{}",
                    chrono::Utc::now().format("%Y%m%d-%H%M%S")
                ));
                self.send(Command::ExportMarkdown {
                    ids: self.selected_shares.iter().copied().collect(),
                    path,
                });
            }
            if ui.button("Import share bundle").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Flow State share", &["json"])
                    .pick_file()
            {
                self.send(Command::ImportBundle(path));
            }
            ui.menu_button("Import Markdown", |ui| {
                if ui.button("Choose files…").clicked() {
                    ui.close();
                    if let Some(paths) = rfd::FileDialog::new()
                        .add_filter("Markdown", &["md", "markdown", "json"])
                        .pick_files()
                    {
                        self.send(Command::ImportMarkdown(paths));
                    }
                }
                if ui.button("Choose vault folder…").clicked() {
                    ui.close();
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        self.send(Command::ImportMarkdown(vec![path]));
                    }
                }
            });
        });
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
    }

    fn database_backups(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Create verified backup").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name(format!(
                        "flowstate-{}.db",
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
                    .set_file_name("flowstate-native.db")
                    .save_file()
            {
                let tx = self.background_tx.clone();
                let ctx = ui.ctx().clone();
                thread::spawn(move || {
                    let result = flowstate_storage::migrate_copy(&source, &destination)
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
    }

    pub fn plugin_view(&mut self, ui: &mut egui::Ui) {
        ui.heading("Plugins");
        ui.label(
            RichText::new(
                "Enable only the heavy modules you use, or load sandboxed WebAssembly extensions.",
            )
            .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(6.);

        egui::ScrollArea::vertical()
            .id_salt("plugins-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!(
                        "Built-in Feature Plugins ({}/{})",
                        self.feature_plugins.enabled_count(),
                        FeaturePlugin::ALL.len()
                    ));
                    ui.separator();
                    ui.label(RichText::new("Presets:").small().weak());
                    for preset in PluginPreset::ALL {
                        if crate::widgets::small_button(ui, preset.label())
                            .on_hover_text(preset.description())
                            .clicked()
                        {
                            self.feature_plugins.apply_preset(preset);
                            self.save_feature_plugins();
                            self.info(format!("Applied plugin preset: {}", preset.label()));
                        }
                    }
                });
                ui.label(
                    RichText::new(
                        "Core Markdown, LaTeX, Explorer, lifecycle states, tasks, and local storage \
                         stay lightweight and always on. Disabling heavy modules stops their \
                         renderers, background indexing, and toolbar clutter.",
                    )
                    .small()
                    .color(ui.visuals().weak_text_color()),
                );
                ui.add_space(6.);

                let mut changed = false;
                for plugin in FeaturePlugin::ALL {
                    let mut enabled = self.feature_plugins.is_enabled(plugin);
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut enabled, "").changed() {
                                    self.feature_plugins.set_enabled(plugin, enabled);
                                    changed = true;
                                }
                                ui.vertical(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.strong(plugin.name());
                                        ui.label(RichText::new(plugin.phase()).small().weak());
                                        let weight_color = match plugin.weight() {
                                            PluginWeight::Heavy => ui.visuals().warn_fg_color,
                                            PluginWeight::Medium => ui.visuals().hyperlink_color,
                                            PluginWeight::Light => ui.visuals().weak_text_color(),
                                        };
                                        ui.label(
                                            RichText::new(format!("[{}]", plugin.weight().label()))
                                                .small()
                                                .color(weight_color),
                                        );
                                    });
                                    ui.label(
                                        RichText::new(plugin.description())
                                            .small()
                                            .color(ui.visuals().weak_text_color()),
                                    );
                                });
                            });
                        });
                    ui.add_space(4.);
                }
                if changed {
                    self.save_feature_plugins();
                }

                ui.add_space(10.);
                ui.separator();
                ui.add_space(6.);
                ui.strong("Sandboxed WebAssembly Text Plugins");
                ui.label(
                    RichText::new(
                        "External text-transform plugins run in a WebAssembly sandbox. They \
                         receive only the text you select below, with no disk, network, or \
                         credential access.",
                    )
                    .small()
                    .color(ui.visuals().weak_text_color()),
                );
                if ui.button("Add plugin manifest").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Plugin manifest", &["json"])
                        .pick_file()
                {
                    match flowstate_plugins::Plugin::load(&path) {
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
                                    let result =
                                        plugin.transform(&input).map_err(|e| e.to_string());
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
            });
    }
    fn save_plugin_paths(&self) {
        if let Ok(value) = serde_json::to_string(&self.plugin_paths) {
            self.send(Command::SetSetting {
                key: "plugin.paths".into(),
                value,
            });
        }
    }
}
