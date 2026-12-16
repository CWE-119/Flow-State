//! The OpenSCAD language, evaluated to signed distance solids.
//!
//! Covers what parametric engineering parts use: variables, modules with children,
//! functions and function literals, `if`/`for`/`let`/`intersection_for`, list
//! comprehensions, the usual built-in functions, 3D and 2D primitives, transforms,
//! booleans, extrusions, `offset`, `hull` and `minkowski`. Anything else is skipped with a
//! note, never silently.

use super::solid::{self, Affine, Shape, V3};
use anyhow::{Result, anyhow, bail, ensure};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type Name = Rc<str>;

// ----- Tokens -------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Sym(&'static str),
    End,
}

struct Token {
    tok: Tok,
    line: usize,
}

const SYMBOLS: [&str; 28] = [
    "<=", ">=", "==", "!=", "&&", "||", "(", ")", "[", "]", "{", "}", ",", ";", "=", ":", "?", "+",
    "-", "*", "/", "%", "^", "!", "<", ">", ".", "#",
];

fn lex(source: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let (mut i, mut line) = (0, 1);
    let mut out = Vec::new();
    while let Some(&c) = chars.get(i) {
        let next = chars.get(i + 1).copied();
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '/' && next == Some('/') {
            while chars.get(i).is_some_and(|c| *c != '\n') {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                line += usize::from(chars[i] == '\n');
                i += 1;
            }
            i += 2;
        } else if c.is_ascii_digit() || (c == '.' && next.is_some_and(|d| d.is_ascii_digit())) {
            let start = i;
            while chars
                .get(i)
                .is_some_and(|c| c.is_ascii_digit() || *c == '.')
            {
                i += 1;
            }
            if matches!(chars.get(i), Some('e' | 'E')) {
                let mut j = i + 1;
                if matches!(chars.get(j), Some('+' | '-')) {
                    j += 1;
                }
                if chars.get(j).is_some_and(char::is_ascii_digit) {
                    i = j;
                    while chars.get(i).is_some_and(char::is_ascii_digit) {
                        i += 1;
                    }
                }
            }
            let text: String = chars[start..i].iter().collect();
            let value = text
                .parse()
                .map_err(|_| anyhow!("Line {line}: “{text}” isn't a number"))?;
            out.push(Token {
                tok: Tok::Num(value),
                line,
            });
        } else if c.is_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while chars
                .get(i)
                .is_some_and(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            // `include <file>` and `use <file>` carry a path, not an expression.
            if word == "include" || word == "use" {
                let mut j = i;
                while chars.get(j).is_some_and(|c| *c == ' ' || *c == '\t') {
                    j += 1;
                }
                if chars.get(j) == Some(&'<') {
                    let end = chars[j..]
                        .iter()
                        .position(|c| *c == '>' || *c == '\n')
                        .map_or(chars.len(), |p| j + p);
                    let path: String = chars[j + 1..end].iter().collect();
                    out.push(Token {
                        tok: Tok::Ident(word),
                        line,
                    });
                    out.push(Token {
                        tok: Tok::Str(path),
                        line,
                    });
                    i = (end + 1).min(chars.len());
                    continue;
                }
            }
            out.push(Token {
                tok: Tok::Ident(word),
                line,
            });
        } else if c == '"' {
            i += 1;
            let mut text = String::new();
            loop {
                let Some(&ch) = chars.get(i) else {
                    bail!("Line {line}: a string is missing its closing quote");
                };
                i += 1;
                match ch {
                    '"' => break,
                    '\\' => {
                        let escaped = chars.get(i).copied().unwrap_or('\\');
                        i += 1;
                        text.push(match escaped {
                            'n' => '\n',
                            't' => '\t',
                            'r' => '\r',
                            other => other,
                        });
                    }
                    other => {
                        line += usize::from(other == '\n');
                        text.push(other);
                    }
                }
            }
            out.push(Token {
                tok: Tok::Str(text),
                line,
            });
        } else {
            let pair: String = chars[i..(i + 2).min(chars.len())].iter().collect();
            let symbol = SYMBOLS
                .iter()
                .find(|s| s.len() == 2 && **s == pair)
                .or_else(|| SYMBOLS.iter().find(|s| s.len() == 1 && s.starts_with(c)))
                .ok_or_else(|| anyhow!("Line {line}: unexpected “{c}”"))?;
            i += symbol.len();
            out.push(Token {
                tok: Tok::Sym(symbol),
                line,
            });
        }
    }
    out.push(Token {
        tok: Tok::End,
        line,
    });
    Ok(out)
}

// ----- Syntax tree --------------------------------------------------------------------

