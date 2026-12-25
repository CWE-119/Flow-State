//! Parse Markdown once per document revision and render it without a webview.
use crate::note_style::{self, NoteStyle, TableLook};
use eframe::egui::{self, Color32, RichText};
use flowstate_domain::{Note, note_query};
use pulldown_cmark::{BlockQuoteKind, Event, LinkType, Options, Parser, Tag, TagEnd};
use std::{
    cell::{Cell, RefCell},
    sync::{Arc, OnceLock},
};

thread_local! {
    /// Screen tops of the headings drawn inside `heading_positions` / `layout_positions`.
    static HEADING_TOPS: RefCell<Option<Vec<(usize, f32)>>> = const { RefCell::new(None) };
    /// Screen tops of every outermost block drawn inside `layout_positions`: (block index, top).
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
    /// Offer “Ask” beside the block under the pointer.
    pub ask: bool,
    /// Offer to write a graph into the note.
    pub keep: bool,
    /// Leave the column for `[!side]` notes free even without any, as Cornell paper does.
    pub cue: bool,
    pub style: NoteStyle,
}

impl Default for RenderCapabilities {
    fn default() -> Self {
        Self {
            cad: true,
            plots: true,
            diagrams: true,
            code_runner: true,
            ask: false,
            keep: false,
            cue: false,
            style: NoteStyle::default(),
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
            ask: plugins.is_enabled(FeaturePlugin::AiAssistant),
            keep: false,
            cue: false,
            style: NoteStyle::default(),
        }
    }
}

pub struct LayoutPositions {
    pub headings: Vec<(usize, f32)>,
    pub blocks: Vec<(usize, f32)>,
}

/// Runs `draw` and returns where each heading and each block that was drawn starts on screen:
/// (block index, top).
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

