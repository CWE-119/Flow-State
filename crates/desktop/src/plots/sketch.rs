//! What a graph shows, in the coordinates of its axes: sampled curves, filled regions, dots
//! and arrows, and the points worth knowing. The page and the exports both draw from here.

use super::{
    fitting,
    spec::{Figure, Item, Shape},
};
use crate::formula::{
    Expr, Func,
    calculus::{self, known_derivative, quadrature},
    complex::{self, Complex},
};
use std::collections::HashMap;

pub type Pos = [f64; 2];

/// One axis of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub low: f64,
    pub high: f64,
    pub log: bool,
}

impl Axis {
    pub fn new((low, high): (f64, f64), log: bool) -> Self {
        // A logarithmic axis has no zero; five decades below the top are plenty.
        let (low, high) = if log {
            let high = if high > 0. { high } else { 10. };
            (if low > 0. { low } else { high * 1e-5 }, high)
        } else {
            (low, high)
        };
        Self { low, high, log }
    }

    fn scale(&self, value: f64) -> f64 {
        if self.log { value.log10() } else { value }
    }

    /// How far across the view a value lies, from 0 to 1.
    pub fn share(&self, value: f64) -> f64 {
        let (low, high) = (self.scale(self.low), self.scale(self.high));
        (self.scale(value) - low) / (high - low)
    }

    pub fn at(&self, share: f64) -> f64 {
        let (low, high) = (self.scale(self.low), self.scale(self.high));
        let value = low + (high - low) * share;
        if self.log { 10_f64.powf(value) } else { value }
    }

    pub fn span(&self) -> f64 {
        self.high - self.low
    }

    pub fn holds(&self, value: f64) -> bool {
        value >= self.low && value <= self.high
    }

    /// Whether the view is still wide enough to tell its ends apart.
    pub fn valid(&self) -> bool {
        let span = self.span();
        span.is_normal() && span > 0. && span > self.low.abs().max(self.high.abs()) * 1e-13
    }

    /// The view shifted by a share of itself.
    pub fn moved(&self, by: f64) -> Self {
        Self {
            low: self.at(by),
            high: self.at(1. + by),
            log: self.log,
        }
    }

    /// The view `factor` times closer around a place that stays where it is.
    pub fn zoomed(&self, around: f64, factor: f64) -> Self {
        Self {
            low: self.at(around - around / factor),
            high: self.at(around + (1. - around) / factor),
            log: self.log,
        }
    }

    /// Where grid lines go, for about `target` of them.
    pub fn ticks(&self, target: f64, in_pi: bool) -> Vec<f64> {
        if self.log {
            let (low, high) = (self.low.log10(), self.high.log10());
            if high - low >= 1.5 {
                let step = ((high - low) / target).ceil().max(1.);
                return (0..64)
                    .map(|i| (low / step).ceil() * step + step * f64::from(i))
                    .take_while(|power| *power <= high + 1e-9)
                    .map(|power| 10_f64.powf(power))
                    .collect();
            }
        }
        let step = if in_pi {
            pi_step(self.span() / target)
        } else {
            tick_step(self.span(), target)
        };
        let first = (self.low / step).ceil();
        // An explicit bound prevents stalled floating-point addition at high zoom.
        (0..=(target.ceil() as usize).min(128) * 2 + 1)
            .map(|index| (first + index as f64) * step)
            .take_while(|value| value.is_finite() && *value <= self.high + step * 1e-8)
            .collect()
    }
}

/// A "nice" step for about `target` ticks across `span`.
pub fn tick_step(span: f64, target: f64) -> f64 {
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

/// The nearest step among π/6, π/4, π/2, π and its doubles.
fn pi_step(rough: f64) -> f64 {
    use std::f64::consts::PI;
    [6., 4., 2., 1., 0.5, 0.25, 0.1, 0.05]
        .iter()
        .map(|part| PI / part)
        .find(|step| *step >= rough * 0.8)
        .unwrap_or(PI * tick_step(rough / PI, 1.))
}

pub fn label(value: f64) -> String {
    if value.abs() < 1e-12 {
        return "0".into();
    }
    if value.abs() >= 1e5 || value.abs() < 1e-3 {
        let text = format!("{value:.2e}");
        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        let digits = digits.trim_end_matches('0').trim_end_matches('.');
        let power: String = power
            .chars()
            .filter_map(|c| match c {
                '-' => Some('⁻'),
                '0'..='9' => "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(c as usize - '0' as usize),
                _ => None,
            })
            .collect();
        return match digits {
            "1" => format!("10{power}"),
            "-1" => format!("−10{power}"),
            digits => format!("{}·10{power}", digits.replace('-', "−")),
        };
    }
    let digits = if value.abs() < 1. { 4 } else { 3 };
    let text = format!("{value:.digits$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.replace('-', "−")
}

/// A multiple of π as it is written: `3π/2`.
pub fn pi_label(value: f64) -> String {
    let twelfths = (value / std::f64::consts::PI * 12.).round() as i64;
    if twelfths == 0 {
        return "0".into();
    }
    let gcd = |mut a: i64, mut b: i64| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let shared = gcd(twelfths.abs(), 12);
    let (top, bottom) = (twelfths.abs() / shared, 12 / shared);
    let sign = if twelfths < 0 { "−" } else { "" };
    let top = if top == 1 {
        String::new()
    } else {
        top.to_string()
    };
    if bottom == 1 {
        format!("{sign}{top}π")
    } else {
        format!("{sign}{top}π/{bottom}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x: Axis,
    pub y: Axis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Strong,
    Thin,
    /// The edge of a region that doesn't belong to it.
    Dashed,
    /// Something to compare with, such as a level or the grid before a matrix.
    Faint,
}

pub enum Part {
    Line {
        points: Vec<Pos>,
        weight: Weight,
    },
    /// Between a curve and another height at the same x.
    Band {
        points: Vec<Pos>,
        base: Vec<f64>,
    },
    /// Rectangles from x0 to x1 and y0 to y1.
    Fill(Vec<[f64; 4]>),
    Dot {
        at: Pos,
        open: bool,
    },
    /// From the axis up to a value.
    Stem(Pos),
    Arrow {
        from: Pos,
        to: Pos,
        text: String,
    },
    /// Short arrows of the same length: where, which way and how strong from 0 to 1.
    Arrows(Vec<(Pos, Pos, f32)>),
    /// Short strokes with a slope.
    Slopes(Vec<(Pos, f64)>),
    /// Heights from 0 to 1 on a grid over the view, row by row from the bottom.
    Heat {
        columns: usize,
        shares: Vec<f32>,
    },
    Text {
        at: Pos,
        text: String,
    },
}

/// Something that can be dragged: which sliders its coordinates are.
#[derive(Clone, Debug, PartialEq)]
pub struct Handle {
    pub item: usize,
    pub at: Pos,
    pub x: Option<usize>,
    pub y: Option<usize>,
    /// Where the coordinates count from: the tail of a vector.
    pub from: Pos,
}

/// A point of interest on a curve.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub item: usize,
    pub at: Pos,
    pub name: &'static str,
}

impl Mark {
    pub fn text(&self) -> String {
        let [x, y] = self.at.map(label);
        match self.name {
            "root" => format!("x = {x}"),
            name => format!("{name} ({x}, {y})"),
        }
    }
}

#[derive(Default)]
pub struct Sketch {
    /// Parts with the item they belong to.
    pub parts: Vec<(usize, Part)>,
    /// What was worked out for each item, for the legend.
    pub notes: Vec<String>,
    pub marks: Vec<Mark>,
    pub handles: Vec<Handle>,
    /// Curves worked out along the way, such as fits, by item.
    pub curves: HashMap<usize, Expr>,
}

/// Values of a formula along x, with everything else held still.
struct Along<'a> {
    values: Vec<f64>,
    x: usize,
    f: &'a Expr,
}

impl Along<'_> {
    fn at(&mut self, x: f64) -> f64 {
        self.values[self.x] = x;
        self.f.eval(&self.values)
    }
}

/// A place that rounding has moved slightly, moved back.
fn snapped(x: f64) -> f64 {
    let scale = 10_f64.powf(9. - x.abs().max(1e-3).log10().ceil());
    let round = (x * scale).round() / scale;
    if (round - x).abs() <= 1e-10 * x.abs().max(1.) {
        round
    } else {
        x
    }
}

#[derive(Default)]
struct Trace {
    runs: Vec<Vec<Pos>>,
    dots: Vec<(Pos, bool)>,
}

/// Follows y = f(x) across the view. Poles and jumps break the line, and a jump shows which end
/// belongs to the curve.
fn trace(f: &mut dyn FnMut(f64) -> f64, view: &View, samples: usize) -> Trace {
    let mut found = Trace::default();
    let mut run: Vec<Pos> = Vec::new();
    let height = |y: f64| view.y.share(y);
    // Far outside the view the exact height no longer matters, only the direction.
    let (bottom, top) = (view.y.at(-3.), view.y.at(4.));
    let kept = |y: f64| y.clamp(bottom, top);
    let mut before: Option<Pos> = None;
    for i in 0..=samples {
        let x = view.x.at(i as f64 / samples as f64);
        let y = f(x);
        if let Some([px, py]) = before {
            match (py.is_finite(), y.is_finite()) {
                (true, true) if (height(y) - height(py)).abs() > 0.06 => {
                    match between(f, [px, py], [x, y], view) {
                        Between::Steep(points) => {
                            run.extend(points.into_iter().map(|[x, y]| [x, kept(y)]));
                        }
                        Between::Pole(left, right) => {
                            run.push([left[0], kept(left[1])]);
                            found.runs.push(std::mem::take(&mut run));
                            run.push([right[0], kept(right[1])]);
                        }
                        Between::Jump(left, right) => {
                            let at = snapped((left[0] + right[0]) / 2.);
                            let here = f(at);
                            run.push([at, kept(left[1])]);
                            found.runs.push(std::mem::take(&mut run));
                            run.push([at, kept(right[1])]);
                            let near = (right[1] - left[1]).abs() * 1e-6;
                            let on = [left[1], right[1]].map(|y| (here - y).abs() <= near);
                            found.dots.push(([at, left[1]], !on[0]));
                            found.dots.push(([at, right[1]], !on[1]));
                            if here.is_finite() && !on[0] && !on[1] {
                                found.dots.push(([at, here], false));
                            }
                        }
                    }
                }
                (true, false) => {
                    let edge = border(f, px, x);
                    run.push([edge[0], kept(edge[1])]);
                    found.runs.push(std::mem::take(&mut run));
                }
                (false, true) => {
                    let edge = border(f, x, px);
                    run.push([edge[0], kept(edge[1])]);
                }
                _ => {}
            }
        }
        if y.is_finite() {
            run.push([x, kept(y)]);
        }
        before = Some([x, y]);
    }
    found.runs.push(run);
    found.runs.retain(|run| run.len() > 1);
    found
}

/// The last defined place from `inside` towards `outside`, where there is no value.
fn border(f: &mut dyn FnMut(f64) -> f64, mut inside: f64, mut outside: f64) -> Pos {
    for _ in 0..50 {
        let middle = (inside + outside) / 2.;
        if f(middle).is_finite() {
            inside = middle;
        } else {
            outside = middle;
        }
    }
    [inside, f(inside)]
}

enum Between {
    Steep(Vec<Pos>),
    Pole(Pos, Pos),
    Jump(Pos, Pos),
}

/// Tells a steep stretch from a jump by looking ever closer at where most of the change is.
fn between(f: &mut dyn FnMut(f64) -> f64, from: Pos, to: Pos, view: &View) -> Between {
    let change = (to[1] - from[1]).abs();
    let (mut a, mut b) = (from, to);
    for _ in 0..52 {
        let x = (a[0] + b[0]) / 2.;
        if x <= a[0] || x >= b[0] {
            break;
        }
        let y = f(x);
        if !y.is_finite() {
            return Between::Pole(a, b);
        }
        if (y - a[1]).abs() >= (b[1] - y).abs() {
            b = [x, y];
        } else {
            a = [x, y];
        }
        if (b[1] - a[1]).abs() < change * 0.2 {
            let steps = 24;
            let points = (1..steps)
                .map(|i| {
                    let x = from[0] + (to[0] - from[0]) * f64::from(i) / f64::from(steps);
                    [x, f(x)]
                })
                .filter(|p| p[1].is_finite())
                .collect();
            return Between::Steep(points);
        }
    }
    let far = view.y.span().abs() * 50. + view.y.low.abs() + view.y.high.abs();
    if a[1].abs() > far || b[1].abs() > far {
        Between::Pole(a, b)
    } else {
        Between::Jump(a, b)
    }
}

/// What a formula is divided by.
fn denominators<'a>(expr: &'a Expr, x: usize, found: &mut Vec<&'a Expr>) {
    match expr {
        Expr::Div(a, b) => {
            if b.mentions(x) {
                found.push(b);
            }
            denominators(a, x, found);
            denominators(b, x, found);
        }
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) => {
            denominators(a, x, found);
            denominators(b, x, found);
        }
        Expr::Pow(a, _) | Expr::Neg(a) | Expr::Call(_, a) => denominators(a, x, found),
        Expr::Pieces(pieces) => {
            for piece in pieces {
                denominators(&piece.then, x, found);
            }
        }
        _ => {}
    }
}

