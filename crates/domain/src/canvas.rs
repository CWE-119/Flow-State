//! Portable native boards and explicit conversion of legacy React canvas records.
use crate::{Board, Stroke};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

pub const MAX_BOARD_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_POINTS: usize = 100_000;
pub const MAX_NODES: usize = 10_000;
pub const MAX_COORDINATE: f32 = 100_000.;

pub enum InkSegment {
    Line([f32; 2]),
    Quad([f32; 2], [f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
}

impl Stroke {
    /// Open spline with chord-length-weighted control points and the React board's 0.5 tension.
    pub fn segments(&self) -> impl Iterator<Item = InkSegment> + '_ {
        let interior = self.points.windows(3).filter_map(|points| {
            let [a, b, c] = <[[f32; 2]; 3]>::try_from(points).ok()?;
            let left = (a[0] - b[0]).hypot(a[1] - b[1]);
            let right = (c[0] - b[0]).hypot(c[1] - b[1]);
            let span = left + right;
            if span == 0. {
                return None;
            }
            let tangent = [(c[0] - a[0]) * 0.5 / span, (c[1] - a[1]) * 0.5 / span];
            let before = [b[0] - tangent[0] * left, b[1] - tangent[1] * left];
            let after = [b[0] + tangent[0] * right, b[1] + tangent[1] * right];
            Some([before, b, after])
        });
        let mut prior = None;
        let last = self
            .points
            .last()
            .copied()
            .filter(|_| self.points.len() > 1);
        interior
            .map(Some)
            .chain(std::iter::once(None))
            .filter_map(move |node| match node {
                Some([before, point, after]) => Some(match prior.replace(after) {
                    Some(previous) => InkSegment::Cubic(previous, before, point),
                    None => InkSegment::Quad(before, point),
                }),
                None => last.map(|point| match prior {
                    Some(previous) => InkSegment::Quad(previous, point),
                    None => InkSegment::Line(point),
                }),
            })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CanvasObject {
    pub id: String,
    pub position: [f32; 2],
    #[serde(default)]
    pub rotation: f32,
    pub kind: CanvasObjectKind,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CanvasObjectKind {
    Text {
        text: String,
        size: f32,
        color: [u8; 3],
    },
    Image {
        source: String,
        size: [f32; 2],
    },
}

impl Board {
    /// Import legacy arrays as a native board without discarding their original records.
    /// Callers should save imported boards as a copy, leaving the original drawing untouched.
    pub fn parse(source: &str) -> Result<Self> {
        ensure!(source.len() <= MAX_BOARD_BYTES, "Board exceeds 16 MiB");
        let value: Value = serde_json::from_str(source).context("Invalid board JSON")?;
        let board = if let Some(nodes) = value.as_array() {
            ensure!(nodes.len() <= MAX_NODES, "Board has too many objects");
            let mut board = Self {
                format: "focusflow-board-v2".into(),
                ..Default::default()
            };
            let mut legacy_ids = HashSet::new();
            for node in nodes {
                let id = string(node, "id")?.to_owned();
                ensure!(
                    !id.is_empty() && id.len() <= 256 && legacy_ids.insert(id.clone()),
                    "Missing or duplicate legacy object ID"
                );
                match string(node, "type")? {
                    "path" => {
                        let points = node["points"]
                            .as_array()
                            .context("Legacy path needs a point array")?;
                        ensure!(
                            points.len() % 2 == 0 && points.len() <= MAX_POINTS * 2,
                            "Legacy path has invalid point pairs"
                        );
                        let points = points
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|p| Ok([number_value(&p[0])?, number_value(&p[1])?]))
                            .collect::<Result<Vec<_>>>()?;
                        // React CanvasStage ignores path x/y and paints its sampled points directly.
                        board.strokes.push(Stroke {
                            points,
                            color: color(string(node, "stroke")?)?,
                            width: number(node, "strokeWidth")?,
                            erase: node
                                .get("isEraser")
                                .map(|v| v.as_bool().context("Invalid legacy eraser flag"))
                                .transpose()?
                                .unwrap_or(false),
                        });
                    }
                    "text" => board.objects.push(CanvasObject {
                        id,
                        position: position(node)?,
                        rotation: rotation(node)?,
                        kind: CanvasObjectKind::Text {
                            text: string(node, "text")?.into(),
                            size: number(node, "fontSize")?,
                            color: color(string(node, "fill")?)?,
                        },
                    }),
                    "image" => board.objects.push(CanvasObject {
                        id,
                        position: position(node)?,
                        rotation: rotation(node)?,
                        kind: CanvasObjectKind::Image {
                            source: string(node, "src")?.into(),
                            size: [number(node, "width")?, number(node, "height")?],
                        },
                    }),
                    kind => bail!(
                        "Unsupported legacy object type '{kind}'; the original drawing has not been changed"
                    ),
                }
            }
            // Match the original renderer: paths, erasers, images, then text.
            board.strokes.sort_by_key(|stroke| stroke.erase);
            board
                .objects
                .sort_by_key(|object| matches!(object.kind, CanvasObjectKind::Text { .. }));
            board.legacy_source = Some(value);
            board
        } else {
            serde_json::from_value(value).context("Invalid native board structure")?
        };
        board.validate()?;
        Ok(board)
    }
    pub fn is_legacy_import(&self) -> bool {
        self.legacy_source.is_some()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(
                self.format.as_str(),
                "focusflow-board-v1" | "focusflow-board-v2"
            ),
            "Unsupported board format"
        );
        ensure!(
            self.strokes.len().saturating_add(self.objects.len()) <= MAX_NODES,
            "Board has too many objects"
        );
        ensure!(
            self.strokes.iter().map(|s| s.points.len()).sum::<usize>() <= MAX_POINTS,
            "Board has too many points"
        );
        for stroke in &self.strokes {
            ensure!(
                stroke.width.is_finite() && (0.1..=100.).contains(&stroke.width),
                "Invalid pen width"
            );
            ensure!(
                stroke.points.iter().flatten().all(|p| coordinate(*p)),
                "Invalid stroke position"
            );
        }
        let mut ids = HashSet::new();
        for object in &self.objects {
            ensure!(
                !object.id.is_empty() && object.id.len() <= 256 && ids.insert(&object.id),
                "Missing or duplicate object ID"
            );
            ensure!(
                object.position.into_iter().all(coordinate),
                "Invalid object position"
            );
            ensure!(
                object.rotation.is_finite() && object.rotation.abs() <= 1_000_000.,
                "Invalid object rotation"
            );
            match &object.kind {
                CanvasObjectKind::Text { text, size, .. } => {
                    ensure!(text.len() <= 16_384, "Text object exceeds 16 KiB");
                    ensure!(
                        size.is_finite() && (1.0..=512.0).contains(size),
                        "Invalid text size"
                    );
                }
                CanvasObjectKind::Image { source, size } => {
                    ensure!(
                        !source.is_empty() && source.len() <= MAX_BOARD_BYTES,
                        "Invalid image source"
                    );
                    ensure!(
                        size.iter()
                            .all(|s| s.is_finite() && (0.1..=100_000.).contains(s)),
                        "Invalid image size"
                    );
                }
            }
        }
        ensure!(
            serde_json::to_vec(self)?.len() <= MAX_BOARD_BYTES,
            "Board including retained legacy data exceeds 16 MiB"
        );
        Ok(())
    }
}
fn coordinate(value: f32) -> bool {
    value.is_finite() && value.abs() <= MAX_COORDINATE
}
fn string<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value[field]
        .as_str()
        .with_context(|| format!("Legacy object needs '{field}'"))
}
fn number_value(value: &Value) -> Result<f32> {
    let n = value.as_f64().context("Expected a finite number")? as f32;
    ensure!(n.is_finite(), "Expected a finite number");
    Ok(n)
}
fn number(value: &Value, field: &str) -> Result<f32> {
    number_value(&value[field]).with_context(|| format!("Invalid legacy '{field}'"))
}
fn position(value: &Value) -> Result<[f32; 2]> {
    Ok([number(value, "x")?, number(value, "y")?])
}
fn rotation(value: &Value) -> Result<f32> {
    value
        .get("rotation")
        .map(number_value)
        .transpose()
        .map(|v| v.unwrap_or(0.))
}
fn color(value: &str) -> Result<[u8; 3]> {
    let raw = value
        .strip_prefix('#')
        .context("Use hexadecimal canvas colors")?;
    let expanded = if raw.len() == 3 {
        raw.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        raw.to_owned()
    };
    ensure!(
        expanded.len() == 6 && expanded.is_ascii(),
        "Invalid canvas color"
    );
    Ok([
        u8::from_str_radix(&expanded[0..2], 16)?,
        u8::from_str_radix(&expanded[2..4], 16)?,
        u8::from_str_radix(&expanded[4..6], 16)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn legacy_import_preserves_source_and_render_order() {
        let source = json!([
            {"id":"t","type":"text","x":12,"y":20,"text":"λ research","fontSize":20,"fill":"#abc","rotation":35,"futureField":{"retain":true}},
            {"id":"e","type":"path","x":99,"y":88,"points":[1,2,3,4],"stroke":"#000000","strokeWidth":10,"isEraser":true},
            {"id":"p","type":"path","x":0,"y":0,"points":[10,20,30,40],"stroke":"#ff0011","strokeWidth":3},
            {"id":"i","type":"image","x":40,"y":50,"width":200,"height":100,"src":"data:image/png;base64,YQ==","rotation":90}
        ]);
        let board = Board::parse(&source.to_string()).unwrap();
        assert_eq!(board.legacy_source.as_ref(), Some(&source));
        assert!(!board.strokes[0].erase);
        assert!(board.strokes[1].erase);
        assert_eq!(board.strokes[1].points[0], [1., 2.]);
        assert!(matches!(
            board.objects[0].kind,
            CanvasObjectKind::Image { .. }
        ));
        assert!(
            matches!(&board.objects[1].kind,CanvasObjectKind::Text{text,color,..} if text=="λ research" && color==&[170,187,204])
        );
        assert_eq!(
            Board::parse(&serde_json::to_string(&board).unwrap()).unwrap(),
            board
        );
    }
    #[test]
    fn old_native_boards_still_open() {
        let board=Board::parse(r#"{"format":"focusflow-board-v1","strokes":[{"points":[[0,0],[10,10]],"color":[1,2,3],"width":2}]}"#).unwrap();
        assert!(!board.strokes[0].erase);
        assert!(board.objects.is_empty());
    }
    #[test]
    fn invalid_and_unknown_objects_are_rejected_without_partial_import() {
        assert!(Board::parse(r#"[{"id":"x","type":"future"}]"#).is_err());
        assert!(
            Board::parse(
                r##"[{"id":"x","type":"path","points":[1,2,3],"stroke":"#000","strokeWidth":2}]"##
            )
            .is_err()
        );
        assert!(Board::parse(r#"{"format":"focusflow-board-v3","strokes":[]}"#).is_err());
        let mut board = Board {
            format: "focusflow-board-v2".into(),
            strokes: vec![Stroke {
                width: 2.,
                points: vec![[f32::INFINITY, 0.]],
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(board.validate().is_err());
        board.strokes[0].points = vec![[0., 0.]; MAX_POINTS + 1];
        assert!(board.validate().is_err());
    }
}

impl Board {
    /// Portable SVG containing embedded images only. Erasers affect preceding ink, not later ink or objects.
    pub fn svg(&self) -> Result<String> {
        self.validate()?;
        let mut bounds = [0.0_f32, 0.0_f32, 1.0_f32, 1.0_f32];
        let mut include = |x: f32, y: f32| {
            bounds[0] = bounds[0].min(x);
            bounds[1] = bounds[1].min(y);
            bounds[2] = bounds[2].max(x);
            bounds[3] = bounds[3].max(y);
        };
        for stroke in &self.strokes {
            let mut include_ink = |[x, y]: [f32; 2]| {
                include(x - stroke.width, y - stroke.width);
                include(x + stroke.width, y + stroke.width);
            };
            if let Some(start) = stroke.points.first() {
                include_ink(*start);
            }
            for segment in stroke.segments() {
                match segment {
                    InkSegment::Line(end) => include_ink(end),
                    InkSegment::Quad(control, end) => {
                        [control, end].into_iter().for_each(&mut include_ink)
                    }
                    InkSegment::Cubic(a, b, end) => {
                        [a, b, end].into_iter().for_each(&mut include_ink)
                    }
                }
            }
        }
        for object in &self.objects {
            let size = match &object.kind {
                CanvasObjectKind::Text { text, size, .. } => [
                    text.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f32 * size * 0.7,
                    text.lines().count().max(1) as f32 * size * 1.3,
                ],
                CanvasObjectKind::Image { source, size } => {
                    ensure!(
                        [
                            "data:image/png;base64,",
                            "data:image/jpeg;base64,",
                            "data:image/jpg;base64,",
                            "data:image/webp;base64,"
                        ]
                        .iter()
                        .any(|prefix| source.starts_with(prefix)),
                        "SVG export needs embedded PNG/JPEG/WebP images. Replace external or unsupported image sources first."
                    );
                    *size
                }
            };
            let (sin, cos) = object.rotation.to_radians().sin_cos();
            for [x, y] in [[0., 0.], [size[0], 0.], [0., size[1]], size] {
                include(
                    object.position[0] + x * cos - y * sin,
                    object.position[1] + x * sin + y * cos,
                );
            }
        }
        let [left, top, right, bottom] = bounds;
        let (left, top, width, height) = (
            left - 16.,
            top - 16.,
            right - left + 32.,
            bottom - top + 32.,
        );
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{left} {top} {width} {height}\" width=\"{width}\" height=\"{height}\"><defs>"
        );
        let erasers: Vec<_> = self
            .strokes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.erase)
            .collect();
        for (index, stroke) in &erasers {
            out.push_str(&format!("<mask id=\"erase{index}\" maskUnits=\"userSpaceOnUse\" x=\"{left}\" y=\"{top}\" width=\"{width}\" height=\"{height}\" style=\"mask-type:luminance\"><rect x=\"{left}\" y=\"{top}\" width=\"{width}\" height=\"{height}\" fill=\"white\"/>{}</mask>", stroke_svg(stroke,"black")));
        }
        out.push_str("</defs>");
        // Nest masks in reverse so each eraser closes the group containing only the ink before it.
        for (index, _) in erasers.iter().rev() {
            out.push_str(&format!("<g mask=\"url(#erase{index})\">"));
        }
        for stroke in &self.strokes {
            if stroke.erase {
                out.push_str("</g>");
            } else {
                out.push_str(&stroke_svg(stroke, &hex(stroke.color)));
            }
        }
        for object in &self.objects {
            out.push_str(&format!(
                "<g transform=\"translate({} {}) rotate({})\">",
                object.position[0], object.position[1], object.rotation
            ));
            match &object.kind {
                CanvasObjectKind::Text { text, size, color } => {
                    out.push_str(&format!("<text font-family=\"sans-serif\" font-size=\"{size}\" fill=\"{}\" xml:space=\"preserve\">",hex(*color)));
                    for (line, text) in text.split('\n').enumerate() {
                        out.push_str(&format!(
                            "<tspan x=\"0\" y=\"{}\">{}</tspan>",
                            (line as f32 * 1.3 + 1.) * size,
                            crate::diagrams::escape_xml(text)
                        ));
                    }
                    out.push_str("</text>");
                }
                CanvasObjectKind::Image { source, size } => out.push_str(&format!(
                    "<image width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"{}\"/>",
                    size[0],
                    size[1],
                    crate::diagrams::escape_xml(source)
                )),
            }
            out.push_str("</g>");
        }
        out.push_str("</svg>");
        ensure!(out.len() <= MAX_BOARD_BYTES, "SVG export exceeds 16 MiB");
        Ok(out)
    }
}
fn hex(color: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}
fn stroke_svg(stroke: &Stroke, color: &str) -> String {
    use std::fmt::Write;
    let Some(&[x, y]) = stroke.points.first() else {
        return String::new();
    };
    if stroke.points.len() == 1 {
        return format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{color}\"/>",
            stroke.points[0][0],
            stroke.points[0][1],
            stroke.width / 2.
        );
    }
    let mut path = format!("M{x} {y}");
    for segment in stroke.segments() {
        let _ = match segment {
            InkSegment::Line([x, y]) => write!(path, "L{x} {y}"),
            InkSegment::Quad([a, b], [x, y]) => write!(path, "Q{a} {b} {x} {y}"),
            InkSegment::Cubic([a, b], [c, d], [x, y]) => write!(path, "C{a} {b} {c} {d} {x} {y}"),
        };
    }
    format!(
        "<path d=\"{path}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
        stroke.width
    )
}

#[cfg(test)]
mod export_tests {
    use super::*;
    #[test]
    fn board_smooths_ink_with_react_tension_and_stays_finite_for_duplicate_points() {
        let stroke = Stroke {
            points: vec![[0., 0.], [10., 10.], [20., 0.]],
            width: 2.,
            ..Default::default()
        };
        assert!(stroke_svg(&stroke, "black").contains("M0 0Q5 10 10 10Q15 10 20 0"));
        assert!(
            stroke_svg(
                &Stroke {
                    points: vec![[1., 1.]; 4],
                    ..stroke
                },
                "black"
            )
            .contains("M1 1L1 1")
        );
    }
    #[test]
    fn svg_erasers_preserve_future_ink_and_escape_text() {
        let stroke = Stroke {
            points: vec![[1., 2.], [3., 4.]],
            width: 2.,
            ..Default::default()
        };
        let board = Board {
            format: "focusflow-board-v2".into(),
            strokes: vec![
                stroke.clone(),
                Stroke {
                    erase: true,
                    ..stroke.clone()
                },
                Stroke {
                    color: [255, 0, 0],
                    ..stroke
                },
            ],
            objects: vec![CanvasObject {
                id: "text".into(),
                position: [10., 20.],
                rotation: 45.,
                kind: CanvasObjectKind::Text {
                    text: "<script>&\n  Keep spaces".into(),
                    size: 20.,
                    color: [0, 0, 0],
                },
            }],
            ..Default::default()
        };
        let svg = board.svg().unwrap();
        assert!(svg.contains("mask=\"url(#erase1)\""));
        assert!(svg.contains("</g><path"));
        assert!(svg.contains("&lt;script&gt;&amp;"));
        assert!(svg.contains("  Keep spaces"));
        assert!(svg.contains("rotate(45)"));
    }
    #[test]
    fn svg_never_loads_external_or_active_image_content() {
        let board = Board {
            format: "focusflow-board-v2".into(),
            objects: vec![CanvasObject {
                id: "image".into(),
                position: [0., 0.],
                rotation: 0.,
                kind: CanvasObjectKind::Image {
                    source: "https://example.com/private.png".into(),
                    size: [10., 10.],
                },
            }],
            ..Default::default()
        };
        assert!(board.svg().is_err());
    }
}