enum Expr {
    Num(f64),
    Str(Name),
    Bool(bool),
    Undef,
    Var(Name),
    Vector(Vec<Expr>),
    Range(Box<Expr>, Option<Box<Expr>>, Box<Expr>),
    Unary(&'static str, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Arg>),
    Index(Box<Expr>, Box<Expr>),
    Member(Box<Expr>, Name),
    Let(Vec<Arg>, Box<Expr>),
    Echo(Vec<Arg>, Box<Expr>),
    Assert(Vec<Arg>, Box<Expr>),
    Lambda(Rc<Function>),
    // List comprehension parts; only valid inside [ ].
    For(Vec<Arg>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Option<Box<Expr>>),
    Each(Box<Expr>),
}

struct Arg {
    name: Option<Name>,
    value: Expr,
}

struct Param {
    name: Name,
    default: Option<Expr>,
}

struct Function {
    params: Vec<Param>,
    body: Expr,
}

struct Module {
    params: Vec<Param>,
    body: Rc<[Stmt]>,
}

struct Call {
    name: Name,
    args: Vec<Arg>,
    children: Rc<[Stmt]>,
    modifier: Option<&'static str>,
    line: usize,
}

enum Stmt {
    Assign(Name, Expr),
    Module(Name, Rc<Module>),
    Function(Name, Rc<Function>),
    Call(Call),
    If(Expr, Rc<[Stmt]>, Rc<[Stmt]>),
    Include(String),
}

impl Stmt {
    /// Statements that make geometry, which `children(i)` and booleans count.
    fn is_object(&self) -> bool {
        matches!(self, Stmt::Call(_) | Stmt::If(..))
    }
}

// ----- Parser -------------------------------------------------------------------------

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.at].tok
    }
    fn peek_at(&self, offset: usize) -> &Tok {
        &self.tokens[(self.at + offset).min(self.tokens.len() - 1)].tok
    }
    fn line(&self) -> usize {
        self.tokens[self.at].line
    }
    fn bump(&mut self) -> Tok {
        let tok = self.tokens[self.at].tok.clone();
        if self.at + 1 < self.tokens.len() {
            self.at += 1;
        }
        tok
    }
    fn is(&self, symbol: &str) -> bool {
        matches!(self.peek(), Tok::Sym(s) if *s == symbol)
    }
    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek(), Tok::Ident(w) if w == word)
    }
    fn eat(&mut self, symbol: &str) -> bool {
        let found = self.is(symbol);
        if found {
            self.bump();
        }
        found
    }
    fn expect(&mut self, symbol: &str) -> Result<()> {
        if self.eat(symbol) {
            return Ok(());
        }
        bail!(
            "Line {}: expected “{symbol}” but found {}",
            self.line(),
            describe(self.peek())
        )
    }
    fn ident(&mut self) -> Result<Name> {
        match self.bump() {
            Tok::Ident(name) => Ok(name.into()),
            other => bail!(
                "Line {}: expected a name but found {}",
                self.line(),
                describe(&other)
            ),
        }
    }

    fn statements(&mut self, until_brace: bool) -> Result<Vec<Stmt>> {
        let mut out = Vec::new();
        loop {
            if until_brace && self.eat("}") {
                return Ok(out);
            }
            if *self.peek() == Tok::End {
                ensure!(!until_brace, "Line {}: a “{{” is never closed", self.line());
                return Ok(out);
            }
            if let Some(stmt) = self.statement()? {
                out.push(stmt);
            }
        }
    }

    /// A statement or a `{ }` block, as the body of a module, `if` or call.
    fn body(&mut self) -> Result<Rc<[Stmt]>> {
        if self.eat("{") {
            return Ok(self.statements(true)?.into());
        }
        Ok(self.statement()?.into_iter().collect::<Vec<_>>().into())
    }

    fn statement(&mut self) -> Result<Option<Stmt>> {
        let line = self.line();
        if self.eat(";") {
            return Ok(None);
        }
        if self.eat("{") {
            let children = self.statements(true)?.into();
            return Ok(Some(Stmt::Call(Call {
                name: "group".into(),
                args: Vec::new(),
                children,
                modifier: None,
                line,
            })));
        }
        let mut modifier = None;
        while let Tok::Sym(symbol @ ("*" | "!" | "#" | "%")) = self.peek() {
            modifier = Some(*symbol);
            self.bump();
        }
        let word = match self.peek() {
            Tok::Ident(word) => word.clone(),
            other => bail!("Line {line}: unexpected {}", describe(other)),
        };
        match word.as_str() {
            "module" if modifier.is_none() => {
                self.bump();
                let name = self.ident()?;
                let params = self.params()?;
                let body = self.body()?;
                Ok(Some(Stmt::Module(name, Rc::new(Module { params, body }))))
            }
            "function" if modifier.is_none() => {
                self.bump();
                let name = self.ident()?;
                let params = self.params()?;
                self.expect("=")?;
                let body = self.expr()?;
                self.expect(";")?;
                Ok(Some(Stmt::Function(
                    name,
                    Rc::new(Function { params, body }),
                )))
            }
            "include" | "use" if matches!(self.peek_at(1), Tok::Str(_)) => {
                self.bump();
                let Tok::Str(path) = self.bump() else {
                    unreachable!()
                };
                Ok(Some(Stmt::Include(path)))
            }
            "if" => {
                self.bump();
                self.expect("(")?;
                let condition = self.expr()?;
                self.expect(")")?;
                let then = self.body()?;
                let otherwise = if self.is_word("else") {
                    self.bump();
                    self.body()?
                } else {
                    Vec::new().into()
                };
                Ok(Some(Stmt::If(condition, then, otherwise)))
            }
            _ if modifier.is_none() && matches!(self.peek_at(1), Tok::Sym("=")) => {
                let name = self.ident()?;
                self.bump();
                let value = self.expr()?;
                self.expect(";")?;
                Ok(Some(Stmt::Assign(name, value)))
            }
            _ => {
                let name = self.ident()?;
                self.expect("(")?;
                let args = self.args(")")?;
                let children = if self.eat(";") {
                    Vec::new().into()
                } else {
                    self.body()?
                };
                Ok(Some(Stmt::Call(Call {
                    name,
                    args,
                    children,
                    modifier,
                    line,
                })))
            }
        }
    }

    fn params(&mut self) -> Result<Vec<Param>> {
        self.expect("(")?;
        let mut out = Vec::new();
        while !self.eat(")") {
            let name = self.ident()?;
            let default = if self.eat("=") {
                Some(self.expr()?)
            } else {
                None
            };
            out.push(Param { name, default });
            if !self.eat(",") {
                self.expect(")")?;
                break;
            }
        }
        Ok(out)
    }

    /// Arguments up to the closing symbol (already past the opening one).
    fn args(&mut self, close: &str) -> Result<Vec<Arg>> {
        let mut out = Vec::new();
        while !self.eat(close) {
            let named =
                matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Sym("="));
            let name = if named {
                let name = self.ident()?;
                self.bump();
                Some(name)
            } else {
                None
            };
            out.push(Arg {
                name,
                value: self.expr()?,
            });
            if !self.eat(",") {
                self.expect(close)?;
                break;
            }
        }
        Ok(out)
    }

    fn expr(&mut self) -> Result<Expr> {
        let wrapper = match self.peek() {
            Tok::Ident(word) if matches!(self.peek_at(1), Tok::Sym("(")) => match word.as_str() {
                "let" | "echo" | "assert" => Some(word.clone()),
                _ => None,
            },
            _ => None,
        };
        if let Some(word) = wrapper {
            self.bump();
            self.bump();
            let args = self.args(")")?;
            // `echo(...)` and `assert(...)` may stand alone as values.
            let body = Box::new(if self.starts_expr() {
                self.expr()?
            } else {
                Expr::Undef
            });
            return Ok(match word.as_str() {
                "let" => Expr::Let(args, body),
                "echo" => Expr::Echo(args, body),
                _ => Expr::Assert(args, body),
            });
        }
        if self.is_word("function") && matches!(self.peek_at(1), Tok::Sym("(")) {
            self.bump();
            let params = self.params()?;
            let body = self.expr()?;
            return Ok(Expr::Lambda(Rc::new(Function { params, body })));
        }
        let condition = self.binary(0)?;
        if self.eat("?") {
            let then = self.expr()?;
            self.expect(":")?;
            let otherwise = self.expr()?;
            return Ok(Expr::Ternary(
                Box::new(condition),
                Box::new(then),
                Box::new(otherwise),
            ));
        }
        Ok(condition)
    }

    fn starts_expr(&self) -> bool {
        !matches!(
            self.peek(),
            Tok::End | Tok::Sym(")" | "]" | "}" | "," | ";" | ":")
        )
    }

    fn binary(&mut self, level: usize) -> Result<Expr> {
        const LEVELS: [&[&str]; 6] = [
            &["||"],
            &["&&"],
            &["==", "!="],
            &["<", "<=", ">", ">="],
            &["+", "-"],
            &["*", "/", "%"],
        ];
        let Some(ops) = LEVELS.get(level) else {
            return self.unary();
        };
        let mut left = self.binary(level + 1)?;
        while let Tok::Sym(symbol) = self.peek() {
            let Some(op) = ops.iter().find(|op| *op == symbol).copied() else {
                break;
            };
            self.bump();
            let right = self.binary(level + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr> {
        if let Tok::Sym(op @ ("-" | "+" | "!")) = self.peek() {
            let op = *op;
            self.bump();
            return Ok(Expr::Unary(op, Box::new(self.unary()?)));
        }
        let base = self.postfix()?;
        if self.eat("^") {
            return Ok(Expr::Binary("^", Box::new(base), Box::new(self.unary()?)));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> Result<Expr> {
        let mut value = self.primary()?;
        loop {
            if self.eat("(") {
                value = Expr::Call(Box::new(value), self.args(")")?);
            } else if self.eat("[") {
                let index = self.expr()?;
                self.expect("]")?;
                value = Expr::Index(Box::new(value), Box::new(index));
            } else if self.is(".") {
                self.bump();
                value = Expr::Member(Box::new(value), self.ident()?);
            } else {
                return Ok(value);
            }
        }
    }

    fn primary(&mut self) -> Result<Expr> {
        let line = self.line();
        Ok(match self.bump() {
            Tok::Num(n) => Expr::Num(n),
            Tok::Str(s) => Expr::Str(s.into()),
            Tok::Ident(word) => match word.as_str() {
                "true" => Expr::Bool(true),
                "false" => Expr::Bool(false),
                "undef" => Expr::Undef,
                _ => Expr::Var(word.into()),
            },
            Tok::Sym("(") => {
                let inner = self.expr()?;
                self.expect(")")?;
                inner
            }
            Tok::Sym("[") => self.vector()?,
            other => bail!("Line {line}: unexpected {}", describe(&other)),
        })
    }

    /// After “[”: a list, a range or a list comprehension.
    fn vector(&mut self) -> Result<Expr> {
        if self.eat("]") {
            return Ok(Expr::Vector(Vec::new()));
        }
        let first = self.element()?;
        if self.eat(":") {
            let second = self.expr()?;
            let range = if self.eat(":") {
                let end = self.expr()?;
                Expr::Range(Box::new(first), Some(Box::new(second)), Box::new(end))
            } else {
                Expr::Range(Box::new(first), None, Box::new(second))
            };
            self.expect("]")?;
            return Ok(range);
        }
        let mut items = vec![first];
        while self.eat(",") {
            if self.is("]") {
                break;
            }
            items.push(self.element()?);
        }
        self.expect("]")?;
        Ok(Expr::Vector(items))
    }

    fn element(&mut self) -> Result<Expr> {
        let opens = matches!(self.peek_at(1), Tok::Sym("("));
        if opens && self.is_word("for") {
            self.bump();
            self.bump();
            let args = self.args(")")?;
            ensure!(
                args.iter().all(|a| a.name.is_some()),
                "Line {}: only for (name = list) loops are supported in lists",
                self.line()
            );
            return Ok(Expr::For(args, Box::new(self.element()?)));
        }
        if opens && self.is_word("if") {
            self.bump();
            self.bump();
            let condition = self.expr()?;
            self.expect(")")?;
            let then = self.element()?;
            let otherwise = if self.is_word("else") {
                self.bump();
                Some(Box::new(self.element()?))
            } else {
                None
            };
            return Ok(Expr::If(Box::new(condition), Box::new(then), otherwise));
        }
        if opens && self.is_word("let") {
            self.bump();
            self.bump();
            let args = self.args(")")?;
            return Ok(Expr::Let(args, Box::new(self.element()?)));
        }
        if self.is_word("each") {
            self.bump();
            return Ok(Expr::Each(Box::new(self.element()?)));
        }
        self.expr()
    }
}

fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Num(n) => format!("the number {n}"),
        Tok::Str(s) => format!("the text \"{s}\""),
        Tok::Ident(w) => format!("“{w}”"),
        Tok::Sym(s) => format!("“{s}”"),
        Tok::End => "the end of the code".into(),
    }
}

fn parse(source: &str) -> Result<Vec<Stmt>> {
    let mut parser = Parser {
        tokens: lex(source)?,
        at: 0,
    };
    parser.statements(false)
}

// ----- Values and scopes --------------------------------------------------------------

#[derive(Clone)]
enum Value {
    Undef,
    Bool(bool),
    Num(f64),
    Str(Name),
    List(Rc<Vec<Value>>),
    Range(f64, f64, f64),
    Func(Rc<Function>, Rc<Scope>),
}

impl Value {
    fn truthy(&self) -> bool {
        match self {
            Value::Undef => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.,
            Value::Str(s) => !s.is_empty(),
            Value::List(items) => !items.is_empty(),
            Value::Range(..) | Value::Func(..) => true,
        }
    }
    fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }
    fn list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(items))
    }
    fn numbers(&self) -> Option<Vec<f64>> {
        match self {
            Value::List(items) => items.iter().map(Value::num).collect(),
            _ => None,
        }
    }
    fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Undef, Value::Undef) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::List(a), Value::List(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.same(y))
            }
            (Value::Range(a, b, c), Value::Range(d, e, f)) => (a, b, c) == (d, e, f),
            _ => false,
        }
    }
    fn show(&self, quoted: bool) -> String {
        match self {
            Value::Undef => "undef".into(),
            Value::Bool(b) => b.to_string(),
            Value::Num(n) => number(*n),
            Value::Str(s) if quoted => format!("\"{s}\""),
            Value::Str(s) => s.to_string(),
            Value::List(items) => format!(
                "[{}]",
                items
                    .iter()
                    .map(|v| v.show(true))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Value::Range(a, s, b) => format!("[{} : {} : {}]", number(*a), number(*s), number(*b)),
            Value::Func(..) => "function".into(),
        }
    }
}

