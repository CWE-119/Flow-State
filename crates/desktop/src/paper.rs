//! The paper behind a note: its colour, the pattern printed on it and its grain.
//!
//! Paper fills the whole Preview and scrolls with the text. Ink, links and borders are picked
//! for contrast, so every colour stays readable under every app theme.
use crate::{note_style::NoteStyle, theme};
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pattern {
    #[default]
    Plain,
    Lined,
    Grid,
    Dots,
    Seyes,
    Cornell,
    Crosses,
    Graph,
    Millimetre,
    SemiLog,
    Isometric,
    IsoDots,
    Hex,
    Staff,
}

/// Every pattern with its name, the key it is saved under and what it is good for.
pub const PATTERNS: [(Pattern, &str, &str, &str); 14] = [
    (Pattern::Plain, "Plain", "plain", "No lines"),
    (Pattern::Lined, "Lined", "lined", "Ruled lines"),
    (Pattern::Grid, "Grid", "grid", "Squares"),
    (Pattern::Dots, "Dots", "dots", "A dot at every corner"),
    (
        Pattern::Seyes,
        "Seyès",
        "seyes",
        "French ruling with fine lines for handwriting",
    ),
    (
        Pattern::Cornell,
        "Cornell",
        "cornell",
        "Lines with a cue column; [!side] notes sit in it",
    ),
    (
        Pattern::Crosses,
        "Crosses",
        "crosses",
        "Small crosses for sketching",
    ),
    (
        Pattern::Graph,
        "Graph",
        "graph",
        "Fine squares, every fifth line stronger",
    ),
    (
        Pattern::Millimetre,
        "Millimetre",
        "millimetre",
        "Drafting paper in tens",
    ),
    (
        Pattern::SemiLog,
        "Semi-log",
        "semilog",
        "Decades across, for Bode plots",
    ),
    (
        Pattern::Isometric,
        "Isometric",
        "isometric",
        "Triangles for drawing solids",
    ),
    (
        Pattern::IsoDots,
        "Iso dots",
        "iso-dots",
        "Isometric corners without the lines",
    ),
    (
        Pattern::Hex,
        "Hexagons",
        "hex",
        "For organic chemistry and maps",
    ),
    (Pattern::Staff, "Staves", "staff", "Five lines for music"),
];

/// Paper colours. The first one is whatever the app theme uses.
pub const SHEETS: [(&str, Option<[u8; 3]>); 20] = [
    ("Theme", None),
    ("White", Some([255, 255, 255])),
    ("Ivory", Some([251, 248, 239])),
    ("Cream", Some([247, 240, 221])),
    ("Sand", Some([239, 227, 200])),
    ("Kraft", Some([216, 191, 152])),
    ("Legal yellow", Some([251, 243, 185])),
    ("Peach", Some([251, 233, 218])),
    ("Rose", Some([249, 231, 230])),
    ("Lavender", Some([236, 232, 246])),
    ("Sky", Some([227, 238, 248])),
    ("Mint", Some([226, 241, 234])),
    ("Sage", Some([230, 238, 223])),
    ("Stone", Some([232, 231, 227])),
    ("Slate", Some([42, 47, 54])),
    ("Night", Some([21, 23, 28])),
    ("Blueprint", Some([29, 63, 115])),
    ("Chalkboard", Some([37, 66, 58])),
    ("Cocoa", Some([46, 36, 32])),
    ("Plum", Some([45, 34, 53])),
];

/// Colours for the printed lines. Automatic mixes them from the ink.
pub const LINES: [(&str, Option<[u8; 3]>); 7] = [
    ("Automatic", None),
    ("Blue", Some([58, 124, 204])),
    ("Teal", Some([38, 150, 150])),
    ("Green", Some([70, 150, 84])),
    ("Orange", Some([226, 122, 52])),
    ("Red", Some([212, 74, 74])),
    ("Violet", Some([134, 104, 206])),
];

pub const SPACING: std::ops::RangeInclusive<f32> = 14.0..=48.;
const RED: Color32 = Color32::from_rgb(208, 62, 62);

