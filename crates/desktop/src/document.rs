//! Parse Markdown once per document revision and render it without a webview.
use eframe::egui::{self, Color32, RichText};
use pulldown_cmark::{BlockQuoteKind, Event, LinkType, Options, Parser, Tag, TagEnd};
use std::{
    cell::{Cell, RefCell},
    sync::{Arc, OnceLock},
};

thread_local! {
    /// Screen tops of the headings drawn inside `heading_positions` / `layout_positions`.
    static HEADING_TOPS: RefCell<Option<Vec<(usize, f32)>>> = const { RefCell::new(None) };
    /// Screen tops of every outermost block drawn inside `layout_positions`: (source_line, top).
    static BLOCK_ANCHORS: RefCell<Option<Vec<(usize, f32)>>> = const { RefCell::new(None) };
    /// How many `Document::show` calls are running, so nested documents aren't counted.
    static SHOWING: Cell<u32> = const { Cell::new(0) };
}

/// Runs `draw` and returns, with its result, where each heading of the outermost
/// document it shows starts on screen: (block index, top).
pub fn heading_positions<R>(draw: impl FnOnce() -> R) -> (R, Vec<(usize, f32)>) {
    HEADING_TOPS.with(|tops| *tops.borrow_mut() = Some(Vec::new()));
    let result = draw();
    let tops = HEADING_TOPS
        .with(|tops| tops.borrow_mut().take())
        .unwrap_or_default();
    (result, tops)
}

#[derive(Clone, Copy, Debug)]
pub struct RenderCapabilities {
    pub cad: bool,
    pub plots: bool,
    pub diagrams: bool,
    pub code_runner: bool,
}

impl Default for RenderCapabilities {
    fn default() -> Self {
        Self {
            cad: true,
            plots: true,
            diagrams: true,
            code_runner: true,
        }
    }
}

impl RenderCapabilities {
    pub fn from_plugins(plugins: &flowstate_domain::PluginConfig) -> Self {
        use flowstate_domain::FeaturePlugin;
        Self {
            cad: plugins.is_enabled(FeaturePlugin::CadOpenScad),
            plots: plugins.is_enabled(FeaturePlugin::InteractivePlots),
            diagrams: plugins.is_enabled(FeaturePlugin::TechnicalDiagrams),
            code_runner: plugins.is_enabled(FeaturePlugin::CodeRunner),
        }
    }
}

pub struct LayoutPositions {
    pub headings: Vec<(usize, f32)>,
    pub blocks: Vec<(usize, f32)>,
}

/// Runs `draw` and returns both heading positions and per-block `(source_line, screen_top)` anchors.
pub fn layout_positions<R>(draw: impl FnOnce() -> R) -> (R, LayoutPositions) {
    HEADING_TOPS.with(|tops| *tops.borrow_mut() = Some(Vec::new()));
    BLOCK_ANCHORS.with(|anchors| *anchors.borrow_mut() = Some(Vec::new()));
    let result = draw();
    let headings = HEADING_TOPS
        .with(|tops| tops.borrow_mut().take())
        .unwrap_or_default();
    let blocks = BLOCK_ANCHORS
        .with(|anchors| anchors.borrow_mut().take())
        .unwrap_or_default();
    (result, LayoutPositions { headings, blocks })
}

/// Marks one running `Document::show` for as long as it lives.
struct Showing;

impl Showing {
    fn start() -> (Self, bool) {
        let outermost = SHOWING.with(|showing| {
            showing.set(showing.get() + 1);
            showing.get() == 1
        });
        (Showing, outermost)
    }
}

impl Drop for Showing {
    fn drop(&mut self) {
        SHOWING.with(|showing| showing.set(showing.get().saturating_sub(1)));
    }
}

