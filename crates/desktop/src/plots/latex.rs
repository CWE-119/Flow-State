//! Reads the equations of a note as graphs: which letters can vary, what the note says about
//! the others, and which lines of a plot block draw it all.

use super::spec;
use crate::formula::{
    Expr, Func, Func2, Function, GREEK, Kind, Symbols, Syntax, Token, calculus,
    closing_differential, environment_end, number, parse_tokens, split, tokens,
};
use std::{collections::HashMap, ops::Range};

/// Environments that only arrange equations.
const WRAPPERS: [&str; 13] = [
    "aligned",
    "align",
    "alignedat",
    "alignat",
    "gather",
    "gathered",
    "split",
    "eqnarray",
    "equation",
    "multline",
    "flalign",
    "cases",
    "array",
];

const MATRICES: [&str; 6] = [
    "pmatrix",
    "bmatrix",
    "Bmatrix",
    "matrix",
    "smallmatrix",
    "array",
];

/// Words between two statements of one line.
const JOINTS: [&str; 24] = [
    "and", "or", "where", "with", "for", "if", "when", "while", "so", "thus", "hence", "then",
    "und", "oder", "wobei", "mit", "für", "falls", "wenn", "also", "daraus", "folgt", "let", "sei",
];

/// One relation with everything on its sides: `y = (x + 1)^2 = x^2 + 2x + 1`.
#[derive(Clone, Debug, PartialEq)]
struct Statement {
    sides: Vec<Vec<Token>>,
    signs: Vec<char>,
}

impl Statement {
    fn equal(&self) -> bool {
        !self.signs.is_empty() && self.signs.iter().all(|sign| matches!(sign, '=' | '≈'))
    }
}

fn is_word(token: &Token, word: &str) -> bool {
    matches!(token, Token::Word(own) if own == word)
}

/// Writes a decimal comma the way LaTeX wants it: `3,14` outside brackets is one number, while
/// `(3,14)` are two.
fn commas(latex: &str) -> String {
    let mut out = String::with_capacity(latex.len());
    let (mut depth, mut before) = (0, ' ');
    let mut chars = latex.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        let decimal = c == ','
            && depth == 0
            && before.is_ascii_digit()
            && chars.peek().is_some_and(char::is_ascii_digit);
        out.push_str(if decimal { "{,}" } else { "" });
        if !decimal {
            out.push(c);
        }
        before = c;
    }
    out
}

/// Names that the general reader takes apart or doesn't know, settled before it sees them.
fn prepared(latex: &str) -> Vec<Token> {
    let mut found: Vec<Token> = Vec::new();
    let mut waiting = tokens(&commas(latex), Syntax::Latex).into_iter().peekable();
    while let Some(token) = waiting.next() {
        let token = match token {
            // Δt is one quantity.
            Token::Command(name) if name == "Delta" => match waiting.peek() {
                Some(Token::Word(word)) => {
                    let word = format!("\\Delta {word}");
                    waiting.next();
                    Token::Word(word)
                }
                Some(Token::Command(word)) if GREEK.contains(&word.as_str()) => {
                    let word = format!("\\Delta \\{word}");
                    waiting.next();
                    Token::Word(word)
                }
                _ => Token::Command(name),
            },
            Token::Command(name) => match name.as_str() {
                "hbar" => Token::Word("hbar".into()),
                "ell" => Token::Word("l".into()),
                "imath" => Token::Word("i".into()),
                "jmath" => Token::Word("j".into()),
                "Re" | "Im" => Token::Command(name),
                "mapsto" | "longmapsto" => Token::Sign('↦'),
                "underline" | "mathcal" | "mathscr" | "mathbb" | "displaylines" => continue,
                _ => Token::Command(name),
            },
            // := defines, as = does.
            Token::Sign(':') if waiting.peek() == Some(&Token::Sign('=')) => continue,
            token => token,
        };
        found.push(token);
    }
    found
}

/// Without punctuation and words at either end.
fn trimmed(tokens: &[Token]) -> &[Token] {
    let idle = |token: &Token| {
        matches!(
            token,
            Token::Sign('.' | ',' | ';' | ':') | Token::Cell | Token::Break
        ) || matches!(token, Token::Text(text) if text.trim().chars().all(|c| !c.is_alphabetic()))
    };
    let start = tokens.iter().take_while(|token| idle(token)).count();
    let end = tokens[start..]
        .iter()
        .rev()
        .take_while(|token| idle(token))
        .count();
    &tokens[start..tokens.len() - end]
}

fn pieces(tokens: &[Token], separator: &Token) -> Vec<Vec<Token>> {
    split(tokens, 0..tokens.len(), separator)
        .into_iter()
        .map(|range: Range<usize>| tokens[range].to_vec())
        .collect()
}

/// Splits outside brackets wherever `at` says so, dropping the token there.
fn apart(tokens: &[Token], at: impl Fn(&Token) -> bool) -> (Vec<Vec<Token>>, Vec<Token>) {
    let (mut parts, mut marks, mut depth) = (vec![Vec::new()], Vec::new(), 0);
    for token in tokens {
        if depth == 0 && at(token) {
            marks.push(token.clone());
            parts.push(Vec::new());
            continue;
        }
        match token {
            Token::Sign('(' | '[' | '{' | '⟨') | Token::Begin(_) => depth += 1,
            Token::Sign(')' | ']' | '}' | '⟩') | Token::End(_) => depth -= 1,
            _ => {}
        }
        if let Some(part) = parts.last_mut() {
            part.push(token.clone());
        }
    }
    (parts, marks)
}

fn is_relation(token: &Token) -> bool {
    matches!(
        token,
        Token::Sign('=' | '<' | '≤' | '>' | '≥' | '≠' | '≈' | '∈' | '↦')
    )
}

/// The rows of an environment that only lines equations up. `cases` counts when every row is
/// an equation; otherwise it is a function in pieces.
fn rows(tokens: &[Token]) -> Vec<Vec<Token>> {
    let mut tokens = trimmed(tokens);
    loop {
        let lead = usize::from(
            tokens.first() == Some(&Token::Sign('('))
                && matches!(tokens.get(1), Some(Token::Begin(_))),
        );
        let Some(Token::Begin(name)) = tokens.get(lead) else {
            break;
        };
        let whole = environment_end(tokens, lead) == Some(tokens.len() - 1);
        if !whole || !WRAPPERS.contains(&name.as_str()) {
            break;
        }
        let inside = &tokens[lead + 1..tokens.len() - 1];
        if matches!(name.as_str(), "cases" | "array") {
            let equations = pieces(inside, &Token::Break)
                .iter()
                .filter(|row| !trimmed(row).is_empty())
                .all(|row| {
                    let cells = pieces(row, &Token::Cell);
                    let lined_up = cells
                        .iter()
                        .skip(1)
                        .any(|cell| trimmed(cell).first().is_some_and(is_relation));
                    cells[0].iter().any(is_relation) || lined_up
                });
            if !equations {
                break;
            }
        }
        tokens = trimmed(inside);
    }
    pieces(tokens, &Token::Break)
        .into_iter()
        .map(|row| {
            let mut depth = 0;
            row.into_iter()
                .filter(|token| {
                    match token {
                        Token::Begin(_) => depth += 1,
                        Token::End(_) => depth -= 1,
                        _ => {}
                    }
                    depth != 0 || *token != Token::Cell
                })
                .collect()
        })
        .collect()
}

fn statements(latex: &str) -> Vec<Statement> {
    let joins = |token: &Token| match token {
        Token::Sign(',' | ';' | '⇒' | '⇔') => true,
        Token::Text(text) => {
            let word = text.trim().trim_matches(|c: char| !c.is_alphabetic());
            let first = word.split_whitespace().next().unwrap_or("");
            JOINTS.contains(&first.to_lowercase().as_str())
        }
        _ => false,
    };
    let mut found: Vec<Statement> = Vec::new();
    for row in rows(&prepared(latex)) {
        for part in apart(&row, joins).0 {
            let part = trimmed(&part);
            if part.is_empty() {
                continue;
            }
            let (sides, signs) = apart(part, is_relation);
            let signs: Vec<char> = signs
                .iter()
                .map(|sign| match sign {
                    Token::Sign(sign) => *sign,
                    _ => '=',
                })
                .collect();
            let goes_on = !signs.is_empty() && trimmed(&sides[0]).is_empty();
            match found.last_mut().filter(|_| goes_on) {
                // "= …" on a new row carries the last one on.
                Some(last) => {
                    last.sides.extend(sides.into_iter().skip(1));
                    last.signs.extend(signs);
                }
                None => found.push(Statement { sides, signs }),
            }
        }
    }
    found.retain(|statement| statement.sides.iter().all(|side| !trimmed(side).is_empty()));
    found
}

/// The letter at `at` as the formula reader names it, and where it ends.
fn letter_at(tokens: &[Token], at: usize) -> Option<(String, usize)> {
    let name = match tokens.get(at)? {
        Token::Word(word) => word.clone(),
        Token::Command(name) if GREEK.contains(&name.as_str()) => format!("\\{name}"),
        _ => return None,
    };
    Some(match tokens.get(at + 1) {
        Some(Token::Sub(text)) => (format!("{name}_{{{text}}}"), at + 2),
        _ => (name, at + 1),
    })
}

/// A side that is nothing but a letter.
fn lone(side: &[Token]) -> Option<String> {
    let side = trimmed(side);
    let (name, end) = letter_at(side, 0)?;
    side[end..]
        .iter()
        .all(|token| matches!(token, Token::Text(_)))
        .then_some(name)
}

/// `f(x, y)` on the left of an equation.
struct Heading {
    name: String,
    primes: usize,
    of: Vec<String>,
    /// P(X = k): a value for every whole number.
    whole: bool,
    /// H(jω)
    imaginary: bool,
    /// y(0): a place instead of a letter.
    at: Option<Vec<Token>>,
}

fn heading(side: &[Token]) -> Option<Heading> {
    let side = trimmed(side);
    // |H(jω)| is its size.
    let bars = side.first() == Some(&Token::Sign('|')) && side.last() == Some(&Token::Sign('|'));
    let side = if bars { &side[1..side.len() - 1] } else { side };
    let (mut name, mut at) = letter_at(side, 0)?;
    let mut primes = 0;
    while side.get(at) == Some(&Token::Sign('\'')) {
        primes += 1;
        at += 1;
    }
    if side.get(at) != Some(&Token::Sign('(')) || side.last() != Some(&Token::Sign(')')) {
        return None;
    }
    // \vec{r}(t) names the same thing as r(t).
    if let Some(inside) = name
        .strip_prefix("\\vec{")
        .and_then(|n| n.strip_suffix('}'))
    {
        name = inside.to_owned();
    }
    let inside = &side[at + 1..side.len() - 1];
    let (groups, _) = apart(inside, |token| *token == Token::Sign(';'));
    let mut heading = Heading {
        name,
        primes,
        of: Vec::new(),
        whole: false,
        imaginary: false,
        at: None,
    };
    let own = pieces(&groups[0], &Token::Sign(','));
    for argument in &own {
        let argument = trimmed(argument);
        if let Some(name) = lone(argument) {
            heading.of.push(name);
        } else if let [Token::Word(_), Token::Sign('='), rest @ ..] = argument
            && let Some(name) = lone(rest)
        {
            heading.whole = true;
            heading.of.push(name);
        } else if let [Token::Word(unit), rest @ ..] = argument
            && matches!(unit.as_str(), "i" | "j")
            && let rest = rest.strip_prefix(&[Token::Sign('·')]).unwrap_or(rest)
            && let Some(name) = lone(rest)
        {
            heading.imaginary = true;
            heading.of.push(name);
        } else if own.len() == 1 {
            heading.at = Some(argument.to_vec());
        } else {
            return None;
        }
    }
    Some(heading)
}

/// The name a letter has in a plot block: `V_{th}` is typed `V_th` and `\theta` is `theta`.
fn plain(name: &str) -> String {
    for (accent, tail) in [
        ("\\vec{", ""),
        ("\\bar{", "_bar"),
        ("\\hat{", "_hat"),
        ("\\tilde{", "_tilde"),
    ] {
        if let Some((inside, rest)) = name
            .strip_prefix(accent)
            .and_then(|name| name.split_once('}'))
        {
            let rest = if rest.is_empty() {
                String::new()
            } else {
                plain(&format!("q{rest}"))[1..].to_owned()
            };
            return format!("{}{tail}{rest}", plain(inside));
        }
    }
    let (name, primes) = match name.find('\'') {
        Some(at) => name.split_at(at),
        None => (name, ""),
    };
    let mut out = String::new();
    let mut apart = false;
    let name = name
        .replace("\\text", "")
        .replace("\\mathrm", "")
        .replace("\\var", "\\");
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if std::mem::take(&mut apart) && !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
            out.push(c);
        } else if c == '_' || c == ' ' || c == ',' || c == '+' || c == '-' {
            apart = true;
        } else if c.is_alphabetic() {
            // Letters such as ä have no place in a name that is typed.
            out.push('u');
        }
    }
    if !out.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.insert(0, 'q');
    }
    const TAKEN: [&str; 26] = [
        "pi",
        "e",
        "inf",
        "infinity",
        "sum",
        "product",
        "prod",
        "integral",
        "int",
        "integrate",
        "min",
        "max",
        "mod",
        "atan2",
        "choose",
        "binomial",
        "and",
        "or",
        "from",
        "to",
        "at",
        "for",
        "if",
        "in",
        "let",
        "step",
    ];
    if Func::named(&out).is_some() || TAKEN.contains(&out.as_str()) {
        out.push('_');
    }
    out + primes
}

/// How much of its base unit a unit is: 1000 for `k\Omega`, 0.001 for `mm`.
fn unit_scale(text: &str) -> Option<f64> {
    const UNITS: [(&str, f64); 48] = [
        ("m", 1.),
        ("s", 1.),
        ("g", 1e-3),
        ("A", 1.),
        ("V", 1.),
        ("W", 1.),
        ("Ω", 1.),
        ("F", 1.),
        ("H", 1.),
        ("Hz", 1.),
        ("N", 1.),
        ("Pa", 1.),
        ("J", 1.),
        ("C", 1.),
        ("T", 1.),
        ("K", 1.),
        ("mol", 1.),
        ("bar", 1e5),
        ("Wb", 1.),
        ("S", 1.),
        ("eV", 1.602_176_634e-19),
        ("l", 1e-3),
        ("L", 1e-3),
        ("rad", 1.),
        ("min", 60.),
        ("h", 3600.),
        ("d", 86_400.),
        ("a", 31_557_600.),
        ("Wh", 3600.),
        ("Ah", 3600.),
        ("VA", 1.),
        ("var", 1.),
        ("t", 1000.),
        ("°C", 1.),
        ("°", std::f64::consts::PI / 180.),
        ("%", 0.01),
        ("dB", 1.),
        ("cal", 4.184),
        ("atm", 101_325.),
        ("ft", 0.3048),
        ("in", 0.0254),
        ("cd", 1.),
        ("lm", 1.),
        ("lx", 1.),
        ("Bq", 1.),
        ("Gy", 1.),
        ("Sv", 1.),
        ("sr", 1.),
    ];
    const PREFIXES: [(char, f64); 13] = [
        ('T', 1e12),
        ('G', 1e9),
        ('M', 1e6),
        ('k', 1e3),
        ('h', 1e2),
        ('d', 1e-1),
        ('c', 1e-2),
        ('m', 1e-3),
        ('µ', 1e-6),
        ('u', 1e-6),
        ('n', 1e-9),
        ('p', 1e-12),
        ('f', 1e-15),
    ];
    const SPELLED: [(&str, &str); 40] = [
        ("\\kilo", "k"),
        ("\\mega", "M"),
        ("\\giga", "G"),
        ("\\milli", "m"),
        ("\\micro", "µ"),
        ("\\nano", "n"),
        ("\\pico", "p"),
        ("\\centi", "c"),
        ("\\per", "/"),
        ("\\squared", "^2"),
        ("\\cubed", "^3"),
        ("\\ohm", "Ω "),
        ("\\volt", "V "),
        ("\\ampere", "A "),
        ("\\watt", "W "),
        ("\\farad", "F "),
        ("\\henry", "H "),
        ("\\hertz", "Hz "),
        ("\\metre", "m "),
        ("\\meter", "m "),
        ("\\second", "s "),
        ("\\gram", "g "),
        ("\\newton", "N "),
        ("\\joule", "J "),
        ("\\pascal", "Pa "),
        ("\\coulomb", "C "),
        ("\\tesla", "T "),
        ("\\kelvin", "K "),
        ("\\mole", "mol "),
        ("\\litre", "l "),
        ("\\liter", "l "),
        ("\\minute", "min "),
        ("\\hour", "h "),
        ("\\mathrm", ""),
        ("\\text", ""),
        ("\\Omega", "Ω "),
        ("\\mu", "µ"),
        ("^\\circ", "°"),
        ("^{\\circ}", "°"),
        ("\\cdot", "·"),
    ];
    let mut text = text.replace('μ', "µ").replace(['Ω'], "Ω");
    for (spelled, sign) in SPELLED {
        text = text.replace(spelled, sign);
    }
    let text = text.replace("µ ", "µ").replace("\\%", "%");
    let chars: Vec<char> = text.chars().collect();
    let (mut at, mut scale, mut below, mut any) = (0, 1., false, false);
    while at < chars.len() {
        let c = chars[at];
        if c == '/' {
            below = true;
            at += 1;
            continue;
        }
        if c.is_whitespace() || matches!(c, '·' | '*' | '.' | '{' | '}' | '(' | ')' | '\\' | ',') {
            at += 1;
            continue;
        }
        let start = at;
        while at < chars.len() && (chars[at].is_alphabetic() || matches!(chars[at], '°' | '%')) {
            at += 1;
        }
        let name: String = chars[start..at].iter().collect();
        let find = |name: &str| UNITS.iter().find(|(unit, _)| *unit == name).map(|u| u.1);
        let own = find(&name).or_else(|| {
            let first = name.chars().next()?;
            let (_, prefix) = PREFIXES.iter().find(|(prefix, _)| *prefix == first)?;
            Some(prefix * find(&name[first.len_utf8()..])?)
        })?;
        // m^2, m², s^{-1}
        let mut power = String::new();
        while at < chars.len() {
            match chars[at] {
                '^' | '{' | '}' => {}
                '-' | '−' => power.push('-'),
                '²' => power.push('2'),
                '³' => power.push('3'),
                c if c.is_ascii_digit() => power.push(c),
                _ => break,
            }
            at += 1;
        }
        let power: i32 = if power.is_empty() {
            1
        } else {
            power.parse().ok()?
        };
        scale *= own.powi(if below { -power } else { power });
        any = true;
    }
    any.then_some(scale)
}

