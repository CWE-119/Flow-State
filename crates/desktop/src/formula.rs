//! Formulas: what the step checker, the graphs and the equations of a note share.
//!
//! [`parse`] reads LaTeX or plain text into an [`Expr`], [`calculus`] differentiates,
//! rearranges and solves one, and [`Expr::plain`] writes it out so that it reads back the same.

pub mod calculus;
pub mod complex;
mod read;

pub use read::{
    GREEK, Syntax, Token, Trouble, closing_differential, environment_end, parse, parse_tokens,
    split, tokens,
};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Var(usize),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Pow(Box<Expr>, Box<Expr>),
    Call(Func, Box<Expr>),
    Pair(Func2, Box<Expr>, Box<Expr>),
    Factorial(Box<Expr>),
    /// A sum, product or integral over a variable of its own.
    Total(Box<Total>),
    /// The first piece whose conditions all hold. Undefined where none does.
    Pieces(Vec<Piece>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Total {
    pub kind: Kind,
    pub over: usize,
    pub from: Expr,
    pub to: Expr,
    pub body: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sum,
    Product,
    Integral,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub when: Vec<Condition>,
    pub then: Expr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    pub left: Expr,
    pub relation: Relation,
    pub right: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Less,
    LessEqual,
    More,
    MoreEqual,
    Equal,
    NotEqual,
}

impl Relation {
    pub fn from_sign(sign: char) -> Option<Self> {
        Some(match sign {
            '<' => Self::Less,
            '≤' => Self::LessEqual,
            '>' => Self::More,
            '≥' => Self::MoreEqual,
            '=' => Self::Equal,
            '≠' => Self::NotEqual,
            _ => return None,
        })
    }
    pub fn text(self) -> &'static str {
        match self {
            Self::Less => "<",
            Self::LessEqual => "<=",
            Self::More => ">",
            Self::MoreEqual => ">=",
            Self::Equal => "=",
            Self::NotEqual => "!=",
        }
    }
    fn holds(self, left: f64, right: f64) -> bool {
        match self {
            Self::Less => left < right,
            Self::LessEqual => left <= right,
            Self::More => left > right,
            Self::MoreEqual => left >= right,
            Self::Equal => left == right,
            Self::NotEqual => left != right,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Sec,
    Csc,
    Cot,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
    Ln,
    Log10,
    Log2,
    Exp,
    Sqrt,
    Abs,
    Floor,
    Ceil,
    Round,
    Sign,
    /// 0 before zero and 1 from there on.
    Step,
    Erf,
    /// Parts of a complex number.
    Re,
    Im,
    Arg,
    Conj,
}

/// Every spelling of a function, the one used for writing first.
const FUNCTIONS: [(Func, &[&str]); 31] = [
    (Func::Sin, &["sin"]),
    (Func::Cos, &["cos"]),
    (Func::Tan, &["tan", "tg"]),
    (Func::Sec, &["sec"]),
    (Func::Csc, &["csc", "cosec"]),
    (Func::Cot, &["cot", "ctg"]),
    (Func::Asin, &["asin", "arcsin"]),
    (Func::Acos, &["acos", "arccos"]),
    (Func::Atan, &["atan", "arctan"]),
    (Func::Sinh, &["sinh"]),
    (Func::Cosh, &["cosh"]),
    (Func::Tanh, &["tanh"]),
    (Func::Asinh, &["asinh", "arsinh", "arcsinh"]),
    (Func::Acosh, &["acosh", "arcosh", "arccosh"]),
    (Func::Atanh, &["atanh", "artanh", "arctanh"]),
    (Func::Ln, &["ln"]),
    (Func::Log10, &["log", "lg", "log10"]),
    (Func::Log2, &["log2", "ld", "lb"]),
    (Func::Exp, &["exp"]),
    (Func::Sqrt, &["sqrt"]),
    (Func::Abs, &["abs"]),
    (Func::Floor, &["floor"]),
    (Func::Ceil, &["ceil"]),
    (Func::Round, &["round"]),
    (Func::Sign, &["sign", "sgn", "signum"]),
    (Func::Step, &["step", "heaviside"]),
    (Func::Erf, &["erf"]),
    (Func::Re, &["Re"]),
    (Func::Im, &["Im"]),
    (Func::Arg, &["arg"]),
    (Func::Conj, &["conj"]),
];

impl Func {
    pub fn named(name: &str) -> Option<Self> {
        FUNCTIONS
            .iter()
            .find(|(_, names)| names.contains(&name))
            .map(|(func, _)| *func)
    }

    pub fn name(self) -> &'static str {
        FUNCTIONS
            .iter()
            .find(|(func, _)| *func == self)
            .map_or("", |(_, names)| names[0])
    }

    /// `\sin^{-1}` is the inverse function, not one over the sine.
    fn inverse(self) -> Option<Self> {
        Some(match self {
            Self::Sin => Self::Asin,
            Self::Cos => Self::Acos,
            Self::Tan => Self::Atan,
            Self::Sinh => Self::Asinh,
            Self::Cosh => Self::Acosh,
            Self::Tanh => Self::Atanh,
            _ => return None,
        })
    }

    pub fn is_trigonometric(self) -> bool {
        matches!(
            self,
            Self::Sin | Self::Cos | Self::Tan | Self::Sec | Self::Csc | Self::Cot
        )
    }

    fn apply(self, x: f64) -> f64 {
        match self {
            Self::Sin => x.sin(),
            Self::Cos => x.cos(),
            Self::Tan => x.tan(),
            Self::Sec => 1. / x.cos(),
            Self::Csc => 1. / x.sin(),
            Self::Cot => 1. / x.tan(),
            Self::Asin => x.asin(),
            Self::Acos => x.acos(),
            Self::Atan => x.atan(),
            Self::Sinh => x.sinh(),
            Self::Cosh => x.cosh(),
            Self::Tanh => x.tanh(),
            Self::Asinh => x.asinh(),
            Self::Acosh => x.acosh(),
            Self::Atanh => x.atanh(),
            Self::Ln => x.ln(),
            Self::Log10 => x.log10(),
            Self::Log2 => x.log2(),
            Self::Exp => x.exp(),
            Self::Sqrt => x.sqrt(),
            Self::Abs => x.abs(),
            Self::Floor => x.floor(),
            Self::Ceil => x.ceil(),
            Self::Round => x.round(),
            Self::Sign if x == 0. => 0.,
            Self::Sign => x.signum(),
            Self::Step if x.is_nan() => f64::NAN,
            Self::Step => f64::from(u8::from(x >= 0.)),
            Self::Erf => erf(x),
            Self::Re | Self::Conj => x,
            Self::Im => 0.,
            Self::Arg if x < 0. => std::f64::consts::PI,
            Self::Arg => 0.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Func2 {
    Min,
    Max,
    Mod,
    Atan2,
    /// The binomial coefficient, "n choose k".
    Choose,
}

impl Func2 {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "min" => Self::Min,
            "max" => Self::Max,
            "mod" => Self::Mod,
            "atan2" => Self::Atan2,
            "choose" | "binomial" => Self::Choose,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Self::Min => "min",
            Self::Max => "max",
            Self::Mod => "mod",
            Self::Atan2 => "atan2",
            Self::Choose => "choose",
        }
    }
    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            // `f64::min` would hide an undefined side.
            _ if a.is_nan() || b.is_nan() => f64::NAN,
            Self::Min => a.min(b),
            Self::Max => a.max(b),
            Self::Mod => a - b * (a / b).floor(),
            Self::Atan2 => a.atan2(b),
            Self::Choose => choose(a, b),
        }
    }
}

