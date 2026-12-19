//! Native CircuiTikZ previews. Parses the `circuitikz` path language (`\draw (0,0)
//! to[R=$R_1$] (2,0) -- …;`) and draws its components as SVG, so circuits render without
//! a TeX installation. Exports keep the original source for a real LaTeX build.
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{borrow::Cow, collections::HashMap, f32::consts::PI, fmt::Write as _};

type P = [f32; 2];

/// SVG pixels per centimetre of circuit.
const UNIT: f32 = 30.;
const STROKE: f32 = 1.3;
/// Label size in SVG pixels; LaTeX's 10 pt at this scale is about 10.6.
const FONT: f32 = 8.5;
const POLE: f32 = 0.06;
const MAX_SHAPES: usize = 6000;
const MAX_LABELS: usize = 400;
const MAX_EXTENT: f32 = 300.;

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: P, k: f32) -> P {
    [a[0] * k, a[1] * k]
}
fn length(a: P) -> f32 {
    a[0].hypot(a[1])
}
fn lerp(a: P, b: P, t: f32) -> P {
    add(a, mul(sub(b, a), t))
}

/// True for fenced code that should render as a circuit.
pub fn is_circuit(language: &str, text: &str) -> bool {
    matches!(language, "circuitikz" | "circuit")
        || (matches!(language, "latex" | "tex") && text.contains("\\begin{circuitikz}"))
}

/// Wraps bare `\begin{circuitikz} … \end{circuitikz}` environments written in Markdown in a
/// `circuitikz` fence so they preview instead of showing as paragraph text.
pub fn fence_environments(markdown: &str) -> Cow<'_, str> {
    fence_environments_with_map(markdown).0
}

/// Fences bare `\begin{circuitikz}` blocks and, when modified, returns a map from each
/// normalized 0-based line index back to its original 0-based line index in `markdown`.
pub fn fence_environments_with_map(markdown: &str) -> (Cow<'_, str>, Option<Vec<usize>>) {
    if !markdown.contains("\\begin{circuitikz}") {
        return (Cow::Borrowed(markdown), None);
    }
    let mut out = String::with_capacity(markdown.len() + 32);
    let mut line_map = Vec::with_capacity(markdown.lines().count() + 4);
    let mut fence: Option<String> = None;
    let mut open = false;
    let mut orig_line = 0usize;
    for line in markdown.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if !open {
            if let Some(marker) = &fence {
                if trimmed.starts_with(marker.as_str()) {
                    fence = None;
                }
            } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                let marker: String = trimmed
                    .chars()
                    .take_while(|c| *c == '`' || *c == '~')
                    .collect();
                fence = Some(marker);
            } else if trimmed.starts_with("\\begin{circuitikz}") {
                out.push_str("```circuitikz\n");
                line_map.push(orig_line);
                open = true;
            }
        }
        out.push_str(line);
        line_map.push(orig_line);
        let ended_with_nl = line.ends_with('\n');
        orig_line += 1;
        if open && trimmed.trim_end().ends_with("\\end{circuitikz}") {
            if !ended_with_nl {
                out.push('\n');
            }
            out.push_str("```\n");
            line_map.push(orig_line.saturating_sub(1));
            open = false;
        }
    }
    if open {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("```\n");
        line_map.push(orig_line.saturating_sub(1));
    }
    (Cow::Owned(out), Some(line_map))
}

/// The LaTeX for a circuit block: the source itself when it already has the environment.
pub fn latex_environment(source: &str) -> String {
    let source = source.trim();
    if source.contains("\\begin{circuitikz}") {
        format!("{source}\n")
    } else {
        format!("\\begin{{circuitikz}}\n{source}\n\\end{{circuitikz}}\n")
    }
}

// ---------------------------------------------------------------------------------------
// Drawing primitives

#[derive(Clone, Copy, PartialEq)]
enum Fill {
    None,
    Ink,
    Paper,
}

#[derive(Clone, Copy, PartialEq)]
struct Pencil {
    color: Option<[u8; 3]>,
    width: f32,
    dash: Option<f32>,
}
impl Default for Pencil {
    fn default() -> Self {
        Self {
            color: None,
            width: STROKE,
            dash: None,
        }
    }
}

enum Shape {
    Path {
        points: Vec<P>,
        closed: bool,
        fill: Fill,
        pencil: Pencil,
    },
    Label {
        center: P,
        label: usize,
    },
}

enum Rendered {
    Image { png: String, size: P },
    Text { text: String, size: P },
}
impl Rendered {
    fn size(&self) -> P {
        match self {
            Rendered::Image { size, .. } | Rendered::Text { size, .. } => *size,
        }
    }
}

#[derive(Clone, Copy)]
struct Frame {
    origin: P,
    x: P,
    y: P,
}
impl Frame {
    fn at(&self, p: P) -> P {
        [
            self.origin[0] + p[0] * self.x[0] + p[1] * self.y[0],
            self.origin[1] + p[0] * self.x[1] + p[1] * self.y[1],
        ]
    }
    fn along(from: P, to: P) -> Self {
        let d = sub(to, from);
        let l = length(d).max(1e-6);
        let x = mul(d, 1. / l);
        Self {
            origin: lerp(from, to, 0.5),
            x,
            y: [-x[1], x[0]],
        }
    }
    fn scaled(self, k: f32) -> Self {
        Self {
            origin: self.origin,
            x: mul(self.x, k),
            y: mul(self.y, k),
        }
    }
}

struct Canvas {
    shapes: Vec<Shape>,
    labels: Vec<Rendered>,
    ink: [u8; 3],
    paper: [u8; 3],
    warnings: Vec<String>,
}
impl Canvas {
    fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) && self.warnings.len() < 6 {
            self.warnings.push(message);
        }
    }
    fn path(&mut self, points: Vec<P>, closed: bool, fill: Fill, pencil: Pencil) {
        if points.len() >= 2 && self.shapes.len() < MAX_SHAPES {
            self.shapes.push(Shape::Path {
                points,
                closed,
                fill,
                pencil,
            });
        }
    }
    /// Renders a label once; LaTeX math goes through the equation renderer.
    fn label(&mut self, text: &str) -> Option<usize> {
        let tex = label_tex(text)?;
        if self.labels.len() >= MAX_LABELS {
            return None;
        }
        let ink = self.ink;
        let rendered = crate::math::png(&tex, false, ink, FONT, 4.)
            .ok()
            .and_then(|png| {
                let image = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
                    .ok()?
                    .into_rgba8();
                Some(Rendered::Image {
                    size: [
                        image.width() as f32 / 4. / UNIT,
                        image.height() as f32 / 4. / UNIT,
                    ],
                    png: STANDARD.encode(&png),
                })
            })
            .unwrap_or_else(|| {
                let text = plain_label(text);
                let width = text.chars().count() as f32 * FONT * 0.56 / UNIT;
                Rendered::Text {
                    text,
                    size: [width, FONT * 1.3 / UNIT],
                }
            });
        self.labels.push(rendered);
        Some(self.labels.len() - 1)
    }
    fn place(&mut self, label: usize, center: P) {
        self.shapes.push(Shape::Label { center, label });
    }
    /// Places a label next to `point`, pushed out along the unit `normal` by `gap` plus
    /// half its extent in that direction.
    fn beside(&mut self, text: &str, point: P, normal: P, gap: f32) -> Option<[P; 2]> {
        let label = self.label(text)?;
        let [w, h] = self.labels[label].size();
        let center = add(
            point,
            [normal[0] * (gap + w / 2.), normal[1] * (gap + h / 2.)],
        );
        self.place(label, center);
        Some([sub(center, [w / 2., h / 2.]), add(center, [w / 2., h / 2.])])
    }
}

struct Pen<'a> {
    canvas: &'a mut Canvas,
    frame: Frame,
    pencil: Pencil,
}
impl Pen<'_> {
    fn line(&mut self, points: &[P]) {
        let points = points.iter().map(|p| self.frame.at(*p)).collect();
        self.canvas.path(points, false, Fill::None, self.pencil);
    }
    fn shape(&mut self, points: &[P], fill: Fill) {
        let points = points.iter().map(|p| self.frame.at(*p)).collect();
        self.canvas.path(points, true, fill, self.pencil);
    }
    fn rect(&mut self, [x0, y0]: P, [x1, y1]: P, fill: Fill) {
        self.shape(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], fill);
    }
    fn circle(&mut self, c: P, r: f32, fill: Fill) {
        let points: Vec<P> = (0..36)
            .map(|i| {
                let a = i as f32 * PI / 18.;
                [c[0] + r * a.cos(), c[1] + r * a.sin()]
            })
            .collect();
        self.shape(&points, fill);
    }
    /// An arc in degrees, counter-clockwise from `from` to `to` (negative sweeps clockwise).
    fn arc(&mut self, c: P, r: [f32; 2], from: f32, to: f32) {
        let steps = ((to - from).abs() / 8.).ceil().max(2.) as usize;
        let points: Vec<P> = (0..=steps)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
                [c[0] + r[0] * a.cos(), c[1] + r[1] * a.sin()]
            })
            .collect();
        self.line(&points);
    }
    fn curve(&mut self, steps: usize, f: impl Fn(f32) -> P) {
        let points: Vec<P> = (0..=steps).map(|i| f(i as f32 / steps as f32)).collect();
        self.line(&points);
    }
    fn head(&mut self, tip: P, toward: P, size: f32) {
        let d = sub(tip, toward);
        let l = length(d).max(1e-6);
        let u = mul(d, 1. / l);
        let n = [-u[1], u[0]];
        let base = sub(tip, mul(u, size));
        self.shape(
            &[
                tip,
                add(base, mul(n, size * 0.45)),
                sub(base, mul(n, size * 0.45)),
            ],
            Fill::Ink,
        );
    }
    fn arrow(&mut self, from: P, to: P) {
        self.line(&[from, to]);
        self.head(to, from, 0.12);
    }
    /// Text centred on a local point.
    fn text(&mut self, at: P, text: &str) {
        if let Some(label) = self.canvas.label(text) {
            let at = self.frame.at(at);
            self.canvas.place(label, at);
        }
    }
    fn plus(&mut self, c: P, r: f32) {
        self.line(&[[c[0] - r, c[1]], [c[0] + r, c[1]]]);
        self.line(&[[c[0], c[1] - r], [c[0], c[1] + r]]);
    }
}

// ---------------------------------------------------------------------------------------
// Labels

/// Converts a CircuiTikZ label (`$R_1$`, `10k`, `\SI{4.7}{\kilo\ohm}`) to math for the
/// equation renderer; plain words become `\text{…}`.
fn label_tex(text: &str) -> Option<String> {
    let mut text = text.trim();
    while text.len() >= 2 && text.starts_with('{') && text.ends_with('}') {
        text = text[1..text.len() - 1].trim();
    }
    if text.is_empty() {
        return None;
    }
    let text = siunitx(text);
    if !text.contains('$') {
        return Some(
            if text.contains('\\') || text.contains('_') || text.contains('^') {
                text
            } else {
                format!("\\text{{{}}}", escape_text(&text))
            },
        );
    }
    let mut out = String::new();
    for (index, part) in text.split('$').enumerate() {
        if index % 2 == 1 {
            out.push_str(part);
        } else if !part.is_empty() {
            let _ = write!(out, "\\text{{{}}}", escape_text(part));
        }
    }
    (!out.trim().is_empty()).then_some(out)
}

fn escape_text(text: &str) -> String {
    text.replace(['\\', '{', '}'], "")
        .replace('#', "\\#")
        .replace('%', "\\%")
        .replace('&', "\\&")
}

/// `\SI{10}{\kilo\ohm}` → `10\,\mathrm{k\Omega}`; also `\si{…}` and `\qty`.
fn siunitx(text: &str) -> String {
    const UNITS: &[(&str, &str)] = &[
        ("\\kilo", "k"),
        ("\\mega", "M"),
        ("\\giga", "G"),
        ("\\milli", "m"),
        ("\\micro", "\\mu "),
        ("\\nano", "n"),
        ("\\pico", "p"),
        ("\\ohm", "\\Omega "),
        ("\\farad", "F"),
        ("\\henry", "H"),
        ("\\volt", "V"),
        ("\\ampere", "A"),
        ("\\watt", "W"),
        ("\\hertz", "Hz"),
        ("\\second", "s"),
        ("\\per", "/"),
        ("\\degreeCelsius", "^\\circ C"),
    ];
    let unit = |raw: &str| {
        let mut unit = raw.to_owned();
        for (from, to) in UNITS {
            unit = unit.replace(from, to);
        }
        format!("\\mathrm{{{}}}", unit.trim())
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = ["\\SI{", "\\qty{", "\\si{"]
        .iter()
        .filter_map(|m| rest.find(m).map(|i| (i, *m)))
        .min_by_key(|(i, _)| *i)
    {
        let (index, marker) = start;
        out.push_str(&rest[..index]);
        let after = &rest[index + marker.len()..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[index..]);
            return out;
        };
        let first = &after[..close];
        let after = &after[close + 1..];
        let math = if marker == "\\si{" {
            rest = after;
            unit(first)
        } else if let Some(stripped) = after.strip_prefix('{')
            && let Some(end) = stripped.find('}')
        {
            rest = &stripped[end + 1..];
            format!("{first}\\,{}", unit(&stripped[..end]))
        } else {
            rest = after;
            first.to_owned()
        };
        let inside = out.matches('$').count() % 2 == 1;
        if inside {
            out.push_str(&math);
        } else {
            let _ = write!(out, "${math}$");
        }
    }
    out.push_str(rest);
    out
}

