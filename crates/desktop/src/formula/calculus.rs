//! Working with formulas: exact derivatives, rearranging for another letter, areas, roots and
//! the paths of differential equations.

use super::{Expr, Func, Func2, Kind, Piece, Total};

fn num(value: f64) -> Expr {
    Expr::Num(value)
}
fn neg(a: Expr) -> Expr {
    Expr::Neg(a.into())
}
fn add(a: Expr, b: Expr) -> Expr {
    Expr::Add(a.into(), b.into())
}
fn sub(a: Expr, b: Expr) -> Expr {
    Expr::Sub(a.into(), b.into())
}
fn mul(a: Expr, b: Expr) -> Expr {
    Expr::Mul(a.into(), b.into())
}
fn div(a: Expr, b: Expr) -> Expr {
    Expr::Div(a.into(), b.into())
}
fn pow(a: Expr, b: Expr) -> Expr {
    Expr::Pow(a.into(), b.into())
}
fn call(func: Func, a: Expr) -> Expr {
    Expr::Call(func, a.into())
}

/// The derivative by `over`, worked out exactly and tidied up. Where a formula has none, such
/// as a factorial, the result is undefined everywhere.
pub fn derivative(expr: &Expr, over: usize) -> Expr {
    simplify(&differentiate(expr, over))
}

/// [`derivative`], or nothing where the formula has none that can be written down.
pub fn known_derivative(expr: &Expr, over: usize) -> Option<Expr> {
    let slope = derivative(expr, over);
    (!slope.any(&|part| matches!(part, Expr::Num(value) if value.is_nan()))).then_some(slope)
}

