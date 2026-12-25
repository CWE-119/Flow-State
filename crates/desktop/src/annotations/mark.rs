//! One mark on a page, and the JSON it is stored as.
//!
//! The web app reads and writes the same documents. Everything it doesn't know, such as an
//! arrow head or a sticky note's paper, is an extra field it keeps and doesn't draw.
use super::ink;
use eframe::egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

/// What the workspace accepts in one layer.
pub const MOST_MARKS: usize = 2_000;
pub const MOST_POINTS: usize = 8_192;
pub const MOST_TEXT: usize = 4_000;
/// Space between a sticky note's edge and its text.
pub const STICKY_PADDING: f32 = 10.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Stroke {
        points: Vec<Pos2>,
        /// How wide the line is at each point, as a share of its width. Empty for an even line.
        pressure: Vec<f32>,
        highlighter: bool,
        /// Corners stay sharp instead of being rounded into a curve.
        straight: bool,
    },
    Line {
        ends: [Pos2; 2],
        arrow: bool,
    },
    Rect(Rect),
    Ellipse {
        center: Pos2,
        radius: Vec2,
    },
    Text {
        at: Pos2,
        text: String,
        size: f32,
        /// Where lines wrap. Without a width only line breaks end a line.
        wrap: Option<f32>,
        /// The colour of a sticky note.
        paper: Option<Color32>,
    },
    /// Written by a newer version. It is kept as it is and left alone.
    Unknown,
}

#[derive(Debug)]
pub struct Mark {
    pub shape: Shape,
    pub color: Color32,
    /// Drawn in the page's text colour, whatever paper is chosen later. `color` is what other
    /// apps show.
    pub page_ink: bool,
    pub width: f32,
    pub opacity: f32,
    pub dash: Dash,
    pub filled: bool,
    pub visible: bool,
    pub locked: bool,
    /// Every field as it was read, so nothing another app wrote is lost.
    rest: Map<String, Value>,
    /// The drawn line and the box around it, worked out once.
    curve: OnceLock<Vec<ink::Point>>,
    around: OnceLock<Rect>,
    /// The size of laid out text, known once it has been drawn.
    pub measured: OnceLock<Vec2>,
}

impl Clone for Mark {
    fn clone(&self) -> Self {
        Self {
            shape: self.shape.clone(),
            rest: self.rest.clone(),
            // A copy is made to be changed, so it works out its own line again.
            curve: OnceLock::new(),
            around: OnceLock::new(),
            measured: OnceLock::new(),
            ..*self
        }
    }
}

impl PartialEq for Mark {
    fn eq(&self, other: &Self) -> bool {
        self.shape == other.shape
            && self.color == other.color
            && self.page_ink == other.page_ink
            && self.width == other.width
            && self.opacity == other.opacity
            && self.dash == other.dash
            && self.filled == other.filled
            && self.visible == other.visible
            && self.locked == other.locked
            && self.rest == other.rest
    }
}

impl Mark {
    pub fn new(shape: Shape, color: Color32, width: f32) -> Self {
        let mut rest = Map::new();
        rest.insert("id".into(), json!(uuid::Uuid::new_v4().to_string()));
        Self {
            opacity: match shape {
                Shape::Stroke {
                    highlighter: true, ..
                } => 0.35,
                _ => 1.,
            },
            shape,
            color,
            page_ink: false,
            width,
            dash: Dash::Solid,
            filled: false,
            visible: true,
            locked: false,
            rest,
            curve: OnceLock::new(),
            around: OnceLock::new(),
            measured: OnceLock::new(),
        }
    }

    /// The same mark under an id of its own.
    pub fn duplicate(&self, offset: Vec2) -> Self {
        let mut copy = self.moved(offset);
        copy.rest
            .insert("id".into(), json!(uuid::Uuid::new_v4().to_string()));
        copy
    }