/// Γ(x), by Lanczos' approximation.
fn gamma(x: f64) -> f64 {
    const PARTS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    use std::f64::consts::PI;
    if x < 0.5 {
        return PI / ((PI * x).sin() * gamma(1. - x));
    }
    let x = x - 1.;
    let sum = PARTS
        .iter()
        .enumerate()
        .skip(1)
        .fold(PARTS[0], |sum, (i, part)| sum + part / (x + i as f64));
    let t = x + 7.5;
    (2. * PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * sum
}

fn factorial(n: f64) -> f64 {
    if n.fract() == 0. {
        if (0. ..=170.).contains(&n) {
            (1..=n as u32).map(f64::from).product()
        } else {
            f64::NAN
        }
    } else {
        gamma(n + 1.)
    }
}

fn choose(n: f64, k: f64) -> f64 {
    if k.fract() == 0. {
        if k < 0. {
            return 0.;
        }
        // Symmetry keeps the product short: "100 choose 98" is "100 choose 2".
        let k = if n.fract() == 0. && n >= k && k > n / 2. {
            n - k
        } else {
            k
        };
        if k > 2000. {
            return f64::NAN;
        }
        return (1..=k as u32).fold(1., |total, i| total * (n - k + f64::from(i)) / f64::from(i));
    }
    gamma(n + 1.) / (gamma(k + 1.) * gamma(n - k + 1.))
}

/// The error function: a series near zero and a continued fraction further out.
fn erf(x: f64) -> f64 {
    let z = x.abs();
    let value = if z < 2.5 {
        let (mut term, mut sum) = (z, z);
        for n in 1..60 {
            term *= -z * z / f64::from(n);
            sum += term / f64::from(2 * n + 1);
        }
        sum * 2. / std::f64::consts::PI.sqrt()
    } else if z < 6. {
        let tail = (1..=60)
            .rev()
            .fold(z, |tail, n| z + f64::from(n) / 2. / tail);
        1. - (-z * z).exp() / (tail * std::f64::consts::PI.sqrt())
    } else {
        1.
    };
    value.copysign(x)
}

/// Whole numbers a finite sum may run over, and terms an infinite one is followed for.
const TERMS: usize = 4000;
const ENDLESS: usize = 600;

impl Total {
    fn eval(&self, vars: &[f64]) -> f64 {
        let (from, to) = (self.from.eval(vars), self.to.eval(vars));
        let mut inner = vars.to_vec();
        if inner.len() <= self.over {
            inner.resize(self.over + 1, 0.);
        }
        let mut at = |value: f64| {
            inner[self.over] = value;
            self.body.eval(&inner)
        };
        if self.kind == Kind::Integral {
            return calculus::quadrature(at, from, to);
        }
        if !from.is_finite() || to.is_nan() {
            return f64::NAN;
        }
        let sum = self.kind == Kind::Sum;
        let mut total = if sum { 0. } else { 1. };
        let endless = to.is_infinite();
        let mut settled = 0;
        let mut k = from.ceil();
        for _ in 0..if endless { ENDLESS } else { TERMS } {
            if k > to + 1e-9 {
                return total;
            }
            let term = at(k);
            let next = if sum { total + term } else { total * term };
            if endless {
                settled = if (next - total).abs() <= 1e-13 * next.abs().max(1e-200) {
                    settled + 1
                } else {
                    0
                };
                if settled > 5 {
                    return next;
                }
            }
            total = next;
            k += 1.;
        }
        if endless || k > to { total } else { f64::NAN }
    }
}

impl Expr {
    pub fn eval(&self, vars: &[f64]) -> f64 {
        match self {
            Self::Num(value) => *value,
            Self::Var(index) => vars.get(*index).copied().unwrap_or(f64::NAN),
            Self::Neg(a) => -a.eval(vars),
            Self::Add(a, b) => a.eval(vars) + b.eval(vars),
            Self::Sub(a, b) => a.eval(vars) - b.eval(vars),
            Self::Mul(a, b) => a.eval(vars) * b.eval(vars),
            Self::Div(a, b) => a.eval(vars) / b.eval(vars),
            Self::Pow(a, b) => {
                let (base, power) = (a.eval(vars), b.eval(vars));
                // The cube root of −8 is −2, though `powf` only knows its complex cousins.
                if base < 0.
                    && power.fract() != 0.
                    && let Self::Div(top, bottom) = &**b
                {
                    let (top, bottom) = (top.eval(vars), bottom.eval(vars));
                    if top.fract() == 0. && bottom.fract() == 0. && bottom % 2. != 0. {
                        let size = (-base).powf(power);
                        return if top % 2. == 0. { size } else { -size };
                    }
                }
                base.powf(power)
            }
            Self::Call(func, a) => func.apply(a.eval(vars)),
            Self::Pair(func, a, b) => func.apply(a.eval(vars), b.eval(vars)),
            Self::Factorial(a) => factorial(a.eval(vars)),
            Self::Total(total) => total.eval(vars),
            Self::Pieces(pieces) => pieces
                .iter()
                .find(|piece| {
                    piece
                        .when
                        .iter()
                        .all(|c| c.relation.holds(c.left.eval(vars), c.right.eval(vars)))
                })
                .map_or(f64::NAN, |piece| piece.then.eval(vars)),
        }
    }

    /// The parts directly below this one.
    fn parts(&self) -> Vec<&Expr> {
        match self {
            Self::Num(_) | Self::Var(_) => Vec::new(),
            Self::Neg(a) | Self::Call(_, a) | Self::Factorial(a) => vec![a],
            Self::Add(a, b)
            | Self::Sub(a, b)
            | Self::Mul(a, b)
            | Self::Div(a, b)
            | Self::Pow(a, b)
            | Self::Pair(_, a, b) => vec![a, b],
            Self::Total(total) => vec![&total.from, &total.to, &total.body],
            Self::Pieces(pieces) => pieces
                .iter()
                .flat_map(|piece| {
                    piece
                        .when
                        .iter()
                        .flat_map(|c| [&c.left, &c.right])
                        .chain([&piece.then])
                })
                .collect(),
        }
    }

    fn uses(&self, bound: &mut Vec<usize>, found: &mut Vec<usize>) {
        match self {
            Self::Var(index) => {
                if !found.contains(index) && !bound.contains(index) {
                    found.push(*index);
                }
            }
            Self::Total(total) => {
                total.from.uses(bound, found);
                total.to.uses(bound, found);
                bound.push(total.over);
                total.body.uses(bound, found);
                bound.pop();
            }
            _ => {
                for part in self.parts() {
                    part.uses(bound, found);
                }
            }
        }
    }

    /// The variables this depends on, in reading order. A sum's own counter isn't one.
    pub fn variables(&self) -> Vec<usize> {
        let mut found = Vec::new();
        self.uses(&mut Vec::new(), &mut found);
        found
    }

    pub fn mentions(&self, index: usize) -> bool {
        match self {
            Self::Var(var) => *var == index,
            Self::Total(total) => {
                total.from.mentions(index)
                    || total.to.mentions(index)
                    || (total.over != index && total.body.mentions(index))
            }
            _ => self.parts().iter().any(|part| part.mentions(index)),
        }
    }

    /// Whether `test` holds for this or any part of it.
    pub fn any(&self, test: &dyn Fn(&Expr) -> bool) -> bool {
        test(self) || self.parts().iter().any(|part| part.any(test))
    }

    /// How many parts the formula is made of.
    pub fn size(&self) -> usize {
        1 + self.parts().iter().map(|part| part.size()).sum::<usize>()
    }

    /// The same formula with some variables replaced, all at once.
    pub fn with(&self, replace: &dyn Fn(usize) -> Option<Expr>) -> Expr {
        let go = |part: &Expr| Box::new(part.with(replace));
        match self {
            Self::Num(value) => Self::Num(*value),
            Self::Var(index) => replace(*index).unwrap_or(Self::Var(*index)),
            Self::Neg(a) => Self::Neg(go(a)),
            Self::Add(a, b) => Self::Add(go(a), go(b)),
            Self::Sub(a, b) => Self::Sub(go(a), go(b)),
            Self::Mul(a, b) => Self::Mul(go(a), go(b)),
            Self::Div(a, b) => Self::Div(go(a), go(b)),
            Self::Pow(a, b) => Self::Pow(go(a), go(b)),
            Self::Call(func, a) => Self::Call(*func, go(a)),
            Self::Pair(func, a, b) => Self::Pair(*func, go(a), go(b)),
            Self::Factorial(a) => Self::Factorial(go(a)),
            Self::Total(total) => Self::Total(Box::new(Total {
                kind: total.kind,
                over: total.over,
                from: total.from.with(replace),
                to: total.to.with(replace),
                body: total
                    .body
                    .with(&|index| (index != total.over).then(|| replace(index)).flatten()),
            })),
            Self::Pieces(pieces) => Self::Pieces(
                pieces
                    .iter()
                    .map(|piece| Piece {
                        when: piece
                            .when
                            .iter()
                            .map(|c| Condition {
                                left: c.left.with(replace),
                                relation: c.relation,
                                right: c.right.with(replace),
                            })
                            .collect(),
                        then: piece.then.with(replace),
                    })
                    .collect(),
            ),
        }
    }

    /// Writes the formula the way it is typed, such as `2sin(x) + a*x^2`.
    pub fn plain(&self, name: &dyn Fn(usize) -> String) -> String {
        self.write(name, 0)
    }

    /// `level` is how tightly the surroundings bind: 1 a sum, 2 a product, 3 what a product is
    /// divided by, 4 a power's base or exponent.
    fn write(&self, name: &dyn Fn(usize) -> String, level: u8) -> String {
        let (own, text) = match self {
            Self::Num(value) => (if *value < 0. { 1 } else { 5 }, number(*value)),
            Self::Var(index) => (5, name(*index)),
            Self::Neg(a) => (1, format!("-{}", a.write(name, 2))),
            Self::Add(a, b) => match &**b {
                Self::Neg(b) => return Self::Sub(a.clone(), b.clone()).write(name, level),
                Self::Num(b) if *b < 0. => {
                    return Self::Sub(a.clone(), Box::new(Self::Num(-b))).write(name, level);
                }
                _ => (1, format!("{} + {}", a.write(name, 1), b.write(name, 2))),
            },
            Self::Sub(a, b) => (1, format!("{} - {}", a.write(name, 1), b.write(name, 2))),
            Self::Mul(a, b) => {
                // The minus sign goes in front: `-2x`, not `(-2)*x`.
                let positive = match &**a {
                    Self::Neg(a) => Some(a.clone()),
                    Self::Num(n) if *n < 0. => Some(Box::new(Self::Num(-n))),
                    _ => None,
                };
                if let Some(a) = positive {
                    let product = Box::new(Self::Mul(a, b.clone()));
                    return Self::Neg(product).write(name, level);
                }
                let (left, right) = (a.write(name, 2), b.write(name, 2));
                let next = right.chars().next().unwrap_or(' ');
                // `2x` and `2(x + 1)`, but `2*e3`: that would read as two thousand.
                let joined = matches!(**a, Self::Num(_))
                    && !left.contains('^')
                    && left.ends_with(|c: char| c.is_ascii_digit())
                    && (next.is_ascii_alphabetic() || next == '(')
                    && !(next == 'e' && right[1..].starts_with(|c: char| c.is_ascii_digit()));
                (2, format!("{left}{}{right}", if joined { "" } else { "*" }))
            }
            Self::Div(a, b) => {
                // -x^2/2, not (-x^2)/2
                let positive = match &**a {
                    Self::Neg(a) => Some(a.clone()),
                    Self::Num(n) if *n < 0. => Some(Box::new(Self::Num(-n))),
                    _ => None,
                };
                if let Some(a) = positive {
                    let quotient = Box::new(Self::Div(a, b.clone()));
                    return Self::Neg(quotient).write(name, level);
                }
                (2, format!("{}/{}", a.write(name, 2), b.write(name, 3)))
            }
            Self::Pow(a, b) => (4, format!("{}^{}", a.write(name, 5), b.write(name, 5))),
            Self::Call(func, a) => (5, format!("{}({})", func.name(), a.write(name, 0))),
            Self::Pair(func, a, b) => (
                5,
                format!(
                    "{}({}, {})",
                    func.name(),
                    a.write(name, 0),
                    b.write(name, 0)
                ),
            ),
            Self::Factorial(a) => (4, format!("{}!", a.write(name, 5))),
            Self::Total(total) => (
                5,
                format!(
                    "{}({}, {}, {}, {})",
                    match total.kind {
                        Kind::Sum => "sum",
                        Kind::Product => "product",
                        Kind::Integral => "integral",
                    },
                    total.body.write(name, 0),
                    name(total.over),
                    total.from.write(name, 0),
                    total.to.write(name, 0)
                ),
            ),
            Self::Pieces(pieces) => {
                let pieces: Vec<String> = pieces
                    .iter()
                    .map(|piece| {
                        let when: Vec<String> = piece
                            .when
                            .iter()
                            .map(|c| {
                                format!(
                                    "{} {} {}",
                                    c.left.write(name, 0),
                                    c.relation.text(),
                                    c.right.write(name, 0)
                                )
                            })
                            .collect();
                        let then = piece.then.write(name, 0);
                        if when.is_empty() {
                            then
                        } else {
                            format!("{}: {then}", when.join(" and "))
                        }
                    })
                    .collect();
                (5, format!("{{{}}}", pieces.join(", ")))
            }
        };
        if own < level {
            format!("({text})")
        } else {
            text
        }
    }
}

/// A number as it is typed: `pi`, `0.25`, `6.626*10^(-34)`.
pub fn number(value: f64) -> String {
    use std::f64::consts::{E, PI};
    if value.is_finite() && value != PI && value != E {
        // Rounding noise such as 9.999999999999999e-5 says nothing.
        let rounded: f64 = format!("{value:.12e}").parse().unwrap_or(value);
        if rounded != value {
            return number(rounded);
        }
    }
    if value < 0. {
        return format!("-{}", number(-value));
    }
    if value == PI {
        "pi".into()
    } else if value == E {
        "e".into()
    } else if value.is_infinite() {
        "infinity".into()
    } else if value != 0. && !(1e-4..1e7).contains(&value) {
        let text = format!("{value:e}");
        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        let power = if power.starts_with('-') {
            format!("({power})")
        } else {
            power.to_owned()
        };
        if digits == "1" {
            format!("10^{power}")
        } else {
            format!("{digits}*10^{power}")
        }
    } else {
        let text = format!("{value:.12}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// A function somebody defined: `f(x) = x^2`, or a value such as `w = 2pi*f` without arguments.
#[derive(Clone, Debug)]
pub struct Function {
    pub of: Vec<usize>,
    pub body: Expr,
}

impl Function {
    /// The body with its arguments filled in.
    pub fn at(&self, values: &[Expr]) -> Expr {
        self.body.with(&|index| {
            self.of
                .iter()
                .position(|own| *own == index)
                .and_then(|place| values.get(place).cloned())
        })
    }
}

/// Variable names shared by every expression of one derivation or graph.
#[derive(Clone, Default)]
pub struct Symbols {
    pub names: Vec<String>,
    pub functions: HashMap<String, Function>,
    /// Names mean what a graph needs: `e` is Euler's number, `y'` a derivative, and `f(x)` has
    /// to be defined somewhere. The step checker takes every letter as it comes instead.
    pub graph: bool,
    scopes: Vec<(String, usize)>,
}

/// Marks the counter of a sum in the list of names, so nothing outside the sum finds it.
const OWN: char = '\u{1}';

impl Symbols {
    /// Names as a graph understands them.
    pub fn for_graphs() -> Self {
        Self {
            graph: true,
            ..Default::default()
        }
    }

    pub fn index(&mut self, name: &str) -> usize {
        if let Some((_, index)) = self.scopes.iter().rev().find(|(own, _)| own == name) {
            return *index;
        }
        self.names
            .iter()
            .position(|known| known == name)
            .unwrap_or_else(|| {
                self.names.push(name.to_owned());
                self.names.len() - 1
            })
    }

    /// The name without the mark that keeps a sum's counter apart.
    pub fn name(&self, index: usize) -> &str {
        self.names
            .get(index)
            .map_or("", |name| name.trim_start_matches(OWN))
    }

    /// Whether this is the counter of a sum or integral, known only inside it.
    pub fn is_counter(&self, index: usize) -> bool {
        self.names
            .get(index)
            .is_some_and(|name| name.starts_with(OWN))
    }

    /// Opens a scope in which `name` is a variable of its own.
    fn bind(&mut self, name: &str) -> usize {
        self.names.push(format!("{OWN}{name}"));
        let index = self.names.len() - 1;
        self.scopes.push((name.to_owned(), index));
        index
    }

    fn unbind(&mut self) {
        self.scopes.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(source: &str, syntax: Syntax, x: f64) -> f64 {
        let mut symbols = Symbols {
            graph: true,
            ..Default::default()
        };
        let expr = parse(source, syntax, &mut symbols)
            .unwrap_or_else(|trouble| panic!("{source}: {trouble:?}"));
        let mut values = vec![x; symbols.names.len().max(1)];
        if let Some(i) = symbols.names.iter().position(|n| n == "x") {
            values[i] = x;
        }
        expr.eval(&values)
    }

    #[track_caller]
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * (1. + b.abs()), "{a} is not {b}");
    }

    #[test]
    fn special_functions_match_known_values() {
        near(gamma(0.5), std::f64::consts::PI.sqrt());
        near(factorial(5.), 120.);
        near(factorial(0.5), std::f64::consts::PI.sqrt() / 2.);
        near(choose(5., 2.), 10.);
        near(choose(100., 98.), 4950.);
        near(choose(3., 5.), 0.);
        assert!((erf(0.5) - 0.520_499_877_813_046_5).abs() < 1e-12);
        assert!((erf(-3.) + 0.999_977_909_503_001_4).abs() < 1e-12);
    }

    #[test]
    fn sums_integrals_and_pieces_have_values() {
        near(value("sum(1/2^k, k, 0, infinity)", Syntax::Plain, 0.), 2.);
        near(value("sum(k, k, 1, 100)", Syntax::Plain, 0.), 5050.);
        near(value("product(k, k, 1, 5)", Syntax::Plain, 0.), 120.);
        near(value("integral(t^2, t, 0, x)", Syntax::Plain, 3.), 9.);
        let bell = value(
            "integral(e^(-t^2), t, -infinity, infinity)",
            Syntax::Plain,
            0.,
        );
        assert!((bell - std::f64::consts::PI.sqrt()).abs() < 1e-6, "{bell}");
        for (x, y) in [(-2., 4.), (0.5, 0.5), (3., 1.)] {
            near(value("{x < 0: x^2, 0 <= x < 1: x, 1}", Syntax::Plain, x), y);
        }
        near(
            value("floor(2.7) + ceil(x) + round(2.5)", Syntax::Plain, 1.2),
            7.,
        );
        near(value("max(1, x, 3) + min(x, 0)", Syntax::Plain, 5.), 5.);
        near(value("mod(-1, 3)", Syntax::Plain, 5.), 2.);
        near(value("(-8)^(1/3)", Syntax::Plain, 0.), -2.);
    }

    #[test]
    fn a_function_inside_itself_keeps_its_counters_apart() {
        let mut symbols = Symbols {
            graph: true,
            ..Default::default()
        };
        let x = symbols.index("x");
        let body = parse("sum(x^k, k, 0, 2)", Syntax::Plain, &mut symbols).unwrap();
        symbols
            .functions
            .insert("f".into(), Function { of: vec![x], body });
        // f(2) = 7, f(7) = 57, and Σ f(k) for k = 1, 2 is 3 + 7.
        let nested = parse("f(f(2))", Syntax::Plain, &mut symbols).unwrap();
        near(nested.eval(&vec![0.; symbols.names.len()]), 57.);
        let summed = parse("sum(f(k), k, 1, 2)", Syntax::Plain, &mut symbols).unwrap();
        near(summed.eval(&vec![0.; symbols.names.len()]), 10.);
        assert!(summed.variables().is_empty());
    }

    /// What is written out reads back as the same formula.
    #[test]
    fn written_formulas_read_back() {
        for source in [
            "2x^2 - 3x + 1",
            "-x^2",
            "(-x)^2",
            "a*(b + c)/(2x)",
            "1/2x",
            "x^(a + b)",
            "x^(-1)",
            "2sin(3x)*e^(-x/2)",
            "sqrt(1 - x^2)",
            "a - (b - c)",
            "a - (-b)",
            "(x + 1)!/x!",
            "(x^2)^a",
            "2(x + 1)(x - 1)",
            "{x < 0: -x, 0 <= x and x < 2: x^2, 4}",
            "sum(x^k/k!, k, 0, n)",
            "integral(sin(t)/t, t, 0, x)",
            "min(x, 2) + mod(x, 3) + choose(n, 2)",
            "6.626*10^(-34)*x",
            "abs(x)*sign(x - 1)",
            "2*e*3",
        ] {
            let mut symbols = Symbols {
                graph: true,
                ..Default::default()
            };
            let first = parse(source, Syntax::Plain, &mut symbols).unwrap();
            let written = first.plain(&|index| symbols.name(index).to_owned());
            let second = parse(&written, Syntax::Plain, &mut symbols)
                .unwrap_or_else(|trouble| panic!("{source} wrote {written}: {trouble:?}"));
            for seed in 1..6 {
                let values: Vec<f64> = (0..symbols.names.len())
                    .map(|i| (0.37 + i as f64 * 0.61) * f64::from(seed) % 3.)
                    .collect();
                let (a, b) = (first.eval(&values), second.eval(&values));
                assert!(
                    (a.is_nan() && b.is_nan()) || (a - b).abs() < 1e-9 * (1. + a.abs()),
                    "{source} wrote {written}: {a} and {b}"
                );
            }
        }
        assert_eq!(number(0.1 + 0.2), "0.3");
        assert_eq!(number(-2.), "-2");
        assert_eq!(number(299_792_458.), "2.99792458*10^8");
    }
}
