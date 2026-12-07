use crate::{
    app::{App, Page},
    document::{self, Document},
    shortcuts::{self, Action},
    theme,
};
use eframe::egui::{self, RichText};
use egui::text::{CCursor, CCursorRange};
use std::{collections::HashSet, sync::Arc};

#[derive(Default)]
pub struct Reader {
    pub editing: bool,
    pub focus_mode: bool,
    pub paper: Paper,
    pub templates: bool,
    editing_focus: bool,
    cached: Option<Arc<Document>>,
    pub collapsed: HashSet<usize>,
    jump: Option<usize>,
    pending_heading: Option<(i64, String)>,
    links_open: bool,
    pub backlinks: Vec<(i64, String)>,
    pub mentions: Vec<(i64, String)>,
    pub backlinks_for: Option<i64>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Paper {
    #[default]
    Plain,
    Lined,
    Grid,
    Dots,
}

impl Paper {
    pub const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::Plain, "Plain", "plain"),
        (Self::Lined, "Lined", "lined"),
        (Self::Grid, "Grid", "grid"),
        (Self::Dots, "Dots", "dots"),
    ];

    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .iter()
            .find(|(_, _, name)| *name == key)
            .map(|(paper, _, _)| *paper)
            .unwrap_or_default()
    }

    fn paint(self, rect: egui::Rect, clip: egui::Rect, color: egui::Color32) -> egui::Shape {
        if self == Self::Plain {
            return egui::Shape::Noop;
        }
        let visible = clip.intersect(rect);
        let spacing = 22.;
        let indexes = |start: f32, end: f32, origin: f32| {
            (((start - origin) / spacing).ceil() as i32)
                ..=(((end - origin) / spacing).floor() as i32)
        };
        let stroke = egui::Stroke::new(1.0_f32, color);
        let mut shapes = Vec::new();
        for y in indexes(visible.min.y, visible.max.y, rect.min.y).take(300) {
            let y = rect.min.y + y as f32 * spacing;
            if self == Self::Dots {
                for x in indexes(visible.min.x, visible.max.x, rect.min.x).take(80) {
                    shapes.push(egui::Shape::circle_filled(
                        egui::pos2(rect.min.x + x as f32 * spacing, y),
                        0.9,
                        color,
                    ));
                }
            } else {
                shapes.push(egui::Shape::line_segment(
                    [egui::pos2(visible.min.x, y), egui::pos2(visible.max.x, y)],
                    stroke,
                ));
            }
        }
        if self == Self::Grid {
            for x in indexes(visible.min.x, visible.max.x, rect.min.x).take(80) {
                let x = rect.min.x + x as f32 * spacing;
                shapes.push(egui::Shape::line_segment(
                    [egui::pos2(x, visible.min.y), egui::pos2(x, visible.max.y)],
                    stroke,
                ));
            }
        }
        egui::Shape::Vec(shapes)
    }
}
impl Reader {
    pub fn invalidate(&mut self) {
        self.cached = None;
    }
    pub fn reset(&mut self, editing: bool) {
        self.invalidate();
        self.collapsed.clear();
        self.jump = None;
        self.links_open = false;
        self.backlinks.clear();
        self.mentions.clear();
        self.backlinks_for = None;
        self.editing = editing;
        self.editing_focus = editing;
    }
    fn document(&mut self, text: &str, glossary: &crate::glossary::GlossaryIndex) -> Arc<Document> {
        self.cached
            .get_or_insert_with(|| {
                let mut document = Document::parse(text);
                document.apply_glossary(glossary);
                Arc::new(document)
            })
            .clone()
    }
}

