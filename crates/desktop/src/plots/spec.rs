//! What a ```plot block asks for. One item per line:
//!
//! ```plot
//! a = 2 from 0 to 5            # a slider
//! y = a*sin(x)                 # a curve
//! y < x^2/4                    # a shaded region
//! derivative of a*sin(x)
//! integral of x^2/4 from 0 to a
//! tangent to a*sin(x) at 1
//! (2cos(t), sin(t))            # parametric in t
//! r = 1 + cos(theta)           # polar
//! (1, 2) A                     # a labelled point
//! field (-y, x)                # arrows
//! z = sin(x)*cos(y)            # a 3D surface
//! x from -6 to 6               # ranges for x, y, t and theta
//! ```
use crate::checker::{self, Expr, Symbols, Syntax};

pub struct Param {
    pub name: String,
    pub index: usize,
    pub value: f64,
    pub low: f64,
    pub high: f64,
}

pub enum Item {
    /// y = f(x).
    Curve {
        label: String,
        f: Expr,
    },
    /// f′(x), worked out numerically.
    Derivative {
        label: String,
        f: Expr,
    },
    /// Where y is below (or above) f(x).
    Region {
        label: String,
        f: Expr,
        above: bool,
    },
    /// (x(t), y(t)).
    Parametric {
        label: String,
        x: Expr,
        y: Expr,
    },
    /// r = f(θ).
    Polar {
        label: String,
        r: Expr,
    },
    Point {
        label: String,
        x: Expr,
        y: Expr,
    },
    /// The signed area under f from `from` to `to`.
    Area {
        label: String,
        f: Expr,
        from: Expr,
        to: Expr,
    },
    /// The tangent line to f at x = `at`.
    Tangent {
        label: String,
        f: Expr,
        at: Expr,
    },
    /// Arrows of (p(x, y), q(x, y)).
    Field {
        label: String,
        p: Expr,
        q: Expr,
    },
    /// z = f(x, y).
    Surface {
        label: String,
        f: Expr,
    },
}

impl Item {
    pub fn label(&self) -> &str {
        match self {
            Item::Curve { label, .. }
            | Item::Derivative { label, .. }
            | Item::Region { label, .. }
            | Item::Parametric { label, .. }
            | Item::Polar { label, .. }
            | Item::Point { label, .. }
            | Item::Area { label, .. }
            | Item::Tangent { label, .. }
            | Item::Field { label, .. }
            | Item::Surface { label, .. } => label,
        }
    }

    /// Items drawn as y over x, which set the x range.
    pub fn over_x(&self) -> bool {
        matches!(
            self,
            Item::Curve { .. }
                | Item::Derivative { .. }
                | Item::Region { .. }
                | Item::Area { .. }
                | Item::Tangent { .. }
        )
    }
}

pub struct Figure {
    pub items: Vec<Item>,
    pub params: Vec<Param>,
    pub symbols: Symbols,
    pub x: usize,
    pub y: usize,
    pub t: usize,
    pub theta: usize,
    pub x_range: (f64, f64),
    /// The block set the x range itself.
    pub x_given: bool,
    pub y_range: Option<(f64, f64)>,
    pub t_range: (f64, f64),
    pub theta_range: (f64, f64),
}

impl Figure {
    pub fn is_3d(&self) -> bool {
        self.items
            .iter()
            .any(|item| matches!(item, Item::Surface { .. }))
    }

    /// Variable values with every parameter set from `values` (in `params` order).
    pub fn values(&self, values: &[f64]) -> Vec<f64> {
        let mut all = vec![0.; self.symbols.names.len()];
        for (param, value) in self.params.iter().zip(values) {
            all[param.index] = *value;
        }
        all
    }
}

