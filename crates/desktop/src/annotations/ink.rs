//! Geometry of pen strokes: smoothing, thinning out, rubbing away and telling shapes apart.
use eframe::egui::{Color32, Mesh, Pos2, Rect, Vec2, pos2, vec2};
use std::f32::consts::TAU;

/// A point of a drawn line and how wide the line is there, as a share of its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: Pos2,
    pub share: f32,
}

/// A smooth line through `points`, or straight pieces between them.
pub fn curve(points: &[Pos2], pressure: &[f32], straight: bool) -> Vec<Point> {
    let share = |index: usize| pressure.get(index).copied().unwrap_or(1.);
    let mut line: Vec<Point> = Vec::with_capacity(points.len() * 3);
    for (index, &at) in points.iter().enumerate() {
        // Two points in one place have no direction and would upset the curve below.
        if line.last().is_none_or(|last| last.at.distance(at) > 0.05) {
            line.push(Point {
                at,
                share: share(index),
            });
        }
    }
    if straight || line.len() < 3 {
        return line;
    }
    let mut smooth = vec![line[0]];
    for index in 0..line.len() - 1 {
        let (from, to) = (line[index], line[index + 1]);
        // Beyond either end the line carries on the way it was going.
        let before = if index > 0 {
            line[index - 1].at
        } else {
            from.at - (to.at - from.at)
        };
        let after = line
            .get(index + 2)
            .map_or(to.at + (to.at - from.at), |next| next.at);
        let steps = (from.at.distance(to.at) / 3.).ceil().clamp(1., 24.) as u8;
        for step in 1..=steps {
            let t = f32::from(step) / f32::from(steps);
            smooth.push(Point {
                at: catmull_rom(before, from.at, to.at, after, t),
                share: from.share + (to.share - from.share) * t,
            });
        }
    }
    smooth
}

/// The centripetal Catmull-Rom curve from `b` to `c`, which never loops between its points.
fn catmull_rom(a: Pos2, b: Pos2, c: Pos2, d: Pos2, t: f32) -> Pos2 {
    let knot = |from: f32, p: Pos2, q: Pos2| from + p.distance(q).sqrt().max(1e-3);
    let t1 = knot(0., a, b);
    let t2 = knot(t1, b, c);
    let t3 = knot(t2, c, d);
    let t = t1 + (t2 - t1) * t;
    let mix = |p: Pos2, q: Pos2, from: f32, to: f32| p.lerp(q, (t - from) / (to - from));
    let (a1, a2, a3) = (mix(a, b, 0., t1), mix(b, c, t1, t2), mix(c, d, t2, t3));
    let (b1, b2) = (mix(a1, a2, 0., t2), mix(a2, a3, t1, t3));
    mix(b1, b2, t1, t2)
}

/// Drops the points a smooth line does without; `slack` is how far it may move.
pub fn simplify(points: &[Pos2], pressure: &[f32], slack: f32) -> (Vec<Pos2>, Vec<f32>) {
    let keep = essential(points, slack);
    (
        keep.iter().map(|&index| points[index]).collect(),
        if pressure.len() == points.len() {
            keep.iter().map(|&index| pressure[index]).collect()
        } else {
            Vec::new()
        },
    )
}

/// Ramer-Douglas-Peucker: the points that shape the line, in order.
fn essential(points: &[Pos2], slack: f32) -> Vec<usize> {
    if points.len() < 3 {
        return (0..points.len()).collect();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut open = vec![(0, points.len() - 1)];
    while let Some((from, to)) = open.pop() {
        let ends = [points[from], points[to]];
        let far = (from + 1..to)
            .map(|index| (index, distance(&ends, points[index])))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, off)) = far
            && off > slack
        {
            keep[index] = true;
            open.push((from, index));
            open.push((index, to));
        }
    }
    (0..points.len()).filter(|&index| keep[index]).collect()
}

/// How far `point` is from the line through `corners`.
pub fn distance(corners: &[Pos2], point: Pos2) -> f32 {
    match corners {
        [] => f32::INFINITY,
        [only] => only.distance(point),
        _ => corners
            .windows(2)
            .map(|side| {
                let along = side[1] - side[0];
                let length = along.length_sq();
                let t = if length > 0. {
                    ((point - side[0]).dot(along) / length).clamp(0., 1.)
                } else {
                    0.
                };
                (side[0] + along * t).distance_sq(point)
            })
            .fold(f32::INFINITY, f32::min)
            .sqrt(),
    }
}

