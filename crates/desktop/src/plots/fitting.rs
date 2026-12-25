//! Best fits through measured points: straight lines, polynomials, growth, power laws and
//! waves, and choosing among them.

use super::spec::FitKind;
use crate::formula::{Expr, Func};

pub struct Fit {
    /// Fixed or inferred model kind (tested and available for legend display).
    #[allow(dead_code)]
    pub kind: FitKind,
    /// The curve, in the variable it was asked for.
    pub curve: Expr,
    /// The share of the scatter the curve explains, at most 1.
    pub r2: f64,
}

/// Solves a small system of equations, or nothing when the points don't settle it.
fn solve(mut rows: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let n = rows.len();
    for column in 0..n {
        let best =
            (column..n).max_by(|a, b| rows[*a][column].abs().total_cmp(&rows[*b][column].abs()))?;
        rows.swap(column, best);
        let pivot = rows[column][column];
        if pivot.abs() < 1e-12 || !pivot.is_finite() {
            return None;
        }
        for row in 0..n {
            if row == column {
                continue;
            }
            let factor = rows[row][column] / pivot;
            let pivot_row = rows[column][column..=n].to_vec();
            for (dst, src) in rows[row][column..=n].iter_mut().zip(&pivot_row) {
                *dst -= factor * src;
            }
        }
    }
    Some((0..n).map(|i| rows[i][n] / rows[i][i]).collect())
}

/// The mix of `basis` functions closest to the points, and what is left over, squared.
fn mix(points: &[[f64; 2]], basis: &[&dyn Fn(f64) -> f64]) -> Option<(Vec<f64>, f64)> {
    if points.len() < basis.len() {
        return None;
    }
    let values: Vec<Vec<f64>> = basis
        .iter()
        .map(|f| points.iter().map(|[x, _]| f(*x)).collect())
        .collect();
    if values.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    // Every basis function at a similar size keeps the sums accurate.
    let sizes: Vec<f64> = values
        .iter()
        .map(|column| column.iter().fold(0_f64, |a, b| a.max(b.abs())).max(1e-300))
        .collect();
    let product = |a: usize, b: &dyn Fn(usize) -> f64| -> f64 {
        (0..points.len())
            .map(|i| values[a][i] / sizes[a] * b(i))
            .sum()
    };
    let rows = (0..basis.len())
        .map(|a| {
            (0..basis.len())
                .map(|b| product(a, &|i| values[b][i] / sizes[b]))
                .chain([product(a, &|i| points[i][1])])
                .collect()
        })
        .collect();
    let found = solve(rows)?;
    let left = points
        .iter()
        .enumerate()
        .map(|(i, [_, y])| {
            let value: f64 = (0..basis.len())
                .map(|a| found[a] * values[a][i] / sizes[a])
                .sum();
            (y - value).powi(2)
        })
        .sum();
    let found = found.iter().zip(&sizes).map(|(c, size)| c / size).collect();
    Some((found, left))
}

/// The rate `b` between `low` and `high` for which `left` over is smallest.
fn search(low: f64, high: f64, steps: usize, left: &dyn Fn(f64) -> f64) -> f64 {
    let at = |i: usize| low + (high - low) * i as f64 / steps as f64;
    let best = (0..=steps)
        .min_by(|a, b| left(at(*a)).total_cmp(&left(at(*b))))
        .unwrap_or(0);
    let (mut a, mut b) = (at(best.saturating_sub(1)), at((best + 1).min(steps)));
    for _ in 0..70 {
        let (first, second) = (a + (b - a) * 0.382, a + (b - a) * 0.618);
        if left(first) < left(second) {
            b = second;
        } else {
            a = first;
        }
    }
    (a + b) / 2.
}

/// Four digits are what a reading is good for.
fn rounded(value: f64) -> f64 {
    if value == 0. || !value.is_finite() {
        return value;
    }
    let digits = 10_f64.powf(5. - value.abs().log10().ceil());
    (value * digits).round() / digits
}

