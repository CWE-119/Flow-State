//! Paints marks onto the page.
use super::*;
use surface::Place;

pub(super) fn sticky(painter: &egui::Painter, rect: Rect, paper: Color32, scale: f32) {
    painter.add(
        egui::epaint::Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(46),
        }
        .as_shape(rect, 3.),
    );
    painter.rect_filled(rect, 3. * scale, paper);
    let band = Rect::from_min_size(rect.min, vec2(rect.width(), 5. * scale));
    painter.rect_filled(band, 0., theme::surface(paper, STICKY_INK, 0.1));
}

/// Where marks are drawn: over the text and, for highlights, under it as well.
pub(super) struct Easel {
    pub painter: egui::Painter,
    pub under: Vec<egui::Shape>,
    /// The page's text colour.
    pub ink: Color32,
}

/// Draws one mark. `by` is how far its block of text has moved.
pub(super) fn draw(easel: &mut Easel, mark: &Mark, place: Place, by: f32) {
    let Easel {
        painter,
        under,
        ink: page_ink,
    } = easel;
    let page_ink = *page_ink;
    let color = if mark.page_ink { page_ink } else { mark.color }.gamma_multiply(mark.opacity);
    let width = (mark.width * place.scale).max(0.6);
    let stroke = Stroke::new(width, color);
    let out = |point: Pos2| place.out(point, by);
    let line = |points: Vec<Pos2>| match mark.dash {
        Dash::Solid => {
            painter.add(egui::Shape::line(points, stroke));
        }
        Dash::Dashed => {
            let dash = 5. + width * 2.;
            painter.extend(egui::Shape::dashed_line(&points, stroke, dash, dash * 0.7));
        }
        Dash::Dotted => {
            painter.extend(egui::Shape::dotted_line(
                &points,
                color,
                width * 2.2 + 2.,
                width * 0.6,
            ));
        }
    };
    match &mark.shape {
        Shape::Stroke {
            pressure,
            highlighter,
            ..
        } => {
            let curve = mark.curve();
            let ends = [curve.first(), curve.last()];
            if curve.len() == 1 {
                painter.circle_filled(out(curve[0].at), width * 0.6, color);
                return;
            }
            if *highlighter {
                // Most of the colour goes under the text, so the text keeps its own. The rest
                // on top still shows where a box or a picture covers the paper.
                let path: Vec<Pos2> = curve.iter().map(|point| out(point.at)).collect();
                let share = |share: f32| Stroke::new(width, color.gamma_multiply(share));
                under.push(egui::Shape::line(path.clone(), share(0.9)));
                painter.add(egui::Shape::line(path, share(0.65)));
            } else if pressure.is_empty() {
                line(curve.iter().map(|point| out(point.at)).collect());
            } else {
                let shown: Vec<ink::Point> = curve
                    .iter()
                    .map(|point| ink::Point {
                        at: out(point.at),
                        ..*point
                    })
                    .collect();
                let feather = 1. / painter.ctx().pixels_per_point();
                painter.add(ink::ribbon(&shown, width, color, feather));
            }
            // A see-through line would show its round ends twice.
            if !highlighter && mark.opacity > 0.99 && mark.dash == Dash::Solid && width > 1.5 {
                for end in ends.into_iter().flatten() {
                    painter.circle_filled(out(end.at), width * 0.5 * end.share, color);
                }
            }
        }
        Shape::Line { ends, arrow } => {
            let [from, to] = ends.map(out);
            line(vec![from, to]);
            if *arrow {
                let head = ink::arrow_head(from, to, width);
                painter.add(egui::Shape::line(head.to_vec(), stroke));
                painter.circle_filled(to, width * 0.5, color);
            }
        }
        Shape::Rect(rect) => {
            let rect = place.rect(*rect, by);
            if mark.filled {
                painter.rect_filled(rect, 2., color.gamma_multiply(0.16));
            }
            if mark.dash == Dash::Solid {
                painter.rect_stroke(rect, 2., stroke, egui::StrokeKind::Middle);
            } else {
                line(mark::corners(rect).to_vec());
            }
        }
        Shape::Ellipse { center, radius } => {
            let (center, radius) = (out(*center), *radius * place.scale);
            let shape = |fill, stroke: Stroke| egui::epaint::EllipseShape {
                center,
                radius,
                fill,
                stroke,
            };
            if mark.filled {
                painter.add(shape(color.gamma_multiply(0.16), Stroke::NONE));
            }
            if mark.dash == Dash::Solid {
                painter.add(shape(Color32::TRANSPARENT, stroke));
            } else {
                line(ink::ellipse(center, radius));
            }
        }
        Shape::Text {
            at,
            text,
            size,
            wrap,
            paper,
        } => {
            let galley = painter.layout(
                text.clone(),
                egui::FontId::proportional(size * place.scale),
                color,
                wrap.map_or(f32::INFINITY, |wrap| wrap * place.scale),
            );
            let padding = if paper.is_some() { STICKY_PADDING } else { 0. };
            let inner = vec2(
                wrap.unwrap_or(galley.size().x / place.scale),
                galley.size().y / place.scale,
            );
            let whole = inner + Vec2::splat(2. * padding);
            let _ = mark.measured.set(whole);
            let corner = out(*at);
            if let Some(paper) = paper {
                let rect = Rect::from_min_size(corner, whole * place.scale);
                sticky(painter, rect, *paper, place.scale);
            }
            painter.galley(corner + Vec2::splat(padding * place.scale), galley, color);
        }
        Shape::Unknown => {}
    }
}