/// `path` with extra points, so that no two are further apart than `step`.
pub fn walk(path: &[Pos2], step: f32) -> Vec<Pos2> {
    const MOST: f32 = 4_000.;
    let mut dense: Vec<Pos2> = path.first().copied().into_iter().collect();
    for side in path.windows(2) {
        let steps = (side[0].distance(side[1]) / step.max(0.1))
            .ceil()
            .clamp(1., MOST);
        dense.extend((1..=steps as u32).map(|index| side[0].lerp(side[1], index as f32 / steps)));
    }
    dense
}

pub fn length(points: &[Pos2]) -> f32 {
    points
        .windows(2)
        .map(|side| side[0].distance(side[1]))
        .sum()
}

/// The outline of an ellipse, closed.
pub fn ellipse(center: Pos2, radius: Vec2) -> Vec<Pos2> {
    (0..=48_u8)
        .map(|step| center + radius * Vec2::angled(TAU * f32::from(step) / 48.))
        .collect()
}

/// A stroke's points and the pressure at each of them.
type Piece = (Vec<Pos2>, Vec<f32>);

/// What an eraser of this reach leaves of a stroke, or `None` when it doesn't touch it.
pub fn cut(points: &[Pos2], pressure: &[f32], path: &[Pos2], reach: f32) -> Option<Vec<Piece>> {
    if let [only] = points {
        return (distance(path, *only) <= reach).then(Vec::new);
    }
    // Long straight pieces need points of their own near the cut.
    let step = (reach * 0.25).clamp(0.5, 4.);
    let mut dense: Vec<Point> = Vec::new();
    for (index, side) in points.windows(2).enumerate() {
        let share = |index: usize| pressure.get(index).copied().unwrap_or(1.);
        let steps = (side[0].distance(side[1]) / step).ceil().clamp(1., 4_000.);
        for at in 0..steps as u32 {
            let t = at as f32 / steps;
            dense.push(Point {
                at: side[0].lerp(side[1], t),
                share: share(index) + (share(index + 1) - share(index)) * t,
            });
        }
    }
    dense.push(Point {
        at: *points.last()?,
        share: pressure.last().copied().unwrap_or(1.),
    });
    let gone: Vec<bool> = dense
        .iter()
        .map(|point| distance(path, point.at) <= reach)
        .collect();
    if !gone.contains(&true) {
        return None;
    }
    let mut pieces = Vec::new();
    let mut piece: Vec<Point> = Vec::new();
    for (point, gone) in dense.into_iter().zip(gone.into_iter().chain([true])) {
        if gone {
            finish(
                &mut pieces,
                std::mem::take(&mut piece),
                !pressure.is_empty(),
            );
        } else {
            piece.push(point);
        }
    }
    finish(&mut pieces, piece, !pressure.is_empty());
    Some(pieces)
}

fn finish(pieces: &mut Vec<Piece>, piece: Vec<Point>, shares: bool) {
    let points: Vec<Pos2> = piece.iter().map(|point| point.at).collect();
    // Specks left between two passes of the eraser go with it.
    if points.len() < 2 || length(&points) < 1.5 {
        return;
    }
    let pressure: Vec<f32> = if shares {
        piece.iter().map(|point| point.share).collect()
    } else {
        Vec::new()
    };
    pieces.push(simplify(&points, &pressure, 0.2));
}