/// A fingerprint of each block's own lines. Saved ink refers to them, so the function never
/// changes (FNV-1a, unlike the standard hasher, promises that).
fn fingerprints(source: &str, starts: &[usize]) -> Vec<u32> {
    let lines: Vec<&str> = source.lines().collect();
    let mut repeat = 0_u8;
    starts
        .iter()
        .enumerate()
        .map(|(index, &start)| {
            // Several blocks can come from one line, such as a picture inside a sentence.
            repeat = if index > 0 && starts[index - 1] == start {
                repeat.wrapping_add(1)
            } else {
                0
            };
            let end = starts[index + 1..]
                .iter()
                .copied()
                .find(|next| *next > start)
                .unwrap_or(lines.len());
            let text = lines.get(start..end.min(lines.len())).unwrap_or_default();
            text.iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .flat_map(|line| line.bytes().chain(*b"\n"))
                .chain([repeat])
                .fold(0x811c_9dc5, |hash: u32, byte| {
                    (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
                })
        })
        .collect()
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
        /// Written as `==highlighted==`.
        mark: bool,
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
    /// The target, and how the note starts once `link_notes` has found it.
    Wiki(String, Option<Arc<str>>),
    /// A note by id, from a query block.
    Note(i64),
    Tag(String),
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
    /// Front matter as key and value.
    Properties(Vec<(String, Vec<Ink>)>),
    /// `![[Note]]` or `![[Note#Heading]]`; empty until `link_notes` finds the note.
    Embed {
        target: String,
        title: String,
        document: Option<Box<Document>>,
    },
    /// The columns of a `board` query, or one unnamed column for a `list`.
    Board(Vec<(String, Vec<Vec<Ink>>)>),
    Question(Box<crate::quiz::Quiz>),
    Notice(String),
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
/// Graphs of the display equations. Reading a formula as mathematics is slow compared with
/// showing it, so each one is read when it first comes into view.
#[derive(Default)]
struct EquationPlots {
    /// Every formula of the note by block, because one can define a letter for another.
    sources: Vec<(usize, String)>,
    known: std::sync::OnceLock<crate::plots::latex::Known>,
    read: std::collections::HashMap<
        usize,
        std::sync::OnceLock<Option<crate::plots::latex::Equation>>,
    >,
}

impl EquationPlots {
    fn get(&self, index: usize, latex: &str) -> Option<&crate::plots::latex::Equation> {
        self.read
            .get(&index)?
            .get_or_init(|| {
                let known = self.known.get_or_init(|| {
                    crate::plots::latex::Known::read(
                        self.sources
                            .iter()
                            .map(|(at, source)| (*at, source.as_str())),
                    )
                });
                crate::plots::latex::read(latex, known, index)
            })
            .as_ref()
    }
}

impl std::fmt::Debug for EquationPlots {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EquationPlots")
            .field("count", &self.read.len())
            .finish()
    }
}

#[derive(Default, Debug)]
pub struct Document {
    blocks: Vec<Block>,
    /// Original 0-based Markdown source line where each block starts.
    block_lines: Vec<usize>,
    /// Tells each block apart from the others by its source text.
    prints: Vec<u32>,
    /// Step-check findings for display equations, by block index.
    checks: std::collections::HashMap<usize, Vec<crate::checker::Finding>>,
    /// Plottable display equations with note-wide variable/unit awareness (`plots::latex`).
    equation_plots: EquationPlots,
    /// Plottable numeric tables converted to scatter + auto-fit plot specs.
    table_plots: std::collections::HashMap<usize, String>,
    /// Foldable callouts by first block: the block after them, and whether they start closed.
    folds: std::collections::HashMap<usize, (usize, bool)>,
    /// Quote blocks written as `[!side]`, which sit in the margin.
    sides: std::collections::HashSet<usize>,
}

/// Where a document looks up the notes it embeds, links to and queries.
pub struct Library<'a, 'b> {
    pub notes: &'a [Note],
    pub resolve: &'b mut dyn FnMut(&str) -> Option<&'a Note>,
    pub folder: &'b dyn Fn(&Note) -> String,
}

/// Embeds inside embeds, and embeds on one page, stop here.
const EMBED_DEPTH: usize = 4;
const EMBED_LIMIT: usize = 40;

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
    callout: Option<Callout>,
    /// The open quote is a foldable callout: its first block and whether it starts closed.
    fold: Option<(usize, bool)>,
    side: bool,
    /// The paragraph so far is one `![[embed]]`.
    embed: Option<String>,
    lists: Vec<Option<u64>>,
    /// The marker of a list item whose first line hasn't been flushed yet.
    item: Option<Marker>,
    /// Source, alternative text, and whether it embeds a note.
    image: Option<(String, String, bool)>,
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
        if let Some((_, alt, _)) = &mut self.image {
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
                mark: false,
                link: self.link.clone(),
            });
        }
    }
    fn paragraph(&mut self) {
        if self.line.is_empty() || self.table.is_some() {
            return;
        }
        let mut line = std::mem::take(&mut self.line);
        if let Some(target) = self.embed.take()
            && line.len() == 1
            && self.lists.is_empty()
            && self.quotes.is_empty()
        {
            let start_byte = self.block_start.take().unwrap_or_default();
            let block = Block::Embed {
                target,
                title: String::new(),
                document: None,
            };
            self.push_block(block, start_byte);
            return;
        }
        decorate(&mut line);
        let marker = self.item.take();
        let block = if let Some(kind) = self.quotes.last_mut() {
            if let Some(marker) = marker {
                let indent = "  ".repeat(self.lists.len().saturating_sub(1).min(6));
                line.insert(0, plain_ink(format!("{indent}{}", marker.text()), None));
            }
            let mut kind = kind.take();
            let mut title = None;
            if kind.is_none()
                && let Some(callout) = self.callout.take().or_else(|| {
                    // A callout with only a header line has no soft break.
                    let header = callout_header(&line)?;
                    line.clear();
                    Some(header)
                })
            {
                self.side = callout.side;
                self.fold = callout
                    .closed
                    .map(|closed| (self.document.blocks.len(), closed));
                kind = (!callout.side).then_some(callout.kind);
                title = callout.title;
            }
            if line.is_empty() && kind.is_none() {
                return;
            }
            if self.side {
                self.document.sides.insert(self.document.blocks.len());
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
                // Text of a heading or an equation before it may have left its own start behind.
                Tag::Paragraph => self.block_start = Some(range.start),
                Tag::Heading { level, .. } => {
                    self.paragraph();
                    self.heading = Some(level as u8);
                    self.heading_start = range.start;
                }
                Tag::CodeBlock(kind) => {
                    self.paragraph();
                    let label = match kind {
                        pulldown_cmark::CodeBlockKind::Fenced(language) => {
                            flowstate_domain::fence_language(&language).to_owned()
                        }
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
                        Some(Link::Wiki(dest_url.into_string(), None))
                    } else if ["https://", "http://", "mailto:"]
                        .iter()
                        .any(|prefix| dest_url.starts_with(prefix))
                    {
                        Some(Link::Web(dest_url.into_string()))
                    } else {
                        None
                    };
                }
                Tag::Image {
                    dest_url,
                    link_type,
                    ..
                } => {
                    let note = matches!(link_type, LinkType::WikiLink { .. });
                    self.image = Some((dest_url.into_string(), String::new(), note))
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
                    self.block_start = None;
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
                        let block = if language == "question" {
                            match crate::quiz::Quiz::parse(&text) {
                                Ok(quiz) => Block::Question(Box::new(quiz)),
                                Err(error) => Block::Notice(format!("Question: {error}")),
                            }
                        } else {
                            Block::Code { language, text }
                        };
                        self.push_block(block, start);
                    }
                }
                TagEnd::BlockQuote(_) => {
                    self.paragraph();
                    if let Some(callout) = self.callout.take() {
                        let start = self.quote_start;
                        self.push_block(
                            Block::Quote(Some(callout.kind), callout.title, Vec::new()),
                            start,
                        );
                    }
                    if let Some((first, closed)) = self.fold.take() {
                        let end = self.document.blocks.len();
                        self.document.folds.insert(first, (end, closed));
                    }
                    self.side = false;
                    self.quotes.pop();
                }
                TagEnd::Emphasis => self.emph = self.emph.saturating_sub(1),
                TagEnd::Strong => self.strong = self.strong.saturating_sub(1),
                TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
                TagEnd::Link => self.link = None,
                TagEnd::Image => {
                    if let Some((source, alt, note)) = self.image.take() {
                        if note {
                            if self.line.is_empty() {
                                self.embed = Some(source.clone());
                            }
                            // Beside other text an embed reads as a link.
                            let link = Link::Wiki(source.clone(), None);
                            let text = if alt.is_empty() { source } else { alt };
                            self.line.push(plain_ink(text, Some(link)));
                        } else {
                            self.line.push(Ink::Picture { source, alt });
                        }
                    }
                }
                TagEnd::List(_) => {
                    self.lists.pop();
                }
                TagEnd::TableCell => {
                    decorate(&mut self.line);
                    self.row.push(std::mem::take(&mut self.line));
                }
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
                self.block_start = None;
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

fn preview_links<'i>(line: impl IntoIterator<Item = &'i mut Ink>, library: &mut Library<'_, '_>) {
    for ink in line {
        if let Ink::Text {
            link: Some(Link::Wiki(target, excerpt)),
            ..
        } = ink
        {
            let name = target.split('#').next().unwrap_or_default().trim();
            if !name.is_empty() {
                *excerpt = (library.resolve)(name).map(excerpt_of);
            }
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

struct Callout {
    kind: BlockQuoteKind,
    title: Option<String>,
    /// `[!tip]-` starts closed and `[!tip]+` open; without a sign it doesn't fold.
    closed: Option<bool>,
    side: bool,
}

fn plain_ink(value: impl Into<String>, link: Option<Link>) -> Ink {
    Ink::Text {
        value: value.into(),
        strong: false,
        emphasis: false,
        strike: false,
        code: false,
        mark: false,
        link,
    }
}

/// Marks `==text==` and turns `#tags` into links.
fn decorate(line: &mut Vec<Ink>) {
    static TAG: OnceLock<regex::Regex> = OnceLock::new();
    let tag = TAG.get_or_init(|| {
        regex::Regex::new(r"(?:^|[\s(])#(\p{L}[\p{L}\p{N}_/-]*)").expect("tag pattern")
    });
    fn prose(ink: &Ink) -> Option<&str> {
        match ink {
            Ink::Text {
                value, code: false, ..
            } => Some(value),
            _ => None,
        }
    }
    if !line
        .iter()
        .filter_map(prose)
        .any(|text| text.contains("==") || text.contains('#'))
    {
        return;
    }
    // Delimiters as (run, byte). A pair opens before text and closes after it, so the
    // `==` of a comparison with spaces around it stays as written.
    let mut pairs: Vec<((usize, usize), (usize, usize))> = Vec::new();
    let mut open = None;
    for (index, ink) in line.iter().enumerate() {
        let Some(value) = prose(ink) else { continue };
        let mut from = 0;
        while let Some(found) = value[from..].find("==") {
            let at = from + found;
            from = at + 2;
            // At the edge of a run the neighbour is other text, such as bold.
            let touches = |c: Option<char>| c.is_none_or(|c| !c.is_whitespace() && c != '=');
            let closes = touches(value[..at].chars().next_back());
            let opens = touches(value[from..].chars().next());
            match open {
                Some(start) if closes => {
                    pairs.push((start, (index, at)));
                    open = None;
                }
                None if opens => open = Some((index, at)),
                _ => {}
            }
        }
    }
    let marked = |at: (usize, usize)| pairs.iter().any(|(a, b)| *a < at && at < *b);
    let mut result = Vec::with_capacity(line.len() + pairs.len() * 2);
    for (index, ink) in std::mem::take(line).into_iter().enumerate() {
        let Ink::Text {
            value,
            strong,
            emphasis,
            strike,
            code,
            link,
            ..
        } = &ink
        else {
            result.push(ink);
            continue;
        };
        // `at` is any byte inside the piece, to tell whether a pair surrounds it.
        let mut push = |text: &str, at: usize, link: Option<Link>| {
            if !text.is_empty() {
                result.push(Ink::Text {
                    value: text.to_owned(),
                    strong: *strong,
                    emphasis: *emphasis,
                    strike: *strike,
                    code: *code,
                    mark: marked((index, at)),
                    link,
                });
            }
        };
        let mut start = 0;
        let cuts = pairs
            .iter()
            .flat_map(|(a, b)| [*a, *b])
            .filter(|(own, _)| *own == index)
            .map(|(_, at)| at)
            .chain([value.len()]);
        for cut in cuts {
            let piece = &value[start..cut];
            let mut from = 0;
            if link.is_none() && !code {
                for found in tag.captures_iter(piece) {
                    let name = found.get(1).expect("tag name");
                    let hash = name.start() - 1;
                    push(&piece[from..hash], start + from, None);
                    push(
                        &piece[hash..name.end()],
                        start + hash,
                        Some(Link::Tag(name.as_str().to_owned())),
                    );
                    from = name.end();
                }
            }
            push(&piece[from..], start + from, link.clone());
            start = (cut + 2).min(value.len());
        }
    }
    *line = result;
}

/// A property value with its `[[links]]` and web addresses clickable.
fn property_value(value: &str) -> Vec<Ink> {
    if value.starts_with("https://") || value.starts_with("http://") {
        return vec![plain_ink(value, Some(Link::Web(value.to_owned())))];
    }
    let mut line = Vec::new();
    let mut rest = value;
    while let Some((before, after)) = rest.split_once("[[") {
        let Some((target, tail)) = after.split_once("]]") else {
            break;
        };
        if !before.is_empty() {
            line.push(plain_ink(before, None));
        }
        let (target, name) = target.split_once('|').unwrap_or((target, target));
        line.push(plain_ink(name, Some(Link::Wiki(target.to_owned(), None))));
        rest = tail;
    }
    if !rest.is_empty() || line.is_empty() {
        line.push(plain_ink(if rest.is_empty() { "—" } else { rest }, None));
    }
    line
}

/// The start of a note as plain text, for a link's hover card.
fn excerpt_of(note: &Note) -> Arc<str> {
    let mut text = note.title.clone();
    let mut length = 0;
    for line in note_query::body(&note.content).lines() {
        let line = line.trim().trim_start_matches(['#', '>', '-', '*', ' ']);
        if line.is_empty() || line.starts_with("```") {
            continue;
        }
        text.push('\n');
        text.extend(line.chars().take(240));
        length += line.len();
        if length > 320 {
            text.push('…');
            break;
        }
    }
    text.into()
}

/// A `notes` query as a table, list or board of links.
fn query_block(source: &str, library: &Library<'_, '_>) -> Block {
    use note_query::{Query, Row, View};
    let query = match Query::parse(source) {
        Ok(query) => query,
        Err(error) => return Block::Notice(format!("Notes: {error}")),
    };
    let rows = query.run(library.notes, library.folder);
    if rows.is_empty() {
        return Block::Notice("No notes match this query".into());
    }
    let title = |row: &Row| {
        let name = if row.title.trim().is_empty() {
            "Untitled"
        } else {
            &row.title
        };
        plain_ink(name, Some(Link::Note(row.id)))
    };
    let details = |row: &Row| {
        let mut line = vec![title(row)];
        for value in row.values.iter().filter(|value| !value.is_empty()) {
            line.push(plain_ink(format!("  ·  {value}"), None));
        }
        line
    };
    match &query.view {
        View::Table => {
            let mut table = vec![vec![vec![plain_ink("Note", None)]]];
            for field in &query.fields {
                let mut letters = field.chars();
                let name: String = letters
                    .next()
                    .into_iter()
                    .flat_map(char::to_uppercase)
                    .chain(letters)
                    .collect();
                table[0].push(vec![plain_ink(name, None)]);
            }
            for row in &rows {
                let mut cells = vec![vec![title(row)]];
                cells.extend(row.values.iter().map(|value| property_value(value)));
                table.push(cells);
            }
            Block::Table(table)
        }
        View::List => Block::Board(vec![(String::new(), rows.iter().map(details).collect())]),
        View::Board(_) => {
            let mut columns: Vec<(String, Vec<Vec<Ink>>)> = Vec::new();
            for row in &rows {
                let name = if row.group.is_empty() {
                    "Not set"
                } else {
                    &row.group
                };
                match columns.iter_mut().find(|(own, _)| own == name) {
                    Some((_, cards)) => cards.push(details(row)),
                    None => columns.push((name.to_owned(), vec![details(row)])),
                }
            }
            // Lifecycle columns read in the order notes move through them.
            columns.sort_by_key(|(name, _)| {
                flowstate_domain::KnowledgeStage::ALL
                    .iter()
                    .position(|stage| stage.label() == name)
                    .unwrap_or(usize::MAX)
            });
            Block::Board(columns)
        }
    }
}

/// Parse an Obsidian callout header such as `[!tip] Exam shortcut`.
fn callout_header(line: &[Ink]) -> Option<Callout> {
    let mut text = String::new();
    for ink in line {
        match ink {
            Ink::Text { value, .. } | Ink::Math(value) => text.push_str(value),
            Ink::Picture { .. } => return None,
        }
    }
    let rest = text.trim_start().strip_prefix("[!")?;
    let (name, title) = rest.split_once(']')?;
    let sign = title
        .chars()
        .next()
        .filter(|c| matches!(c, '+' | '-'))
        .or_else(|| name.trim_end().chars().next_back());
    let closed = match sign {
        Some('-') => Some(true),
        Some('+') => Some(false),
        _ => None,
    };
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
    Some(Callout {
        kind,
        title: (!title.is_empty()).then(|| title.to_owned()),
        closed,
        side: matches!(name.as_str(), "side" | "margin" | "aside"),
    })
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
pub(crate) fn tone_color(tone: usize) -> Color32 {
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
    let mut layout =
        egui::AtomLayout::new(RichText::new(label).font(note_style::heading_font(ui, size)))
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
        let properties = note_query::front_matter(source).0;
        let original = source;
        let source = &*note_query::blank_front_matter(source);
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
        if !properties.is_empty() {
            let rows = properties
                .into_iter()
                .map(|(key, value)| (key, property_value(&value)))
                .collect();
            builder.document.blocks.push(Block::Properties(rows));
            builder.document.block_lines.push(0);
        }
        for (event, range) in markdown(&source).into_offset_iter() {
            builder.consume(event, range);
        }
        builder.paragraph();
        debug_assert_eq!(
            builder.document.blocks.len(),
            builder.document.block_lines.len()
        );
        builder.document.prints = fingerprints(original, &builder.document.block_lines);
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
        builder.document.index_equation_plots();
        builder.document
    }

    /// Scans note equations (including inline `$...$` variable definitions like `$R = 4.7\,\mathrm{k\Omega}$`)
    /// and numeric tables once per parse so Preview can offer instant Derive-style inline plots.
    fn index_equation_plots(&mut self) {
        let mut all_math: Vec<(usize, String)> = Vec::new();
        let collect_ink = |index: usize, line: &[Ink], out: &mut Vec<(usize, String)>| {
            for ink in line {
                if let Ink::Math(src) = ink {
                    out.push((index, src.clone()));
                }
            }
        };
        for (index, block) in self.blocks.iter().enumerate() {
            match block {
                Block::Math(src) => all_math.push((index, src.clone())),
                Block::Paragraph(line) | Block::Item { line, .. } | Block::Quote(_, _, line) => {
                    collect_ink(index, line, &mut all_math);
                }
                Block::Properties(rows) => {
                    for (_, line) in rows {
                        collect_ink(index, line, &mut all_math);
                    }
                }
                Block::Table(rows) => {
                    for row in rows {
                        for cell in row {
                            collect_ink(index, cell, &mut all_math);
                        }
                    }
                }
                _ => {}
            }
        }
        self.equation_plots.sources = all_math;
        for (index, block) in self.blocks.iter().enumerate() {
            match block {
                Block::Math(_) => {
                    self.equation_plots.read.insert(index, Default::default());
                }
                Block::Table(rows) if rows.len() >= 3 => {
                    let header: Vec<String> = rows[0].iter().map(|cell| plain_text(cell)).collect();
                    let body: Vec<Vec<String>> = rows[1..]
                        .iter()
                        .map(|row| row.iter().map(|cell| plain_text(cell)).collect())
                        .collect();
                    if let Some(plot_src) = crate::plots::latex::table(&header, &body) {
                        self.table_plots.insert(index, plot_src);
                    }
                }
                _ => {}
            }
        }
    }

    /// Fills in embeds, link previews and `notes` queries from the other notes.
    pub fn link_notes(&mut self, library: &mut Library<'_, '_>, note: i64) {
        self.link_notes_from(library, &mut vec![note], &mut 0);
    }

    fn link_notes_from(
        &mut self,
        library: &mut Library<'_, '_>,
        trail: &mut Vec<i64>,
        embeds: &mut usize,
    ) {
        for block in &mut self.blocks {
            match block {
                Block::Embed {
                    target,
                    title,
                    document,
                } => {
                    let (name, heading) = target.split_once('#').unwrap_or((target, ""));
                    let name = name.trim();
                    let found = (!name.is_empty())
                        .then(|| (library.resolve)(name))
                        .flatten();
                    let problem = match found {
                        None => format!("No note called “{name}” to show here"),
                        Some(note) if trail.contains(&note.id) => {
                            format!("“{}” would contain itself here", note.title)
                        }
                        Some(_) if trail.len() > EMBED_DEPTH || *embeds >= EMBED_LIMIT => {
                            format!("Too many embedded notes to show “{name}”")
                        }
                        Some(note) => match note_query::section(&note.content, heading) {
                            None => {
                                format!("“{}” has no heading “{}”", note.title, heading.trim())
                            }
                            Some(text) => {
                                *embeds += 1;
                                let mut inner = Document::parse(text);
                                trail.push(note.id);
                                inner.link_notes_from(library, trail, embeds);
                                trail.pop();
                                *title = note.title.clone();
                                *document = Some(Box::new(inner));
                                continue;
                            }
                        },
                    };
                    *block = Block::Notice(problem);
                }
                Block::Code { language, text } if language == "notes" => {
                    *block = query_block(text, library);
                }
                Block::Paragraph(line) | Block::Item { line, .. } | Block::Quote(_, _, line) => {
                    preview_links(line, library)
                }
                Block::Table(rows) => preview_links(rows.iter_mut().flatten().flatten(), library),
                Block::Properties(rows) => {
                    preview_links(rows.iter_mut().flat_map(|row| &mut row.1), library)
                }
                _ => {}
            }
        }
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
                    mark,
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
                                mark: *mark,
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
    /// The source line block `index` starts on.
    pub fn line(&self, index: usize) -> usize {
        self.block_lines.get(index).copied().unwrap_or_default()
    }

    /// A link that writes a graph below block `index`.
    fn keep_link(&self, index: usize, plot: &str) -> String {
        let next = self.block_lines.get(index + 1);
        let line = next.map_or_else(|| "end".into(), usize::to_string);
        format!("{KEEP_LINK}{line}\0{plot}")
    }

    /// A fingerprint for every block, which survives edits to the rest of the note.
    pub fn prints(&self) -> &[u32] {
        &self.prints
    }

    /// The fold states that leave nothing hidden.
    pub fn unfolded(&self) -> std::collections::HashSet<usize> {
        self.folds
            .iter()
            .filter(|(_, (_, closed))| *closed)
            .map(|(index, _)| *index)
            .collect()
    }

    /// Resolve relative to the clicked source line, even for repeated examples.
    pub fn circuit_range(
        &self,
        markdown: &str,
        block_index: usize,
        text: &str,
    ) -> Option<std::ops::Range<usize>> {
        let line = *self.block_lines.get(block_index)?;
        let start = markdown
            .split_inclusive('\n')
            .take(line)
            .map(str::len)
            .sum::<usize>();
        let tail = markdown.get(start..)?;
        let range = flowstate_domain::circuitikz::locate_circuit_block(tail, text)?;
        // A stale preview must never redirect an edit to a later diagram.
        if tail.get(..range.start)?.contains('\n') {
            return None;
        }
        Some(start + range.start..start + range.end)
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
        circuit_host: Option<&mut crate::circuit_canvas::InlineHost<'_>>,
    ) -> Option<String> {
        let (_showing, outermost) = Showing::start();
        if outermost
            && (caps.cue || self.has_side_notes())
            && ui.available_width() >= SIDE_MIN_WIDTH
        {
            // Shift the text over and let `[!side]` notes hang in the column it leaves.
            let area = ui.available_rect_before_wrap();
            let mut text = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(area.with_min_x(area.left() + SIDE_WIDTH + SIDE_GAP))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let mut side_bottom = area.top();
            let target = self.show_blocks(
                &mut text,
                collapsed,
                jump,
                reader,
                highlight,
                caps,
                circuit_host,
                true,
                Some(&mut side_bottom),
            );
            let bottom = text.min_rect().bottom().max(side_bottom);
            ui.advance_cursor_after_rect(egui::Rect::from_min_max(
                area.min,
                egui::pos2(area.right(), bottom),
            ));
            return target;
        }
        self.show_blocks(
            ui,
            collapsed,
            jump,
            reader,
            highlight,
            caps,
            circuit_host,
            outermost,
            None,
        )
    }

    /// Whether some text hangs in the margin column when the page is wide enough.
    pub fn has_side_notes(&self) -> bool {
        !self.sides.is_empty()
    }

    /// The heading level that gets Roman numerals: the first one used more than once.
    fn numbered_level(&self) -> Option<u8> {
        let mut counts = [0usize; 7];
        for (_, level, _) in self.headings() {
            counts[usize::from(level.min(6))] += 1;
        }
        (1..7)
            .find(|level| counts[*level] > 1)
            .or_else(|| (1..7).find(|level| counts[*level] > 0))
            .map(|level| level as u8)
    }

    #[allow(clippy::too_many_arguments)]
    fn show_blocks(
        &self,
        ui: &mut egui::Ui,
        collapsed: &mut std::collections::HashSet<usize>,
        jump: Option<usize>,
        reader: bool,
        highlight: bool,
        caps: RenderCapabilities,
        mut circuit_host: Option<&mut crate::circuit_canvas::InlineHost<'_>>,
        outermost: bool,
        mut side_bottom: Option<&mut f32>,
    ) -> Option<String> {
        let mut target = None;
        let style = caps.style;
        let scale = note_style::size(ui) / note_style::BODY_SIZE;
        let numbered = (reader && style.numerals)
            .then(|| self.numbered_level())
            .flatten();
        let mut number = 0;
        let mut index = 0;
        // Sections take turns through the band colors; their lists pick up the same color.
        let mut tone = 0;
        let mut section = None;
        let heights = (outermost && jump.is_none() && side_bottom.is_none())
            .then(|| Heights::of(ui, highlight, &style))
            .flatten();
        while let Some(block) = self.blocks.get(index) {
            let start = ui.cursor().top();
            let before = ui.next_auto_id();
            if outermost {
                let top = ui.cursor().top();
                BLOCK_ANCHORS.with(|anchors| {
                    if let Some(anchors) = anchors.borrow_mut().as_mut() {
                        anchors.push((index, top));
                    }
                });
            }
            let steady = heights.as_ref().filter(|_| self.keeps_its_height(index));
            if let Some(heights) = steady
                && heights.skip(ui, index, self.prints.get(index).copied())
            {
                index += 1;
                continue;
            }
            match block {
                Block::Heading { title, level, end } => {
                    let mut numeral = None;
                    let mut shown = std::borrow::Cow::Borrowed(title.as_str());
                    if numbered == Some(*level) {
                        number += 1;
                        let text = note_style::roman(number);
                        if ui.max_rect().left() - ui.clip_rect().left() >= 52. {
                            numeral = Some(text);
                        } else {
                            shown = format!("{text}   {title}").into();
                        }
                    }
                    let sized = |size: f32| if style.uniform { 19. } else { size } * scale;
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
                            &shown,
                            shade,
                            sized(match level {
                                1 => 25.,
                                2 => 21.,
                                3 => 18.,
                                _ => 17.,
                            }),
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
                            &shown,
                            None,
                            sized(match level {
                                1 => 27.,
                                2 => 22.,
                                3 => 19.,
                                _ => 17.,
                            }),
                            Some(closed),
                        )
                    } else {
                        let mut text = RichText::new(title).heading();
                        if note_style::styled(ui) {
                            let size = sized(if *level < 3 { 20. } else { 17. });
                            text = text.font(note_style::heading_font(ui, size));
                        }
                        ui.label(text)
                    };
                    if let Some(numeral) = numeral {
                        ui.painter().text(
                            response.rect.left_center() - egui::vec2(14., 0.),
                            egui::Align2::RIGHT_CENTER,
                            numeral,
                            note_style::heading_font(ui, sized(24.)),
                            ui.visuals().weak_text_color(),
                        );
                    }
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
                    let list = ListStyle {
                        highlight: highlight && reader,
                        tone: section.unwrap_or_default(),
                    };
                    list_item(ui, *depth, *marker, line, list, &mut target)
                }
                Block::Quote(_, title, line) if self.sides.contains(&index) => {
                    let area = ui.max_rect();
                    if let Some(bottom) = side_bottom.as_deref_mut() {
                        let left = area.left() - SIDE_WIDTH - SIDE_GAP;
                        // Two notes in a row stack instead of overlapping.
                        let top = start.max(*bottom);
                        let mut margin = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt(("side", index))
                                .max_rect(egui::Rect::from_min_size(
                                    egui::pos2(left, top),
                                    egui::vec2(SIDE_WIDTH, 10_000.),
                                ))
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        side_note(&mut margin, title.as_deref(), line, &mut target);
                        *bottom = margin.min_rect().bottom() + 10.;
                    } else {
                        let rect = ui
                            .indent(("side", index), |ui| {
                                side_note(ui, title.as_deref(), line, &mut target)
                            })
                            .response
                            .rect;
                        ui.advance_cursor_after_rect(rect);
                    }
                }
                Block::Quote(kind, title, line) => {
                    let fold = self.folds.get(&index).copied();
                    let closed =
                        fold.is_some_and(|(_, closed)| closed != collapsed.contains(&index));
                    let mut toggled = false;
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
                                let name = title.as_deref().unwrap_or(name);
                                // Room for the arrow painted below.
                                let text = RichText::new(if fold.is_some() {
                                    format!("      {name}")
                                } else {
                                    name.to_owned()
                                })
                                .font(note_style::text_font(ui, true, false, false).0)
                                .color(crate::theme::surface(
                                    color,
                                    ui.visuals().text_color(),
                                    0.25,
                                ));
                                if fold.is_some() {
                                    let response = ui
                                        .add(egui::Button::new(text).frame(false).wrap())
                                        .on_hover_text(if closed { "Open" } else { "Close" });
                                    let center = response.rect.left_center() + egui::vec2(9., 0.);
                                    let arrow = if closed {
                                        [(-2., -4.), (2., 0.), (-2., 4.)]
                                    } else {
                                        [(-4., -2.), (0., 2.), (4., -2.)]
                                    };
                                    ui.painter().add(egui::Shape::line(
                                        arrow.map(|(x, y)| center + egui::vec2(x, y)).to_vec(),
                                        egui::Stroke::new(1.75_f32, color),
                                    ));
                                    toggled = response.clicked();
                                } else {
                                    ui.label(text);
                                }
                            }
                            if !line.is_empty() && !closed {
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
                    if toggled && !collapsed.remove(&index) {
                        collapsed.insert(index);
                    }
                    if closed && let Some((end, _)) = fold {
                        index = end.max(index + 1);
                        continue;
                    }
                }
                Block::Properties(rows) => properties(ui, rows, style.table, &mut target),
                Block::Embed {
                    target: name,
                    title,
                    document,
                } => {
                    let link = egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(16, 10))
                        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                        .corner_radius(6)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let label = if title.is_empty() { name } else { title };
                            let open = ui
                                .link(RichText::new(label).small())
                                .on_hover_text("Open this note")
                                .clicked()
                                .then(|| name.clone());
                            let inner = document.as_ref().and_then(|document| {
                                ui.push_id(("embed", index), |ui| {
                                    document.show_with_circuit(
                                        ui,
                                        &mut Default::default(),
                                        None,
                                        false,
                                        highlight,
                                        caps,
                                        None,
                                    )
                                })
                                .inner
                            });
                            open.or(inner)
                        })
                        .inner;
                    target = link.or(target);
                }
                Block::Board(columns) => board(ui, columns, index, &mut target),
                Block::Question(quiz) => {
                    if let Some(prompt) = crate::quiz::show(ui, index, quiz, caps.ask) {
                        target = Some(format!("{ASK_LINK}{prompt}"));
                    }
                }
                Block::Notice(text) => {
                    ui.label(RichText::new(text).small().weak().italics());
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
                                if crate::widgets::small_button(ui, "Copy").clicked() {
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
                            (None, None) if is_tikz => {
                                let palette =
                                    crate::circuit_canvas::svg_palette_from_visuals(ui.visuals());
                                if let Ok(svg) =
                                    flowstate_domain::circuitikz::CircuitDiagram::parse(
                                        diagram_kind,
                                        text,
                                    )
                                    .to_svg_with_palette(&palette)
                                {
                                    if interactive {
                                        if let Some(resp) =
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
                                    } else {
                                        crate::graphics::show(ui, Kind::Svg, &svg);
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
                                    if crate::widgets::small_button(ui, "Copy").clicked() {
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
                    if caps.plots
                        && let Some(eq) = self.equation_plots.get(index, value)
                    {
                        let keep = caps.keep && reader && outermost;
                        if let Some(plot) = inline_equation_plot(ui, index, value, eq, keep) {
                            target = Some(self.keep_link(index, &plot));
                        }
                    }
                }
                Block::Table(rows) => {
                    table(ui, rows, index, style.table, &mut target);
                    if caps.plots
                        && let Some(plot_src) = self.table_plots.get(&index)
                    {
                        let keep = caps.keep && reader && outermost;
                        if let Some(plot) = inline_table_plot(ui, index, plot_src, keep) {
                            target = Some(self.keep_link(index, &plot));
                        }
                    }
                }
                Block::Rule => {
                    ui.separator();
                }
            }
            if caps.ask && reader && outermost {
                let text = match block {
                    Block::Paragraph(line)
                    | Block::Item { line, .. }
                    | Block::Quote(_, _, line) => plain_text(line),
                    Block::Math(source) => format!("$${source}$$"),
                    _ => String::new(),
                };
                if !text.trim().is_empty() && ask_button(ui, index, start) {
                    target = Some(format!("{ASK_LINK}{text}"));
                }
            }
            if let Some(heights) = steady {
                let height = ui.cursor().top() - start;
                heights.keep(ui, index, self.prints.get(index).copied(), before, height);
            }
            index += 1;
        }
        target
    }

    /// Whether a block takes the same room every time it is drawn at one width, so that it can
    /// be left out while it is far out of view. Pictures and diagrams grow once they load.
    fn keeps_its_height(&self, index: usize) -> bool {
        let text = |line: &[Ink]| !line.iter().any(|ink| matches!(ink, Ink::Picture { .. }));
        match &self.blocks[index] {
            Block::Paragraph(line) | Block::Item { line, .. } => text(line),
            Block::Quote(_, _, line) => {
                !self.sides.contains(&index) && !self.folds.contains_key(&index) && text(line)
            }
            Block::Table(rows) => rows.iter().flatten().all(|cell| text(cell)),
            Block::Math(_) => true,
            Block::Code { language, text } => {
                matches!(
                    language.as_str(),
                    "" | "text"
                        | "rust"
                        | "c"
                        | "cpp"
                        | "java"
                        | "js"
                        | "javascript"
                        | "ts"
                        | "typescript"
                        | "python"
                        | "json"
                        | "bash"
                        | "sh"
                        | "sql"
                        | "html"
                        | "css"
                        | "toml"
                        | "yaml"
                        | "go"
                ) && !text.contains("schemdraw")
                    && !text.contains("\\begin")
            }
            _ => false,
        }
    }
}

/// How tall the blocks of one page were when they were last drawn. Blocks far above or below
/// the view only take up their room, which keeps scrolling smooth in notes of any length.
#[derive(Default)]
struct Heights {
    /// What else decides how tall a block is: width, fonts and style.
    look: u64,
    blocks: std::collections::HashMap<usize, BlockHeight>,
}

struct BlockHeight {
    print: Option<u32>,
    height: f32,
    /// egui numbers widgets in order. Skipping a block skips its numbers too, or every widget
    /// after it would be mistaken for another one.
    before: egui::Id,
    after: egui::Id,
    widgets: Option<usize>,
}

struct HeightCache(std::sync::Arc<std::sync::Mutex<Heights>>);

impl Heights {
    fn of(ui: &egui::Ui, highlight: bool, style: &NoteStyle) -> Option<HeightCache> {
        use std::hash::{Hash, Hasher};
        // A selection can run across blocks that are out of view.
        let selecting =
            ui.ctx()
                .with_plugin(|state: &mut egui::text_selection::LabelSelectionState| {
                    state.has_selection()
                });
        if selecting == Some(true) {
            return None;
        }
        let mut hasher = std::hash::DefaultHasher::new();
        ui.available_width().to_bits().hash(&mut hasher);
        ui.ctx().pixels_per_point().to_bits().hash(&mut hasher);
        highlight.hash(&mut hasher);
        format!("{style:?}").hash(&mut hasher);
        note_style::text_font(ui, false, false, false)
            .0
            .hash(&mut hasher);
        let look = hasher.finish();
        let shared = ui.data_mut(|data| {
            data.get_temp_mut_or_default::<std::sync::Arc<std::sync::Mutex<Heights>>>(
                ui.id().with("block-heights"),
            )
            .clone()
        });
        let mut heights = shared.lock().unwrap_or_else(|poison| poison.into_inner());
        if heights.look != look {
            heights.look = look;
            heights.blocks.clear();
        }
        drop(heights);
        Some(HeightCache(shared))
    }
}

impl HeightCache {
    /// Leaves room for a block instead of drawing it. Returns whether it did.
    fn skip(&self, ui: &mut egui::Ui, index: usize, print: Option<u32>) -> bool {
        let mut heights = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        let Some(block) = heights.blocks.get_mut(&index) else {
            return false;
        };
        let view = ui.clip_rect().expand(400.);
        let area = ui.cursor();
        let spacing = ui.spacing().item_spacing.y;
        if block.print != print
            || print.is_none()
            || block.height < spacing
            || (area.top() < view.bottom() && area.top() + block.height > view.top())
            || ui.next_auto_id() != block.before
        {
            return false;
        }
        // Taking up room counts as a widget of its own.
        ui.advance_cursor_after_rect(egui::Rect::from_min_size(
            area.min,
            egui::vec2(1., block.height - spacing),
        ));
        match block.widgets {
            Some(count) => ui.skip_ahead_auto_ids(count),
            None => {
                let mut count = 0;
                while ui.next_auto_id() != block.after && count < 5000 {
                    ui.skip_ahead_auto_ids(1);
                    count += 1;
                }
                block.widgets = Some(count);
            }
        }
        true
    }

    fn keep(&self, ui: &egui::Ui, index: usize, print: Option<u32>, before: egui::Id, height: f32) {
        let mut heights = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        let after = ui.next_auto_id();
        let known = heights.blocks.get(&index);
        let widgets = known
            .filter(|known| known.before == before && known.after == after)
            .and_then(|known| known.widgets);
        heights.blocks.insert(
            index,
            BlockHeight {
                print,
                height,
                before,
                after,
                widgets,
            },
        );
    }
}

#[derive(Clone)]
struct EquationPlotState {
    source_hash: u64,
    open: bool,
    choice: crate::plots::latex::Choice,
}

fn equation_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// Interactive Derive-style plot drawer directly beneath a display equation.
fn inline_equation_plot(
    ui: &mut egui::Ui,
    index: usize,
    latex: &str,
    equation: &crate::plots::latex::Equation,
    keep: bool,
) -> Option<String> {
    let mut kept = None;
    let id = ui.id().with(("eq-plot", index));
    let hash = equation_hash(latex);
    let mut state = ui.data_mut(|data| {
        data.get_temp::<EquationPlotState>(id)
            .filter(|s| s.source_hash == hash)
            .unwrap_or_else(|| EquationPlotState {
                source_hash: hash,
                open: false,
                choice: equation.start(),
            })
    });

    ui.horizontal(|ui| {
        let label = if state.open {
            "Hide graph"
        } else {
            "Visualize"
        };
        let icon_clicked = crate::widgets::icon_button(
            ui,
            crate::widgets::Icon::Curve,
            "Toggle interactive graph for this equation",
        )
        .clicked();
        let link_clicked = ui
            .link(RichText::new(label).small().weak())
            .on_hover_text("Toggle interactive graph for this equation")
            .clicked();
        if icon_clicked || link_clicked {
            state.open = !state.open;
        }
    });

    if state.open {
        let source = equation.source(&state.choice);
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(10, 8))
            .fill(ui.visuals().faint_bg_color)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(6)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    if let Some((ups, acrosses)) = equation.choices() {
                        ui.label(RichText::new("Vertical").small().weak());
                        egui::ComboBox::from_id_salt(("eq-up", index))
                            .selected_text(RichText::new(&state.choice.up).small())
                            .width(90.)
                            .show_ui(ui, |ui| {
                                for up in &ups {
                                    if ui
                                        .selectable_value(&mut state.choice.up, up.clone(), up)
                                        .clicked()
                                        && state.choice.across == *up
                                        && let Some(other) = acrosses.iter().find(|a| *a != up)
                                    {
                                        state.choice.across = other.clone();
                                    }
                                }
                            });
                        ui.label(RichText::new("vs").small().weak());
                        egui::ComboBox::from_id_salt(("eq-across", index))
                            .selected_text(RichText::new(&state.choice.across).small())
                            .width(74.)
                            .show_ui(ui, |ui| {
                                for across in &acrosses {
                                    if *across == state.choice.up {
                                        continue;
                                    }
                                    ui.selectable_value(
                                        &mut state.choice.across,
                                        across.clone(),
                                        across,
                                    );
                                }
                            });
                        let complex_mode = state.choice.up.starts_with('|')
                            || state.choice.up.starts_with("angle ");
                        if !complex_mode && acrosses.len() >= 3 {
                            ui.label(RichText::new("depth").small().weak());
                            egui::ComboBox::from_id_salt(("eq-depth", index))
                                .selected_text(
                                    RichText::new(state.choice.depth.as_deref().unwrap_or("none"))
                                        .small(),
                                )
                                .width(64.)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut state.choice.depth, None, "none");
                                    for depth in &acrosses {
                                        if *depth == state.choice.up
                                            || *depth == state.choice.across
                                        {
                                            continue;
                                        }
                                        ui.selectable_value(
                                            &mut state.choice.depth,
                                            Some(depth.clone()),
                                            depth,
                                        );
                                    }
                                });
                        }
                    }
                    if plot_actions(ui, id.with("canvas"), &source, keep) {
                        kept = Some(crate::plots::current_source(ui, id.with("canvas"), &source));
                    }
                });
                ui.add_space(4.);
                let active_source = equation.source(&state.choice);
                crate::plots::show_with_id(ui, id.with("canvas"), &active_source);
            });
        ui.add_space(6.);
    }

    if kept.is_some() {
        state.open = false;
    }
    ui.data_mut(|data| data.insert_temp(id, state));
    kept
}

