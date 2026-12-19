//! Graphs on the page. A ```plot block draws curves, regions, areas, tangents,
//! parametric and polar curves, points, vector fields and 3D surfaces; parameter lines
//! become sliders that can play. See `spec` for the syntax.
//!
//! ```plot
//! a = 1 from 0 to 3
//! y = sin(a*x)
//! x from -6 to 6
//! ```

pub mod spec;

use crate::{
    checker::Expr,
    widgets::{Icon, icon_button},
};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use spec::{Figure, Item, integral, slope};
use std::{
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

const COLORS: [Color32; 6] = [
    Color32::from_rgb(79, 146, 201),
    Color32::from_rgb(214, 120, 40),
    Color32::from_rgb(90, 160, 80),
    Color32::from_rgb(150, 110, 200),
    Color32::from_rgb(200, 80, 110),
    Color32::from_rgb(40, 150, 150),
];
/// Samples across the width for curves.
const SAMPLES: usize = 600;

/// A "nice" step for about `target` ticks across `span`.
fn tick_step(span: f64, target: f64) -> f64 {
    let rough = span / target;
    let magnitude = 10f64.powf(rough.log10().floor());
    let fraction = rough / magnitude;
    magnitude
        * if fraction < 1.5 {
            1.
        } else if fraction < 3. {
            2.
        } else if fraction < 7. {
            5.
        } else {
            10.
        }
}

/// An explicit bound prevents stalled floating-point addition at high zoom.
fn ticks(low: f64, high: f64, target: f64) -> impl Iterator<Item = f64> {
    let step = tick_step(high - low, target);
    let first = (low / step).ceil();
    (0..=(target.ceil() as usize).min(128) * 2 + 1)
        .map(move |index| (first + index as f64) * step)
        .take_while(move |value| value.is_finite() && *value <= high + step * 1e-8)
}

fn valid_view([left, right, bottom, top]: [f64; 4]) -> bool {
    [right - left, top - bottom]
        .into_iter()
        .all(|span| span.is_normal() && span > 0.)
}

/// Fit both requested ranges without stretching a circle when the height is capped.
fn equal_units(rect: Rect, aspect: f64) -> Rect {
    let width = rect
        .width()
        .min((f64::from(rect.height()) * aspect) as f32)
        .max(1.);
    let height = rect
        .height()
        .min((f64::from(width) / aspect) as f32)
        .max(1.);
    Rect::from_center_size(rect.center(), Vec2::new(width, height))
}

fn label(value: f64) -> String {
    if value.abs() < 1e-9 {
        return "0".into();
    }
    if value.abs() >= 1e4 || (value != 0. && value.abs() < 1e-3) {
        format!("{value:.1e}")
    } else {
        let text = format!("{value:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// What a plot block remembers between frames.
#[derive(Default)]
struct State {
    prepared: Option<Surface>,
    values: Vec<f64>,
    playing: Vec<bool>,
    direction: Vec<f64>,
    /// x and y ranges after panning or zooming.
    view: Option<[f64; 4]>,
    hide_marks: bool,
    /// Yaw, pitch and zoom of a 3D view.
    orbit: Option<(f32, f32, f32)>,
    image: Option<(u64, egui::TextureHandle, Vec2)>,
    raster: crate::cad::view::Buffers,
    interacting_until: Option<std::time::Instant>,
}

struct Plot {
    key: u64,
    figure: Result<Figure, String>,
    state: State,
    measured: Option<Vec2>,
}

impl Plot {
    fn new(source: &str, key: u64) -> Self {
        let figure = spec::parse(source);
        let mut state = State::default();
        if let Ok(figure) = &figure {
            state.values = figure.params.iter().map(|p| p.value).collect();
            state.playing = vec![false; figure.params.len()];
            state.direction = vec![1.; figure.params.len()];
        }
        Self {
            key,
            figure,
            state,
            measured: None,
        }
    }
}

pub fn show(ui: &mut egui::Ui, index: usize, source: &str) {
    let mut hasher = std::hash::DefaultHasher::new();
    source.hash(&mut hasher);
    let key = hasher.finish();
    // Identical blocks have independent controls. Editing a block replaces its
    // old cache entry instead of retaining one surface texture per keystroke.
    let id = ui.id().with(("plot", index));
    let shared = ui.data_mut(|data| {
        data.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(Plot::new(source, key))))
            .clone()
    });
    let mut plot = shared.lock().unwrap_or_else(|poison| poison.into_inner());
    if plot.key != key {
        *plot = Plot::new(source, key);
    }
    let Plot {
        figure,
        state,
        measured,
        ..
    } = &mut *plot;
    let figure = match figure {
        Ok(figure) => figure,
        Err(message) => {
            ui.label(
                RichText::new(format!("Plot: {message}"))
                    .small()
                    .color(ui.visuals().error_fg_color),
            );
            return;
        }
    };
    // Preserve the entire block, including its legend, for stable outline jumps.
    // Offscreen animations don't consume CPU or keep the window repainting.
    let width = ui.available_width();
    if let Some(size) = *measured
        && (size.x - width).abs() < 0.5
        && !ui.is_rect_visible(Rect::from_min_size(ui.next_widget_position(), size))
    {
        ui.allocate_space(size);
        return;
    }
    let result = ui.push_id(id, |ui| {
        animate(ui, figure, state);
        if figure.is_3d() {
            surface(ui, figure, state, key);
        } else {
            plane(ui, figure, state);
        }
        sliders(ui, figure, state);
    });
    *measured = Some(Vec2::new(width, result.response.rect.height()));
}

/// Moves playing parameters back and forth across their range, once every 4 seconds.
fn animate(ui: &egui::Ui, figure: &Figure, state: &mut State) {
    if !state.playing.iter().any(|playing| *playing) {
        return;
    }
    let dt = f64::from(ui.input(|input| input.stable_dt).min(0.1));
    for (index, param) in figure.params.iter().enumerate() {
        if !state.playing[index] {
            continue;
        }
        let span = param.high - param.low;
        let mut value = state.values[index] + state.direction[index] * span * dt / 4.;
        if value >= param.high {
            value = param.high;
            state.direction[index] = -1.;
        } else if value <= param.low {
            value = param.low;
            state.direction[index] = 1.;
        }
        state.values[index] = value;
    }
    ui.ctx().request_repaint();
}

fn sliders(ui: &mut egui::Ui, figure: &Figure, state: &mut State) {
    for (index, param) in figure.params.iter().enumerate() {
        ui.horizontal(|ui| {
            let playing = state.playing[index];
            let hint = if playing {
                "Pause"
            } else {
                "Play: sweep the value back and forth"
            };
            if icon_button(ui, if playing { Icon::Pause } else { Icon::Play }, hint).clicked() {
                state.playing[index] = !playing;
            }
            ui.label(RichText::new(format!("{} =", param.name)).monospace());
            ui.spacing_mut().slider_width = (ui.available_width() - 90.).max(100.);
            let slider =
                egui::Slider::new(&mut state.values[index], param.low..=param.high).max_decimals(3);
            if crate::widgets::slider(ui, slider).dragged() {
                state.playing[index] = false;
            }
        });
    }
}

/// The value each over-x item has at `x`, or NaN.
fn height(item: &Item, values: &mut [f64], x_index: usize, x: f64) -> f64 {
    values[x_index] = x;
    match item {
        Item::Curve { f, .. } | Item::Region { f, .. } | Item::Area { f, .. } => f.eval(values),
        Item::Derivative { f, .. } => slope(f, values, x_index, x),
        Item::Tangent { f, at, .. } => {
            let at = at.eval(values);
            values[x_index] = at;
            let (y0, m) = (f.eval(values), slope(f, values, x_index, at));
            y0 + m * (x - at)
        }
        _ => f64::NAN,
    }
}

/// Points of a parametric or polar curve, or a point, in data coordinates.
pub(crate) fn trace(figure: &Figure, item: &Item, values: &mut [f64]) -> Vec<(f64, f64)> {
    match item {
        Item::Parametric { x, y, .. } => {
            let (low, high) = figure.t_range;
            (0..=SAMPLES)
                .map(|i| {
                    values[figure.t] = low + (high - low) * i as f64 / SAMPLES as f64;
                    (x.eval(values), y.eval(values))
                })
                .collect()
        }
        Item::Polar { r, .. } => {
            let (low, high) = figure.theta_range;
            (0..=SAMPLES * 2)
                .map(|i| {
                    let theta = low + (high - low) * i as f64 / (SAMPLES * 2) as f64;
                    values[figure.theta] = theta;
                    let r = r.eval(values);
                    (r * theta.cos(), r * theta.sin())
                })
                .collect()
        }
        Item::Point { x, y, .. } => vec![(x.eval(values), y.eval(values))],
        _ => Vec::new(),
    }
}

/// The x and y ranges that show everything: the block's ranges, else the data.
pub(crate) fn fit(figure: &Figure, values: &mut [f64], aspect: f64) -> [f64; 4] {
    let over_x = figure.items.iter().any(Item::over_x);
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let (low, high) = figure.x_range;
    for item in &figure.items {
        if item.over_x() {
            for i in 0..=SAMPLES / 2 {
                let x = low + (high - low) * i as f64 / (SAMPLES / 2) as f64;
                ys.push(height(item, values, figure.x, x));
            }
            if matches!(item, Item::Area { .. } | Item::Region { .. }) {
                ys.push(0.);
            }
        } else {
            for (x, y) in trace(figure, item, values) {
                xs.push(x);
                ys.push(y);
            }
        }
    }
    xs.retain(|x| x.is_finite());
    ys.retain(|y| y.is_finite());
    let (mut x0, mut x1) = if over_x || figure.x_given || xs.is_empty() {
        (low, high)
    } else {
        let (min, max) = xs
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                (a.min(*x), b.max(*x))
            });
        let pad = ((max - min) * 0.1).max(0.5);
        (min - pad, max + pad)
    };
    let (mut y0, mut y1) = if let Some(range) = figure.y_range {
        range
    } else if ys.is_empty() {
        (x0, x1)
    } else {
        // Fit the finite values, ignoring blow-ups near poles.
        ys.sort_by(f64::total_cmp);
        let pick = |q: f64| ys[((ys.len() - 1) as f64 * q).round() as usize];
        let (mut bottom, mut top) = if over_x {
            (pick(0.01), pick(0.99))
        } else {
            (ys[0], ys[ys.len() - 1])
        };
        if (top - bottom).abs() < 1e-9 {
            bottom -= 1.;
            top += 1.;
        }
        let pad = (top - bottom) * 0.08;
        (bottom - pad, top + pad)
    };
    // Curves in the plane keep their shape: circles stay round.
    if !over_x && figure.y_range.is_none() && !figure.x_given {
        let (width, tall) = (x1 - x0, y1 - y0);
        if width / tall > aspect {
            let grow = (width / aspect - tall) / 2.;
            (y0, y1) = (y0 - grow, y1 + grow);
        } else {
            let grow = (tall * aspect - width) / 2.;
            (x0, x1) = (x0 - grow, x1 + grow);
        }
    }
    [x0, x1, y0, y1]
}

