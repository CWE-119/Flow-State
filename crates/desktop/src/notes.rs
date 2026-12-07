use crate::app::{App, Page};
use eframe::egui::{self, RichText};
use focusflow_application::Command;
use focusflow_domain::*;
impl App {
    pub fn notes_sidebar(&mut self, ctx: &egui::Context) {
        if self.folders_open {
            egui::SidePanel::left("folders_panel")
                .exact_width(200.)
                .resizable(true)
                .frame(
                    egui::Frame::new()
                        .inner_margin(16)
                        .fill(ctx.style().visuals.panel_fill)
                        .stroke(egui::Stroke::new(
                            1.0f32,
                            ctx.style().visuals.widgets.noninteractive.bg_stroke.color,
                        )),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        crate::theme::tracking(ui, "FOLDERS", 12., 1.2);
                        if ui.small_button("+").clicked() {
                            self.folder_name = "New folder".into();
                        }
                    });
                    ui.add_space(12.);
                    if ui
                        .selectable_label(
                            self.folder_filter.is_none(),
                            format!("All notes   {}", self.workspace.notes.len()),
                        )
                        .clicked()
                    {
                        self.folder_filter = None;
                    }
                    for folder in self.workspace.folders.clone() {
                        let count = self
                            .workspace
                            .notes
                            .iter()
                            .filter(|n| n.folder_id == Some(folder.id))
                            .count();
                        if ui
                            .selectable_label(
                                self.folder_filter == Some(folder.id),
                                format!(
                                    "{}{}   {count}",
                                    if folder.parent_id.is_some() { "  " } else { "" },
                                    folder.name
                                ),
                            )
                            .clicked()
                        {
                            self.folder_filter = Some(folder.id);
                        }
                    }
                    if !self.folder_name.is_empty() {
                        ui.text_edit_singleline(&mut self.folder_name);
                        if ui.button("Create folder").clicked() {
                            self.submit_form(focusflow_application::Form::Folder(
                                self.folder_name.clone(),
                            ));
                        }
                    }
                    ui.add_space(20.);
                    ui.separator();
                    if ui.button("Trash").clicked() {
                        self.trash_open = true;
                        self.send(Command::Trash);
                    }
                    crate::theme::tracking(ui, "WORKSPACE", 10., 1.2);
                    if ui.button("Study & research").clicked() {
                        self.page = Page::Learning;
                    }
                    if ui.button("Canvas").clicked() {
                        self.page = Page::Canvas;
                    }
                    if ui.button("ASCII diagrams").clicked() {
                        self.page = Page::Diagrams;
                    }
                });
        }
        if self.notes_open {
            egui::SidePanel::left("notes_list")
                .default_width(240.)
                .width_range(200.0..=400.)
                .frame(
                    egui::Frame::new()
                        .inner_margin(16)
                        .fill(ctx.style().visuals.panel_fill)
                        .stroke(egui::Stroke::new(
                            1.0f32,
                            ctx.style().visuals.widgets.noninteractive.bg_stroke.color,
                        )),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        crate::theme::tracking(ui, "NOTES", 12., 1.2);
                        if ui.small_button("+").clicked() {
                            self.open_note(0);
                        }
                    });
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.search)
                                .hint_text("Search notes…")
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        self.send(Command::Search(self.search.clone()));
                    }
                    ui.add_space(8.);
                    if !self.drafts.is_empty() {
                        ui.collapsing(format!("Recover {} drafts", self.drafts.len()), |ui| {
                            for draft in self.drafts.clone() {
                                if ui.button(&draft.title).clicked() {
                                    self.recover_draft(draft);
                                }
                            }
                        });
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("note_list_scroll")
                        .show(ui, |ui| {
                            for n in self
                                .results
                                .as_ref()
                                .unwrap_or(&self.workspace.notes)
                                .clone()
                                .into_iter()
                                .filter(|n| {
                                    self.folder_filter.is_none()
                                        || n.folder_id == self.folder_filter
                                })
                                .collect::<Vec<_>>()
                            {
                                let response = egui::Frame::new()
                                    .inner_margin(10)
                                    .fill(if self.has_editor && self.editor.id == n.id {
                                        ui.visuals().faint_bg_color
                                    } else {
                                        egui::Color32::TRANSPARENT
                                    })
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(format!(
                                                "{}{}",
                                                if n.pinned { "• " } else { "" },
                                                n.title
                                            ))
                                            .strong(),
                                        );
                                        ui.label(
                                            RichText::new(
                                                n.content
                                                    .lines()
                                                    .find(|l| !l.trim().is_empty())
                                                    .unwrap_or("Empty note")
                                                    .chars()
                                                    .take(60)
                                                    .collect::<String>(),
                                            )
                                            .size(12.)
                                            .color(ui.visuals().weak_text_color()),
                                        );
                                        ui.label(
                                            RichText::new(
                                                n.updated_at.chars().take(10).collect::<String>(),
                                            )
                                            .size(10.)
                                            .color(ui.visuals().weak_text_color()),
                                        );
                                    })
                                    .response;
                                if ui
                                    .interact(
                                        response.rect,
                                        egui::Id::new(("note_row", n.id)),
                                        egui::Sense::click(),
                                    )
                                    .clicked()
                                {
                                    self.open_note(n.id);
                                }
                            }
                        });
                });
        }
    }
    pub fn note_editor(&mut self, ui: &mut egui::Ui) {
        if self.deleting_note {
            ui.spinner();
            ui.label("Moving note to Trash…");
            return;
        }
        if !self.has_editor {
            ui.add_space(70.);
            ui.heading("A home for your ideas");
            ui.label("Write, connect, and keep your knowledge on your device.");
            if ui.button("Create your first note").clicked() {
                self.open_note(0);
            }
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("NOTES / EDITOR")
                    .size(11.)
                    .color(ui.visuals().weak_text_color()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(!self.saving, egui::Button::new("Save  ⌘/Ctrl+S"))
                    .clicked()
                {
                    self.save();
                }
                if ui.selectable_label(self.preview, "Preview").clicked() {
                    self.preview = !self.preview;
                }
                if ui.button("Copy source").clicked() {
                    ui.ctx().copy_text(self.editor.content.clone());
                    self.info("Markdown copied");
                }
                if ui
                    .add_enabled(
                        !self.dirty() && !self.saving && self.editor.id != 0,
                        egui::Button::new("Move to Trash"),
                    )
                    .on_hover_text("Save your edits first. You can restore this note from Trash.")
                    .clicked()
                {
                    self.deleting_note = true;
                    self.send(Command::DeleteNote {
                        id: self.editor.id,
                        revision: self.editor.revision,
                    });
                }
                if ui.button("History").clicked() && self.editor.id != 0 {
                    self.send(Command::Versions(self.editor.id));
                }
            });
        });
        let title_response = ui.add(
            egui::TextEdit::singleline(&mut self.editor.title)
                .font(egui::TextStyle::Heading)
                .desired_width(f32::INFINITY)
                .hint_text("Note title")
                .frame(false),
        );
        if self.focus_title {
            title_response.request_focus();
            self.focus_title = false;
        }
        let mut changed = title_response.changed();
        ui.horizontal(|ui| {
            changed |= ui.checkbox(&mut self.editor.pinned, "Pinned").changed();
            ui.label(RichText::new("Tags").color(ui.visuals().weak_text_color()));
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut self.editor.tags)
                        .desired_width(180.)
                        .hint_text("research, ideas"),
                )
                .changed();
            let current = self.editor.folder_id;
            egui::ComboBox::from_id_salt("folder")
                .selected_text(
                    self.workspace
                        .folders
                        .iter()
                        .find(|f| Some(f.id) == current)
                        .map(|f| f.name.as_str())
                        .unwrap_or("Unfiled"),
                )
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(&mut self.editor.folder_id, None, "Unfiled")
                        .changed();
                    for f in &self.workspace.folders {
                        changed |= ui
                            .selectable_value(&mut self.editor.folder_id, Some(f.id), &f.name)
                            .changed();
                    }
                });
            if ui.button("Ask about selection").clicked() {
                self.assistant.open = true;
            }
        });
        ui.separator();
        if self.preview {
            egui::ScrollArea::vertical()
                .id_salt("preview_scroll")
                .show(ui, |ui| markdown(ui, &self.editor.content));
        } else {
            egui::ScrollArea::both().id_salt("editor_scroll").auto_shrink([false,false]).show(ui,|ui|{
                let output=egui::TextEdit::multiline(&mut self.editor.content).id_salt(("note_editor",self.editor.id)).font(egui::FontId::monospace(self.font_size)).desired_width(ui.available_width().max(600.)).desired_rows(30).hint_text("Write Markdown here…\n\nSelect text to ask your AI assistant. Use [[Note title]] to connect ideas.").show(ui);
                changed|=output.response.changed();
                if let Some(range)=output.cursor_range {let range=range.as_sorted_char_range();if !range.is_empty(){self.assistant.selection=self.editor.content.chars().skip(range.start).take(range.len()).collect();}}
            });
        }
        if changed {
            self.changed();
        }
        if self.versions_open {
            let mut open = true;
            egui::Window::new("Note history").open(&mut open).default_width(650.).show(ui.ctx(),|ui|{
                ui.label("Restoring a version creates another revision. Current saved history is retained.");
                for v in self.versions.clone(){ui.collapsing(format!("Revision {} · {}",v.revision,v.updated_at),|ui|{ui.label(&v.title);ui.monospace(&v.content);if ui.button("Use this version").clicked(){self.editor.title=v.title;self.editor.content=v.content;self.changed();}});}
            });
            self.versions_open = open;
        }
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
