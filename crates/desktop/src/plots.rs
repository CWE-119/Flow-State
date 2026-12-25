//! Graphs on the page. A ```plot block draws curves, regions, areas, tangents, limits,
//! sequences, parametric and polar curves, points, vectors, matrices, contours, vector/slope
//! fields, differential equations, complex planes, fitted data, and 3D surfaces/solids;
//! parameter lines become sliders that can play, and parameter-backed points can be dragged.
//! See `spec` for the syntax.
//!
//! ```plot
//! a = 1 from 0 to 3
//! y = sin(a*x)
//! x from -6 to 6
//! ```

pub mod fitting;
pub mod latex;
pub mod sketch;
pub mod spec;

use crate::widgets::{Icon, icon_button};
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, RichText, Stroke, Vec2};
use sketch::{Part, Pos, Sketch, View, Weight, label, pi_label, pretty};
use spec::{Figure, Shape};
use std::{
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

/// The colours of the items in order, picked to stay apart for colour-blind readers too: one set
/// for light paper and one for dark.
const LIGHT: [u32; 8] = [
    0x2f78c2, 0xdc6b22, 0x10a088, 0xb8860b, 0xc94f86, 0x3c9440, 0x7d5bd0, 0xd2484a,
];
const DARK: [u32; 8] = [
    0x4b97dc, 0xe07a3c, 0x12a88c, 0xb98a1c, 0xdc6394, 0x4ea852, 0x9f86ea, 0xe06a68,
];

/// The colour of item `index`, readable on the paper the graph lies on.
fn item_color(visuals: &egui::Visuals, index: usize) -> Color32 {
    let paper = visuals.panel_fill;
    let light =
        0.299 * f32::from(paper.r()) + 0.587 * f32::from(paper.g()) + 0.114 * f32::from(paper.b())
            > 128.;
    let colors = if light { LIGHT } else { DARK };
    let [_, r, g, b] = colors[index % colors.len()].to_be_bytes();
    let color = Color32::from_rgb(r, g, b);
    crate::paper::legible(color, paper, visuals.text_color(), 3.)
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

fn valid_view(view: &View) -> bool {
    view.x.valid() && view.y.valid()
}

/// What a plot block remembers between frames.
#[derive(Default)]
struct State {
    prepared: Option<Surface>,
    values: Vec<f64>,
    playing: Vec<bool>,
    direction: Vec<f64>,
    /// x and y axes after panning or zooming.
    view: Option<View>,
    /// Index of the draggable handle currently being dragged, if any.
    dragging_handle: Option<usize>,
    hide_marks: bool,
    /// Yaw, pitch and zoom of a 3D view.
    orbit: Option<(f32, f32, f32)>,
    image: Option<(u64, egui::TextureHandle, Vec2)>,
    raster: crate::cad::view::Buffers,
    interacting_until: Option<std::time::Instant>,
    natural: Option<(Vec<f64>, f64, View)>,
    sketch: Option<Sketched>,
}

/// The last sketch and what it was made for. Nothing is worked out again until that changes.
struct Sketched {
    values: Vec<f64>,
    view: View,
    size: [f32; 2],
    drawn: Arc<Sketch>,
}

impl State {
    /// The view that shows the whole graph.
    fn natural(&mut self, figure: &Figure, aspect: f64) -> View {
        if let Some((values, at, view)) = &self.natural
            && *values == self.values
            && *at == aspect
        {
            return *view;
        }
        let view = sketch::natural(figure, &figure.values(&self.values), aspect);
        self.natural = Some((self.values.clone(), aspect, view));
        view
    }

    fn sketch(&mut self, figure: &Figure, view: View, size: [f32; 2]) -> Arc<Sketch> {
        if let Some(last) = &self.sketch
            && last.values == self.values
            && last.view == view
            && last.size == size
        {
            return last.drawn.clone();
        }
        let drawn = Arc::new(sketch::sketch(
            figure,
            &figure.values(&self.values),
            &view,
            size,
        ));
        self.sketch = Some(Sketched {
            values: self.values.clone(),
            view,
            size,
            drawn: drawn.clone(),
        });
        drawn
    }
}

struct Plot {
    key: u64,
    figure: Figure,
    state: State,
    measured: Option<Vec2>,
}

impl Plot {
    fn new(source: &str, key: u64) -> Self {
        let figure = spec::parse(source);
        let state = State {
            values: figure.params.iter().map(|p| p.value).collect(),
            playing: vec![false; figure.params.len()],
            direction: vec![1.; figure.params.len()],
            ..Default::default()
        };
        Self {
            key,
            figure,
            state,
            measured: None,
        }
    }
}

pub fn show(ui: &mut egui::Ui, index: usize, source: &str) {
    let id = ui.id().with(("plot", index));
    show_with_id(ui, id, source);
}

pub fn show_with_id(ui: &mut egui::Ui, id: egui::Id, source: &str) {
    let mut hasher = std::hash::DefaultHasher::new();
    source.hash(&mut hasher);
    let key = hasher.finish();
    // Identical blocks have independent controls. Editing a block replaces its
    // old cache entry instead of retaining one surface texture per keystroke.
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
    if figure.items.is_empty() {
        let message = figure
            .problems
            .first()
            .map(|p| format!("line {}: {}", p.line + 1, p.text))
            .unwrap_or_else(|| "nothing to plot".into());
        ui.label(
            RichText::new(format!("Plot: {message}"))
                .small()
                .color(ui.visuals().error_fg_color),
        );
        return;
    }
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
        if figure.in_space() {
            space(ui, figure, state, key);
        } else {
            plane(ui, figure, state);
        }
        sliders(ui, figure, state);
        problems(ui, figure);
    });
    *measured = Some(Vec2::new(width, result.response.rect.height()));
}

/// The source of the graph shown under `id`, with its sliders where they stand now.
pub fn current_source(ui: &egui::Ui, id: egui::Id, source: &str) -> String {
    let shared = ui.data(|data| data.get_temp::<Arc<Mutex<Plot>>>(id));
    let Some(shared) = shared else {
        return source.into();
    };
    let plot = shared.lock().unwrap_or_else(|poison| poison.into_inner());
    with_values(source, &plot.figure, &plot.state.values)
}

fn with_values(source: &str, figure: &Figure, values: &[f64]) -> String {
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    for (param, value) in figure.params.iter().zip(values) {
        // Six digits are finer than a slider can be set by hand.
        let short = |value: f64| {
            let digits = if value.abs() >= 1e-3 || value == 0. {
                6
            } else {
                12
            };
            let text = format!("{value:.digits$}");
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        };
        if *value == param.value {
            continue;
        }
        let mut line = format!(
            "{} = {} from {} to {}",
            param.name,
            short(*value),
            short(param.low),
            short(param.high)
        );
        if let Some(step) = param.step {
            line += &format!(" step {}", short(step));
        }
        match param.line.and_then(|line| lines.get_mut(line)) {
            Some(old) => *old = line,
            None => lines.push(line),
        }
    }
    lines.join("\n")
}