/// What the equations of a note say about letters: `R = 4.7\,\mathrm{k\Omega}`, `f(x) = x^2`.
/// Every entry knows which equation it comes from, since a letter can change its meaning.
#[derive(Clone)]
pub struct Known {
    symbols: Symbols,
    values: Vec<(usize, String, f64)>,
    functions: Vec<(usize, String, Function)>,
    vectors: Vec<(usize, String, Vec<Expr>)>,
    /// `y'(0) = 1`: the name, its primes, where and how much.
    starts: Vec<(usize, String, usize, f64, f64)>,
}

impl Default for Known {
    fn default() -> Self {
        Self {
            symbols: Symbols::for_graphs(),
            values: Vec::new(),
            functions: Vec::new(),
            vectors: Vec::new(),
            starts: Vec::new(),
        }
    }
}

/// The entry that counts for equation `at`: the last one above it, or else the first below.
fn nearest<T>(entries: &[(usize, String, T)], at: usize) -> HashMap<&str, &T> {
    let mut found = HashMap::new();
    let (above, below): (Vec<_>, Vec<_>) = entries.iter().partition(|(place, ..)| *place < at);
    for (_, name, entry) in below.into_iter().rev().chain(above) {
        found.insert(name.as_str(), entry);
    }
    found
}

impl Known {
    /// Learns from `(position, LaTeX)` pairs in the order of the note.
    pub fn read<'a>(equations: impl IntoIterator<Item = (usize, &'a str)>) -> Self {
        let mut known = Self::default();
        for (at, latex) in equations {
            if latex.len() < 2000 && latex.contains('=') {
                for statement in statements(latex) {
                    if statement.equal() {
                        known.learn(at, &statement);
                    }
                }
            }
        }
        known
    }

    fn symbols_at(&self, at: usize) -> Symbols {
        let mut symbols = self.symbols.clone();
        symbols.functions = nearest(&self.functions, at)
            .into_iter()
            .map(|(name, function)| (name.to_owned(), function.clone()))
            .collect();
        symbols
    }

    fn learn(&mut self, at: usize, statement: &Statement) {
        let Some(last) = statement.sides.last() else {
            return;
        };
        if let Some(heading) = heading(&statement.sides[0]) {
            if let Some(place) = &heading.at {
                if let (Some(place), Some(value)) = (self.value(place), self.value(last)) {
                    self.starts
                        .push((at, heading.name, heading.primes, place, value));
                }
                return;
            }
            if heading.primes > 0 || heading.imaginary || heading.of.is_empty() {
                return;
            }
            let mut symbols = self.symbols_at(usize::MAX);
            symbols.functions.remove(&heading.name);
            let body = parse_tokens(statement.sides[1].clone(), Syntax::Latex, &mut symbols);
            if let Ok(body) = body {
                let of = heading.of.iter().map(|of| symbols.index(of)).collect();
                self.symbols.names = symbols.names;
                self.functions
                    .push((at, heading.name, Function { of, body }));
            }
            return;
        }
        let Some(name) = lone(&statement.sides[0]) else {
            return;
        };
        if let Some(value) = self.value(last) {
            self.values.push((at, name, value));
            return;
        }
        let mut reader = Reader {
            symbols: self.symbols_at(usize::MAX),
            known: self,
            at,
        };
        if let Some(parts) = reader
            .vector(last)
            .filter(|parts| parts.iter().all(|part| part.variables().is_empty()))
        {
            let name = name
                .strip_prefix("\\vec{")
                .and_then(|name| name.strip_suffix('}'))
                .unwrap_or(&name)
                .to_owned();
            self.vectors.push((at, name, parts));
        }
    }

    /// A number with its unit, in base units: 4700 for `4.7\,\mathrm{k\Omega}`.
    fn value(&self, side: &[Token]) -> Option<f64> {
        let mut side = trimmed(side).to_vec();
        let mut scale = 1.;
        if let Some(Token::Text(unit)) = side.last() {
            scale = unit_scale(unit).unwrap_or(1.);
            side.pop();
        } else if let Some(count) = side
            .iter()
            .position(|token| !matches!(token, Token::Number(_)))
            .filter(|count| *count == 1)
        {
            // Units typed as plain letters. One letter alone could be a variable.
            let unit: String = side[count..]
                .iter()
                .map(|token| match token {
                    Token::Word(word) => word.clone(),
                    Token::Command(name) => format!("\\{name}"),
                    _ => "?".into(),
                })
                .collect();
            let telling = unit.contains("\\Omega")
                || matches!(unit.as_str(), "V" | "A" | "W")
                || side.len() > count + 1;
            if let Some(own) = unit_scale(&unit).filter(|_| telling) {
                scale = own;
                side.truncate(count);
            }
        }
        let mut symbols = Symbols::for_graphs();
        let expr = parse_tokens(side, Syntax::Latex, &mut symbols).ok()?;
        (expr.variables().is_empty())
            .then(|| expr.eval(&vec![0.; symbols.names.len()]) * scale)
            .filter(|value| value.is_finite())
    }
}

/// What an equation can be drawn as.
pub struct Equation {
    symbols: Symbols,
    what: What,
    values: HashMap<String, f64>,
    /// Ranges the equation itself gives: `0 ≤ x ≤ 4`.
    bounds: HashMap<usize, (Option<f64>, Option<f64>)>,
}

enum What {
    Law(Law),
    Picture(Picture),
}

/// Two sides that are equal, where any letter may be drawn over any other.
struct Law {
    left: Expr,
    right: Expr,
    /// The right side with the other sign of ±.
    other: Option<Expr>,
    /// Further steps: a = b = c.
    steps: Vec<Expr>,
    /// The letter on the left when it stands alone, and what it is said to depend on.
    given: Option<(usize, Vec<usize>)>,
    letters: Vec<usize>,
    /// The imaginary unit, when the values are complex.
    unit: Option<usize>,
    /// Drawn at whole numbers only.
    whole: bool,
}

/// Lines that are settled, and what they are made of.
#[derive(Default)]
struct Picture {
    lines: Vec<Written>,
    used: Vec<Expr>,
    /// Letters on the axes, or that run along a curve.
    axes: Vec<usize>,
    running: Vec<usize>,
    ranges: Vec<(usize, f64, f64)>,
    log: bool,
}

/// A line of a plot block with formulas still to be written out.
enum Written {
    Text(String),
    /// Text with a formula in each `{}`.
    With(String, Vec<Expr>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub up: String,
    pub across: String,
    /// The second horizontal letter of a surface.
    pub depth: Option<String>,
}

struct Reader<'a> {
    symbols: Symbols,
    known: &'a Known,
    at: usize,
}

/// Reads an equation of a note. `at` is its position there, for what `known` says about it.
pub fn read(latex: &str, known: &Known, at: usize) -> Option<Equation> {
    if latex.len() > 4000 {
        return None;
    }
    let statements = statements(latex);
    let mut reader = Reader {
        symbols: known.symbols_at(at),
        known,
        at,
    };
    let mut bounds = HashMap::new();
    let mut said: Vec<Statement> = Vec::new();
    for statement in statements {
        if !reader.bound(&statement, &mut bounds) {
            said.push(statement);
        }
    }
    let timed = latex.contains("\\dot") || latex.contains("\\ddot");
    let what = reader.what(&said, timed)?;
    let mut values: HashMap<String, f64> = nearest(&known.values, at)
        .into_iter()
        .map(|(name, value)| (name.to_owned(), *value))
        .collect();
    // "y = ax^2, a = 2" says so itself.
    for statement in &said {
        if let (Some(name), Some(value)) = (
            lone(&statement.sides[0]),
            statement.sides.last().and_then(|side| known.value(side)),
        ) && statement.equal()
        {
            values.insert(name, value);
        }
    }
    Some(Equation {
        symbols: reader.symbols,
        what,
        values,
        bounds,
    })
}

/// A line of a plot block typed the way a note writes it, as lines of the block.
pub fn typed(line: &str) -> Option<Vec<String>> {
    let known = Known::default();
    let special = ["\\lim", "\\begin", "\\pm", "\\vec", "\\mapsto"]
        .iter()
        .any(|command| line.contains(command))
        || line.trim_start().starts_with("\\int")
        || line.trim_start().starts_with("\\frac{d}");
    if special {
        let equation = read(line, &known, 0)?;
        return Some(equation.lines(&equation.start()));
    }
    let mut reader = Reader {
        symbols: known.symbols_at(0),
        known: &known,
        at: 0,
    };
    let found: Vec<String> = statements(line)
        .iter()
        .map(|statement| reader.literally(statement))
        .collect::<Option<_>>()?;
    (!found.is_empty()).then_some(found)
}