fn num(value: f64) -> Expr {
    Expr::Num(value)
}
/// `3x`, but `x` and `-x` rather than `1x` and `-1x`.
fn times(c: f64, of: Expr) -> Expr {
    if c == 1. {
        of
    } else if c < 0. {
        Expr::Neg(times(-c, of).into())
    } else {
        Expr::Mul(num(c).into(), of.into())
    }
}
fn plus(a: Expr, value: f64) -> Expr {
    if value == 0. {
        a
    } else if value < 0. {
        Expr::Sub(a.into(), num(-value).into())
    } else {
        Expr::Add(a.into(), num(value).into())
    }
}

/// A model: its curve, what it leaves over and how many numbers it was free to choose.
type Model = (FitKind, Expr, f64, usize);

fn polynomial(points: &[[f64; 2]], x: usize, degree: usize) -> Option<Model> {
    // Centred on the middle, high powers stay apart; the result is multiplied out again.
    let middle = points.iter().map(|p| p[0]).sum::<f64>() / points.len() as f64;
    let shifted: Vec<[f64; 2]> = points.iter().map(|[x, y]| [x - middle, *y]).collect();
    let powers: Vec<Box<dyn Fn(f64) -> f64>> = (0..=degree)
        .map(|n| Box::new(move |x: f64| x.powi(n as i32)) as Box<dyn Fn(f64) -> f64>)
        .collect();
    let basis: Vec<&dyn Fn(f64) -> f64> = powers.iter().map(|f| &**f).collect();
    let (found, left) = mix(&shifted, &basis)?;
    let mut plain = vec![0.; degree + 1];
    for (n, c) in found.iter().enumerate() {
        let mut choose = 1.;
        for (k, slot) in plain.iter_mut().enumerate().take(n + 1) {
            // (x − m)^n = Σ C(n, k) x^k (−m)^(n−k)
            *slot += c * choose * (-middle).powi((n - k) as i32);
            choose = choose * (n - k) as f64 / (k + 1) as f64;
        }
    }
    let size = plain
        .iter()
        .zip(0..)
        .map(|(c, n)| c.abs() * points.iter().fold(0_f64, |a, p| a.max(p[0].abs())).powi(n))
        .fold(0_f64, f64::max);
    let mut curve: Option<Expr> = None;
    for (n, c) in plain.iter().enumerate().rev() {
        let reach = points.iter().fold(0_f64, |a, p| a.max(p[0].abs()));
        // Rounding noise isn't a term.
        if c.abs() * reach.powi(n as i32) < size * 1e-9 {
            continue;
        }
        let c = rounded(*c);
        let term = |c: f64| match n {
            0 => num(c),
            1 => times(c, Expr::Var(x)),
            n => times(c, Expr::Pow(Expr::Var(x).into(), num(n as f64).into())),
        };
        curve = Some(match curve {
            None => term(c),
            Some(sum) if c < 0. => Expr::Sub(sum.into(), term(-c).into()),
            Some(sum) => Expr::Add(sum.into(), term(c).into()),
        });
    }
    let kind = [FitKind::Line, FitKind::Quadratic, FitKind::Cubic][degree - 1];
    Some((kind, curve.unwrap_or(num(0.)), left, degree + 1))
}

