//! Schemdraw previews.
//!
//! A ```` ```schemdraw ```` block, or a Python block that imports schemdraw, uses the
//! [Schemdraw](https://schemdraw.readthedocs.io) package. A small interpreter reads the
//! common subset without running any code and translates the drawing to CircuiTikZ. The
//! native circuit renderer draws it, and LaTeX export keeps it as a `circuitikz` figure.
//! **Render with Python** runs real Schemdraw, on click, when it is installed.

use anyhow::{Context, Result, bail, ensure};
use eframe::egui;
use std::{
    collections::HashMap,
    fmt::Write as _,
    hash::{Hash, Hasher},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

type P = [f32; 2];

/// Centimetres per Schemdraw unit: the default 3-unit element becomes 2 cm, as in CircuiTikZ.
const SCALE: f32 = 2. / 3.;
const MAX_ELEMENTS: usize = 500;
const MAX_STATEMENTS: usize = 20_000;
const MAX_NOTES: usize = 4;
/// Opamp lead length with `leads=True`, in Schemdraw units.
const LEAD: f32 = 0.6;

pub fn is_schemdraw(language: &str, text: &str) -> bool {
    match language.trim().to_ascii_lowercase().as_str() {
        "schemdraw" => true,
        "python" | "py" | "python3" => {
            text.contains("import schemdraw") || text.contains("from schemdraw")
        }
        _ => false,
    }
}

/// The block as a `circuitikz` environment, for LaTeX export.
pub fn circuitikz(source: &str) -> Result<String> {
    translate(source).map(|(tikz, _)| tikz)
}

pub fn svg(source: &str, ink: [u8; 3], paper: [u8; 3]) -> Result<String> {
    let (tikz, notes) = translate(source)?;
    crate::circuit::svg_with_notes(&tikz, ink, paper, notes)
}

fn translate(source: &str) -> Result<(String, Vec<String>)> {
    ensure!(
        source.len() <= 64 * 1024,
        "The block exceeds the preview limit"
    );
    let mut interpreter = Interpreter::new();
    interpreter.block(&lines(source))?;
    if interpreter.out.is_empty() {
        let hint =
            interpreter.notes.first().cloned().unwrap_or_else(|| {
                "Add elements such as elm.Resistor().right().label('R1').".into()
            });
        bail!("No Schemdraw elements to draw. {hint}");
    }
    Ok((interpreter.source(), interpreter.notes))
}

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: P, k: f32) -> P {
    [a[0] * k, a[1] * k]
}

/// A number for CircuiTikZ source: at most three decimals, no trailing zeros.
fn decimal(value: f32) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".into()
    } else {
        text.into()
    }
}

/// A Schemdraw point as a CircuiTikZ coordinate in centimetres.
fn coordinate(p: P) -> String {
    format!("({},{})", decimal(p[0] * SCALE), decimal(p[1] * SCALE))
}

// ---------------------------------------------------------------------------------------
// Source lines and tokens

struct Line {
    indent: usize,
    number: usize,
    text: String,
}

/// Logical lines: comments removed, bracketed and backslash continuations joined.
fn lines(source: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut current: Option<Line> = None;
    let mut depth = 0i32;
    for (index, raw) in source.lines().enumerate() {
        let mut code = String::new();
        let mut quote: Option<char> = None;
        let mut escaped = false;
        for c in raw.chars() {
            if let Some(open) = quote {
                code.push(c);
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == open {
                    quote = None;
                }
                continue;
            }
            match c {
                '#' => break,
                '\'' | '"' => quote = Some(c),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            code.push(c);
        }
        let trimmed = code.trim_end();
        let (body, joined) = match trimmed.strip_suffix('\\') {
            Some(body) => (body, true),
            None => (trimmed, false),
        };
        match &mut current {
            Some(line) => {
                line.text.push(' ');
                line.text.push_str(body.trim());
            }
            None if body.trim().is_empty() => continue,
            None => {
                let indent = raw
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .map(|c| if c == '\t' { 4 } else { 1 })
                    .sum();
                current = Some(Line {
                    indent,
                    number: index + 1,
                    text: body.trim().to_owned(),
                });
            }
        }
        if depth <= 0 && !joined {
            depth = 0;
            out.extend(current.take());
        }
    }
    out.extend(current);
    out
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Name(String),
    Num(f32),
    Str(String),
    /// An f-string's template.
    Format(String),
    Op(&'static str),
}

const OPERATORS: &[&str] = &[
    "**=", "//=", "**", "//", "+=", "-=", "*=", "/=", ":=", "==", "!=", "<=", ">=", "->", "(", ")",
    "[", "]", "{", "}", ",", ".", ":", "=", "+", "-", "*", "/", "%", "<", ">", "@", "~", ";",
];

fn lex(text: &str) -> Result<Vec<Tok>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '#' {
            break;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            while let Some(&d) = chars.get(i) {
                let sign = matches!(d, '+' | '-') && matches!(chars[i - 1], 'e' | 'E');
                if d.is_ascii_alphanumeric() || d == '.' || d == '_' || sign {
                    i += 1;
                } else {
                    break;
                }
            }
            let digits: String = chars[start..i].iter().filter(|c| **c != '_').collect();
            let value = digits
                .parse::<f32>()
                .ok()
                .or_else(|| {
                    digits
                        .strip_prefix("0x")
                        .and_then(|hex| i64::from_str_radix(hex, 16).ok())
                        .map(|value| value as f32)
                })
                .with_context(|| format!("Unreadable number `{digits}`"))?;
            out.push(Tok::Num(value));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while chars
                .get(i)
                .is_some_and(|c| c.is_alphanumeric() || *c == '_')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let prefix = word.to_ascii_lowercase();
            if matches!(chars.get(i), Some('\'' | '"'))
                && prefix.len() <= 2
                && prefix.chars().all(|c| matches!(c, 'r' | 'f' | 'b' | 'u'))
            {
                let (text, next) = string(&chars, i, prefix.contains('r'))?;
                i = next;
                out.push(if prefix.contains('f') {
                    Tok::Format(text)
                } else {
                    Tok::Str(text)
                });
            } else {
                out.push(Tok::Name(word));
            }
            continue;
        }
        if c == '\'' || c == '"' {
            let (text, next) = string(&chars, i, false)?;
            i = next;
            out.push(Tok::Str(text));
            continue;
        }
        let rest: String = chars[i..(i + 3).min(chars.len())].iter().collect();
        let operator = OPERATORS
            .iter()
            .find(|operator| rest.starts_with(**operator))
            .with_context(|| format!("Unexpected `{c}`"))?;
        i += operator.len();
        out.push(Tok::Op(operator));
    }
    Ok(out)
}

/// A string literal starting at `start`; returns its text and the index after it.
fn string(chars: &[char], start: usize, raw: bool) -> Result<(String, usize)> {
    let quote = chars[start];
    let triple = chars.get(start + 1) == Some(&quote) && chars.get(start + 2) == Some(&quote);
    let mut i = start + if triple { 3 } else { 1 };
    let mut text = String::new();
    loop {
        let Some(&c) = chars.get(i) else {
            bail!("A string is missing its closing quote");
        };
        if c == '\\'
            && let Some(&next) = chars.get(i + 1)
        {
            if raw {
                text.push('\\');
                text.push(next);
            } else {
                match next {
                    'n' => text.push('\n'),
                    't' => text.push('\t'),
                    '\\' | '\'' | '"' => text.push(next),
                    other => {
                        text.push('\\');
                        text.push(other);
                    }
                }
            }
            i += 2;
            continue;
        }
        if c == quote
            && (!triple || (chars.get(i + 1) == Some(&quote) && chars.get(i + 2) == Some(&quote)))
        {
            return Ok((text, i + if triple { 3 } else { 1 }));
        }
        text.push(c);
        i += 1;
    }
}

fn show(token: &Tok) -> String {
    match token {
        Tok::Name(name) => name.clone(),
        Tok::Num(value) => decimal(*value),
        Tok::Str(text) | Tok::Format(text) => format!("'{text}'"),
        Tok::Op(operator) => (*operator).into(),
    }
}

