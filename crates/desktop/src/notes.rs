use crate::app::{App, Page};
use eframe::egui::{self, RichText};
use focusflow_application::Command;
use focusflow_domain::*;
impl App {
    pub fn note_editor(&mut self, ui: &mut egui::Ui) {
        if self.deleting_note {
            ui.spinner();
            ui.label("Moving note to Trash…");
            return;
        }
        if !self.has_editor {
            ui.add_space(ui.available_height().min(500.) * 0.22);
            ui.vertical_centered(|ui| {
                crate::widgets::inline_icon(
                    ui,
                    crate::widgets::Icon::File,
                    ui.visuals().weak_text_color(),
                );
                ui.heading("Your notes");
                ui.label(RichText::new("Open a note from the Explorer or start a new one.").weak());
                ui.add_space(8.);
                if ui.button("New note").clicked() {
                    self.open_note(0);
                }
            });
            return;
        }
        let mut changed = false;
        let parent = self.explorer.folder_path(self.editor.folder_id);
        ui.horizontal_wrapped(|ui| {
            let path = if parent.is_empty() {
                "Workspace".into()
            } else {
                format!("Workspace / {parent}")
            };
            ui.add(egui::Label::new(RichText::new(path).small().weak()).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("Note", |ui| changed |= self.note_actions(ui));
                let save = ui
                    .add_enabled(self.dirty() && !self.saving, egui::Button::new("Save"))
                    .on_hover_text("Ctrl/Cmd+S");
                if save.clicked() {
                    self.save();
                }
                if ui
                    .add(
                        egui::Button::new("Preview")
                            .frame(self.preview)
                            .selected(self.preview),
                    )
                    .clicked()
                {
                    self.preview = true;
                }
                if ui
                    .add(
                        egui::Button::new("Write")
                            .frame(!self.preview)
                            .selected(!self.preview),
                    )
                    .clicked()
                {
                    self.preview = false;
                }
            });
        });
        ui.separator();
        if self.focus_editor {
            self.preview = false;
        }
        egui::ScrollArea::vertical()
            .id_salt(("document", self.editor.id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width().min(880.);
                let inset = (ui.available_width() - width) * 0.5;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.add_space(inset);
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            ui.add_space(20.);
                            let title = ui.add(
                                egui::TextEdit::singleline(&mut self.editor.title)
                                    .id_salt(("note-title", self.editor.id))
                                    .font(egui::FontId::new(
                                        34.,
                                        egui::FontFamily::Name("Display".into()),
                                    ))
                                    .desired_width(width)
                                    .hint_text("Note title")
                                    .frame(false),
                            );
                            if std::mem::take(&mut self.focus_title) {
                                title.request_focus();
                                if self.editor.id == 0 {
                                    let mut state = egui::TextEdit::load_state(ui.ctx(), title.id)
                                        .unwrap_or_default();
                                    state.cursor.set_char_range(Some(
                                        egui::text::CCursorRange::two(
                                            egui::text::CCursor::new(0),
                                            egui::text::CCursor::new(
                                                self.editor.title.chars().count(),
                                            ),
                                        ),
                                    ));
                                    state.store(ui.ctx(), title.id);
                                }
                            }
                            changed |= title.changed();
                            if !self.editor.tags.is_empty() || self.editor.pinned {
                                ui.horizontal_wrapped(|ui| {
                                    if self.editor.pinned {
                                        ui.label(RichText::new("Pinned").small().weak());
                                    }
                                    for tag in self
                                        .editor
                                        .tags
                                        .split(',')
                                        .map(str::trim)
                                        .filter(|tag| !tag.is_empty())
                                        .take(12)
                                    {
                                        ui.label(
                                            RichText::new(format!("#{tag}"))
                                                .small()
                                                .color(ui.visuals().hyperlink_color),
                                        );
                                    }
                                });
                            }
                            ui.add_space(12.);
                            if self.preview {
                                markdown(ui, &self.editor.content);
                            } else {
                                let output = egui::TextEdit::multiline(&mut self.editor.content)
                                    .id_salt(("note-editor", self.editor.id))
                                    .font(egui::FontId::monospace(self.font_size))
                                    .desired_width(width)
                                    .desired_rows(22)
                                    .frame(false)
                                    .hint_text("Write Markdown here…")
                                    .show(ui);
                                changed |= output.response.changed();
                                if std::mem::take(&mut self.focus_editor) {
                                    output.response.request_focus();
                                }
                                if output.response.has_focus()
                                    && let Some(range) = output.cursor_range
                                {
                                    let range = range.as_sorted_char_range();
                                    self.assistant.selection = self
                                        .editor
                                        .content
                                        .chars()
                                        .skip(range.start)
                                        .take(range.len())
                                        .collect();
                                }
                            }
                            ui.add_space(24.);
                        },
                    );
                });
            });
        if changed {
            self.changed();
        }
        self.note_history(ui.ctx());
    }

    fn note_actions(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = ui.checkbox(&mut self.editor.pinned, "Pin note").changed();
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut self.editor.tags)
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
        if ui.button("Copy Markdown").clicked() {
            ui.ctx().copy_text(self.editor.content.clone());
            ui.close();
        }
        if ui.button("Ask AI about selection").clicked() {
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
                egui::Button::new("Move to Trash"),
            )
            .clicked()
        {
            self.deleting_note = true;
            self.send(Command::DeleteNote {
                id: self.editor.id,
                revision: self.editor.revision,
            });
            ui.close();
        }
        changed
    }

    fn note_history(&mut self, ctx: &egui::Context) {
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
            ui.hyperlink_to(
                "Browse ASCII Diagrams ↗",
                "https://asciidiagrams.github.io/",
            );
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
                    .and_then(|s| focusflow_storage::write_new_file(&path, s.as_bytes()))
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
                match focusflow_storage::write_new_file(&path, self.editor.content.as_bytes()) {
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
            ui.add(egui::Slider::new(&mut self.font_size, 12.0..=26.0).text("Size"));
        });
        if ui
            .add(
                egui::TextEdit::singleline(&mut self.editor.title)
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
/// Native Markdown renderer: text, headings, code, lists, rules and quotes.
/// Unsupported HTML/math/diagram syntax remains readable source, never executable HTML.
pub fn markdown(ui: &mut egui::Ui, source: &str) {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
    let mut buffer = String::new();
    let mut heading = false;
    let mut code = false;
    for event in Parser::new_ext(
        source,
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS,
    ) {
        match event {
            Event::Start(Tag::Heading { .. }) => heading = true,
            Event::Start(Tag::CodeBlock(_)) => code = true,
            Event::Start(Tag::Item) => buffer.push_str("• "),
            Event::Text(t) | Event::Code(t) | Event::Html(t) | Event::InlineHtml(t) => {
                buffer.push_str(&t)
            }
            Event::SoftBreak | Event::HardBreak => buffer.push('\n'),
            Event::TaskListMarker(checked) => {
                buffer.push_str(if checked { "☑ " } else { "☐ " })
            }
            Event::Rule => {
                ui.separator();
            }
            Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::CodeBlock
                | TagEnd::Item
                | TagEnd::TableRow,
            ) => {
                if !buffer.is_empty() {
                    if heading {
                        ui.heading(&buffer);
                    } else if code {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.monospace(&buffer);
                        });
                    } else {
                        ui.label(&buffer);
                    }
                    buffer.clear();
                }
                heading = false;
                code = false;
                ui.add_space(4.);
            }
            Event::End(TagEnd::TableCell) => buffer.push_str("  |  "),
            _ => {}
        }
    }
    if !buffer.is_empty() {
        ui.label(buffer);
    }
}