fn exponential(points: &[[f64; 2]], x: usize) -> Option<Model> {
    let span = span(points)?;
    let one = |_: f64| 1.;
    let left = |b: f64, offset: bool| -> Option<(Vec<f64>, f64)> {
        let grow = |x: f64| (b * x).exp();
        if offset {
            mix(points, &[&grow, &one])
        } else {
            mix(points, &[&grow])
        }
    };
    let model = |offset: bool| -> Option<Model> {
        let reach = 12. / span;
        let b = search(-reach, reach, 240, &|b| {
            left(b, offset).map_or(f64::INFINITY, |(_, left)| left)
        });
        // Nearly straight points could be any slice of a huge curve.
        if b.abs() * span < 0.05 {
            return None;
        }
        let (found, left) = left(b, offset)?;
        let power = times(rounded(b), Expr::Var(x));
        let grow = Expr::Pow(num(std::f64::consts::E).into(), power.into());
        let curve = plus(
            times(rounded(found[0]), grow),
            found.get(1).map_or(0., |c| rounded(*c)),
        );
        Some((
            FitKind::Exponential,
            curve,
            left,
            if offset { 3 } else { 2 },
        ))
    };
    let models: Vec<Model> = [false, true].into_iter().filter_map(model).collect();
    best(points, models)
}

fn logarithmic(points: &[[f64; 2]], x: usize) -> Option<Model> {
    let (found, left) = mix(points, &[&|x: f64| x.ln(), &|_| 1.])?;
    let ln = Expr::Call(Func::Ln, Expr::Var(x).into());
    let curve = plus(times(rounded(found[0]), ln), rounded(found[1]));
    Some((FitKind::Logarithmic, curve, left, 2))
}

fn power(points: &[[f64; 2]], x: usize) -> Option<Model> {
    if points.iter().any(|[x, _]| *x < 0.) {
        return None;
    }
    let left = |b: f64| mix(points, &[&|x: f64| x.powf(b)]);
    let low = if points.iter().any(|[x, _]| *x == 0.) {
        0.05
    } else {
        -6.
    };
    let b = search(low, 6., 240, &|b| {
        left(b).map_or(f64::INFINITY, |(_, left)| left)
    });
    let (found, left) = left(b)?;
    let raised = Expr::Pow(Expr::Var(x).into(), num(rounded(b)).into());
    let curve = times(rounded(found[0]), raised);
    Some((FitKind::Power, curve, left, 2))
}

fn sine(points: &[[f64; 2]], x: usize) -> Option<Model> {
    let span = span(points)?;
    if points.len() < 5 {
        return None;
    }
    let left = |w: f64| {
        mix(
            points,
            &[&|x: f64| (w * x).sin(), &|x: f64| (w * x).cos(), &|_| 1.],
        )
    };
    // From a third of a wave up to two points for each one.
    let fastest = std::f64::consts::PI * (points.len() - 1) as f64 / span;
    let w = search(2. / span, fastest * 0.95, 60 * points.len().min(60), &|w| {
        left(w).map_or(f64::INFINITY, |(_, left)| left)
    });
    let (found, left) = left(w)?;
    let (size, shift) = (found[0].hypot(found[1]), found[1].atan2(found[0]));
    let inside = plus(times(rounded(w), Expr::Var(x)), rounded(shift));
    let wave = Expr::Call(Func::Sin, inside.into());
    let curve = plus(times(rounded(size), wave), rounded(found[2]));
    Some((FitKind::Sine, curve, left, 4))
}

fn span(points: &[[f64; 2]]) -> Option<f64> {
    let (low, high) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p[0]), b.max(p[0]))
        });
    (high > low).then_some(high - low)
}

/// How far the points scatter around their average, squared.
fn scatter(points: &[[f64; 2]]) -> f64 {
    let mean = points.iter().map(|p| p[1]).sum::<f64>() / points.len() as f64;
    points.iter().map(|p| (p[1] - mean).powi(2)).sum()
}

/// The model that explains the points best for the numbers it needs. More freedom always
/// fits closer, so every number a model chooses counts against it.
fn best(points: &[[f64; 2]], models: Vec<Model>) -> Option<Model> {
    let count = points.len() as f64;
    let floor = scatter(points).max(1e-300) * 1e-10;
    let score = |model: &Model| {
        let free = model.3 as f64;
        let room = count - free - 1.;
        let penalty = if room > 0. {
            2. * free + 2. * free * (free + 1.) / room
        } else {
            1e6 + free
        };
        count * ((model.2 + floor) / count).ln() + penalty
    };
    models
        .into_iter()
        .min_by(|a, b| score(a).total_cmp(&score(b)))
}