/// Interactive scatter + automatic curve-fit drawer directly beneath a numeric Markdown table.
fn inline_table_plot(
    ui: &mut egui::Ui,
    index: usize,
    plot_source: &str,
    keep: bool,
) -> Option<String> {
    let mut kept = None;
    let id = ui.id().with(("table-plot", index));
    let mut open = ui.data_mut(|data| data.get_temp::<bool>(id).unwrap_or(false));
    ui.horizontal(|ui| {
        let label = if open { "Hide plot" } else { "Plot & fit" };
        if ui
            .link(RichText::new(label).small().weak())
            .on_hover_text("Plot numeric table columns with automatic curve fitting")
            .clicked()
        {
            open = !open;
        }
    });
    if open {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(10, 8))
            .fill(ui.visuals().faint_bg_color)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(6)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if plot_actions(ui, id.with("canvas"), plot_source, keep) {
                        kept = Some(crate::plots::current_source(
                            ui,
                            id.with("canvas"),
                            plot_source,
                        ));
                    }
                });
                crate::plots::show_with_id(ui, id.with("canvas"), plot_source);
            });
        ui.add_space(6.);
    }
    ui.data_mut(|data| data.insert_temp(id, open && kept.is_none()));
    kept
}

/// The margin column for `[!side]` notes, and the page width it needs.
const SIDE_WIDTH: f32 = 176.;
const SIDE_GAP: f32 = 26.;
const SIDE_MIN_WIDTH: f32 = 640.;