fn problems(ui: &mut egui::Ui, figure: &Figure) {
    if figure.problems.is_empty() {
        return;
    }
    for problem in figure.problems.iter().take(4) {
        ui.label(
            RichText::new(format!("Line {}: {}", problem.line + 1, problem.text))
                .small()
                .color(ui.visuals().warn_fg_color),
        );
    }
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
        if let Some(step) = param.step
            && step > 0.
        {
            value = (param.low + ((value - param.low) / step).round() * step)
                .clamp(param.low, param.high);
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
            ui.label(RichText::new(format!("{} =", pretty(&param.name))).monospace());
            ui.spacing_mut().slider_width = (ui.available_width() - 90.).max(100.);
            let mut slider =
                egui::Slider::new(&mut state.values[index], param.low..=param.high).max_decimals(3);
            if let Some(step) = param.step
                && step > 0.
            {
                slider = slider.step_by(step);
            }
            if crate::widgets::slider(ui, slider).dragged() {
                state.playing[index] = false;
            }
        });
    }
}

fn arrow(painter: &egui::Painter, from: Pos2, to: Pos2, stroke_width: f32, color: Color32) {
    let stroke = Stroke::new(stroke_width, color);
    painter.line_segment([from, to], stroke);
    let delta = to - from;
    if delta.length() < 4. {
        return;
    }
    let dir = delta.normalized();
    let side = Vec2::new(-dir.y, dir.x);
    let head = (delta.length() * 0.28).clamp(4.5, 9.);
    painter.line_segment([to, to - dir * head + side * (head * 0.48)], stroke);
    painter.line_segment([to, to - dir * head - side * (head * 0.48)], stroke);
}

fn dashed_line(painter: &egui::Painter, points: &[Pos2], stroke: Stroke) {
    const DASH: f32 = 6.;
    const GAP: f32 = 4.;
    let mut draw = true;
    let mut left = DASH;
    for pair in points.windows(2) {
        let mut start = pair[0];
        let end = pair[1];
        let delta = end - start;
        let mut remaining = delta.length();
        if remaining < 1e-3 {
            continue;
        }
        let dir = delta / remaining;
        while remaining > 0. {
            let step = remaining.min(left);
            let next = start + dir * step;
            if draw {
                painter.line_segment([start, next], stroke);
            }
            start = next;
            remaining -= step;
            left -= step;
            if left <= 1e-3 {
                draw = !draw;
                left = if draw { DASH } else { GAP };
            }
        }
    }
}

