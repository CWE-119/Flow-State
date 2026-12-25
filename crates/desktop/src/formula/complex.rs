//! The same formulas with complex numbers, for sets and roots in the complex plane.

use super::{Expr, Func, Func2, Kind, calculus::simplify};
use std::ops::{Add, Div, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

pub const I: Complex = Complex { re: 0., im: 1. };
const UNKNOWN: Complex = Complex {
    re: f64::NAN,
    im: f64::NAN,
};

impl From<f64> for Complex {
    fn from(re: f64) -> Self {
        Self { re, im: 0. }
    }
}
impl Add for Complex {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }
}
impl Sub for Complex {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self {
            re: self.re - other.re,
            im: self.im - other.im,
        }
    }
}
impl Mul for Complex {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }
}
impl Div for Complex {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        let size = other.re * other.re + other.im * other.im;
        Self {
            re: (self.re * other.re + self.im * other.im) / size,
            im: (self.im * other.re - self.re * other.im) / size,
        }
    }
}

impl Complex {
    pub fn size(self) -> f64 {
        self.re.hypot(self.im)
    }
    fn angle(self) -> f64 {
        self.im.atan2(self.re)
    }
    fn polar(size: f64, angle: f64) -> Self {
        Self {
            re: size * angle.cos(),
            im: size * angle.sin(),
        }
    }
    fn exp(self) -> Self {
        Self::polar(self.re.exp(), self.im)
    }
    fn ln(self) -> Self {
        Self {
            re: self.size().ln(),
            im: self.angle(),
        }
    }
    fn power(self, power: Self) -> Self {
        if power.im == 0. && power.re.fract() == 0. && power.re.abs() <= 64. {
            // Whole powers by multiplying, so that i² is exactly −1.
            let raised = (0..power.re.abs() as u32).fold(Self::from(1.), |total, _| total * self);
            return if power.re < 0. {
                Self::from(1.) / raised
            } else {
                raised
            };
        }
        if self.size() == 0. {
            return if power.re > 0. {
                Self::from(0.)
            } else {
                UNKNOWN
            };
        }
        (power * self.ln()).exp()
    }
}

/// The value of `expr` with a complex number for every variable.
pub fn eval(expr: &Expr, vars: &dyn Fn(usize) -> Complex) -> Complex {
    let go = |part: &Expr| eval(part, vars);
    let two = Complex::from(2.);
    match expr {
        Expr::Num(value) => (*value).into(),
        Expr::Var(index) => vars(*index),
        Expr::Neg(a) => Complex::from(0.) - go(a),
        Expr::Add(a, b) => go(a) + go(b),
        Expr::Sub(a, b) => go(a) - go(b),
        Expr::Mul(a, b) => go(a) * go(b),
        Expr::Div(a, b) => go(a) / go(b),
        Expr::Pow(a, b) => go(a).power(go(b)),
        Expr::Call(func, a) => {
            let z = go(a);
            let turned = I * z;
            let back = Complex::from(0.) - turned;
            match func {
                Func::Abs => z.size().into(),
                Func::Arg => z.angle().into(),
                Func::Re => z.re.into(),
                Func::Im => z.im.into(),
                Func::Conj => Complex {
                    re: z.re,
                    im: -z.im,
                },
                Func::Exp => z.exp(),
                Func::Ln => z.ln(),
                Func::Sqrt => z.power(Complex::from(0.5)),
                Func::Sin => (turned.exp() - back.exp()) / (two * I),
                Func::Cos => (turned.exp() + back.exp()) / two,
                Func::Tan => (turned.exp() - back.exp()) / (I * (turned.exp() + back.exp())),
                Func::Sinh => (z.exp() - (Complex::from(0.) - z).exp()) / two,
                Func::Cosh => (z.exp() + (Complex::from(0.) - z).exp()) / two,
                _ if z.im == 0. => func.apply(z.re).into(),
                _ => UNKNOWN,
            }
        }
        Expr::Pair(func, a, b) => {
            let (a, b) = (go(a), go(b));
            if a.im != 0. || b.im != 0. {
                return UNKNOWN;
            }
            match func {
                Func2::Min => a.re.min(b.re).into(),
                Func2::Max => a.re.max(b.re).into(),
                _ => func.apply(a.re, b.re).into(),
            }
        }
        Expr::Factorial(a) => {
            let n = go(a);
            if n.im == 0. {
                super::factorial(n.re).into()
            } else {
                UNKNOWN
            }
        }
        Expr::Total(total) if total.kind != Kind::Integral => {
            let (from, to) = (go(&total.from).re, go(&total.to).re.min(400.));
            let sum = total.kind == Kind::Sum;
            let mut value = Complex::from(if sum { 0. } else { 1. });
            let mut k = from.ceil();
            while k <= to {
                let term = eval(&total.body, &|index| {
                    if index == total.over {
                        k.into()
                    } else {
                        vars(index)
                    }
                });
                value = if sum { value + term } else { value * term };
                k += 1.;
            }
            value
        }
        Expr::Total(_) | Expr::Pieces(_) => UNKNOWN,
    }
}

