//! Offline checking of typed derivations, and the expression parser plots share.
//!
//! A derivation is a run of display equations. Each `=` claims two expressions are equal,
//! so the checker samples the variables and compares both sides numerically. A line such as
//! `2t + 3 = 7` isn't an identity but a condition; the next condition in the same variable
//! has to keep at least one of its solutions. Like a tutor, a finding names the kind of slip
//! and keeps the numbers behind a "why" for when the student wants them.

#[derive(Clone, Debug)]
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
    Factorial(Box<Expr>),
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
    Ln,
    Log10,
    Exp,
    Sqrt,
    Abs,
}

impl Func {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "sin" => Self::Sin,
            "cos" => Self::Cos,
            "tan" => Self::Tan,
            "sec" => Self::Sec,
            "csc" => Self::Csc,
            "cot" => Self::Cot,
            "arcsin" | "asin" => Self::Asin,
            "arccos" | "acos" => Self::Acos,
            "arctan" | "atan" => Self::Atan,
            "sinh" => Self::Sinh,
            "cosh" => Self::Cosh,
            "tanh" => Self::Tanh,
            "ln" => Self::Ln,
            "log" => Self::Log10,
            "exp" => Self::Exp,
            "sqrt" => Self::Sqrt,
            "abs" => Self::Abs,
            _ => return None,
        })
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
            Self::Ln => x.ln(),
            Self::Log10 => x.log10(),
            Self::Exp => x.exp(),
            Self::Sqrt => x.sqrt(),
            Self::Abs => x.abs(),
        }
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
            Self::Pow(a, b) => a.eval(vars).powf(b.eval(vars)),
            Self::Call(func, a) => func.apply(a.eval(vars)),
            Self::Factorial(a) => {
                let n = a.eval(vars);
                if n >= 0. && n.fract() == 0. && n <= 170. {
                    (1..=n as u32).map(f64::from).product()
                } else {
                    f64::NAN
                }
            }
        }
    }
    fn uses(&self, found: &mut Vec<usize>) {
        match self {
            Self::Num(_) => {}
            Self::Var(index) => {
                if !found.contains(index) {
                    found.push(*index);
                }
            }
            Self::Neg(a) | Self::Call(_, a) | Self::Factorial(a) => a.uses(found),
            Self::Add(a, b)
            | Self::Sub(a, b)
            | Self::Mul(a, b)
            | Self::Div(a, b)
            | Self::Pow(a, b) => {
                a.uses(found);
                b.uses(found);
            }
        }
    }
    pub fn variables(&self) -> Vec<usize> {
        let mut found = Vec::new();
        self.uses(&mut found);
        found
    }
}