pub struct Template {
    pub kind: &'static str,
    pub name: &'static str,
    pub text: &'static str,
}
const TEMPLATES: &[Template] = &[
    Template {
        kind: "Medicine",
        name: "Clinical concept review",
        text: "## Learning question\n\nWhat concept am I trying to understand?\n\n## Mechanism and anatomy\n\n\n## Compare and distinguish\n\n| Concept | Key distinction | Source |\n| --- | --- | --- |\n|  |  |  |\n\n## Recall prompts\n\n- What finding would help distinguish these concepts?\n- Which detail do I still need to verify?\n\n## Sources\n\nTextbook chapter, lecture, or published case. Use de-identified educational examples.\n",
    },
    Template {
        kind: "Engineering",
        name: "Design decision",
        text: "## Problem and constraints\n\nWhat are the requirements, units, and limits?\n\n## Options\n\n| Approach | Benefits | Trade-offs |\n| --- | --- | --- |\n|  |  |  |\n\n## Decision and rationale\n\n\n## Verification\n\n- [ ] Record a measurement or test.\n- [ ] Check failure modes and assumptions.\n\n## References\n\n",
    },
    Template {
        kind: "Physics",
        name: "Laboratory notebook",
        text: "## Question and prediction\n\n\n## Setup and measurement\n\n| Quantity | Value | Unit | Uncertainty |\n| --- | --- | --- | --- |\n|  |  |  |  |\n\n## Model and derivation\n\nFor example, write an equation as $$F = ma$$\n\n## Results and limitations\n\n\n## Next experiment\n\n",
    },
    Template {
        kind: "Mathematics",
        name: "Worked proof",
        text: "## Statement\n\n\n## Definitions and assumptions\n\n\n## Proof\n\n1. State the first step and why it holds.\n2. Derive the result.\n\n## Check an example\n\n\n## Recall\n\n- Which assumption is essential?\n- Where does the argument fail without it?\n",
    },
    Template {
        kind: "Research",
        name: "Paper review",
        text: "## Citation\n\nAuthors, title, year, and DOI or URL.\n\n## Research question\n\n\n## Method and evidence\n\n| Claim | Page or figure | Evidence |\n| --- | --- | --- |\n|  |  |  |\n\n## Limits and open questions\n\n\n## Connections\n\nLink related notes with `[[Note title]]`.\n",
    },
];

const MARKDOWN_INSERTS: &[(&str, &str, &str, &str)] = &[
    ("Bold", "**", "text", "**"),
    ("Italic", "*", "text", "*"),
    ("Heading", "\n\n## ", "Section title", "\n"),
    ("Note link", "[[", "Note title", "]]"),
    ("Web link", "[", "link text", "](https://example.com)"),
    (
        "Image",
        "![",
        "Image description",
        "](https://example.com/image.png)",
    ),
    ("Callout", "\n\n> [!NOTE]\n> ", "Note text", "\n\n"),
    ("Task", "\n- [ ] ", "Task", "\n"),
    ("Equation", "\n\n$$\n", "E = mc^2", "\n$$\n\n"),
    ("Code block", "\n\n```\n", "code", "\n```\n\n"),
    (
        "Mermaid diagram",
        "\n\n```mermaid\n",
        "flowchart LR\n  A[Start] --> B[Review]",
        "\n```\n\n",
    ),
    (
        "DBML schema",
        "\n\n```dbml\n",
        "Table notes {\n  id integer [pk]\n  title varchar\n}",
        "\n```\n\n",
    ),
    (
        "Table",
        "\n\n| ",
        "Column",
        " | Value |\n| --- | --- |\n|  |  |\n\n",
    ),
];

fn insert_markdown(
    text: &mut String,
    cursor: CCursorRange,
    prefix: &str,
    example: &str,
    suffix: &str,
) -> CCursorRange {
    let range = cursor.as_sorted_char_range();
    let byte_at = |character| {
        text.char_indices()
            .nth(character)
            .map_or(text.len(), |(i, _)| i)
    };
    let bytes = byte_at(range.start)..byte_at(range.end);
    let selected = &text[bytes.clone()];
    let body = if selected.is_empty() {
        example
    } else {
        selected
    };
    let start = if bytes.start == text.len() {
        text.chars().count()
    } else {
        range.start
    } + prefix.chars().count();
    let end = start + body.chars().count();
    let replacement = format!("{prefix}{body}{suffix}");
    text.replace_range(bytes, &replacement);
    CCursorRange::two(CCursor::new(start), CCursor::new(end))
}

impl App {
    pub fn toggle_reading_focus(&mut self) {
        if self.page == Page::Notes && self.has_editor {
            self.reader.focus_mode = !self.reader.focus_mode;
        }
    }

