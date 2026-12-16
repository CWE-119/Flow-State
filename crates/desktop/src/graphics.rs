//! Render note diagrams and canvas exports without a browser.
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, ColorImage};
use resvg::usvg;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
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
    /// SVG markup from a note or from a Python render, drawn on white like an image.
    Svg,
    EmbeddedImage,
    RemoteImage,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<(Kind, Arc<str>), Result<egui::TextureHandle, String>>,
    queue: HashSet<(Kind, Arc<str>)>,
}

fn render(kind: Kind, source: &str) -> Result<ColorImage> {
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
        Kind::Mermaid => mermaid_rs_renderer::render(source)?,
        Kind::Dbml => dbml_svg(source)?,
        Kind::Circuit { ink, paper } => crate::circuit::svg(source, ink, paper)?,
        Kind::WaveDrom { ink, paper } => crate::wavedrom::svg(source, ink, paper)?,
        Kind::Schemdraw { ink, paper } => crate::schemdraw::svg(source, ink, paper)?,
        Kind::Svg => source.to_owned(),
        Kind::EmbeddedImage | Kind::RemoteImage => unreachable!(),
    };
    let background = (kind == Kind::Svg).then_some(tiny_skia::Color::WHITE);
    let pixels = raster_on(&svg, 2048, background)?;
    Ok(ColorImage::from_rgba_premultiplied(
        [pixels.width() as usize, pixels.height() as usize],
        pixels.data(),
    ))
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
    if source.len() > limit(kind) {
        ui.label(egui::RichText::new("Preview exceeds the size limit").weak());
        return;
    }
    let ctx = ui.ctx().clone();
    let cache = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Cache>>>(egui::Id::new("note-graphics"))
            .clone()
    });
    let key = (kind, Arc::from(source));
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
            return;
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
        let start = output.is_none()
            && state.queue.len() < 2
            && requested
            && state.queue.insert(key.clone());
        (output, start)
    };
    if start {
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| render(kind, &key.1))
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
            ui.image((texture.id(), size * scale));
        }
        Some(Err(error)) => {
            // Say what went wrong; the first line is usually enough to fix the source.
            let first = error.lines().next().unwrap_or_default();
            let short: String = first.chars().take(160).collect();
            ui.label(egui::RichText::new(format!("Preview unavailable: {short}")).weak())
                .on_hover_text(error);
        }
        None => {
            ui.label(egui::RichText::new("Rendering preview…").weak());
        }
    }
}