/// Splits `tokens` at depth-0 occurrences of `separator`.
fn split<'a>(tokens: &'a [Tok], separator: &Tok) -> Vec<&'a [Tok]> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, token) in tokens.iter().enumerate() {
        match token {
            Tok::Op("(" | "[" | "{") => depth += 1,
            Tok::Op(")" | "]" | "}") => depth -= 1,
            _ if depth == 0 && token == separator => {
                parts.push(&tokens[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&tokens[start..]);
    parts
}

// ---------------------------------------------------------------------------------------
// Values and elements

#[derive(Clone, Debug)]
enum Value {
    None,
    Bool(bool),
    Num(f32),
    Str(String),
    /// Lists and tuples; two numbers also act as a point.
    List(Vec<Value>),
    Module(&'static str),
    /// An element class such as `Resistor` or `logic.And`, or `Drawing`.
    Class(String),
    Drawing,
    Element(usize),
    /// `object.name`, waiting to be called.
    Method(Box<Value>, String),
}

impl Value {
    fn number(&self) -> Option<f32> {
        match self {
            Value::Num(value) => Some(*value),
            Value::Bool(value) => Some(f32::from(u8::from(*value))),
            _ => None,
        }
    }
    fn point(&self) -> Option<P> {
        match self {
            Value::List(items) if items.len() == 2 => {
                Some([items[0].number()?, items[1].number()?])
            }
            _ => None,
        }
    }
    fn truthy(&self) -> bool {
        match self {
            Value::None => false,
            Value::Bool(value) => *value,
            Value::Num(value) => *value != 0.,
            Value::Str(text) => !text.is_empty(),
            Value::List(items) => !items.is_empty(),
            _ => true,
        }
    }
    fn text(&self) -> String {
        match self {
            Value::None => "None".into(),
            Value::Bool(value) => if *value { "True" } else { "False" }.into(),
            Value::Num(value) if value.fract() == 0. && value.abs() < 1e9 => {
                format!("{}", *value as i64)
            }
            Value::Num(value) => format!("{value}"),
            Value::Str(text) => text.clone(),
            Value::List(items) => format!(
                "({})",
                items.iter().map(Value::text).collect::<Vec<_>>().join(", ")
            ),
            Value::Element(_) => "element".into(),
            _ => String::new(),
        }
    }
}

fn point(p: P) -> Value {
    Value::List(vec![Value::Num(p[0]), Value::Num(p[1])])
}

fn binary(operator: &str, a: Value, b: Value) -> Result<Value> {
    use Value::{List, Num, Str};
    if !matches!(a, List(_))
        && !matches!(b, List(_))
        && let (Some(x), Some(y)) = (a.number(), b.number())
    {
        return Ok(Num(match operator {
            "+" => x + y,
            "-" => x - y,
            "*" => x * y,
            "/" => x / y,
            "//" => (x / y).floor(),
            "%" => x.rem_euclid(y),
            "**" => x.powf(y),
            _ => bail!("`{operator}` is not supported in the preview"),
        }));
    }
    Ok(match (operator, a, b) {
        ("+", Str(x), Str(y)) => Str(x + &y),
        ("*", Str(text), Num(count)) | ("*", Num(count), Str(text)) => {
            Str(text.repeat(count.clamp(0., 1000.) as usize))
        }
        (operator, a, b) => {
            // Schemdraw points add and scale element-wise, also with plain tuples.
            match (operator, a.point(), b.point(), a.number(), b.number()) {
                ("+", Some(p), Some(q), ..) => point(add(p, q)),
                ("-", Some(p), Some(q), ..) => point(sub(p, q)),
                ("*", Some(p), _, _, Some(k)) | ("*", _, Some(p), Some(k), _) => point(mul(p, k)),
                ("/", Some(p), _, _, Some(k)) => point(mul(p, 1. / k)),
                ("+", ..) => match (a, b) {
                    (List(mut x), List(y)) => {
                        x.extend(y);
                        List(x)
                    }
                    _ => bail!("These values can't be added"),
                },
                _ => bail!("`{operator}` is not supported for these values"),
            }
        }
    })
}

#[derive(Clone, Debug, Default)]
struct Element {
    class: String,
    /// Keyword arguments given to the constructor.
    options: HashMap<String, Value>,
    theta: Option<f32>,
    length: Option<f32>,
    at: Option<P>,
    /// `.at(element)`, used by current labels.
    target: Option<usize>,
    to: Option<P>,
    tox: Option<f32>,
    toy: Option<f32>,
    labels: Vec<(Value, Option<String>)>,
    /// Dots at the start and end: `Some(open)`.
    poles: [Option<bool>; 2],
    reverse: bool,
    flip: bool,
    anchor: Option<String>,
    drop: Option<String>,
    color: Option<String>,
    /// Set once placed.
    anchors: Option<HashMap<String, P>>,
    /// Its `to[…]` in the output, for current labels added later.
    path: Option<usize>,
}

impl Element {
    fn flag(&self, key: &str) -> bool {
        self.options.get(key).is_some_and(Value::truthy)
    }
    fn option_text(&self, key: &str) -> Option<String> {
        self.options.get(key).map(Value::text)
    }
}

/// A multi-terminal part drawn as a CircuiTikZ node.
#[derive(Clone, Copy)]
struct Device {
    node: &'static str,
    /// Schemdraw anchor name → CircuiTikZ anchor name.
    anchors: &'static [(&'static str, &'static str)],
    /// Where the part sits at the current position unless `.anchor()` says otherwise.
    origin: &'static str,
    /// Where drawing continues afterwards.
    drop: &'static str,
}

const OPAMP: Device = Device {
    node: "op amp",
    anchors: &[
        ("in1", "-"),
        ("in2", "+"),
        ("out", "out"),
        ("vd", "up"),
        ("vs", "down"),
        ("n1", "up"),
        ("n2", "down"),
    ],
    origin: "west",
    drop: "out",
};
const BJT: &[(&str, &str)] = &[("base", "B"), ("collector", "C"), ("emitter", "E")];
const FET: &[(&str, &str)] = &[("gate", "G"), ("drain", "D"), ("source", "S")];
const GATE: &[(&str, &str)] = &[("in1", "in 1"), ("in2", "in 2"), ("out", "out")];
const INVERTER: &[(&str, &str)] = &[("in1", "in"), ("in", "in"), ("out", "out")];

const fn device(
    node: &'static str,
    anchors: &'static [(&'static str, &'static str)],
    origin: &'static str,
    drop: &'static str,
) -> Device {
    Device {
        node,
        anchors,
        origin,
        drop,
    }
}

/// Anchor names that `element.name` reads rather than calls.
const ANCHORS: &[&str] = &[
    "start",
    "end",
    "center",
    "mid",
    "in1",
    "in2",
    "in",
    "out",
    "vd",
    "vs",
    "n1",
    "n2",
    "base",
    "collector",
    "emitter",
    "gate",
    "drain",
    "source",
];

enum Form {
    Bipole(String),
    /// A one-terminal symbol at a point: grounds, supplies, dots.
    Pole(&'static str),
    Device(Device),
    Current {
        inline: bool,
    },
    Text,
    Skip,
}

fn form(element: &Element) -> Form {
    let bipole = |name: &str| Form::Bipole(name.to_owned());
    let class = element.class.as_str();
    let diode = |kind: &str| {
        let fill = if element.flag("fill") {
            "full"
        } else {
            "empty"
        };
        Form::Bipole(format!("{fill} {kind}"))
    };
    match class {
        "Line" | "Wire" | "Arrow" | "LineDot" => bipole("short"),
        "Gap" => bipole("open"),
        "Resistor" | "ResistorIEEE" => bipole("american resistor"),
        "ResistorIEC" | "RBox" => bipole("european resistor"),
        "ResistorVar" | "ResistorVarIEEE" => bipole("variable american resistor"),
        "ResistorVarIEC" | "ResistorIECVar" | "RBoxVar" => bipole("variable european resistor"),
        "Potentiometer" | "PotentiometerIEEE" => bipole("american potentiometer"),
        "PotentiometerIEC" | "PotBox" => bipole("european potentiometer"),
        "Photoresistor" | "PhotoresistorIEEE" | "PhotoresistorIEC" => bipole("photoresistor"),
        "Thermistor" => bipole("thermistor"),
        "Fuse" | "FuseUS" | "FuseIEEE" | "FuseIEC" => bipole("fuse"),
        "Capacitor" if element.flag("polar") => bipole("polar capacitor"),
        "Capacitor" => bipole("capacitor"),
        "Capacitor2" => bipole("polar capacitor"),
        "CapacitorVar" | "CapacitorTrim" => bipole("variable capacitor"),
        "Inductor" => bipole("cute inductor"),
        "Inductor2" => bipole("american inductor"),
        "Diode" => diode("diode"),
        "Schottky" => diode("Schottky diode"),
        "Zener" => diode("Zener diode"),
        "DiodeTunnel" => diode("tunnel diode"),
        "LED" | "LED2" => diode("led"),
        "Photodiode" => diode("photodiode"),
        "Varactor" => diode("varcap"),
        "Source" | "SourceV" => bipole("american voltage source"),
        "SourceI" => bipole("american current source"),
        "SourceSin" => bipole("sinusoidal voltage source"),
        "SourceControlled" | "SourceControlledV" => bipole("controlled voltage source"),
        "SourceControlledI" => bipole("controlled current source"),
        "Battery" => bipole("battery"),
        "BatteryCell" => bipole("battery1"),
        "Switch" => bipole(match element.option_text("action").as_deref() {
            Some("open") => "opening switch",
            Some("close") => "closing switch",
            _ if element.flag("nc") => "normal closed switch",
            _ => "switch",
        }),
        "Button" if element.flag("nc") => bipole("normally closed push button"),
        "Button" => bipole("push button"),
        "Lamp" | "Lamp2" => bipole("lamp"),
        "MeterV" => bipole("voltmeter"),
        "MeterA" | "MeterI" => bipole("ammeter"),
        "MeterOhm" => bipole("ohmmeter"),
        "Memristor" | "Memristor2" => bipole("memristor"),
        "Ground" => Form::Pole("ground"),
        "GroundSignal" => Form::Pole("sground"),
        "GroundChassis" => Form::Pole("cground"),
        "Vdd" => Form::Pole("vcc"),
        "Vss" => Form::Pole("vee"),
        "Antenna" => Form::Pole("antenna"),
        "Dot" if element.flag("open") => Form::Pole("ocirc"),
        "Dot" => Form::Pole("circ"),
        "Opamp" => Form::Device(OPAMP),
        "Bjt" | "BjtNpn" | "BjtNpn2" => Form::Device(device("npn", BJT, "base", "emitter")),
        "BjtPnp" | "BjtPnp2" => Form::Device(device("pnp", BJT, "base", "collector")),
        "NFet" | "NMos" | "JFetN" | "AnalogNFet" => {
            Form::Device(device("nmos", FET, "gate", "source"))
        }
        "PFet" | "PMos" | "JFetP" | "AnalogPFet" => {
            Form::Device(device("pmos", FET, "gate", "drain"))
        }
        "logic.And" => Form::Device(device("and port", GATE, "west", "out")),
        "logic.Nand" => Form::Device(device("nand port", GATE, "west", "out")),
        "logic.Or" => Form::Device(device("or port", GATE, "west", "out")),
        "logic.Nor" => Form::Device(device("nor port", GATE, "west", "out")),
        "logic.Xor" => Form::Device(device("xor port", GATE, "west", "out")),
        "logic.Xnor" => Form::Device(device("xnor port", GATE, "west", "out")),
        "logic.Not" | "logic.NotNot" => Form::Device(device("not port", INVERTER, "west", "out")),
        "logic.Buf" => Form::Device(device("buffer port", INVERTER, "west", "out")),
        "CurrentLabel" => Form::Current { inline: false },
        "CurrentLabelInline" => Form::Current { inline: true },
        "Label" => Form::Text,
        "Drawing" => Form::Skip,
        _ if class.contains('.') => Form::Skip,
        // Another two-terminal part: the circuit renderer draws a labelled box and says so.
        other => bipole(other),
    }
}

/// One drawing command in the CircuiTikZ output.
enum Out {
    Path {
        start: P,
        end: P,
        options: Vec<String>,
    },
    Raw(String),
}

// ---------------------------------------------------------------------------------------
// The interpreter

struct Interpreter {
    vars: HashMap<String, Value>,
    elements: Vec<Element>,
    /// Elements created by the current statement and not yet placed.
    created: Vec<usize>,
    out: Vec<Out>,
    notes: Vec<String>,
    here: P,
    theta: f32,
    unit: f32,
    stack: Vec<(P, f32)>,
    statements: usize,
    line: usize,
    /// `from schemdraw.elements import *` was used.
    star: bool,
}

impl Interpreter {
    fn new() -> Self {
        let vars = [
            ("schemdraw", Value::Module("schemdraw")),
            ("elm", Value::Module("elements")),
            ("logic", Value::Module("logic")),
            ("math", Value::Module("math")),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
        Self {
            vars,
            elements: Vec::new(),
            created: Vec::new(),
            out: Vec::new(),
            notes: Vec::new(),
            here: [0., 0.],
            theta: 0.,
            unit: 3.,
            stack: Vec::new(),
            statements: 0,
            line: 0,
            star: false,
        }
    }

    fn note(&mut self, message: impl std::fmt::Display) {
        let message = format!("Line {}: {message}", self.line);
        if self.notes.len() < MAX_NOTES && !self.notes.contains(&message) {
            self.notes.push(message);
        }
    }

    fn source(&self) -> String {
        let mut out = String::from("\\begin{circuitikz}\n");
        for item in &self.out {
            let _ = match item {
                Out::Path {
                    start,
                    end,
                    options,
                } => writeln!(
                    out,
                    "  \\draw {} to[{}] {};",
                    coordinate(*start),
                    options.join(", "),
                    coordinate(*end)
                ),
                Out::Raw(text) => writeln!(out, "  {text}"),
            };
        }
        out.push_str("\\end{circuitikz}\n");
        out
    }

    fn block(&mut self, lines: &[Line]) -> Result<()> {
        let mut i = 0;
        while i < lines.len() {
            let line = &lines[i];
            let end = lines[i + 1..]
                .iter()
                .position(|next| next.indent <= line.indent)
                .map_or(lines.len(), |offset| i + 1 + offset);
            self.line = line.number;
            self.statements += 1;
            ensure!(
                self.statements <= MAX_STATEMENTS,
                "The block runs too many statements for a preview"
            );
            let keyword = line
                .text
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
                .unwrap_or_default();
            let body = &lines[i + 1..end];
            match keyword {
                "import" | "from" => self.import(&line.text),
                "with" => {
                    if let Err(error) = self.with(&line.text) {
                        self.note(error);
                    }
                    self.block(body)?;
                }
                "for" => self.repeat(&line.text, body)?,
                "if" | "elif" | "else" | "while" | "def" | "class" | "try" | "except"
                | "finally" | "match" | "async" | "return" | "raise" | "global" | "del"
                | "assert" | "lambda" | "yield" => {
                    self.note(format!("`{keyword}` is skipped in the preview"));
                }
                "pass" | "print" | "continue" | "break" | "plt" | "display" => {}
                _ => {
                    if let Err(error) = lex(&line.text).and_then(|tokens| self.statement(&tokens)) {
                        self.note(error);
                    }
                    i += 1;
                    continue;
                }
            }
            i = end;
        }
        Ok(())
    }

    fn import(&mut self, text: &str) {
        let module = |path: &str| match path {
            "schemdraw" => Some(Value::Module("schemdraw")),
            "schemdraw.elements" => Some(Value::Module("elements")),
            "schemdraw.logic" => Some(Value::Module("logic")),
            "math" | "numpy" => Some(Value::Module("math")),
            _ => None,
        };
        let words: Vec<&str> = text
            .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
            .filter(|word| !word.is_empty())
            .collect();
        match words.as_slice() {
            ["import", rest @ ..] => {
                let mut i = 0;
                while i < rest.len() {
                    let path = rest[i];
                    let alias = (rest.get(i + 1) == Some(&"as")).then(|| rest.get(i + 2));
                    let Some(value) = module(path) else {
                        i += if alias.is_some() { 3 } else { 1 };
                        continue;
                    };
                    match alias.flatten() {
                        Some(alias) => {
                            self.vars.insert((*alias).into(), value);
                            i += 3;
                        }
                        None => {
                            let root = path.split('.').next().unwrap_or(path);
                            if let Some(root_value) = module(root) {
                                self.vars.insert(root.into(), root_value);
                            }
                            i += 1;
                        }
                    }
                }
            }
            ["from", path, "import", rest @ ..] => {
                let Some(parent) = module(path) else {
                    return;
                };
                let mut i = 0;
                while i < rest.len() {
                    let name = rest[i];
                    let alias = if rest.get(i + 1) == Some(&"as") {
                        i += 2;
                        rest.get(i).copied().unwrap_or(name)
                    } else {
                        name
                    };
                    i += 1;
                    if name == "*" {
                        self.star = matches!(parent, Value::Module("elements"));
                        continue;
                    }
                    if let Ok(value) = self.attribute(parent.clone(), name) {
                        self.vars.insert(alias.into(), value);
                    }
                }
            }
            _ => {}
        }
    }

    /// `with schemdraw.Drawing() as d:`, with an optional statement after the colon.
    fn with(&mut self, text: &str) -> Result<()> {
        let tokens = lex(text)?;
        let parts = split(&tokens[1..], &Tok::Op(":"));
        let header = parts[0];
        for manager in split(header, &Tok::Op(",")) {
            let pieces = split(manager, &Tok::Name("as".into()));
            let value = self.eval(pieces[0])?;
            if let Some([Tok::Name(name)]) = pieces.get(1).map(|piece| &piece[..]) {
                self.vars.insert(name.clone(), value);
            }
        }
        if let Some(rest) = parts.get(1).filter(|rest| !rest.is_empty()) {
            self.statement(rest)?;
        }
        Ok(())
    }

    /// `for name in iterable:` unrolled.
    fn repeat(&mut self, text: &str, body: &[Line]) -> Result<()> {
        let run = |this: &mut Self| -> Result<(Vec<String>, Vec<Value>, Vec<Tok>)> {
            let tokens = lex(text)?;
            let position = tokens
                .iter()
                .position(|token| *token == Tok::Name("in".into()))
                .context("`for` needs `in`")?;
            let names = tokens[1..position]
                .iter()
                .filter_map(|token| match token {
                    Tok::Name(name) => Some(name.clone()),
                    _ => None,
                })
                .collect();
            let parts = split(&tokens[position + 1..], &Tok::Op(":"));
            let items = match this.eval(parts[0])? {
                Value::List(items) => items,
                Value::Str(text) => text.chars().map(|c| Value::Str(c.into())).collect(),
                _ => bail!("`for` can only loop over a list or range in the preview"),
            };
            let rest = parts.get(1).map(|rest| rest.to_vec()).unwrap_or_default();
            Ok((names, items, rest))
        };
        let (names, items, rest) = match run(self) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.note(error);
                return Ok(());
            }
        };
        let line = self.line;
        for item in items {
            match (&names[..], &item) {
                ([name], _) => {
                    self.vars.insert(name.clone(), item.clone());
                }
                (names, Value::List(values)) if names.len() == values.len() => {
                    for (name, value) in names.iter().zip(values) {
                        self.vars.insert(name.clone(), value.clone());
                    }
                }
                _ => {
                    self.note("The loop variables don't match the items");
                    return Ok(());
                }
            }
            if !rest.is_empty()
                && let Err(error) = self.statement(&rest)
            {
                self.note(error);
            }
            self.block(body)?;
            self.line = line;
        }
        Ok(())
    }

    fn statement(&mut self, tokens: &[Tok]) -> Result<()> {
        for part in split(tokens, &Tok::Op(";")) {
            if part.is_empty() {
                continue;
            }
            self.created.clear();
            self.assignment(part)?;
            // Elements a statement creates are added to the drawing, as inside
            // `with schemdraw.Drawing()`.
            for index in std::mem::take(&mut self.created) {
                self.place(index)?;
            }
        }
        Ok(())
    }

    fn assignment(&mut self, tokens: &[Tok]) -> Result<()> {
        let mut depth = 0i32;
        for (i, token) in tokens.iter().enumerate() {
            match token {
                Tok::Op("(" | "[" | "{") => depth += 1,
                Tok::Op(")" | "]" | "}") => depth -= 1,
                Tok::Op(operator @ ("=" | "+=" | "-=" | "*=" | "/=")) if depth == 0 => {
                    let value = self.eval(&tokens[i + 1..])?;
                    return self.assign(&tokens[..i], operator, value);
                }
                _ => {}
            }
        }
        self.eval(tokens)?;
        Ok(())
    }

    fn assign(&mut self, target: &[Tok], operator: &str, value: Value) -> Result<()> {
        let combine = |current: Value, value: Value| match operator {
            "=" => Ok(value),
            _ => binary(operator.trim_end_matches('='), current, value),
        };
        match target {
            [Tok::Name(name)] => {
                let current = self.vars.get(name).cloned();
                if matches!(current, Some(Value::Drawing)) && operator == "+=" {
                    // `d += element`: the element is added when the statement ends.
                    return Ok(());
                }
                let value = match current {
                    Some(current) => combine(current, value)?,
                    None if operator == "=" => value,
                    None => bail!("Unknown name `{name}`"),
                };
                self.vars.insert(name.clone(), value);
            }
            [Tok::Name(object), Tok::Op("."), Tok::Name(attribute)]
                if matches!(self.vars.get(object), Some(Value::Drawing)) =>
            {
                match attribute.as_str() {
                    "here" => {
                        let value = combine(point(self.here), value)?;
                        self.here = value.point().context("`here` needs a point")?;
                    }
                    "theta" => {
                        let value = combine(Value::Num(self.theta), value)?;
                        self.theta = value.number().context("`theta` needs a number")?;
                    }
                    "unit" => {
                        let value = combine(Value::Num(self.unit), value)?;
                        self.unit = value.number().context("`unit` needs a number")?;
                    }
                    _ => {}
                }
            }
            _ => {
                let names = split(target, &Tok::Op(","));
                let Value::List(values) = value else {
                    bail!("This assignment isn't supported in the preview");
                };
                ensure!(
                    names.len() == values.len() && operator == "=",
                    "This assignment isn't supported in the preview"
                );
                for (name, value) in names.into_iter().zip(values) {
                    if let [Tok::Name(name)] = name {
                        self.vars.insert(name.clone(), value);
                    }
                }
            }
        }
        Ok(())
    }

    fn eval(&mut self, tokens: &[Tok]) -> Result<Value> {
        ensure!(!tokens.is_empty(), "A value is missing");
        let mut position = 0;
        let first = self.expression(tokens, &mut position)?;
        let value = if tokens.get(position) == Some(&Tok::Op(",")) {
            let mut items = vec![first];
            while tokens.get(position) == Some(&Tok::Op(",")) {
                position += 1;
                if position < tokens.len() {
                    items.push(self.expression(tokens, &mut position)?);
                }
            }
            Value::List(items)
        } else {
            first
        };
        if let Some(token) = tokens.get(position) {
            bail!("Unexpected `{}`", show(token));
        }
        Ok(value)
    }

    fn expect(tokens: &[Tok], position: &mut usize, operator: &'static str) -> Result<()> {
        match tokens.get(*position) {
            Some(Tok::Op(found)) if *found == operator => {
                *position += 1;
                Ok(())
            }
            Some(other) => bail!("Expected `{operator}` but found `{}`", show(other)),
            None => bail!("Expected `{operator}`"),
        }
    }

    fn expression(&mut self, tokens: &[Tok], position: &mut usize) -> Result<Value> {
        if let (Some(Tok::Name(name)), Some(Tok::Op(":="))) =
            (tokens.get(*position), tokens.get(*position + 1))
        {
            *position += 2;
            let value = self.expression(tokens, position)?;
            self.vars.insert(name.clone(), value.clone());
            return Ok(value);
        }
        let mut left = self.term(tokens, position)?;
        while let Some(Tok::Op(operator @ ("+" | "-"))) = tokens.get(*position) {
            *position += 1;
            let right = self.term(tokens, position)?;
            left = binary(operator, left, right)?;
        }
        Ok(left)
    }

    fn term(&mut self, tokens: &[Tok], position: &mut usize) -> Result<Value> {
        let mut left = self.unary(tokens, position)?;
        while let Some(Tok::Op(operator @ ("*" | "/" | "//" | "%"))) = tokens.get(*position) {
            *position += 1;
            let right = self.unary(tokens, position)?;
            left = binary(operator, left, right)?;
        }
        Ok(left)
    }

    fn unary(&mut self, tokens: &[Tok], position: &mut usize) -> Result<Value> {
        match tokens.get(*position) {
            Some(Tok::Op("-")) => {
                *position += 1;
                let value = self.unary(tokens, position)?;
                binary("*", Value::Num(-1.), value)
            }
            Some(Tok::Op("+")) => {
                *position += 1;
                self.unary(tokens, position)
            }
            _ => {
                let base = self.postfix(tokens, position)?;
                if tokens.get(*position) == Some(&Tok::Op("**")) {
                    *position += 1;
                    let exponent = self.unary(tokens, position)?;
                    return binary("**", base, exponent);
                }
                Ok(base)
            }
        }
    }

    fn postfix(&mut self, tokens: &[Tok], position: &mut usize) -> Result<Value> {
        let mut value = self.atom(tokens, position)?;
        loop {
            match tokens.get(*position) {
                Some(Tok::Op(".")) => {
                    let Some(Tok::Name(name)) = tokens.get(*position + 1) else {
                        bail!("Expected a name after `.`");
                    };
                    *position += 2;
                    value = self.attribute(value, name)?;
                }
                Some(Tok::Op("(")) => {
                    *position += 1;
                    let (arguments, keywords) = self.arguments(tokens, position)?;
                    value = self.call(value, arguments, keywords)?;
                }
                Some(Tok::Op("[")) => {
                    *position += 1;
                    let index = self.expression(tokens, position)?;
                    Self::expect(tokens, position, "]")?;
                    value = match (&value, index.number()) {
                        (Value::List(items), Some(index)) => {
                            let index = if index < 0. {
                                items.len() as f32 + index
                            } else {
                                index
                            };
                            items
                                .get(index as usize)
                                .cloned()
                                .context("The index is out of range")?
                        }
                        _ => bail!("Only lists can be indexed in the preview"),
                    };
                }
                _ => break,
            }
        }
        Ok(value)
    }

    fn arguments(
        &mut self,
        tokens: &[Tok],
        position: &mut usize,
    ) -> Result<(Vec<Value>, HashMap<String, Value>)> {
        let mut arguments = Vec::new();
        let mut keywords = HashMap::new();
        loop {
            if tokens.get(*position) == Some(&Tok::Op(")")) {
                *position += 1;
                break;
            }
            if let (Some(Tok::Name(key)), Some(Tok::Op("="))) =
                (tokens.get(*position), tokens.get(*position + 1))
            {
                *position += 2;
                let value = self.expression(tokens, position)?;
                keywords.insert(key.clone(), value);
            } else if tokens.get(*position) == Some(&Tok::Op("*")) {
                *position += 1;
                match self.expression(tokens, position)? {
                    Value::List(items) => arguments.extend(items),
                    other => arguments.push(other),
                }
            } else {
                arguments.push(self.expression(tokens, position)?);
            }
            match tokens.get(*position) {
                Some(Tok::Op(",")) => *position += 1,
                Some(Tok::Op(")")) => {}
                _ => bail!("Expected `,` or `)` in the argument list"),
            }
        }
        Ok((arguments, keywords))
    }

    fn atom(&mut self, tokens: &[Tok], position: &mut usize) -> Result<Value> {
        let token = tokens
            .get(*position)
            .context("The line ends early")?
            .clone();
        *position += 1;
        Ok(match token {
            Tok::Num(value) => Value::Num(value),
            Tok::Str(mut text) => {
                while let Some(Tok::Str(next)) = tokens.get(*position) {
                    text.push_str(next);
                    *position += 1;
                }
                Value::Str(text)
            }
            Tok::Format(template) => Value::Str(self.format(&template)?),
            Tok::Name(name) => match name.as_str() {
                "True" => Value::Bool(true),
                "False" => Value::Bool(false),
                "None" => Value::None,
                _ => self.lookup(&name)?,
            },
            Tok::Op("(") => {
                if tokens.get(*position) == Some(&Tok::Op(")")) {
                    *position += 1;
                    return Ok(Value::List(Vec::new()));
                }
                let first = self.expression(tokens, position)?;
                if tokens.get(*position) != Some(&Tok::Op(",")) {
                    Self::expect(tokens, position, ")")?;
                    return Ok(first);
                }
                let mut items = vec![first];
                while tokens.get(*position) == Some(&Tok::Op(",")) {
                    *position += 1;
                    if tokens.get(*position) == Some(&Tok::Op(")")) {
                        break;
                    }
                    items.push(self.expression(tokens, position)?);
                }
                Self::expect(tokens, position, ")")?;
                Value::List(items)
            }
            Tok::Op("[") => {
                let mut items = Vec::new();
                while tokens.get(*position) != Some(&Tok::Op("]")) {
                    items.push(self.expression(tokens, position)?);
                    match tokens.get(*position) {
                        Some(Tok::Op(",")) => *position += 1,
                        Some(Tok::Op("]")) => {}
                        Some(Tok::Name(word)) if word == "for" => {
                            bail!("List comprehensions aren't supported in the preview")
                        }
                        _ => bail!("Expected `,` or `]` in the list"),
                    }
                }
                *position += 1;
                Value::List(items)
            }
            other => bail!("Unexpected `{}`", show(&other)),
        })
    }

    /// Fills in an f-string's `{expression}` and `{expression:.2f}` fields.
    fn format(&mut self, template: &str) -> Result<String> {
        let chars: Vec<char> = template.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '{' if chars.get(i + 1) == Some(&'{') => {
                    out.push('{');
                    i += 2;
                }
                '}' if chars.get(i + 1) == Some(&'}') => {
                    out.push('}');
                    i += 2;
                }
                '{' => {
                    let mut depth = 1;
                    let mut j = i + 1;
                    while j < chars.len() {
                        match chars[j] {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                    let field: String = chars[i + 1..j.min(chars.len())].iter().collect();
                    let (expression, spec) = match field.rsplit_once(':') {
                        Some((expression, spec)) if !spec.contains([']', ')']) => {
                            (expression.to_owned(), Some(spec.to_owned()))
                        }
                        _ => (field.clone(), None),
                    };
                    let value = self.eval(&lex(&expression)?)?;
                    let precision = spec
                        .as_deref()
                        .and_then(|spec| spec.strip_suffix('f'))
                        .and_then(|spec| spec.trim_start_matches('.').parse::<usize>().ok());
                    match (precision, value.number()) {
                        (Some(precision), Some(number)) => {
                            let _ = write!(out, "{number:.precision$}");
                        }
                        _ => out.push_str(&value.text()),
                    }
                    i = j + 1;
                }
                c => {
                    out.push(c);
                    i += 1;
                }
            }
        }
        Ok(out)
    }

    fn lookup(&self, name: &str) -> Result<Value> {
        if let Some(value) = self.vars.get(name) {
            return Ok(value.clone());
        }
        Ok(match name {
            "range" | "len" | "abs" | "min" | "max" | "round" | "int" | "float" | "str"
            | "list" | "tuple" | "enumerate" | "zip" | "print" => {
                Value::Method(Box::new(Value::None), name.into())
            }
            _ if self.star && name.starts_with(char::is_uppercase) => Value::Class(name.into()),
            _ => bail!("Unknown name `{name}`"),
        })
    }

    fn attribute(&mut self, value: Value, name: &str) -> Result<Value> {
        Ok(match value {
            Value::Module("schemdraw") => match name {
                "Drawing" => Value::Class("Drawing".into()),
                "elements" => Value::Module("elements"),
                "logic" => Value::Module("logic"),
                _ => Value::Method(Box::new(value), name.into()),
            },
            Value::Module("elements") => Value::Class(name.into()),
            Value::Module("logic") => Value::Class(format!("logic.{name}")),
            Value::Module("math") => match name {
                "pi" => Value::Num(std::f32::consts::PI),
                "e" => Value::Num(std::f32::consts::E),
                "tau" => Value::Num(std::f32::consts::TAU),
                _ => Value::Method(Box::new(value), name.into()),
            },
            Value::Drawing => match name {
                "here" => point(self.here),
                "theta" => Value::Num(self.theta),
                "unit" => Value::Num(self.unit),
                _ => Value::Method(Box::new(Value::Drawing), name.into()),
            },
            Value::Element(index) => {
                let placed = self.elements[index]
                    .anchors
                    .as_ref()
                    .is_some_and(|anchors| anchors.contains_key(name));
                if !placed && !ANCHORS.contains(&name) {
                    return Ok(Value::Method(Box::new(value), name.into()));
                }
                // Reading an anchor places the element if the statement hasn't yet.
                self.place(index)?;
                let element = &self.elements[index];
                let anchor = element
                    .anchors
                    .as_ref()
                    .and_then(|anchors| anchors.get(name));
                point(
                    *anchor
                        .with_context(|| format!("`{}` has no anchor `{name}`", element.class))?,
                )
            }
            Value::List(_) if value.point().is_some() && matches!(name, "x" | "y") => {
                let p = value.point().unwrap_or_default();
                Value::Num(if name == "x" { p[0] } else { p[1] })
            }
            _ => bail!("Unknown attribute `{name}`"),
        })
    }

    fn call(
        &mut self,
        callee: Value,
        arguments: Vec<Value>,
        keywords: HashMap<String, Value>,
    ) -> Result<Value> {
        match callee {
            Value::Class(class) if class == "Drawing" => {
                if let Some(unit) = keywords.get("unit").and_then(Value::number) {
                    self.unit = unit;
                }
                Ok(Value::Drawing)
            }
            Value::Class(class) => self.create(class, keywords),
            Value::Method(object, name) => match *object {
                Value::Element(index) => self.method(index, &name, &arguments, &keywords),
                Value::Drawing => self.drawing(&name, arguments, &keywords),
                Value::Module("math") => {
                    let x = arguments.first().and_then(Value::number).unwrap_or(0.);
                    let y = arguments.get(1).and_then(Value::number).unwrap_or(0.);
                    Ok(Value::Num(match name.as_str() {
                        "sin" => x.sin(),
                        "cos" => x.cos(),
                        "tan" => x.tan(),
                        "sqrt" => x.sqrt(),
                        "radians" | "deg2rad" => x.to_radians(),
                        "degrees" | "rad2deg" => x.to_degrees(),
                        "atan2" | "arctan2" => x.atan2(y),
                        "hypot" => x.hypot(y),
                        "floor" => x.floor(),
                        "ceil" => x.ceil(),
                        "exp" => x.exp(),
                        "log" => x.ln(),
                        "log10" => x.log10(),
                        _ => bail!("`math.{name}` is not supported in the preview"),
                    }))
                }
                // schemdraw.use(…), schemdraw.config(…), schemdraw.theme(…)
                Value::Module(_) => Ok(Value::None),
                Value::None => self.builtin(&name, arguments),
                _ => bail!("`{name}` can't be called"),
            },
            Value::Element(_) => bail!("An element can't be called"),
            _ => bail!("This value can't be called"),
        }
    }

    fn builtin(&mut self, name: &str, arguments: Vec<Value>) -> Result<Value> {
        let number = |index: usize| arguments.get(index).and_then(Value::number);
        Ok(match name {
            "range" => {
                let (start, stop, step) = match arguments.len() {
                    1 => (0., number(0).unwrap_or(0.), 1.),
                    2 => (number(0).unwrap_or(0.), number(1).unwrap_or(0.), 1.),
                    _ => (
                        number(0).unwrap_or(0.),
                        number(1).unwrap_or(0.),
                        number(2).unwrap_or(1.),
                    ),
                };
                ensure!(step != 0., "range() needs a non-zero step");
                let count = ((stop - start) / step).ceil().max(0.);
                ensure!(count <= 1000., "range() is too long for a preview");
                Value::List(
                    (0..count as usize)
                        .map(|i| Value::Num(start + i as f32 * step))
                        .collect(),
                )
            }
            "len" => match arguments.first() {
                Some(Value::List(items)) => Value::Num(items.len() as f32),
                Some(Value::Str(text)) => Value::Num(text.chars().count() as f32),
                _ => bail!("len() needs a list or string"),
            },
            "abs" => Value::Num(number(0).context("abs() needs a number")?.abs()),
            "round" => Value::Num(number(0).context("round() needs a number")?.round()),
            "int" => Value::Num(number(0).context("int() needs a number")?.trunc()),
            "float" => Value::Num(number(0).context("float() needs a number")?),
            "str" => Value::Str(arguments.first().map(Value::text).unwrap_or_default()),
            "min" | "max" => {
                let values: Vec<f32> = match arguments.as_slice() {
                    [Value::List(items)] => items.iter().filter_map(Value::number).collect(),
                    items => items.iter().filter_map(Value::number).collect(),
                };
                let pick = if name == "min" { f32::min } else { f32::max };
                Value::Num(
                    values
                        .into_iter()
                        .reduce(pick)
                        .context("min() and max() need numbers")?,
                )
            }
            "list" | "tuple" => match arguments.into_iter().next() {
                Some(Value::List(items)) => Value::List(items),
                _ => Value::List(Vec::new()),
            },
            "enumerate" => match arguments.into_iter().next() {
                Some(Value::List(items)) => Value::List(
                    items
                        .into_iter()
                        .enumerate()
                        .map(|(i, item)| Value::List(vec![Value::Num(i as f32), item]))
                        .collect(),
                ),
                _ => bail!("enumerate() needs a list"),
            },
            "zip" => {
                let lists: Vec<Vec<Value>> = arguments
                    .into_iter()
                    .map(|list| match list {
                        Value::List(items) => items,
                        _ => Vec::new(),
                    })
                    .collect();
                let count = lists.iter().map(Vec::len).min().unwrap_or(0);
                Value::List(
                    (0..count)
                        .map(|i| Value::List(lists.iter().map(|list| list[i].clone()).collect()))
                        .collect(),
                )
            }
            _ => Value::None,
        })
    }

    fn create(&mut self, class: String, keywords: HashMap<String, Value>) -> Result<Value> {
        ensure!(
            self.elements.len() < MAX_ELEMENTS,
            "The drawing has more elements than the preview allows"
        );
        let mut element = Element {
            class,
            ..Default::default()
        };
        // Keyword forms from older Schemdraw versions.
        for (key, value) in &keywords {
            match key.as_str() {
                "label" => element.labels.push((value.clone(), None)),
                "toplabel" => element.labels.push((value.clone(), Some("top".into()))),
                "botlabel" => element.labels.push((value.clone(), Some("bottom".into()))),
                "lftlabel" => element.labels.push((value.clone(), Some("left".into()))),
                "rgtlabel" => element.labels.push((value.clone(), Some("right".into()))),
                "color" => element.color = Some(value.text()),
                "theta" => element.theta = value.number(),
                "d" => {
                    element.theta = match value.text().as_str() {
                        "right" => Some(0.),
                        "up" => Some(90.),
                        "left" => Some(180.),
                        "down" => Some(270.),
                        _ => None,
                    }
                }
                _ => {}
            }
        }
        element.options = keywords;
        let index = self.elements.len();
        self.elements.push(element);
        self.created.push(index);
        Ok(Value::Element(index))
    }

    fn method(
        &mut self,
        index: usize,
        name: &str,
        arguments: &[Value],
        keywords: &HashMap<String, Value>,
    ) -> Result<Value> {
        let first = arguments.first();
        let keyword = |key: &str| keywords.get(key);
        let offset = [
            keyword("dx").and_then(Value::number).unwrap_or(0.),
            keyword("dy").and_then(Value::number).unwrap_or(0.),
        ];
        let open = keyword("open").is_some_and(Value::truthy);
        let element = &mut self.elements[index];
        let mut skipped = false;
        match name {
            "right" | "left" | "up" | "down" => {
                element.theta = Some(match name {
                    "right" => 0.,
                    "up" => 90.,
                    "left" => 180.,
                    _ => 270.,
                });
                if let Some(length) = first.or(keyword("length")).and_then(Value::number) {
                    element.length = Some(length);
                }
            }
            "theta" => element.theta = first.and_then(Value::number),
            "length" => element.length = first.and_then(Value::number),
            "at" => match first {
                Some(Value::Element(target)) => element.target = Some(*target),
                Some(value) => {
                    let p = value
                        .point()
                        .context("`.at()` needs a point such as (0, 0)")?;
                    element.at = Some(add(p, offset));
                }
                None => bail!("`.at()` needs a point"),
            },
            "to" => {
                let p = first
                    .and_then(Value::point)
                    .context("`.to()` needs a point")?;
                element.to = Some(add(p, offset));
            }
            "tox" | "toy" => {
                let axis = usize::from(name == "toy");
                let value = first
                    .and_then(|value| value.number().or_else(|| value.point().map(|p| p[axis])))
                    .with_context(|| format!("`.{name}()` needs a number or point"))?;
                if axis == 0 {
                    element.tox = Some(value);
                } else {
                    element.toy = Some(value);
                }
            }
            "endpoints" => {
                element.at = first.and_then(Value::point);
                element.to = arguments.get(1).and_then(Value::point);
            }
            "label" => {
                let label = first
                    .or(keyword("label"))
                    .cloned()
                    .unwrap_or(Value::Str(String::new()));
                element
                    .labels
                    .push((label, keyword("loc").map(Value::text)));
            }
            "dot" => element.poles[1] = Some(open),
            "idot" => element.poles[0] = Some(open),
            "reverse" => element.reverse = first.is_none_or(Value::truthy),
            "flip" => element.flip = first.is_none_or(Value::truthy),
            "anchor" => element.anchor = first.map(Value::text),
            "drop" => element.drop = first.map(Value::text),
            "color" => element.color = first.map(Value::text),
            "fill" | "linewidth" | "linestyle" | "zorder" | "scale" | "hold" | "style" | "zoom"
            | "label_offset" | "segments" | "params" => {}
            _ => skipped = true,
        }
        if skipped {
            self.note(format!("`.{name}()` is skipped in the preview"));
        }
        Ok(Value::Element(index))
    }

    fn drawing(
        &mut self,
        name: &str,
        arguments: Vec<Value>,
        keywords: &HashMap<String, Value>,
    ) -> Result<Value> {
        let number = |index: usize, key: &str| {
            arguments
                .get(index)
                .or(keywords.get(key))
                .and_then(Value::number)
                .unwrap_or(0.)
        };
        match name {
            "add" => return Ok(arguments.into_iter().next().unwrap_or(Value::None)),
            "push" => self.stack.push((self.here, self.theta)),
            "pop" => {
                if let Some((here, theta)) = self.stack.pop() {
                    self.here = here;
                    self.theta = theta;
                }
            }
            "move" => self.here = add(self.here, [number(0, "dx"), number(1, "dy")]),
            "move_from" => {
                let base = arguments
                    .first()
                    .and_then(Value::point)
                    .context("`move_from()` needs a point")?;
                self.here = add(base, [number(1, "dx"), number(2, "dy")]);
                if let Some(theta) = keywords.get("theta").and_then(Value::number) {
                    self.theta = theta;
                }
            }
            "config" => {
                if let Some(unit) = keywords.get("unit").and_then(Value::number) {
                    self.unit = unit;
                }
            }
            "add_elements" | "draw" | "save" | "show" | "get_imagedata" | "get_bbox"
            | "set_anchor" | "interactive" | "hold" | "undo" | "container" => {}
            _ => self.note(format!("`d.{name}()` is skipped in the preview")),
        }
        Ok(Value::None)
    }

    // -----------------------------------------------------------------------------------
    // Placement

    fn place(&mut self, index: usize) -> Result<()> {
        if self.elements[index].anchors.is_some() {
            return Ok(());
        }
        self.created.retain(|created| *created != index);
        let element = self.elements[index].clone();
        let anchors = match form(&element) {
            Form::Bipole(name) => {
                let (anchors, path) = self.bipole(&element, name);
                self.elements[index].path = Some(path);
                anchors
            }
            Form::Pole(node) => {
                let at = element.at.unwrap_or(self.here);
                let text = element
                    .labels
                    .first()
                    .map(|(label, _)| label.text())
                    .unwrap_or_default();
                self.out.push(Out::Raw(format!(
                    "\\draw {} node[{node}]{{{text}}};",
                    coordinate(at)
                )));
                ["start", "end", "center"]
                    .into_iter()
                    .map(|name| (name.to_owned(), at))
                    .collect()
            }
            Form::Device(device) => self.device(&element, device)?,
            Form::Current { inline } => {
                self.current(&element, inline);
                HashMap::new()
            }
            Form::Text => {
                let at = element.at.unwrap_or(self.here);
                let text = element
                    .labels
                    .first()
                    .map(|(label, _)| label.text())
                    .unwrap_or_default();
                self.out.push(Out::Raw(format!(
                    "\\draw {} node{{{text}}};",
                    coordinate(at)
                )));
                HashMap::from([("center".to_owned(), at)])
            }
            Form::Skip => {
                self.note(format!("`{}` is skipped in the preview", element.class));
                HashMap::new()
            }
        };
        self.elements[index].anchors = Some(anchors);
        Ok(())
    }

    fn bipole(&mut self, element: &Element, name: String) -> (HashMap<String, P>, usize) {
        let theta = element.theta.unwrap_or(self.theta);
        let direction = [theta.to_radians().cos(), theta.to_radians().sin()];
        let start = element.at.unwrap_or(self.here);
        let end = if let Some(to) = element.to {
            to
        } else if let Some(x) = element.tox {
            if direction[0].abs() > 0.01 {
                add(start, mul(direction, (x - start[0]) / direction[0]))
            } else {
                [x, start[1]]
            }
        } else if let Some(y) = element.toy {
            if direction[1].abs() > 0.01 {
                add(start, mul(direction, (y - start[1]) / direction[1]))
            } else {
                [start[0], y]
            }
        } else {
            add(start, mul(direction, element.length.unwrap_or(self.unit)))
        };
        let span = sub(end, start);
        let length = span[0].hypot(span[1]);
        let (axis, heading) = if length > 1e-4 {
            (mul(span, 1. / length), span[1].atan2(span[0]).to_degrees())
        } else {
            (direction, theta)
        };
        // Schemdraw keeps `top` labels above (or left of) an element that points left or
        // down; CircuiTikZ's `^` is always on the left of the path direction.
        let turned = {
            let heading = heading.rem_euclid(360.);
            heading > 90.5 && heading <= 270.5
        };
        let mut options = vec![name];
        let mut slots = ["l", "a"].into_iter();
        for (label, location) in &element.labels {
            let location = location.as_deref().unwrap_or("top");
            if let Value::List(items) = label
                && items.len() >= 2
            {
                let below = matches!(location, "bottom" | "bot") != turned;
                let plus_first = items[0].text().contains('+');
                let text = if items.len() >= 3 {
                    items[1].text()
                } else {
                    String::new()
                };
                options.push(format!(
                    "v{}{}={{{text}}}",
                    if below { "_" } else { "^" },
                    if plus_first { "" } else { ">" }
                ));
                continue;
            }
            let text = label.text();
            match location {
                "left" | "lft" | "right" | "rgt" | "start" | "end" => {
                    let at_start = match location {
                        "start" => true,
                        "end" => false,
                        "left" | "lft" => !turned,
                        _ => turned,
                    };
                    let (point, outward) = if at_start {
                        (start, mul(axis, -1.))
                    } else {
                        (end, axis)
                    };
                    let anchor = if outward[0].abs() >= outward[1].abs() {
                        if outward[0] < 0. { "east" } else { "west" }
                    } else if outward[1] < 0. {
                        "north"
                    } else {
                        "south"
                    };
                    self.out.push(Out::Raw(format!(
                        "\\draw {} node[anchor={anchor}]{{{text}}};",
                        coordinate(add(point, mul(outward, 0.12)))
                    )));
                }
                _ => {
                    let below = matches!(location, "bottom" | "bot") != turned;
                    if let Some(slot) = slots.next() {
                        options.push(format!(
                            "{slot}{}={{{text}}}",
                            if below { "_" } else { "^" }
                        ));
                    }
                }
            }
        }
        let pole = |dot: Option<bool>| match dot {
            Some(true) => "o",
            Some(false) => "*",
            None => "",
        };
        if element.poles.iter().any(Option::is_some) {
            options.push(format!(
                "{}-{}",
                pole(element.poles[0]),
                pole(element.poles[1])
            ));
        }
        if element.reverse {
            options.push("invert".into());
        }
        if element.flip {
            options.push("mirror".into());
        }
        if let Some(color) = element
            .color
            .as_deref()
            .filter(|color| color.chars().all(|c| c.is_ascii_alphabetic()))
        {
            options.push(format!("color={color}"));
        }
        let path = self.out.len();
        self.out.push(Out::Path {
            start,
            end,
            options,
        });
        let middle = mul(add(start, end), 0.5);
        self.here = match element.drop.as_deref() {
            Some("start") => start,
            Some("center" | "mid") => middle,
            _ => end,
        };
        self.theta = heading;
        let anchors = [
            ("start", start),
            ("end", end),
            ("center", middle),
            ("mid", middle),
        ]
        .into_iter()
        .map(|(name, p)| (name.to_owned(), p))
        .collect();
        (anchors, path)
    }

    fn device(&mut self, element: &Element, device: Device) -> Result<HashMap<String, P>> {
        let theta = element.theta.unwrap_or(0.);
        let (sin, cos) = theta.to_radians().sin_cos();
        let mut x = [cos, sin];
        let mut y = [-sin, cos];
        if element.reverse {
            x = mul(x, -1.);
        }
        if element.flip {
            y = mul(y, -1.);
        }
        let leads = device.node == "op amp" && element.flag("leads");
        // Anchors in the part's own frame, in Schemdraw units.
        let local = |name: &str| -> Option<P> {
            let tikz = device
                .anchors
                .iter()
                .find(|(schemdraw, _)| *schemdraw == name)
                .map_or(name, |(_, tikz)| *tikz);
            let p = mul(crate::circuit::node_anchor(device.node, tikz)?, 1. / SCALE);
            Some(match name {
                "in1" | "in2" if leads => sub(p, [LEAD, 0.]),
                "out" if leads => add(p, [LEAD, 0.]),
                _ => p,
            })
        };
        let origin = element.anchor.as_deref().unwrap_or(device.origin);
        let offset = local(origin)
            .with_context(|| format!("`{}` has no anchor `{origin}`", element.class))?;
        let at = element.at.unwrap_or(self.here);
        let center = sub(at, add(mul(x, offset[0]), mul(y, offset[1])));
        let world = |p: P| add(center, add(mul(x, p[0]), mul(y, p[1])));
        let mut options = vec![device.node.to_owned()];
        if theta.abs() > 1e-3 {
            options.push(format!("rotate={}", decimal(theta)));
        }
        if element.reverse {
            options.push("xscale=-1".into());
        }
        if element.flip {
            options.push("yscale=-1".into());
        }
        let text = element
            .labels
            .first()
            .map(|(label, _)| label.text())
            .unwrap_or_default();
        self.out.push(Out::Raw(format!(
            "\\draw {} node[{}]{{{text}}};",
            coordinate(center),
            options.join(", ")
        )));
        let mut anchors = HashMap::from([("center".to_owned(), center)]);
        for (name, tikz) in device.anchors {
            let Some(p) = local(name) else {
                continue;
            };
            if leads && matches!(*name, "in1" | "in2" | "out") {
                let body = crate::circuit::node_anchor(device.node, tikz)
                    .map(|p| mul(p, 1. / SCALE))
                    .unwrap_or(p);
                self.out.push(Out::Raw(format!(
                    "\\draw {} -- {};",
                    coordinate(world(body)),
                    coordinate(world(p))
                )));
            }
            anchors.insert((*name).to_owned(), world(p));
        }
        let drop = element.drop.as_deref().unwrap_or(device.drop);
        if let Some(&next) = anchors.get(drop) {
            self.here = next;
        }
        Ok(anchors)
    }

    fn current(&mut self, element: &Element, inline: bool) {
        let Some(path) = element.target.and_then(|target| self.elements[target].path) else {
            self.note("A current label needs `.at(element)` with a two-terminal element");
            return;
        };
        let text = element
            .labels
            .first()
            .map(|(label, _)| label.text())
            .unwrap_or_default();
        let reverse = element.reverse || element.flag("reverse");
        let Some(Out::Path {
            start,
            end,
            options,
        }) = self.out.get_mut(path)
        else {
            return;
        };
        let key = if inline {
            // The arrow sits on the start lead by default, pointing into the part.
            let at_start = element.options.get("start").is_none_or(Value::truthy);
            let into = element.option_text("direction").as_deref() != Some("out");
            let forward = (into == at_start) != reverse;
            match (at_start, forward) {
                (true, true) => ">i",
                (true, false) => "<i",
                (false, true) => "i>",
                (false, false) => "i<",
            }
            .to_owned()
        } else {
            let heading = (end[1] - start[1])
                .atan2(end[0] - start[0])
                .to_degrees()
                .rem_euclid(360.);
            let turned = heading > 90.5 && heading <= 270.5;
            let top = element.options.get("top").is_none_or(Value::truthy);
            format!(
                "i{}{}",
                if top != turned { "^" } else { "_" },
                if reverse { "<" } else { ">" }
            )
        };
        options.push(format!("{key}={{{text}}}"));
    }
}

// ---------------------------------------------------------------------------------------
// Render with Python

const RENDER_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Clone)]
enum Render {
    Running(Arc<AtomicBool>),
    Done(Result<String, String>),
}

type Renders = Arc<Mutex<HashMap<u64, Render>>>;

fn renders(ctx: &egui::Context) -> Renders {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(egui::Id::new("schemdraw-renders"), Renders::default)
            .clone()
    })
}

