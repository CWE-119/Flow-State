//! Reads formulas, written in LaTeX or typed plainly.
//!
//! Text becomes [`Token`]s first, so commands, sizes and spacing are settled in one place, and
//! a parser with one function per level of binding makes the [`Expr`].

use super::{Condition, Expr, Func, Func2, Kind, Piece, Relation, Symbols, Total, calculus};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// `\frac{a}{b}`, `\sin x`, single-letter variables with implicit products.
    Latex,
    /// `sin(x)`, `exp(-t/2)`, `x**2`: words are functions or variable names.
    Plain,
}

/// Why a formula wasn't read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Something the parser doesn't model, such as a matrix or half a line.
    Unread,
    /// A function that nothing defines.
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    /// The digits as written: `x^23` takes them one at a time.
    Number(String),
    /// A letter in LaTeX, a whole word in plain text.
    Word(String),
    /// A LaTeX command without its backslash.
    Command(String),
    Sign(char),
    /// What follows an underscore, as written.
    Sub(String),
    /// `\text{…}`: words for the reader.
    Text(String),
    Begin(String),
    End(String),
    /// `\\`
    Break,
    /// `&`
    Cell,
}

pub const GREEK: [&str; 33] = [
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

/// Greek letters typed as themselves.
const LETTERS: [(char, &str); 20] = [
    ('α', "alpha"),
    ('β', "beta"),
    ('γ', "gamma"),
    ('δ', "delta"),
    ('ε', "epsilon"),
    ('ζ', "zeta"),
    ('η', "eta"),
    ('θ', "theta"),
    ('ϑ', "theta"),
    ('κ', "kappa"),
    ('λ', "lambda"),
    ('μ', "mu"),
    ('ν', "nu"),
    ('ρ', "rho"),
    ('σ', "sigma"),
    ('τ', "tau"),
    ('φ', "phi"),
    ('ϕ', "phi"),
    ('ψ', "psi"),
    ('ω', "omega"),
];

/// Raised characters and what they stand for.
const RAISED: [(char, char); 13] = [
    ('⁰', '0'),
    ('¹', '1'),
    ('²', '2'),
    ('³', '3'),
    ('⁴', '4'),
    ('⁵', '5'),
    ('⁶', '6'),
    ('⁷', '7'),
    ('⁸', '8'),
    ('⁹', '9'),
    ('⁻', '-'),
    ('ⁿ', 'n'),
    ('ˣ', 'x'),
];

/// Commands that only move or size things.
const LAYOUT: [&str; 35] = [
    "quad",
    "qquad",
    "displaystyle",
    "textstyle",
    "scriptstyle",
    "limits",
    "nolimits",
    "thinspace",
    "medspace",
    "thickspace",
    "enspace",
    "middle",
    "big",
    "Big",
    "bigg",
    "Bigg",
    "bigl",
    "bigr",
    "Bigl",
    "Bigr",
    "biggl",
    "biggr",
    "Biggl",
    "Biggr",
    "mathstrut",
    "strut",
    "nonumber",
    "notag",
    "boxed",
    "mathop",
    "mathrel",
    "mathbin",
    "hline",
    "rm",
    "bf",
];

/// Commands that stand for one sign.
const SIGNS: [(&str, char); 60] = [
    ("cdot", '·'),
    ("cdotp", '·'),
    ("bullet", '·'),
    ("ast", '*'),
    ("times", '×'),
    ("div", '/'),
    ("lvert", '|'),
    ("rvert", '|'),
    ("vert", '|'),
    ("mid", '|'),
    ("lVert", '‖'),
    ("rVert", '‖'),
    ("Vert", '‖'),
    ("|", '‖'),
    ("{", '('),
    ("}", ')'),
    ("lbrace", '('),
    ("rbrace", ')'),
    ("lbrack", '['),
    ("rbrack", ']'),
    ("lparen", '('),
    ("rparen", ')'),
    ("lfloor", '⌊'),
    ("rfloor", '⌋'),
    ("lceil", '⌈'),
    ("rceil", '⌉'),
    ("langle", '⟨'),
    ("rangle", '⟩'),
    ("lt", '<'),
    ("gt", '>'),
    ("le", '≤'),
    ("leq", '≤'),
    ("leqslant", '≤'),
    ("ge", '≥'),
    ("geq", '≥'),
    ("geqslant", '≥'),
    ("ne", '≠'),
    ("neq", '≠'),
    ("approx", '≈'),
    ("simeq", '≈'),
    ("doteq", '='),
    ("coloneqq", '='),
    ("to", '→'),
    ("rightarrow", '→'),
    ("longrightarrow", '→'),
    ("Rightarrow", '⇒'),
    ("Longrightarrow", '⇒'),
    ("implies", '⇒'),
    ("iff", '⇔'),
    ("Leftrightarrow", '⇔'),
    ("pm", '±'),
    ("mp", '∓'),
    ("infty", '∞'),
    ("in", '∈'),
    ("sim", '~'),
    ("prime", '\''),
    ("circ", '°'),
    ("degree", '°'),
    ("wedge", '∧'),
    ("land", '∧'),
];

struct Reader {
    chars: Vec<char>,
    at: usize,
    out: Vec<Token>,
}

pub fn tokens(source: &str, syntax: Syntax) -> Vec<Token> {
    let mut reader = Reader {
        chars: source.chars().collect(),
        at: 0,
        out: Vec::new(),
    };
    while let Some(&c) = reader.chars.get(reader.at) {
        if syntax == Syntax::Latex {
            reader.latex(c);
        } else {
            reader.typed(c);
        }
    }
    reader.out
}

impl Reader {
    fn sign(&mut self, sign: char, length: usize) {
        self.out.push(Token::Sign(sign));
        self.at += length;
    }

    fn next(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn matches(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(ahead, c)| self.next(ahead) == Some(c))
    }

    fn space(&mut self) {
        while self.next(0).is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    /// The inside of `{…}` right here, or the one character or command there is instead.
    fn group(&mut self) -> String {
        self.space();
        let start = self.at;
        match self.next(0) {
            Some('{') => {
                let mut depth = 0;
                while let Some(c) = self.next(0) {
                    self.at += 1;
                    match c {
                        '\\' => self.at += 1,
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                return self.chars[start + 1..self.at - 1].iter().collect();
                            }
                        }
                        _ => {}
                    }
                }
                self.at = self.chars.len();
                self.chars[(start + 1).min(self.chars.len())..]
                    .iter()
                    .collect()
            }
            Some('\\') => {
                self.at += 1;
                while self.next(0).is_some_and(|c| c.is_ascii_alphabetic()) {
                    self.at += 1;
                }
                self.chars[start..self.at].iter().collect()
            }
            Some(c) => {
                self.at += 1;
                c.to_string()
            }
            None => String::new(),
        }
    }

    /// Digits, with the decimal comma `3{,}14` and thousands spaced as `10\,000`.
    fn number(&mut self, syntax: Syntax) {
        let mut text = String::new();
        loop {
            match self.next(0) {
                Some(c) if c.is_ascii_digit() || c == '.' => {
                    text.push(c);
                    self.at += 1;
                }
                Some('{') if syntax == Syntax::Latex && self.matches("{,}") => {
                    text.push('.');
                    self.at += 3;
                }
                Some('\\')
                    if syntax == Syntax::Latex
                        && self.matches("\\,")
                        && (2..5)
                            .all(|ahead| self.next(ahead).is_some_and(|c| c.is_ascii_digit()))
                        && !self.next(5).is_some_and(|c| c.is_ascii_digit()) =>
                {
                    self.at += 2;
                }
                Some('e' | 'E')
                    if syntax == Syntax::Plain && {
                        let sign = usize::from(matches!(self.next(1), Some('+' | '-')));
                        self.next(1 + sign).is_some_and(|c| c.is_ascii_digit())
                    } =>
                {
                    text.push('e');
                    self.at += 1;
                    if let Some(sign @ ('+' | '-')) = self.next(0) {
                        text.push(sign);
                        self.at += 1;
                    }
                    while let Some(c) = self.next(0).filter(char::is_ascii_digit) {
                        text.push(c);
                        self.at += 1;
                    }
                    break;
                }
                _ => break,
            }
        }
        self.out.push(Token::Number(text));
    }

    /// What both ways of writing share. Returns false when the character isn't among it.
    fn common(&mut self, c: char, syntax: Syntax) -> bool {
        if c.is_ascii_digit() || (c == '.' && self.next(1).is_some_and(|c| c.is_ascii_digit())) {
            self.number(syntax);
        } else if let Some((_, name)) = LETTERS.iter().find(|(letter, _)| *letter == c) {
            self.at += 1;
            self.out.push(if syntax == Syntax::Latex {
                Token::Command((*name).into())
            } else {
                Token::Word((*name).into())
            });
        } else if RAISED.iter().any(|(raised, _)| *raised == c) {
            self.out.push(Token::Sign('^'));
            self.out.push(Token::Sign('('));
            let mut text = String::new();
            while let Some((_, plain)) = self
                .next(0)
                .and_then(|c| RAISED.iter().find(|(raised, _)| *raised == c))
            {
                text.push(*plain);
                self.at += 1;
            }
            self.out.extend(tokens(&text, Syntax::Plain));
            self.out.push(Token::Sign(')'));
        } else {
            match c {
                'π' => {
                    self.at += 1;
                    self.out.push(Token::Command("pi".into()));
                }
                '√' => {
                    self.at += 1;
                    self.out.push(Token::Command("sqrt".into()));
                }
                '−' | '–' => self.sign('-', 1),
                '′' | '’' => self.sign('\'', 1),
                _ => return false,
            }
        }
        true
    }

    fn typed(&mut self, c: char) {
        if c.is_whitespace() {
            self.at += 1;
            return;
        }
        if self.common(c, Syntax::Plain) {
            return;
        }
        if c.is_ascii_alphabetic() {
            // The same identifier syntax as slider declarations.
            let start = self.at;
            while self
                .next(0)
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                self.at += 1;
            }
            let word = self.chars[start..self.at].iter().collect();
            self.out.push(Token::Word(word));
            return;
        }
        for (typed, sign) in [
            ("**", '^'),
            ("<=", '≤'),
            (">=", '≥'),
            ("=>", '⇒'),
            ("!=", '≠'),
            ("==", '='),
            ("->", '→'),
        ] {
            if self.matches(typed) {
                self.sign(sign, 2);
                return;
            }
        }
        self.sign(c, 1);
    }

    fn latex(&mut self, c: char) {
        if c.is_whitespace() || c == '~' {
            self.at += 1;
            return;
        }
        if self.common(c, Syntax::Latex) {
            return;
        }
        match c {
            '\\' => self.command(),
            '&' => {
                self.at += 1;
                self.out.push(Token::Cell);
            }
            '%' => self.at = self.chars.len(),
            '_' => {
                self.at += 1;
                let text = self.group();
                self.out.push(Token::Sub(text.trim().to_owned()));
            }
            '*' if self.matches("**") => self.sign('^', 2),
            c if c.is_ascii_alphabetic() => {
                self.at += 1;
                self.out.push(Token::Word(c.to_string()));
            }
            c => self.sign(c, 1),
        }
    }

    /// Whether a unit could follow: `9.81\,\mathrm{m/s^2}`.
    fn after_a_number(&self) -> bool {
        matches!(self.out.last(), Some(Token::Number(_) | Token::Text(_)))
    }

    fn command(&mut self) {
        self.at += 1;
        let start = self.at;
        while self.next(0).is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
        }
        if self.at == start {
            self.at += 1;
        }
        let name: String = self.chars[start..self.at.min(self.chars.len())]
            .iter()
            .collect();
        if let Some((_, sign)) = SIGNS.iter().find(|(command, _)| *command == name) {
            self.out.push(Token::Sign(*sign));
            return;
        }
        match name.as_str() {
            "\\" | "cr" | "newline" => self.out.push(Token::Break),
            "," | ";" | ":" | "!" | " " | ">" => {}
            "left" | "right" => {
                self.space();
                if self.next(0) == Some('.') {
                    self.at += 1;
                }
            }
            name if LAYOUT.contains(&name) => {}
            "dfrac" | "tfrac" | "cfrac" => self.out.push(Token::Command("frac".into())),
            "dbinom" | "tbinom" => self.out.push(Token::Command("binom".into())),
            "tag" | "label" | "hspace" | "vspace" | "phantom" | "color" => {
                self.group();
            }
            "textcolor" | "colorbox" => {
                self.group();
                let inside = self.group();
                self.out.extend(tokens(&inside, Syntax::Latex));
            }
            "text" | "textrm" | "textbf" | "textit" | "textsf" | "mbox" | "hbox" => {
                let text = self.group();
                self.words(text);
            }
            "mathrm" | "operatorname" | "mathsf" | "mathit" | "mathtt" => {
                if self.next(0) == Some('*') {
                    self.at += 1;
                }
                let text = self.group();
                let word = text.trim();
                let letters = !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic());
                if Func::named(word).is_some() || Func2::named(word).is_some() || word == "e" {
                    // \mathrm{e} is Euler's number; other upright names are functions.
                    self.out.push(Token::Command(word.into()));
                } else if self.after_a_number() && word != "d" {
                    self.words(text);
                } else if letters {
                    self.out.push(Token::Word(word.into()));
                } else {
                    self.words(text);
                }
            }
            "SI" | "qty" | "num" => {
                let value = self.group();
                self.out.extend(tokens(&value, Syntax::Latex));
                if name != "num" {
                    let unit = self.group();
                    self.words(unit);
                }
            }
            "si" | "unit" => {
                let unit = self.group();
                self.words(unit);
            }
            "vec" | "mathbf" | "boldsymbol" | "bm" | "overrightarrow" | "pmb" => {
                let name = self.group();
                self.out
                    .push(Token::Word(format!("\\vec{{{}}}", name.trim())));
            }
            "bar" | "overline" | "hat" | "widehat" | "tilde" | "widetilde" => {
                let accent = match name.as_str() {
                    "bar" | "overline" => "bar",
                    "hat" | "widehat" => "hat",
                    _ => "tilde",
                };
                let name = self.group();
                self.out
                    .push(Token::Word(format!("\\{accent}{{{}}}", name.trim())));
            }
            "dot" | "ddot" => {
                let inside = self.group();
                self.out.extend(tokens(&inside, Syntax::Latex));
                for _ in 0..if name == "dot" { 1 } else { 2 } {
                    self.out.push(Token::Sign('\''));
                }
            }
            "begin" | "end" => {
                let environment = match self.group().trim().trim_end_matches('*') {
                    "dcases" | "rcases" => "cases".to_owned(),
                    name => name.to_owned(),
                };
                if name == "begin" {
                    if matches!(environment.as_str(), "array" | "alignedat" | "alignat") {
                        self.group();
                    }
                    self.out.push(Token::Begin(environment));
                } else {
                    self.out.push(Token::End(environment));
                }
            }
            _ => self.out.push(Token::Command(name)),
        }
    }

    /// Words and units say nothing about the value, nor does a power on them.
    fn words(&mut self, text: String) {
        let unit = self.after_a_number();
        self.out.push(Token::Text(text));
        if unit {
            self.space();
            if self.next(0) == Some('^') {
                self.at += 1;
                self.group();
            }
        }
    }
}