fn differentiate(expr: &Expr, over: usize) -> Expr {
    if !expr.mentions(over) {
        return num(0.);
    }
    let d = |part: &Expr| differentiate(part, over);
    match expr {
        Expr::Num(_) => num(0.),
        Expr::Var(_) => num(1.),
        Expr::Neg(a) => neg(d(a)),
        Expr::Add(a, b) => add(d(a), d(b)),
        Expr::Sub(a, b) => sub(d(a), d(b)),
        Expr::Mul(a, b) => add(mul(d(a), (**b).clone()), mul((**a).clone(), d(b))),
        Expr::Div(a, b) if !b.mentions(over) => div(d(a), (**b).clone()),
        Expr::Div(a, b) => div(
            sub(mul(d(a), (**b).clone()), mul((**a).clone(), d(b))),
            pow((**b).clone(), num(2.)),
        ),
        Expr::Pow(a, b) => {
            let (base, power) = ((**a).clone(), (**b).clone());
            if !b.mentions(over) {
                let lower = match &power {
                    Expr::Num(n) => num(n - 1.),
                    // One less than a fraction stays a fraction: x^(1/3) gives x^(-2/3).
                    Expr::Div(top, bottom) => match (&**top, &**bottom) {
                        (Expr::Num(top), Expr::Num(bottom)) => div(num(top - bottom), num(*bottom)),
                        _ => sub(power.clone(), num(1.)),
                    },
                    _ => sub(power.clone(), num(1.)),
                };
                mul(mul(power, pow(base, lower)), d(a))
            } else if !a.mentions(over) {
                let growth = if base == num(std::f64::consts::E) {
                    d(b)
                } else {
                    mul(d(b), call(Func::Ln, base.clone()))
                };
                mul(pow(base, power), growth)
            } else {
                // a^b is e^(b ln a).
                let inner = add(
                    mul(d(b), call(Func::Ln, base.clone())),
                    div(mul(power.clone(), d(a)), base.clone()),
                );
                mul(pow(base, power), inner)
            }
        }
        Expr::Call(func, a) => {
            let inside = (**a).clone();
            let square = |a: Expr| pow(a, num(2.));
            let outer = match func {
                Func::Sin => call(Func::Cos, inside),
                Func::Cos => neg(call(Func::Sin, inside)),
                Func::Tan => div(num(1.), square(call(Func::Cos, inside))),
                Func::Sec => mul(call(Func::Sec, inside.clone()), call(Func::Tan, inside)),
                Func::Csc => neg(mul(
                    call(Func::Csc, inside.clone()),
                    call(Func::Cot, inside),
                )),
                Func::Cot => neg(div(num(1.), square(call(Func::Sin, inside)))),
                Func::Asin => div(num(1.), call(Func::Sqrt, sub(num(1.), square(inside)))),
                Func::Acos => neg(div(num(1.), call(Func::Sqrt, sub(num(1.), square(inside))))),
                Func::Atan => div(num(1.), add(num(1.), square(inside))),
                Func::Sinh => call(Func::Cosh, inside),
                Func::Cosh => call(Func::Sinh, inside),
                Func::Tanh => div(num(1.), square(call(Func::Cosh, inside))),
                Func::Asinh => div(num(1.), call(Func::Sqrt, add(square(inside), num(1.)))),
                Func::Acosh => div(num(1.), call(Func::Sqrt, sub(square(inside), num(1.)))),
                Func::Atanh => div(num(1.), sub(num(1.), square(inside))),
                Func::Ln => div(num(1.), inside),
                Func::Log10 => div(num(1.), mul(inside, call(Func::Ln, num(10.)))),
                Func::Log2 => div(num(1.), mul(inside, call(Func::Ln, num(2.)))),
                Func::Exp => call(Func::Exp, inside),
                Func::Sqrt => div(num(1.), mul(num(2.), call(Func::Sqrt, inside))),
                Func::Abs => call(Func::Sign, inside),
                Func::Floor | Func::Ceil | Func::Round | Func::Sign | Func::Step => num(0.),
                Func::Re | Func::Im | Func::Arg | Func::Conj => num(f64::NAN),
                Func::Erf => mul(
                    num(2. / std::f64::consts::PI.sqrt()),
                    pow(num(std::f64::consts::E), neg(square(inside))),
                ),
            };
            mul(outer, d(a))
        }
        Expr::Pair(func, a, b) => {
            let either = |relation| {
                Expr::Pieces(vec![
                    Piece {
                        when: vec![super::Condition {
                            left: (**a).clone(),
                            relation,
                            right: (**b).clone(),
                        }],
                        then: d(a),
                    },
                    Piece {
                        when: Vec::new(),
                        then: d(b),
                    },
                ])
            };
            match func {
                Func2::Min => either(super::Relation::LessEqual),
                Func2::Max => either(super::Relation::MoreEqual),
                Func2::Mod if !b.mentions(over) => d(a),
                Func2::Atan2 => div(
                    sub(mul((**b).clone(), d(a)), mul((**a).clone(), d(b))),
                    add(pow((**a).clone(), num(2.)), pow((**b).clone(), num(2.))),
                ),
                Func2::Mod | Func2::Choose => num(f64::NAN),
            }
        }
        Expr::Factorial(_) => num(f64::NAN),
        Expr::Total(total) => {
            let again = |body: Expr| {
                Expr::Total(Box::new(Total {
                    body,
                    ..(**total).clone()
                }))
            };
            let still = !total.from.mentions(over) && !total.to.mentions(over);
            // How much the area gains where this end moves.
            let edge = |limit: &Expr| {
                if !limit.mentions(over) {
                    return num(0.);
                }
                let height = total
                    .body
                    .with(&|index| (index == total.over).then(|| limit.clone()));
                mul(height, d(limit))
            };
            match total.kind {
                Kind::Sum if still => again(d(&total.body)),
                Kind::Integral => {
                    let inside = if total.body.mentions(over) {
                        again(d(&total.body))
                    } else {
                        num(0.)
                    };
                    add(inside, sub(edge(&total.to), edge(&total.from)))
                }
                _ => num(f64::NAN),
            }
        }
        Expr::Pieces(pieces) => Expr::Pieces(
            pieces
                .iter()
                .map(|piece| Piece {
                    when: piece.when.clone(),
                    then: d(&piece.then),
                })
                .collect(),
        ),
    }
}

/// One product: a number, and factors with their powers, negative below the line.
struct Product {
    number: f64,
    factors: Vec<(Expr, f64)>,
}

fn whole(value: f64) -> bool {
    value.fract() == 0. && value.abs() < 1e9
}

impl Product {
    fn of(expr: &Expr) -> Product {
        let mut product = Product {
            number: 1.,
            factors: Vec::new(),
        };
        product.take(expr, 1.);
        // The same factor above and below cancels.
        product.factors.retain(|(_, power)| *power != 0.);
        product
    }