fn key(code: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    code.hash(&mut hasher);
    hasher.finish()
}

/// A Python program that runs `source` with Schemdraw's SVG backend and prints the last
/// drawing it made. The source travels base64-encoded, so no quoting can break out.
fn program(source: &str) -> String {
    use base64::Engine as _;
    let encoded = base64::engine::general_purpose::STANDARD.encode(source);
    format!(
        r#"import base64, sys
try:
    import schemdraw
except ImportError:
    sys.exit("Schemdraw isn't installed for python3. Install it with: python3 -m pip install schemdraw")
schemdraw.use("svg")
try:
    import schemdraw.backends.svg as _backend
    _backend.Figure.show = lambda self, *args, **kwargs: None
except Exception:
    pass
_drawings = []
_init = schemdraw.Drawing.__init__
def _record(self, *args, **kwargs):
    _init(self, *args, **kwargs)
    _drawings.append(self)
schemdraw.Drawing.__init__ = _record
_source = base64.b64decode("{encoded}").decode("utf-8")
exec(compile(_source, "schemdraw block", "exec"), {{"__name__": "__main__"}})
if not _drawings:
    sys.exit("The block didn't create a schemdraw.Drawing.")
_image = _drawings[-1].get_imagedata("svg")
sys.stdout.write(_image.decode("utf-8") if isinstance(_image, bytes) else _image)
"#
    )
}