/// A point of interest on a curve.
struct Mark {
    at: (f64, f64),
    text: String,
    color: Color32,
}

/// Roots and turning points of the curves, and where two curves cross.
fn marks(figure: &Figure, values: &mut [f64], view: [f64; 4]) -> Vec<Mark> {
    let [x0, x1, y0, y1] = view;
    let curves: Vec<(usize, &Expr)> = figure
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            Item::Curve { f, .. } => Some((index, f)),
            _ => None,
        })
        .collect();
    let steps = 400;
    let xs: Vec<f64> = (0..=steps)
        .map(|i| x0 + (x1 - x0) * i as f64 / steps as f64)
        .collect();
    let mut found = Vec::new();
    let scale = (y1 - y0).abs().max(1e-9);
    // A sign change of `g` between a and b, refined by bisection; poles are skipped.
    let refine = |g: &mut dyn FnMut(f64) -> f64, mut a: f64, mut b: f64| -> Option<f64> {
        let mut ga = g(a);
        for _ in 0..50 {
            let mid = (a + b) / 2.;
            let gm = g(mid);
            if (gm < 0.) == (ga < 0.) {
                (a, ga) = (mid, gm);
            } else {
                b = mid;
            }
        }
        let x = (a + b) / 2.;
        (g(x).abs() < scale * 1e-3).then_some(x)
    };
    for (index, f) in &curves {
        let color = COLORS[index % COLORS.len()];
        let mut eval = |x: f64| {
            values[figure.x] = x;
            f.eval(values)
        };
        let ys: Vec<f64> = xs.iter().map(|x| eval(*x)).collect();
        for i in 0..steps {
            let (a, b) = (ys[i], ys[i + 1]);
            if a.is_finite() && b.is_finite() && (a < 0.) != (b < 0.) && a != 0. {
                if let Some(x) = refine(&mut eval, xs[i], xs[i + 1]) {
                    found.push(Mark {
                        at: (x, 0.),
                        text: format!("root at x = {}", label(x)),
                        color,
                    });
                }
            } else if a == 0. {
                found.push(Mark {
                    at: (xs[i], 0.),
                    text: format!("root at x = {}", label(xs[i])),
                    color,
                });
            }
        }
        // Turning points: the slope changes sign.
        for i in 1..steps {
            let (a, b, c) = (ys[i - 1], ys[i], ys[i + 1]);
            if !(a.is_finite() && b.is_finite() && c.is_finite()) {
                continue;
            }
            let (left, right) = (b - a, c - b);
            if left == 0. || right == 0. || (left < 0.) == (right < 0.) {
                continue;
            }
            if (left.abs() + right.abs()) > scale * 0.5 {
                continue; // a jump, not a turn
            }
            let mut slope_at = |x: f64| slope(f, values, figure.x, x);
            if let Some(x) = refine(&mut slope_at, xs[i - 1], xs[i + 1]).or(Some(xs[i])) {
                values[figure.x] = x;
                let y = f.eval(values);
                let kind = if left > 0. { "maximum" } else { "minimum" };
                found.push(Mark {
                    at: (x, y),
                    text: format!("{kind} ({}, {})", label(x), label(y)),
                    color,
                });
            }
        }
    }
    for (n, (first, f)) in curves.iter().enumerate() {
        for (second, g) in &curves[n + 1..] {
            let mut crossings = Vec::new();
            let mut difference = |x: f64| {
                values[figure.x] = x;
                f.eval(values) - g.eval(values)
            };
            let ds: Vec<f64> = xs.iter().map(|x| difference(*x)).collect();
            for i in 0..steps {
                let (a, b) = (ds[i], ds[i + 1]);
                if a.is_finite()
                    && b.is_finite()
                    && (a < 0.) != (b < 0.)
                    && let Some(x) = refine(&mut difference, xs[i], xs[i + 1])
                {
                    crossings.push(x);
                }
            }
            for x in crossings {
                values[figure.x] = x;
                let y = f.eval(values);
                found.push(Mark {
                    at: (x, y),
                    text: format!(
                        "curves {} and {} cross at ({}, {})",
                        first + 1,
                        second + 1,
                        label(x),
                        label(y)
                    ),
                    color: COLORS[first % COLORS.len()],
                });
            }
        }
    }
    found.retain(|mark| mark.at.1 >= y0 && mark.at.1 <= y1);
    found.truncate(40);
    found
}