impl Reader<'_> {
    fn expr(&mut self, side: &[Token]) -> Option<Expr> {
        let side = trimmed(side);
        // A formula in words has nothing to draw.
        if side.is_empty() {
            return None;
        }
        parse_tokens(side.to_vec(), Syntax::Latex, &mut self.symbols).ok()
    }

    /// Both meanings of a side with ±, or the one there is.
    fn branches(&mut self, side: &[Token]) -> Option<(Expr, Option<Expr>)> {
        let signed = side
            .iter()
            .any(|token| matches!(token, Token::Sign('±' | '∓')));
        if !signed {
            return Some((self.expr(side)?, None));
        }
        let with = |plus: char, minus: char| -> Vec<Token> {
            side.iter()
                .map(|token| match token {
                    Token::Sign('±') => Token::Sign(plus),
                    Token::Sign('∓') => Token::Sign(minus),
                    token => token.clone(),
                })
                .collect()
        };
        Some((
            self.expr(&with('+', '-'))?,
            Some(self.expr(&with('-', '+'))?),
        ))
    }

    /// Reads `x > 0`, `0 ≤ t ≤ 5` and `x ∈ [0, 2π]`. False when it says something else.
    fn bound(
        &mut self,
        statement: &Statement,
        bounds: &mut HashMap<usize, (Option<f64>, Option<f64>)>,
    ) -> bool {
        let (sides, signs) = (&statement.sides, &statement.signs);
        let rising = |sign: &char| matches!(sign, '<' | '≤');
        let falling = |sign: &char| matches!(sign, '>' | '≥');
        let value = |side: &[Token]| self.known.value(side);
        let found = match (&sides[..], &signs[..]) {
            ([name, set], ['∈']) => {
                let Some(name) = lone(name) else { return true };
                let set = trimmed(set);
                let ends = match set {
                    [Token::Sign('[' | '(' | ']'), inside @ .., Token::Sign(_)] => {
                        pieces(inside, &Token::Sign(','))
                    }
                    _ => return true,
                };
                let [low, high] = &ends[..] else { return true };
                (name, value(low), value(high))
            }
            ([low, name, high], [a, b]) if lone(name).is_some() => {
                let Some(name) = lone(name) else { return false };
                let (low, high) = (value(low), value(high));
                if low.is_none() || high.is_none() {
                    return false;
                }
                if rising(a) && rising(b) {
                    (name, low, high)
                } else if falling(a) && falling(b) {
                    (name, high, low)
                } else {
                    return false;
                }
            }
            ([name, end], [sign]) if lone(name).is_some() && value(end).is_some() => {
                let Some(name) = lone(name) else { return false };
                // x > 3 alone is a region; with something else it is where that holds.
                if rising(sign) {
                    (name, None, value(end))
                } else if falling(sign) {
                    (name, value(end), None)
                } else {
                    return *sign == '≠';
                }
            }
            _ => return false,
        };
        let index = self.symbols.index(&found.0);
        bounds.insert(index, (found.1, found.2));
        true
    }

    /// The same relation as a plot block has it.
    fn literally(&mut self, statement: &Statement) -> Option<String> {
        let sides: Vec<String> = statement
            .sides
            .iter()
            .enumerate()
            .map(|(place, side)| {
                let side = trimmed(side);
                if place == 0
                    && statement.equal()
                    && let Some(heading) = heading(side)
                {
                    let of: Vec<String> = heading.of.iter().map(|of| plain(of)).collect();
                    let of = match &heading.at {
                        Some(at) => {
                            let at = self.expr(at)?;
                            at.plain(&|index| plain(self.symbols.name(index)))
                        }
                        None => of.join(", "),
                    };
                    let primes = "'".repeat(heading.primes);
                    return Some(format!("{}{primes}({of})", plain(&heading.name)));
                }
                // (cos t, sin t)
                if let [Token::Sign('('), inside @ .., Token::Sign(')')] = side {
                    let parts = pieces(inside, &Token::Sign(','));
                    if parts.len() > 1 {
                        let parts: Option<Vec<String>> = parts
                            .iter()
                            .map(|part| {
                                let part = self.expr(part)?;
                                Some(part.plain(&|index| plain(self.symbols.name(index))))
                            })
                            .collect();
                        return Some(format!("({})", parts?.join(", ")));
                    }
                }
                let expr = self.expr(side)?;
                Some(expr.plain(&|index| plain(self.symbols.name(index))))
            })
            .collect::<Option<_>>()?;
        let mut line = String::new();
        for (place, side) in sides.iter().enumerate() {
            if place > 0 {
                line.push_str(match statement.signs[place - 1] {
                    '=' | '≈' => " = ",
                    '<' => " < ",
                    '≤' => " <= ",
                    '>' => " > ",
                    '≥' => " >= ",
                    _ => return None,
                });
            }
            line.push_str(side);
        }
        Some(line)
    }

    fn what(&mut self, all: &[Statement], timed: bool) -> Option<What> {
        let first = all.first()?;
        if let Some(picture) = self
            .limit(first)
            .or_else(|| self.antiderivative(first))
            .or_else(|| self.slope(first))
            .or_else(|| self.motion(all, timed))
            .or_else(|| self.matrix(all))
            .or_else(|| self.arrows(all))
            .or_else(|| self.traced(all))
            .or_else(|| self.system(all))
        {
            return Some(What::Picture(picture));
        }
        all.iter().find_map(|statement| self.relation(statement))
    }

    /// `\lim_{x \to 0} \frac{\sin x}{x}`
    fn limit(&mut self, statement: &Statement) -> Option<Picture> {
        let side = statement
            .sides
            .iter()
            .map(|side| trimmed(side))
            .find(|side| matches!(side.first(), Some(Token::Command(name)) if name == "lim"))?;
        let Some(Token::Sub(under)) = side.get(1) else {
            return None;
        };
        let under = prepared(under);
        let arrow = under.iter().position(|token| *token == Token::Sign('→'))?;
        let name = lone(&under[..arrow])?;
        let mut goal = under[arrow + 1..].to_vec();
        // Towards 0 from above: 0^+
        let marked = |token: &Token| matches!(token, Token::Sign('+' | '-'));
        if goal.len() > 2
            && marked(&goal[goal.len() - 1])
            && goal[goal.len() - 2] == Token::Sign('^')
        {
            goal.truncate(goal.len() - 2);
        } else if let [
            ..,
            Token::Sign('^'),
            Token::Sign('{'),
            sign,
            Token::Sign('}'),
        ] = &goal[..]
            && marked(sign)
        {
            goal.truncate(goal.len() - 4);
        }
        let goal = self.expr(&goal)?;
        let body = self.expr(&side[2..])?;
        let over = self.symbols.index(&name);
        if !body.mentions(over) || goal.mentions(over) {
            return None;
        }
        let endless = matches!(goal, Expr::Num(value) if value.is_infinite());
        let mut picture = Picture {
            axes: vec![over],
            used: vec![body.clone(), goal.clone()],
            ..Default::default()
        };
        if endless {
            picture.ranges.push((over, 0., 40.));
        }
        // Steps of a sequence towards infinity, a curve everywhere else.
        picture.lines = vec![
            self.drawn(over, body.clone()),
            Written::With(
                format!(
                    "limit of {{}} as {} -> {{}}",
                    plain(self.symbols.name(over))
                ),
                vec![body, goal],
            ),
        ];
        Some(picture)
    }

    /// The line for a curve over `over`: `y = …`, or `f(t) = …` for another letter.
    fn drawn(&self, over: usize, body: Expr) -> Written {
        let name = plain(self.symbols.name(over));
        let text = if name == "x" {
            "y = {}".to_owned()
        } else {
            format!("f({name}) = {{}}")
        };
        Written::With(text, vec![body])
    }

    /// `\int x^2\,dx = \frac{x^3}{3} + C`, or a definite integral as an area.
    fn antiderivative(&mut self, statement: &Statement) -> Option<Picture> {
        let place = statement.sides.iter().position(
            |side| matches!(trimmed(side).first(), Some(Token::Command(name)) if name == "int"),
        )?;
        let side = trimmed(&statement.sides[place]).to_vec();
        let others: Vec<Vec<Token>> = statement
            .sides
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != place)
            .map(|(_, side)| side.clone())
            .collect();
        if matches!(side.get(1), Some(Token::Sub(_) | Token::Sign('^'))) {
            let whole = self.expr(&side)?;
            let Expr::Total(total) = &whole else {
                return None;
            };
            // F(x) = ∫ up to x is a curve and not an area.
            if heading(&statement.sides[0]).is_some() || total.kind != Kind::Integral {
                return None;
            }
            // Q = ∫ i dt with a constant i has no curve above the area.
            let over = total.over;
            let name = self.symbols.name(over).to_owned();
            let index = self.symbols.index(&name);
            if total.from.mentions(index) || total.to.mentions(index) {
                return None;
            }
            let body = total
                .body
                .with(&|part| (part == over).then_some(Expr::Var(index)));
            if body.any(&|part| matches!(part, Expr::Total(_))) || !body.mentions(index) {
                return None;
            }
            let ends = [&total.from, &total.to].map(|end| match end {
                Expr::Num(value) if value.is_finite() => Some(*value),
                _ => None,
            });
            let mut picture = Picture {
                axes: vec![index],
                used: vec![body.clone(), total.from.clone(), total.to.clone()],
                ..Default::default()
            };
            // The area with a margin around it.
            if let [Some(from), Some(to)] = ends
                && to > from
            {
                let margin = (to - from) * 0.4;
                let low = if from >= 0. && from - margin < 0. {
                    -margin.min(to * 0.1)
                } else {
                    from - margin
                };
                picture.ranges.push((index, low, to + margin));
            }
            let letter = plain(&name);
            picture.lines = vec![
                self.drawn(index, body.clone()),
                Written::With(
                    format!("integral of {{}} d{letter} from {{}} to {{}}"),
                    vec![body, total.from.clone(), total.to.clone()],
                ),
            ];
            return Some(picture);
        }
        let (at, inside) = closing_differential(&side, 1)?;
        if inside || at < 2 {
            return None;
        }
        let (name, end) = letter_at(&side, at + 1)?;
        let body = self.expr(&side[1..at])?;
        let over = self.symbols.index(&name);
        // Anything after the differential is part of the sum: ∫ f dx + C.
        let rest = match trimmed(&side[end..]) {
            [] => None,
            rest => Some(self.expr(rest)?),
        };
        let mut picture = Picture {
            axes: vec![over],
            used: vec![body.clone()],
            ..Default::default()
        };
        picture.lines.push(self.drawn(over, body.clone()));
        let answer = others.iter().rev().find_map(|side| {
            let answer = self.expr(side)?;
            answer.mentions(over).then_some(answer)
        });
        let letter = plain(self.symbols.name(over));
        let total = answer.unwrap_or_else(|| {
            // Nothing written down: the area from zero is one of them.
            let own = self.symbols.index("s");
            let constant = self.symbols.index("C");
            let moved = body.with(&|part| (part == over).then_some(Expr::Var(own)));
            let area = Expr::Total(Box::new(crate::formula::Total {
                kind: Kind::Integral,
                over: own,
                from: Expr::Num(0.),
                to: Expr::Var(over),
                body: moved,
            }));
            let constant = rest.unwrap_or(Expr::Var(constant));
            Expr::Add(area.into(), constant.into())
        });
        picture.used.push(total.clone());
        picture
            .lines
            .push(Written::With(format!("F({letter}) = {{}}"), vec![total]));
        Some(picture)
    }

    /// `\frac{d}{dx} x^3 = 3x^2`
    fn slope(&mut self, statement: &Statement) -> Option<Picture> {
        let side = trimmed(&statement.sides[0]).to_vec();
        let is_d = |at: usize| match side.get(at) {
            Some(Token::Word(word)) => word == "d",
            Some(Token::Command(name)) => name == "partial",
            _ => false,
        };
        if !matches!(side.first(), Some(Token::Command(name)) if name == "frac") || !is_d(2) {
            return None;
        }
        // {d} or {d^2}, then {dx} or {dx^2}
        let close =
            |from: usize| (from..side.len()).find(|at| side[*at] == Token::Sign('}') && *at > from);
        let top = close(1)?;
        let order = match &side[3..top] {
            [] => 1,
            [Token::Sign('^'), Token::Number(order)] => order.parse().ok()?,
            _ => return None,
        };
        if !is_d(top + 2) {
            return None;
        }
        let (name, _) = letter_at(&side, top + 3)?;
        let bottom = close(top + 1)?;
        let body = self.expr(&side[bottom + 1..])?;
        let over = self.symbols.index(&name);
        if !body.mentions(over) || order > 2 {
            return None;
        }
        let line = if order == 1 {
            "derivative of {}"
        } else {
            "second derivative of {}"
        };
        Some(Picture {
            axes: vec![over],
            used: vec![body.clone()],
            lines: vec![
                self.drawn(over, body.clone()),
                Written::With(line.into(), vec![body]),
            ],
            ..Default::default()
        })
    }

    /// `y' = x - y`, `m\ddot{x} + kx = 0` and pairs such as x' = y, y' = -x.
    fn motion(&mut self, all: &[Statement], timed: bool) -> Option<Picture> {
        let mut found: Vec<(usize, String, usize, Expr)> = Vec::new();
        let mut starts: Vec<(String, usize, f64, f64)> = Vec::new();
        for statement in all {
            if !statement.equal() || statement.sides.len() < 2 {
                return None;
            }
            if let Some(heading) = heading(&statement.sides[0])
                && let Some(place) = &heading.at
            {
                let place = self.known.value(place)?;
                let value = self.known.value(&statement.sides[1])?;
                starts.push((heading.name, heading.primes, place, value));
                continue;
            }
            // y'(x) = … is y' = … said in full.
            let left = match heading(&statement.sides[0]) {
                Some(heading) if heading.primes > 0 => {
                    let primes = vec![Token::Sign('\''); heading.primes];
                    [vec![Token::Word(heading.name)], primes].concat()
                }
                _ => statement.sides[0].clone(),
            };
            let (left, right) = (self.expr(&left)?, self.expr(&statement.sides[1])?);
            let rate = left
                .variables()
                .into_iter()
                .chain(right.variables())
                .filter_map(|index| {
                    let name = self.symbols.name(index);
                    let base = name.trim_end_matches('\'');
                    let order = name.len() - base.len();
                    (order > 0).then(|| (order, index, base.to_owned()))
                })
                .max()?;
            let (order, index, base) = rate;
            let f = calculus::isolate(&left, &right, index)?;
            found.push((index, base, order, f));
        }
        // What it changes with: d/dt says so, a dot means time.
        let named = self
            .symbols
            .names
            .iter()
            .enumerate()
            .find(|(index, name)| {
                !self.symbols.is_counter(*index)
                    && all.iter().flat_map(|s| &s.sides).any(|side| {
                        side.windows(3).any(|three| {
                            three[0] == Token::Sign('{')
                                && is_word(&three[1], "d")
                                && letter_at(&three[2..], 0).is_some_and(|(own, _)| own == **name)
                        }) && side
                            .iter()
                            .any(|token| matches!(token, Token::Command(name) if name == "frac"))
                    })
                    && !found.iter().any(|(_, base, ..)| base == *name)
            })
            .map(|(index, _)| index);
        let [(_, base, order, f)] = &found[..] else {
            let [(_, x, 1, p), (_, y, 1, q)] = &found[..] else {
                return None;
            };
            return self.phases((x, y), (p, q), named.or(timed.then_some(0)).is_some());
        };
        let (base, order) = (base.clone(), *order);
        if order > 2 {
            return None;
        }
        let state: Vec<usize> = (0..order)
            .map(|primes| self.symbols.index(&format!("{base}{}", "'".repeat(primes))))
            .collect();
        let over = named.unwrap_or_else(|| {
            let [x, t] = ["x", "t"].map(|name| self.symbols.index(name));
            if timed || (base == "x" || f.mentions(t)) && !f.mentions(x) {
                t
            } else {
                x
            }
        });
        if state.contains(&over) {
            return None;
        }
        starts.extend(
            self.known
                .starts
                .iter()
                .filter(|(_, name, ..)| *name == base)
                .map(|(_, name, primes, at, value)| (name.clone(), *primes, *at, *value)),
        );
        // A solution the note gives has a start of its own.
        if let Some(solution) = self.symbols.functions.get(&base).cloned()
            && solution.of.len() == 1
            && !starts.iter().any(|(name, ..)| *name == base)
        {
            let begin = calculus::simplify(&solution.at(&[Expr::Num(0.)]));
            if let Expr::Num(value) = begin
                && value.is_finite()
            {
                starts.push((base.clone(), 0, 0., value));
            }
        }
        starts.retain(|(name, primes, ..)| *name == base && *primes < order);
        let mut seen = Vec::new();
        starts.retain(|(_, primes, ..)| {
            let new = !seen.contains(primes);
            seen.push(*primes);
            new
        });
        if !seen.contains(&0) {
            starts.push((base.clone(), 0, 0., 1.));
        }
        starts.sort_by_key(|(_, primes, ..)| *primes);
        let [across, up] = [over, state[0]].map(|index| plain(self.symbols.name(index)));
        let mut lines = Vec::new();
        if (across.as_str(), up.as_str()) != ("x", "y") {
            lines.push(Written::Text(format!("axes {across}, {up}")));
        }
        let rate = match (across.as_str(), order) {
            ("x", order) => format!("{up}{}", "'".repeat(order)),
            (_, 1) => format!("d{up}/d{across}"),
            _ => format!("d2{up}/d{across}2"),
        };
        lines.push(Written::With(format!("{rate} = {{}}"), vec![f.clone()]));
        for (_, primes, at, value) in &starts {
            lines.push(Written::Text(format!(
                "{up}{}({}) = {}",
                "'".repeat(*primes),
                number(*at),
                number(*value)
            )));
        }
        let mut axes = vec![over];
        axes.extend(state);
        Some(Picture {
            lines,
            used: vec![f.clone()],
            axes,
            ..Default::default()
        })
    }

    /// Two quantities that change each other, as arrows in their plane.
    fn phases(
        &mut self,
        (x, y): (&str, &str),
        (p, q): (&Expr, &Expr),
        timed: bool,
    ) -> Option<Picture> {
        let [across, up, t] = [x, y, "t"].map(|name| self.symbols.index(name));
        if !timed || [p, q].iter().any(|f| f.mentions(t)) {
            return None;
        }
        let names = [across, up].map(|index| plain(self.symbols.name(index)));
        let mut lines = Vec::new();
        if names != ["x", "y"] {
            lines.push(Written::Text(format!("axes {}, {}", names[0], names[1])));
        }
        lines.push(Written::With(
            "field ({}, {})".into(),
            vec![p.clone(), q.clone()],
        ));
        lines.push(Written::Text("flow from (p, q)".into()));
        lines.push(Written::Text("p = 1 from -5 to 5".into()));
        lines.push(Written::Text("q = 1 from -5 to 5".into()));
        Some(Picture {
            lines,
            used: vec![p.clone(), q.clone()],
            axes: vec![across, up],
            ..Default::default()
        })
    }

    /// The cells of a matrix that is all there is in `side`.
    fn cells(&mut self, side: &[Token]) -> Option<Vec<Vec<Expr>>> {
        let mut side = trimmed(side);
        // \left( \begin{array}…\end{array} \right)
        if let [Token::Sign('(' | '['), inside @ .., Token::Sign(')' | ']')] = side
            && matches!(inside.first(), Some(Token::Begin(_)))
        {
            side = inside;
        }
        let Some(Token::Begin(name)) = side.first() else {
            return None;
        };
        if !MATRICES.contains(&name.as_str()) || environment_end(side, 0) != Some(side.len() - 1) {
            return None;
        }
        pieces(&side[1..side.len() - 1], &Token::Break)
            .iter()
            .filter(|row| !trimmed(row).is_empty())
            .map(|row| {
                pieces(row, &Token::Cell)
                    .iter()
                    .map(|cell| self.expr(cell))
                    .collect()
            })
            .collect()
    }

    /// A 2×2 matrix as what it does to the plane, or as the equations it stands for.
    fn matrix(&mut self, all: &[Statement]) -> Option<Picture> {
        let statement = all.first()?;
        for (place, side) in statement.sides.iter().enumerate() {
            let side = trimmed(side);
            let end = environment_end(side, 0);
            let (Some(Token::Begin(_)), Some(end)) = (side.first(), end) else {
                continue;
            };
            let cells = self.cells(&side[..=end])?;
            let [first, second] = &cells[..] else {
                return None;
            };
            let ([a, b], [c, d]) = (&first[..], &second[..]) else {
                return None;
            };
            let rows = [a, b, c, d].map(Clone::clone);
            let by = trimmed(&side[end + 1..]);
            let by = by.strip_prefix(&[Token::Sign('·')]).unwrap_or(by);
            let mut picture = Picture::default();
            if by.is_empty() {
                picture.lines = vec![
                    Written::With("matrix [{}, {}; {}, {}] at s".into(), rows.to_vec()),
                    Written::Text("s = 1 from 0 to 1".into()),
                ];
                picture.used = rows.to_vec();
                return Some(picture);
            }
            let column = self.vector(by)?;
            let [x, y] = &column[..] else { return None };
            let times = |a: &Expr, b: &Expr| Expr::Mul(Box::new(a.clone()), Box::new(b.clone()));
            let row = |a: &Expr, b: &Expr| {
                calculus::simplify(&Expr::Add(times(a, x).into(), times(b, y).into()))
            };
            let products = [row(&rows[0], &rows[1]), row(&rows[2], &rows[3])];
            if column.iter().all(|part| part.variables().is_empty()) {
                // One arrow before and after.
                picture.lines = vec![
                    Written::With("matrix [{}, {}; {}, {}] at s".into(), rows.to_vec()),
                    Written::With("vector ({}, {}) v".into(), column.clone()),
                    Written::With("vector ({}, {}) Av".into(), products.to_vec()),
                    Written::Text("s = 1 from 0 to 1".into()),
                ];
                picture.used = rows.to_vec();
                return Some(picture);
            }
            // A times (x, y) equals a column: one line for each row.
            let equals = statement.sides.get(place + 1)?;
            let equals = self.vector(equals)?;
            let axes: Vec<usize> = column
                .iter()
                .filter_map(|part| match part {
                    Expr::Var(index) => Some(*index),
                    _ => None,
                })
                .collect();
            if axes.len() != 2 || equals.len() != 2 {
                return None;
            }
            let names = [axes[0], axes[1]].map(|index| plain(self.symbols.name(index)));
            if names != ["x", "y"] {
                picture
                    .lines
                    .push(Written::Text(format!("axes {}, {}", names[0], names[1])));
            }
            for (product, value) in products.iter().zip(&equals) {
                picture.lines.push(Written::With(
                    "{} = {}".into(),
                    vec![product.clone(), value.clone()],
                ));
                picture.used.extend([product.clone(), value.clone()]);
            }
            picture.axes = axes;
            return Some(picture);
        }
        None
    }

    /// Which axis a unit vector points along.
    fn unit_vector(token: &Token) -> Option<usize> {
        let Token::Word(word) = token else {
            return None;
        };
        let inside = word
            .strip_prefix("\\hat{")
            .or_else(|| word.strip_prefix("\\vec{"))?
            .trim_end_matches('}')
            .trim_start_matches('\\')
            .trim_end_matches("math");
        match inside {
            "i" | "imath" | "x" | "e_x" | "e_1" | "e_{x" | "e_{1" => Some(0),
            "j" | "jmath" | "y" | "e_y" | "e_2" | "e_{y" | "e_{2" => Some(1),
            "k" | "z" | "e_z" | "e_3" | "e_{z" | "e_{3" => Some(2),
            _ => None,
        }
    }

    /// The terms of a sum with their signs, split outside brackets.
    fn terms(side: &[Token]) -> Vec<(bool, Vec<Token>)> {
        let (parts, signs) = apart(trimmed(side), |token| {
            matches!(token, Token::Sign('+' | '-'))
        });
        let mut found = Vec::new();
        for (place, part) in parts.into_iter().enumerate() {
            let minus = place > 0 && signs[place - 1] == Token::Sign('-');
            if !trimmed(&part).is_empty() {
                found.push((minus, part));
            }
        }
        found
    }

    /// One arrow with a factor before or after it, and the name it goes by.
    fn arrow(&mut self, term: &[Token]) -> Option<(Vec<Expr>, Option<String>)> {
        let term = trimmed(term);
        let known = nearest(&self.known.vectors, self.at);
        let mut named = None;
        for start in 0..term.len() {
            let (parts, end) = match &term[start] {
                Token::Begin(_) => {
                    let end = environment_end(term, start)?;
                    let cells = self.cells(&term[start..=end])?;
                    let column = if cells.len() == 1 {
                        cells.into_iter().next()?
                    } else if cells.iter().all(|row| row.len() == 1) {
                        cells.into_iter().flatten().collect()
                    } else {
                        return None;
                    };
                    (column, end + 1)
                }
                Token::Sign(open @ ('⟨' | '(' | '[')) => {
                    let close = match open {
                        '⟨' => '⟩',
                        '(' => ')',
                        _ => ']',
                    };
                    let mut depth = 0;
                    let end = (start..term.len()).find(|at| {
                        match &term[*at] {
                            Token::Sign(c) if c == open => depth += 1,
                            Token::Sign(c) if *c == close => depth -= 1,
                            _ => {}
                        }
                        depth == 0
                    })?;
                    let inside = &term[start + 1..end];
                    // ( \begin{array}… ) holds the column.
                    if matches!(inside.first(), Some(Token::Begin(_))) {
                        continue;
                    }
                    let parts = pieces(inside, &Token::Sign(','));
                    if parts.len() < 2 {
                        continue;
                    }
                    let parts: Option<Vec<Expr>> =
                        parts.iter().map(|part| self.expr(part)).collect();
                    (parts?, end + 1)
                }
                token => {
                    if let Some(axis) = Self::unit_vector(token)
                        && !matches!(term.get(start + 1), Some(Token::Sub(_)))
                    {
                        let mut parts = vec![Expr::Num(0.); 3];
                        parts[axis] = Expr::Num(1.);
                        (parts, start + 1)
                    } else {
                        let Some((name, end)) = letter_at(term, start) else {
                            continue;
                        };
                        let bare = name
                            .strip_prefix("\\vec{")
                            .map_or(name.as_str(), |name| name.trim_end_matches('}'));
                        let Some(parts) = known.get(bare) else {
                            continue;
                        };
                        named = Some(bare.to_owned());
                        ((*parts).clone(), end)
                    }
                }
            };
            if !(2..=3).contains(&parts.len()) {
                return None;
            }
            let before = trimmed(&term[..start]);
            let before = match before {
                [before @ .., Token::Sign('·' | '×')] => before,
                before => before,
            };
            let after = trimmed(&term[end..]);
            let mut factor = None;
            for side in [before, after] {
                if side.is_empty() {
                    continue;
                }
                let side = self.expr(side)?;
                factor = Some(match factor {
                    Some(factor) => Expr::Mul(Box::new(factor), side.into()),
                    None => side,
                });
            }
            let parts = match factor {
                Some(factor) => {
                    named = None;
                    parts
                        .into_iter()
                        .map(|part| {
                            calculus::simplify(&Expr::Mul(factor.clone().into(), part.into()))
                        })
                        .collect()
                }
                None => parts,
            };
            return Some((parts, named));
        }
        None
    }

    /// All arrows of a sum, or nothing when a part of it is something else.
    #[allow(clippy::type_complexity)]
    fn sum(&mut self, side: &[Token]) -> Option<Vec<(Vec<Expr>, Option<String>)>> {
        let terms = Self::terms(side);
        let units = terms
            .iter()
            .all(|(_, term)| term.iter().any(|token| Self::unit_vector(token).is_some()));
        let mut found = Vec::new();
        for (minus, term) in terms {
            let (mut parts, name) = self.arrow(&term)?;
            if minus {
                parts = parts
                    .iter()
                    .map(|part| calculus::simplify(&Expr::Neg(part.clone().into())))
                    .collect();
            }
            found.push((parts, name.filter(|_| !minus)));
        }
        if found.is_empty() {
            return None;
        }
        // 3î + 4ĵ is one arrow in the plane, not two in space.
        if units {
            let mut whole = Self::added(&found);
            if whole.get(2) == Some(&Expr::Num(0.)) {
                whole.pop();
            }
            return Some(vec![(whole, None)]);
        }
        let size = found[0].0.len();
        found
            .iter()
            .all(|(parts, _)| parts.len() == size)
            .then_some(found)
    }

    fn added(arrows: &[(Vec<Expr>, Option<String>)]) -> Vec<Expr> {
        (0..arrows[0].0.len())
            .map(|axis| {
                arrows
                    .iter()
                    .map(|(parts, _)| parts[axis].clone())
                    .reduce(|a, b| Expr::Add(a.into(), b.into()))
                    .map_or(Expr::Num(0.), |sum| calculus::simplify(&sum))
            })
            .collect()
    }

    fn vector(&mut self, side: &[Token]) -> Option<Vec<Expr>> {
        // (1 + 2) is no vector: it takes a comma, a column or a known name.
        let arrows = self.sum(side)?;
        Some(Self::added(&arrows))
    }

    fn tuple(count: usize) -> String {
        format!("({})", vec!["{}"; count].join(", "))
    }

    /// Vectors, sums of them, and curves such as r(t) = a + t·b.
    fn arrows(&mut self, all: &[Statement]) -> Option<Picture> {
        let statement = all.first()?;
        if statement.sides.len() > 1 && !statement.equal() {
            return None;
        }
        let name = statement
            .sides
            .first()
            .filter(|_| statement.sides.len() > 1)
            .and_then(|side| lone(side).or_else(|| Some(heading(side)?.name)));
        let sides = if statement.sides.len() > 1 {
            &statement.sides[1..]
        } else {
            &statement.sides[..]
        };
        // (x, y) = (1, 2) and points of a list aren't vectors.
        if statement.sides.len() > 1 && name.is_none() {
            return None;
        }
        let arrows = sides.iter().find_map(|side| {
            let own = name.is_some()
                || side
                    .iter()
                    .any(|token| matches!(token, Token::Begin(_) | Token::Sign('⟨')))
                || side.iter().any(|token| Self::unit_vector(token).is_some())
                || side
                    .iter()
                    .any(|token| matches!(token, Token::Word(word) if word.starts_with("\\vec{")));
            own.then(|| self.sum(side)).flatten()
        });
        let Some(arrows) = arrows else {
            return self.products(sides.first()?);
        };
        let whole = Self::added(&arrows);
        let size = whole.len();
        let used: Vec<Expr> = whole.clone();
        let mut picture = Picture {
            used,
            ..Default::default()
        };
        // Something that runs makes a curve.
        let given = heading(&statement.sides[0]).and_then(|h| h.of.first().cloned());
        let running = given
            .or_else(|| {
                let mut letters = whole.iter().flat_map(Expr::variables).collect::<Vec<_>>();
                letters.dedup();
                letters
                    .iter()
                    .map(|index| self.symbols.name(*index).to_owned())
                    .find(|name| {
                        matches!(
                            name.as_str(),
                            "t" | "s" | "\\lambda" | "\\mu" | "\\theta" | "\\varphi" | "\\phi"
                        )
                    })
            })
            .map(|name| self.symbols.index(&name))
            .filter(|index| whole.iter().any(|part| part.mentions(*index)));
        if let Some(over) = running {
            let straight = whole.iter().all(|part| {
                calculus::known_derivative(part, over).is_some_and(|slope| !slope.mentions(over))
            });
            picture.running = vec![over];
            if straight {
                picture.ranges.push((over, -5., 5.));
            }
            picture.lines.push(Written::With(Self::tuple(size), whole));
            return Some(picture);
        }
        let label = name.map(|name| plain(name.trim_start_matches("\\vec{").trim_end_matches('}')));
        if arrows.len() > 1 {
            // Tip to tail, and the sum from the start.
            let mut from: Option<Vec<Expr>> = None;
            for (place, (parts, own)) in arrows.iter().enumerate() {
                let own = own
                    .as_deref()
                    .map_or_else(|| ["a", "b", "c", "d"][place.min(3)].to_owned(), plain);
                match &from {
                    Some(from) => picture.lines.push(Written::With(
                        format!("vector {0} {own} from {0}", Self::tuple(size)),
                        parts.iter().chain(from).cloned().collect(),
                    )),
                    None => picture.lines.push(Written::With(
                        format!("vector {} {own}", Self::tuple(size)),
                        parts.clone(),
                    )),
                }
                let so_far: Vec<_> = arrows[..=place].to_vec();
                from = Some(Self::added(&so_far));
            }
        }
        picture.lines.push(Written::With(
            match label {
                Some(label) => format!("vector {} {label}", Self::tuple(size)),
                None => format!("vector {}", Self::tuple(size)),
            },
            whole,
        ));
        Some(picture)
    }

    /// `\vec{a} \cdot \vec{b}` and `\vec{a} \times \vec{b}` show both, and what stands on them.
    fn products(&mut self, side: &[Token]) -> Option<Picture> {
        let (factors, signs) = apart(trimmed(side), |token| {
            matches!(token, Token::Sign('·' | '×'))
        });
        let [a, b] = &factors[..] else { return None };
        let (a, b) = (self.arrow(a)?, self.arrow(b)?);
        if a.0.len() != b.0.len() {
            return None;
        }
        let size = a.0.len();
        let mut picture = Picture {
            used: a.0.iter().chain(&b.0).cloned().collect(),
            ..Default::default()
        };
        for (place, (parts, name)) in [&a, &b].into_iter().enumerate() {
            let name = name
                .as_deref()
                .map_or_else(|| ["a", "b"][place].to_owned(), plain);
            picture.lines.push(Written::With(
                format!("vector {} {name}", Self::tuple(size)),
                parts.clone(),
            ));
        }
        if signs == [Token::Sign('×')] && size == 3 {
            let (a, b) = (&a.0, &b.0);
            let times = |i: usize, j: usize| Expr::Mul(a[i].clone().into(), b[j].clone().into());
            let part = |i: usize, j: usize| {
                calculus::simplify(&Expr::Sub(times(i, j).into(), times(j, i).into()))
            };
            picture.lines.push(Written::With(
                format!("vector {} n", Self::tuple(3)),
                vec![part(1, 2), part(2, 0), part(0, 1)],
            ));
        }
        Some(picture)
    }

    /// `x = \cos t,\; y = \sin t`: a curve with a number running along it.
    fn traced(&mut self, all: &[Statement]) -> Option<Picture> {
        let mut parts: Vec<(String, Expr)> = Vec::new();
        let mut run = None;
        for statement in all {
            if !statement.equal() || statement.sides.len() != 2 {
                continue;
            }
            let left = &statement.sides[0];
            let (name, of) = match (lone(left), heading(left)) {
                (Some(name), _) => (name, None),
                (None, Some(heading)) if heading.of.len() == 1 && heading.primes == 0 => {
                    (heading.name, heading.of.first().cloned())
                }
                _ => continue,
            };
            if !matches!(name.as_str(), "x" | "y" | "z") {
                continue;
            }
            let right = self.expr(&statement.sides[1])?;
            run = run.or(of);
            parts.push((name, right));
        }
        let names: Vec<&str> = parts.iter().map(|(name, _)| name.as_str()).collect();
        if names != ["x", "y"] && names != ["x", "y", "z"] {
            return None;
        }
        let axes = ["x", "y", "z"].map(|name| self.symbols.index(name));
        if parts
            .iter()
            .any(|(_, part)| axes.iter().any(|axis| part.mentions(*axis)))
        {
            return None;
        }
        let run = run.map(|name| self.symbols.index(&name)).or_else(|| {
            let shared: Vec<usize> = parts[0]
                .1
                .variables()
                .into_iter()
                .filter(|index| parts[1].1.mentions(*index))
                .collect();
            let preferred = ["t", "\\theta", "\\varphi", "\\phi", "s", "u"];
            preferred
                .iter()
                .find_map(|name| {
                    shared
                        .iter()
                        .copied()
                        .find(|index| self.symbols.name(*index) == *name)
                })
                .or_else(|| shared.last().copied())
        })?;
        let parts: Vec<Expr> = parts.into_iter().map(|(_, part)| part).collect();
        let mut picture = Picture {
            used: parts.clone(),
            running: vec![run],
            ..Default::default()
        };
        // Without a wave there is no reason to stop after one turn.
        let waves = parts.iter().any(|part| {
            part.any(&|part| matches!(part, Expr::Call(func, _) if func.is_trigonometric()))
        });
        if !waves {
            picture.ranges.push((run, -5., 5.));
        }
        picture
            .lines
            .push(Written::With(Self::tuple(parts.len()), parts));
        Some(picture)
    }

    /// Several equations about the same two or three letters: every one of them, and where they
    /// meet.
    fn system(&mut self, all: &[Statement]) -> Option<Picture> {
        if all.len() < 2 {
            return None;
        }
        let mut lines = Vec::new();
        let mut used: Vec<Expr> = Vec::new();
        let mut names: Vec<usize> = Vec::new();
        for statement in all {
            if statement.sides.len() < 2 {
                return None;
            }
            // Definitions such as a = 2 aren't part of it, nor are f(x) = … and g(x) = ….
            if lone(&statement.sides[0]).is_some()
                && self.known.value(&statement.sides[1]).is_some()
            {
                continue;
            }
            let sides: Vec<Expr> = statement
                .sides
                .iter()
                .map(|side| self.expr(side))
                .collect::<Option<_>>()?;
            for index in sides.iter().flat_map(Expr::variables) {
                if !names.contains(&index) {
                    names.push(index);
                }
            }
            let signs: Vec<&str> = statement
                .signs
                .iter()
                .map(|sign| match sign {
                    '=' | '≈' => " = ",
                    '<' => " < ",
                    '≤' => " <= ",
                    '>' => " > ",
                    '≥' => " >= ",
                    _ => "",
                })
                .collect();
            if signs.contains(&"") {
                return None;
            }
            let mut text = "{}".to_owned();
            for sign in signs {
                text.push_str(sign);
                text.push_str("{}");
            }
            used.extend(sides.iter().cloned());
            lines.push(Written::With(text, sides));
        }
        if lines.len() < 2 {
            return None;
        }
        // x, y, z and the like are unknowns; other letters are given.
        let position = |name: &str| {
            names
                .iter()
                .copied()
                .find(|index| self.symbols.name(*index) == name)
        };
        let mut axes: Vec<usize> = ["x", "y", "z"].iter().filter_map(|n| position(n)).collect();
        if axes.is_empty() {
            axes = match names[..] {
                [_, _] => names.clone(),
                _ => return None,
            };
        }
        // Each equation has to say something about them.
        if axes.len() < 2 {
            return None;
        }
        let letters: Vec<String> = axes
            .iter()
            .map(|index| plain(self.symbols.name(*index)))
            .collect();
        if letters != ["x", "y"] && letters != ["x", "y", "z"] {
            lines.insert(0, Written::Text(format!("axes {}", letters.join(", "))));
        }
        Some(Picture {
            lines,
            used,
            axes,
            ..Default::default()
        })
    }

    /// The imaginary unit, when the right side can only mean one.
    fn unit(&mut self, left: Option<&str>, imaginary: bool, right: &Expr) -> Option<usize> {
        let unit = ["j", "i"]
            .iter()
            .map(|name| self.symbols.index(name))
            .find(|index| right.mentions(*index))?;
        let turning = right.any(&|part| match part {
            Expr::Pow(base, power) => {
                **base == Expr::Num(std::f64::consts::E) && power.mentions(unit)
            }
            Expr::Call(Func::Exp, power) => power.mentions(unit),
            _ => false,
        });
        let waves = right
            .variables()
            .iter()
            .any(|index| matches!(self.symbols.name(*index), "\\omega" | "f"));
        let named = left.is_some_and(|name| {
            let name = name.split('_').next().unwrap_or(name);
            matches!(name, "z" | "w" | "Z" | "H" | "G" | "Y")
                || (waves && self.symbols.name(unit) == "j")
        });
        (imaginary || turning || named).then_some(unit)
    }

    /// One relation between letters.
    fn relation(&mut self, statement: &Statement) -> Option<What> {
        let (sides, signs) = (&statement.sides, &statement.signs);
        if sides.len() == 1 {
            return self.bare(&sides[0]);
        }
        // x ↦ x², with or without a name in front.
        if let Some(place) = signs.iter().position(|sign| *sign == '↦') {
            let (before, _) = apart(&sides[place], |token| {
                matches!(token, Token::Sign(':' | ',') | Token::Text(_))
            });
            let over = lone(before.last()?)?;
            let right = self.expr(&sides[place + 1])?;
            let name = before
                .first()
                .filter(|_| before.len() > 1)
                .and_then(|part| lone(part))
                .unwrap_or_else(|| if over == "x" { "y" } else { "f" }.into());
            let [up, over] = [name, over].map(|name| self.symbols.index(&name));
            return self.law(
                Expr::Var(up),
                vec![right],
                None,
                Some((up, vec![over])),
                false,
            );
        }
        if !statement.equal() {
            return self.inequality(statement);
        }
        let heading = heading(&sides[0]).filter(|heading| heading.at.is_none());
        let mut whole = false;
        let mut given = None;
        let mut imaginary = false;
        let left = match heading {
            Some(heading) => {
                whole = heading.whole;
                imaginary = heading.imaginary;
                let name = format!("{}{}", heading.name, "'".repeat(heading.primes));
                // The definition of f doesn't use what the note says about f.
                self.symbols.functions.remove(&heading.name);
                let up = self.symbols.index(&name);
                let of = heading.of.iter().map(|of| self.symbols.index(of)).collect();
                given = Some((up, of));
                Expr::Var(up)
            }
            None => match self.sequence(&sides[0], &sides[1]) {
                Some((up, over)) => {
                    whole = true;
                    given = Some((up, vec![over]));
                    Expr::Var(up)
                }
                None => {
                    if let Some(name) = lone(&sides[0]) {
                        self.symbols.functions.remove(&name);
                        let up = self.symbols.index(&name);
                        given = Some((up, Vec::new()));
                        Expr::Var(up)
                    } else {
                        self.expr(&sides[0])?
                    }
                }
            },
        };
        let (right, other) = sides[1..].iter().find_map(|side| self.branches(side))?;
        let mut rights = vec![right];
        for side in &sides[2..] {
            if let Some(step) = self.expr(side)
                && !rights.contains(&step)
            {
                rights.push(step);
            }
        }
        if imaginary {
            let name = self.symbols.name(given.as_ref()?.0).to_owned();
            let unit = self.unit(Some(&name), true, &rights[0]);
            return self.complex(given?, rights.remove(0), unit?);
        }
        if let Some((up, of)) = &given {
            let name = self.symbols.name(*up).to_owned();
            if let Some(unit) = self.unit(Some(&name), false, &rights[0]) {
                let free = rights[0].variables().into_iter().any(|index| index != unit);
                if free {
                    return self.complex((*up, of.clone()), rights.remove(0), unit);
                }
                // z = 3 + 4i is a place in the plane.
                return Some(What::Picture(Picture {
                    lines: vec![Written::With("z = {}".into(), vec![rights.remove(0)])],
                    axes: vec![*up, unit],
                    ..Default::default()
                }));
            }
        }
        self.law(left, rights, other, given, whole)
    }

    /// `a_n = \frac{1}{n}`: the subscript counts.
    fn sequence(&mut self, left: &[Token], right: &[Token]) -> Option<(usize, usize)> {
        let [Token::Word(name), Token::Sub(sub)] = trimmed(left) else {
            return None;
        };
        if !matches!(sub.as_str(), "n" | "k" | "m") {
            return None;
        }
        let over = self.symbols.index(sub);
        let right = self.expr(right)?;
        right
            .mentions(over)
            .then(|| (self.symbols.index(name), over))
    }

    /// A formula on its own, such as x² + 3x.
    fn bare(&mut self, side: &[Token]) -> Option<What> {
        let (right, other) = self.branches(side)?;
        let letters = right.variables();
        let over = ["x", "t", "\\theta", "\\varphi", "\\phi", "n", "k"]
            .iter()
            .find_map(|name| {
                letters
                    .iter()
                    .copied()
                    .find(|index| self.symbols.name(*index) == *name)
            });
        // Σ 1/n² has its partial sums.
        if letters.is_empty() {
            return self.partial_sums(&right);
        }
        let over = over?;
        if right.size() < 3 {
            return None;
        }
        let up = if self.symbols.name(over) == "x" {
            "y"
        } else {
            "f"
        };
        let up = self.symbols.index(up);
        if right.mentions(up) {
            // x² + y² is a height over the plane.
            let z = self.symbols.index("z");
            return self.law(
                Expr::Var(z),
                vec![right],
                None,
                Some((z, vec![over, up])),
                false,
            );
        }
        self.law(
            Expr::Var(up),
            vec![right],
            other,
            Some((up, vec![over])),
            false,
        )
    }

    /// The same formula with every endless sum in it stopped at `to`.
    fn stopped(&mut self, expr: &Expr, to: usize) -> Option<Expr> {
        let two = |a: Option<Expr>, b: Option<Expr>, old: (&Expr, &Expr)| {
            (a.is_some() || b.is_some()).then(|| {
                (
                    Box::new(a.unwrap_or_else(|| old.0.clone())),
                    Box::new(b.unwrap_or_else(|| old.1.clone())),
                )
            })
        };
        Some(match expr {
            Expr::Neg(a) => Expr::Neg(self.stopped(a, to)?.into()),
            Expr::Call(func, a) => Expr::Call(*func, self.stopped(a, to)?.into()),
            Expr::Add(a, b)
            | Expr::Sub(a, b)
            | Expr::Mul(a, b)
            | Expr::Div(a, b)
            | Expr::Pow(a, b) => {
                let (left, right) = (self.stopped(a, to), self.stopped(b, to));
                let (left, right) = two(left, right, (a, b))?;
                match expr {
                    Expr::Add(..) => Expr::Add(left, right),
                    Expr::Sub(..) => Expr::Sub(left, right),
                    Expr::Mul(..) => Expr::Mul(left, right),
                    Expr::Div(..) => Expr::Div(left, right),
                    _ => Expr::Pow(left, right),
                }
            }
            Expr::Total(total)
                if total.kind != Kind::Integral
                    && matches!(total.to, Expr::Num(end) if end.is_infinite()) =>
            {
                let mut so_far = total.clone();
                so_far.to = Expr::Var(to);
                // A counter called n would hide the n it runs up to.
                if self.symbols.name(so_far.over) == self.symbols.name(to) {
                    let k = self.symbols.index("k");
                    so_far.body = so_far
                        .body
                        .with(&|index| (index == total.over).then_some(Expr::Var(k)));
                    so_far.over = k;
                }
                Expr::Total(so_far)
            }
            _ => return None,
        })
    }

    /// How a series comes closer to its value.
    fn partial_sums(&mut self, series: &Expr) -> Option<What> {
        let n = self.symbols.index("n");
        let so_far = self.stopped(series, n)?;
        Some(What::Picture(Picture {
            lines: vec![Written::With("S(n) = {}".into(), vec![so_far])],
            axes: vec![n],
            ranges: vec![(n, 0., 20.)],
            ..Default::default()
        }))
    }

    fn law(
        &mut self,
        left: Expr,
        mut rights: Vec<Expr>,
        other: Option<Expr>,
        given: Option<(usize, Vec<usize>)>,
        whole: bool,
    ) -> Option<What> {
        let right = rights.remove(0);
        // An endless sum is cut off where a slider says.
        let mut steps = rights;
        let (mut left, mut right) = (left, right);
        if [&left, &right]
            .iter()
            .all(|side| side.variables().is_empty())
        {
            return self
                .partial_sums(&left)
                .or_else(|| self.partial_sums(&right));
        }
        let last = self.symbols.index("N");
        let mut cut = false;
        for side in [&mut left, &mut right].into_iter().chain(&mut steps) {
            if let Some(stopped) = self.stopped(side, last) {
                *side = stopped;
                cut = true;
            }
        }
        let mut letters: Vec<usize> = Vec::new();
        for index in left
            .variables()
            .into_iter()
            .chain(right.variables())
            .chain(steps.iter().flat_map(Expr::variables))
        {
            if !letters.contains(&index) && !self.symbols.name(index).contains('\'') {
                letters.push(index);
            }
        }
        let names: Vec<String> = letters
            .iter()
            .map(|index| plain(self.symbols.name(*index)))
            .collect();
        letters.retain(|index| {
            let name = plain(self.symbols.name(*index));
            constant(&name, &names).is_none_or(|(_, fixed)| !fixed) && !(cut && *index == last)
        });
        if let Some((up, _)) = &given {
            // R = 4.7 kΩ says something and draws nothing, nor does F₁ = F₂.
            if letters.iter().all(|index| index == up) || matches!(right, Expr::Var(_)) {
                return None;
            }
            // r = 1 + cos θ goes around.
            let turned = right.variables().into_iter().find(|index| {
                matches!(self.symbols.name(*index), "\\theta" | "\\varphi" | "\\phi")
            });
            let name = self.symbols.name(*up).to_owned();
            if let Some(over) = turned.filter(|_| {
                matches!(name.as_str(), "r" | "\\rho")
                    && !right
                        .variables()
                        .iter()
                        .any(|index| matches!(self.symbols.name(*index), "x" | "y" | "t"))
            }) {
                let waves = right.any(&|part| {
                    matches!(part, Expr::Call(func, a) if func.is_trigonometric()
                        && a.mentions(over))
                });
                let theta = self.symbols.index("\\theta");
                let right = right.with(&|index| (index == over).then_some(Expr::Var(theta)));
                return Some(What::Picture(Picture {
                    used: vec![right.clone()],
                    lines: vec![Written::With("r = {}".into(), vec![right])],
                    running: vec![theta],
                    ranges: if waves {
                        Vec::new()
                    } else {
                        vec![(theta, 0., 6. * std::f64::consts::PI)]
                    },
                    ..Default::default()
                }));
            }
        } else if letters.len() == 1 {
            return self.unknown(letters[0], left, right);
        }
        if letters.is_empty() {
            return None;
        }
        Some(What::Law(Law {
            left,
            right,
            other,
            steps,
            given,
            letters,
            unit: None,
            whole,
        }))
    }

    /// An equation with one unknown: both sides, which meet at its solutions.
    fn unknown(&mut self, over: usize, left: Expr, right: Expr) -> Option<What> {
        let name = plain(self.symbols.name(over));
        let zero = |side: &Expr| *side == Expr::Num(0.);
        let mut picture = Picture {
            axes: vec![over],
            used: vec![left.clone(), right.clone()],
            ..Default::default()
        };
        if name == "z" {
            // Solutions among the complex numbers, or a set of them.
            picture.lines = vec![Written::With("{} = {}".into(), vec![left, right])];
            return Some(What::Picture(picture));
        }
        if zero(&left) || zero(&right) {
            let side = if zero(&left) { right } else { left };
            picture.lines = vec![self.drawn(over, side)];
        } else {
            picture.lines = vec![
                Written::With(format!("f({name}) = {{}}"), vec![left]),
                Written::With(format!("g({name}) = {{}}"), vec![right]),
            ];
        }
        Some(What::Picture(picture))
    }

    fn inequality(&mut self, statement: &Statement) -> Option<What> {
        let sides: Vec<Expr> = statement
            .sides
            .iter()
            .map(|side| self.expr(side))
            .collect::<Option<_>>()?;
        let mut text = "{}".to_owned();
        for sign in &statement.signs {
            text.push_str(match sign {
                '=' | '≈' => " = {}",
                '<' => " < {}",
                '≤' => " <= {}",
                '>' => " > {}",
                '≥' => " >= {}",
                _ => return None,
            });
        }
        let mut letters: Vec<usize> = Vec::new();
        for index in sides.iter().flat_map(Expr::variables) {
            if !letters.contains(&index) {
                letters.push(index);
            }
        }
        let named = |name: &str| {
            letters
                .iter()
                .copied()
                .find(|index| self.symbols.name(*index) == name)
        };
        let mut picture = Picture {
            used: sides.clone(),
            ..Default::default()
        };
        if let Some(z) = named("z") {
            let i = named("i").or(named("j"));
            picture.axes = std::iter::once(z).chain(i).collect();
            picture.lines = vec![Written::With(text, sides)];
            return Some(What::Picture(picture));
        }
        let axes: Vec<usize> = match (named("x"), named("y"), &letters[..]) {
            (Some(x), Some(y), _) => vec![x, y],
            (Some(x), None, _) => vec![x],
            (_, _, [one]) => vec![*one],
            (_, _, [one, two]) => vec![*two, *one],
            _ => return None,
        };
        if let [over] = axes[..] {
            // Where one side is below the other, with both of them drawn.
            let name = plain(self.symbols.name(over));
            if name != "x" {
                picture.lines.push(Written::Text(format!("axes {name}, y")));
            }
            picture.lines.push(Written::With(text, sides.clone()));
            for (side, letter) in sides.iter().zip(["f", "g", "h"]) {
                if side.size() > 1 && !matches!(side, Expr::Neg(_)) {
                    picture.lines.push(Written::With(
                        format!("{letter}({name}) = {{}}"),
                        vec![side.clone()],
                    ));
                }
            }
            picture.axes = axes;
            return Some(What::Picture(picture));
        }
        let names: Vec<String> = axes
            .iter()
            .map(|index| plain(self.symbols.name(*index)))
            .collect();
        if names != ["x", "y"] {
            picture
                .lines
                .push(Written::Text(format!("axes {}", names.join(", "))));
        }
        picture.lines.push(Written::With(text, sides));
        picture.axes = axes;
        Some(What::Picture(picture))
    }

    /// `H(j\omega) = \frac{1}{1 + j\omega RC}`: its size and angle are what draws.
    fn complex(
        &mut self,
        (up, mut of): (usize, Vec<usize>),
        right: Expr,
        unit: usize,
    ) -> Option<What> {
        crate::formula::complex::parts(&right, unit)?;
        let letters: Vec<usize> = right
            .variables()
            .into_iter()
            .filter(|index| *index != unit)
            .collect();
        if of.is_empty() {
            let waves = letters
                .iter()
                .copied()
                .find(|index| matches!(self.symbols.name(*index), "\\omega" | "f" | "t"));
            of = vec![waves.or(letters.first().copied())?];
        }
        Some(What::Law(Law {
            left: Expr::Var(up),
            right,
            other: None,
            steps: Vec::new(),
            given: Some((up, of)),
            letters: std::iter::once(up).chain(letters).collect(),
            unit: Some(unit),
            whole: false,
        }))
    }
}