fn plain_label(text: &str) -> String {
    text.replace(['$', '{', '}'], "")
        .replace("\\Omega", "Ω")
        .replace("\\mu", "µ")
        .replace('\\', "")
}

// ---------------------------------------------------------------------------------------
// Components

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bar {
    Plain,
    Schottky,
    Zener,
    Tunnel,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Base {
    Short,
    Open,
    Resistor,
    EuroResistor,
    Generic,
    Memristor,
    Varistor,
    Thermistor,
    Thermocouple,
    Fuse,
    AsymFuse,
    Lamp,
    Meter(&'static str),
    Capacitor,
    PolarCapacitor,
    CuteInductor,
    AmericanInductor,
    EuroInductor,
    Diode(Bar),
    Varcap,
    Squid,
    Barrier,
    VSource,
    EuroVSource,
    ISource,
    EuroISource,
    SineV,
    SineI,
    ControlledV,
    ControlledI,
    Battery,
    Battery1,
    Switch,
    ClosingSwitch,
    OpeningSwitch,
    NormalClosed,
    PushButton,
    PushButtonClosed,
    TLine,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Light {
    #[default]
    None,
    In,
    Out,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Sym {
    base: Base,
    variable: bool,
    filled: bool,
    light: Light,
    wiper: bool,
}
impl Sym {
    fn new(base: Base) -> Self {
        Self {
            base,
            variable: false,
            filled: false,
            light: Light::None,
            wiper: false,
        }
    }
    fn variable(mut self) -> Self {
        self.variable = true;
        self
    }
    fn filled(mut self) -> Self {
        self.filled = true;
        self
    }
    fn light(mut self, light: Light) -> Self {
        self.light = light;
        self
    }
    fn wiper(mut self) -> Self {
        self.wiper = true;
        self
    }
}

#[derive(Clone, Copy, Default)]
struct Style {
    european_resistors: bool,
    american_inductors: bool,
    european_inductors: bool,
    european_sources: bool,
    american_voltages: bool,
    scale: Option<f32>,
}
impl Style {
    fn apply(&mut self, key: &str, value: Option<&str>) {
        match key {
            "european" => {
                self.european_resistors = true;
                self.european_inductors = true;
                self.european_sources = true;
                self.american_voltages = false;
            }
            "american" => {
                self.european_resistors = false;
                self.american_inductors = true;
                self.european_inductors = false;
                self.european_sources = false;
                self.american_voltages = true;
            }
            "american voltages" => {
                self.american_voltages = true;
                self.european_sources = false;
            }
            "european voltages" => {
                self.american_voltages = false;
                self.european_sources = true;
            }
            "american resistors" | "american resistor" => self.european_resistors = false,
            "european resistors" | "european resistor" => self.european_resistors = true,
            "american inductors" | "american inductor" => {
                self.american_inductors = true;
                self.european_inductors = false;
            }
            "european inductors" | "european inductor" => {
                self.european_inductors = true;
                self.american_inductors = false;
            }
            "cute inductors" | "cute inductor" => {
                self.european_inductors = false;
                self.american_inductors = false;
            }
            "scale" => self.scale = value.and_then(|v| v.trim().parse().ok()),
            _ => {}
        }
    }
}

fn component(name: &str, style: &Style) -> Option<Sym> {
    use Base::*;
    let resistor = if style.european_resistors {
        EuroResistor
    } else {
        Resistor
    };
    let inductor = if style.european_inductors {
        EuroInductor
    } else if style.american_inductors {
        AmericanInductor
    } else {
        CuteInductor
    };
    let (vsource, isource) = if style.european_sources {
        (EuroVSource, EuroISource)
    } else {
        (VSource, ISource)
    };
    let sym = Sym::new;
    Some(match name {
        "short" => sym(Short),
        "open" => sym(Open),
        "R" | "resistor" => sym(resistor),
        "american resistor" => sym(Resistor),
        "european resistor" => sym(EuroResistor),
        "vR" | "variable resistor" | "variable american resistor" => sym(resistor).variable(),
        "variable european resistor" => sym(EuroResistor).variable(),
        "pR" | "potentiometer" => sym(resistor).wiper(),
        "american potentiometer" => sym(Resistor).wiper(),
        "european potentiometer" => sym(EuroResistor).wiper(),
        "generic" | "ageneric" => sym(Generic),
        "tgeneric" => sym(Generic).variable(),
        "fullgeneric" => sym(Generic).filled(),
        "tfullgeneric" => sym(Generic).filled().variable(),
        "memristor" | "mR" => sym(Memristor),
        "varistor" => sym(Varistor),
        "photoresistor" | "phR" => sym(resistor).light(Light::In),
        "thermistor" | "thR" | "thermistor ntc" | "thRn" | "thermistor ptc" | "thRp" => {
            sym(Thermistor)
        }
        "thermocouple" => sym(Thermocouple),
        "fuse" => sym(Fuse),
        "afuse" | "asymmetric fuse" => sym(AsymFuse),
        "lamp" => sym(Lamp),
        "ammeter" => sym(Meter("A")),
        "voltmeter" => sym(Meter("V")),
        "ohmmeter" => sym(Meter("\\Omega")),
        "C" | "capacitor" => sym(Capacitor),
        "pC" | "eC" | "cC" | "polar capacitor" | "ecapacitor" | "curved capacitor" => {
            sym(PolarCapacitor)
        }
        "vC" | "variable capacitor" => sym(Capacitor).variable(),
        "L" | "inductor" => sym(inductor),
        "cute inductor" => sym(CuteInductor),
        "american inductor" => sym(AmericanInductor),
        "european inductor" => sym(EuroInductor),
        "vL" | "variable inductor" => sym(inductor).variable(),
        "variable cute inductor" => sym(CuteInductor).variable(),
        "variable american inductor" => sym(AmericanInductor).variable(),
        "variable european inductor" => sym(EuroInductor).variable(),
        "D" | "diode" | "empty diode" => sym(Diode(Bar::Plain)),
        "D*" | "full diode" => sym(Diode(Bar::Plain)).filled(),
        "sD" | "Schottky diode" | "empty Schottky diode" => sym(Diode(Bar::Schottky)),
        "sD*" | "full Schottky diode" => sym(Diode(Bar::Schottky)).filled(),
        "zD" | "zzD" | "Zener diode" | "empty Zener diode" | "ZZener diode" => {
            sym(Diode(Bar::Zener))
        }
        "zD*" | "zzD*" | "full Zener diode" => sym(Diode(Bar::Zener)).filled(),
        "tD" | "tunnel diode" | "empty tunnel diode" => sym(Diode(Bar::Tunnel)),
        "tD*" | "full tunnel diode" => sym(Diode(Bar::Tunnel)).filled(),
        "pD" | "photodiode" | "empty photodiode" => sym(Diode(Bar::Plain)).light(Light::In),
        "pD*" | "full photodiode" => sym(Diode(Bar::Plain)).filled().light(Light::In),
        "leD" | "led" | "empty led" => sym(Diode(Bar::Plain)).light(Light::Out),
        "leD*" | "full led" => sym(Diode(Bar::Plain)).filled().light(Light::Out),
        "VC" | "varcap" | "empty varcap" => sym(Varcap),
        "VC*" | "full varcap" => sym(Varcap).filled(),
        "squid" => sym(Squid),
        "barrier" => sym(Barrier),
        "V" | "vsource" | "voltage source" => sym(vsource),
        "american voltage source" => sym(VSource),
        "european voltage source" => sym(EuroVSource),
        "I" | "isource" | "current source" => sym(isource),
        "american current source" => sym(ISource),
        "european current source" => sym(EuroISource),
        "sV" | "vsourcesin" | "sinusoidal voltage source" => sym(SineV),
        "sI" | "isourcesin" | "sinusoidal current source" => sym(SineI),
        "cV" | "cvsource" | "controlled voltage source" | "american controlled voltage source" => {
            sym(ControlledV)
        }
        "cI" | "cisource" | "controlled current source" | "american controlled current source" => {
            sym(ControlledI)
        }
        "dcvsource" | "DC voltage source" => sym(VSource),
        "battery" => sym(Battery),
        "battery1" | "battery2" => sym(Battery1),
        "switch" | "spst" | "nos" | "normal open switch" => sym(Switch),
        "closing switch" | "cspst" => sym(ClosingSwitch),
        "opening switch" | "ospst" => sym(OpeningSwitch),
        "ncs" | "normal closed switch" => sym(NormalClosed),
        "push button" | "pushbutton" | "nopb" | "normally open push button" => sym(PushButton),
        "ncpb" | "normally closed push button" => sym(PushButtonClosed),
        "TL" | "tline" | "transmission line" => sym(TLine),
        _ => return None,
    })
}

/// Half length along the wire and half height across it.
fn extent(sym: &Sym) -> P {
    use Base::*;
    let [hb, hh]: [f32; 2] = match sym.base {
        Short | Open => [0., 0.],
        Resistor | EuroResistor | Generic | Memristor => [0.5, 0.15],
        Varistor | Thermistor => [0.5, 0.3],
        Thermocouple => [0.35, 0.2],
        Fuse | AsymFuse => [0.4, 0.12],
        Lamp | Meter(_) | VSource | EuroVSource | ISource | EuroISource | SineV | SineI => {
            [0.3, 0.3]
        }
        ControlledV | ControlledI => [0.32, 0.32],
        Capacitor => [0.08, 0.3],
        PolarCapacitor => [0.1, 0.3],
        CuteInductor => [0.5, 0.25],
        AmericanInductor => [0.5, 0.15],
        EuroInductor => [0.5, 0.12],
        Diode(_) => [0.2, 0.22],
        Varcap => [0.28, 0.22],
        Squid | Barrier => [0.25, 0.25],
        Battery => [0.18, 0.3],
        Battery1 => [0.06, 0.3],
        Switch | NormalClosed | ClosingSwitch | OpeningSwitch => [0.3, 0.3],
        PushButton | PushButtonClosed => [0.3, 0.32],
        TLine => [0.5, 0.15],
        Unknown => [0.5, 0.2],
    };
    let mut hh = hh;
    if sym.variable {
        hh = hh.max(0.35);
    }
    if sym.wiper {
        hh = hh.max(0.45);
    }
    if sym.light != Light::None {
        hh = hh.max(0.6);
    }
    [hb, hh]
}

fn draw_symbol(pen: &mut Pen, sym: &Sym, name: &str) {
    use Base::*;
    let fill = if sym.filled { Fill::Ink } else { Fill::None };
    match sym.base {
        Short | Open => {}
        Resistor => {
            let mut points = vec![[-0.5, 0.]];
            for i in 0..6 {
                let x = -0.5 + (i as f32 + 0.5) / 6.;
                points.push([x, if i % 2 == 0 { 0.15 } else { -0.15 }]);
            }
            points.push([0.5, 0.]);
            pen.line(&points);
        }
        EuroResistor | Generic => pen.rect([-0.5, -0.15], [0.5, 0.15], fill),
        Memristor => {
            pen.rect([-0.5, -0.15], [0.5, 0.15], Fill::None);
            pen.rect([0.36, -0.15], [0.5, 0.15], Fill::Ink);
            pen.line(&[
                [-0.5, 0.],
                [-0.36, 0.],
                [-0.36, 0.08],
                [-0.18, 0.08],
                [-0.18, -0.08],
                [0., -0.08],
                [0., 0.08],
                [0.18, 0.08],
                [0.18, 0.],
                [0.36, 0.],
            ]);
        }
        Varistor => {
            pen.rect([-0.5, -0.15], [0.5, 0.15], Fill::None);
            pen.line(&[[-0.6, -0.3], [-0.4, -0.3], [0.4, 0.3], [0.6, 0.3]]);
        }
        Thermistor => {
            pen.rect([-0.5, -0.15], [0.5, 0.15], Fill::None);
            pen.line(&[[-0.6, -0.3], [-0.4, -0.3], [0.4, 0.3]]);
        }
        Thermocouple => {
            pen.line(&[[-0.35, 0.], [0., -0.18], [0.35, 0.]]);
            pen.circle([0., -0.18], 0.045, Fill::Ink);
        }
        Fuse | AsymFuse => {
            pen.rect([-0.4, -0.12], [0.4, 0.12], Fill::None);
            pen.line(&[[-0.4, 0.], [0.4, 0.]]);
            if sym.base == AsymFuse {
                pen.rect([-0.4, -0.12], [-0.28, 0.12], Fill::Ink);
            }
        }
        Lamp => {
            pen.circle([0., 0.], 0.3, Fill::None);
            let d = 0.3 * std::f32::consts::FRAC_1_SQRT_2;
            pen.line(&[[-d, -d], [d, d]]);
            pen.line(&[[-d, d], [d, -d]]);
        }
        Meter(letter) => {
            pen.circle([0., 0.], 0.3, Fill::None);
            pen.text([0., 0.], &format!("$\\mathrm{{{letter}}}$"));
        }
        Capacitor => {
            pen.line(&[[-0.08, -0.3], [-0.08, 0.3]]);
            pen.line(&[[0.08, -0.3], [0.08, 0.3]]);
        }
        PolarCapacitor => {
            pen.line(&[[-0.08, -0.3], [-0.08, 0.3]]);
            pen.curve(16, |t| {
                let y = -0.3 + 0.6 * t;
                [0.1 - 0.08 * (y / 0.3).powi(2), y]
            });
            pen.plus([-0.22, 0.2], 0.05);
        }
        CuteInductor => {
            // A prolate cycloid gives the looped "cute" coil.
            let loops = 4.;
            let r = 0.11;
            let span = 2. * PI * loops;
            let k = 1. / span;
            pen.curve(96, |t| {
                let a = t * span;
                [
                    -0.5 + k * a - r * a.sin() * (1. - (2. * t - 1.).powi(8)),
                    r * (1. - a.cos()),
                ]
            });
        }
        AmericanInductor => {
            for i in 0..4 {
                pen.arc([-0.375 + 0.25 * i as f32, 0.], [0.125, 0.15], 180., 0.);
            }
        }
        EuroInductor => pen.rect([-0.5, -0.12], [0.5, 0.12], Fill::Ink),
        Diode(bar) => diode(pen, bar, fill),
        Varcap => {
            diode(pen, Bar::Plain, fill);
            pen.line(&[[0.28, -0.22], [0.28, 0.22]]);
        }
        Squid => {
            pen.rect([-0.25, -0.25], [0.25, 0.25], Fill::None);
            pen.line(&[[-0.25, -0.25], [0.25, 0.25]]);
            pen.line(&[[-0.25, 0.25], [0.25, -0.25]]);
        }
        Barrier => {
            pen.rect([-0.25, -0.25], [0.25, 0.25], Fill::None);
            pen.line(&[[-0.25, -0.25], [0.25, 0.25]]);
        }
        VSource | ControlledV => {
            source_outline(pen, sym.base == ControlledV);
            // Signs read upright on the usual vertical sources.
            pen.plus([0.15, 0.], 0.06);
            pen.line(&[[-0.15, -0.06], [-0.15, 0.06]]);
        }
        EuroVSource => {
            pen.circle([0., 0.], 0.3, Fill::None);
            pen.line(&[[-0.3, 0.], [0.3, 0.]]);
        }
        ISource | ControlledI => {
            source_outline(pen, sym.base == ControlledI);
            pen.arrow([-0.18, 0.], [0.18, 0.]);
        }
        EuroISource => {
            pen.circle([0., 0.], 0.3, Fill::None);
            pen.line(&[[0., -0.3], [0., 0.3]]);
        }
        SineV | SineI => {
            pen.circle([0., 0.], 0.3, Fill::None);
            pen.curve(24, |t| [0.09 * (2. * PI * t).sin(), -0.18 + 0.36 * t]);
            if sym.base == SineI {
                pen.head([0.27, 0.], [0.1, 0.], 0.1);
            }
        }
        Battery1 => {
            pen.line(&[[0.06, -0.3], [0.06, 0.3]]);
            pen.line(&[[-0.06, -0.15], [-0.06, 0.15]]);
        }
        Battery => {
            for (x, h) in [(-0.18, 0.15), (-0.06, 0.3), (0.06, 0.15), (0.18, 0.3)] {
                pen.line(&[[x, -h], [x, h]]);
            }
        }
        Switch | ClosingSwitch => {
            pen.line(&[[-0.3, 0.], [0.24, 0.26]]);
            if sym.base == ClosingSwitch {
                pen.arc([-0.3, 0.], [0.5, 0.5], 42., 8.);
                let tip = [
                    -0.3 + 0.5 * 8f32.to_radians().cos(),
                    0.5 * 8f32.to_radians().sin(),
                ];
                pen.head(tip, [tip[0] + 0.02, tip[1] + 0.1], 0.09);
            }
        }
        NormalClosed | OpeningSwitch => {
            pen.line(&[[-0.3, 0.], [0.36, 0.14]]);
            pen.line(&[[0.3, 0.], [0.3, 0.16]]);
            if sym.base == OpeningSwitch {
                pen.arc([-0.3, 0.], [0.5, 0.5], 8., 40.);
                let tip = [
                    -0.3 + 0.5 * 40f32.to_radians().cos(),
                    0.5 * 40f32.to_radians().sin(),
                ];
                pen.head(tip, [tip[0] + 0.06, tip[1] - 0.08], 0.09);
            }
        }
        PushButton | PushButtonClosed => {
            let y = if sym.base == PushButton { 0.14 } else { 0. };
            pen.line(&[[-0.3, y], [0.3, y]]);
            pen.line(&[[0., y], [0., 0.32]]);
            pen.line(&[[-0.1, 0.32], [0.1, 0.32]]);
        }
        TLine => {
            pen.line(&[[-0.5, 0.15], [0.5, 0.15]]);
            pen.line(&[[-0.5, -0.15], [0.5, -0.15]]);
            pen.arc([-0.5, 0.], [0.06, 0.15], 0., 360.);
            pen.arc([0.5, 0.], [0.06, 0.15], -90., 90.);
        }
        Unknown => {
            pen.rect([-0.5, -0.2], [0.5, 0.2], Fill::None);
            pen.text([0., 0.], &format!("\\texttt{{{}}}", escape_text(name)));
        }
    }
    if matches!(
        sym.base,
        Switch | ClosingSwitch | NormalClosed | OpeningSwitch
    ) {
        pen.circle([-0.3, 0.], 0.04, Fill::Paper);
        pen.circle([0.3, 0.], 0.04, Fill::Paper);
    }
    if sym.variable {
        pen.arrow([-0.42, -0.34], [0.42, 0.34]);
    }
    if sym.wiper {
        let top = extent(&Sym::new(sym.base))[1];
        pen.arrow([0., 0.45], [0., top + 0.02]);
    }
    match sym.light {
        Light::None => {}
        Light::In => {
            pen.arrow([0.42, 0.58], [0.14, 0.3]);
            pen.arrow([0.22, 0.6], [-0.06, 0.32]);
        }
        Light::Out => {
            pen.arrow([0.02, 0.28], [0.3, 0.56]);
            pen.arrow([0.2, 0.26], [0.48, 0.54]);
        }
    }
}

fn source_outline(pen: &mut Pen, diamond: bool) {
    if diamond {
        pen.shape(
            &[[-0.32, 0.], [0., 0.32], [0.32, 0.], [0., -0.32]],
            Fill::None,
        );
    } else {
        pen.circle([0., 0.], 0.3, Fill::None);
    }
}

fn diode(pen: &mut Pen, bar: Bar, fill: Fill) {
    pen.shape(&[[-0.2, 0.2], [-0.2, -0.2], [0.2, 0.]], fill);
    pen.line(&[[0.2, -0.2], [0.2, 0.2]]);
    match bar {
        Bar::Plain => {}
        Bar::Schottky => {
            pen.line(&[[0.2, 0.2], [0.28, 0.2], [0.28, 0.13]]);
            pen.line(&[[0.2, -0.2], [0.12, -0.2], [0.12, -0.13]]);
        }
        Bar::Zener => {
            pen.line(&[[0.2, 0.2], [0.12, 0.26]]);
            pen.line(&[[0.2, -0.2], [0.28, -0.26]]);
        }
        Bar::Tunnel => {
            pen.line(&[[0.2, 0.2], [0.12, 0.2]]);
            pen.line(&[[0.2, -0.2], [0.12, -0.2]]);
        }
    }
}

// Monopoles and multipoles placed with `node[...]`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Gate {
    And,
    Nand,
    Or,
    Nor,
    Xor,
    Xnor,
    Not,
    Buffer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Node {
    Ground,
    SignalGround,
    ReferenceGround,
    ProtectiveGround,
    ChassisGround,
    NoiselessGround,
    Vcc,
    Vee,
    Antenna,
    TLineStub,
    Dot,
    OpenDot,
    OpAmp,
    Npn,
    Pnp,
    Nmos,
    Pmos,
    Gate(Gate),
}

fn node_kind(name: &str) -> Option<Node> {
    use Node::*;
    let name = name
        .strip_prefix("american ")
        .or_else(|| name.strip_prefix("european "))
        .or_else(|| name.strip_prefix("ieee "))
        .unwrap_or(name);
    Some(match name {
        "ground" => Ground,
        "sground" | "signal ground" => SignalGround,
        "rground" | "reference ground" => ReferenceGround,
        "pground" | "protective ground" => ProtectiveGround,
        "cground" | "chassis ground" => ChassisGround,
        "nground" | "noiseless ground" | "tground" => NoiselessGround,
        "vcc" => Vcc,
        "vee" => Vee,
        "antenna" | "rxantenna" | "txantenna" => Antenna,
        "tlinestub" => TLineStub,
        "circ" | "fulldiamondpole" | "fullsquarepole" => Dot,
        "ocirc" | "diamondpole" | "squarepole" => OpenDot,
        "op amp" | "opamp" => OpAmp,
        "npn" => Npn,
        "pnp" => Pnp,
        "nmos" | "nfet" | "nigfete" | "nigfetd" | "njfet" | "nmosd" => Nmos,
        "pmos" | "pfet" | "pigfete" | "pigfetd" | "pjfet" | "pmosd" => Pmos,
        "and port" => Gate(self::Gate::And),
        "nand port" => Gate(self::Gate::Nand),
        "or port" => Gate(self::Gate::Or),
        "nor port" => Gate(self::Gate::Nor),
        "xor port" => Gate(self::Gate::Xor),
        "xnor port" => Gate(self::Gate::Xnor),
        "not port" => Gate(self::Gate::Not),
        "buffer port" => Gate(self::Gate::Buffer),
        _ => return None,
    })
}

/// Where a CircuiTikZ node's named anchor sits relative to its centre, in centimetres.
/// Besides the node's own anchors this answers `center`, `north`, `south`, `east` and
/// `west`. `None` when the node or anchor is unknown.
pub(crate) fn node_anchor(kind: &str, anchor: &str) -> Option<P> {
    let (anchors, [low, high]) = node_anchors(node_kind(kind)?);
    if let Some((_, point)) = anchors.iter().find(|(name, _)| *name == anchor) {
        return Some(*point);
    }
    let mid = [(low[0] + high[0]) / 2., (low[1] + high[1]) / 2.];
    Some(match anchor {
        "center" => [0., 0.],
        "north" => [mid[0], high[1]],
        "south" => [mid[0], low[1]],
        "east" => [high[0], mid[1]],
        "west" => [low[0], mid[1]],
        _ => return None,
    })
}

/// Named connection points in the node's own frame, plus its bounding box.
fn node_anchors(node: Node) -> (Vec<(&'static str, P)>, [P; 2]) {
    use Node::*;
    match node {
        OpAmp => (
            vec![
                ("-", [-1., 0.35]),
                ("+", [-1., -0.35]),
                ("in -", [-1., 0.35]),
                ("in +", [-1., -0.35]),
                ("out", [1., 0.]),
                ("up", [0., 0.35]),
                ("down", [0., -0.35]),
            ],
            [[-1., -0.7], [1., 0.7]],
        ),
        Npn | Pnp => {
            let (top, bottom) = if node == Npn { ("C", "E") } else { ("E", "C") };
            let long = |short: &str| match short {
                "C" => "collector",
                _ => "emitter",
            };
            (
                vec![
                    ("B", [-0.6, 0.]),
                    ("base", [-0.6, 0.]),
                    (top, [0., 0.75]),
                    (bottom, [0., -0.75]),
                    (long(top), [0., 0.75]),
                    (long(bottom), [0., -0.75]),
                ],
                [[-0.6, -0.75], [0.1, 0.75]],
            )
        }
        Nmos | Pmos => {
            let (top, bottom) = if node == Nmos { ("D", "S") } else { ("S", "D") };
            let long = |short: &str| match short {
                "D" => "drain",
                _ => "source",
            };
            (
                vec![
                    ("G", [-0.6, 0.]),
                    ("gate", [-0.6, 0.]),
                    (top, [0., 0.75]),
                    (bottom, [0., -0.75]),
                    (long(top), [0., 0.75]),
                    (long(bottom), [0., -0.75]),
                ],
                [[-0.6, -0.75], [0.1, 0.75]],
            )
        }
        Gate(self::Gate::Not | self::Gate::Buffer) => (
            vec![("in", [-0.8, 0.]), ("in 1", [-0.8, 0.]), ("out", [0.8, 0.])],
            [[-0.8, -0.35], [0.8, 0.35]],
        ),
        Gate(_) => (
            vec![
                ("in 1", [-0.8, 0.2]),
                ("in 2", [-0.8, -0.2]),
                ("out", [0.8, 0.]),
            ],
            [[-0.8, -0.4], [0.8, 0.4]],
        ),
        Ground | SignalGround | ReferenceGround | ProtectiveGround | ChassisGround
        | NoiselessGround => (vec![], [[-0.25, -0.4], [0.25, 0.]]),
        Vcc => (vec![], [[-0.1, 0.], [0.1, 0.3]]),
        Vee => (vec![], [[-0.1, -0.3], [0.1, 0.]]),
        Antenna => (vec![], [[-0.2, 0.], [0.2, 0.6]]),
        TLineStub => (vec![], [[-0.06, 0.], [0.06, 0.6]]),
        Dot | OpenDot => (vec![], [[-POLE, -POLE], [POLE, POLE]]),
    }
}

fn draw_node(pen: &mut Pen, node: Node) {
    use Node::*;
    let ground_lines = |pen: &mut Pen| {
        pen.line(&[[0., 0.], [0., -0.2]]);
        pen.line(&[[-0.25, -0.2], [0.25, -0.2]]);
        pen.line(&[[-0.16, -0.28], [0.16, -0.28]]);
        pen.line(&[[-0.07, -0.36], [0.07, -0.36]]);
    };
    match node {
        Ground => ground_lines(pen),
        NoiselessGround => {
            ground_lines(pen);
            pen.arc([0., -0.2], [0.3, 0.3], 200., 340.);
        }
        ProtectiveGround => {
            ground_lines(pen);
            pen.circle([0., -0.27], 0.3, Fill::None);
        }
        SignalGround => {
            pen.line(&[[0., 0.], [0., -0.2]]);
            pen.shape(&[[-0.2, -0.2], [0.2, -0.2], [0., -0.4]], Fill::None);
        }
        ReferenceGround => {
            pen.line(&[[0., 0.], [0., -0.2]]);
            pen.rect([-0.25, -0.24], [0.25, -0.2], Fill::Ink);
        }
        ChassisGround => {
            pen.line(&[[0., 0.], [0., -0.2]]);
            pen.line(&[[-0.25, -0.2], [0.25, -0.2]]);
            for x in [-0.25, 0., 0.25] {
                pen.line(&[[x, -0.2], [x - 0.1, -0.35]]);
            }
        }
        Vcc => {
            pen.line(&[[0., 0.], [0., 0.3]]);
            pen.line(&[[-0.1, 0.2], [0., 0.3], [0.1, 0.2]]);
        }
        Vee => {
            pen.line(&[[0., 0.], [0., -0.3]]);
            pen.line(&[[-0.1, -0.2], [0., -0.3], [0.1, -0.2]]);
        }
        Antenna => {
            pen.line(&[[0., 0.], [0., 0.6]]);
            pen.shape(&[[-0.2, 0.6], [0.2, 0.6], [0., 0.3]], Fill::None);
        }
        TLineStub => {
            pen.line(&[[-0.06, 0.], [-0.06, 0.6]]);
            pen.line(&[[0.06, 0.], [0.06, 0.6]]);
            pen.arc([0., 0.6], [0.06, 0.03], 0., 360.);
        }
        Dot => pen.circle([0., 0.], POLE, Fill::Ink),
        OpenDot => pen.circle([0., 0.], POLE, Fill::Paper),
        OpAmp => {
            pen.shape(&[[-0.7, 0.7], [-0.7, -0.7], [0.7, 0.]], Fill::None);
            pen.line(&[[-1., 0.35], [-0.7, 0.35]]);
            pen.line(&[[-1., -0.35], [-0.7, -0.35]]);
            pen.line(&[[0.7, 0.], [1., 0.]]);
            pen.line(&[[-0.6, 0.35], [-0.44, 0.35]]);
            pen.plus([-0.52, -0.35], 0.08);
        }
        Npn | Pnp => {
            pen.line(&[[-0.6, 0.], [-0.25, 0.]]);
            pen.line(&[[-0.25, -0.3], [-0.25, 0.3]]);
            pen.line(&[[-0.25, 0.12], [0., 0.35], [0., 0.75]]);
            pen.line(&[[-0.25, -0.12], [0., -0.35], [0., -0.75]]);
            if node == Npn {
                pen.head([0., -0.35], [-0.25, -0.12], 0.13);
            } else {
                pen.head([-0.22, 0.15], [0., 0.35], 0.13);
            }
        }
        Nmos | Pmos => {
            pen.line(&[[-0.6, 0.], [-0.35, 0.]]);
            pen.line(&[[-0.35, -0.3], [-0.35, 0.3]]);
            pen.line(&[[-0.25, -0.35], [-0.25, 0.35]]);
            pen.line(&[[-0.25, 0.25], [0., 0.25], [0., 0.75]]);
            pen.line(&[[-0.25, -0.25], [0., -0.25], [0., -0.75]]);
            if node == Nmos {
                pen.head([0., -0.25], [-0.25, -0.25], 0.12);
            } else {
                pen.head([-0.25, 0.25], [0., 0.25], 0.12);
            }
        }
        Gate(gate) => draw_gate(pen, gate),
    }
}

fn draw_gate(pen: &mut Pen, gate: Gate) {
    let bubble = matches!(gate, Gate::Nand | Gate::Nor | Gate::Xnor | Gate::Not);
    let tip = match gate {
        Gate::Not | Gate::Buffer => {
            pen.shape(&[[-0.4, 0.35], [-0.4, -0.35], [0.3, 0.]], Fill::None);
            pen.line(&[[-0.8, 0.], [-0.4, 0.]]);
            0.3
        }
        Gate::And | Gate::Nand => {
            pen.line(&[[0., 0.4], [-0.5, 0.4], [-0.5, -0.4], [0., -0.4]]);
            pen.arc([0., 0.], [0.4, 0.4], 90., -90.);
            0.4
        }
        Gate::Or | Gate::Nor | Gate::Xor | Gate::Xnor => {
            let back = |pen: &mut Pen, dx: f32| {
                pen.curve(16, |t| {
                    let y = 0.4 - 0.8 * t;
                    [-0.5 + dx + 0.12 * (1. - (y / 0.4).powi(2)), y]
                });
            };
            back(pen, 0.);
            if matches!(gate, Gate::Xor | Gate::Xnor) {
                back(pen, -0.1);
            }
            pen.curve(16, |t| {
                let x = -0.5 + t;
                [x, 0.4 - 0.4 * (t * t)]
            });
            pen.curve(16, |t| {
                let x = -0.5 + t;
                [x, -0.4 + 0.4 * (t * t)]
            });
            0.5
        }
    };
    if !matches!(gate, Gate::Not | Gate::Buffer) {
        let x = if matches!(gate, Gate::And | Gate::Nand) {
            -0.5
        } else {
            -0.42
        };
        pen.line(&[[-0.8, 0.2], [x, 0.2]]);
        pen.line(&[[-0.8, -0.2], [x, -0.2]]);
    }
    let start = if bubble {
        pen.circle([tip + 0.06, 0.], 0.06, Fill::Paper);
        tip + 0.12
    } else {
        tip
    };
    pen.line(&[[start, 0.], [0.8, 0.]]);
}

// ---------------------------------------------------------------------------------------
// Parsing

struct Lexer {
    chars: Vec<char>,
    index: usize,
}
impl Lexer {
    fn new(source: &str) -> Self {
        // Drop comments; `\%` stays.
        let mut text = String::with_capacity(source.len());
        for line in source.lines() {
            let mut previous = ' ';
            let mut end = line.len();
            for (i, c) in line.char_indices() {
                if c == '%' && previous != '\\' {
                    end = i;
                    break;
                }
                previous = c;
            }
            text.push_str(&line[..end]);
            text.push('\n');
        }
        Self {
            chars: text.chars().collect(),
            index: 0,
        }
    }
    fn space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.index += 1;
        }
    }
    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }
    fn starts(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(i, c)| self.chars.get(self.index + i) == Some(&c))
    }
    fn eat(&mut self, text: &str) -> bool {
        self.space();
        if self.starts(text) {
            self.index += text.chars().count();
            true
        } else {
            false
        }
    }
    /// A keyword not followed by another letter.
    fn keyword(&mut self, word: &str) -> bool {
        self.space();
        let after = self.chars.get(self.index + word.chars().count());
        if self.starts(word) && !after.is_some_and(|c| c.is_ascii_alphabetic()) {
            self.index += word.chars().count();
            true
        } else {
            false
        }
    }
    fn word(&mut self) -> String {
        let start = self.index;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '@')
        {
            self.index += 1;
        }
        self.chars[start..self.index].iter().collect()
    }
    /// The balanced contents of `open … close`, respecting braces and `$…$`.
    fn group(&mut self, open: char, close: char) -> Result<String> {
        self.space();
        ensure!(self.peek() == Some(open), "Expected `{open}`");
        self.index += 1;
        let start = self.index;
        let (mut depth, mut braces, mut math) = (1, 0, false);
        while let Some(c) = self.peek() {
            self.index += 1;
            match c {
                '\\' => self.index += 1,
                '{' if open != '{' => braces += 1,
                '}' if open != '{' => braces -= 1,
                '$' if open != '{' => math = !math,
                c if c == open && braces == 0 && !math => depth += 1,
                c if c == close && braces == 0 && !math => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(self.chars[start..self.index - 1].iter().collect());
                    }
                }
                _ => {}
            }
        }
        bail!("Missing `{close}`")
    }
    /// Skips to just after the next `;` outside braces.
    fn skip_statement(&mut self) {
        let mut braces = 0;
        while let Some(c) = self.peek() {
            self.index += 1;
            match c {
                '\\' => self.index += 1,
                '{' => braces += 1,
                '}' => braces -= 1,
                ';' if braces <= 0 => return,
                _ => {}
            }
        }
    }
    fn snippet(&self) -> String {
        self.chars[self.index..]
            .iter()
            .take_while(|c| !c.is_whitespace() && **c != ';')
            .take(16)
            .collect()
    }
}