/// Numbers as OpenSCAD prints them: whole numbers bare, others to six significant digits.
pub fn number(n: f64) -> String {
    if n.fract() == 0. && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }
    if !n.is_finite() {
        return if n.is_nan() {
            "nan".into()
        } else if n > 0. {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    let digits = (5 - n.abs().log10().floor() as i32).clamp(0, 12) as usize;
    let text = format!("{n:.digits$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.to_string()
}

struct Children {
    statements: Rc<[Stmt]>,
    scope: Rc<Scope>,
}

#[derive(Default)]
struct Scope {
    vars: RefCell<HashMap<Name, Value>>,
    functions: RefCell<HashMap<Name, Rc<Function>>>,
    modules: RefCell<HashMap<Name, Rc<Module>>>,
    /// Where names are looked up after this scope (lexical scoping).
    parent: Option<Rc<Scope>>,
    /// The calling scope, for `$` variables, which are dynamically scoped.
    caller: Option<Rc<Scope>>,
    children: Option<Children>,
}

impl Scope {
    fn child(parent: &Rc<Scope>) -> Rc<Scope> {
        Rc::new(Scope {
            parent: Some(parent.clone()),
            ..Scope::default()
        })
    }
    fn set(&self, name: Name, value: Value) {
        self.vars.borrow_mut().insert(name, value);
    }
    fn lookup(self: &Rc<Scope>, name: &str) -> Option<Value> {
        let mut scope = self.clone();
        loop {
            if let Some(value) = scope.vars.borrow().get(name) {
                return Some(value.clone());
            }
            let next = if name.starts_with('$') {
                scope.caller.clone().or_else(|| scope.parent.clone())
            } else {
                scope.parent.clone()
            };
            scope = next?;
        }
    }
    fn function(self: &Rc<Scope>, name: &str) -> Option<(Rc<Function>, Rc<Scope>)> {
        let mut scope = self.clone();
        loop {
            if let Some(f) = scope.functions.borrow().get(name) {
                return Some((f.clone(), scope.clone()));
            }
            scope = scope.parent.clone()?;
        }
    }
    fn module(self: &Rc<Scope>, name: &str) -> Option<(Rc<Module>, Rc<Scope>)> {
        let mut scope = self.clone();
        loop {
            if let Some(m) = scope.modules.borrow().get(name) {
                return Some((m.clone(), scope.clone()));
            }
            scope = scope.parent.clone()?;
        }
    }
    fn children(self: &Rc<Scope>) -> Option<(Rc<[Stmt]>, Rc<Scope>)> {
        let mut scope = self.clone();
        loop {
            if let Some(children) = &scope.children {
                return Some((children.statements.clone(), children.scope.clone()));
            }
            scope = scope.parent.clone()?;
        }
    }
}

/// Evaluated call arguments.
struct Args {
    positional: Vec<Value>,
    named: Vec<(Name, Value)>,
}

impl Args {
    fn get(&self, name: &str, position: usize) -> Option<&Value> {
        self.named
            .iter()
            .rev()
            .find(|(n, _)| &**n == name)
            .map(|(_, v)| v)
            .or_else(|| self.positional.get(position))
            .filter(|v| !matches!(v, Value::Undef))
    }
    fn named(&self, name: &str) -> Option<&Value> {
        self.get(name, usize::MAX)
    }
    fn num(&self, name: &str, position: usize) -> Option<f64> {
        self.get(name, position).and_then(Value::num)
    }
    fn flag(&self, name: &str, position: usize) -> bool {
        self.get(name, position).is_some_and(Value::truthy)
    }
}

// ----- Evaluation ---------------------------------------------------------------------

/// The result of running a program.
pub struct Model {
    pub shape: Shape,
    /// Things the preview leaves out or approximates.
    pub notes: Vec<String>,
    /// `echo()` output.
    pub echoes: Vec<String>,
    /// The top-level `density` (g/cm³), if the program sets one.
    pub density: Option<f64>,
}

const MAX_STEPS: usize = 2_000_000;
const MAX_DEPTH: usize = 500;
const MAX_ITEMS: usize = 1_000_000;

struct Interpreter {
    notes: Vec<String>,
    echoes: Vec<String>,
    steps: usize,
    depth: usize,
    root: Option<Shape>,
}

/// Runs an OpenSCAD program, on a thread with a large stack because recursive OpenSCAD
/// functions recurse in the interpreter too.
pub fn evaluate(source: &str) -> Result<Model> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("openscad".into())
            .stack_size(128 << 20)
            .spawn_scoped(scope, || run(source))?
            .join()
            .map_err(|_| anyhow!("The OpenSCAD interpreter stopped unexpectedly"))?
    })
}

fn run(source: &str) -> Result<Model> {
    let program = parse(source)?;
    let mut interpreter = Interpreter {
        notes: Vec::new(),
        echoes: Vec::new(),
        steps: 0,
        depth: 0,
        root: None,
    };
    let global = Rc::new(Scope::default());
    for (name, value) in [
        ("PI", Value::Num(std::f64::consts::PI)),
        ("$fn", Value::Num(0.)),
        ("$fa", Value::Num(12.)),
        ("$fs", Value::Num(2.)),
        ("$t", Value::Num(0.)),
        ("$preview", Value::Bool(true)),
        ("$children", Value::Num(0.)),
    ] {
        global.set(name.into(), value);
    }
    let shapes = interpreter.block(&program, &global, None)?;
    let mut shape = interpreter
        .root
        .take()
        .unwrap_or_else(|| Shape::union(shapes));
    if shape.is_2d() {
        interpreter.note("2D shapes are previewed 1 mm thick, as in OpenSCAD's preview");
        shape = Shape::Extrude {
            h: 1.,
            twist: 0.,
            scale: [1., 1.],
            shape: Box::new(shape),
        };
    }
    let density = global
        .lookup("density")
        .and_then(|v| v.num())
        .filter(|d| *d > 0.);
    Ok(Model {
        shape,
        notes: interpreter.notes,
        echoes: interpreter.echoes,
        density,
    })
}

impl Interpreter {
    fn note(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !self.notes.contains(&text) && self.notes.len() < 12 {
            self.notes.push(text);
        }
    }

    fn tick(&mut self) -> Result<()> {
        self.steps += 1;
        ensure!(
            self.steps <= MAX_STEPS,
            "The program takes too many steps (is a loop or a recursion endless?)"
        );
        Ok(())
    }

    fn enter(&mut self) -> Result<()> {
        self.depth += 1;
        ensure!(
            self.depth <= MAX_DEPTH,
            "Recursion goes deeper than {MAX_DEPTH} calls"
        );
        Ok(())
    }

    /// Runs a block: definitions first, then assignments, then the objects. With `select`,
    /// only those objects (by position among the objects) are made.
    fn block(
        &mut self,
        statements: &[Stmt],
        scope: &Rc<Scope>,
        select: Option<&[usize]>,
    ) -> Result<Vec<Shape>> {
        for statement in statements {
            match statement {
                Stmt::Module(name, module) => {
                    scope
                        .modules
                        .borrow_mut()
                        .insert(name.clone(), module.clone());
                }
                Stmt::Function(name, function) => {
                    scope
                        .functions
                        .borrow_mut()
                        .insert(name.clone(), function.clone());
                }
                _ => {}
            }
        }
        for statement in statements {
            if let Stmt::Assign(name, value) = statement {
                let value = self.expr(value, scope)?;
                scope.set(name.clone(), value);
            }
        }
        let mut out = Vec::new();
        for (index, statement) in statements.iter().filter(|s| s.is_object()).enumerate() {
            if select.is_some_and(|chosen| !chosen.contains(&index)) {
                continue;
            }
            out.push(self.object(statement, scope)?);
        }
        for statement in statements {
            if let Stmt::Include(path) = statement {
                self.note(format!(
                    "include/use <{path}> isn't loaded; paste what you need into the block"
                ));
            }
        }
        Ok(out)
    }

    fn object(&mut self, statement: &Stmt, scope: &Rc<Scope>) -> Result<Shape> {
        match statement {
            Stmt::Call(call) => {
                match call.modifier {
                    Some("*") => return Ok(Shape::Empty),
                    Some("%") => {
                        self.note("% (background) parts aren't part of the model");
                        return Ok(Shape::Empty);
                    }
                    _ => {}
                }
                self.tick()?;
                // Errors keep the innermost line, where the problem is.
                let shape = self.call(call, scope).map_err(|e| {
                    if e.to_string().starts_with("Line ") {
                        e
                    } else {
                        anyhow!("Line {}: {e}", call.line)
                    }
                })?;
                if call.modifier == Some("!") && self.root.is_none() {
                    self.root = Some(shape.clone());
                }
                Ok(shape)
            }
            Stmt::If(condition, then, otherwise) => {
                let branch = if self.expr(condition, scope)?.truthy() {
                    then
                } else {
                    otherwise
                };
                let inner = Scope::child(scope);
                Ok(Shape::union(self.block(branch, &inner, None)?))
            }
            _ => Ok(Shape::Empty),
        }
    }