/// Constants of nature, where the letters around them leave no doubt. The second part says that
/// the value is no slider.
fn constant(name: &str, letters: &[String]) -> Option<(f64, bool)> {
    let has = |other: &str| letters.iter().any(|letter| letter == other);
    let any = |others: &[&str]| others.iter().any(|other| has(other));
    Some(match name {
        "epsilon_0" => (8.854_187_812_8e-12, true),
        "mu_0" if !has("sigma") => (1.256_637_062_12e-6, true),
        "k_B" => (1.380_649e-23, true),
        "N_A" => (6.022_140_76e23, true),
        "hbar" => (1.054_571_817e-34, true),
        "h" if any(&["f", "nu"]) && any(&["E", "W", "W_A", "E_kin"]) => (6.626_070_15e-34, true),
        "h" if has("lambda") && any(&["p", "m"]) => (6.626_070_15e-34, true),
        "c_0" => (299_792_458., true),
        "c" if has("E") && any(&["m", "m_0", "Delta_m"]) => (299_792_458., true),
        "c" if has("lambda") && any(&["f", "nu"]) => (299_792_458., true),
        "R" if has("T") && any(&["n", "n_0"]) && any(&["p", "P", "V"]) => (8.314_462_618, true),
        "G" if any(&["r", "R", "d"]) && any(&["m", "M", "m_1", "m_2"]) => (6.674_3e-11, true),
        "g" if any(&["m", "h", "t", "l", "L", "v", "v_0", "rho"]) => (9.81, false),
        _ => return None,
    })
}