/// Fills between `edge` and a polyline, one strip per sample, so any shape works.
fn fill_strips(
    painter: &egui::Painter,
    points: &[Pos2],
    edge: impl Fn(f32) -> f32,
    color: Color32,
) {
    let mut mesh = egui::Mesh::default();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if !(a.y.is_finite() && b.y.is_finite()) {
            continue;
        }
        let start = mesh.vertices.len() as u32;
        for point in [a, Pos2::new(a.x, edge(a.x)), Pos2::new(b.x, edge(b.x)), b] {
            mesh.colored_vertex(point, color);
        }
        mesh.add_triangle(start, start + 1, start + 2);
        mesh.add_triangle(start, start + 2, start + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn arrow(painter: &egui::Painter, from: Pos2, to: Pos2, color: Color32) {
    let stroke = Stroke::new(1.2_f32, color);
    painter.line_segment([from, to], stroke);
    let direction = (to - from).normalized();
    let normal = Vec2::new(-direction.y, direction.x);
    let size = ((to - from).length() * 0.35).min(5.);
    painter.line_segment([to, to - direction * size + normal * size * 0.6], stroke);
    painter.line_segment([to, to - direction * size - normal * size * 0.6], stroke);
}

fn plane(ui: &mut egui::Ui, figure: &Figure, state: &mut State) {
    let mut values = figure.values(&state.values);
    let width = ui.available_width();
    // A figure in the plane with both ranges set is drawn at their ratio, so circles stay round.
    let over_x = figure.items.iter().any(Item::over_x);
    let tall = match figure.y_range {
        Some((bottom, top)) if figure.x_given && !over_x => {
            let (low, high) = figure.x_range;
            let ratio = ((top - bottom) / (high - low)).abs() as f32;
            ((width - 56.) * ratio + 36.).clamp(220., 520.)
        }
        _ => (width * 0.55).clamp(220., 380.),
    };
    let size = Vec2::new(width, tall);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let mut plot_rect = Rect::from_min_max(
        rect.min + Vec2::new(44., 10.),
        rect.max - Vec2::new(12., 26.),
    );
    if plot_rect.width() < 1. {
        return;
    }
    if !over_x
        && figure.x_given
        && let Some((bottom, top)) = figure.y_range
    {
        let (low, high) = figure.x_range;
        plot_rect = equal_units(plot_rect, (high - low) / (top - bottom));
    }
    let aspect = f64::from(plot_rect.width() / plot_rect.height());
    let natural = fit(figure, &mut values, aspect);
    let [x0, x1, y0, y1] = state.view.unwrap_or(natural);

    // Pan by dragging, zoom with Ctrl+scroll or a pinch, double-click to reset.
    if response.dragged() {
        let delta = response.drag_delta();
        let dx = -f64::from(delta.x / plot_rect.width()) * (x1 - x0);
        let dy = f64::from(delta.y / plot_rect.height()) * (y1 - y0);
        state.view = Some([x0 + dx, x1 + dx, y0 + dy, y1 + dy]);
    }
    if response.hovered() {
        let zoom = f64::from(ui.input(|input| input.zoom_delta()));
        if (zoom - 1.).abs() > 1e-4
            && let Some(pointer) = response.hover_pos()
        {
            let fx = f64::from((pointer.x - plot_rect.left()) / plot_rect.width());
            let fy = f64::from((plot_rect.bottom() - pointer.y) / plot_rect.height());
            let [a, b, c, d] = state.view.unwrap_or(natural);
            let (px, py) = (a + (b - a) * fx, c + (d - c) * fy);
            state.view = Some([
                px - (px - a) / zoom,
                px + (b - px) / zoom,
                py - (py - c) / zoom,
                py + (d - py) / zoom,
            ]);
        }
    }
    if response.double_clicked() {
        state.view = None;
    }
    let [low, high, bottom, top] = state.view.unwrap_or(natural);
    if !valid_view([low, high, bottom, top]) {
        state.view = None;
        ui.label("Plot range is too large or too narrow to display.");
        return;
    }
    if !ui.is_rect_visible(rect) {
        plane_footer(ui, figure, state, &[]);
        return;
    }

    let visuals = ui.visuals();
    let painter = ui.painter_at(rect);
    let ink = visuals.text_color();
    let faint = crate::theme::surface(visuals.panel_fill, ink, 0.1);
    let muted = visuals.weak_text_color();
    painter.rect_filled(rect, 6., visuals.faint_bg_color);
    let to_screen = |x: f64, y: f64| {
        Pos2::new(
            plot_rect.left() + ((x - low) / (high - low)) as f32 * plot_rect.width(),
            plot_rect.bottom() - ((y - bottom) / (top - bottom)) as f32 * plot_rect.height(),
        )
    };
    let font = egui::FontId::proportional(11.);
    for x in ticks(low, high, f64::from((plot_rect.width() / 80.).max(2.))) {
        let p = to_screen(x, bottom);
        painter.vline(p.x, plot_rect.y_range(), Stroke::new(1.0_f32, faint));
        painter.text(
            Pos2::new(p.x, plot_rect.bottom() + 4.),
            egui::Align2::CENTER_TOP,
            label(x),
            font.clone(),
            muted,
        );
    }
    for y in ticks(bottom, top, f64::from((plot_rect.height() / 50.).max(2.))) {
        let p = to_screen(low, y);
        painter.hline(plot_rect.x_range(), p.y, Stroke::new(1.0_f32, faint));
        painter.text(
            Pos2::new(plot_rect.left() - 6., p.y),
            egui::Align2::RIGHT_CENTER,
            label(y),
            font.clone(),
            muted,
        );
    }
    // Axes through the origin when it's in view.
    let axis = Stroke::new(
        1.25_f32,
        crate::theme::surface(visuals.panel_fill, ink, 0.45),
    );
    if bottom < 0. && top > 0. {
        painter.hline(plot_rect.x_range(), to_screen(low, 0.).y, axis);
    }
    if low < 0. && high > 0. {
        painter.vline(to_screen(0., bottom).x, plot_rect.y_range(), axis);
    }

    let clip = painter.with_clip_rect(plot_rect.expand(1.));
    let span = top - bottom;
    // Curve points on screen; NaN breaks the line at gaps and poles.
    let screen_line = |points: &[(f64, f64)]| -> Vec<Pos2> {
        points
            .iter()
            .map(|&(x, y)| {
                if x.is_finite() && y.is_finite() && y > bottom - span * 4. && y < top + span * 4. {
                    to_screen(x, y)
                } else {
                    Pos2::new(f32::NAN, f32::NAN)
                }
            })
            .collect()
    };
    let draw_line = |points: &[Pos2], stroke: Stroke| {
        for run in points.split(|p| !p.y.is_finite()) {
            if run.len() > 1 {
                clip.add(egui::Shape::line(run.to_vec(), stroke));
            }
        }
    };
    let across = |values: &mut Vec<f64>, item: &Item, from: f64, to: f64| -> Vec<(f64, f64)> {
        (0..=SAMPLES)
            .map(|i| {
                let x = from + (to - from) * i as f64 / SAMPLES as f64;
                (x, height(item, values, figure.x, x))
            })
            .collect()
    };
    let mut notes: Vec<String> = Vec::new();
    for (index, item) in figure.items.iter().enumerate() {
        let color = COLORS[index % COLORS.len()];
        let stroke = Stroke::new(2.0_f32, color);
        let mut note = String::new();
        match item {
            Item::Curve { .. } | Item::Derivative { .. } => {
                let points = screen_line(&across(&mut values, item, low, high));
                draw_line(&points, stroke);
            }
            Item::Region { above, .. } => {
                let points = screen_line(&across(&mut values, item, low, high));
                let edge = if *above {
                    plot_rect.top()
                } else {
                    plot_rect.bottom()
                };
                let clamped: Vec<Pos2> = points
                    .iter()
                    .map(|p| Pos2::new(p.x, p.y.clamp(plot_rect.top(), plot_rect.bottom())))
                    .collect();
                fill_strips(&clip, &clamped, |_| edge, color.gamma_multiply(0.22));
                draw_line(&points, Stroke::new(1.5_f32, color));
            }
            Item::Area { f, from, to, .. } => {
                let (a, b) = (from.eval(&values), to.eval(&values));
                if a.is_finite() && b.is_finite() {
                    let area = integral(f, &mut values, figure.x, a, b);
                    note = format!(" = {}", label(area));
                    let points = screen_line(&across(&mut values, item, a, b));
                    let zero = to_screen(0., 0.).y;
                    fill_strips(&clip, &points, |_| zero, color.gamma_multiply(0.3));
                    draw_line(&points, stroke);
                }
            }
            Item::Tangent { f, at, .. } => {
                let at = at.eval(&values);
                values[figure.x] = at;
                let (y, m) = (f.eval(&values), slope(f, &mut values, figure.x, at));
                // A difference quotient leaves noise where the slope is really zero.
                let m = if m.abs() < 1e-6 { 0. } else { m };
                if y.is_finite() && m.is_finite() {
                    note = format!(": slope {}", label(m));
                    let points = screen_line(&across(&mut values, item, low, high));
                    draw_line(&points, Stroke::new(1.5_f32, color));
                    clip.circle_filled(to_screen(at, y), 4.5, color);
                }
            }
            Item::Parametric { .. } | Item::Polar { .. } => {
                let points = screen_line(&trace(figure, item, &mut values));
                draw_line(&points, stroke);
            }
            Item::Point { label: name, .. } => {
                if let Some(&(x, y)) = trace(figure, item, &mut values).first()
                    && x.is_finite()
                    && y.is_finite()
                {
                    let p = to_screen(x, y);
                    clip.circle_filled(p, 4.5, color);
                    clip.text(
                        p + Vec2::new(7., -7.),
                        egui::Align2::LEFT_BOTTOM,
                        format!("{name} ({}, {})", label(x), label(y)),
                        font.clone(),
                        ink,
                    );
                }
            }
            Item::Field { p, q, .. } => {
                let cell = 34.;
                let columns = (plot_rect.width() / cell).floor().max(2.) as usize;
                let rows = (plot_rect.height() / cell).floor().max(2.) as usize;
                let mut arrows = Vec::new();
                let mut largest = 0f64;
                for row in 0..rows {
                    for column in 0..columns {
                        let screen = Pos2::new(
                            plot_rect.left()
                                + (column as f32 + 0.5) * plot_rect.width() / columns as f32,
                            plot_rect.top() + (row as f32 + 0.5) * plot_rect.height() / rows as f32,
                        );
                        let x = low
                            + f64::from((screen.x - plot_rect.left()) / plot_rect.width())
                                * (high - low);
                        let y = top
                            - f64::from((screen.y - plot_rect.top()) / plot_rect.height())
                                * (top - bottom);
                        values[figure.x] = x;
                        values[figure.y] = y;
                        let (u, v) = (p.eval(&values), q.eval(&values));
                        if u.is_finite() && v.is_finite() {
                            largest = largest.max(u.hypot(v));
                            arrows.push((screen, u, v));
                        }
                    }
                }
                for (screen, u, v) in arrows {
                    let strength = if largest > 0. {
                        (u.hypot(v) / largest).sqrt()
                    } else {
                        0.
                    };
                    if strength < 1e-6 {
                        continue;
                    }
                    // Screen y grows downward.
                    let direction = Vec2::new(u as f32, -v as f32).normalized();
                    let length = cell * 0.42 * (0.35 + 0.65 * strength as f32);
                    arrow(
                        &clip,
                        screen - direction * length * 0.5,
                        screen + direction * length * 0.5,
                        color.gamma_multiply(0.45 + 0.55 * strength as f32),
                    );
                }
            }
            Item::Surface { .. } => {}
        }
        notes.push(note);
    }

    // Roots, turning points and crossings.
    let marks = if state.hide_marks {
        Vec::new()
    } else {
        marks(figure, &mut values, [low, high, bottom, top])
    };
    let pointer = response.hover_pos().filter(|p| plot_rect.contains(*p));
    let mut nearby: Option<(Pos2, &str)> = None;
    for mark in &marks {
        let p = to_screen(mark.at.0, mark.at.1);
        clip.circle_filled(p, 3.5, visuals.faint_bg_color);
        clip.circle_stroke(p, 3.5, Stroke::new(1.5_f32, mark.color));
        if pointer.is_some_and(|pointer| pointer.distance(p) < 9.) {
            nearby = Some((p, &mark.text));
        }
    }

    // Readout at the pointer.
    if let Some(pointer) = pointer {
        if let Some((p, text)) = nearby {
            let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), ink);
            let at = Rect::from_min_size(p + Vec2::new(8., -galley.size().y - 8.), galley.size())
                .expand(4.);
            painter.rect_filled(at, 4., visuals.extreme_bg_color);
            painter.galley(at.min + Vec2::splat(4.), galley, ink);
        } else if figure
            .items
            .iter()
            .any(|item| matches!(item, Item::Curve { .. } | Item::Derivative { .. }))
        {
            let x =
                low + f64::from((pointer.x - plot_rect.left()) / plot_rect.width()) * (high - low);
            painter.vline(pointer.x, plot_rect.y_range(), Stroke::new(1.0_f32, muted));
            let mut readout = vec![format!("x = {}", label(x))];
            for (index, item) in figure.items.iter().enumerate() {
                if !matches!(item, Item::Curve { .. } | Item::Derivative { .. }) {
                    continue;
                }
                let y = height(item, &mut values, figure.x, x);
                if y.is_finite() && y >= bottom && y <= top {
                    painter.circle_filled(to_screen(x, y), 3.5, COLORS[index % COLORS.len()]);
                }
                readout.push(format!("y{} = {}", index + 1, label(y)));
            }
            painter.text(
                plot_rect.left_top() + Vec2::new(8., 6.),
                egui::Align2::LEFT_TOP,
                readout.join("   "),
                font,
                ink,
            );
        } else {
            let x =
                low + f64::from((pointer.x - plot_rect.left()) / plot_rect.width()) * (high - low);
            let y = top
                - f64::from((pointer.y - plot_rect.top()) / plot_rect.height()) * (top - bottom);
            painter.text(
                plot_rect.left_top() + Vec2::new(8., 6.),
                egui::Align2::LEFT_TOP,
                format!("({}, {})", label(x), label(y)),
                font,
                ink,
            );
        }
    }

    plane_footer(ui, figure, state, &notes);
}