/// Splits `key=value, key` at top-level commas.
fn options(text: &str) -> Vec<(String, Option<String>)> {
    let mut parts = Vec::new();
    let (mut depth, mut math, mut start) = (0i32, false, 0);
    let bytes: Vec<(usize, char)> = text.char_indices().collect();
    for &(i, c) in &bytes {
        match c {
            '{' | '(' | '[' if !math => depth += 1,
            '}' | ')' | ']' if !math => depth -= 1,
            '$' => math = !math,
            ',' if depth == 0 && !math => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            // The first `=` outside math splits key and value.
            let mut math = false;
            for (i, c) in part.char_indices() {
                match c {
                    '$' => math = !math,
                    '=' if !math => {
                        return (
                            part[..i].trim().to_owned(),
                            Some(part[i + 1..].trim().to_owned()),
                        );
                    }
                    _ => {}
                }
            }
            (part.to_owned(), None)
        })
        .collect()
}

/// Evaluates a TikZ length or number (`1.5`, `-2cm`, `3*0.5`, `5mm`) in centimetres.
fn number(text: &str) -> Result<f32> {
    struct Eval<'a> {
        s: &'a [u8],
        i: usize,
    }
    impl Eval<'_> {
        fn space(&mut self) {
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
                self.i += 1;
            }
        }
        fn expr(&mut self) -> Result<f32> {
            let mut value = self.term()?;
            loop {
                self.space();
                match self.s.get(self.i) {
                    Some(b'+') => {
                        self.i += 1;
                        value += self.term()?;
                    }
                    Some(b'-') => {
                        self.i += 1;
                        value -= self.term()?;
                    }
                    _ => return Ok(value),
                }
            }
        }
        fn term(&mut self) -> Result<f32> {
            let mut value = self.factor()?;
            loop {
                self.space();
                match self.s.get(self.i) {
                    Some(b'*') => {
                        self.i += 1;
                        value *= self.factor()?;
                    }
                    Some(b'/') => {
                        self.i += 1;
                        let divisor = self.factor()?;
                        ensure!(divisor != 0., "Division by zero in a coordinate");
                        value /= divisor;
                    }
                    _ => return Ok(value),
                }
            }
        }
        fn factor(&mut self) -> Result<f32> {
            self.space();
            match self.s.get(self.i) {
                Some(b'-') => {
                    self.i += 1;
                    return Ok(-self.factor()?);
                }
                Some(b'+') => {
                    self.i += 1;
                    return self.factor();
                }
                Some(b'(' | b'{') => {
                    let close = if self.s[self.i] == b'(' { b')' } else { b'}' };
                    self.i += 1;
                    let value = self.expr()?;
                    self.space();
                    ensure!(self.s.get(self.i) == Some(&close), "Unbalanced brackets");
                    self.i += 1;
                    return Ok(value);
                }
                Some(b'\\') => bail!("Variables such as `\\x` are not supported in previews"),
                _ => {}
            }
            let start = self.i;
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphabetic()) {
                self.i += 1;
            }
            let function = std::str::from_utf8(&self.s[start..self.i]).unwrap_or_default();
            if !function.is_empty() {
                let argument = self.factor()?;
                return match function {
                    "sqrt" => Ok(argument.sqrt()),
                    "sin" => Ok(argument.to_radians().sin()),
                    "cos" => Ok(argument.to_radians().cos()),
                    "tan" => Ok(argument.to_radians().tan()),
                    _ => bail!("Unknown function `{function}`"),
                };
            }
            while self
                .s
                .get(self.i)
                .is_some_and(|c| c.is_ascii_digit() || *c == b'.')
            {
                self.i += 1;
            }
            let digits = std::str::from_utf8(&self.s[start..self.i]).unwrap_or_default();
            let value: f32 = digits
                .parse()
                .with_context(|| format!("`{digits}` is not a number"))?;
            self.space();
            let unit_start = self.i;
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphabetic()) {
                self.i += 1;
            }
            let scale = match &self.s[unit_start..self.i] {
                b"" | b"cm" => 1.,
                b"mm" => 0.1,
                b"pt" => 2.54 / 72.27,
                b"bp" => 2.54 / 72.,
                b"in" => 2.54,
                b"em" => 0.35,
                b"ex" => 0.15,
                other => bail!("Unknown unit `{}`", String::from_utf8_lossy(other)),
            };
            Ok(value * scale)
        }
    }
    let mut eval = Eval {
        s: text.trim().as_bytes(),
        i: 0,
    };
    let value = eval.expr()?;
    eval.space();
    ensure!(eval.i == eval.s.len(), "Could not read `{}`", text.trim());
    ensure!(value.is_finite(), "Coordinate is not finite");
    Ok(value)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pole {
    None,
    Dot,
    Open,
}