/// Places where a curve has a gap of a single point: sin(x)/x at 0.
fn holes(f: &Expr, values: &[f64], x: usize, view: &View) -> Vec<Pos> {
    let mut below = Vec::new();
    denominators(f, x, &mut below);
    let mut found: Vec<Pos> = Vec::new();
    let steps = 240;
    let mut whole = Along {
        values: values.to_vec(),
        x,
        f,
    };
    for part in below {
        let mut part = Along {
            values: values.to_vec(),
            x,
            f: part,
        };
        let xs: Vec<f64> = (0..=steps)
            .map(|i| view.x.at(f64::from(i) / f64::from(steps)))
            .collect();
        let ys: Vec<f64> = xs.iter().map(|x| part.at(*x)).collect();
        let size = ys
            .iter()
            .filter(|y| y.is_finite())
            .fold(0_f64, |a, y| a.max(y.abs()));
        let mut places = Vec::new();
        for i in 0..xs.len() {
            if ys[i] == 0. {
                places.push(xs[i]);
            } else if i > 0 && (ys[i - 1] < 0.) != (ys[i] < 0.) && ys[i - 1] != 0. {
                places.extend(calculus::root(|x| part.at(x), xs[i - 1], xs[i], size));
            } else if i > 1
                && ys[i - 1].abs() < ys[i - 2].abs().min(ys[i].abs())
                && ys[i - 1].abs() < size * 0.01
            {
                // Touching zero without crossing it, as x² does.
                let (mut a, mut b) = (xs[i - 2], xs[i]);
                for _ in 0..80 {
                    let (first, second) = (a + (b - a) * 0.4, a + (b - a) * 0.6);
                    if part.at(first).abs() < part.at(second).abs() {
                        b = second;
                    } else {
                        a = first;
                    }
                }
                places.push((a + b) / 2.);
            }
        }
        for place in places {
            let at = snapped(if place.abs() < 1e-7 { 0. } else { place });
            if whole.at(at).is_finite() || found.iter().any(|p| (p[0] - at).abs() < 1e-9) {
                continue;
            }
            if let (Heading::To(left), Heading::To(right)) = (
                heading(&mut |x| whole.at(x), at, -1.),
                heading(&mut |x| whole.at(x), at, 1.),
            ) && (left - right).abs() < 1e-4 * (1. + left.abs())
            {
                found.push([at, (left + right) / 2.]);
            }
        }
    }
    found
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heading {
    To(f64),
    Up,
    Down,
    Nowhere,
}

/// Where f goes as x comes close to `at` from one side, or runs off to infinity.
pub fn heading(f: &mut dyn FnMut(f64) -> f64, at: f64, side: f64) -> Heading {
    let mut near = |k: i32| {
        if at.is_infinite() {
            f(at.signum() * 10_f64.powi(k))
        } else {
            f(at + side * at.abs().max(1.) * 10_f64.powi(-k))
        }
    };
    let steps: Vec<f64> = (2..=7).map(&mut near).collect();
    if steps.iter().any(|y| y.is_nan()) {
        return Heading::Nowhere;
    }
    let grows = steps
        .windows(2)
        .all(|pair| pair[1].abs() > pair[0].abs() * 1.05 + 0.05);
    if grows || steps.iter().any(|y| y.is_infinite()) {
        let last = steps[steps.len() - 1];
        return if last > 0. {
            Heading::Up
        } else {
            Heading::Down
        };
    }
    // The steps get closer until rounding takes over; the closest pair is the best guess.
    let best = steps
        .windows(2)
        .min_by(|a, b| (a[1] - a[0]).abs().total_cmp(&(b[1] - b[0]).abs()))
        .map_or([f64::NAN; 2], |pair| [pair[0], pair[1]]);
    if (best[1] - best[0]).abs() < 1e-3 * (1. + best[1].abs()) {
        let value = snapped((best[1] * 1e7).round() / 1e7);
        Heading::To(value)
    } else {
        Heading::Nowhere
    }
}

/// The zero line of a function of two variables, and where it is negative.
pub struct Contour {
    pub strips: Vec<[f64; 4]>,
    pub lines: Vec<Vec<Pos>>,
}

/// Samples f on a grid over the view, follows its sign changes from cell to cell and joins
/// them into lines (marching squares).
pub fn contour(
    f: &mut dyn FnMut(f64, f64) -> f64,
    view: &View,
    (columns, rows): (usize, usize),
    fill: bool,
) -> Contour {
    let xs: Vec<f64> = (0..=columns)
        .map(|i| view.x.at(i as f64 / columns as f64))
        .collect();
    let ys: Vec<f64> = (0..=rows)
        .map(|j| view.y.at(j as f64 / rows as f64))
        .collect();
    let wide = columns + 1;
    let mut grid = Vec::with_capacity(wide * ys.len());
    for y in &ys {
        for x in &xs {
            grid.push(f(*x, *y));
        }
    }
    // Every grid edge has a number: even ones run across, odd ones up.
    let mut places: HashMap<usize, Pos> = HashMap::new();
    let mut crossing = |edge: usize, f: &mut dyn FnMut(f64, f64) -> f64| -> bool {
        if places.contains_key(&edge) {
            return true;
        }
        let corner = edge / 2;
        let (i, j) = (corner % wide, corner / wide);
        let (other, up) = if edge.is_multiple_of(2) {
            (corner + 1, false)
        } else {
            (corner + wide, true)
        };
        let (start, end) = (grid[corner], grid[other]);
        if !start.is_finite() || !end.is_finite() || (start < 0.) == (end < 0.) {
            return false;
        }
        let place = |share: f64| -> Pos {
            if up {
                [xs[i], ys[j] + (ys[j + 1] - ys[j]) * share]
            } else {
                [xs[i] + (xs[i + 1] - xs[i]) * share, ys[j]]
            }
        };
        let (mut a, mut b) = ((0., start), (1., end));
        for _ in 0..6 {
            let share = (a.0 + b.0) / 2.;
            let [x, y] = place(share);
            let value = f(x, y);
            if (value < 0.) == (a.1 < 0.) {
                a = (share, value);
            } else {
                b = (share, value);
            }
        }
        // Across a pole or a jump the values never come close to zero.
        let sum = a.1.abs() + b.1.abs();
        if !sum.is_finite() || sum > (start.abs() + end.abs()) * 0.4 {
            return false;
        }
        let share = a.0 + (b.0 - a.0) * a.1 / (a.1 - b.1);
        places.insert(edge, place(if share.is_finite() { share } else { a.0 }));
        true
    };
    let mut links: HashMap<usize, Vec<usize>> = HashMap::new();
    for j in 0..rows {
        for i in 0..columns {
            let corner = j * wide + i;
            // Bottom, right, top, left.
            let sides = [
                corner * 2,
                (corner + 1) * 2 + 1,
                (corner + wide) * 2,
                corner * 2 + 1,
            ];
            let crossed: Vec<usize> = sides
                .into_iter()
                .filter(|edge| crossing(*edge, f))
                .collect();
            let pairs: &[[usize; 2]] = match crossed.len() {
                2 => &[[0, 1]],
                4 => {
                    // The middle decides which corners belong together.
                    let middle = f((xs[i] + xs[i + 1]) / 2., (ys[j] + ys[j + 1]) / 2.);
                    if (middle < 0.) == (grid[corner] < 0.) {
                        &[[0, 1], [2, 3]]
                    } else {
                        &[[0, 3], [1, 2]]
                    }
                }
                _ => &[],
            };
            for [a, b] in pairs {
                let (a, b) = (crossed[*a], crossed[*b]);
                links.entry(a).or_default().push(b);
                links.entry(b).or_default().push(a);
            }
        }
    }
    // Loose ends first, so that open lines come out whole; what is left are loops.
    let mut starts: Vec<usize> = links.keys().copied().collect();
    starts.sort_by_key(|edge| (links[edge].len(), *edge));
    let mut lines = Vec::new();
    for start in starts {
        let mut line = Vec::new();
        let mut at = start;
        loop {
            line.push(places[&at]);
            let Some(next) = links.get_mut(&at).and_then(Vec::pop) else {
                break;
            };
            if let Some(back) = links.get_mut(&next)
                && let Some(place) = back.iter().position(|edge| *edge == at)
            {
                back.swap_remove(place);
            }
            at = next;
        }
        if line.len() > 1 {
            lines.push(line);
        }
    }
    let mut strips = Vec::new();
    if fill {
        for j in 0..rows {
            let (y0, y1) = (ys[j], ys[j + 1]);
            let y = view.y.at((j as f64 + 0.5) / rows as f64);
            let mut row: Vec<f64> = xs.iter().map(|x| f(*x, y)).collect();
            row.iter_mut()
                .filter(|v| v.is_nan())
                .for_each(|v| *v = f64::INFINITY);
            let mut start = (row[0] < 0.).then_some(xs[0]);
            for i in 0..columns {
                if (row[i] < 0.) == (row[i + 1] < 0.) {
                    continue;
                }
                let (mut a, mut b) = (xs[i], xs[i + 1]);
                for _ in 0..7 {
                    let middle = (a + b) / 2.;
                    if (f(middle, y) < 0.) == (row[i] < 0.) {
                        a = middle;
                    } else {
                        b = middle;
                    }
                }
                match start.take() {
                    Some(from) => strips.push([from, a, y0, y1]),
                    None => start = Some(b),
                }
            }
            if let Some(from) = start {
                strips.push([from, xs[columns], y0, y1]);
            }
        }
    }
    Contour { strips, lines }
}

/// The slider a coordinate is, so that dragging the point moves it.
fn slider(figure: &Figure, part: &Expr) -> Option<usize> {
    let Expr::Var(index) = part else { return None };
    figure.params.iter().position(|param| param.index == *index)
}

fn at(expr: &Expr, values: &[f64]) -> f64 {
    expr.eval(values)
}

/// The points a parametric or polar curve runs through.
fn running(figure: &Figure, shape: &Shape, values: &mut [f64]) -> Vec<Vec<f64>> {
    let (over, (low, high)) = match shape {
        Shape::Path { over, .. } => (*over, figure.run(*over)),
        Shape::Polar { .. } => {
            let theta = figure
                .symbols
                .names
                .iter()
                .position(|name| name == "theta")
                .unwrap_or_default();
            (theta, figure.run(theta))
        }
        _ => return Vec::new(),
    };
    let turns = ((high - low) / std::f64::consts::TAU).abs().clamp(1., 12.);
    let steps = (600. * turns) as usize;
    (0..=steps)
        .map(|i| {
            let run = low + (high - low) * i as f64 / steps as f64;
            values[over] = run;
            match shape {
                Shape::Polar { r } => {
                    let r = r.eval(values);
                    vec![r * run.cos(), r * run.sin()]
                }
                Shape::Path { at, .. } => at.iter().map(|part| part.eval(values)).collect(),
                _ => Vec::new(),
            }
        })
        .collect()
}

/// Corners of a curve through space.
pub fn space_path(figure: &Figure, shape: &Shape, values: &mut [f64]) -> Vec<Vec<f64>> {
    running(figure, shape, values)
}

/// Splits points where they aren't defined.
fn unbroken(points: Vec<Vec<f64>>) -> Vec<Vec<Pos>> {
    let mut runs = vec![Vec::new()];
    for point in points {
        if point.iter().all(|v| v.is_finite()) && point.len() == 2 {
            if let Some(run) = runs.last_mut() {
                run.push([point[0], point[1]]);
            }
        } else if runs.last().is_some_and(|run| !run.is_empty()) {
            runs.push(Vec::new());
        }
    }
    runs.retain(|run| run.len() > 1);
    runs
}

/// Values of z and the imaginary unit for a formula in the complex plane.
fn in_the_plane<'a>(
    figure: &'a Figure,
    values: &'a [f64],
) -> impl Fn(&Expr, Complex) -> Complex + 'a {
    let units: Vec<usize> = ["i", "j"]
        .iter()
        .filter_map(|unit| figure.symbols.names.iter().position(|name| name == unit))
        .filter(|index| !figure.params.iter().any(|param| param.index == *index))
        .collect();
    move |expr, z| {
        complex::eval(expr, &|index| {
            if index == figure.z {
                z
            } else if units.contains(&index) {
                complex::I
            } else {
                values.get(index).copied().unwrap_or(f64::NAN).into()
            }
        })
    }
}