/// How far into a text column of this width the edge of the margin column lies, if it fits.
pub fn cue_column(width: f32) -> Option<f32> {
    (width >= SIDE_MIN_WIDTH).then_some(SIDE_WIDTH + SIDE_GAP / 2.)
}

/// Link target that asks the AI tutor about the text that follows it.
pub const ASK_LINK: &str = "flowstate-ask:";
/// Followed by the source line it goes above, or `end`, a NUL, and the graph's source.
pub const KEEP_LINK: &str = "flowstate-keep-plot:";

/// `content` with a graph written above source line `line`, or at its end.
pub fn keep_plot(content: &str, line: Option<usize>, plot: &str) -> String {
    let at = line.map_or(content.len(), |line| {
        content.split_inclusive('\n').take(line).map(str::len).sum()
    });
    let (before, after) = content.split_at(at);
    let mut kept = format!("{}\n\n```plot\n{plot}\n```\n", before.trim_end());
    if !after.trim().is_empty() {
        kept.push('\n');
        kept.push_str(after.trim_start_matches(['\r', '\n']));
    }
    kept
}

/// The two ways to take a graph along. Returns whether it should go into the note.
fn plot_actions(ui: &mut egui::Ui, plot: egui::Id, source: &str, keep: bool) -> bool {
    if crate::widgets::small_button(ui, "Copy")
        .on_hover_text("Copy as a ```plot block you can paste into any note")
        .clicked()
    {
        let source = crate::plots::current_source(ui, plot, source);
        ui.ctx().copy_text(format!("```plot\n{source}\n```"));
    }
    keep && crate::widgets::small_button(ui, "Keep in note")
        .on_hover_text("Write this graph below, with its sliders where they are now")
        .clicked()
}