/// Rounds a range up to something people would have chosen.
fn nice(value: f64) -> f64 {
    if value <= 0. || !value.is_finite() {
        return value;
    }
    let size = 10_f64.powf(value.log10().floor());
    [1., 1.5, 2., 2.5, 3., 4., 5., 6., 8., 10.]
        .iter()
        .map(|step| step * size)
        .find(|step| *step >= value * 0.999)
        .unwrap_or(size * 10.)
}

/// How far along a curve is worth seeing: past its zeros and turning points, or until it has
/// bent, but not so far that waves run together. `None` when it looks the same at every scale.
fn reach(f: &mut dyn FnMut(f64) -> f64) -> Option<f64> {
    const STEPS: usize = 160;
    let mut features: Vec<(f64, f64)> = Vec::new();
    let mut bends: Vec<(f64, f64)> = Vec::new();
    for decade in -16..=16 {
        let scale = 10_f64.powf(f64::from(decade) / 2.);
        let xs: Vec<f64> = (1..=STEPS)
            .map(|i| scale * i as f64 / STEPS as f64)
            .collect();
        let ys: Vec<f64> = xs.iter().map(|x| f(*x)).collect();
        let (low, high) = ys
            .iter()
            .filter(|y| y.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| {
                (a.min(*y), b.max(*y))
            });
        let span = high - low;
        if !(span > 0. && span.is_finite()) {
            continue;
        }
        let straight = span <= low.abs().max(high.abs()) * 1e-9;
        if !straight && ys.iter().all(|y| y.is_finite()) {
            let (first, last) = (ys[0], ys[STEPS - 1]);
            let bend = ys
                .iter()
                .enumerate()
                .map(|(i, y)| {
                    let line = first + (last - first) * i as f64 / (STEPS - 1) as f64;
                    (y - line).abs() / span
                })
                .fold(0_f64, f64::max);
            bends.push((scale, bend));
        }
        // Only what is new at this scale, and big enough to be more than rounding.
        for i in 1..STEPS - 1 {
            if xs[i] < scale * 0.32 || straight {
                continue;
            }
            let (a, b, c) = (ys[i - 1], ys[i], ys[i + 1]);
            if !(a.is_finite() && b.is_finite() && c.is_finite()) {
                continue;
            }
            let size = span * 1e-5;
            let turns = (b - a) * (c - b) < 0. && (b - a).abs() + (c - b).abs() > size;
            let crosses =
                (a < 0.) != (b < 0.) && (a - b).abs() > size && (b - a).abs() < span * 0.5;
            if turns || crosses {
                features.push((xs[i], if turns { b.abs() } else { 0. }));
            }
        }
        if features.len() > 60 {
            break;
        }
    }
    features.sort_by(|a, b| a.0.total_cmp(&b.0));
    features.dedup_by(|a, b| (a.0 - b.0).abs() < b.0 * 0.012);
    match &features[..] {
        [] => {}
        [.., last] if features.len() < 7 => return Some(last.0 * 1.6),
        many => {
            // A wave that dies away is shown until little is left of it.
            let highest = many.iter().map(|f| f.1).fold(0_f64, f64::max);
            let place = many.iter().rposition(|f| f.1 > highest * 0.06).unwrap_or(3);
            return Some(if place + 6 < many.len() && place < 40 {
                many[place].0 * 1.1
            } else {
                many[3].0 * 1.02
            });
        }
    }
    let (least, most) = bends
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (_, bend)| {
            (a.min(*bend), b.max(*bend))
        });
    if most - least < 0.2 {
        return None;
    }
    let middle = (least + most) / 2.;
    bends.windows(2).find_map(|pair| {
        let [(a, from), (b, to)] = [pair[0], pair[1]];
        ((from < middle) != (to < middle)).then(|| {
            let share = (middle - from) / (to - from);
            a * (b / a).powf(share)
        })
    })
}