/// Variable names shared by every expression of one derivation or plot.
#[derive(Default)]
pub struct Symbols {
    pub names: Vec<String>,
}
impl Symbols {
    fn index(&mut self, name: &str) -> usize {
        self.names
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| {
                self.names.push(name.to_owned());
                self.names.len() - 1
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    /// `\frac{a}{b}`, `\sin x`, single-letter variables with implicit products.
    Latex,
    /// `sin(x)`, `exp(-t/2)`, `x**2`: words are functions or variable names.
    Plain,
}

/// Something the parser doesn't model, such as sums, integrals or matrices.
#[derive(Debug)]
pub struct Unsupported;

struct Parser<'a> {
    chars: Vec<char>,
    at: usize,
    syntax: Syntax,
    symbols: &'a mut Symbols,
}

const GREEK: [&str; 33] = [
    "alpha",
    "beta",
    "gamma",
    "delta",
    "epsilon",
    "varepsilon",
    "zeta",
    "eta",
    "theta",
    "vartheta",
    "iota",
    "kappa",
    "lambda",
    "mu",
    "nu",
    "xi",
    "rho",
    "sigma",
    "tau",
    "upsilon",
    "phi",
    "varphi",
    "chi",
    "psi",
    "omega",
    "Gamma",
    "Delta",
    "Theta",
    "Lambda",
    "Sigma",
    "Phi",
    "Psi",
    "Omega",
];

pub fn parse(source: &str, syntax: Syntax, symbols: &mut Symbols) -> Result<Expr, Unsupported> {
    let mut parser = Parser {
        chars: clean(source).chars().collect(),
        at: 0,
        syntax,
        symbols,
    };
    let expr = parser.sum()?;
    parser.space();
    if parser.at == parser.chars.len() {
        Ok(expr)
    } else {
        Err(Unsupported)
    }
}

/// Drops spacing, sizing and alignment markup that doesn't change the value.
fn clean(source: &str) -> String {
    let mut text = source.to_owned();
    for (from, to) in [
        ("\\left", ""),
        ("\\right", ""),
        ("\\displaystyle", ""),
        ("\\dfrac", "\\frac"),
        ("\\tfrac", "\\frac"),
        ("\\cdot", "*"),
        ("\\times", "*"),
        ("\\div", "/"),
        ("\\,", " "),
        ("\\;", " "),
        ("\\:", " "),
        ("\\!", ""),
        ("\\qquad", " "),
        ("\\quad", " "),
        ("&", ""),
        ("\\{", "("),
        ("\\}", ")"),
        ("**", "^"),
    ] {
        text = text.replace(from, to);
    }
    text.trim().trim_end_matches(['.', ',', ';']).to_owned()
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.chars.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
    }
    fn peek(&mut self) -> Option<char> {
        self.space();
        self.chars.get(self.at).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn word(&mut self) -> String {
        let start = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(|c| c.is_ascii_alphabetic())
        {
            self.at += 1;
        }
        self.chars[start..self.at].iter().collect()
    }
    /// The name of a command after `\`, without consuming it.
    fn command(&mut self) -> Option<String> {
        if self.peek() != Some('\\') {
            return None;
        }
        let save = self.at;
        self.at += 1;
        let name = self.word();
        self.at = save;
        Some(name)
    }
    fn skip_command(&mut self, name: &str) {
        self.space();
        self.at += 1 + name.chars().count();
    }

    fn sum(&mut self) -> Result<Expr, Unsupported> {
        let mut left = self.product()?;
        loop {
            if self.eat('+') {
                left = Expr::Add(left.into(), self.product()?.into());
            } else if self.eat('-') {
                left = Expr::Sub(left.into(), self.product()?.into());
            } else {
                return Ok(left);
            }
        }
    }
    fn product(&mut self) -> Result<Expr, Unsupported> {
        let mut left = self.unary()?;
        loop {
            if self.eat('*') {
                left = Expr::Mul(left.into(), self.unary()?.into());
            } else if self.eat('/') {
                left = Expr::Div(left.into(), self.unary()?.into());
            } else if self.starts_factor() {
                // Implicit product: 2x, x(x+1), \frac{1}{2}mv^2.
                left = Expr::Mul(left.into(), self.power()?.into());
            } else {
                return Ok(left);
            }
        }
    }
    fn starts_factor(&mut self) -> bool {
        match self.peek() {
            Some(c) if c.is_ascii_alphanumeric() || c == '(' || c == '[' || c == '.' => true,
            Some('{') => self.syntax == Syntax::Latex,
            Some('\\') => self
                .command()
                .is_some_and(|name| !matches!(name.as_str(), "end" | "text" | "mathrm")),
            _ => false,
        }
    }
    fn unary(&mut self) -> Result<Expr, Unsupported> {
        if self.eat('-') {
            return Ok(Expr::Neg(self.unary()?.into()));
        }
        if self.eat('+') {
            return self.unary();
        }
        self.power()
    }
    fn power(&mut self) -> Result<Expr, Unsupported> {
        let mut base = self.postfix()?;
        if self.eat('^') {
            let exponent = self.script()?;
            base = Expr::Pow(base.into(), exponent.into());
            while self.eat('!') {
                base = Expr::Factorial(base.into());
            }
        }
        Ok(base)
    }
    fn postfix(&mut self) -> Result<Expr, Unsupported> {
        let mut value = self.atom()?;
        while self.peek() == Some('!') && self.chars.get(self.at + 1) != Some(&'=') {
            self.at += 1;
            value = Expr::Factorial(value.into());
        }
        Ok(value)
    }
    /// A superscript: `{…}`, or one character in LaTeX (`x^23` is x² · 3).
    fn script(&mut self) -> Result<Expr, Unsupported> {
        match self.peek() {
            Some('{') => self.group(),
            Some('(') if self.syntax == Syntax::Plain => self.atom(),
            Some('-') if self.syntax == Syntax::Plain => {
                self.at += 1;
                Ok(Expr::Neg(self.script()?.into()))
            }
            Some(c) if c.is_ascii_digit() && self.syntax == Syntax::Latex => {
                self.at += 1;
                Ok(Expr::Num(f64::from(c.to_digit(10).unwrap_or(0))))
            }
            _ => self.atom(),
        }
    }
    fn group(&mut self) -> Result<Expr, Unsupported> {
        if !self.eat('{') {
            return Err(Unsupported);
        }
        let inner = self.sum()?;
        if self.eat('}') {
            Ok(inner)
        } else {
            Err(Unsupported)
        }
    }
    /// Raw text of a subscript, kept as part of a variable's name.
    fn subscript(&mut self) -> Result<String, Unsupported> {
        if !self.eat('_') {
            return Ok(String::new());
        }
        if self.eat('{') {
            let start = self.at;
            let mut depth = 1;
            while let Some(&c) = self.chars.get(self.at) {
                self.at += 1;
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            let text: String = self.chars[start..self.at - 1].iter().collect();
                            return Ok(format!("_{{{}}}", text.trim()));
                        }
                    }
                    _ => {}
                }
            }
            Err(Unsupported)
        } else {
            match self.chars.get(self.at) {
                Some(&c) if c.is_ascii_alphanumeric() => {
                    self.at += 1;
                    Ok(format!("_{{{c}}}"))
                }
                _ => Err(Unsupported),
            }
        }
    }
    fn variable(&mut self, name: &str) -> Result<Expr, Unsupported> {
        let sub = self.subscript()?;
        Ok(Expr::Var(self.symbols.index(&format!("{name}{sub}"))))
    }
    fn number(&mut self) -> Result<Expr, Unsupported> {
        let start = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(|c| c.is_ascii_digit() || *c == '.')
        {
            self.at += 1;
        }
        let text: String = self.chars[start..self.at].iter().collect();
        text.parse().map(Expr::Num).map_err(|_| Unsupported)
    }
    fn call(&mut self, func: Func) -> Result<Expr, Unsupported> {
        // \sin^2 x means (\sin x)^2.
        let power = if self.eat('^') {
            Some(self.script()?)
        } else {
            None
        };
        let argument = match self.peek() {
            Some('(') => self.atom()?,
            Some('{') if self.syntax == Syntax::Latex => self.group()?,
            _ if self.syntax == Syntax::Latex => {
                // \sin 2x is sin(2x); stop at the next function so \sin x \cos x splits.
                let mut argument = self.power()?;
                while self.starts_factor() && self.command().is_none() {
                    argument = Expr::Mul(argument.into(), self.power()?.into());
                }
                argument
            }
            _ => return Err(Unsupported),
        };
        let applied = Expr::Call(func, argument.into());
        Ok(match power {
            Some(power) => Expr::Pow(applied.into(), power.into()),
            None => applied,
        })
    }
    fn atom(&mut self) -> Result<Expr, Unsupported> {
        match self.peek().ok_or(Unsupported)? {
            '(' | '[' => {
                let close = if self.chars[self.at] == '(' { ')' } else { ']' };
                self.at += 1;
                let inner = self.sum()?;
                if self.eat(close) {
                    Ok(inner)
                } else {
                    Err(Unsupported)
                }
            }
            '{' if self.syntax == Syntax::Latex => self.group(),
            '|' => {
                self.at += 1;
                let inner = self.sum()?;
                if self.eat('|') {
                    Ok(Expr::Call(Func::Abs, inner.into()))
                } else {
                    Err(Unsupported)
                }
            }
            c if c.is_ascii_digit() || c == '.' => self.number(),
            '\\' => {
                let name = self.command().unwrap_or_default();
                self.skip_command(&name);
                match name.as_str() {
                    "frac" => {
                        let top = self.group()?;
                        let bottom = self.group()?;
                        Ok(Expr::Div(top.into(), bottom.into()))
                    }
                    "sqrt" => {
                        if self.eat('[') {
                            let index = self.sum()?;
                            if !self.eat(']') {
                                return Err(Unsupported);
                            }
                            let radicand = self.group()?;
                            Ok(Expr::Pow(
                                radicand.into(),
                                Expr::Div(Expr::Num(1.).into(), index.into()).into(),
                            ))
                        } else {
                            Ok(Expr::Call(Func::Sqrt, self.group()?.into()))
                        }
                    }
                    "pi" => Ok(Expr::Num(std::f64::consts::PI)),
                    "mathrm" | "operatorname" => {
                        // \mathrm{e} is Euler's number; other upright names are functions.
                        let start = self.at;
                        self.group().ok();
                        let text: String = self.chars[start..self.at]
                            .iter()
                            .filter(|c| c.is_ascii_alphabetic())
                            .collect();
                        match (text.as_str(), Func::named(&text)) {
                            ("e", _) => Ok(Expr::Num(std::f64::consts::E)),
                            (_, Some(func)) => self.call(func),
                            _ => self.variable(&text),
                        }
                    }
                    name if GREEK.contains(&name) => self.variable(&format!("\\{name}")),
                    name => match Func::named(name) {
                        Some(func) => self.call(func),
                        None => Err(Unsupported),
                    },
                }
            }
            c if c.is_ascii_alphabetic() => match self.syntax {
                Syntax::Latex => {
                    self.at += 1;
                    if c == 'e' && self.peek() == Some('^') {
                        Ok(Expr::Num(std::f64::consts::E))
                    } else {
                        self.variable(&c.to_string())
                    }
                }
                Syntax::Plain => {
                    let word = self.word();
                    match (word.as_str(), Func::named(&word)) {
                        ("pi", _) => Ok(Expr::Num(std::f64::consts::PI)),
                        ("e", _) => Ok(Expr::Num(std::f64::consts::E)),
                        (_, Some(func)) => self.call(func),
                        _ => self.variable(&word),
                    }
                }
            },
            _ => Err(Unsupported),
        }
    }
}