/// Link targets that open a note by id and show a tag in the Explorer.
pub const NOTE_LINK: &str = "flowstate-note:";
pub const TAG_LINK: &str = "flowstate-tag:";

fn plain_text(line: &[Ink]) -> String {
    line.iter()
        .map(|ink| match ink {
            Ink::Text { value, .. } => value.clone(),
            Ink::Math(source) => format!("${source}$"),
            Ink::Picture { alt, .. } => alt.clone(),
        })
        .collect()
}

/// A small “?” just right of the block under the pointer.
fn ask_button(ui: &mut egui::Ui, index: usize, top: f32) -> bool {
    let column = ui.max_rect();
    let block = egui::Rect::from_min_max(
        egui::pos2(column.left(), top),
        egui::pos2(column.right() + 24., ui.min_rect().bottom()),
    );
    if !ui.rect_contains_pointer(block) {
        return false;
    }
    let center = egui::pos2(
        (column.right() + 11.).min(ui.clip_rect().right() - 16.),
        top + 12.,
    );
    let rect = egui::Rect::from_center_size(center, egui::vec2(18., 18.));
    let response = ui
        .interact(rect, ui.id().with(("ask", index)), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Ask the tutor about this");
    let ink = if response.hovered() {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    ui.painter()
        .circle_stroke(center, 8., egui::Stroke::new(1.0_f32, ink));
    ui.painter().text(
        center,
        egui::Align2::CENTER_CENTER,
        "?",
        egui::FontId::proportional(11.),
        ink,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Ask the tutor about this")
    });
    response.clicked()
}

fn side_note(ui: &mut egui::Ui, title: Option<&str>, line: &[Ink], target: &mut Option<String>) {
    // One step smaller and quieter than the text it comments on.
    for name in ["note", "note-strong", "note-italic"] {
        let name = egui::TextStyle::Name(name.into());
        let size = note_style::size(ui) * 0.84;
        if let Some(font) = ui.style_mut().text_styles.get_mut(&name) {
            font.size = size;
        } else if name == egui::TextStyle::Name("note".into()) {
            ui.style_mut()
                .text_styles
                .insert(name, egui::FontId::proportional(size));
        }
    }
    let muted = ui.visuals().weak_text_color();
    ui.visuals_mut().override_text_color = Some(muted);
    if let Some(title) = title {
        ui.label(RichText::new(title).font(note_style::text_font(ui, true, false, false).0));
    }
    if !line.is_empty() {
        inline(ui, line, target);
    }
}

/// Front matter: a quiet key column and the values.
fn properties(
    ui: &mut egui::Ui,
    rows: &[(String, Vec<Ink>)],
    look: TableLook,
    target: &mut Option<String>,
) {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let left = ui.max_rect().left();
    let right = ui.max_rect().right();
    let key_width = (ui.available_width() * 0.28).clamp(80., 190.);
    let background = ui.painter().add(egui::Shape::Noop);
    let top = ui.cursor().top();
    ui.painter().hline(left..=right, top, stroke);
    for (key, value) in rows {
        ui.add_space(5.);
        ui.horizontal_top(|ui| {
            ui.add_space(8.);
            ui.allocate_ui_with_layout(
                egui::vec2(key_width, 0.),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(key_width);
                    ui.add(
                        egui::Label::new(
                            RichText::new(key)
                                .font(note_style::text_font(ui, false, false, false).0)
                                .weak(),
                        )
                        .wrap(),
                    );
                },
            );
            ui.vertical(|ui| inline(ui, value, target));
        });
        let bottom = ui.min_rect().bottom() + 5.;
        ui.painter().hline(left..=right, bottom, stroke);
        ui.add_space(5.);
    }
    if look == TableLook::Gradient {
        let rect = egui::Rect::from_min_max(
            egui::pos2(left, top),
            egui::pos2(left + key_width + 8., ui.min_rect().bottom()),
        );
        ui.painter().set(background, gradient(ui, rect));
    }
    ui.add_space(12.);
}