    fn take(&mut self, expr: &Expr, power: f64) {
        match expr {
            // π and e stay as they are written.
            Expr::Num(value) if *value != std::f64::consts::PI && *value != std::f64::consts::E => {
                self.number *= value.powf(power);
            }
            Expr::Neg(a) if whole(power) => {
                if power % 2. != 0. {
                    self.number = -self.number;
                }
                self.take(a, power);
            }
            Expr::Mul(a, b) if whole(power) => {
                self.take(a, power);
                self.take(b, power);
            }
            Expr::Div(a, b) if whole(power) => {
                self.take(a, power);
                self.take(b, -power);
            }
            Expr::Pow(a, b) if whole(power) && matches!(**b, Expr::Num(_)) => {
                if let Expr::Num(inner) = **b {
                    self.take(a, inner * power);
                }
            }
            _ => match self.factors.iter_mut().find(|(other, _)| other == expr) {
                Some((_, total)) => *total += power,
                None => self.factors.push((expr.clone(), power)),
            },
        }
    }

    /// The product without its sign, written with the simplest factors first.
    fn build(mut self) -> Expr {
        self.factors.sort_by_key(|(base, _)| match base {
            Expr::Num(_) => 0,
            Expr::Var(_) => 1,
            _ => 2,
        });
        let mut number = self.number.abs();
        let mut under = 1.;
        // A coefficient such as 1/3 is easier to read as a fraction.
        if !whole(number)
            && let Some(bottom) = (2..=360).map(f64::from).find(|bottom| {
                let top = number * bottom;
                (top - top.round()).abs() < 1e-9 * top.max(1.)
            })
        {
            (number, under) = ((number * bottom).round(), bottom);
        }
        let side = |number: f64, sign: f64| -> Option<Expr> {
            let number = (number != 1.).then(|| num(number));
            let factors = self.factors.iter().filter(|(_, power)| power * sign > 0.);
            number
                .into_iter()
                .chain(factors.map(|(base, power)| match power.abs() {
                    1. => base.clone(),
                    power => pow(base.clone(), num(power)),
                }))
                .reduce(mul)
        };
        let top = side(number, 1.).unwrap_or(num(1.));
        match side(under, -1.) {
            Some(bottom) => div(top, bottom),
            None => top,
        }
    }
}

/// Collects the terms of a sum, each as a number times the rest.
fn terms(expr: &Expr, sign: f64, found: &mut Vec<(f64, Option<Expr>)>) {
    match expr {
        Expr::Add(a, b) => {
            terms(a, sign, found);
            terms(b, sign, found);
        }
        Expr::Sub(a, b) => {
            terms(a, sign, found);
            terms(b, -sign, found);
        }
        Expr::Neg(a) => terms(a, -sign, found),
        _ => {
            let product = Product::of(expr);
            let number = product.number * sign;
            let rest = Product {
                number: 1.,
                factors: product.factors,
            }
            .build();
            let rest = (rest != num(1.)).then_some(rest);
            match found.iter_mut().find(|(_, other)| *other == rest) {
                Some((total, _)) => *total += number,
                None => found.push((number, rest)),
            }
        }
    }
}

