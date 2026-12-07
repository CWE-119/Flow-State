//! Parse Markdown once per document revision and render it without a webview.
use eframe::egui::{self, Color32, RichText};
use pulldown_cmark::{BlockQuoteKind, Event, LinkType, Options, Parser, Tag, TagEnd};
use std::sync::{Arc, OnceLock};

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
    Quote(Option<BlockQuoteKind>, Vec<Ink>),
    Video(String),
    Rule,
}
#[derive(Default, Debug)]
pub struct Document {
    blocks: Vec<Block>,
}

#[derive(Default)]
struct Build {
    document: Document,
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
    lists: Vec<Option<u64>>,
    image: Option<(String, String)>,
    video_tag_open: bool,
}
impl Build {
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
        let line = std::mem::take(&mut self.line);
        self.document
            .blocks
            .push(if let Some(kind) = self.quotes.last_mut() {
                Block::Quote(kind.take(), line)
            } else {
                Block::Paragraph(line)
            });
    }
    fn consume(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    self.paragraph();
                    self.heading = Some(level as u8);
                }
                Tag::CodeBlock(kind) => {
                    self.paragraph();
                    let label = match kind {
                        pulldown_cmark::CodeBlockKind::Fenced(language) => language.into_string(),
                        _ => String::new(),
                    };
                    self.code = Some((label, String::new()));
                }
                Tag::Emphasis => self.emph += 1,
                Tag::Strong => self.strong += 1,
                Tag::Strikethrough => self.strike += 1,
                Tag::BlockQuote(kind) => {
                    self.paragraph();
                    self.quotes.push(kind);
                }
                Tag::List(start) => self.lists.push(start),
                Tag::Item => {
                    self.paragraph();
                    let marker = match self.lists.last_mut() {
                        Some(Some(index)) => {
                            let label = format!("{index}.  ");
                            *index = index.saturating_add(1);
                            label
                        }
                        _ => "•  ".into(),
                    };
                    let indent = "  ".repeat(self.lists.len().saturating_sub(1).min(6));
                    self.text(&format!("{indent}{marker}"), false);
                }
                Tag::Table(_) => {
                    self.paragraph();
                    self.table = Some(Vec::new());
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
                TagEnd::Paragraph | TagEnd::Item => self.paragraph(),
                TagEnd::Heading(_) => {
                    let title = self
                        .line
                        .drain(..)
                        .map(|ink| match ink {
                            Ink::Text { value, .. } | Ink::Math(value) => value,
                            Ink::Picture { alt, .. } => alt,
                        })
                        .collect::<String>();
                    self.document.blocks.push(Block::Heading {
                        title,
                        level: self.heading.take().unwrap_or(2),
                        end: 0,
                    });
                }
                TagEnd::CodeBlock => {
                    if let Some((language, mut text)) = self.code.take() {
                        if text.ends_with('\n') {
                            text.pop();
                        }
                        self.document.blocks.push(Block::Code { language, text });
                    }
                }
                TagEnd::BlockQuote(_) => {
                    self.paragraph();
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
                        self.document.blocks.push(Block::Table(table));
                    }
                }
                _ => {}
            },
            Event::Html(value) | Event::InlineHtml(value) => {
                if let Some(source) = video_source(&value) {
                    self.paragraph();
                    self.document.blocks.push(Block::Video(source.to_owned()));
                    self.video_tag_open = !value.to_ascii_lowercase().contains("</video>");
                } else if self.video_tag_open && value.trim().eq_ignore_ascii_case("</video>") {
                    self.video_tag_open = false;
                } else {
                    self.text(&value, false);
                }
            }
            Event::Text(value) => self.text(&value, false),
            Event::Code(value) => self.text(&value, true),
            Event::InlineMath(value) => self.line.push(Ink::Math(value.into_string())),
            Event::DisplayMath(value) => {
                self.paragraph();
                self.document.blocks.push(Block::Math(value.into_string()));
            }
            Event::SoftBreak => self.text(" ", false),
            Event::HardBreak => self.text("\n", false),
            Event::Rule => {
                self.paragraph();
                self.document.blocks.push(Block::Rule);
            }
            Event::TaskListMarker(checked) => {
                if let Some(Ink::Text { value, .. }) = self.line.last_mut()
                    && value.ends_with("•  ")
                {
                    value.truncate(value.len() - "•  ".len());
                }
                self.text(if checked { "☑  " } else { "☐  " }, false);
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

pub fn band(
    ui: &mut egui::Ui,
    label: &str,
    tone: Option<usize>,
    size: f32,
    collapsed: Option<bool>,
) -> egui::Response {
    let accent = [
        Color32::from_rgb(105, 170, 213),
        Color32::from_rgb(155, 174, 105),
        Color32::from_rgb(227, 187, 94),
        Color32::from_rgb(148, 153, 205),
    ][tone.unwrap_or_default() % 4];
    let fill = crate::theme::surface(
        ui.visuals().panel_fill,
        accent,
        if ui.visuals().dark_mode { 0.22 } else { 0.52 },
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
        layout.frame.fill = crate::theme::surface(fill, ui.visuals().text_color(), 0.08);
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

impl Document {
    pub fn parse(source: &str) -> Self {
        let mut builder = Build::default();
        for event in Parser::new_ext(
            source,
            Options::ENABLE_TABLES
                | Options::ENABLE_TASKLISTS
                | Options::ENABLE_STRIKETHROUGH
                | Options::ENABLE_MATH
                | Options::ENABLE_WIKILINKS
                | Options::ENABLE_FOOTNOTES
                | Options::ENABLE_GFM,
        ) {
            builder.consume(event);
        }
        builder.paragraph();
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
        builder.document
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
                Block::Paragraph(line) | Block::Quote(_, line) => annotate(line, glossary),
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
    pub fn show(
        &self,
        ui: &mut egui::Ui,
        collapsed: &mut std::collections::HashSet<usize>,
        jump: Option<usize>,
        reader: bool,
    ) -> Option<String> {
        let mut target = None;
        let mut index = 0;
        while let Some(block) = self.blocks.get(index) {
            match block {
                Block::Heading { title, level, end } => {
                    let within = jump.is_some_and(|section| (index..*end).contains(&section));
                    if within {
                        collapsed.remove(&index);
                    }
                    let mut closed = collapsed.contains(&index);
                    ui.add_space(if reader { 15. } else { 4. });
                    let response = if reader {
                        band(
                            ui,
                            title,
                            (*level <= 2).then_some(index),
                            if *level <= 2 { 22. } else { 18. },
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
                    if reader && closed {
                        index = *end;
                        continue;
                    }
                }
                Block::Paragraph(line) => inline(ui, line, &mut target),
                Block::Quote(kind, line) => {
                    egui::Frame::new()
                        .inner_margin(12)
                        .fill(ui.visuals().faint_bg_color)
                        .corner_radius(4)
                        .show(ui, |ui| {
                            if let Some(kind) = kind {
                                let title = match kind {
                                    BlockQuoteKind::Note => "Note",
                                    BlockQuoteKind::Tip => "Tip",
                                    BlockQuoteKind::Important => "Important",
                                    BlockQuoteKind::Warning => "Warning",
                                    BlockQuoteKind::Caution => "Caution",
                                };
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(title)
                                        .strong()
                                        .color(ui.visuals().hyperlink_color),
                                );
                            }
                            inline(ui, line, &mut target);
                        });
                }
                Block::Video(source) => {
                    ui.hyperlink_to("Play video in browser", source);
                }
                Block::Code { language, text } => {
                    let kind = match language.as_str() {
                        "mermaid" => Some(crate::graphics::Kind::Mermaid),
                        "dbml" => Some(crate::graphics::Kind::Dbml),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        crate::graphics::show(ui, kind, text);
                    }
                    egui::Frame::new()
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
                                    ui.ctx().copy_text(text.clone());
                                }
                            });
                            egui::ScrollArea::horizontal()
                                .id_salt(("reading-code", index))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(crate::syntax::job(ui, language, text))
                                            .extend()
                                            .selectable(true),
                                    );
                                });
                        });
                }
                Block::Math(value) => crate::math::show(ui, value, true),
                Block::Table(rows) => {
                    let columns = rows.first().map_or(1, |row| row.len().max(1));
                    let gap = 18.;
                    let cell_width = ((ui.available_width() + gap) / columns as f32 - gap).max(98.);
                    egui::ScrollArea::horizontal()
                        .id_salt(("reading-table", index))
                        .show(ui, |ui| {
                            egui::Grid::new(("table", index))
                                .num_columns(columns)
                                .min_col_width(cell_width)
                                .max_col_width(cell_width)
                                .striped(true)
                                .spacing([gap, 8.])
                                .show(ui, |ui| {
                                    for row in rows {
                                        for cell in row {
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(cell_width, 0.),
                                                egui::Layout::top_down(egui::Align::Min),
                                                |ui| inline(ui, cell, &mut target),
                                            );
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                }
                Block::Rule => {
                    ui.separator();
                }
            }
            index += 1;
        }
        target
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
                    } else {
                        font.clone()
                    });
                    if *strong {
                        text = text.strong();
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
            matches!(document.blocks.as_slice(), [Block::Quote(Some(BlockQuoteKind::Tip), _), Block::Video(url)] if url == "https://example.com/lab.mp4"),
            "{:?}",
            document.blocks
        );
        assert!(video_source("<video src='file:///tmp/private'></video>").is_none());
    }

    #[test]
    fn table_keeps_measurement_labels_and_values_on_a_single_line() {
        let context = egui::Context::default();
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
                        doc.show(ui, &mut Default::default(), None, true);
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