    fn args(&mut self, args: &[Arg], scope: &Rc<Scope>) -> Result<Args> {
        let mut out = Args {
            positional: Vec::new(),
            named: Vec::new(),
        };
        for arg in args {
            let value = self.expr(&arg.value, scope)?;
            match &arg.name {
                Some(name) => out.named.push((name.clone(), value)),
                None => out.positional.push(value),
            }
        }
        Ok(out)
    }

    /// Calls `body` once per combination of the loop variables, nested in order.
    fn each_binding(
        &mut self,
        vars: &[Arg],
        scope: &Rc<Scope>,
        body: &mut dyn FnMut(&mut Self, &Rc<Scope>) -> Result<()>,
    ) -> Result<()> {
        let Some((first, rest)) = vars.split_first() else {
            return body(self, scope);
        };
        let values = self.expr(&first.value, scope)?;
        let Some(name) = &first.name else {
            // `for ([1, 2])` without a name still runs once per item.
            for _ in self.items(&values)? {
                self.tick()?;
                self.each_binding(rest, scope, body)?;
            }
            return Ok(());
        };
        for item in self.items(&values)? {
            self.tick()?;
            let inner = Scope::child(scope);
            inner.set(name.clone(), item);
            self.each_binding(rest, &inner, body)?;
        }
        Ok(())
    }

    fn items(&mut self, value: &Value) -> Result<Vec<Value>> {
        Ok(match value {
            Value::List(items) => items.as_ref().clone(),
            Value::Range(start, step, end) => {
                if *step == 0. || (end - start) / step < 0. {
                    return Ok(Vec::new());
                }
                let count = ((end - start) / step + 1e-9).floor() as usize + 1;
                ensure!(
                    count <= MAX_ITEMS,
                    "A range has more than {MAX_ITEMS} items"
                );
                (0..count)
                    .map(|i| Value::Num(start + step * i as f64))
                    .collect()
            }
            Value::Str(text) => text
                .chars()
                .map(|c| Value::Str(c.to_string().into()))
                .collect(),
            Value::Undef => Vec::new(),
            other => vec![other.clone()],
        })
    }