/// Whether `point` is inside the loop.
pub fn inside(ring: &[Pos2], point: Pos2) -> bool {
    let mut inside = false;
    for (index, a) in ring.iter().enumerate() {
        let b = ring[(index + 1) % ring.len()];
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

/// A filled line of changing width with soft edges.
pub fn ribbon(line: &[Point], width: f32, color: Color32, feather: f32) -> Mesh {
    let mut mesh = Mesh::default();
    if line.len() < 2 {
        return mesh;
    }
    let clear = Color32::TRANSPARENT;
    for (index, point) in line.iter().enumerate() {
        let before = line[index.saturating_sub(1)].at;
        let after = line[(index + 1).min(line.len() - 1)].at;
        let along = (after - before).normalized();
        let side = vec2(-along.y, along.x);
        let half = (width * point.share * 0.5).max(0.2);
        let solid = (half - feather * 0.5).max(0.);
        let edge = solid + feather;
        let first = mesh.vertices.len() as u32;
        for (offset, color) in [
            (-edge, clear),
            (-solid, color),
            (solid, color),
            (edge, clear),
        ] {
            mesh.colored_vertex(point.at + side * offset, color);
        }
        if index > 0 {
            let last = first - 4;
            for lane in 0..3 {
                mesh.add_triangle(last + lane, last + lane + 1, first + lane);
                mesh.add_triangle(last + lane + 1, first + lane, first + lane + 1);
            }
        }
    }
    mesh
}

/// What someone meant to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum Ideal {
    Line([Pos2; 2]),
    Arrow([Pos2; 2]),
    Rect(Rect),
    Ellipse {
        center: Pos2,
        radius: Vec2,
    },
    /// Straight sides through these corners.
    Corners(Vec<Pos2>),
}

/// Reads a rough stroke as a clean shape, or gives up on it.
pub fn recognise(points: &[Pos2]) -> Option<Ideal> {
    let total = length(points);
    if points.len() < 3 || total < 24. {
        return None;
    }
    let bounds = super::mark::around(points);
    let size = bounds.size().length().max(1.);
    let (first, last) = (*points.first()?, *points.last()?);
    let chord = first.distance(last);
    if chord > total * 0.9
        && points
            .iter()
            .all(|point| distance(&[first, last], *point) < chord * 0.07 + 1.)
    {
        return Some(Ideal::Line([first, levelled(first, last)]));
    }
    if chord < total * 0.22 {
        return closed(points, bounds, size);
    }
    let corners: Vec<Pos2> = essential(points, size * 0.07)
        .into_iter()
        .map(|index| points[index])
        .collect();
    if let Some(arrow) = arrow(&corners, total) {
        return Some(arrow);
    }
    if (3..=6).contains(&corners.len())
        && points
            .iter()
            .all(|point| distance(&corners, *point) < size * 0.05 + 1.)
    {
        Some(Ideal::Corners(corners))
    } else {
        None
    }
}

/// Ends a nearly level, upright or diagonal line exactly on that direction.
fn levelled(from: Pos2, to: Pos2) -> Pos2 {
    let along = to - from;
    let step = TAU / 8.;
    let nearest = (along.angle() / step).round() * step;
    let off = (along.angle() - nearest).abs();
    if off < 5_f32.to_radians() {
        from + Vec2::angled(nearest) * along.length()
    } else {
        to
    }
}

fn closed(points: &[Pos2], bounds: Rect, size: f32) -> Option<Ideal> {
    let (center, radius) = (bounds.center(), bounds.size() * 0.5);
    if radius.min_elem() < 3. {
        return None;
    }
    let mean = |off: &dyn Fn(Pos2) -> f32| {
        points.iter().map(|point| off(*point)).sum::<f32>() / points.len() as f32
    };
    let round = mean(&|point| (((point - center) / radius).length() - 1.).abs());
    let outline = super::mark::corners(bounds);
    let square = mean(&|point| distance(&outline, point)) / size;
    // Start at the point furthest from the middle, which is a corner if there are any.
    let start = points
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.distance_sq(center).total_cmp(&b.1.distance_sq(center)))?
        .0;
    let mut ring: Vec<Pos2> = points[start..].to_vec();
    ring.extend_from_slice(&points[..=start]);
    let corners: Vec<Pos2> = essential(&ring, size * 0.075)
        .into_iter()
        .map(|index| ring[index])
        .collect();
    if square < 0.03 && square * size < round * radius.min_elem() {
        let side = (bounds.width() + bounds.height()) * 0.5;
        let even = (bounds.width() - bounds.height()).abs() < side * 0.12;
        return Some(Ideal::Rect(if even {
            Rect::from_center_size(center, Vec2::splat(side))
        } else {
            bounds
        }));
    }
    if round < 0.11 && corners.len() != 4 {
        let mean = (radius.x + radius.y) * 0.5;
        let even = (radius.x - radius.y).abs() < mean * 0.16;
        return Some(Ideal::Ellipse {
            center,
            radius: if even { Vec2::splat(mean) } else { radius },
        });
    }
    // The first corner is repeated at the end, so a triangle has four.
    if (4..=8).contains(&corners.len())
        && points
            .iter()
            .all(|point| distance(&corners, *point) < size * 0.09 + 1.)
    {
        return Some(Ideal::Corners(corners));
    }
    (round < 0.16).then_some(Ideal::Ellipse { center, radius })
}