    pub fn read_note(&mut self, ui: &mut egui::Ui) {
        if self.deleting_note {
            ui.spinner();
            return;
        }
        if !self.has_editor {
            self.library(ui);
            return;
        }
        let doc = self
            .reader
            .document(&self.editor.content, &self.glossary.index);
        let parent = self.explorer.folder_path(self.editor.folder_id);
        ui.horizontal_wrapped(|ui| {
            let path = if parent.is_empty() {
                "Notes".into()
            } else {
                format!("Notes / {parent}")
            };
            let path_width = (ui.available_width() - 200.).max(40.);
            ui.add_sized(
                [path_width, 28.],
                egui::Label::new(RichText::new(path).small().weak())
                    .halign(egui::Align::Min)
                    .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("Note", |ui| {
                    if !self.reader.focus_mode
                        && ui
                            .add(
                                egui::Button::new("Reading focus")
                                    .shortcut_text(shortcuts::hint(ui.ctx(), Action::Focus)),
                            )
                            .clicked()
                    {
                        self.toggle_reading_focus();
                        ui.close();
                    }
                    if !self.reader.focus_mode {
                        ui.separator();
                    }
                    if self.note_actions(ui) {
                        self.changed();
                    }
                });
                if ui
                    .button("Edit")
                    .on_hover_text(shortcuts::hint(ui.ctx(), Action::Edit))
                    .clicked()
                {
                    self.start_editing();
                }
                if self.reader.focus_mode {
                    if ui.button("Exit focus").on_hover_text("Esc").clicked() {
                        self.toggle_reading_focus();
                    }
                    return;
                }
                if doc.headings().next().is_some() {
                    ui.menu_button("Outline", |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(300.)
                            .show(ui, |ui| {
                                for (index, level, title) in doc.headings() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(level.saturating_sub(2) as f32 * 10.);
                                        if ui
                                            .add(egui::Button::new(title).frame(false).wrap())
                                            .clicked()
                                        {
                                            self.reader.jump = Some(index);
                                            ui.close();
                                        }
                                    });
                                }
                            });
                    });
                }
            });
        });
        let note_id = self.editor.id;
        self.annotation_tools(ui, note_id);
        ui.separator();
        let jump = self.reader.jump.take().or_else(|| {
            if self
                .reader
                .pending_heading
                .as_ref()
                .is_some_and(|(id, _)| *id == note_id)
            {
                let (_, anchor) = self.reader.pending_heading.take()?;
                let anchor = heading_key(&anchor);
                doc.headings()
                    .find(|(_, _, title)| heading_key(title) == anchor)
                    .map(|(index, _, _)| index)
            } else {
                None
            }
        });
        let mut link = None;
        egui::ScrollArea::vertical()
            .id_salt(("reading-page", self.editor.id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                reading_column(ui, |ui| {
                    ui.add_space(22.);
                    let size = (ui.available_width() / 11.).clamp(36., 62.);
                    ui.add(
                        egui::Label::new(theme::display(&self.editor.title, size))
                            .wrap()
                            .selectable(true),
                    );
                    if !self.editor.tags.is_empty() || self.editor.pinned || self.editor.important {
                        ui.horizontal_wrapped(|ui| {
                            if self.editor.pinned {
                                ui.label(RichText::new("Pinned").small().weak());
                            }
                            if self.editor.important {
                                ui.label(RichText::new("Important").small().weak());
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
                    ui.add_space(14.);
                    let body = ui.next_widget_position();
                    let body_width = ui.available_width();
                    let paper = ui.painter().add(egui::Shape::Noop);
                    if self.editor.content.trim().is_empty() {
                        if ui.link("Start writing").clicked() {
                            self.start_editing();
                        }
                    } else {
                        link = doc.show(ui, &mut self.reader.collapsed, jump, true);
                    }
                    if self.annotations.editing {
                        ui.set_min_height((body.y - ui.min_rect().min.y) + 170.);
                    }
                    let body_height =
                        (ui.cursor().top().max(ui.min_rect().bottom()) - body.y).max(30.);
                    let rect = egui::Rect::from_min_size(body, egui::vec2(body_width, body_height));
                    let paper_ink =
                        theme::surface(ui.visuals().panel_fill, ui.visuals().text_color(), 0.08);
                    ui.painter().set(
                        paper,
                        self.reader.paper.paint(rect, ui.clip_rect(), paper_ink),
                    );
                    self.annotation_overlay(ui, note_id, rect);
                    ui.add_space(24.);
                    if self.editor.id != 0 && ui.link("References").clicked() {
                        self.show_backlinks();
                    }
                    ui.add_space(24.);
                });
            });
        if let Some(destination) = link {
            self.follow_note_link(&destination, ui.ctx().content_rect().width());
            ui.ctx().request_repaint();
        }
    }

    fn library(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            reading_column(ui, |ui| {
                let compact = ui.clip_rect().height() < 480.;
                ui.add_space(if compact { 16. } else { 32. });
                ui.label(theme::display("Notes", if compact { 52. } else { 64. }));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("New note").clicked() {
                        self.open_note(0);
                    }
                    if ui.button("Open note").on_hover_text("Ctrl/Cmd+P").clicked() {
                        self.open_palette(true);
                    }
                    if ui.button("Capture handwriting").clicked() {
                        self.handwriting.open = true;
                    }
                });
                ui.add_space(if compact { 12. } else { 24. });
                theme::tracking(ui, "TEMPLATES", 11., 1.15);
                self.template_choices(ui);
                let mut recent: Vec<_> = self
                    .workspace
                    .notes
                    .iter()
                    .filter(|note| !note.last_viewed_at.is_empty())
                    .collect();
                recent.sort_unstable_by(|a, b| b.last_viewed_at.cmp(&a.last_viewed_at));
                let mut open = None;
                if !recent.is_empty() {
                    ui.add_space(18.);
                    ui.strong("Recently opened");
                    for note in recent.into_iter().take(6) {
                        if ui.link(&note.title).clicked() {
                            open = Some(note.id);
                        }
                    }
                }
                if let Some(id) = open {
                    self.open_note(id);
                }
            });
        });
    }
    fn template_choices(&mut self, ui: &mut egui::Ui) {
        for (index, template) in TEMPLATES.iter().enumerate() {
            ui.add_space(3.);
            if document::band(
                ui,
                &format!("{}  ·  {}", template.kind, template.name),
                Some(index),
                20.,
                None,
            )
            .clicked()
            {
                if self.can_replace_editor() {
                    let folder = (self.page == Page::Notes && self.has_editor)
                        .then_some(self.editor.folder_id)
                        .flatten();
                    self.open_note_in_folder(0, folder);
                    self.editor.title = template.name.into();
                    self.editor.content = template.text.into();
                    self.reader.templates = false;
                    self.changed();
                } else {
                    self.fail("Save the current note before starting a template");
                }
            }
        }
    }

    pub fn start_editing(&mut self) {
        if self.page == Page::Notes && self.has_editor && !self.reader.editing {
            self.reader.editing = true;
            self.reader.editing_focus = true;
        }
    }
    pub fn note_windows(&mut self, ctx: &egui::Context) {
        if self.page == Page::Notes && self.has_editor && self.reader.editing && !self.deleting_note
        {
            self.edit_note_window(ctx);
        }
        if self.reader.templates {
            let mut open = true;
            egui::Window::new("Start from a template")
                .open(&mut open)
                .resizable(false)
                .default_width(540.)
                .show(ctx, |ui| self.template_choices(ui));
            self.reader.templates &= open;
        }
        if self.page == Page::Notes {
            self.note_history(ctx);
            self.backlinks_window(ctx);
        }
    }
    fn edit_note_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut changed = false;
        let mut finish = false;
        let width = (ctx.content_rect().width() - 75.).clamp(340., 730.);
        let height = (ctx.content_rect().height() - 230.).clamp(140., 560.);
        egui::Window::new("Edit note")
            .id(egui::Id::new("edit-note-source"))
            .open(&mut open)
            .default_width(width)
            .max_width(width + 10.)
            .collapsible(false)
            .default_pos(egui::pos2((ctx.content_rect().width() - width) / 2., 104.))
            .show(ctx, |ui| {
                let title = ui.add(
                    egui::TextEdit::singleline(&mut self.editor.title)
                        .hint_text("Title")
                        .font(egui::TextStyle::Heading)
                        .desired_width(f32::INFINITY),
                );
                changed |= title.changed();
                if std::mem::take(&mut self.focus_title) {
                    title.request_focus();
                    let mut state = egui::TextEdit::load_state(ctx, title.id).unwrap_or_default();
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(self.editor.title.chars().count()),
                        )));
                    state.store(ctx, title.id);
                    self.reader.editing_focus = false;
                }
                let source_id = egui::ScrollArea::vertical()
                    .max_height(height)
                    .show(ui, |ui| {
                        let output = egui::TextEdit::multiline(&mut self.editor.content)
                            .id_salt(("note-source", self.editor.id))
                            .font(egui::FontId::monospace(self.font_size))
                            .desired_width(f32::INFINITY)
                            .desired_rows(11)
                            .hint_text("Write Markdown…")
                            .show(ui);
                        changed |= output.response.changed();
                        if std::mem::take(&mut self.reader.editing_focus) {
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
                        output.response.id
                    })
                    .inner;
                ui.horizontal_wrapped(|ui| {
                    let label = if self.saving { "Saving…" } else { "Done" };
                    if ui
                        .add_enabled(!self.saving, egui::Button::new(label))
                        .clicked()
                    {
                        finish = true;
                    }
                    ui.menu_button("Insert", |ui| {
                        for &(label, prefix, example, suffix) in MARKDOWN_INSERTS {
                            if ui.button(label).clicked() {
                                let mut state =
                                    egui::TextEdit::load_state(ctx, source_id).unwrap_or_default();
                                let cursor = state.cursor.char_range().unwrap_or_else(|| {
                                    CCursorRange::one(CCursor::new(
                                        self.editor.content.chars().count(),
                                    ))
                                });
                                let mut undo = state.undoer();
                                undo.add_undo(&(cursor, self.editor.content.clone()));
                                let inserted = insert_markdown(
                                    &mut self.editor.content,
                                    cursor,
                                    prefix,
                                    example,
                                    suffix,
                                );
                                state.cursor.set_char_range(Some(inserted));
                                undo.add_undo(&(inserted, self.editor.content.clone()));
                                state.set_undoer(undo);
                                state.store(ctx, source_id);
                                changed = true;
                                self.reader.editing_focus = true;
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button("Capture handwriting").clicked() {
                            self.handwriting.open = true;
                            ui.close();
                        }
                    });
                });
            });
        if changed {
            self.changed();
        }
        if finish {
            if let Err(error) = self.editor.validate() {
                self.fail(error.to_string());
            } else {
                if self.dirty() || self.editor.id == 0 {
                    self.save();
                }
                open = false;
            }
        }
        self.reader.editing = open;
    }
    pub fn show_backlinks(&mut self) {
        self.reader.links_open = true;
        self.reader.backlinks_for = None;
        self.reader.mentions.clear();
        let id = self.editor.id;
        let path = self
            .explorer
            .folder_path(self.editor.folder_id)
            .replace(" / ", "/");
        let full = format!("{path}/{}", self.editor.title);
        let title = if self
            .graph
            .resolve(&self.workspace, &self.explorer, &self.editor.title)
            == crate::graph::Destination::Note(id)
        {
            self.editor.title.clone()
        } else {
            String::new()
        };
        self.send(focusflow_application::Command::Backlinks {
            id,
            title: title.clone(),
            full: full.clone(),
        });
        self.send(focusflow_application::Command::NoteMentions { id, title, full });
    }

    fn backlinks_window(&mut self, ctx: &egui::Context) {
        use crate::graph::Destination;
        if !self.reader.links_open {
            return;
        }
        let mut open = true;
        let mut select = None;
        let mut follow = None;
        egui::Window::new("Note references")
            .open(&mut open)
            .default_width(400.)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(430.)
                    .show(ui, |ui| {
                        ui.strong("Outgoing links");
                        let targets = focusflow_domain::study::wiki_targets(&self.editor.content);
                        if targets.is_empty() {
                            ui.label(RichText::new("No outgoing links").weak());
                        }
                        for target in targets {
                            let destination =
                                self.graph.resolve(&self.workspace, &self.explorer, &target);
                            let label = match destination {
                                Destination::Missing => format!("{target} · Create note"),
                                Destination::Ambiguous => format!("{target} · Choose a note"),
                                _ => target.clone(),
                            };
                            if ui.link(label).clicked() {
                                follow = Some(target);
                            }
                        }
                        ui.separator();
                        for (heading, notes) in [
                            ("Backlinks", &self.reader.backlinks),
                            ("Unlinked mentions", &self.reader.mentions),
                        ] {
                            ui.strong(heading);
                            if self.reader.backlinks_for != Some(self.editor.id) {
                                ui.spinner();
                            } else if notes.is_empty() {
                                ui.label(RichText::new("None").weak());
                            }
                            for (id, title) in notes {
                                if ui.link(title).clicked() {
                                    select = Some(*id);
                                }
                            }
                        }
                    });
            });
        self.reader.links_open = open;
        if let Some(id) = select {
            self.open_note(id);
        }
        if let Some(target) = follow {
            self.follow_note_link(&target, ctx.content_rect().width());
        }
    }

    fn follow_note_link(&mut self, target: &str, width: f32) {
        use crate::graph::Destination;
        let (title, anchor) = target.split_once('#').unwrap_or((target, ""));
        let title = title.trim();
        if title.is_empty() {
            self.reader.pending_heading = Some((self.editor.id, anchor.into()));
            return;
        }
        match self.graph.resolve(&self.workspace, &self.explorer, title) {
            Destination::Note(id) => {
                self.open_note(id);
                if !anchor.is_empty() {
                    self.reader.pending_heading = Some((id, anchor.into()));
                }
            }
            Destination::Folder(id) => {
                self.reader.focus_mode = false;
                self.page = Page::Notes;
                self.explorer.open_folder(width, id);
            }
            Destination::Ambiguous => self.find_notes(title),
            Destination::Missing => {
                if !self.can_replace_editor() {
                    self.save();
                    self.info("Finish the current save before creating the linked note.");
                    return;
                }
                let (name, folder) = if let Some((parent, name)) = title.rsplit_once('/') {
                    let folder = self
                        .graph
                        .resolve_folder(&self.workspace, &self.explorer, parent);
                    if folder.is_none() && !parent.is_empty() {
                        self.fail(format!("Folder link not found: {parent}"));
                        return;
                    }
                    (name, folder)
                } else {
                    (title, self.editor.folder_id)
                };
                if let Err(error) = focusflow_domain::validate_title(name) {
                    self.fail(error.to_string());
                    return;
                }
                self.open_note_in_folder(0, folder);
                self.editor.title = name.to_owned();
                self.changed();
            }
        }
    }
}