/// f(x, y) of an implicit curve or region, whichever plane it lives in.
fn plane_value<'a>(
    figure: &'a Figure,
    f: &'a Expr,
    complex: bool,
    values: &'a [f64],
) -> Box<dyn FnMut(f64, f64) -> f64 + 'a> {
    if complex {
        let value = in_the_plane(figure, values);
        return Box::new(move |re, im| value(f, Complex { re, im }).re);
    }
    let mut values = values.to_vec();
    Box::new(move |x, y| {
        values[figure.x] = x;
        values[figure.y] = y;
        f.eval(&values)
    })
}

/// The rate of change a differential equation asks for, as `calculus::path` wants it.
fn rates<'a>(
    f: &'a Expr,
    state: &'a [usize],
    x: usize,
    values: &[f64],
) -> impl FnMut(f64, &[f64]) -> Vec<f64> + 'a {
    let mut values = values.to_vec();
    move |at, y| {
        values[x] = at;
        for (index, value) in state.iter().zip(y) {
            values[*index] = *value;
        }
        let mut rates: Vec<f64> = y[1..].to_vec();
        rates.push(f.eval(&values));
        rates
    }
}

/// A solution on both sides of its start.
pub fn solution(
    figure: &Figure,
    f: &Expr,
    state: &[usize],
    (from, start): &(Expr, Vec<Expr>),
    values: &[f64],
    (low, high): (f64, f64),
) -> Vec<Pos> {
    let x = at(from, values);
    let start: Vec<f64> = start.iter().map(|part| at(part, values)).collect();
    if !x.is_finite() || start.iter().any(|y| !y.is_finite()) {
        return Vec::new();
    }
    let limit = 1e9;
    let half = |to: f64| -> Vec<Pos> {
        calculus::path(
            rates(f, state, figure.x, values),
            (x, &start),
            to,
            900,
            limit,
        )
        .into_iter()
        .map(|(x, state)| [x, state[0]])
        .collect()
    };
    let mut line = if low < x { half(low) } else { Vec::new() };
    line.reverse();
    line.pop();
    if high > x {
        line.extend(half(high));
    } else {
        line.push([x, start[0]]);
    }
    line
}

/// Rows of a filled polygon, however it bends.
fn polygon(points: &[Pos]) -> Vec<[f64; 4]> {
    let (low, high) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p[1]), b.max(p[1]))
        });
    let rows = 160;
    let mut strips = Vec::new();
    for row in 0..rows {
        let y0 = low + (high - low) * f64::from(row) / f64::from(rows);
        let y1 = low + (high - low) * f64::from(row + 1) / f64::from(rows);
        let y = (y0 + y1) / 2.;
        let mut crossings: Vec<f64> = (0..points.len())
            .filter_map(|i| {
                let (a, b) = (points[i], points[(i + 1) % points.len()]);
                ((a[1] < y) != (b[1] < y))
                    .then(|| a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
            })
            .collect();
        crossings.sort_by(f64::total_cmp);
        for pair in crossings.as_chunks::<2>().0 {
            strips.push([pair[0], pair[1], y0, y1]);
        }
    }
    strips
}