/// The same value with less to read: numbers multiplied out, like terms collected, ones and
/// zeros gone. It may cancel a factor that is zero somewhere, so it is for results such as a
/// derivative and not for what somebody wrote.
pub fn simplify(expr: &Expr) -> Expr {
    let s = simplify;
    match expr {
        Expr::Num(_) | Expr::Var(_) => expr.clone(),
        Expr::Neg(_) | Expr::Add(..) | Expr::Sub(..) => {
            let inner = match expr {
                Expr::Neg(a) => neg(s(a)),
                Expr::Add(a, b) => add(s(a), s(b)),
                Expr::Sub(a, b) => sub(s(a), s(b)),
                _ => return expr.clone(),
            };
            let mut found = Vec::new();
            terms(&inner, 1., &mut found);
            if found.iter().any(|(number, _)| number.is_nan()) {
                return num(f64::NAN);
            }
            found.retain(|(number, _)| number.abs() > 1e-14);
            // A leading minus is easy to overlook, so a positive term goes first.
            if let Some(first) = found.iter().position(|(number, _)| *number > 0.) {
                let term = found.remove(first);
                found.insert(0, term);
            }
            let mut total: Option<Expr> = None;
            for (number, rest) in found {
                let size = match &rest {
                    None => num(number.abs()),
                    Some(rest) if number.abs() == 1. => rest.clone(),
                    Some(rest) => {
                        let mut product = Product::of(rest);
                        product.number *= number.abs();
                        product.build()
                    }
                };
                total = Some(match (total, number < 0.) {
                    (None, false) => size,
                    (None, true) => neg(size),
                    (Some(total), false) => add(total, size),
                    (Some(total), true) => sub(total, size),
                });
            }
            total.unwrap_or(num(0.))
        }
        Expr::Mul(a, b) | Expr::Div(a, b) => {
            let inner = if matches!(expr, Expr::Mul(..)) {
                mul(s(a), s(b))
            } else {
                div(s(a), s(b))
            };
            let product = Product::of(&inner);
            if product.number == 0. {
                return num(0.);
            }
            if !product.number.is_finite() {
                return num(f64::NAN);
            }
            let negative = product.number < 0.;
            let product = product.build();
            if negative { neg(product) } else { product }
        }
        Expr::Pow(a, b) => match (s(a), s(b)) {
            (_, Expr::Num(0.)) => num(1.),
            (a, Expr::Num(1.)) => a,
            (Expr::Num(a), Expr::Num(b)) if whole(a) && whole(b) && whole(a.powf(b)) => {
                num(a.powf(b))
            }
            // (x²)³ is x⁶, but (x²)^(1/2) is |x|, so only whole powers multiply.
            (Expr::Pow(a, inner), Expr::Num(outer))
                if whole(outer) && matches!(*inner, Expr::Num(n) if whole(n)) =>
            {
                let Expr::Num(inner) = *inner else {
                    return pow(*a, num(outer));
                };
                pow(*a, num(inner * outer))
            }
            (Expr::Call(Func::Sqrt, a), Expr::Num(2.)) => *a,
            (a, b) => pow(a, b),
        },
        Expr::Call(func, a) => match (func, s(a)) {
            (Func::Sin | Func::Tan | Func::Sinh | Func::Sqrt, Expr::Num(0.)) => num(0.),
            (Func::Cos | Func::Exp | Func::Cosh, Expr::Num(0.)) => num(1.),
            (Func::Ln, Expr::Num(1.)) => num(0.),
            (Func::Ln, Expr::Num(std::f64::consts::E)) => num(1.),
            (Func::Sqrt, Expr::Num(n)) if n > 0. && whole(n.sqrt()) => num(n.sqrt()),
            (func, a) => call(*func, a),
        },
        Expr::Pair(func, a, b) => Expr::Pair(*func, s(a).into(), s(b).into()),
        Expr::Factorial(a) => Expr::Factorial(s(a).into()),
        Expr::Total(total) => {
            let body = s(&total.body);
            if body == num(0.) {
                return num(0.);
            }
            Expr::Total(Box::new(Total {
                from: s(&total.from),
                to: s(&total.to),
                body,
                ..(**total).clone()
            }))
        }
        Expr::Pieces(pieces) => {
            let pieces: Vec<Piece> = pieces
                .iter()
                .map(|piece| Piece {
                    when: piece.when.clone(),
                    then: s(&piece.then),
                })
                .collect();
            Expr::Pieces(pieces)
        }
    }
}

fn occurrences(expr: &Expr, var: usize) -> usize {
    match expr {
        Expr::Var(index) => usize::from(*index == var),
        _ => expr.parts().iter().map(|part| occurrences(part, var)).sum(),
    }
}

