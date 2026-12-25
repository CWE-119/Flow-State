//! Render note diagrams and canvas exports without a browser.
//! All SVG diagrams (CircuiTikZ, WaveDrom, Schemdraw, Mermaid, DBML, and raw SVG blocks)
//! match the active app background & theme, with zero-allocation hash cache lookups.
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Color32, ColorImage};
use resvg::usvg;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    hash::{Hash, Hasher},
    io::Cursor,
    sync::{Arc, Mutex, OnceLock},
};

const SVG_LIMIT: usize = 16 * 1024 * 1024;

fn options() -> &'static usvg::Options<'static> {
    static OPTIONS: OnceLock<usvg::Options<'static>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let default_data = usvg::ImageHrefResolver::default_data_resolver();
        let mut options = usvg::Options {
            font_family: "Inter".into(),
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_string: Box::new(|_, _| None),
                resolve_data: Box::new(move |mime, data, opt| {
                    if data.len() > SVG_LIMIT
                        || !matches!(
                            mime,
                            "image/png" | "image/jpeg" | "image/jpg" | "image/webp"
                        )
                    {
                        return None;
                    }
                    let reader = image::ImageReader::new(Cursor::new(data.as_slice()))
                        .with_guessed_format()
                        .ok()?;
                    let (width, height) = reader.into_dimensions().ok()?;
                    if width > 4096 || height > 4096 {
                        return None;
                    }
                    default_data(mime, data, opt)
                }),
            },
            ..Default::default()
        };
        let fonts = options.fontdb_mut();
        fonts.load_font_data(include_bytes!("../assets/fonts/Inter.ttf").to_vec());
        for symbols in crate::theme::SYMBOL_FONTS {
            fonts.load_font_data(symbols.1.to_vec());
        }
        fonts.set_sans_serif_family("Inter");
        fonts.set_serif_family("Inter");
        fonts.set_monospace_family("Inter");
        options
    })
}

fn raster(svg: &str, limit: u32) -> Result<tiny_skia::Pixmap> {
    raster_on(svg, limit, None)
}

/// Rasterizes `svg`, optionally over an opaque background.
fn raster_on(
    svg: &str,
    limit: u32,
    background: Option<tiny_skia::Color>,
) -> Result<tiny_skia::Pixmap> {
    ensure!(svg.len() <= SVG_LIMIT, "SVG exceeds 16 MiB");
    let tree = usvg::Tree::from_str(svg, options()).context("Diagram SVG could not be read")?;
    let size = tree.size();
    let scale = (limit as f32 / size.width().max(size.height())).min(2.);
    let width = (size.width() * scale).ceil().clamp(1., limit as f32) as u32;
    let height = (size.height() * scale).ceil().clamp(1., limit as f32) as u32;
    let mut image =
        tiny_skia::Pixmap::new(width, height).context("Could not allocate the image")?;
    if let Some(background) = background {
        image.fill(background);
    }
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut image.as_mut(),
    );
    Ok(image)
}

pub fn board_png(board: &flowstate_domain::Board) -> Result<Vec<u8>> {
    Ok(raster(&board.svg()?, 4096)?.encode_png()?)
}

pub fn svg_clipboard_image(svg: &str) -> Result<ColorImage> {
    let pixels = raster(svg, 4096)?;
    Ok(ColorImage::from_rgba_premultiplied(
        [pixels.width() as usize, pixels.height() as usize],
        pixels.data(),
    ))
}