#[derive(Clone, Debug)]
enum Ink {
    Text {
        value: String,
        strong: bool,
        emphasis: bool,
        strike: bool,
        code: bool,
        link: Option<Link>,
    },
    Math(String),
    Picture {
        source: String,
        alt: String,
    },
}
#[derive(Clone, Debug)]
enum Link {
    Wiki(String),
    Web(String),
    Definition(Arc<str>),
}
#[derive(Debug)]
enum Block {
    Paragraph(Vec<Ink>),
    /// A list item line; consecutive items render tighter than paragraphs.
    /// `marker` is `None` for a later paragraph of the same item.
    Item {
        depth: u8,
        marker: Option<Marker>,
        line: Vec<Ink>,
    },
    Heading {
        title: String,
        level: u8,
        end: usize,
    },
    Code {
        language: String,
        text: String,
    },
    Math(String),
    Table(Vec<Vec<Vec<Ink>>>),
    /// Kind, custom callout title and body.
    Quote(Option<BlockQuoteKind>, Option<String>, Vec<Ink>),
    Video(String),
    Rule,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Marker {
    Bullet,
    Number(u64),
    Task(bool),
}
impl Marker {
    fn text(self) -> String {
        match self {
            Self::Bullet => "•  ".into(),
            Self::Number(index) => format!("{index}.  "),
            Self::Task(true) => "☑  ".into(),
            Self::Task(false) => "☐  ".into(),
        }
    }
}
#[derive(Default, Debug)]
pub struct Document {
    blocks: Vec<Block>,
    /// Original 0-based Markdown source line where each block starts.
    block_lines: Vec<usize>,
    /// Step-check findings for display equations, by block index.
    checks: std::collections::HashMap<usize, Vec<crate::checker::Finding>>,
}

#[derive(Default)]
struct Build {
    document: Document,
    line_starts: Vec<usize>,
    line_map: Option<Vec<usize>>,
    block_start: Option<usize>,
    heading_start: usize,
    code_start: usize,
    table_start: usize,
    quote_start: usize,
    line: Vec<Ink>,
    heading: Option<u8>,
    code: Option<(String, String)>,
    link: Option<Link>,
    table: Option<Vec<Vec<Vec<Ink>>>>,
    row: Vec<Vec<Ink>>,
    emph: usize,
    strong: usize,
    strike: usize,
    quotes: Vec<Option<BlockQuoteKind>>,
    /// Header of an Obsidian-style callout (`> [!tip] Title`) in the open quote.
    callout: Option<(BlockQuoteKind, Option<String>)>,
    lists: Vec<Option<u64>>,
    /// The marker of a list item whose first line hasn't been flushed yet.
    item: Option<Marker>,
    image: Option<(String, String)>,
    video_tag_open: bool,
}
impl Build {
    fn byte_to_orig_line(&self, byte: usize) -> usize {
        let norm_line = self
            .line_starts
            .partition_point(|&start| start <= byte)
            .saturating_sub(1);
        self.line_map
            .as_ref()
            .and_then(|map| map.get(norm_line).copied())
            .unwrap_or(norm_line)
    }
    fn push_block(&mut self, block: Block, start_byte: usize) {
        let line = self.byte_to_orig_line(start_byte);
        self.document.blocks.push(block);
        self.document.block_lines.push(line);
    }
    fn text(&mut self, value: &str, code: bool) {
        if let Some((_, alt)) = &mut self.image {
            alt.push_str(value);
        } else if let Some((_, source)) = &mut self.code {
            source.push_str(value);
        } else if !value.is_empty() {
            self.line.push(Ink::Text {
                value: value.into(),
                strong: self.strong > 0,
                emphasis: self.emph > 0,
                strike: self.strike > 0,
                code,
                link: self.link.clone(),
            });
        }
    }
    fn paragraph(&mut self) {
        if self.line.is_empty() || self.table.is_some() {
            return;
        }
        let mut line = std::mem::take(&mut self.line);
        let marker = self.item.take();
        let block = if let Some(kind) = self.quotes.last_mut() {
            if let Some(marker) = marker {
                let indent = "  ".repeat(self.lists.len().saturating_sub(1).min(6));
                line.insert(
                    0,
                    Ink::Text {
                        value: format!("{indent}{}", marker.text()),
                        strong: false,
                        emphasis: false,
                        strike: false,
                        code: false,
                        link: None,
                    },
                );
            }
            let mut kind = kind.take();
            let mut title = None;
            if kind.is_none()
                && let Some((callout, header)) = self.callout.take().or_else(|| {
                    // A callout with only a header line has no soft break.
                    let header = callout_header(&line)?;
                    line.clear();
                    Some(header)
                })
            {
                kind = Some(callout);
                title = header;
            }
            if line.is_empty() && kind.is_none() {
                return;
            }
            Block::Quote(kind, title, line)
        } else if self.lists.is_empty() {
            Block::Paragraph(line)
        } else {
            Block::Item {
                depth: self.lists.len().saturating_sub(1).min(6) as u8,
                marker,
                line,
            }
        };
        let start_byte = self.block_start.take().unwrap_or(self.quote_start);
        self.push_block(block, start_byte);
    }
    fn consume(&mut self, event: Event<'_>, range: std::ops::Range<usize>) {
        match event {
            Event::Start(tag) => match tag {
                Tag::FootnoteDefinition(name) => {
                    self.paragraph();
                    self.block_start = Some(range.start);
                    self.text(&format!("[{name}]  "), false);
                }
                Tag::Paragraph => {
                    if self.block_start.is_none() {
                        self.block_start = Some(range.start);
                    }
                }
                Tag::Heading { level, .. } => {
                    self.paragraph();
                    self.heading = Some(level as u8);
                    self.heading_start = range.start;
                }
                Tag::CodeBlock(kind) => {
                    self.paragraph();
                    let label = match kind {
                        pulldown_cmark::CodeBlockKind::Fenced(language) => language.into_string(),
                        _ => String::new(),
                    };
                    self.code = Some((label, String::new()));
                    self.code_start = range.start;
                }
                Tag::Emphasis => self.emph += 1,
                Tag::Strong => self.strong += 1,
                Tag::Strikethrough => self.strike += 1,
                Tag::BlockQuote(kind) => {
                    self.paragraph();
                    self.quote_start = range.start;
                    self.block_start = Some(range.start);
                    self.quotes.push(kind);
                }
                Tag::List(start) => {
                    // Flush the parent item's text before its nested list deepens the indent.
                    self.paragraph();
                    self.lists.push(start);
                }
                Tag::Item => {
                    self.paragraph();
                    self.block_start = Some(range.start);
                    self.item = Some(match self.lists.last_mut() {
                        Some(Some(index)) => {
                            let marker = Marker::Number(*index);
                            *index = index.saturating_add(1);
                            marker
                        }
                        _ => Marker::Bullet,
                    });
                }
                Tag::Table(_) => {
                    self.paragraph();
                    self.table = Some(Vec::new());
                    self.table_start = range.start;
                }
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                } => {
                    self.link = if matches!(link_type, LinkType::WikiLink { .. }) {
                        Some(Link::Wiki(dest_url.into_string()))
                    } else if ["https://", "http://", "mailto:"]
                        .iter()
                        .any(|prefix| dest_url.starts_with(prefix))
                    {
                        Some(Link::Web(dest_url.into_string()))
                    } else {
                        None
                    };
                }
                Tag::Image { dest_url, .. } => {
                    self.image = Some((dest_url.into_string(), String::new()))
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => self.paragraph(),
                TagEnd::Item => {
                    self.paragraph();
                    self.item = None;
                }
                TagEnd::Heading(_) => {
                    let title = self
                        .line
                        .drain(..)
                        .map(|ink| match ink {
                            Ink::Text { value, .. } | Ink::Math(value) => value,
                            Ink::Picture { alt, .. } => alt,
                        })
                        .collect::<String>();
                    let start = self.heading_start;
                    let level = self.heading.take().unwrap_or(2);
                    self.push_block(
                        Block::Heading {
                            title,
                            level,
                            end: 0,
                        },
                        start,
                    );
                }
                TagEnd::CodeBlock => {
                    if let Some((language, mut text)) = self.code.take() {
                        if text.ends_with('\n') {
                            text.pop();
                        }
                        let start = self.code_start;
                        self.push_block(Block::Code { language, text }, start);
                    }
                }
                TagEnd::BlockQuote(_) => {
                    self.paragraph();
                    if let Some((kind, title)) = self.callout.take() {
                        let start = self.quote_start;
                        self.push_block(Block::Quote(Some(kind), title, Vec::new()), start);
                    }
                    self.quotes.pop();
                }
                TagEnd::Emphasis => self.emph = self.emph.saturating_sub(1),
                TagEnd::Strong => self.strong = self.strong.saturating_sub(1),
                TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
                TagEnd::Link => self.link = None,
                TagEnd::Image => {
                    if let Some((source, alt)) = self.image.take() {
                        self.line.push(Ink::Picture { source, alt });
                    }
                }
                TagEnd::List(_) => {
                    self.lists.pop();
                }
                TagEnd::TableCell => self.row.push(std::mem::take(&mut self.line)),
                TagEnd::TableRow | TagEnd::TableHead => {
                    if let Some(table) = &mut self.table
                        && !self.row.is_empty()
                    {
                        table.push(std::mem::take(&mut self.row));
                    }
                }
                TagEnd::Table => {
                    if let Some(table) = self.table.take() {
                        let start = self.table_start;
                        self.push_block(Block::Table(table), start);
                    }
                }
                _ => {}
            },
            Event::Html(value) | Event::InlineHtml(value) => {
                if let Some(source) = video_source(&value) {
                    self.paragraph();
                    self.push_block(Block::Video(source.to_owned()), range.start);
                    self.video_tag_open = !value.to_ascii_lowercase().contains("</video>");
                } else if self.video_tag_open && value.trim().eq_ignore_ascii_case("</video>") {
                    self.video_tag_open = false;
                } else {
                    if self.block_start.is_none() {
                        self.block_start = Some(range.start);
                    }
                    self.text(&value, false);
                }
            }
            Event::Text(value) => {
                if self.block_start.is_none() {
                    self.block_start = Some(range.start);
                }
                self.text(&value, false);
            }
            Event::Code(value) => {
                if self.block_start.is_none() {
                    self.block_start = Some(range.start);
                }
                self.text(&value, true);
            }
            Event::InlineMath(value) => {
                if self.block_start.is_none() {
                    self.block_start = Some(range.start);
                }
                self.line.push(Ink::Math(value.into_string()));
            }
            Event::DisplayMath(value) => {
                self.paragraph();
                self.push_block(Block::Math(value.into_string()), range.start);
            }
            Event::SoftBreak => {
                if !self.quotes.is_empty()
                    && self.callout.is_none()
                    && self.quotes.last().is_some_and(Option::is_none)
                    && let Some(header) = callout_header(&self.line)
                {
                    self.callout = Some(header);
                    self.line.clear();
                } else {
                    self.text(" ", false);
                }
            }
            Event::HardBreak => self.text("\n", false),
            Event::Rule => {
                self.paragraph();
                self.push_block(Block::Rule, range.start);
            }
            Event::TaskListMarker(checked) => {
                if self.item.is_some() {
                    self.item = Some(Marker::Task(checked));
                } else {
                    self.text(&Marker::Task(checked).text(), false);
                }
            }
            Event::FootnoteReference(value) => self.text(&format!("[{value}]"), false),
        }
    }
}

fn video_source(html: &str) -> Option<&str> {
    static VIDEO: OnceLock<regex::Regex> = OnceLock::new();
    let regex = VIDEO.get_or_init(|| {
        regex::Regex::new(r#"(?i)^\s*<video\s+(?:[^>]*?\s)?src\s*=\s*(?:"(https?://[^"\s]+)"|'(https?://[^'\s]+)')[^>]*>(?:\s*</video>)?\s*$"#)
            .expect("video markup pattern")
    });
    let matches = regex.captures(html)?;
    matches
        .get(1)
        .or_else(|| matches.get(2))
        .map(|url| url.as_str())
}

/// Parse an Obsidian callout header such as `[!tip] Exam shortcut`.
fn callout_header(line: &[Ink]) -> Option<(BlockQuoteKind, Option<String>)> {
    let mut text = String::new();
    for ink in line {
        match ink {
            Ink::Text { value, .. } | Ink::Math(value) => text.push_str(value),
            Ink::Picture { .. } => return None,
        }
    }
    let rest = text.trim_start().strip_prefix("[!")?;
    let (name, title) = rest.split_once(']')?;
    let name = name
        .trim()
        .trim_end_matches(['+', '-'])
        .to_ascii_lowercase();
    if name.is_empty() || !name.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    let kind = match name.as_str() {
        "tip" | "hint" | "success" | "check" | "done" => BlockQuoteKind::Tip,
        "important" => BlockQuoteKind::Important,
        "warning" | "attention" | "question" | "help" | "faq" => BlockQuoteKind::Warning,
        "caution" | "danger" | "error" | "failure" | "fail" | "missing" | "bug" => {
            BlockQuoteKind::Caution
        }
        _ => BlockQuoteKind::Note,
    };
    let title = title.trim().trim_start_matches(['+', '-']).trim();
    Some((kind, (!title.is_empty()).then(|| title.to_owned())))
}

fn callout_style(kind: BlockQuoteKind) -> (&'static str, Color32) {
    match kind {
        BlockQuoteKind::Note => ("Note", Color32::from_rgb(59, 130, 246)),
        BlockQuoteKind::Tip => ("Tip", Color32::from_rgb(22, 163, 74)),
        BlockQuoteKind::Important => ("Important", Color32::from_rgb(139, 92, 246)),
        BlockQuoteKind::Warning => ("Warning", Color32::from_rgb(217, 119, 6)),
        BlockQuoteKind::Caution => ("Caution", Color32::from_rgb(220, 38, 38)),
    }
}

/// The band colors highlighted headings cycle through.
fn tone_color(tone: usize) -> Color32 {
    [
        Color32::from_rgb(105, 170, 213),
        Color32::from_rgb(155, 174, 105),
        Color32::from_rgb(227, 187, 94),
        Color32::from_rgb(148, 153, 205),
    ][tone % 4]
}

pub fn band(
    ui: &mut egui::Ui,
    label: &str,
    tone: Option<usize>,
    size: f32,
    collapsed: Option<bool>,
) -> egui::Response {
    band_toned(ui, label, tone.map(|tone| (tone, 1.)), size, collapsed)
}

/// A heading band; `tone` is the band color and how strongly it fills the band.
fn band_toned(
    ui: &mut egui::Ui,
    label: &str,
    tone: Option<(usize, f32)>,
    size: f32,
    collapsed: Option<bool>,
) -> egui::Response {
    let (index, strength) = tone.unwrap_or((0, 1.));
    let fill = crate::theme::surface(
        ui.visuals().panel_fill,
        tone_color(index),
        strength * if ui.visuals().dark_mode { 0.22 } else { 0.52 },
    );
    let fill = if tone.is_some() {
        fill
    } else {
        Color32::TRANSPARENT
    };
    let mut layout = egui::AtomLayout::new(crate::theme::display(label, size))
        .sense(egui::Sense::click())
        .align2(egui::Align2::LEFT_CENTER)
        .wrap_mode(egui::TextWrapMode::Wrap)
        .min_size(egui::vec2(ui.available_width(), size + 22.))
        .frame(
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 14,
                    right: if collapsed.is_some() { 34 } else { 14 },
                    top: 7,
                    bottom: 7,
                })
                .fill(fill)
                .corner_radius(4),
        )
        .allocate(ui);
    if layout.response.hovered() || layout.response.has_focus() {
        layout.frame.fill = if tone.is_some() {
            crate::theme::surface(fill, ui.visuals().text_color(), 0.08)
        } else {
            ui.visuals().faint_bg_color
        };
    }
    let response = layout.paint(ui).response;
    if let Some(collapsed) = collapsed {
        let center = egui::pos2(response.rect.right() - 16., response.rect.center().y);
        let offsets = if collapsed {
            [(-2., -4.), (2., 0.), (-2., 4.)]
        } else {
            [(-4., -2.), (0., 2.), (4., -2.)]
        };
        ui.painter().add(egui::Shape::line(
            offsets.map(|(x, y)| center + egui::vec2(x, y)).to_vec(),
            egui::Stroke::new(1.5_f32, ui.visuals().text_color()),
        ));
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response
}

pub(crate) fn markdown(source: &str) -> Parser<'_> {
    Parser::new_ext(
        source,
        Options::ENABLE_TABLES
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_MATH
            | Options::ENABLE_WIKILINKS
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_GFM,
    )
}