/// Solves `left = right` for `var`: by undoing one step after another where the letter appears
/// once, or by collecting its terms where they are all of the first degree.
pub fn isolate(left: &Expr, right: &Expr, var: usize) -> Option<Expr> {
    let count = occurrences(left, var) + occurrences(right, var);
    if count == 0 {
        return None;
    }
    if count == 1 {
        let (side, other) = if occurrences(left, var) == 1 {
            (left, right)
        } else {
            (right, left)
        };
        if let Some(solved) = undo(side.clone(), other.clone(), var) {
            return Some(simplify(&solved));
        }
    }
    let difference = sub(left.clone(), right.clone());
    // Discontinuous step/rounding functions have zero derivative almost everywhere,
    // so they cannot be treated as smooth linear terms.
    let discontinuous = difference.any(&|part| match part {
        Expr::Pieces(_) => part.mentions(var),
        Expr::Call(
            Func::Step | Func::Floor | Func::Ceil | Func::Round | Func::Sign | Func::Abs,
            inner,
        ) => inner.mentions(var),
        _ => false,
    });
    if discontinuous {
        return None;
    }
    let slope = known_derivative(&difference, var)?;
    if slope.mentions(var) || slope == num(0.) {
        return None;
    }
    let rest = difference.with(&|index| (index == var).then(|| num(0.)));
    let solved = simplify(&div(neg(rest), slope));
    // A step function is flat almost everywhere without being constant.
    (!solved.any(&|part| matches!(part, Expr::Num(value) if !value.is_finite()))).then_some(solved)
}

fn undo(mut side: Expr, mut other: Expr, var: usize) -> Option<Expr> {
    loop {
        let has = |part: &Expr| part.mentions(var);
        (side, other) = match side {
            Expr::Var(index) if index == var => return Some(other),
            Expr::Neg(a) => (*a, neg(other)),
            Expr::Add(a, b) if has(&a) => (*a, sub(other, *b)),
            Expr::Add(a, b) => (*b, sub(other, *a)),
            Expr::Sub(a, b) if has(&a) => (*a, add(other, *b)),
            Expr::Sub(a, b) => (*b, sub(*a, other)),
            Expr::Mul(a, b) if has(&a) => (*a, div(other, *b)),
            Expr::Mul(a, b) => (*b, div(other, *a)),
            Expr::Div(a, b) if has(&a) => (*a, mul(other, *b)),
            Expr::Div(a, b) => (*b, div(*a, other)),
            Expr::Pow(a, b) if has(&a) => {
                let root = match *b {
                    Expr::Num(2.) => call(Func::Sqrt, other),
                    power => pow(other, div(num(1.), power)),
                };
                (*a, root)
            }
            Expr::Pow(a, b) => {
                let ln = call(Func::Ln, other);
                let power = if *a == num(std::f64::consts::E) {
                    ln
                } else {
                    div(ln, call(Func::Ln, *a))
                };
                (*b, power)
            }
            Expr::Call(func, a) => {
                let e = num(std::f64::consts::E);
                let undone = match func {
                    Func::Sin => call(Func::Asin, other),
                    Func::Cos => call(Func::Acos, other),
                    Func::Tan => call(Func::Atan, other),
                    Func::Asin => call(Func::Sin, other),
                    Func::Acos => call(Func::Cos, other),
                    Func::Atan => call(Func::Tan, other),
                    Func::Sinh => call(Func::Asinh, other),
                    Func::Cosh => call(Func::Acosh, other),
                    Func::Tanh => call(Func::Atanh, other),
                    Func::Ln => pow(e, other),
                    Func::Log10 => pow(num(10.), other),
                    Func::Log2 => pow(num(2.), other),
                    Func::Exp => call(Func::Ln, other),
                    Func::Sqrt => pow(other, num(2.)),
                    _ => return None,
                };
                (*a, undone)
            }
            _ => return None,
        };
    }
}