fn plane_footer(ui: &mut egui::Ui, figure: &Figure, state: &mut State, notes: &[String]) {
    legend(ui, figure, notes);
    ui.horizontal_wrapped(|ui| {
        if state.view.is_some() && ui.small_button("Reset view").clicked() {
            state.view = None;
        }
        let mut show = !state.hide_marks;
        if figure
            .items
            .iter()
            .any(|item| matches!(item, Item::Curve { .. }))
            && ui
                .checkbox(&mut show, RichText::new("Roots and turning points").small())
                .changed()
        {
            state.hide_marks = !show;
        }
        ui.label(
            RichText::new("Drag to pan · Ctrl+scroll to zoom · double-click to reset")
                .small()
                .weak(),
        );
    });
}

/// A swatch and the line as written for each item, with any computed value after it.
fn legend(ui: &mut egui::Ui, figure: &Figure, notes: &[String]) {
    ui.horizontal_wrapped(|ui| {
        for (index, item) in figure.items.iter().enumerate() {
            let color = COLORS[index % COLORS.len()];
            let (swatch, _) = ui.allocate_exact_size(Vec2::new(16., 12.), egui::Sense::hover());
            ui.painter().line_segment(
                [swatch.left_center(), swatch.right_center()],
                Stroke::new(2.5_f32, color),
            );
            let note = notes.get(index).map(String::as_str).unwrap_or_default();
            ui.label(RichText::new(format!("{}{note}", item.label())).small());
            ui.add_space(10.);
        }
    });
}

