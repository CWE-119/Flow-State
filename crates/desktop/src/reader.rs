mod blocks;
mod layout;
mod outline;
mod tour;
use crate::{
    app::{App, Page},
    document::{self, Document},
    shortcuts::{self, Action},
    theme,
};
pub(crate) use blocks::BlockAction;
use eframe::egui::{self, RichText};
use egui::text::{CCursor, CCursorRange};
use std::{collections::HashSet, sync::Arc};

#[derive(Default)]
pub struct Reader {
    ctx: egui::Context,
    pub(crate) vim: crate::vim::Vim,
    blocks: blocks::Blocks,
    pub editing: bool,
    pub(crate) single_pane: bool,
    live: layout::LivePreview,
    tour: tour::Tour,
    pub focus_mode: bool,
    pub paper: Paper,
    /// Turns off the colored heading bands and circled list markers.
    pub plain_headings: bool,
    pub templates: bool,
    editing_focus: bool,
    edit_scroll: Option<egui::Id>,
    preview_scroll: Option<egui::Id>,
    open_blocks: bool,
    block_query: String,
    block_choice: usize,
    block_trigger: Option<SlashTrigger>,
    pub(crate) latex_query: String,
    tag_draft: String,
    /// Related-note suggestions and the workspace state they were computed for.
    related: Option<(u64, Vec<crate::related::Suggestion>)>,
    /// Gallery templates go in a `$$` block instead of inline `$…$`.
    pub latex_block: bool,
    cached: Option<Arc<Document>>,
    pub collapsed: HashSet<usize>,
    pub(crate) jump: Option<usize>,
    pending_heading: Option<(i64, String)>,
    links_open: bool,
    pub backlinks: Vec<(i64, String)>,
    pub mentions: Vec<(i64, String)>,
    pub backlinks_for: Option<i64>,
    pub circuit: crate::circuit_canvas::InlineCircuitState,
    completion: InlineCompletion,
}

#[derive(Default)]
struct InlineCompletion {
    active: Option<flowstate_domain::completion::InlineSuggestion>,
    active_cursor: Option<usize>,
    dismissed: Option<(usize, usize)>,
    cache_rev: Option<u64>,
    note_titles: Vec<String>,
    citation_keys: Vec<String>,
    glossary_terms: Vec<String>,
    ai_busy: bool,
    ai_cursor: Option<usize>,
    ai_text: String,
    ai_cancel: flowstate_ai::Cancellation,
    ai_rx: Option<std::sync::mpsc::Receiver<crate::assistant::Message>>,
}

impl InlineCompletion {
    fn reset(&mut self) {
        self.ai_cancel.cancel();
        self.active = None;
        self.active_cursor = None;
        self.dismissed = None;
        self.ai_busy = false;
        self.ai_cursor = None;
        self.ai_text.clear();
        self.ai_rx = None;
    }

    fn poll_ai(&mut self) {
        let Some(rx) = &self.ai_rx else {
            return;
        };
        while let Ok(msg) = rx.try_recv() {
            match msg {
                crate::assistant::Message::Event(flowstate_ai::Event::Text(t)) => {
                    self.ai_text.push_str(&t);
                }
                crate::assistant::Message::Event(_) => {}
                crate::assistant::Message::Finished(res) => {
                    self.ai_busy = false;
                    if res.is_err() {
                        self.ai_text.clear();
                        self.ai_cursor = None;
                    }
                }
            }
        }
        if !self.ai_busy {
            self.ai_rx = None;
            let trimmed = self.ai_text.trim_matches('\r').trim_end();
            if !trimmed.is_empty()
                && let Some(cursor) = self.ai_cursor
            {
                self.active = Some(flowstate_domain::completion::InlineSuggestion {
                    preview: trimmed
                        .lines()
                        .next()
                        .unwrap_or(trimmed)
                        .chars()
                        .take(72)
                        .collect(),
                    insert_text: trimmed.to_owned(),
                    replace_chars: 0,
                    kind: flowstate_domain::completion::CompletionKind::Ai,
                });
                self.active_cursor = Some(cursor);
            }
        }
    }
}

struct SlashTrigger {
    range: CCursorRange,
    text: String,
    anchor: egui::Rect,
}

/// Device setting that turns heading bands and circled list markers off ("off") or on.
pub const HIGHLIGHT_SETTING: &str = "ui.note.highlight";

pub const SPLIT_SETTING: &str = "ui.note.split";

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
        self.blocks.invalidate();
    }
    pub fn reset(&mut self, editing: bool) {
        self.invalidate();
        self.vim.reset();
        self.blocks.scroll_to_cursor = false;
        egui::Popup::close_id(&self.ctx, pane_id().with("block-actions"));
        self.open_blocks = false;
        self.block_query.clear();
        self.block_choice = 0;
        self.block_trigger = None;
        self.latex_query.clear();
        egui::Popup::close_id(&self.ctx, pane_id().with("insert-popup"));
        egui::Popup::close_id(&self.ctx, pane_id().with("latex-popup"));
        let fields = [pane_id().with("title"), pane_id().with("source")];
        let scrolls = [
            self.edit_scroll.take(),
            self.preview_scroll.take(),
            self.live.reset(),
        ];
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
        self.circuit.reset_note();
        self.completion.reset();
        self.editing = editing;
        self.editing_focus = editing;
    }
    pub(crate) fn dismiss_completion(&mut self) -> bool {
        if self.completion.active.is_some() || self.completion.ai_busy {
            self.completion.ai_cancel.cancel();
            self.completion.ai_busy = false;
            self.completion.ai_rx = None;
            self.completion.ai_text.clear();
            self.completion.active = None;
            if let Some(cursor) = self.completion.active_cursor.take() {
                self.completion.dismissed = Some((cursor, 0));
            }
            true
        } else {
            false
        }
    }
    pub(crate) fn document(
        &mut self,
        text: &str,
        glossary: &crate::glossary::GlossaryIndex,
    ) -> Arc<Document> {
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
    ("Strikethrough", "~~", "text", "~~"),
    ("Inline code", "`", "code", "`"),
    ("Heading 1", "\n\n# ", "Title", "\n"),
    ("Heading 2", "\n\n## ", "Section title", "\n"),
    ("Heading 3", "\n\n### ", "Subsection", "\n"),
    ("Bullet list", "\n- ", "Item", "\n"),
    ("Numbered list", "\n1. ", "Item", "\n"),
    ("Quote", "\n> ", "Quote", "\n"),
    ("Divider", "\n\n---", "", "\n\n"),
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
    ("Inline equation", "$", "x^2", "$"),
    ("Code block", "\n\n```\n", "code", "\n```\n\n"),
    (
        "Plot with sliders",
        "\n\n```plot\n",
        "a = 2 from 0 to 4\ny = a*sin(x)\nx from -2*pi to 2*pi",
        "\n```\n\n",
    ),
    (
        "Calculus plot",
        "\n\n```plot\n",
        "c = 1 from -2 to 2\ny = x^2\nderivative of x^2\ntangent to x^2 at c\nintegral of x^2 from 0 to c\nx from -3 to 3",
        "\n```\n\n",
    ),
    (
        "Vector field plot",
        "\n\n```plot\n",
        "field (-y, x)\n(2*cos(t), 2*sin(t))\nx from -3 to 3\ny from -3 to 3",
        "\n```\n\n",
    ),
    (
        "3D surface plot",
        "\n\n```plot\n",
        "a = 1 from 0.3 to 2\nz = sin(a*x)*cos(a*y)\nx from -4 to 4\ny from -4 to 4",
        "\n```\n\n",
    ),
    (
        "Mermaid diagram",
        "\n\n```mermaid\n",
        "flowchart LR\n  A[Start] --> B[Review]",
        "\n```\n\n",
    ),
    (
        "WaveDrom timing diagram",
        "\n\n```wavedrom\n",
        "{ signal: [\n  { name: 'clk',  wave: 'p.....' },\n  { name: 'data', wave: 'x.34.x', data: ['A', 'B'] },\n  { name: 'req',  wave: '0.1..0' }\n]}",
        "\n```\n\n",
    ),
    (
        "CircuiTikZ diagram",
        "\n\n```circuitikz\n",
        "\\begin{circuitikz}\n  \\draw (0,0) to[V, l=$V_s$] (0,2)\n        (0,2) to[R, l=$R_1$] (3,2)\n        (3,2) to[R, l=$R_2$] (3,0)\n        (3,0) -- (0,0);\n\\end{circuitikz}",
        "\n```\n\n",
    ),
    (
        "Geometry diagram",
        "\n\n```geometry\n",
        "\\begin{tikzpicture}\n  \\draw (0,0) -- (5,0) -- (5,3) -- (0,0);\n  \\draw (5,0) node[right angle] {};\n  \\draw (0,0) node[angle arc] {$\\theta$};\n  \\draw[dashed, <->] (0,-0.6) -- node[midway, above] {$a = 5$} (5,-0.6);\n\\end{tikzpicture}",
        "\n```\n\n",
    ),
    (
        "Network topology",
        "\n\n```network\n",
        "\\begin{tikzpicture}\n  \\draw (0,2) node[client] (c1) {Client};\n  \\draw (3,2) node[router] (r1) {Router};\n  \\draw (6,2) node[server] (s1) {Server};\n  \\draw (9,2) node[database] (db1) {DB};\n  \\draw[->] (0.7,2) -- (2.3,2);\n  \\draw[<->] (3.7,2) -- (5.3,2);\n  \\draw[dashed, <->] (6.7,2) -- (8.3,2);\n\\end{tikzpicture}",
        "\n```\n\n",
    ),
    (
        "Schemdraw circuit",
        "\n\n```schemdraw\n",
        "import schemdraw\nimport schemdraw.elements as elm\n\nwith schemdraw.Drawing() as d:\n    elm.SourceV().up().label('5 V')\n    elm.Resistor().right().label('$R_1$')\n    elm.Capacitor().down().label('$C_1$')\n    elm.Line().left()",
        "\n```\n\n",
    ),
    (
        "OpenSCAD part",
        "\n\n```openscad\n",
        "// material: PLA\nwidth = 40;     // [10:100] Width (mm)\nheight = 20;    // [5:60] Height (mm)\nhole_d = 6;     // [2:20] Hole (mm)\n$fn = 64;\n\ndifference() {\n    cube([width, width, height]);\n    translate([width / 2, width / 2, -1]) cylinder(d = hole_d, h = height + 2);\n}",
        "\n```\n\n",
    ),
    (
        "SVG drawing",
        "\n\n```svg\n",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"80\">\n  <rect x=\"10\" y=\"10\" width=\"180\" height=\"60\" rx=\"10\" fill=\"#dbeafe\" stroke=\"#2563eb\"/>\n  <text x=\"100\" y=\"45\" text-anchor=\"middle\">Label</text>\n</svg>",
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

/// What a toolbar button, the Insert menu, or the LaTeX gallery adds to the note.
#[derive(Clone, Copy)]
enum Insert {
    Markdown {
        prefix: &'static str,
        example: &'static str,
        suffix: &'static str,
    },
    /// A LaTeX template. `block: None` uses a block at the start of a line.
    Latex {
        source: &'static str,
        block: Option<bool>,
    },
}

fn byte_index(text: &str, character: usize) -> usize {
    text.char_indices()
        .nth(character)
        .map_or(text.len(), |(byte, _)| byte)
}

fn apply_inline_completion(
    text: &mut String,
    cursor_char: usize,
    suggestion: &flowstate_domain::completion::InlineSuggestion,
) -> usize {
    let start_char = cursor_char.saturating_sub(suggestion.replace_chars);
    let start_byte = byte_index(text, start_char);
    let end_byte = byte_index(text, cursor_char);
    text.replace_range(start_byte..end_byte, &suggestion.insert_text);
    start_char + suggestion.insert_text.chars().count()
}

/// The slash already occupies an otherwise empty line. Reuse its surrounding
/// line breaks so inserting between paragraphs keeps their spacing.
fn slash_spacing<'a>(
    text: &str,
    at: usize,
    mut prefix: &'a str,
    mut suffix: &'a str,
) -> (&'a str, &'a str) {
    let (before, after) = text.split_at(at);
    if before.is_empty() {
        prefix = prefix.trim_start_matches('\n');
    } else {
        for ch in before
            .chars()
            .rev()
            .filter(|&c| c != '\r')
            .take_while(|&c| c == '\n')
        {
            let Some(rest) = prefix.strip_prefix(ch) else {
                break;
            };
            prefix = rest;
        }
    }
    for ch in after
        .chars()
        .filter(|&c| c != '\r')
        .take_while(|&c| c == '\n')
    {
        let Some(rest) = suffix.strip_suffix(ch) else {
            break;
        };
        suffix = rest;
    }
    (prefix, suffix)
}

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

/// Menus draw inactive widgets without borders; inputs and checkboxes need them.
fn outline_inputs(ui: &mut egui::Ui) {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.visuals_mut().widgets.inactive.bg_stroke = stroke;
}

/// One gallery entry: the rendered formula above its name.
/// Adds `- [[title]]` to the note's "Related" section, creating it at the end if needed.
fn add_related_link(content: &mut String, title: &str) {
    let item = format!("- [[{title}]]");
    let heading = "\n## Related\n";
    let padded = format!("\n{content}");
    match padded.find(heading) {
        Some(found) => {
            // The section runs to the next heading or the end of the note.
            let body = found + heading.len();
            let end = padded[body..]
                .find("\n#")
                .map_or(padded.len(), |offset| body + offset);
            let mut section = padded[body..end].trim_end().to_owned();
            if !section.is_empty() {
                section.push('\n');
            }
            section.push_str(&item);
            let rest = &padded[end..];
            let updated = format!("{}{section}{}{rest}", &padded[..body], "\n");
            *content = updated[1..].to_owned();
        }
        None => {
            let trimmed = content.trim_end().to_owned();
            *content = format!("{trimmed}\n\n## Related\n\n{item}\n");
        }
    }
}

/// One template in the LaTeX dropdown: its name and a rendered preview.
fn latex_row(
    ui: &mut egui::Ui,
    template: &crate::latex::Template,
    highlighted: bool,
) -> egui::Response {
    let width = ui.available_width().max(280.);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 34.), egui::Sense::hover());
    let background = ui.painter().add(egui::Shape::Noop);
    let response = ui
        .interact(
            rect,
            ui.id().with(("latex-template", template.name)),
            egui::Sense::click(),
        )
        .on_hover_text(format!("${}$  ·  Shift+click for a block", template.source))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(8., 2.)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        row.label(template.name);
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let room = egui::vec2(ui.available_width().min(150.), 28.);
            crate::math::show_fitted(ui, template.source, false, Some(room));
        });
    }
    let visuals = ui.visuals();
    if response.hovered() || highlighted {
        ui.painter().set(
            background,
            egui::Shape::rect_filled(rect, 4, visuals.widgets.hovered.weak_bg_fill),
        );
    }
    response
}