impl Document {
    pub fn parse(source: &str) -> Self {
        let mut builder = Build::default();
        // Bare CircuiTikZ environments preview like fenced circuit blocks, and `\[ \]` and
        // `\( \)` math like `$$` and `$`.
        let (fenced, line_map) = crate::circuit::fence_environments_with_map(source);
        let source = crate::math::normalize_delimiters(&fenced);
        let mut line_starts = vec![0usize];
        for (idx, b) in source.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(idx + 1);
            }
        }
        builder.line_starts = line_starts;
        builder.line_map = line_map;
        for (event, range) in markdown(&source).into_offset_iter() {
            builder.consume(event, range);
        }
        builder.paragraph();
        debug_assert_eq!(
            builder.document.blocks.len(),
            builder.document.block_lines.len()
        );
        let mut stack = Vec::<(usize, u8)>::new();
        let count = builder.document.blocks.len();
        for index in 0..count {
            if let Block::Heading { level, .. } = builder.document.blocks[index] {
                while stack.last().is_some_and(|(_, previous)| *previous >= level) {
                    let (previous, _) = stack.pop().unwrap();
                    if let Block::Heading { end, .. } = &mut builder.document.blocks[previous] {
                        *end = index;
                    }
                }
                stack.push((index, level));
            }
        }
        for (index, _) in stack {
            if let Block::Heading { end, .. } = &mut builder.document.blocks[index] {
                *end = count;
            }
        }
        builder.document.check_steps();
        builder.document
    }

    /// Checks each run of adjacent display equations as one derivation.
    fn check_steps(&mut self) {
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for (index, block) in self.blocks.iter().enumerate() {
            if let Block::Math(_) = block {
                match runs.last_mut() {
                    Some(run) if run.last() == Some(&(index - 1)) => run.push(index),
                    _ => runs.push(vec![index]),
                }
            }
        }
        for run in runs {
            let sources: Vec<&str> = run
                .iter()
                .filter_map(|&index| match &self.blocks[index] {
                    Block::Math(source) => Some(source.as_str()),
                    _ => None,
                })
                .collect();
            for finding in crate::checker::check(&sources) {
                self.checks
                    .entry(run[finding.block])
                    .or_default()
                    .push(finding);
            }
        }
    }

    /// Every step-check finding, in reading order, and whether there were equations at all.
    pub fn step_report(&self) -> (Vec<&crate::checker::Finding>, bool) {
        let mut findings: Vec<(usize, &crate::checker::Finding)> = self
            .checks
            .iter()
            .flat_map(|(block, list)| list.iter().map(move |finding| (*block, finding)))
            .collect();
        findings.sort_by_key(|(block, finding)| (*block, finding.line));
        let equations = self
            .blocks
            .iter()
            .any(|block| matches!(block, Block::Math(_)));
        (
            findings.into_iter().map(|(_, finding)| finding).collect(),
            equations,
        )
    }

    /// Display equations with a step to recheck, in reading order.
    pub fn flagged_steps(&self) -> Vec<usize> {
        let mut blocks: Vec<usize> = self.checks.keys().copied().collect();
        blocks.sort_unstable();
        blocks
    }

    /// The section heading that contains `block`, to open it when jumping there.
    pub fn section_of(&self, block: usize) -> Option<usize> {
        self.blocks[..block.min(self.blocks.len())]
            .iter()
            .rposition(|candidate| matches!(candidate, Block::Heading { end, .. } if *end > block))
    }

    pub fn apply_glossary(&mut self, glossary: &crate::glossary::GlossaryIndex) {
        fn annotate(line: &mut Vec<Ink>, glossary: &crate::glossary::GlossaryIndex) {
            for ink in std::mem::take(line) {
                if let Ink::Text {
                    value,
                    strong,
                    emphasis,
                    strike,
                    code: false,
                    link: None,
                } = &ink
                {
                    let mut start = 0;
                    let mut push = |value: &str, link| {
                        if !value.is_empty() {
                            line.push(Ink::Text {
                                value: value.into(),
                                strong: *strong,
                                emphasis: *emphasis,
                                strike: *strike,
                                code: false,
                                link,
                            });
                        }
                    };
                    for (range, definition) in glossary.matches(value) {
                        push(&value[start..range.start], None);
                        start = range.end;
                        push(&value[range], Some(Link::Definition(definition)));
                    }
                    if start > 0 {
                        push(&value[start..], None);
                        continue;
                    }
                }
                line.push(ink);
            }
        }
        for block in &mut self.blocks {
            match block {
                Block::Paragraph(line) | Block::Item { line, .. } | Block::Quote(_, _, line) => {
                    annotate(line, glossary)
                }
                Block::Table(rows) => rows
                    .iter_mut()
                    .flatten()
                    .for_each(|cell| annotate(cell, glossary)),
                _ => {}
            }
        }
    }
    pub fn headings(&self) -> impl Iterator<Item = (usize, u8, &str)> {
        self.blocks
            .iter()
            .enumerate()
            .filter_map(|(i, block)| match block {
                Block::Heading { level, title, .. } => Some((i, *level, title.as_str())),
                _ => None,
            })
    }
    pub fn circuit_block_index_for_text(&self, body: &str) -> Option<usize> {
        let needle = body.trim();
        self.blocks.iter().enumerate().find_map(|(i, block)| {
            if let Block::Code { language, text } = block
                && (crate::circuit::is_circuit(language, text)
                    || matches!(
                        language.as_str(),
                        "tikz" | "tikzpicture" | "geometry" | "network"
                    ))
                && text.trim() == needle
            {
                Some(i)
            } else {
                None
            }
        })
    }
    pub fn last_circuit_block(&self) -> Option<(usize, String)> {
        self.blocks.iter().enumerate().rev().find_map(|(i, block)| {
            if let Block::Code { language, text } = block
                && (crate::circuit::is_circuit(language, text)
                    || matches!(
                        language.as_str(),
                        "tikz" | "tikzpicture" | "geometry" | "network"
                    ))
            {
                Some((i, text.clone()))
            } else {
                None
            }
        })
    }
    pub fn show(
        &self,
        ui: &mut egui::Ui,
        collapsed: &mut std::collections::HashSet<usize>,
        jump: Option<usize>,
        reader: bool,
        highlight: bool,
    ) -> Option<String> {
        self.show_with_circuit(
            ui,
            collapsed,
            jump,
            reader,
            highlight,
            RenderCapabilities::default(),
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn show_with_circuit(
        &self,
        ui: &mut egui::Ui,
        collapsed: &mut std::collections::HashSet<usize>,
        jump: Option<usize>,
        reader: bool,
        highlight: bool,
        caps: RenderCapabilities,
        mut circuit_host: Option<&mut crate::circuit_canvas::InlineHost<'_>>,
    ) -> Option<String> {
        let (_showing, outermost) = Showing::start();
        let mut target = None;
        let mut index = 0;
        // Sections take turns through the band colors; their lists pick up the same color.
        let mut tone = 0;
        let mut section = None;
        while let Some(block) = self.blocks.get(index) {
            if outermost {
                let top = ui.cursor().top();
                if let Some(&line) = self.block_lines.get(index) {
                    BLOCK_ANCHORS.with(|anchors| {
                        if let Some(anchors) = anchors.borrow_mut().as_mut() {
                            anchors.push((line, top));
                        }
                    });
                }
            }
            match block {
                Block::Heading { title, level, end } => {
                    let within = jump.is_some_and(|section| (index..*end).contains(&section));
                    if within {
                        collapsed.remove(&index);
                    }
                    let mut closed = collapsed.contains(&index);
                    ui.add_space(if reader { 15. } else { 4. });
                    let response = if reader && highlight {
                        let strength = match level {
                            1 | 2 => {
                                section = Some(tone);
                                tone += 1;
                                Some(1.)
                            }
                            3 => Some(0.5),
                            _ => None,
                        };
                        let shade =
                            strength.map(|strength| (section.unwrap_or_default(), strength));
                        let response = band_toned(
                            ui,
                            title,
                            shade,
                            match level {
                                1 => 25.,
                                2 => 21.,
                                3 => 18.,
                                _ => 17.,
                            },
                            Some(closed),
                        );
                        if shade.is_none() {
                            // Minor headings get the web's accent rule instead of a band.
                            let rect = response.rect;
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(
                                    rect.left_top() + egui::vec2(0., 6.),
                                    egui::vec2(3., rect.height() - 12.),
                                ),
                                1.5,
                                tone_color(section.unwrap_or_default()),
                            );
                        }
                        response
                    } else if reader {
                        band(
                            ui,
                            title,
                            None,
                            match level {
                                1 => 27.,
                                2 => 22.,
                                3 => 19.,
                                _ => 17.,
                            },
                            Some(closed),
                        )
                    } else {
                        ui.heading(title)
                    };
                    if reader && response.clicked() {
                        closed = !closed;
                        if closed {
                            collapsed.insert(index);
                        } else {
                            collapsed.remove(&index);
                        }
                    }
                    if jump == Some(index) {
                        response.scroll_to_me(Some(egui::Align::TOP));
                    }
                    if outermost {
                        HEADING_TOPS.with(|tops| {
                            if let Some(tops) = tops.borrow_mut().as_mut() {
                                tops.push((index, response.rect.top()));
                            }
                        });
                    }
                    if reader && closed {
                        index = *end;
                        continue;
                    }
                }
                Block::Paragraph(line) => inline(ui, line, &mut target),
                Block::Item {
                    depth,
                    marker,
                    line,
                } => {
                    if index > 0 && matches!(self.blocks[index - 1], Block::Item { .. }) {
                        // Sit list items about as close as the web preview does.
                        ui.add_space(if highlight { 6. } else { 4. } - ui.spacing().item_spacing.y);
                    }
                    let style = ListStyle {
                        highlight: highlight && reader,
                        tone: section.unwrap_or_default(),
                    };
                    list_item(ui, *depth, *marker, line, style, &mut target)
                }
                Block::Quote(kind, title, line) => {
                    let style = kind.map(callout_style);
                    let bar = style.map_or(
                        ui.visuals().widgets.noninteractive.bg_stroke.color,
                        |(_, color)| color,
                    );
                    let fill = style.map_or(Color32::TRANSPARENT, |(_, color)| {
                        crate::theme::surface(ui.visuals().panel_fill, color, 0.07)
                    });
                    let response = egui::Frame::new()
                        .inner_margin(egui::Margin {
                            left: 16,
                            right: 12,
                            top: 10,
                            bottom: 10,
                        })
                        .fill(fill)
                        .corner_radius(4)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if let Some((name, color)) = style {
                                ui.label(
                                    RichText::new(title.as_deref().unwrap_or(name))
                                        .font(egui::FontId::new(
                                            16.,
                                            egui::FontFamily::Name("Display".into()),
                                        ))
                                        .color(crate::theme::surface(
                                            color,
                                            ui.visuals().text_color(),
                                            0.25,
                                        )),
                                );
                            }
                            if !line.is_empty() {
                                inline(ui, line, &mut target);
                            }
                        })
                        .response;
                    let rect = response.rect;
                    ui.painter().rect_filled(
                        egui::Rect::from_min_max(
                            rect.min,
                            egui::pos2(rect.left() + 3., rect.bottom()),
                        ),
                        egui::CornerRadius {
                            nw: 4,
                            sw: 4,
                            ne: 0,
                            se: 0,
                        },
                        bar,
                    );
                }
                Block::Video(source) => {
                    ui.hyperlink_to("Play video in browser", source);
                }
                Block::Code { language, text } if language == "plot" && caps.plots => {
                    crate::plots::show(ui, index, text);
                }
                Block::Code { language, text } if crate::cad::is_cad(language) && caps.cad => {
                    if let Some(link) = crate::cad::show(ui, index, text) {
                        target = Some(link);
                    }
                    egui::CollapsingHeader::new(
                        RichText::new(format!("OpenSCAD code · {} lines", text.lines().count()))
                            .small(),
                    )
                    .id_salt(("cad-code", index))
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(12)
                            .fill(ui.visuals().faint_bg_color)
                            .corner_radius(4)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if ui.small_button("Copy").clicked() {
                                    ui.ctx().copy_text(text.clone());
                                }
                                egui::ScrollArea::horizontal()
                                    .id_salt(("reading-code", index))
                                    .show(ui, |ui| {
                                        // OpenSCAD reads like C to a highlighter.
                                        ui.add(
                                            egui::Label::new(crate::syntax::job(ui, "c", text))
                                                .extend()
                                                .selectable(true),
                                        );
                                    });
                            });
                    });
                }
                Block::Code { language, text } => {
                    use crate::graphics::Kind;
                    let is_circuit = caps.diagrams && crate::circuit::is_circuit(language, text);
                    let is_tikz = caps.diagrams
                        && matches!(
                            language.as_str(),
                            "tikz" | "tikzpicture" | "geometry" | "network"
                        );
                    let is_circuit_editable = is_circuit || is_tikz;
                    let diagram_kind = if is_tikz {
                        flowstate_domain::circuitikz::DiagramKind::Tikz
                    } else {
                        flowstate_domain::circuitikz::DiagramKind::Circuitikz
                    };

                    if reader
                        && is_circuit_editable
                        && circuit_host
                            .as_deref()
                            .is_some_and(|host| host.is_active_block(index))
                    {
                        if let Some(host) = circuit_host.as_deref_mut() {
                            crate::circuit_canvas::show_inline_editor(
                                ui,
                                host.state,
                                &mut host.outcome,
                            );
                        }
                    } else {
                        let [r, g, b, _] = ui.visuals().text_color().to_array();
                        let [pr, pg, pb, _] = ui.visuals().panel_fill.to_array();
                        let (ink, paper) = ([r, g, b], [pr, pg, pb]);
                        let schemdraw =
                            caps.diagrams && crate::schemdraw::is_schemdraw(language, text);
                        let kind = match language.as_str() {
                            "mermaid" if caps.diagrams => Some(Kind::Mermaid),
                            "dbml" if caps.diagrams => Some(Kind::Dbml),
                            "svg" => Some(Kind::Svg),
                            _ if caps.diagrams && crate::wavedrom::is_wavedrom(language) => {
                                Some(Kind::WaveDrom { ink, paper })
                            }
                            _ if schemdraw => Some(Kind::Schemdraw { ink, paper }),
                            _ if is_circuit => Some(Kind::Circuit { ink, paper }),
                            _ => None,
                        };
                        let interactive = reader
                            && is_circuit_editable
                            && circuit_host
                                .as_deref()
                                .is_some_and(|host| !host.annotations_editing);
                        // A finished "Render with Python" replaces the built-in preview.
                        let python = schemdraw
                            .then(|| crate::schemdraw::rendered(ui.ctx(), text))
                            .flatten();
                        match (python, kind) {
                            (Some(Ok(svg)), _) => crate::graphics::show(ui, Kind::Svg, &svg),
                            (python, Some(kind)) => {
                                if let Some(Err(error)) = python {
                                    ui.label(
                                        RichText::new(format!("Python render failed: {error}"))
                                            .small()
                                            .color(ui.visuals().error_fg_color),
                                    );
                                }
                                if interactive && matches!(kind, Kind::Circuit { .. }) {
                                    if let Some(resp) =
                                        crate::graphics::show_clickable(ui, kind, text)
                                    {
                                        let resp = resp
                                            .on_hover_text("Double-click to edit on canvas")
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if resp.double_clicked()
                                            && let Some(host) = circuit_host.as_deref_mut()
                                        {
                                            host.outcome.open_block =
                                                Some((index, diagram_kind, text.clone()));
                                        }
                                    }
                                } else {
                                    crate::graphics::show(ui, kind, text);
                                }
                            }
                            (None, None) if interactive && is_tikz => {
                                let palette =
                                    crate::circuit_canvas::svg_palette_from_visuals(ui.visuals());
                                if let Ok(svg) =
                                    flowstate_domain::circuitikz::CircuitDiagram::parse(
                                        diagram_kind,
                                        text,
                                    )
                                    .to_svg_with_palette(&palette)
                                    && let Some(resp) =
                                        crate::graphics::show_clickable(ui, Kind::Svg, &svg)
                                {
                                    let resp = resp
                                        .on_hover_text("Double-click to edit on canvas")
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if resp.double_clicked()
                                        && let Some(host) = circuit_host.as_deref_mut()
                                    {
                                        host.outcome.open_block =
                                            Some((index, diagram_kind, text.clone()));
                                    }
                                }
                            }
                            _ => {}
                        }
                        let mut copy_clicked = false;
                        let code_frame = egui::Frame::new()
                            .inner_margin(12)
                            .fill(ui.visuals().faint_bg_color)
                            .corner_radius(4)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    if !language.is_empty() {
                                        ui.label(RichText::new(language).small().weak());
                                    }
                                    if ui.small_button("Copy").clicked() {
                                        copy_clicked = true;
                                        ui.ctx().copy_text(text.clone());
                                    }
                                    if reader {
                                        if caps.code_runner {
                                            crate::cells::controls(ui, language, text);
                                        }
                                        if schemdraw {
                                            crate::schemdraw::controls(ui, text);
                                        }
                                    }
                                    if !caps.cad && crate::cad::is_cad(language) {
                                        ui.label(
                                            RichText::new("3D CAD plugin disabled (More → Plugins)")
                                                .small()
                                                .weak(),
                                        );
                                    } else if !caps.plots && language == "plot" {
                                        ui.label(
                                            RichText::new(
                                                "Interactive Plots plugin disabled (More → Plugins)",
                                            )
                                            .small()
                                            .weak(),
                                        );
                                    }
                                });
                                egui::ScrollArea::horizontal()
                                    .id_salt(("reading-code", index))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(crate::syntax::job(
                                                ui, language, text,
                                            ))
                                            .extend()
                                            .selectable(true),
                                        );
                                    });
                            });
                        if interactive
                            && !copy_clicked
                            && ui.input(|i| {
                                i.pointer
                                    .button_double_clicked(egui::PointerButton::Primary)
                                    && i.pointer
                                        .interact_pos()
                                        .is_some_and(|p| code_frame.response.rect.contains(p))
                            })
                            && let Some(host) = circuit_host.as_deref_mut()
                        {
                            host.outcome.open_block = Some((index, diagram_kind, text.clone()));
                        }
                        if reader && caps.code_runner {
                            crate::cells::output(ui, language, text);
                        }
                    }
                }
                Block::Math(value) => {
                    let response = ui
                        .vertical_centered(|ui| crate::math::show(ui, value, true))
                        .response;
                    if jump == Some(index) {
                        response.scroll_to_me(Some(egui::Align::Center));
                    }
                    if reader && let Some(findings) = self.checks.get(&index) {
                        for (number, finding) in findings.iter().enumerate() {
                            if step_finding(
                                ui,
                                finding,
                                egui::Id::new(("step-check", index, number)),
                            ) {
                                target = Some(format!("{TUTOR_LINK}{value}"));
                            }
                        }
                    }
                }
                Block::Table(rows) => table(ui, rows, index, &mut target),
                Block::Rule => {
                    ui.separator();
                }
            }
            index += 1;
        }
        target
    }
}