    pub fn from_json(value: &Value) -> Self {
        let number = |key: &str| finite(value[key].as_f64());
        let color = |key: &str| {
            value[key]
                .as_str()
                .and_then(|hex| Color32::from_hex(hex).ok())
        };
        let points = || -> Vec<Pos2> {
            value["points"]
                .as_array()
                .into_iter()
                .flat_map(|points| points.as_chunks::<2>().0)
                .take(MOST_POINTS)
                .map(|[x, y]| pos2(finite(x.as_f64()), finite(y.as_f64())))
                .collect()
        };
        let at = pos2(number("x"), number("y"));
        let flag = |key: &str| value[key].as_bool().unwrap_or(false);
        let shape = match value["type"].as_str().unwrap_or_default() {
            "stroke" => {
                let points = points();
                let pressure: Vec<f32> = value["pressure"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|share| finite(share.as_f64()).clamp(0.05, 4.))
                    .collect();
                Shape::Stroke {
                    pressure: if pressure.len() == points.len() {
                        pressure
                    } else {
                        Vec::new()
                    },
                    points,
                    highlighter: value["tool"] == "highlighter",
                    straight: flag("straight"),
                }
            }
            "line" => match points().as_slice() {
                [from, to, ..] => Shape::Line {
                    ends: [*from, *to],
                    arrow: flag("arrow"),
                },
                _ => Shape::Unknown,
            },
            "rect" => Shape::Rect(Rect::from_min_size(
                at,
                vec2(number("width").max(0.), number("height").max(0.)),
            )),
            "circle" => Shape::Ellipse {
                center: at,
                radius: vec2(number("radiusX").abs(), number("radiusY").abs()),
            },
            "text" => Shape::Text {
                at,
                text: value["text"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(MOST_TEXT)
                    .collect(),
                size: number("fontSize").clamp(4., 120.),
                wrap: value["wrap"]
                    .as_f64()
                    .map(|wrap| finite(Some(wrap)).clamp(40., 4_000.)),
                paper: color("background"),
            },
            _ => Shape::Unknown,
        };
        Self {
            shape,
            color: color("color").unwrap_or(Color32::RED),
            page_ink: flag("pageInk"),
            width: number("strokeWidth").clamp(0.5, 96.),
            opacity: value["opacity"].as_f64().unwrap_or(1.).clamp(0., 1.) as f32,
            dash: match value["dash"].as_str() {
                Some("dashed") => Dash::Dashed,
                Some("dotted") => Dash::Dotted,
                _ => Dash::Solid,
            },
            filled: flag("filled"),
            visible: value["visible"] != Value::Bool(false),
            locked: flag("locked"),
            rest: value.as_object().cloned().unwrap_or_default(),
            curve: OnceLock::new(),
            around: OnceLock::new(),
            measured: OnceLock::new(),
        }
    }

    pub fn to_json(&self, layer: usize) -> Value {
        let mut value = Value::Object(self.rest.clone());
        if self.shape == Shape::Unknown {
            return value;
        }
        let mut set = |key: &str, new: Value| value[key] = new;
        let flat = |points: &[Pos2]| -> Value {
            points
                .iter()
                .flat_map(|point| [tenth(point.x), tenth(point.y)])
                .collect()
        };
        set("color", json!(hex(self.color)));
        set("layer", json!(layer));
        set("visible", json!(self.visible));
        set("locked", json!(self.locked));
        if !matches!(self.shape, Shape::Text { .. }) {
            set("strokeWidth", tenth(self.width));
        }
        match &self.shape {
            Shape::Stroke {
                points,
                pressure,
                highlighter,
                straight,
            } => {
                set("type", json!("stroke"));
                set(
                    "tool",
                    json!(if *highlighter { "highlighter" } else { "pen" }),
                );
                set("points", flat(points));
                set("opacity", tenth_of_tenth(self.opacity));
                set("straight", json!(straight));
                set(
                    "pressure",
                    pressure
                        .iter()
                        .map(|share| tenth_of_tenth(*share))
                        .collect(),
                );
            }
            Shape::Line { ends, arrow } => {
                set("type", json!("line"));
                set("points", flat(ends));
                set("arrow", json!(arrow));
            }
            Shape::Rect(rect) => {
                set("type", json!("rect"));
                set("x", tenth(rect.min.x));
                set("y", tenth(rect.min.y));
                set("width", tenth(rect.width()));
                set("height", tenth(rect.height()));
            }
            Shape::Ellipse { center, radius } => {
                set("type", json!("circle"));
                set("x", tenth(center.x));
                set("y", tenth(center.y));
                set("radiusX", tenth(radius.x));
                set("radiusY", tenth(radius.y));
            }
            Shape::Text {
                at,
                text,
                size,
                wrap,
                paper,
            } => {
                set("type", json!("text"));
                set("x", tenth(at.x));
                set("y", tenth(at.y));
                set("text", json!(text));
                set("fontSize", tenth(*size));
                set("wrap", wrap.map_or(Value::Null, tenth));
                set(
                    "background",
                    paper.map_or(Value::Null, |own| json!(hex(own))),
                );
            }
            Shape::Unknown => {}
        }
        set(
            "dash",
            match self.dash {
                Dash::Solid => Value::Null,
                Dash::Dashed => json!("dashed"),
                Dash::Dotted => json!("dotted"),
            },
        );
        set("filled", json!(self.filled));
        set("pageInk", json!(self.page_ink));
        // Fields at their default would only make every layer longer.
        if let Some(fields) = value.as_object_mut() {
            fields.retain(|key, value| match key.as_str() {
                "dash" | "wrap" | "background" => !value.is_null(),
                "filled" | "arrow" | "straight" | "pageInk" => *value != Value::Bool(false),
                "pressure" => value.as_array().is_some_and(|shares| !shares.is_empty()),
                _ => true,
            });
        }
        value
    }

    /// The line as drawn, in page units.
    pub fn curve(&self) -> &[ink::Point] {
        self.curve.get_or_init(|| match &self.shape {
            Shape::Stroke {
                points,
                pressure,
                straight,
                ..
            } => ink::curve(points, pressure, *straight),
            _ => Vec::new(),
        })
    }

    /// The box around the mark, without its line width.
    pub fn bounds(&self) -> Rect {
        match &self.shape {
            Shape::Stroke { points, .. } => *self.around.get_or_init(|| around(points)),
            Shape::Line { ends, .. } => around(ends),
            Shape::Rect(rect) => *rect,
            Shape::Ellipse { center, radius } => Rect::from_center_size(*center, *radius * 2.),
            Shape::Text { at, .. } => Rect::from_min_size(*at, self.text_size()),
            Shape::Unknown => Rect::NOTHING,
        }
    }

    fn text_size(&self) -> Vec2 {
        if let Some(size) = self.measured.get() {
            return *size;
        }
        // Good enough until the text has been laid out for the first time.
        let Shape::Text {
            text,
            size,
            wrap,
            paper,
            ..
        } = &self.shape
        else {
            return Vec2::ZERO;
        };
        let padding = if paper.is_some() {
            2. * STICKY_PADDING
        } else {
            0.
        };
        let longest = text
            .lines()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(1) as f32
            * size
            * 0.55;
        let width = wrap.unwrap_or(longest);
        let rows = (longest / width.max(1.)).ceil().max(1.) + text.lines().count() as f32 - 1.;
        vec2(width + padding, rows * size * 1.3 + padding)
    }

    /// How far `point` is from the ink itself; zero inside anything solid.
    pub fn distance(&self, point: Pos2) -> f32 {
        let half = self.width * 0.5;
        let outline = |corners: &[Pos2]| ink::distance(corners, point);
        let far = match &self.shape {
            Shape::Stroke { points, .. } => outline(points),
            Shape::Line { ends, .. } => outline(ends),
            Shape::Rect(rect) if self.filled && rect.contains(point) => 0.,
            Shape::Rect(rect) => outline(&corners(*rect)),
            Shape::Ellipse { center, radius } => {
                let inside = |grow: f32| {
                    let radius = (*radius + Vec2::splat(grow)).max(Vec2::splat(0.1));
                    ((point - *center) / radius).length() <= 1.
                };
                if self.filled && inside(0.) {
                    0.
                } else {
                    outline(&ink::ellipse(*center, *radius))
                }
            }
            Shape::Text { .. } => return self.bounds().distance_to_pos(point),
            Shape::Unknown => return f32::INFINITY,
        };
        (far - half).max(0.)
    }

    /// Points spread over the mark, to tell how much of it a selection covers.
    pub fn samples(&self) -> Vec<Pos2> {
        match &self.shape {
            Shape::Stroke { points, .. } => {
                let step = (points.len() / 48).max(1);
                points.iter().step_by(step).copied().collect()
            }
            Shape::Line {
                ends: [from, to], ..
            } => (0..=8_u8)
                .map(|step| from.lerp(*to, f32::from(step) / 8.))
                .collect(),
            Shape::Ellipse { center, radius } => ink::ellipse(*center, *radius)
                .into_iter()
                .step_by(6)
                .collect(),
            Shape::Rect(_) | Shape::Text { .. } => {
                let ring = corners(self.bounds());
                ring.windows(2)
                    .flat_map(|side| [side[0], side[0].lerp(side[1], 0.5)])
                    .collect()
            }
            Shape::Unknown => Vec::new(),
        }
    }

    pub fn moved(&self, offset: Vec2) -> Self {
        self.fitted(|point| point + offset, Vec2::splat(1.))
    }

    /// The mark with every point put through `place`, which stretches it by `scale`.
    pub fn fitted(&self, place: impl Fn(Pos2) -> Pos2, scale: Vec2) -> Self {
        let mut mark = self.clone();
        let even = (scale.x * scale.y).abs().sqrt();
        match &mut mark.shape {
            Shape::Stroke { points, .. } => {
                for point in points {
                    *point = place(*point);
                }
            }
            Shape::Line { ends, .. } => *ends = ends.map(&place),
            Shape::Rect(rect) => *rect = Rect::from_two_pos(place(rect.min), place(rect.max)),
            Shape::Ellipse { center, radius } => {
                *center = place(*center);
                *radius = (*radius * scale).abs();
            }
            Shape::Text { at, size, wrap, .. } => {
                *at = place(*at);
                if (scale.x - scale.y).abs() < 0.001 {
                    *size = (*size * scale.y.abs()).clamp(4., 120.);
                }
                if let Some(wrap) = wrap {
                    *wrap = (*wrap * scale.x.abs()).clamp(40., 4_000.);
                }
            }
            Shape::Unknown => {}
        }
        if (even - 1.).abs() > 0.001 && !matches!(mark.shape, Shape::Text { .. }) {
            mark.width = (mark.width * even).clamp(0.5, 96.);
        }
        mark
    }

    /// What is left after rubbing along `path`: `None` when the eraser missed, otherwise the
    /// pieces that remain. Only strokes break into pieces; `whole` removes them in one go too.
    pub fn erased(&self, path: &[Pos2], radius: f32, whole: bool) -> Option<Vec<Self>> {
        if self.locked || !self.visible || self.shape == Shape::Unknown {
            return None;
        }
        let reach = radius + self.width * 0.5;
        if !around(path)
            .expand(reach + 1.)
            .intersects(self.bounds().expand(0.5))
        {
            return None;
        }
        if let Shape::Stroke {
            points,
            pressure,
            highlighter,
            straight,
        } = &self.shape
            && !whole
        {
            let pieces = ink::cut(points, pressure, path, reach)?;
            return Some(
                pieces
                    .into_iter()
                    .map(|(points, pressure)| {
                        let mut piece = self.clone();
                        piece.shape = Shape::Stroke {
                            points,
                            pressure,
                            highlighter: *highlighter,
                            straight: *straight,
                        };
                        piece
                            .rest
                            .insert("id".into(), json!(uuid::Uuid::new_v4().to_string()));
                        piece
                    })
                    .collect(),
            );
        }
        // Rub in small steps, so a fast stroke of the eraser doesn't jump over a thin line.
        let touched = ink::walk(path, radius.max(1.) * 0.5)
            .iter()
            .any(|point| self.distance(*point) <= radius);
        touched.then(Vec::new)
    }

    pub fn is_ink(&self) -> bool {
        matches!(
            self.shape,
            Shape::Stroke {
                highlighter: false,
                ..
            }
        )
    }
}

fn finite(value: Option<f64>) -> f32 {
    value.unwrap_or(0.).clamp(-50_000., 50_000.) as f32
}

/// A coordinate to a tenth of a point, which keeps long strokes short on disk.
pub fn tenth(value: f32) -> Value {
    json!((f64::from(value) * 10.).round() / 10.)
}

fn tenth_of_tenth(value: f32) -> Value {
    json!((f64::from(value) * 100.).round() / 100.)
}

fn hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

pub fn around(points: &[Pos2]) -> Rect {
    points.iter().fold(Rect::NOTHING, |mut rect, point| {
        rect.extend_with(*point);
        rect
    })
}

/// The outline of `rect`, closed.
pub fn corners(rect: Rect) -> [Pos2; 5] {
    [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_from_the_web_app_comes_back_unchanged() {
        let web = json!([
            {"id":"a","type":"stroke","tool":"pen","points":[1.0,2.0,30.5,4.0],"color":"#ef4444",
             "strokeWidth":3.0,"opacity":1.0,"visible":true,"locked":false,"layer":0,"createdAt":"2025"},
            {"id":"b","type":"line","points":[0.0,0.0,10.0,10.0],"color":"#112233",
             "strokeWidth":2.0,"visible":true,"locked":true,"layer":1},
            {"id":"c","type":"rect","x":1.0,"y":2.0,"width":30.0,"height":40.0,"color":"#445566",
             "strokeWidth":2.0,"visible":false,"locked":false,"layer":2},
            {"id":"d","type":"circle","x":5.0,"y":6.0,"radiusX":7.0,"radiusY":8.0,"color":"#778899",
             "strokeWidth":1.0,"visible":true,"locked":false,"layer":3},
            {"id":"e","type":"text","x":5.0,"y":6.0,"text":"Hi","fontSize":16.0,"color":"#000000",
             "visible":true,"locked":false,"layer":4},
            {"id":"f","type":"hologram","depth":4,"layer":9}
        ]);
        for (layer, mark) in web.as_array().unwrap().iter().enumerate() {
            assert_eq!(&Mark::from_json(mark).to_json(layer), mark);
        }
    }

    #[test]
    fn everything_the_app_draws_survives_a_save() {
        let mut arrow = Mark::new(
            Shape::Line {
                ends: [pos2(1., 2.), pos2(30., 40.)],
                arrow: true,
            },
            Color32::from_rgb(1, 2, 3),
            2.5,
        );
        arrow.dash = Dash::Dotted;
        arrow.page_ink = true;
        let mut plate = Mark::new(
            Shape::Rect(Rect::from_min_max(pos2(-4., 5.), pos2(60., 70.))),
            Color32::BLACK,
            1.,
        );
        plate.filled = true;
        let sticky = Mark::new(
            Shape::Text {
                at: pos2(4., 5.),
                text: "Ask about this\nπ ≈ 3".into(),
                size: 15.,
                wrap: Some(180.),
                paper: Some(Color32::from_rgb(255, 241, 168)),
            },
            Color32::BLACK,
            1.,
        );
        let ink = Mark::new(
            Shape::Stroke {
                points: vec![pos2(0., 0.), pos2(5., 5.), pos2(9., 1.)],
                pressure: vec![0.5, 1., 0.75],
                highlighter: false,
                straight: true,
            },
            Color32::BLUE,
            4.,
        );
        for mark in [arrow, plate, sticky, ink] {
            let again = Mark::from_json(&mark.to_json(0));
            assert_eq!(again.shape, mark.shape);
            assert_eq!(
                (again.dash, again.filled, again.color, again.page_ink),
                (mark.dash, mark.filled, mark.color, mark.page_ink)
            );
            // Reading and writing again changes nothing any more.
            assert_eq!(again.to_json(0), mark.to_json(0));
        }
    }

    #[test]
    fn damaged_marks_never_panic() {
        for value in [
            json!(null),
            json!([]),
            json!({"type":"line","points":[1]}),
            json!({"type":"stroke","points":["a", null, 1e300, -1e300],"strokeWidth":"wide"}),
            json!({"type":"stroke","points":[1,2,3,4],"pressure":[1]}),
            json!({"type":"text","fontSize":-3}),
        ] {
            let mark = Mark::from_json(&value);
            let _ = mark.to_json(0);
            let _ = (mark.bounds(), mark.samples(), mark.curve().len());
            assert!(mark.distance(pos2(1., 1.)) >= 0.);
        }
    }

    #[test]
    fn the_eraser_cuts_strokes_and_removes_shapes() {
        let points = (0..=100_u8).map(|x| pos2(f32::from(x), 0.)).collect();
        let stroke = Mark::new(
            Shape::Stroke {
                points,
                pressure: Vec::new(),
                highlighter: false,
                straight: false,
            },
            Color32::BLACK,
            2.,
        );
        let through = [pos2(50., -20.), pos2(50., 20.)];
        let pieces = stroke.erased(&through, 5., false).unwrap();
        assert_eq!(pieces.len(), 2);
        assert!((pieces[0].bounds().right() - 44.).abs() < 1.5);
        assert!((pieces[1].bounds().left() - 56.).abs() < 1.5);
        assert_eq!(stroke.erased(&through, 5., true).unwrap().len(), 0);
        assert!(stroke.erased(&[pos2(50., 30.)], 5., false).is_none());

        // A quick swipe crosses an outline even when no sample lands on it.
        let frame = Mark::new(
            Shape::Rect(Rect::from_min_max(pos2(0., 0.), pos2(100., 100.))),
            Color32::BLACK,
            1.,
        );
        assert!(frame.erased(&[pos2(50., 50.)], 5., false).is_none());
        assert!(
            frame
                .erased(&[pos2(-200., 50.), pos2(50., 50.)], 5., false)
                .is_some()
        );
        let mut locked = frame.clone();
        locked.locked = true;
        assert!(locked.erased(&[pos2(0., 50.)], 5., true).is_none());
    }

    #[test]
    fn text_scales_only_when_stretched_evenly() {
        let text = Mark::new(
            Shape::Text {
                at: pos2(10., 10.),
                text: "abc".into(),
                size: 20.,
                wrap: None,
                paper: None,
            },
            Color32::BLACK,
            1.,
        );
        let size = |mark: &Mark| match mark.shape {
            Shape::Text { size, .. } => size,
            _ => 0.,
        };
        assert_eq!(size(&text.fitted(|p| p, vec2(2., 2.))), 40.);
        assert_eq!(size(&text.fitted(|p| p, vec2(2., 1.))), 20.);
    }
}