/// The SVG from a finished run, or a short reason it failed.
fn result(run: crate::cells::Run) -> Result<String, String> {
    let crate::cells::Run::Done {
        stdout,
        stderr,
        status,
        stopped,
        ..
    } = run
    else {
        return Err("The render didn't finish".into());
    };
    if stopped {
        return Err("The render was stopped".into());
    }
    if status == Some(0)
        && let Some(start) = stdout.find("<svg").or_else(|| stdout.find("<?xml"))
    {
        return Ok(stdout[start..].to_owned());
    }
    let reason = stderr
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("Python didn't print a drawing")
        .trim()
        .to_owned();
    Err(reason)
}

fn start(ctx: &egui::Context, code: &str) {
    let renders = renders(ctx);
    let key = key(code);
    let stop = Arc::new(AtomicBool::new(false));
    if let Ok(mut map) = renders.lock() {
        map.insert(key, Render::Running(stop.clone()));
    }
    let ctx = ctx.clone();
    let program = program(code);
    std::thread::spawn(move || {
        let run = crate::cells::execute("python3", &["-"], &program, &stop, RENDER_LIMIT);
        if let Ok(mut map) = renders.lock() {
            map.insert(key, Render::Done(result(run)));
        }
        ctx.request_repaint();
    });
}

/// **Render with Python** (or **Built-in preview** afterwards) for a block's header.
pub fn controls(ui: &mut egui::Ui, code: &str) {
    if !crate::cells::installed("python3") {
        return;
    }
    let renders = renders(ui.ctx());
    let key = key(code);
    let state = renders.lock().ok().and_then(|map| map.get(&key).cloned());
    match state {
        Some(Render::Running(stop)) => {
            ui.spinner();
            if crate::widgets::small_button(ui, "Stop").clicked() {
                stop.store(true, Ordering::Relaxed);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        }
        Some(Render::Done(_)) => {
            if crate::widgets::small_button(ui, "Built-in preview")
                .on_hover_text("Show the preview drawn by Flow State again")
                .clicked()
                && let Ok(mut map) = renders.lock()
            {
                map.remove(&key);
            }
        }
        None => {
            if crate::widgets::small_button(ui, "Render with Python")
                .on_hover_text(
                    "Runs this block on this computer with python3 and the schemdraw package \
                     (stops after 20 s)",
                )
                .clicked()
            {
                start(ui.ctx(), code);
            }
        }
    }
}

/// The finished Python render of this block, if one was requested.
pub fn rendered(ctx: &egui::Context, code: &str) -> Option<Result<String, String>> {
    match renders(ctx).lock().ok()?.get(&key(code))? {
        Render::Done(result) => Some(result.clone()),
        Render::Running(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: [u8; 3] = [20, 20, 20];
    const PAPER: [u8; 3] = [255, 255, 255];

    fn draws_cleanly(source: &str) -> String {
        let (tikz, notes) = translate(source).expect("translates");
        assert!(notes.is_empty(), "notes: {notes:?}\n{tikz}");
        let svg = crate::circuit::svg(&tikz, INK, PAPER).expect("renders");
        crate::graphics::tests::rasterizes(&svg);
        assert!(
            !svg.contains("not in the preview"),
            "unexpected warning in\n{tikz}"
        );
        tikz
    }

    #[test]
    fn a_simple_loop_becomes_circuitikz() {
        let tikz = draws_cleanly(
            "import schemdraw\nimport schemdraw.elements as elm\n\nwith schemdraw.Drawing() as d:\n    elm.SourceV().up().label('5 V')\n    elm.Resistor().right().label('$R_1$').label('1 kΩ', loc='bottom').dot()\n    elm.Capacitor().down().label(r'$C_1$')\n    elm.Line().left()\n",
        );
        assert!(
            tikz.contains("\\draw (0,0) to[american voltage source, l^={5 V}] (0,2);"),
            "{tikz}"
        );
        assert!(
            tikz.contains("to[american resistor, l^={$R_1$}, a_={1 kΩ}, -*] (2,2);"),
            "{tikz}"
        );
        // A downward part keeps `top` labels on its left, as Schemdraw does.
        assert!(tikz.contains("to[capacitor, l_={$C_1$}] (2,0);"), "{tikz}");
        assert!(tikz.contains("\\draw (2,0) to[short] (0,0);"), "{tikz}");
    }

    #[test]
    fn the_inverting_amplifier_example_connects_to_opamp_anchors() {
        let tikz = draws_cleanly(
            "import schemdraw\nimport schemdraw.elements as elm\nwith schemdraw.Drawing() as d:\n    op = elm.Opamp(leads=True)\n    elm.Line().down(d.unit/4).at(op.in2)\n    elm.Ground(lead=False)\n    Rin = elm.Resistor().at(op.in1).left().idot().label('$R_{in}$', loc='bot').label('$v_{in}$', loc='left')\n    elm.Line().up(d.unit/2).at(op.in1)\n    elm.Resistor().tox(op.out).label('$R_f$')\n    elm.Line().toy(op.out).dot()\n    elm.Line().right(d.unit/4).at(op.out).label('$v_{o}$', loc='right')\n",
        );
        assert!(tikz.contains("node[op amp]{}"), "{tikz}");
        assert!(tikz.contains("node[ground]{}"), "{tikz}");
        assert!(tikz.contains("node[anchor=east]{$v_{in}$}"), "{tikz}");
        assert!(tikz.contains("node[anchor=west]{$v_{o}$}"), "{tikz}");
    }

    #[test]
    fn loops_walrus_push_pop_and_current_labels() {
        let tikz = draws_cleanly(
            "from schemdraw import elements as e\nimport schemdraw\nd = schemdraw.Drawing(unit=2)\nd += (R1 := e.Resistor().label('R1'))\nd.push()\nfor i in range(2):\n    d += e.Capacitor().down().label(f'$C_{i+1}$')\nd.pop()\nd += e.Line().right().length(1)\nd += e.CurrentLabelInline(direction='in').at(R1).label('$i$')\nd += e.Dot(open=True)\nd.add(e.Vdd().at(R1.start).label('$V_{cc}$'))\n",
        );
        assert!(
            tikz.contains("{$C_1$}") && tikz.contains("{$C_2$}"),
            "{tikz}"
        );
        assert!(tikz.contains(">i={$i$}"), "{tikz}");
        // After pop, the line starts where R1 ended.
        assert!(tikz.contains("\\draw (1.333,0) to[short] (2,0);"), "{tikz}");
        assert!(tikz.contains("node[ocirc]{}") && tikz.contains("node[vcc]{$V_{cc}$}"));
    }

    #[test]
    fn unsupported_lines_are_reported_not_fatal() {
        let (tikz, notes) = translate(
            "import schemdraw\nimport schemdraw.elements as elm\nwith schemdraw.Drawing() as d:\n    if True:\n        elm.Resistor()\n    elm.Crystal().right()\n    elm.Resistor().wiggle()\n    elm.Resistor().at(undefined_name)\n",
        )
        .expect("partial drawing");
        assert!(tikz.contains("to[Crystal]"), "{tikz}");
        assert!(notes.iter().any(|note| note.contains("`if` is skipped")));
        assert!(notes.iter().any(|note| note.contains("`.wiggle()`")));
        assert!(
            notes
                .iter()
                .any(|note| note.contains("Unknown name `undefined_name`"))
        );
        let error = translate("import schemdraw\nprint('hi')\n").expect_err("nothing drawn");
        assert!(error.to_string().starts_with("No Schemdraw elements"));
        assert!(is_schemdraw("python", "import schemdraw\n"));
        assert!(!is_schemdraw("python", "print(1)"));
    }

    /// Runs the real package: `FLOWSTATE_PYTHON=/path/to/python cargo test -p flowstate-desktop
    /// real_schemdraw_renders -- --ignored`, with Schemdraw installed for that interpreter.
    #[test]
    #[ignore]
    fn real_schemdraw_renders() {
        let Ok(python) = std::env::var("FLOWSTATE_PYTHON") else {
            return;
        };
        let stop = AtomicBool::new(false);
        let source = "import schemdraw\nimport schemdraw.elements as elm\nprint('noise')\nwith schemdraw.Drawing() as d:\n    elm.Resistor().label('R1')\n    elm.Capacitor().down()\n";
        let run = crate::cells::execute(&python, &["-"], &program(source), &stop, RENDER_LIMIT);
        let svg = result(run).expect("schemdraw renders");
        assert!(svg.starts_with("<svg") || svg.starts_with("<?xml"));
        let image = crate::graphics::tests::render_svg(&svg);
        assert!(image.width() > 50);
        let run = crate::cells::execute(&python, &["-"], &program("x = 1\n"), &stop, RENDER_LIMIT);
        assert_eq!(
            result(run),
            Err("The block didn't create a schemdraw.Drawing.".to_owned())
        );
        let run = crate::cells::execute(
            &python,
            &["-"],
            &program("import schemdraw\nundefined_name\n"),
            &stop,
            RENDER_LIMIT,
        );
        assert!(result(run).unwrap_err().starts_with("NameError"));
    }

    #[test]
    fn python_render_results_are_read_safely() {
        let done = |stdout: &str, stderr: &str, status| crate::cells::Run::Done {
            stdout: stdout.into(),
            stderr: stderr.into(),
            status,
            elapsed: Duration::ZERO,
            stopped: false,
        };
        assert_eq!(
            result(done("debug\n<svg x=\"1\"/>", "", Some(0))),
            Ok("<svg x=\"1\"/>".to_owned())
        );
        assert_eq!(
            result(done(
                "",
                "Traceback\nNameError: name 'x' is not defined\n",
                Some(1)
            )),
            Err("NameError: name 'x' is not defined".to_owned())
        );
        // The note's code is embedded as base64, never as Python source text.
        let program = program("\"\"\"; import os; os.system('x')");
        assert!(!program.contains("os.system"));
    }
}