/// A long shaft with a short hook or a V at its end.
fn arrow(corners: &[Pos2], total: f32) -> Option<Ideal> {
    let [tail, tip, hook @ ..] = corners else {
        return None;
    };
    let shaft = tail.distance(*tip);
    let near = |point: &Pos2| point.distance(*tip) < shaft * 0.45;
    let back = |point: &Pos2| (*point - *tip).dot(*tail - *tip) > 0. || point.distance(*tip) < 4.;
    ((1..=4).contains(&hook.len())
        && shaft > total * 0.45
        && hook.iter().all(near)
        && hook.iter().all(back))
    .then(|| Ideal::Arrow([*tail, levelled(*tail, *tip)]))
}

/// A quick zigzag over something, meant to rub it out.
pub fn is_scribble(points: &[Pos2]) -> bool {
    let bounds = super::mark::around(points);
    let size = bounds.size().length();
    if points.len() < 12 || size < 16. || length(points) < size * 4. {
        return false;
    }
    // Look along the direction the pen sweeps, which is the stroke's longer side.
    let sweep = principal(points);
    let along: Vec<f32> = points
        .iter()
        .map(|point| point.to_vec2().dot(sweep))
        .collect();
    let (low, high) = along
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), value| {
            (low.min(*value), high.max(*value))
        });
    let reach = (high - low) * 0.45;
    let (mut turns, mut extreme, mut rising) = (0, along[0], true);
    for value in along {
        if rising == (value > extreme) {
            extreme = value;
        } else if (value - extreme).abs() > reach {
            turns += 1;
            rising = !rising;
            extreme = value;
        }
    }
    turns >= 5
}

/// The direction in which the points spread the most.
fn principal(points: &[Pos2]) -> Vec2 {
    let count = points.len().max(1) as f32;
    let middle = points
        .iter()
        .fold(Vec2::ZERO, |sum, point| sum + point.to_vec2())
        / count;
    let (mut xx, mut xy, mut yy) = (0., 0., 0.);
    for point in points {
        let off = point.to_vec2() - middle;
        xx += off.x * off.x;
        xy += off.x * off.y;
        yy += off.y * off.y;
    }
    Vec2::angled(0.5 * (2_f32 * xy).atan2(xx - yy))
}

/// The two strokes of an arrow head at `to`, for a line this wide.
pub fn arrow_head(from: Pos2, to: Pos2, width: f32) -> [Pos2; 3] {
    let along = to - from;
    let size = (9. + 2.6 * width).min(along.length() * 0.5);
    let wing = |turn: f32| to - Vec2::angled(along.angle() + turn) * size;
    [wing(0.45), to, wing(-0.45)]
}

/// Where the end of a line goes when it has to be level, upright or diagonal.
pub fn constrained(from: Pos2, to: Pos2) -> Pos2 {
    let along = to - from;
    let step = TAU / 24.;
    from + Vec2::angled((along.angle() / step).round() * step) * along.length()
}