/// Spellings people type, as the expression parser reads them.
fn normalize(text: &str) -> String {
    let mut text = text.trim().to_owned();
    for (from, to) in [
        ("θ", "theta"),
        ("π", "pi"),
        ("√", "sqrt"),
        ("·", "*"),
        ("×", "*"),
        ("−", "-"),
        ("²", "^2"),
        ("³", "^3"),
    ] {
        text = text.replace(from, to);
    }
    text
}

/// A number written as an expression without variables, such as `2pi` or `-3/2`.
fn constant(text: &str) -> Option<f64> {
    let mut symbols = Symbols::default();
    let expr = checker::parse(&normalize(text), Syntax::Plain, &mut symbols).ok()?;
    symbols
        .names
        .is_empty()
        .then(|| expr.eval(&[]))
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

/// Splits `a, b` at its top-level comma.
fn pair(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => return Some((&text[..at], &text[at + 1..])),
            _ => {}
        }
    }
    None
}

/// The text inside a leading `( … )` and whatever follows it.
fn parenthesized(text: &str) -> Option<(&str, &str)> {
    // Check the opening byte before slicing. Partial input can start with Unicode.
    text.strip_prefix('(')?;
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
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

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Where the parameter line `a = 1 from 0 to 5` keeps its value and its range.
fn param(rest: &str) -> Option<(f64, Option<(f64, f64)>)> {
    for separator in [" from ", " in ", "["] {
        if let Some((value, range)) = rest.split_once(separator) {
            let range = if separator == "[" {
                format!("[{range}")
            } else {
                range.to_owned()
            };
            return Some((constant(value)?, Some(bounds(&range)?)));
        }
    }
    Some((constant(rest)?, None))
}

pub fn parse(source: &str) -> Result<Figure, String> {
    let mut symbols = Symbols::default();
    let (x, y, t, theta) = (
        symbols.index("x"),
        symbols.index("y"),
        symbols.index("t"),
        symbols.index("theta"),
    );
    let mut items = Vec::new();
    let mut params: Vec<Param> = Vec::new();
    let mut x_range = None;
    let mut y_range = None;
    let mut t_range = (0., std::f64::consts::TAU);
    let mut theta_range = (0., std::f64::consts::TAU);
    for raw in source.lines() {
        let line = normalize(raw.split(" #").next().unwrap_or_default());
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let mut expr = |text: &str| {
            checker::parse(&normalize(text), Syntax::Plain, &mut symbols)
                .map_err(|_| format!("Couldn't read \"{}\"", text.trim()))
        };
        let unreadable = || format!("Couldn't read \"{line}\"");
        // Ranges.
        if let Some((variable, rest)) = line.split_once(' ')
            && let Some(rest) = rest
                .trim()
                .strip_prefix("from ")
                .or_else(|| rest.trim().strip_prefix("in "))
            && matches!(variable, "x" | "y" | "t" | "theta")
        {
            let range =
                bounds(rest).ok_or_else(|| format!("Couldn't read the range in \"{line}\""))?;
            match variable {
                "x" => x_range = Some(range),
                "y" => y_range = Some(range),
                "t" => t_range = range,
                _ => theta_range = range,
            }
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("integral of ")
            .or_else(|| line.strip_prefix("area under "))
        {
            let (f, limits) = rest.rsplit_once(" from ").ok_or_else(unreadable)?;
            let (from, to) = limits.split_once(" to ").ok_or_else(unreadable)?;
            items.push(Item::Area {
                label: format!("∫ {} dx from {} to {}", f.trim(), from.trim(), to.trim()),
                f: expr(f)?,
                from: expr(from)?,
                to: expr(to)?,
            });
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("tangent to ")
            .or_else(|| line.strip_prefix("tangent of "))
        {
            let (f, at) = rest.rsplit_once(" at ").ok_or_else(unreadable)?;
            let at = at.trim();
            let at = at
                .strip_prefix('x')
                .and_then(|s| s.trim_start().strip_prefix('='))
                .unwrap_or(at)
                .trim();
            items.push(Item::Tangent {
                label: format!("tangent to {} at x = {at}", f.trim()),
                f: expr(f)?,
                at: expr(at)?,
            });
            continue;
        }
        if let Some(f) = line
            .strip_prefix("derivative of ")
            .or_else(|| line.strip_prefix("d/dx "))
        {
            items.push(Item::Derivative {
                label: format!("d/dx ({})", f.trim()),
                f: expr(f)?,
            });
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("vector field ")
            .or_else(|| line.strip_prefix("field "))
        {
            let (inside, suffix) = parenthesized(rest.trim()).ok_or_else(unreadable)?;
            if !suffix.is_empty() {
                return Err(unreadable());
            }
            let (p, q) = pair(inside).ok_or_else(unreadable)?;
            items.push(Item::Field {
                label: format!("field ({}, {})", p.trim(), q.trim()),
                p: expr(p)?,
                q: expr(q)?,
            });
            continue;
        }
        // A leading group such as (x+1)^2 is a curve unless it contains a
        // top-level comma separating two coordinates.
        if let Some((inside, name)) = parenthesized(line)
            && let Some((first, second)) = pair(inside)
        {
            let (ex, ey) = (expr(first)?, expr(second)?);
            let uses_t = mentions(&ex, t) || mentions(&ey, t);
            items.push(if uses_t {
                Item::Parametric {
                    label: format!("({}, {})", first.trim(), second.trim()),
                    x: ex,
                    y: ey,
                }
            } else {
                Item::Point {
                    label: if name.is_empty() {
                        format!("({}, {})", first.trim(), second.trim())
                    } else {
                        name.to_owned()
                    },
                    x: ex,
                    y: ey,
                }
            });
            continue;
        }
        // y < f(x), y >= f(x) …
        if let Some(rest) = line.strip_prefix('y')
            && let Some((above, f)) = [("<=", false), (">=", true), ("<", false), (">", true)]
                .iter()
                .find_map(|(sign, above)| rest.trim_start().strip_prefix(sign).map(|f| (*above, f)))
        {
            items.push(Item::Region {
                label: line.to_owned(),
                f: expr(f)?,
                above,
            });
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            // A bare formula is a curve in x, as before sliders existed.
            items.push(Item::Curve {
                label: format!("y = {line}"),
                f: expr(line)?,
            });
            continue;
        };
        let left = left.trim();
        let function = left
            .split_once('(')
            .filter(|(name, _)| is_name(name.trim()))
            .map(|(_, arguments)| arguments.trim_end_matches(')').replace(' ', ""));
        match (left, function.as_deref()) {
            ("y", _) | (_, Some("x")) => items.push(Item::Curve {
                label: format!("{left} = {}", right.trim()),
                f: expr(right)?,
            }),
            ("r", _) | (_, Some("theta")) => items.push(Item::Polar {
                label: format!("r = {}", right.trim()),
                r: expr(right)?,
            }),
            ("z", _) | (_, Some("x,y")) => items.push(Item::Surface {
                label: format!("z = {}", right.trim()),
                f: expr(right)?,
            }),
            (name, None) if is_name(name) && !matches!(name, "x" | "t" | "theta") => {
                let (value, range) = param(right).ok_or_else(|| {
                    format!("Give {name} a number, such as \"{name} = 1 from 0 to 5\"")
                })?;
                let (low, high) = range.unwrap_or((value.min(-10.), value.max(10.)));
                let index = symbols.index(name);
                params.retain(|param| param.name != name);
                params.push(Param {
                    name: name.to_owned(),
                    index,
                    value: value.clamp(low, high),
                    low,
                    high,
                });
            }
            _ => return Err(unreadable()),
        }
    }
    if items.is_empty() {
        return Err("Add a curve such as y = sin(x)".into());
    }
    let known = [x, y, t, theta];
    if let Some(name) = symbols.names.iter().enumerate().find_map(|(index, name)| {
        (!known.contains(&index) && !params.iter().any(|param| param.index == index))
            .then_some(name)
    }) {
        return Err(format!(
            "\"{name}\" has no value. Add a line such as \"{name} = 1 from 0 to 5\" for a slider"
        ));
    }
    let surface = items
        .iter()
        .any(|item| matches!(item, Item::Surface { .. }));
    if surface
        && items
            .iter()
            .any(|item| !matches!(item, Item::Surface { .. }))
    {
        return Err("Put 2D graphs and 3D surfaces in separate plot blocks.".into());
    }
    // A coordinate outside its own plot type would otherwise silently read zero
    // or a leftover sample from a different curve.
    let check = |expr: &Expr, axes: &[usize]| {
        if let Some(i) = expr
            .variables()
            .iter()
            .find(|i| known.contains(i) && !axes.contains(i))
        {
            return Err(format!(
                "{} cannot vary here. Check this expression or use a slider.",
                symbols.names[*i]
            ));
        }
        Ok(())
    };
    for item in &items {
        match item {
            Item::Curve { f, .. } | Item::Derivative { f, .. } | Item::Region { f, .. } => {
                check(f, &[x])?
            }
            Item::Tangent { f, at, .. } => {
                check(f, &[x])?;
                check(at, &[])?;
            }
            Item::Area { f, from, to, .. } => {
                check(f, &[x])?;
                check(from, &[])?;
                check(to, &[])?;
            }
            Item::Point { x, y, .. } => {
                check(x, &[])?;
                check(y, &[])?;
            }
            Item::Parametric { x, y, .. } => {
                check(x, &[t])?;
                check(y, &[t])?;
            }
            Item::Field { p, q, .. } => {
                check(p, &[x, y])?;
                check(q, &[x, y])?;
            }
            Item::Polar { r, .. } => check(r, &[theta])?,
            Item::Surface { f, .. } => check(f, &[x, y])?,
        }
    }
    Ok(Figure {
        items,
        params,
        symbols,
        x,
        y,
        t,
        theta,
        x_given: x_range.is_some(),
        x_range: x_range.unwrap_or(if surface { (-5., 5.) } else { (-10., 10.) }),
        y_range: y_range.or(surface.then_some((-5., 5.))),
        t_range,
        theta_range,
    })
}

/// Whether `expr` uses variable `index`.
pub fn mentions(expr: &Expr, index: usize) -> bool {
    match expr {
        Expr::Num(_) => false,
        Expr::Var(var) => *var == index,
        Expr::Neg(a) | Expr::Call(_, a) | Expr::Factorial(a) => mentions(a, index),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
            mentions(a, index) || mentions(b, index)
        }
    }
}

/// f′(x) by a central difference.
pub fn slope(f: &Expr, values: &mut [f64], x: usize, at: f64) -> f64 {
    let h = 1e-4 * at.abs().max(1.);
    values[x] = at + h;
    let high = f.eval(values);
    values[x] = at - h;
    let low = f.eval(values);
    values[x] = at;
    (high - low) / (2. * h)
}

/// ∫ f dx from `from` to `to`, by Simpson's rule.
pub fn integral(f: &Expr, values: &mut [f64], x: usize, from: f64, to: f64) -> f64 {
    let steps = 400;
    let h = (to - from) / steps as f64;
    let mut sum = 0.;
    for i in 0..=steps {
        values[x] = from + h * i as f64;
        let weight = if i == 0 || i == steps {
            1.
        } else if i % 2 == 1 {
            4.
        } else {
            2.
        };
        sum += weight * f.eval(values);
    }
    sum * h / 3.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_line_is_read() {
        let figure = parse(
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
        )
        .unwrap();
        assert_eq!(figure.items.len(), 11);
        assert_eq!(figure.params.len(), 2);
        assert_eq!(figure.params[0].name, "a");
        assert_eq!((figure.params[0].low, figure.params[0].high), (0., 5.));
        assert_eq!((figure.params[1].low, figure.params[1].high), (-10., 10.));
        assert!((figure.x_range.1 - std::f64::consts::TAU).abs() < 1e-12);
        assert!((figure.t_range.1 - std::f64::consts::PI).abs() < 1e-12);
        assert!(matches!(figure.items[9], Item::Point { ref label, .. } if label == "A"));
        assert!(matches!(figure.items[7], Item::Parametric { .. }));
        assert!(!figure.is_3d());
        let mut values = figure.values(&[2., 3.]);
        let Item::Area { f, from, to, .. } = &figure.items[5] else {
            panic!("area expected")
        };
        let (from, to) = (from.eval(&values), to.eval(&values));
        let area = integral(f, &mut values, figure.x, from, to);
        assert!((area - 8. / 3.).abs() < 1e-9);
        let Item::Derivative { f, .. } = &figure.items[4] else {
            panic!("derivative expected")
        };
        assert!((slope(f, &mut values, figure.x, 2.) - 12.).abs() < 1e-6);
    }

    #[test]
    fn plots_written_before_sliders_still_read() {
        let figure = parse("y = 5*(1 - exp(-x/2))\nx from 0 to 10").unwrap();
        assert_eq!(figure.x_range, (0., 10.));
        assert_eq!(figure.items.len(), 1);
    }

    #[test]
    fn grouped_curves_are_distinct_from_coordinates() {
        let figure = parse("(x+1)^2\n((x-1)/(x+1))\n((1+2), 4) A\nx in [-3 5]").unwrap();
        assert_eq!(figure.x_range, (-3., 5.));
        let [
            Item::Curve { f, .. },
            Item::Curve { .. },
            Item::Point { label, .. },
        ] = figure.items.as_slice()
        else {
            panic!("expected two curves and a labeled point")
        };
        assert_eq!(f.eval(&figure.values(&[])), 1.);
        assert_eq!(label, "A");
        assert!(parse("(x+1").is_err());
    }

    #[test]
    fn slider_names_with_digits_and_underscores_bind_to_curves() {
        let figure = parse("v_0 = 2\na1 = 3\ny = v_0 + a1*x").unwrap();
        let Item::Curve { f, .. } = &figure.items[0] else {
            panic!("expected a curve")
        };
        let mut values = figure.values(&[2., 3.]);
        values[figure.x] = 4.;
        assert_eq!(f.eval(&values), 14.);
    }

    #[test]
    fn surfaces_ranges_and_mistakes() {
        let figure = parse("z = sin(x)*cos(y)").unwrap();
        assert!(figure.is_3d());
        assert_eq!(figure.x_range, (-5., 5.));
        assert_eq!(figure.y_range, Some((-5., 5.)));
        assert!(
            parse("y = k*x")
                .err()
                .unwrap()
                .contains("\"k\" has no value")
        );
        assert!(parse("x from 3 to 1\ny = x").is_err());
        assert!(parse("# nothing").is_err());
        assert_eq!(parse("a = 1 [0:2]\ny = a").unwrap().params[0].high, 2.);
        assert_eq!(parse("a = 1 in [0, 4]\ny = a").unwrap().params[0].high, 4.);
    }

    #[test]
    fn partial_input_does_not_panic_or_plot_undefined_coordinates() {
        for invalid in [
            "field 形(x,y)",
            "field (-y,x) broken",
            "y = t+1",
            "z=x*y\ny=x",
            "tangent to x at y",
            "r=t",
        ] {
            assert!(parse(invalid).is_err(), "{invalid}");
        }
        assert!(parse("a=2\ntangent to x^2 at x=a").is_ok());
        assert_eq!(
            parse("y=x\nx from -sqrt(4) to sqrt(9)").unwrap().x_range,
            (-2., 3.)
        );
    }
}