struct Surface {
    params: Vec<f64>,
    mesh: crate::cad::view::Prepared,
    range: (f64, f64),
}

fn prepare_surface(figure: &Figure, params: &[f64]) -> Option<Surface> {
    use crate::cad::{solid::Mesh, view};
    let values = figure.values(params);
    let (x0, x1) = figure.x_range;
    let (y0, y1) = figure.y_range.unwrap_or((-5., 5.));
    let n = 64usize;
    let mut grids = Vec::new();
    let (mut z_low, mut z_high) = (f64::INFINITY, f64::NEG_INFINITY);
    for item in &figure.items {
        let Item::Surface { f, .. } = item else {
            continue;
        };
        let mut values = values.clone();
        let grid: Vec<f64> = (0..=n)
            .flat_map(|j| (0..=n).map(move |i| (i, j)))
            .map(|(i, j)| {
                values[figure.x] = x0 + (x1 - x0) * i as f64 / n as f64;
                values[figure.y] = y0 + (y1 - y0) * j as f64 / n as f64;
                let z = f.eval(&values);
                if z.is_finite() {
                    z_low = z_low.min(z);
                    z_high = z_high.max(z);
                }
                z
            })
            .collect();
        grids.push(grid);
    }
    if !z_low.is_finite() || !(z_high - z_low).is_finite() {
        return None;
    }
    // Scale height so the box is about 0.6 as tall as it is wide, whatever the units.
    let span = (x1 - x0).max(y1 - y0);
    let scale = if z_high - z_low > 1e-12 {
        0.6 * span / (z_high - z_low)
    } else {
        1.
    };
    let middle = z_low + (z_high - z_low) / 2.;
    let mut mesh = Mesh {
        positions: Vec::new(),
        triangles: Vec::new(),
    };
    for grid in &grids {
        let start = mesh.positions.len() as u32;
        for j in 0..=n {
            for i in 0..=n {
                let z = grid[j * (n + 1) + i];
                mesh.positions.push([
                    (x0 + (x1 - x0) * i as f64 / n as f64) as f32,
                    (y0 + (y1 - y0) * j as f64 / n as f64) as f32,
                    if z.is_finite() {
                        ((z - middle) * scale) as f32
                    } else {
                        f32::NAN
                    },
                ]);
            }
        }
        let at = |i: usize, j: usize| start + (j * (n + 1) + i) as u32;
        for j in 0..n {
            for i in 0..n {
                for triangle in [
                    [at(i, j), at(i + 1, j), at(i + 1, j + 1)],
                    [at(i, j), at(i + 1, j + 1), at(i, j + 1)],
                ] {
                    if triangle
                        .iter()
                        .all(|v| mesh.positions[*v as usize][2].is_finite())
                    {
                        mesh.triangles.push(triangle);
                    }
                }
            }
        }
    }
    for position in &mut mesh.positions {
        if !position[2].is_finite() {
            position[2] = 0.;
        }
    }
    if mesh.triangles.is_empty() || mesh.positions.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    Some(Surface {
        params: params.to_vec(),
        mesh: view::Prepared::new(&mesh)?,
        range: (z_low, z_high),
    })
}

