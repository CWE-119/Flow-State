use crate::app::{App, Page};
use eframe::egui::{self, RichText};
use flowstate_application::Command;
use flowstate_domain::*;
impl App {
    pub fn note_actions(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = ui.checkbox(&mut self.editor.pinned, "Pin note").changed();
        changed |= ui
            .checkbox(&mut self.editor.important, "Mark important")
            .changed();
        ui.menu_button(format!("Lifecycle: {}", self.editor.stage.label()), |ui| {
            for stage in KnowledgeStage::ALL {
                if ui
                    .selectable_value(&mut self.editor.stage, stage, stage.label())
                    .on_hover_text(stage.description())
                    .changed()
                {
                    changed = true;
                    ui.close();
                }
            }
        });
        ui.menu_button(format!("Lifecycle: {}", self.editor.stage.label()), |ui| {
            for stage in KnowledgeStage::ALL {
                if ui
                    .selectable_value(&mut self.editor.stage, stage, stage.label())
                    .on_hover_text(stage.description())
                    .changed()
                {
                    changed = true;
                    ui.close();
                }
            }
        });
        changed |= ui
            .add(
                crate::widgets::field(&mut self.editor.tags)
                    .hint_text("Tags, separated by commas")
                    .desired_width(220.),
            )
            .changed();
        let destination = self.explorer.folder_path(self.editor.folder_id);
        egui::ComboBox::from_id_salt("move-note-folder")
            .selected_text(if destination.is_empty() {
                "Move to folder".into()
            } else {
                destination
            })
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut self.editor.folder_id, None, "Workspace root")
                    .changed();
                for folder in &self.workspace.folders {
                    let path = self.explorer.folder_path(Some(folder.id));
                    changed |= ui
                        .selectable_value(&mut self.editor.folder_id, Some(folder.id), path)
                        .changed();
                }
            });
        ui.separator();
        if ui.button("New from template").clicked() {
            self.reader.templates = true;
            ui.close();
        }
        if self.plugin_enabled(FeaturePlugin::AiAssistant)
            && ui.button("Capture handwriting").clicked()
        {
            self.handwriting.open = true;
            ui.close();
        }
        if self.plugin_enabled(FeaturePlugin::TechnicalDiagrams)
            && ui.button("Insert CircuiTikZ diagram").clicked()
        {
            self.insert_circuitikz_diagram();
            ui.close();
        }
        if self.plugin_enabled(FeaturePlugin::AcademicLinter)
            && ui
                .button(if self.linter.open {
                    "Hide Problems panel"
                } else {
                    "Show Problems panel"
                })
                .clicked()
        {
            self.toggle_problems_panel();
            ui.close();
        }
        if self.plugin_enabled(FeaturePlugin::LearningIntelligence)
            && ui
                .add_enabled(self.editor.id != 0, egui::Button::new("Create recall card"))
                .clicked()
        {
            if self.answer.is_empty() && self.assistant.selection.len() <= 12_000 {
                self.answer = self.assistant.selection.clone();
            }
            self.open_recall_form = true;
            self.page = Page::Study;
            ui.close();
        }
        if ui.button("Copy Markdown").clicked() {
            ui.ctx().copy_text(self.editor.content.clone());
            ui.close();
        }
        ui.menu_button("Export", |ui| self.export_menu(ui));
        ui.menu_button("Paper", |ui| {
            for (paper, label, key) in crate::reader::Paper::ALL {
                if ui
                    .selectable_value(&mut self.reader.paper, paper, label)
                    .changed()
                {
                    self.send(Command::SetSetting {
                        key: "ui.note.paper".into(),
                        value: key.into(),
                    });
                    ui.close();
                }
            }
        });
        let mut highlight = !self.reader.plain_headings;
        if ui
            .checkbox(&mut highlight, "Highlight headings & bullets")
            .changed()
        {
            self.toggle_highlight();
        }
        ui.menu_button("Focus timer", |ui| {
            if ui
                .button(if self.timer_started.is_some() {
                    "Pause"
                } else {
                    "Start / resume"
                })
                .clicked()
            {
                self.toggle_timer();
                ui.close();
            }
            if ui
                .add_enabled(
                    self.timer_seconds() > 0,
                    egui::Button::new("Save focus session"),
                )
                .clicked()
            {
                self.save_timer();
                ui.close();
            }
        });
        if ui
            .add_enabled(
                self.editor.id != 0,
                egui::Button::new(if self.annotations.editing {
                    "Finish annotating"
                } else {
                    "Annotate preview"
                }),
            )
            .clicked()
        {
            self.annotations.editing = !self.annotations.editing;
            ui.close();
        }
        let selected = !self.assistant.selection.is_empty();
        if self.plugin_enabled(FeaturePlugin::AiAssistant)
            && ui
                .button(if selected {
                    "Ask AI about selection"
                } else {
                    "Ask AI about note"
                })
                .clicked()
        {
            self.assistant.scope = if selected {
                crate::assistant::Scope::Selection
            } else {
                crate::assistant::Scope::Note
            };
            self.assistant.open = true;
            ui.close();
        }
        if ui
            .add_enabled(self.editor.id != 0, egui::Button::new("Revision history"))
            .clicked()
        {
            self.send(Command::Versions(self.editor.id));
            ui.close();
        }
        if ui
            .add_enabled(
                !self.dirty() && !self.saving && self.editor.id != 0,
                egui::Button::new(
                    RichText::new("Move to Trash…").color(ui.visuals().error_fg_color),
                ),
            )
            .clicked()
        {
            self.explorer.delete_note = Some(self.editor.id);
            ui.close();
        }
        changed
    }

    fn export_menu(&mut self, ui: &mut egui::Ui) {
        let title = if self.editor.title.trim().is_empty() {
            "Untitled note".to_owned()
        } else {
            self.editor.title.clone()
        };
        let file_name: String = title
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let save = |extension: &str, label: &str| {
            rfd::FileDialog::new()
                .set_file_name(format!("{}.{extension}", file_name.trim()))
                .add_filter(label, &[extension])
                .save_file()
        };
        if ui.button("Markdown (.md)").clicked() {
            ui.close();
            if let Some(path) = save("md", "Markdown") {
                let text = format!("# {title}\n\n{}", self.editor.content);
                match std::fs::write(&path, text) {
                    Ok(()) => self.info(format!("Exported {}", path.display())),
                    Err(error) => self.fail(error.to_string()),
                }
            }
        }
        if ui
            .button("LaTeX (.tex)")
            .on_hover_text("A standalone article: equations stay LaTeX, plots become pgfplots")
            .clicked()
        {
            ui.close();
            if let Some(path) = save("tex", "LaTeX") {
                match std::fs::write(&path, crate::export::latex(&title, &self.editor.content)) {
                    Ok(()) => self.info(format!("Exported {}", path.display())),
                    Err(error) => self.fail(error.to_string()),
                }
            }
        }
        let engine = crate::export::engine();
        let pdf = ui
            .add_enabled(engine.is_some(), egui::Button::new("PDF (via LaTeX)"))
            .on_hover_text(match engine {
                Some(engine) => format!("Typeset with {engine}"),
                None => "Install tectonic or TeX Live to export PDFs".to_owned(),
            })
            .on_disabled_hover_text("Install tectonic or TeX Live to export PDFs");
        if pdf.clicked() {
            ui.close();
            if let Some(path) = save("pdf", "PDF") {
                let source = crate::export::latex(&title, &self.editor.content);
                let results = self.export_results.clone();
                let ctx = ui.ctx().clone();
                self.info("Typesetting the PDF…");
                std::thread::spawn(move || {
                    let result = crate::export::pdf(&source, &path)
                        .map(|()| format!("Exported {}", path.display()));
                    if let Ok(mut results) = results.lock() {
                        results.push(result);
                    }
                    ctx.request_repaint();
                });
            }
        }
    }

    /// Reports PDF exports that finished in the background.
    pub fn poll_exports(&mut self) {
        let finished: Vec<_> = self
            .export_results
            .lock()
            .map(|mut results| results.drain(..).collect())
            .unwrap_or_default();
        for result in finished {
            match result {
                Ok(message) => self.info(message),
                Err(message) => self.fail(message),
            }
        }
    }

    pub fn note_history(&mut self, ctx: &egui::Context) {
        if !self.versions_open {
            return;
        }
        let mut open = true;
        let mut restore = None;
        egui::Window::new("Note history")
            .open(&mut open)
            .default_width(560.)
            .show(ctx, |ui| {
                if self.versions.is_empty() {
                    ui.label("No previous revisions yet.");
                }
                egui::ScrollArea::vertical()
                    .max_height(460.)
                    .show(ui, |ui| {
                        for version in &self.versions {
                            ui.collapsing(
                                format!("Revision {} · {}", version.revision, version.updated_at),
                                |ui| {
                                    ui.strong(&version.title);
                                    ui.monospace(&version.content);
                                    if ui.button("Use this version").clicked() {
                                        restore =
                                            Some((version.title.clone(), version.content.clone()));
                                    }
                                },
                            );
                        }
                    });
            });
        if let Some((title, content)) = restore {
            self.editor.title = title;
            self.editor.content = content;
            self.changed();
            open = false;
        }
        self.versions_open = open;
    }
    pub fn diagrams(&mut self, ui: &mut egui::Ui) {
        ui.heading("ASCII diagrams");
        ui.label(
            RichText::new("Think in text. Keep every space, line, and connection.")
                .color(ui.visuals().weak_text_color()),
        );
        ui.horizontal_wrapped(|ui| {
            for (name, source) in diagrams::TEMPLATES {
                if ui.button(*name).clicked() {
                    if !self.can_replace_editor() {
                        self.save();
                        self.info("Saving current note; choose the template again when saved");
                    } else {
                        self.open_note(0);
                        self.editor.title = format!("{name} diagram");
                        self.editor.content = (*source).into();
                        self.page = Page::Diagrams;
                        self.changed();
                    }
                }
            }
            if ui.button("Browse ASCII Diagrams").clicked() {
                self.catalog.open = true;
            }
        });
        if !self.has_editor {
            ui.add_space(30.);
            ui.label("Choose a template, or open a note and return here to edit its diagram.");
            return;
        }
        ui.add_space(10.);
        ui.horizontal(|ui| {
            if ui.button("Copy diagram").clicked() {
                ui.ctx().copy_text(self.editor.content.clone());
            }
            if ui.button("Export SVG").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("diagram.svg")
                    .save_file()
            {
                match diagrams::svg(&self.editor.content)
                    .and_then(|s| flowstate_storage::write_new_file(&path, s.as_bytes()))
                {
                    Ok(()) => self.info("SVG exported"),
                    Err(e) => self.fail(e.to_string()),
                }
            }
            if ui.button("Export text").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("diagram.txt")
                    .save_file()
            {
                match flowstate_storage::write_new_file(&path, self.editor.content.as_bytes()) {
                    Ok(()) => self.info("Text exported"),
                    Err(e) => self.fail(e.to_string()),
                }
            }
            if ui.button("Import text").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Text", &["txt", "md", "ascii"])
                    .pick_file()
            {
                let result = (|| -> anyhow::Result<String> {
                    anyhow::ensure!(
                        std::fs::metadata(&path)?.len() <= MAX_TEXT as u64,
                        "File exceeds 2 MiB"
                    );
                    Ok(std::fs::read_to_string(path)?)
                })();
                match result {
                    Ok(text) => {
                        if !self.can_replace_editor() {
                            self.fail("Save the current note before importing text");
                        } else {
                            self.open_note(0);
                            self.editor.title = "Imported diagram".into();
                            self.editor.content = text;
                            self.page = Page::Diagrams;
                            self.changed();
                        }
                    }
                    Err(e) => self.fail(e.to_string()),
                }
            }
            if ui.button("Save").clicked() {
                self.save();
            }
            crate::widgets::slider(
                ui,
                egui::Slider::new(&mut self.font_size, 12.0..=26.0).text("Size"),
            );
        });
        if ui
            .add(
                crate::widgets::field(&mut self.editor.title)
                    .font(egui::TextStyle::Heading)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            self.changed();
        }
        ui.label(
            RichText::new("No wrapping · UTF-8 · Native undo/redo · Ctrl+C / Ctrl+V")
                .small()
                .color(ui.visuals().hyperlink_color),
        );
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut self.editor.content)
                            .id_salt(("diagram", self.editor.id))
                            .font(egui::FontId::monospace(self.font_size))
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(35),
                    )
                    .changed()
                {
                    self.changed();
                }
            });
    }
}
/// Compact Markdown rendering for review cards and assistant output.
pub fn markdown(ui: &mut egui::Ui, source: &str) {
    crate::document::Document::parse(source).show(ui, &mut Default::default(), None, false, false);
}