#[derive(Default)]
struct Named {
    center: P,
    anchors: HashMap<String, P>,
}

struct NodeSpec {
    options: Vec<(String, Option<String>)>,
    name: Option<String>,
    at: Option<P>,
    text: String,
}

struct Builder {
    canvas: Canvas,
    names: HashMap<String, Named>,
    style: Style,
    drawn: usize,
}

fn color(name: &str) -> Option<[u8; 3]> {
    let name = name.split('!').next().unwrap_or(name).trim();
    Some(match name {
        "red" => [214, 54, 54],
        "blue" => [44, 110, 220],
        "green" => [40, 160, 80],
        "orange" => [232, 135, 30],
        "cyan" => [20, 170, 200],
        "magenta" | "purple" | "violet" => [170, 70, 190],
        "brown" => [150, 95, 50],
        "gray" | "grey" | "lightgray" | "darkgray" => [128, 128, 128],
        "teal" => [20, 140, 140],
        "yellow" => [220, 180, 20],
        _ => return None,
    })
}

fn pencil(options: &[(String, Option<String>)], mut pencil: Pencil) -> Pencil {
    for (key, value) in options {
        let value = value.as_deref();
        match (key.as_str(), value) {
            ("thin", None) => pencil.width = STROKE,
            ("semithick", None) => pencil.width = STROKE * 1.3,
            ("thick", None) => pencil.width = STROKE * 1.6,
            ("very thick", None) => pencil.width = STROKE * 2.2,
            ("ultra thick", None) => pencil.width = STROKE * 3.,
            ("line width", Some(v)) => {
                if let Ok(cm) = number(v) {
                    pencil.width = (cm * UNIT).clamp(0.3, 8.);
                }
            }
            ("dashed", None) => pencil.dash = Some(4.),
            ("dotted", None) => pencil.dash = Some(1.5),
            ("color" | "draw", Some(v)) => pencil.color = color(v).or(pencil.color),
            (name, None) => pencil.color = color(name).or(pencil.color),
            _ => {}
        }
    }
    pencil
}