pub fn svg_png(svg: &str) -> Result<Vec<u8>> {
    Ok(raster(svg, 4096)?.encode_png()?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Mermaid,
    Dbml,
    /// CircuiTikZ, drawn in the reader's ink and paper colours.
    Circuit {
        ink: [u8; 3],
        paper: [u8; 3],
    },
    /// WaveDrom WaveJSON timing or bit-field diagrams.
    WaveDrom {
        ink: [u8; 3],
        paper: [u8; 3],
    },
    /// Schemdraw Python, translated to CircuiTikZ.
    Schemdraw {
        ink: [u8; 3],
        paper: [u8; 3],
    },
    /// SVG markup from a note or from a Python render, blended onto the app's background.
    Svg,
    EmbeddedImage,
    RemoteImage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct DiagramTheme {
    bg: [u8; 3],
    surface: [u8; 3],
    header: [u8; 3],
    border: [u8; 3],
    ink: [u8; 3],
    muted: [u8; 3],
    accent: [u8; 3],
}

impl DiagramTheme {
    fn from_visuals(visuals: &egui::Visuals) -> Self {
        let rgb = |c: Color32| [c.r(), c.g(), c.b()];
        let header = crate::theme::surface(visuals.faint_bg_color, visuals.hyperlink_color, 0.14);
        Self {
            bg: rgb(visuals.panel_fill),
            surface: rgb(visuals.faint_bg_color),
            header: rgb(header),
            border: rgb(visuals.widgets.noninteractive.bg_stroke.color),
            ink: rgb(visuals.text_color()),
            muted: rgb(visuals.weak_text_color()),
            accent: rgb(visuals.hyperlink_color),
        }
    }

    fn hex(rgb: [u8; 3]) -> String {
        format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
    }
}

#[derive(Default)]
struct Cache {
    entries: HashMap<u64, Result<egui::TextureHandle, String>>,
    queue: HashSet<u64>,
}

fn cache_key(kind: Kind, source: &str, theme: Option<DiagramTheme>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    kind.hash(&mut h);
    source.len().hash(&mut h);
    source.hash(&mut h);
    theme.hash(&mut h);
    h.finish()
}

fn render(kind: Kind, source: &str, theme: DiagramTheme) -> Result<ColorImage> {
    if kind == Kind::EmbeddedImage {
        return crate::canvas_render::decode_image(source);
    }
    if kind == Kind::RemoteImage {
        let bytes = flowstate_integrations::fetch_note_image(source)?;
        return crate::canvas_render::decode_image_bytes(&bytes);
    }
    ensure!(
        source.len() <= limit(kind) && (kind == Kind::Svg || source.lines().count() <= 500),
        "The diagram exceeds the preview limit"
    );
    let svg = match kind {
        Kind::Mermaid => mermaid_svg(source, theme)?,
        Kind::Dbml => dbml_svg(source, theme)?,
        Kind::Circuit { ink, paper } => crate::circuit::svg(source, ink, paper)?,
        Kind::WaveDrom { ink, paper } => crate::wavedrom::svg(source, ink, paper)?,
        Kind::Schemdraw { ink, paper } => crate::schemdraw::svg(source, ink, paper)?,
        Kind::Svg => source.to_owned(),
        Kind::EmbeddedImage | Kind::RemoteImage => unreachable!(),
    };
    let background = (kind == Kind::Svg).then_some(tiny_skia::Color::from_rgba8(
        theme.bg[0],
        theme.bg[1],
        theme.bg[2],
        255,
    ));
    let pixels = raster_on(&svg, 2048, background)?;
    Ok(ColorImage::from_rgba_premultiplied(
        [pixels.width() as usize, pixels.height() as usize],
        pixels.data(),
    ))
}

fn mermaid_svg(source: &str, palette: DiagramTheme) -> Result<String> {
    let bg = DiagramTheme::hex(palette.bg);
    let surface = DiagramTheme::hex(palette.surface);
    let header = DiagramTheme::hex(palette.header);
    let border = DiagramTheme::hex(palette.border);
    let ink = DiagramTheme::hex(palette.ink);
    let accent = DiagramTheme::hex(palette.accent);

    let mut theme = mermaid_rs_renderer::Theme::modern();
    theme.font_family = "Inter".into();
    theme.background = bg.clone();
    theme.edge_label_background = bg;
    theme.primary_color = surface.clone();
    theme.secondary_color = header.clone();
    theme.tertiary_color = surface.clone();
    theme.cluster_background = surface.clone();
    theme.cluster_border = border.clone();
    theme.primary_border_color = border.clone();
    theme.primary_text_color = ink.clone();
    theme.text_color = ink.clone();
    theme.line_color = ink;
    theme.sequence_actor_fill = surface.clone();
    theme.sequence_actor_border = border.clone();
    theme.sequence_actor_line = border.clone();
    theme.sequence_note_fill = header;
    theme.sequence_note_border = accent.clone();
    theme.sequence_activation_fill = surface;
    theme.sequence_activation_border = accent;

    let options = mermaid_rs_renderer::RenderOptions {
        theme,
        layout: mermaid_rs_renderer::LayoutConfig::default(),
    };
    mermaid_rs_renderer::render_with_options(source, options)
}

pub fn show_remote_image(ui: &mut egui::Ui, source: &str) {
    show(ui, Kind::RemoteImage, source);
}

/// The largest source a preview of this kind accepts.
fn limit(kind: Kind) -> usize {
    match kind {
        Kind::EmbeddedImage => 2 * 1024 * 1024,
        Kind::Svg => 1024 * 1024,
        _ => 64 * 1024,
    }
}

pub fn show(ui: &mut egui::Ui, kind: Kind, source: &str) {
    let _ = show_with_sense(ui, kind, source, egui::Sense::hover());
}

pub fn show_clickable(ui: &mut egui::Ui, kind: Kind, source: &str) -> Option<egui::Response> {
    show_with_sense(ui, kind, source, egui::Sense::click())
}

fn show_with_sense(
    ui: &mut egui::Ui,
    kind: Kind,
    source: &str,
    sense: egui::Sense,
) -> Option<egui::Response> {
    if source.len() > limit(kind) {
        ui.label(egui::RichText::new("Preview exceeds the size limit").weak());
        return None;
    }
    if source.trim().is_empty() {
        let hint = "An empty block. What you write in it is drawn here.";
        let label = egui::Label::new(egui::RichText::new(hint).weak());
        return Some(ui.add(label.sense(sense)));
    }
    let ctx = ui.ctx().clone();
    let cache = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Cache>>>(egui::Id::new("note-graphics"))
            .clone()
    });
    let theme = DiagramTheme::from_visuals(ui.visuals());
    let theme_key = matches!(kind, Kind::Mermaid | Kind::Dbml | Kind::Svg).then_some(theme);
    let key = cache_key(kind, source, theme_key);
    let requested = if kind == Kind::RemoteImage {
        let (ready, capacity) = {
            let state = cache.lock().expect("graphics cache");
            (
                state.entries.contains_key(&key) || state.queue.contains(&key),
                state.queue.len() < 2,
            )
        };
        if ready {
            false
        } else if ui
            .add_enabled(capacity, egui::Button::new("Load preview").small())
            .clicked()
        {
            true
        } else {
            return None;
        }
    } else {
        ui.clip_rect()
            .expand(80.)
            .y_range()
            .contains(ui.cursor().top())
    };
    let (output, start) = {
        let mut state = cache.lock().expect("graphics cache");
        let output = state.entries.get(&key).cloned();
        let start =
            output.is_none() && state.queue.len() < 2 && requested && state.queue.insert(key);
        (output, start)
    };
    if start {
        let owned_source: Arc<str> = Arc::from(source);
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| render(kind, &owned_source, theme))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("The preview could not be rendered")))
                .map(|image| ctx.load_texture("note graphic", image, egui::TextureOptions::LINEAR))
                .map_err(|error| error.to_string());
            if let Ok(mut state) = cache.lock() {
                state.queue.remove(&key);
                if state.entries.len() >= 24
                    || state
                        .entries
                        .values()
                        .filter_map(|entry| entry.as_ref().ok())
                        .map(egui::TextureHandle::byte_size)
                        .sum::<usize>()
                        > 32 * 1024 * 1024
                {
                    state.entries.clear();
                }
                state.entries.insert(key, result);
            }
            ctx.request_repaint();
        });
    }
    match output {
        Some(Ok(texture)) => {
            let size = texture.size_vec2();
            let scale = (ui.available_width() / size.x).min(1.);
            let response = ui.add(egui::Image::new((texture.id(), size * scale)).sense(sense));
            Some(response)
        }
        Some(Err(error)) => {
            let first = error.lines().next().unwrap_or_default();
            let short: String = first.chars().take(160).collect();
            let response = ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(format!("Preview unavailable: {short}")).weak(),
                    )
                    .sense(sense),
                )
                .on_hover_text(error);
            Some(response)
        }
        None => {
            ui.label(egui::RichText::new("Rendering preview…").weak());
            None
        }
    }
}