/// The real and the imaginary part of a formula as formulas of their own, with every other
/// letter real. Only for what a circuit or a wave is made of: sums, products, fractions, whole
/// powers and exponentials.
pub fn parts(expr: &Expr, unit: usize) -> Option<(Expr, Expr)> {
    let zero = || Expr::Num(0.);
    if !expr.mentions(unit) {
        return Some((expr.clone(), zero()));
    }
    let tidy = |re: Expr, im: Expr| Some((simplify(&re), simplify(&im)));
    let add = |a: &Expr, b: &Expr| Expr::Add(Box::new(a.clone()), Box::new(b.clone()));
    let sub = |a: &Expr, b: &Expr| Expr::Sub(Box::new(a.clone()), Box::new(b.clone()));
    let mul = |a: &Expr, b: &Expr| Expr::Mul(Box::new(a.clone()), Box::new(b.clone()));
    let div = |a: &Expr, b: &Expr| Expr::Div(Box::new(a.clone()), Box::new(b.clone()));
    let times = |(a, b): &(Expr, Expr), (c, d): &(Expr, Expr)| {
        tidy(sub(&mul(a, c), &mul(b, d)), add(&mul(a, d), &mul(b, c)))
    };
    match expr {
        Expr::Var(_) => Some((zero(), Expr::Num(1.))),
        Expr::Neg(a) => {
            let (re, im) = parts(a, unit)?;
            tidy(Expr::Neg(re.into()), Expr::Neg(im.into()))
        }
        Expr::Add(a, b) => {
            let (a, b) = (parts(a, unit)?, parts(b, unit)?);
            tidy(add(&a.0, &b.0), add(&a.1, &b.1))
        }
        Expr::Sub(a, b) => {
            let (a, b) = (parts(a, unit)?, parts(b, unit)?);
            tidy(sub(&a.0, &b.0), sub(&a.1, &b.1))
        }
        Expr::Mul(a, b) => times(&parts(a, unit)?, &parts(b, unit)?),
        Expr::Div(a, b) => {
            let (top, (c, d)) = (parts(a, unit)?, parts(b, unit)?);
            let size = add(&mul(&c, &c), &mul(&d, &d));
            let (re, im) = times(&top, &(c, simplify(&Expr::Neg(d.into()))))?;
            tidy(div(&re, &size), div(&im, &size))
        }
        Expr::Pow(a, power) => match **power {
            Expr::Num(n) if n.fract() == 0. && (1. ..=12.).contains(&n) => {
                let base = parts(a, unit)?;
                (1..n as u32).try_fold(base.clone(), |total, _| times(&total, &base))
            }
            Expr::Num(n) if n.fract() == 0. && (-12. ..0.).contains(&n) => {
                let raised = Expr::Pow(a.clone(), Expr::Num(-n).into());
                parts(&div(&Expr::Num(1.), &raised), unit)
            }
            _ if **a == Expr::Num(std::f64::consts::E) => turning(power, unit),
            _ => None,
        },
        Expr::Call(Func::Exp, a) => turning(a, unit),
        Expr::Call(func, a) => {
            let (re, im) = parts(a, unit)?;
            let real = match func {
                Func::Re => re,
                Func::Im => im,
                Func::Abs => size(&re, &im),
                Func::Arg => Expr::Pair(Func2::Atan2, im.into(), re.into()),
                _ => return None,
            };
            Some((real, zero()))
        }
        _ => None,
    }
}

/// e^(a + ib) = e^a (cos b + i sin b)
fn turning(power: &Expr, unit: usize) -> Option<(Expr, Expr)> {
    let (re, im) = parts(power, unit)?;
    let grow = Expr::Pow(Expr::Num(std::f64::consts::E).into(), re.into());
    let part = |func| {
        let turn = Expr::Call(func, Box::new(im.clone()));
        simplify(&Expr::Mul(Box::new(grow.clone()), turn.into()))
    };
    Some((part(Func::Cos), part(Func::Sin)))
}

fn size(re: &Expr, im: &Expr) -> Expr {
    let square = |a: &Expr| Expr::Pow(Box::new(a.clone()), Expr::Num(2.).into());
    let sum = simplify(&Expr::Add(square(re).into(), square(im).into()));
    Expr::Call(Func::Sqrt, sum.into())
}