fn pole(c: Option<char>) -> Pole {
    match c {
        Some('*' | 'd' | 's') => Pole::Dot,
        Some('o') => Pole::Open,
        _ => Pole::None,
    }
}

/// Reads `*-o`, `-*`, `o-` style pole specifications.
fn poles(key: &str) -> Option<(Pole, Pole)> {
    let (left, right) = key.split_once('-')?;
    let valid = |side: &str| side.len() <= 1 && side.chars().all(|c| "*ods|".contains(c));
    (valid(left) && valid(right)).then(|| (pole(left.chars().next()), pole(right.chars().next())))
}

/// `l_`, `v^>`, `i<_`, `>i` style annotation keys: (letter, below, reversed, before).
fn annotation(key: &str) -> Option<(char, Option<bool>, bool, bool)> {
    let mut chars = key.chars().peekable();
    let mut before = false;
    let mut reversed = false;
    if let Some(&c) = chars.peek()
        && (c == '<' || c == '>')
    {
        before = true;
        reversed = c == '<';
        chars.next();
    }
    let letter = chars.next()?;
    if !matches!(letter, 'l' | 'a' | 'v' | 'i' | 'f') {
        return None;
    }
    let mut below = None;
    for c in chars {
        match c {
            '_' => below = Some(true),
            '^' => below = Some(false),
            '<' if !before => reversed = true,
            '>' if !before => reversed = false,
            _ => return None,
        }
    }
    Some((letter, below, reversed, before))
}

impl Builder {
    fn new(ink: [u8; 3], paper: [u8; 3]) -> Self {
        Self {
            canvas: Canvas {
                shapes: Vec::new(),
                labels: Vec::new(),
                ink,
                paper,
                warnings: Vec::new(),
            },
            names: HashMap::new(),
            style: Style::default(),
            drawn: 0,
        }
    }

    fn run(&mut self, source: &str) -> Result<()> {
        let mut lexer = Lexer::new(source);
        loop {
            lexer.space();
            let Some(c) = lexer.peek() else {
                break;
            };
            if c != '\\' {
                if c == '{' || c == '}' || c == ';' {
                    lexer.index += 1;
                } else {
                    self.canvas
                        .warn(format!("Skipped text `{}`", lexer.snippet()));
                    lexer.skip_statement();
                }
                continue;
            }
            lexer.index += 1;
            let command = lexer.word();
            match command.as_str() {
                "draw" | "fill" | "filldraw" => self.path(&mut lexer, true, None)?,
                "path" => self.path(&mut lexer, false, None)?,
                "node" => self.path(&mut lexer, true, Some("node"))?,
                "coordinate" => self.path(&mut lexer, true, Some("coordinate"))?,
                "begin" => {
                    let name = lexer.group('{', '}')?;
                    lexer.space();
                    if matches!(name.trim(), "circuitikz" | "tikzpicture")
                        && lexer.peek() == Some('[')
                    {
                        for (key, value) in options(&lexer.group('[', ']')?) {
                            self.style.apply(&key, value.as_deref());
                        }
                    }
                }
                "ctikzset" | "tikzset" => {
                    for (key, value) in options(&lexer.group('{', '}')?) {
                        let key = key.rsplit('/').next().unwrap_or(&key).trim().to_owned();
                        self.style.apply(&key, value.as_deref());
                        if let Some(value) = value {
                            self.style.apply(&value, None);
                        }
                    }
                }
                "end" | "usetikzlibrary" | "label" | "caption" | "centering" | "documentclass"
                | "usepackage" | "small" | "footnotesize" | "large" | "scriptsize" => {
                    lexer.space();
                    if lexer.peek() == Some('[') {
                        lexer.group('[', ']')?;
                    }
                    lexer.space();
                    if lexer.peek() == Some('{') {
                        lexer.group('{', '}')?;
                    }
                }
                "foreach" => {
                    self.canvas
                        .warn("\\foreach loops are not drawn in the preview");
                    // `\foreach \x in {…} {body}` or a single statement body.
                    let mut groups = 0;
                    while let Some(c) = lexer.peek() {
                        if c == '{' {
                            lexer.group('{', '}')?;
                            groups += 1;
                            if groups == 2 {
                                break;
                            }
                        } else if c == ';' {
                            lexer.index += 1;
                            break;
                        } else {
                            lexer.index += 1;
                        }
                    }
                }
                other => {
                    self.canvas
                        .warn(format!("\\{other} is not drawn in the preview"));
                    lexer.skip_statement();
                }
            }
        }
        Ok(())
    }

    fn scale(&self) -> f32 {
        self.style.scale.unwrap_or(1.).clamp(0.05, 20.)
    }

    fn point(&self, text: &str) -> Result<P> {
        let text = text.trim();
        if let Some(inner) = text.strip_prefix('$').and_then(|t| t.strip_suffix('$')) {
            return self.calc(inner);
        }
        for (marker, swap) in [("|-", false), ("-|", true)] {
            if let Some((a, b)) = text.split_once(marker)
                && !a.trim().is_empty()
                && !b.trim().is_empty()
            {
                let (a, b) = (self.point(a)?, self.point(b)?);
                return Ok(if swap { [b[0], a[1]] } else { [a[0], b[1]] });
            }
        }
        let parts = options(text);
        if text.contains(',') && parts.len() == 2 && parts.iter().all(|(_, v)| v.is_none()) {
            let s = self.scale();
            return Ok([number(&parts[0].0)? * s, number(&parts[1].0)? * s]);
        }
        if let Some((angle, radius)) = text.split_once(':') {
            let (angle, radius) = (number(angle)?, number(radius)? * self.scale());
            let a = angle.to_radians();
            return Ok([radius * a.cos(), radius * a.sin()]);
        }
        self.named(text)
    }

    fn named(&self, text: &str) -> Result<P> {
        let text = text.trim();
        if let Some(named) = self.names.get(text) {
            return Ok(named.center);
        }
        if let Some((name, anchor)) = text.rsplit_once('.')
            && let Some(named) = self.names.get(name.trim())
        {
            let anchor = anchor.trim();
            if anchor == "center" || anchor == "mid" {
                return Ok(named.center);
            }
            return named
                .anchors
                .get(anchor)
                .copied()
                .with_context(|| format!("`{name}` has no anchor `{anchor}`"));
        }
        bail!("Unknown coordinate `({text})`")
    }

    /// `$(a)+(1,0)$`, `$(a)!0.5!(b)$`, `$0.5*(a)+(b)$`.
    fn calc(&self, text: &str) -> Result<P> {
        let mut lexer = Lexer::new(text);
        let mut total = [0., 0.];
        let mut sign = 1.;
        loop {
            lexer.space();
            let Some(c) = lexer.peek() else {
                break;
            };
            match c {
                '+' => {
                    sign = 1.;
                    lexer.index += 1;
                }
                '-' => {
                    sign = -1.;
                    lexer.index += 1;
                }
                _ => {
                    let mut factor = 1.;
                    if c != '(' {
                        let start = lexer.index;
                        while lexer.peek().is_some_and(|c| c != '*') {
                            lexer.index += 1;
                        }
                        let text: String = lexer.chars[start..lexer.index].iter().collect();
                        factor = number(&text)?;
                        ensure!(lexer.eat("*"), "Expected `*` in a calc expression");
                    }
                    let mut p = self.point(&lexer.group('(', ')')?)?;
                    if lexer.eat("!") {
                        let start = lexer.index;
                        while lexer.peek().is_some_and(|c| c != '!') {
                            lexer.index += 1;
                        }
                        let text: String = lexer.chars[start..lexer.index].iter().collect();
                        let t = number(&text)?;
                        ensure!(lexer.eat("!"), "Expected `!` in a calc expression");
                        let q = self.point(&lexer.group('(', ')')?)?;
                        p = lerp(p, q, t);
                    }
                    total = add(total, mul(p, sign * factor));
                }
            }
        }
        Ok(total)
    }

    fn coordinate(
        &self,
        lexer: &mut Lexer,
        current: Option<P>,
        reference: &mut Option<P>,
    ) -> Result<P> {
        let relative = if lexer.eat("++") {
            2
        } else if lexer.eat("+") {
            1
        } else {
            0
        };
        let p = self.point(&lexer.group('(', ')')?)?;
        let p = match relative {
            2 => {
                let q = add(current.context("A relative coordinate needs a start")?, p);
                *reference = Some(q);
                q
            }
            1 => add(
                reference
                    .or(current)
                    .context("A relative coordinate needs a start")?,
                p,
            ),
            _ => {
                *reference = Some(p);
                p
            }
        };
        ensure!(
            p[0].abs() <= MAX_EXTENT && p[1].abs() <= MAX_EXTENT,
            "The circuit is larger than the preview allows"
        );
        Ok(p)
    }