impl Equation {
    /// The names of the letters as a plot block types them. x, y and z mean the axes there, so
    /// anywhere else they get a different name.
    fn names(&self, axes: &[usize]) -> Vec<String> {
        let mut taken: Vec<String> = Vec::new();
        (0..self.symbols.names.len())
            .map(|index| {
                let mut name = plain(self.symbols.name(index));
                if self.symbols.is_counter(index) {
                    return name;
                }
                if matches!(name.as_str(), "x" | "y" | "z") && !axes.contains(&index) {
                    name.push('0');
                }
                while taken.contains(&name) {
                    name.push('_');
                }
                taken.push(name.clone());
                name
            })
            .collect()
    }

    fn name(&self, index: usize) -> String {
        plain(self.symbols.name(index))
    }

    /// The letters there are to choose from: what can be drawn upwards, and what across.
    pub fn choices(&self) -> Option<(Vec<String>, Vec<String>)> {
        let What::Law(law) = &self.what else {
            return None;
        };
        let letters: Vec<String> = law.letters.iter().map(|index| self.name(*index)).collect();
        if law.unit.is_some() {
            let name = self.name(law.given.as_ref()?.0);
            let up = [
                format!("|{name}|"),
                format!("|{name}| in dB"),
                format!("angle of {name}"),
            ];
            return Some((up.to_vec(), letters[1..].to_vec()));
        }
        (letters.len() > 1 && !law.whole).then(|| (letters.clone(), letters))
    }

    /// The first graph to show.
    pub fn start(&self) -> Choice {
        let none = Choice {
            up: String::new(),
            across: String::new(),
            depth: None,
        };
        let What::Law(law) = &self.what else {
            return none;
        };
        let Some((upward, across)) = self.first(law) else {
            return none;
        };
        let up = if law.unit.is_some() {
            format!("|{}|", self.name(upward))
        } else {
            self.name(upward)
        };
        let depth = match &law.given {
            Some((_, of)) if of.len() == 2 => Some(self.name(of[1])),
            _ => {
                // x, y and z together are a surface.
                let named = |name: &str| {
                    law.letters
                        .iter()
                        .any(|index| self.symbols.name(*index) == name)
                };
                (named("x") && named("y") && named("z") && law.unit.is_none())
                    .then(|| "y".to_owned())
            }
        };
        Choice {
            up: if depth.as_deref() == Some("y") && up == "y" {
                "z".into()
            } else {
                up
            },
            across: self.name(across),
            depth,
        }
    }

    /// The letters that say most on the vertical and the horizontal axis.
    fn first(&self, law: &Law) -> Option<(usize, usize)> {
        if let Some((up, of)) = &law.given
            && let Some(first) = of.first()
        {
            return Some((*up, *first));
        }
        // sin α over sin β: one angle over the other.
        let angle = |side: &Expr| {
            side.variables().into_iter().find(|index| {
                side.any(&|part| {
                    matches!(part, Expr::Call(func, a)
                        if func.is_trigonometric() && a.mentions(*index))
                })
            })
        };
        if let (None, Some(first), Some(second)) = (&law.given, angle(&law.left), angle(&law.right))
            && first != second
        {
            return Some((second, first));
        }
        let named = |name: &str| {
            law.letters
                .iter()
                .copied()
                .find(|index| self.symbols.name(*index) == name)
        };
        let up = match &law.given {
            Some((up, _)) => *up,
            // y, or the letter the left side is about.
            None => named("y").filter(|_| named("x").is_some()).or_else(|| {
                law.left
                    .variables()
                    .into_iter()
                    .chain(law.right.variables())
                    .find(|index| law.letters.contains(index))
            })?,
        };
        Some((up, self.across(law, up)?))
    }

    fn across(&self, law: &Law, up: usize) -> Option<usize> {
        let solved = if law.given.is_some() {
            Some(law.right.clone())
        } else {
            calculus::isolate(&law.left, &law.right, up)
        };
        let letters: Vec<usize> = law
            .letters
            .iter()
            .copied()
            .filter(|index| *index != up)
            .collect();
        for name in ["x", "t", "\\theta", "\\varphi", "\\phi", "\\omega"] {
            if let Some(index) = letters
                .iter()
                .find(|index| self.symbols.name(**index) == name)
            {
                return Some(*index);
            }
        }
        // One the note gives no value for, where the curve bends, further right in the formula.
        let open = |index: &usize| {
            !self.values.contains_key(self.symbols.name(*index)) && self.name(*index) != "g"
        };
        let bends = |index: &usize| {
            solved
                .as_ref()
                .and_then(|side| calculus::known_derivative(side, *index))
                .is_some_and(|slope| slope.mentions(*index))
        };
        let unknown: Vec<usize> = letters.iter().copied().filter(open).collect();
        let pool = if unknown.is_empty() {
            &letters
        } else {
            &unknown
        };
        pool.iter()
            .rev()
            .find(|index| bends(index))
            .or(pool.last())
            .copied()
    }

    fn find(&self, law: &Law, name: &str) -> Option<usize> {
        law.letters
            .iter()
            .copied()
            .find(|index| self.name(*index) == name)
    }

    fn picture(&self, choice: &Choice) -> Option<Picture> {
        let law = match &self.what {
            What::Picture(picture) => {
                return Some(Picture {
                    lines: picture
                        .lines
                        .iter()
                        .map(|line| match line {
                            Written::Text(text) => Written::Text(text.clone()),
                            Written::With(text, parts) => {
                                Written::With(text.clone(), parts.clone())
                            }
                        })
                        .collect(),
                    used: picture.used.clone(),
                    axes: picture.axes.clone(),
                    running: picture.running.clone(),
                    ranges: picture.ranges.clone(),
                    log: picture.log,
                });
            }
            What::Law(law) => law,
        };
        let across = self.find(law, &choice.across)?;
        let mut picture = Picture {
            axes: vec![across],
            ..Default::default()
        };
        let a = self.name(across);
        if law.unit.is_some() {
            let (up, right) = (law.given.as_ref()?.0, law.right.clone());
            let name = self.name(up);
            let line = if choice.up.starts_with("angle") {
                format!("phi_{name}({a}) = arg({{}})")
            } else if choice.up.ends_with("dB") {
                format!("{name}_dB({a}) = 20log(abs({{}}))")
            } else {
                format!("{name}({a}) = abs({{}})")
            };
            picture.log = matches!(self.symbols.name(across), "\\omega" | "f");
            picture.used = vec![right.clone()];
            picture.lines = vec![Written::With(line, vec![right])];
            return Some(picture);
        }
        let up = self.find(law, &choice.up)?;
        let depth = match &choice.depth {
            Some(name) => Some(self.find(law, name)?),
            None => None,
        };
        if up == across || Some(up) == depth || depth == Some(across) {
            return None;
        }
        picture.axes.extend(depth);
        let (names, over) = (self.name(up), depth.map(|index| self.name(index)));
        // The formulas for the letter on the vertical axis.
        let own = law.left == Expr::Var(up) && !law.right.mentions(up);
        let plane = [across, up].map(|index| self.symbols.name(index).to_owned());
        let curve = depth.is_none() && (plane == ["x", "y"] || plane == ["y", "x"]);
        let several = |var: usize| {
            [&law.left, &law.right].iter().any(|side| {
                side.any(&|part| match part {
                    Expr::Pow(base, power) => {
                        base.mentions(var)
                            && matches!(**power, Expr::Num(n) if n.fract() == 0. && n % 2. == 0.)
                    }
                    Expr::Call(func, inside) => {
                        inside.mentions(var)
                            && (func.is_trigonometric() || matches!(func, Func::Abs | Func::Cosh))
                    }
                    _ => false,
                })
            })
        };
        let mut formulas: Vec<Expr> = Vec::new();
        if own {
            formulas.push(law.right.clone());
            formulas.extend(law.other.clone());
            formulas.extend(law.steps.iter().filter(|step| !step.mentions(up)).cloned());
        } else if law.right == Expr::Var(up) && !law.left.mentions(up) {
            formulas.push(law.left.clone());
        } else if !(curve || depth.is_some()) || !several(up) {
            formulas.extend(calculus::isolate(&law.left, &law.right, up));
            if let Some(other) = &law.other {
                formulas.extend(calculus::isolate(&law.left, other, up));
            }
        }
        if formulas.is_empty() {
            // Every point where both sides are equal.
            let known = ["x", "y", "z"];
            let axes = [Some(across), depth.or(Some(up)), depth.and(Some(up))];
            let axes: Vec<String> = axes
                .iter()
                .flatten()
                .map(|index| self.name(*index))
                .collect();
            if axes.iter().zip(known).any(|(own, known)| own != known) {
                picture
                    .lines
                    .push(Written::Text(format!("axes {}", axes.join(", "))));
            }
            picture.axes.push(up);
            picture.used = vec![law.left.clone(), law.right.clone()];
            picture.lines.push(Written::With(
                "{} = {}".into(),
                vec![law.left.clone(), law.right.clone()],
            ));
            return Some(picture);
        }
        // Steps that say the same are one curve.
        let values = self.values_for(&formulas, &picture.axes);
        let mut kept: Vec<Expr> = Vec::new();
        for formula in formulas {
            if !kept
                .iter()
                .any(|own| self.same(own, &formula, across, &values))
            {
                kept.push(formula);
            }
        }
        let count = kept.len();
        for (place, formula) in kept.iter().enumerate() {
            let own = if count == 1 {
                names.clone()
            } else {
                format!("{names}{}", place + 1)
            };
            let whole = matches!(a.as_str(), "n" | "k");
            let line = match &over {
                Some(over) => format!("{own}({a}, {over}) = {{}}"),
                None if a == "x" && names == "y" => "y = {}".to_owned(),
                // A line over n is a sequence, unless the axis is called n.
                None if whole && !law.whole => {
                    if place == 0 {
                        picture
                            .lines
                            .push(Written::Text(format!("axes {a}, {names}")));
                    }
                    format!("{own} = {{}}")
                }
                None => format!("{own}({a}) = {{}}"),
            };
            picture
                .lines
                .push(Written::With(line, vec![formula.clone()]));
        }
        if law.whole {
            picture.ranges.push((across, 0., 20.));
        }
        picture.used = kept;
        Some(picture)
    }

    /// Whether two formulas are the same curve, looked at in a few places.
    fn same(&self, a: &Expr, b: &Expr, over: usize, values: &[f64]) -> bool {
        let mut values = values.to_vec();
        let mut compared = 0;
        for at in [0.3, 0.9, 1.7, 2.6, 4.1, 7.3] {
            values[over] = at;
            let (a, b) = (a.eval(&values), b.eval(&values));
            if a.is_finite() && b.is_finite() {
                compared += 1;
                if (a - b).abs() > 1e-6 * (1. + a.abs()) {
                    return false;
                }
            }
        }
        compared > 1
    }

    /// The letters that need a value, in reading order.
    fn wanted(&self, used: &[Expr], axes: &[usize]) -> Vec<usize> {
        let mut wanted = Vec::new();
        for index in used.iter().flat_map(Expr::variables) {
            if !axes.contains(&index) && !wanted.contains(&index) {
                wanted.push(index);
            }
        }
        wanted
    }

    fn values_for(&self, used: &[Expr], axes: &[usize]) -> Vec<f64> {
        let mut values = vec![0.; self.symbols.names.len()];
        for index in self.wanted(used, axes) {
            values[index] = self.setting(index, used, axes).0;
        }
        values
    }