pub fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Pattern {
    pub fn from_key(key: &str) -> Self {
        PATTERNS
            .iter()
            .find(|(_, _, name, _)| *name == key)
            .map(|(pattern, ..)| *pattern)
            .unwrap_or_default()
    }

    pub fn key(self) -> &'static str {
        PATTERNS
            .iter()
            .find(|(pattern, ..)| *pattern == self)
            .map_or("plain", |(_, _, key, _)| key)
    }

    /// The lines that fall inside `view`, measured from `origin`.
    fn print(self, press: &mut Press, spacing: f32) {
        let (strong, faint) = (press.strong, press.faint);
        match self {
            Self::Plain => {}
            Self::Lined => press.rows(spacing, |_| strong),
            Self::Cornell => press.rows(spacing * 1.2, |_| strong),
            Self::Grid => {
                press.rows(spacing, |_| strong);
                press.columns(spacing, |_| strong);
            }
            Self::Dots => press.lattice(spacing, spacing, 0., |press, at| press.dot(at)),
            Self::Crosses => press.lattice(spacing * 1.4, spacing * 1.4, 0., Press::cross),
            Self::Seyes => {
                let fine = spacing * 0.45;
                press.rows(fine, |row| if row % 4 == 0 { strong } else { faint });
                press.columns(fine * 4., |_| strong);
            }
            Self::Graph => {
                let shade = |line: i32| if line % 5 == 0 { strong } else { faint };
                press.columns(spacing * 0.6, shade);
                press.rows(spacing * 0.6, shade);
            }
            Self::Millimetre => {
                let middle = theme::surface(faint, strong, 0.5);
                let shade = |line: i32| match line % 10 {
                    0 => strong,
                    5 | -5 => middle,
                    _ => faint,
                };
                press.columns(spacing * 0.26, shade);
                press.rows(spacing * 0.26, shade);
            }
            Self::SemiLog => {
                press.rows(spacing, |row| if row % 5 == 0 { strong } else { faint });
                let decade = spacing * 9.;
                for (_, left) in steps(press.view.x_range(), press.origin.x, decade, 1) {
                    for tick in 1..10_u8 {
                        let x = left + decade * f32::from(tick).log10();
                        press.column(x, if tick == 1 { strong } else { faint });
                    }
                }
            }
            Self::Isometric => {
                let side = spacing * 1.25;
                press.columns(side * SIN_60, |_| faint);
                press.slanted(side, TAN_30, strong);
                press.slanted(side, -TAN_30, strong);
            }
            Self::IsoDots => {
                let side = spacing * 1.15;
                press.lattice(side * SIN_60, side, 0.5, |press, at| press.dot(at));
            }
            Self::Hex => press.hexagons(spacing * 0.75, strong),
            Self::Staff => {
                let gap = spacing * 0.42;
                for (_, top) in steps(press.view.y_range(), press.origin.y, spacing * 3.8, 1) {
                    for line in 0..5_u8 {
                        press.row(top + gap * f32::from(line), strong);
                    }
                }
            }
        }
    }
}

const SIN_60: f32 = 0.866_025_4;
const TAN_30: f32 = 0.577_350_3;

/// Multiples of `step` counted from `origin` that fall in `range`, with `spare` extra ones on
/// either side for shapes wider than a line.
fn steps(
    range: egui::Rangef,
    origin: f32,
    step: f32,
    spare: i32,
) -> impl Iterator<Item = (i32, f32)> {
    const MOST: usize = 2_000;
    let first = ((range.min - origin) / step).ceil() as i32 - spare;
    let last = ((range.max - origin) / step).floor() as i32 + spare;
    (first..=last)
        .take(MOST)
        .map(move |line| (line, origin + line as f32 * step))
}

/// Collects a pattern as pixel-aligned quads, so hundreds of lines stay sharp and cheap.
struct Press {
    view: Rect,
    origin: Pos2,
    strong: Color32,
    faint: Color32,
    /// Physical pixels per point.
    scale: f32,
    /// One line's width in points.
    hair: f32,
    mesh: Mesh,
    shapes: Vec<Shape>,
}

impl Press {
    fn snap(&self, value: f32) -> f32 {
        (value * self.scale).round() / self.scale
    }

    fn row(&mut self, y: f32, color: Color32) {
        let y = self.snap(y);
        let line = Rect::from_min_max(
            pos2(self.view.left(), y),
            pos2(self.view.right(), y + self.hair),
        );
        self.mesh.add_colored_rect(line, color);
    }

    fn column(&mut self, x: f32, color: Color32) {
        let x = self.snap(x);
        if self.view.x_range().contains(x) {
            let line = Rect::from_min_max(
                pos2(x, self.view.top()),
                pos2(x + self.hair, self.view.bottom()),
            );
            self.mesh.add_colored_rect(line, color);
        }
    }