/// Everything the figure shows in this view. `size` is the graph's size on screen, for things
/// that keep their distance there.
#[allow(clippy::too_many_lines)]
pub fn sketch(figure: &Figure, values: &[f64], view: &View, size: [f32; 2]) -> Sketch {
    let mut out = Sketch {
        notes: vec![String::new(); figure.items.len()],
        ..Default::default()
    };
    let x = figure.x;
    let samples = ((size[0] * 1.5) as usize).clamp(200, 1400);
    let mut work = values.to_vec();
    let across = |points: Vec<Pos>, weight| Part::Line { points, weight };
    for (index, item) in figure.items.iter().enumerate() {
        let mut part = |part: Part| out.parts.push((index, part));
        let mut note = String::new();
        let mut handles: Vec<Handle> = Vec::new();
        let handle = |at: Pos, x: Option<usize>, y: Option<usize>, from: Pos| Handle {
            item: index,
            at,
            x,
            y,
            from,
        };
        match &item.shape {
            Shape::Curve { f, .. } => {
                let mut along = Along {
                    values: values.to_vec(),
                    x,
                    f,
                };
                let found = trace(&mut |x| along.at(x), view, samples);
                for run in found.runs {
                    part(across(run, Weight::Strong));
                }
                // More dots than this are a texture, not information.
                if found.dots.len() <= 60 {
                    for (at, open) in found.dots {
                        part(Part::Dot { at, open });
                    }
                }
                for at in holes(f, values, x, view) {
                    part(Part::Dot { at, open: true });
                }
            }
            Shape::Region { f, above, strict } => {
                let mut along = Along {
                    values: values.to_vec(),
                    x,
                    f,
                };
                let found = trace(&mut |x| along.at(x), view, samples);
                let edge = if *above { view.y.high } else { view.y.low };
                for run in found.runs {
                    let points: Vec<Pos> = run
                        .iter()
                        .map(|[x, y]| [*x, y.clamp(view.y.low, view.y.high)])
                        .collect();
                    part(Part::Band {
                        base: vec![edge; points.len()],
                        points,
                    });
                    let weight = if *strict {
                        Weight::Dashed
                    } else {
                        Weight::Thin
                    };
                    part(across(run, weight));
                }
            }
            Shape::Path { .. } | Shape::Polar { .. } => {
                for run in unbroken(running(figure, &item.shape, &mut work)) {
                    part(across(run, Weight::Strong));
                }
                work.copy_from_slice(values);
            }
            Shape::Point { at: place } if place.len() == 2 => {
                let spot = [at(&place[0], values), at(&place[1], values)];
                if spot.iter().all(|v| v.is_finite()) {
                    part(Part::Dot {
                        at: spot,
                        open: false,
                    });
                    note = format!(" ({}, {})", label(spot[0]), label(spot[1]));
                    let named = !item.label.starts_with('(');
                    part(Part::Text {
                        at: spot,
                        text: if named {
                            format!("{}{note}", item.label)
                        } else {
                            note.trim().to_owned()
                        },
                    });
                    if !named {
                        note = String::new();
                    }
                    let sliders = [slider(figure, &place[0]), slider(figure, &place[1])];
                    if sliders.iter().any(Option::is_some) {
                        handles.push(handle(spot, sliders[0], sliders[1], [0.; 2]));
                    }
                }
            }
            Shape::Area { f, base, from, to } => {
                let ends = (at(from, values), at(to, values));
                if !ends.0.is_nan() && !ends.1.is_nan() {
                    // An endless area shows as far as the view goes.
                    let shown = |end: f64| {
                        if end.is_infinite() {
                            view.x.at(0.5 + 0.55 * end.signum())
                        } else {
                            end
                        }
                    };
                    let (a, b) = (shown(ends.0), shown(ends.1));
                    let steps = 400;
                    let mut low = work.clone();
                    let mut height = |x_value: f64| {
                        work[x] = x_value;
                        f.eval(&work)
                    };
                    let mut floor = |x_value: f64| {
                        low[x] = x_value;
                        base.as_ref().map_or(0., |base| base.eval(&low))
                    };
                    let mut runs: Vec<(Vec<Pos>, Vec<f64>)> = vec![Default::default()];
                    for i in 0..=steps {
                        let x = a + (b - a) * f64::from(i) / f64::from(steps);
                        // A pole at an end is no reason to leave the rest out.
                        let inside = if i == 0 || i == steps {
                            x + (b - a) * if i == 0 { 1e-9 } else { -1e-9 }
                        } else {
                            x
                        };
                        let (y, under) = (height(inside), floor(inside));
                        if y.is_finite() && under.is_finite() {
                            let run = &mut runs.last_mut().expect("one run at least");
                            let far = view.y.span() * 3.;
                            run.0
                                .push([x, y.clamp(view.y.low - far, view.y.high + far)]);
                            run.1.push(under);
                        } else if !runs.last().is_some_and(|run| run.0.is_empty()) {
                            runs.push(Default::default());
                        }
                    }
                    let area = quadrature(|x| height(x) - floor(x), ends.0, ends.1);
                    note = if area.is_finite() {
                        format!(" = {}", label(area))
                    } else {
                        " isn't finite".into()
                    };
                    for (points, base) in runs {
                        if points.len() > 1 {
                            part(across(points.clone(), Weight::Strong));
                            part(Part::Band { points, base });
                        }
                    }
                    let grip = floor(a).clamp(view.y.low, view.y.high);
                    for (end, place) in [(from, a), (to, b)] {
                        if let Some(param) = slider(figure, end) {
                            handles.push(handle([place, grip], Some(param), None, [0.; 2]));
                        }
                    }
                }
                work.copy_from_slice(values);
            }
            Shape::Tangent {
                f,
                slope,
                at: place,
            } => {
                let place_x = at(place, values);
                work[x] = place_x;
                let y = f.eval(&work);
                let m = match slope {
                    Some(slope) => slope.eval(&work),
                    None => {
                        let h = 1e-5 * place_x.abs().max(1.);
                        let mut near = |x_value: f64| {
                            work[x] = x_value;
                            f.eval(&work)
                        };
                        (near(place_x + h) - near(place_x - h)) / (2. * h)
                    }
                };
                work.copy_from_slice(values);
                if y.is_finite() && m.is_finite() {
                    let m = if m.abs() < 1e-12 { 0. } else { m };
                    note = format!(": slope {}", label(m));
                    let mut line = |x_value: f64| y + m * (x_value - place_x);
                    for run in trace(&mut line, view, if view.x.log { 200 } else { 2 }).runs {
                        part(across(run, Weight::Thin));
                    }
                    part(Part::Dot {
                        at: [place_x, y],
                        open: false,
                    });
                    if let Some(param) = slider(figure, place) {
                        handles.push(handle([place_x, y], Some(param), None, [0.; 2]));
                    }
                }
            }
            Shape::Limit { f, at: place } => {
                let place = at(place, values);
                let mut along = Along {
                    values: values.to_vec(),
                    x,
                    f,
                };
                let left = heading(&mut |x| along.at(x), place, -1.);
                let right = heading(&mut |x| along.at(x), place, 1.);
                let text = |heading: Heading| match heading {
                    Heading::To(value) => label(value),
                    Heading::Up => "∞".into(),
                    Heading::Down => "−∞".into(),
                    Heading::Nowhere => "no limit".into(),
                };
                let same = place.is_infinite()
                    || match (left, right) {
                        (Heading::To(a), Heading::To(b)) => (a - b).abs() < 1e-4 * (1. + a.abs()),
                        (left, right) => left == right,
                    };
                note = if same {
                    format!(" = {}", text(right))
                } else {
                    format!(
                        ": {} from the left, {} from the right",
                        text(left),
                        text(right)
                    )
                };
                if place.is_finite() {
                    for side in [left, right] {
                        if let Heading::To(y) = side {
                            part(Part::Dot {
                                at: [place, y],
                                open: true,
                            });
                        }
                    }
                } else if let Heading::To(y) = right {
                    part(Part::Line {
                        points: vec![[view.x.low, y], [view.x.high, y]],
                        weight: Weight::Dashed,
                    });
                }
            }
            Shape::Dots { f, over } => {
                let (low, high) = (view.x.low.ceil(), view.x.high.floor());
                let count = (high - low).clamp(0., 600.) as i32;
                for i in 0..=count {
                    let k = low + f64::from(i);
                    work[*over] = k;
                    let y = f.eval(&work);
                    if y.is_finite() {
                        part(Part::Stem([k, y]));
                    }
                }
                work.copy_from_slice(values);
            }
            Shape::Field { p, q } => {
                let cell = 34.;
                let columns = (size[0] / cell).floor().max(2.) as usize;
                let rows = (size[1] / cell).floor().max(2.) as usize;
                let mut arrows = Vec::new();
                let mut largest = 0f64;
                for row in 0..rows {
                    for column in 0..columns {
                        let place = [
                            view.x.at((column as f64 + 0.5) / columns as f64),
                            view.y.at((row as f64 + 0.5) / rows as f64),
                        ];
                        work[figure.x] = place[0];
                        work[figure.y] = place[1];
                        let along = [p.eval(&work), q.eval(&work)];
                        let strength = along[0].hypot(along[1]);
                        if strength.is_finite() && strength > 0. {
                            largest = largest.max(strength);
                            arrows.push((place, along, strength));
                        }
                    }
                }
                work.copy_from_slice(values);
                part(Part::Arrows(
                    arrows
                        .into_iter()
                        .map(|(place, along, strength)| {
                            (place, along, (strength / largest).sqrt() as f32)
                        })
                        .collect(),
                ));
            }
            Shape::Flow { p, q, from } if from.len() == 2 => {
                let start = [at(&from[0], values), at(&from[1], values)];
                let (wide, tall) = (view.x.span(), view.y.span());
                let mut speed = |s: &[f64]| -> Vec<f64> {
                    work[figure.x] = s[0];
                    work[figure.y] = s[1];
                    let (u, v) = (p.eval(&work), q.eval(&work));
                    // The same distance on screen every step, however strong the field is.
                    let size = (u / wide).hypot(v / tall);
                    if size > 1e-12 {
                        vec![u / size, v / size]
                    } else {
                        vec![0.; 2]
                    }
                };
                if start.iter().all(|v| v.is_finite()) {
                    let line: Vec<Pos> = calculus::path(
                        |_, s| speed(s),
                        (0., &start),
                        6.,
                        3000,
                        (wide + tall) * 20. + start[0].abs() + start[1].abs(),
                    )
                    .into_iter()
                    .map(|(_, s)| [s[0], s[1]])
                    .collect();
                    part(across(line, Weight::Strong));
                    part(Part::Dot {
                        at: start,
                        open: false,
                    });
                    let sliders = [slider(figure, &from[0]), slider(figure, &from[1])];
                    if sliders.iter().any(Option::is_some) {
                        handles.push(handle(start, sliders[0], sliders[1], [0.; 2]));
                    }
                }
                work.copy_from_slice(values);
            }
            Shape::Motion { f, state, starts } => {
                if let [y] = state[..] {
                    let cell = 26.;
                    let columns = (size[0] / cell).floor().max(2.) as usize;
                    let rows = (size[1] / cell).floor().max(2.) as usize;
                    let mut strokes = Vec::new();
                    for row in 0..rows {
                        for column in 0..columns {
                            let place = [
                                view.x.at((column as f64 + 0.5) / columns as f64),
                                view.y.at((row as f64 + 0.5) / rows as f64),
                            ];
                            work[x] = place[0];
                            work[y] = place[1];
                            let slope = f.eval(&work);
                            if slope.is_finite() {
                                strokes.push((place, slope));
                            }
                        }
                    }
                    work.copy_from_slice(values);
                    part(Part::Slopes(strokes));
                }
                for start in starts {
                    let ends = (view.x.low, view.x.high);
                    let line = solution(figure, f, state, start, values, ends);
                    if line.len() > 1 {
                        part(across(line, Weight::Strong));
                    }
                    let place = [at(&start.0, values), at(&start.1[0], values)];
                    if place.iter().all(|v| v.is_finite()) {
                        part(Part::Dot {
                            at: place,
                            open: false,
                        });
                        let sliders = [slider(figure, &start.0), slider(figure, &start.1[0])];
                        if sliders.iter().any(Option::is_some) {
                            handles.push(handle(place, sliders[0], sliders[1], [0.; 2]));
                        }
                    }
                }
            }
            Shape::Implicit {
                f,
                fill,
                strict,
                complex,
            } => {
                let cells = (
                    (size[0] / 5.).clamp(20., 220.) as usize,
                    (size[1] / 4.).clamp(20., 200.) as usize,
                );
                let mut value = plane_value(figure, f, *complex, values);
                let found = contour(&mut *value, view, cells, *fill);
                if *fill {
                    part(Part::Fill(found.strips));
                }
                let weight = match (*fill, *strict) {
                    (true, true) => Weight::Dashed,
                    (true, false) => Weight::Thin,
                    _ => Weight::Strong,
                };
                for line in found.lines {
                    part(across(line, weight));
                }
            }
            Shape::Roots { f } => {
                let value = in_the_plane(figure, values);
                let reach = view.x.high.abs().max(view.x.low.abs()).clamp(3., 50.);
                let found = complex::roots(|z| value(f, z), reach);
                note = match found.len() {
                    0 => ": no solutions here".into(),
                    1 => ": one solution".into(),
                    count => format!(": {count} solutions"),
                };
                for z in found {
                    let place = [z.re, z.im].map(|v| if v.abs() < 1e-9 { 0. } else { v });
                    part(Part::Arrow {
                        from: [0.; 2],
                        to: place,
                        text: complex_text(place),
                    });
                }
            }
            Shape::Number { f } => {
                let z = in_the_plane(figure, values)(f, 0_f64.into());
                let place = [z.re, z.im].map(|v| if v.abs() < 1e-12 { 0. } else { v });
                if place.iter().all(|v| v.is_finite()) {
                    note = format!(
                        ": length {}, angle {}°",
                        label(z.size()),
                        label(place[1].atan2(place[0]).to_degrees())
                    );
                    part(Part::Arrow {
                        from: [0.; 2],
                        to: place,
                        text: complex_text(place),
                    });
                }
            }
            Shape::Vector { from, along } if along.len() == 2 => {
                let [fx, fy] = [at(&from[0], values), at(&from[1], values)];
                let [u, v] = [at(&along[0], values), at(&along[1], values)];
                if [fx, fy, u, v].iter().all(|v| v.is_finite()) {
                    note = format!(": length {}", label(u.hypot(v)));
                    part(Part::Arrow {
                        from: [fx, fy],
                        to: [fx + u, fy + v],
                        text: item.label.clone(),
                    });
                    let tip = [slider(figure, &along[0]), slider(figure, &along[1])];
                    if tip.iter().any(Option::is_some) {
                        handles.push(handle([fx + u, fy + v], tip[0], tip[1], [fx, fy]));
                    }
                    let tail = [slider(figure, &from[0]), slider(figure, &from[1])];
                    if tail.iter().any(Option::is_some) {
                        handles.push(handle([fx, fy], tail[0], tail[1], [0.; 2]));
                    }
                }
            }
            Shape::Outline { points, closed } if points[0].len() == 2 => {
                let mut line: Vec<Pos> = points
                    .iter()
                    .map(|p| [at(&p[0], values), at(&p[1], values)])
                    .collect();
                if line.iter().flatten().all(|v| v.is_finite()) {
                    let length: f64 = line
                        .windows(2)
                        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
                        .sum();
                    if *closed {
                        let twice: f64 = (0..line.len())
                            .map(|i| {
                                let (a, b) = (line[i], line[(i + 1) % line.len()]);
                                a[0] * b[1] - b[0] * a[1]
                            })
                            .sum();
                        note = format!(": area {}", label((twice / 2.).abs()));
                        part(Part::Fill(polygon(&line)));
                        line.push(line[0]);
                    } else {
                        note = format!(": length {}", label(length));
                    }
                    for (corner, place) in points.iter().zip(&line) {
                        let sliders = [slider(figure, &corner[0]), slider(figure, &corner[1])];
                        if sliders.iter().any(Option::is_some) {
                            handles.push(handle(*place, sliders[0], sliders[1], [0.; 2]));
                        }
                    }
                    part(across(line, Weight::Strong));
                }
            }
            Shape::Matrix { rows, share } => {
                let [a, b, c, d] = [0, 1, 2, 3].map(|i| at(&rows[i], values));
                let share = share
                    .as_ref()
                    .map_or(1., |share| at(share, values).clamp(0., 1.));
                if [a, b, c, d].iter().all(|v| v.is_finite()) {
                    // From standing still to the whole matrix.
                    let [ma, mb, mc, md] = [
                        1. + (a - 1.) * share,
                        b * share,
                        c * share,
                        1. + (d - 1.) * share,
                    ];
                    let to = |x: f64, y: f64| [ma * x + mb * y, mc * x + md * y];
                    let reach = 12;
                    for i in -reach..=reach {
                        let (i, r) = (f64::from(i), f64::from(reach));
                        part(across(vec![to(i, -r), to(i, r)], Weight::Faint));
                        part(across(vec![to(-r, i), to(r, i)], Weight::Faint));
                    }
                    part(Part::Fill(polygon(&[
                        to(0., 0.),
                        to(1., 0.),
                        to(1., 1.),
                        to(0., 1.),
                    ])));
                    part(Part::Arrow {
                        from: [0.; 2],
                        to: to(1., 0.),
                        text: "î".into(),
                    });
                    part(Part::Arrow {
                        from: [0.; 2],
                        to: to(0., 1.),
                        text: "ĵ".into(),
                    });
                    let det = a * d - b * c;
                    let (half, room) = ((a + d) / 2., (a + d).powi(2) / 4. - det);
                    note = format!(": area × {}", label(det));
                    if room >= -1e-12 {
                        let root = room.max(0.).sqrt();
                        let own = [half + root, half - root];
                        note.push_str(&if root > 1e-9 {
                            format!(", eigenvalues {} and {}", label(own[0]), label(own[1]))
                        } else {
                            format!(", eigenvalue {}", label(half))
                        });
                        let plain = b.abs() < 1e-12 && c.abs() < 1e-12 && root < 1e-9;
                        for value in own.iter().take(if root > 1e-9 { 2 } else { 1 }) {
                            if plain {
                                break;
                            }
                            // A direction the matrix only stretches.
                            let along = if b.abs() > 1e-12 {
                                [b, value - a]
                            } else if c.abs() > 1e-12 {
                                [value - d, c]
                            } else if (value - a).abs() < 1e-9 {
                                [1., 0.]
                            } else {
                                [0., 1.]
                            };
                            let length = along[0].hypot(along[1]) / 100.;
                            let end = along.map(|v| v / length);
                            part(across(vec![end.map(|v| -v), end], Weight::Dashed));
                        }
                    } else {
                        let turn = (-room).sqrt().atan2(half).to_degrees();
                        note.push_str(&format!(", turns by {}°", label(turn)));
                    }
                }
            }
            Shape::Levels { f } => {
                let cells = (
                    (size[0] / 6.).clamp(20., 160.) as usize,
                    (size[1] / 6.).clamp(20., 120.) as usize,
                );
                let mut value = plane_value(figure, f, false, values);
                let (columns, rows) = (64, 44);
                let mut heights = Vec::with_capacity((columns + 1) * (rows + 1));
                for j in 0..=rows {
                    for i in 0..=columns {
                        heights.push(value(
                            view.x.at(i as f64 / columns as f64),
                            view.y.at(j as f64 / rows as f64),
                        ));
                    }
                }
                let mut sorted: Vec<f64> =
                    heights.iter().copied().filter(|h| h.is_finite()).collect();
                sorted.sort_by(f64::total_cmp);
                if sorted.len() > 1 {
                    let pick = |q: f64| sorted[((sorted.len() - 1) as f64 * q) as usize];
                    let (low, high) = (pick(0.02), pick(0.98));
                    if high - low > 1e-12 {
                        part(Part::Heat {
                            columns,
                            shares: heights
                                .iter()
                                .map(|h| ((h - low) / (high - low)).clamp(0., 1.) as f32)
                                .collect(),
                        });
                        let step = tick_step(high - low, 9.);
                        let mut level = (low / step).ceil() * step;
                        while level <= high {
                            let line = contour(&mut |x, y| value(x, y) - level, view, cells, false);
                            let longest = line
                                .lines
                                .iter()
                                .max_by_key(|line| line.len())
                                .filter(|line| line.len() > 14)
                                .map(|line| line[line.len() * 2 / 5]);
                            for line in line.lines {
                                part(across(line, Weight::Thin));
                            }
                            if let Some(at) = longest {
                                part(Part::Text {
                                    at,
                                    text: label(level),
                                });
                            }
                            level += step;
                        }
                        note = format!(" from {} to {}", label(sorted[0]), label(pick(1.)));
                    }
                }
            }
            Shape::Data { points } => {
                for at in points {
                    part(Part::Dot {
                        at: *at,
                        open: false,
                    });
                }
            }
            Shape::Fit { kind, of } => {
                if let Shape::Data { points } = &figure.items[*of].shape {
                    match fitting::fit(*kind, points, x) {
                        Some(fit) => {
                            let mut along = Along {
                                values: values.to_vec(),
                                x,
                                f: &fit.curve,
                            };
                            for run in trace(&mut |x| along.at(x), view, samples).runs {
                                part(across(run, Weight::Strong));
                            }
                            note = format!(
                                ": {} = {}, R² = {}",
                                figure.names[1],
                                pretty(&figure.text(&fit.curve)),
                                label((fit.r2 * 1e4).round() / 1e4)
                            );
                            out.curves.insert(index, fit.curve);
                        }
                        None => note = ": these points don't settle it".into(),
                    }
                }
            }
            Shape::Value { f } => note = format!(" = {}", label(at(f, values))),
            _ => {}
        }
        out.notes[index] = note;
        out.handles.extend(handles);
    }
    for (index, twin) in twins(figure, values, view) {
        out.notes[index] = format!(": the same curve as {}", pretty(&figure.items[twin].label));
    }
    out.marks = marks(figure, values, view, &out.curves);
    out
}