impl App {
    pub(crate) fn keep_vim_focus(&self, ctx: &egui::Context) -> bool {
        if self.page != Page::Notes
            || !self.has_editor
            || !self.reader.editing
            || !self.reader.vim.enabled()
        {
            return false;
        }
        let id = pane_id().with("source");
        ctx.memory_mut(|memory| {
            if memory.has_focus(id) {
                true
            } else if memory.focused().is_none() && memory.had_focus_last_frame(id) {
                memory.request_focus(id);
                true
            } else {
                false
            }
        })
    }

    pub(crate) fn open_note_insert(&mut self) {
        if self.page == Page::Notes && self.has_editor && self.reader.editing {
            self.reader.block_trigger = None;
            self.reader.open_blocks = true;
        }
    }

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
        if !self.has_editor && !self.restore_session() {
            self.library(ui);
            return;
        }
        self.note_tabs(ui);
        self.beside_panel(ui);
        let full = ui.available_rect_before_wrap();
        let mut area = full;
        if area.width() > 1920. {
            area.set_width(1920.);
            area.set_center(full.center());
        }
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(area).id("note-page"));
        page.shrink_clip_rect(area);
        self.note_page(&mut page);
        ui.advance_cursor_after_rect(full);
    }

    fn preview(&mut self, ui: &mut egui::Ui, live: bool) {
        let doc = self
            .reader
            .document(&self.editor.content, &self.glossary.index);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(pane_id().with("preview"))
            .min_scrolled_height(0.)
            .auto_shrink([false, false]);
        if live {
            scroll = self.reader.live.follow_source(scroll);
        }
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
        let mut tops = Vec::new();
        let mut block_anchors = Vec::new();
        let mut circuit_outcome = crate::circuit_canvas::CircuitOutcome::default();
        let preview = scroll.show(ui, |ui| {
            let content_origin_y = ui.cursor().top();
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(20, 0))
                .show(ui, |ui| {
                    reading_column(ui, |ui| {
                        ui.add_space(16.);
                        let body = ui.next_widget_position();
                        let body_width = ui.available_width();
                        let paper = ui.painter().add(egui::Shape::Noop);
                        if self.editor.content.trim().is_empty() {
                            if live {
                                ui.label(
                                    RichText::new("Your preview will appear here as you write.")
                                        .weak(),
                                );
                            } else if ui.link("Start writing").clicked() {
                                self.start_editing();
                            }
                        } else {
                            let collapsed = if live {
                                &mut self.reader.live.collapsed
                            } else {
                                &mut self.reader.collapsed
                            };
                            let plain = self.reader.plain_headings;
                            let caps =
                                document::RenderCapabilities::from_plugins(&self.feature_plugins);
                            if live {
                                let (l, layout) = document::layout_positions(|| {
                                    doc.show_with_circuit(
                                        ui, collapsed, jump, true, !plain, caps, None,
                                    )
                                });
                                link = l;
                                tops = layout.headings;
                                block_anchors = layout
                                    .blocks
                                    .into_iter()
                                    .map(|(line, screen_y)| {
                                        (line, (screen_y - content_origin_y).max(0.0))
                                    })
                                    .collect();
                            } else {
                                let mut host = crate::circuit_canvas::InlineHost::new(
                                    &mut self.reader.circuit,
                                    self.annotations.editing,
                                );
                                (link, tops) = document::heading_positions(|| {
                                    doc.show_with_circuit(
                                        ui,
                                        collapsed,
                                        jump,
                                        true,
                                        !plain,
                                        caps,
                                        Some(&mut host),
                                    )
                                });
                                circuit_outcome = host.outcome;
                            }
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
                        if live {
                            ui.add_space(24.);
                            return;
                        }
                        self.annotation_overlay(ui, note_id, rect);
                        ui.add_space(24.);
                        if self.editor.id != 0 && ui.link("References").clicked() {
                            self.show_backlinks();
                        }
                        self.related_notes(ui);
                        ui.add_space(24.);
                    });
                });
        });
        if live {
            self.reader.live.rendered(
                ui,
                preview.id,
                preview.state.offset.y,
                preview.content_size.y - preview.inner_rect.height(),
                #[cfg(test)]
                preview.inner_rect.top(),
                &block_anchors,
            );
        } else {
            self.reader.preview_scroll = Some(preview.id);
            self.apply_circuit_outcome(circuit_outcome);
        }
        let title = if self.editor.title.trim().is_empty() {
            "Untitled".to_owned()
        } else {
            self.editor.title.clone()
        };
        let outline = self.outline_rail(
            ui.ctx(),
            &doc,
            &tops,
            outline::Outline {
                id: pane_id().with(if live { "live-outline" } else { "outline" }),
                view: preview.inner_rect,
                title: &title,
                tabs: true,
            },
        );
        self.apply_outline(ui.ctx(), outline);
        if let Some(equation) = link
            .as_deref()
            .and_then(|destination| destination.strip_prefix(document::TUTOR_LINK))
        {
            self.assistant.scope = crate::assistant::Scope::Note;
            self.assistant.prompt = format!(
                "{}\n\nThe step checker flagged this equation:\n$${equation}$$",
                crate::assistant::TUTOR_HINT
            );
            self.assistant.open = true;
        } else if let Some(change) = link
            .as_deref()
            .and_then(|destination| destination.strip_prefix(crate::cad::APPLY_LINK))
        {
            self.apply_cad_values(change);
        } else if let Some(destination) = link {
            self.follow_note_link(&destination, ui.ctx().content_rect().width());
            ui.ctx().request_repaint();
        }
    }

    fn note_header(
        &mut self,
        ui: &mut egui::Ui,
        view: egui::Id,
        doc: Option<&Document>,
        can_split: bool,
    ) {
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
                if self.reader.editing
                    && can_split
                    && ui
                        .selectable_label(!self.reader.single_pane, "Split")
                        .on_hover_text(format!(
                            "{} · {}",
                            if self.reader.single_pane {
                                "Show Edit and Preview side by side"
                            } else {
                                "Use the full width for editing"
                            },
                            shortcuts::hint(ui.ctx(), Action::SplitEditor)
                        ))
                        .clicked()
                {
                    self.toggle_split_editor();
                }
                if self.reader.focus_mode && ui.button("Exit focus").on_hover_text("Esc").clicked()
                {
                    self.toggle_reading_focus();
                }
                if !self.reader.focus_mode
                    && self.plugin_enabled(flowstate_domain::FeaturePlugin::AcademicLinter)
                {
                    self.problems_badge(ui);
                }
                if !self.reader.editing
                    && !self.reader.focus_mode
                    && let Some(doc) = doc
                    && doc.headings().next().is_some()
                {
                    Self::outline_menu(ui, doc, "Outline", &mut self.reader.jump);
                }
                if !self.reader.editing && !self.reader.focus_mode && ui.available_width() > 420. {
                    ui.add_space(4.);
                    self.note_icons(ui);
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
        if !self.reader.focus_mode {
            self.note_meta(ui, doc);
        }
        if self.reader.editing {
            if !can_split || self.reader.single_pane {
                self.format_toolbar(ui, view.with("source"));
            }
        } else {
            self.annotation_tools(ui, self.editor.id);
        }
    }

    /// Notes that share words and tags with this one but aren't linked yet.
    fn related_notes(&mut self, ui: &mut egui::Ui) {
        if self.editor.id == 0 {
            return;
        }
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            self.editor.id.hash(&mut hasher);
            for note in &self.workspace.notes {
                (note.id, note.revision).hash(&mut hasher);
            }
            hasher.finish()
        };
        if self
            .reader
            .related
            .as_ref()
            .is_none_or(|(cached, _)| *cached != key)
        {
            let found = crate::related::related(&self.workspace.notes, self.editor.id, 4);
            self.reader.related = Some((key, found));
        }
        let Some((_, suggestions)) = &self.reader.related else {
            return;
        };
        if suggestions.is_empty() {
            return;
        }
        let mut open = None;
        let mut link = None;
        ui.add_space(20.);
        theme::tracking(ui, "RELATED NOTES", 10., 1.0);
        ui.add_space(4.);
        for suggestion in suggestions {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 8))
                .fill(ui.visuals().faint_bg_color)
                .corner_radius(6)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 130.).max(120.));
                            if ui.link(RichText::new(&suggestion.title).strong()).clicked() {
                                open = Some(suggestion.id);
                            }
                            ui.add(
                                egui::Label::new(RichText::new(&suggestion.reason).small().weak())
                                    .truncate(),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button("Link")
                                .on_hover_text(
                                    "Adds a [[link]] under “Related” at the end of this note",
                                )
                                .clicked()
                            {
                                link = Some(suggestion.title.clone());
                            }
                        });
                    });
                });
            ui.add_space(4.);
        }
        if let Some(title) = link {
            add_related_link(&mut self.editor.content, &title);
            self.changed();
        }
        if let Some(id) = open {
            self.open_note(id);
        }
    }

    /// Icon actions beside the title, as in the web editor's header.
    fn note_icons(&mut self, ui: &mut egui::Ui) {
        use crate::widgets::{Icon, toggle_icon};
        let saved = self.editor.id != 0;
        if ui
            .add_enabled_ui(saved, |ui| {
                toggle_icon(ui, false, Icon::Trash, "Move to Trash…")
            })
            .inner
            .clicked()
        {
            self.explorer.delete_note = Some(self.editor.id);
        }
        if ui
            .add_enabled_ui(saved, |ui| {
                toggle_icon(ui, self.versions_open, Icon::History, "Version history")
            })
            .inner
            .clicked()
        {
            self.send(flowstate_application::Command::Versions(self.editor.id));
        }
        let focus = shortcuts::hint(ui.ctx(), Action::Focus);
        if toggle_icon(
            ui,
            self.reader.focus_mode,
            Icon::Focus,
            &format!("Reading focus ({focus})"),
        )
        .clicked()
        {
            self.toggle_reading_focus();
        }
        if toggle_icon(
            ui,
            !self.reader.plain_headings,
            Icon::Highlight,
            "Highlight headings & bullet points",
        )
        .clicked()
        {
            self.toggle_highlight();
        }
    }

    pub fn toggle_highlight(&mut self) {
        self.reader.plain_headings = !self.reader.plain_headings;
        self.send(flowstate_application::Command::SetSetting {
            key: HIGHLIGHT_SETTING.into(),
            value: if self.reader.plain_headings {
                "off"
            } else {
                "on"
            }
            .into(),
        });
    }

    /// Pin, importance and tags under the title, editable in place like the web app.
    fn note_meta(&mut self, ui: &mut egui::Ui, doc: Option<&Document>) {
        use crate::widgets::{Icon, TagClick, flag_chip, tag_chip};
        let mut changed = false;
        let mut filter = None;
        let mut remove = None;
        ui.add_space(2.);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6., 6.);
            let accent = ui.visuals().hyperlink_color;
            let pinned = self.editor.pinned;
            if flag_chip(
                ui,
                pinned,
                Icon::Pin,
                if pinned { "Pinned" } else { "Pin" },
                accent,
            )
            .on_hover_text("Pinned notes stay at the top of their folder")
            .clicked()
            {
                self.editor.pinned = !pinned;
                changed = true;
            }
            let important = self.editor.important;
            if flag_chip(ui, important, Icon::Star, "Important", theme::IMPORTANT)
                .on_hover_text("Important notes are starred in the Explorer")
                .clicked()
            {
                self.editor.important = !important;
                changed = true;
            }
            changed |= self.stage_chip_menu(ui);
            for tag in self.editor.tag_list() {
                match tag_chip(ui, tag, "Show notes with this tag") {
                    TagClick::Clicked => filter = Some(tag.to_owned()),
                    TagClick::Remove => remove = Some(tag.to_owned()),
                    TagClick::None => {}
                }
            }
            changed |= self.add_tag_menu(ui);
            let flagged = doc.map(Document::flagged_steps).unwrap_or_default();
            if let Some(&first) = flagged.first() {
                let label = match flagged.len() {
                    1 => "1 step to recheck".to_owned(),
                    n => format!("{n} steps to recheck"),
                };
                if flag_chip(ui, true, Icon::Warning, &label, theme::IMPORTANT)
                    .on_hover_text(
                        "The step checker found a line that doesn't follow. Click to see it.",
                    )
                    .clicked()
                {
                    if self.reader.editing {
                        self.toggle_note_editing();
                    }
                    if let Some(section) = doc.and_then(|doc| doc.section_of(first)) {
                        self.reader.collapsed.remove(&section);
                    }
                    self.reader.jump = Some(first);
                }
            }
        });
        if let Some(tag) = remove {
            let tags: Vec<&str> = self.editor.tag_list().filter(|t| *t != tag).collect();
            self.editor.tags = tags.join(", ");
            changed = true;
        }
        if let Some(tag) = filter {
            self.explorer
                .show_tag(&tag, ui.ctx().content_rect().width());
        }
        if changed {
            self.changed();
        }
    }

    /// Knowledge lifecycle chip (`Captured → Processing → Structured → Validated → Mastered`).
    fn stage_chip_menu(&mut self, ui: &mut egui::Ui) -> bool {
        use flowstate_domain::KnowledgeStage;
        let current = self.editor.stage;
        let color = theme::stage_color(current);
        let id = pane_id().with("stage-menu");
        let label = format!("● {} · {}/5", current.label(), current.step_index());
        let active = current != KnowledgeStage::Captured;
        let button = crate::widgets::chip(ui, &label, Some(color), active, egui::Sense::click())
            .on_hover_text(format!(
                "Knowledge lifecycle ({}): {} · Click to update stage",
                current.label(),
                current.description()
            ));
        let mut next_stage = None;
        egui::Popup::menu(&button)
            .id(id)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(270.)
            .show(|ui| {
                ui.set_min_width(270.);
                ui.label(RichText::new("Knowledge lifecycle").small().strong().weak());
                ui.add_space(4.);
                for stage in KnowledgeStage::ALL {
                    let selected = stage == current;
                    let stage_color = theme::stage_color(stage);
                    let row = ui
                        .horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(8., 14.), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 3.5, stage_color);
                            let text = format!(
                                "{}. {}{}",
                                stage.step_index(),
                                stage.label(),
                                if selected { "  ✓" } else { "" }
                            );
                            ui.selectable_label(selected, text)
                                .on_hover_text(stage.description())
                        })
                        .inner;
                    if row.clicked() {
                        next_stage = Some(stage);
                        ui.close();
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if current != KnowledgeStage::Mastered {
                        let target = current.next();
                        if ui.button(format!("Advance → {}", target.label())).clicked() {
                            next_stage = Some(target);
                            ui.close();
                        }
                    }
                    if current != KnowledgeStage::Captured {
                        let target = current.prev();
                        let label = if current == KnowledgeStage::Mastered {
                            "Return to review ←".to_owned()
                        } else {
                            format!("← {}", target.label())
                        };
                        if ui.button(label).clicked() {
                            next_stage = Some(target);
                            ui.close();
                        }
                    }
                });
            });
        if let Some(stage) = next_stage
            && stage != self.editor.stage
        {
            self.editor.stage = stage;
            true
        } else {
            false
        }
    }

    /// The "+ Tag" dropdown: type a new tag or pick one the workspace already uses.
    fn add_tag_menu(&mut self, ui: &mut egui::Ui) -> bool {
        let id = pane_id().with("add-tag");
        let field = id.with("field");
        let was_open = egui::Popup::is_id_open(ui.ctx(), id);
        let button = crate::widgets::chip(ui, "+ Tag", None, was_open, egui::Sense::click())
            .on_hover_text("Add a tag");
        if button.clicked() && !was_open {
            self.reader.tag_draft.clear();
        }
        let mut add = None;
        egui::Popup::menu(&button)
            .id(id)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(240.)
            .show(|ui| {
                ui.set_min_width(240.);
                if !was_open {
                    ui.memory_mut(|memory| memory.request_focus(field));
                }
                outline_inputs(ui);
                let input = ui.add(
                    crate::widgets::field(&mut self.reader.tag_draft)
                        .id(field)
                        .hint_text("New tag, then Enter")
                        .desired_width(ui.available_width())
                        .char_limit(60),
                );
                if input.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !self.reader.tag_draft.trim().is_empty()
                {
                    add = Some(std::mem::take(&mut self.reader.tag_draft));
                    ui.memory_mut(|memory| memory.request_focus(field));
                }
                let draft = self
                    .reader
                    .tag_draft
                    .trim()
                    .trim_start_matches('#')
                    .to_lowercase();
                let present: Vec<String> = self.editor.tag_list().map(str::to_lowercase).collect();
                let suggestions: Vec<&(String, usize)> = self
                    .explorer
                    .tags()
                    .iter()
                    .filter(|(tag, _)| {
                        let tag = tag.to_lowercase();
                        !present.contains(&tag) && tag.contains(&draft)
                    })
                    .take(8)
                    .collect();
                if !suggestions.is_empty() {
                    ui.add_space(4.);
                    ui.label(RichText::new("Existing tags").small().weak());
                    for (tag, count) in suggestions {
                        if ui
                            .add(
                                egui::Button::new(format!("#{tag}"))
                                    .shortcut_text(count.to_string())
                                    .frame_when_inactive(false),
                            )
                            .clicked()
                        {
                            add = Some(tag.clone());
                        }
                    }
                }
            });
        add.is_some_and(|text| self.add_tags(&text))
    }

    /// Adds comma-separated tags the note doesn't have yet.
    fn add_tags(&mut self, text: &str) -> bool {
        let mut tags: Vec<String> = self.editor.tag_list().map(str::to_owned).collect();
        let before = tags.len();
        for tag in text
            .split(',')
            .map(|tag| tag.trim().trim_start_matches('#').trim())
            .filter(|tag| !tag.is_empty())
        {
            if !tags
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(tag))
            {
                tags.push(tag.to_owned());
            }
        }
        if tags.len() == before {
            return false;
        }
        self.editor.tags = tags.join(", ");
        true
    }

    fn outline_menu(ui: &mut egui::Ui, doc: &Document, label: &str, jump: &mut Option<usize>) {
        ui.menu_button(label, |ui| {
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
                                *jump = Some(index);
                                ui.close();
                            }
                        });
                    }
                });
        });
    }

    fn template_choices(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Edit a copy of the editor tour").clicked() {
                self.start_editor_tour_copy();
            }
            if ui
                .button("New engineering project")
                .on_hover_text(
                    "A folder with Requirements, Specifications, Calculations, Material \
                     selection, Manufacturing and a parametric CAD model",
                )
                .clicked()
            {
                self.start_engineering_project();
            }
        });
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

    fn start_engineering_project(&mut self) {
        if !self.can_replace_editor() {
            self.fail("Save the current note before starting a project");
            return;
        }
        let mut name = "Engineering project".to_string();
        let mut number = 2;
        while self.explorer.has_folder(None, &name) {
            name = format!("Engineering project {number}");
            number += 1;
        }
        let notes = crate::cad::project::notes();
        let open = notes.len() - 1;
        self.send(flowstate_application::Command::CreateProject {
            name,
            parent: None,
            notes,
            open,
        });
        self.reader.templates = false;
    }

    /// Writes values chosen in a CAD panel back into the block's code.
    fn apply_cad_values(&mut self, change: &str) {
        let Some((old, new)) = change.split_once('\u{0}') else {
            return;
        };
        match self.editor.content.find(old) {
            Some(at) => {
                self.editor.content.replace_range(at..at + old.len(), new);
                self.changed();
                self.info("Wrote the new values into the CAD code");
            }
            None => self.fail("The CAD code changed in the meantime; apply the values again"),
        }
    }

    fn apply_circuit_outcome(&mut self, outcome: crate::circuit_canvas::CircuitOutcome) {
        if let Some((block_index, kind, text)) = outcome.open_block {
            if let Some(range) =
                flowstate_domain::circuitikz::locate_circuit_block(&self.editor.content, &text)
            {
                let diagram = flowstate_domain::circuitikz::CircuitDiagram::parse(kind, &text);
                self.reader
                    .circuit
                    .open_preview_block(block_index, range, diagram, &text);
            } else {
                self.fail("Could not locate circuit block in note source");
            }
        }
        if let Some((range, new_body)) = outcome.replace_block
            && let Some((updated, new_range)) = flowstate_domain::circuitikz::replace_circuit_block(
                &self.editor.content,
                range,
                &new_body,
            )
        {
            self.editor.content = updated;
            if let Some(active) = &mut self.reader.circuit.active {
                active.source_range = new_range;
            }
            self.changed();
        }
        if let Some((msg, is_error)) = outcome.status {
            if is_error {
                self.fail(msg);
            } else {
                self.info(msg);
            }
        }
        if outcome.closed_dirty && (self.dirty() || self.editor.id == 0) {
            self.save();
        }
    }

    pub fn insert_circuitikz_diagram(&mut self) {
        if !self.has_editor {
            return;
        }
        let template = flowstate_domain::circuitikz::TEMPLATES[0].source.trim();
        let fence = format!("```circuitikz\n{template}\n```");
        if !self.editor.content.is_empty() && !self.editor.content.ends_with('\n') {
            self.editor.content.push('\n');
        }
        if !self.editor.content.is_empty() {
            self.editor.content.push('\n');
        }
        self.editor.content.push_str(&fence);
        self.editor.content.push('\n');
        self.changed();
        if !self.reader.editing {
            let doc = self
                .reader
                .document(&self.editor.content, &self.glossary.index);
            if let Some((index, text)) = doc.last_circuit_block()
                && let Some(range) =
                    flowstate_domain::circuitikz::locate_circuit_block(&self.editor.content, &text)
            {
                let diagram = flowstate_domain::circuitikz::CircuitDiagram::parse(
                    flowstate_domain::circuitikz::DiagramKind::Circuitikz,
                    &text,
                );
                self.reader
                    .circuit
                    .open_preview_block(index, range, diagram, &text);
            }
        }
    }

    pub fn start_editing(&mut self) {
        if self.page == Page::Notes && self.has_editor && !self.reader.editing {
            if self.annotations.editing {
                self.info("Turn off annotation mode before editing the note.");
                return;
            }
            self.reader.circuit.active = None;
            self.reader.editing = true;
            self.reader.editing_focus = true;
            self.reader.vim.reset();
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
        self.reader.circuit.active = None;
        self.reader.editing = false;
        egui::Popup::close_id(&self.reader.ctx, pane_id().with("block-actions"));
        self.reader.blocks = Default::default();
        self.reader.open_blocks = false;
        self.reader.block_trigger = None;
        egui::Popup::close_id(&self.reader.ctx, pane_id().with("insert-popup"));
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
                .default_width(540_f32.min((ctx.content_rect().width() - 48.).max(200.)))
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
            crate::widgets::field(&mut self.editor.title)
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
        self.reader.completion.poll_ai();
        let vim_enabled = self.reader.vim.enabled();
        let blocked = self.command_palette.is_open() || egui::Popup::is_any_open(ui.ctx());

        // Accept active inline completion with Tab, or trigger Tier-1 AI completion with Ctrl+Space,
        // before TextEdit consumes keyboard focus or inserts a literal tab.
        let mut accepted_completion = false;
        if !blocked
            && self.reader.vim.inserting()
            && ui.memory(|m| m.has_focus(id))
            && let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id)
            && let Some(range) = state.cursor.char_range()
            && let Some(caret) = range.single()
        {
            if let Some(suggestion) = self.reader.completion.active.clone()
                && self.reader.completion.active_cursor == Some(caret.index)
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
            {
                let new_caret =
                    apply_inline_completion(&mut self.editor.content, caret.index, &suggestion);
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(new_caret))));
                state.store(ui.ctx(), id);
                self.reader.completion.reset();
                self.changed();
                accepted_completion = true;
            } else if self.plugin_enabled(flowstate_domain::FeaturePlugin::AiAssistant)
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Space))
            {
                self.trigger_ai_inline_completion(ui.ctx(), caret.index);
            }
        }

        let input = self
            .reader
            .vim
            .input(ui.ctx(), id, &mut self.editor.content, blocked);
        let normal = self.reader.vim.normal_mode();
        if normal {
            ui.visuals_mut().text_cursor.blink = false;
        }
        let output = egui::TextEdit::multiline(&mut self.editor.content)
            .id(id)
            .font(egui::FontId::monospace(self.font_size))
            .frame(false)
            .margin(egui::Margin::symmetric(20, 12))
            .desired_width(f32::INFINITY)
            .desired_rows(1)
            .min_size(egui::vec2(0., height))
            .cursor_at_end(!vim_enabled)
            .hint_text("Write Markdown…")
            .show(ui);
        if input.changed || output.response.changed() {
            self.changed();
            if self.reader.completion.ai_busy {
                self.reader.completion.ai_cancel.cancel();
                self.reader.completion.ai_busy = false;
                self.reader.completion.ai_rx = None;
            }
        }
        if accepted_completion {
            output.response.request_focus();
        }
        if self.reader.live.active {
            self.reader.live.record_source_lines(&output);
        }
        if std::mem::take(&mut self.reader.editing_focus) {
            output.response.request_focus();
        }
        if let Some((target_id, line, col)) = self.linter.pending_jump
            && (target_id == 0 || target_id == self.editor.id)
        {
            self.linter.pending_jump = None;
            let char_offset =
                flowstate_domain::linter::line_col_to_char_offset(&self.editor.content, line, col);
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(char_offset))));
            state.store(ui.ctx(), id);
            output.response.request_focus();
            self.reader.blocks.scroll_to_cursor = true;
        }
        if output.response.has_focus()
            && let Some(range) = output.cursor_range
        {
            let cursor_rect = output
                .galley
                .pos_from_cursor(range.primary)
                .translate(output.galley_pos.to_vec2());
            if normal && range.is_empty() && !blocked {
                let mut block = cursor_rect;
                block.set_width(self.font_size * 0.6);
                ui.painter().rect_filled(
                    block,
                    1.,
                    ui.visuals().text_cursor.stroke.color.gamma_multiply(0.3),
                );
            }
            if !blocked
                && output.response.changed()
                && self.reader.vim.inserting()
                && let Some(cursor) = range.single()
                && ui.input(|input| {
                    input.events.iter().any(
                        |event| matches!(event, egui::Event::Text(text) if text.starts_with('/')),
                    )
                })
            {
                let text = &self.editor.content;
                let byte = text
                    .char_indices()
                    .nth(cursor.index)
                    .map_or(text.len(), |(byte, _)| byte);
                let line = text[..byte].rsplit('\n').next().unwrap_or_default();
                if line
                    .strip_prefix('/')
                    .is_some_and(|query| !query.contains('/'))
                    && line.len() <= 60
                    && (byte == text.len() || text[byte..].starts_with(['\n', '\r']))
                {
                    let start = CCursor::new(cursor.index - line.chars().count());
                    self.reader.block_trigger = Some(SlashTrigger {
                        range: CCursorRange::two(start, cursor),
                        text: line.to_owned(),
                        anchor: output
                            .galley
                            .pos_from_cursor(start)
                            .translate(output.galley_pos.to_vec2()),
                    });
                    self.reader.open_blocks = true;
                    ui.ctx().request_repaint();
                }
            }
            if vim_enabled {
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        id,
                        egui::EventFilter {
                            escape: true,
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            ..Default::default()
                        },
                    );
                });
                if output.response.clicked() || output.response.drag_started() {
                    self.reader.vim.mouse_selection();
                }
            }
            if std::mem::take(&mut self.reader.blocks.scroll_to_cursor) || input.moved {
                ui.scroll_to_rect(cursor_rect, None);
            }
            if !blocked
                && !self.reader.live.active
                && let Some((span, source)) =
                    crate::latex::math_at(&self.editor.content, range.primary.index)
            {
                self.equation_preview(ui, &output, &span, &source);
            }
            if !blocked
                && self.reader.vim.inserting()
                && let Some(caret) = range.single()
            {
                self.show_inline_completion(ui, id, caret.index, cursor_rect);
            } else {
                self.reader.completion.active = None;
            }
            let range = range.as_sorted_char_range();
            self.assistant.selection = self
                .editor
                .content
                .chars()
                .skip(range.start)
                .take(range.len())
                .collect();
        } else {
            self.reader.completion.active = None;
        }
        self.block_handle(ui, &output);
    }

    fn trigger_ai_inline_completion(&mut self, ctx: &egui::Context, cursor_char: usize) {
        let Some((provider, key)) = self.active_chat_provider() else {
            self.info(
                "Configure Local AI or an AI provider in Settings → AI for inline AI completion",
            );
            return;
        };
        let (prompt, context) = flowstate_domain::completion::build_ai_completion_prompt(
            &self.editor.title,
            &self.editor.content,
            cursor_char,
        );
        self.reader.completion.ai_cancel.cancel();
        self.reader.completion.ai_cancel = flowstate_ai::Cancellation::default();
        self.reader.completion.ai_busy = true;
        self.reader.completion.ai_cursor = Some(cursor_char);
        self.reader.completion.ai_text.clear();
        self.reader.completion.dismissed = None;
        let cancel = self.reader.completion.ai_cancel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.reader.completion.ai_rx = Some(rx);
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let req = flowstate_ai::Request {
                prompt,
                context,
                max_tokens: 180,
            };
            let result = flowstate_ai::generate(&provider, &req, &key, &cancel, |event| {
                let _ = tx.send(crate::assistant::Message::Event(event));
                wake.request_repaint();
            });
            let _ = tx.send(crate::assistant::Message::Finished(
                result.map_err(|e| e.to_string()),
            ));
            wake.request_repaint();
        });
    }

    fn show_inline_completion(
        &mut self,
        ui: &mut egui::Ui,
        source_id: egui::Id,
        cursor_char: usize,
        cursor_rect: egui::Rect,
    ) {
        let content_len = self.editor.content.len();
        if self.reader.completion.dismissed == Some((cursor_char, content_len)) {
            self.reader.completion.active = None;
            return;
        }
        if self
            .reader
            .completion
            .dismissed
            .is_some_and(|(c, l)| c != cursor_char || (l != 0 && l != content_len))
        {
            self.reader.completion.dismissed = None;
        }
        if self.reader.completion.dismissed == Some((cursor_char, 0)) {
            // Stamp content length right after Esc dismiss so typing clears it cleanly.
            self.reader.completion.dismissed = Some((cursor_char, content_len));
            self.reader.completion.active = None;
            return;
        }

        if self.reader.completion.cache_rev != Some(self.workspace_rev) {
            self.reader.completion.note_titles = self
                .workspace
                .notes
                .iter()
                .filter(|n| n.id != self.editor.id)
                .map(|n| n.title.clone())
                .collect();
            self.reader.completion.citation_keys = self
                .workspace
                .readings
                .iter()
                .filter_map(|r| r.citation.as_ref().map(|c| c.key.clone()))
                .filter(|k| !k.is_empty())
                .collect();
            self.reader.completion.glossary_terms = self
                .workspace
                .glossary
                .iter()
                .map(|g| g.term.clone())
                .collect();
            self.reader.completion.cache_rev = Some(self.workspace_rev);
        }

        // Keep an active AI suggestion if the cursor hasn't moved; otherwise compute instant Tier-0.
        let keep_ai = self
            .reader
            .completion
            .active
            .as_ref()
            .is_some_and(|s| s.kind == flowstate_domain::completion::CompletionKind::Ai)
            && self.reader.completion.active_cursor == Some(cursor_char);
        if !keep_ai {
            let tier0 = flowstate_domain::completion::suggest(
                &self.editor.content,
                cursor_char,
                &self.reader.completion.note_titles,
                &self.reader.completion.citation_keys,
                &self.reader.completion.glossary_terms,
            );
            self.reader.completion.active = tier0;
            self.reader.completion.active_cursor =
                self.reader.completion.active.as_ref().map(|_| cursor_char);
        }

        let ai_busy = self.reader.completion.ai_busy;
        let Some(suggestion) = self.reader.completion.active.clone() else {
            if ai_busy {
                let anchor = egui::pos2(cursor_rect.left(), cursor_rect.bottom() + 4.);
                egui::Area::new(pane_id().with("inline-completion-pill"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(anchor)
                    .interactable(false)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Completing… (Esc to cancel)").small().weak(),
                                );
                            });
                        });
                    });
            }
            return;
        };

        let anchor = egui::pos2(
            cursor_rect
                .left()
                .min((ui.ctx().content_rect().right() - 320.).max(20.)),
            cursor_rect.bottom() + 4.,
        );
        let mut clicked_accept = false;
        let mut clicked_dismiss = false;
        egui::Area::new(pane_id().with("inline-completion-pill"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(suggestion.kind.badge())
                                    .small()
                                    .strong()
                                    .color(ui.visuals().hyperlink_color),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(&suggestion.preview).monospace().small(),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Press Tab or click to accept")
                                .clicked()
                            {
                                clicked_accept = true;
                            }
                            ui.label(RichText::new("Tab").monospace().small().weak());
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("×").small().weak())
                                        .frame(false),
                                )
                                .on_hover_text("Dismiss (Esc)")
                                .clicked()
                            {
                                clicked_dismiss = true;
                            }
                        });
                    });
            });

        if clicked_accept {
            let new_caret =
                apply_inline_completion(&mut self.editor.content, cursor_char, &suggestion);
            let mut state = egui::TextEdit::load_state(ui.ctx(), source_id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(new_caret))));
            state.store(ui.ctx(), source_id);
            ui.memory_mut(|m| m.request_focus(source_id));
            self.reader.completion.reset();
            self.changed();
        } else if clicked_dismiss {
            self.reader.completion.active = None;
            self.reader.completion.dismissed = Some((cursor_char, content_len));
        }
    }

    fn note_insert_menu(&mut self, ui: &mut egui::Ui, source_id: egui::Id) {
        let button = ui
            .button("Insert")
            .on_hover_text(shortcuts::hint(ui.ctx(), Action::InsertBlock));
        let id = pane_id().with("insert-popup");
        let search = id.with("search");
        let requested = std::mem::take(&mut self.reader.open_blocks);
        let was_open = egui::Popup::is_id_open(ui.ctx(), id);
        let opening = requested || (button.clicked() && !was_open);
        if opening {
            if !requested {
                self.reader.block_trigger = None;
            }
            self.reader.block_query = self
                .reader
                .block_trigger
                .as_ref()
                .map_or_else(String::new, |trigger| trigger.text[1..].to_owned());
            self.reader.block_choice = 0;
        }
        let mut selection = None;
        let mut popup = egui::Popup::menu(&button);
        if let Some(trigger) = &self.reader.block_trigger {
            popup = popup.anchor(trigger.anchor).gap(4.);
        }
        popup
            .id(id)
            .open_memory(if requested {
                Some(egui::SetOpenCommand::Bool(true))
            } else {
                button.clicked().then_some(egui::SetOpenCommand::Toggle)
            })
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(220.)
            .show(|ui| {
                outline_inputs(ui);
                if !ui.memory(|memory| memory.has_focus(search)) {
                    ui.memory_mut(|memory| memory.request_focus(search));
                }
                let (up, down, enter) = ui.input_mut(|input| {
                    (
                        input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                        input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    )
                });
                if ui
                    .add(
                        crate::widgets::field(&mut self.reader.block_query)
                            .id(search)
                            .hint_text("Find a block")
                            .desired_width(f32::INFINITY)
                            .char_limit(60),
                    )
                    .changed()
                {
                    self.reader.block_choice = 0;
                }
                let query = self.reader.block_query.trim().to_lowercase();
                let mut options: Vec<(String, Option<&str>, Insert)> = MARKDOWN_INSERTS
                    .iter()
                    .filter(|(label, _, _, _)| label.to_lowercase().contains(&query))
                    .map(|&(label, prefix, example, suffix)| {
                        (
                            label.to_owned(),
                            None,
                            Insert::Markdown {
                                prefix,
                                example,
                                suffix,
                            },
                        )
                    })
                    .collect();
                if !query.is_empty() {
                    // LaTeX templates are searchable here too, e.g. `/frac`.
                    options.extend(
                        crate::latex::TEMPLATES
                            .iter()
                            .filter(|template| template.matches(&query))
                            .take(20)
                            .map(|template| {
                                (
                                    format!("∑  {}", template.name),
                                    Some(template.source),
                                    Insert::Latex {
                                        source: template.source,
                                        block: None,
                                    },
                                )
                            }),
                    );
                }
                if options.is_empty() {
                    ui.label(RichText::new("No matching blocks").weak());
                } else {
                    let index = &mut self.reader.block_choice;
                    if up {
                        *index = index.saturating_sub(1);
                    } else if down {
                        *index += 1;
                    }
                    *index = (*index).min(options.len() - 1);
                    egui::ScrollArea::vertical()
                        .max_height(294.)
                        .show(ui, |ui| {
                            for (position, (label, source, insert)) in
                                options.into_iter().enumerate()
                            {
                                let mut response = ui.selectable_label(*index == position, label);
                                if let Some(source) = source {
                                    response = response.on_hover_text(source);
                                }
                                if *index == position && (up || down) {
                                    response.scroll_to_me(None);
                                }
                                if response.clicked() || (enter && *index == position) {
                                    selection = Some(insert);
                                    ui.close();
                                }
                            }
                        });
                }
                if query.is_empty() {
                    ui.separator();
                    if ui.button("Capture handwriting").clicked() {
                        self.handwriting.open = true;
                        ui.close();
                    }
                }
            });
        if let Some(insert) = selection {
            self.apply_insert(ui.ctx(), source_id, insert);
        } else if !egui::Popup::is_id_open(ui.ctx(), id) {
            self.reader.block_trigger = None;
            if was_open && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                self.reader.editing_focus = true;
            }
        }
    }

    /// Formatting buttons matching the web editor's toolbar.
    fn format_toolbar(&mut self, ui: &mut egui::Ui, source_id: egui::Id) {
        const GROUPS: &[&[(&str, &str)]] = &[
            &[
                ("B", "Bold"),
                ("I", "Italic"),
                ("S", "Strikethrough"),
                ("</>", "Inline code"),
            ],
            &[
                ("H1", "Heading 1"),
                ("H2", "Heading 2"),
                ("H3", "Heading 3"),
            ],
            &[
                ("•", "Bullet list"),
                ("1.", "Numbered list"),
                ("☐", "Task"),
                ("“", "Quote"),
                ("—", "Divider"),
            ],
            &[
                ("[[ ]]", "Note link"),
                ("Link", "Web link"),
                ("Table", "Table"),
                ("{ }", "Code block"),
            ],
        ];
        const COMPACT: &[&[(&str, &str)]] = &[
            &[("B", "Bold"), ("I", "Italic"), ("</>", "Inline code")],
            &[("H2", "Heading 2"), ("•", "Bullet list"), ("☐", "Task")],
        ];
        let groups = match ui.available_width() {
            w if w < 360. => &COMPACT[..1],
            w if w < 760. => COMPACT,
            _ => GROUPS,
        };
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.spacing_mut().button_padding = egui::vec2(6., 3.);
            for (group_index, group) in groups.iter().enumerate() {
                if group_index > 0 {
                    ui.add_space(4.);
                    ui.add(egui::Separator::default().vertical().spacing(6.));
                }
                for &(glyph, label) in *group {
                    let text = match label {
                        "Bold" => RichText::new(glyph).font(egui::FontId::new(
                            14.,
                            egui::FontFamily::Name("Display".into()),
                        )),
                        "Italic" => RichText::new(glyph).italics(),
                        "Strikethrough" => RichText::new(glyph).strikethrough(),
                        _ => RichText::new(glyph),
                    };
                    let response = ui
                        .add(
                            egui::Button::new(text)
                                .frame_when_inactive(false)
                                .min_size(egui::vec2(28., 26.)),
                        )
                        .on_hover_text(label);
                    if response.clicked() {
                        chosen = MARKDOWN_INSERTS
                            .iter()
                            .find(|(name, ..)| *name == label)
                            .map(|&(_, prefix, example, suffix)| (prefix, example, suffix));
                    }
                }
            }
            self.latex_menu(ui, source_id);
            ui.add_space(4.);
            ui.add(egui::Separator::default().vertical().spacing(6.));
            self.note_insert_menu(ui, source_id);
        });
        if let Some((prefix, example, suffix)) = chosen {
            self.reader.block_trigger = None;
            self.apply_markdown_insert(ui.ctx(), source_id, prefix, example, suffix);
        }
    }

    fn apply_markdown_insert(
        &mut self,
        ctx: &egui::Context,
        source_id: egui::Id,
        prefix: &'static str,
        example: &'static str,
        suffix: &'static str,
    ) {
        self.apply_insert(
            ctx,
            source_id,
            Insert::Markdown {
                prefix,
                example,
                suffix,
            },
        );
    }

    fn apply_insert(&mut self, ctx: &egui::Context, source_id: egui::Id, insert: Insert) {
        let mut state = egui::TextEdit::load_state(ctx, source_id).unwrap_or_default();
        let mut cursor = state.cursor.char_range().unwrap_or_else(|| {
            CCursorRange::one(CCursor::new(self.editor.content.chars().count()))
        });
        let mut undo = state.undoer();
        undo.add_undo(&(cursor, self.editor.content.clone()));
        let mut triggered = None;
        if let Some(trigger) = self.reader.block_trigger.take()
            && trigger.range.slice_str(&self.editor.content) == trigger.text
        {
            let range = trigger.range.as_sorted_char_range();
            let from = byte_index(&self.editor.content, range.start);
            let to = from + trigger.text.len();
            self.editor.content.replace_range(from..to, "");
            cursor = CCursorRange::one(CCursor::new(range.start));
            triggered = Some(from);
        }
        let content = &mut self.editor.content;
        let (prefix, body, suffix, select) = match insert {
            Insert::Markdown {
                prefix,
                example,
                suffix,
            } => {
                let (prefix, suffix) = triggered.map_or((prefix, suffix), |at| {
                    slash_spacing(content, at, prefix, suffix)
                });
                (prefix.to_owned(), example, suffix.to_owned(), None)
            }
            Insert::Latex { source, block } => {
                // A template replaces the selection rather than wrapping it.
                let range = cursor.as_sorted_char_range();
                let at = range.start;
                content.replace_range(
                    byte_index(content, range.start)..byte_index(content, range.end),
                    "",
                );
                cursor = CCursorRange::one(CCursor::new(at));
                let (before, after) = content.split_at(byte_index(content, at));
                let (prefix, suffix) = if crate::latex::math_at(content, at).is_some() {
                    // Already inside an equation: add the bare command to it.
                    (String::new(), String::new())
                } else if block.unwrap_or(before.is_empty() || before.ends_with('\n')) {
                    let lead = if before.is_empty() || before.ends_with("\n\n") {
                        ""
                    } else if before.ends_with('\n') {
                        "\n"
                    } else {
                        "\n\n"
                    };
                    let trail = if after.is_empty() || after.starts_with("\n\n") {
                        ""
                    } else if after.starts_with('\n') {
                        "\n"
                    } else {
                        "\n\n"
                    };
                    (format!("{lead}$$\n"), format!("\n$${trail}"))
                } else {
                    ("$".to_owned(), "$".to_owned())
                };
                let length = source.chars().count();
                let select = crate::latex::placeholder(source).unwrap_or(length..length);
                (prefix, source, suffix, Some(select))
            }
        };
        let mut inserted = insert_markdown(content, cursor, &prefix, body, &suffix);
        if let Some(select) = select {
            let start = inserted.as_sorted_char_range().start;
            inserted = CCursorRange::two(
                CCursor::new(start + select.start),
                CCursor::new(start + select.end),
            );
        }
        state.cursor.set_char_range(Some(inserted));
        undo.add_undo(&(inserted, self.editor.content.clone()));
        state.set_undoer(undo);
        state.store(ctx, source_id);
        self.changed();
        self.reader.vim.begin_insert();
        self.reader.editing_focus = true;
    }

    /// The web editor's LaTeX template popover, with rendered previews and search.
    fn latex_menu(&mut self, ui: &mut egui::Ui, source_id: egui::Id) {
        let id = pane_id().with("latex-popup");
        let was_open = egui::Popup::is_id_open(ui.ctx(), id);
        let button = ui
            .add(
                egui::Button::new(RichText::new("∑     "))
                    .frame_when_inactive(false)
                    .selected(was_open)
                    .min_size(egui::vec2(38., 26.)),
            )
            .on_hover_text("LaTeX templates");
        // The UI font has no ▾, so draw the dropdown caret.
        let caret = egui::pos2(button.rect.right() - 11., button.rect.center().y);
        ui.painter().add(egui::Shape::line(
            vec![
                caret + egui::vec2(-3., -1.5),
                caret + egui::vec2(0., 1.5),
                caret + egui::vec2(3., -1.5),
            ],
            egui::Stroke::new(1.25_f32, ui.visuals().text_color()),
        ));
        let search = id.with("search");
        if button.clicked() && !was_open {
            self.reader.latex_query.clear();
        }
        let mut chosen = None;
        let mut pick_first = None;
        let mut circuit = None;
        egui::Popup::menu(&button)
            .id(id)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(300.)
            .show(|ui| {
                ui.set_min_width(300.);
                if !was_open {
                    ui.memory_mut(|memory| memory.request_focus(search));
                }
                let (enter, shift_enter) = ui.input_mut(|input| {
                    (
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                        input.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter),
                    )
                });
                outline_inputs(ui);
                ui.add(
                    crate::widgets::field(&mut self.reader.latex_query)
                        .id(search)
                        .hint_text("Search LaTeX templates")
                        .desired_width(ui.available_width())
                        .char_limit(40),
                );
                ui.checkbox(&mut self.reader.latex_block, "Insert as a block ($$)")
                    .on_hover_text("Shift+click inserts one template as a block");
                ui.separator();
                let query = self.reader.latex_query.trim().to_owned();
                let mut pick = |ui: &mut egui::Ui, template: &crate::latex::Template, first| {
                    if latex_row(ui, template, first).clicked() {
                        let shift = ui.input(|input| input.modifiers.shift);
                        chosen = Some((template.source, shift));
                        ui.close();
                    }
                };
                if query.is_empty() {
                    // Categories open as submenus, like the web app's grouped gallery.
                    let mut groups: Vec<&str> = Vec::new();
                    for template in crate::latex::TEMPLATES {
                        if !groups.contains(&template.group) {
                            groups.push(template.group);
                        }
                    }
                    let circuits = crate::circuit::TEMPLATES.len();
                    ui.menu_button(format!("Circuits (CircuiTikZ)  ({circuits})"), |ui| {
                        ui.set_min_width(240.);
                        for (name, source) in crate::circuit::TEMPLATES {
                            if ui
                                .button(*name)
                                .on_hover_text("Inserts a circuitikz block that previews here and exports to LaTeX")
                                .clicked()
                            {
                                circuit = Some(*source);
                                ui.close();
                            }
                        }
                    });
                    for group in groups {
                        let count = crate::latex::TEMPLATES
                            .iter()
                            .filter(|template| template.group == group)
                            .count();
                        ui.menu_button(format!("{group}  ({count})"), |ui| {
                            ui.set_min_width(300.);
                            egui::ScrollArea::vertical()
                                .max_height(420.)
                                .show(ui, |ui| {
                                    for template in crate::latex::TEMPLATES
                                        .iter()
                                        .filter(|template| template.group == group)
                                    {
                                        pick(ui, template, false);
                                    }
                                });
                        });
                    }
                } else {
                    let matches: Vec<&'static crate::latex::Template> = crate::latex::TEMPLATES
                        .iter()
                        .filter(|template| template.matches(&query))
                        .collect();
                    if let Some(first) = matches.first()
                        && (enter || shift_enter)
                    {
                        let shift = shift_enter;
                        pick_first = Some((first.source, shift));
                        ui.close();
                    }
                    let lower = query.to_lowercase();
                    let circuits: Vec<_> = crate::circuit::TEMPLATES
                        .iter()
                        .filter(|(name, _)| {
                            name.to_lowercase().contains(&lower)
                                || "circuit circuitikz".contains(&lower)
                        })
                        .collect();
                    if matches.is_empty() && circuits.is_empty() {
                        ui.label(RichText::new("No matching templates").weak());
                    }
                    for (name, source) in circuits {
                        if ui.button(format!("Circuit · {name}")).clicked() {
                            circuit = Some(*source);
                            ui.close();
                        }
                    }
                    egui::ScrollArea::vertical()
                        .max_height(340.)
                        .show(ui, |ui| {
                            for (index, template) in matches.iter().enumerate() {
                                pick(ui, template, index == 0);
                            }
                        });
                    ui.label(
                        RichText::new("Enter inserts the first match · Shift+Enter as a block")
                            .small()
                            .weak(),
                    );
                }
            });
        if let Some(example) = circuit {
            self.reader.block_trigger = None;
            self.apply_insert(
                ui.ctx(),
                source_id,
                Insert::Markdown {
                    prefix: "\n\n```circuitikz\n",
                    example,
                    suffix: "\n```\n\n",
                },
            );
        } else if let Some((source, shift)) = chosen.or(pick_first) {
            self.reader.block_trigger = None;
            let block = Some(shift || self.reader.latex_block);
            self.apply_insert(ui.ctx(), source_id, Insert::Latex { source, block });
        } else if was_open
            && !egui::Popup::is_id_open(ui.ctx(), id)
            && ui.input(|input| input.key_pressed(egui::Key::Escape))
        {
            self.reader.editing_focus = true;
        }
    }

    /// A rendered preview under the equation being edited.
    fn equation_preview(
        &self,
        ui: &egui::Ui,
        output: &egui::text_edit::TextEditOutput,
        span: &crate::latex::Span,
        source: &str,
    ) {
        let offset = output.galley_pos.to_vec2();
        let at = |index: usize| {
            output
                .galley
                .pos_from_cursor(CCursor::new(index))
                .translate(offset)
        };
        let (start, end) = (at(span.outer.start), at(span.outer.end));
        let clip = ui.clip_rect();
        if !clip.intersects(start.union(end)) {
            return;
        }
        let below = end.bottom() + 6.;
        let (position, pivot) = if below + 110. < clip.bottom() {
            (
                egui::pos2(output.galley_pos.x, below),
                egui::Align2::LEFT_TOP,
            )
        } else {
            (
                egui::pos2(output.galley_pos.x, start.top() - 6.),
                egui::Align2::LEFT_BOTTOM,
            )
        };
        let width = (clip.width() - 40.).clamp(200., 640.);
        egui::Area::new(pane_id().with("equation-preview"))
            .order(egui::Order::Foreground)
            .fixed_pos(position)
            .pivot(pivot)
            .interactable(false)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(width);
                    if let Some(error) = crate::math::show_fitted(
                        ui,
                        source,
                        span.display,
                        Some(egui::vec2(width, 240.)),
                    ) {
                        ui.label(
                            RichText::new(error)
                                .small()
                                .color(ui.visuals().error_fg_color),
                        );
                    }
                });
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
        self.send(flowstate_application::Command::Backlinks {
            id,
            title: title.clone(),
            full: full.clone(),
        });
        self.send(flowstate_application::Command::NoteMentions { id, title, full });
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
                        let targets = flowstate_domain::study::wiki_targets(&self.editor.content);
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
                if let Err(error) = flowstate_domain::validate_title(name) {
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
mod related_link_tests {
    use super::add_related_link;

    #[test]
    fn related_links_gather_in_one_section() {
        let mut content = "## Idea\n\nText".to_owned();
        add_related_link(&mut content, "Norton");
        assert_eq!(content, "## Idea\n\nText\n\n## Related\n\n- [[Norton]]\n");
        add_related_link(&mut content, "Ohm");
        assert_eq!(
            content,
            "## Idea\n\nText\n\n## Related\n\n- [[Norton]]\n- [[Ohm]]\n"
        );
        let mut middle = "## Related\n\n- [[A]]\n\n## Later\nmore".to_owned();
        add_related_link(&mut middle, "B");
        assert_eq!(middle, "## Related\n\n- [[A]]\n- [[B]]\n\n## Later\nmore");
    }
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
    use flowstate_domain::{Note, Workspace};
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

    #[test]
    fn vim_remaps_motions_and_uses_the_existing_note_and_block_editor() {
        use eframe::App as _;
        use std::time::{Duration, Instant};

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("vim.db");
        let content = "alpha βeta gamma\n  second line\nthird line";
        let note = {
            let mut store = flowstate_storage::Store::open(&path).unwrap();
            store
                .set_setting(
                    crate::vim::SETTING,
                    r#"{"enabled":true,"overrides":{"down":"m"}}"#,
                )
                .unwrap();
            store
                .save_note(&Note {
                    title: "Physics".into(),
                    content: content.into(),
                    ..Default::default()
                })
                .unwrap()
        };
        let ctx = egui::Context::default();
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), path);
        let mut frame = eframe::Frame::_new_kittest();
        let mut render = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100., 760.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.update(ctx, &mut frame),
            )
        };
        let sequence = |text: &str| egui::Event::Text(text.into());
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        };
        let started = Instant::now();
        while !app.ready || !app.reader.vim.enabled() {
            assert!(started.elapsed() < Duration::from_secs(5));
            let _ = render(&mut app, vec![]);
            std::thread::sleep(Duration::from_millis(5));
        }
        app.open_note(note.id);
        app.start_editing();
        let _ = render(&mut app, vec![]);
        let source = pane_id().with("source");
        assert!(ctx.memory(|memory| memory.has_focus(source)));

        let _ = render(&mut app, vec![sequence("m")]);
        let cursor = egui::TextEdit::load_state(&ctx, source)
            .unwrap()
            .cursor
            .char_range()
            .unwrap();
        assert_eq!(cursor.primary.index, "alpha βeta gamma\n".chars().count());
        let _ = render(&mut app, vec![sequence("gg2w")]);
        let cursor = egui::TextEdit::load_state(&ctx, source)
            .unwrap()
            .cursor
            .char_range()
            .unwrap();
        assert_eq!(cursor.primary.index, "alpha βeta ".chars().count());

        let output = render(&mut app, vec![sequence("ggvwy")]);
        assert!(output.platform_output.commands.iter().any(
            |command| matches!(command, egui::OutputCommand::CopyText(text) if text == "alpha β"),
        ));
        let _ = render(&mut app, vec![sequence("ggdw")]);
        assert_eq!(app.editor.content, "βeta gamma\n  second line\nthird line");
        let _ = render(&mut app, vec![sequence("u")]);
        assert_eq!(app.editor.content, content);
        let _ = render(
            &mut app,
            vec![key(
                egui::Key::R,
                egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
            )],
        );
        assert_eq!(app.editor.content, "βeta gamma\n  second line\nthird line");

        let _ = render(
            &mut app,
            vec![
                sequence("ggcwnew"),
                key(egui::Key::Escape, egui::Modifiers::NONE),
                sequence("A!"),
            ],
        );
        let _ = render(&mut app, vec![]);
        assert!(app.reader.editing);
        assert_eq!(app.reader.vim.mode_name(), "INSERT");
        assert_eq!(app.editor.content, "new gamma!\n  second line\nthird line");

        let _ = render(
            &mut app,
            vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert_eq!(app.reader.vim.mode_name(), "NORMAL");
        let _ = render(&mut app, vec![sequence("o/")]);
        let _ = render(&mut app, vec![]);
        assert!(egui::Popup::is_id_open(
            &ctx,
            pane_id().with("insert-popup")
        ));
        let _ = render(&mut app, vec![sequence("equation")]);
        assert_eq!(
            app.reader.block_query,
            "equation",
            "block search focus was {:?}",
            ctx.memory(|memory| memory.focused())
        );
        let _ = render(&mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert_eq!(
            app.editor.content,
            "new gamma!\n\n$$\nE = mc^2\n$$\n\n  second line\nthird line"
        );
        assert!(ctx.memory(|memory| memory.has_focus(source)));
        assert_eq!(app.reader.vim.mode_name(), "INSERT");
    }

    #[test]
    fn latex_templates_join_equations_select_placeholders_and_form_blocks() {
        use eframe::App as _;
        use std::time::{Duration, Instant};

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("latex.db");
        let note = flowstate_storage::Store::open(&path)
            .unwrap()
            .save_note(&Note {
                title: "Energy".into(),
                content: "Energy $E = m$ end".into(),
                ..Default::default()
            })
            .unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), path);
        let mut frame = eframe::Frame::_new_kittest();
        let mut render = |app: &mut App| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100., 760.),
                    )),
                    ..Default::default()
                },
                |ctx| app.update(ctx, &mut frame),
            );
        };
        let started = Instant::now();
        while !app.ready || app.workspace.notes.is_empty() {
            assert!(started.elapsed() < Duration::from_secs(5));
            render(&mut app);
            std::thread::sleep(Duration::from_millis(5));
        }
        app.open_note(note.id);
        app.start_editing();
        render(&mut app);
        let source = pane_id().with("source");
        let select = |from: usize, to: usize| {
            let mut state = egui::TextEdit::load_state(&ctx, source).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(from),
                CCursor::new(to),
            )));
            state.store(&ctx, source);
        };
        let selected = |app: &App| {
            let range = egui::TextEdit::load_state(&ctx, source)
                .unwrap()
                .cursor
                .char_range()
                .unwrap()
                .as_sorted_char_range();
            app.editor
                .content
                .chars()
                .skip(range.start)
                .take(range.len())
                .collect::<String>()
        };
        let latex = |source: &'static str, block| Insert::Latex { source, block };

        // Inside `$E = m$` the bare command is added, with no nested delimiters.
        select(13, 13);
        app.apply_insert(&ctx, source, latex(r"\alpha", Some(true)));
        assert_eq!(app.editor.content, r"Energy $E = m\alpha$ end");

        // After text, a template becomes inline math with its first argument selected.
        let end = app.editor.content.chars().count();
        select(end, end);
        app.apply_insert(&ctx, source, latex(r"\frac{a}{b}", Some(false)));
        assert!(app.editor.content.ends_with(r"end$\frac{a}{b}$"));
        assert_eq!(selected(&app), "a");

        // A block gets its own paragraph.
        let end = app.editor.content.chars().count();
        select(end, end);
        app.apply_insert(&ctx, source, latex(r"\sqrt{x}", Some(true)));
        assert!(app.editor.content.ends_with("$\n\n$$\n\\sqrt{x}\n$$"));
        assert_eq!(selected(&app), "x");

        // A selection outside an equation is replaced by the template.
        select(0, 6);
        app.apply_insert(&ctx, source, latex(r"\pi", Some(false)));
        assert!(app.editor.content.starts_with(r"$\pi$ $E = m\alpha$"));
    }

    #[test]
    fn block_search_opens_from_the_shortcut_and_escape_returns_to_the_note() {
        use eframe::App as _;
        use std::time::{Duration, Instant};

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("blocks.db");
        let content = "Lab notes";
        let note = flowstate_storage::Store::open(&path)
            .unwrap()
            .save_note(&Note {
                title: "Blocks".into(),
                content: content.into(),
                ..Default::default()
            })
            .unwrap();
        for vim in [false, true] {
            let ctx = egui::Context::default();
            let mut app = App::new(
                &eframe::CreationContext::_new_kittest(ctx.clone()),
                path.clone(),
            );
            let mut frame = eframe::Frame::_new_kittest();
            let mut render = |app: &mut App, events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1100., 760.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| app.update(ctx, &mut frame),
                )
            };
            let key = |key, modifiers| egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            };
            let started = Instant::now();
            while !app.ready || app.workspace.notes.is_empty() {
                assert!(started.elapsed() < Duration::from_secs(5));
                let _ = render(&mut app, vec![]);
                std::thread::sleep(Duration::from_millis(5));
            }
            if vim {
                app.reader.vim.restore(r#"{"enabled":true}"#).unwrap();
            }
            app.open_note(note.id);
            app.start_editing();
            let _ = render(&mut app, vec![]);
            let source = pane_id().with("source");
            let popup = pane_id().with("insert-popup");
            assert!(ctx.memory(|memory| memory.has_focus(source)));

            let _ = render(
                &mut app,
                vec![key(egui::Key::Slash, egui::Modifiers::COMMAND)],
            );
            let _ = render(&mut app, vec![]);
            assert!(egui::Popup::is_id_open(&ctx, popup), "vim: {vim}");
            assert!(ctx.memory(|memory| memory.has_focus(popup.with("search"))));

            let _ = render(
                &mut app,
                vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
            );
            let _ = render(&mut app, vec![]);
            assert!(!egui::Popup::is_id_open(&ctx, popup), "vim: {vim}");
            assert!(app.reader.editing, "Escape left Edit with vim: {vim}");
            assert_eq!(app.editor.content, content);
            assert!(
                ctx.memory(|memory| memory.has_focus(source)),
                "focus was {:?} with vim: {vim}",
                ctx.memory(|memory| memory.focused())
            );
        }
    }

    #[test]
    fn circuitikz_preview_opens_inline_canvas_only_on_double_click_and_syncs() {
        use eframe::App as _;
        use std::time::{Duration, Instant};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("circuit-inline.db");
        let content = "# XOR\n\n```circuitikz\n\\documentclass{article}\n\\usepackage{circuitikz}\n\n\\begin{document}\n\\begin{circuitikz}\n  \\draw (0,0) node[xor port] (my_xor) {};\n  \\draw (my_xor.in 1) -- ++(-0.5,0) node[left] {A};\n  \\draw (my_xor.in 2) -- ++(-0.5,0) node[left] {B};\n  \\draw (my_xor.out) -- ++(0.5,0) node[right] {Y};\n\\end{circuitikz}\n\\end{document}\n```\n\nFooter text.\n";
        let note = flowstate_storage::Store::open(&path)
            .unwrap()
            .save_note(&Note {
                title: "XOR".into(),
                content: content.into(),
                ..Default::default()
            })
            .unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), path);
        let mut frame = eframe::Frame::_new_kittest();
        let mut clock = 0.0_f64;
        let mut render = |app: &mut App, events: Vec<egui::Event>, dt: f64| {
            clock += dt;
            ctx.run(
                egui::RawInput {
                    time: Some(clock),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280., 840.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.update(ctx, &mut frame),
            )
        };
        let started = Instant::now();
        while !app.ready || app.workspace.notes.is_empty() {
            assert!(started.elapsed() < Duration::from_secs(5));
            let _ = render(&mut app, vec![], 0.05);
            std::thread::sleep(Duration::from_millis(5));
        }

        app.open_note(note.id);
        // Wait for async circuit SVG texture to appear and settle.
        let mut click_target = None;
        let started = Instant::now();
        while click_target.is_none() {
            assert!(started.elapsed() < Duration::from_secs(5));
            let output = render(&mut app, vec![], 0.05);
            // Default view must NOT auto-open canvas.
            assert!(!app.reader.circuit.is_open());
            // Find the syntax-highlighted circuitikz code text below the diagram.
            click_target = output.shapes.iter().find_map(|shape| {
                let egui::Shape::Text(text) = &shape.shape else {
                    return None;
                };
                text.galley
                    .job
                    .text
                    .contains("xor port")
                    .then(|| text.pos + egui::vec2(40., 12.))
            });
            std::thread::sleep(Duration::from_millis(5));
        }
        let target_pos = click_target.unwrap();

        let click_events = |pos| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };

        // Single click must NOT open the inline canvas.
        let _ = render(&mut app, click_events(target_pos), 1.0);
        let _ = render(&mut app, vec![], 1.0);
        assert!(
            !app.reader.circuit.is_open(),
            "single click should not open inline canvas"
        );

        // Double click (two clicks close together) MUST open the inline canvas in place.
        let _ = render(&mut app, click_events(target_pos), 1.0);
        let _ = render(&mut app, click_events(target_pos), 0.08);
        let _ = render(&mut app, vec![], 0.05);
        assert!(
            app.reader.circuit.is_open(),
            "double-click should open inline CircuiTikZ canvas"
        );
        let active = app.reader.circuit.active.as_ref().unwrap();
        assert!(
            active
                .diagram
                .nodes
                .iter()
                .any(|n| n.kind == flowstate_domain::circuitikz::NodeKind::XorGate),
            "XOR gate should be parsed into visual canvas model"
        );

        // Escape closes the inline canvas cleanly without losing surrounding text.
        let _ = render(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: Some(egui::Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.1,
        );
        assert!(!app.reader.circuit.is_open());
        assert!(app.editor.content.contains("Footer text."));

        // Edit mode stays raw Markdown code cleanly.
        app.start_editing();
        let _ = render(&mut app, vec![], 0.1);
        assert!(app.reader.editing);
        assert!(!app.reader.circuit.is_open());
    }
}