/// A bordered table with a header row, like the web preview.
fn table(ui: &mut egui::Ui, rows: &[Vec<Vec<Ink>>], index: usize, target: &mut Option<String>) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let cell_width = (ui.available_width() / columns as f32).floor().max(110.);
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let header_fill = ui.visuals().faint_bg_color;
    egui::ScrollArea::horizontal()
        .id_salt(("reading-table", index))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let left = ui.cursor().left();
            let mut edges = vec![ui.cursor().top()];
            let background = ui.painter().add(egui::Shape::Noop);
            for (row_index, row) in rows.iter().enumerate() {
                let header = row_index == 0;
                let response = ui.horizontal_top(|ui| {
                    for column in 0..columns {
                        ui.allocate_ui_with_layout(
                            egui::vec2(cell_width, 0.),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                egui::Frame::new()
                                    .inner_margin(egui::Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(cell_width - 24.);
                                        ui.spacing_mut().item_spacing = egui::vec2(0., 4.);
                                        let Some(cell) = row.get(column) else {
                                            return;
                                        };
                                        if header {
                                            let bold: Vec<_> = cell
                                                .iter()
                                                .cloned()
                                                .map(|mut ink| {
                                                    if let Ink::Text { strong, .. } = &mut ink {
                                                        *strong = true;
                                                    }
                                                    ink
                                                })
                                                .collect();
                                            inline(ui, &bold, target);
                                        } else {
                                            inline(ui, cell, target);
                                        }
                                    });
                            },
                        );
                    }
                });
                edges.push(response.response.rect.bottom());
            }
            let right = left + cell_width * columns as f32;
            let top = edges[0];
            let bottom = *edges.last().unwrap_or(&top);
            if rows.len() > 1 {
                ui.painter().set(
                    background,
                    egui::Shape::rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(left, top),
                            egui::pos2(right, edges[1]),
                        ),
                        0.,
                        header_fill,
                    ),
                );
            }
            let painter = ui.painter();
            for y in &edges {
                painter.hline(left..=right, *y, stroke);
            }
            for column in 0..=columns {
                painter.vline(left + cell_width * column as f32, top..=bottom, stroke);
            }
        });
    ui.add_space(4.);
}