/// The area under `f`, by Gauss' rule on short stretches. The ends themselves are never looked
/// at, so a pole there does no harm, and either end may be infinite.
pub fn quadrature(mut f: impl FnMut(f64) -> f64, from: f64, to: f64) -> f64 {
    const POINTS: [(f64, f64); 5] = [
        (0., 0.568_888_888_888_888_9),
        (-0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
        (0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
        (-0.906_179_845_938_664, 0.236_926_885_056_189_08),
        (0.906_179_845_938_664, 0.236_926_885_056_189_08),
    ];
    if from.is_nan() || to.is_nan() {
        return f64::NAN;
    }
    if from == to {
        return 0.;
    }
    if from > to {
        return -quadrature(f, to, from);
    }
    // An endless side is folded into a short one.
    let mut inside = |s: f64| match (from.is_finite(), to.is_finite()) {
        (true, true) => f(s),
        (true, false) => f(from + s / (1. - s)) / (1. - s).powi(2),
        (false, true) => f(to - s / (1. - s)) / (1. - s).powi(2),
        (false, false) => {
            let room = 1. - s * s;
            f(s / room) * (1. + s * s) / room.powi(2)
        }
    };
    let (low, high) = match (from.is_finite(), to.is_finite()) {
        (true, true) => (from, to),
        (false, false) => (-1., 1.),
        _ => (0., 1.),
    };
    let stretches = 48;
    let half = (high - low) / f64::from(stretches) / 2.;
    let mut total = 0.;
    for stretch in 0..stretches {
        let middle = low + half * f64::from(2 * stretch + 1);
        for (at, weight) in POINTS {
            total += weight * inside(middle + half * at);
        }
    }
    total * half
}

/// Where `f` changes sign between two samples, to the last digits. A jump or a pole isn't one.
pub fn root(mut f: impl FnMut(f64) -> f64, mut a: f64, mut b: f64, scale: f64) -> Option<f64> {
    let mut left = f(a);
    for _ in 0..60 {
        let middle = (a + b) / 2.;
        let value = f(middle);
        if (value < 0.) == (left < 0.) {
            (a, left) = (middle, value);
        } else {
            b = middle;
        }
    }
    let x = (a + b) / 2.;
    (f(x).abs() < scale * 1e-3).then_some(x)
}

/// Follows a differential equation from a start, by the classic Runge–Kutta method. `f` gives
/// the rate of change of every quantity at x. Stops where the path runs off.
pub fn path(
    mut f: impl FnMut(f64, &[f64]) -> Vec<f64>,
    start: (f64, &[f64]),
    to: f64,
    steps: usize,
    limit: f64,
) -> Vec<(f64, Vec<f64>)> {
    let (mut x, mut state) = (start.0, start.1.to_vec());
    let h = (to - x) / steps as f64;
    let mut found = vec![(x, state.clone())];
    let moved = |state: &[f64], rate: &[f64], by: f64| -> Vec<f64> {
        state.iter().zip(rate).map(|(y, r)| y + r * by).collect()
    };
    for step in 1..=steps {
        let a = f(x, &state);
        let b = f(x + h / 2., &moved(&state, &a, h / 2.));
        let c = f(x + h / 2., &moved(&state, &b, h / 2.));
        let d = f(x + h, &moved(&state, &c, h));
        for (i, y) in state.iter_mut().enumerate() {
            *y += h / 6. * (a[i] + 2. * b[i] + 2. * c[i] + d[i]);
        }
        x = start.0 + h * step as f64;
        if state.iter().any(|y| !y.is_finite()) {
            break;
        }
        found.push((x, state.clone()));
        if state.iter().any(|y| y.abs() > limit) {
            break;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::{Symbols, Syntax, parse};
    use super::*;

    fn symbols() -> Symbols {
        let mut symbols = Symbols {
            graph: true,
            ..Default::default()
        };
        symbols.index("x");
        symbols
    }

    /// The derivative by x as it is written.
    fn slope(source: &str) -> String {
        let mut symbols = symbols();
        let expr = parse(source, Syntax::Plain, &mut symbols).unwrap();
        derivative(&expr, 0).plain(&|index| symbols.name(index).to_owned())
    }

    #[test]
    fn derivatives_are_written_the_way_people_do() {
        for (source, expected) in [
            ("3x^2 + 2x - 7", "6x + 2"),
            ("a*x^2 + b*x + c", "2a*x + b"),
            ("a*sin(b*x)", "a*b*cos(b*x)"),
            ("e^(-x/2)", "-e^(-x/2)/2"),
            ("ln(x)", "1/x"),
            ("sqrt(x)", "1/(2sqrt(x))"),
            ("x*x", "2x"),
            ("5", "0"),
            ("x^n", "n*x^(n - 1)"),
            ("2^x", "2^x*ln(2)"),
            ("integral(sin(t)/t, t, 0, x)", "sin(x)/x"),
        ] {
            // `2a` is typed as 2*a: a word directly after a digit reads the same.
            assert_eq!(slope(source), expected, "{source}");
        }
    }

    #[test]
    fn derivatives_agree_with_small_steps() {
        for source in [
            "x^3*sin(2x)/(1 + x^2)",
            "tan(x) + sec(x) - csc(x) + cot(x)",
            "asin(x/3) + acos(x/4) - atan(x)",
            "sinh(x) + cosh(2x)*tanh(x)",
            "x^x",
            "log(x) + log2(x + 1) + sqrt(1 + x^4)",
            "abs(x - 5) + max(x, 2x - 1) + mod(x, 7)",
            "sum(x^k/k!, k, 1, 6)",
            "{x < 1: x^2, 2x - 1}",
            "erf(x) + asinh(x) + atanh(x/9)",
            "x^(1/3) + 1/x^2",
            "integral(t*x, t, 1, x^2)",
        ] {
            let mut symbols = symbols();
            let expr = parse(source, Syntax::Plain, &mut symbols).unwrap();
            let exact = known_derivative(&expr, 0).unwrap();
            let mut values = vec![0.; symbols.names.len()];
            for x in [0.4, 0.9, 1.7, 2.3] {
                let mut at = |x: f64| {
                    values[0] = x;
                    expr.eval(&values)
                };
                let by_steps = (at(x + 1e-6) - at(x - 1e-6)) / 2e-6;
                values[0] = x;
                let exact = exact.eval(&values);
                assert!(
                    (exact - by_steps).abs() < 1e-5 * (1. + exact.abs()),
                    "{source} at {x}: {exact} and {by_steps}"
                );
            }
        }
        let mut symbols = symbols();
        let expr = parse("x!", Syntax::Plain, &mut symbols).unwrap();
        assert!(known_derivative(&expr, 0).is_none());
    }

    #[test]
    fn formulas_are_rearranged_for_any_letter() {
        let solve = |equation: &str, letter: &str| {
            let mut symbols = symbols();
            let (left, right) = equation.split_once('=').unwrap();
            let left = parse(left, Syntax::Plain, &mut symbols).unwrap();
            let right = parse(right, Syntax::Plain, &mut symbols).unwrap();
            let var = symbols.index(letter);
            isolate(&left, &right, var)
                .map(|solved| solved.plain(&|index| symbols.name(index).to_owned()))
        };
        for (equation, letter, expected) in [
            ("P = V^2/R", "V", "sqrt(P*R)"),
            ("P = V^2/R", "R", "V^2/P"),
            ("F = 9*C/5 + 32", "C", "5(F - 32)/9"),
            ("f = 1/(2pi*sqrt(L*C))", "C", "1/(4pi^2*f^2*L)"),
            ("Q = Q0*e^(-t/T)", "t", "-T*ln(Q/Q0)"),
            ("2x + y = 5 - y", "y", "(5 - 2x)/2"),
            ("1/R = 1/A + 1/B", "R", "1/(1/A + 1/B)"),
        ] {
            assert_eq!(
                solve(equation, letter).as_deref(),
                Some(expected),
                "{equation} for {letter}"
            );
        }
        assert_eq!(solve("y = x^2 + x", "x"), None);
        assert_eq!(solve("y = x + 1", "k"), None);
        assert_eq!(solve("y = x + step(x)", "x"), None);
    }

    #[test]
    fn areas_roots_and_paths_are_accurate() {
        assert!((quadrature(|x| x.ln(), 0., 1.) + 1.).abs() < 1e-3);
        assert!((quadrature(f64::sin, 0., 40.) - (1. - 40_f64.cos())).abs() < 1e-6);
        assert!((quadrature(|x| (-x).exp(), 0., f64::INFINITY) - 1.).abs() < 1e-6);
        assert!((quadrature(|x| x, 3., 1.) + 4.).abs() < 1e-12);
        assert!((root(f64::cos, 1., 2., 1.).unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!(root(|x| 1. / x, -1., 1.5, 1.).is_none());
        // y'' = -y from (0, 1) is the cosine.
        let found = path(|_, s| vec![s[1], -s[0]], (0., &[1., 0.]), 6., 600, 1e6);
        let (x, state) = found.last().unwrap();
        assert!((state[0] - x.cos()).abs() < 1e-8);
        // y' = y² runs off to infinity at x = 1.
        let found = path(|_, s| vec![s[0] * s[0]], (0., &[1.]), 3., 600, 1e4);
        assert!(found.len() < 600);
    }
}