fn heat_color(share: f32, dark: bool) -> Color32 {
    let t = share.clamp(0., 1.);
    // Cool-to-warm perceptually readable contour ramp.
    let (r, g, b) = if t < 0.5 {
        let u = t * 2.;
        (
            (46. + u * (84. - 46.)) as u8,
            (96. + u * (166. - 96.)) as u8,
            (178. + u * (142. - 178.)) as u8,
        )
    } else {
        let u = (t - 0.5) * 2.;
        (
            (84. + u * (222. - 84.)) as u8,
            (166. + u * (114. - 166.)) as u8,
            (142. + u * (54. - 142.)) as u8,
        )
    };
    let alpha = if dark { 110 } else { 90 };
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

fn paint_heat(painter: &egui::Painter, rect: Rect, columns: usize, shares: &[f32], dark: bool) {
    let wide = columns + 1;
    if columns == 0 || shares.len() < wide * 2 {
        return;
    }
    let rows = shares.len() / wide - 1;
    if rows == 0 {
        return;
    }
    let mut mesh = Mesh::default();
    for j in 0..=rows {
        let y = rect.bottom() - (j as f32 / rows as f32) * rect.height();
        for i in 0..=columns {
            let x = rect.left() + (i as f32 / columns as f32) * rect.width();
            let s = shares[j * wide + i];
            mesh.colored_vertex(Pos2::new(x, y), heat_color(s, dark));
        }
    }
    for j in 0..rows {
        for i in 0..columns {
            let a = (j * wide + i) as u32;
            let b = a + 1;
            let c = a + wide as u32;
            let d = c + 1;
            mesh.add_triangle(a, b, d);
            mesh.add_triangle(a, d, c);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn plane(ui: &mut egui::Ui, figure: &Figure, state: &mut State) {
    let width = ui.available_width();
    let height = if figure.equal {
        (width * 0.68).clamp(240., 460.)
    } else {
        (width * 0.56).clamp(220., 380.)
    };
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click_and_drag());
    let margin_left = 48.;
    let margin_bottom = 26.;
    let margin_top = 12.;
    let margin_right = 14.;
    let outer_plot = Rect::from_min_max(
        Pos2::new(rect.left() + margin_left, rect.top() + margin_top),
        Pos2::new(rect.right() - margin_right, rect.bottom() - margin_bottom),
    );
    let aspect = f64::from(outer_plot.width() / outer_plot.height().max(1.));
    let mut view = match state.view.filter(valid_view) {
        Some(view) => view,
        None => state.natural(figure, aspect),
    };
    if !valid_view(&view) {
        ui.label("Plot range is too large or too narrow to display.");
        return;
    }

    let plot_rect = if figure.equal && !view.x.log && !view.y.log {
        let data_aspect = (view.x.span() / view.y.span()).clamp(0.25, 4.);
        equal_units(outer_plot, data_aspect)
    } else {
        outer_plot
    };

    let to_screen = |view: &View, x: f64, y: f64| -> Pos2 {
        let sx = view.x.share(x) as f32;
        let sy = view.y.share(y) as f32;
        Pos2::new(
            plot_rect.left() + sx * plot_rect.width(),
            plot_rect.bottom() - sy * plot_rect.height(),
        )
    };
    let to_data = |view: &View, pos: Pos2| -> Pos {
        let sx = f64::from((pos.x - plot_rect.left()) / plot_rect.width().max(1.));
        let sy = f64::from((plot_rect.bottom() - pos.y) / plot_rect.height().max(1.));
        [view.x.at(sx), view.y.at(sy)]
    };

    let size = [plot_rect.width(), plot_rect.height()];
    let mut drawn = state.sketch(figure, view, size);

    // Handle dragging takes priority over panning.
    let pointer = response.hover_pos();
    if response.drag_started()
        && let Some(pos) = response.interact_pointer_pos()
    {
        state.dragging_handle = drawn.handles.iter().enumerate().find_map(|(idx, h)| {
            let p = to_screen(&view, h.at[0], h.at[1]);
            (p.distance(pos) <= 11.).then_some(idx)
        });
    }
    if response.drag_stopped() {
        state.dragging_handle = None;
    }

    if let Some(h_idx) = state.dragging_handle
        && response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(handle) = drawn.handles.get(h_idx)
    {
        let data = to_data(&view, pos);
        let apply = |param_idx: usize, mut val: f64, state: &mut State| {
            let param = &figure.params[param_idx];
            if let Some(step) = param.step
                && step > 0.
            {
                val = param.low + ((val - param.low) / step).round() * step;
            }
            state.values[param_idx] = val.clamp(param.low, param.high);
            state.playing[param_idx] = false;
        };
        if let Some(px) = handle.x {
            apply(px, data[0] - handle.from[0], state);
        }
        if let Some(py) = handle.y {
            apply(py, data[1] - handle.from[1], state);
        }
    } else if response.dragged() {
        let delta = response.drag_delta();
        if delta != Vec2::ZERO {
            let dx = f64::from(delta.x / plot_rect.width().max(1.));
            let dy = f64::from(delta.y / plot_rect.height().max(1.));
            let next = View {
                x: view.x.moved(-dx),
                y: view.y.moved(dy),
            };
            if valid_view(&next) {
                view = next;
                state.view = Some(view);
            }
        }
    }

    if response.hovered() {
        let change = ui.input(|input| input.zoom_delta());
        if (change - 1.).abs() > 1e-4 {
            let anchor = pointer.unwrap_or(plot_rect.center());
            let fx =
                f64::from((anchor.x - plot_rect.left()) / plot_rect.width().max(1.)).clamp(0., 1.);
            let fy = f64::from((plot_rect.bottom() - anchor.y) / plot_rect.height().max(1.))
                .clamp(0., 1.);
            let next = View {
                x: view.x.zoomed(fx, f64::from(change)),
                y: view.y.zoomed(fy, f64::from(change)),
            };
            if valid_view(&next) {
                view = next;
                state.view = Some(view);
            }
        }
    }
    if response.double_clicked() {
        state.view = None;
        view = state.natural(figure, aspect);
    }

    // Follow the pointer in the same frame.
    drawn = state.sketch(figure, view, size);

    let painter = ui.painter();
    let visuals = ui.visuals();
    let ink = visuals.text_color();
    let muted = visuals.weak_text_color();
    let grid_color = muted.gamma_multiply(0.22);
    let axis_color = muted.gamma_multiply(0.65);
    let font = egui::FontId::proportional(11.);

    painter.rect_filled(rect, 6., visuals.faint_bg_color);
    let clip = painter.with_clip_rect(plot_rect);

    // 1) Heat maps go underneath grid lines.
    for (_, part) in &drawn.parts {
        if let Part::Heat { columns, shares } = part {
            paint_heat(&clip, plot_rect, *columns, shares, visuals.dark_mode);
        }
    }

    // 2) Grid lines and tick labels.
    let pi = sketch::in_pi(figure);
    let x_ticks = view
        .x
        .ticks((f64::from(plot_rect.width()) / 76.).clamp(4., 10.), pi);
    let y_ticks = view
        .y
        .ticks((f64::from(plot_rect.height()) / 52.).clamp(3., 8.), false);
    for &tx in &x_ticks {
        let sx = to_screen(&view, tx, view.y.low).x;
        if sx < plot_rect.left() - 1. || sx > plot_rect.right() + 1. {
            continue;
        }
        clip.vline(sx, plot_rect.y_range(), Stroke::new(1.0_f32, grid_color));
        let text = if pi { pi_label(tx) } else { label(tx) };
        painter.text(
            Pos2::new(sx, plot_rect.bottom() + 4.),
            egui::Align2::CENTER_TOP,
            text,
            font.clone(),
            muted,
        );
    }
    for &ty in &y_ticks {
        let sy = to_screen(&view, view.x.low, ty).y;
        if sy < plot_rect.top() - 1. || sy > plot_rect.bottom() + 1. {
            continue;
        }
        clip.hline(plot_rect.x_range(), sy, Stroke::new(1.0_f32, grid_color));
        painter.text(
            Pos2::new(plot_rect.left() - 6., sy),
            egui::Align2::RIGHT_CENTER,
            label(ty),
            font.clone(),
            muted,
        );
    }

    // Origin axes when zero lies in the view.
    if !view.x.log && view.x.holds(0.) {
        let sx = to_screen(&view, 0., view.y.low).x;
        clip.vline(sx, plot_rect.y_range(), Stroke::new(1.2_f32, axis_color));
    }
    if !view.y.log && view.y.holds(0.) {
        let sy = to_screen(&view, view.x.low, 0.).y;
        clip.hline(plot_rect.x_range(), sy, Stroke::new(1.2_f32, axis_color));
    }
    painter.rect_stroke(
        plot_rect,
        0.,
        Stroke::new(1.0_f32, muted.gamma_multiply(0.35)),
        egui::StrokeKind::Inside,
    );

    // Axis names.
    if !figure.names[0].is_empty() {
        painter.text(
            Pos2::new(plot_rect.right() - 2., plot_rect.bottom() - 4.),
            egui::Align2::RIGHT_BOTTOM,
            pretty(&figure.names[0]),
            font.clone(),
            muted,
        );
    }
    // The values under the pointer take its corner.
    let read_out = pointer.is_some_and(|p| plot_rect.contains(p));
    if !figure.names[1].is_empty() && !read_out {
        painter.text(
            Pos2::new(plot_rect.left() + 6., plot_rect.top() + 4.),
            egui::Align2::LEFT_TOP,
            pretty(&figure.names[1]),
            font.clone(),
            muted,
        );
    }

    // 3) Paint sketch parts.
    let px_per_x = f64::from(plot_rect.width()) / view.x.span().max(1e-30);
    let px_per_y = f64::from(plot_rect.height()) / view.y.span().max(1e-30);
    let y_zero = to_screen(&view, view.x.low, 0.)
        .y
        .clamp(plot_rect.top(), plot_rect.bottom());

    for &(item_idx, ref part) in &drawn.parts {
        let color = item_color(ui.visuals(), item_idx);
        match part {
            Part::Heat { .. } => {}
            Part::Fill(rects) => {
                let fill = color.gamma_multiply(0.18);
                for &[x0, x1, y0, y1] in rects {
                    let a = to_screen(&view, x0, y1);
                    let b = to_screen(&view, x1, y0);
                    let r = Rect::from_two_pos(a, b).intersect(plot_rect);
                    if r.width() > 0. && r.height() > 0. {
                        clip.rect_filled(r, 0., fill);
                    }
                }
            }
            Part::Band { points, base } => {
                if points.len() < 2 || points.len() != base.len() {
                    continue;
                }
                let fill = color.gamma_multiply(0.2);
                let mut mesh = Mesh::default();
                for (i, ([x, y], b)) in points.iter().zip(base).enumerate() {
                    let top_p = to_screen(&view, *x, *y);
                    let bot_p = to_screen(&view, *x, *b);
                    mesh.colored_vertex(top_p, fill);
                    mesh.colored_vertex(bot_p, fill);
                    if i > 0 {
                        let k = (i * 2) as u32;
                        mesh.add_triangle(k - 2, k - 1, k);
                        mesh.add_triangle(k - 1, k + 1, k);
                    }
                }
                clip.add(egui::Shape::mesh(mesh));
            }
            Part::Line { points, weight } => {
                if points.len() < 2 {
                    continue;
                }
                let screen: Vec<Pos2> = points
                    .iter()
                    .map(|&[x, y]| to_screen(&view, x, y))
                    .collect();
                match weight {
                    Weight::Strong => {
                        clip.add(egui::Shape::line(screen, Stroke::new(2.2_f32, color)));
                    }
                    Weight::Thin => {
                        clip.add(egui::Shape::line(screen, Stroke::new(1.3_f32, color)));
                    }
                    Weight::Dashed => {
                        dashed_line(&clip, &screen, Stroke::new(1.6_f32, color));
                    }
                    Weight::Faint => {
                        clip.add(egui::Shape::line(
                            screen,
                            Stroke::new(1.0_f32, color.gamma_multiply(0.32)),
                        ));
                    }
                }
            }
            Part::Stem(at) => {
                let top = to_screen(&view, at[0], at[1]);
                let base = Pos2::new(top.x, y_zero);
                clip.line_segment(
                    [base, top],
                    Stroke::new(1.6_f32, color.gamma_multiply(0.75)),
                );
                clip.circle_filled(top, 3.5, color);
            }
            Part::Dot { at, open } => {
                let p = to_screen(&view, at[0], at[1]);
                if *open {
                    clip.circle_filled(p, 4., visuals.faint_bg_color);
                    clip.circle_stroke(p, 4., Stroke::new(1.8_f32, color));
                } else {
                    clip.circle_filled(p, 4., color);
                }
            }
            Part::Arrow { from, to, text } => {
                let a = to_screen(&view, from[0], from[1]);
                let b = to_screen(&view, to[0], to[1]);
                arrow(&clip, a, b, 2.2_f32, color);
                if !text.is_empty() {
                    let mid = a.lerp(b, 0.55) + Vec2::new(6., -8.);
                    clip.text(mid, egui::Align2::LEFT_BOTTOM, text, font.clone(), color);
                }
            }
            Part::Arrows(arrows) => {
                for &(place, [u, v], strength) in arrows {
                    if strength < 1e-6 {
                        continue;
                    }
                    let screen = to_screen(&view, place[0], place[1]);
                    let dir = Vec2::new((u * px_per_x) as f32, -(v * px_per_y) as f32);
                    if dir.length() < 1e-6 {
                        continue;
                    }
                    let unit = dir.normalized();
                    let length = 14. * (0.35 + 0.65 * strength);
                    arrow(
                        &clip,
                        screen - unit * (length * 0.5),
                        screen + unit * (length * 0.5),
                        1.4_f32,
                        color.gamma_multiply(0.42 + 0.58 * strength),
                    );
                }
            }
            Part::Slopes(strokes) => {
                let stroke = Stroke::new(1.2_f32, color.gamma_multiply(0.55));
                for &(place, slope) in strokes {
                    let screen = to_screen(&view, place[0], place[1]);
                    let dir = Vec2::new(px_per_x as f32, -(slope * px_per_y) as f32);
                    if dir.length() < 1e-6 {
                        continue;
                    }
                    let half = dir.normalized() * 7.;
                    clip.line_segment([screen - half, screen + half], stroke);
                }
            }
            Part::Text { at, text } => {
                let p = to_screen(&view, at[0], at[1]);
                clip.text(
                    p + Vec2::new(7., -6.),
                    egui::Align2::LEFT_BOTTOM,
                    text,
                    font.clone(),
                    ink,
                );
            }
        }
    }

    // 4) Draggable handles (points, vector tips, flow origins, tangent points).
    let mut hovering_handle = false;
    for (idx, handle) in drawn.handles.iter().enumerate() {
        let p = to_screen(&view, handle.at[0], handle.at[1]);
        let color = item_color(ui.visuals(), handle.item);
        let active =
            state.dragging_handle == Some(idx) || pointer.is_some_and(|ptr| ptr.distance(p) <= 11.);
        if active {
            hovering_handle = true;
        }
        let radius = if active { 6.5 } else { 5. };
        clip.circle_filled(p, radius, visuals.faint_bg_color);
        clip.circle_stroke(p, radius, Stroke::new(2.0_f32, color));
    }
    if hovering_handle || state.dragging_handle.is_some() {
        ui.ctx()
            .set_cursor_icon(if state.dragging_handle.is_some() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
    }

    // 5) Roots, turning points and crossings.
    let pointer_in_plot = pointer.filter(|p| plot_rect.contains(*p));
    let mut nearby: Option<(Pos2, String)> = None;
    if !state.hide_marks {
        for mark in &drawn.marks {
            let p = to_screen(&view, mark.at[0], mark.at[1]);
            let color = item_color(ui.visuals(), mark.item);
            clip.circle_filled(p, 3.5, visuals.faint_bg_color);
            clip.circle_stroke(p, 3.5, Stroke::new(1.5_f32, color));
            if pointer_in_plot.is_some_and(|ptr| ptr.distance(p) < 9.) {
                nearby = Some((p, mark.text()));
            }
        }
    }

    // 6) Hover readout.
    if let Some(ptr) = pointer_in_plot
        && state.dragging_handle.is_none()
    {
        if let Some((p, text)) = nearby {
            let galley = painter.layout_no_wrap(text, font.clone(), ink);
            let at = Rect::from_min_size(p + Vec2::new(8., -galley.size().y - 8.), galley.size())
                .expand(4.);
            painter.rect_filled(at, 4., visuals.extreme_bg_color);
            painter.galley(at.min + Vec2::splat(4.), galley, ink);
        } else {
            let [x, y] = to_data(&view, ptr);
            let curves: Vec<(usize, &crate::formula::Expr)> = figure
                .items
                .iter()
                .enumerate()
                .filter_map(|(i, item)| Some((i, sketch::over_x(item, i, &drawn.curves)?)))
                .collect();
            if !curves.is_empty() {
                painter.vline(ptr.x, plot_rect.y_range(), Stroke::new(1.0_f32, muted));
                let mut vals = figure.values(&state.values);
                vals[figure.x] = x;
                let x_name = if figure.names[0].is_empty() {
                    "x"
                } else {
                    figure.names[0].as_str()
                };
                let mut readout = vec![(ink, format!("{} = {}", pretty(x_name), label(x)))];
                for (index, expr) in curves {
                    let cy = expr.eval(&vals);
                    if cy.is_finite() && view.y.holds(cy) {
                        clip.circle_filled(
                            to_screen(&view, x, cy),
                            3.5,
                            item_color(ui.visuals(), index),
                        );
                    }
                    let slope_note = match &figure.items[index].shape {
                        Shape::Curve {
                            slope: Some(df), ..
                        } => {
                            let m = df.eval(&vals);
                            if m.is_finite() {
                                format!(" (slope {})", label(m))
                            } else {
                                String::new()
                            }
                        }
                        _ => String::new(),
                    };
                    // The colour says which curve it is.
                    readout.push((
                        item_color(visuals, index),
                        format!("{}{slope_note}", label(cy)),
                    ));
                }
                chip(painter, visuals, plot_rect, &readout);
            } else {
                let place = (ink, format!("({}, {})", label(x), label(y)));
                chip(painter, visuals, plot_rect, &[place]);
            }
        }
    }

    plane_footer(ui, figure, state, &drawn);
}

/// Values in the top left corner of a graph, each after a dot in its colour but for the first,
/// on a ground of their own so that curves don't run through them.
fn chip(
    painter: &egui::Painter,
    visuals: &egui::Visuals,
    plot: Rect,
    values: &[(Color32, String)],
) {
    const DOT: f32 = 11.;
    const GAP: f32 = 12.;
    let font = egui::FontId::proportional(11.);
    let ink = visuals.text_color();
    let start = plot.left_top() + Vec2::new(14., 11.);
    let room = plot.width() - 28.;
    let mut pieces = Vec::new();
    let (mut x, mut y, mut wide, mut line) = (0., 0., 0_f32, 0_f32);
    for (index, (color, text)) in values.iter().enumerate() {
        let galley = painter.layout_no_wrap(text.clone(), font.clone(), ink);
        let dot = if index == 0 { 0. } else { DOT };
        let width = dot + galley.size().x;
        line = line.max(galley.size().y);
        if x > 0. && x + width > room {
            (x, y) = (0., y + line + 3.);
        }
        pieces.push((start + Vec2::new(x, y), dot, *color, galley));
        wide = wide.max(x + width);
        x += width + GAP;
    }
    let ground = Rect::from_min_size(start, Vec2::new(wide, y + line));
    painter.rect_filled(ground.expand2(Vec2::new(7., 4.)), 4., visuals.panel_fill);
    for (at, dot, color, galley) in pieces {
        if dot > 0. {
            painter.circle_filled(at + Vec2::new(3.5, line / 2.), 3.5, color);
        }
        painter.galley(at + Vec2::new(dot, 0.), galley, ink);
    }
}

fn plane_footer(ui: &mut egui::Ui, figure: &Figure, state: &mut State, drawn: &Sketch) {
    legend(ui, figure, &drawn.notes);
    ui.horizontal_wrapped(|ui| {
        if state.view.is_some() && crate::widgets::small_button(ui, "Reset view").clicked() {
            state.view = None;
        }
        let mut show = !state.hide_marks;
        if !drawn.marks.is_empty()
            && ui
                .checkbox(&mut show, RichText::new("Roots and turning points").small())
                .changed()
        {
            state.hide_marks = !show;
        }
        let hint = if drawn.handles.is_empty() {
            "Drag to pan · Ctrl+scroll to zoom · double-click to reset"
        } else {
            "Drag handles to adjust · drag canvas to pan · Ctrl+scroll to zoom · double-click to reset"
        };
        ui.label(RichText::new(hint).small().weak());
    });
}

/// A swatch and the line as written for each item, with any computed value after it.
fn legend(ui: &mut egui::Ui, figure: &Figure, notes: &[String]) {
    ui.horizontal_wrapped(|ui| {
        for (index, item) in figure.items.iter().enumerate() {
            let color = item_color(ui.visuals(), index);
            let (swatch, _) = ui.allocate_exact_size(Vec2::new(16., 12.), egui::Sense::hover());
            ui.painter().line_segment(
                [swatch.left_center(), swatch.right_center()],
                Stroke::new(2.5_f32, color),
            );
            let note = notes.get(index).map(String::as_str).unwrap_or_default();
            ui.label(RichText::new(format!("{}{note}", pretty(&item.label))).small());
            ui.add_space(10.);
        }
    });
}

struct Surface {
    params: Vec<f64>,
    mesh: crate::cad::view::Prepared,
    range: (f64, f64),
}

/// Surface-nets mesher for implicit 3D solids `f(x, y, z) = 0`.
fn mesh_implicit_solid(
    f: &crate::formula::Expr,
    figure: &Figure,
    base: &[f64],
    (x0, x1): (f64, f64),
    (y0, y1): (f64, f64),
    (z0, z1): (f64, f64),
    n: usize,
) -> crate::cad::solid::Mesh {
    use crate::cad::solid::Mesh as SolidMesh;
    let dims = n + 1;
    let mut vals = base.to_vec();
    let mut grid = vec![0f32; dims * dims * dims];
    let g_idx = |i: usize, j: usize, k: usize| i + j * dims + k * dims * dims;
    for k in 0..dims {
        vals[figure.z] = z0 + (z1 - z0) * k as f64 / n as f64;
        for j in 0..dims {
            vals[figure.y] = y0 + (y1 - y0) * j as f64 / n as f64;
            for i in 0..dims {
                vals[figure.x] = x0 + (x1 - x0) * i as f64 / n as f64;
                let v = f.eval(&vals);
                grid[g_idx(i, j, k)] = if v.is_finite() { v as f32 } else { 1.0 };
            }
        }
    }
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let corner_offset = |c: usize| [c & 1, (c >> 1) & 1, c >> 2];
    let c_idx = |i: usize, j: usize, k: usize| i + j * n + k * n * n;
    let mut vertex = vec![u32::MAX; n * n * n];
    let mut mesh = SolidMesh::default();
    let dx = (x1 - x0) / n as f64;
    let dy = (y1 - y0) / n as f64;
    let dz = (z1 - z0) / n as f64;
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let corners: [f32; 8] = std::array::from_fn(|c| {
                    let o = corner_offset(c);
                    grid[g_idx(i + o[0], j + o[1], k + o[2])]
                });
                let inside = corners.iter().filter(|v| **v < 0.).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut count) = ([0f64; 3], 0.);
                for (a, b) in EDGES {
                    let (va, vb) = (corners[a], corners[b]);
                    if (va < 0.) == (vb < 0.) {
                        continue;
                    }
                    let t = f64::from(va / (va - vb));
                    let (pa, pb) = (corner_offset(a), corner_offset(b));
                    for axis in 0..3 {
                        sum[axis] += pa[axis] as f64 + (pb[axis] as f64 - pa[axis] as f64) * t;
                    }
                    count += 1.;
                }
                vertex[c_idx(i, j, k)] = mesh.positions.len() as u32;
                mesh.positions.push([
                    (x0 + (i as f64 + sum[0] / count) * dx) as f32,
                    (y0 + (j as f64 + sum[1] / count) * dy) as f32,
                    (z0 + (k as f64 + sum[2] / count) * dz) as f32,
                ]);
            }
        }
    }
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let base_p = [i, j, k];
                let here = grid[g_idx(i, j, k)];
                for axis in 0..3 {
                    let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
                    if base_p[axis] >= n
                        || base_p[b] == 0
                        || base_p[c] == 0
                        || base_p[b] >= n
                        || base_p[c] >= n
                    {
                        continue;
                    }
                    let mut next = base_p;
                    next[axis] += 1;
                    if (here < 0.) == (grid[g_idx(next[0], next[1], next[2])] < 0.) {
                        continue;
                    }
                    let cell_at = |db: usize, dc: usize| {
                        let mut idx = base_p;
                        idx[b] = idx[b] + db - 1;
                        idx[c] = idx[c] + dc - 1;
                        vertex[c_idx(idx[0], idx[1], idx[2])]
                    };
                    let quad = [cell_at(0, 0), cell_at(1, 0), cell_at(1, 1), cell_at(0, 1)];
                    if quad.contains(&u32::MAX) {
                        continue;
                    }
                    let [q0, q1, q2, q3] = if here < 0. {
                        quad
                    } else {
                        [quad[0], quad[3], quad[2], quad[1]]
                    };
                    mesh.triangles.push([q0, q1, q2]);
                    mesh.triangles.push([q0, q2, q3]);
                }
            }
        }
    }
    mesh
}