/// Curves that lie on an earlier one, as the two sides of an identity do.
fn twins(figure: &Figure, values: &[f64], view: &View) -> Vec<(usize, usize)> {
    let curves: Vec<(usize, Vec<f64>)> = figure
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let Shape::Curve { f, .. } = &item.shape else {
                return None;
            };
            let mut values = values.to_vec();
            let ys = (0..=60)
                .map(|i| {
                    values[figure.x] = view.x.at((f64::from(i) + 0.31) / 61.);
                    f.eval(&values)
                })
                .collect();
            Some((index, ys))
        })
        .collect();
    let near = view.y.span().abs() * 1e-9;
    let same = |a: &[f64], b: &[f64]| {
        a.iter().any(|y| y.is_finite())
            && a.iter().zip(b).all(|(a, b)| {
                (a.is_nan() && b.is_nan()) || a == b || (a - b).abs() <= near + a.abs() * 1e-9
            })
    };
    let mut found = Vec::new();
    for (place, (index, ys)) in curves.iter().enumerate() {
        if let Some((twin, _)) = curves[..place].iter().find(|(_, own)| same(own, ys)) {
            found.push((*index, *twin));
        }
    }
    found
}

/// `2 + 3i` with the signs people write.
fn complex_text([re, im]: Pos) -> String {
    let size = label(im.abs());
    let unit = if size == "1" { String::new() } else { size };
    if im == 0. {
        label(re)
    } else if re == 0. {
        format!("{}{unit}i", if im < 0. { "−" } else { "" })
    } else {
        format!("{} {} {unit}i", label(re), if im < 0. { "−" } else { "+" })
    }
}