fn dbml_svg(source: &str, palette: DiagramTheme) -> Result<String> {
    use dbml_rs::ast::TopLevelBlock;
    let schema = dbml_rs::parse_dbml(source).map_err(|error| anyhow::anyhow!("{error}"))?;
    let tables = schema.tables();
    ensure!(
        !tables.is_empty()
            && tables.len() <= 40
            && tables.iter().all(|table| table.cols.len() <= 64),
        "Preview up to 40 tables with 64 columns each"
    );
    let columns = tables.len().min(3);
    let mut y = 18;
    let mut positions = Vec::new();
    for row in tables.chunks(columns) {
        for (column, table) in row.iter().enumerate() {
            positions.push((18 + column * 294, y, 36 + table.cols.len() * 20));
        }
        y += 94
            + row
                .iter()
                .map(|table| table.cols.len() * 20)
                .max()
                .unwrap_or(0);
    }
    let bg = DiagramTheme::hex(palette.bg);
    let surface = DiagramTheme::hex(palette.surface);
    let header = DiagramTheme::hex(palette.header);
    let border = DiagramTheme::hex(palette.border);
    let ink = DiagramTheme::hex(palette.ink);
    let muted = DiagramTheme::hex(palette.muted);

    let escape = flowstate_domain::diagrams::escape_xml;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{y}\" font-family=\"Inter, sans-serif\" font-size=\"13\"><rect width=\"100%\" height=\"100%\" fill=\"{bg}\"/>",
        columns * 294 + 16,
    );
    let table_index = |reference: &dbml_rs::ast::RefIdent| {
        tables.iter().position(|table| {
            let matches_name = table.ident.name.to_string == reference.table.to_string
                || table
                    .ident
                    .alias
                    .as_ref()
                    .is_some_and(|alias| alias.to_string == reference.table.to_string);
            matches_name
                && table
                    .ident
                    .schema
                    .as_ref()
                    .map(|schema| schema.to_string.as_str())
                    .unwrap_or(dbml_rs::DEFAULT_SCHEMA)
                    == reference
                        .schema
                        .as_ref()
                        .map(|schema| schema.to_string.as_str())
                        .unwrap_or(dbml_rs::DEFAULT_SCHEMA)
        })
    };
    let mut edge = |a: usize, b: usize, label: &str| {
        let (x1, y1, h1) = positions[a];
        let (x2, y2, h2) = positions[b];
        let y1 = y1 + h1 / 2;
        let y2 = y2 + h2 / 2;
        let elapsed = if x1 <= x2 { x1 + 256 } else { x1 };
        let target = if x1 <= x2 { x2 } else { x2 + 256 };
        let mid = if x1 == x2 {
            x1 + 274
        } else {
            (elapsed + target) / 2
        };
        let target = if x1 == x2 { x2 + 256 } else { target };
        let _ = write!(
            svg,
            "<path d=\"M {elapsed} {y1} H {mid} V {y2} H {target}\" fill=\"none\" stroke=\"{muted}\" stroke-width=\"2\"/><circle cx=\"{target}\" cy=\"{y2}\" r=\"4\" fill=\"{muted}\"/><title>{}</title>",
            escape(label)
        );
    };
    for block in &schema.blocks {
        if let TopLevelBlock::Ref(reference) = block
            && let (Some(a), Some(b)) = (table_index(&reference.lhs), table_index(&reference.rhs))
        {
            edge(a, b, &format!("{:?}", reference.rel));
        }
    }
    for (index, table) in tables.iter().enumerate() {
        for column in &table.cols {
            if let Some(settings) = &column.settings {
                for reference in &settings.refs {
                    if let Some(target) = table_index(&reference.rhs) {
                        edge(index, target, &format!("{:?}", reference.rel));
                    }
                }
            }
        }
    }
    for (table, (x, y, height)) in tables.iter().zip(positions) {
        let name = table
            .ident
            .schema
            .as_ref()
            .map(|schema| format!("{}.", schema.to_string))
            .unwrap_or_default()
            + &table.ident.name.to_string;
        let _ = write!(
            svg,
            "<rect x=\"{x}\" y=\"{y}\" width=\"256\" height=\"{height}\" rx=\"7\" fill=\"{surface}\" stroke=\"{border}\"/><rect x=\"{x}\" y=\"{y}\" width=\"256\" height=\"28\" rx=\"6\" fill=\"{header}\"/><text x=\"{}\" y=\"{}\" fill=\"{ink}\">{}</text>",
            x + 10,
            y + 19,
            escape(&name)
        );
        for (index, column) in table.cols.iter().enumerate() {
            let key = if column
                .settings
                .as_ref()
                .is_some_and(|settings| settings.is_pk)
            {
                " [PK]"
            } else {
                ""
            };
            let label = format!("{}  {}{key}", column.name.to_string, column.r#type.raw);
            let label: String = label.chars().take(37).collect();
            let _ = write!(
                svg,
                "<text x=\"{}\" y=\"{}\" fill=\"{ink}\">{}</text>",
                x + 10,
                y + 44 + 20 * index,
                escape(&label)
            );
        }
    }
    svg.push_str("</svg>");
    Ok(svg)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Rasterizes `svg` on white for deterministic visual inspection in unit tests.
    pub(crate) fn render_svg(svg: &str) -> tiny_skia::Pixmap {
        raster_on(svg, 2048, Some(tiny_skia::Color::WHITE)).expect("SVG rasterizes")
    }

    /// Asserts that `svg` parses and draws visible pixels.
    pub(crate) fn rasterizes(svg: &str) {
        let image = raster(svg, 2048).expect("SVG rasterizes");
        assert!(image.pixels().iter().any(|pixel| pixel.alpha() != 0));
    }

    #[test]
    fn svg_blocks_match_active_app_background_without_external_files() {
        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = egui::Color32::from_rgb(232, 224, 212);
        let theme = DiagramTheme::from_visuals(&visuals);
        let image = render(
            Kind::Svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><circle cx="10" cy="10" r="8" fill="red"/><image href="/etc/hosts" width="10" height="10"/></svg>"#,
            theme,
        )
        .unwrap();
        // The corner matches the active app background, not harsh white or transparency.
        assert_eq!(image.pixels[0].to_array(), [232, 224, 212, 255]);
        assert!(render(Kind::Svg, "<svg", theme).is_err());
    }

    /// The editor tour is the showcase: every example in it must draw without an error.
    #[test]
    fn every_block_in_the_editor_tour_draws() {
        use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
        let tour = include_str!("../assets/editor-tour.md");
        let (ink, paper) = ([20, 20, 20], [255, 255, 255]);
        let theme = DiagramTheme::from_visuals(&egui::Visuals::light());
        let mut block: Option<(String, String)> = None;
        let mut seen = Vec::new();
        for event in Parser::new(tour) {
            match event {
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(language))) => {
                    block = Some((language.to_string(), String::new()));
                }
                Event::Text(text) => {
                    if let Some((_, body)) = block.as_mut() {
                        body.push_str(&text);
                    }
                }
                Event::End(TagEnd::CodeBlock) => {
                    let (language, text) = block.take().unwrap();
                    let kind = match language.as_str() {
                        "plot" => {
                            let figure = crate::plots::spec::parse(&text);
                            assert!(
                                figure.problems.is_empty() && !figure.items.is_empty(),
                                "{text}\n{:?}",
                                figure.problems
                            );
                            None
                        }
                        "openscad" => {
                            let model = crate::cad::scad::evaluate(&text);
                            assert!(model.is_ok(), "{text}\n{:?}", model.err());
                            assert!(crate::cad::named_material(&text).is_some());
                            None
                        }
                        "mermaid" => Some(Kind::Mermaid),
                        "dbml" => Some(Kind::Dbml),
                        "svg" => Some(Kind::Svg),
                        "circuitikz" => Some(Kind::Circuit { ink, paper }),
                        "geometry" | "network" | "tikz" | "tikzpicture" => {
                            let palette = crate::circuit_canvas::svg_palette_from_visuals(
                                &egui::Visuals::light(),
                            );
                            let diagram = flowstate_domain::circuitikz::CircuitDiagram::parse(
                                flowstate_domain::circuitikz::DiagramKind::Tikz,
                                &text,
                            );
                            let svg = diagram.to_svg_with_palette(&palette).unwrap();
                            let image = render(Kind::Svg, &svg, theme);
                            assert!(image.is_ok(), "{text}\n{:?}", image.err());
                            assert!(image.unwrap().pixels.iter().any(|pixel| pixel.a() != 0));
                            None
                        }
                        "wavedrom" => Some(Kind::WaveDrom { ink, paper }),
                        "schemdraw" => Some(Kind::Schemdraw { ink, paper }),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        let image = render(kind, &text, theme);
                        assert!(image.is_ok(), "{text}\n{:?}", image.err());
                        assert!(image.unwrap().pixels.iter().any(|pixel| pixel.a() != 0));
                    }
                    seen.push(language);
                }
                _ => {}
            }
        }
        for language in [
            "plot",
            "openscad",
            "mermaid",
            "dbml",
            "svg",
            "circuitikz",
            "geometry",
            "network",
            "wavedrom",
            "schemdraw",
            "python",
            "javascript",
            "text",
        ] {
            assert!(seen.iter().any(|seen| seen == language), "{language}");
        }
    }

    #[test]
    fn renders_mermaid_dbml_and_board_png() {
        let theme = DiagramTheme::from_visuals(&egui::Visuals::light());
        let mermaid = render(
            Kind::Mermaid,
            "flowchart LR\nA[Lecture] --> B[Review]",
            theme,
        )
        .unwrap();
        assert!(mermaid.pixels.iter().any(|pixel| pixel.a() != 0));
        let dbml = render(
            Kind::Dbml,
            "Table students {\n id integer [pk]\n}\nTable labs {\n id integer [pk]\n student_id integer [ref: > students.id]\n}",
            theme,
        )
        .unwrap();
        assert!(dbml.pixels.iter().any(|pixel| pixel.a() != 0));
        let board = flowstate_domain::Board {
            format: "focusflow-board-v2".into(),
            ..Default::default()
        };
        assert!(board_png(&board).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
        let circuit = render(
            Kind::Circuit {
                ink: [20, 20, 20],
                paper: [244, 240, 232],
            },
            r"\begin{circuitikz}\draw (0,0) to[R=$R_1$] (3,0);\end{circuitikz}",
            theme,
        )
        .unwrap();
        assert!(circuit.pixels.iter().any(|pixel| pixel.a() != 0));
        let wavedrom = render(
            Kind::WaveDrom {
                ink: [20, 20, 20],
                paper: [244, 240, 232],
            },
            "{ signal: [{ name: 'clk', wave: 'p...' }] }",
            theme,
        )
        .unwrap();
        assert!(wavedrom.pixels.iter().any(|pixel| pixel.a() != 0));
    }

    /// Draws every file of a folder, named `anything.language`, to look at or to find failures.
    #[test]
    #[ignore = "writes images; set FLOWSTATE_BLOCKS and FLOWSTATE_SCREENSHOT_DIR"]
    fn draw_blocks() {
        let (ink, paper) = ([20, 20, 20], [245, 242, 235]);
        let theme = DiagramTheme::from_visuals(&egui::Visuals::light());
        let out = std::path::PathBuf::from(std::env::var("FLOWSTATE_SCREENSHOT_DIR").unwrap());
        let mut files: Vec<_> = std::fs::read_dir(std::env::var("FLOWSTATE_BLOCKS").unwrap())
            .unwrap()
            .map(|file| file.unwrap().path())
            .collect();
        files.sort();
        for path in files {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let language = path.extension().unwrap_or_default().to_string_lossy();
            let kind = match flowstate_domain::fence_language(&language) {
                "circuitikz" => Kind::Circuit { ink, paper },
                "mermaid" => Kind::Mermaid,
                "dbml" => Kind::Dbml,
                "svg" => Kind::Svg,
                "wavedrom" => Kind::WaveDrom { ink, paper },
                "schemdraw" => Kind::Schemdraw { ink, paper },
                _ => continue,
            };
            match render(kind, &std::fs::read_to_string(&path).unwrap(), theme) {
                Ok(image) => image::save_buffer(
                    out.join(format!("{name}.png")),
                    image.as_raw(),
                    image.size[0] as u32,
                    image.size[1] as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap(),
                Err(error) => println!("{name}: {error}"),
            }
        }
    }
}