fn prepare_surface(figure: &Figure, params: &[f64]) -> Option<Surface> {
    use crate::cad::{solid::Mesh as SolidMesh, view};
    let values = figure.values(params);
    let (x0, x1) = figure.x_range;
    let (y0, y1) = figure.y_range.unwrap_or(figure.x_range);
    let (z0, z1) = figure.z_range.unwrap_or(figure.x_range);
    let n = 64usize;
    let mut mesh = SolidMesh::default();
    let (mut z_low, mut z_high) = (f64::INFINITY, f64::NEG_INFINITY);

    // Explicit surfaces z = f(x, y).
    let mut grids = Vec::new();
    for item in &figure.items {
        let Shape::Surface { f } = &item.shape else {
            continue;
        };
        let mut vals = values.clone();
        let grid: Vec<f64> = (0..=n)
            .flat_map(|j| (0..=n).map(move |i| (i, j)))
            .map(|(i, j)| {
                vals[figure.x] = x0 + (x1 - x0) * i as f64 / n as f64;
                vals[figure.y] = y0 + (y1 - y0) * j as f64 / n as f64;
                let z = f.eval(&vals);
                if z.is_finite() {
                    z_low = z_low.min(z);
                    z_high = z_high.max(z);
                }
                z
            })
            .collect();
        grids.push(grid);
    }
    if !grids.is_empty() && z_low.is_finite() && (z_high - z_low).is_finite() {
        let span = (x1 - x0).max(y1 - y0);
        let scale = if z_high - z_low > 1e-12 {
            0.6 * span / (z_high - z_low)
        } else {
            1.
        };
        let middle = z_low + (z_high - z_low) / 2.;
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
    }

    // Implicit solids f(x, y, z) = 0.
    for item in &figure.items {
        let Shape::Solid { f } = &item.shape else {
            continue;
        };
        let solid = mesh_implicit_solid(f, figure, &values, (x0, x1), (y0, y1), (z0, z1), 32);
        if !solid.triangles.is_empty() {
            let offset = mesh.positions.len() as u32;
            for p in &solid.positions {
                z_low = z_low.min(f64::from(p[2]));
                z_high = z_high.max(f64::from(p[2]));
            }
            mesh.positions.extend(solid.positions);
            mesh.triangles.extend(
                solid
                    .triangles
                    .into_iter()
                    .map(|[a, b, c]| [a + offset, b + offset, c + offset]),
            );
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

/// 3D viewport supporting surfaces, implicit solids, and 3D curves/vectors/points.
/// Small arrows in the corner that say which way each axis of a turned surface runs.
fn directions(
    painter: &egui::Painter,
    rect: Rect,
    figure: &Figure,
    (yaw, pitch): (f32, f32),
    color: Color32,
) {
    let (sy, cy) = yaw.to_radians().sin_cos();
    let (sp, cp) = pitch.to_radians().sin_cos();
    let center = rect.left_bottom() + Vec2::new(48., -44.);
    // Seen by the camera of `cad::view`: how far each axis goes right, then up.
    let axes = [[cy, -sy * sp], [sy, cy * sp], [0., cp]];
    for ([right, up], name) in axes.into_iter().zip(&figure.names) {
        let along = Vec2::new(right, -up);
        let tip = center + along * 26.;
        arrow(painter, center, tip, 1.3, color);
        // An axis that points at the reader has no room for its name.
        if along.length() > 0.25 {
            painter.text(
                tip + along.normalized() * 9.,
                egui::Align2::CENTER_CENTER,
                pretty(name),
                egui::FontId::proportional(11.),
                color,
            );
        }
    }
}

fn space(ui: &mut egui::Ui, figure: &Figure, state: &mut State, key: u64) {
    use crate::cad::view;
    let has_mesh_shape = figure
        .items
        .iter()
        .any(|i| matches!(i.shape, Shape::Surface { .. } | Shape::Solid { .. }));
    if has_mesh_shape
        && state
            .prepared
            .as_ref()
            .is_none_or(|surface| surface.params != state.values)
    {
        state.prepared = prepare_surface(figure, &state.values);
    }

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

    let bg_color = ui.visuals().faint_bg_color;
    let weak_color = ui.visuals().weak_text_color();
    let text_color = ui.visuals().text_color();
    ui.painter().rect_filled(rect, 6., bg_color);

    let (x0, x1) = figure.x_range;
    let (y0, y1) = figure.y_range.unwrap_or(figure.x_range);
    let mut z_range = figure.z_range.unwrap_or(figure.x_range);

    if has_mesh_shape {
        if let Some(prepared) = &state.prepared {
            z_range = prepared.range;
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
            if state.image.as_ref().is_none_or(|(k, _, _)| *k != image_key)
                && ui.is_rect_visible(rect)
            {
                let color = item_color(ui.visuals(), 0);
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
                        let texture = ui.ctx().load_texture(
                            "plot-surface",
                            image,
                            egui::TextureOptions::LINEAR,
                        );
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
            directions(ui.painter(), rect, figure, (yaw, pitch), weak_color);
        } else {
            state.image = None;
            ui.label(
                RichText::new("Plot: no finite surface in this range")
                    .small()
                    .weak(),
            );
        }
    }

    // Draw 3D curves, vectors, outlines, and points using the same orbit camera.
    let mut vals = figure.values(&state.values);
    let mut wire_points: Vec<[f64; 3]> = Vec::new();
    let mut wire_curves: Vec<(usize, Vec<[f64; 3]>)> = Vec::new();
    let mut wire_vectors: Vec<(usize, [f64; 3], [f64; 3], String)> = Vec::new();
    let mut wire_dots: Vec<(usize, [f64; 3], String)> = Vec::new();

    for (idx, item) in figure.items.iter().enumerate() {
        match &item.shape {
            Shape::Path { at, .. } if at.len() == 3 => {
                let pts: Vec<[f64; 3]> = sketch::space_path(figure, &item.shape, &mut vals)
                    .into_iter()
                    .filter(|p| p.len() == 3 && p.iter().all(|v| v.is_finite()))
                    .map(|p| [p[0], p[1], p[2]])
                    .collect();
                wire_points.extend(&pts);
                wire_curves.push((idx, pts));
            }
            Shape::Point { at } if at.len() == 3 => {
                let p = [at[0].eval(&vals), at[1].eval(&vals), at[2].eval(&vals)];
                if p.iter().all(|v| v.is_finite()) {
                    wire_points.push(p);
                    wire_dots.push((idx, p, pretty(&item.label)));
                }
            }
            Shape::Vector { from, along } if along.len() == 3 => {
                let f = [
                    from.first().map_or(0., |e| e.eval(&vals)),
                    from.get(1).map_or(0., |e| e.eval(&vals)),
                    from.get(2).map_or(0., |e| e.eval(&vals)),
                ];
                let t = [
                    f[0] + along[0].eval(&vals),
                    f[1] + along[1].eval(&vals),
                    f[2] + along[2].eval(&vals),
                ];
                if f.iter().chain(&t).all(|v| v.is_finite()) {
                    wire_points.push(f);
                    wire_points.push(t);
                    wire_vectors.push((idx, f, t, pretty(&item.label)));
                }
            }
            Shape::Outline { points, closed } if points.iter().any(|p| p.len() == 3) => {
                let mut pts: Vec<[f64; 3]> = points
                    .iter()
                    .map(|p| {
                        [
                            p.first().map_or(0., |e| e.eval(&vals)),
                            p.get(1).map_or(0., |e| e.eval(&vals)),
                            p.get(2).map_or(0., |e| e.eval(&vals)),
                        ]
                    })
                    .filter(|p| p.iter().all(|v| v.is_finite()))
                    .collect();
                if *closed && let Some(&first) = pts.first() {
                    pts.push(first);
                }
                wire_points.extend(&pts);
                wire_curves.push((idx, pts));
            }
            _ => {}
        }
    }

    if !wire_curves.is_empty() || !wire_vectors.is_empty() || !wire_dots.is_empty() {
        let mut mins = [f64::INFINITY; 3];
        let mut maxs = [f64::NEG_INFINITY; 3];
        for p in &wire_points {
            for a in 0..3 {
                mins[a] = mins[a].min(p[a]);
                maxs[a] = maxs[a].max(p[a]);
            }
        }
        if !mins[0].is_finite() {
            mins = [-1., -1., -1.];
            maxs = [1., 1., 1.];
        }
        let center = [
            0.5 * (mins[0] + maxs[0]),
            0.5 * (mins[1] + maxs[1]),
            0.5 * (mins[2] + maxs[2]),
        ];
        let radius = ((maxs[0] - mins[0])
            .max(maxs[1] - mins[1])
            .max(maxs[2] - mins[2])
            * 0.55)
            .max(1e-6);
        let yr = f64::from(yaw).to_radians();
        let pr = f64::from(pitch).to_radians();
        let (cy, sy) = (yr.cos(), yr.sin());
        let (cp, sp) = (pr.cos(), pr.sin());
        let scale = f64::from(rect.width().min(rect.height())) * 0.42 * f64::from(zoom) / radius;
        let project = |p: [f64; 3]| -> Pos2 {
            let x = p[0] - center[0];
            let y = p[1] - center[1];
            let z = p[2] - center[2];
            let rx = x * cy - y * sy;
            let ry = x * sy + y * cy;
            let py = ry * sp + z * cp;
            Pos2::new(
                rect.center().x + (rx * scale) as f32,
                rect.center().y - (py * scale) as f32,
            )
        };
        let clip = ui.painter().with_clip_rect(rect);
        let axis_stroke = Stroke::new(1.0_f32, weak_color.gamma_multiply(0.45));
        let origin = project([0., 0., 0.]);
        let font = egui::FontId::proportional(11.);
        for (end, axis_name) in [
            ([radius, 0., 0.], figure.names[0].as_str()),
            ([0., radius, 0.], figure.names[1].as_str()),
            ([0., 0., radius], figure.names[2].as_str()),
        ] {
            let tip = project(end);
            clip.line_segment([origin, tip], axis_stroke);
            clip.text(
                tip + Vec2::new(4., -2.),
                egui::Align2::LEFT_CENTER,
                pretty(axis_name),
                font.clone(),
                weak_color,
            );
        }
        for (idx, pts) in wire_curves {
            if pts.len() >= 2 {
                let color = item_color(ui.visuals(), idx);
                let screen: Vec<Pos2> = pts.into_iter().map(project).collect();
                clip.add(egui::Shape::line(screen, Stroke::new(2.2_f32, color)));
            }
        }
        for (idx, from, to, text) in wire_vectors {
            let color = item_color(ui.visuals(), idx);
            let a = project(from);
            let b = project(to);
            arrow(&clip, a, b, 2.2_f32, color);
            clip.text(
                b + Vec2::new(6., -4.),
                egui::Align2::LEFT_BOTTOM,
                text,
                font.clone(),
                color,
            );
        }
        for (idx, p, text) in wire_dots {
            let color = item_color(ui.visuals(), idx);
            let sp = project(p);
            clip.circle_filled(sp, 4., color);
            clip.text(
                sp + Vec2::new(6., -4.),
                egui::Align2::LEFT_BOTTOM,
                text,
                font.clone(),
                text_color,
            );
        }
    }

    let notes = vec![String::new(); figure.items.len()];
    legend(ui, figure, &notes);
    ui.label(
        RichText::new(format!(
            "{} from {} to {}, {} from {} to {}, {} from {} to {} · \
             drag to turn · Ctrl+scroll to zoom · double-click to reset",
            pretty(&figure.names[0]),
            label(x0),
            label(x1),
            pretty(&figure.names[1]),
            label(y0),
            label(y1),
            pretty(&figure.names[2]),
            label(z_range.0),
            label(z_range.1),
        ))
        .small()
        .weak(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disc_is_traced_with_its_area() {
        let figure = spec::parse("x^2 + y^2 <= 4");
        assert!(figure.problems.is_empty());
        let Shape::Implicit { f, .. } = &figure.items[0].shape else {
            panic!()
        };
        let mut values = figure.values(&[]);
        let view = View {
            x: sketch::Axis::new((-3., 3.), false),
            y: sketch::Axis::new((-3., 3.), false),
        };
        let found = sketch::contour(
            &mut |x, y| {
                values[figure.x] = x;
                values[figure.y] = y;
                f.eval(&values)
            },
            &view,
            (90, 90),
            true,
        );
        let area: f64 = found
            .strips
            .iter()
            .map(|[a, b, c, d]| (b - a) * (d - c))
            .sum();
        assert!((area - 4. * std::f64::consts::PI).abs() < 0.05, "{area}");
        assert!(
            found
                .lines
                .iter()
                .flatten()
                .all(|[x, y]| (x.hypot(*y) - 2.).abs() < 0.02)
        );
    }

    #[test]
    fn ticks_use_round_steps() {
        assert_eq!(sketch::tick_step(10., 5.), 2.);
        assert_eq!(sketch::tick_step(1., 4.), 0.2);
        assert_eq!(sketch::tick_step(300., 6.), 50.);
        assert_eq!(label(0.25), "0.25");
        assert_eq!(label(3.0), "3");
    }

    #[test]
    fn marks_find_roots_turns_and_crossings() {
        let figure = spec::parse("y = x^2 - 1\ny = x + 1\nx from -3 to 3");
        assert!(figure.problems.is_empty());
        let values = figure.values(&[]);
        let view = View {
            x: sketch::Axis::new((-3., 3.), false),
            y: sketch::Axis::new((-5., 10.), false),
        };
        let drawn = sketch::sketch(&figure, &values, &view, [400., 300.]);
        assert!(
            drawn
                .marks
                .iter()
                .any(|m| m.name == "root" && (m.at[0] + 1.).abs() < 1e-4)
        );
        assert!(
            drawn
                .marks
                .iter()
                .any(|m| m.name == "root" && (m.at[0] - 1.).abs() < 1e-4)
        );
        assert!(
            drawn.marks.iter().any(|m| m.name == "minimum"
                && m.at[0].abs() < 1e-4
                && (m.at[1] + 1.).abs() < 1e-4)
        );
        assert!(drawn.marks.iter().any(|m| m.name == "crossing"
            && (m.at[0] - 2.).abs() < 1e-4
            && (m.at[1] - 3.).abs() < 1e-4));
    }

    #[test]
    fn plane_figures_keep_their_shape() {
        let figure = spec::parse("(cos(t), sin(t))");
        assert!(figure.problems.is_empty());
        let values = figure.values(&[]);
        let view = sketch::natural(&figure, &values, 2.);
        assert!(((view.x.span() / view.y.span()) - 2.).abs() < 1e-6);
    }

    #[test]
    fn ticks_are_bounded_and_the_field_stays_round_at_the_height_limit() {
        for (lo, hi) in [(0., 1e-24), (1e16, 1e16 + 2.), (-1e-30, 1e-30)] {
            let axis = sketch::Axis::new((lo, hi), false);
            let values = axis.ticks(7., false);
            assert!(!values.is_empty() && values.len() <= 20);
            assert!(values.iter().all(|x| x.is_finite()));
        }
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(764., 484.));
        let field = equal_units(bounds, 1.);
        assert_eq!(field.size(), Vec2::splat(484.));
        assert_eq!(bounds.center(), field.center());
        assert!(!valid_view(&View {
            x: sketch::Axis::new((0., 0.), false),
            y: sketch::Axis::new((1., 2.), false),
        }));
        assert!(!valid_view(&View {
            x: sketch::Axis::new((0., 2.), false),
            y: sketch::Axis::new((1., f64::INFINITY), false),
        }));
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

    #[test]
    fn moved_sliders_are_written_into_the_source() {
        let source = "a = 1 from 0 to 3\ny = a*x + b";
        let figure = spec::parse(source);
        let mut values: Vec<f64> = figure.params.iter().map(|p| p.value).collect();
        assert_eq!(with_values(source, &figure, &values), source);
        for (param, value) in figure.params.iter().zip(&mut values) {
            *value = if param.name == "a" { 2.5 } else { -4. };
        }
        let kept = with_values(source, &figure, &values);
        assert_eq!(
            kept,
            "a = 2.5 from 0 to 3\ny = a*x + b\nb = -4 from -10 to 10"
        );
        let again = spec::parse(&kept);
        assert!(again.problems.is_empty());
        assert!(again.params.iter().any(|p| p.name == "b" && p.value == -4.));
    }

    #[test]
    fn a_graph_is_worked_out_again_only_when_something_changed() {
        let figure = spec::parse("a = 1 from 0 to 3\ny = a*x");
        let mut state = State {
            values: vec![1.],
            ..Default::default()
        };
        let view = state.natural(&figure, 1.5);
        let first = state.sketch(&figure, view, [300., 200.]);
        assert!(Arc::ptr_eq(
            &first,
            &state.sketch(&figure, view, [300., 200.])
        ));
        state.values[0] = 2.;
        assert!(!Arc::ptr_eq(
            &first,
            &state.sketch(&figure, view, [300., 200.])
        ));
    }
}
