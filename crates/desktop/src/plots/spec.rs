//! What a ```plot block asks for. One thing per line:
//!
//! ```plot
//! a = 2 from 0 to 5            # a slider, also with "step 1"
//! w = 2pi*a                    # a value worked out from sliders
//! y = a*sin(x)                 # a curve
//! s(t) = 5t^2                  # a curve over another letter
//! y = {x < 0: -x, x >= 0: x^2} # in pieces
//! y < x^2/4                    # a shaded region
//! derivative of a*sin(x)
//! integral of x^2/4 from 0 to a
//! area between x and x^2 from 0 to 1
//! tangent to a*sin(x) at 1
//! limit of sin(x)/x at 0
//! (2cos(t), sin(t))            # parametric in t; three parts make a curve in space
//! r = 1 + cos(theta)           # polar
//! (1, 2) A                     # a labelled point
//! a(n) = 1/n                   # a sequence
//! points (0, 1), (1, 3), (2, 7)
//! fit exponential              # or line, quadratic, power, sine …
//! y' = x - y                   # a differential equation
//! y(0) = 1                     # and where it starts
//! field (-y, x)                # arrows
//! flow from (1, 0)             # where a field carries a point
//! x^2 + y^2 <= 9               # any region or curve in x and y; |z| <= 3 too
//! 3i + 4j                      # a vector; also vector (3, 4) from (1, 1)
//! matrix [2, 1; 0, 1]          # what a matrix does to the plane
//! contours of x^2 - y^2
//! z = sin(x)*cos(y)            # a 3D surface; x^2 + y^2 + z^2 = 9 too
//! x from -6 to 6               # ranges for x, y, t …
//! log x                        # a logarithmic axis
//! axes V, P                    # other letters for x and y
//! ```
use crate::formula::{
    self, Expr, Func, Func2, Function, Relation, Symbols, Syntax, Trouble,
    calculus::{derivative, known_derivative},
    complex,
};
use std::collections::HashMap;
use std::f64::consts::TAU;

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub index: usize,
    pub value: f64,
    pub low: f64,
    pub high: f64,
    pub step: Option<f64>,
    /// The line that sets it. A letter nobody set gets a slider without one.
    pub line: Option<usize>,
}

/// A best fit through measured points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitKind {
    Auto,
    Line,
    Quadratic,
    Cubic,
    Exponential,
    Logarithmic,
    Power,
    Sine,
}

impl FitKind {
    pub const ALL: [(Self, &'static str, &'static str); 8] = [
        (Self::Auto, "best", "Best match"),
        (Self::Line, "line", "Line"),
        (Self::Quadratic, "quadratic", "Quadratic"),
        (Self::Cubic, "cubic", "Cubic"),
        (Self::Exponential, "exponential", "Exponential"),
        (Self::Logarithmic, "logarithmic", "Logarithmic"),
        (Self::Power, "power", "Power"),
        (Self::Sine, "sine", "Sine wave"),
    ];
    fn named(name: &str) -> Option<Self> {
        if name.is_empty() || matches!(name, "auto" | "curve") {
            return Some(Self::Auto);
        }
        let name = match name {
            "linear" => "line",
            "log" => "logarithmic",
            "sin" | "wave" => "sine",
            name => name,
        };
        Self::ALL
            .iter()
            .find(|(_, own, _)| *own == name)
            .map(|(kind, ..)| *kind)
    }
}

pub enum Shape {
    /// y = f(x), with its slope where that can be written down.
    Curve {
        f: Expr,
        slope: Option<Expr>,
    },
    /// Where y is below (or above) f(x), without the edge itself when `strict`.
    Region {
        f: Expr,
        above: bool,
        strict: bool,
    },
    /// What a running number traces: two coordinates in the plane, three in space.
    Path {
        at: Vec<Expr>,
        over: usize,
    },
    /// r = f(θ).
    Polar {
        r: Expr,
    },
    Point {
        at: Vec<Expr>,
    },
    /// The signed area between f and `base` (or the axis) from `from` to `to`.
    Area {
        f: Expr,
        base: Option<Expr>,
        from: Expr,
        to: Expr,
    },
    /// The tangent line to f at x = `at`.
    Tangent {
        f: Expr,
        slope: Option<Expr>,
        at: Expr,
    },
    /// Where f is heading as x comes close to `at`.
    Limit {
        f: Expr,
        at: Expr,
    },
    /// Values at whole numbers.
    Dots {
        f: Expr,
        over: usize,
    },
    /// Arrows of (p(x, y), q(x, y)).
    Field {
        p: Expr,
        q: Expr,
    },
    /// The path of a point the field carries along.
    Flow {
        p: Expr,
        q: Expr,
        from: Vec<Expr>,
    },
    /// y′ = f or y″ = f, from each start: x, then y (and y′) there.
    Motion {
        f: Expr,
        /// Where f finds y and y′.
        state: Vec<usize>,
        starts: Vec<(Expr, Vec<Expr>)>,
    },
    /// Where f(x, y) is zero, and with `fill` where it is negative. In the complex plane
    /// f depends on z = x + iy instead.
    Implicit {
        f: Expr,
        fill: bool,
        strict: bool,
        complex: bool,
    },
    /// The numbers z with f(z) = 0.
    Roots {
        f: Expr,
    },
    /// A complex number as an arrow.
    Number {
        f: Expr,
    },
    /// An arrow from `from` along `along`.
    Vector {
        from: Vec<Expr>,
        along: Vec<Expr>,
    },
    /// Points joined by straight lines.
    Outline {
        points: Vec<Vec<Expr>>,
        closed: bool,
    },
    /// What a matrix does to the grid, from nothing (0) to everything (1).
    Matrix {
        rows: [Expr; 4],
        share: Option<Expr>,
    },
    /// Lines of equal height of f(x, y).
    Levels {
        f: Expr,
    },
    Data {
        points: Vec<[f64; 2]>,
    },
    /// A best fit through the points of item `of`.
    Fit {
        kind: FitKind,
        of: usize,
    },
    /// Only a number for the legend.
    Value {
        f: Expr,
    },
    /// z = f(x, y).
    Surface {
        f: Expr,
    },
    /// Where f(x, y, z) is zero.
    Solid {
        f: Expr,
    },
}

impl Shape {
    /// Shapes drawn as y over x, which set the x range.
    pub fn over_x(&self) -> bool {
        matches!(
            self,
            Self::Curve { .. }
                | Self::Region { .. }
                | Self::Area { .. }
                | Self::Tangent { .. }
                | Self::Limit { .. }
                | Self::Dots { .. }
                | Self::Motion { .. }
                | Self::Data { .. }
                | Self::Fit { .. }
        )
    }

    pub fn in_space(&self) -> bool {
        match self {
            Self::Surface { .. } | Self::Solid { .. } => true,
            Self::Path { at, .. } | Self::Point { at } => at.len() == 3,
            Self::Vector { along, .. } => along.len() == 3,
            Self::Outline { points, .. } => points.iter().any(|point| point.len() == 3),
            _ => false,
        }
    }

    pub fn formulas(&self) -> Vec<&Expr> {
        match self {
            Self::Curve { f, .. }
            | Self::Region { f, .. }
            | Self::Polar { r: f }
            | Self::Dots { f, .. }
            | Self::Implicit { f, .. }
            | Self::Roots { f }
            | Self::Number { f }
            | Self::Levels { f }
            | Self::Value { f }
            | Self::Surface { f }
            | Self::Solid { f } => vec![f],
            Self::Path { at, .. } | Self::Point { at } => at.iter().collect(),
            Self::Area { f, base, from, to } => {
                [f, from, to].into_iter().chain(base.as_ref()).collect()
            }
            Self::Tangent { f, at, .. } | Self::Limit { f, at } => vec![f, at],
            Self::Field { p, q } => vec![p, q],
            Self::Flow { p, q, from } => [p, q].into_iter().chain(from).collect(),
            Self::Motion { f, starts, .. } => std::iter::once(f)
                .chain(
                    starts
                        .iter()
                        .flat_map(|(x, state)| std::iter::once(x).chain(state)),
                )
                .collect(),
            Self::Vector { from, along } => from.iter().chain(along).collect(),
            Self::Outline { points, .. } => points.iter().flatten().collect(),
            Self::Matrix { rows, share } => rows.iter().chain(share.as_ref()).collect(),
            Self::Data { .. } | Self::Fit { .. } => Vec::new(),
        }
    }
}

pub struct Item {
    pub line: usize,
    /// The line as it was written.
    pub label: String,
    pub shape: Shape,
}

/// What is wrong with one line. The others still draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub line: usize,
    pub text: String,
}

pub struct Figure {
    pub items: Vec<Item>,
    pub params: Vec<Param>,
    pub problems: Vec<Problem>,
    pub symbols: Symbols,
    pub x: usize,
    pub y: usize,
    pub z: usize,
    /// What the axes are called.
    pub names: [String; 3],
    pub x_range: (f64, f64),
    /// The block set the x range itself.
    pub x_given: bool,
    pub y_range: Option<(f64, f64)>,
    pub z_range: Option<(f64, f64)>,
    /// Ranges of the numbers that run along curves.
    pub runs: HashMap<usize, (f64, f64)>,
    /// Logarithmic axes, across and up.
    pub log: [bool; 2],
    pub equal: bool,
}