    fn call(&mut self, call: &Call, scope: &Rc<Scope>) -> Result<Shape> {
        let name = &*call.name;
        if let Some((module, definition)) = scope.module(name) {
            return self.user_module(call, &module, &definition, scope);
        }
        match name {
            "for" | "intersection_for" => {
                let mut shapes = Vec::new();
                let children = call.children.clone();
                self.each_binding(&call.args, scope, &mut |this, inner| {
                    let inner = Scope::child(inner);
                    shapes.push(Shape::union(this.block(&children, &inner, None)?));
                    Ok(())
                })?;
                return Ok(if name == "for" {
                    Shape::union(shapes)
                } else {
                    intersection(shapes)
                });
            }
            "let" => {
                let inner = Scope::child(scope);
                for arg in &call.args {
                    let value = self.expr(&arg.value, &inner)?;
                    if let Some(name) = &arg.name {
                        inner.set(name.clone(), value);
                    }
                }
                return Ok(Shape::union(self.block(&call.children, &inner, None)?));
            }
            "children" => {
                let Some((statements, caller)) = scope.children() else {
                    return Ok(Shape::Empty);
                };
                let args = self.args(&call.args, scope)?;
                let select = match args.get("index", 0) {
                    None => None,
                    Some(value) => Some(
                        self.items(value)?
                            .iter()
                            .filter_map(Value::num)
                            .map(|n| n as usize)
                            .collect::<Vec<_>>(),
                    ),
                };
                let inner = Scope::child(&caller);
                return Ok(Shape::union(self.block(
                    &statements,
                    &inner,
                    select.as_deref(),
                )?));
            }
            _ => {}
        }
        let args = self.args(&call.args, scope)?;
        // `$fn` and friends given to a call apply inside it.
        let inner = Rc::new(Scope {
            parent: Some(scope.clone()),
            caller: Some(scope.clone()),
            ..Scope::default()
        });
        for (name, value) in &args.named {
            if name.starts_with('$') {
                inner.set(name.clone(), value.clone());
            }
        }
        let fragments = inner.lookup("$fn").and_then(|v| v.num()).unwrap_or(0.);
        let children = |this: &mut Self| -> Result<Vec<Shape>> {
            let shapes = this.block(&call.children, &Scope::child(&inner), None)?;
            Ok(shapes
                .into_iter()
                .filter(|s| !matches!(s, Shape::Empty))
                .collect())
        };
        Ok(match name {
            "echo" => {
                let text = args
                    .positional
                    .iter()
                    .map(|v| v.show(true))
                    .chain(
                        args.named
                            .iter()
                            .map(|(n, v)| format!("{n} = {}", v.show(true))),
                    )
                    .collect::<Vec<_>>()
                    .join(", ");
                if self.echoes.len() < 200 {
                    self.echoes.push(text);
                }
                Shape::union(children(self)?)
            }
            "assert" => {
                if !args.get("condition", 0).is_some_and(Value::truthy) {
                    let message = args
                        .get("message", 1)
                        .map_or("assert failed".into(), |v| v.show(false));
                    bail!("{message}");
                }
                Shape::union(children(self)?)
            }
            "cube" => {
                let size = match args.get("size", 0) {
                    Some(Value::Num(s)) => [*s; 3],
                    Some(v) => vector(v, 1.)?,
                    None => [1.; 3],
                };
                if size.iter().any(|s| *s <= 0.) {
                    return Ok(Shape::Empty);
                }
                let half = size.map(|s| s / 2.);
                let shift = if args.flag("center", 1) {
                    [0.; 3]
                } else {
                    half
                };
                Shape::transformed(Affine::translate(shift), Shape::Box(half))?
            }
            "sphere" => {
                let r = radius(&args, "r", "d", 0).unwrap_or(1.);
                if r <= 0. {
                    return Ok(Shape::Empty);
                }
                Shape::Sphere(r)
            }
            "cylinder" => {
                let h = args.num("h", 0).unwrap_or(1.);
                let r = radius(&args, "r", "d", usize::MAX);
                let r1 = radius(&args, "r1", "d1", 1).or(r).unwrap_or(1.);
                let r2 = radius(&args, "r2", "d2", 2).or(r).unwrap_or(1.);
                if h <= 0. || (r1 <= 0. && r2 <= 0.) || r1 < 0. || r2 < 0. {
                    return Ok(Shape::Empty);
                }
                let sides = facets(fragments);
                let shape = match sides {
                    Some(n) if r1 == r2 => Shape::Extrude {
                        h,
                        twist: 0.,
                        scale: [1., 1.],
                        shape: Box::new(regular(n, r1)),
                    },
                    Some(n) if r1 > 0. => Shape::Extrude {
                        h,
                        twist: 0.,
                        scale: [r2 / r1; 2],
                        shape: Box::new(regular(n, r1)),
                    },
                    _ => Shape::Cone { h, r1, r2 },
                };
                let shift = if args.flag("center", 3) { -h / 2. } else { 0. };
                Shape::transformed(Affine::translate([0., 0., shift]), shape)?
            }
            "square" => {
                let size = match args.get("size", 0) {
                    Some(Value::Num(s)) => [*s, *s],
                    Some(v) => {
                        let v = vector(v, 1.)?;
                        [v[0], v[1]]
                    }
                    None => [1., 1.],
                };
                if size.iter().any(|s| *s <= 0.) {
                    return Ok(Shape::Empty);
                }
                let half = size.map(|s| s / 2.);
                let shift = if args.flag("center", 1) {
                    [0.; 3]
                } else {
                    [half[0], half[1], 0.]
                };
                Shape::transformed(Affine::translate(shift), Shape::Rect(half))?
            }
            "circle" => {
                let r = radius(&args, "r", "d", 0).unwrap_or(1.);
                if r <= 0. {
                    return Ok(Shape::Empty);
                }
                match facets(fragments) {
                    Some(n) => regular(n, r),
                    None => Shape::Circle(r),
                }
            }
            "polygon" => {
                let points: Vec<[f64; 2]> = match args.get("points", 0) {
                    Some(Value::List(items)) => items
                        .iter()
                        .map(|p| {
                            let v = p.numbers().filter(|v| v.len() >= 2)?;
                            Some([v[0], v[1]])
                        })
                        .collect::<Option<_>>()
                        .ok_or_else(|| anyhow!("polygon() points must be [x, y] pairs"))?,
                    _ => bail!("polygon() needs points"),
                };
                let loops = match args.get("paths", 1) {
                    Some(Value::List(paths)) => paths
                        .iter()
                        .map(|path| {
                            path.numbers()
                                .ok_or_else(|| anyhow!("polygon() paths must list point numbers"))?
                                .into_iter()
                                .map(|i| {
                                    points.get(i as usize).copied().ok_or_else(|| {
                                        anyhow!("polygon() path refers to point {i}, which doesn't exist")
                                    })
                                })
                                .collect::<Result<Vec<_>>>()
                        })
                        .collect::<Result<Vec<_>>>()?,
                    _ => vec![points],
                };
                if loops.iter().all(|l| l.len() < 3) {
                    return Ok(Shape::Empty);
                }
                Shape::Polygon(loops)
            }
            "linear_extrude" => {
                let h = args.num("height", 0).unwrap_or(100.);
                let twist = args.num("twist", usize::MAX).unwrap_or(0.);
                let scale = match args.named("scale") {
                    Some(Value::Num(s)) => [*s, *s],
                    Some(v) => {
                        let v = vector(v, 1.)?;
                        [v[0], v[1]]
                    }
                    None => [1., 1.],
                };
                let shapes = children(self)?;
                if shapes.iter().any(|s| !s.is_2d()) {
                    self.note(
                        "linear_extrude() only extrudes 2D shapes; 3D children were left out",
                    );
                }
                let profile = Shape::union(shapes.into_iter().filter(Shape::is_2d).collect());
                if h <= 0. || matches!(profile, Shape::Empty) {
                    return Ok(Shape::Empty);
                }
                let shift = if args.flag("center", 1) { -h / 2. } else { 0. };
                Shape::transformed(
                    Affine::translate([0., 0., shift]),
                    Shape::Extrude {
                        h,
                        twist,
                        scale,
                        shape: Box::new(profile),
                    },
                )?
            }
            "rotate_extrude" => {
                let angle = args
                    .num("angle", usize::MAX)
                    .unwrap_or(360.)
                    .clamp(-360., 360.);
                let profile = Shape::union(children(self)?);
                if !profile.is_2d() {
                    self.note("rotate_extrude() only turns 2D shapes");
                    return Ok(Shape::Empty);
                }
                if profile.bounds().is_some_and(|b| b.min[0] < -1e-9) {
                    self.note(
                        "rotate_extrude() profiles must stay at x ≥ 0; the rest was folded over",
                    );
                }
                let solid = Shape::Revolve(Box::new(profile));
                if angle.abs() >= 360. {
                    solid
                } else if angle > 0. {
                    Shape::Intersection(vec![solid, Shape::Sector(angle)])
                } else {
                    let mirrored =
                        Shape::transformed(Affine::mirror([0., 1., 0.]), Shape::Sector(-angle))?;
                    Shape::Intersection(vec![solid, mirrored])
                }
            }
            "translate" => {
                let v = args.get("v", 0).map_or(Ok([0.; 3]), |v| vector(v, 0.))?;
                Shape::transformed(Affine::translate(v), Shape::union(children(self)?))?
            }
            "rotate" => {
                let m = match (args.get("a", 0), args.get("v", 1)) {
                    (Some(Value::Num(a)), Some(axis)) => Affine::rotate(*a, vector(axis, 0.)?),
                    (Some(Value::Num(a)), None) => Affine::rotate(*a, [0., 0., 1.]),
                    (Some(angles), _) => {
                        let [x, y, z] = vector(angles, 0.)?;
                        Affine::rotate(z, [0., 0., 1.])
                            .then(&Affine::rotate(y, [0., 1., 0.]))
                            .then(&Affine::rotate(x, [1., 0., 0.]))
                    }
                    (None, _) => Affine::IDENTITY,
                };
                Shape::transformed(m, Shape::union(children(self)?))?
            }
            "scale" => {
                let v = match args.get("v", 0) {
                    Some(Value::Num(s)) => [*s; 3],
                    Some(v) => vector(v, 1.)?,
                    None => [1.; 3],
                };
                let shapes = Shape::union(children(self)?);
                if v[2] == 0. && shapes.is_2d() {
                    Shape::transformed(Affine::scale([v[0], v[1], 1.]), shapes)?
                } else {
                    Shape::transformed(Affine::scale(v), shapes)?
                }
            }
            "mirror" => {
                let v = args
                    .get("v", 0)
                    .map_or(Ok([1., 0., 0.]), |v| vector(v, 0.))?;
                Shape::transformed(Affine::mirror(v), Shape::union(children(self)?))?
            }
            "multmatrix" => {
                let rows = match args.get("m", 0) {
                    Some(Value::List(rows)) => rows
                        .iter()
                        .take(3)
                        .map(|row| row.numbers())
                        .collect::<Option<Vec<_>>>(),
                    _ => None,
                }
                .filter(|rows| rows.len() == 3 && rows.iter().all(|r| r.len() >= 3))
                .ok_or_else(|| anyhow!("multmatrix() needs a 4×4 or 3×4 matrix"))?;
                let mut m = [[0.; 4]; 3];
                for (i, row) in rows.iter().enumerate() {
                    for (j, value) in row.iter().take(4).enumerate() {
                        m[i][j] = *value;
                    }
                }
                Shape::transformed(Affine(m), Shape::union(children(self)?))?
            }
            "resize" => {
                let target = args
                    .get("newsize", 0)
                    .map_or(Ok([0.; 3]), |v| vector(v, 0.))?;
                let auto = match args.get("auto", 1) {
                    Some(Value::List(flags)) => {
                        std::array::from_fn(|i| flags.get(i).is_some_and(Value::truthy))
                    }
                    Some(flag) => [flag.truthy(); 3],
                    None => [false; 3],
                };
                let shape = Shape::union(children(self)?);
                let Some(bounds) = shape.bounds() else {
                    return Ok(shape);
                };
                let size = bounds.size();
                let mut factor: [Option<f64>; 3] = std::array::from_fn(|i| {
                    (target[i] > 0. && size[i] > 1e-12).then(|| target[i] / size[i])
                });
                let uniform = factor
                    .iter()
                    .flatten()
                    .copied()
                    .reduce(f64::max)
                    .unwrap_or(1.);
                for (i, f) in factor.iter_mut().enumerate() {
                    if f.is_none() && auto[i] {
                        *f = Some(uniform);
                    }
                }
                let scale = factor.map(|f| f.unwrap_or(1.));
                let pivot = bounds.min;
                let m = Affine::translate(pivot)
                    .then(&Affine::scale(scale))
                    .then(&Affine::translate(pivot.map(|v| -v)));
                Shape::transformed(m, shape)?
            }
            "union" | "group" | "render" | "color" => Shape::union(children(self)?),
            "difference" => {
                let mut shapes = call_objects(self, &call.children, &inner)?;
                if shapes.is_empty() || matches!(shapes[0], Shape::Empty) {
                    return Ok(Shape::Empty);
                }
                shapes.retain(|s| !matches!(s, Shape::Empty));
                if shapes.len() == 1 {
                    shapes.remove(0)
                } else {
                    Shape::Difference(shapes)
                }
            }
            "intersection" => intersection(call_objects(self, &call.children, &inner)?),
            "offset" => {
                let shape = Shape::union(children(self)?);
                let r = args
                    .num("r", 0)
                    .or_else(|| args.num("delta", usize::MAX))
                    .unwrap_or(0.);
                if args.named("delta").is_some() {
                    self.note("offset(delta) is drawn with rounded corners, like offset(r)");
                }
                if r == 0. {
                    shape
                } else {
                    Shape::Offset(r, Box::new(shape))
                }
            }
            "hull" => {
                let shapes = children(self)?;
                solid::hull(&shapes).unwrap_or(Shape::Empty)
            }
            "minkowski" => {
                let shapes = children(self)?;
                match solid::minkowski(shapes) {
                    Some((shape, exact)) => {
                        if !exact {
                            self.note(
                                "minkowski() without a sphere or circle is drawn as its convex hull",
                            );
                        }
                        shape
                    }
                    None => Shape::Empty,
                }
            }
            "polyhedron" | "text" | "import" | "surface" | "projection" | "roof" => {
                self.note(format!(
                    "{name}() isn't drawn in the built-in preview; Render with OpenSCAD draws it"
                ));
                Shape::Empty
            }
            "parent_module" | "echo_off" => Shape::Empty,
            _ => {
                self.note(format!("Unknown module {name}() was skipped"));
                Shape::Empty
            }
        })
    }

    fn user_module(
        &mut self,
        call: &Call,
        module: &Module,
        definition: &Rc<Scope>,
        scope: &Rc<Scope>,
    ) -> Result<Shape> {
        let args = self.args(&call.args, scope)?;
        let inner = Rc::new(Scope {
            parent: Some(definition.clone()),
            caller: Some(scope.clone()),
            children: Some(Children {
                statements: call.children.clone(),
                scope: scope.clone(),
            }),
            ..Scope::default()
        });
        let count = call.children.iter().filter(|s| s.is_object()).count();
        inner.set("$children".into(), Value::Num(count as f64));
        self.bind(&module.params, &args, &inner)?;
        self.enter()?;
        let shapes = self.block(&module.body, &inner, None);
        self.depth -= 1;
        Ok(Shape::union(shapes?))
    }

    fn bind(&mut self, params: &[Param], args: &Args, inner: &Rc<Scope>) -> Result<()> {
        for (position, param) in params.iter().enumerate() {
            let value = match args.get(&param.name, position) {
                Some(value) => value.clone(),
                None => match &param.default {
                    Some(default) => self.expr(default, inner)?,
                    None => Value::Undef,
                },
            };
            inner.set(param.name.clone(), value);
        }
        for (name, value) in &args.named {
            if name.starts_with('$') {
                inner.set(name.clone(), value.clone());
            }
        }
        Ok(())
    }

    fn apply(
        &mut self,
        function: &Function,
        definition: &Rc<Scope>,
        args: &[Arg],
        scope: &Rc<Scope>,
    ) -> Result<Value> {
        let args = self.args(args, scope)?;
        let inner = Rc::new(Scope {
            parent: Some(definition.clone()),
            caller: Some(scope.clone()),
            ..Scope::default()
        });
        self.bind(&function.params, &args, &inner)?;
        self.tick()?;
        self.enter()?;
        let value = self.expr(&function.body, &inner);
        self.depth -= 1;
        value
    }