    /// Where a letter starts, how far it goes, its step, and whether it is no slider at all.
    fn setting(
        &self,
        index: usize,
        used: &[Expr],
        axes: &[usize],
    ) -> (f64, f64, f64, Option<f64>, bool) {
        let name = self.name(index);
        let letters: Vec<String> = used
            .iter()
            .flat_map(Expr::variables)
            .chain(axes.iter().copied())
            .chain(match &self.what {
                What::Law(law) => law.letters.clone(),
                What::Picture(_) => Vec::new(),
            })
            .map(|index| self.name(index))
            .collect();
        let has = |other: &str| letters.iter().any(|letter| letter == other);
        if let Some(value) = self.values.get(self.symbols.name(index)) {
            let (low, high) = if *value > 0. {
                (0., nice(value * 2.))
            } else if *value < 0. {
                (-nice(-value * 2.), 0.)
            } else {
                (-5., 5.)
            };
            return (*value, low, high, None, false);
        }
        if let Some((value, fixed)) = constant(&name, &letters) {
            return (value, 0., nice(value * 2.), None, fixed);
        }
        let one = Expr::Num(1.);
        // How often something happens is a whole number, a chance is between 0 and 1.
        let counts = used.iter().any(|f| {
            f.any(&|part| match part {
                Expr::Total(total) if total.kind != Kind::Integral => {
                    total.to.mentions(index) || total.from.mentions(index)
                }
                Expr::Factorial(a) => a.mentions(index),
                Expr::Pair(Func2::Choose, a, b) => a.mentions(index) || b.mentions(index),
                _ => false,
            })
        });
        let chance = name == "p"
            && used.iter().any(|f| {
                f.any(&|part| {
                    matches!(part, Expr::Sub(a, b) if **a == one && **b == Expr::Var(index))
                })
            });
        let power = matches!(name.as_str(), "n" | "m")
            && used
                .iter()
                .any(|f| f.any(&|part| matches!(part, Expr::Pow(_, b) if **b == Expr::Var(index))));
        let across = axes
            .first()
            .map(|axis| self.name(*axis))
            .unwrap_or_default();
        let limit = |lower: bool| {
            used.iter().any(|f| {
                f.any(&|part| {
                    matches!(part, Expr::Total(total) if total.kind == Kind::Integral
                        && if lower { &total.from } else { &total.to }.mentions(index))
                })
            })
        };
        // A constant that is only added on, such as the one of an integral.
        let added = name == "C"
            && used
                .iter()
                .any(|f| calculus::known_derivative(f, index) == Some(Expr::Num(1.)));
        let shift = (name.starts_with("phi") || name == "delta")
            && used.iter().any(|f| {
                f.any(&|part| {
                    matches!(part, Expr::Call(func, a)
                        if func.is_trigonometric() && a.mentions(index))
                })
            });
        if counts {
            (if name == "N" { 5. } else { 10. }, 0., 30., Some(1.), false)
        } else if chance {
            (0.5, 0., 1., None, false)
        } else if power {
            (2., 0., 10., Some(1.), false)
        } else if shift {
            use std::f64::consts::PI;
            (0., -PI, PI, None, false)
        } else if name == "mu" && has("sigma")
            || added
            || limit(true)
            || name == format!("{across}_0")
        {
            (0., -5., 5., None, false)
        } else if limit(false) {
            (2., 0., 10., None, false)
        } else if name == "sigma" && has("mu") {
            (1., 0.1, 5., None, false)
        } else if matches!(across.as_str(), "x" | "y" | "") {
            (1., -5., 5., None, false)
        } else {
            (1., 0., 10., None, false)
        }
    }

    /// The lines that draw the equation, without values for its letters.
    pub fn lines(&self, choice: &Choice) -> Vec<String> {
        let Some(picture) = self.picture(choice) else {
            return Vec::new();
        };
        let names = self.names(&picture.axes);
        self.written(&picture, &names)
    }

    fn written(&self, picture: &Picture, names: &[String]) -> Vec<String> {
        // A number running along a curve has one of two names there.
        let name = |index: usize| -> String {
            if picture.running.contains(&index) {
                let own = names[index].as_str();
                return if matches!(own, "theta" | "phi") {
                    "theta"
                } else {
                    "t"
                }
                .to_owned();
            }
            names[index].clone()
        };
        picture
            .lines
            .iter()
            .map(|line| match line {
                Written::Text(text) => text.clone(),
                Written::With(text, parts) => {
                    let mut parts = parts.iter();
                    let mut out = String::new();
                    let mut rest = text.as_str();
                    while let Some((before, after)) = rest.split_once("{}") {
                        out.push_str(before);
                        out.push_str(&parts.next().map_or_else(String::new, |p| p.plain(&name)));
                        rest = after;
                    }
                    out + rest
                }
            })
            .collect()
    }

    /// A plot block that draws the equation: the lines, a value for every other letter, and
    /// ranges that show something.
    pub fn source(&self, choice: &Choice) -> String {
        let Some(picture) = self.picture(choice) else {
            return String::new();
        };
        let names = self.names(&picture.axes);
        let mut lines = self.written(&picture, &names);
        let own: Vec<usize> = picture
            .axes
            .iter()
            .chain(&picture.running)
            .copied()
            .collect();
        for index in self.wanted(&picture.used, &own) {
            let (value, low, high, step, fixed) = self.setting(index, &picture.used, &own);
            let name = &names[index];
            if fixed {
                lines.push(format!("let {name} = {}", number(value)));
                continue;
            }
            let mut line = format!(
                "{name} = {} from {} to {}",
                number(value),
                bound(low),
                bound(high)
            );
            if let Some(step) = step {
                line.push_str(&format!(" step {}", number(step)));
            }
            lines.push(line);
        }
        if picture.log {
            lines.push("log x".into());
        }
        for (index, low, high) in self.ranges(&picture) {
            let name = if picture.running.contains(&index) {
                if matches!(names[index].as_str(), "theta" | "phi") {
                    "theta"
                } else {
                    "t"
                }
            } else {
                names[index].as_str()
            };
            lines.push(format!("{name} from {} to {}", bound(low), bound(high)));
        }
        lines.join("\n")
    }

    fn ranges(&self, picture: &Picture) -> Vec<(usize, f64, f64)> {
        let mut ranges = picture.ranges.clone();
        for (index, (low, high)) in &self.bounds {
            let own = picture.axes.contains(index) || picture.running.contains(index);
            if !own {
                continue;
            }
            let old = ranges.iter().position(|(own, ..)| own == index);
            let (from, to) = old.map_or((None, None), |at| {
                let (_, low, high) = ranges.swap_remove(at);
                (Some(low), Some(high))
            });
            let low = low.or(from);
            let high = high.or(to);
            let (low, high) = match (low, high) {
                (Some(low), Some(high)) => (low, high),
                (Some(low), None) => (low, low + 10.),
                (None, Some(high)) => (high - 10., high),
                (None, None) => continue,
            };
            if low < high {
                ranges.push((*index, low, high));
            }
        }
        let Some(across) = picture.axes.first().copied() else {
            return ranges;
        };
        // Only a curve over one letter can be looked at beforehand.
        let formulas: Vec<&Expr> = picture
            .lines
            .iter()
            .filter_map(|line| match line {
                Written::With(text, parts) if text.ends_with("= {}") || text.contains("({})") => {
                    parts.first()
                }
                _ => None,
            })
            .filter(|f| f.mentions(across) && picture.axes.len() == 1)
            .collect();
        if ranges.iter().any(|(index, ..)| *index == across) || formulas.is_empty() {
            return ranges;
        }
        let values = self.values_for(&picture.used, &picture.axes);
        let unit = match &self.what {
            What::Law(law) => law.unit,
            What::Picture(_) => None,
        };
        // Two sides of an equation meet where their difference is zero.
        let gap = match (&self.what, &formulas[..]) {
            (What::Picture(_), [a, b]) => {
                Some(Expr::Sub(Box::new((*a).clone()), Box::new((*b).clone())))
            }
            _ => None,
        };
        let formulas: Vec<&Expr> = formulas.into_iter().chain(gap.as_ref()).collect();
        // Sets of complex numbers show whole by themselves.
        if matches!(self.what, What::Picture(_)) && self.symbols.name(across) == "z" {
            return ranges;
        }
        let both = matches!(
            self.symbols.name(across),
            "x" | "\\theta" | "\\varphi" | "\\phi"
        );
        let mut far: Option<f64> = None;
        let mut turning = false;
        let mut sides = [false; 2];
        for f in formulas {
            let real = match unit {
                Some(unit) => {
                    let size = Expr::Call(Func::Abs, f.clone().into());
                    crate::formula::complex::made_real(&size, unit)
                }
                None => Some(f.clone()),
            };
            let Some(f) = real else { continue };
            turning |= spec_in_pi(&f, across);
            for (place, side) in [1., -1.].iter().enumerate().take(if both { 2 } else { 1 }) {
                let mut values = values.clone();
                let mut height = |x: f64| {
                    values[across] = x * side;
                    f.eval(&values)
                };
                sides[place] |= (1..40).any(|i| height(f64::from(i) * 0.25).is_finite());
                let found = reach(&mut height);
                if let Some(found) = found {
                    far = Some(far.map_or(found, |far| far.max(found)));
                }
            }
        }
        if picture.log {
            // Two decades on either side of where it bends.
            let middle = far.unwrap_or(10.) / 5.;
            let power = middle.log10().round();
            ranges.push((across, 10_f64.powf(power - 2.), 10_f64.powf(power + 2.)));
            return ranges;
        }
        if both {
            if turning && far.is_none_or(|far| (4. ..=13.).contains(&far)) {
                use std::f64::consts::TAU;
                ranges.push((across, -TAU, TAU));
                return ranges;
            }
            let near = far.filter(|far| (1e-3..=1e4).contains(far));
            let far = near.map(|far| nice(far.max(if far < 0.5 { 0. } else { 3. })));
            // ln x has nothing to show on the left.
            match (sides, far) {
                ([true, false], far) => {
                    let far = far.unwrap_or(10.);
                    ranges.push((across, -far * 0.1, far));
                }
                ([false, true], far) => {
                    let far = far.unwrap_or(10.);
                    ranges.push((across, -far, far * 0.1));
                }
                (_, Some(far)) => ranges.push((across, -far, far)),
                _ => {}
            }
            return ranges;
        }
        // α₁ in a sine is an angle.
        let name = self.name(across);
        if turning
            && ["theta_", "alpha", "beta", "gamma", "phi_"]
                .iter()
                .any(|angle| name.starts_with(angle))
        {
            ranges.push((across, 0., std::f64::consts::FRAC_PI_2));
            return ranges;
        }
        let known = self.values.get(self.symbols.name(across)).copied();
        let usual = known.filter(|v| *v > 0.).map_or(10., |v| nice(v * 2.));
        ranges.push((across, 0., far.map_or(usual, nice)));
        ranges
    }
}

/// Whether a wave in the bare letter is among it, which reads best in multiples of π.
fn spec_in_pi(f: &Expr, over: usize) -> bool {
    f.any(&|part| {
        matches!(part, Expr::Call(func, a) if func.is_trigonometric() && a.mentions(over)
            && !a.any(&|part| matches!(part, Expr::Num(value) if *value == std::f64::consts::PI)))
    })
}

/// A bound as people write it: multiples of π by name.
fn bound(value: f64) -> String {
    use std::f64::consts::PI;
    let turns = value / PI;
    if turns != 0. && turns.fract().abs() < 1e-12 && turns.abs() < 100. {
        return match turns {
            1. => "pi".into(),
            -1. => "-pi".into(),
            turns => format!("{turns}pi"),
        };
    }
    if turns == 0.5 {
        return "pi/2".into();
    }
    // Four digits are plenty for the edge of a graph.
    let size = 10_f64.powf(3. - value.abs().max(1e-300).log10().floor());
    number((value * size).round() / size)
}