/// Typed formulas with the signs of print: `2sin(x)·x²` for `2sin(x)*x^2`.
pub fn pretty(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_ascii_alphabetic() {
            let start = at;
            while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            let word: String = chars[start..at].iter().collect();
            out.push_str(match word.as_str() {
                "pi" => "π",
                "theta" => "θ",
                "alpha" => "α",
                "beta" => "β",
                "gamma" => "γ",
                "delta" => "δ",
                "epsilon" => "ε",
                "lambda" => "λ",
                "mu" => "μ",
                "rho" => "ρ",
                "sigma" => "σ",
                "tau" => "τ",
                "phi" => "φ",
                "omega" => "ω",
                "sqrt" => "√",
                "infinity" => "∞",
                word => word,
            });
            continue;
        }
        if c == '^' {
            let digits = chars[at + 1..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .count();
            // A decimal power such as x^1.5 has no raised point.
            if digits > 0 && chars.get(at + 1 + digits) != Some(&'.') {
                for digit in &chars[at + 1..=at + digits] {
                    let place = *digit as usize - '0' as usize;
                    out.extend("⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(place));
                }
                at += digits + 1;
                continue;
            }
        }
        let next = chars.get(at + 1).copied();
        match (c, next) {
            ('*', _) => out.push('·'),
            ('-', _) => out.push('−'),
            ('<', Some('=')) => {
                out.push('≤');
                at += 1;
            }
            ('>', Some('=')) => {
                out.push('≥');
                at += 1;
            }
            ('!', Some('=')) => {
                out.push('≠');
                at += 1;
            }
            _ => out.push(c),
        }
        at += 1;
    }
    out
}

/// The formula drawn over x by this item, when it is one.
pub fn over_x<'a>(
    item: &'a Item,
    index: usize,
    curves: &'a HashMap<usize, Expr>,
) -> Option<&'a Expr> {
    match &item.shape {
        Shape::Curve { f, .. } => Some(f),
        Shape::Fit { .. } => curves.get(&index),
        _ => None,
    }
}

/// Roots and turning points of the curves, where they start, and where two cross.
fn marks(figure: &Figure, values: &[f64], view: &View, fitted: &HashMap<usize, Expr>) -> Vec<Mark> {
    let x = figure.x;
    let mut values = values.to_vec();
    let steps = 480;
    let xs: Vec<f64> = (0..=steps)
        .map(|i| view.x.at(f64::from(i) / f64::from(steps)))
        .collect();
    let scale = view.y.span().abs().max(1e-300);
    let mut found: Vec<Mark> = Vec::new();
    let add = |found: &mut Vec<Mark>, item: usize, at: Pos, name: &'static str| {
        let at = at.map(|v| if v.abs() < 1e-11 { 0. } else { snapped(v) });
        let near = |other: &Mark| {
            (view.x.share(other.at[0]) - view.x.share(at[0])).abs() < 1e-4
                && (view.y.share(other.at[1]) - view.y.share(at[1])).abs() < 1e-4
        };
        if view.y.holds(at[1]) && view.x.holds(at[0]) && !found.iter().any(near) {
            found.push(Mark { item, at, name });
        }
    };
    let curves: Vec<(usize, &Expr)> = figure
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| !matches!(item.shape, Shape::Fit { .. }))
        .filter_map(|(index, item)| Some((index, over_x(item, index, fitted)?)))
        // A flat line crosses nothing of interest on its own.
        .collect();
    for (index, f) in &curves {
        if !f.mentions(x) {
            continue;
        }
        let mut height = |at: f64| {
            values[x] = at;
            f.eval(&values)
        };
        let ys: Vec<f64> = xs.iter().map(|x| height(*x)).collect();
        for i in 0..xs.len() - 1 {
            let (a, b) = (ys[i], ys[i + 1]);
            let flat = |i: usize| ys.get(i + 1).is_some_and(|next| *next == 0.);
            if a == 0. {
                if !flat(i) && (i == 0 || ys[i - 1] != 0.) {
                    add(&mut found, *index, [xs[i], 0.], "root");
                }
            } else if a.is_finite()
                && b.is_finite()
                && b != 0.
                && (a < 0.) != (b < 0.)
                && let Some(root) = calculus::root(&mut height, xs[i], xs[i + 1], scale)
            {
                add(&mut found, *index, [root, 0.], "root");
            }
        }
        // Turning points: the slope changes sign.
        let slope = known_derivative(f, x);
        for i in 1..xs.len() - 1 {
            let (a, b, c) = (ys[i - 1], ys[i], ys[i + 1]);
            if !(a.is_finite() && b.is_finite() && c.is_finite()) {
                continue;
            }
            let (left, right) = (b - a, c - b);
            // Nearly flat stretches turn a thousand times in their last digits.
            let noise = scale * 1e-9;
            if left.abs() < noise && right.abs() < noise {
                continue;
            }
            if (left < 0.) == (right < 0.) && left != 0. && right != 0. {
                continue;
            }
            if left.abs() + right.abs() > scale * 0.4 {
                continue; // A jump, not a turn.
            }
            let turn = slope
                .as_ref()
                .and_then(|slope| {
                    let mut rate = |at: f64| {
                        values[x] = at;
                        slope.eval(&values)
                    };
                    let size = rate(xs[i - 1]).abs().max(rate(xs[i + 1]).abs());
                    calculus::root(&mut rate, xs[i - 1], xs[i + 1], size)
                })
                .unwrap_or(xs[i]);
            values[x] = turn;
            let y = f.eval(&values);
            let name = if left > 0. || right < 0. {
                "maximum"
            } else {
                "minimum"
            };
            if y.is_finite() {
                add(&mut found, *index, [turn, y], name);
            }
        }
        if view.x.holds(0.) && !view.x.log {
            values[x] = 0.;
            let y = f.eval(&values);
            if y.is_finite() {
                add(&mut found, *index, [0., y], "at x = 0:");
            }
        }
    }
    for (n, (first, f)) in curves.iter().enumerate() {
        for (_, g) in &curves[n + 1..] {
            let mut difference = |at: f64| {
                values[x] = at;
                f.eval(&values) - g.eval(&values)
            };
            let ds: Vec<f64> = xs.iter().map(|x| difference(*x)).collect();
            // The same curve twice meets itself everywhere.
            if ds.iter().all(|d| d.is_nan() || d.abs() < scale * 1e-9) {
                continue;
            }
            let mut places = Vec::new();
            for i in 0..xs.len() - 1 {
                let (a, b) = (ds[i], ds[i + 1]);
                if a == 0. && b != 0. && (i == 0 || ds[i - 1] != 0.) {
                    places.push(xs[i]);
                } else if a.is_finite()
                    && b.is_finite()
                    && b != 0.
                    && a != 0.
                    && (a < 0.) != (b < 0.)
                {
                    places.extend(calculus::root(&mut difference, xs[i], xs[i + 1], scale));
                }
            }
            for place in places {
                values[x] = place;
                let y = f.eval(&values);
                add(&mut found, *first, [place, y], "crossing");
            }
        }
    }
    crossings(figure, &values, view, &curves, &mut |item, at| {
        add(&mut found, item, at, "crossing");
    });
    found.truncate(60);
    found
}

/// Where curves given by equations meet each other or a curve over x, by Newton's method from
/// every cell both pass through.
fn crossings(
    figure: &Figure,
    values: &[f64],
    view: &View,
    curves: &[(usize, &Expr)],
    add: &mut dyn FnMut(usize, Pos),
) {
    type Level<'a> = Box<dyn FnMut(f64, f64) -> f64 + 'a>;
    let mut levels: Vec<(usize, Level<'_>)> = figure
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match &item.shape {
            Shape::Implicit {
                f,
                complex,
                fill: false,
                ..
            } => Some((index, plane_value(figure, f, *complex, values))),
            _ => None,
        })
        .collect();
    let equations = levels.len();
    if equations == 0 || equations + curves.len() < 2 || levels.len() > 6 {
        return;
    }
    for (index, f) in curves {
        let mut values = values.to_vec();
        levels.push((
            *index,
            Box::new(move |x, y| {
                values[figure.x] = x;
                y - f.eval(&values)
            }),
        ));
    }
    let (columns, rows) = (56, 40);
    let place = |i: usize, j: usize| {
        [
            view.x.at(i as f64 / columns as f64),
            view.y.at(j as f64 / rows as f64),
        ]
    };
    let grids: Vec<Vec<f64>> = levels
        .iter_mut()
        .map(|(_, f)| {
            (0..=rows)
                .flat_map(|j| (0..=columns).map(move |i| (i, j)))
                .map(|(i, j)| {
                    let [x, y] = place(i, j);
                    f(x, y)
                })
                .collect()
        })
        .collect();
    let crossed = |grid: &[f64], i: usize, j: usize| {
        let wide = columns + 1;
        let corners = [
            grid[j * wide + i],
            grid[j * wide + i + 1],
            grid[(j + 1) * wide + i],
            grid[(j + 1) * wide + i + 1],
        ];
        corners.iter().all(|v| v.is_finite())
            && corners.iter().any(|v| *v <= 0.)
            && corners.iter().any(|v| *v >= 0.)
    };
    let (wide, tall) = (view.x.span(), view.y.span());
    for first in 0..equations {
        for second in first + 1..levels.len() {
            for j in 0..rows {
                for i in 0..columns {
                    if !crossed(&grids[first], i, j) || !crossed(&grids[second], i, j) {
                        continue;
                    }
                    let [ax, ay] = place(i, j);
                    let [bx, by] = place(i + 1, j + 1);
                    let start = [(ax + bx) / 2., (ay + by) / 2.];
                    let mut at = start;
                    for _ in 0..30 {
                        let [h, k] = [wide * 1e-6, tall * 1e-6];
                        let mut look = |place: usize, x: f64, y: f64| (levels[place].1)(x, y);
                        let [x, y] = at;
                        let (f, g) = (look(first, x, y), look(second, x, y));
                        let fx = (look(first, x + h, y) - look(first, x - h, y)) / (2. * h);
                        let fy = (look(first, x, y + k) - look(first, x, y - k)) / (2. * k);
                        let gx = (look(second, x + h, y) - look(second, x - h, y)) / (2. * h);
                        let gy = (look(second, x, y + k) - look(second, x, y - k)) / (2. * k);
                        let det = fx * gy - fy * gx;
                        let step = [(f * gy - g * fy) / det, (g * fx - f * gx) / det];
                        if !step.iter().all(|v| v.is_finite()) {
                            at = [f64::NAN; 2];
                            break;
                        }
                        at = [x - step[0], y - step[1]];
                        if (step[0] / wide).abs() + (step[1] / tall).abs() < 1e-13 {
                            break;
                        }
                    }
                    let close = (at[0] - start[0]).abs() <= (bx - ax).abs() * 1.5
                        && (at[1] - start[1]).abs() <= (by - ay).abs() * 1.5;
                    if close {
                        add(levels[first].0, at);
                    }
                }
            }
        }
    }
}

/// Whether the horizontal axis reads better in multiples of π: a wave in x itself, not one
/// with a frequency.
pub fn in_pi(figure: &Figure) -> bool {
    use std::f64::consts::PI;
    let x = figure.x;
    let waves = |f: &Expr| {
        f.any(&|part| match part {
            Expr::Call(func, inside) if func.is_trigonometric() && inside.mentions(x) => !inside
                .any(&|part| {
                    matches!(part, Expr::Num(value) if *value == PI)
                        || matches!(part, Expr::Var(index) if *index != x
                            && !figure.params.iter().any(|p| p.index == *index))
                }),
            _ => false,
        })
    };
    let curves: Vec<&Expr> = figure
        .items
        .iter()
        .filter_map(|item| match &item.shape {
            Shape::Curve { f, .. } | Shape::Region { f, .. } => Some(f),
            _ => None,
        })
        .collect();
    let named = matches!(figure.names[0].as_str(), "x" | "theta" | "phi" | "alpha");
    named && !figure.log[0] && !curves.is_empty() && curves.iter().any(|f| waves(f))
}