    fn expr(&mut self, expr: &Expr, scope: &Rc<Scope>) -> Result<Value> {
        Ok(match expr {
            Expr::Num(n) => Value::Num(*n),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Undef => Value::Undef,
            Expr::Var(name) => match scope.lookup(name) {
                Some(value) => value,
                None => {
                    if let Some((function, definition)) = scope.function(name) {
                        Value::Func(function, definition)
                    } else {
                        self.note(format!("Unknown variable {name} was treated as undef"));
                        Value::Undef
                    }
                }
            },
            Expr::Vector(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    self.element(item, scope, &mut out)?;
                }
                Value::list(out)
            }
            Expr::Range(start, step, end) => {
                let start = self.expr(start, scope)?.num().unwrap_or(0.);
                let step = match step {
                    Some(step) => self.expr(step, scope)?.num().unwrap_or(1.),
                    None => 1.,
                };
                let end = self.expr(end, scope)?.num().unwrap_or(0.);
                Value::Range(start, step, end)
            }
            Expr::Unary(op, value) => {
                let value = self.expr(value, scope)?;
                match *op {
                    "!" => Value::Bool(!value.truthy()),
                    "-" => negate(&value),
                    _ => value,
                }
            }
            Expr::Binary("&&", a, b) => {
                Value::Bool(self.expr(a, scope)?.truthy() && self.expr(b, scope)?.truthy())
            }
            Expr::Binary("||", a, b) => {
                Value::Bool(self.expr(a, scope)?.truthy() || self.expr(b, scope)?.truthy())
            }
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.expr(a, scope)?, self.expr(b, scope)?);
                binary(op, &a, &b)
            }
            Expr::Ternary(condition, then, otherwise) => {
                if self.expr(condition, scope)?.truthy() {
                    self.expr(then, scope)?
                } else {
                    self.expr(otherwise, scope)?
                }
            }
            Expr::Call(callee, args) => {
                if let Expr::Var(name) = &**callee {
                    if let Some((function, definition)) = scope.function(name) {
                        return self.apply(&function, &definition, args, scope);
                    }
                    if let Some(Value::Func(function, definition)) = scope.lookup(name) {
                        return self.apply(&function, &definition, args, scope);
                    }
                    let args = self.args(args, scope)?;
                    return self.builtin(name, &args);
                }
                match self.expr(callee, scope)? {
                    Value::Func(function, definition) => {
                        self.apply(&function, &definition, args, scope)?
                    }
                    _ => Value::Undef,
                }
            }
            Expr::Index(value, index) => {
                let (value, index) = (self.expr(value, scope)?, self.expr(index, scope)?);
                let Some(i) = index.num().filter(|i| *i >= 0.) else {
                    return Ok(Value::Undef);
                };
                match value {
                    Value::List(items) => items.get(i as usize).cloned().unwrap_or(Value::Undef),
                    Value::Str(text) => text
                        .chars()
                        .nth(i as usize)
                        .map_or(Value::Undef, |c| Value::Str(c.to_string().into())),
                    Value::Range(start, step, _) => match i as usize {
                        0 => Value::Num(start),
                        1 => Value::Num(step),
                        _ => Value::Undef,
                    },
                    _ => Value::Undef,
                }
            }
            Expr::Member(value, member) => {
                let value = self.expr(value, scope)?;
                let index = match &**member {
                    "x" => 0,
                    "y" => 1,
                    "z" => 2,
                    _ => return Ok(Value::Undef),
                };
                match value {
                    Value::List(items) => items.get(index).cloned().unwrap_or(Value::Undef),
                    _ => Value::Undef,
                }
            }
            Expr::Let(args, body) => {
                let inner = Scope::child(scope);
                for arg in args {
                    let value = self.expr(&arg.value, &inner)?;
                    if let Some(name) = &arg.name {
                        inner.set(name.clone(), value);
                    }
                }
                self.expr(body, &inner)?
            }
            Expr::Echo(args, body) => {
                let args = self.args(args, scope)?;
                let text = args
                    .positional
                    .iter()
                    .map(|v| v.show(true))
                    .chain(
                        args.named
                            .iter()
                            .map(|(n, v)| format!("{n} = {}", v.show(true))),
                    )
                    .collect::<Vec<_>>()
                    .join(", ");
                if self.echoes.len() < 200 {
                    self.echoes.push(text);
                }
                self.expr(body, scope)?
            }
            Expr::Assert(args, body) => {
                let args = self.args(args, scope)?;
                if !args.get("condition", 0).is_some_and(Value::truthy) {
                    let message = args
                        .get("message", 1)
                        .map_or("assert failed".into(), |v| v.show(false));
                    bail!("{message}");
                }
                self.expr(body, scope)?
            }
            Expr::Lambda(function) => Value::Func(function.clone(), scope.clone()),
            Expr::For(..) | Expr::If(..) | Expr::Each(..) => {
                bail!("for, if and each in expressions only work inside [ ]")
            }
        })
    }

    /// One list element, which may expand to many items (list comprehensions).
    fn element(&mut self, item: &Expr, scope: &Rc<Scope>, out: &mut Vec<Value>) -> Result<()> {
        match item {
            Expr::For(vars, body) => self.each_binding(vars, scope, &mut |this, inner| {
                this.element(body, inner, out)
            }),
            Expr::If(condition, then, otherwise) => {
                if self.expr(condition, scope)?.truthy() {
                    self.element(then, scope, out)
                } else if let Some(otherwise) = otherwise {
                    self.element(otherwise, scope, out)
                } else {
                    Ok(())
                }
            }
            Expr::Each(value) => {
                let mut values = Vec::new();
                self.element(value, scope, &mut values)?;
                for value in values {
                    let items = self.items(&value)?;
                    out.extend(items);
                }
                Ok(())
            }
            Expr::Let(args, body) => {
                let inner = Scope::child(scope);
                for arg in args {
                    let value = self.expr(&arg.value, &inner)?;
                    if let Some(name) = &arg.name {
                        inner.set(name.clone(), value);
                    }
                }
                self.element(body, &inner, out)
            }
            other => {
                ensure!(
                    out.len() < MAX_ITEMS,
                    "A list has more than {MAX_ITEMS} items"
                );
                out.push(self.expr(other, scope)?);
                Ok(())
            }
        }
    }

    fn builtin(&mut self, name: &str, args: &Args) -> Result<Value> {
        let values = &args.positional;
        let n = |i: usize| values.get(i).and_then(Value::num);
        let one = |f: fn(f64) -> f64| n(0).map_or(Value::Undef, |x| Value::Num(f(x)));
        let degrees =
            |f: fn(f64) -> f64| n(0).map_or(Value::Undef, |x| Value::Num(f(x).to_degrees()));
        Ok(match name {
            "abs" => one(f64::abs),
            "sign" => one(|x| {
                if x > 0. {
                    1.
                } else if x < 0. {
                    -1.
                } else {
                    0.
                }
            }),
            "sin" => one(|x| x.to_radians().sin()),
            "cos" => one(|x| x.to_radians().cos()),
            "tan" => one(|x| x.to_radians().tan()),
            "asin" => degrees(f64::asin),
            "acos" => degrees(f64::acos),
            "atan" => degrees(f64::atan),
            "atan2" => match (n(0), n(1)) {
                (Some(y), Some(x)) => Value::Num(y.atan2(x).to_degrees()),
                _ => Value::Undef,
            },
            "floor" => one(f64::floor),
            "ceil" => one(f64::ceil),
            "round" => one(f64::round),
            "sqrt" => one(f64::sqrt),
            "exp" => one(f64::exp),
            "ln" => one(f64::ln),
            "log" => match (n(0), n(1)) {
                (Some(base), Some(x)) => Value::Num(x.ln() / base.ln()),
                (Some(x), None) => Value::Num(x.log10()),
                _ => Value::Undef,
            },
            "pow" => match (n(0), n(1)) {
                (Some(a), Some(b)) => Value::Num(a.powf(b)),
                _ => Value::Undef,
            },
            "min" | "max" => {
                let numbers: Vec<f64> = match values.as_slice() {
                    [Value::List(items)] => items.iter().filter_map(Value::num).collect(),
                    _ => values.iter().filter_map(Value::num).collect(),
                };
                let pick = if name == "min" { f64::min } else { f64::max };
                numbers
                    .into_iter()
                    .reduce(pick)
                    .map_or(Value::Undef, Value::Num)
            }
            "norm" => values
                .first()
                .and_then(Value::numbers)
                .map_or(Value::Undef, |v| {
                    Value::Num(v.iter().map(|x| x * x).sum::<f64>().sqrt())
                }),
            "cross" => match (
                values.first().and_then(Value::numbers),
                values.get(1).and_then(Value::numbers),
            ) {
                (Some(a), Some(b)) if a.len() == 3 && b.len() == 3 => Value::list(
                    [
                        a[1] * b[2] - a[2] * b[1],
                        a[2] * b[0] - a[0] * b[2],
                        a[0] * b[1] - a[1] * b[0],
                    ]
                    .map(Value::Num)
                    .to_vec(),
                ),
                (Some(a), Some(b)) if a.len() == 2 && b.len() == 2 => {
                    Value::Num(a[0] * b[1] - a[1] * b[0])
                }
                _ => Value::Undef,
            },
            "len" => match values.first() {
                Some(Value::List(items)) => Value::Num(items.len() as f64),
                Some(Value::Str(text)) => Value::Num(text.chars().count() as f64),
                _ => Value::Undef,
            },
            "concat" => {
                let mut out = Vec::new();
                for value in values {
                    match value {
                        Value::List(items) => out.extend(items.iter().cloned()),
                        other => out.push(other.clone()),
                    }
                }
                Value::list(out)
            }
            "lookup" => {
                let (Some(key), Some(Value::List(table))) = (n(0), values.get(1)) else {
                    return Ok(Value::Undef);
                };
                let rows: Vec<(f64, f64)> = table
                    .iter()
                    .filter_map(|row| {
                        let v = row.numbers()?;
                        Some((*v.first()?, *v.get(1)?))
                    })
                    .collect();
                lookup(key, &rows).map_or(Value::Undef, Value::Num)
            }
            "str" => Value::Str(
                values
                    .iter()
                    .map(|v| v.show(false))
                    .collect::<String>()
                    .into(),
            ),
            "chr" => Value::Str(
                values
                    .iter()
                    .flat_map(|v| match v {
                        Value::List(items) => items.iter().filter_map(Value::num).collect(),
                        other => other.num().into_iter().collect::<Vec<_>>(),
                    })
                    .filter_map(|c| char::from_u32(c as u32))
                    .collect::<String>()
                    .into(),
            ),
            "ord" => match values.first() {
                Some(Value::Str(text)) if text.chars().count() == 1 => {
                    Value::Num(text.chars().next().map_or(0., |c| c as u32 as f64))
                }
                _ => Value::Undef,
            },
            "is_undef" => Value::Bool(matches!(values.first(), None | Some(Value::Undef))),
            "is_num" => Value::Bool(values.first().and_then(Value::num).is_some()),
            "is_bool" => Value::Bool(matches!(values.first(), Some(Value::Bool(_)))),
            "is_string" => Value::Bool(matches!(values.first(), Some(Value::Str(_)))),
            "is_list" => Value::Bool(matches!(values.first(), Some(Value::List(_)))),
            "is_function" => Value::Bool(matches!(values.first(), Some(Value::Func(..)))),
            "rands" => {
                let (Some(low), Some(high), Some(count)) = (n(0), n(1), n(2)) else {
                    return Ok(Value::Undef);
                };
                let mut state = n(3).map_or(0x2545_F491_4F6C_DD1D, |s| s.to_bits() | 1);
                let count = (count.max(0.) as usize).min(MAX_ITEMS);
                Value::list(
                    (0..count)
                        .map(|_| {
                            state ^= state << 13;
                            state ^= state >> 7;
                            state ^= state << 17;
                            let unit = (state >> 11) as f64 / (1u64 << 53) as f64;
                            Value::Num(low + (high - low) * unit)
                        })
                        .collect(),
                )
            }
            "version" => Value::list([2021., 1., 0.].map(Value::Num).to_vec()),
            "version_num" => Value::Num(20210100.),
            _ => {
                self.note(format!("Unknown function {name}() returned undef"));
                Value::Undef
            }
        })
    }
}