/// Orbit changes reuse the tessellated surface. Only slider changes affect the mesh.
fn surface(ui: &mut egui::Ui, figure: &Figure, state: &mut State, key: u64) {
    use crate::cad::view;
    if state
        .prepared
        .as_ref()
        .is_none_or(|surface| surface.params != state.values)
    {
        state.prepared = prepare_surface(figure, &state.values);
    }
    let Some(prepared) = &state.prepared else {
        state.image = None;
        ui.label(
            RichText::new("Plot: no finite surface in this range")
                .small()
                .weak(),
        );
        return;
    };
    let (z_low, z_high) = prepared.range;
    let (x0, x1) = figure.x_range;
    let (y0, y1) = figure.y_range.unwrap_or((-5., 5.));
    let width = ui.available_width();
    let size = Vec2::new(width, (width * 0.6).clamp(240., 420.));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let (mut yaw, mut pitch, mut zoom) = state.orbit.unwrap_or((32., 28., 1.));
    let mut interacted = false;
    if response.dragged() {
        let delta = response.drag_delta();
        if delta != Vec2::ZERO {
            yaw -= delta.x * 0.5;
            pitch = (pitch + delta.y * 0.5).clamp(-89., 89.);
            state.orbit = Some((yaw, pitch, zoom));
            interacted = true;
        }
    }
    if response.hovered() {
        let change = ui.input(|input| input.zoom_delta());
        if (change - 1.).abs() > 1e-4 {
            zoom = (zoom * change).clamp(0.3, 6.);
            state.orbit = Some((yaw, pitch, zoom));
            interacted = true;
        }
    }
    if response.double_clicked() {
        state.orbit = None;
        (yaw, pitch, zoom) = (32., 28., 1.);
    }
    if interacted || state.playing.iter().any(|&p| p) {
        state.interacting_until =
            Some(std::time::Instant::now() + std::time::Duration::from_millis(140));
    }
    let interactive = match state.interacting_until {
        Some(until) => {
            let now = std::time::Instant::now();
            if now < until {
                ui.ctx().request_repaint_after(
                    until.saturating_duration_since(now) + std::time::Duration::from_millis(10),
                );
                true
            } else {
                state.interacting_until = None;
                false
            }
        }
        None => false,
    };
    let visuals = ui.visuals();
    ui.painter().rect_filled(rect, 6., visuals.faint_bg_color);
    let pixels = ui.ctx().pixels_per_point();
    let quality = if interactive {
        view::Quality::Interactive
    } else {
        view::Quality::Sharp
    };
    let mut hasher = std::hash::DefaultHasher::new();
    (
        key,
        yaw.to_bits(),
        pitch.to_bits(),
        zoom.to_bits(),
        (width * pixels) as u32,
        quality,
    )
        .hash(&mut hasher);
    for value in &state.values {
        value.to_bits().hash(&mut hasher);
    }
    let image_key = hasher.finish();
    if state.image.as_ref().is_none_or(|(k, _, _)| *k != image_key) && ui.is_rect_visible(rect) {
        let color = COLORS[0];
        let (image, _) = view::render_into(
            &prepared.mesh,
            view::View::Orbit { yaw, pitch, zoom },
            (size.x * pixels) as usize,
            (size.y * pixels) as usize,
            10. * pixels,
            &view::Style {
                body: [color.r(), color.g(), color.b()],
                edge: [40, 70, 100],
                background: None,
            },
            quality,
            &mut state.raster,
        );
        match &mut state.image {
            Some((old_key, texture, old_size)) => {
                texture.set(image, egui::TextureOptions::LINEAR);
                *old_key = image_key;
                *old_size = size;
            }
            None => {
                let texture =
                    ui.ctx()
                        .load_texture("plot-surface", image, egui::TextureOptions::LINEAR);
                state.image = Some((image_key, texture, size));
            }
        }
    }
    if let Some((cached_key, texture, image_size)) = &state.image
        && *cached_key == image_key
    {
        egui::Image::new((texture.id(), *image_size))
            .paint_at(ui, Rect::from_min_size(rect.min, *image_size));
    }
    let notes = vec![String::new(); figure.items.len()];
    legend(ui, figure, &notes);
    ui.label(
        RichText::new(format!(
            "x from {} to {}, y from {} to {}, z from {} to {} (height scaled to fit) · \
             drag to turn · Ctrl+scroll to zoom · double-click to reset",
            label(x0),
            label(x1),
            label(y0),
            label(y1),
            label(z_low),
            label(z_high)
        ))
        .small()
        .weak(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_use_round_steps() {
        assert_eq!(tick_step(10., 5.), 2.);
        assert_eq!(tick_step(1., 4.), 0.2);
        assert_eq!(tick_step(300., 6.), 50.);
        assert_eq!(label(0.25), "0.25");
        assert_eq!(label(3.0), "3");
    }

    #[test]
    fn marks_find_roots_turns_and_crossings() {
        let figure = spec::parse("y = x^2 - 1\ny = x - 1\nx from -3 to 3").unwrap();
        let mut values = figure.values(&[]);
        let found = marks(&figure, &mut values, [-3., 3., -5., 10.]);
        let has = |text: &str| found.iter().any(|mark| mark.text == text);
        assert!(
            has("root at x = -1"),
            "{:?}",
            found.iter().map(|m| &m.text).collect::<Vec<_>>()
        );
        assert!(has("root at x = 1"));
        assert!(has("minimum (0, -1)"));
        assert!(has("curves 1 and 2 cross at (0, -1)"));
        // Poles of tan(x) aren't roots.
        let figure = spec::parse("y = tan(x)\nx from -3 to 3").unwrap();
        let mut values = figure.values(&[]);
        let found = marks(&figure, &mut values, [-3., 3., -10., 10.]);
        assert!(
            found.iter().all(|mark| mark.at.0.abs() < 0.01
                || (mark.at.0.abs() - std::f64::consts::PI).abs() < 0.01)
        );
    }

    #[test]
    fn plane_figures_keep_their_shape() {
        let figure = spec::parse("(cos(t), sin(t))").unwrap();
        let mut values = figure.values(&[]);
        let [x0, x1, y0, y1] = fit(&figure, &mut values, 2.);
        assert!(((x1 - x0) / (y1 - y0) - 2.).abs() < 1e-9);
    }

    #[test]
    fn ticks_are_bounded_and_the_field_stays_round_at_the_height_limit() {
        for (lo, hi) in [(0., 1e-24), (1e16, 1e16 + 2.), (-1e-30, 1e-30)] {
            let values: Vec<_> = ticks(lo, hi, 7.).collect();
            assert!(!values.is_empty() && values.len() <= 16);
            assert!(values.iter().all(|x| x.is_finite()));
        }
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(764., 484.));
        let field = equal_units(bounds, 1.);
        assert_eq!(field.size(), Vec2::splat(484.));
        assert_eq!(bounds.center(), field.center());
        assert!(!valid_view([0., 0., 1., 2.]));
        assert!(!valid_view([0., 2., 1., f64::INFINITY]));
    }

    #[test]
    fn identical_plot_blocks_have_independent_controls_and_keep_their_height() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut ids = vec![];
        let render = |ids: &mut Vec<egui::Id>, hidden: bool| {
            let mut height = 0.;
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(520.);
                    if hidden {
                        ui.set_clip_rect(Rect::NOTHING);
                    }
                    let top = ui.cursor().top();
                    for i in 0usize..2 {
                        ids.push(ui.id().with(("plot", i)));
                        show(ui, i, "a=2\ny=a*x");
                    }
                    height = ui.cursor().top() - top;
                });
            });
            height
        };
        let shown = render(&mut ids, false);
        let first = ctx
            .data(|data| data.get_temp::<Arc<Mutex<Plot>>>(ids[0]))
            .unwrap();
        let second = ctx
            .data(|data| data.get_temp::<Arc<Mutex<Plot>>>(ids[1]))
            .unwrap();
        first.lock().unwrap().state.values[0] = 9.;
        assert_eq!(second.lock().unwrap().state.values[0], 2.);
        assert!((shown - render(&mut ids, true)).abs() < 1.);
    }
}
