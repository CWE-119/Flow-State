//! Bounded equation rendering off the GUI thread. Text source remains available for copy and errors.
use eframe::egui::{self, Color32, ColorImage};
use ratex_types::{color::Color, math_style::MathStyle};
use std::{
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
    time::Instant,
};

#[derive(Clone, PartialEq, Eq, Hash)]
struct Formula {
    source: String,
    display: bool,
    color: Color32,
}
struct Entry {
    image: Result<egui::TextureHandle, String>,
    accessed: Instant,
}
#[derive(Default)]
struct Cache {
    entries: HashMap<u64, Entry>,
    in_flight: usize,
    active: HashSet<u64>,
}

fn formula_key(source: &str, display: bool, color: Color32) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    source.len().hash(&mut h);
    source.hash(&mut h);
    display.hash(&mut h);
    color.hash(&mut h);
    h.finish()
}

fn render(formula: &Formula) -> anyhow::Result<ColorImage> {
    let size = if formula.display { 21. } else { 16. };
    let [r, g, b, _] = formula.color.to_array();
    let bytes = png(&formula.source, formula.display, [r, g, b], size, 2.)?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?.into_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

/// Renders an equation to a transparent PNG with `ratio` pixels per point, for embedding
/// in generated figures such as circuit labels.
pub fn png(
    source: &str,
    display: bool,
    [r, g, b]: [u8; 3],
    size: f32,
    ratio: f32,
) -> anyhow::Result<Vec<u8>> {
    anyhow::ensure!(
        !source.trim().is_empty() && source.len() <= 2048,
        "Equation is empty or exceeds 2 KiB"
    );
    let parsed = ratex_parser::parse(source).map_err(|e| anyhow::anyhow!("{e}"))?;
    let style = if display {
        MathStyle::Display
    } else {
        MathStyle::Text
    };
    let layout = ratex_layout::layout(
        &parsed,
        &ratex_layout::LayoutOptions {
            style,
            color: Color::rgb(r as f32 / 255., g as f32 / 255., b as f32 / 255.),
            ..Default::default()
        },
    );
    ratex_layout::validate_layout(&layout).map_err(|e| anyhow::anyhow!("{e}"))?;
    let list = ratex_layout::to_display_list(&layout);
    anyhow::ensure!(
        list.width * size as f64 <= 1800. && (list.height + list.depth) * size as f64 <= 240.,
        "Equation is too large to preview"
    );
    ratex_render::render_to_png(
        &list,
        &ratex_render::RenderOptions {
            font_size: size,
            padding: 2.,
            device_pixel_ratio: ratio,
            background_color: Color::new(0., 0., 0., 0.),
            ..Default::default()
        },
    )
    .map_err(|error| anyhow::anyhow!(error))
}

pub fn show(ui: &mut egui::Ui, source: &str, display: bool) {
    show_fitted(ui, source, display, None);
}

/// Renders an equation scaled down to fit `max` (default: the available width).
/// Returns the LaTeX error when the source cannot be rendered.
pub fn show_fitted(
    ui: &mut egui::Ui,
    source: &str,
    display: bool,
    max: Option<egui::Vec2>,
) -> Option<String> {
    let color = ui.visuals().text_color();
    let key = formula_key(source, display, color);
    let ctx = ui.ctx().clone();
    let cache: Arc<Mutex<Cache>> = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Cache>>>(egui::Id::new("document-equation-cache"))
            .clone()
    });
    let mut cached = None;
    let mut request = false;
    if let Ok(mut state) = cache.lock() {
        if let Some(entry) = state.entries.get_mut(&key) {
            entry.accessed = Instant::now();
            cached = Some(entry.image.clone());
        } else if state.in_flight < 2
            && !state.active.contains(&key)
            && ui
                .clip_rect()
                .expand(80.)
                .y_range()
                .contains(ui.next_widget_position().y)
        {
            state.active.insert(key);
            state.in_flight += 1;
            request = true;
        }
    }
    if request {
        let formula = Formula {
            source: source.into(),
            display,
            color,
        };
        std::thread::spawn(move || {
            let result = render(&formula)
                .map(|pixels| ctx.load_texture("equation", pixels, egui::TextureOptions::LINEAR))
                .map_err(|e| e.to_string());
            if let Ok(mut state) = cache.lock() {
                state.in_flight -= 1;
                state.active.remove(&key);
                let mut bytes = result.as_ref().ok().map_or(0, |tex| tex.byte_size());
                bytes += state
                    .entries
                    .values()
                    .filter_map(|entry| entry.image.as_ref().ok())
                    .map(|tex| tex.byte_size())
                    .sum::<usize>();
                while state.entries.len() >= 128 || bytes > 24 * 1024 * 1024 {
                    let Some(oldest) = state
                        .entries
                        .iter()
                        .min_by_key(|(_, entry)| entry.accessed)
                        .map(|(&k, _)| k)
                    else {
                        break;
                    };
                    if let Some(Entry { image: Ok(tex), .. }) = state.entries.remove(&oldest) {
                        bytes = bytes.saturating_sub(tex.byte_size());
                    }
                }
                state.entries.insert(
                    key,
                    Entry {
                        image: result,
                        accessed: Instant::now(),
                    },
                );
            }
            ctx.request_repaint();
        });
    }
    match cached {
        Some(Ok(texture)) => {
            let size = texture.size_vec2() / 2.;
            let max = max.unwrap_or(egui::vec2(ui.available_width().max(40.), f32::INFINITY));
            let fit = (max.x / size.x).min(max.y / size.y).min(1.);
            let response = ui.add(
                egui::Image::new(&texture)
                    .fit_to_exact_size(size * fit)
                    .alt_text(source)
                    .sense(egui::Sense::click()),
            );
            response.context_menu(|ui| {
                if ui.button("Copy LaTeX").clicked() {
                    ui.ctx().copy_text(source.into());
                    ui.close();
                }
            });
            None
        }
        Some(Err(error)) => {
            // Like KaTeX, keep the source visible in the error color.
            let color = ui.visuals().error_fg_color;
            ui.label(egui::RichText::new(source).monospace().color(color))
                .on_hover_text(&error);
            Some(error)
        }
        None => {
            ui.monospace(source);
            None
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Delimiter {
    OpenDisplay,
    CloseDisplay,
    OpenInline,
    CloseInline,
}

/// Rewrites `\[ … \]` and `\( … \)`, common in AI answers and pasted LaTeX, as `$$ … $$`
/// and `$ … $`. Fenced code, inline code and existing `$` math stay unchanged. An opening
/// delimiter without its partner in the same paragraph is left alone, and so is an escaped
/// citation such as `\[12\]`.
pub fn normalize_delimiters(markdown: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    if !markdown.contains("\\[") && !markdown.contains("\\(") {
        return Cow::Borrowed(markdown);
    }
    let mut found: Vec<(usize, Delimiter)> = Vec::new();
    let mut breaks: Vec<usize> = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    let mut display = false;
    let mut offset = 0;
    for line in markdown.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if indent <= 3 && (trimmed.starts_with("```") || trimmed.starts_with("~~~")) {
            let mark = trimmed.as_bytes()[0];
            let run = trimmed.bytes().take_while(|byte| *byte == mark).count();
            match fence {
                None => fence = Some((mark, run)),
                Some((open, length))
                    if open == mark && run >= length && trimmed[run..].trim().is_empty() =>
                {
                    fence = None;
                }
                _ => {}
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        if trimmed.trim().is_empty() {
            breaks.push(start);
            continue;
        }
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' if i + 1 < bytes.len() => {
                    let delimiter = match bytes[i + 1] {
                        b'[' => Some(Delimiter::OpenDisplay),
                        b']' => Some(Delimiter::CloseDisplay),
                        b'(' => Some(Delimiter::OpenInline),
                        b')' => Some(Delimiter::CloseInline),
                        _ => None,
                    };
                    if let Some(delimiter) = delimiter
                        && !display
                    {
                        found.push((start + i, delimiter));
                    }
                    // The escaped character can't start anything else.
                    i += 2;
                }
                b'`' => {
                    let run = bytes[i..].iter().take_while(|byte| **byte == b'`').count();
                    let fence = "`".repeat(run);
                    let rest = &line[i + run..];
                    // A code span closes with a run of exactly the same length.
                    let close = rest.match_indices(&fence).find(|(at, _)| {
                        rest.as_bytes().get(at + run) != Some(&b'`')
                            && (*at == 0 || rest.as_bytes()[at - 1] != b'`')
                    });
                    i += run + close.map_or(0, |(at, _)| at + run);
                }
                b'$' if bytes.get(i + 1) == Some(&b'$') => {
                    display = !display;
                    i += 2;
                }
                b'$' if !display => {
                    let close = line[i + 1..]
                        .char_indices()
                        .find(|(at, c)| *c == '$' && !line[i + 1..][..*at].ends_with('\\'));
                    i += 1 + close.map_or(0, |(at, _)| at + 1);
                }
                _ => i += 1,
            }
        }
    }
    let mut pairs = Vec::new();
    let mut i = 0;
    while i < found.len() {
        let (open, delimiter) = found[i];
        let (close_kind, block) = match delimiter {
            Delimiter::OpenDisplay => (Delimiter::CloseDisplay, true),
            Delimiter::OpenInline => (Delimiter::CloseInline, false),
            _ => {
                i += 1;
                continue;
            }
        };
        if let Some(j) = (i + 1..found.len()).find(|&j| found[j].1 == close_kind) {
            let close = found[j].0;
            let inner = &markdown[open + 2..close];
            let paragraph = !breaks.iter().any(|&at| at > open && at < close);
            let citation = inner
                .trim()
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, ',' | '-' | ' '));
            if paragraph && !inner.trim().is_empty() && !citation {
                pairs.push((open, close, block));
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    if pairs.is_empty() {
        return Cow::Borrowed(markdown);
    }
    let mut out = String::with_capacity(markdown.len());
    let mut last = 0;
    for (open, close, block) in pairs {
        out.push_str(&markdown[last..open]);
        let inner = &markdown[open + 2..close];
        if block {
            out.push_str("$$");
            out.push_str(inner);
            out.push_str("$$");
        } else {
            out.push('$');
            out.push_str(inner.trim());
            out.push('$');
        }
        last = close + 2;
    }
    out.push_str(&markdown[last..]);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn latex_delimiters_become_dollar_math() {
        let cases = [
            ("Area \\(A = \\pi r^2\\) here", "Area $A = \\pi r^2$ here"),
            ("Mass \\( m \\) kg", "Mass $m$ kg"),
            ("\\[\nE = mc^2\n\\]\n", "$$\nE = mc^2\n$$\n"),
            // Code, existing math, citations and unpaired brackets stay as written.
            ("```\n\\[x\\]\n```\n", "```\n\\[x\\]\n```\n"),
            ("Use `\\(x\\)` inline", "Use `\\(x\\)` inline"),
            ("$$\na \\\\[2pt] b\n$$", "$$\na \\\\[2pt] b\n$$"),
            ("See \\[12\\] and \\[3, 4\\]", "See \\[12\\] and \\[3, 4\\]"),
            ("\\[ open\n\nlater \\]", "\\[ open\n\nlater \\]"),
        ];
        for (source, expected) in cases {
            assert_eq!(super::normalize_delimiters(source), expected, "{source:?}");
        }
    }

    #[test]
    fn fraction_and_integral_render_as_transparent_pixels() {
        let image = super::render(&super::Formula {
            source: r"\int_0^1 \frac{x^2}{1+x}\, dx".into(),
            display: true,
            color: super::Color32::WHITE,
        })
        .unwrap();
        assert!(image.size[0] > 50 && image.size[1] > 30);
        assert!(image.pixels.iter().any(|p| p.a() > 0));
        assert_eq!(image.pixels[0].a(), 0);
    }

    #[test]
    fn every_latex_template_renders_inline_and_as_a_block() {
        for template in crate::latex::TEMPLATES {
            for display in [false, true] {
                super::render(&super::Formula {
                    source: template.source.into(),
                    display,
                    color: super::Color32::BLACK,
                })
                .unwrap_or_else(|error| panic!("{} failed: {error}", template.name));
            }
        }
    }
}