/// Plain words that join conditions or limits and are never factors.
const JOINING: [&str; 7] = ["and", "or", "from", "to", "at", "for", "if"];

/// Single letters that name a function when brackets follow, whatever else a letter may be.
fn names_a_function(name: &str) -> bool {
    matches!(name, "f" | "g" | "h" | "F" | "G" | "H")
}

pub fn parse(source: &str, syntax: Syntax, symbols: &mut Symbols) -> Result<Expr, Trouble> {
    let mut tokens = tokens(source, syntax);
    // Sentences end in a full stop, also when they are formulas.
    while matches!(tokens.last(), Some(Token::Sign('.' | ',' | ';'))) {
        tokens.pop();
    }
    // `&=` only lines equations up. Inside an environment it separates cells.
    let mut depth = 0;
    tokens.retain(|token| {
        match token {
            Token::Begin(_) => depth += 1,
            Token::End(_) => depth -= 1,
            _ => {}
        }
        depth != 0 || *token != Token::Cell
    });
    parse_tokens(tokens, syntax, symbols)
}

pub fn parse_tokens(
    tokens: Vec<Token>,
    syntax: Syntax,
    symbols: &mut Symbols,
) -> Result<Expr, Trouble> {
    // A formula left halfway through would otherwise leave its scopes open.
    let scopes = symbols.scopes.len();
    let end = tokens.len();
    let mut parser = Parser {
        tokens,
        at: 0,
        used: 0,
        end,
        syntax,
        symbols,
        depth: 0,
        remaining: 600,
        bars: 0,
    };
    let result = parser.all();
    symbols.scopes.truncate(scopes);
    result
}