/// The opposite corner of a square from `from` towards `to`.
pub fn squared(from: Pos2, to: Pos2) -> Pos2 {
    let along = to - from;
    let side = along.x.abs().max(along.y.abs());
    pos2(
        from.x + side * along.x.signum(),
        from.y + side * along.y.signum(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points along `corners`, shaken a little the way a hand does.
    fn drawn(corners: &[(f32, f32)], shake: f32) -> Vec<Pos2> {
        let corners: Vec<Pos2> = corners.iter().map(|(x, y)| pos2(*x, *y)).collect();
        walk(&corners, 4.)
            .into_iter()
            .enumerate()
            .map(|(index, point)| {
                let turn = index as f32 * 1.7;
                point + vec2(turn.sin(), (turn * 1.3).cos()) * shake
            })
            .collect()
    }

    fn ring(radius: Vec2, turn: f32, shake: f32) -> Vec<Pos2> {
        (0..70_u8)
            .map(|step| {
                let angle = turn + TAU * f32::from(step) / 68.;
                let wobble = 1. + shake * (angle * 3.).sin();
                pos2(200., 200.) + radius * Vec2::angled(angle) * wobble
            })
            .collect()
    }

    #[test]
    fn rough_shapes_are_read_as_clean_ones() {
        let line = recognise(&drawn(&[(0., 0.), (200., 6.)], 1.2)).unwrap();
        assert!(
            matches!(line, Ideal::Line([from, to]) if (from.y - to.y).abs() < 0.01),
            "{line:?}"
        );
        let circle = recognise(&ring(vec2(80., 76.), 0.4, 0.03)).unwrap();
        assert!(
            matches!(circle, Ideal::Ellipse { radius, .. } if radius.x == radius.y),
            "{circle:?}"
        );
        let oval = recognise(&ring(vec2(120., 50.), 2., 0.03)).unwrap();
        assert!(
            matches!(oval, Ideal::Ellipse { radius, .. } if radius.x > 1.8 * radius.y),
            "{oval:?}"
        );
        let plate = [(0., 0.), (180., 3.), (178., 92.), (-2., 90.), (1., 2.)];
        assert!(matches!(
            recognise(&drawn(&plate, 1.5)),
            Some(Ideal::Rect(_))
        ));
        let triangle = [(0., 100.), (60., 0.), (120., 100.), (4., 98.)];
        let read = recognise(&drawn(&triangle, 1.)).unwrap();
        assert!(
            matches!(&read, Ideal::Corners(corners) if corners.len() == 4),
            "{read:?}"
        );
        let arrow = [(0., 0.), (150., 0.), (125., -18.), (150., 0.), (126., 17.)];
        let read = recognise(&drawn(&arrow, 0.8)).unwrap();
        assert!(matches!(read, Ideal::Arrow(_)), "{read:?}");
        // Handwriting is left alone.
        let word: Vec<Pos2> = (0..90_u8)
            .map(|step| {
                let t = f32::from(step) * 0.35;
                pos2(t * 7., 12. * (t * 1.9).sin() + 5. * (t * 0.7).cos())
            })
            .collect();
        assert_eq!(recognise(&word), None);
    }

    #[test]
    fn a_zigzag_is_a_scribble_and_writing_is_not() {
        let zigzag: Vec<(f32, f32)> = (0..9_u8)
            .map(|step| {
                let step = f32::from(step);
                (if step % 2. == 0. { 0. } else { 60. }, step * 3.)
            })
            .collect();
        assert!(is_scribble(&drawn(&zigzag, 0.5)));
        assert!(!is_scribble(&drawn(&[(0., 0.), (90., 40.)], 0.5)));
        assert!(!is_scribble(&ring(vec2(40., 40.), 0., 0.02)));
    }

    #[test]
    fn smoothing_keeps_the_ends_and_stays_near_the_points() {
        let points = [
            pos2(0., 0.),
            pos2(20., 30.),
            pos2(22., 31.),
            pos2(60., 0.),
            pos2(60., 0.),
        ];
        let line = curve(&points, &[0.5, 1., 1., 0.5, 0.5], false);
        assert_eq!(line[0].at, points[0]);
        assert_eq!(line[line.len() - 1].at, points[4]);
        for point in &points {
            let path: Vec<Pos2> = line.iter().map(|point| point.at).collect();
            assert!(distance(&path, *point) < 0.5);
        }
        assert!(line.iter().all(|point| (0.5..=1.).contains(&point.share)));
        let (thin, _) = simplify(
            &(0..200_u8)
                .map(|x| pos2(f32::from(x), 0.))
                .collect::<Vec<_>>(),
            &[],
            0.3,
        );
        assert_eq!(thin.len(), 2);
    }

    #[test]
    fn a_ribbon_is_one_connected_strip() {
        let line = curve(
            &[pos2(0., 0.), pos2(30., 10.), pos2(60., 0.)],
            &[0.4, 1., 0.4],
            false,
        );
        let mesh = ribbon(&line, 6., Color32::BLACK, 1.);
        assert_eq!(mesh.vertices.len(), line.len() * 4);
        assert_eq!(mesh.indices.len(), (line.len() - 1) * 18);
        assert!(mesh.is_valid());
    }
}