fn heading_key(value: &str) -> String {
    value
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

fn reading_column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let available = ui.available_width();
    let width = available.min(820.);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        ui.add_space((available - width) * 0.5);
        ui.allocate_ui_with_layout(
            egui::vec2(width, 0.),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.x = 8.;
                add(ui);
            },
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_insert_wraps_a_unicode_selection_and_preserves_surroundings() {
        let mut text = "before π微 after".to_owned();
        let cursor = CCursorRange::two(CCursor::new(9), CCursor::new(7));
        let selected = insert_markdown(&mut text, cursor, "**", "text", "**");
        assert_eq!(text, "before **π微** after");
        assert_eq!(selected.as_sorted_char_range(), 9..11);

        let cursor = CCursorRange::one(CCursor::new(text.chars().count()));
        let selected = insert_markdown(&mut text, cursor, " [[", "Proof", "]]");
        assert_eq!(text, "before **π微** after [[Proof]]");
        assert_eq!(selected.as_sorted_char_range(), 22..27);
    }
    use focusflow_domain::{Note, Workspace};
    #[test]
    fn opening_notes_enters_reader_and_edit_keeps_the_rendered_page() {
        use eframe::App as _;
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            dir.path().join("reader.db"),
        );
        let mut frame = eframe::Frame::_new_kittest();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100., 720.),
            )),
            ..Default::default()
        };
        let start = std::time::Instant::now();
        while !app.ready {
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            let _ = ctx.run(input(), |ctx| app.update(ctx, &mut frame));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut navigate = input();
        navigate.events.push(egui::Event::Key {
            key: egui::Key::N,
            physical_key: Some(egui::Key::N),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        });
        let _ = ctx.run(navigate, |ctx| app.update(ctx, &mut frame));
        assert!(app.page == Page::Notes && !app.has_editor);
        app.workspace = Workspace {
            notes: vec![
                Note {
                    id: 1,
                    title: "Physics lab".into(),
                    content: "## Derivation\n\nA theorem statement.".into(),
                    ..Default::default()
                },
                Note {
                    id: 2,
                    title: "Practice".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        app.open_note(1);
        assert!(!app.reader.editing);
        app.start_editing();
        assert!(app.reader.editing);
        let output = ctx.run(input(), |ctx| app.update(ctx, &mut frame));
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text.contains("Derivation") && !text.galley.job.text.contains("##"))));
        let mut narrow = input();
        narrow.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(470., 520.),
        ));
        let output = ctx.run(narrow, |ctx| app.update(ctx, &mut frame));
        assert!(!output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text=="EXPLORER")));
        app.open_note(2);
        assert!(!app.reader.editing);
        assert_eq!(app.editor.title, "Practice");
    }
}