pub fn fit(kind: FitKind, points: &[[f64; 2]], x: usize) -> Option<Fit> {
    let of = |kind: FitKind| match kind {
        FitKind::Auto => None,
        FitKind::Line => polynomial(points, x, 1),
        FitKind::Quadratic => polynomial(points, x, 2),
        FitKind::Cubic => polynomial(points, x, 3),
        FitKind::Exponential => exponential(points, x),
        FitKind::Logarithmic => logarithmic(points, x),
        FitKind::Power => power(points, x),
        FitKind::Sine => sine(points, x),
    };
    let model = if kind == FitKind::Auto {
        let models = FitKind::ALL
            .iter()
            .filter_map(|(kind, ..)| of(*kind))
            .collect();
        best(points, models)?
    } else {
        of(kind)?
    };
    let all = scatter(points);
    Some(Fit {
        kind: model.0,
        curve: model.1,
        r2: if all > 0. { 1. - model.2 / all } else { 1. },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(f: impl Fn(f64) -> f64, from: f64, to: f64, count: usize) -> Vec<[f64; 2]> {
        (0..count)
            .map(|i| {
                let x = from + (to - from) * i as f64 / (count - 1) as f64;
                [x, f(x)]
            })
            .collect()
    }

    #[test]
    fn the_best_match_finds_the_law_behind_the_points() {
        let text = |points: &[[f64; 2]]| {
            let fit = fit(FitKind::Auto, points, 0).unwrap();
            assert!(fit.r2 > 0.999, "{}", fit.r2);
            (fit.kind, fit.curve.plain(&|_| "x".into()))
        };
        for (points, kind, expected) in [
            (points(|x| 2. * x + 1., 0., 5., 6), FitKind::Line, "2x + 1"),
            (
                points(|x| x * x - 3. * x, -2., 5., 9),
                FitKind::Quadratic,
                "x^2 - 3x",
            ),
            (
                points(|x| 3. * (0.5 * x).exp(), 0., 6., 9),
                FitKind::Exponential,
                "3e^(0.5x)",
            ),
            (
                points(|x| 5. * (1. - (-x / 2.).exp()), 0., 9., 12),
                FitKind::Exponential,
                "-5e^(-0.5x) + 5",
            ),
            (
                points(|x| 2. * x.ln() + 1., 1., 9., 9),
                FitKind::Logarithmic,
                "2ln(x) + 1",
            ),
            (
                points(|x| 4. * x.powf(1.5), 1., 9., 9),
                FitKind::Power,
                "4x^1.5",
            ),
            (
                points(|x| 3. * (2. * x + 0.5).sin() + 1., 0., 8., 40),
                FitKind::Sine,
                "3sin(2x + 0.5) + 1",
            ),
        ] {
            let (found, curve) = text(&points);
            assert_eq!(found, kind, "{curve}");
            assert_eq!(curve, expected);
        }
    }

    #[test]
    fn noise_does_not_earn_a_bigger_model_and_bad_points_are_refused() {
        let noisy: Vec<[f64; 2]> = points(|x| 2. * x + 1., 0., 9., 10)
            .into_iter()
            .enumerate()
            .map(|(i, [x, y])| [x, y + [0.1, -0.12, 0.05, -0.03, 0.08][i % 5]])
            .collect();
        assert_eq!(fit(FitKind::Auto, &noisy, 0).unwrap().kind, FitKind::Line);
        assert!(fit(FitKind::Line, &[[1., 1.], [1., 2.]], 0).is_none());
        assert!(fit(FitKind::Logarithmic, &[[-1., 1.], [1., 2.], [2., 3.]], 0).is_none());
        assert!(fit(FitKind::Cubic, &[[0., 1.], [1., 2.]], 0).is_none());
    }
}