/// Whether f grows without end close to where it is largest.
fn has_pole(f: &mut dyn FnMut(f64) -> f64, across: &Axis) -> bool {
    let steps = 300;
    let highest = |f: &mut dyn FnMut(f64) -> f64, from: f64, to: f64, steps: i32| {
        (0..=steps)
            .map(|i| {
                let share = from + (to - from) * (f64::from(i) + 0.41) / (f64::from(steps) + 1.);
                let y = f(across.at(share)).abs();
                (share, if y.is_nan() { 0. } else { y })
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((from, 0.))
    };
    let (mut share, first) = highest(f, 0., 1., steps);
    if first.is_infinite() {
        return true;
    }
    let (mut reach, mut now) = (1. / f64::from(steps), first);
    for _ in 0..6 {
        let (from, to) = ((share - reach).max(0.), (share + reach).min(1.));
        let (place, y) = highest(f, from, to, 24);
        if y > now {
            (share, now) = (place, y);
        }
        reach /= 10.;
    }
    now.is_infinite() || now > first * 40.
}

/// The ranges that show everything: the block's own, or else the data. `aspect` is the
/// graph's width over its height.
pub fn natural(figure: &Figure, values: &[f64], aspect: f64) -> View {
    // Beside a shape such as a circle, `y > x` is only shading: the shape decides what to show.
    let shape = |item: &Item| matches!(item.shape, Shape::Implicit { .. });
    let backdrop = figure.items.iter().any(shape)
        && figure
            .items
            .iter()
            .all(|item| !item.shape.over_x() || matches!(item.shape, Shape::Region { .. }));
    let over_x = !backdrop && figure.items.iter().any(|item| item.shape.over_x());
    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    let (low, high) = figure.x_range;
    let measured = figure
        .items
        .iter()
        .any(|item| matches!(item.shape, Shape::Data { .. }));
    let mut work = values.to_vec();
    let wide = Axis::new((low, high), figure.log[0]);
    for item in &figure.items {
        let mut heights = |f: &Expr, ys: &mut Vec<f64>| {
            for i in 0..=300 {
                work[figure.x] = wide.at(f64::from(i) / 300.);
                ys.push(f.eval(&work));
            }
            work.copy_from_slice(values);
        };
        match &item.shape {
            Shape::Curve { f, .. } => heights(f, &mut ys),
            Shape::Tangent { f, .. } | Shape::Limit { f, .. } => {
                // On its own it has no curve to show it against.
                if !figure
                    .items
                    .iter()
                    .any(|item| matches!(item.shape, Shape::Curve { .. }))
                {
                    heights(f, &mut ys);
                }
            }
            Shape::Region { .. } if backdrop => {}
            Shape::Region { f, .. } => {
                heights(f, &mut ys);
                ys.push(0.);
            }
            Shape::Area { f, base, .. } => {
                heights(f, &mut ys);
                match base {
                    Some(base) => heights(base, &mut ys),
                    None => ys.push(0.),
                }
            }
            Shape::Dots { f, over } => {
                for k in low.ceil() as i64..=(high.floor() as i64).min(low.ceil() as i64 + 400) {
                    work[*over] = k as f64;
                    ys.push(f.eval(&work));
                }
                work.copy_from_slice(values);
                ys.push(0.);
            }
            Shape::Motion { f, state, starts } => {
                for start in starts {
                    let line = solution(figure, f, state, start, values, (low, high));
                    ys.extend(line.iter().map(|p| p[1]));
                }
            }
            Shape::Data { points } => {
                xs.extend(points.iter().map(|p| p[0]));
                ys.extend(points.iter().map(|p| p[1]));
            }
            Shape::Implicit {
                f, complex, fill, ..
            } => {
                // A closed shape shows whole; anything longer fills the default range.
                let around = View {
                    x: Axis::new((-10., 10.), false),
                    y: Axis::new((-10., 10.), false),
                };
                let mut value = plane_value(figure, f, *complex, values);
                let found = contour(&mut *value, &around, (80, 80), false);
                for [x, y] in found.lines.into_iter().flatten() {
                    xs.push(x);
                    ys.push(y);
                }
                if *fill && xs.is_empty() {
                    xs.extend([-10., 10.]);
                    ys.extend([-10., 10.]);
                }
            }
            Shape::Path { .. } | Shape::Polar { .. } => {
                for point in running(figure, &item.shape, &mut work) {
                    if let [x, y] = point[..] {
                        xs.push(x);
                        ys.push(y);
                    }
                }
                work.copy_from_slice(values);
            }
            Shape::Point { at: place } if place.len() == 2 => {
                xs.push(at(&place[0], values));
                ys.push(at(&place[1], values));
            }
            Shape::Vector { from, along } if along.len() == 2 => {
                let [x, y] = [at(&from[0], values), at(&from[1], values)];
                xs.extend([x, x + at(&along[0], values)]);
                ys.extend([y, y + at(&along[1], values)]);
            }
            Shape::Outline { points, .. } => {
                for point in points {
                    if let [x, y] = &point[..] {
                        xs.push(at(x, values));
                        ys.push(at(y, values));
                    }
                }
            }
            Shape::Flow { from, .. } if from.len() == 2 => {
                xs.extend([-4., 4., at(&from[0], values)]);
                ys.extend([-4., 4., at(&from[1], values)]);
            }
            Shape::Field { .. } | Shape::Levels { .. } => {
                xs.extend([-4., 4.]);
                ys.extend([-4., 4.]);
            }
            Shape::Number { f } => {
                let z = in_the_plane(figure, values)(f, 0_f64.into());
                xs.extend([0., z.re]);
                ys.extend([0., z.im]);
            }
            Shape::Roots { f } => {
                let value = in_the_plane(figure, values);
                for z in complex::roots(|z| value(f, z), 4.) {
                    xs.extend([z.re, -z.re]);
                    ys.extend([z.im, -z.im]);
                }
            }
            Shape::Matrix { rows, .. } => {
                let reach = rows
                    .iter()
                    .map(|part| at(part, values).abs())
                    .fold(1., f64::max)
                    + 1.;
                xs.extend([-reach, reach]);
                ys.extend([-reach, reach]);
            }
            _ => {}
        }
    }
    xs.retain(|x| x.is_finite());
    ys.retain(|y| y.is_finite());
    let ends = |values: &[f64]| {
        values
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(*v), b.max(*v))
            })
    };
    let (mut x0, mut x1) = if figure.x_given || xs.is_empty() || (over_x && !measured) {
        (low, high)
    } else {
        let (min, max) = ends(&xs);
        let pad = ((max - min) * 0.1).max(if measured { 1e-9 } else { 0.5 });
        (min - pad, max + pad)
    };
    if x0 >= x1 {
        (x0, x1) = (x0 - 1., x0 + 1.);
    }
    if figure.log[0] && !figure.x_given && !xs.is_empty() {
        let positive: Vec<f64> = xs.iter().copied().filter(|x| *x > 0.).collect();
        let (min, max) = ends(&positive);
        if max > min {
            (x0, x1) = (min / 1.3, max * 1.3);
        }
    }
    let (mut y0, mut y1) = if let Some(range) = figure.y_range {
        range
    } else if ys.is_empty() {
        (x0, x1)
    } else {
        if figure.log[1] {
            ys.retain(|y| *y > 0.);
            if ys.is_empty() {
                ys.push(1.);
            }
        }
        ys.sort_by(f64::total_cmp);
        let pick = |q: f64| ys[((ys.len() - 1) as f64 * q).round() as usize];
        let (mut bottom, mut top) = (ys[0], ys[ys.len() - 1]);
        // A curve that runs off to infinity somewhere shows where it is most of the time.
        let endless = figure.items.iter().any(|item| match &item.shape {
            Shape::Curve { f, .. } | Shape::Region { f, .. } => has_pole(
                &mut |x| {
                    work[figure.x] = x;
                    f.eval(&work)
                },
                &wide,
            ),
            _ => false,
        });
        if endless && !measured {
            let (inner, outer) = (pick(0.08), pick(0.92));
            let room = (outer - inner) * 0.6;
            (bottom, top) = ((inner - room).max(bottom), (outer + room).min(top));
        }
        let size = top.abs().max(bottom.abs());
        if top - bottom <= size * 1e-9 {
            let room = if size == 0. { 1. } else { size * 0.5 };
            (bottom, top) = (bottom - room, top + room);
        }
        if figure.log[1] {
            (bottom / 1.6, top * 1.6)
        } else {
            let pad = (top - bottom) * 0.08;
            (bottom - pad, top + pad)
        }
    };
    // Curves in the plane keep their shape: circles stay round.
    let free = !figure.log[0] && !figure.log[1];
    if free && (figure.equal || !over_x) && !(figure.y_range.is_some() && figure.x_given) {
        let (width, tall) = (x1 - x0, y1 - y0);
        if width / tall > aspect && figure.y_range.is_none() {
            let grow = (width / aspect - tall) / 2.;
            (y0, y1) = (y0 - grow, y1 + grow);
        } else if !figure.x_given {
            let grow = (tall * aspect - width) / 2.;
            (x0, x1) = (x0 - grow, x1 + grow);
        }
    }
    View {
        x: Axis::new((x0, x1), figure.log[0]),
        y: Axis::new((y0, y1), figure.log[1]),
    }
}