/// Link target that asks the AI tutor about the equation that follows it.
pub const TUTOR_LINK: &str = "flowstate-tutor:";

/// A tutor-style note under an equation: the kind of slip, with the numbers on request.
/// Returns true when the student asks the AI tutor about it.
fn step_finding(ui: &mut egui::Ui, finding: &crate::checker::Finding, id: egui::Id) -> bool {
    let mut ask = false;
    let warn = crate::theme::IMPORTANT;
    let paper = ui.visuals().panel_fill;
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 10,
            right: 10,
            top: 6,
            bottom: 6,
        })
        .fill(crate::theme::surface(paper, warn, 0.1))
        .stroke(egui::Stroke::new(
            1.0_f32,
            crate::theme::surface(paper, warn, 0.4),
        ))
        .corner_radius(6)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                crate::widgets::inline_icon(ui, crate::widgets::Icon::Warning, warn);
                if finding.line > 1 {
                    ui.label(RichText::new(format!("Line {}", finding.line)).strong());
                }
                ui.label(&finding.hint);
                if ui
                    .link(if open { "Hide why" } else { "Why?" })
                    .on_hover_text("Show the numbers behind this hint")
                    .clicked()
                {
                    open = !open;
                }
                ask = ui
                    .link("Ask the tutor")
                    .on_hover_text("Ask your AI connection for a hint, not the answer")
                    .clicked();
            });
            if open {
                ui.label(RichText::new(&finding.why).color(ui.visuals().weak_text_color()));
            }
        });
    ui.data_mut(|data| data.insert_temp(id, open));
    ask
}