    fn node_spec(&self, lexer: &mut Lexer, current: Option<P>) -> Result<NodeSpec> {
        let mut spec = NodeSpec {
            options: Vec::new(),
            name: None,
            at: None,
            text: String::new(),
        };
        loop {
            lexer.space();
            match lexer.peek() {
                Some('[') => spec.options.extend(options(&lexer.group('[', ']')?)),
                Some('(') => spec.name = Some(lexer.group('(', ')')?.trim().to_owned()),
                Some('{') => {
                    spec.text = lexer.group('{', '}')?;
                    break;
                }
                _ if lexer.keyword("at") => {
                    let mut reference = current;
                    spec.at = Some(self.coordinate(lexer, current, &mut reference)?);
                }
                _ => break,
            }
        }
        Ok(spec)
    }

    fn path(&mut self, lexer: &mut Lexer, draw: bool, implicit: Option<&str>) -> Result<()> {
        let mut pen = Pencil::default();
        let mut arrows = (false, false);
        lexer.space();
        if lexer.peek() == Some('[') {
            let opts = options(&lexer.group('[', ']')?);
            pen = pencil(&opts, pen);
            for (key, _) in &opts {
                let k = key.replace(['{', '}', ' '], "");
                if let Some((start, end)) = k.split_once('-')
                    && poles(&k).is_none()
                {
                    let tip = |s: &str| {
                        matches!(
                            s,
                            ">" | "<" | "latex" | "Latex" | "stealth" | "Stealth" | ">>" | "<<"
                        )
                    };
                    arrows = (tip(start), tip(end));
                }
            }
        }
        let mut current: Option<P> = None;
        let mut reference: Option<P> = None;
        let mut first: Option<P> = None;
        let mut wire: Vec<P> = Vec::new();
        let mut segments = 0usize;
        let mut first_wire = true;
        let mut flush = |builder: &mut Self, wire: &mut Vec<P>, last: bool| {
            if wire.len() >= 2 && draw {
                if arrows.0 && first_wire {
                    let mut p = Pen {
                        canvas: &mut builder.canvas,
                        frame: identity(),
                        pencil: pen,
                    };
                    p.head(wire[0], wire[1], 0.16);
                }
                if arrows.1 && last {
                    let n = wire.len();
                    let mut p = Pen {
                        canvas: &mut builder.canvas,
                        frame: identity(),
                        pencil: pen,
                    };
                    p.head(wire[n - 1], wire[n - 2], 0.16);
                }
                builder
                    .canvas
                    .path(std::mem::take(wire), false, Fill::None, pen);
                builder.drawn += 1;
                first_wire = false;
            }
            wire.clear();
        };
        if implicit == Some("node") {
            let spec = self.node_spec(lexer, None)?;
            let at = spec.at.unwrap_or([0., 0.]);
            current = Some(at);
            self.place_node(spec, at)?;
        } else if implicit == Some("coordinate") {
            let spec = self.node_spec(lexer, None)?;
            let at = spec.at.unwrap_or([0., 0.]);
            current = Some(at);
            if let Some(name) = spec.name {
                self.names.insert(
                    name,
                    Named {
                        center: at,
                        ..Default::default()
                    },
                );
            }
        }
        loop {
            segments += 1;
            ensure!(segments < 4000, "The path is too long to preview");
            lexer.space();
            let Some(c) = lexer.peek() else {
                break;
            };
            match c {
                ';' => {
                    lexer.index += 1;
                    break;
                }
                '(' | '+' => {
                    let p = self.coordinate(lexer, current, &mut reference)?;
                    flush(self, &mut wire, false);
                    current = Some(p);
                    first = Some(p);
                }
                '-' | '|' if lexer.starts("--") || lexer.starts("-|") || lexer.starts("|-") => {
                    let kind: String = lexer.chars[lexer.index..lexer.index + 2].iter().collect();
                    lexer.index += 2;
                    let from = current.context("A line needs a starting coordinate")?;
                    let mids = self.inline_nodes(lexer, current)?;
                    let to = if lexer.keyword("cycle") {
                        first.context("`cycle` needs a start")?
                    } else {
                        self.coordinate(lexer, current, &mut reference)?
                    };
                    if wire.is_empty() {
                        wire.push(from);
                    }
                    match kind.as_str() {
                        "-|" => wire.push([to[0], from[1]]),
                        "|-" => wire.push([from[0], to[1]]),
                        _ => {}
                    }
                    wire.push(to);
                    for spec in mids {
                        self.place_node(spec, lerp(from, to, 0.5))?;
                    }
                    current = Some(to);
                }
                _ if lexer.keyword("to") || lexer.keyword("edge") => {
                    let edge = lexer.chars[..lexer.index].ends_with(&['e', 'd', 'g', 'e']);
                    let from = current.context("`to` needs a starting coordinate")?;
                    lexer.space();
                    let opts = if lexer.peek() == Some('[') {
                        options(&lexer.group('[', ']')?)
                    } else {
                        Vec::new()
                    };
                    let mids = self.inline_nodes(lexer, current)?;
                    let to = if lexer.keyword("cycle") {
                        first.context("`cycle` needs a start")?
                    } else {
                        self.coordinate(lexer, current, &mut reference)?
                    };
                    let local = pencil(&opts, pen);
                    if self.has_component(&opts) {
                        flush(self, &mut wire, false);
                        self.bipole(from, to, &opts, local, draw)?;
                        self.drawn += 1;
                        if !edge {
                            wire.push(to);
                        }
                    } else if local != pen {
                        flush(self, &mut wire, false);
                        self.canvas.path(vec![from, to], false, Fill::None, local);
                        self.drawn += 1;
                    } else {
                        if wire.is_empty() {
                            wire.push(from);
                        }
                        wire.push(to);
                    }
                    for spec in mids {
                        self.place_node(spec, lerp(from, to, 0.5))?;
                    }
                    if !edge {
                        current = Some(to);
                    }
                }
                _ if lexer.keyword("node") => {
                    let spec = self.node_spec(lexer, current)?;
                    let at = spec.at.or(current).unwrap_or([0., 0.]);
                    self.place_node(spec, at)?;
                }
                _ if lexer.keyword("coordinate") => {
                    let spec = self.node_spec(lexer, current)?;
                    if let Some(name) = spec.name {
                        self.names.insert(
                            name,
                            Named {
                                center: spec.at.or(current).unwrap_or_default(),
                                ..Default::default()
                            },
                        );
                    }
                }
                _ if lexer.keyword("circle") || lexer.keyword("ellipse") => {
                    let center = current.context("`circle` needs a centre")?;
                    lexer.space();
                    let radius = match lexer.peek() {
                        Some('(') => lexer.group('(', ')')?,
                        Some('[') => options(&lexer.group('[', ']')?)
                            .into_iter()
                            .find(|(k, _)| k == "radius")
                            .and_then(|(_, v)| v)
                            .unwrap_or_else(|| "0.1".into()),
                        _ => "0.1".into(),
                    };
                    let radius = number(radius.split(" and ").next().unwrap_or("0.1"))?;
                    let fill = if draw && pen.color.is_none() && radius < 0.1 {
                        Fill::Ink
                    } else {
                        Fill::None
                    };
                    let mut p = Pen {
                        canvas: &mut self.canvas,
                        frame: identity(),
                        pencil: pen,
                    };
                    p.circle(center, radius * self.style.scale.unwrap_or(1.), fill);
                    self.drawn += 1;
                }
                _ if lexer.keyword("rectangle") => {
                    let from = current.context("`rectangle` needs a corner")?;
                    let to = self.coordinate(lexer, current, &mut reference)?;
                    flush(self, &mut wire, false);
                    let mut p = Pen {
                        canvas: &mut self.canvas,
                        frame: identity(),
                        pencil: pen,
                    };
                    p.rect(from, to, Fill::None);
                    self.drawn += 1;
                    current = Some(to);
                }
                _ if lexer.keyword("cycle") => {
                    if let (Some(from), Some(start)) = (current, first) {
                        if wire.is_empty() {
                            wire.push(from);
                        }
                        wire.push(start);
                        current = Some(start);
                    }
                }
                _ if lexer.keyword("arc") => {
                    self.canvas.warn("`arc` is not drawn in the preview");
                    lexer.space();
                    if lexer.peek() == Some('(') {
                        lexer.group('(', ')')?;
                    } else if lexer.peek() == Some('[') {
                        lexer.group('[', ']')?;
                    }
                }
                '[' => {
                    lexer.group('[', ']')?;
                }
                _ => {
                    self.canvas
                        .warn(format!("Skipped `{}` in a path", lexer.snippet()));
                    lexer.skip_statement();
                    break;
                }
            }
        }
        flush(self, &mut wire, true);
        Ok(())
    }

    fn inline_nodes(&self, lexer: &mut Lexer, current: Option<P>) -> Result<Vec<NodeSpec>> {
        let mut nodes = Vec::new();
        while lexer.keyword("node") {
            nodes.push(self.node_spec(lexer, current)?);
        }
        Ok(nodes)
    }