/// Rewrites |…|, arg, Re and Im of something with the imaginary unit in it, so that the rest
/// can be worked out with real numbers.
pub fn made_real(expr: &Expr, unit: usize) -> Option<Expr> {
    if !expr.mentions(unit) {
        return Some(expr.clone());
    }
    let go = |part: &Expr| made_real(part, unit).map(Box::new);
    Some(match expr {
        Expr::Call(Func::Abs | Func::Arg | Func::Re | Func::Im, _) => parts(expr, unit)?.0,
        Expr::Call(func, a) => Expr::Call(*func, go(a)?),
        Expr::Neg(a) => Expr::Neg(go(a)?),
        Expr::Add(a, b) => Expr::Add(go(a)?, go(b)?),
        Expr::Sub(a, b) => Expr::Sub(go(a)?, go(b)?),
        Expr::Mul(a, b) => Expr::Mul(go(a)?, go(b)?),
        Expr::Div(a, b) => Expr::Div(go(a)?, go(b)?),
        Expr::Pow(a, b) => Expr::Pow(go(a)?, go(b)?),
        _ => return None,
    })
}

/// Where `f` is zero within `reach` of the origin, by Newton's method from many places.
pub fn roots(f: impl Fn(Complex) -> Complex, reach: f64) -> Vec<Complex> {
    let mut found: Vec<Complex> = Vec::new();
    let steps = 14;
    for row in 0..=steps {
        for column in 0..=steps {
            // Slightly off centre, since a start on an axis of symmetry can stay there.
            let place = |at: i32| (f64::from(at) / f64::from(steps) * 2. - 1.) * reach + 0.0137;
            let mut z = Complex {
                re: place(column),
                im: place(row),
            };
            for _ in 0..60 {
                let h = Complex::from(1e-6 * z.size().max(1.));
                let slope = (f(z + h) - f(z - h)) / (h + h);
                let step = f(z) / slope;
                z = z - step;
                if !step.size().is_finite() || step.size() < 1e-13 * z.size().max(1.) {
                    break;
                }
            }
            let good = z.size().is_finite() && f(z).size() < 1e-8 && z.size() < reach * 4.;
            if good && !found.iter().any(|other| (*other - z).size() < 1e-5) {
                found.push(z);
            }
        }
    }
    found.sort_by(|a, b| a.angle().total_cmp(&b.angle()));
    found
}

#[cfg(test)]
mod tests {
    use super::super::{Symbols, Syntax, parse};
    use super::*;

    fn at(source: &str, z: Complex) -> Complex {
        let mut symbols = Symbols {
            graph: true,
            ..Default::default()
        };
        let expr = parse(source, Syntax::Plain, &mut symbols).unwrap();
        eval(&expr, &|index| match symbols.name(index) {
            "z" => z,
            "i" => I,
            name => panic!("{name}"),
        })
    }

    #[test]
    fn values_and_roots_in_the_complex_plane() {
        let z = Complex { re: 3., im: 4. };
        assert_eq!(at("abs(z)", z), 5_f64.into());
        assert_eq!(at("i^2", z), (-1_f64).into());
        assert_eq!(at("conj(z)*z", z), 25_f64.into());
        assert_eq!(at("Re(z) - Im(z)", z), (-1_f64).into());
        assert!((at("e^(i*pi)", z) - Complex::from(-1.)).size() < 1e-12);
        assert!((at("arg(z - 3)", z).re - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        // A filter's gain with real numbers only.
        let mut symbols = Symbols {
            graph: true,
            ..Default::default()
        };
        let source = "20log(abs(1/(1 + j*w*R)^2)) + arg(1/(j*w)) + abs(e^(j*w))";
        let gain = parse(source, Syntax::Plain, &mut symbols).unwrap();
        let unit = symbols.index("j");
        let real = made_real(&gain, unit).unwrap();
        assert!(!real.mentions(unit));
        let mut values = vec![0.; symbols.names.len()];
        (values[symbols.index("w")], values[symbols.index("R")]) = (3., 2.);
        let expected = -20. * 37_f64.log10() - std::f64::consts::FRAC_PI_2 + 1.;
        assert!((real.eval(&values) - expected).abs() < 1e-9);
        assert!(made_real(&parse("j*w", Syntax::Plain, &mut symbols).unwrap(), unit).is_none());
        let fifth = roots(|z| at("z^5 - 1", z), 5.);
        assert_eq!(fifth.len(), 5);
        assert!(fifth.iter().all(|z| (z.size() - 1.).abs() < 1e-9));
    }
}