/// How two expressions compare over sampled values.
#[derive(Debug)]
enum Comparison {
    Equal,
    Different {
        /// Variable values, then the earlier and later expression's value at that point.
        sample: Vec<f64>,
        before: f64,
        after: f64,
        hint: &'static str,
    },
    Unknown,
}

/// Deterministic, positive sample values: derivations usually assume positive quantities.
fn samples(count: usize) -> Vec<Vec<f64>> {
    let mut state = 0x2545_f491_u64;
    (0..24)
        .map(|_| {
            (0..count)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    0.35 + (state % 10_000) as f64 / 10_000. * 2.6
                })
                .collect()
        })
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-7 * (1. + a.abs().max(b.abs()))
}

fn compare(before: &Expr, after: &Expr, count: usize) -> Comparison {
    let mut points = Vec::new();
    for sample in samples(count) {
        let (a, b) = (before.eval(&sample), after.eval(&sample));
        if a.is_finite() && b.is_finite() {
            points.push((sample, a, b));
        }
    }
    if points.len() < 5 {
        return Comparison::Unknown;
    }
    let Some((sample, a, b)) = points.iter().find(|(_, a, b)| !close(*a, *b)).cloned() else {
        return Comparison::Equal;
    };
    let constant = |values: &mut dyn Iterator<Item = f64>| {
        let values: Vec<f64> = values.collect();
        values
            .iter()
            .all(|v| v.is_finite() && close(*v, values[0]))
            .then(|| values[0])
    };
    let ratio = constant(&mut points.iter().map(|(_, a, b)| b / a));
    let offset = constant(&mut points.iter().map(|(_, a, b)| b - a));
    let hint = if before.variables().is_empty() && after.variables().is_empty() {
        "These two sides aren't equal. Recheck the arithmetic."
    } else if ratio.is_some_and(|r| close(r, -1.)) {
        "Sign slip: this line is the negative of the one before. Check a minus sign."
    } else if ratio.is_some() {
        "A factor changed: this line is a multiple of the one before. Check a coefficient."
    } else if offset.is_some() {
        "A constant changed: this line is shifted from the one before. Check a constant term."
    } else {
        "This doesn't follow from the line before. Recheck the algebra in this step."
    };
    Comparison::Different {
        sample,
        before: a,
        after: b,
        hint,
    }
}

