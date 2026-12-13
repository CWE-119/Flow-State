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
    ensure!(svg.len() <= SVG_LIMIT, "SVG exceeds 16 MiB");
    let tree = usvg::Tree::from_str(svg, options()).context("Diagram SVG could not be read")?;
    let size = tree.size();
    let scale = (limit as f32 / size.width().max(size.height())).min(2.);
    let width = (size.width() * scale).ceil().clamp(1., limit as f32) as u32;
    let height = (size.height() * scale).ceil().clamp(1., limit as f32) as u32;
    let mut image =
        tiny_skia::Pixmap::new(width, height).context("Could not allocate the image")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut image.as_mut(),
    );
    Ok(image)
}

pub fn board_png(board: &focusflow_domain::Board) -> Result<Vec<u8>> {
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
        let bytes = focusflow_integrations::fetch_note_image(source)?;
        return crate::canvas_render::decode_image_bytes(&bytes);
    }
    ensure!(
        source.len() <= 64 * 1024 && source.lines().count() <= 500,
        "The diagram exceeds the preview limit"
    );
    let svg = match kind {
        Kind::Mermaid => mermaid_rs_renderer::render(source)?,
        Kind::Dbml => dbml_svg(source)?,
        Kind::Circuit { ink, paper } => crate::circuit::svg(source, ink, paper)?,
        Kind::EmbeddedImage | Kind::RemoteImage => unreachable!(),
    };
    let pixels = raster(&svg, 2048)?;
    Ok(ColorImage::from_rgba_premultiplied(
        [pixels.width() as usize, pixels.height() as usize],
        pixels.data(),
    ))
}

pub fn show_remote_image(ui: &mut egui::Ui, source: &str) {
    show(ui, Kind::RemoteImage, source);
}

pub fn show(ui: &mut egui::Ui, kind: Kind, source: &str) {
    let limit = if kind == Kind::EmbeddedImage {
        2 * 1024 * 1024
    } else {
        64 * 1024
    };
    if source.len() > limit {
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
            ui.label(egui::RichText::new("Preview unavailable").weak())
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
    let escape = focusflow_domain::diagrams::escape_xml;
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
mod tests {
    use super::*;

    #[test]
    fn renders_mermaid_dbml_and_board_png() {
        let mermaid = render(Kind::Mermaid, "flowchart LR\nA[Lecture] --> B[Review]").unwrap();
        assert!(mermaid.pixels.iter().any(|pixel| pixel.a() != 0));
        let dbml = render(Kind::Dbml, "Table students {\n id integer [pk]\n}\nTable labs {\n id integer [pk]\n student_id integer [ref: > students.id]\n}").unwrap();
        assert!(dbml.pixels.iter().any(|pixel| pixel.a() != 0));
        let board = focusflow_domain::Board {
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

    /// Writes circuit previews for visual review: `FOCUSFLOW_CIRCUIT_DIR=… cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn dump_circuit_previews() {
        let Ok(dir) = std::env::var("FOCUSFLOW_CIRCUIT_DIR") else {
            return;
        };
        let mut sources: Vec<(String, String)> = crate::circuit::TEMPLATES
            .iter()
            .map(|(name, source)| (name.to_string(), source.to_string()))
            .collect();
        if let Ok(extra) = std::env::var("FOCUSFLOW_CIRCUIT_FILE") {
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