    fn rows(&mut self, step: f32, color: impl Fn(i32) -> Color32) {
        for (line, y) in steps(self.view.y_range(), self.origin.y, step, 0) {
            self.row(y, color(line));
        }
    }

    fn columns(&mut self, step: f32, color: impl Fn(i32) -> Color32) {
        for (line, x) in steps(self.view.x_range(), self.origin.x, step, 0) {
            self.column(x, color(line));
        }
    }

    /// Calls `mark` at every point of a lattice; odd columns are moved down by `stagger` steps.
    fn lattice(&mut self, wide: f32, high: f32, stagger: f32, mark: impl Fn(&mut Self, Pos2)) {
        for (column, x) in steps(self.view.x_range(), self.origin.x, wide, 0) {
            let shift = if column % 2 == 0 { 0. } else { high * stagger };
            for (_, y) in steps(self.view.y_range(), self.origin.y + shift, high, 0) {
                mark(self, pos2(x, y));
            }
        }
    }

    fn dot(&mut self, at: Pos2) {
        let at = pos2(self.snap(at.x), self.snap(at.y));
        let color = self.strong;
        if self.scale < 1.5 {
            self.mesh
                .add_colored_rect(Rect::from_center_size(at, Vec2::splat(2.)), color);
        } else {
            // Two crossing bars read as a round dot on dense screens.
            for size in [vec2(2.1, 1.2), vec2(1.2, 2.1)] {
                self.mesh
                    .add_colored_rect(Rect::from_center_size(at, size), color);
            }
        }
    }

    fn cross(&mut self, at: Pos2) {
        let at = pos2(self.snap(at.x), self.snap(at.y));
        let (arm, hair, color) = (3., self.hair, self.strong);
        for (low, high) in [
            (vec2(-arm, 0.), vec2(arm + hair, hair)),
            (vec2(0., -arm), vec2(hair, arm + hair)),
        ] {
            self.mesh
                .add_colored_rect(Rect::from_min_max(at + low, at + high), color);
        }
    }

    /// Parallel lines `apart` points above one another that rise by `slope`.
    fn slanted(&mut self, apart: f32, slope: f32, color: Color32) {
        let (left, right) = (self.view.left(), self.view.right());
        let at = |x: f32| (x - self.origin.x) * slope;
        let (low, high) = (at(left).min(at(right)), at(left).max(at(right)));
        let crossing = egui::Rangef::new(self.view.top() - high, self.view.bottom() - low);
        let stroke = Stroke::new(self.hair, color);
        let lines: Vec<Shape> = steps(crossing, self.origin.y, apart, 0)
            .map(|(_, y)| {
                Shape::line_segment(
                    [pos2(left, y + at(left)), pos2(right, y + at(right))],
                    stroke,
                )
            })
            .collect();
        self.shapes.extend(lines);
    }

    /// Hexagons with a corner at the top, drawn as one zigzag and one row of posts per line.
    fn hexagons(&mut self, side: f32, color: Color32) {
        let width = side * SIN_60 * 2.;
        let stroke = Stroke::new(self.hair, color);
        for (row, top) in steps(self.view.y_range(), self.origin.y, side * 1.5, 2) {
            let shift = if row % 2 == 0 { 0. } else { 0.5 };
            let mut zigzag = Vec::new();
            for (_, x) in steps(self.view.x_range(), self.origin.x + shift * width, width, 1) {
                zigzag.push(pos2(x, top + side * 0.5));
                zigzag.push(pos2(x + width * 0.5, top));
                let (post, from) = (self.snap(x), top + side * 0.5);
                self.mesh.add_colored_rect(
                    Rect::from_min_max(pos2(post, from), pos2(post + self.hair, from + side)),
                    color,
                );
            }
            self.shapes.push(Shape::line(zigzag, stroke));
        }
    }

    fn finish(self) -> Shape {
        let mut shapes = self.shapes;
        if !self.mesh.is_empty() {
            shapes.push(Shape::mesh(self.mesh));
        }
        Shape::Vec(shapes)
    }
}

/// Where a sheet of paper goes.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    /// The part on screen, all of which is covered.
    pub view: Rect,
    /// Where the pattern starts: the text column's left edge and the top of the page.
    pub origin: Pos2,
    /// Where a margin line or a cue column's edge goes.
    pub margin: f32,
}