impl Figure {
    pub fn in_space(&self) -> bool {
        self.items.iter().any(|item| item.shape.in_space())
    }

    /// Variable values with every parameter set from `values` (in `params` order).
    pub fn values(&self, values: &[f64]) -> Vec<f64> {
        let mut all = vec![0.; self.symbols.names.len()];
        for (param, value) in self.params.iter().zip(values) {
            all[param.index] = *value;
        }
        all
    }

    /// The values the block starts with.
    pub fn start(&self) -> Vec<f64> {
        self.values(&self.params.iter().map(|p| p.value).collect::<Vec<_>>())
    }

    /// The range a running number covers.
    pub fn run(&self, over: usize) -> (f64, f64) {
        self.runs
            .get(&over)
            .copied()
            .unwrap_or(match self.symbols.name(over) {
                "n" | "k" => (0., 20.),
                _ => (0., TAU),
            })
    }

    /// A formula as it would be typed.
    pub fn text(&self, expr: &Expr) -> String {
        expr.plain(&|index| {
            if index == self.x {
                self.names[0].clone()
            } else {
                self.symbols.name(index).to_owned()
            }
        })
    }
}

/// Spellings people type, as this file splits lines.
fn normalize(text: &str) -> String {
    let mut text = text.trim().to_owned();
    for (from, to) in [
        ("θ", "theta"),
        ("π", "pi"),
        ("·", "*"),
        ("×", "*"),
        ("−", "-"),
        ("≤", "<="),
        ("≥", ">="),
        ("≠", "!="),
        ("′", "'"),
        ("″", "''"),
        ("’", "'"),
    ] {
        if text.contains(from) {
            text = text.replace(from, to);
        }
    }
    text
}

/// Byte places in `text` outside any bracket, with the character there.
fn outside(text: &str) -> impl Iterator<Item = (usize, char)> {
    let mut depth = 0;
    text.char_indices().filter(move |(_, c)| match c {
        '(' | '[' | '{' => {
            depth += 1;
            false
        }
        ')' | ']' | '}' => {
            depth -= 1;
            false
        }
        _ => depth == 0,
    })
}

/// Splits a line at its relation signs: `0 < x <= 1` is three sides and two signs.
fn relations(text: &str) -> (Vec<&str>, Vec<Relation>) {
    let (mut sides, mut signs, mut start) = (Vec::new(), Vec::new(), 0);
    for (at, c) in outside(text) {
        if at < start {
            continue;
        }
        let equal = text[at + c.len_utf8()..].starts_with('=');
        let relation = match (c, equal) {
            ('<', true) => Relation::LessEqual,
            ('<', false) => Relation::Less,
            ('>', true) => Relation::MoreEqual,
            ('>', false) => Relation::More,
            ('!', true) => Relation::NotEqual,
            ('=', _) => Relation::Equal,
            _ => continue,
        };
        sides.push(text[start..at].trim());
        signs.push(relation);
        start = at + 1 + usize::from(equal);
    }
    sides.push(text[start..].trim());
    (sides, signs)
}

/// Splits at `separator` outside brackets.
fn split_outside(text: &str, separator: char) -> Vec<&str> {
    let (mut parts, mut start) = (Vec::new(), 0);
    for (at, c) in outside(text) {
        if c == separator {
            parts.push(text[start..at].trim());
            start = at + c.len_utf8();
        }
    }
    parts.push(text[start..].trim());
    parts
}

/// The text inside a leading bracket and whatever follows it.
fn bracketed(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    // Check the opening byte before slicing. Partial input can start with Unicode.
    if !text.starts_with(['(', '[']) {
        return None;
    }
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&text[1..at], text[at + 1..].trim()));
                }
            }
            _ => {}
        }
    }
    None
}

/// A number written as an expression without variables, such as `2pi` or `-3/2`.
pub fn constant(text: &str) -> Option<f64> {
    let mut symbols = Symbols::default();
    let expr = formula::parse(&normalize(text), Syntax::Plain, &mut symbols).ok()?;
    expr.variables()
        .is_empty()
        .then(|| expr.eval(&vec![0.; symbols.names.len()]))
        .filter(|value| value.is_finite())
}