/// Whether a formula steps rather than bends, for choosing how to draw it.
#[allow(dead_code)]
pub fn steps(f: &Expr) -> bool {
    f.any(&|part| {
        matches!(
            part,
            Expr::Call(
                Func::Floor | Func::Ceil | Func::Round | Func::Sign | Func::Step,
                _
            )
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{super::spec::parse, *};

    fn view(x: (f64, f64), y: (f64, f64)) -> View {
        View {
            x: Axis::new(x, false),
            y: Axis::new(y, false),
        }
    }

    fn drawn(source: &str, view: &View) -> Sketch {
        let figure = parse(source);
        assert_eq!(figure.problems, [], "{source}");
        sketch(&figure, &figure.start(), view, [600., 330.])
    }

    fn dots(sketch: &Sketch) -> Vec<(Pos, bool)> {
        sketch
            .parts
            .iter()
            .filter_map(|(_, part)| match part {
                Part::Dot { at, open } => Some((*at, *open)),
                _ => None,
            })
            .collect()
    }

    fn lines(sketch: &Sketch) -> usize {
        sketch
            .parts
            .iter()
            .filter(|(_, part)| matches!(part, Part::Line { .. }))
            .count()
    }

    #[test]
    fn a_disc_is_traced_with_its_area() {
        let mut disc = |x: f64, y: f64| x * x + y * y - 4.;
        let found = contour(&mut disc, &view((-3., 3.), (-3., 3.)), (90, 90), true);
        let area: f64 = found
            .strips
            .iter()
            .map(|[a, b, c, d]| (b - a) * (d - c))
            .sum();
        assert!((area - 4. * std::f64::consts::PI).abs() < 0.02, "{area}");
        // One closed line, not hundreds of pieces.
        assert_eq!(found.lines.len(), 1);
        let line = &found.lines[0];
        assert_eq!(line[0], line[line.len() - 1]);
        assert!(line.iter().all(|[x, y]| (x.hypot(*y) - 2.).abs() < 0.001));
    }

    #[test]
    fn a_pole_or_a_jump_is_not_a_zero_line() {
        let mut pole = |x: f64, y: f64| 1. / (x - 0.013) + y * 0.;
        let around = view((-3., 3.), (-3., 3.));
        assert!(
            contour(&mut pole, &around, (60, 60), false)
                .lines
                .is_empty()
        );
        // arg(z) = π/4 is half a line; the cut along the negative axis isn't part of it.
        let sketch = drawn("arg(z) = pi/4", &around);
        for (_, part) in &sketch.parts {
            if let Part::Line { points, .. } = part {
                let on = |[x, y]: &Pos| (x - y).abs() < 0.01 && *x > -0.1;
                assert!(points.iter().all(on), "{points:?}");
            }
        }
        assert_eq!(lines(&sketch), 1);
    }

    #[test]
    fn jumps_show_which_end_belongs_to_the_curve() {
        let around = view((-0.5, 2.5), (-1., 3.));
        let found = drawn("y = floor(x)", &around);
        assert_eq!(lines(&found), 4);
        let dots = dots(&found);
        assert!(dots.contains(&([1., 0.], true)), "{dots:?}");
        assert!(dots.contains(&([1., 1.], false)));
        // Pieces that meet have nothing to mark; a steep curve is still one curve.
        for whole in ["{x < 1: x, 2 - x}", "tanh(400(x - 1))", "abs(x)"] {
            let found = drawn(whole, &around);
            assert_eq!((lines(&found), self::dots(&found).len()), (1, 0), "{whole}");
        }
        // Poles break the line without dots.
        let found = drawn("1/(x - 1)", &around);
        assert_eq!((lines(&found), self::dots(&found).len()), (2, 0));
        let found = drawn("tan(x)", &view((-6., 6.), (-4., 4.)));
        assert_eq!((lines(&found), self::dots(&found).len()), (5, 0));
    }

    #[test]
    fn single_missing_points_and_borders_are_exact() {
        let around = view((-3., 3.), (-1., 6.));
        assert_eq!(dots(&drawn("sin(x)/x", &around)), [([0., 1.], true)]);
        assert_eq!(
            dots(&drawn("(x^2 - 1)/(x - 1)", &around)),
            [([1., 2.], true)]
        );
        let [([x, y], true)] = dots(&drawn("(1 - cos(x))/x^2", &around))[..] else {
            panic!("one hole expected")
        };
        assert!(x == 0. && (y - 0.5).abs() < 1e-4, "{y}");
        // The root starts exactly at zero.
        let found = drawn("sqrt(x)", &around);
        let Part::Line { points, .. } = &found.parts[0].1 else {
            panic!()
        };
        assert!(points[0][0].abs() < 1e-9 && points[0][1].abs() < 1e-4);
    }

    #[test]
    fn limits_come_from_both_sides() {
        let note = |source: &str| drawn(source, &view((-3., 3.), (-3., 3.))).notes[0].clone();
        assert_eq!(note("limit of sin(x)/x at 0"), " = 1");
        assert_eq!(note("limit of (1 + 1/x)^x as x -> infinity"), " = 2.718");
        assert_eq!(note("limit of 1/x^2 at 0"), " = ∞");
        assert_eq!(
            note("limit of abs(x)/x at 0"),
            ": −1 from the left, 1 from the right"
        );
    }

    #[test]
    fn marks_find_roots_turns_and_crossings() {
        let names = |source: &str, view: &View| -> Vec<String> {
            drawn(source, view)
                .marks
                .iter()
                .map(|mark| mark.text())
                .collect()
        };
        let found = names("y = x^2 - 1\ny = x - 1", &view((-3., 3.), (-5., 10.)));
        for text in ["x = −1", "x = 1", "minimum (0, −1)"] {
            assert!(found.contains(&text.to_owned()), "{text} in {found:?}");
        }
        // Poles of tan(x) aren't roots.
        let found = drawn("y = tan(x)", &view((-3., 3.), (-10., 10.)));
        assert!(found.marks.iter().all(|mark| mark.at[0].abs() < 0.01));
        // Equations cross as well: a circle and a line, two lines.
        let found = names("x^2 + y^2 = 25\ny = x + 1", &view((-9., 9.), (-6., 6.)));
        for text in ["crossing (3, 4)", "crossing (−4, −3)"] {
            assert!(found.contains(&text.to_owned()), "{text} in {found:?}");
        }
        let found = names("2x + y = 5\nx - y = 1", &view((-9., 9.), (-6., 6.)));
        assert_eq!(found, ["crossing (2, 1)"]);
    }

    #[test]
    fn everything_worked_out_is_in_the_notes() {
        let around = view((-5., 5.), (-5., 5.));
        let note = |source: &str| {
            let sketch = drawn(source, &around);
            sketch.notes.last().unwrap().clone()
        };
        assert_eq!(note("integral of x^2 from 0 to 3"), " = 9");
        assert_eq!(note("area between x and x^2 from 0 to 1"), " = 0.1667");
        assert_eq!(note("tangent to x^2 at 1"), ": slope 2");
        assert_eq!(note("3i + 4j"), ": length 5");
        assert_eq!(note("3 + 4i"), ": length 5, angle 53.13°");
        assert_eq!(note("z^3 = 1"), ": 3 solutions");
        assert_eq!(note("polygon (0, 0), (4, 0), (0, 3)"), ": area 6");
        assert_eq!(
            note("matrix [2, 1; 0, 3]"),
            ": area × 6, eigenvalues 3 and 2"
        );
        assert_eq!(note("matrix [0, -1; 1, 0]"), ": area × 1, turns by 90°");
        assert_eq!(
            note("points (0, 1), (1, 3), (2, 5), (3, 7)\nfit"),
            ": y = 2x + 1, R² = 1"
        );
        assert_eq!(note("a = 3\nb = 2a"), " = 6");
    }

    #[test]
    fn a_differential_equation_follows_its_start() {
        let figure = parse("y' = y\ny(0) = 1");
        let Shape::Motion { f, state, starts } = &figure.items[0].shape else {
            panic!()
        };
        let line = solution(&figure, f, state, &starts[0], &figure.start(), (-2., 2.));
        let (first, last) = (line[0], line[line.len() - 1]);
        assert!((first[1] - (-2_f64).exp()).abs() < 1e-8 && first[0] == -2.);
        assert!((last[1] - 2_f64.exp()).abs() < 1e-8);
        assert!(line.windows(2).all(|pair| pair[0][0] < pair[1][0]));
    }

    #[test]
    fn points_with_sliders_can_be_dragged() {
        let sketch = drawn(
            "a = 2\nb = 1\n(a, b) P\nvector (a, 3) from (1, 1)\ntangent to x^2 at b\nintegral of x from 0 to a",
            &view((-5., 5.), (-5., 9.)),
        );
        let handles: Vec<(Pos, Option<usize>, Option<usize>)> = sketch
            .handles
            .iter()
            .map(|handle| (handle.at, handle.x, handle.y))
            .collect();
        assert_eq!(
            handles,
            [
                ([2., 1.], Some(0), Some(1)),
                ([3., 4.], Some(0), None),
                ([1., 1.], Some(1), None),
                ([2., 0.], Some(0), None),
            ]
        );
    }

    #[test]
    fn views_fit_what_they_show() {
        let shown = |source: &str, aspect: f64| {
            let figure = parse(source);
            assert_eq!(figure.problems, [], "{source}");
            natural(&figure, &figure.start(), aspect)
        };
        // Circles stay round.
        let view = shown("(cos(t), sin(t))", 2.);
        assert!((view.x.span() / view.y.span() - 2.).abs() < 1e-9);
        // The ends of a parabola are part of it; a pole isn't.
        let view = shown("y = x^2\nx from -3 to 3", 2.);
        assert!(view.y.high > 9. && view.y.high < 10.);
        let view = shown("y = 1/x\nx from -5 to 5", 2.);
        assert!(view.y.high < 20., "{view:?}");
        let view = shown("points (10, 2), (20, 4)", 2.);
        assert!(view.x.low > 8. && view.x.high < 22.);
        assert!(shown("log axes\ny = x^2\nx from 1 to 1000", 2.).y.low > 0.);
    }

    #[test]
    fn axes_keep_round_steps_and_survive_zooming() {
        assert_eq!(tick_step(10., 5.), 2.);
        assert_eq!(tick_step(1., 4.), 0.2);
        assert_eq!(tick_step(300., 6.), 50.);
        assert_eq!(label(0.25), "0.25");
        assert_eq!(label(3.0), "3");
        assert_eq!(label(-2.5e-6), "−2.5·10⁻⁶");
        assert_eq!(label(1e6), "10⁶");
        use std::f64::consts::PI;
        assert_eq!(
            [PI, -PI / 2., 1.5 * PI, 0., 2. * PI].map(pi_label),
            ["π", "−π/2", "3π/2", "0", "2π"]
        );
        for (low, high) in [(0., 1e-24), (1e16, 1e16 + 2.), (-1e-30, 1e-30)] {
            let ticks = Axis::new((low, high), false).ticks(7., false);
            assert!(!ticks.is_empty() && ticks.len() <= 16);
            assert!(ticks.iter().all(|x| x.is_finite()));
        }
        assert!(!Axis::new((0., 0.), false).valid());
        assert!(!Axis::new((1., f64::INFINITY), false).valid());
        let axis = Axis::new((1., 1000.), true);
        assert_eq!(axis.ticks(5., false), [1., 10., 100., 1000.]);
        let closer = axis.zoomed(0.5, 2.).zoomed(0.5, 0.5);
        assert!((closer.high - 1000.).abs() < 1e-6);
        assert_eq!(pretty("2sin(pi*x)^2 >= -x^10"), "2sin(π·x)² ≥ −x¹⁰");
    }
}