/// A tint that fades out to the right.
fn gradient(ui: &egui::Ui, rect: egui::Rect) -> egui::Shape {
    let color = tone_color(2).gamma_multiply(if ui.visuals().dark_mode { 0.25 } else { 0.4 });
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), color);
    mesh.colored_vertex(rect.right_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(rect.right_bottom(), Color32::TRANSPARENT);
    mesh.colored_vertex(rect.left_bottom(), color);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

/// Query results as columns of cards, or as a plain list when there is one unnamed column.
fn board(
    ui: &mut egui::Ui,
    columns: &[(String, Vec<Vec<Ink>>)],
    index: usize,
    target: &mut Option<String>,
) {
    if let [(name, rows)] = columns
        && name.is_empty()
    {
        let list = ListStyle {
            highlight: false,
            tone: 0,
        };
        for row in rows {
            list_item(ui, 0, Some(Marker::Bullet), row, list, target);
        }
        return;
    }
    let width = (ui.available_width() / columns.len() as f32 - 10.).clamp(170., 260.);
    egui::ScrollArea::horizontal()
        .id_salt(("notes-board", index))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (column, (name, cards)) in columns.iter().enumerate() {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            let heading = ui
                                .label(RichText::new(format!("{name}  {}", cards.len())).small())
                                .rect;
                            ui.painter().hline(
                                heading.left()..=heading.left() + width,
                                heading.bottom() + 3.,
                                egui::Stroke::new(2.0_f32, tone_color(column)),
                            );
                            ui.add_space(4.);
                            for card in cards {
                                egui::Frame::new()
                                    .inner_margin(10)
                                    .fill(ui.visuals().faint_bg_color)
                                    .corner_radius(6)
                                    .show(ui, |ui| {
                                        ui.set_width(width - 20.);
                                        inline(ui, card, target);
                                    });
                            }
                        },
                    );
                }
            });
        });
}