/// `a to b`, `[a, b]`, `a, b`, `[a:b]` or the original `a b` shorthand.
fn bounds(text: &str) -> Option<(f64, f64)> {
    let text = text.trim();
    let text = text
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .or_else(|| {
            text.strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .filter(|s| s.contains(','))
        })
        .unwrap_or(text);
    let (low, high) = text
        .split_once(" to ")
        .or_else(|| text.split_once(','))
        .or_else(|| text.split_once(':'))
        .or_else(|| {
            let mut parts = text.split_whitespace();
            let limits = (parts.next()?, parts.next()?);
            parts.next().is_none().then_some(limits)
        })?;
    let (low, high) = (constant(low)?, constant(high)?);
    (low < high && (high - low).is_finite()).then_some((low, high))
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

struct Slider {
    value: f64,
    range: Option<(f64, f64)>,
    step: Option<f64>,
}

/// The right side of `a = 1 from 0 to 5 step 0.5`.
fn slider(text: &str) -> Option<Slider> {
    let (text, step) = match text.rsplit_once(" step ") {
        Some((text, step)) => (text, Some(constant(step).filter(|step| *step > 0.)?)),
        None => (text, None),
    };
    for separator in [" from ", " in ", "["] {
        if let Some((value, range)) = text.split_once(separator) {
            let range = if separator == "[" {
                format!("[{range}")
            } else {
                range.to_owned()
            };
            return Some(Slider {
                value: constant(value)?,
                range: Some(bounds(&range)?),
                step,
            });
        }
    }
    Some(Slider {
        value: constant(text)?,
        range: None,
        step,
    })
}

/// `name(a, b)` as the name and what is in the brackets.
fn called(text: &str) -> Option<(&str, Vec<&str>)> {
    let (name, rest) = text.split_once('(')?;
    let inside = rest.trim_end().strip_suffix(')')?;
    Some((name.trim(), split_outside(inside, ',')))
}

/// `y'`, `y''`, `dy/dx` or `d2y/dx2` as the name, the order and what it changes with.
fn rate(text: &str) -> Option<(String, usize, Option<String>)> {
    let name = text.trim_end_matches('\'');
    let primes = text.len() - name.len();
    if primes > 0 {
        return is_name(name).then(|| (name.to_owned(), primes, None));
    }
    let (top, bottom) = text.split_once('/')?;
    let (top, bottom) = (top.trim(), bottom.trim());
    let top = top.strip_prefix('d')?;
    let bottom = bottom.strip_prefix('d')?;
    let (order, name) = match top.strip_prefix("^2").or_else(|| top.strip_prefix('2')) {
        Some(name) => (2, name.trim()),
        None => (1, top.trim()),
    };
    let over = if order == 2 {
        bottom
            .strip_suffix("^2")
            .or_else(|| bottom.strip_suffix('2'))?
    } else {
        bottom
    };
    (is_name(name) && is_name(over.trim()))
        .then(|| (name.to_owned(), order, Some(over.trim().to_owned())))
}

/// First words of lines that aren't names of something.
const KEYWORDS: [&str; 24] = [
    "integral",
    "area",
    "tangent",
    "derivative",
    "second",
    "field",
    "vector",
    "gradient",
    "flow",
    "contours",
    "levels",
    "limit",
    "segment",
    "line",
    "polygon",
    "points",
    "data",
    "fit",
    "matrix",
    "sequence",
    "equal",
    "log",
    "let",
    "solutions",
];

struct Definition {
    line: usize,
    text: String,
    name: String,
    of: Vec<String>,
    body: String,
    hidden: bool,
}

/// Collects what the lines say before the figure is put together.
struct Block {
    symbols: Symbols,
    x: usize,
    y: usize,
    z: usize,
    t: usize,
    theta: usize,
    params: Vec<Param>,
    ranges: Vec<(usize, String, (f64, f64))>,
    corners: HashMap<String, Vec<Expr>>,
    items: Vec<Item>,
    problems: Vec<Problem>,
    /// Names given to the axes by `s(t) = …` or `P(V, T) = …`.
    across: Option<String>,
    up: Vec<String>,
    height: Option<String>,
    log: [bool; 2],
    equal: bool,
}

type Read<T> = Result<T, String>;

pub fn parse(source: &str) -> Figure {
    let mut symbols = Symbols::for_graphs();
    let mut axes = ["x", "y", "z"].map(str::to_owned);
    for named in source.lines().filter_map(|line| axis_names(content(line))) {
        for (axis, name) in axes.iter_mut().zip(named) {
            *axis = name;
        }
    }
    let [x, y, z] = axes.map(|name| symbols.index(&name));
    let [t, theta] = ["t", "theta"].map(|name| symbols.index(name));
    let mut block = Block {
        symbols,
        x,
        y,
        z,
        t,
        theta,
        params: Vec::new(),
        ranges: Vec::new(),
        corners: HashMap::new(),
        items: Vec::new(),
        problems: Vec::new(),
        across: None,
        up: Vec::new(),
        height: None,
        log: [false; 2],
        equal: false,
    };
    block.read(source);
    block.finish()
}

/// Without its comment. A line may also be nothing else.
pub fn content(line: &str) -> &str {
    let line = line.split(" #").next().unwrap_or_default().trim();
    if line.starts_with('#') || line.starts_with("//") {
        ""
    } else {
        line
    }
}

/// The letters in `axes V, P` or `axes p, V and T`.
fn axis_names(line: &str) -> Option<Vec<String>> {
    let names: Vec<String> = line
        .strip_prefix("axes ")?
        .replace(" and ", ",")
        .split(',')
        .map(|name| name.trim().to_owned())
        .collect();
    let mut apart = names.clone();
    apart.sort();
    apart.dedup();
    let fits = (1..=3).contains(&names.len()) && apart.len() == names.len();
    (fits && names.iter().all(|name| is_name(name))).then_some(names)
}

impl Block {
    fn problem(&mut self, line: usize, text: String) {
        self.problems.push(Problem { line, text });
    }

    fn expr(&mut self, text: &str) -> Read<Expr> {
        let expr =
            formula::parse(text, Syntax::Plain, &mut self.symbols).map_err(
                |trouble| match trouble {
                    Trouble::Unknown(name) => format!(
                        "“{name}” isn't a function here. Add a line such as {name}(x) = x^2"
                    ),
                    Trouble::Unread => format!("Couldn't read “{}”", text.trim()),
                },
            )?;
        // |1/(1 + jωRC)| is a real number and draws like any other.
        let measured = |unit: usize| {
            expr.any(&|part| {
                matches!(
                    part,
                    Expr::Call(Func::Abs | Func::Arg | Func::Re | Func::Im, inside)
                        if inside.mentions(unit)
                )
            })
        };
        if !expr.mentions(self.z) {
            for unit in ["i", "j"] {
                if let Some(unit) = self.symbols.names.iter().position(|name| name == unit)
                    && !self.is_slider(unit)
                    && measured(unit)
                    && let Some(real) = complex::made_real(&expr, unit)
                {
                    return Ok(real);
                }
            }
        }
        Ok(expr)
    }

    fn is_axis(&self, name: &str) -> bool {
        [self.x, self.y, self.z]
            .iter()
            .any(|axis| self.symbols.name(*axis) == name)
    }

    /// A formula over the horizontal axis, whichever letter it is written in: the one that is
    /// named, the one another line gave the axis, or t.
    fn along(&mut self, f: Expr, named: Option<&str>) -> Expr {
        let across = self.across.clone();
        let letter = match named {
            Some(name) => Some(name.to_owned()),
            None if f.mentions(self.x) => None,
            None => across
                .into_iter()
                .chain(["t".to_owned(), "theta".to_owned()])
                .find(|name| self.free(&f, name)),
        };
        let Some(letter) = letter.filter(|name| is_name(name)) else {
            return f;
        };
        let index = self.symbols.index(&letter);
        if index == self.x || self.is_slider(index) {
            return f;
        }
        self.name_axes(letter, None);
        f.with(&|part| (part == index).then_some(Expr::Var(self.x)))
    }

    fn is_slider(&self, index: usize) -> bool {
        self.params.iter().any(|param| param.index == index)
    }

    /// Whether the letter `name` is used without anybody saying what it is.
    fn free(&self, expr: &Expr, name: &str) -> bool {
        expr.variables()
            .iter()
            .any(|index| self.symbols.name(*index) == name && !self.is_slider(*index))
    }

    fn read(&mut self, source: &str) {
        let mut lines = Vec::new();
        for (number, raw) in source.lines().enumerate() {
            let line = content(raw);
            if line.is_empty() {
                continue;
            }
            // A line may also be typed the way the note writes it.
            if line.contains('\\') {
                match super::latex::typed(line) {
                    Some(plain) => lines.extend(plain.into_iter().map(|line| (number, line))),
                    None => self.problem(number, format!("Couldn't read “{line}”")),
                }
            } else {
                lines.push((number, normalize(line)));
            }
        }
        // Names whose differential equation is here, so that y(0) = 1 is where it starts.
        let moving: Vec<String> = lines
            .iter()
            .filter_map(|(_, line)| Some(rate(relations(line).0.first()?)?.0))
            .collect();
        let mut definitions = Vec::new();
        let mut rest = Vec::new();
        let mut starts = Vec::new();
        for (number, line) in lines {
            if self.axis_line(number, &line) || self.range_line(number, &line) {
                continue;
            }
            let (hidden, text) = match line.strip_prefix("let ") {
                Some(text) => (true, text.trim().to_owned()),
                None => (false, line),
            };
            let (sides, signs) = relations(&text);
            let ([left, right], [Relation::Equal]) = (&sides[..], &signs[..]) else {
                rest.push((number, text));
                continue;
            };
            let known_axis = self.is_axis(left);
            if is_name(left) && !known_axis {
                let given = slider(right);
                // A radius without a range is a circle, as it always was.
                let circle = *left == "r" && given.as_ref().is_some_and(|s| s.range.is_none());
                if let Some(given) = given.filter(|_| !circle) {
                    self.add_slider(number, left, given);
                } else if *left == "r" && right.contains("theta") || circle {
                    rest.push((number, text));
                } else {
                    definitions.push(Definition {
                        line: number,
                        name: (*left).to_owned(),
                        of: Vec::new(),
                        body: (*right).to_owned(),
                        text: text.clone(),
                        hidden,
                    });
                }
                continue;
            }
            if let Some((name, of)) = called(left) {
                let base = name.trim_end_matches('\'');
                if moving.iter().any(|moving| moving == base) {
                    starts.push((
                        number,
                        base.to_owned(),
                        name.len() - base.len(),
                        of.join(","),
                        (*right).to_owned(),
                    ));
                    continue;
                }
                // arg(z) = pi/4 is an equation and no new meaning for arg.
                let taken = Func::named(base).is_some();
                if is_name(base) && !taken && of.iter().all(|of| is_name(of)) {
                    definitions.push(Definition {
                        line: number,
                        name: name.to_owned(),
                        of: of.iter().map(|of| (*of).to_owned()).collect(),
                        body: (*right).to_owned(),
                        text: text.clone(),
                        hidden,
                    });
                    continue;
                }
            }
            rest.push((number, text));
        }
        self.define(definitions);
        for (number, text) in rest {
            if let Err(message) = self.item(number, &text, &starts) {
                self.problem(number, message);
            }
        }
    }

    fn add_slider(&mut self, line: usize, name: &str, given: Slider) {
        let whole = given.step.is_some_and(|step| step.fract() == 0.);
        let (low, high) = given.range.unwrap_or((
            given.value.min(if whole { 0. } else { -10. }),
            given.value.max(10.),
        ));
        let index = self.symbols.index(name);
        self.params.retain(|param| param.index != index);
        self.params.push(Param {
            name: name.to_owned(),
            index,
            value: given.value.clamp(low, high),
            low,
            high,
            step: given.step,
            line: Some(line),
        });
    }

    fn axis_line(&mut self, number: usize, line: &str) -> bool {
        match line {
            "log x" => self.log[0] = true,
            "log y" => self.log[1] = true,
            "log axes" | "log x y" => self.log = [true; 2],
            "equal axes" => self.equal = true,
            _ if line.starts_with("axes ") => {
                if axis_names(line).is_none() {
                    self.problem(
                        number,
                        format!("“{line}” needs two letters, as in axes V, P"),
                    );
                }
            }
            _ => return false,
        }
        true
    }

    /// `x from -6 to 6` or `x in [-6, 6]`.
    fn range_line(&mut self, number: usize, line: &str) -> bool {
        let Some((name, rest)) = line.split_once(' ') else {
            return false;
        };
        let rest = rest.trim();
        let Some(range) = rest
            .strip_prefix("from ")
            .or_else(|| rest.strip_prefix("in "))
        else {
            return false;
        };
        if !is_name(name) || KEYWORDS.contains(&name) {
            return false;
        }
        match bounds(range) {
            Some(range) => self.ranges.push((number, name.to_owned(), range)),
            None => self.problem(number, format!("Couldn't read the range in “{line}”")),
        }
        true
    }

    /// Reads definitions so that each one may use the others, in whatever order they stand.
    fn define(&mut self, mut waiting: Vec<Definition>) {
        loop {
            let names: Vec<String> = waiting.iter().map(|d| d.name.clone()).collect();
            let before = waiting.len();
            let (ready, later): (Vec<Definition>, Vec<Definition>) =
                waiting.into_iter().partition(|definition| {
                    formula::tokens(&definition.body, Syntax::Plain)
                        .iter()
                        .all(|token| match token {
                            formula::Token::Word(word) => {
                                definition.of.contains(word) || !names.contains(word)
                            }
                            _ => true,
                        })
                });
            waiting = later;
            for definition in ready {
                let line = definition.line;
                if let Err(message) = self.definition(definition) {
                    self.problem(line, message);
                }
            }
            if waiting.is_empty() || waiting.len() == before {
                break;
            }
        }
        for definition in waiting {
            self.problem(
                definition.line,
                format!("“{}” is defined through itself", definition.name),
            );
        }
    }

    fn definition(&mut self, definition: Definition) -> Read<()> {
        let Definition {
            line,
            text,
            name,
            of,
            body,
            hidden,
        } = definition;
        let parts = self.tuple(&body).transpose()?;
        let of: Vec<usize> = of.iter().map(|of| self.symbols.index(of)).collect();
        // r(t) = (cos(t), sin(t)) is a curve and A = (1, 2) a point.
        if let Some((at, rest)) = parts.filter(|(at, rest)| at.len() > 1 && rest.is_empty()) {
            debug_assert!(rest.is_empty());
            let shape = match of[..] {
                [] if at.iter().any(|part| self.runs_along(part).is_some()) => {
                    let over = at.iter().find_map(|part| self.runs_along(part));
                    Shape::Path {
                        over: over.unwrap_or(self.t),
                        at,
                    }
                }
                [] => {
                    self.corners.insert(name.clone(), at.clone());
                    Shape::Point { at }
                }
                [over] => Shape::Path { at, over },
                _ => return Err(format!("“{text}” would need more than a curve")),
            };
            let label = if matches!(shape, Shape::Point { .. }) {
                name
            } else {
                text
            };
            if !hidden {
                self.items.push(Item { line, label, shape });
            }
            return Ok(());
        }
        let f = self.expr(&body)?;
        if f.mentions(self.symbols.index(&name)) && !of.is_empty() {
            return Err(format!("“{name}” is defined through itself"));
        }
        self.symbols.functions.insert(
            name.clone(),
            Function {
                of: of.clone(),
                body: f.clone(),
            },
        );
        if hidden {
            return Ok(());
        }
        let shape = match of[..] {
            [] => self.free_shape(&f, Some(&name)),
            [over] if name == "r" && over == self.theta => Shape::Polar { r: f },
            [over] if matches!(self.symbols.name(over), "n" | "k") => {
                self.name_axes(self.symbols.name(over).to_owned(), Some(name));
                Shape::Dots { f, over }
            }
            [over] => {
                self.name_axes(self.symbols.name(over).to_owned(), Some(name));
                let f = f.with(&|index| (index == over).then_some(Expr::Var(self.x)));
                self.curve(f)
            }
            [first, second] => {
                let [across, up] = [first, second].map(|of| self.symbols.name(of).to_owned());
                self.across.get_or_insert(across);
                self.up.push(up);
                self.height.get_or_insert(name);
                Shape::Surface {
                    f: f.with(&|index| {
                        if index == first {
                            Some(Expr::Var(self.x))
                        } else {
                            (index == second).then_some(Expr::Var(self.y))
                        }
                    }),
                }
            }
            _ => return Ok(()),
        };
        self.items.push(Item {
            line,
            label: text,
            shape,
        });
        Ok(())
    }

    fn curve(&self, f: Expr) -> Shape {
        Shape::Curve {
            slope: known_derivative(&f, self.x),
            f,
        }
    }

    fn name_axes(&mut self, across: String, up: Option<String>) {
        self.across.get_or_insert(across);
        if let Some(up) = up.filter(|up| !self.up.contains(up)) {
            self.up.push(up);
        }
    }

    /// What a formula without an equals sign, or after a name, draws.
    fn free_shape(&mut self, f: &Expr, name: Option<&str>) -> Shape {
        let [i, j] = ["i", "j"].map(|unit| self.free(f, unit));
        if i && j
            && let Some(along) = self.components(f)
        {
            return Shape::Vector {
                from: vec![Expr::Num(0.); along.len()],
                along,
            };
        }
        let x = f.mentions(self.x) && !self.is_slider(self.x);
        let y = f.mentions(self.y);
        if x && y {
            return Shape::Surface { f: f.clone() };
        }
        if x {
            let [across, up] = [self.x, self.y].map(|axis| self.symbols.name(axis).to_owned());
            self.name_axes(across, Some(name.map_or(up, str::to_owned)));
            return self.curve(f.clone());
        }
        if i != j {
            return Shape::Number { f: f.clone() };
        }
        if name.is_none() && !f.variables().is_empty() || y {
            return self.curve(f.clone());
        }
        Shape::Value { f: f.clone() }
    }

    /// The parts of `2i - 3j` along each axis.
    fn components(&mut self, f: &Expr) -> Option<Vec<Expr>> {
        let units = ["i", "j", "k"].map(|unit| self.symbols.index(unit));
        let units: Vec<usize> = units
            .into_iter()
            .filter(|unit| !self.is_slider(*unit))
            .collect();
        let rest = formula::calculus::simplify(
            &f.with(&|index| units.contains(&index).then_some(Expr::Num(0.))),
        );
        if rest != Expr::Num(0.) {
            return None;
        }
        let mut parts = Vec::new();
        for unit in &units {
            let part = derivative(f, *unit);
            if units.iter().any(|unit| part.mentions(*unit)) {
                return None;
            }
            parts.push(part);
        }
        if parts.len() == 3 && !f.mentions(units[2]) {
            parts.pop();
        }
        Some(parts)
    }

    /// The running number a coordinate depends on.
    fn runs_along(&self, part: &Expr) -> Option<usize> {
        [self.t, self.theta]
            .into_iter()
            .find(|over| part.mentions(*over) && !self.is_slider(*over))
    }

    /// `(a, b)` or the name of a point, and what follows it.
    fn tuple(&mut self, text: &str) -> Option<Read<(Vec<Expr>, String)>> {
        let text = text.trim();
        if text.starts_with('(') {
            let (inside, rest) = bracketed(text)?;
            let parts = split_outside(inside, ',');
            if parts.len() < 2 {
                return None;
            }
            let rest = rest.to_owned();
            let parts: Read<Vec<Expr>> = parts.into_iter().map(|part| self.expr(part)).collect();
            return Some(parts.map(|parts| (parts, rest)));
        }
        let end = text
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(text.len());
        let corner = self.corners.get(&text[..end])?.clone();
        Some(Ok((corner, text[end..].trim().to_owned())))
    }

    fn corner(&mut self, text: &str) -> Read<(Vec<Expr>, String)> {
        let (at, rest) = self
            .tuple(text)
            .ok_or_else(|| format!("“{}” isn't a point such as (1, 2)", text.trim()))??;
        if at.len() > 3 {
            return Err(format!("“{}” has too many parts", text.trim()));
        }
        Ok((at, rest))
    }

    fn push(&mut self, line: usize, label: impl Into<String>, shape: Shape) {
        self.items.push(Item {
            line,
            label: label.into(),
            shape,
        });
    }

    #[allow(clippy::too_many_lines)]
    fn item(
        &mut self,
        line: usize,
        text: &str,
        starts: &[(usize, String, usize, String, String)],
    ) -> Read<()> {
        let unread = || format!("Couldn't read “{text}”");
        if KEYWORDS.contains(&text) && text != "fit" {
            return Err(format!("“{text}” needs something to work with"));
        }
        let after = |words: &[&str]| words.iter().find_map(|word| text.strip_prefix(word));

        if let Some(rest) = after(&["integral of ", "area under "]) {
            let (f, limits) = rest.rsplit_once(" from ").ok_or_else(unread)?;
            let (from, to) = limits.split_once(" to ").ok_or_else(unread)?;
            // "integral of t^2 dt from 0 to 2" names its letter.
            let (f, over) = match f.trim().rsplit_once(" d") {
                Some((f, over)) if is_name(over) => (f, Some(over)),
                _ => (f, None),
            };
            let own = self.expr(f)?;
            let own = self.along(own, over);
            let letter = self.across.clone();
            let letter = letter.unwrap_or_else(|| self.symbols.name(self.x).to_owned());
            let label = format!(
                "∫ {} d{letter} from {} to {}",
                f.trim(),
                from.trim(),
                to.trim()
            );
            let shape = Shape::Area {
                f: own,
                base: None,
                from: self.expr(from)?,
                to: self.expr(to)?,
            };
            self.push(line, label, shape);
            return Ok(());
        }
        if let Some(rest) = after(&["area between "]) {
            let (curves, limits) = rest.rsplit_once(" from ").ok_or_else(unread)?;
            let (from, to) = limits.split_once(" to ").ok_or_else(unread)?;
            let (f, base) = curves.split_once(" and ").ok_or_else(unread)?;
            let (f, base) = (self.expr(f)?, self.expr(base)?);
            let shape = Shape::Area {
                f: self.along(f, None),
                base: Some(self.along(base, None)),
                from: self.expr(from)?,
                to: self.expr(to)?,
            };
            self.push(line, text, shape);
            return Ok(());
        }
        if let Some(rest) = after(&["tangent to ", "tangent of ", "limit of "]) {
            let limit = text.starts_with("limit");
            let (f, at) = rest
                .rsplit_once(" at ")
                .or_else(|| rest.rsplit_once(" as ").filter(|_| limit))
                .ok_or_else(unread)?;
            // "at x = 2" and "as x -> 2" say the same as "at 2".
            let place = at.rsplit(['=', '>']).next().unwrap_or(at).trim();
            let over = at
                .split(['=', '-'])
                .next()
                .map(str::trim)
                .filter(|over| place != at && is_name(over));
            let (f, at) = (self.expr(f)?, self.expr(place)?);
            let f = self.along(f, over);
            let (label, shape) = if limit {
                (text.to_owned(), Shape::Limit { f, at })
            } else {
                let f_text = rest.rsplit_once(" at ").map_or("", |(f, _)| f.trim());
                let letter = self.across.clone();
                let letter = letter.unwrap_or_else(|| self.symbols.name(self.x).to_owned());
                (
                    format!("tangent to {f_text} at {letter} = {place}"),
                    Shape::Tangent {
                        slope: known_derivative(&f, self.x),
                        f,
                        at,
                    },
                )
            };
            self.push(line, label, shape);
            return Ok(());
        }
        if let Some((f, order)) = after(&["derivative of ", "d/dx "])
            .map(|f| (f, 1))
            .or_else(|| after(&["second derivative of "]).map(|f| (f, 2)))
        {
            let slope = self.expr(f)?;
            let mut slope = self.along(slope, None);
            for _ in 0..order {
                slope = known_derivative(&slope, self.x)
                    .ok_or_else(|| format!("“{}” has no derivative to draw", f.trim()))?;
            }
            let letter = self.across.clone();
            let letter = letter.unwrap_or_else(|| self.symbols.name(self.x).to_owned());
            let written = slope.plain(&|index| {
                if index == self.x {
                    letter.clone()
                } else {
                    self.symbols.name(index).to_owned()
                }
            });
            let name = if order == 1 {
                format!("d/d{letter}")
            } else {
                format!("d²/d{letter}²")
            };
            let shape = self.curve(slope);
            self.push(line, format!("{name} ({}) = {written}", f.trim()), shape);
            return Ok(());
        }
        if let Some(f) = after(&["gradient of "]) {
            let f = self.expr(f)?;
            let part = |over| known_derivative(&f, over).ok_or_else(unread);
            let shape = Shape::Field {
                p: part(self.x)?,
                q: part(self.y)?,
            };
            self.push(line, text, shape);
            return Ok(());
        }
        if let Some(rest) = after(&["vector field ", "field "]) {
            let (parts, rest) = self.corner(rest)?;
            let ([p, q], true) = (&parts[..], rest.is_empty()) else {
                return Err(unread());
            };
            let (p, q) = (p.clone(), q.clone());
            self.push(line, text, Shape::Field { p, q });
            return Ok(());
        }
        if let Some(rest) = after(&["flow from "]) {
            let (from, _) = self.corner(rest)?;
            let field = self.items.iter().rev().find_map(|item| match &item.shape {
                Shape::Field { p, q } => Some((p.clone(), q.clone())),
                _ => None,
            });
            let (p, q) = field.ok_or("Put a field above it, such as field (-y, x)".to_owned())?;
            self.push(line, text, Shape::Flow { p, q, from });
            return Ok(());
        }
        if let Some(f) = after(&["contours of ", "contours ", "levels of "]) {
            let shape = Shape::Levels { f: self.expr(f)? };
            self.push(line, text, shape);
            return Ok(());
        }
        if let Some(rest) = after(&["vector "]) {
            let (from, along, name) = if let Some(rest) = rest.trim().strip_prefix("from ") {
                let (from, rest) = self.corner(rest)?;
                let to = rest.strip_prefix("to ").ok_or_else(unread)?;
                let (to, name) = self.corner(to)?;
                let along = to
                    .iter()
                    .zip(&from)
                    .map(|(to, from)| Expr::Sub(Box::new(to.clone()), Box::new(from.clone())))
                    .collect();
                (Some(from), along, name)
            } else {
                let (tip, start) = match rest.split_once(" from ") {
                    Some((tip, start)) => (tip, Some(start)),
                    None => (rest, None),
                };
                let (along, name) = self.corner(tip)?;
                let from = match start {
                    Some(start) => {
                        let (from, extra) = self.corner(start)?;
                        if !extra.is_empty() {
                            return Err(unread());
                        }
                        Some(from)
                    }
                    None => None,
                };
                (from, along, name)
            };
            let from = from.unwrap_or_else(|| vec![Expr::Num(0.); along.len()]);
            if from.len() != along.len() {
                return Err(format!("“{text}” mixes the plane and space"));
            }
            let label = if name.is_empty() {
                rest.split(" from ")
                    .next()
                    .unwrap_or(rest)
                    .trim()
                    .to_owned()
            } else {
                name
            };
            self.push(line, label, Shape::Vector { from, along });
            return Ok(());
        }
        if let Some(rest) = after(&["segment ", "polygon ", "line through "]) {
            let closed = text.starts_with("polygon");
            let mut points = Vec::new();
            let mut rest = rest.trim().trim_start_matches("from ").to_owned();
            while !rest.is_empty() {
                let (at, after) = self.corner(&rest)?;
                points.push(at);
                let next = ["to ", "and ", ","]
                    .iter()
                    .find_map(|joint| after.strip_prefix(joint))
                    .unwrap_or(&after)
                    .trim()
                    .to_owned();
                rest = next;
            }
            let dimension = points.first().map_or(0, Vec::len);
            if points.len() < 2 || points.iter().any(|point| point.len() != dimension) {
                return Err(unread());
            }
            if text.starts_with("line") {
                let ([a, b], 2) = (&points[..], dimension) else {
                    return Err(unread());
                };
                // Where (P − A) and (B − A) point the same way.
                let minus =
                    |a: &Expr, b: &Expr| Expr::Sub(Box::new(a.clone()), Box::new(b.clone()));
                let times = |a: Expr, b: Expr| Expr::Mul(Box::new(a), Box::new(b));
                let f = minus(
                    &times(minus(&Expr::Var(self.x), &a[0]), minus(&b[1], &a[1])),
                    &times(minus(&Expr::Var(self.y), &a[1]), minus(&b[0], &a[0])),
                );
                let shape = Shape::Implicit {
                    f,
                    fill: false,
                    strict: false,
                    complex: false,
                };
                self.push(line, text, shape);
                return Ok(());
            }
            self.push(line, text, Shape::Outline { points, closed });
            return Ok(());
        }
        if let Some(rest) = after(&["points ", "data "]) {
            let (name, rest) = match rest.split_once(':') {
                Some((name, rest)) if !name.contains('(') || called(name).is_some() => {
                    (Some(name.trim()), rest)
                }
                _ => (None, rest),
            };
            let mut points = Vec::new();
            let mut rest = rest.trim().trim_start_matches(',').trim();
            while !rest.is_empty() {
                let (inside, after) = bracketed(rest).ok_or_else(unread)?;
                let [x, y] = split_outside(inside, ',')[..] else {
                    return Err(unread());
                };
                points.push([
                    constant(x).ok_or_else(unread)?,
                    constant(y).ok_or_else(unread)?,
                ]);
                rest = after.trim_start_matches([',', ' ']);
            }
            if points.is_empty() {
                return Err(unread());
            }
            // "points U(I): …" names both axes.
            match name.and_then(called) {
                Some((up, across)) if across.len() == 1 => {
                    self.name_axes(across[0].to_owned(), Some(up.to_owned()));
                }
                _ => {}
            }
            let count = points.len();
            let label = name.map_or_else(|| format!("{count} points"), str::to_owned);
            self.push(line, label, Shape::Data { points });
            return Ok(());
        }
        if text == "fit" || text.starts_with("fit ") {
            let kind = FitKind::named(text[3..].trim())
                .ok_or_else(|| format!("“{text}” isn't a fit. Try line, power or sine"))?;
            self.push(line, text, Shape::Fit { kind, of: 0 });
            return Ok(());
        }
        if let Some(rest) = after(&["matrix "]) {
            let (inside, share) = bracketed(rest).ok_or_else(unread)?;
            let mut cells = Vec::new();
            for row in split_outside(inside, ';') {
                for cell in split_outside(row, ',') {
                    cells.push(self.expr(cell)?);
                }
            }
            let rows: [Expr; 4] = cells
                .try_into()
                .map_err(|_| "Only a matrix with two rows and two columns draws".to_owned())?;
            let share = match share.strip_prefix("at ") {
                Some(share) => Some(self.expr(share)?),
                None => None,
            };
            self.push(line, text, Shape::Matrix { rows, share });
            return Ok(());
        }
        if let Some(f) = after(&["sequence "]) {
            let over = self.symbols.index("n");
            let shape = Shape::Dots {
                f: self.expr(f)?,
                over,
            };
            self.name_axes("n".into(), None);
            self.push(line, text, shape);
            return Ok(());
        }

        let (sides, signs) = relations(text);
        if signs.is_empty() {
            // A leading group such as (x+1)^2 is a curve unless a comma inside it
            // separates coordinates.
            if let Some(parts) = self.tuple(text) {
                let (at, name) = parts?;
                if at.len() > 3 {
                    return Err(unread());
                }
                let coordinates = text.strip_suffix(name.as_str()).unwrap_or(text).trim();
                match at.iter().find_map(|part| self.runs_along(part)) {
                    Some(over) => self.push(line, coordinates, Shape::Path { at, over }),
                    None => {
                        let label = if name.is_empty() {
                            coordinates.to_owned()
                        } else {
                            name
                        };
                        self.push(line, label, Shape::Point { at });
                    }
                }
                return Ok(());
            }
            let f = self.expr(text)?;
            let shape = self.free_shape(&f, None);
            let label = match shape {
                Shape::Curve { .. } => format!("y = {text}"),
                Shape::Surface { .. } => format!("z = {text}"),
                _ => text.to_owned(),
            };
            self.push(line, label, shape);
            return Ok(());
        }
        let [across, up, high] =
            [self.x, self.y, self.z].map(|axis| self.symbols.name(axis).to_owned());
        if let ([left, right], [Relation::Equal]) = (&sides[..], &signs[..]) {
            if let Some((name, order, over)) = rate(left) {
                return self.motion(line, text, (&name, order, over), right, starts);
            }
            if *left == up {
                let f = self.expr(right)?;
                if !f.mentions(self.y) {
                    self.name_axes(across, Some(up));
                    let shape = self.curve(f);
                    self.push(line, text, shape);
                    return Ok(());
                }
            } else if *left == "r" {
                let r = self.expr(right)?;
                self.push(line, text, Shape::Polar { r });
                return Ok(());
            } else if *left == high {
                let f = self.expr(right)?;
                let imaginary = self.free(&f, "i") != self.free(&f, "j");
                if imaginary && !f.mentions(self.x) && !f.mentions(self.y) {
                    self.push(line, text, Shape::Number { f });
                    return Ok(());
                }
                if !f.mentions(self.z) {
                    self.push(line, text, Shape::Surface { f });
                    return Ok(());
                }
            }
            return self.relation(line, text, &sides, &signs);
        }
        // y < f(x), y >= f(x) …
        if let ([left, right], [sign]) = (&sides[..], &signs[..])
            && *left == up
        {
            let f = self.expr(right)?;
            if !f.mentions(self.y) {
                self.push(
                    line,
                    text,
                    Shape::Region {
                        f,
                        above: matches!(sign, Relation::More | Relation::MoreEqual),
                        strict: matches!(sign, Relation::More | Relation::Less),
                    },
                );
                return Ok(());
            }
        }
        self.relation(line, text, &sides, &signs)
    }

    /// Any other relation between x and y: x^2 + y^2 <= 9, |z - 1| < 2, x*y = 1.
    fn relation(
        &mut self,
        line: usize,
        text: &str,
        sides: &[&str],
        signs: &[Relation],
    ) -> Read<()> {
        let sides: Read<Vec<Expr>> = sides.iter().map(|side| self.expr(side)).collect();
        let sides = sides?;
        // Each part is written so that it is negative where it holds; all hold together where
        // the largest one is negative.
        let f = sides
            .windows(2)
            .zip(signs)
            .map(|(pair, sign)| {
                let [a, b] = [pair[0].clone(), pair[1].clone()].map(Box::new);
                match sign {
                    Relation::More | Relation::MoreEqual => Expr::Sub(b, a),
                    _ => Expr::Sub(a, b),
                }
            })
            .reduce(|a, b| Expr::Pair(Func2::Max, a.into(), b.into()))
            .ok_or_else(|| format!("Couldn't read “{text}”"))?;
        let fill = signs.iter().any(|sign| *sign != Relation::Equal);
        let strict = signs
            .iter()
            .all(|sign| matches!(sign, Relation::Less | Relation::More));
        let [x, y, z] = [self.x, self.y, self.z].map(|axis| f.mentions(axis));
        let shape = if z && !x && !y {
            let measured = f.any(&|part| {
                matches!(
                    part,
                    Expr::Call(Func::Abs | Func::Arg | Func::Re | Func::Im | Func::Conj, _)
                )
            });
            if measured {
                Shape::Implicit {
                    f,
                    fill,
                    strict,
                    complex: true,
                }
            } else if !fill {
                Shape::Roots { f }
            } else {
                return Err(format!("“{text}” needs |z|, arg(z), Re(z) or Im(z)"));
            }
        } else if z {
            if fill {
                return Err("In space only equations draw, such as x^2 + y^2 + z^2 = 9".into());
            }
            Shape::Solid { f }
        } else if x || y {
            Shape::Implicit {
                f,
                fill,
                strict,
                complex: false,
            }
        } else {
            return Err(format!("“{text}” has no x or y to draw along"));
        };
        self.push(line, text, shape);
        Ok(())
    }

    /// `y' = f` or `y'' = f` with the lines that say where it starts.
    fn motion(
        &mut self,
        line: usize,
        text: &str,
        (name, order, over): (&str, usize, Option<String>),
        right: &str,
        starts: &[(usize, String, usize, String, String)],
    ) -> Read<()> {
        if order > 2 {
            return Err("Only first and second derivatives draw here".into());
        }
        let f = self.expr(right)?;
        let state: Vec<usize> = (0..order)
            .map(|primes| self.symbols.index(&format!("{name}{}", "'".repeat(primes))))
            .collect();
        // Named by d/dt, or else t where the equation mentions it.
        let timed = self.free(&f, "t") || self.ranges.iter().any(|(_, name, _)| name == "t");
        let over = match over {
            Some(over) => self.symbols.index(&over),
            None if timed => self.t,
            None => self.x,
        };
        if state.contains(&over) {
            return Err(format!("“{text}” changes with itself"));
        }
        let moved = |f: Expr, x: usize| f.with(&|index| (index == over).then_some(Expr::Var(x)));
        let f = moved(f, self.x);
        self.name_axes(self.symbols.name(over).to_owned(), Some(name.to_owned()));
        let mut from: Vec<(Expr, Vec<Expr>)> = Vec::new();
        for (number, own, primes, at, value) in starts {
            if own != name {
                continue;
            }
            let read = (|| {
                if *primes >= order {
                    return Err(format!("{name}{} has no start here", "'".repeat(*primes)));
                }
                Ok((self.expr(at)?, self.expr(value)?))
            })();
            let (at, value) = match read {
                Ok(read) => read,
                Err(message) => {
                    self.problem(*number, message);
                    continue;
                }
            };
            // y'(0) belongs to the y(0) before it; a second y(0) is another path.
            match from.last_mut().filter(|_| *primes > 0) {
                Some((_, state)) => state[*primes] = value,
                None => {
                    let mut state = vec![Expr::Num(0.); order];
                    state[*primes] = value;
                    from.push((at, state));
                }
            }
        }
        if from.is_empty() {
            let mut state = vec![Expr::Num(0.); order];
            state[0] = Expr::Num(1.);
            from.push((Expr::Num(0.), state));
        }
        let shape = Shape::Motion {
            f,
            state,
            starts: from,
        };
        self.push(line, text, shape);
        Ok(())
    }

    /// Letters nobody gave a value become sliders, unless something runs along them.
    fn finish(mut self) -> Figure {
        self.items.sort_by_key(|item| item.line);
        let mut runs = HashMap::new();
        let taken: Vec<usize> = self
            .items
            .iter()
            .filter_map(|item| match &item.shape {
                Shape::Path { over, .. } | Shape::Dots { over, .. } => Some(*over),
                Shape::Polar { .. } => Some(self.theta),
                _ => None,
            })
            .collect();
        let axes = [self.x, self.y, self.z];
        let mut kept = Vec::new();
        let mut data = None;
        for mut item in std::mem::take(&mut self.items) {
            let running: Vec<usize> = match &item.shape {
                Shape::Curve { .. }
                | Shape::Region { .. }
                | Shape::Area { .. }
                | Shape::Tangent { .. }
                | Shape::Limit { .. } => vec![self.x],
                Shape::Path { over, .. } | Shape::Dots { over, .. } => vec![*over],
                Shape::Polar { .. } => vec![self.theta],
                Shape::Field { .. }
                | Shape::Flow { .. }
                | Shape::Levels { .. }
                | Shape::Surface { .. } => vec![self.x, self.y],
                Shape::Motion { state, .. } => std::iter::once(self.x)
                    .chain(state.iter().copied())
                    .collect(),
                Shape::Implicit { complex: false, .. } => vec![self.x, self.y],
                Shape::Implicit { .. } | Shape::Roots { .. } | Shape::Number { .. } => {
                    let units = ["i", "j"].map(|unit| self.symbols.index(unit));
                    [self.z]
                        .into_iter()
                        .chain(units.into_iter().filter(|unit| !self.is_slider(*unit)))
                        .collect()
                }
                Shape::Solid { .. } => axes.to_vec(),
                _ => Vec::new(),
            };
            // Coordinates and limits are places, not something that varies along the axis.
            let fixed: Vec<&Expr> = match &item.shape {
                Shape::Area { from, to, .. } => vec![from, to],
                Shape::Tangent { at, .. } | Shape::Limit { at, .. } => vec![at],
                Shape::Motion { starts, .. } => starts
                    .iter()
                    .flat_map(|(x, state)| std::iter::once(x).chain(state))
                    .collect(),
                Shape::Flow { from, .. } => from.iter().collect(),
                _ => Vec::new(),
            };
            let stray = item
                .shape
                .formulas()
                .iter()
                .flat_map(|f| f.variables())
                .find(|index| axes.contains(index) && !running.contains(index))
                .or_else(|| {
                    fixed
                        .iter()
                        .flat_map(|f| f.variables())
                        .find(|index| axes.contains(index))
                });
            if let Some(stray) = stray {
                let name = self.symbols.name(stray).to_owned();
                self.problem(
                    item.line,
                    format!("{name} cannot vary here. Check this expression or use a slider."),
                );
                continue;
            }
            let mut wanted: Vec<usize> = Vec::new();
            for index in item.shape.formulas().iter().flat_map(|f| f.variables()) {
                if !running.contains(&index) && !self.is_slider(index) && !wanted.contains(&index) {
                    wanted.push(index);
                }
            }
            if let Some(both) = wanted.iter().find(|index| taken.contains(index)) {
                let name = self.symbols.name(*both).to_owned();
                self.problem(
                    item.line,
                    format!("{name} cannot vary here: it already runs along a curve."),
                );
                continue;
            }
            for index in wanted {
                let name = self.symbols.name(index).to_owned();
                let (value, low, high, step) = match name.as_str() {
                    "t" => (0., 0., 10., None),
                    "theta" | "phi" => (0., 0., TAU, None),
                    "n" | "N" | "m" => (5., 0., 20., Some(1.)),
                    _ => (1., -10., 10., None),
                };
                self.params.push(Param {
                    name,
                    index,
                    value,
                    low,
                    high,
                    step,
                    line: None,
                });
            }
            match &mut item.shape {
                Shape::Data { .. } => data = Some(kept.len()),
                Shape::Fit { of, .. } => match data {
                    Some(data) => *of = data,
                    None => {
                        self.problem(
                            item.line,
                            "Put points above it, such as points (0, 1), (1, 3)".into(),
                        );
                        continue;
                    }
                },
                _ => {}
            }
            kept.push(item);
        }
        let space = kept.iter().any(|item| item.shape.in_space());
        if space
            && kept
                .iter()
                .any(|item| !item.shape.in_space() && !matches!(item.shape, Shape::Value { .. }))
        {
            let line = kept
                .iter()
                .find(|item| !item.shape.in_space())
                .map_or(0, |item| item.line);
            self.problem(
                line,
                "Put 2D graphs and 3D surfaces in separate plot blocks.".into(),
            );
            kept.retain(|item| item.shape.in_space());
        }
        let [own_x, own_y, own_z] = axes.map(|axis| self.symbols.name(axis).to_owned());
        let across = self.across.clone().unwrap_or(own_x);
        let up = match &self.up[..] {
            [up] => up.clone(),
            _ => own_y,
        };
        let height = self.height.clone().unwrap_or(own_z);
        let (mut x_range, mut y_range, mut z_range) = (None, None, None);
        for (line, name, range) in std::mem::take(&mut self.ranges) {
            let index = self.symbols.index(&name);
            if let Some(param) = self.params.iter_mut().find(|param| param.index == index) {
                (param.low, param.high) = range;
                param.value = param.value.clamp(range.0, range.1);
            } else if taken.contains(&index) {
                if name == across {
                    x_range = Some(range);
                }
                runs.insert(index, range);
            } else if name == across || name == "x" {
                x_range = Some(range);
            } else if name == up || name == "y" {
                y_range = Some(range);
            } else if name == "z" || name == height {
                z_range = Some(range);
            } else if matches!(name.as_str(), "t" | "theta") {
                // Kept for a curve that may be added later.
                runs.insert(index, range);
            } else {
                self.problem(line, format!("Nothing here depends on {name}"));
            }
        }
        if kept.is_empty() && self.problems.is_empty() {
            self.problem(0, "Add a curve such as y = sin(x)".into());
        }
        self.problems.sort_by_key(|problem| problem.line);
        Figure {
            items: kept,
            params: self.params,
            problems: self.problems,
            symbols: self.symbols,
            x: self.x,
            y: self.y,
            z: self.z,
            x_given: x_range.is_some(),
            x_range: x_range.unwrap_or(match across.as_str() {
                _ if space => (-5., 5.),
                "t" => (0., 10.),
                "theta" => (-TAU, TAU),
                "n" | "k" => (0., 20.),
                _ => (-10., 10.),
            }),
            names: [across, up, height],
            y_range: y_range.or(space.then_some((-5., 5.))),
            z_range,
            runs,
            log: self.log,
            equal: self.equal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn read(source: &str) -> Figure {
        let figure = parse(source);
        assert_eq!(figure.problems, [], "{source}");
        figure
    }

    #[track_caller]
    fn refused(source: &str) -> String {
        let figure = parse(source);
        assert!(!figure.problems.is_empty(), "{source}");
        figure.problems[0].text.clone()
    }

    #[test]
    fn vectors_and_regions_in_the_plane_are_read() {
        let figure = read(
            "3i - 4j\nvector (1, 2) v from (1, 1)\nx^2 + y^2 <= 9\n|z - 1 + 2i| > 2\nx*y = 1\nx > 2",
        );
        let values = figure.start();
        let Shape::Vector { along, .. } = &figure.items[0].shape else {
            panic!()
        };
        assert_eq!((along[0].eval(&values), along[1].eval(&values)), (3., -4.));
        // The start comes after the name in "vector (1, 2) v from (1, 1)".
        assert_eq!(figure.items[1].label, "v");
        let inside = |index: usize, x: f64, y: f64| {
            let Shape::Implicit { f, .. } = &figure.items[index].shape else {
                panic!("{index}")
            };
            let mut values = values.clone();
            values[figure.x] = x;
            values[figure.y] = y;
            f.eval(&values) < 0.
        };
        assert!(inside(2, 1., 1.) && !inside(2, 3., 1.));
        assert!(matches!(
            figure.items[3].shape,
            Shape::Implicit {
                fill: true,
                complex: true,
                ..
            }
        ));
        assert!(matches!(
            figure.items[4].shape,
            Shape::Implicit { fill: false, .. }
        ));
        assert!(inside(5, 3., 0.) && !inside(5, 1., 0.));
        // Sliders and curves keep their meaning.
        assert_eq!(read("a = 2\ny = a*x").params.len(), 1);
        assert!(matches!(read("cos(x)").items[0].shape, Shape::Curve { .. }));
    }

    #[test]
    fn every_kind_of_line_is_read() {
        let figure = read(
            "a = 2 from 0 to 5\n\
             k = 3\n\
             y = a*sin(x)\n\
             f(x) = x^2 # comment\n\
             cos(x)\n\
             y < x^2/4\n\
             derivative of x^3\n\
             integral of x^2 from 0 to a\n\
             tangent to sin(x) at a\n\
             (2cos(t), sin(t))\n\
             r = 1 + cos(θ)\n\
             (1, k) A\n\
             field (-y, x)\n\
             x from -2π to 2π\n\
             t from 0 to pi",
        );
        assert_eq!(figure.items.len(), 11);
        assert_eq!(figure.params.len(), 2);
        assert_eq!(figure.params[0].name, "a");
        assert_eq!((figure.params[0].low, figure.params[0].high), (0., 5.));
        assert_eq!((figure.params[1].low, figure.params[1].high), (-10., 10.));
        assert!((figure.x_range.1 - TAU).abs() < 1e-12);
        let Shape::Path { over, .. } = figure.items[7].shape else {
            panic!("path expected")
        };
        assert!((figure.run(over).1 - std::f64::consts::PI).abs() < 1e-12);
        assert_eq!(figure.items[9].label, "A");
        assert!(!figure.in_space());
        let Shape::Curve { f, .. } = &figure.items[4].shape else {
            panic!("derivative expected")
        };
        let mut values = figure.start();
        values[figure.x] = 2.;
        assert!((f.eval(&values) - 12.).abs() < 1e-9);
        assert_eq!(figure.items[4].label, "d/dx (x^3) = 3x^2");
    }

    #[test]
    fn functions_and_values_may_use_each_other_in_any_order() {
        let figure = read(
            "g(x) = f(x + 1) - w\nf(x) = x^2\nw = 2*h\nh = 3\ntangent to f at 1\nderivative of g\nf'(x)",
        );
        let mut values = figure.start();
        values[figure.x] = 2.;
        let height = |index: usize| match &figure.items[index].shape {
            Shape::Curve { f, .. } | Shape::Value { f } => f.eval(&values),
            _ => f64::NAN,
        };
        assert_eq!([0, 1, 2, 4, 5].map(height), [3., 4., 6., 6., 4.]);
        assert!(refused("f(x) = g(x)\ng(x) = f(x)").contains("through itself"));
        assert!(refused("y = sn(x)").contains("“sn” isn't a function"));
    }

    #[test]
    fn letters_without_a_value_become_sliders() {
        let figure = read("y = a*x^2 + sin(x - t)");
        let names: Vec<&str> = figure.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["a", "t"]);
        assert!(figure.params.iter().all(|param| param.line.is_none()));
        // But not one that already runs along a curve.
        assert!(refused("(cos(t), sin(t))\ny = x + t").contains("already runs"));
    }

    #[test]
    fn curves_run_over_the_letter_they_name() {
        let figure = read("s(t) = v*t - 5t^2\nv = 20 from 0 to 50\nt from 0 to 4\ns from 0 to 25");
        assert_eq!(figure.names[..2], ["t".to_owned(), "s".to_owned()]);
        assert_eq!(figure.x_range, (0., 4.));
        assert_eq!(figure.y_range, Some((0., 25.)));
        let Shape::Curve { f, .. } = &figure.items[0].shape else {
            panic!()
        };
        let mut values = figure.start();
        values[figure.x] = 2.;
        assert_eq!(f.eval(&values), 20.);
    }

    #[test]
    fn differential_equations_know_their_starts() {
        let figure = read("y'' = -k*y - c*y'\ny(0) = 2\ny'(0) = 1\nk = 4\nc = 0.5\nx from 0 to 9");
        let Shape::Motion { starts, state, .. } = &figure.items[0].shape else {
            panic!()
        };
        assert_eq!(state.len(), 2);
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0].1, [Expr::Num(2.), Expr::Num(1.)]);
        let figure = read("dN/dt = r*N*(1 - N/K)\nN(0) = 1\nN(0) = 15\nK = 10");
        assert_eq!(figure.names[..2], ["t".to_owned(), "N".to_owned()]);
        let Shape::Motion { starts, .. } = &figure.items[0].shape else {
            panic!()
        };
        assert_eq!(starts.len(), 2);
    }

    #[test]
    fn data_matrices_sequences_and_space_are_read() {
        let figure = read("points U(I): (0, 1), (1, 3) (2, 5)\nfit line");
        assert!(matches!(figure.items[1].shape, Shape::Fit { of: 0, .. }));
        assert_eq!(figure.names[..2], ["I".to_owned(), "U".to_owned()]);
        assert!(refused("fit line").contains("points"));
        read("matrix [2, a; 0, 1] at s\ns = 1 from 0 to 1");
        read("a(n) = n/(n + 1)\nn from 1 to 30");
        read(
            "A = (1, 2)\nB = (4, 0)\nsegment A to B\npolygon A, B, (0, 0)\nline through A and B\nvector from A to B",
        );
        read("contours of x^2 - y^2\ngradient of x^2 - y^2\nflow from (1, 1)");
        read("limit of sin(x)/x at 0\narea between x and x^2 from 0 to 1");
        read("z^3 = 1\narg(z) = pi/4\n2 + 3i");
        read("1 < x^2 + y^2 < 4\nx = 3\nx = y^2");
        for space in [
            "x^2 + y^2 + z^2 = 9",
            "vector (1, 2, 3)\n(1, 1, 1) P",
            "2i + 3j - k",
            "(cos(t), sin(t), t/5)",
            "z = x*y",
            "u(x, y) = x^2 - y^2",
        ] {
            assert!(read(space).in_space(), "{space}");
        }
    }

    #[test]
    fn plots_written_before_sliders_still_read() {
        let figure = read("y = 5*(1 - exp(-x/2))\nx from 0 to 10");
        assert_eq!(figure.x_range, (0., 10.));
        assert_eq!(figure.items.len(), 1);
    }

    #[test]
    fn grouped_curves_are_distinct_from_coordinates() {
        let figure = read("(x+1)^2\n((x-1)/(x+1))\n((1+2), 4) A\nx in [-3 5]");
        assert_eq!(figure.x_range, (-3., 5.));
        let Shape::Curve { f, .. } = &figure.items[0].shape else {
            panic!("expected a curve")
        };
        assert_eq!(f.eval(&figure.start()), 1.);
        assert!(matches!(figure.items[1].shape, Shape::Curve { .. }));
        assert_eq!(figure.items[2].label, "A");
        refused("(x+1");
    }

    #[test]
    fn slider_names_with_digits_and_underscores_bind_to_curves() {
        let figure = read("v_0 = 2\na1 = 3\ny = v_0 + a1*x");
        let Shape::Curve { f, .. } = &figure.items[0].shape else {
            panic!("expected a curve")
        };
        let mut values = figure.start();
        values[figure.x] = 4.;
        assert_eq!(f.eval(&values), 14.);
    }

    #[test]
    fn surfaces_ranges_and_mistakes() {
        let figure = read("z = sin(x)*cos(y)");
        assert!(figure.in_space());
        assert_eq!(figure.x_range, (-5., 5.));
        assert_eq!(figure.y_range, Some((-5., 5.)));
        refused("x from 3 to 1\ny = x");
        refused("# nothing");
        assert_eq!(read("a = 1 [0:2]\ny = a*x").params[0].high, 2.);
        assert_eq!(read("a = 1 in [0, 4]\ny = a*x").params[0].high, 4.);
        assert_eq!(
            read("n = 5 from 1 to 20 step 1\ny = x^n").params[0].step,
            Some(1.)
        );
        // One wrong line doesn't take the others with it.
        let figure = parse("y = x\ny = )\ny = x^2");
        assert_eq!(figure.items.len(), 2);
        assert_eq!(figure.problems[0].line, 1);
    }

    #[test]
    fn axes_may_have_other_letters() {
        let figure = read("axes V, P\nP*V = n*8.314*T\nT = 300 from 0 to 600\nV from 0 to 5");
        assert_eq!(figure.names[..2], ["V".to_owned(), "P".to_owned()]);
        assert!(matches!(figure.items[0].shape, Shape::Implicit { .. }));
        assert_eq!(figure.x_range, (0., 5.));
        // The letters x and y are free then.
        let figure = read("axes t, x\nd2x/dt2 = -w^2*x\nx(0) = 1\nw = 2");
        let Shape::Motion { state, starts, .. } = &figure.items[0].shape else {
            panic!()
        };
        assert_eq!((state[0], starts.len()), (figure.y, 1));
        let figure = read("P(V, T) = n*8.314*T/V\nn = 1 from 0 to 5\nT from 200 to 400");
        assert_eq!(figure.names, ["V", "T", "P"].map(str::to_owned));
        assert_eq!(figure.y_range, Some((200., 400.)));
        // An axis that another line names is meant by the letter too.
        let figure = read(
            "v(t) = 3t^2\nintegral of 3t^2 dt from 0 to 2\ntangent to v at t = 1\nderivative of 3t^2",
        );
        assert!(figure.params.is_empty());
        assert_eq!(figure.items[1].label, "∫ 3t^2 dt from 0 to 2");
        assert_eq!(figure.items[2].label, "tangent to v at t = 1");
        assert_eq!(figure.items[3].label, "d/dt (3t^2) = 6t");
        let figure = read("limit of (1 + 1/n)^n as n -> infinity");
        assert_eq!((figure.names[0].as_str(), figure.params.len()), ("n", 0));
        refused("axes V\u{e9}, 3");
    }

    #[test]
    fn the_size_of_a_complex_number_is_a_curve() {
        let figure = read("A(w) = 20log(abs(1/(1 + j*w*R)))\nR = 2");
        let Shape::Curve { f, .. } = &figure.items[0].shape else {
            panic!()
        };
        let mut values = figure.start();
        values[figure.x] = 0.5;
        assert!((f.eval(&values) + 10. * 2_f64.log10()).abs() < 1e-9);
        assert_eq!(figure.params.len(), 1);
    }

    #[test]
    fn partial_input_does_not_panic_or_plot_undefined_coordinates() {
        for invalid in [
            "field 形(x,y)",
            "field (-y,x) broken",
            "z=x*y\ny=x",
            "tangent to x at y",
            "polygon (1, 2)",
            "vector",
            "points",
            "matrix [1, 2]",
            "limit of x",
            "y' =",
            "y''' = x",
            "{x < 1",
            "f(x) =",
            "= 3",
            "a = ",
        ] {
            refused(invalid);
        }
        read("a=2\ntangent to x^2 at x=a");
        assert_eq!(read("y=x\nx from -sqrt(4) to sqrt(9)").x_range, (-2., 3.));
    }
}