/// The objects of a boolean's children, one per statement.
fn call_objects(
    interpreter: &mut Interpreter,
    children: &[Stmt],
    scope: &Rc<Scope>,
) -> Result<Vec<Shape>> {
    interpreter.block(children, &Scope::child(scope), None)
}

fn intersection(mut shapes: Vec<Shape>) -> Shape {
    if shapes.iter().any(|s| matches!(s, Shape::Empty)) || shapes.is_empty() {
        return Shape::Empty;
    }
    if shapes.len() == 1 {
        return shapes.remove(0);
    }
    Shape::Intersection(shapes)
}

/// `r`, or half of `d`.
fn radius(args: &Args, r: &str, d: &str, position: usize) -> Option<f64> {
    args.num(d, usize::MAX)
        .map(|d| d / 2.)
        .or_else(|| args.num(r, position))
}

/// A low `$fn` (3 to 24) asks for visible facets, as in hex nut traps.
fn facets(fragments: f64) -> Option<usize> {
    (3. ..=24.)
        .contains(&fragments)
        .then_some(fragments as usize)
}

fn regular(sides: usize, r: f64) -> Shape {
    let points = (0..sides)
        .map(|i| {
            let (s, c) = (360. * i as f64 / sides as f64).to_radians().sin_cos();
            [r * c, r * s]
        })
        .collect();
    Shape::Polygon(vec![points])
}

/// A 2- or 3-number vector; missing parts are `fill`.
fn vector(value: &Value, fill: f64) -> Result<V3> {
    match value {
        Value::Num(n) => Ok([*n, fill, fill]),
        Value::List(items) => {
            let mut out = [fill; 3];
            for (slot, item) in out.iter_mut().zip(items.iter()) {
                *slot = item
                    .num()
                    .ok_or_else(|| anyhow!("expected numbers in a vector"))?;
            }
            Ok(out)
        }
        _ => bail!("expected a vector like [x, y, z]"),
    }
}

fn lookup(key: f64, rows: &[(f64, f64)]) -> Option<f64> {
    let (first, last) = (rows.first()?, rows.last()?);
    if key <= first.0 {
        return Some(first.1);
    }
    if key >= last.0 {
        return Some(last.1);
    }
    rows.windows(2).find_map(|pair| {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        (key >= x0 && key <= x1).then(|| y0 + (y1 - y0) * (key - x0) / (x1 - x0).max(1e-300))
    })
}

fn negate(value: &Value) -> Value {
    match value {
        Value::Num(n) => Value::Num(-n),
        Value::List(items) => Value::list(items.iter().map(negate).collect()),
        _ => Value::Undef,
    }
}

fn binary(op: &str, a: &Value, b: &Value) -> Value {
    use Value::{List, Num, Str};
    match (op, a, b) {
        ("==", _, _) => Value::Bool(a.same(b)),
        ("!=", _, _) => Value::Bool(!a.same(b)),
        ("<" | "<=" | ">" | ">=", Num(x), Num(y)) => Value::Bool(compare(op, x.partial_cmp(y))),
        ("<" | "<=" | ">" | ">=", Str(x), Str(y)) => Value::Bool(compare(op, x.partial_cmp(y))),
        ("+", Num(x), Num(y)) => Num(x + y),
        ("-", Num(x), Num(y)) => Num(x - y),
        ("*", Num(x), Num(y)) => Num(x * y),
        ("/", Num(x), Num(y)) => Num(x / y),
        ("%", Num(x), Num(y)) => Num(x % y),
        ("^", Num(x), Num(y)) => Num(x.powf(*y)),
        ("+" | "-", List(x), List(y)) => Value::list(
            x.iter()
                .zip(y.iter())
                .map(|(p, q)| binary(op, p, q))
                .collect(),
        ),
        ("*" | "/", List(x), Num(_)) => Value::list(x.iter().map(|p| binary(op, p, b)).collect()),
        ("*", Num(_), List(y)) => Value::list(y.iter().map(|q| binary(op, a, q)).collect()),
        ("*", List(x), List(y)) => multiply(x, y),
        _ => Value::Undef,
    }
}

fn compare(op: &str, ordering: Option<std::cmp::Ordering>) -> bool {
    use std::cmp::Ordering::{Equal, Greater, Less};
    matches!(
        (op, ordering),
        ("<", Some(Less))
            | ("<=", Some(Less | Equal))
            | (">", Some(Greater))
            | (">=", Some(Greater | Equal))
    )
}

/// Dot products, matrix × vector, vector × matrix and matrix × matrix.
fn multiply(x: &[Value], y: &[Value]) -> Value {
    let vector = |items: &[Value]| items.iter().map(Value::num).collect::<Option<Vec<f64>>>();
    let matrix = |items: &[Value]| {
        items
            .iter()
            .map(Value::numbers)
            .collect::<Option<Vec<Vec<f64>>>>()
    };
    let dot = |a: &[f64], b: &[f64]| -> Option<f64> {
        (a.len() == b.len()).then(|| a.iter().zip(b).map(|(p, q)| p * q).sum())
    };
    let column = |m: &[Vec<f64>], j: usize| {
        m.iter()
            .map(|row| row.get(j).copied())
            .collect::<Option<Vec<f64>>>()
    };
    let result = (|| -> Option<Value> {
        match (vector(x), vector(y)) {
            (Some(a), Some(b)) => return dot(&a, &b).map(Value::Num),
            (None, Some(b)) => {
                let m = matrix(x)?;
                return m
                    .iter()
                    .map(|row| dot(row, &b).map(Value::Num))
                    .collect::<Option<Vec<_>>>()
                    .map(Value::list);
            }
            (Some(a), None) => {
                let m = matrix(y)?;
                let width = m.first()?.len();
                return (0..width)
                    .map(|j| dot(&a, &column(&m, j)?).map(Value::Num))
                    .collect::<Option<Vec<_>>>()
                    .map(Value::list);
            }
            (None, None) => {}
        }
        let (a, b) = (matrix(x)?, matrix(y)?);
        let width = b.first()?.len();
        a.iter()
            .map(|row| {
                (0..width)
                    .map(|j| dot(row, &column(&b, j)?).map(Value::Num))
                    .collect::<Option<Vec<_>>>()
                    .map(Value::list)
            })
            .collect::<Option<Vec<_>>>()
            .map(Value::list)
    })();
    result.unwrap_or(Value::Undef)
}