#[derive(Clone, Copy)]
struct ListStyle {
    /// Circled markers, like the web app's highlight style.
    highlight: bool,
    /// The band color of the section the list sits in.
    tone: usize,
}

/// A list item with a hanging indent, so wrapped lines align with the text, not the marker.
fn list_item(
    ui: &mut egui::Ui,
    depth: u8,
    marker: Option<Marker>,
    line: &[Ink],
    style: ListStyle,
    target: &mut Option<String>,
) {
    ui.horizontal_top(|ui| {
        let spacing = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 0.;
        // Let nested markers line up just past their parent's text. Keep enough
        // space for wrapped lines in narrow split panes, even six levels deep.
        let step = ((ui.available_width() - 150.) / 6.).clamp(14., 32.);
        if depth > 0 {
            ui.add_space(f32::from(depth) * step);
        }
        let (rect, _) = ui.allocate_exact_size(egui::vec2(30., 25.), egui::Sense::hover());
        if let Some(marker) = marker {
            paint_marker(ui, rect, marker, depth, style);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            inline(ui, line, target);
        });
    });
}

fn paint_marker(ui: &egui::Ui, rect: egui::Rect, marker: Marker, depth: u8, style: ListStyle) {
    let painter = ui.painter();
    let visuals = ui.visuals();
    let ink = visuals.text_color();
    let paper = visuals.panel_fill;
    let center = egui::pos2(rect.left() + 10., rect.top() + 12.5);
    match marker {
        Marker::Task(done) => {
            let square = egui::Rect::from_center_size(center, egui::vec2(15., 15.));
            if done {
                painter.rect_filled(square, 3., ink);
                painter.add(egui::Shape::line(
                    vec![
                        center + egui::vec2(-4., 0.),
                        center + egui::vec2(-1., 3.5),
                        center + egui::vec2(4.5, -3.5),
                    ],
                    egui::Stroke::new(1.75_f32, paper),
                ));
            } else {
                painter.rect_stroke(
                    square,
                    3.,
                    egui::Stroke::new(1.25_f32, visuals.weak_text_color()),
                    egui::StrokeKind::Inside,
                );
            }
        }
        Marker::Bullet if style.highlight => {
            let tone = tone_color(style.tone);
            let strength = if visuals.dark_mode { 0.55 } else { 0.8 };
            let fill = crate::theme::surface(
                paper,
                tone,
                if depth == 0 { strength } else { strength * 0.5 },
            );
            painter.circle_filled(center, 10., fill);
            painter.text(
                center - egui::vec2(-0.5, 1.),
                egui::Align2::CENTER_CENTER,
                "›",
                egui::FontId::new(16., egui::FontFamily::Name("Display".into())),
                ink,
            );
        }
        Marker::Number(index) if style.highlight => {
            painter.circle_filled(center, 10., crate::theme::surface(paper, ink, 0.1));
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                index.to_string(),
                egui::FontId::proportional(if index < 100 { 11.5 } else { 9. }),
                ink,
            );
        }
        Marker::Bullet => {
            let radius = if depth == 0 { 2.75 } else { 2.25 };
            if depth == 0 {
                painter.circle_filled(center, radius, ink);
            } else {
                painter.circle_stroke(center, radius, egui::Stroke::new(1.0_f32, ink));
            }
        }
        Marker::Number(index) => {
            painter.text(
                egui::pos2(rect.right() - 8., center.y),
                egui::Align2::RIGHT_CENTER,
                format!("{index}."),
                egui::FontId::proportional(16.),
                ink,
            );
        }
    }
}