    fn has_component(&self, opts: &[(String, Option<String>)]) -> bool {
        opts.iter().any(|(key, _)| {
            component(key, &self.style).is_some()
                || poles(key).is_some()
                || annotation(key).is_some()
        }) || opts.first().is_some_and(|(key, _)| {
            // An unknown first word is most likely a component the preview lacks.
            key.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '*')
                && pencil(&[(key.clone(), None)], Pencil::default()) == Pencil::default()
                && !matches!(key.as_str(), "bend left" | "bend right" | "out" | "in")
        })
    }

    fn bipole(
        &mut self,
        from: P,
        to: P,
        opts: &[(String, Option<String>)],
        pencil: Pencil,
        draw: bool,
    ) -> Result<()> {
        let mut sym = None;
        let mut unknown = String::new();
        let mut label = None;
        let mut note = None;
        let mut voltage = None;
        let mut current = None;
        let (mut start_pole, mut end_pole) = (Pole::None, Pole::None);
        let (mut invert, mut mirror) = (false, false);
        let mut name = None;
        for (key, value) in opts {
            let key = key.as_str();
            if let Some(found) = component(key, &self.style) {
                if sym.is_none() {
                    sym = Some(found);
                    if let Some(value) = value {
                        label = Some((value.clone(), false));
                    }
                }
                continue;
            }
            if let Some((start, end)) = poles(key) {
                start_pole = start;
                end_pole = end;
                continue;
            }
            if let Some((letter, below, reversed, before)) = annotation(key)
                && let Some(value) = value
            {
                match letter {
                    'l' => label = Some((value.clone(), below.unwrap_or(false))),
                    'a' => note = Some((value.clone(), below.unwrap_or(true))),
                    // `v>` puts the plus sign at the end of the path; `v`/`v<` at the start.
                    'v' => {
                        voltage = Some((value.clone(), below.unwrap_or(true), key.contains('>')))
                    }
                    _ => current = Some((value.clone(), below.unwrap_or(false), reversed, before)),
                }
                continue;
            }
            match key {
                "invert" => invert = true,
                "mirror" => mirror = true,
                "name" | "n" => name = value.clone(),
                _ if sym.is_none() && unknown.is_empty() && color(key).is_none() => {
                    if pencil_key(key) {
                        continue;
                    }
                    unknown = key.to_owned();
                    if let Some(value) = value {
                        label = Some((value.clone(), false));
                    }
                }
                _ => {}
            }
        }
        let sym = match sym {
            Some(sym) => sym,
            None if !unknown.is_empty() => {
                self.canvas.warn(format!(
                    "`{unknown}` is not in the preview's component set; showing a box"
                ));
                Sym::new(Base::Unknown)
            }
            None => Sym::new(Base::Short),
        };
        let half = length(sub(to, from)) / 2.;
        let frame = Frame::along(from, to);
        let [hb, hh] = extent(&sym);
        let k = if hb > 0. {
            (half * 0.9 / hb).min(1.)
        } else {
            1.
        };
        let (hb, hh) = (hb * k, hh * k);
        let open = sym.base == Base::Open;
        if draw && !open {
            let mut pen = Pen {
                canvas: &mut self.canvas,
                frame,
                pencil,
            };
            if hb > 0. {
                pen.line(&[[-half, 0.], [-hb, 0.]]);
                pen.line(&[[hb, 0.], [half, 0.]]);
            } else {
                pen.line(&[[-half, 0.], [half, 0.]]);
            }
        }
        if !matches!(sym.base, Base::Short | Base::Open) {
            let mut symbol_frame = frame.scaled(k);
            if invert {
                symbol_frame.x = mul(symbol_frame.x, -1.);
            }
            if mirror {
                symbol_frame.y = mul(symbol_frame.y, -1.);
            }
            let mut pen = Pen {
                canvas: &mut self.canvas,
                frame: symbol_frame,
                pencil,
            };
            draw_symbol(&mut pen, &sym, &unknown);
        }
        let normal = frame.y;
        let side = |below: bool| if below { mul(normal, -1.) } else { normal };
        let mid = frame.origin;
        // How far labels already reach out on each side, so annotations stack outside them.
        let mut reach = [hh, hh];
        let reach_of = |bounds: Option<[P; 2]>, n: P| {
            bounds.map_or(0., |[low, high]| {
                n[0].abs() * (high[0] - low[0]) + n[1].abs() * (high[1] - low[1])
            })
        };
        if let Some((text, below)) = label {
            let n = side(below);
            let bounds = self.canvas.beside(&text, add(mid, mul(n, hh)), n, 0.12);
            reach[below as usize] += 0.12 + reach_of(bounds, n);
        }
        if let Some((text, below)) = note {
            let n = side(below);
            let start = reach[below as usize];
            let bounds = self.canvas.beside(&text, add(mid, mul(n, start)), n, 0.12);
            reach[below as usize] += 0.12 + reach_of(bounds, n);
        }
        if let Some((text, below, plus_at_end)) = voltage {
            let n = side(below);
            let span = if open || hb == 0. {
                half * 0.7
            } else {
                (hb + 0.08).max(0.4).min(half)
            };
            let d = if open && reach[below as usize] <= hh {
                0.05
            } else {
                reach[below as usize] + 0.2
            };
            // The arrow runs from the plus side to the minus side.
            let (a, b) = if plus_at_end {
                (span, -span)
            } else {
                (-span, span)
            };
            let mut pen = Pen {
                canvas: &mut self.canvas,
                frame: identity(),
                pencil,
            };
            let at = |x: f32, lift: f32| add(add(mid, mul(frame.x, x)), mul(n, d + lift));
            if self.style.american_voltages {
                let plus = at(a, 0.);
                let minus = at(b, 0.);
                pen.plus(plus, 0.07);
                pen.line(&[[minus[0] - 0.07, minus[1]], [minus[0] + 0.07, minus[1]]]);
                self.canvas.beside(&text, at(0., 0.), n, 0.06);
            } else {
                let points: Vec<P> = (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.;
                        at(a + (b - a) * t, 0.1 * (1. - (2. * t - 1.).powi(2)))
                    })
                    .collect();
                let n_points = points.len();
                pen.line(&points);
                pen.head(points[n_points - 1], points[n_points - 3], 0.13);
                self.canvas.beside(&text, at(0., 0.1), n, 0.08);
            }
        }
        if let Some((text, below, reversed, before)) = current {
            let lead = (half - hb).max(0.);
            let x = if hb == 0. {
                0.
            } else if lead < 0.25 {
                hb.min(half)
            } else {
                hb + lead / 2.
            };
            let x = if before { -x } else { x };
            let dir = if reversed { -1. } else { 1. };
            let tip = add(mid, mul(frame.x, x + dir * 0.08));
            let tail = add(mid, mul(frame.x, x - dir * 0.08));
            let mut pen = Pen {
                canvas: &mut self.canvas,
                frame: identity(),
                pencil,
            };
            pen.head(tip, tail, 0.16);
            let n = side(below);
            self.canvas.beside(&text, add(mid, mul(frame.x, x)), n, 0.1);
        }
        for (pole, at) in [(start_pole, from), (end_pole, to)] {
            if pole != Pole::None {
                let mut pen = Pen {
                    canvas: &mut self.canvas,
                    frame: identity(),
                    pencil,
                };
                let fill = if pole == Pole::Dot {
                    Fill::Ink
                } else {
                    Fill::Paper
                };
                pen.circle(at, POLE, fill);
            }
        }
        if let Some(name) = name {
            let mut anchors = HashMap::new();
            anchors.insert("start".into(), from);
            anchors.insert("end".into(), to);
            anchors.insert("north".into(), add(mid, mul(normal, hh)));
            anchors.insert("south".into(), sub(mid, mul(normal, hh)));
            self.names.insert(
                name,
                Named {
                    center: mid,
                    anchors,
                },
            );
        }
        Ok(())
    }

    fn place_node(&mut self, spec: NodeSpec, at: P) -> Result<()> {
        let mut kind = None;
        let mut rotate = 0f32;
        let (mut flip_x, mut flip_y) = (false, false);
        let mut anchor: Option<String> = None;
        let mut boxed = false;
        let pencil_ = pencil(&spec.options, Pencil::default());
        for (key, value) in &spec.options {
            match (key.as_str(), value.as_deref()) {
                (name, None) if kind.is_none() && node_kind(name).is_some() => {
                    kind = node_kind(name);
                }
                ("rotate", Some(v)) => rotate = number(v).unwrap_or(0.),
                ("xscale", Some(v)) => flip_x = number(v).is_ok_and(|v| v < 0.),
                ("yscale", Some(v)) => flip_y = number(v).is_ok_and(|v| v < 0.),
                ("anchor", Some(v)) => anchor = Some(v.trim().to_owned()),
                ("draw", _) | ("rectangle", None) | ("circle", None) => boxed = true,
                (direction, distance) => {
                    let direction = direction.trim();
                    let placement = match direction {
                        "above" => Some("south"),
                        "below" => Some("north"),
                        "left" => Some("east"),
                        "right" => Some("west"),
                        "above left" => Some("south east"),
                        "above right" => Some("south west"),
                        "below left" => Some("north east"),
                        "below right" => Some("north west"),
                        _ => None,
                    };
                    if let Some(placement) = placement {
                        anchor = Some(match distance.and_then(|d| number(d).ok()) {
                            Some(distance) => format!("{placement}@{distance}"),
                            None => placement.into(),
                        });
                    }
                }
            }
        }
        let frame = {
            let a = rotate.to_radians();
            let x = [a.cos(), a.sin()];
            let y = [-a.sin(), a.cos()];
            Frame {
                origin: at,
                x: if flip_x { mul(x, -1.) } else { x },
                y: if flip_y { mul(y, -1.) } else { y },
            }
        };
        let text = spec.text.trim().to_owned();
        let Some(kind) = kind else {
            return self.text_node(spec.name, &text, at, anchor.as_deref(), boxed, pencil_);
        };
        let (anchors, [low, high]) = node_anchors(kind);
        let mut frame = frame;
        if let Some(anchor) = &anchor
            && let Some((_, local)) = anchors.iter().find(|(name, _)| name == anchor)
        {
            frame.origin = sub(at, sub(frame.at(*local), at));
        }
        let mut pen = Pen {
            canvas: &mut self.canvas,
            frame,
            pencil: pencil_,
        };
        draw_node(&mut pen, kind);
        if !text.is_empty() {
            let center = frame.at(match kind {
                Node::OpAmp => [-0.1, 0.],
                _ => [0., 0.],
            });
            if matches!(kind, Node::OpAmp | Node::Gate(_)) {
                if let Some(label) = self.canvas.label(&text) {
                    self.canvas.place(label, center);
                }
            } else {
                let (point, normal) = match kind {
                    Node::Vcc => (frame.at([0., high[1]]), [0., 1.]),
                    Node::Vee => (frame.at([0., low[1]]), [0., -1.]),
                    _ => (frame.at([high[0] + 0.1, 0.]), [1., 0.]),
                };
                self.canvas.beside(&text, point, normal, 0.05);
            }
        }
        self.drawn += 1;
        if let Some(name) = spec.name {
            let mut map: HashMap<String, P> = anchors
                .iter()
                .map(|(name, p)| ((*name).to_owned(), frame.at(*p)))
                .collect();
            let mid = [(low[0] + high[0]) / 2., (low[1] + high[1]) / 2.];
            for (name, p) in [
                ("north", [mid[0], high[1]]),
                ("south", [mid[0], low[1]]),
                ("east", [high[0], mid[1]]),
                ("west", [low[0], mid[1]]),
            ] {
                map.entry(name.into()).or_insert_with(|| frame.at(p));
            }
            self.names.insert(
                name,
                Named {
                    center: frame.origin,
                    anchors: map,
                },
            );
        }
        Ok(())
    }

    fn text_node(
        &mut self,
        name: Option<String>,
        text: &str,
        at: P,
        anchor: Option<&str>,
        boxed: bool,
        pencil: Pencil,
    ) -> Result<()> {
        let (anchor, distance) = match anchor.and_then(|a| a.split_once('@')) {
            Some((a, d)) => (Some(a), d.parse().unwrap_or(0.)),
            None => (anchor, 0.),
        };
        let pad = 0.08;
        let label = self.canvas.label(text);
        let [w, h] = label
            .map(|l| self.canvas.labels[l].size())
            .unwrap_or([0.1, 0.1]);
        let (half_w, half_h) = (w / 2. + pad, h / 2. + pad);
        let mut offset = [0., 0.];
        for part in anchor.unwrap_or("center").split_whitespace() {
            match part {
                "north" => offset[1] = -(half_h + distance),
                "south" => offset[1] = half_h + distance,
                "east" => offset[0] = -(half_w + distance),
                "west" => offset[0] = half_w + distance,
                _ => {}
            }
        }
        let center = add(at, offset);
        if let Some(label) = label {
            self.canvas.place(label, center);
        }
        if boxed {
            let mut pen = Pen {
                canvas: &mut self.canvas,
                frame: identity(),
                pencil,
            };
            pen.rect(
                sub(center, [half_w, half_h]),
                add(center, [half_w, half_h]),
                Fill::None,
            );
        }
        if label.is_some() || boxed {
            self.drawn += 1;
        }
        if let Some(name) = name {
            let mut anchors = HashMap::new();
            for (key, p) in [
                ("north", [0., half_h]),
                ("south", [0., -half_h]),
                ("east", [half_w, 0.]),
                ("west", [-half_w, 0.]),
                ("north east", [half_w, half_h]),
                ("north west", [-half_w, half_h]),
                ("south east", [half_w, -half_h]),
                ("south west", [-half_w, -half_h]),
            ] {
                anchors.insert(key.to_owned(), add(center, p));
            }
            self.names.insert(name, Named { center, anchors });
        }
        Ok(())
    }
}

fn pencil_key(key: &str) -> bool {
    matches!(
        key,
        "thin"
            | "semithick"
            | "thick"
            | "very thick"
            | "ultra thick"
            | "dashed"
            | "dotted"
            | "line width"
            | "color"
            | "draw"
            | "fill"
            | "european"
            | "american"
            | "bipoles/length"
            | "nodes width"
    )
}

