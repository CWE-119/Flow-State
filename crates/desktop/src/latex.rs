//! LaTeX authoring helpers: the template gallery and locating equations in Markdown source.
use std::ops::Range;

pub struct Template {
    pub group: &'static str,
    pub name: &'static str,
    pub source: &'static str,
}

const fn t(group: &'static str, name: &'static str, source: &'static str) -> Template {
    Template {
        group,
        name,
        source,
    }
}

/// The web editor's templates, in its order, followed by structures it lacks.
/// Every entry uses only KaTeX core commands so notes stay portable.
pub const TEMPLATES: &[Template] = &[
    t("Basic math", "Fraction", r"\frac{a}{b}"),
    t("Basic math", "Square root", r"\sqrt{x}"),
    t("Basic math", "Nth root", r"\sqrt[n]{x}"),
    t("Basic math", "Power", r"x^{n}"),
    t("Basic math", "Subscript", r"x_{i}"),
    t("Calculus", "Integral", r"\int_{a}^{b} f(x) \, dx"),
    t("Calculus", "Double integral", r"\iint_{D} f(x,y) \, dA"),
    t("Calculus", "Summation", r"\sum_{i=1}^{n} x_i"),
    t("Calculus", "Product", r"\prod_{i=1}^{n} x_i"),
    t("Calculus", "Limit", r"\lim_{x \to \infty} f(x)"),
    t("Calculus", "Derivative", r"\frac{d}{dx} f(x)"),
    t("Calculus", "Partial", r"\frac{\partial f}{\partial x}"),
    t("Calculus", "Gradient", r"\nabla f"),
    t(
        "Calculus",
        "Contour integral",
        r"\oint_{C} \mathbf{F} \cdot d\mathbf{r}",
    ),
    t("Greek letters", "Alpha", r"\alpha"),
    t("Greek letters", "Beta", r"\beta"),
    t("Greek letters", "Gamma", r"\gamma"),
    t("Greek letters", "Delta", r"\delta"),
    t("Greek letters", "Epsilon", r"\epsilon"),
    t("Greek letters", "Theta", r"\theta"),
    t("Greek letters", "Lambda", r"\lambda"),
    t("Greek letters", "Pi", r"\pi"),
    t("Greek letters", "Sigma (lower)", r"\sigma"),
    t("Greek letters", "Phi", r"\phi"),
    t("Greek letters", "Omega", r"\omega"),
    t(
        "Matrices",
        "2×2 matrix",
        r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
    ),
    t(
        "Matrices",
        "3×3 matrix",
        r"\begin{pmatrix} a & b & c \\ d & e & f \\ g & h & i \end{pmatrix}",
    ),
    t(
        "Matrices",
        "Determinant",
        r"\begin{vmatrix} a & b \\ c & d \end{vmatrix}",
    ),
    t(
        "Matrices",
        "Bracket matrix",
        r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}",
    ),
    t(
        "Structures",
        "Piecewise",
        r"f(x) = \begin{cases} a & x \geq 0 \\ b & x < 0 \end{cases}",
    ),
    t(
        "Structures",
        "Aligned equations",
        r"\begin{aligned} y &= a + b \\ &= c \end{aligned}",
    ),
    t("Structures", "Text", r"\text{text}"),
    t("Structures", "Boxed result", r"\boxed{x}"),
    t("Notation", "Vector", r"\vec{v}"),
    t("Notation", "Hat", r"\hat{x}"),
    t("Notation", "Bold", r"\mathbf{F}"),
    t("Notation", "Number set", r"\mathbb{R}"),
    t("Notation", "Absolute value", r"\left| x \right|"),
    t("Notation", "Norm", r"\lVert x \rVert"),
    t("Relations & operators", "Not equal", r"\neq"),
    t("Relations & operators", "Approximately", r"\approx"),
    t("Relations & operators", "Less or equal", r"\leq"),
    t("Relations & operators", "Greater or equal", r"\geq"),
    t("Relations & operators", "Plus minus", r"\pm"),
    t("Relations & operators", "Times", r"\times"),
    t("Relations & operators", "Divide", r"\div"),
    t("Relations & operators", "Infinity", r"\infty"),
    t("Sets", "Element of", r"\in"),
    t("Sets", "Not element", r"\notin"),
    t("Sets", "Subset", r"\subset"),
    t("Sets", "Union", r"\cup"),
    t("Sets", "Intersection", r"\cap"),
    t("Sets", "Empty set", r"\emptyset"),
    t("Arrows", "Right arrow", r"\rightarrow"),
    t("Arrows", "Left arrow", r"\leftarrow"),
    t("Arrows", "Double arrow", r"\Leftrightarrow"),
    t("Arrows", "Implies", r"\Rightarrow"),
    t(
        "Common formulas",
        "Quadratic formula",
        r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
    ),
    t("Common formulas", "Euler's identity", r"e^{i\pi} + 1 = 0"),
    t("Common formulas", "Pythagorean", r"a^2 + b^2 = c^2"),
    t(
        "Common formulas",
        "Binomial",
        r"\binom{n}{k} = \frac{n!}{k!(n-k)!}",
    ),
];