/// The numbers of a table as a plot block: the first column across, a set of points and a best
/// fit for every further one. The first column may also be names, which don't draw.
pub fn table(header: &[String], rows: &[Vec<String>]) -> Option<String> {
    let value = |cell: &str| {
        let cell = cell.trim().trim_matches(['$', '*', ' ']);
        let cell = cell.replace("{,}", ".").replace('−', "-");
        let plain = if cell.matches(',').count() == 1 && !cell.contains('.') {
            cell.replace(',', ".")
        } else {
            cell
        };
        plain
            .parse::<f64>()
            .ok()
            .or_else(|| spec::constant(&plain))
            .filter(|value| value.is_finite())
    };
    let columns = header.len();
    if columns < 2 || rows.len() < 3 {
        return None;
    }
    let numbers: Vec<Vec<Option<f64>>> = rows
        .iter()
        .map(|row| {
            (0..columns)
                .map(|column| row.get(column).and_then(|cell| value(cell)))
                .collect()
        })
        .collect();
    let filled = |column: usize| {
        let count = numbers.iter().filter(|row| row[column].is_some()).count();
        count >= 3 && count * 3 >= numbers.len() * 2
    };
    if !filled(0) {
        return None;
    }
    // "U in V", "$I$ [mA]" and "Time (s)" name the axis without the unit.
    let name = |text: &str| {
        let text = text.replace(['$', '*'], "");
        let text = text
            .split(['[', '(', '/'])
            .next()
            .unwrap_or("")
            .split(" in ")
            .next()
            .unwrap_or("")
            .trim()
            .to_owned();
        let known = tokens(&text, Syntax::Latex);
        if let Some(name) = lone(&known) {
            return Some(plain(&name));
        }
        let word: String = text
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let word = word.trim_matches('_').to_owned();
        (word.starts_with(|c: char| c.is_ascii_alphabetic()) && word.len() < 20)
            .then(|| plain(&word))
    };
    let across = name(&header[0]).unwrap_or_else(|| "x".into());
    let mut lines = Vec::new();
    for column in (1..columns).filter(|column| filled(*column)).take(6) {
        let points: Vec<String> = numbers
            .iter()
            .filter_map(|row| Some(format!("({}, {})", exact(row[0]?), exact(row[column]?))))
            .collect();
        let up = name(&header[column])
            .filter(|up| *up != across)
            .unwrap_or_else(|| "y".into());
        lines.push(format!("points {up}({across}): {}", points.join(", ")));
        if points.len() > 3 {
            lines.push("fit".into());
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// A measured number with all its digits.
fn exact(value: f64) -> String {
    let text = format!("{value}");
    if text.len() > 16 { number(value) } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn drawn(latex: &str, notes: &[&str]) -> Vec<String> {
        let known = Known::read(notes.iter().enumerate().map(|(at, latex)| (at, *latex)));
        let equation =
            read(latex, &known, notes.len()).unwrap_or_else(|| panic!("nothing in {latex}"));
        let source = equation.source(&equation.start());
        let figure = spec::parse(&source);
        assert_eq!(figure.problems, [], "{latex} became\n{source}");
        assert!(
            figure.params.iter().all(|param| param.line.is_some()),
            "{latex} left letters open in\n{source}"
        );
        source.lines().map(str::to_owned).collect()
    }

    #[track_caller]
    fn is(latex: &str, expected: &[&str]) {
        assert_eq!(drawn(latex, &[]), expected, "{latex}");
    }

    #[test]
    fn functions_become_curves_with_sliders_for_the_other_letters() {
        is(
            "y = a\\sin(bx) + c",
            &[
                "y = a*sin(b*x) + c",
                "a = 1 from -5 to 5",
                "b = 1 from -5 to 5",
                "c = 1 from -5 to 5",
                "x from -2pi to 2pi",
            ],
        );
        is("f(x) = \\frac{1}{x}", &["f(x) = 1/x"]);
        is("x \\mapsto \\sqrt{x}", &["y = sqrt(x)", "x from -1 to 10"]);
        // f(x) elsewhere in the note isn't the f of a frequency.
        assert_eq!(
            drawn("E = h f", &["f(x) = x^2"])[..2],
            ["E(f) = h*f", "let h = 6.62607015*10^(-34)"]
        );
        assert_eq!(
            drawn("N(t) = N_0 e^{-\\lambda t}", &[])[0],
            "N(t) = N_0*e^(-lambda*t)"
        );
        is(
            "s(t) = v_0 t - \\frac{1}{2} g t^2",
            &[
                "s(t) = v_0*t - 1/2*g*t^2",
                "v_0 = 1 from 0 to 10",
                "g = 9.81 from 0 to 20",
                "t from 0 to 0.4",
            ],
        );
        assert_eq!(drawn("x^2 - 4x + 3", &[])[0], "y = x^2 - 4x + 3");
        // What the note says elsewhere is where the sliders start.
        let lines = drawn(
            "u(t) = U_0 e^{-\\frac{t}{RC}}",
            &[
                "R = 4{,}7\\,\\mathrm{k\\Omega}",
                "C = 100\\,\\mathrm{\\mu F}",
                "U_0 = 12\\,\\text{V}",
            ],
        );
        assert_eq!(
            lines[..4],
            [
                "u(t) = U_0*e^(-t/(R*C))",
                "U_0 = 12 from 0 to 25",
                "R = 4700 from 0 to 10000",
                "C = 0.0001 from 0 to 0.0002"
            ]
        );
        // Five time constants of 0.47 s.
        let end = lines[4].strip_prefix("t from 0 to ").unwrap();
        assert!((1.5..=4.).contains(&end.parse::<f64>().unwrap()), "{end}");
    }

    #[test]
    fn laws_offer_every_letter() {
        let known = Known::default();
        let gas = read("PV = nRT", &known, 0).unwrap();
        let (up, across) = gas.choices().unwrap();
        assert_eq!(up, ["P", "V", "n", "T"]);
        assert_eq!(across, up);
        let source = |up: &str, across: &str, depth: Option<&str>| {
            gas.source(&Choice {
                up: up.into(),
                across: across.into(),
                depth: depth.map(str::to_owned),
            })
        };
        assert_eq!(
            source("P", "V", None).lines().collect::<Vec<_>>(),
            [
                "P(V) = n*R*T/V",
                "n = 1 from 0 to 10",
                "let R = 8.314462618",
                "T = 1 from 0 to 10",
                "V from 0 to 10"
            ]
        );
        assert_eq!(
            source("T", "V", None).lines().next(),
            Some("T(V) = P*V/(n*R)")
        );
        assert!(source("P", "V", Some("T")).starts_with("P(V, T) = n*R*T/V"));
        // n across is still a line and not a row of dots.
        assert!(source("P", "n", None).starts_with("axes n, P\nP = n*R*T/V"));
        // The other letters x and y give their names to the axes of a block.
        let line = read("y = kx + d", &known, 0).unwrap();
        let turned = line.source(&Choice {
            up: "k".into(),
            across: "d".into(),
            depth: None,
        });
        assert!(turned.starts_with("k(d) = (y0 - d)/x0"), "{turned}");
        assert_eq!(spec::parse(&turned).problems, []);
        assert_eq!(drawn("E = \\frac{1}{2} m v^2", &[])[0], "E(v) = 1/2*m*v^2");
        assert_eq!(drawn("U = R \\cdot I", &["R = 100"])[0], "U(I) = R*I");
        assert_eq!(drawn("E = mc^2", &[])[0], "E(m) = m*c^2");
        assert_eq!(
            drawn("\\frac{1}{R} = \\frac{1}{R_1} + \\frac{1}{R_2}", &[])[0],
            "R(R_2) = 1/(1/R_1 + 1/R_2)"
        );
        assert_eq!(
            drawn("n_1 \\sin\\alpha = n_2 \\sin\\beta", &["n_2 = 1.5"]),
            [
                "beta(alpha) = asin(n_1*sin(alpha)/n_2)",
                "n_1 = 1 from 0 to 10",
                "n_2 = 1.5 from 0 to 3",
                "alpha from 0 to pi/2"
            ]
        );
        assert!(
            read("R = 4.7\\,\\mathrm{k\\Omega}", &known, 0).is_none()
                && read("F_1 = F_2", &known, 0).is_none()
                && read("x = 5", &known, 0).is_none()
                && read("a", &known, 0).is_none()
                && read("\\alpha", &known, 0).is_none()
        );
    }

    #[test]
    fn equations_keep_their_shape() {
        assert_eq!(
            drawn("\\frac{x^2}{a^2} + \\frac{y^2}{b^2} = 1", &[])[0],
            "x^2/a^2 + y^2/b^2 = 1"
        );
        assert_eq!(drawn("x^2 + y^2 = r^2", &["r = 3"])[1], "r = 3 from 0 to 6");
        is("x^2 + y^2 + z^2 = 9", &["x^2 + y^2 + z^2 = 9"]);
        is("z = x^2 - y^2", &["z(x, y) = x^2 - y^2"]);
        // One unknown: both sides, or the one that isn't zero.
        assert_eq!(drawn("x^2 - 5x + 6 = 0", &[])[0], "y = x^2 - 5x + 6");
        assert_eq!(
            drawn("2x + 3 = 7 - x", &[])[..2],
            ["f(x) = 2x + 3", "g(x) = 7 - x"]
        );
        // ± is two curves, and steps that say the same are one.
        assert_eq!(
            drawn("y = \\pm\\sqrt{4 - x^2}", &[])[..2],
            ["y = sqrt(4 - x^2)", "y = -sqrt(4 - x^2)"]
        );
        let steps = "\\begin{aligned} y &= (x + 1)^2 \\\\ &= x^2 + 2x + 1 \\end{aligned}";
        assert_eq!(drawn(steps, &[])[0], "y = (x + 1)^2");
        assert_eq!(drawn(steps, &[]).len(), 2);
        let wrong = "\\begin{aligned} y &= (x + 1)^2 \\\\ &= x^2 + 1 \\end{aligned}";
        assert_eq!(drawn(wrong, &[])[..2], ["y = (x + 1)^2", "y = x^2 + 1"]);
        assert_eq!(
            drawn("x = \\frac{-b \\pm \\sqrt{b^2 - 4c}}{2}", &[])[..2],
            [
                "x1(c) = (-b + sqrt(b^2 - 4c))/2",
                "x2(c) = (-b - sqrt(b^2 - 4c))/2"
            ]
        );
        assert_eq!(
            drawn(
                "f(x) = \\begin{cases} x^2 & x < 0 \\\\ x & x \\ge 0 \\end{cases}",
                &[]
            )[0],
            "f(x) = {x < 0: x^2, x >= 0: x}"
        );
        assert_eq!(
            drawn("y = x^2, \\quad 0 \\le x \\le 3", &[])[1],
            "x from 0 to 3"
        );
        assert_eq!(drawn("y = 0,5 x", &[])[0], "y = 0.5x");
        assert_eq!(drawn("r = 1 + \\cos\\varphi", &[]), ["r = 1 + cos(theta)"]);
    }

    #[test]
    fn regions_sets_and_systems_are_drawn_whole() {
        is("y \\le 2x + 1", &["y <= 2x + 1"]);
        is("x^2 + y^2 < 4", &["x^2 + y^2 < 4"]);
        is("|z - 1| \\le 2", &["abs(z - 1) <= 2"]);
        is("\\arg(z) = \\frac{\\pi}{4}", &["arg(z) = pi/4"]);
        is("z^3 = 8", &["z^3 = 8"]);
        is("z = 3 + 4i", &["z = 3 + 4i"]);
        assert_eq!(drawn("x^2 < 4", &[])[..2], ["x^2 < 4", "f(x) = x^2"]);
        is(
            "\\begin{cases} 2x + y = 5 \\\\ x - y = 1 \\end{cases}",
            &["2x + y = 5", "x - y = 1"],
        );
        is(
            "\\begin{pmatrix} 2 & 1 \\\\ 1 & -1 \\end{pmatrix} \\begin{pmatrix} x \\\\ y \\end{pmatrix} = \\begin{pmatrix} 5 \\\\ 1 \\end{pmatrix}",
            &["2x + y = 5", "x - y = 1"],
        );
        is("x = 2\\cos t, \\quad y = \\sin t", &["(2cos(t), sin(t))"]);
    }

    #[test]
    fn calculus_shows_what_it_is_about() {
        is(
            "\\int_0^2 x^2 \\, dx = \\frac{8}{3}",
            &[
                "y = x^2",
                "integral of x^2 dx from 0 to 2",
                "x from -0.2 to 2.8",
            ],
        );
        assert_eq!(
            drawn("W = \\int_1^3 F(s) \\, ds", &["F(s) = \\frac{6}{s}"])[..2],
            ["f(s) = 6/s", "integral of 6/s ds from 1 to 3"]
        );
        assert_eq!(
            drawn("\\int 2x \\, dx = x^2 + C", &[])[..3],
            ["y = 2x", "F(x) = x^2 + C", "C = 0 from -5 to 5"]
        );
        assert_eq!(
            drawn("\\int \\sin(x) \\, dx", &[])[1],
            "F(x) = integral(sin(s), s, 0, x) + C"
        );
        assert_eq!(
            drawn("\\frac{d}{dx} x^3 = 3x^2", &[])[..2],
            ["y = x^3", "derivative of x^3"]
        );
        assert_eq!(
            drawn("\\lim_{x \\to 0} \\frac{\\sin x}{x} = 1", &[])[..2],
            ["y = sin(x)/x", "limit of sin(x)/x as x -> 0"]
        );
        assert_eq!(
            drawn(
                "\\lim_{n \\to \\infty} \\left(1 + \\frac{1}{n}\\right)^n = e",
                &[]
            ),
            [
                "f(n) = (1 + 1/n)^n",
                "limit of (1 + 1/n)^n as n -> infinity",
                "n from 0 to 40"
            ]
        );
        assert_eq!(
            drawn("F(x) = \\int_0^x e^{-t^2} dt", &[])[0],
            "F(x) = integral(e^(-t^2), t, 0, x)"
        );
    }

    #[test]
    fn differential_equations_start_where_the_note_says() {
        assert_eq!(drawn("y' = x - y", &[]), ["y' = x - y", "y(0) = 1"]);
        assert_eq!(
            drawn("\\frac{dN}{dt} = r N", &["N(0) = 100"])[..3],
            ["axes t, N", "dN/dt = r*N", "N(0) = 100"]
        );
        let lines = drawn(
            "m\\ddot{x} + c\\dot{x} + kx = 0",
            &["x(0) = 2", "\\dot{x}(0) = 0"],
        );
        assert_eq!(lines[0], "axes t, x");
        assert!(lines[1].starts_with("d2x/dt2 = "), "{lines:?}");
        assert_eq!(lines[2], "x(0) = 2");
        let hunters = "\\begin{aligned} \\dot{x} &= x - xy \\\\ \\dot{y} &= xy - y \\end{aligned}";
        assert_eq!(
            drawn(hunters, &[])[..2],
            ["field (x - x*y, x*y - y)", "flow from (p, q)"]
        );
    }

    #[test]
    fn vectors_and_matrices_are_arrows_and_grids() {
        is(
            "\\vec{F} = \\begin{pmatrix} 3 \\\\ 4 \\end{pmatrix}",
            &["vector (3, 4) F"],
        );
        is("\\vec{a} = 3\\hat{i} + 4\\hat{j}", &["vector (3, 4) a"]);
        is("\\langle 1, 2, 3 \\rangle", &["vector (1, 2, 3)"]);
        is(
            "\\begin{pmatrix}1\\\\2\\end{pmatrix} + \\begin{pmatrix}3\\\\1\\end{pmatrix}",
            &[
                "vector (1, 2) a",
                "vector (3, 1) b from (1, 2)",
                "vector (4, 3)",
            ],
        );
        assert_eq!(
            drawn(
                "\\vec{c} = \\vec{a} - 2\\vec{b}",
                &[
                    "\\vec{a} = \\begin{pmatrix} 4 \\\\ 1 \\end{pmatrix}",
                    "\\vec{b} = \\begin{pmatrix} 1 \\\\ -1 \\end{pmatrix}"
                ]
            ),
            [
                "vector (4, 1) a",
                "vector (-2, 2) b from (4, 1)",
                "vector (2, 3) c"
            ]
        );
        is(
            "\\vec{r}(t) = \\begin{pmatrix} 1 \\\\ 2 \\end{pmatrix} + t \\begin{pmatrix} 3 \\\\ 1 \\end{pmatrix}",
            &["(1 + 3t, 2 + t)", "t from -5 to 5"],
        );
        is(
            "A = \\begin{pmatrix} 2 & 1 \\\\ 0 & 1 \\end{pmatrix}",
            &["matrix [2, 1; 0, 1] at s", "s = 1 from 0 to 1"],
        );
    }

    #[test]
    fn series_chances_and_circuits_have_their_pictures() {
        assert_eq!(
            drawn("e^x = \\sum_{n=0}^{\\infty} \\frac{x^n}{n!}", &[])[..2],
            ["f(x) = e^x", "g(x) = sum(x^n/n!, n, 0, N)"]
        );
        is(
            "a_n = \\frac{n}{n+1}",
            &["a(n) = n/(n + 1)", "n from 0 to 20"],
        );
        is(
            "\\sum_{n=1}^{\\infty} \\frac{1}{n^2} = \\frac{\\pi^2}{6}",
            &["S(n) = sum(1/k^2, k, 1, n)", "n from 0 to 20"],
        );
        let lines = drawn("P(X = k) = \\binom{n}{k} p^k (1 - p)^{n - k}", &[]);
        assert_eq!(
            lines[1..],
            [
                "n = 10 from 0 to 30 step 1",
                "p = 0.5 from 0 to 1",
                "k from 0 to 20"
            ]
        );
        let known = Known::read([
            (0, "R = 1\\,\\mathrm{k\\Omega}"),
            (1, "C = 1\\,\\mathrm{\\mu F}"),
        ]);
        let filter = read("H(j\\omega) = \\frac{1}{1 + j\\omega RC}", &known, 2).unwrap();
        assert_eq!(
            filter.choices().unwrap().0,
            ["|H|", "|H| in dB", "angle of H"]
        );
        let source = filter.source(&filter.start());
        let figure = spec::parse(&source);
        assert_eq!(figure.problems, [], "{source}");
        assert!(
            source.starts_with("H(omega) = abs(1/(1 + j*omega*R*C))"),
            "{source}"
        );
        // Around the corner at 1000 per second.
        assert!(
            source.ends_with("log x\nomega from 10 to 100000"),
            "{source}"
        );
    }

    #[test]
    fn lines_of_a_block_may_be_typed_as_latex() {
        for (latex, plain) in [
            ("y = \\frac{1}{2}x^2", "y = 1/2*x^2"),
            ("f(\\theta) = \\sin^2\\theta", "f(theta) = sin(theta)^2"),
            ("(\\cos t, \\sin t)", "(cos(t), sin(t))"),
            ("x^2 + y^2 \\le 9", "x^2 + y^2 <= 9"),
            ("a = \\frac{3}{2}", "a = 3/2"),
            ("y'(0) = \\sqrt{2}", "y'(0) = sqrt(2)"),
        ] {
            assert_eq!(
                typed(latex).as_deref(),
                Some(&[plain.to_owned()][..]),
                "{latex}"
            );
        }
        assert_eq!(typed("\\foo{x}"), None);
        let figure = spec::parse("y = \\frac{x}{2}\ny = \\pm\\sqrt{x}\n\\int_0^1 x \\, dx");
        assert_eq!(figure.problems, []);
        assert_eq!(figure.items.len(), 5);
    }

    #[test]
    fn units_scale_to_their_base() {
        for (unit, scale) in [
            ("k\\Omega", 1e3),
            ("\\mu F", 1e-6),
            ("mm^2", 1e-6),
            ("km/h", 1000. / 3600.),
            ("kg", 1.),
            ("\\kilo\\ohm", 1e3),
            ("m s^{-2}", 1.),
            ("mV", 1e-3),
            ("kWh", 3.6e6),
            ("min", 60.),
            ("\\%", 0.01),
        ] {
            let found = unit_scale(unit).unwrap_or(f64::NAN);
            assert!((found / scale - 1.).abs() < 1e-9, "{unit} is {found}");
        }
        assert_eq!(unit_scale("apples"), None);
    }

    #[test]
    fn tables_of_numbers_become_points() {
        let cells = |rows: &[[&str; 3]]| -> Vec<Vec<String>> {
            rows.iter()
                .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
                .collect()
        };
        let header = ["$I$ in mA", "$U$ [V]", "Remark"].map(str::to_owned);
        let rows = cells(&[
            ["0", "0", "off"],
            ["1", "2{,}1", ""],
            ["2", "4,0", ""],
            ["3", "6.1", "warm"],
        ]);
        assert_eq!(
            table(&header, &rows).unwrap(),
            "points U(I): (0, 0), (1, 2.1), (2, 4), (3, 6.1)\nfit"
        );
        assert_eq!(spec::parse(&table(&header, &rows).unwrap()).problems, []);
        let words = cells(&[["a", "1", "2"], ["b", "2", "3"], ["c", "3", "4"]]);
        assert_eq!(table(&header, &words), None);
    }

    #[test]
    fn half_written_equations_are_refused_without_panicking() {
        for source in [
            "",
            "=",
            "y =",
            "\\lim_{x \\to",
            "\\lim",
            "\\int",
            "\\int x",
            "\\frac{d}{dx}",
            "\\frac{d",
            "\\begin{pmatrix} 1 & 2",
            "\\begin{cases}",
            "\\vec{",
            "f(",
            "f(x) =",
            "|",
            "\\{",
            "\\left(",
            "x \\mapsto",
            "x \\in",
            "0 < x <",
            "\\sum",
            "\\hat{i} +",
            "\\begin{pmatrix} 1 \\\\ 2 \\end{pmatrix} +",
            "y' =",
            "\\dot{",
            "a_{",
            "\\pm",
            "\\text{speed} = \\frac{\\text{distance}}{\\text{time}}",
        ] {
            let known = Known::read([(0, source), (1, "f(x) = f(x)")]);
            if let Some(equation) = read(source, &known, 2) {
                let _ = equation.source(&equation.start());
            }
            let _ = typed(source);
        }
    }
}