fn inline(ui: &mut egui::Ui, line: &[Ink], target: &mut Option<String>) {
    let font = egui::FontId::proportional(16.);
    if line
        .iter()
        .all(|ink| matches!(ink, Ink::Text { link: None, .. }))
    {
        let mut job = egui::text::LayoutJob::default();
        let color = ui.visuals().text_color();
        for ink in line {
            if let Ink::Text {
                value,
                strong,
                emphasis,
                strike,
                code,
                ..
            } = ink
            {
                let font_id = if *code {
                    egui::FontId::monospace(15.)
                } else if *strong {
                    egui::FontId::new(16., egui::FontFamily::Name("Display".into()))
                } else {
                    font.clone()
                };
                job.append(
                    value,
                    0.,
                    egui::TextFormat {
                        font_id,
                        color,
                        italics: *emphasis,
                        strikethrough: if *strike {
                            egui::Stroke::new(1.0_f32, color)
                        } else {
                            egui::Stroke::NONE
                        },
                        line_height: Some(25.),
                        ..Default::default()
                    },
                );
            }
        }
        ui.add(egui::Label::new(job).wrap().selectable(true));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        for ink in line {
            match ink {
                Ink::Math(source) => crate::math::show(ui, source, false),
                Ink::Picture { source, alt } => {
                    if ["data:image/png;base64,", "data:image/jpeg;base64,"]
                        .iter()
                        .any(|prefix| source.starts_with(prefix))
                    {
                        crate::graphics::show(ui, crate::graphics::Kind::EmbeddedImage, source);
                    } else if source.starts_with("https://") || source.starts_with("http://") {
                        ui.vertical(|ui| {
                            ui.hyperlink_to(
                                if alt.is_empty() { "Open image" } else { alt },
                                source,
                            );
                            if source.starts_with("https://") {
                                crate::graphics::show_remote_image(ui, source);
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new(if alt.is_empty() {
                                "Image attachment"
                            } else {
                                alt
                            })
                            .weak(),
                        )
                        .on_hover_text(source);
                    }
                }
                Ink::Text {
                    value,
                    link,
                    code,
                    strong,
                    emphasis,
                    strike,
                } => {
                    let mut text = RichText::new(value).font(if *code {
                        egui::FontId::monospace(15.)
                    } else if *strong {
                        // Inter ships as one weight; the display face carries bold text.
                        egui::FontId::new(16., egui::FontFamily::Name("Display".into()))
                    } else {
                        font.clone()
                    });
                    if link.is_some() {
                        // Links share the body color in some palettes; underline them as the web does.
                        text = text.underline();
                    }
                    if *emphasis {
                        text = text.italics();
                    }
                    if *strike {
                        text = text.strikethrough();
                    }
                    match link {
                        Some(Link::Wiki(destination)) => {
                            if ui.link(text).clicked() {
                                *target = Some(destination.clone());
                            }
                        }
                        Some(Link::Web(url)) => {
                            ui.hyperlink_to(text, url);
                        }
                        Some(Link::Definition(definition)) => {
                            ui.add(
                                egui::Label::new(
                                    text.underline().color(ui.visuals().hyperlink_color),
                                )
                                .wrap()
                                .selectable(true),
                            )
                            .on_hover_text(definition.as_ref());
                        }
                        None => {
                            ui.add(egui::Label::new(text).wrap().selectable(true));
                        }
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callout_and_legacy_video_render_without_enabling_raw_html() {
        let document = Document::parse(
            "> [!TIP]\n> Show your work.\n\n<video src=\"https://example.com/lab.mp4\" controls></video>\n",
        );
        assert!(
            matches!(document.blocks.as_slice(), [Block::Quote(Some(BlockQuoteKind::Tip), None, _), Block::Video(url)] if url == "https://example.com/lab.mp4"),
            "{:?}",
            document.blocks
        );
        assert!(video_source("<video src='file:///tmp/private'></video>").is_none());
    }

    #[test]
    fn table_keeps_measurement_labels_and_values_on_a_single_line() {
        let context = egui::Context::default();
        crate::theme::install_fonts(&context);
        let doc = Document::parse(
            "| Trial | Length (m) | Period (s) |\n| --- | --- | --- |\n| A | 0.25 | 1.00 |",
        );
        let render = || {
            context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(470., 400.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        doc.show(ui, &mut Default::default(), None, true, true);
                    });
                },
            )
        };
        let _ = render();
        let output = render();
        for label in ["Trial", "Length (m)", "Period (s)", "0.25", "1.00"] {
            assert!(
                output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text)
                    if text.galley.job.text == label && text.galley.rows.len() == 1)
                }),
                "table cell wraps or is missing: {label}"
            );
        }
    }

    #[test]
    fn nested_list_markers_indent_at_each_level_and_siblings_align() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let doc = Document::parse("- Parent\n  - Child\n    - [x] Grandchild\n  - Peer\n- Last");
        for (width, highlight) in [(500., true), (290., false)] {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 450.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        doc.show(ui, &mut Default::default(), None, true, highlight);
                    });
                },
            );
            let x = |name| {
                out.shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(t) if t.galley.job.text == name => Some(t.pos.x),
                        _ => None,
                    })
                    .unwrap()
            };
            assert_eq!(x("Parent"), x("Last"));
            assert_eq!(x("Child"), x("Peer"));
            let step = x("Child") - x("Parent");
            assert!((16. ..=32.).contains(&step));
            assert!((x("Grandchild") - x("Child") - step).abs() < 1.);
        }
    }

    #[test]
    fn list_items_keep_their_markers_and_depth_for_highlighted_lists() {
        let doc =
            Document::parse("- first\n- [x] done\n  - nested\n\n3. three\n4. four\n\n> - quoted\n");
        let items: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Item { depth, marker, .. } => Some((*depth, *marker)),
                _ => None,
            })
            .collect();
        assert_eq!(
            items,
            [
                (0, Some(Marker::Bullet)),
                (0, Some(Marker::Task(true))),
                (1, Some(Marker::Bullet)),
                (0, Some(Marker::Number(3))),
                (0, Some(Marker::Number(4))),
            ]
        );
        // Lists inside quotes keep a written marker, since quotes render as one block.
        assert!(doc.blocks.iter().any(|block| matches!(
            block,
            Block::Quote(_, _, line)
                if matches!(line.first(), Some(Ink::Text { value, .. }) if value == "•  ")
        )));
    }

    #[test]
    fn headings_record_nested_extent_and_wikilinks_keep_alias() {
        let doc = Document::parse(
            "## Topic\n\n### Detail\n\nSee [[Lab notes|the lab]].\n\n## Review\n\n$$x^2$$",
        );
        assert!(matches!(doc.blocks[0], Block::Heading { end: 3, .. }));
        assert!(matches!(doc.blocks[1], Block::Heading { end: 3, .. }));
        let Block::Paragraph(line) = &doc.blocks[2] else {
            panic!("Expected a paragraph")
        };
        assert!(line.iter().any(|span| matches!(span, Ink::Text {value,link:Some(Link::Wiki(target)), ..} if value == "the lab" && target == "Lab notes")));
        assert!(matches!(&doc.blocks[4], Block::Math(source) if source == "x^2"));
    }
}