fn identity() -> Frame {
    Frame {
        origin: [0., 0.],
        x: [1., 0.],
        y: [0., 1.],
    }
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Draws a CircuiTikZ source as SVG in the given ink and paper colours.
pub fn svg(source: &str, ink: [u8; 3], paper: [u8; 3]) -> Result<String> {
    svg_with_notes(source, ink, paper, Vec::new())
}

/// Like [`svg`], with extra notes (such as skipped Schemdraw lines) under the drawing.
pub(crate) fn svg_with_notes(
    source: &str,
    ink: [u8; 3],
    paper: [u8; 3],
    notes: Vec<String>,
) -> Result<String> {
    ensure!(
        source.len() <= 64 * 1024,
        "The circuit exceeds the preview limit"
    );
    let mut builder = Builder::new(ink, paper);
    builder.run(source)?;
    for note in notes {
        builder.canvas.warn(note);
    }
    ensure!(
        builder.drawn > 0,
        "No circuit to draw. Write paths such as \\draw (0,0) to[R=$R_1$] (2,0);"
    );
    let canvas = &builder.canvas;
    let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    let mut grow = |p: P| {
        low = [low[0].min(p[0]), low[1].min(p[1])];
        high = [high[0].max(p[0]), high[1].max(p[1])];
    };
    for shape in &canvas.shapes {
        match shape {
            Shape::Path { points, .. } => points.iter().copied().for_each(&mut grow),
            Shape::Label { center, label } => {
                let [w, h] = canvas.labels[*label].size();
                grow(sub(*center, [w / 2., h / 2.]));
                grow(add(*center, [w / 2., h / 2.]));
            }
        }
    }
    ensure!(low[0].is_finite(), "No circuit to draw");
    let margin = 0.25;
    let warnings = canvas.warnings.len() as f32 * FONT * 1.5 / UNIT;
    let width = (high[0] - low[0] + 2. * margin) * UNIT;
    let height = (high[1] - low[1] + 2. * margin) * UNIT + warnings * UNIT;
    ensure!(
        width <= MAX_EXTENT * UNIT && height <= MAX_EXTENT * UNIT,
        "The circuit is larger than the preview allows"
    );
    let map = |p: P| {
        [
            (p[0] - low[0] + margin) * UNIT,
            (high[1] - p[1] + margin) * UNIT,
        ]
    };
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{width:.1}" height="{height:.1}" viewBox="0 0 {width:.1} {height:.1}">"#
    );
    let ink_hex = hex(canvas.ink);
    let paper_hex = hex(canvas.paper);
    // Fills first so that wires and outlines stay crisp on top of paper discs.
    for shape in &canvas.shapes {
        let Shape::Path {
            points,
            closed,
            fill,
            pencil,
        } = shape
        else {
            continue;
        };
        let color = pencil.color.map(hex).unwrap_or_else(|| ink_hex.clone());
        let mut d = String::new();
        for (i, p) in points.iter().enumerate() {
            let [x, y] = map(*p);
            let _ = write!(d, "{}{x:.2} {y:.2}", if i == 0 { "M" } else { " L" });
        }
        if *closed {
            d.push_str(" Z");
        }
        let fill = match fill {
            Fill::None => "none".to_owned(),
            Fill::Ink => color.clone(),
            Fill::Paper => paper_hex.clone(),
        };
        let dash = pencil
            .dash
            .map(|d| format!(r#" stroke-dasharray="{d} {d}""#))
            .unwrap_or_default();
        let _ = write!(
            out,
            r#"<path d="{d}" fill="{fill}" stroke="{color}" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round"{dash}/>"#,
            pencil.width
        );
    }
    for shape in &canvas.shapes {
        let Shape::Label { center, label } = shape else {
            continue;
        };
        let rendered = &canvas.labels[*label];
        let [w, h] = rendered.size();
        let [x, y] = map(sub(*center, [w / 2., -h / 2.]));
        match rendered {
            Rendered::Image { png, .. } => {
                let _ = write!(
                    out,
                    r#"<image x="{x:.2}" y="{y:.2}" width="{:.2}" height="{:.2}" xlink:href="data:image/png;base64,{png}"/>"#,
                    w * UNIT,
                    h * UNIT
                );
            }
            Rendered::Text { text, .. } => {
                let [cx, cy] = map(*center);
                let _ = write!(
                    out,
                    r#"<text x="{cx:.2}" y="{:.2}" font-size="{FONT}" text-anchor="middle" fill="{ink_hex}">{}</text>"#,
                    cy + FONT * 0.35,
                    escape_xml(text)
                );
            }
        }
    }
    for (i, warning) in canvas.warnings.iter().enumerate() {
        let y = (high[1] - low[1] + 2. * margin) * UNIT + FONT * 1.5 * (i as f32 + 0.8);
        let _ = write!(
            out,
            r#"<text x="4" y="{y:.1}" font-size="{:.1}" fill="{ink_hex}" fill-opacity="0.6">{}</text>"#,
            FONT * 0.9,
            escape_xml(warning)
        );
    }
    out.push_str("</svg>");
    Ok(out)
}

/// Starter circuits for the LaTeX insert menu.
pub const TEMPLATES: &[(&str, &str)] = &[
    (
        "Voltage divider",
        "\\begin{circuitikz}\n\\draw (0,0) to[V, v>=$V_{in}$] (0,3)\n  to[R=$R_1$] (3,3)\n  to[R, l_=$R_2$, v^=$V_{out}$] (3,0) -- (0,0);\n\\draw (0,0) node[ground]{};\n\\end{circuitikz}",
    ),
    (
        "RC low-pass filter",
        "\\begin{circuitikz}\n\\draw (0,0) to[sV, l=$v_s$] (0,2)\n  to[R=$R$, i=$i$] (3,2)\n  to[C=$C$, v^=$v_C$] (3,0) -- (0,0);\n\\end{circuitikz}",
    ),
    (
        "RLC series",
        "\\begin{circuitikz}\n\\draw (0,0) to[battery1, l=$V$] (0,3)\n  to[R=$R$] (3,3)\n  to[L=$L$] (6,3)\n  to[C=$C$] (6,0) -- (0,0);\n\\end{circuitikz}",
    ),
    (
        "Inverting amplifier",
        "\\begin{circuitikz}\n\\draw (0,0) node[op amp] (A) {};\n\\draw (A.-) -- ++(-0.4,0) coordinate (n);\n\\draw (n) to[R=$R_{in}$, -o] ++(-2.2,0) node[left]{$v_{in}$};\n\\draw (n) -- ++(0,1.4) to[R=$R_f$] ++(2.4,0) |- (A.out);\n\\draw (A.+) -- ++(0,-0.6) node[ground]{};\n\\draw (A.out) to[short, -o] ++(1,0) node[right]{$v_{out}$};\n\\end{circuitikz}",
    ),
    (
        "LED with resistor",
        "\\begin{circuitikz}\n\\draw (0,0) to[battery1, l=$5\\,\\mathrm{V}$] (0,2)\n  to[R=$330\\,\\Omega$] (3,2)\n  to[led, l=LED] (3,0) -- (0,0);\n\\end{circuitikz}",
    ),
    (
        "Switch and lamp",
        "\\begin{circuitikz}\n\\draw (0,0) to[battery, l=$V$] (0,2)\n  to[switch, l=$S_1$] (2.5,2)\n  to[lamp] (2.5,0) -- (0,0);\n\\end{circuitikz}",
    ),
    (
        "NPN common emitter",
        "\\begin{circuitikz}\n\\draw (0,0) node[npn] (Q) {};\n\\draw (Q.B) to[R=$R_B$, -o] ++(-2,0) node[left]{$v_{in}$};\n\\draw (Q.C) to[R=$R_C$] ++(0,1.6) node[vcc]{$V_{CC}$};\n\\draw (Q.E) -- ++(0,-0.4) node[ground]{};\n\\end{circuitikz}",
    ),
    (
        "Measuring with meters",
        "\\begin{circuitikz}\n\\draw (0,0) to[V=$U$] (0,3)\n  to[ammeter] (3,3)\n  to[R=$R$] (3,0) -- (0,0);\n\\draw (3,3) -- (5,3) to[voltmeter] (5,0) -- (3,0);\n\\end{circuitikz}",
    ),
    (
        "Logic gate",
        "\\begin{circuitikz}\n\\draw (0,0) node[and port] (G) {};\n\\draw (G.in 1) -- ++(-0.6,0) node[left]{$A$};\n\\draw (G.in 2) -- ++(-0.6,0) node[left]{$B$};\n\\draw (G.out) -- ++(0.6,0) node[right]{$A \\land B$};\n\\end{circuitikz}",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    const INK: [u8; 3] = [20, 20, 20];
    const PAPER: [u8; 3] = [255, 255, 255];

    fn build(source: &str) -> Builder {
        let mut builder = Builder::new(INK, PAPER);
        builder.run(source).unwrap();
        builder
    }

    #[test]
    fn the_overleaf_working_example_draws_without_warnings() {
        let source = r"\begin{circuitikz}[american voltages]
\draw
  (0,0) to [short, *-] (6,0)
  to [V, l_=$\mathrm{j}{\omega}_m \underline{\psi}^s_R$] (6,2)
  to [R, l_=$R_R$] (6,4)
  to [short, i_=$\underline{i}^s_R$] (5,4)
  (0,0) to [open, v^>=$\underline{u}^s_s$] (0,4)
  to [short, *- ,i=$\underline{i}^s_s$] (1,4)
  to [R, l=$R_s$] (3,4)
  to [L, l=$L_{\sigma}$] (5,4)
  to [short, i_=$\underline{i}^s_R$] (5,3)
  to [L, l_=$L_M$] (5,0);
\end{circuitikz}";
        let builder = build(source);
        assert!(
            builder.canvas.warnings.is_empty(),
            "{:?}",
            builder.canvas.warnings
        );
        assert!(builder.style.american_voltages);
        assert!(builder.drawn >= 10);
        let labels = builder.canvas.labels.len();
        assert_eq!(labels, 9, "every label and annotation is placed");
        assert!(
            builder
                .canvas
                .labels
                .iter()
                .all(|label| matches!(label, Rendered::Image { .. })),
            "labels render as LaTeX"
        );
        let svg = svg(source, INK, PAPER).unwrap();
        assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
    }

    #[test]
    fn the_introduction_inductor_and_every_bipole_name_on_the_page_resolve() {
        let style = Style::default();
        for name in [
            "variable cute inductor",
            "ammeter",
            "voltmeter",
            "short",
            "open",
            "lamp",
            "generic",
            "tgeneric",
            "ageneric",
            "fullgeneric",
            "tfullgeneric",
            "memristor",
            "american resistor",
            "vR",
            "american potentiometer",
            "european resistor",
            "european potentiometer",
            "varistor",
            "photoresistor",
            "thermocouple",
            "thermistor",
            "thermistor ntc",
            "fuse",
            "afuse",
            "battery",
            "battery1",
            "european voltage source",
            "american voltage source",
            "european current source",
            "american current source",
            "empty diode",
            "empty Schottky diode",
            "empty Zener diode",
            "empty tunnel diode",
            "photodiode",
            "empty varcap",
            "full diode",
            "full Schottky diode",
            "full Zener diode",
            "full tunnel diode",
            "full photodiode",
            "full led",
            "full varcap",
            "squid",
            "barrier",
            "capacitor",
            "polar capacitor",
            "variable capacitor",
            "cute inductor",
            "american inductor",
            "variable american inductor",
            "european inductor",
            "variable european inductor",
            "transmission line",
            "vsourcesin",
            "isourcesin",
            "closing switch",
            "opening switch",
            "push button",
        ] {
            assert!(component(name, &style).is_some(), "{name}");
            let source = format!("\\draw (0,0) to[{name}, l=$X$] (2,0);");
            let builder = build(&source);
            assert!(builder.canvas.warnings.is_empty(), "{name}");
        }
        for name in [
            "ground",
            "sground",
            "nground",
            "rground",
            "pground",
            "cground",
            "tlinestub",
            "antenna",
            "rxantenna",
        ] {
            assert!(node_kind(name).is_some(), "{name}");
        }
    }

    #[test]
    fn named_anchors_relative_paths_and_perpendicular_coordinates_resolve() {
        let builder = build(
            r"\draw (0,0) node[op amp] (A) {};
\draw (A.-) to[R=$R_1$] ++(-2,0) coordinate (in);
\draw (A.out) |- ++(-1,1.5) coordinate (f) to[R=$R_f$] (f -| A.-) -- (A.-);
\draw (A.+) -- ++(0,-0.5) node[ground]{};",
        );
        assert!(
            builder.canvas.warnings.is_empty(),
            "{:?}",
            builder.canvas.warnings
        );
        let out = builder.names["A"].anchors["out"];
        assert_eq!(out, [1., 0.]);
        let input = builder.names["in"].center;
        assert!((input[0] + 3.).abs() < 1e-4 && (input[1] - 0.35).abs() < 1e-4);
        let feedback = builder.names["f"].center;
        assert!((feedback[0] - 0.).abs() < 1e-4 && (feedback[1] - 1.5).abs() < 1e-4);
    }

    #[test]
    fn pole_annotation_and_unit_parsing() {
        assert_eq!(poles("*-o"), Some((Pole::Dot, Pole::Open)));
        assert_eq!(poles("-*"), Some((Pole::None, Pole::Dot)));
        assert_eq!(poles("R"), None);
        assert_eq!(annotation("v^>"), Some(('v', Some(false), false, false)));
        assert_eq!(annotation("i<_"), Some(('i', Some(true), true, false)));
        assert_eq!(annotation(">i"), Some(('i', None, false, true)));
        assert_eq!(annotation("led"), None);
        assert!((number("5mm").unwrap() - 0.5).abs() < 1e-6);
        assert!((number("2*1.5 - 1").unwrap() - 2.).abs() < 1e-6);
        assert!((number("-{sqrt(4)}").unwrap() + 2.).abs() < 1e-6);
        assert!(number("\\x").is_err());
        let opts = options("R=$R_{1,2}$, l_={a, b}, *-*");
        assert_eq!(opts.len(), 3);
        assert_eq!(opts[0], ("R".into(), Some("$R_{1,2}$".into())));
    }

    #[test]
    fn unsupported_commands_warn_but_the_rest_still_draws() {
        let builder = build(
            "\\foreach \\x in {0,1} { \\draw (\\x,0) -- (\\x,1); }\n\\draw (0,0) to[R] (2,0) to[mystery thing] (4,0);",
        );
        assert_eq!(builder.drawn, 2);
        assert_eq!(
            builder.canvas.warnings.len(),
            2,
            "{:?}",
            builder.canvas.warnings
        );
        assert!(svg("\\draw;", INK, PAPER).is_err());
    }

    #[test]
    fn siunitx_labels_become_math() {
        assert_eq!(
            label_tex("\\SI{4.7}{\\kilo\\ohm}").unwrap(),
            "4.7\\,\\mathrm{k\\Omega}"
        );
        assert_eq!(label_tex("LED").unwrap(), "\\text{LED}");
        assert_eq!(label_tex("$R_1$ = 2").unwrap(), "R_1\\text{ = 2}");
    }

    #[test]
    fn bare_environments_are_fenced_but_fenced_ones_are_left_alone() {
        let text =
            "Intro\n\\begin{circuitikz}\n\\draw (0,0) to[R] (2,0);\n\\end{circuitikz}\nAfter";
        let fenced = fence_environments(text);
        assert!(fenced.contains("```circuitikz\n\\begin{circuitikz}"));
        assert!(fenced.contains("\\end{circuitikz}\n```\nAfter"));
        let already = "```latex\n\\begin{circuitikz}\n\\end{circuitikz}\n```\n";
        assert_eq!(fence_environments(already), already);
        assert!(is_circuit("latex", already));
    }

    #[test]
    fn every_template_draws_cleanly() {
        for (name, source) in TEMPLATES {
            let builder = build(source);
            assert!(
                builder.canvas.warnings.is_empty(),
                "{name}: {:?}",
                builder.canvas.warnings
            );
            svg(source, INK, PAPER).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