/// A bordered table with a header row, like the web preview.
fn table(
    ui: &mut egui::Ui,
    rows: &[Vec<Vec<Ink>>],
    index: usize,
    look: TableLook,
    target: &mut Option<String>,
) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let cell_width = (ui.available_width() / columns as f32).floor().max(110.);
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let header_fill = ui.visuals().faint_bg_color;
    ui.add_space(4.);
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
                let header =
                    egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, edges[1]));
                ui.painter().set(
                    background,
                    match look {
                        TableLook::Grid => egui::Shape::rect_filled(header, 0., header_fill),
                        TableLook::Lines => egui::Shape::Noop,
                        TableLook::Gradient => gradient(ui, header),
                    },
                );
            }
            let painter = ui.painter();
            for y in &edges {
                painter.hline(left..=right, *y, stroke);
            }
            for column in (0..=columns).filter(|_| look == TableLook::Grid) {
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
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(30., line_height(ui)), egui::Sense::hover());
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
    let center = egui::pos2(rect.left() + 10., rect.center().y);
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
                note_style::text_font(ui, false, false, false).0,
                ink,
            );
        }
    }
}

/// 25 points for 16-point text, and in proportion for other sizes.
fn line_height(ui: &egui::Ui) -> f32 {
    note_style::size(ui) * 25. / note_style::BODY_SIZE
}

/// The marker colour behind `==highlighted==` text.
fn marker_fill(ui: &egui::Ui) -> Color32 {
    let strength = if ui.visuals().dark_mode { 0.32 } else { 0.5 };
    crate::theme::surface(ui.visuals().panel_fill, tone_color(2), strength)
}