fn dbml_svg(source: &str) -> Result<String> {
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
    let escape = flowstate_domain::diagrams::escape_xml;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" font-family=\"sans-serif\" font-size=\"13\">",
        columns * 294 + 16,
        y,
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
            "<path d=\"M {elapsed} {y1} H {mid} V {y2} H {target}\" fill=\"none\" stroke=\"#64748b\" stroke-width=\"2\"/><circle cx=\"{target}\" cy=\"{y2}\" r=\"4\" fill=\"#64748b\"/><title>{}</title>",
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
            "<rect x=\"{x}\" y=\"{y}\" width=\"256\" height=\"{height}\" rx=\"7\" fill=\"#f8fafc\" stroke=\"#cbd5e1\"/><rect x=\"{x}\" y=\"{y}\" width=\"256\" height=\"28\" rx=\"6\" fill=\"#dbeafe\"/><text x=\"{}\" y=\"{}\" fill=\"#172554\">{}</text>",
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
                "<text x=\"{}\" y=\"{}\" fill=\"#1e293b\">{}</text>",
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

    /// Rasterizes `svg` on white, as an SVG block is shown.
    pub(crate) fn render_svg(svg: &str) -> tiny_skia::Pixmap {
        raster_on(svg, 2048, Some(tiny_skia::Color::WHITE)).expect("SVG rasterizes")
    }

    /// Asserts that `svg` parses and draws visible pixels.
    pub(crate) fn rasterizes(svg: &str) {
        let image = raster(svg, 2048).expect("SVG rasterizes");
        assert!(image.pixels().iter().any(|pixel| pixel.alpha() != 0));
    }

    #[test]
    fn svg_blocks_draw_on_white_without_external_files() {
        let image = render(
            Kind::Svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><circle cx="10" cy="10" r="8" fill="red"/><image href="/etc/hosts" width="10" height="10"/></svg>"#,
        )
        .unwrap();
        // The corner is the white background, not transparency.
        assert_eq!(image.pixels[0].to_array(), [255, 255, 255, 255]);
        assert!(render(Kind::Svg, "<svg").is_err());
    }

    /// The editor tour is the showcase: every example in it must draw without an error.
    #[test]
    fn every_block_in_the_editor_tour_draws() {
        use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
        let tour = include_str!("../assets/editor-tour.md");
        let (ink, paper) = ([20, 20, 20], [255, 255, 255]);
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
                            assert!(figure.is_ok(), "{text}\n{:?}", figure.err());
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
                        "wavedrom" => Some(Kind::WaveDrom { ink, paper }),
                        "schemdraw" => Some(Kind::Schemdraw { ink, paper }),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        let image = render(kind, &text);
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
        let mermaid = render(Kind::Mermaid, "flowchart LR\nA[Lecture] --> B[Review]").unwrap();
        assert!(mermaid.pixels.iter().any(|pixel| pixel.a() != 0));
        let dbml = render(Kind::Dbml, "Table students {\n id integer [pk]\n}\nTable labs {\n id integer [pk]\n student_id integer [ref: > students.id]\n}").unwrap();
        assert!(dbml.pixels.iter().any(|pixel| pixel.a() != 0));
        let board = flowstate_domain::Board {
            format: "focusflow-board-v2".into(),
            ..Default::default()
        };
        assert!(board_png(&board).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
        let circuit = render(
            Kind::Circuit {
                ink: [20, 20, 20],
                paper: [255, 255, 255],
            },
            "\\draw (0,0) to[R=$R_1$, *-o] (2,0) node[ground]{};",
        )
        .unwrap();
        assert!(circuit.pixels.iter().any(|pixel| pixel.a() != 0));
    }

    /// Writes WaveDrom, Schemdraw and SVG previews for visual review:
    /// `FLOWSTATE_DIAGRAM_DIR=… cargo test -p flowstate-desktop dump_diagram_previews -- --ignored`.
    #[test]
    #[ignore]
    fn dump_diagram_previews() {
        let Ok(dir) = std::env::var("FLOWSTATE_DIAGRAM_DIR") else {
            return;
        };
        std::fs::create_dir_all(&dir).expect("create preview directory");
        let (ink, paper) = ([230, 230, 230], [27, 27, 31]);
        let samples = [
            (
                "wavedrom-bus",
                Kind::WaveDrom { ink, paper },
                "{ signal: [\n  { name: 'clk', wave: 'P.......' },\n  { name: 'dat', wave: 'x.345x|=.x', data: ['head', 'body', 'tail', 'data'] },\n  { name: 'req', wave: '0.1..0|1.0' },\n  {},\n  ['Bus', { name: 'ack', wave: '1.....|01.' }, { name: 'oe', wave: 'z..1..|0.z' }]\n], head: { text: 'Read cycle', tick: 0 }, foot: { tock: 1 } }",
            ),
            (
                "wavedrom-reg",
                Kind::WaveDrom { ink, paper },
                "{reg: [{bits: 7, name: 'opcode', attr: 'OP-IMM'}, {bits: 5, name: 'rd', attr: 'dest', type: 4}, {bits: 3, name: 'funct3', type: 5}, {bits: 5, name: 'rs1', type: 3}, {bits: 12, name: 'imm[11:0]', type: 6}]}",
            ),
            (
                "schemdraw-rc",
                Kind::Schemdraw { ink, paper },
                "import schemdraw\nimport schemdraw.elements as elm\n\nwith schemdraw.Drawing() as d:\n    elm.SourceV().up().label('5 V')\n    elm.Resistor().right().label('$R_1$').label('1 kΩ', loc='bottom').dot()\n    elm.Capacitor().down().label('$C_1$').label(['+', '$v_C$', '-'], loc='bottom')\n    elm.Line().left()\n",
            ),
            (
                "schemdraw-opamp",
                Kind::Schemdraw { ink, paper },
                "import schemdraw\nimport schemdraw.elements as elm\nwith schemdraw.Drawing() as d:\n    op = elm.Opamp(leads=True)\n    elm.Line().down(d.unit/4).at(op.in2)\n    elm.Ground(lead=False)\n    Rin = elm.Resistor().at(op.in1).left().idot().label('$R_{in}$', loc='bot').label('$v_{in}$', loc='left')\n    elm.Line().up(d.unit/2).at(op.in1)\n    elm.Resistor().tox(op.out).label('$R_f$')\n    elm.Line().toy(op.out).dot()\n    elm.Line().right(d.unit/4).at(op.out).label('$v_{o}$', loc='right')\n",
            ),
            (
                "schemdraw-ladder",
                Kind::Schemdraw { ink, paper },
                "import schemdraw\nfrom schemdraw import elements as elm\nwith schemdraw.Drawing() as d:\n    elm.SourceSin().up().label('$v_s$')\n    for i in range(3):\n        elm.Resistor().right().label(f'$R_{i+1}$')\n        d.push()\n        elm.Capacitor().down().label(f'$C_{i+1}$')\n        elm.Ground()\n        d.pop()\n    elm.Line().right(1).dot(open=True)\n    R = elm.Resistor().at((0, 0)).right().tox(9).label('return', loc='bottom')\n    elm.CurrentLabelInline(direction='in').at(R).label('$i$')\n",
            ),
            (
                "svg-block",
                Kind::Svg,
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"80\"><rect x=\"10\" y=\"10\" width=\"180\" height=\"60\" rx=\"10\" fill=\"#dbeafe\" stroke=\"#2563eb\"/><text x=\"100\" y=\"45\" text-anchor=\"middle\">Label</text></svg>",
            ),
        ];
        for (name, kind, source) in samples {
            let image = render(kind, source).unwrap_or_else(|e| panic!("{name}: {e}"));
            let mut rgba = image::RgbaImage::new(image.size[0] as u32, image.size[1] as u32);
            for (i, p) in image.pixels.iter().enumerate() {
                let [r, g, b, a] = p.to_srgba_unmultiplied();
                let blend = |c: u8, bg: u8| {
                    ((c as u32 * a as u32 + bg as u32 * (255 - a as u32)) / 255) as u8
                };
                rgba.put_pixel(
                    (i % image.size[0]) as u32,
                    (i / image.size[0]) as u32,
                    image::Rgba([blend(r, 27), blend(g, 27), blend(b, 31), 255]),
                );
            }
            rgba.save(std::path::Path::new(&dir).join(format!("{name}.png")))
                .unwrap();
        }
    }

    /// Writes circuit previews for visual review: `FLOWSTATE_CIRCUIT_DIR=… cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn dump_circuit_previews() {
        let Ok(dir) = std::env::var("FLOWSTATE_CIRCUIT_DIR") else {
            return;
        };
        std::fs::create_dir_all(&dir).expect("create preview directory");
        let mut sources: Vec<(String, String)> = crate::circuit::TEMPLATES
            .iter()
            .map(|(name, source)| (name.to_string(), source.to_string()))
            .collect();
        if let Ok(extra) = std::env::var("FLOWSTATE_CIRCUIT_FILE") {
            sources.push(("extra".into(), std::fs::read_to_string(extra).unwrap()));
        }
        for (name, source) in sources {
            let image = render(
                Kind::Circuit {
                    ink: [230, 230, 230],
                    paper: [27, 27, 31],
                },
                &source,
            )
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            let mut rgba = image::RgbaImage::new(image.size[0] as u32, image.size[1] as u32);
            for (i, p) in image.pixels.iter().enumerate() {
                let [r, g, b, a] = p.to_srgba_unmultiplied();
                // Composite on the dark paper so the preview reads like the app.
                let blend = |c: u8, bg: u8| {
                    ((c as u32 * a as u32 + bg as u32 * (255 - a as u32)) / 255) as u8
                };
                rgba.put_pixel(
                    (i % image.size[0]) as u32,
                    (i / image.size[0]) as u32,
                    image::Rgba([blend(r, 27), blend(g, 27), blend(b, 31), 255]),
                );
            }
            rgba.save(format!("{dir}/{}.png", name.replace(' ', "-")))
                .unwrap();
        }
    }
}