struct Parser<'a> {
    tokens: Vec<Token>,
    at: usize,
    /// Digits already taken from the number at `at`.
    used: usize,
    end: usize,
    syntax: Syntax,
    symbols: &'a mut Symbols,
    depth: usize,
    remaining: usize,
    /// Open `|`, so that the next one closes instead of opening another.
    bars: usize,
}

type Read = Result<Expr, Trouble>;

impl Parser<'_> {
    fn all(&mut self) -> Read {
        let expr = self.sum()?;
        if self.peek().is_none() {
            Ok(expr)
        } else {
            Err(Trouble::Unread)
        }
    }

    // Parsing, evaluating and dropping expressions all use the stack. Bound both
    // nested calls and flat sequences that build a long single-sided tree.
    fn take_node(&mut self) -> Result<(), Trouble> {
        self.remaining = self.remaining.checked_sub(1).ok_or(Trouble::Unread)?;
        Ok(())
    }

    fn nested(&mut self, parse: fn(&mut Self) -> Read) -> Read {
        self.take_node()?;
        if self.depth >= 32 {
            return Err(Trouble::Unread);
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }

    /// Reads part of the line as a formula of its own.
    fn within(&mut self, range: Range<usize>) -> Read {
        let place = (self.at, self.used, self.end, self.bars);
        (self.at, self.used, self.end, self.bars) = (range.start, 0, range.end, 0);
        let result = self.nested(Self::all);
        (self.at, self.used, self.end, self.bars) = place;
        result
    }

    /// Reads the text of a subscript as a formula.
    fn script_text(&mut self, text: &str) -> Read {
        self.take_node()?;
        if self.depth >= 32 {
            return Err(Trouble::Unread);
        }
        let tokens = tokens(text, self.syntax);
        let end = tokens.len();
        let mut inner = Parser {
            tokens,
            at: 0,
            used: 0,
            end,
            syntax: self.syntax,
            symbols: self.symbols,
            depth: self.depth + 1,
            remaining: self.remaining,
            bars: 0,
        };
        let result = inner.all();
        self.remaining = inner.remaining;
        result
    }

    fn token(&self, at: usize) -> Option<&Token> {
        (at < self.end).then(|| self.tokens.get(at)).flatten()
    }

    fn peek(&mut self) -> Option<&Token> {
        while matches!(self.token(self.at), Some(Token::Text(_))) {
            self.at += 1;
        }
        self.token(self.at)
    }

    fn sign(&mut self, sign: char) -> bool {
        self.peek() == Some(&Token::Sign(sign))
    }

    fn eat(&mut self, sign: char) -> bool {
        let found = self.sign(sign);
        self.at += usize::from(found);
        found
    }

    fn expect(&mut self, sign: char) -> Result<(), Trouble> {
        if self.eat(sign) {
            Ok(())
        } else {
            Err(Trouble::Unread)
        }
    }

    fn sum(&mut self) -> Read {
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

    fn product(&mut self) -> Read {
        let mut left = self.unary()?;
        loop {
            if self.eat('*') || self.eat('·') || self.eat('×') {
                left = Expr::Mul(left.into(), self.unary()?.into());
            } else if self.eat('/') {
                left = Expr::Div(left.into(), self.unary()?.into());
            } else if matches!(self.peek(), Some(Token::Command(name)) if name == "bmod" || name == "mod")
            {
                self.at += 1;
                left = Expr::Pair(Func2::Mod, left.into(), self.unary()?.into());
            } else if self.starts_factor() {
                // Implicit product: 2x, x(x+1), \frac{1}{2}mv^2.
                left = Expr::Mul(left.into(), self.power()?.into());
            } else {
                return Ok(left);
            }
        }
    }

    fn starts_factor(&mut self) -> bool {
        let latex = self.syntax == Syntax::Latex;
        let bars = self.bars;
        match self.peek() {
            Some(Token::Number(_)) => true,
            Some(Token::Word(word)) => latex || !JOINING.contains(&word.as_str()),
            Some(Token::Command(_)) => true,
            Some(Token::Sign('(' | '[' | '⌊' | '⌈')) => true,
            Some(Token::Sign('{')) => latex,
            Some(Token::Sign('|')) => bars == 0,
            Some(Token::Begin(name)) => name == "cases",
            _ => false,
        }
    }

    fn unary(&mut self) -> Read {
        if self.eat('-') {
            return Ok(Expr::Neg(self.nested(Self::unary)?.into()));
        }
        if self.eat('+') {
            return self.nested(Self::unary);
        }
        self.power()
    }

    fn power(&mut self) -> Read {
        let mut base = self.postfix()?;
        while self.eat('^') {
            if self.degrees() {
                base = in_degrees(base);
                continue;
            }
            let exponent = self.nested(Self::script)?;
            base = Expr::Pow(base.into(), exponent.into());
            while self.eat('!') {
                self.take_node()?;
                base = Expr::Factorial(base.into());
            }
        }
        Ok(base)
    }

    /// `^\circ` or `^{\circ}`, after the `^`.
    fn degrees(&mut self) -> bool {
        if self.eat('°') {
            return true;
        }
        let grouped = [
            Some(&Token::Sign('{')),
            Some(&Token::Sign('°')),
            Some(&Token::Sign('}')),
        ];
        let found = (0..3).all(|ahead| self.token(self.at + ahead) == grouped[ahead]);
        self.at += if found { 3 } else { 0 };
        found
    }

    fn postfix(&mut self) -> Read {
        let mut value = self.nested(Self::atom)?;
        loop {
            if self.eat('!') {
                self.take_node()?;
                value = Expr::Factorial(value.into());
            } else if self.eat('°') {
                value = in_degrees(value);
            } else {
                return Ok(value);
            }
        }
    }

    /// One digit of the number that comes next, as in `x^23` or `\frac12`.
    fn digit(&mut self) -> Option<Expr> {
        let used = self.used;
        let Some(Token::Number(text)) = self.peek() else {
            return None;
        };
        let digit = text.chars().nth(used)?.to_digit(10)?;
        let more = text.chars().count() > used + 1;
        if more {
            self.used += 1;
        } else {
            self.at += 1;
            self.used = 0;
        }
        Some(Expr::Num(f64::from(digit)))
    }

    /// A superscript: `{…}`, or one character in LaTeX (`x^23` is x² · 3).
    fn script(&mut self) -> Read {
        if self.syntax == Syntax::Latex {
            if self.sign('{') {
                return self.group();
            }
            return match self.digit() {
                Some(digit) => Ok(digit),
                None => self.atom(),
            };
        }
        if self.eat('-') {
            return Ok(Expr::Neg(self.nested(Self::script)?.into()));
        }
        let base = self.atom()?;
        // Powers of powers work from the top down: 2^3^2 is 2^9.
        if self.eat('^') {
            let exponent = self.nested(Self::script)?;
            return Ok(Expr::Pow(base.into(), exponent.into()));
        }
        Ok(base)
    }

    fn group(&mut self) -> Read {
        self.expect('{')?;
        let inner = self.sum()?;
        self.expect('}')?;
        Ok(inner)
    }

    /// What `\frac` and `\sqrt` apply to: `{…}` or one character.
    fn argument(&mut self) -> Read {
        if self.sign('{') {
            return self.group();
        }
        match self.digit() {
            Some(digit) => Ok(digit),
            None => self.nested(Self::atom),
        }
    }

    fn call(&mut self, func: Func) -> Read {
        let mut func = func;
        // \sin^2 x means (\sin x)^2, but \sin^{-1} is the inverse function.
        let mut power = None;
        if self.eat('^') {
            let raised = self.script()?;
            let inverse = func
                .inverse()
                .filter(|_| matches!(&raised, Expr::Neg(one) if **one == Expr::Num(1.)));
            match inverse {
                Some(inverse) => func = inverse,
                None => power = Some(raised),
            }
        }
        let latex = self.syntax == Syntax::Latex;
        let argument = match self.peek() {
            Some(Token::Sign('(' | '[' | '|')) => self.nested(Self::atom)?,
            Some(Token::Sign('{')) if latex => self.group()?,
            _ => self.loose_argument()?,
        };
        // log(x, 2) has its base inside the brackets.
        let applied = Expr::Call(func, argument.into());
        Ok(match power {
            Some(power) => Expr::Pow(applied.into(), power.into()),
            None => applied,
        })
    }

    /// `\sin 2\pi x` is sin(2πx). The argument ends at the next function, sign or bracket, so
    /// that `\sin x \cos x` splits.
    fn loose_argument(&mut self) -> Read {
        let mut only_number = matches!(self.peek(), Some(Token::Number(_)));
        let mut argument = self.power()?;
        loop {
            let goes_on = match self.peek() {
                Some(Token::Number(_)) => true,
                Some(Token::Word(word)) => {
                    Func::named(word).is_none()
                        && Func2::named(word).is_none()
                        && !JOINING.contains(&word.as_str())
                }
                Some(Token::Command(name)) => {
                    matches!(name.as_str(), "frac" | "sqrt" | "pi")
                        || GREEK.contains(&name.as_str())
                }
                Some(Token::Sign('(')) => only_number,
                _ => false,
            };
            if !goes_on {
                return Ok(argument);
            }
            only_number = false;
            argument = Expr::Mul(argument.into(), self.power()?.into());
        }
    }

    /// Where the bracket at `at` closes.
    fn closing(&self, at: usize) -> Option<usize> {
        let mut depth = 0;
        for place in at..self.end {
            match self.tokens[place] {
                Token::Sign('(' | '[' | '{') => depth += 1,
                Token::Sign(')' | ']' | '}') => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(place);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Pieces of `range` between `separator`s that aren't inside brackets or environments.
    fn split(&self, range: Range<usize>, separator: &Token) -> Vec<Range<usize>> {
        split(&self.tokens, range, separator)
    }

    /// The arguments in the brackets that come next.
    fn arguments(&mut self) -> Result<Vec<Range<usize>>, Trouble> {
        self.peek();
        let close = self.closing(self.at).ok_or(Trouble::Unread)?;
        let inside = self.at + 1..close;
        self.at = close + 1;
        Ok(self.split(inside, &Token::Sign(',')))
    }

    fn variable(&mut self, name: &str) -> Expr {
        let mut name = name.to_owned();
        if self.syntax == Syntax::Latex
            && let Some(Token::Sub(text)) = self.peek()
        {
            name = format!("{name}_{{{text}}}");
            self.at += 1;
        }
        Expr::Var(self.symbols.index(&name))
    }

    /// How many primes follow, taking them.
    fn primes(&mut self) -> usize {
        let mut count = 0;
        loop {
            if self.eat('\'') {
                count += 1;
            } else if self.sign('^') && self.token(self.at + 1) == Some(&Token::Sign('\'')) {
                self.at += 2;
                count += 1;
            } else if self.sign('^')
                && self.token(self.at + 1) == Some(&Token::Sign('{'))
                && self.token(self.at + 2) == Some(&Token::Sign('\''))
            {
                self.at += 2;
                while self.eat('\'') {
                    count += 1;
                }
                if !self.eat('}') {
                    return count;
                }
            } else {
                return count;
            }
        }
    }

    /// Whether brackets follow a name, after its subscript and primes.
    fn called(&mut self) -> bool {
        let place = self.at;
        self.at += usize::from(matches!(self.token(self.at), Some(Token::Sub(_))));
        self.primes();
        let called = self.sign('(');
        self.at = place;
        called
    }

    /// A name: a variable, a function somebody defined, or a derivative of either.
    fn name(&mut self, name: &str) -> Read {
        let key = match self.token(self.at) {
            Some(Token::Sub(text)) if self.syntax == Syntax::Latex => format!("{name}_{{{text}}}"),
            _ => name.to_owned(),
        };
        let bound = self.symbols.scopes.iter().any(|(own, _)| *own == key);
        // In a note the f of E = hf has nothing to do with f(x).
        let meant = !bound && (self.syntax == Syntax::Plain || self.called());
        if let Some(function) = self.symbols.functions.get(&key).filter(|_| meant).cloned() {
            self.at += usize::from(key != name);
            let mut body = function.body.clone();
            for _ in 0..self.primes() {
                let over = *function.of.first().ok_or(Trouble::Unread)?;
                body = calculus::derivative(&body, over);
            }
            let function = super::Function {
                of: function.of,
                body,
            };
            if !function.of.is_empty() && self.sign('(') {
                let mut values = Vec::new();
                for argument in self.arguments()? {
                    values.push(self.within(argument)?);
                }
                if values.len() != function.of.len() {
                    return Err(Trouble::Unread);
                }
                let filled = function.at(&values);
                if filled.size() > 3000 {
                    return Err(Trouble::Unread);
                }
                return Ok(filled);
            }
            return Ok(function.body);
        }
        if self.symbols.graph && !bound {
            if names_a_function(name) && self.sign('(') {
                return Err(Trouble::Unknown(name.to_owned()));
            }
            let place = self.at;
            self.at += usize::from(key != name);
            // B(t) is no product either.
            if self.syntax == Syntax::Latex
                && self.sign('(')
                && self.letter_at(self.at + 1).is_some()
                && self.token(self.at + 2) == Some(&Token::Sign(')'))
            {
                return Err(Trouble::Unknown(name.to_owned()));
            }
            let primes = self.primes();
            if primes > 0 {
                if self.sign('(') && names_a_function(name) {
                    return Err(Trouble::Unknown(name.to_owned()));
                }
                let name = format!("{key}{}", "'".repeat(primes));
                return Ok(Expr::Var(self.symbols.index(&name)));
            }
            self.at = place;
        }
        Ok(self.variable(name))
    }

    fn number(&mut self) -> Read {
        let used = std::mem::take(&mut self.used);
        let Some(Token::Number(text)) = self.peek() else {
            return Err(Trouble::Unread);
        };
        let text: String = text.chars().skip(used).collect();
        self.at += 1;
        text.parse().map(Expr::Num).map_err(|_| Trouble::Unread)
    }

    fn atom(&mut self) -> Read {
        let latex = self.syntax == Syntax::Latex;
        match self.peek().cloned().ok_or(Trouble::Unread)? {
            Token::Number(_) => self.number(),
            Token::Sign(open @ ('(' | '[' | '⌊' | '⌈')) => {
                self.at += 1;
                let bars = std::mem::take(&mut self.bars);
                let inner = self.sum()?;
                self.bars = bars;
                let (close, func) = match open {
                    '(' => (')', None),
                    '[' => (']', None),
                    '⌊' => ('⌋', Some(Func::Floor)),
                    _ => ('⌉', Some(Func::Ceil)),
                };
                self.expect(close)?;
                Ok(match func {
                    Some(func) => Expr::Call(func, inner.into()),
                    None => inner,
                })
            }
            Token::Sign('{') if latex => self.group(),
            Token::Sign('{') => self.typed_pieces(),
            Token::Sign('|') => {
                self.at += 1;
                self.bars += 1;
                let inner = self.sum()?;
                self.bars -= 1;
                self.expect('|')?;
                Ok(Expr::Call(Func::Abs, inner.into()))
            }
            Token::Sign('∞') => {
                self.at += 1;
                Ok(Expr::Num(f64::INFINITY))
            }
            Token::Begin(name) if name == "cases" => self.cases(),
            Token::Command(name) => {
                self.at += 1;
                self.command(&name)
            }
            Token::Word(word) => {
                self.at += 1;
                if latex {
                    self.letter(&word)
                } else {
                    self.word(&word)
                }
            }
            _ => Err(Trouble::Unread),
        }
    }

    fn letter(&mut self, letter: &str) -> Read {
        let bound = self.symbols.scopes.iter().any(|(own, _)| own == letter);
        let sub = matches!(self.token(self.at), Some(Token::Sub(_)));
        if letter == "e" && !bound && !sub && (self.symbols.graph || self.sign('^')) {
            return Ok(Expr::Num(std::f64::consts::E));
        }
        self.name(letter)
    }

    fn word(&mut self, word: &str) -> Read {
        // A name somebody gave a meaning comes before the usual one.
        let known = self.symbols.names.iter().any(|name| name == word);
        if self.symbols.functions.contains_key(word) || (known && !self.sign('(')) {
            return self.name(word);
        }
        match word {
            "pi" => return Ok(Expr::Num(std::f64::consts::PI)),
            "e" => return Ok(Expr::Num(std::f64::consts::E)),
            "inf" | "infinity" => return Ok(Expr::Num(f64::INFINITY)),
            _ => {}
        }
        if self.sign('(')
            && let Some(kind) = match word {
                "sum" => Some(Kind::Sum),
                "product" | "prod" => Some(Kind::Product),
                "integral" | "integrate" | "int" => Some(Kind::Integral),
                _ => None,
            }
        {
            // sum(1/k^2, k, 1, n)
            let arguments = self.arguments()?;
            let [body, over, from, to] = &arguments[..] else {
                return Err(Trouble::Unread);
            };
            let [Token::Word(name)] = &self.tokens[over.clone()] else {
                return Err(Trouble::Unread);
            };
            let name = name.clone();
            let (from, to) = (self.within(from.clone())?, self.within(to.clone())?);
            let over = self.symbols.bind(&name);
            let body = self.within(body.clone());
            self.symbols.unbind();
            return Ok(Expr::Total(Box::new(Total {
                kind,
                over,
                from,
                to,
                body: body?,
            })));
        }
        if let Some(func) = Func2::named(word)
            && self.sign('(')
        {
            let mut values = Vec::new();
            for argument in self.arguments()? {
                values.push(self.within(argument)?);
            }
            return pairs(func, values);
        }
        if let Some(func) = Func::named(word) {
            if func == Func::Log10 && self.sign('(') {
                let place = self.at;
                let arguments = self.arguments()?;
                if let [value, base] = &arguments[..] {
                    let (value, base) = (self.within(value.clone())?, self.within(base.clone())?);
                    return Ok(logarithm(value, base));
                }
                self.at = place;
            }
            return self.call(func);
        }
        // `k(x + 1)` is a product, but `sn(x)` is a slip.
        if self.symbols.graph && word.len() > 1 && !known && self.sign('(') {
            return Err(Trouble::Unknown(word.to_owned()));
        }
        self.name(word)
    }

    fn command(&mut self, name: &str) -> Read {
        match name {
            "frac" => self.fraction(),
            "sqrt" => {
                if self.eat('[') {
                    let index = self.sum()?;
                    self.expect(']')?;
                    let radicand = self.argument()?;
                    let power = Expr::Div(Expr::Num(1.).into(), index.into());
                    Ok(Expr::Pow(radicand.into(), power.into()))
                } else if self.syntax == Syntax::Plain {
                    self.call(Func::Sqrt)
                } else {
                    Ok(Expr::Call(Func::Sqrt, self.argument()?.into()))
                }
            }
            "binom" => {
                let (n, k) = (self.argument()?, self.argument()?);
                Ok(Expr::Pair(Func2::Choose, n.into(), k.into()))
            }
            "pi" => Ok(Expr::Num(std::f64::consts::PI)),
            "e" => Ok(Expr::Num(std::f64::consts::E)),
            "int" => self.integral(),
            "sum" => self.total(Kind::Sum),
            "prod" => self.total(Kind::Product),
            "min" | "max" if self.sign('(') => {
                let func = if name == "min" {
                    Func2::Min
                } else {
                    Func2::Max
                };
                let mut values = Vec::new();
                for argument in self.arguments()? {
                    values.push(self.within(argument)?);
                }
                pairs(func, values)
            }
            "log" => {
                let base = match self.peek() {
                    Some(Token::Sub(text)) => Some(text.clone()),
                    _ => None,
                };
                match base {
                    Some(text) => {
                        self.at += 1;
                        let base = self.script_text(&text)?;
                        let Expr::Call(_, value) = self.call(Func::Ln)? else {
                            return Err(Trouble::Unread);
                        };
                        Ok(logarithm(*value, base))
                    }
                    None => self.call(Func::Log10),
                }
            }
            name if GREEK.contains(&name) => self.name(&format!("\\{name}")),
            // \mathrm{Re} is also the Reynolds number.
            "Re" | "Im"
                if !matches!(self.peek(), Some(Token::Sign('(' | '{') | Token::Word(_))) =>
            {
                self.name(name)
            }
            name => match Func::named(name) {
                Some(func) => self.call(func),
                None => Err(Trouble::Unread),
            },
        }
    }

    /// Whether a letter that can be a variable stands at `at`.
    fn letter_at(&self, at: usize) -> Option<String> {
        match self.token(at)? {
            Token::Word(word) => Some(word.clone()),
            Token::Command(name) if GREEK.contains(&name.as_str()) => Some(format!("\\{name}")),
            _ => None,
        }
    }

    /// `d`, `d^2`, `dy` or `d^2 y` alone in braces at `at`: the order, what is differentiated
    /// and where the braces end.
    fn differential(&self, at: usize) -> Option<(usize, Option<String>, usize)> {
        let is_d = |at: usize| match self.token(at) {
            Some(Token::Word(word)) => word == "d",
            Some(Token::Command(name)) => name == "partial",
            _ => false,
        };
        if self.token(at)? != &Token::Sign('{') || !is_d(at + 1) {
            return None;
        }
        let mut at = at + 2;
        let mut order = 1;
        let mut raised = |at: usize| -> Option<usize> {
            if self.token(at)? != &Token::Sign('^') {
                return None;
            }
            let (digit, next) = match self.token(at + 1)? {
                Token::Number(text) => (text, at + 2),
                Token::Sign('{') => match self.token(at + 2)? {
                    Token::Number(text) => (text, at + 4),
                    _ => return None,
                },
                _ => return None,
            };
            order = digit.parse().ok()?;
            Some(next)
        };
        at = raised(at).unwrap_or(at);
        let of = self.letter_at(at);
        at += usize::from(of.is_some());
        at = raised(at).unwrap_or(at);
        (self.token(at)? == &Token::Sign('}')).then_some((order, of, at + 1))
    }

    /// `\frac{a}{b}`, or the derivative `\frac{d}{dx}`.
    fn fraction(&mut self) -> Read {
        self.peek();
        if self.symbols.graph
            && let Some((order, of, next)) = self.differential(self.at)
            && let Some((_, Some(over), next)) = self.differential(next)
            && order <= 4
        {
            self.at = next;
            let body = match of {
                // dy/dx is what a differential equation is about.
                Some(name) => {
                    self.symbols.index(&over);
                    let name = format!("{name}{}", "'".repeat(order));
                    return Ok(Expr::Var(self.symbols.index(&name)));
                }
                None => self.product()?,
            };
            let over = self.symbols.index(&over);
            return Ok((0..order).fold(body, |body, _| calculus::derivative(&body, over)));
        }
        let (top, bottom) = (self.argument()?, self.argument()?);
        Ok(Expr::Div(top.into(), bottom.into()))
    }

    /// The limits after `\int` or `\sum`, in either order.
    fn limits(&mut self) -> Result<(Option<String>, Option<Expr>), Trouble> {
        let (mut lower, mut upper) = (None, None);
        loop {
            if let Some(Token::Sub(text)) = self.peek() {
                lower = Some(text.clone());
                self.at += 1;
            } else if upper.is_none() && self.eat('^') {
                upper = Some(self.nested(Self::script)?);
            } else {
                return Ok((lower, upper));
            }
        }
    }

    fn integral(&mut self) -> Read {
        let (Some(from), Some(to)) = self.limits()? else {
            return Err(Trouble::Unread);
        };
        let from = self.script_text(&from)?;
        self.peek();
        let start = self.at;
        let (at, inside) =
            closing_differential(&self.tokens[..self.end], start).ok_or(Trouble::Unread)?;
        let mut name = self.letter_at(at + 1).ok_or(Trouble::Unread)?;
        let mut width = 2;
        if let Some(Token::Sub(text)) = self.token(at + 2) {
            name = format!("{name}_{{{text}}}");
            width = 3;
        }
        let over = self.symbols.bind(&name);
        let body = if inside {
            // \frac{dx}{x}: the differential is part of the integrand and counts as one.
            self.tokens[at] = Token::Number("1".into());
            self.tokens[at + 1..at + width].fill(Token::Text(String::new()));
            self.product()
        } else if at == start {
            self.at = at + width;
            Ok(Expr::Num(1.))
        } else {
            let body = self.within(start..at);
            self.at = at + width;
            body
        };
        self.symbols.unbind();
        Ok(Expr::Total(Box::new(Total {
            kind: Kind::Integral,
            over,
            from,
            to,
            body: body?,
        })))
    }

    fn total(&mut self, kind: Kind) -> Read {
        let (Some(lower), Some(to)) = self.limits()? else {
            return Err(Trouble::Unread);
        };
        let (name, from) = lower.split_once('=').ok_or(Trouble::Unread)?;
        let name = name.trim();
        if name.is_empty()
            || !name
                .trim_start_matches('\\')
                .chars()
                .all(char::is_alphabetic)
        {
            return Err(Trouble::Unread);
        }
        let from = self.script_text(from)?;
        let over = self.symbols.bind(name);
        let body = self.nested(Self::product);
        self.symbols.unbind();
        Ok(Expr::Total(Box::new(Total {
            kind,
            over,
            from,
            to,
            body: body?,
        })))
    }

    /// `0 ≤ x < 1`, or several joined by "and". Only words means "otherwise".
    fn conditions(&mut self, range: Range<usize>) -> Result<Vec<Condition>, Trouble> {
        let joins = |token: &Token| match token {
            Token::Sign('∧' | ',') => true,
            Token::Word(word) => word == "and",
            Token::Text(text) => matches!(text.trim(), "and" | "und"),
            _ => false,
        };
        let mut conditions = Vec::new();
        let mut start = range.start;
        for at in range.clone().chain([range.end]) {
            if at < range.end && !joins(&self.tokens[at]) {
                continue;
            }
            let part = start..at;
            start = at + 1;
            let mut signs = Vec::new();
            let mut sides = Vec::new();
            let mut side = part.start;
            for place in part.clone() {
                if let Token::Sign(sign) = self.tokens[place]
                    && let Some(relation) = Relation::from_sign(sign)
                {
                    signs.push(relation);
                    sides.push(self.within(side..place)?);
                    side = place + 1;
                }
            }
            if signs.is_empty() {
                let words = self.tokens[part.clone()].iter().all(|token| match token {
                    Token::Text(_) => true,
                    Token::Word(word) => matches!(word.as_str(), "otherwise" | "else"),
                    _ => false,
                });
                if words {
                    continue;
                }
                return Err(Trouble::Unread);
            }
            sides.push(self.within(side..part.end)?);
            for (pair, relation) in sides.windows(2).zip(signs) {
                conditions.push(Condition {
                    left: pair[0].clone(),
                    relation,
                    right: pair[1].clone(),
                });
            }
        }
        Ok(conditions)
    }

    /// `\begin{cases} x^2 & x < 0 \\ x & x \ge 0 \end{cases}`
    fn cases(&mut self) -> Read {
        let start = self.at + 1;
        let end = environment_end(&self.tokens[..self.end], self.at).ok_or(Trouble::Unread)?;
        let mut pieces = Vec::new();
        for row in self.split(start..end, &Token::Break) {
            if row.is_empty() {
                continue;
            }
            let cells = self.split(row, &Token::Cell);
            let mut then = cells[0].clone();
            while !then.is_empty()
                && matches!(
                    self.tokens[then.end - 1],
                    Token::Sign(',' | ';') | Token::Text(_)
                )
            {
                then.end -= 1;
            }
            let when = match cells.get(1) {
                Some(cell) => self.conditions(cell.clone())?,
                None => Vec::new(),
            };
            pieces.push(Piece {
                when,
                then: self.within(then)?,
            });
        }
        self.at = end + 1;
        if pieces.is_empty() {
            return Err(Trouble::Unread);
        }
        Ok(Expr::Pieces(pieces))
    }

    /// `{x < 0: -x, x >= 0: x}`, where a last piece without a condition covers the rest.
    fn typed_pieces(&mut self) -> Read {
        let mut pieces = Vec::new();
        for piece in self.arguments()? {
            let halves = self.split(piece.clone(), &Token::Sign(':'));
            let (when, then) = match &halves[..] {
                [when, then] => (self.conditions(when.clone())?, then.clone()),
                _ => (Vec::new(), piece),
            };
            pieces.push(Piece {
                when,
                then: self.within(then)?,
            });
        }
        Ok(Expr::Pieces(pieces))
    }
}

fn in_degrees(value: Expr) -> Expr {
    let unit = Expr::Div(
        Expr::Num(std::f64::consts::PI).into(),
        Expr::Num(180.).into(),
    );
    Expr::Mul(value.into(), unit.into())
}

fn logarithm(value: Expr, base: Expr) -> Expr {
    match base {
        Expr::Num(10.) => Expr::Call(Func::Log10, value.into()),
        Expr::Num(2.) => Expr::Call(Func::Log2, value.into()),
        Expr::Num(std::f64::consts::E) => Expr::Call(Func::Ln, value.into()),
        base => Expr::Div(
            Expr::Call(Func::Ln, value.into()).into(),
            Expr::Call(Func::Ln, base.into()).into(),
        ),
    }
}

/// `max(a, b, c)` two at a time.
fn pairs(func: Func2, values: Vec<Expr>) -> Read {
    let several = matches!(func, Func2::Min | Func2::Max);
    if values.len() < 2 || (values.len() > 2 && !several) {
        return Err(Trouble::Unread);
    }
    values
        .into_iter()
        .reduce(|a, b| Expr::Pair(func, a.into(), b.into()))
        .ok_or(Trouble::Unread)
}

/// Pieces of `range` between `separator`s that aren't inside brackets or environments.
pub fn split(tokens: &[Token], range: Range<usize>, separator: &Token) -> Vec<Range<usize>> {
    let (mut parts, mut start, mut depth) = (Vec::new(), range.start, 0);
    for at in range.clone() {
        match &tokens[at] {
            token if depth == 0 && token == separator => {
                parts.push(start..at);
                start = at + 1;
            }
            Token::Sign('(' | '[' | '{' | '⟨') | Token::Begin(_) => depth += 1,
            Token::Sign(')' | ']' | '}' | '⟩') | Token::End(_) => depth -= 1,
            _ => {}
        }
    }
    parts.push(start..range.end);
    parts
}

/// Where the environment that begins at `at` ends.
pub fn environment_end(tokens: &[Token], at: usize) -> Option<usize> {
    let mut depth = 0;
    for (place, token) in tokens.iter().enumerate().skip(at) {
        match token {
            Token::Begin(_) => depth += 1,
            Token::End(_) => {
                depth -= 1;
                if depth == 0 {
                    return Some(place);
                }
            }
            _ => {}
        }
    }
    None
}

/// The `d x` that belongs to an integral whose body starts at `start`, and whether it stands
/// inside a group, as in `\frac{dx}{x}`.
pub fn closing_differential(tokens: &[Token], start: usize) -> Option<(usize, bool)> {
    let (mut open, mut depth) = (1, 0);
    for at in start..tokens.len() {
        match &tokens[at] {
            Token::Command(name) if name == "int" => open += 1,
            Token::Sign('(' | '[' | '{') => depth += 1,
            Token::Sign(')' | ']' | '}') => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            Token::Word(word) if word == "d" => {
                let variable = match tokens.get(at + 1) {
                    Some(Token::Word(_)) => true,
                    Some(Token::Command(name)) => GREEK.contains(&name.as_str()),
                    _ => false,
                };
                if variable {
                    open -= 1;
                    if open == 0 {
                        return Some((at, depth > 0));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value of a LaTeX formula where every variable is `x`.
    fn value(source: &str, x: f64) -> f64 {
        let mut symbols = Symbols {
            graph: true,
            ..Default::default()
        };
        let expr = parse(source, Syntax::Latex, &mut symbols)
            .unwrap_or_else(|trouble| panic!("{source}: {trouble:?}"));
        expr.eval(&vec![x; symbols.names.len()])
    }

    #[track_caller]
    fn is(source: &str, x: f64, expected: f64) {
        let value = value(source, x);
        assert!(
            (value - expected).abs() < 1e-7 * (1. + expected.abs()),
            "{source} at {x} is {value}, not {expected}"
        );
    }

    #[test]
    fn reads_the_ways_people_write_functions() {
        use std::f64::consts::PI;
        is("\\sin 2\\pi x", 0.3, (0.6 * PI).sin());
        is("\\sin x \\cos x", 0.7, 0.7_f64.sin() * 0.7_f64.cos());
        is("\\sin x (1 + x)", 0.7, 0.7_f64.sin() * 1.7);
        is("\\sin 2(x + 1)", 0.7, 3.4_f64.sin());
        is("\\sin^2 x + \\cos^2 x", 0.7, 1.);
        is("\\sin^{-1} x", 0.5, PI / 6.);
        is("\\sin 30^\\circ + \\cos 60^{\\circ}", 0., 1.);
        is("\\frac12 x + \\frac1x", 2., 1.5);
        is("\\sqrt2 \\cdot \\sqrt x", 2., 2.);
        is("\\log_2 x + \\log_{10} 100 + \\ln e", 8., 6.);
        is("\\log_3 (x + 1)", 8., 2.);
        is("2|x| + |x - 3|", -1., 6.);
        is(
            "\\left\\lfloor x \\right\\rfloor + \\lceil x \\rceil",
            1.5,
            3.,
        );
        is("\\binom{5}{2} x", 1., 10.);
        is("\\dfrac{x}{1 + \\tfrac{1}{x}}", 1., 0.5);
        is("e^{-x} \\, e^x", 3., 1.);
        is("\\exp\\left(-\\frac{x}{2}\\right)", 2., (-1_f64).exp());
        is("3{,}5 x + 10\\,000", 2., 10_007.);
        is("9.81\\,\\mathrm{m/s^2} \\cdot x", 2., 19.62);
        is("\\mathrm{sgn}(x) x²", -3., -9.);
    }

    #[test]
    fn reads_sums_integrals_derivatives_and_cases() {
        is("\\sum_{n=0}^{20} \\frac{x^n}{n!}", 1., std::f64::consts::E);
        is("\\sum_{k=1}^{4} k x", 2., 20.);
        is("\\prod_{k=1}^{4} k", 0., 24.);
        is("\\int_0^1 x^2 \\, dx", 9., 1. / 3.);
        is("\\int_0^x t \\, \\mathrm{d}t + 1", 2., 3.);
        is("\\int_1^x \\frac{dt}{t}", 2., 2_f64.ln());
        is("\\int_0^1 \\int_0^y s \\, ds \\, dy", 0., 1. / 6.);
        is("\\frac{d}{dx} x^3", 2., 12.);
        is("\\frac{d^2}{dx^2}\\left(x^3\\right) + 1", 2., 13.);
        let steps = "\\begin{cases} x^2 & \\text{if } x < 0 \\\\ 2x & 0 \\le x < 1 \\\\ 5, & \\text{otherwise} \\end{cases}";
        is(steps, -3., 9.);
        is(steps, 0.5, 1.);
        is(steps, 4., 5.);
    }

    #[test]
    fn names_mean_what_the_note_says() {
        let mut symbols = Symbols {
            graph: true,
            ..Default::default()
        };
        let mut read = |source: &str| parse(source, Syntax::Latex, &mut symbols);
        assert_eq!(read("f(x) + 1"), Err(Trouble::Unknown("f".into())));
        assert_eq!(read("2 B(t)"), Err(Trouble::Unknown("B".into())));
        assert!(read("a(x + 1)").is_ok());
        assert!(read("\\begin{pmatrix}1\\\\2\\end{pmatrix}").is_err());
        assert!(read("\\frac{dy}{dx} + y'").is_ok());
        assert!(symbols.names.contains(&"y'".to_owned()));
        // Letters keep their subscripts apart.
        parse("V_{th} + V_1 + V", Syntax::Latex, &mut symbols).unwrap();
        for name in ["V_{th}", "V_{1}", "V"] {
            assert!(symbols.names.contains(&name.to_owned()), "{name}");
        }
    }

    #[test]
    fn unfinished_text_is_refused_without_panicking() {
        for source in [
            "\\frac{1}{",
            "\\sum_{n=1}",
            "x^",
            "\\int_0^1 x",
            "\\begin{cases} x",
            "{x < 1:",
            "(",
            "|x",
            "sum(k, k, 1",
            "\\",
            "_",
            "\\log_",
            "x \\le",
            "\\frac{d}{dx}",
            "{,}",
            "f'(",
        ] {
            for syntax in [Syntax::Latex, Syntax::Plain] {
                for graph in [true, false] {
                    let mut symbols = Symbols {
                        graph,
                        ..Default::default()
                    };
                    let _ = parse(source, syntax, &mut symbols);
                    assert!(symbols.scopes.is_empty(), "{source}");
                }
            }
        }
    }
}