/// Colour, grain, printed pattern and margin line, in that order.
pub fn sheet(ui: &egui::Ui, style: &NoteStyle, pattern: Pattern, at: Sheet) -> Shape {
    let paper = style.sheet.map_or(ui.visuals().panel_fill, rgb);
    let ink = ui.visuals().text_color();
    let mut shapes = Vec::with_capacity(4);
    if style.sheet.is_some() {
        shapes.push(Shape::rect_filled(at.view, 0., paper));
    }
    shapes.push(style.grain_shape(ui, at.view, at.origin));
    let (strong, faint) = line_colors(style, pattern, paper, ink);
    let scale = ui.ctx().pixels_per_point();
    let mut press = Press {
        view: at.view,
        origin: at.origin,
        strong,
        faint,
        scale,
        hair: scale.round().max(1.) / scale,
        mesh: Mesh::default(),
        shapes: Vec::new(),
    };
    pattern.print(&mut press, style.spacing);
    if pattern == Pattern::Cornell {
        press.column(at.margin, theme::surface(strong, ink, 0.25));
    }
    if style.margin_rule {
        let red = theme::surface(paper, RED, 0.6);
        press.hair *= 1.25;
        press.column(at.margin, red);
    }
    shapes.push(press.finish());
    Shape::Vec(shapes)
}

/// A scrolling page: `add` draws in a centred text column. With a pattern, paper covers all
/// of `ui`, however short the text is, and scrolls along with it. `cue` says that the text
/// leaves a column free for `[!side]` notes.
pub fn page<R>(
    ui: &mut egui::Ui,
    style: &NoteStyle,
    pattern: Option<Pattern>,
    cue: bool,
    scroll: egui::ScrollArea,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    const PADDING: f32 = 20.;
    let view = ui.available_rect_before_wrap();
    let app = ui.style().clone();
    if pattern.is_some() {
        style.apply(ui);
    } else {
        style.apply_type(ui);
    }
    let painter = ui.painter().with_clip_rect(view.intersect(ui.clip_rect()));
    let back = painter.add(Shape::Noop);
    let mut text = Rect::NOTHING;
    let output = scroll.show(ui, |ui| {
        let room = ui.available_rect_before_wrap();
        let width = (room.width() - 2. * PADDING).min(style.width).max(80.);
        text = Rect::from_min_size(
            pos2((room.center().x - width / 2.).round(), room.top()),
            vec2(width, room.height()),
        );
        let mut column = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(text)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        column.set_width(width);
        let inner = add(&mut column);
        let bottom = column.min_rect().bottom();
        ui.advance_cursor_after_rect(Rect::from_min_max(room.min, pos2(room.right(), bottom)));
        inner
    });
    if let Some(pattern) = pattern {
        let column = crate::document::cue_column(text.width()).filter(|_| cue);
        let at = Sheet {
            view,
            origin: text.min,
            margin: text.left() + column.unwrap_or(-9.),
        };
        painter.set(back, sheet(ui, style, pattern, at));
    }
    ui.set_style(app);
    output
}

/// Main and secondary line colours.
fn line_colors(
    style: &NoteStyle,
    pattern: Pattern,
    paper: Color32,
    ink: Color32,
) -> (Color32, Color32) {
    let (color, mut mix) = match style.line {
        Some(line) => (rgb(line), 0.12 + 0.62 * style.strength),
        None => (ink, 0.02 + 0.2 * style.strength),
    };
    if matches!(pattern, Pattern::Dots | Pattern::IsoDots | Pattern::Crosses) {
        // So little ink needs more of it to be seen.
        mix = (mix * 2.2).min(0.85);
    }
    (
        theme::surface(paper, color, mix),
        theme::surface(paper, color, mix * 0.45),
    )
}

/// A small sample of `pattern` for a picker.
pub fn tile(ui: &egui::Ui, rect: Rect, style: &NoteStyle, pattern: Pattern) {
    let style = NoteStyle {
        spacing: 11.,
        grain: 0.,
        margin_rule: false,
        strength: style.strength.max(0.55),
        ..*style
    };
    let margin = rect.left() + rect.width() * 0.32;
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 5., style.sheet.map_or(ui.visuals().panel_fill, rgb));
    painter.add(sheet(
        ui,
        &style,
        pattern,
        Sheet {
            view: rect.shrink(1.),
            origin: rect.min + vec2(6., 5.),
            margin,
        },
    ));
}

