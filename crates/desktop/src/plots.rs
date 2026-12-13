//! Graphs on the page: a ```plot block draws its curves, with a readout under the pointer.
//!
//! ```plot
//! y = sin(x)
//! y = x^2 / 10
//! x from -6 to 6
//! ```

use crate::checker;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};

const COLORS: [Color32; 5] = [
    Color32::from_rgb(79, 146, 201),
    Color32::from_rgb(214, 120, 40),
    Color32::from_rgb(90, 160, 80),
    Color32::from_rgb(150, 110, 200),
    Color32::from_rgb(200, 80, 110),
];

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

pub fn show(ui: &mut egui::Ui, source: &str) {
    let plot = match checker::plot(source) {
        Ok(plot) => plot,
        Err(message) => {
            ui.label(
                RichText::new(format!("Plot: {message}"))
                    .small()
                    .color(ui.visuals().error_fg_color),
            );
            return;
        }
    };
    let (low, high) = plot.range;
    let samples = 600;
    let mut values = vec![0.; plot.symbols.names.len()];
    let curves: Vec<Vec<(f64, f64)>> = plot
        .curves
        .iter()
        .map(|(_, expr)| {
            (0..=samples)
                .map(|i| {
                    let x = low + (high - low) * i as f64 / samples as f64;
                    values[plot.variable] = x;
                    (x, expr.eval(&values))
                })
                .collect()
        })
        .collect();
    // Fit the y range to the finite values, ignoring blow-ups near poles.
    let mut ys: Vec<f64> = curves
        .iter()
        .flatten()
        .map(|(_, y)| *y)
        .filter(|y| y.is_finite())
        .collect();
    if ys.is_empty() {
        ui.label(
            RichText::new("Plot: no finite values in this range")
                .small()
                .weak(),
        );
        return;
    }
    ys.sort_by(f64::total_cmp);
    let pick = |q: f64| ys[((ys.len() - 1) as f64 * q).round() as usize];
    let (mut bottom, mut top) = (pick(0.01), pick(0.99));
    if (top - bottom).abs() < 1e-9 {
        bottom -= 1.;
        top += 1.;
    }
    let pad = (top - bottom) * 0.08;
    let (bottom, top) = (bottom - pad, top + pad);

    let width = ui.available_width();
    let height = (width * 0.5).clamp(200., 320.) + 18.;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let visuals = ui.visuals();
    let painter = ui.painter_at(rect);
    let ink = visuals.text_color();
    let faint = crate::theme::surface(visuals.panel_fill, ink, 0.1);
    let muted = visuals.weak_text_color();
    painter.rect_filled(rect, 6., visuals.faint_bg_color);
    let plot_rect = Rect::from_min_max(
        rect.min + Vec2::new(44., 10.),
        rect.max - Vec2::new(12., 44.),
    );
    let to_screen = |x: f64, y: f64| {
        Pos2::new(
            plot_rect.left() + ((x - low) / (high - low)) as f32 * plot_rect.width(),
            plot_rect.bottom() - ((y - bottom) / (top - bottom)) as f32 * plot_rect.height(),
        )
    };
    let font = egui::FontId::proportional(11.);
    let x_step = tick_step(high - low, (plot_rect.width() / 80.).max(2.) as f64);
    let mut x = (low / x_step).ceil() * x_step;
    while x <= high + 1e-9 {
        let p = to_screen(x, bottom);
        painter.vline(p.x, plot_rect.y_range(), Stroke::new(1.0_f32, faint));
        painter.text(
            Pos2::new(p.x, plot_rect.bottom() + 4.),
            egui::Align2::CENTER_TOP,
            label(x),
            font.clone(),
            muted,
        );
        x += x_step;
    }
    let y_step = tick_step(top - bottom, (plot_rect.height() / 50.).max(2.) as f64);
    let mut y = (bottom / y_step).ceil() * y_step;
    while y <= top + 1e-9 {
        let p = to_screen(low, y);
        painter.hline(plot_rect.x_range(), p.y, Stroke::new(1.0_f32, faint));
        painter.text(
            Pos2::new(plot_rect.left() - 6., p.y),
            egui::Align2::RIGHT_CENTER,
            label(y),
            font.clone(),
            muted,
        );
        y += y_step;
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
    for (index, points) in curves.iter().enumerate() {
        let color = COLORS[index % COLORS.len()];
        let mut run: Vec<Pos2> = Vec::new();
        let flush = |run: &mut Vec<Pos2>| {
            if run.len() > 1 {
                clip.add(egui::Shape::line(
                    std::mem::take(run),
                    Stroke::new(2.0_f32, color),
                ));
            }
            run.clear();
        };
        let span = top - bottom;
        for &(x, y) in points {
            // Break the line at gaps and poles instead of drawing a vertical streak.
            if !y.is_finite() || y < bottom - span * 4. || y > top + span * 4. {
                flush(&mut run);
                continue;
            }
            run.push(to_screen(x, y));
        }
        flush(&mut run);
    }
    // Legend, in a row under the axis so it never covers a curve.
    let mut legend_x = plot_rect.left();
    let legend_y = rect.bottom() - 11.;
    for (index, (formula, _)) in plot.curves.iter().enumerate() {
        let color = COLORS[index % COLORS.len()];
        let galley = painter.layout_no_wrap(format!("y = {formula}"), font.clone(), ink);
        painter.line_segment(
            [
                Pos2::new(legend_x, legend_y),
                Pos2::new(legend_x + 14., legend_y),
            ],
            Stroke::new(2.0_f32, color),
        );
        let width = galley.size().x;
        painter.galley(
            Pos2::new(legend_x + 19., legend_y - galley.size().y * 0.5),
            galley,
            ink,
        );
        legend_x += width + 36.;
    }
    // Readout at the pointer.
    if let Some(pointer) = response.hover_pos()
        && plot_rect.contains(pointer)
    {
        let x = low + ((pointer.x - plot_rect.left()) / plot_rect.width()) as f64 * (high - low);
        painter.vline(pointer.x, plot_rect.y_range(), Stroke::new(1.0_f32, muted));
        let mut readout = vec![format!("x = {}", label(x))];
        for (index, (_, expr)) in plot.curves.iter().enumerate() {
            let mut values = vec![0.; plot.symbols.names.len()];
            values[plot.variable] = x;
            let y = expr.eval(&values);
            if y.is_finite() && y >= bottom && y <= top {
                let color = COLORS[index % COLORS.len()];
                painter.circle_filled(to_screen(x, y), 3.5, color);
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
    }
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
}