// ----- Customizer parameters ----------------------------------------------------------

/// A top-level number or true/false that gets a slider or checkbox, as in OpenSCAD's
/// Customizer.
#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub value: f64,
    pub boolean: bool,
    /// From a `// [min:max]` or `// [min:step:max]` comment.
    pub range: Option<(f64, f64, f64)>,
    /// The comment on the line above, or the text after the range.
    pub label: String,
    /// From the last `/* [Group] */` heading.
    pub group: String,
    /// Where the literal value is in the source, in bytes.
    pub span: std::ops::Range<usize>,
}

/// The Customizer parameters: top-level assignments of literal numbers or booleans before
/// the first module or function, except in a `/* [Hidden] */` group.
pub fn parameters(source: &str) -> Vec<Parameter> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut group = String::new();
    let mut previous_comment = String::new();
    let mut in_comment = false;
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim();
        if in_comment {
            in_comment = !trimmed.contains("*/");
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("/*") {
            if let Some(name) = rest
                .trim()
                .strip_prefix('[')
                .and_then(|r| r.split(']').next())
            {
                group = name.trim().to_string();
            }
            in_comment = !rest.contains("*/");
            continue;
        }
        if let Some(comment) = trimmed.strip_prefix("//") {
            previous_comment = comment.trim().to_string();
            continue;
        }
        if depth == 0 && (trimmed.starts_with("module ") || trimmed.starts_with("function ")) {
            break;
        }
        let code = line.split("//").next().unwrap_or(line);
        if depth == 0
            && !group.eq_ignore_ascii_case("hidden")
            && let Some(parameter) = assignment(line, start, &group, &previous_comment)
        {
            out.push(parameter);
        }
        depth += code.matches('{').count() as i32 - code.matches('}').count() as i32;
        previous_comment.clear();
    }
    out
}

fn assignment(line: &str, start: usize, group: &str, above: &str) -> Option<Parameter> {
    let (code, comment) = match line.find("//") {
        Some(at) => (&line[..at], line[at + 2..].trim()),
        None => (line, ""),
    };
    let (name, rest) = code.split_once('=')?;
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('$')
        || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
        || name.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        return None;
    }
    let value_text = rest.trim().strip_suffix(';')?.trim();
    let boolean = matches!(value_text, "true" | "false");
    let value = match value_text {
        "true" => 1.,
        "false" => 0.,
        text => text.parse::<f64>().ok().filter(|v| v.is_finite())?,
    };
    let value_offset = code.find('=')? + 1;
    let literal_at = value_offset + rest.find(value_text)?;
    let span = start + literal_at..start + literal_at + value_text.len();
    let (range, after) = match comment.strip_prefix('[').and_then(|r| r.split_once(']')) {
        Some((inside, after)) => {
            let numbers: Vec<f64> = inside
                .split(':')
                .map(|p| p.trim().parse().ok())
                .collect::<Option<_>>()
                .unwrap_or_default();
            let range = match numbers.as_slice() {
                [max] => Some((0., 0., *max)),
                [min, max] => Some((*min, 0., *max)),
                [min, step, max] => Some((*min, *step, *max)),
                _ => None,
            }
            .filter(|(min, _, max)| min < max);
            (range, after.trim())
        }
        None => (None, comment),
    };
    let label = if !after.is_empty() { after } else { above };
    Some(Parameter {
        name: name.to_string(),
        value,
        boolean,
        range,
        label: label.to_string(),
        group: group.to_string(),
        span,
    })
}

/// The source with each parameter's literal replaced by its new value.
pub fn with_values(source: &str, parameters: &[Parameter], values: &[f64]) -> String {
    let mut out = source.to_string();
    let mut changes: Vec<(&Parameter, f64)> = parameters
        .iter()
        .zip(values.iter().copied())
        .filter(|(p, v)| *v != p.value)
        .collect();
    changes.sort_by_key(|(p, _)| std::cmp::Reverse(p.span.start));
    for (parameter, value) in changes {
        if parameter.span.end > out.len() {
            continue;
        }
        let text = if parameter.boolean {
            (value != 0.).to_string()
        } else {
            number(value)
        };
        out.replace_range(parameter.span.clone(), &text);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(shape: &Shape) -> f64 {
        let bounds = shape.bounds().expect("bounded");
        let grid = solid::Grid::fit(&bounds, 96, 4_000_000).expect("grid");
        solid::mesh(shape, &grid, &std::sync::atomic::AtomicBool::new(false))
            .expect("mesh")
            .volume()
    }

    fn model(source: &str) -> Model {
        let source = source.to_string();
        std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || evaluate(&source))
            .unwrap()
            .join()
            .unwrap()
            .expect("evaluates")
    }

    #[test]
    fn values_functions_and_comprehensions() {
        let m = model(
            r#"
            function sum(v, i = 0) = i < len(v) ? v[i] + sum(v, i + 1) : 0;
            squares = [for (i = [1:4]) if (i % 2 == 0) i * i];
            add = function (a, b) a + b;
            echo(sum([1, 2, 3]), squares, add(2, 3), str("w=", 1.5), [1, 2] * [3, 4]);
            echo(let (a = 2, b = a * 3) b, max([3, 9, 4]), [[1, 0], [0, 2]] * [3, 4]);
            echo(concat([1], 2, [[3]]), lookup(5, [[0, 0], [10, 100]]), [each [1, 2], 3]);
            "#,
        );
        assert_eq!(
            m.echoes,
            vec![
                "6, [4, 16], 5, \"w=1.5\", 11",
                "6, 9, [3, 8]",
                "[1, 2, [3]], 50, [1, 2, 3]"
            ]
        );
    }

    #[test]
    fn a_parametric_plate_has_the_right_volume() {
        let source = r#"
            // material: Aluminium 6061
            /* [Plate] */
            width = 60;      // [20:5:200] Plate width
            depth = 40;      // [20:200]
            thickness = 4;
            hole_d = 6;
            /* [Hidden] */
            margin = 8;
            module plate() {
                difference() {
                    cube([width, depth, thickness]);
                    for (x = [margin, width - margin], y = [margin, depth - margin])
                        translate([x, y, -1]) cylinder(d = hole_d, h = thickness + 2);
                }
            }
            plate();
        "#;
        let m = model(source);
        assert!(m.notes.is_empty(), "{:?}", m.notes);
        let expected = 60. * 40. * 4. - 4. * std::f64::consts::PI * 9. * 4.;
        let v = volume(&m.shape);
        assert!((v - expected).abs() < 0.04 * expected, "{v} vs {expected}");

        let parameters = parameters(source);
        let names: Vec<_> = parameters.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["width", "depth", "thickness", "hole_d"]);
        assert_eq!(parameters[0].range, Some((20., 5., 200.)));
        assert_eq!(parameters[0].label, "Plate width");
        assert_eq!(parameters[0].group, "Plate");
        assert_eq!(parameters[1].range, Some((20., 0., 200.)));
        let changed = with_values(source, &parameters, &[80., 40., 4., 6.]);
        assert!(changed.contains("width = 80;      // [20:5:200] Plate width"));
        assert_eq!(super::parameters(&changed)[0].value, 80.);
    }

    #[test]
    fn modules_children_and_booleans() {
        let m = model(
            r#"
            $fn = 64;
            module ring(r) { rotate_extrude() translate([r, 0]) circle(2); }
            module twice(dx) { children(); translate([dx, 0, 0]) children(0); }
            twice(30) intersection() { sphere(10); cube(12, center = true); }
            translate([0, 40, 0]) ring(8);
            translate([0, -40, 0]) hull() { cylinder(r = 3, h = 2); translate([20, 0, 0]) cylinder(r = 3, h = 2); }
            translate([60, 0, 0]) linear_extrude(height = 5) offset(r = 1) square(10);
            *cube(100);
            "#,
        );
        assert!(m.notes.is_empty(), "{:?}", m.notes);
        let bounds = m.shape.bounds().unwrap();
        assert!(bounds.max[0] >= 70.9 && bounds.min[1] <= -43.);
        let v = volume(&m.shape);
        let box_in_sphere = 2. * 1728.;
        let ring = 2. * std::f64::consts::PI.powi(2) * 8. * 4.;
        let slot = (20. * 6. + std::f64::consts::PI * 9.) * 2.;
        let rounded = (12. * 12. - (4. - std::f64::consts::PI)) * 5.;
        let expected = box_in_sphere + ring + slot + rounded;
        assert!((v - expected).abs() < 0.06 * expected, "{v} vs {expected}");
    }

    #[test]
    fn errors_name_the_line_and_notes_list_what_is_skipped() {
        let error = evaluate("cube(10);\nsphere(5;\n")
            .err()
            .expect("fails")
            .to_string();
        assert!(error.starts_with("Line 2"), "{error}");
        let error = evaluate("assert(false, \"too thin\");")
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("too thin"), "{error}");
        let m = evaluate("include <MCAD/nuts.scad>\ncube(1);\ntext(\"hi\");\nfoo();").unwrap();
        assert_eq!(m.notes.len(), 3, "{:?}", m.notes);
        let endless = evaluate("function f(x) = f(x + 1);\necho(f(0));");
        assert!(endless.is_err());
        assert_eq!(number(1. / 3.), "0.333333");
        assert_eq!(number(12.), "12");
        assert_eq!(number(2.5e-3), "0.0025");
    }
}
