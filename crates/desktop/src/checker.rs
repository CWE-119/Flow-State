//! Offline checking of typed derivations.
//!
//! A derivation is a run of display equations. Each `=` claims two expressions are equal,
//! so the checker samples the variables and compares both sides numerically. A line such as
//! `2t + 3 = 7` isn't an identity but a condition; the next condition in the same variable
//! has to keep at least one of its solutions. Like a tutor, a finding names the kind of slip
//! and keeps the numbers behind a "why" for when the student wants them.

use crate::formula::{Expr, Symbols, Syntax, Trouble, parse};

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
            let parsed: Result<Vec<Expr>, Trouble> = parts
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
    fn deeply_nested_and_long_expressions_are_unsupported() {
        for source in [
            format!("{}x{}", "(".repeat(1_000), ")".repeat(1_000)),
            format!("{}x", "-".repeat(1_000)),
            format!("x^{}2", "-".repeat(1_000)),
            format!("x{}", "!".repeat(1_000)),
            format!("x{}", "+x".repeat(1_000)),
        ] {
            assert!(parse(&source, Syntax::Plain, &mut Symbols::default()).is_err());
        }
        let latex = format!("{}x{}", "{".repeat(1_000), "}".repeat(1_000));
        assert!(parse(&latex, Syntax::Latex, &mut Symbols::default()).is_err());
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
        assert!(close(value("\\int_0^1 x\\,dx", Syntax::Latex, 0.), 0.5));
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
}