fn luminance(color: Color32) -> f32 {
    let channel = |value: u8| {
        let value = f32::from(value) / 255.;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// WCAG contrast ratio, from 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color`, moved towards the ink only as far as it takes to read it on the paper.
pub fn legible(color: Color32, paper: Color32, ink: Color32, least: f32) -> Color32 {
    (0..=10_u8)
        .map(|step| theme::surface(color, ink, f32::from(step) / 10.))
        .find(|mixed| contrast(*mixed, paper) >= least)
        .unwrap_or(ink)
}

/// App colours moved onto a sheet of this colour.
pub fn palette(app: &egui::Visuals, paper: Color32) -> theme::Palette {
    let dark = contrast(paper, Color32::WHITE) > contrast(paper, Color32::BLACK);
    let far = if dark { Color32::WHITE } else { Color32::BLACK };
    let ink = theme::surface(paper, far, 0.9);
    // Black and white themes use the ink itself for links; a grey one would look disabled.
    let link = app.hyperlink_color;
    let [low, high] = [
        link.r().min(link.g()).min(link.b()),
        link.r().max(link.g()).max(link.b()),
    ];
    let accent = if high - low < 24 {
        ink
    } else {
        legible(link, paper, ink, 4.5)
    };
    theme::Palette {
        background: paper,
        foreground: ink,
        muted: theme::surface(paper, ink, 0.055),
        muted_text: legible(theme::surface(paper, ink, 0.55), paper, ink, 4.5),
        accent,
        border: theme::surface(paper, ink, 0.17),
        selection: theme::surface(paper, accent, 0.24),
        activity: [accent; 4],
        danger: legible(app.error_fg_color, paper, ink, 4.5),
        dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_paper_keeps_its_text_readable() {
        for theme in theme::themes() {
            let app = theme::visuals(theme.palette());
            for (name, color) in SHEETS {
                let Some(paper) = color.map(rgb) else {
                    continue;
                };
                let palette = palette(&app, paper);
                for (what, color, least) in [
                    ("text", palette.foreground, 7.),
                    ("quiet text", palette.muted_text, 4.5),
                    ("links", palette.accent, 4.5),
                    ("warnings", palette.danger, 4.5),
                ] {
                    let ratio = contrast(color, paper);
                    assert!(ratio >= least, "{name} on {}: {what} {ratio}", theme.name);
                }
            }
        }
    }

    #[test]
    fn saved_pattern_names_stay_valid() {
        for (pattern, _, key, _) in PATTERNS {
            assert_eq!(Pattern::from_key(key), pattern);
            assert_eq!(pattern.key(), key);
        }
        // Names an earlier release saved.
        for key in ["plain", "lined", "grid", "dots"] {
            assert_eq!(Pattern::from_key(key).key(), key);
        }
        assert_eq!(Pattern::from_key("parchment"), Pattern::Plain);
    }

    #[test]
    fn patterns_cover_the_view_and_stay_small() {
        let view = Rect::from_min_size(pos2(280., 90.), vec2(2_560., 1_400.));
        for (pattern, name, ..) in PATTERNS {
            for (spacing, scroll) in [(14., 0.), (22., 12_345.), (48., 3.)] {
                let mut press = Press {
                    view,
                    origin: pos2(700., 90. - scroll),
                    strong: Color32::BLACK,
                    faint: Color32::GRAY,
                    scale: 1.,
                    hair: 1.,
                    mesh: Mesh::default(),
                    shapes: Vec::new(),
                };
                pattern.print(&mut press, spacing);
                let vertices = press.mesh.vertices.len();
                assert!(vertices < 120_000, "{name}: {vertices} vertices");
                assert!(press.shapes.len() < 1_000, "{name}");
                let mut bounds = press.mesh.calc_bounds();
                for shape in &press.shapes {
                    bounds = bounds.union(shape.visual_bounding_rect());
                }
                if pattern == Pattern::Plain {
                    assert_eq!(vertices, 0);
                } else {
                    // Lines reach every edge, give or take one step.
                    let reach = spacing * 9.5;
                    assert!(bounds.left() < view.left() + reach, "{name} {bounds:?}");
                    assert!(bounds.right() > view.right() - reach, "{name} {bounds:?}");
                    assert!(bounds.top() < view.top() + reach, "{name} {bounds:?}");
                    assert!(bounds.bottom() > view.bottom() - reach, "{name} {bounds:?}");
                }
            }
        }
    }
}
