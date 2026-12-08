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
    ctx: egui::Context,
    pub editing: bool,
    pub focus_mode: bool,
    pub paper: Paper,
    pub templates: bool,
    editing_focus: bool,
    edit_scroll: Option<egui::Id>,
    preview_scroll: Option<egui::Id>,
    cached: Option<Arc<Document>>,
    pub collapsed: HashSet<usize>,
    jump: Option<usize>,
    pending_heading: Option<(i64, String)>,
    links_open: bool,
    pub backlinks: Vec<(i64, String)>,
    pub mentions: Vec<(i64, String)>,
    pub backlinks_for: Option<i64>,
}

fn pane_id() -> egui::Id {
    egui::Id::new("note-pane")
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
    pub fn new(ctx: &egui::Context) -> Self {
        Self {
            ctx: ctx.clone(),
            ..Self::default()
        }
    }

    pub fn invalidate(&mut self) {
        self.cached = None;
    }
    pub fn reset(&mut self, editing: bool) {
        self.invalidate();
        let fields = [pane_id().with("title"), pane_id().with("source")];
        let scrolls = [self.edit_scroll.take(), self.preview_scroll.take()];
        self.ctx.data_mut(|data| {
            for id in fields {
                data.remove::<egui::text_edit::TextEditState>(id);
            }
            for id in scrolls.into_iter().flatten() {
                data.remove::<egui::scroll_area::State>(id);
            }
        });
        self.ctx.memory_mut(|memory| {
            for id in fields {
                memory.surrender_focus(id);
            }
        });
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
        let doc = (!self.reader.editing).then(|| {
            self.reader
                .document(&self.editor.content, &self.glossary.index)
        });
        let view = pane_id();
        let spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.;
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(20, 10))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = spacing;
                self.note_header(ui, view, doc.as_deref());
            });
        ui.add(egui::Separator::default().spacing(1.));

        let scroll = egui::ScrollArea::vertical()
            .id_salt(view.with(self.reader.editing))
            .min_scrolled_height(0.)
            .auto_shrink([false, false]);
        if self.reader.editing {
            let editor = scroll.show_viewport(ui, |ui, viewport| {
                self.note_source(ui, view.with("source"), viewport.height());
            });
            self.reader.edit_scroll = Some(editor.id);
            return;
        }

        let doc = doc.unwrap_or_else(|| {
            self.reader
                .document(&self.editor.content, &self.glossary.index)
        });
        let note_id = self.editor.id;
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
        let preview = scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = spacing;
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(20, 0))
                .show(ui, |ui| {
                    reading_column(ui, |ui| {
                        ui.add_space(16.);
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
                        let rect =
                            egui::Rect::from_min_size(body, egui::vec2(body_width, body_height));
                        let paper_ink = theme::surface(
                            ui.visuals().panel_fill,
                            ui.visuals().text_color(),
                            0.08,
                        );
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
        });
        self.reader.preview_scroll = Some(preview.id);
        if let Some(destination) = link {
            self.follow_note_link(&destination, ui.ctx().content_rect().width());
            ui.ctx().request_repaint();
        }
    }

    fn note_header(&mut self, ui: &mut egui::Ui, view: egui::Id, doc: Option<&Document>) {
        let parent = self.explorer.folder_path(self.editor.folder_id);
        if !parent.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(format!("Notes / {parent}")).small().weak())
                    .truncate(),
            );
        }
        let row_height = ui
            .text_style_height(&egui::TextStyle::Heading)
            .max(ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), row_height),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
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
                    .button(if self.reader.editing {
                        "Preview"
                    } else {
                        "Edit"
                    })
                    .on_hover_text(shortcuts::hint(ui.ctx(), Action::Edit))
                    .clicked()
                {
                    self.toggle_note_editing();
                }
                if self.reader.focus_mode && ui.button("Exit focus").on_hover_text("Esc").clicked()
                {
                    self.toggle_reading_focus();
                }
                if self.reader.editing {
                    self.note_insert_menu(ui, view.with("source"));
                } else if !self.reader.focus_mode
                    && let Some(doc) = doc
                    && doc.headings().next().is_some()
                {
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
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if self.reader.editing {
                        self.note_title(ui, view.with("title"));
                    } else {
                        ui.add(
                            egui::Label::new(RichText::new(&self.editor.title).heading())
                                .truncate()
                                .selectable(true),
                        );
                    }
                });
            },
        );
        if !self.reader.editing {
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
            self.annotation_tools(ui, self.editor.id);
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
            if self.annotations.editing {
                self.info("Turn off annotation mode before editing the note.");
                return;
            }
            self.reader.editing = true;
            self.reader.editing_focus = true;
        }
    }
    pub fn toggle_note_editing(&mut self) {
        if self.page != Page::Notes || !self.has_editor {
            return;
        }
        if !self.reader.editing {
            self.start_editing();
            return;
        }
        self.reader.editing = false;
        if self.dirty() || self.editor.id == 0 {
            self.save();
        }
    }

    pub fn note_windows(&mut self, ctx: &egui::Context) {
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
    fn note_title(&mut self, ui: &mut egui::Ui, id: egui::Id) {
        let title = ui.add(
            egui::TextEdit::singleline(&mut self.editor.title)
                .id(id)
                .hint_text("Title")
                .font(egui::TextStyle::Heading)
                .frame(false)
                .margin(egui::Margin::ZERO)
                .desired_width(f32::INFINITY),
        );
        if title.changed() {
            self.changed();
        }
        if std::mem::take(&mut self.focus_title) {
            title.request_focus();
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(self.editor.title.chars().count()),
                )));
            state.store(ui.ctx(), id);
            self.reader.editing_focus = false;
        }
    }

    fn note_source(&mut self, ui: &mut egui::Ui, id: egui::Id, height: f32) {
        let output = egui::TextEdit::multiline(&mut self.editor.content)
            .id(id)
            .font(egui::FontId::monospace(self.font_size))
            .frame(false)
            .margin(egui::Margin::symmetric(20, 12))
            .desired_width(f32::INFINITY)
            .desired_rows(1)
            .min_size(egui::vec2(0., height))
            .hint_text("Write Markdown…")
            .show(ui);
        if output.response.changed() {
            self.changed();
        }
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
    }

    fn note_insert_menu(&mut self, ui: &mut egui::Ui, source_id: egui::Id) {
        ui.menu_button("Insert", |ui| {
            for &(label, prefix, example, suffix) in MARKDOWN_INSERTS {
                if ui.button(label).clicked() {
                    let mut state =
                        egui::TextEdit::load_state(ui.ctx(), source_id).unwrap_or_default();
                    let cursor = state.cursor.char_range().unwrap_or_else(|| {
                        CCursorRange::one(CCursor::new(self.editor.content.chars().count()))
                    });
                    let mut undo = state.undoer();
                    undo.add_undo(&(cursor, self.editor.content.clone()));
                    let inserted =
                        insert_markdown(&mut self.editor.content, cursor, prefix, example, suffix);
                    state.cursor.set_char_range(Some(inserted));
                    undo.add_undo(&(inserted, self.editor.content.clone()));
                    state.set_undoer(undo);
                    state.store(ui.ctx(), source_id);
                    self.changed();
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
    fn opening_notes_enters_preview_and_edit_toggles_inline() {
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
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text.contains("## Derivation"))));
        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Derivation" || text.galley.job.text == "Edit note")));
        app.toggle_note_editing();
        let _ = ctx.run(input(), |ctx| app.update(ctx, &mut frame));
        let output = ctx.run(input(), |ctx| app.update(ctx, &mut frame));
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text == "Derivation")));
        app.toggle_note_editing();
        let mut narrow = input();
        narrow.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(470., 520.),
        ));
        let output = ctx.run(narrow, |ctx| app.update(ctx, &mut frame));
        assert!(!output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text=="EXPLORER")));
        let view = pane_id();
        let fields = [view.with("title"), view.with("source")];
        let scrolls = [
            app.reader.edit_scroll.unwrap(),
            app.reader.preview_scroll.unwrap(),
        ];
        for id in fields {
            assert!(egui::TextEdit::load_state(&ctx, id).is_some());
        }
        for id in scrolls {
            assert!(egui::scroll_area::State::load(&ctx, id).is_some());
        }
        app.open_note(2);
        assert!(!app.reader.editing);
        assert_eq!(app.editor.title, "Practice");
        for id in fields {
            assert!(
                egui::TextEdit::load_state(&ctx, id).is_none(),
                "closed note retained its text edit state"
            );
        }
        for id in scrolls {
            assert!(egui::scroll_area::State::load(&ctx, id).is_none());
        }
    }

    #[test]
    fn note_editor_fills_the_pane_and_keeps_focus_during_first_save() {
        use eframe::App as _;
        use std::time::{Duration, Instant};

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("clinical-review.db");
        let ctx = egui::Context::default();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            path.clone(),
        );
        let mut frame = eframe::Frame::_new_kittest();
        let desktop = egui::vec2(1624., 984.);
        let mut render = |app: &mut App, size, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| app.update(ctx, &mut frame),
            )
        };
        let started = Instant::now();
        while !app.ready {
            assert!(started.elapsed() < Duration::from_secs(5));
            let _ = render(&mut app, desktop, vec![]);
            std::thread::sleep(Duration::from_millis(5));
        }

        app.open_note(0);
        app.editor.title = TEMPLATES[0].name.into();
        app.editor.content = TEMPLATES[0].text.into();
        app.changed();
        let view = pane_id();
        let source = view.with("source");
        let title = view.with("title");

        for (size, focus_mode) in [
            (egui::vec2(1100., 720.), false),
            (egui::vec2(470., 520.), true),
            (desktop, true),
        ] {
            app.reader.focus_mode = focus_mode;
            let _ = render(&mut app, size, vec![]);
            let output = render(&mut app, size, vec![]);
            let body = ctx.read_response(source).unwrap().interact_rect;
            let title = ctx.read_response(title).unwrap().rect;
            assert!(title.bottom() < body.top(), "{title:?} overlaps {body:?}");
            assert!(body.height() > size.y * 0.65, "{body:?} at {size:?}");
            assert!((size.y - body.bottom()) < 42., "{body:?} at {size:?}");

            for edge in [body.top(), body.bottom()] {
                assert!(
                    output.shapes.iter().any(|shape| {
                        matches!(&shape.shape, egui::Shape::LineSegment { points, .. }
                            if points[0].y == points[1].y
                                && (points[0].y - edge).abs() <= 2.
                                && (points[0].x - points[1].x).abs() >= body.width() - 2.)
                    }),
                    "no divider at {edge} for {body:?}"
                );
            }
        }

        let body = ctx.read_response(source).unwrap().interact_rect;
        let pos = egui::pos2(body.center().x, body.bottom() - 15.);
        let pointer_button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = render(
            &mut app,
            desktop,
            vec![egui::Event::PointerMoved(pos), pointer_button(true)],
        );
        let _ = render(&mut app, desktop, vec![pointer_button(false)]);
        assert!(ctx.memory(|memory| memory.has_focus(source)));
        let _ = render(
            &mut app,
            desktop,
            vec![egui::Event::Text("Before save".into())],
        );
        assert!(app.editor.content.ends_with("Before save"));

        app.save();
        let started = Instant::now();
        while app.saving {
            assert!(started.elapsed() < Duration::from_secs(5));
            let _ = render(&mut app, desktop, vec![]);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.editor.id > 0);
        assert!(ctx.memory(|memory| memory.has_focus(source)));
        let _ = render(
            &mut app,
            desktop,
            vec![egui::Event::Text(" and after".into())],
        );
        assert!(app.editor.content.ends_with("Before save and after"));

        app.toggle_note_editing();
        let output = render(&mut app, desktop, vec![]);
        assert!(!app.reader.editing);
        assert!(output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == TEMPLATES[0].name
                && text.pos.y + text.galley.size().y < body.top())
        }));
        assert!(output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text.contains("Before save and after"))
        }));
    }
}