fn inline(ui: &mut egui::Ui, line: &[Ink], target: &mut Option<String>) {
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
                mark,
                ..
            } = ink
            {
                let (font_id, italics) = note_style::text_font(ui, *strong, *emphasis, *code);
                job.append(
                    value,
                    0.,
                    egui::TextFormat {
                        font_id,
                        color,
                        italics,
                        background: if *mark {
                            marker_fill(ui)
                        } else {
                            Color32::TRANSPARENT
                        },
                        strikethrough: if *strike {
                            egui::Stroke::new(1.0_f32, color)
                        } else {
                            egui::Stroke::NONE
                        },
                        line_height: Some(line_height(ui)),
                        ..Default::default()
                    },
                );
            }
        }
        ui.add(egui::Label::new(job).wrap().selectable(true));
        return;
    }
    // Rows as tall as a line of text, so links and maths line up with plain runs.
    let row = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 0.);
    ui.spacing_mut().interact_size.y = line_height(ui);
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
                    mark,
                } => {
                    let (font, italics) = note_style::text_font(ui, *strong, *emphasis, *code);
                    let mut text = RichText::new(value).font(font);
                    if *mark {
                        text = text.background_color(marker_fill(ui));
                    }
                    if link.is_some() && !matches!(link, Some(Link::Tag(_))) {
                        // Links share the body color in some palettes; underline them as the web does.
                        text = text.underline();
                    }
                    if italics {
                        text = text.italics();
                    }
                    if *strike {
                        text = text.strikethrough();
                    }
                    match link {
                        Some(Link::Wiki(destination, excerpt)) => {
                            let mut response = ui.link(text);
                            if let Some(excerpt) = excerpt {
                                response = response.on_hover_ui(|ui| {
                                    ui.set_max_width(340.);
                                    let (title, rest) =
                                        excerpt.split_once('\n').unwrap_or((excerpt, ""));
                                    ui.strong(title);
                                    if !rest.is_empty() {
                                        ui.label(RichText::new(rest).small().weak());
                                    }
                                });
                            }
                            if response.clicked() {
                                *target = Some(destination.clone());
                            }
                        }
                        Some(Link::Note(id)) => {
                            if ui.link(text).clicked() {
                                *target = Some(format!("{NOTE_LINK}{id}"));
                            }
                        }
                        Some(Link::Tag(name)) => {
                            let fill = crate::theme::surface(
                                ui.visuals().panel_fill,
                                ui.visuals().hyperlink_color,
                                0.12,
                            );
                            if ui
                                .link(text.background_color(fill))
                                .on_hover_text("Show notes with this tag")
                                .clicked()
                            {
                                *target = Some(format!("{TAG_LINK}{name}"));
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
    ui.spacing_mut().interact_size.y = row;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: i64, title: &str, content: &str) -> Note {
        Note {
            id,
            title: title.into(),
            content: content.into(),
            ..Default::default()
        }
    }

    fn linked(notes: &[Note], id: i64) -> Document {
        let content = &notes.iter().find(|n| n.id == id).unwrap().content;
        let mut document = Document::parse(content);
        document.link_notes(
            &mut Library {
                notes,
                resolve: &mut |name| notes.iter().find(|n| n.title == name),
                folder: &|_| String::new(),
            },
            id,
        );
        document
    }

    #[test]
    fn embeds_links_and_queries_read_other_notes_without_looping() {
        let notes = [
            note(
                1,
                "Home",
                "![[Lab#Result]]\n\nSee [[Lab]] and ![[Lab]] inline.\n\n![[Gone]]\n\n```notes\nboard by status\n```",
            ),
            note(
                2,
                "Lab",
                "---\nstatus: done\n---\n# Setup\nWires\n# Result\n42\n\n![[Home]]",
            ),
        ];
        let doc = linked(&notes, 1);
        let Block::Embed {
            title,
            document: Some(inner),
            ..
        } = &doc.blocks[0]
        else {
            panic!("{:?}", doc.blocks[0])
        };
        assert_eq!(title, "Lab");
        assert_eq!(inner.headings().next().unwrap().2, "Result");
        // Lab embeds Home again, which would never end.
        assert!(matches!(inner.blocks.last(), Some(Block::Notice(_))));
        let Block::Paragraph(line) = &doc.blocks[1] else {
            panic!()
        };
        assert!(line.iter().any(|ink| matches!(ink,
            Ink::Text { link: Some(Link::Wiki(_, Some(text))), .. } if text.contains("Wires"))));
        assert!(matches!(&doc.blocks[2], Block::Notice(text) if text.contains("Gone")));
        let Block::Board(columns) = &doc.blocks[3] else {
            panic!()
        };
        assert_eq!(columns.len(), 2);
        assert!(
            columns
                .iter()
                .any(|(name, rows)| name == "done" && rows.len() == 1)
        );
    }

    #[test]
    fn highlights_tags_properties_and_folds_are_parsed() {
        let doc = Document::parse(
            "---\nstatus: open\n---\nA ==marked **bold** part== of #exam/2 if a == b == c and `==x==`.\n\n> [!tip]- Closed\n> Body\n>\n> More\n\n> [!side] Aside\n> Small\n",
        );
        assert!(matches!(&doc.blocks[0], Block::Properties(rows) if rows[0].0 == "status"));
        assert_eq!(doc.block_lines[1], 3);
        let Block::Paragraph(line) = &doc.blocks[1] else {
            panic!()
        };
        let marked: String = line
            .iter()
            .filter_map(|ink| match ink {
                Ink::Text {
                    value, mark: true, ..
                } => Some(value.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(marked, "marked bold part");
        let text = plain_text(line);
        assert!(
            text.contains("a == b == c") && text.contains("==x=="),
            "{text}"
        );
        assert!(line.iter().any(|ink| matches!(ink,
            Ink::Text { link: Some(Link::Tag(tag)), .. } if tag == "exam/2")));
        assert_eq!(doc.folds.get(&2), Some(&(4, true)));
        assert!(doc.sides.contains(&4) && doc.sides.len() == 1);
    }

    #[test]
    fn identical_diagrams_edit_the_clicked_block_only() {
        for body in [
            "```circuitikz\n\\draw (0,0) -- (1,0);\n```",
            "\\begin{circuitikz}\n\\draw (0,0) -- (1,0);\n\\end{circuitikz}",
        ] {
            let md = format!("λ A\n\n{body}\n\nB\n\n{body}\n");
            let doc = Document::parse(&md);
            let (index, text) = doc.last_circuit_block().unwrap();
            let range = doc.circuit_range(&md, index, &text).unwrap();
            assert_eq!(range.start, md.rfind(body).unwrap());
        }
    }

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
        assert!(line.iter().any(|span| matches!(span, Ink::Text {value,link:Some(Link::Wiki(target, _)), ..} if value == "the lab" && target == "Lab notes")));
        assert!(matches!(&doc.blocks[4], Block::Math(source) if source == "x^2"));
    }

    #[test]
    fn equations_and_numeric_tables_index_inline_plots_with_note_variables() {
        let doc = Document::parse(
            "With $R = 4.7\\,\\mathrm{k\\Omega}$ and $C = 100\\,\\mathrm{\\mu F}$:\n\n\
             $$u(t) = U_0 e^{-t/(RC)}$$\n\n\
             | $I$ in mA | $U$ [V] |\n| --- | --- |\n| 0 | 0 |\n| 1 | 2.1 |\n| 2 | 4.0 |\n| 3 | 6.1 |\n",
        );
        assert_eq!(doc.equation_plots.read.len(), 1);
        let (at, latex) = doc
            .blocks
            .iter()
            .enumerate()
            .find_map(|(index, block)| match block {
                Block::Math(latex) => Some((index, latex)),
                _ => None,
            })
            .unwrap();
        let eq = doc.equation_plots.get(at, latex).unwrap();
        let src = eq.source(&eq.start());
        assert!(src.contains("R = 4700"), "{src}");
        assert!(src.contains("C = 0.0001"), "{src}");
        assert_eq!(doc.table_plots.len(), 1);
        let table_src = doc.table_plots.values().next().unwrap();
        assert!(table_src.contains("fit"), "{table_src}");
    }

    #[test]
    fn blocks_far_out_of_view_only_take_up_their_room() {
        let text: String = (0..200)
            .map(|index| format!("Paragraph {index} with **bold** and `code`.\n\n- item\n\n"))
            .collect();
        let doc = Document::parse(&text);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut heights = Vec::new();
        let mut skipped = Vec::new();
        let mut ids = Vec::new();
        for _ in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(700., 500.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            doc.show(ui, &mut Default::default(), None, true, true);
                            heights.push(ui.min_rect().height());
                            let known = Heights::of(ui, true, &NoteStyle::default()).unwrap();
                            let known = known.0.lock().unwrap();
                            let blocks = known.blocks.values();
                            skipped.push(blocks.filter(|b| b.widgets.is_some()).count());
                            ids.push(ui.next_auto_id());
                        });
                    });
                },
            );
        }
        assert!(
            heights.iter().all(|h| (h - heights[0]).abs() < 0.01),
            "{heights:?}"
        );
        assert!(
            ids.iter().all(|id| *id == ids[0]),
            "widgets kept their numbers"
        );
        assert!(*skipped.last().unwrap() > 300, "{skipped:?}");
    }

    #[test]
    fn a_kept_graph_goes_below_its_equation() {
        let source = "# Line\n\n$$y = a x$$\n\nText after.\n";
        let doc = Document::parse(source);
        let math = doc.blocks.iter().position(|b| matches!(b, Block::Math(_)));
        let link = doc.keep_link(math.unwrap(), "y = 2*x");
        let (line, plot) = link
            .strip_prefix(KEEP_LINK)
            .unwrap()
            .split_once('\0')
            .unwrap();
        assert_eq!(
            keep_plot(source, line.parse().ok(), plot),
            "# Line\n\n$$y = a x$$\n\n```plot\ny = 2*x\n```\n\nText after.\n"
        );
        let short = "$$y = x$$";
        let doc = Document::parse(short);
        assert!(doc.keep_link(0, "y = x").contains("end\0"));
        assert_eq!(
            keep_plot(short, None, "y = x"),
            "$$y = x$$\n\n```plot\ny = x\n```\n"
        );
    }

    #[test]
    fn every_block_knows_its_own_line() {
        let doc = Document::parse(
            "# One\ntext\n\n## Two\n\nmore\n\n$$x$$\n\nafter\n\n- a\n- b\n\n> quoted\n\nend\n",
        );
        assert_eq!(doc.block_lines, [0, 1, 3, 5, 7, 9, 11, 12, 14, 16]);
    }
}