impl Template {
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || [self.name, self.group, self.source]
                .iter()
                .any(|field| field.to_lowercase().contains(&query))
    }
}

/// The first short argument of `source`, in characters, so it can be typed over.
pub fn placeholder(source: &str) -> Option<Range<usize>> {
    let chars: Vec<char> = source.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '{' {
            let before: String = chars[..index].iter().collect();
            let close = chars[index..].iter().position(|&c| c == '}')? + index;
            let inner = &chars[index + 1..close];
            if !before.ends_with(r"\begin") && !before.ends_with(r"\end") {
                return (!inner.is_empty()
                    && inner.len() <= 8
                    && inner.iter().all(|c| c.is_alphanumeric()))
                .then_some(index + 1..close);
            }
            index = close;
        }
        index += 1;
    }
    None
}

/// An equation in Markdown source, in character offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// The LaTeX between the delimiters.
    pub inner: Range<usize>,
    /// The span including delimiters. An unclosed block ends at its paragraph.
    pub outer: Range<usize>,
    pub display: bool,
}

/// Finds `$…$` and `$$…$$` equations, skipping code and escaped dollars.
pub fn spans(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut spans = Vec::new();
    let mut fence: Option<char> = None;
    let mut display: Option<usize> = None;
    let mut inline: Option<usize> = None;
    let mut code = false;
    let mut index = 0;
    let mut line_start = true;
    while index < chars.len() {
        if line_start && display.is_none() {
            line_start = false;
            let end = chars[index..]
                .iter()
                .position(|&c| c == '\n')
                .map_or(chars.len(), |offset| index + offset);
            let line: String = chars[index..end].iter().collect();
            let marker = line.trim_start();
            let opens = ["```", "~~~"]
                .into_iter()
                .find(|fence| marker.starts_with(fence));
            if let Some(open) = opens
                && fence.is_none_or(|active| open.starts_with(active))
            {
                fence = if fence.is_some() {
                    None
                } else {
                    open.chars().next()
                };
                index = end;
                continue;
            }
            if fence.is_some() {
                index = end;
                continue;
            }
        }
        let c = chars[index];
        match c {
            '\n' => {
                inline = None;
                code = false;
                line_start = true;
                // A blank line ends an unclosed block, as in Markdown.
                if let Some(start) = display
                    && chars.get(index + 1) == Some(&'\n')
                {
                    spans.push(Span {
                        inner: start..index,
                        outer: start - 2..index,
                        display: true,
                    });
                    display = None;
                }
            }
            '\\' => index += 1,
            '`' if display.is_none() && inline.is_none() => code = !code,
            '$' if !code => {
                if chars.get(index + 1) == Some(&'$') {
                    if let Some(start) = display.take() {
                        spans.push(Span {
                            inner: start..index,
                            outer: start - 2..index + 2,
                            display: true,
                        });
                    } else if inline.is_none() {
                        display = Some(index + 2);
                    }
                    index += 1;
                } else if display.is_none() {
                    match inline {
                        Some(start)
                            if index > start
                                && !chars[index - 1].is_whitespace()
                                && !chars.get(index + 1).is_some_and(char::is_ascii_digit) =>
                        {
                            spans.push(Span {
                                inner: start..index,
                                outer: start - 1..index + 1,
                                display: false,
                            });
                            inline = None;
                        }
                        Some(_) => {}
                        None if chars
                            .get(index + 1)
                            .is_some_and(|next| !next.is_whitespace()) =>
                        {
                            inline = Some(index + 1);
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        index += 1;
    }
    if let Some(start) = display {
        spans.push(Span {
            inner: start..chars.len(),
            outer: start - 2..chars.len(),
            display: true,
        });
    }
    spans
}

/// The equation containing the character `cursor`, with its trimmed source.
pub fn math_at(text: &str, cursor: usize) -> Option<(Span, String)> {
    let span = spans(text)
        .into_iter()
        .find(|span| span.inner.start <= cursor && cursor <= span.inner.end)?;
    let source: String = text
        .chars()
        .skip(span.inner.start)
        .take(span.inner.len())
        .collect();
    let source = source.trim().to_owned();
    (!source.is_empty()).then_some((span, source))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, marker: &str) -> Option<(bool, String)> {
        let cursor = text[..text.find(marker).unwrap()].chars().count();
        math_at(text, cursor).map(|(span, source)| (span.display, source))
    }

    #[test]
    fn finds_the_equation_under_the_cursor() {
        let text = "Let $x^2 + y$ be small and $$\n\\frac{a}{b}\n$$ done.";
        assert_eq!(at(text, "+ y"), Some((false, "x^2 + y".into())));
        assert_eq!(at(text, "{a}"), Some((true, r"\frac{a}{b}".into())));
        assert_eq!(at(text, "small"), None);
        assert_eq!(at(text, "done"), None);
    }

    #[test]
    fn ignores_code_escaped_dollars_and_prices() {
        assert_eq!(at("Costs \\$5 and `$x$` here", "x$`"), None);
        assert_eq!(at("```\n$x$\n```\nafter", "x$"), None);
        assert_eq!(at("Pay $5 and $10 today", "and"), None);
        assert_eq!(
            at("```\ncode\n```\nthen $y$", "y$"),
            Some((false, "y".into()))
        );
    }

    #[test]
    fn an_unclosed_block_is_previewed_until_the_paragraph_ends() {
        let text = "$$\n\\sqrt{2}\n\nNext paragraph";
        assert_eq!(at(text, "{2}"), Some((true, r"\sqrt{2}".into())));
        assert_eq!(at(text, "Next"), None);
    }

    #[test]
    fn placeholders_select_the_first_short_argument() {
        let pick = |source: &str| {
            placeholder(source).map(|range| {
                source
                    .chars()
                    .skip(range.start)
                    .take(range.len())
                    .collect::<String>()
            })
        };
        assert_eq!(pick(r"\frac{a}{b}").as_deref(), Some("a"));
        assert_eq!(pick(r"\sqrt[n]{x}").as_deref(), Some("x"));
        assert_eq!(pick(r"\text{text}").as_deref(), Some("text"));
        assert_eq!(pick(r"\begin{pmatrix} a \end{pmatrix}"), None);
        assert_eq!(pick(r"x = \frac{-b \pm \sqrt{b^2}}{2a}"), None);
        assert_eq!(pick(r"\alpha"), None);
    }

    #[test]
    fn templates_cover_the_web_gallery_and_search_by_name_or_command() {
        assert!(TEMPLATES.len() >= 49);
        let fraction = TEMPLATES.iter().find(|t| t.name == "Fraction").unwrap();
        assert!(fraction.matches("frac") && fraction.matches("basic") && fraction.matches(""));
        assert!(!fraction.matches("matrix"));
    }
}