/// Values of the one variable where `f` is zero, within [-60, 60].
fn roots(f: &Expr, variable: usize, count: usize) -> Vec<f64> {
    let at = |x: f64| {
        let mut values = vec![1.; count];
        values[variable] = x;
        f.eval(&values)
    };
    let mut found: Vec<f64> = Vec::new();
    let steps = 4800;
    let (low, high) = (-60., 60.);
    let width = (high - low) / steps as f64;
    let mut previous = (low, at(low));
    for i in 1..=steps {
        let x = low + width * i as f64;
        let y = at(x);
        let (px, py) = previous;
        if py.is_finite() && y.is_finite() {
            let root = if py == 0. {
                Some(px)
            } else if py.signum() != y.signum() {
                let (mut a, mut b) = (px, x);
                for _ in 0..80 {
                    let m = 0.5 * (a + b);
                    if at(a).signum() == at(m).signum() {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                let m = 0.5 * (a + b);
                // A sign change across a pole isn't a root.
                (at(m).abs() < 1e-6 * (1. + py.abs().min(y.abs()))).then_some(m)
            } else {
                None
            };
            if let Some(root) = root
                && !found.iter().any(|r| (r - root).abs() < 1e-6)
            {
                found.push(root);
            }
        }
        previous = (x, y);
    }
    found
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// Position of the block in the run passed to [`check`].
    pub block: usize,
    /// One-based line within the block.
    pub line: usize,
    pub hint: String,
    /// The numbers behind the hint, shown only when asked.
    pub why: String,
}

fn number(value: f64) -> String {
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

fn assignment(symbols: &Symbols, sample: &[f64], used: &[usize]) -> String {
    used.iter()
        .map(|&i| format!("{} = {}", pretty(&symbols.names[i]), number(sample[i])))
        .collect::<Vec<_>>()
        .join(", ")
}

fn pretty(name: &str) -> String {
    name.trim_start_matches('\\').replace(['{', '}'], "")
}

const RELATIONS: [&str; 16] = [
    "<",
    ">",
    "\\le",
    "\\ge",
    "\\leq",
    "\\geq",
    "\\neq",
    "\\ne",
    "\\approx",
    "\\to",
    "\\Rightarrow",
    "\\implies",
    "\\iff",
    "\\Leftrightarrow",
    "\\pm",
    "\\mp",
];

/// Splits a line at top-level `=` signs.
fn sides(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, c) in line.char_indices() {
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            '=' if depth == 0 => {
                parts.push(&line[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&line[start..]);
    parts
}

/// Removes environment markers and trailing `\text{…}` annotations from a line.
fn strip(line: &str) -> String {
    // Alignment markers: "&= 4x" continues the line before.
    let mut line = line.replace('&', "");
    for marker in [
        "aligned",
        "align*",
        "align",
        "gathered",
        "split",
        "equation*",
        "equation",
    ] {
        line = line
            .replace(&format!("\\begin{{{marker}}}"), "")
            .replace(&format!("\\end{{{marker}}}"), "");
    }
    // "(divide by 2)" style remarks after \quad or \text aren't part of the maths.
    for marker in [
        "\\quad",
        "\\qquad",
        "\\text",
        "\\tag",
        "\\label",
        "\\mathrm{(}",
    ] {
        if let Some(index) = line.find(marker)
            && index > 0
        {
            line.truncate(index);
        }
    }
    line
}

/// Checks a run of display equations that follow one another, and returns the first slip in
/// each chain of steps.
pub fn check(blocks: &[&str]) -> Vec<Finding> {
    let mut symbols = Symbols::default();
    let mut findings = Vec::new();
    // The last expression, for `= …` continuation lines.
    let mut last: Option<Expr> = None;
    // The previous condition (equation in one variable) and that variable.
    let mut condition: Option<(Expr, usize)> = None;
    for (block, source) in blocks.iter().enumerate() {
        for (index, raw) in source.split("\\\\").enumerate() {
            let line = strip(raw);
            if line.trim().is_empty() {
                continue;
            }
            let probe = line.replace("\\left", "").replace("\\right", "");
            if RELATIONS.iter().any(|relation| probe.contains(relation))
                || line.contains("\\sum")
                || line.contains("\\int")
            {
                last = None;
                condition = None;
                continue;
            }
            let parts = sides(&line);
            let continuation = parts[0].trim().is_empty();
            let parsed: Result<Vec<Expr>, Unsupported> = parts
                .iter()
                .skip(usize::from(continuation))
                .map(|part| parse(part, Syntax::Latex, &mut symbols))
                .collect();
            let Ok(mut exprs) = parsed else {
                last = None;
                condition = None;
                continue;
            };
            if continuation {
                match last.take() {
                    Some(previous) => exprs.insert(0, previous),
                    None => continue,
                }
            }
            let count = symbols.names.len();
            let report = |findings: &mut Vec<Finding>, hint: &str, why: String| {
                findings.push(Finding {
                    block,
                    line: index + 1,
                    hint: hint.to_owned(),
                    why,
                });
            };
            if exprs.len() == 2 && !continuation {
                // A two-sided line can be an identity or a condition on its variables.
                let (left, right) = (&exprs[0], &exprs[1]);
                match compare(left, right, count) {
                    Comparison::Equal | Comparison::Unknown => condition = None,
                    Comparison::Different {
                        sample,
                        before,
                        after,
                        hint,
                    } => {
                        let difference = Expr::Sub(left.clone().into(), right.clone().into());
                        let used = difference.variables();
                        if used.is_empty() {
                            report(
                                &mut findings,
                                hint,
                                format!(
                                    "The left side is {}, the right side is {}.",
                                    number(before),
                                    number(after)
                                ),
                            );
                            condition = None;
                        } else if let [variable] = used[..] {
                            if let Some((previous, previous_variable)) = &condition
                                && *previous_variable == variable
                            {
                                let solutions = roots(previous, variable, count);
                                let kept = solutions.iter().any(|&x| {
                                    let mut values = sample.clone();
                                    values[variable] = x;
                                    difference.eval(&values).abs() < 1e-6 * (1. + x.abs())
                                });
                                if !solutions.is_empty() && !kept {
                                    let name = pretty(&symbols.names[variable]);
                                    let solution = number(solutions[0]);
                                    report(
                                        &mut findings,
                                        "This line isn't equivalent to the one before. Check what you did to both sides.",
                                        format!(
                                            "The line before holds for {name} = {solution}, but this one doesn't."
                                        ),
                                    );
                                }
                            }
                            condition = Some((difference, variable));
                        } else {
                            condition = None;
                        }
                    }
                }
                last = exprs.pop();
                continue;
            }
            condition = None;
            for pair in exprs.windows(2) {
                if let Comparison::Different {
                    sample,
                    before,
                    after,
                    hint,
                } = compare(&pair[0], &pair[1], count)
                {
                    let mut used = pair[0].variables();
                    for v in pair[1].variables() {
                        if !used.contains(&v) {
                            used.push(v);
                        }
                    }
                    let why = if used.is_empty() {
                        format!(
                            "The line before is {}, this one is {}.",
                            number(before),
                            number(after)
                        )
                    } else {
                        format!(
                            "With {}, the line before is {} but this one is {}.",
                            assignment(&symbols, &sample, &used),
                            number(before),
                            number(after)
                        )
                    };
                    report(&mut findings, hint, why);
                    break;
                }
            }
            last = exprs.pop();
        }
    }
    // One finding per line is enough; later slips usually follow from the first.
    findings.dedup_by(|a, b| a.block == b.block && a.line == b.line);
    findings
}

/// Curves of a ```plot block: `y = …` lines in `x`, and an optional `x from a to b`.
pub struct Plot {
    pub curves: Vec<(String, Expr)>,
    pub variable: usize,
    pub range: (f64, f64),
    pub symbols: Symbols,
}

pub fn plot(source: &str) -> Result<Plot, String> {
    let mut symbols = Symbols::default();
    let variable = symbols.index("x");
    let mut curves = Vec::new();
    let mut range = (-10., 10.);
    for line in source
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if let Some(rest) = line
            .strip_prefix("x from ")
            .or_else(|| line.strip_prefix("x in "))
        {
            let bounds: Vec<f64> = rest
                .split(|c: char| c == ',' || c == '[' || c == ']' || c.is_whitespace())
                .filter(|part| !part.is_empty() && *part != "to")
                .filter_map(|part| {
                    let mut scratch = Symbols::default();
                    parse(part, Syntax::Plain, &mut scratch)
                        .ok()
                        .map(|expr| expr.eval(&[]))
                })
                .collect();
            match bounds[..] {
                [low, high] if low < high => range = (low, high),
                _ => return Err(format!("Couldn't read the range in \"{line}\"")),
            }
            continue;
        }
        let formula = line
            .split_once('=')
            .map_or(line, |(_, formula)| formula)
            .trim();
        let expr = parse(formula, Syntax::Plain, &mut symbols)
            .map_err(|_| format!("Couldn't read \"{formula}\""))?;
        curves.push((formula.to_owned(), expr));
    }
    if curves.is_empty() {
        return Err("Add a curve such as y = sin(x)".into());
    }
    if let Some(extra) = symbols.names.iter().find(|name| *name != "x") {
        return Err(format!("Only x can vary; \"{extra}\" has no value"));
    }
    Ok(Plot {
        curves,
        variable,
        range,
        symbols,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(source: &str, syntax: Syntax, x: f64) -> f64 {
        let mut symbols = Symbols::default();
        let expr = parse(source, syntax, &mut symbols).unwrap();
        let mut values = vec![x; symbols.names.len().max(1)];
        if let Some(i) = symbols.names.iter().position(|n| n == "x") {
            values[i] = x;
        }
        expr.eval(&values)
    }

    #[test]
    fn parses_latex_and_plain_expressions() {
        assert!(close(value("\\frac{1}{2}x^2 + 3x", Syntax::Latex, 2.), 8.));
        assert!(close(
            value("2\\sin^2 x + 2\\cos^2 x", Syntax::Latex, 0.7),
            2.
        ));
        assert!(close(value("x^23", Syntax::Latex, 2.), 12.));
        assert!(close(value("\\sqrt[3]{x}", Syntax::Latex, 8.), 2.));
        assert!(close(
            value("e^{x} \\cdot \\left(1 + x\\right)", Syntax::Latex, 0.),
            1.
        ));
        assert!(close(value("|x - 5| + 3!", Syntax::Latex, 2.), 9.));
        assert!(close(value("5*(1 - exp(-x/2))", Syntax::Plain, 0.), 0.));
        assert!(close(
            value("sqrt(x)**3 + pi", Syntax::Plain, 4.),
            8. + std::f64::consts::PI
        ));
        assert!(parse("\\int_0^1 x\\,dx", Syntax::Latex, &mut Symbols::default()).is_err());
    }

    #[test]
    fn correct_derivations_stay_silent() {
        let aligned = "\\begin{aligned}(x+1)^2 - (x-1)^2 &= x^2 + 2x + 1 - (x^2 - 2x + 1) \\\\ &= 4x\\end{aligned}";
        assert!(check(&[aligned]).is_empty());
        let slip = "\\begin{aligned}(x+1)^2 - (x-1)^2 &= x^2 + 2x + 1 - (x^2 - 2x + 1) \\\\ &= 4x \\\\ &= 2(2x+1)\\end{aligned}";
        assert_eq!(check(&[slip]).len(), 1);
        assert!(check(&["2t + 3 = 7", "2t = 4", "t = 2"]).is_empty());
        assert!(check(&["x^2 - 4 = 0", "(x-2)(x+2) = 0", "x = 2"]).is_empty());
        assert!(check(&["V_{th} = I_{sc} \\cdot R_{th}"]).is_empty());
        assert!(check(&["\\sum_k I_k = 0"]).is_empty());
        assert!(check(&["\\sin^2\\theta + \\cos^2\\theta = 1"]).is_empty());
    }

    #[test]
    fn slips_are_found_with_a_hint_and_the_numbers_behind_it() {
        let found = check(&["(x+1)^2 - (x-1)^2 \\\\ = 4x \\\\ = 2(2x+1)"]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 3);
        assert!(found[0].hint.starts_with("A constant changed"));
        assert!(found[0].why.starts_with("With x = "));

        let found = check(&["2t + 3 = 7", "2t = 4", "t = 3"]);
        assert_eq!((found.len(), found[0].block), (1, 2));
        assert_eq!(
            found[0].why,
            "The line before holds for t = 2, but this one doesn't."
        );

        let brackets = check(&["a - (b - c) \\\\ = a - b - c"]);
        assert!(brackets[0].hint.starts_with("This doesn't"));
        assert!(check(&["3 \\cdot 4 = 13"])[0].hint.contains("arithmetic"));
        assert!(
            check(&["x(x - 2) \\\\ = x^2 + 2x"])[0]
                .hint
                .starts_with("This doesn't")
        );
        assert!(
            check(&["\\frac{6x}{3} \\\\ = -2x"])[0]
                .hint
                .starts_with("Sign slip")
        );
        assert!(
            check(&["\\left(x+1\\right)^2 \\\\ = x^2 + 1"])[0]
                .hint
                .starts_with("This doesn't")
        );
        // On its own, a two-sided line may be an equation to solve, not a claimed identity.
        assert!(check(&["x(x - 2) = x^2 + 2x"]).is_empty());
    }

    #[test]
    fn plots_read_curves_and_ranges() {
        let plot = plot("y = 5*(1 - exp(-x/2))\nx from 0 to 10").unwrap();
        assert_eq!(plot.range, (0., 10.));
        assert_eq!(plot.curves.len(), 1);
        assert!(super::plot("y = a*x").is_err());
    }
}
