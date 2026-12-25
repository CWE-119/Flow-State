//! Structured CircuiTikZ / TikZ diagram model, bidirectional parser/generator,
//! shared vector schematic geometry, theme-matched SVG export, and Markdown fenced-block utilities.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fmt::Write as _, ops::Range};

pub const MAX_DIAGRAM_BYTES: usize = 64 * 1024;
pub const MAX_ELEMENTS: usize = 512;
pub const MAX_COORD: f32 = 200.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DiagramKind {
    #[default]
    Circuitikz,
    Tikz,
}

impl DiagramKind {
    /// Detect a `circuitikz`, `tikz`, `geometry`, or `network` fenced code block language tag.
    pub fn from_fence(info: &str) -> Option<Self> {
        match crate::fence_language(info) {
            "circuitikz" => Some(Self::Circuitikz),
            "tikz" | "geometry" | "network" => Some(Self::Tikz),
            _ => None,
        }
    }

    pub fn env_name(self) -> &'static str {
        match self {
            Self::Circuitikz => "circuitikz",
            Self::Tikz => "tikzpicture",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Circuitikz => "CircuiTikZ",
            Self::Tikz => "TikZ",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Terminal {
    #[default]
    None,
    /// Filled junction dot (`*`).
    Dot,
    /// Open terminal circle (`o`).
    Open,
}

impl Terminal {
    pub fn cycle(self) -> Self {
        match self {
            Self::None => Self::Dot,
            Self::Dot => Self::Open,
            Self::Open => Self::None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Dot => "Dot (*)",
            Self::Open => "Open (o)",
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Dot => "*",
            Self::Open => "o",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LabelAnchor {
    #[default]
    Center,
    Left,
    Right,
    Above,
    Below,
}

impl LabelAnchor {
    fn latex_opt(self) -> Option<&'static str> {
        match self {
            Self::Center => None,
            Self::Left => Some("left"),
            Self::Right => Some("right"),
            Self::Above => Some("above"),
            Self::Below => Some("below"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ComponentKind {
    #[default]
    Wire,
    Arrow,
    BidirectionalArrow,
    DashedLine,
    DashedArrow,
    DimensionLine,
    Resistor,
    VariableResistor,
    Capacitor,
    Electrolytic,
    Inductor,
    VoltageSource,
    SinusoidalSource,
    CurrentSource,
    ControlledVoltage,
    ControlledCurrent,
    Battery,
    Diode,
    Zener,
    Led,
    Fuse,
    Switch,
    Lamp,
    Ammeter,
    Voltmeter,
}

impl ComponentKind {
    pub const ALL: &'static [Self] = &[
        Self::Wire,
        Self::Resistor,
        Self::VariableResistor,
        Self::Capacitor,
        Self::Electrolytic,
        Self::Inductor,
        Self::VoltageSource,
        Self::SinusoidalSource,
        Self::CurrentSource,
        Self::ControlledVoltage,
        Self::ControlledCurrent,
        Self::Battery,
        Self::Diode,
        Self::Zener,
        Self::Led,
        Self::Fuse,
        Self::Switch,
        Self::Lamp,
        Self::Ammeter,
        Self::Voltmeter,
        Self::Arrow,
        Self::BidirectionalArrow,
        Self::DashedLine,
        Self::DashedArrow,
        Self::DimensionLine,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wire => "Wire",
            Self::Arrow => "Arrow",
            Self::BidirectionalArrow => "Bi-Arrow",
            Self::DashedLine => "Dashed",
            Self::DashedArrow => "Dash Arrow",
            Self::DimensionLine => "Dimension",
            Self::Resistor => "Resistor",
            Self::VariableResistor => "Variable R",
            Self::Electrolytic => "Polar cap",
            Self::ControlledVoltage => "Controlled V",
            Self::ControlledCurrent => "Controlled I",
            Self::Zener => "Zener",
            Self::Fuse => "Fuse",
            Self::Capacitor => "Capacitor",
            Self::Inductor => "Inductor",
            Self::VoltageSource => "Voltage",
            Self::SinusoidalSource => "AC Sine",
            Self::CurrentSource => "Current",
            Self::Battery => "Battery",
            Self::Diode => "Diode",
            Self::Led => "LED",
            Self::Switch => "Switch",
            Self::Lamp => "Lamp",
            Self::Ammeter => "Ammeter",
            Self::Voltmeter => "Voltmeter",
        }
    }

    pub fn latex_token(self) -> &'static str {
        match self {
            Self::Wire => "short",
            Self::Arrow => "->",
            Self::BidirectionalArrow => "<->",
            Self::DashedLine => "dashed",
            Self::DashedArrow => "dashed, ->",
            Self::DimensionLine => "dashed, <->",
            Self::Resistor => "R",
            Self::VariableResistor => "vR",
            Self::Electrolytic => "eC",
            Self::ControlledVoltage => "cV",
            Self::ControlledCurrent => "cI",
            Self::Zener => "zD",
            Self::Fuse => "fuse",
            Self::Capacitor => "C",
            Self::Inductor => "L",
            Self::VoltageSource => "V",
            Self::SinusoidalSource => "sV",
            Self::CurrentSource => "I",
            Self::Battery => "battery1",
            Self::Diode => "D",
            Self::Led => "leD",
            Self::Switch => "cspst",
            Self::Lamp => "lamp",
            Self::Ammeter => "ammeter",
            Self::Voltmeter => "voltmeter",
        }
    }

    pub fn is_circuit_only(self) -> bool {
        !matches!(
            self,
            Self::Wire
                | Self::Arrow
                | Self::BidirectionalArrow
                | Self::DashedLine
                | Self::DashedArrow
                | Self::DimensionLine
        )
    }

    pub fn from_token(token: &str) -> Option<Self> {
        let trimmed = token.trim();
        let lower = trimmed.to_ascii_lowercase();
        match trimmed {
            "R" | "pR" | "sR" => return Some(Self::Resistor),
            "vR" => return Some(Self::VariableResistor),
            "C" | "vC" => return Some(Self::Capacitor),
            "eC" | "cC" | "pC" => return Some(Self::Electrolytic),
            "cV" | "cvsource" => return Some(Self::ControlledVoltage),
            "cI" | "cisource" => return Some(Self::ControlledCurrent),
            "zD" | "zDo" | "zD*" => return Some(Self::Zener),
            "L" | "vL" => return Some(Self::Inductor),
            "V" | "V<" | "V>" | "vsource" => return Some(Self::VoltageSource),
            "sV" | "sV<" | "sV>" | "vsourcesin" => return Some(Self::SinusoidalSource),
            "I" | "I<" | "I>" | "isource" => return Some(Self::CurrentSource),
            "D" | "Do" | "D*" | "sD" => return Some(Self::Diode),
            "leD" | "leDo" | "leD*" => return Some(Self::Led),
            _ => {}
        }
        match lower.as_str() {
            "short" => Some(Self::Wire),
            "resistor" | "american resistor" | "european resistor" => Some(Self::Resistor),
            "variable resistor" => Some(Self::VariableResistor),
            "capacitor" => Some(Self::Capacitor),
            "curved capacitor" | "polar capacitor" | "ecapacitor" => Some(Self::Electrolytic),
            "fuse" => Some(Self::Fuse),
            "zener diode" | "empty zener diode" | "full zener diode" => Some(Self::Zener),
            "controlled voltage source" | "american controlled voltage source" => {
                Some(Self::ControlledVoltage)
            }
            "controlled current source" | "american controlled current source" => {
                Some(Self::ControlledCurrent)
            }
            "inductor" | "american inductor" | "cute inductor" | "european inductor" => {
                Some(Self::Inductor)
            }
            "voltage source"
            | "american voltage source"
            | "european voltage source"
            | "vsource" => Some(Self::VoltageSource),
            "sinusoidal voltage source" | "vsourcesin" | "ac source" => {
                Some(Self::SinusoidalSource)
            }
            "current source"
            | "american current source"
            | "european current source"
            | "isource" => Some(Self::CurrentSource),
            "battery" | "battery1" | "battery2" => Some(Self::Battery),
            "diode" | "empty diode" | "full diode" | "schottky diode" => Some(Self::Diode),
            "led" | "empty led" | "full led" => Some(Self::Led),
            "cspst" | "ospst" | "nos" | "ncs" | "switch" | "closing switch" | "opening switch"
            | "spst" => Some(Self::Switch),
            "lamp" | "bulb" => Some(Self::Lamp),
            "ammeter" | "rmeter" => Some(Self::Ammeter),
            "voltmeter" => Some(Self::Voltmeter),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeKind {
    #[default]
    Ground,
    Vcc,
    Junction,
    OpAmp,
    Npn,
    Pnp,
    Nmos,
    Pmos,
    AndGate,
    OrGate,
    NotGate,
    NandGate,
    NorGate,
    XorGate,
    XnorGate,
    BufferGate,
    Box,
    Circle,
    Text,
    Triangle,
    RightAngle,
    AngleArc,
    PointMarker,
    Router,
    Switch,
    Server,
    Database,
    Cloud,
    ClientHost,
}

impl NodeKind {
    pub const ALL: &'static [Self] = &[
        Self::Ground,
        Self::Vcc,
        Self::Junction,
        Self::OpAmp,
        Self::Npn,
        Self::Pnp,
        Self::Nmos,
        Self::Pmos,
        Self::AndGate,
        Self::OrGate,
        Self::NotGate,
        Self::NandGate,
        Self::NorGate,
        Self::XorGate,
        Self::XnorGate,
        Self::BufferGate,
        Self::Box,
        Self::Circle,
        Self::Text,
        Self::Triangle,
        Self::RightAngle,
        Self::AngleArc,
        Self::PointMarker,
        Self::Router,
        Self::Switch,
        Self::Server,
        Self::Database,
        Self::Cloud,
        Self::ClientHost,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ground => "Ground",
            Self::Vcc => "VCC",
            Self::Junction => "Junction",
            Self::OpAmp => "Op-Amp",
            Self::Npn => "NPN BJT",
            Self::Pnp => "PNP BJT",
            Self::Nmos => "NMOS",
            Self::Pmos => "PMOS",
            Self::AndGate => "AND",
            Self::OrGate => "OR",
            Self::NotGate => "NOT",
            Self::NandGate => "NAND",
            Self::NorGate => "NOR",
            Self::XorGate => "XOR",
            Self::XnorGate => "XNOR",
            Self::BufferGate => "Buffer",
            Self::Box => "Box",
            Self::Circle => "Circle",
            Self::Text => "Label",
            Self::Triangle => "Triangle",
            Self::RightAngle => "Right ∠",
            Self::AngleArc => "Angle θ",
            Self::PointMarker => "Point",
            Self::Router => "Router",
            Self::Switch => "Switch",
            Self::Server => "Server",
            Self::Database => "Database",
            Self::Cloud => "Cloud",
            Self::ClientHost => "Client",
        }
    }

    pub fn latex_token(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Vcc => "vcc",
            Self::Junction => "circ",
            Self::OpAmp => "op amp",
            Self::Npn => "npn",
            Self::Pnp => "pnp",
            Self::Nmos => "nmos",
            Self::Pmos => "pmos",
            Self::AndGate => "and port",
            Self::OrGate => "or port",
            Self::NotGate => "not port",
            Self::NandGate => "nand port",
            Self::NorGate => "nor port",
            Self::XorGate => "xor port",
            Self::XnorGate => "xnor port",
            Self::BufferGate => "buffer port",
            Self::Box => "draw, rectangle",
            Self::Circle => "draw, circle",
            Self::Text => "",
            Self::Triangle => "triangle",
            Self::RightAngle => "right angle",
            Self::AngleArc => "angle arc",
            Self::PointMarker => "point",
            Self::Router => "router",
            Self::Switch => "switch",
            Self::Server => "server",
            Self::Database => "database",
            Self::Cloud => "cloud",
            Self::ClientHost => "client",
        }
    }

    pub fn is_circuit_only(self) -> bool {
        !matches!(
            self,
            Self::Box
                | Self::Circle
                | Self::Text
                | Self::Triangle
                | Self::RightAngle
                | Self::AngleArc
                | Self::PointMarker
                | Self::Router
                | Self::Switch
                | Self::Server
                | Self::Database
                | Self::Cloud
                | Self::ClientHost
        )
    }

    pub fn is_geometry(self) -> bool {
        matches!(
            self,
            Self::Triangle | Self::RightAngle | Self::AngleArc | Self::PointMarker
        )
    }

    pub fn is_network(self) -> bool {
        matches!(
            self,
            Self::Router
                | Self::Switch
                | Self::Server
                | Self::Database
                | Self::Cloud
                | Self::ClientHost
        )
    }

    pub fn is_logic_gate(self) -> bool {
        matches!(
            self,
            Self::AndGate
                | Self::OrGate
                | Self::NotGate
                | Self::NandGate
                | Self::NorGate
                | Self::XorGate
                | Self::XnorGate
                | Self::BufferGate
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CircuitComponent {
    pub kind: ComponentKind,
    pub from: [f32; 2],
    pub to: [f32; 2],
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub current: String,
    #[serde(default)]
    pub voltage: String,
    #[serde(default)]
    pub start_terminal: Terminal,
    #[serde(default)]
    pub end_terminal: Terminal,
    /// How the source spelled this part, such as `sD` for a diode or `pR` for a resistor.
    #[serde(default)]
    pub token: String,
    /// Options the canvas doesn't draw (`mirror`, `color=red`), written back unchanged.
    #[serde(default)]
    pub extras: String,
    /// The label, current and voltage keys as written (`l_`, `i<`, `v^`); empty for the default.
    #[serde(default)]
    pub keys: [String; 3],
}

impl CircuitComponent {
    pub fn new(kind: ComponentKind, from: [f32; 2], to: [f32; 2]) -> Self {
        Self {
            kind,
            from: clamp_point(from),
            to: clamp_point(to),
            label: String::new(),
            current: String::new(),
            voltage: String::new(),
            start_terminal: Terminal::None,
            end_terminal: Terminal::None,
            token: String::new(),
            extras: String::new(),
            keys: Default::default(),
        }
    }

    /// The CircuiTikZ name to write: the original spelling while the kind is unchanged.
    fn latex_name(&self) -> &str {
        if ComponentKind::from_token(&self.token) == Some(self.kind) {
            &self.token
        } else {
            self.kind.latex_token()
        }
    }

    fn key<'a>(&'a self, index: usize, default: &'a str) -> &'a str {
        if self.keys[index].is_empty() {
            default
        } else {
            &self.keys[index]
        }
    }
}

/// An explicit TikZ path has its own dimensions, independent of its label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Outline {
    Circle {
        radius: f32,
        white_fill: bool,
    },
    Rectangle {
        size: [f32; 2],
        dashed: bool,
        gray: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CircuitNode {
    pub kind: NodeKind,
    pub pos: [f32; 2],
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub rotation: i16,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub anchor: LabelAnchor,
    #[serde(default)]
    pub outline: Option<Outline>,
    /// How the source spelled this symbol, such as `vee` or `ocirc`.
    #[serde(default)]
    pub token: String,
    /// Options the canvas doesn't draw, written back unchanged.
    #[serde(default)]
    pub extras: String,
}

impl CircuitNode {
    pub fn new(kind: NodeKind, pos: [f32; 2]) -> Self {
        let label = match kind {
            NodeKind::Box => "Block".into(),
            NodeKind::Circle => "S_0".into(),
            NodeKind::Text => "$V_{out}$".into(),
            NodeKind::Vcc => "+5V".into(),
            NodeKind::AngleArc => "$\\theta$".into(),
            NodeKind::PointMarker => "$P$".into(),
            NodeKind::Router => "Router".into(),
            NodeKind::Switch => "Switch".into(),
            NodeKind::Server => "Server".into(),
            NodeKind::Database => "DB".into(),
            NodeKind::Cloud => "Internet".into(),
            NodeKind::ClientHost => "Client".into(),
            _ => String::new(),
        };
        Self {
            kind,
            pos: clamp_point(pos),
            label,
            rotation: 0,
            name: String::new(),
            anchor: LabelAnchor::Center,
            outline: None,
            token: String::new(),
            extras: String::new(),
        }
    }

    /// The TikZ options to write: the original spelling while the kind is unchanged.
    fn latex_name(&self) -> String {
        let known = !self.token.is_empty() && node_options(&self.token).kind == self.kind;
        let mut name = if known {
            &self.token
        } else {
            self.kind.latex_token()
        }
        .to_owned();
        if !self.extras.is_empty() {
            if !name.is_empty() {
                name.push_str(", ");
            }
            name.push_str(&self.extras);
        }
        name
    }

    fn box_size(&self) -> [f32; 2] {
        let text = display_label(&self.label);
        let columns = text
            .lines()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or_default();
        [
            (columns as f32 * 0.15 + 0.55).clamp(1.3, 3.6),
            0.76 + 0.28 * text.lines().count().saturating_sub(1) as f32,
        ]
    }

    pub fn is_caption(&self) -> bool {
        self.kind == NodeKind::Text && self.label.trim_start().starts_with("\\scriptsize")
    }

    /// Resolve a CircuiTikZ named pin anchor (e.g. `in 1`, `in 2`, `out`, `+`, `-`).
    pub fn pin_position(&self, pin: &str) -> Option<[f32; 2]> {
        let key = pin.trim().to_ascii_lowercase();
        let local = match self.kind {
            NodeKind::AndGate
            | NodeKind::OrGate
            | NodeKind::NandGate
            | NodeKind::NorGate
            | NodeKind::XorGate
            | NodeKind::XnorGate => match key.as_str() {
                "in 1" | "bin 1" => [-0.90, 0.24],
                "in 2" | "bin 2" => [-0.90, -0.24],
                "out" | "bout" => [0.95, 0.0],
                _ => return None,
            },
            NodeKind::NotGate | NodeKind::BufferGate => match key.as_str() {
                "in" | "in 1" | "bin" => [-0.80, 0.0],
                "out" | "bout" => [0.90, 0.0],
                _ => return None,
            },
            NodeKind::OpAmp => match key.as_str() {
                "-" | "in 1" => [-1.0, 0.5],
                "+" | "in 2" => [-1.0, -0.5],
                "out" => [1.0, 0.0],
                _ => return None,
            },
            NodeKind::Npn | NodeKind::Nmos => match key.as_str() {
                "b" | "g" | "base" | "gate" => [-0.75, 0.0],
                "c" | "d" | "collector" | "drain" => [0.25, 0.75],
                "e" | "s" | "emitter" | "source" => [0.25, -0.75],
                _ => return None,
            },
            // P-type devices are drawn with the emitter or source on top.
            NodeKind::Pnp | NodeKind::Pmos => match key.as_str() {
                "b" | "g" | "base" | "gate" => [-0.75, 0.0],
                "e" | "s" | "emitter" | "source" => [0.25, 0.75],
                "c" | "d" | "collector" | "drain" => [0.25, -0.75],
                _ => return None,
            },
            NodeKind::Box => {
                let [w, h] = self.box_size();
                match key.as_str() {
                    "east" => [w / 2., 0.],
                    "west" => [-w / 2., 0.],
                    "north" => [0., h / 2.],
                    "south" => [0., -h / 2.],
                    _ => return None,
                }
            }
            _ => match key.as_str() {
                "east" => [0.6, 0.0],
                "west" => [-0.6, 0.0],
                "north" => [0.0, 0.4],
                "south" => [0.0, -0.4],
                _ => return None,
            },
        };
        let rad = (self.rotation as f32).to_radians();
        let (sin, cos) = rad.sin_cos();
        Some(clamp_point([
            self.pos[0] + local[0] * cos - local[1] * sin,
            self.pos[1] + local[0] * sin + local[1] * cos,
        ]))
    }

    /// Names accepted by CircuiTikZ, in physical pin order.
    pub fn pin_names(&self) -> &'static [&'static str] {
        match self.kind {
            NodeKind::NotGate | NodeKind::BufferGate => &["in", "out"],
            kind if kind.is_logic_gate() => &["in 1", "in 2", "out"],
            NodeKind::OpAmp => &["-", "+", "out"],
            NodeKind::Npn | NodeKind::Pnp => &["B", "C", "E"],
            NodeKind::Nmos | NodeKind::Pmos => &["G", "D", "S"],
            _ => &[],
        }
    }

    pub fn pin_points(&self) -> Vec<[f32; 2]> {
        if matches!(self.outline, Some(Outline::Rectangle { .. })) {
            return Vec::new();
        }
        if self.pin_names().is_empty() {
            return vec![self.pos];
        }
        self.pin_names()
            .iter()
            .filter_map(|pin| self.pin_position(pin))
            .collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CircuitDiagram {
    pub kind: DiagramKind,
    #[serde(default)]
    pub env_options: String,
    #[serde(default)]
    pub preamble: String,
    #[serde(default)]
    pub postamble: String,
    pub components: Vec<CircuitComponent>,
    pub nodes: Vec<CircuitNode>,
    /// Unsupported TikZ/CircuiTikZ statements and comments preserved verbatim on round-trip.
    #[serde(default)]
    pub raw_lines: Vec<String>,
}

/// Colors used when exporting SVGs so diagrams blend with the active app theme.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SvgPalette {
    pub bg: String,
    pub surface: String,
    pub ink: String,
    pub muted: String,
    pub accent: String,
    pub grid: String,
    pub show_grid: bool,
}

impl SvgPalette {
    pub fn default_for(dark_mode: bool) -> Self {
        if dark_mode {
            Self {
                bg: "#161b22".into(),
                surface: "#1f2630".into(),
                ink: "#e6edf3".into(),
                muted: "#9fb0c4".into(),
                accent: "#58a6ff".into(),
                grid: "#262e3a".into(),
                show_grid: false,
            }
        } else {
            Self {
                bg: "#f5f2ea".into(),
                surface: "#ece8dd".into(),
                ink: "#1f2937".into(),
                muted: "#4b5563".into(),
                accent: "#0969da".into(),
                grid: "#ddd7c9".into(),
                show_grid: false,
            }
        }
    }
}

pub struct CircuitTemplate {
    pub name: &'static str,
    pub kind: DiagramKind,
    pub source: &'static str,
}

pub const TEMPLATES: &[CircuitTemplate] = &[
    CircuitTemplate {
        name: "RC Low-Pass Filter",
        kind: DiagramKind::Circuitikz,
        source: "\\begin{circuitikz}\n  \\draw (0,0) to[sV, l=$V_{in}$] (0,3);\n  \\draw (0,3) to[R, l=$R_1$] (4,3);\n  \\draw (4,3) to[C, l=$C_1$, *-*] (4,0);\n  \\draw (4,0) -- (0,0);\n  \\draw (4,3) to[short, -o] (6,3);\n  \\draw (4,0) node[ground] {};\n  \\node at (6.5,3) {$V_{out}$};\n\\end{circuitikz}",
    },
    CircuitTemplate {
        name: "Voltage Divider",
        kind: DiagramKind::Circuitikz,
        source: "\\begin{circuitikz}\n  \\draw (0,0) to[V, l=$V_s$] (0,4);\n  \\draw (0,4) -- (3,4);\n  \\draw (3,4) to[R, l=$R_1$, -*] (3,2);\n  \\draw (3,2) to[R, l=$R_2$] (3,0);\n  \\draw (3,0) -- (0,0);\n  \\draw (3,2) to[short, -o] (5,2);\n  \\draw (0,0) node[ground] {};\n  \\node at (5.5,2) {$V_{out}$};\n\\end{circuitikz}",
    },
    CircuitTemplate {
        name: "XOR Logic Gate",
        kind: DiagramKind::Circuitikz,
        source: "\\begin{circuitikz}\n  \\draw (0,0) node[xor port] (my_xor) {};\n  \\draw (my_xor.in 1) -- ++(-0.5,0) node[left] {A};\n  \\draw (my_xor.in 2) -- ++(-0.5,0) node[left] {B};\n  \\draw (my_xor.out) -- ++(0.5,0) node[right] {Y};\n\\end{circuitikz}",
    },
    CircuitTemplate {
        name: "Inverting Op-Amp",
        kind: DiagramKind::Circuitikz,
        source: "\\begin{circuitikz}\n  \\draw (0,2.5) to[R, l=$R_{in}$, o-*] (3,2.5);\n  \\draw (3,2.5) -- (3,4);\n  \\draw (3,4) to[R, l=$R_f$] (6,4);\n  \\draw (6,4) to[short, -*] (6,2);\n  \\draw (4,2) node[op amp] (A) {};\n  \\draw (A.out) -- (6,2);\n  \\draw (3,1.5) -- (3,0.5);\n  \\draw (3,0.5) node[ground] {};\n  \\draw (6,2) to[short, -o] (7.5,2);\n  \\node at (-0.5,2.5) {$V_{in}$};\n  \\node at (8,2) {$V_{out}$};\n\\end{circuitikz}",
    },
    CircuitTemplate {
        name: "RLC Series Circuit",
        kind: DiagramKind::Circuitikz,
        source: "\\begin{circuitikz}\n  \\draw (0,0) to[sV, l=$V(t)$, i=$I(t)$] (0,3);\n  \\draw (0,3) to[R, l=$R$] (3,3);\n  \\draw (3,3) to[L, l=$L$] (6,3);\n  \\draw (6,3) to[C, l=$C$] (6,0);\n  \\draw (6,0) -- (0,0);\n  \\draw (0,0) node[ground] {};\n\\end{circuitikz}",
    },
    CircuitTemplate {
        name: "Half-Wave Rectifier",
        kind: DiagramKind::Circuitikz,
        source: "\\begin{circuitikz}\n  \\draw (0,0) to[sV, l=$V_{ac}$] (0,3);\n  \\draw (0,3) to[D, l=$D_1$] (3.5,3);\n  \\draw (3.5,3) to[C, l=$C_f$, *-*] (3.5,0);\n  \\draw (3.5,3) -- (6,3);\n  \\draw (6,3) to[R, l=$R_L$] (6,0);\n  \\draw (6,0) -- (0,0);\n  \\draw (0,0) node[ground] {};\n\\end{circuitikz}",
    },
    CircuitTemplate {
        name: "Feedback Control Loop (TikZ)",
        kind: DiagramKind::Tikz,
        source: "\\begin{tikzpicture}\n  \\node[draw, circle] at (0,2) {$+$};\n  \\node[draw, rectangle] at (2.5,2) {Controller};\n  \\node[draw, rectangle] at (6,2) {Plant $G(s)$};\n  \\node[draw, rectangle] at (4.25,0) {Sensor $H(s)$};\n  \\draw[->] (-1.5,2) -- (-0.5,2);\n  \\draw[->] (0.5,2) -- (1.5,2);\n  \\draw[->] (3.5,2) -- (5,2);\n  \\draw[->] (7,2) -- (8.5,2);\n  \\draw (7.5,2) -- (7.5,0);\n  \\draw[->] (7.5,0) -- (5.25,0);\n  \\draw (3.25,0) -- (0,0);\n  \\draw[->] (0,0) -- (0,1.5);\n\\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Right Triangle & Altitude (Geometry)",
        kind: DiagramKind::Tikz,
        source: "\\begin{tikzpicture}\n  \\draw (0,0) -- (5,0);\n  \\draw (5,0) -- (5,3);\n  \\draw (0,0) -- (5,3);\n  \\draw[dashed] (5,0) -- (3.68,2.21);\n  \\draw (5,0) node[right angle] {};\n  \\draw (0,0) node[angle arc] {$\\theta$};\n  \\draw (0,0) node[point] {$A$};\n  \\draw (5,0) node[point] {$B$};\n  \\draw (5,3) node[point] {$C$};\n  \\draw[dashed, <->] (0,-0.6) -- node[midway, above] {$a = 5$} (5,-0.6);\n\\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Free-Body Force Diagram (Geometry)",
        kind: DiagramKind::Tikz,
        source: "\\begin{tikzpicture}\n  \\node[draw, rectangle] at (2,2) {$m$};\n  \\draw[->] (2,2.4) -- node[midway, above] {$\\vec{N}$} (2,4);\n  \\draw[->] (2,1.6) -- node[midway, above] {$m\\vec{g}$} (2,0);\n  \\draw[->] (2.7,2) -- node[midway, above] {$\\vec{F}$} (4.8,2);\n  \\draw[dashed, ->] (1.3,2) -- node[midway, above] {$\\vec{f}_k$} (-0.5,2);\n\\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Client–Router–Server (Network)",
        kind: DiagramKind::Tikz,
        source: "\\begin{tikzpicture}\n  \\draw (0,2) node[client] (c1) {Client};\n  \\draw (3,2) node[router] (r1) {Gateway};\n  \\draw (6,2) node[switch] (sw1) {Core SW};\n  \\draw (9,3) node[server] (s1) {API};\n  \\draw (9,1) node[database] (db1) {SQLite};\n  \\draw[->] (0.7,2) -- node[midway, above] {HTTPS} (2.3,2);\n  \\draw[<->] (3.7,2) -- (5.2,2);\n  \\draw[->] (6.8,2.2) -- (8.3,3);\n  \\draw[dashed, <->] (6.8,1.8) -- (8.3,1);\n\\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Cloud Web Cluster (Network)",
        kind: DiagramKind::Tikz,
        source: "\\begin{tikzpicture}\n  \\draw (0,2) node[cloud] (net) {Internet};\n  \\draw (3,2) node[router] (lb) {Edge LB};\n  \\draw (6,3.2) node[server] (app1) {Node 1};\n  \\draw (6,0.8) node[server] (app2) {Node 2};\n  \\draw (9,2) node[database] (db) {Primary DB};\n  \\draw[->] (0.9,2) -- (2.3,2);\n  \\draw[->] (3.7,2.2) -- (5.2,3.2);\n  \\draw[->] (3.7,1.8) -- (5.2,0.8);\n  \\draw[dashed, ->] (6.8,3.0) -- (8.3,2.2);\n  \\draw[dashed, ->] (6.8,1.0) -- (8.3,1.8);\n\\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Commutative square",
        kind: DiagramKind::Tikz,
        source: r"\begin{tikzpicture}
\node at (0,3) {$A$};
\node at (4,3) {$B$};
\node at (0,0) {$C$};
\node at (4,0) {$D$};
\draw[->] (0.35,3) -- node[midway, above] {$f$} (3.65,3);
\draw[->] (0.35,0) -- node[midway, above] {$g$} (3.65,0);
\draw[->] (0,2.65) -- (0,0.35);
\draw[->] (4,2.65) -- (4,0.35);
\node at (-0.32,1.5) {$u$};
\node at (4.32,1.5) {$v$};
\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Binary decision tree",
        kind: DiagramKind::Tikz,
        source: r"\begin{tikzpicture}
\node[draw, rectangle] at (3,4) {Test};
\node[draw, rectangle] at (1,2) {Review};
\node[draw, rectangle] at (5,2) {Accept};
\node[draw, rectangle] at (0,0) {Reject};
\node[draw, rectangle] at (2,0) {Accept};
\draw[->] (3,3.62) -- (1,2.38);
\draw[->] (3,3.62) -- (5,2.38);
\draw[->] (1,1.62) -- (0,0.38);
\draw[->] (1,1.62) -- (2,0.38);
\node at (1.6,3.2) {No};
\node at (4.4,3.2) {Yes};
\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "State machine",
        kind: DiagramKind::Tikz,
        source: r"\begin{tikzpicture}
\node[draw, circle] at (0,1) {$S_0$};
\node[draw, circle] at (4,1) {$S_1$};
\draw[->] (-1.8,1) -- (-0.5,1);
\draw[->] (0.46,1.2) -- node[midway, above] {start} (3.54,1.2);
\draw[->] (3.54,0.8) -- (0.46,0.8);
\node at (2,0.52) {reset};
\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Quantum · Bell pair",
        kind: DiagramKind::Tikz,
        source: r"\begin{tikzpicture}
\node at (0,2) {$|0\rangle$};
\node at (0,0) {$|0\rangle$};
\draw (0.5,2) -- (1.35,2);
\node[draw, rectangle] at (2,2) {H};
\draw (2.65,2) -- (4,2) -- (6,2);
\draw (4,2) node[circ] {};
\draw (4,2) -- (4,0.42);
\node[draw, circle] at (4,0) {$+$};
\draw (0.5,0) -- (3.58,0);
\draw (4.42,0) -- (6,0);
\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Digital timing",
        kind: DiagramKind::Tikz,
        source: r"\begin{tikzpicture}
\node at (-0.6,2.5) {CLK};
\node at (-0.6,0.5) {Q};
\draw (0,2) -- (1,2) -- (1,3) -- (2,3) -- (2,2) -- (3,2) -- (3,3) -- (4,3) -- (4,2) -- (5,2) -- (5,3) -- (6,3) -- (6,2) -- (7,2);
\draw (0,0) -- (1,0) -- (1,1) -- (3,1) -- (3,0) -- (5,0) -- (5,1) -- (7,1);
\draw[dashed] (1,3.3) -- (1,-0.3);
\draw[dashed] (3,3.3) -- (3,-0.3);
\draw[dashed] (5,3.3) -- (5,-0.3);
\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "3D · wireframe cube",
        kind: DiagramKind::Tikz,
        source: r"\begin{tikzpicture}
\draw (0,0) -- (3,0) -- (3,3) -- (0,3) -- (0,0);
\draw (0,3) -- (1.5,4) -- (4.5,4) -- (3,3);
\draw (3,0) -- (4.5,1) -- (4.5,4);
\draw[dashed] (0,0) -- (1.5,1) -- (4.5,1);
\draw[dashed] (1.5,1) -- (1.5,4);
\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Chemistry · benzene",
        kind: DiagramKind::Tikz,
        source: r"\begin{tikzpicture}
\draw (0,2) -- (1,3.73) -- (3,3.73) -- (4,2) -- (3,0.27) -- (1,0.27) -- (0,2);
\draw (1.15,3.48) -- (2.85,3.48);
\draw (3.71,2) -- (2.86,0.53);
\draw (1.14,0.53) -- (0.29,2);
\end{tikzpicture}",
    },
    CircuitTemplate {
        name: "Karnaugh map · XOR",
        kind: DiagramKind::Tikz,
        source: r"\begin{tikzpicture}
\draw (0,0) -- (3,0) -- (3,2) -- (0,2) -- (0,0);
\draw (1.5,0) -- (1.5,2);
\draw (0,1) -- (3,1);
\node at (-0.5,2.5) {A / B};
\node at (0.75,2.5) {0};
\node at (2.25,2.5) {1};
\node at (-0.5,1.5) {0};
\node at (-0.5,0.5) {1};
\node at (0.75,1.5) {0};
\node at (2.25,1.5) {1};
\node at (0.75,0.5) {1};
\node at (2.25,0.5) {0};
\end{tikzpicture}",
    },
];

fn clamp_coord(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let rounded = (value.clamp(-MAX_COORD, MAX_COORD) * 100.0).round() / 100.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}

fn clamp_point(point: [f32; 2]) -> [f32; 2] {
    [clamp_coord(point[0]), clamp_coord(point[1])]
}

pub fn snap_coord(value: f32, step: f32) -> f32 {
    let step = if step > 0.0 && step.is_finite() {
        step
    } else {
        0.5
    };
    clamp_coord((value / step).round() * step)
}

pub fn snap_point(point: [f32; 2], step: f32) -> [f32; 2] {
    [snap_coord(point[0], step), snap_coord(point[1], step)]
}

pub fn fmt_coord(value: f32) -> String {
    let v = clamp_coord(value);
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

fn format_option_value(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.contains([',', '[', ']', '='])
        && !(trimmed.starts_with('{') && trimmed.ends_with('}'))
    {
        format!("{{{trimmed}}}")
    } else {
        trimmed.to_owned()
    }
}

fn unwrap_braces(value: &str) -> &str {
    let trimmed = value.trim();
    if let Some(inner) = trimmed.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        let mut depth = 0i32;
        for (i, ch) in inner.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth < 0 && i < inner.len() {
                        return trimmed;
                    }
                }
                _ => {}
            }
        }
        if depth == 0 {
            return inner;
        }
    }
    trimmed
}

impl CircuitDiagram {
    pub fn empty(kind: DiagramKind) -> Self {
        Self {
            kind,
            ..Default::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty() && self.nodes.is_empty() && self.raw_lines.is_empty()
    }

    pub fn element_count(&self) -> usize {
        self.components.len() + self.nodes.len()
    }

    pub fn parse(default_kind: DiagramKind, source: &str) -> Self {
        let mut diagram = Self::empty(default_kind);
        if source.len() > MAX_DIAGRAM_BYTES {
            diagram
                .raw_lines
                .push("% Diagram exceeds 64 KiB parse limit".into());
            return diagram;
        }

        let (detected_kind, env_opts, preamble, inner, postamble) =
            extract_environment(source, default_kind);
        diagram.kind = detected_kind;
        diagram.env_options = env_opts;
        diagram.preamble = preamble.trim().to_owned();
        diagram.postamble = postamble.trim().to_owned();

        // Track named nodes and `\coordinate (name) at (x,y);` anchors so subsequent
        // `\draw (name.in 1) -- ++(-0.5,0) node[left] {A};` and `\draw (A) to[R] (B);` resolve cleanly.
        let mut named_nodes: HashMap<String, usize> = HashMap::new();
        let mut named_coords: HashMap<String, [f32; 2]> = HashMap::new();

        for stmt in split_statements(inner) {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.starts_with('%') {
                diagram.raw_lines.push(trimmed.to_owned());
                continue;
            }
            if diagram.element_count() >= MAX_ELEMENTS {
                diagram.raw_lines.push(trimmed.to_owned());
                continue;
            }
            if let Some((name, pt)) =
                parse_coordinate_statement(trimmed, &diagram.nodes, &named_nodes, &named_coords)
            {
                named_coords.insert(name, pt);
                continue;
            }
            if let Some(node) =
                parse_node_statement(trimmed, &diagram.nodes, &named_nodes, &named_coords)
            {
                let idx = diagram.nodes.len();
                if !node.name.is_empty() {
                    named_nodes.insert(node.name.clone(), idx);
                }
                diagram.nodes.push(node);
            } else if let Some((comps, nodes)) =
                parse_draw_statement(trimmed, &diagram.nodes, &named_nodes, &mut named_coords)
            {
                if diagram.element_count() + comps.len() + nodes.len() > MAX_ELEMENTS {
                    diagram.raw_lines.push(trimmed.to_owned());
                    continue;
                }
                for comp in comps {
                    if diagram.element_count() < MAX_ELEMENTS {
                        diagram.components.push(comp);
                    }
                }
                for node in nodes {
                    if diagram.element_count() < MAX_ELEMENTS {
                        let idx = diagram.nodes.len();
                        if !node.name.is_empty() {
                            named_nodes.insert(node.name.clone(), idx);
                        }
                        diagram.nodes.push(node);
                    }
                }
            } else {
                diagram.raw_lines.push(trimmed.to_owned());
            }
        }
        diagram
    }

    /// Generate clean, compilable CircuiTikZ / TikZ LaTeX source.
    pub fn to_latex(&self) -> String {
        let use_circuitikz = self.kind == DiagramKind::Circuitikz
            || self.components.iter().any(|c| c.kind.is_circuit_only())
            || self.nodes.iter().any(|n| n.kind.is_circuit_only());
        let env = if use_circuitikz {
            "circuitikz"
        } else {
            "tikzpicture"
        };
        let mut out = String::new();
        if !self.preamble.is_empty() {
            let _ = writeln!(out, "{}", self.preamble);
        }
        if self.env_options.trim().is_empty() {
            let _ = writeln!(out, "\\begin{{{env}}}");
        } else {
            let _ = writeln!(out, "\\begin{{{env}}}[{}]", self.env_options.trim());
        }
        // A filled shape would cover the labels on it, so it goes first where it can.
        let (below, rest): (Vec<&String>, Vec<&String>) =
            self.raw_lines.iter().partition(|line| is_backdrop(line));
        for line in below {
            let _ = writeln!(out, "  {line}");
        }
        // Write named pins before paths. A TeX renderer can choose its own symbol
        // dimensions and still terminate the wires exactly on the pin.
        let mut pins = HashMap::new();
        let key = |p: [f32; 2]| p.map(|x| (x * 100.).round() as i32);
        let mut reserved: std::collections::HashSet<String> =
            self.nodes.iter().map(|n| n.name.clone()).collect();
        for (index, node) in self.nodes.iter().enumerate() {
            let x = fmt_coord(node.pos[0]);
            let y = fmt_coord(node.pos[1]);
            let rot = if node.rotation.rem_euclid(360) != 0 {
                format!(", rotate={}", node.rotation.rem_euclid(360))
            } else {
                String::new()
            };
            let mut name = node.name.trim().to_owned();
            if !node.pin_names().is_empty() {
                if name.is_empty() {
                    name = format!("flowpin{index}");
                    while !reserved.insert(name.clone()) {
                        name.push('x');
                    }
                }
                for pin in node.pin_names() {
                    if let Some(p) = node.pin_position(pin) {
                        pins.insert(key(p), format!("{name}.{pin}"));
                    }
                }
            }
            let name_part = if name.is_empty() {
                String::new()
            } else {
                format!(" ({name})")
            };
            let label = node.label.trim();
            if let Some(outline) = &node.outline {
                match outline {
                    Outline::Circle { radius, white_fill } => {
                        let cmd = if *white_fill {
                            "filldraw[white]"
                        } else {
                            "draw"
                        };
                        let _ =
                            writeln!(out, "  \\{cmd} ({x},{y}) circle ({});", fmt_coord(*radius));
                    }
                    Outline::Rectangle {
                        size: [w, h],
                        dashed,
                        gray,
                    } => {
                        let style = match (dashed, gray) {
                            (true, true) => "[dashed,gray]",
                            (true, false) => "[dashed]",
                            (false, true) => "[gray]",
                            _ => "",
                        };
                        let _ = writeln!(
                            out,
                            "  \\draw{style} ({},{}) rectangle ({},{});",
                            fmt_coord(node.pos[0] - w / 2.),
                            fmt_coord(node.pos[1] - h / 2.),
                            fmt_coord(node.pos[0] + w / 2.),
                            fmt_coord(node.pos[1] + h / 2.)
                        );
                    }
                }
                continue;
            }
            match node.kind {
                NodeKind::Box | NodeKind::Circle => {
                    let tok = node.latex_name();
                    let align = if label.contains(r"\\") && !tok.contains("align=") {
                        ", align=center"
                    } else {
                        ""
                    };
                    let _ = writeln!(
                        out,
                        "  \\node[{tok}{rot}{align}]{name_part} at ({x},{y}) {{{label}}};"
                    );
                }
                NodeKind::Text => {
                    let mut opts = Vec::new();
                    if let Some(a) = node.anchor.latex_opt() {
                        opts.push(a.to_owned());
                    }
                    if node.rotation.rem_euclid(360) != 0 {
                        opts.push(format!("rotate={}", node.rotation.rem_euclid(360)));
                    }
                    if !node.extras.is_empty() {
                        opts.push(node.extras.clone());
                    }
                    if opts.is_empty() {
                        let _ = writeln!(out, "  \\node{name_part} at ({x},{y}) {{{label}}};");
                    } else {
                        let _ = writeln!(
                            out,
                            "  \\node[{}]{name_part} at ({x},{y}) {{{label}}};",
                            opts.join(", ")
                        );
                    }
                }
                _ => {
                    let tok = node.latex_name();
                    let _ = writeln!(
                        out,
                        "  \\draw ({x},{y}) node[{tok}{rot}]{name_part} {{{label}}};"
                    );
                }
            }
        }
        let coord = |p: [f32; 2]| {
            pins.get(&key(p))
                .cloned()
                .unwrap_or_else(|| format!("{},{}", fmt_coord(p[0]), fmt_coord(p[1])))
        };
        for comp in &self.components {
            let from = coord(comp.from);
            let to = coord(comp.to);
            match comp.kind {
                ComponentKind::Arrow
                | ComponentKind::BidirectionalArrow
                | ComponentKind::DashedLine
                | ComponentKind::DashedArrow
                | ComponentKind::DimensionLine => {
                    let style = comp.kind.latex_token();
                    if comp.label.trim().is_empty() {
                        let _ = writeln!(out, "  \\draw[{style}] ({from}) -- ({to});");
                    } else {
                        let _ = writeln!(
                            out,
                            "  \\draw[{style}] ({from}) -- node[midway, above] {{{}}} ({to});",
                            comp.label.trim()
                        );
                    }
                }
                ComponentKind::Wire
                    if comp.label.trim().is_empty()
                        && comp.current.trim().is_empty()
                        && comp.voltage.trim().is_empty()
                        && comp.extras.is_empty()
                        && comp.start_terminal == Terminal::None
                        && comp.end_terminal == Terminal::None =>
                {
                    let _ = writeln!(out, "  \\draw ({from}) -- ({to});");
                }
                _ => {
                    let mut opts = vec![comp.latex_name().to_owned()];
                    if !comp.label.trim().is_empty() {
                        opts.push(format!(
                            "{}={}",
                            comp.key(0, "l"),
                            format_option_value(&comp.label)
                        ));
                    }
                    if !comp.current.trim().is_empty() {
                        opts.push(format!(
                            "{}={}",
                            comp.key(1, "i"),
                            format_option_value(&comp.current)
                        ));
                    }
                    if !comp.voltage.trim().is_empty() {
                        opts.push(format!(
                            "{}={}",
                            comp.key(2, "v"),
                            format_option_value(&comp.voltage)
                        ));
                    }
                    if comp.start_terminal != Terminal::None || comp.end_terminal != Terminal::None
                    {
                        opts.push(format!(
                            "{}-{}",
                            comp.start_terminal.code(),
                            comp.end_terminal.code()
                        ));
                    }
                    if !comp.extras.is_empty() {
                        opts.push(comp.extras.clone());
                    }
                    let _ = writeln!(out, "  \\draw ({from}) to[{}] ({to});", opts.join(", "));
                }
            }
        }
        for line in rest {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                let _ = writeln!(out, "  {trimmed}");
            }
        }
        let _ = write!(out, "\\end{{{env}}}");
        if !self.postamble.is_empty() {
            let _ = write!(out, "\n{}", self.postamble);
        }
        out
    }

    /// Generate a standalone compilable `.tex` document.
    pub fn to_standalone_tex(&self) -> String {
        if self.preamble.contains("\\documentclass") {
            let mut s = self.to_latex();
            s.push('\n');
            return s;
        }
        format!(
            "\\documentclass[border=8pt]{{standalone}}\n\\usepackage{{circuitikz}}\n\\begin{{document}}\n{}\n\\end{{document}}\n",
            self.to_latex()
        )
    }

    /// Compute `(min_xy, max_xy)` bounding box in TikZ world units.
    pub fn bounds(&self) -> ([f32; 2], [f32; 2]) {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut include = |x: f32, y: f32, pad_x: f32, pad_y: f32| {
            min_x = min_x.min(x - pad_x);
            min_y = min_y.min(y - pad_y);
            max_x = max_x.max(x + pad_x);
            max_y = max_y.max(y + pad_y);
        };
        for comp in &self.components {
            include(comp.from[0], comp.from[1], 0.55, 0.55);
            include(comp.to[0], comp.to[1], 0.55, 0.55);
        }
        for node in &self.nodes {
            if let Some(outline) = &node.outline {
                match outline {
                    Outline::Circle { radius, .. } => {
                        include(node.pos[0], node.pos[1], *radius, *radius)
                    }
                    Outline::Rectangle { size, .. } => {
                        include(node.pos[0], node.pos[1], size[0] * 0.5, size[1] * 0.5)
                    }
                }
                continue;
            }
            let (px, py) = match node.kind {
                NodeKind::OpAmp | NodeKind::Box | NodeKind::Cloud => (1.15, 0.85),
                k if k.is_logic_gate() || k.is_network() => (1.10, 0.75),
                NodeKind::Npn
                | NodeKind::Pnp
                | NodeKind::Nmos
                | NodeKind::Pmos
                | NodeKind::Circle
                | NodeKind::Triangle => (0.85, 0.85),
                NodeKind::Text | NodeKind::PointMarker => (0.45, 0.35),
                _ => (0.60, 0.65),
            };
            include(node.pos[0], node.pos[1], px, py);
        }
        if !min_x.is_finite() {
            return ([-1.0, -1.0], [7.0, 4.0]);
        }
        ([min_x, min_y], [max_x, max_y])
    }

    /// Place small captions beside the lead they describe. Never rewrite the
    /// source coordinate, as the user may be editing the original TikZ too.
    pub fn draw_node(&self, node: &CircuitNode, out: &mut Vec<DrawCmd>) {
        let first = out.len();
        node_primitives(node, out);
        if node.kind != NodeKind::Text {
            return;
        }
        let Some(DrawCmd::Text {
            pos,
            size,
            align,
            style,
            ..
        }) = out.get_mut(first)
        else {
            return;
        };
        if matches!(node.anchor, LabelAnchor::Left | LabelAnchor::Right) {
            let side = if node.anchor == LabelAnchor::Left {
                -1.
            } else {
                1.
            };
            for border in &self.nodes {
                if let Some(Outline::Rectangle { size, .. }) = border.outline
                    && (border.pos[1] - pos[1]).abs() <= size[1] / 2.
                {
                    let edge = border.pos[0] + side * size[0] / 2.;
                    if (pos[0] - edge).abs() < 0.33 {
                        pos[0] = edge + side * 0.16;
                    }
                }
            }
        }
        if !node.is_caption() {
            return;
        }
        *size = 0.205;
        *style = StrokeStyle::Secondary;
        if node.anchor != LabelAnchor::Center {
            if matches!(node.anchor, LabelAnchor::Left | LabelAnchor::Right) {
                pos[1] += 0.17;
            }
            return;
        }
        if let Some(gate) = self
            .nodes
            .iter()
            .find(|n| n.kind.is_logic_gate() && n.pos == node.pos)
        {
            if matches!(gate.kind, NodeKind::NotGate | NodeKind::BufferGate) {
                pos[0] -= 0.16;
                *size = 0.155;
            }
            return;
        }
        // A label beside a vertical bus is aligned away from its nearest line.
        let [x, y] = node.pos;
        if let Some(wire) = self
            .components
            .iter()
            .filter(|c| {
                c.kind == ComponentKind::Wire
                    && c.from[0] == c.to[0]
                    && (x - c.from[0]).abs() < 0.48
                    && (c.from[1].min(c.to[1])..=c.from[1].max(c.to[1])).contains(&y)
            })
            .min_by(|a, b| (x - a.from[0]).abs().total_cmp(&(x - b.from[0]).abs()))
        {
            let left = x < wire.from[0];
            *align = if left {
                TextAlign::Right
            } else {
                TextAlign::Left
            };
            pos[0] = wire.from[0] + if left { -0.15 } else { 0.15 };
        }
    }

    /// Emit all schematic vector drawing commands in TikZ world coordinates.
    pub fn primitives(&self) -> Vec<DrawCmd> {
        let mut out = Vec::with_capacity(self.components.len() * 6 + self.nodes.len() * 8);
        for comp in &self.components {
            component_primitives(comp, &mut out);
        }
        for node in &self.nodes {
            self.draw_node(node, &mut out);
        }
        out
    }

    /// Render the diagram as a self-contained SVG string with default light/dark theme.
    pub fn to_svg(&self, dark_mode: bool) -> Result<String> {
        self.to_svg_with_palette(&SvgPalette::default_for(dark_mode))
    }

    /// Render the diagram as an SVG whose background and colors match `palette`.
    pub fn to_svg_with_palette(&self, palette: &SvgPalette) -> Result<String> {
        ensure!(
            self.element_count() <= MAX_ELEMENTS,
            "Diagram exceeds maximum element limit"
        );
        let (min, max) = self.bounds();
        let pad = 0.45;
        let world_w = (max[0] - min[0] + pad * 2.0).max(3.5);
        let world_h = (max[1] - min[1] + pad * 2.0).max(1.8);
        let scale = 60.0_f32.min(3200.0 / world_w).min(2400.0 / world_h);
        let width = (world_w * scale).clamp(220.0, 3200.0);
        let height = (world_h * scale).clamp(110.0, 2400.0);
        let origin_x = (-min[0] + pad) * scale;
        let origin_y = (max[1] + pad) * scale;
        let map =
            |pt: [f32; 2]| -> (f32, f32) { (origin_x + pt[0] * scale, origin_y - pt[1] * scale) };

        let stroke_color = |style: StrokeStyle| -> &str {
            match style {
                StrokeStyle::Wire | StrokeStyle::Component | StrokeStyle::Label => &palette.ink,
                StrokeStyle::Secondary => &palette.muted,
                StrokeStyle::Accent => &palette.accent,
            }
        };
        let fill_color = |style: FillStyle| -> &str {
            match style {
                FillStyle::Background => &palette.bg,
                FillStyle::Surface => &palette.surface,
                FillStyle::Ink => &palette.ink,
                FillStyle::Accent => &palette.accent,
            }
        };

        let mut svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\" font-family=\"Inter, sans-serif\">"
        );
        let _ = write!(
            svg,
            "<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>",
            palette.bg
        );

        if palette.show_grid {
            let gx0 = (min[0] - pad).floor() as i32;
            let gx1 = (max[0] + pad).ceil() as i32;
            let gy0 = (min[1] - pad).floor() as i32;
            let gy1 = (max[1] + pad).ceil() as i32;
            if (gx1 - gx0).abs() <= 60 && (gy1 - gy0).abs() <= 60 {
                let _ = write!(svg, "<g fill=\"{}\">", palette.grid);
                for gx in gx0..=gx1 {
                    for gy in gy0..=gy1 {
                        let (sx, sy) = map([gx as f32, gy as f32]);
                        let _ = write!(svg, "<circle cx=\"{sx:.1}\" cy=\"{sy:.1}\" r=\"1.3\"/>");
                    }
                }
                svg.push_str("</g>");
            }
        }

        for cmd in self.primitives() {
            match cmd {
                DrawCmd::Line {
                    a,
                    b,
                    width: w,
                    style,
                } => {
                    let (x1, y1) = map(a);
                    let (x2, y2) = map(b);
                    let _ = write!(
                        svg,
                        "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>",
                        stroke_color(style),
                        w * 1.15
                    );
                }
                DrawCmd::Polyline {
                    points,
                    width: w,
                    closed,
                    fill,
                    stroke,
                } => {
                    if points.is_empty() {
                        continue;
                    }
                    let pts: String = points
                        .iter()
                        .map(|&p| {
                            let (x, y) = map(p);
                            format!("{x:.2},{y:.2}")
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    let fill_attr = fill.map(fill_color).unwrap_or("none");
                    let stroke_attr = stroke.map(stroke_color).unwrap_or("none");
                    let tag = if closed { "polygon" } else { "polyline" };
                    let _ = write!(
                        svg,
                        "<{tag} points=\"{pts}\" fill=\"{fill_attr}\" stroke=\"{stroke_attr}\" stroke-width=\"{:.2}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>",
                        w * 1.15
                    );
                }
                DrawCmd::Circle {
                    center,
                    radius,
                    width: w,
                    fill,
                    stroke,
                } => {
                    let (cx, cy) = map(center);
                    let r = radius * scale;
                    let fill_attr = fill.map(fill_color).unwrap_or("none");
                    let stroke_attr = stroke.map(stroke_color).unwrap_or("none");
                    let _ = write!(
                        svg,
                        "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{r:.2}\" fill=\"{fill_attr}\" stroke=\"{stroke_attr}\" stroke-width=\"{:.2}\"/>",
                        w * 1.15
                    );
                }
                DrawCmd::Rect {
                    center,
                    size,
                    rounding,
                    width: w,
                    fill,
                    stroke,
                } => {
                    let (cx, cy) = map(center);
                    let rw = size[0] * scale;
                    let rh = size[1] * scale;
                    let rx = rounding * scale;
                    let fill_attr = fill.map(fill_color).unwrap_or("none");
                    let stroke_attr = stroke.map(stroke_color).unwrap_or("none");
                    let _ = write!(
                        svg,
                        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{rw:.2}\" height=\"{rh:.2}\" rx=\"{rx:.2}\" fill=\"{fill_attr}\" stroke=\"{stroke_attr}\" stroke-width=\"{:.2}\"/>",
                        cx - rw * 0.5,
                        cy - rh * 0.5,
                        w * 1.15
                    );
                }
                DrawCmd::Text {
                    pos,
                    text,
                    size,
                    align,
                    style,
                } => {
                    let (x, y) = map(pos);
                    let px = (size * scale * 0.85).clamp(if size < 0.2 { 7.5 } else { 10.0 }, 26.0);
                    let anchor = match align {
                        TextAlign::Center => "middle",
                        TextAlign::Left => "start",
                        TextAlign::Right => "end",
                    };
                    let _ = write!(
                        svg,
                        "<text x=\"{x:.2}\" y=\"{:.2}\" fill=\"{}\" font-size=\"{px:.1}\" text-anchor=\"{anchor}\">{}</text>",
                        y + px * 0.35,
                        stroke_color(style),
                        label_runs(&text)
                            .iter()
                            .map(|(run, level)| {
                                let run = crate::diagrams::escape_xml(run);
                                // Shift with dy, which every SVG renderer supports.
                                match level {
                                    0 => run,
                                    level => {
                                        let dy = -f32::from(*level) * px * 0.3;
                                        let small = px * 0.72;
                                        format!(
                                            "<tspan dy=\"{dy:.1}\" font-size=\"{small:.1}\">{run}</tspan><tspan dy=\"{:.1}\">\u{200b}</tspan>",
                                            -dy
                                        )
                                    }
                                }
                            })
                            .collect::<String>()
                    );
                }
            }
        }

        if self.components.is_empty() && self.nodes.is_empty() {
            let msg = if self.raw_lines.is_empty() {
                "Empty diagram — double-click to edit on canvas"
            } else {
                "Custom TikZ source — double-click to open canvas"
            };
            let _ = write!(
                svg,
                "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"{}\" font-size=\"14\" text-anchor=\"middle\">{}</text>",
                width * 0.5,
                height * 0.5,
                palette.muted,
                crate::diagrams::escape_xml(msg)
            );
        }

        svg.push_str("</svg>");
        Ok(svg)
    }
}

// ---------------------------------------------------------------------------
// Shared Vector Schematic Primitives (used by both SVG export and egui canvas)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeStyle {
    Wire,
    Component,
    Label,
    Secondary,
    Accent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillStyle {
    Background,
    Surface,
    Ink,
    Accent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Center,
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub enum DrawCmd {
    Line {
        a: [f32; 2],
        b: [f32; 2],
        width: f32,
        style: StrokeStyle,
    },
    Polyline {
        points: Vec<[f32; 2]>,
        width: f32,
        closed: bool,
        fill: Option<FillStyle>,
        stroke: Option<StrokeStyle>,
    },
    Circle {
        center: [f32; 2],
        radius: f32,
        width: f32,
        fill: Option<FillStyle>,
        stroke: Option<StrokeStyle>,
    },
    Rect {
        center: [f32; 2],
        size: [f32; 2],
        rounding: f32,
        width: f32,
        fill: Option<FillStyle>,
        stroke: Option<StrokeStyle>,
    },
    Text {
        pos: [f32; 2],
        text: String,
        size: f32,
        align: TextAlign,
        style: StrokeStyle,
    },
}

pub fn component_primitives(comp: &CircuitComponent, out: &mut Vec<DrawCmd>) {
    let dx = comp.to[0] - comp.from[0];
    let dy = comp.to[1] - comp.from[1];
    let len = dx.hypot(dy);
    if len < 1e-4 {
        out.push(DrawCmd::Circle {
            center: comp.from,
            radius: 0.08,
            width: 1.5,
            fill: Some(FillStyle::Ink),
            stroke: None,
        });
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let nx = -uy;
    let ny = ux;
    let mid = [
        (comp.from[0] + comp.to[0]) * 0.5,
        (comp.from[1] + comp.to[1]) * 0.5,
    ];
    let pt = |t: f32, n: f32| -> [f32; 2] { [mid[0] + ux * t + nx * n, mid[1] + uy * t + ny * n] };

    let half = (len * 0.32).clamp(0.18, 0.52);
    let mut symbol_half_height: f32;

    match comp.kind {
        ComponentKind::Wire => {
            out.push(DrawCmd::Line {
                a: comp.from,
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            symbol_half_height = 0.10;
        }
        ComponentKind::Arrow | ComponentKind::BidirectionalArrow => {
            out.push(DrawCmd::Line {
                a: comp.from,
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            let head_len = 0.24_f32.min(len * 0.35);
            let head_w = 0.11_f32.min(len * 0.2);
            let tip = comp.to;
            out.push(DrawCmd::Polyline {
                points: vec![
                    tip,
                    [
                        tip[0] - ux * head_len + nx * head_w,
                        tip[1] - uy * head_len + ny * head_w,
                    ],
                    [
                        tip[0] - ux * head_len - nx * head_w,
                        tip[1] - uy * head_len - ny * head_w,
                    ],
                ],
                width: 1.2,
                closed: true,
                fill: Some(FillStyle::Ink),
                stroke: Some(StrokeStyle::Wire),
            });
            if comp.kind == ComponentKind::BidirectionalArrow {
                let tail = comp.from;
                out.push(DrawCmd::Polyline {
                    points: vec![
                        tail,
                        [
                            tail[0] + ux * head_len + nx * head_w,
                            tail[1] + uy * head_len + ny * head_w,
                        ],
                        [
                            tail[0] + ux * head_len - nx * head_w,
                            tail[1] + uy * head_len - ny * head_w,
                        ],
                    ],
                    width: 1.2,
                    closed: true,
                    fill: Some(FillStyle::Ink),
                    stroke: Some(StrokeStyle::Wire),
                });
            }
            symbol_half_height = 0.14;
        }
        ComponentKind::DashedLine | ComponentKind::DashedArrow | ComponentKind::DimensionLine => {
            // Draw crisp dash segments along the vector from -> to.
            let dash = 0.16_f32;
            let gap = 0.10_f32;
            let step = dash + gap;
            let mut s = 0.0_f32;
            while s < len {
                let s1 = (s + dash).min(len);
                out.push(DrawCmd::Line {
                    a: [comp.from[0] + ux * s, comp.from[1] + uy * s],
                    b: [comp.from[0] + ux * s1, comp.from[1] + uy * s1],
                    width: 1.6,
                    style: StrokeStyle::Secondary,
                });
                s += step;
            }
            let head_len = 0.22_f32.min(len * 0.35);
            let head_w = 0.10_f32.min(len * 0.2);
            if matches!(
                comp.kind,
                ComponentKind::DashedArrow | ComponentKind::DimensionLine
            ) {
                let tip = comp.to;
                out.push(DrawCmd::Polyline {
                    points: vec![
                        tip,
                        [
                            tip[0] - ux * head_len + nx * head_w,
                            tip[1] - uy * head_len + ny * head_w,
                        ],
                        [
                            tip[0] - ux * head_len - nx * head_w,
                            tip[1] - uy * head_len - ny * head_w,
                        ],
                    ],
                    width: 1.2,
                    closed: true,
                    fill: Some(FillStyle::Ink),
                    stroke: Some(StrokeStyle::Wire),
                });
            }
            if comp.kind == ComponentKind::DimensionLine {
                let tail = comp.from;
                out.push(DrawCmd::Polyline {
                    points: vec![
                        tail,
                        [
                            tail[0] + ux * head_len + nx * head_w,
                            tail[1] + uy * head_len + ny * head_w,
                        ],
                        [
                            tail[0] + ux * head_len - nx * head_w,
                            tail[1] + uy * head_len - ny * head_w,
                        ],
                    ],
                    width: 1.2,
                    closed: true,
                    fill: Some(FillStyle::Ink),
                    stroke: Some(StrokeStyle::Wire),
                });
                // End witness ticks for engineering dimensioning.
                let tick = 0.16_f32;
                for end in [comp.from, comp.to] {
                    out.push(DrawCmd::Line {
                        a: [end[0] - nx * tick, end[1] - ny * tick],
                        b: [end[0] + nx * tick, end[1] + ny * tick],
                        width: 1.4,
                        style: StrokeStyle::Secondary,
                    });
                }
            }
            symbol_half_height = 0.16;
        }
        ComponentKind::Resistor | ComponentKind::VariableResistor => {
            out.push(DrawCmd::Line {
                a: comp.from,
                b: pt(-half, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(half, 0.0),
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            let amp = (half * 0.42).clamp(0.12, 0.21);
            symbol_half_height = amp;
            let peaks = 6;
            let mut pts = Vec::with_capacity(peaks + 2);
            pts.push(pt(-half, 0.0));
            for i in 0..peaks {
                let frac = (i as f32 + 0.5) / peaks as f32;
                let t = -half + frac * (2.0 * half);
                let side = if i % 2 == 0 { amp } else { -amp };
                pts.push(pt(t, side));
            }
            pts.push(pt(half, 0.0));
            out.push(DrawCmd::Polyline {
                points: pts,
                width: 2.0,
                closed: false,
                fill: None,
                stroke: Some(StrokeStyle::Component),
            });
            if comp.kind == ComponentKind::VariableResistor {
                let (a, b) = (pt(-half * 0.7, -amp - 0.12), pt(half * 0.7, amp + 0.14));
                out.push(DrawCmd::Line {
                    a,
                    b,
                    width: 1.6,
                    style: StrokeStyle::Component,
                });
                out.push(arrow_head(a, b, 0.15));
                symbol_half_height = amp + 0.14;
            }
        }
        ComponentKind::Fuse => {
            let h = 0.13;
            symbol_half_height = h;
            out.push(DrawCmd::Polyline {
                points: vec![pt(-half, -h), pt(half, -h), pt(half, h), pt(-half, h)],
                width: 2.0,
                closed: true,
                fill: Some(FillStyle::Background),
                stroke: Some(StrokeStyle::Component),
            });
            out.push(DrawCmd::Line {
                a: comp.from,
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
        }
        ComponentKind::ControlledVoltage | ComponentKind::ControlledCurrent => {
            let r = (half * 0.85).clamp(0.24, 0.42);
            symbol_half_height = r;
            for (a, b) in [(comp.from, pt(-r, 0.)), (pt(r, 0.), comp.to)] {
                out.push(DrawCmd::Line {
                    a,
                    b,
                    width: 1.8,
                    style: StrokeStyle::Wire,
                });
            }
            out.push(DrawCmd::Polyline {
                points: vec![pt(-r, 0.), pt(0., r), pt(r, 0.), pt(0., -r)],
                width: 2.0,
                closed: true,
                fill: Some(FillStyle::Background),
                stroke: Some(StrokeStyle::Component),
            });
            if comp.kind == ComponentKind::ControlledCurrent {
                let (a, b) = (pt(-r * 0.55, 0.), pt(r * 0.6, 0.));
                out.push(DrawCmd::Line {
                    a,
                    b,
                    width: 1.8,
                    style: StrokeStyle::Component,
                });
                out.push(arrow_head(a, b, 0.13));
            } else {
                let (s, p) = (r * 0.2, r * 0.48);
                for (a, b) in [
                    (pt(p - s, 0.), pt(p + s, 0.)),
                    (pt(p, -s), pt(p, s)),
                    (pt(-p, -s), pt(-p, s)),
                ] {
                    out.push(DrawCmd::Line {
                        a,
                        b,
                        width: 1.6,
                        style: StrokeStyle::Component,
                    });
                }
            }
        }
        ComponentKind::Capacitor | ComponentKind::Electrolytic => {
            let gap = 0.09_f32.min(len * 0.12);
            let plate = 0.30_f32;
            symbol_half_height = plate;
            out.push(DrawCmd::Line {
                a: comp.from,
                b: pt(-gap, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(gap, 0.0),
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-gap, -plate),
                b: pt(-gap, plate),
                width: 2.3,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(gap, -plate),
                b: pt(gap, plate),
                width: 2.3,
                style: StrokeStyle::Component,
            });
            if comp.kind == ComponentKind::Electrolytic {
                // The second plate curves away and a plus marks the first one.
                out.pop();
                out.push(DrawCmd::Polyline {
                    points: (-6..=6)
                        .map(|i| {
                            let n = i as f32 / 6.;
                            pt(gap + 0.1 * n * n, n * plate)
                        })
                        .collect(),
                    width: 2.3,
                    closed: false,
                    fill: None,
                    stroke: Some(StrokeStyle::Component),
                });
                let (t, n) = (-gap - 0.17, 0.2);
                for (a, b) in [
                    (pt(t - 0.06, n), pt(t + 0.06, n)),
                    (pt(t, n - 0.06), pt(t, n + 0.06)),
                ] {
                    out.push(DrawCmd::Line {
                        a,
                        b,
                        width: 1.4,
                        style: StrokeStyle::Component,
                    });
                }
            }
        }
        ComponentKind::Inductor => {
            out.push(DrawCmd::Line {
                a: comp.from,
                b: pt(-half, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(half, 0.0),
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            let coils = 4usize;
            let coil_w = (2.0 * half) / coils as f32;
            let radius = (coil_w * 0.58).clamp(0.10, 0.22);
            symbol_half_height = radius;
            let mut pts = Vec::with_capacity(coils * 9 + 1);
            for c in 0..coils {
                let cx = -half + (c as f32 + 0.5) * coil_w;
                let steps = 8;
                for s in 0..=steps {
                    if c > 0 && s == 0 {
                        continue;
                    }
                    let angle = std::f32::consts::PI * (1.0 - s as f32 / steps as f32);
                    let t = cx + angle.cos() * (coil_w * 0.5);
                    let n = angle.sin() * radius;
                    pts.push(pt(t, n));
                }
            }
            out.push(DrawCmd::Polyline {
                points: pts,
                width: 2.0,
                closed: false,
                fill: None,
                stroke: Some(StrokeStyle::Component),
            });
        }
        ComponentKind::VoltageSource
        | ComponentKind::SinusoidalSource
        | ComponentKind::CurrentSource
        | ComponentKind::Lamp
        | ComponentKind::Ammeter
        | ComponentKind::Voltmeter => {
            let r = (half * 0.78).clamp(0.24, 0.38);
            symbol_half_height = r;
            out.push(DrawCmd::Line {
                a: comp.from,
                b: pt(-r, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(r, 0.0),
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Circle {
                center: mid,
                radius: r,
                width: 2.0,
                fill: Some(FillStyle::Background),
                stroke: Some(StrokeStyle::Component),
            });
            match comp.kind {
                ComponentKind::VoltageSource => {
                    let s = r * 0.28;
                    let p = r * 0.45;
                    out.push(DrawCmd::Line {
                        a: pt(p - s, 0.0),
                        b: pt(p + s, 0.0),
                        width: 1.6,
                        style: StrokeStyle::Component,
                    });
                    out.push(DrawCmd::Line {
                        a: pt(p, -s),
                        b: pt(p, s),
                        width: 1.6,
                        style: StrokeStyle::Component,
                    });
                    out.push(DrawCmd::Line {
                        a: pt(-p, -s),
                        b: pt(-p, s),
                        width: 1.6,
                        style: StrokeStyle::Component,
                    });
                }
                ComponentKind::SinusoidalSource => {
                    let mut pts = Vec::with_capacity(17);
                    for i in 0..=16 {
                        let frac = i as f32 / 16.0;
                        let x = (frac - 0.5) * r * 1.2;
                        let y = (frac * std::f32::consts::TAU).sin() * r * 0.38;
                        pts.push([mid[0] + x, mid[1] + y]);
                    }
                    out.push(DrawCmd::Polyline {
                        points: pts,
                        width: 1.8,
                        closed: false,
                        fill: None,
                        stroke: Some(StrokeStyle::Component),
                    });
                }
                ComponentKind::CurrentSource => {
                    let span = r * 0.55;
                    let head = r * 0.26;
                    out.push(DrawCmd::Line {
                        a: pt(-span, 0.0),
                        b: pt(span, 0.0),
                        width: 1.8,
                        style: StrokeStyle::Component,
                    });
                    out.push(DrawCmd::Polyline {
                        points: vec![
                            pt(span, 0.0),
                            pt(span - head, head * 0.65),
                            pt(span - head, -head * 0.65),
                        ],
                        width: 1.2,
                        closed: true,
                        fill: Some(FillStyle::Ink),
                        stroke: Some(StrokeStyle::Component),
                    });
                }
                ComponentKind::Lamp => {
                    let d = r * 0.707;
                    out.push(DrawCmd::Line {
                        a: pt(-d, -d),
                        b: pt(d, d),
                        width: 1.7,
                        style: StrokeStyle::Component,
                    });
                    out.push(DrawCmd::Line {
                        a: pt(-d, d),
                        b: pt(d, -d),
                        width: 1.7,
                        style: StrokeStyle::Component,
                    });
                }
                ComponentKind::Ammeter | ComponentKind::Voltmeter => {
                    let ch = if comp.kind == ComponentKind::Ammeter {
                        "A"
                    } else {
                        "V"
                    };
                    out.push(DrawCmd::Text {
                        pos: mid,
                        text: ch.into(),
                        size: 0.30,
                        align: TextAlign::Center,
                        style: StrokeStyle::Component,
                    });
                }
                _ => {}
            }
        }
        ComponentKind::Battery => {
            let gap = 0.09_f32.min(len * 0.12);
            symbol_half_height = 0.32;
            out.push(DrawCmd::Line {
                a: comp.from,
                b: pt(-gap, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(gap, 0.0),
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-gap, -0.17),
                b: pt(-gap, 0.17),
                width: 3.0,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(gap, -0.32),
                b: pt(gap, 0.32),
                width: 2.0,
                style: StrokeStyle::Component,
            });
        }
        ComponentKind::Diode | ComponentKind::Zener | ComponentKind::Led => {
            let d = (half * 0.55).clamp(0.16, 0.25);
            symbol_half_height = d;
            out.push(DrawCmd::Line {
                a: comp.from,
                b: pt(-d, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(d, 0.0),
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Polyline {
                points: vec![pt(-d, -d), pt(-d, d), pt(d, 0.0)],
                width: 2.0,
                closed: true,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            out.push(DrawCmd::Line {
                a: pt(d, -d),
                b: pt(d, d),
                width: 2.3,
                style: StrokeStyle::Component,
            });
            if comp.kind == ComponentKind::Zener {
                for side in [-1., 1.] {
                    out.push(DrawCmd::Line {
                        a: pt(d, d * side),
                        b: pt(d + 0.09 * side, d * side + 0.06 * side),
                        width: 2.0,
                        style: StrokeStyle::Component,
                    });
                }
            }
            if comp.kind == ComponentKind::Led {
                for offset in [-0.08_f32, 0.12] {
                    let s = pt(offset, d + 0.08);
                    let e = pt(offset + 0.22, d + 0.32);
                    out.push(DrawCmd::Line {
                        a: s,
                        b: e,
                        width: 1.4,
                        style: StrokeStyle::Accent,
                    });
                    out.push(DrawCmd::Circle {
                        center: e,
                        radius: 0.035,
                        width: 1.0,
                        fill: Some(FillStyle::Accent),
                        stroke: None,
                    });
                }
                symbol_half_height = d + 0.32;
            }
        }
        ComponentKind::Switch => {
            let d = (half * 0.72).clamp(0.18, 0.35);
            symbol_half_height = 0.28;
            out.push(DrawCmd::Line {
                a: comp.from,
                b: pt(-d, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(d, 0.0),
                b: comp.to,
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-d, 0.0),
                b: pt(d * 0.92, 0.28),
                width: 2.1,
                style: StrokeStyle::Component,
            });
            for end in [-d, d] {
                out.push(DrawCmd::Circle {
                    center: pt(end, 0.0),
                    radius: 0.055,
                    width: 1.6,
                    fill: Some(FillStyle::Background),
                    stroke: Some(StrokeStyle::Component),
                });
            }
        }
    }

    for (pos, term) in [
        (comp.from, comp.start_terminal),
        (comp.to, comp.end_terminal),
    ] {
        match term {
            Terminal::None => {}
            Terminal::Dot => out.push(DrawCmd::Circle {
                center: pos,
                radius: 0.07,
                width: 1.4,
                fill: Some(FillStyle::Ink),
                stroke: Some(StrokeStyle::Wire),
            }),
            Terminal::Open => out.push(DrawCmd::Circle {
                center: pos,
                radius: 0.08,
                width: 1.7,
                fill: Some(FillStyle::Background),
                stroke: Some(StrokeStyle::Wire),
            }),
        }
    }

    let label_sign = if ny < -0.25 || (ny.abs() <= 0.25 && nx < 0.0) {
        -1.0
    } else {
        1.0
    };
    // Text beside an upright part starts at its edge, so long labels never cross it.
    let place = |gap: f32| {
        let side = nx * gap;
        if nx.abs() > 0.75 {
            let align = if side > 0.0 {
                TextAlign::Left
            } else {
                TextAlign::Right
            };
            (pt(0.0, gap - 0.14 * gap.signum()), align)
        } else {
            (pt(0.0, gap), TextAlign::Center)
        }
    };
    if !comp.label.trim().is_empty() {
        let (pos, align) = place((symbol_half_height + 0.28) * label_sign);
        out.push(DrawCmd::Text {
            pos,
            text: display_label(&comp.label),
            size: 0.25,
            align,
            style: StrokeStyle::Label,
        });
    }
    if !comp.voltage.trim().is_empty() {
        let (pos, align) = place(-(symbol_half_height + 0.28) * label_sign);
        out.push(DrawCmd::Text {
            pos,
            text: display_label(&comp.voltage),
            size: 0.22,
            align,
            style: StrokeStyle::Secondary,
        });
    }
    if !comp.current.trim().is_empty() {
        let arrow_t = ((half + len * 0.5) * 0.5).min(len * 0.44);
        let ah = 0.12;
        out.push(DrawCmd::Polyline {
            points: vec![
                pt(arrow_t + ah * 0.6, 0.0),
                pt(arrow_t - ah * 0.5, ah * 0.55),
                pt(arrow_t - ah * 0.5, -ah * 0.55),
            ],
            width: 1.0,
            closed: true,
            fill: Some(FillStyle::Accent),
            stroke: None,
        });
        out.push(DrawCmd::Text {
            pos: pt(arrow_t, 0.26 * label_sign),
            text: display_label(&comp.current),
            size: 0.22,
            align: TextAlign::Center,
            style: StrokeStyle::Accent,
        });
    }
}

/// A filled arrow head at `b`, pointing away from `a`.
fn arrow_head(a: [f32; 2], b: [f32; 2], size: f32) -> DrawCmd {
    let length = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-4);
    let (ux, uy) = ((b[0] - a[0]) / length, (b[1] - a[1]) / length);
    let side = |sign: f32| {
        [
            b[0] - ux * size - uy * size * 0.45 * sign,
            b[1] - uy * size + ux * size * 0.45 * sign,
        ]
    };
    DrawCmd::Polyline {
        points: vec![b, side(1.), side(-1.)],
        width: 1.,
        closed: true,
        fill: Some(FillStyle::Ink),
        stroke: Some(StrokeStyle::Component),
    }
}

fn quad_bezier(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            [
                u * u * p0[0] + 2.0 * u * t * p1[0] + t * t * p2[0],
                u * u * p0[1] + 2.0 * u * t * p1[1] + t * t * p2[1],
            ]
        })
        .collect()
}

pub fn node_primitives(node: &CircuitNode, out: &mut Vec<DrawCmd>) {
    let rad = (node.rotation as f32).to_radians();
    let (sin, cos) = rad.sin_cos();
    let pt = |x: f32, y: f32| -> [f32; 2] {
        [
            node.pos[0] + x * cos - y * sin,
            node.pos[1] + x * sin + y * cos,
        ]
    };

    if let Some(outline) = &node.outline {
        match outline {
            Outline::Circle { radius, white_fill } => out.push(DrawCmd::Circle {
                center: node.pos,
                radius: *radius,
                width: 1.3,
                fill: white_fill.then_some(FillStyle::Background),
                stroke: (!white_fill).then_some(StrokeStyle::Component),
            }),
            Outline::Rectangle {
                size: [w, h],
                dashed,
                gray,
            } => {
                let [x, y] = node.pos;
                let (a, b) = (w / 2., h / 2.);
                let corners = [
                    [x - a, y - b],
                    [x + a, y - b],
                    [x + a, y + b],
                    [x - a, y + b],
                    [x - a, y - b],
                ];
                let style = if *gray {
                    StrokeStyle::Secondary
                } else {
                    StrokeStyle::Component
                };
                for edge in corners.windows(2) {
                    let [dx, dy] = [0, 1].map(|axis| edge[1][axis] - edge[0][axis]);
                    let count = if *dashed {
                        (dx.hypot(dy) / 0.25).ceil().clamp(1., 256.) as usize
                    } else {
                        1
                    };
                    let at = |t: f32| {
                        [
                            edge[0][0] + dx * t / count as f32,
                            edge[0][1] + dy * t / count as f32,
                        ]
                    };
                    for n in 0..count {
                        out.push(DrawCmd::Line {
                            a: at(n as f32),
                            b: at(n as f32 + if *dashed { 0.55 } else { 1. }),
                            width: 1.,
                            style,
                        });
                    }
                }
            }
        }
        return;
    }
    match node.kind {
        NodeKind::Ground => {
            out.push(DrawCmd::Line {
                a: pt(0.0, 0.0),
                b: pt(0.0, -0.26),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            for (y, half_w) in [(-0.26, 0.26), (-0.37, 0.17), (-0.48, 0.08)] {
                out.push(DrawCmd::Line {
                    a: pt(-half_w, y),
                    b: pt(half_w, y),
                    width: 2.0,
                    style: StrokeStyle::Component,
                });
            }
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: pt(0.0, -0.72),
                    text: display_label(&node.label),
                    size: 0.22,
                    align: TextAlign::Center,
                    style: StrokeStyle::Secondary,
                });
            }
        }
        NodeKind::Vcc => {
            out.push(DrawCmd::Line {
                a: pt(0.0, 0.0),
                b: pt(0.0, 0.28),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Polyline {
                points: vec![pt(-0.18, 0.22), pt(0.0, 0.42), pt(0.18, 0.22)],
                width: 2.0,
                closed: false,
                fill: None,
                stroke: Some(StrokeStyle::Component),
            });
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: pt(0.0, 0.64),
                    text: display_label(&node.label),
                    size: 0.23,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Junction => {
            out.push(DrawCmd::Circle {
                center: node.pos,
                radius: 0.08,
                width: 1.4,
                fill: Some(FillStyle::Ink),
                stroke: Some(StrokeStyle::Wire),
            });
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] + 0.28],
                    text: display_label(&node.label),
                    size: 0.23,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::OpAmp => {
            out.push(DrawCmd::Polyline {
                points: vec![pt(-0.65, 0.65), pt(-0.65, -0.65), pt(0.75, 0.0)],
                width: 2.0,
                closed: true,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            out.push(DrawCmd::Line {
                a: pt(-1.0, 0.5),
                b: pt(-0.65, 0.5),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-1.0, -0.5),
                b: pt(-0.65, -0.5),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(0.75, 0.0),
                b: pt(1.0, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Text {
                pos: pt(-0.44, 0.32),
                text: "−".into(),
                size: 0.24,
                align: TextAlign::Center,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Text {
                pos: pt(-0.44, -0.32),
                text: "+".into(),
                size: 0.24,
                align: TextAlign::Center,
                style: StrokeStyle::Component,
            });
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: pt(0.05, 0.0),
                    text: display_label(&node.label),
                    size: 0.22,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::AndGate | NodeKind::NandGate => {
            let inverted = node.kind == NodeKind::NandGate;
            let body_right = if inverted { 0.44 } else { 0.56 };
            // Flat left back + top edge + semicircular front arc + bottom edge
            let mut outline = vec![pt(-0.52, -0.44), pt(-0.52, 0.44), pt(0.04, 0.44)];
            let radius = 0.44_f32;
            let arc_cx = body_right - radius;
            for i in 0..=14 {
                let angle = std::f32::consts::FRAC_PI_2 - (i as f32 / 14.0) * std::f32::consts::PI;
                outline.push(pt(arc_cx + angle.cos() * radius, angle.sin() * radius));
            }
            outline.push(pt(-0.52, -0.44));
            out.push(DrawCmd::Polyline {
                points: outline,
                width: 2.0,
                closed: false,
                fill: None,
                stroke: Some(StrokeStyle::Component),
            });
            out.push(DrawCmd::Line {
                a: pt(-0.90, 0.24),
                b: pt(-0.52, 0.24),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.90, -0.24),
                b: pt(-0.52, -0.24),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            if inverted {
                out.push(DrawCmd::Circle {
                    center: pt(body_right + 0.09, 0.0),
                    radius: 0.09,
                    width: 1.9,
                    fill: Some(FillStyle::Background),
                    stroke: Some(StrokeStyle::Component),
                });
                out.push(DrawCmd::Line {
                    a: pt(body_right + 0.18, 0.0),
                    b: pt(0.95, 0.0),
                    width: 1.8,
                    style: StrokeStyle::Wire,
                });
            } else {
                out.push(DrawCmd::Line {
                    a: pt(body_right, 0.0),
                    b: pt(0.95, 0.0),
                    width: 1.8,
                    style: StrokeStyle::Wire,
                });
            }
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: pt(-0.08, 0.0),
                    text: display_label(&node.label),
                    size: 0.22,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::OrGate | NodeKind::NorGate | NodeKind::XorGate | NodeKind::XnorGate => {
            let inverted = matches!(node.kind, NodeKind::NorGate | NodeKind::XnorGate);
            let exclusive = matches!(node.kind, NodeKind::XorGate | NodeKind::XnorGate);
            let tip_x = if inverted { 0.48 } else { 0.62 };
            let back_x = -0.52_f32;
            let top = quad_bezier(pt(back_x, 0.44), pt(0.14, 0.44), pt(tip_x, 0.0), 12);
            let bottom = quad_bezier(pt(tip_x, 0.0), pt(0.14, -0.44), pt(back_x, -0.44), 12);
            let back = quad_bezier(
                pt(back_x, -0.44),
                pt(back_x + 0.26, 0.0),
                pt(back_x, 0.44),
                12,
            );
            let mut outline = Vec::with_capacity(top.len() + bottom.len() + back.len());
            outline.extend(top);
            outline.extend(bottom.into_iter().skip(1));
            outline.extend(back.into_iter().skip(1));
            out.push(DrawCmd::Polyline {
                points: outline,
                width: 2.0,
                closed: false,
                fill: None,
                stroke: Some(StrokeStyle::Component),
            });
            if exclusive {
                let extra = quad_bezier(
                    pt(back_x - 0.13, -0.44),
                    pt(back_x + 0.13, 0.0),
                    pt(back_x - 0.13, 0.44),
                    12,
                );
                out.push(DrawCmd::Polyline {
                    points: extra,
                    width: 2.0,
                    closed: false,
                    fill: None,
                    stroke: Some(StrokeStyle::Component),
                });
            }
            // Input leads terminate right onto the curved back edge
            let lead_end_x = if exclusive {
                back_x - 0.04
            } else {
                back_x + 0.09
            };
            out.push(DrawCmd::Line {
                a: pt(-0.90, 0.24),
                b: pt(lead_end_x, 0.24),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.90, -0.24),
                b: pt(lead_end_x, -0.24),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            if inverted {
                out.push(DrawCmd::Circle {
                    center: pt(tip_x + 0.09, 0.0),
                    radius: 0.09,
                    width: 1.9,
                    fill: Some(FillStyle::Background),
                    stroke: Some(StrokeStyle::Component),
                });
                out.push(DrawCmd::Line {
                    a: pt(tip_x + 0.18, 0.0),
                    b: pt(0.95, 0.0),
                    width: 1.8,
                    style: StrokeStyle::Wire,
                });
            } else {
                out.push(DrawCmd::Line {
                    a: pt(tip_x, 0.0),
                    b: pt(0.95, 0.0),
                    width: 1.8,
                    style: StrokeStyle::Wire,
                });
            }
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: pt(-0.04, 0.0),
                    text: display_label(&node.label),
                    size: 0.22,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::NotGate | NodeKind::BufferGate => {
            let inverted = node.kind == NodeKind::NotGate;
            let tip_x = if inverted { 0.36 } else { 0.52 };
            out.push(DrawCmd::Polyline {
                points: vec![pt(-0.46, 0.38), pt(-0.46, -0.38), pt(tip_x, 0.0)],
                width: 2.0,
                closed: true,
                fill: Some(FillStyle::Background),
                stroke: Some(StrokeStyle::Component),
            });
            out.push(DrawCmd::Line {
                a: pt(-0.80, 0.0),
                b: pt(-0.46, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            if inverted {
                out.push(DrawCmd::Circle {
                    center: pt(tip_x + 0.09, 0.0),
                    radius: 0.09,
                    width: 1.9,
                    fill: Some(FillStyle::Background),
                    stroke: Some(StrokeStyle::Component),
                });
                out.push(DrawCmd::Line {
                    a: pt(tip_x + 0.18, 0.0),
                    b: pt(0.90, 0.0),
                    width: 1.8,
                    style: StrokeStyle::Wire,
                });
            } else {
                out.push(DrawCmd::Line {
                    a: pt(tip_x, 0.0),
                    b: pt(0.90, 0.0),
                    width: 1.8,
                    style: StrokeStyle::Wire,
                });
            }
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: pt(-0.14, 0.0),
                    text: display_label(&node.label),
                    size: 0.22,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Npn | NodeKind::Pnp => {
            out.push(DrawCmd::Circle {
                center: node.pos,
                radius: 0.48,
                width: 1.6,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Secondary),
            });
            out.push(DrawCmd::Line {
                a: pt(-0.75, 0.0),
                b: pt(-0.18, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.18, -0.30),
                b: pt(-0.18, 0.30),
                width: 2.5,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.18, 0.14),
                b: pt(0.25, 0.45),
                width: 1.8,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(0.25, 0.45),
                b: pt(0.25, 0.75),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.18, -0.14),
                b: pt(0.25, -0.45),
                width: 1.8,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(0.25, -0.45),
                b: pt(0.25, -0.75),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Polyline {
                points: if node.kind == NodeKind::Npn {
                    vec![pt(0.22, -0.43), pt(0.05, -0.42), pt(0.14, -0.27)]
                } else {
                    // The emitter is on top and its arrow points at the base.
                    vec![pt(-0.12, 0.18), pt(0.05, 0.18), pt(-0.04, 0.33)]
                },
                width: 1.0,
                closed: true,
                fill: Some(FillStyle::Ink),
                stroke: None,
            });
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0] + 0.68, node.pos[1]],
                    text: display_label(&node.label),
                    size: 0.22,
                    align: TextAlign::Left,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Nmos | NodeKind::Pmos => {
            let gate_bubble = node.kind == NodeKind::Pmos;
            out.push(DrawCmd::Circle {
                center: node.pos,
                radius: 0.48,
                width: 1.6,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Secondary),
            });
            out.push(DrawCmd::Line {
                a: pt(-0.75, 0.0),
                b: pt(if gate_bubble { -0.38 } else { -0.26 }, 0.0),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            if gate_bubble {
                out.push(DrawCmd::Circle {
                    center: pt(-0.32, 0.0),
                    radius: 0.06,
                    width: 1.6,
                    fill: Some(FillStyle::Background),
                    stroke: Some(StrokeStyle::Component),
                });
            }
            out.push(DrawCmd::Line {
                a: pt(-0.26, -0.26),
                b: pt(-0.26, 0.26),
                width: 2.0,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.14, -0.30),
                b: pt(-0.14, 0.30),
                width: 2.3,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.14, 0.22),
                b: pt(0.25, 0.22),
                width: 1.8,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(0.25, 0.22),
                b: pt(0.25, 0.75),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.14, -0.22),
                b: pt(0.25, -0.22),
                width: 1.8,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(0.25, -0.22),
                b: pt(0.25, -0.75),
                width: 1.8,
                style: StrokeStyle::Wire,
            });
            if !node.label.trim().is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0] + 0.68, node.pos[1]],
                    text: display_label(&node.label),
                    size: 0.22,
                    align: TextAlign::Left,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Box => {
            let pretty = display_label(&node.label);
            let [width, height] = node.box_size();
            out.push(DrawCmd::Rect {
                center: node.pos,
                size: [width, height],
                rounding: 0.12,
                width: 1.9,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            let center = pretty.lines().count().saturating_sub(1) as f32 / 2.;
            for (i, line) in pretty.lines().enumerate() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] + (center - i as f32) * 0.32],
                    text: line.to_owned(),
                    size: 0.24,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Circle => {
            let pretty = display_label(&node.label);
            let radius = ((pretty.chars().count() as f32 * 0.08) + 0.34).clamp(0.42, 0.95);
            out.push(DrawCmd::Circle {
                center: node.pos,
                radius,
                width: 1.9,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: node.pos,
                    text: pretty,
                    size: 0.24,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Text => {
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                let (dx, dy, align) = match node.anchor {
                    LabelAnchor::Center => (0.0, 0.0, TextAlign::Center),
                    LabelAnchor::Left => (-0.12, 0.0, TextAlign::Right),
                    LabelAnchor::Right => (0.12, 0.0, TextAlign::Left),
                    LabelAnchor::Above => (0.0, 0.20, TextAlign::Center),
                    LabelAnchor::Below => (0.0, -0.20, TextAlign::Center),
                };
                out.push(DrawCmd::Text {
                    pos: [node.pos[0] + dx, node.pos[1] + dy],
                    text: pretty,
                    size: 0.25,
                    align,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Triangle => {
            out.push(DrawCmd::Polyline {
                points: vec![pt(0.0, 0.56), pt(-0.56, -0.40), pt(0.56, -0.40)],
                width: 1.9,
                closed: true,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] - 0.10],
                    text: pretty,
                    size: 0.22,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::RightAngle => {
            let s = 0.30_f32;
            out.push(DrawCmd::Polyline {
                points: vec![pt(-s, 0.0), pt(-s, s), pt(0.0, s)],
                width: 1.8,
                closed: false,
                fill: None,
                stroke: Some(StrokeStyle::Accent),
            });
        }
        NodeKind::AngleArc => {
            let r = 0.45_f32;
            let mut pts = Vec::with_capacity(11);
            for i in 0..=10 {
                let a = (i as f32 / 10.0) * (std::f32::consts::FRAC_PI_3);
                pts.push(pt(a.cos() * r, a.sin() * r));
            }
            out.push(DrawCmd::Polyline {
                points: pts,
                width: 1.8,
                closed: false,
                fill: None,
                stroke: Some(StrokeStyle::Accent),
            });
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: pt(0.66, 0.28),
                    text: pretty,
                    size: 0.22,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::PointMarker => {
            out.push(DrawCmd::Circle {
                center: node.pos,
                radius: 0.09,
                width: 1.6,
                fill: Some(FillStyle::Ink),
                stroke: Some(StrokeStyle::Component),
            });
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] + 0.24],
                    text: pretty,
                    size: 0.22,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Router => {
            let r = 0.46_f32;
            out.push(DrawCmd::Circle {
                center: node.pos,
                radius: r,
                width: 1.9,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            // Crossing routing arrows inside circle.
            for (a, b) in [
                (pt(-0.26, 0.0), pt(0.26, 0.0)),
                (pt(0.0, -0.26), pt(0.0, 0.26)),
            ] {
                out.push(DrawCmd::Line {
                    a,
                    b,
                    width: 1.6,
                    style: StrokeStyle::Accent,
                });
            }
            for (tip, d1, d2) in [
                (pt(0.28, 0.0), pt(0.18, 0.08), pt(0.18, -0.08)),
                (pt(-0.28, 0.0), pt(-0.18, 0.08), pt(-0.18, -0.08)),
                (pt(0.0, 0.28), pt(-0.08, 0.18), pt(0.08, 0.18)),
                (pt(0.0, -0.28), pt(-0.08, -0.18), pt(0.08, -0.18)),
            ] {
                out.push(DrawCmd::Polyline {
                    points: vec![d1, tip, d2],
                    width: 1.4,
                    closed: false,
                    fill: None,
                    stroke: Some(StrokeStyle::Accent),
                });
            }
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] - 0.68],
                    text: pretty,
                    size: 0.21,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Switch => {
            out.push(DrawCmd::Rect {
                center: node.pos,
                size: [1.15, 0.56],
                rounding: 0.08,
                width: 1.9,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            for (y_off, dir) in [(0.11_f32, 1.0_f32), (-0.11_f32, -1.0_f32)] {
                out.push(DrawCmd::Line {
                    a: pt(-0.34, y_off),
                    b: pt(0.34, y_off),
                    width: 1.5,
                    style: StrokeStyle::Accent,
                });
                let tip = pt(0.36 * dir, y_off);
                out.push(DrawCmd::Polyline {
                    points: vec![
                        pt(0.24 * dir, y_off + 0.07),
                        tip,
                        pt(0.24 * dir, y_off - 0.07),
                    ],
                    width: 1.4,
                    closed: false,
                    fill: None,
                    stroke: Some(StrokeStyle::Accent),
                });
            }
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] - 0.50],
                    text: pretty,
                    size: 0.21,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Server => {
            out.push(DrawCmd::Rect {
                center: node.pos,
                size: [0.86, 0.92],
                rounding: 0.08,
                width: 1.9,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            for y_off in [0.16_f32, -0.16_f32] {
                out.push(DrawCmd::Line {
                    a: pt(-0.42, y_off),
                    b: pt(0.42, y_off),
                    width: 1.3,
                    style: StrokeStyle::Secondary,
                });
            }
            for y_off in [0.31_f32, 0.0_f32, -0.31_f32] {
                out.push(DrawCmd::Circle {
                    center: pt(0.26, y_off),
                    radius: 0.045,
                    width: 1.2,
                    fill: Some(FillStyle::Accent),
                    stroke: None,
                });
                out.push(DrawCmd::Line {
                    a: pt(-0.30, y_off),
                    b: pt(0.08, y_off),
                    width: 1.5,
                    style: StrokeStyle::Component,
                });
            }
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] - 0.68],
                    text: pretty,
                    size: 0.21,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Database => {
            // Cylinder drum: body rectangle + curved top & bottom caps.
            out.push(DrawCmd::Rect {
                center: node.pos,
                size: [0.84, 0.72],
                rounding: 0.04,
                width: 1.8,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            for cy in [0.36_f32, 0.12_f32, -0.12_f32, -0.36_f32] {
                let mut arc = Vec::with_capacity(13);
                for i in 0..=12 {
                    let a = std::f32::consts::PI * (i as f32 / 12.0);
                    arc.push(pt(a.cos() * 0.42, cy - a.sin() * 0.11));
                }
                out.push(DrawCmd::Polyline {
                    points: arc,
                    width: 1.6,
                    closed: false,
                    fill: None,
                    stroke: Some(StrokeStyle::Component),
                });
            }
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] - 0.68],
                    text: pretty,
                    size: 0.21,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::Cloud => {
            let mut pts = Vec::with_capacity(14);
            for &(x, y) in &[
                (-0.56, -0.22),
                (-0.72, -0.05),
                (-0.62, 0.18),
                (-0.36, 0.24),
                (-0.18, 0.42),
                (0.14, 0.42),
                (0.34, 0.26),
                (0.62, 0.22),
                (0.74, 0.02),
                (0.60, -0.22),
            ] {
                pts.push(pt(x, y));
            }
            out.push(DrawCmd::Polyline {
                points: pts,
                width: 1.9,
                closed: true,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] + 0.02],
                    text: pretty,
                    size: 0.21,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
        NodeKind::ClientHost => {
            // Monitor + stand base.
            out.push(DrawCmd::Rect {
                center: pt(0.0, 0.12),
                size: [0.92, 0.62],
                rounding: 0.08,
                width: 1.9,
                fill: Some(FillStyle::Surface),
                stroke: Some(StrokeStyle::Component),
            });
            out.push(DrawCmd::Line {
                a: pt(0.0, -0.19),
                b: pt(0.0, -0.38),
                width: 2.0,
                style: StrokeStyle::Component,
            });
            out.push(DrawCmd::Line {
                a: pt(-0.32, -0.38),
                b: pt(0.32, -0.38),
                width: 2.2,
                style: StrokeStyle::Component,
            });
            let pretty = display_label(&node.label);
            if !pretty.is_empty() {
                out.push(DrawCmd::Text {
                    pos: [node.pos[0], node.pos[1] - 0.62],
                    text: pretty,
                    size: 0.21,
                    align: TextAlign::Center,
                    style: StrokeStyle::Label,
                });
            }
        }
    }
}

/// Format a LaTeX label cleanly for schematic display while keeping raw LaTeX intact in source.
pub fn display_label(raw: &str) -> String {
    let mut s = raw.trim().to_owned();
    if s.is_empty() {
        return s;
    }
    s = s.replace('$', "").replace(r"\\", "\n");
    // Size directives control the presentation. Keep them in the original TeX.
    for command in [
        r"\scriptsize",
        r"\footnotesize",
        r"\tiny",
        r"\small",
        r"\normalsize",
        r"\large",
    ] {
        if let Some(text) = s.trim_start().strip_prefix(command)
            && !text.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            s = text.trim_start().to_owned();
        }
    }
    for macro_name in ["\\text{", "\\mathrm{", "\\mathbf{", "\\mathit{"] {
        while let Some(pos) = s.find(macro_name) {
            let content_start = pos + macro_name.len();
            if let Some(rel_end) = find_matching_brace(&s[content_start..]) {
                let inner = s[content_start..content_start + rel_end].to_owned();
                s.replace_range(pos..content_start + rel_end + 1, &inner);
            } else {
                break;
            }
        }
    }
    for (from, to) in [
        ("\\rangle", "⟩"),
        ("\\langle", "⟨"),
        ("\\Omega", "Ω"),
        ("\\omega", "ω"),
        ("\\Delta", "Δ"),
        ("\\delta", "δ"),
        ("\\Sigma", "Σ"),
        ("\\sigma", "σ"),
        ("\\alpha", "α"),
        ("\\beta", "β"),
        ("\\gamma", "γ"),
        ("\\theta", "θ"),
        ("\\lambda", "λ"),
        ("\\mu", "μ"),
        ("\\pi", "π"),
        ("\\phi", "φ"),
        ("\\varphi", "φ"),
        ("\\infty", "∞"),
        ("\\pm", "±"),
        ("\\times", "×"),
        ("\\cdot", "·"),
        ("\\approx", "≈"),
        ("\\leq", "≤"),
        ("\\le", "≤"),
        ("\\geq", "≥"),
        ("\\ge", "≥"),
        ("\\rightarrow", "→"),
        ("\\to", "→"),
        ("\\leftarrow", "←"),
        ("\\,", " "),
        ("\\;", " "),
        ("\\ ", " "),
    ] {
        s = s.replace(from, to);
    }

    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if (chars[i] == '_' || chars[i] == '^') && i + 1 < chars.len() {
            let is_sub = chars[i] == '_';
            let (group, next_i) = if chars[i + 1] == '{' {
                let mut depth = 1usize;
                let mut j = i + 2;
                while j < chars.len() && depth > 0 {
                    match chars[j] {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                if depth == 0 {
                    (&chars[i + 2..j - 1], j)
                } else {
                    (&chars[i + 1..i + 2], i + 2)
                }
            } else {
                (&chars[i + 1..i + 2], i + 2)
            };
            let converted: Option<String> = group
                .iter()
                .map(|&ch| {
                    if is_sub {
                        to_subscript(ch)
                    } else {
                        to_superscript(ch)
                    }
                })
                .collect();
            if let Some(pretty) = converted {
                out.push_str(&pretty);
            } else {
                // No Unicode form for the whole group: keep it for `label_runs`.
                out.push(chars[i]);
                out.push('{');
                out.extend(group.iter().filter(|ch| !matches!(ch, '{' | '}')));
                out.push('}');
            }
            i = next_i;
            continue;
        }
        if chars[i] != '{' && chars[i] != '}' {
            out.push(chars[i]);
        }
        i += 1;
    }
    out.trim().to_owned()
}

/// Splits a `display_label` into runs at the baseline (0), raised (1) or lowered (-1).
pub fn label_runs(text: &str) -> Vec<(String, i8)> {
    let mut runs = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['_', '^']) {
        let level = if rest[at..].starts_with('_') { -1 } else { 1 };
        let Some((group, tail)) = rest[at + 1..]
            .strip_prefix('{')
            .and_then(|group| group.split_once('}'))
        else {
            break;
        };
        if at > 0 {
            runs.push((rest[..at].to_owned(), 0));
        }
        runs.push((group.to_owned(), level));
        rest = tail;
    }
    if !rest.is_empty() || runs.is_empty() {
        runs.push((rest.to_owned(), 0));
    }
    runs
}

fn find_matching_brace(s: &str) -> Option<usize> {
    let mut depth = 1usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn to_subscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'h' => 'ₕ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'l' => 'ₗ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'v' => 'ᵥ',
        'x' => 'ₓ',
        _ => return None,
    })
}

fn to_superscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// CircuiTikZ / TikZ Parser Internals
// ---------------------------------------------------------------------------

/// A filled path between plain coordinates, which needs nothing the drawing names.
fn is_backdrop(statement: &str) -> bool {
    let command = statement.starts_with("\\fill")
        || (statement.starts_with("\\draw[") && statement.contains("fill="));
    let plain = statement.split('(').skip(1).all(|part| {
        let inside = part.split(')').next().unwrap_or_default();
        !inside.contains(|c: char| c.is_ascii_alphabetic() || c == '\\')
    });
    command && plain
}

fn extract_environment(
    source: &str,
    default_kind: DiagramKind,
) -> (DiagramKind, String, &str, &str, &str) {
    for (env, kind) in [
        ("circuitikz", DiagramKind::Circuitikz),
        ("tikzpicture", DiagramKind::Tikz),
    ] {
        let begin_tag = format!("\\begin{{{env}}}");
        let end_tag = format!("\\end{{{env}}}");
        if let Some(start) = source.find(&begin_tag) {
            let preamble = &source[..start];
            let mut body_start = start + begin_tag.len();
            let mut env_opts = String::new();
            let rest = &source[body_start..];
            let trimmed_start = rest.trim_start_matches([' ', '\t']);
            if let Some(after_bracket) = trimmed_start.strip_prefix('[')
                && let Some(close) = find_matching_bracket(after_bracket)
            {
                env_opts = after_bracket[..close].trim().to_owned();
                let ws_len = rest.len() - trimmed_start.len();
                body_start += ws_len + 1 + close + 1;
            }
            let (body_end, postamble) = match source[body_start..].rfind(&end_tag) {
                Some(rel) => (
                    body_start + rel,
                    &source[body_start + rel + end_tag.len()..],
                ),
                None => (source.len(), ""),
            };
            return (
                kind,
                env_opts,
                preamble,
                &source[body_start..body_end],
                postamble,
            );
        }
    }
    (default_kind, String::new(), "", source, "")
}

fn find_matching_bracket(s: &str) -> Option<usize> {
    let mut bracket_depth = 1usize;
    let mut brace_depth = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            '[' if brace_depth == 0 => bracket_depth += 1,
            ']' if brace_depth == 0 => {
                bracket_depth -= 1;
                if bracket_depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_statements(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut brace_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%' && brace_depth == 0 && bracket_depth == 0 {
            if !cur.trim().is_empty() {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
                cur.push(' ');
            } else {
                let mut comment = String::from("%");
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                    comment.push(c);
                }
                out.push(comment);
            }
            continue;
        }
        match ch {
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            '[' if brace_depth == 0 => bracket_depth += 1,
            ']' if brace_depth == 0 => bracket_depth = bracket_depth.saturating_sub(1),
            ';' if brace_depth == 0 && bracket_depth == 0 => {
                cur.push(';');
                let trimmed = cur.trim().to_owned();
                if !trimmed.is_empty() {
                    out.push(trimmed);
                }
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    let tail = cur.trim();
    if !tail.is_empty() {
        out.push(tail.to_owned());
    }
    out
}

struct Cursor<'a> {
    s: &'a str,
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(s: &'a str) -> Self {
        Self { s, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.s[self.pos..]
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn eat(&mut self, prefix: &str) -> bool {
        self.skip_ws();
        if self.rest().starts_with(prefix) {
            self.pos += prefix.len();
            true
        } else {
            false
        }
    }

    fn eat_keyword(&mut self, kw: &str) -> bool {
        self.skip_ws();
        if let Some(after) = self.rest().strip_prefix(kw) {
            let boundary = after
                .chars()
                .next()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
            if boundary {
                self.pos += kw.len();
                return true;
            }
        }
        false
    }

    fn parse_brackets(&mut self) -> Option<&'a str> {
        self.skip_ws();
        let after = self.rest().strip_prefix('[')?;
        let close = find_matching_bracket(after)?;
        let content = &after[..close];
        self.pos += 1 + close + 1;
        Some(content)
    }

    fn parse_braces(&mut self) -> Option<&'a str> {
        self.skip_ws();
        let after = self.rest().strip_prefix('{')?;
        let close = find_matching_brace(after)?;
        let content = &after[..close];
        self.pos += 1 + close + 1;
        Some(content)
    }

    fn parse_parens(&mut self) -> Option<&'a str> {
        self.skip_ws();
        let after = self.rest().strip_prefix('(')?;
        let mut depth = 1usize;
        for (idx, ch) in after.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        let content = &after[..idx];
                        self.pos += 1 + idx + 1;
                        return Some(content);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Parse absolute `(x,y)`, relative `++(dx,dy)` / `+(dx,dy)`, or named pin `(name.in 1)` / `(name)`.
    fn parse_coord(
        &mut self,
        base: Option<[f32; 2]>,
        nodes: &[CircuitNode],
        named: &HashMap<String, usize>,
        coords: &HashMap<String, [f32; 2]>,
    ) -> Option<[f32; 2]> {
        let saved = self.pos;
        let relative = self.eat("++") || self.eat("+");
        let inner = self.parse_parens()?;
        if let Some((xs, ys)) = inner.split_once(',') {
            let x: f32 = xs.trim().parse().ok()?;
            let y: f32 = ys.trim().parse().ok()?;
            if !x.is_finite() || !y.is_finite() {
                self.pos = saved;
                return None;
            }
            if relative {
                let origin = base?;
                return Some(clamp_point([origin[0] + x, origin[1] + y]));
            }
            return Some(clamp_point([x, y]));
        }
        if !relative {
            let spec = inner.trim();
            if let Some((node_name, pin)) = spec.split_once('.') {
                if let Some(&idx) = named.get(node_name.trim())
                    && let Some(pt) = nodes.get(idx).and_then(|n| n.pin_position(pin))
                {
                    return Some(pt);
                }
            } else if let Some(&idx) = named.get(spec)
                && let Some(node) = nodes.get(idx)
            {
                return Some(node.pos);
            } else if let Some(&pt) = coords.get(spec) {
                return Some(pt);
            }
        }
        self.pos = saved;
        None
    }

    fn parse_optional_node_name(&mut self) -> String {
        let saved = self.pos;
        if let Some(inner) = self.parse_parens() {
            if inner.contains(',') {
                let mut parts = inner.split(',');
                if let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next())
                    && a.trim().parse::<f32>().is_ok()
                    && b.trim().parse::<f32>().is_ok()
                {
                    self.pos = saved;
                    return String::new();
                }
            }
            let trimmed = inner.trim();
            if !trimmed.is_empty() && !trimmed.contains('.') {
                return trimmed.to_owned();
            }
            self.pos = saved;
        }
        String::new()
    }
}

fn split_top_level_commas(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut start = 0usize;
    let mut escaped = false;
    for (idx, ch) in input.char_indices() {
        if std::mem::take(&mut escaped) {
            // `\,` is a thin space, not a separator.
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            '(' if brace_depth == 0 => paren_depth += 1,
            ')' if brace_depth == 0 => paren_depth = paren_depth.saturating_sub(1),
            ',' if brace_depth == 0 && paren_depth == 0 => {
                parts.push(input[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    let last = input[start..].trim();
    if !last.is_empty() {
        parts.push(last);
    }
    parts
}

struct NodeOptions {
    kind: NodeKind,
    rotation: i16,
    anchor: LabelAnchor,
    token: String,
    extras: String,
}

fn node_options(opts: &str) -> NodeOptions {
    let mut token = String::new();
    let mut extras = String::new();
    let mut kind = NodeKind::Text;
    let mut has_draw = false;
    let mut rotation = 0i16;
    let mut anchor = LabelAnchor::Center;
    for part in split_top_level_commas(opts) {
        let lower = part.to_ascii_lowercase();
        if let Some((k, v)) = part.split_once('=') {
            if k.trim().eq_ignore_ascii_case("rotate")
                && let Ok(deg) = v.trim().parse::<f32>()
            {
                rotation = (deg.round() as i32).rem_euclid(360) as i16;
            } else {
                push_option(&mut extras, part);
            }
            continue;
        }
        let before = kind;
        let mut known = true;
        match lower.as_str() {
            "ground" | "tlground" | "rground" | "sground" | "eground" | "cground" => {
                kind = NodeKind::Ground;
            }
            "vcc" | "vee" => kind = NodeKind::Vcc,
            "circ" | "ocirc" | "bullet" => kind = NodeKind::Junction,
            "op amp" => kind = NodeKind::OpAmp,
            "npn" => kind = NodeKind::Npn,
            "pnp" => kind = NodeKind::Pnp,
            "nmos" | "nigfete" | "nfet" => kind = NodeKind::Nmos,
            "pmos" | "pigfete" | "pfet" => kind = NodeKind::Pmos,
            "and port" | "ieee and port" | "american and port" | "european and port" => {
                kind = NodeKind::AndGate;
            }
            "or port" | "ieee or port" | "american or port" | "european or port" => {
                kind = NodeKind::OrGate;
            }
            "not port" | "ieee not port" | "american not port" | "european not port" => {
                kind = NodeKind::NotGate;
            }
            "nand port" | "ieee nand port" | "american nand port" | "european nand port" => {
                kind = NodeKind::NandGate;
            }
            "nor port" | "ieee nor port" | "american nor port" | "european nor port" => {
                kind = NodeKind::NorGate;
            }
            "xor port" | "ieee xor port" | "american xor port" | "european xor port" => {
                kind = NodeKind::XorGate;
            }
            "xnor port" | "ieee xnor port" | "american xnor port" | "european xnor port" => {
                kind = NodeKind::XnorGate;
            }
            "buffer port" | "ieee buffer port" | "american buffer port" => {
                kind = NodeKind::BufferGate;
            }
            "circle" => kind = NodeKind::Circle,
            "rectangle" => kind = NodeKind::Box,
            "triangle" => kind = NodeKind::Triangle,
            "right angle" => kind = NodeKind::RightAngle,
            "angle arc" => kind = NodeKind::AngleArc,
            "point" => kind = NodeKind::PointMarker,
            "router" => kind = NodeKind::Router,
            "switch" => kind = NodeKind::Switch,
            "server" => kind = NodeKind::Server,
            "database" | "db" | "cylinder" => kind = NodeKind::Database,
            "cloud" => kind = NodeKind::Cloud,
            "client" | "host" | "workstation" => kind = NodeKind::ClientHost,
            "draw" => has_draw = true,
            "left" => anchor = LabelAnchor::Left,
            "right" => anchor = LabelAnchor::Right,
            "above" => anchor = LabelAnchor::Above,
            "below" => anchor = LabelAnchor::Below,
            "" => {}
            _ => {
                known = false;
                push_option(&mut extras, part);
            }
        }
        if known && kind != before && !matches!(kind, NodeKind::Box | NodeKind::Circle) {
            token = part.trim().to_owned();
        }
    }
    if kind == NodeKind::Text && has_draw {
        kind = NodeKind::Box;
    }
    NodeOptions {
        kind,
        rotation,
        anchor,
        token,
        extras,
    }
}

fn parse_coordinate_statement(
    stmt: &str,
    nodes: &[CircuitNode],
    named: &HashMap<String, usize>,
    coords: &HashMap<String, [f32; 2]>,
) -> Option<(String, [f32; 2])> {
    let mut cur = Cursor::new(stmt);
    if !cur.eat_keyword("\\coordinate") {
        return None;
    }
    let _ = cur.parse_brackets();
    let name = cur.parse_optional_node_name();
    if name.is_empty() || !cur.eat_keyword("at") {
        return None;
    }
    let pos = cur.parse_coord(None, nodes, named, coords)?;
    if !cur.eat(";") {
        return None;
    }
    cur.skip_ws();
    if !cur.rest().is_empty() {
        return None;
    }
    Some((name, pos))
}

fn parse_node_statement(
    stmt: &str,
    nodes: &[CircuitNode],
    named: &HashMap<String, usize>,
    coords: &HashMap<String, [f32; 2]>,
) -> Option<CircuitNode> {
    let mut cur = Cursor::new(stmt);
    if !cur.eat_keyword("\\node") {
        return None;
    }
    let opts = cur.parse_brackets().unwrap_or("");
    let mut name = cur.parse_optional_node_name();
    let mut pos = None;
    if cur.eat_keyword("at") {
        pos = cur.parse_coord(None, nodes, named, coords);
    }
    if name.is_empty() {
        name = cur.parse_optional_node_name();
    }
    if pos.is_none() && cur.eat_keyword("at") {
        pos = cur.parse_coord(None, nodes, named, coords);
    }
    let pos = pos?;
    let label = cur.parse_braces()?.trim().to_owned();
    if !cur.eat(";") {
        return None;
    }
    cur.skip_ws();
    if !cur.rest().is_empty() {
        return None;
    }
    let options = node_options(opts);
    Some(CircuitNode {
        kind: options.kind,
        pos,
        label,
        rotation: options.rotation,
        name,
        anchor: options.anchor,
        outline: None,
        token: options.token,
        extras: options.extras,
    })
}

fn parse_terminal_spec(spec: &str) -> Option<(Terminal, Terminal)> {
    let parse_char = |ch: char| -> Option<Terminal> {
        match ch {
            '*' => Some(Terminal::Dot),
            'o' => Some(Terminal::Open),
            _ => None,
        }
    };
    let s = spec.trim();
    if let Some((left, right)) = s.split_once('-') {
        let l = match left {
            "" => Terminal::None,
            t if t.len() == 1 => parse_char(t.chars().next()?)?,
            _ => return None,
        };
        let r = match right {
            "" => Terminal::None,
            t if t.len() == 1 => parse_char(t.chars().next()?)?,
            _ => return None,
        };
        if l != Terminal::None || r != Terminal::None {
            return Some((l, r));
        }
    }
    None
}

fn push_option(options: &mut String, part: &str) {
    if !options.is_empty() {
        options.push_str(", ");
    }
    options.push_str(part.trim());
}

fn parse_to_spec(spec: &str, from: [f32; 2], to: [f32; 2]) -> Option<CircuitComponent> {
    let mut comp = CircuitComponent::new(ComponentKind::Wire, from, to);
    let mut found_kind = false;
    for part in split_top_level_commas(spec) {
        if part.is_empty() {
            continue;
        }
        if let Some((key, val)) = part.split_once('=') {
            let k = key.trim();
            let v = unwrap_braces(val).trim().to_owned();
            let written = |default: &str| {
                if k == default {
                    String::new()
                } else {
                    k.to_owned()
                }
            };
            match k {
                "l" | "l_" | "l^" | "a" | "a_" | "a^" => {
                    comp.keys[0] = written("l");
                    comp.label = v;
                }
                "i" | "i>" | "i<" | "i_" | "i^" | "i>_" | "i>^" | "i<_" | "i<^" | "f" | "f_"
                | "f^" => {
                    comp.keys[1] = written("i");
                    comp.current = v;
                }
                "v" | "v>" | "v<" | "v_" | "v^" | "v>_" | "v>^" | "v<_" | "v<^" => {
                    comp.keys[2] = written("v");
                    comp.voltage = v;
                }
                _ => {
                    // CircuiTikZ shorthand: `to[R=$R_1$]`, `to[V=$5\text{V}$]`, `to[C=$C_1$]`
                    if let Some(kind) = ComponentKind::from_token(k) {
                        comp.kind = kind;
                        comp.token = k.to_owned();
                        comp.label = v;
                        found_kind = true;
                    } else {
                        push_option(&mut comp.extras, part);
                    }
                }
            }
            continue;
        }
        if let Some((start, end)) = parse_terminal_spec(part) {
            comp.start_terminal = start;
            comp.end_terminal = end;
            continue;
        }
        if let Some(kind) = ComponentKind::from_token(part) {
            comp.kind = kind;
            comp.token = part.trim().to_owned();
            found_kind = true;
            continue;
        }
        if !found_kind {
            return None;
        }
        push_option(&mut comp.extras, part);
    }
    Some(comp)
}

fn parse_draw_statement(
    stmt: &str,
    existing_nodes: &[CircuitNode],
    named: &HashMap<String, usize>,
    coords: &mut HashMap<String, [f32; 2]>,
) -> Option<(Vec<CircuitComponent>, Vec<CircuitNode>)> {
    let mut cur = Cursor::new(stmt);
    let fill = cur.eat_keyword("\\filldraw");
    if !fill && !cur.eat_keyword("\\draw") && !cur.eat_keyword("\\path") {
        return None;
    }
    let draw_opts = cur.parse_brackets().unwrap_or("");
    if fill && draw_opts.trim() != "white" {
        return None;
    }
    let mut arrow_mode = 0u8; // 0 = plain, 1 = ->, 2 = <->
    let mut dashed = false;
    let mut reverse_arrow = false;
    for part in split_top_level_commas(draw_opts) {
        let lower = part.to_ascii_lowercase();
        match lower.as_str() {
            "<->" | "stealth-stealth" | "latex-latex" => {
                arrow_mode = 2;
            }
            "->" | "-stealth" | "-latex" => {
                arrow_mode = 1;
            }
            "<-" | "stealth-" | "latex-" => {
                arrow_mode = 1;
                reverse_arrow = true;
            }
            "white" if fill => {}
            "dashed" | "dotted" | "densely dashed" | "loosely dashed" => {
                dashed = true;
            }
            "" | "thick" | "thin" | "semithick" | "very thick" | "ultra thick" | "draw"
            | "black" | "gray" => {}
            _ => return None,
        }
    }
    let line_kind = match (dashed, arrow_mode) {
        (false, 0) => ComponentKind::Wire,
        (false, 1) => ComponentKind::Arrow,
        (false, _) => ComponentKind::BidirectionalArrow,
        (true, 0) => ComponentKind::DashedLine,
        (true, 1) => ComponentKind::DashedArrow,
        (true, _) => ComponentKind::DimensionLine,
    };

    let mut pos = cur.parse_coord(None, existing_nodes, named, coords)?;
    if fill && !cur.rest().trim_start().starts_with("circle") {
        return None;
    }
    let mut inline_coords = Vec::new();
    let mut comps = Vec::new();
    let mut nodes = Vec::new();

    loop {
        cur.skip_ws();
        if cur.eat(";") {
            cur.skip_ws();
            if cur.rest().is_empty() && (!comps.is_empty() || !nodes.is_empty()) {
                coords.extend(inline_coords);
                return Some((comps, nodes));
            }
            return None;
        }
        // A bare coordinate begins another subpath without adding a line
        // between it and the previous point. The Markdown insert uses this.
        if cur.rest().starts_with('(') {
            pos = cur.parse_coord(Some(pos), existing_nodes, named, coords)?;
            continue;
        }
        if cur.eat_keyword("to") {
            let spec = cur.parse_brackets().unwrap_or("");
            let next = cur.parse_coord(Some(pos), existing_nodes, named, coords)?;
            let comp = parse_to_spec(spec, pos, next)?;
            comps.push(comp);
            pos = next;
            continue;
        }
        if cur.eat("--") {
            let mut inline_label = String::new();
            if cur.eat_keyword("node") {
                let _ = cur.parse_brackets();
                let _ = cur.parse_optional_node_name();
                if let Some(text) = cur.parse_braces() {
                    inline_label = text.trim().to_owned();
                }
            }
            let next = cur.parse_coord(Some(pos), existing_nodes, named, coords)?;
            let (from, to) = if reverse_arrow {
                (next, pos)
            } else {
                (pos, next)
            };
            let mut comp = CircuitComponent::new(line_kind, from, to);
            comp.label = inline_label;
            comps.push(comp);
            pos = next;
            continue;
        }
        if cur.eat("-|") {
            let next = cur.parse_coord(Some(pos), existing_nodes, named, coords)?;
            let corner = [next[0], pos[1]];
            if (corner[0] - pos[0]).abs() > 1e-4 {
                comps.push(CircuitComponent::new(ComponentKind::Wire, pos, corner));
            }
            if (next[1] - corner[1]).abs() > 1e-4 {
                comps.push(CircuitComponent::new(line_kind, corner, next));
            }
            pos = next;
            continue;
        }
        if cur.eat("|-") {
            let next = cur.parse_coord(Some(pos), existing_nodes, named, coords)?;
            let corner = [pos[0], next[1]];
            if (corner[1] - pos[1]).abs() > 1e-4 {
                comps.push(CircuitComponent::new(ComponentKind::Wire, pos, corner));
            }
            if (next[0] - corner[0]).abs() > 1e-4 {
                comps.push(CircuitComponent::new(line_kind, corner, next));
            }
            pos = next;
            continue;
        }
        if cur.eat_keyword("coordinate") {
            let name = cur.parse_optional_node_name();
            if name.is_empty() {
                return None;
            }
            inline_coords.push((name, pos));
            continue;
        }
        if cur.eat_keyword("rectangle") {
            let other = cur.parse_coord(Some(pos), existing_nodes, named, coords)?;
            let center = [0, 1].map(|i| (pos[i] + other[i]) * 0.5);
            let size = [0, 1].map(|i| (pos[i] - other[i]).abs());
            let mut rect = CircuitNode::new(NodeKind::Box, center);
            rect.label.clear();
            rect.outline = Some(Outline::Rectangle {
                size,
                dashed,
                gray: draw_opts.contains("gray"),
            });
            nodes.push(rect);
            pos = other;
            continue;
        }
        if cur.eat_keyword("circle") {
            let dim = cur.parse_parens().or_else(|| cur.parse_brackets())?.trim();
            let radius = dim
                .strip_prefix("radius=")
                .unwrap_or(dim)
                .trim_end_matches("cm")
                .trim()
                .parse::<f32>()
                .ok()?;
            if !radius.is_finite() || radius <= 0. || radius > MAX_COORD {
                return None;
            }
            let mut circle = CircuitNode::new(NodeKind::Circle, pos);
            circle.label.clear();
            circle.outline = Some(Outline::Circle {
                radius,
                white_fill: fill,
            });
            nodes.push(circle);
            continue;
        }
        if cur.eat_keyword("node") {
            let opts = cur.parse_brackets().unwrap_or("");
            let name = cur.parse_optional_node_name();
            let label = cur.parse_braces()?.trim().to_owned();
            let options = node_options(opts);
            nodes.push(CircuitNode {
                kind: options.kind,
                pos,
                label,
                rotation: options.rotation,
                name,
                anchor: options.anchor,
                outline: None,
                token: options.token,
                extras: options.extras,
            });
            continue;
        }
        return None;
    }
}

// ---------------------------------------------------------------------------
// Markdown Fenced Code Block Utilities (for exact in-place note updates)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FencedDiagram {
    pub kind: DiagramKind,
    /// Byte range covering the entire fenced block (opening fence through closing fence).
    pub block_range: Range<usize>,
    /// Byte range covering only the diagram body inside the fences.
    pub body_range: Range<usize>,
    pub body: String,
}

/// Find all `circuitikz` and `tikz` fenced code blocks in a Markdown document with exact byte spans.
pub fn find_fenced_diagrams(markdown: &str) -> Vec<FencedDiagram> {
    use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
    let mut out = Vec::new();
    let mut open: Option<(DiagramKind, Range<usize>, String)> = None;
    for (event, range) in Parser::new_ext(markdown, Options::all()).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                if let Some(kind) = DiagramKind::from_fence(&info) {
                    open = Some((kind, range, String::new()));
                }
            }
            Event::Text(text) => {
                if let Some((_, _, body)) = &mut open {
                    body.push_str(&text);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((kind, block_range, mut body)) = open.take() {
                    if body.ends_with('\n') {
                        body.pop();
                    }
                    let body_range = inner_body_range(markdown, &block_range);
                    out.push(FencedDiagram {
                        kind,
                        block_range,
                        body_range,
                        body,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// Find the `circuitikz` / `tikz` fenced block containing the given character index in `markdown`.
pub fn find_fenced_diagram_at_char(markdown: &str, char_offset: usize) -> Option<FencedDiagram> {
    let byte_offset = markdown
        .char_indices()
        .nth(char_offset)
        .map_or(markdown.len(), |(idx, _)| idx);
    find_fenced_diagrams(markdown).into_iter().find(|block| {
        block.block_range.start <= byte_offset && byte_offset <= block.block_range.end
    })
}

fn inner_body_range(markdown: &str, block_range: &Range<usize>) -> Range<usize> {
    let slice = match markdown.get(block_range.clone()) {
        Some(s) => s,
        None => return block_range.clone(),
    };
    let Some(first_nl) = slice.find('\n') else {
        return block_range.end..block_range.end;
    };
    let body_start = block_range.start + first_nl + 1;
    let fence_char = slice.trim_start().chars().next().unwrap_or('`');
    let mut end = block_range.end;
    let trimmed_end = slice.trim_end_matches(['\r', '\n']);
    if let Some(last_nl) = trimmed_end.rfind('\n') {
        let last_line = trimmed_end[last_nl + 1..].trim();
        if last_line.len() >= 3 && last_line.chars().all(|c| c == fence_char) {
            end = block_range.start + last_nl;
        }
    }
    body_start..end.max(body_start)
}

/// Replace a circuit block in raw Markdown: prefers the matching fenced `circuitikz`/`tikz`/`latex`
/// block, falling back to replacing a bare `\begin{circuitikz}...\end{circuitikz}` occurrence.
pub fn replace_circuit_block(
    markdown: &str,
    block_range: Range<usize>,
    new_body: &str,
) -> Option<(String, Range<usize>)> {
    let slice = markdown.get(block_range.clone())?;
    let trimmed = slice.trim_start();
    let old_total = markdown.len();
    let old_end = block_range.end;
    if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
        let updated = replace_fenced_block_body(markdown, block_range.clone(), new_body)?;
        let new_end = updated
            .len()
            .saturating_sub(old_total.saturating_sub(old_end));
        Some((updated, block_range.start..new_end))
    } else {
        let clean = new_body.trim_end_matches('\n');
        let mut updated = String::with_capacity(markdown.len() + clean.len());
        updated.push_str(&markdown[..block_range.start]);
        updated.push_str(clean);
        updated.push_str(&markdown[block_range.end..]);
        let new_end = block_range.start + clean.len();
        Some((updated, block_range.start..new_end))
    }
}

/// Locate the byte range of a circuit block in raw `markdown` by matching its parsed body text
/// (handling both fenced blocks and bare `\begin{circuitikz}...\end{circuitikz}` environments).
pub fn locate_circuit_block(markdown: &str, target_text: &str) -> Option<Range<usize>> {
    let want = target_text.trim();
    for block in find_fenced_diagrams(markdown) {
        if block.body.trim() == want {
            return Some(block.block_range);
        }
    }
    // Also check ```latex / ```tex fences containing circuitikz, or bare environments.
    use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
    let mut open: Option<(Range<usize>, String)> = None;
    for (event, range) in Parser::new_ext(markdown, Options::all()).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                let tok = info.split_whitespace().next().unwrap_or("");
                if matches!(tok, "circuit" | "latex" | "tex") {
                    open = Some((range, String::new()));
                }
            }
            Event::Text(text) => {
                if let Some((_, body)) = &mut open {
                    body.push_str(&text);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((block_range, body)) = open.take()
                    && body.trim() == want
                {
                    return Some(block_range);
                }
            }
            _ => {}
        }
    }
    if !want.is_empty()
        && let Some(pos) = markdown.find(want)
    {
        return Some(pos..pos + want.len());
    }
    None
}

/// Replace only the inner body of a fenced code block in `markdown`, preserving fence markers and surrounding text.
pub fn replace_fenced_block_body(
    markdown: &str,
    block_range: Range<usize>,
    new_body: &str,
) -> Option<String> {
    let slice = markdown.get(block_range.clone())?;
    let first_nl = slice.find('\n')?;
    let open_line = &slice[..=first_nl];
    let fence_char = open_line.trim_start().chars().next().unwrap_or('`');
    let indent_len = open_line.len() - open_line.trim_start().len();
    let indent = &open_line[..indent_len];
    let fence_count = open_line[indent_len..]
        .chars()
        .take_while(|&c| c == fence_char)
        .count()
        .max(3);

    let trailing_newline = slice.ends_with('\n');
    let without_trailing_nl = slice.strip_suffix('\n').unwrap_or(slice);
    let closing_line = without_trailing_nl
        .rfind('\n')
        .map(|pos| &without_trailing_nl[pos + 1..])
        .filter(|line| {
            let t = line.trim();
            t.len() >= fence_count && t.chars().all(|c| c == fence_char)
        });

    let mut replacement = String::with_capacity(open_line.len() + new_body.len() + 16);
    replacement.push_str(open_line);
    let clean_body = new_body.trim_end_matches('\n');
    if !clean_body.is_empty() {
        replacement.push_str(clean_body);
        replacement.push('\n');
    }
    if let Some(close) = closing_line {
        replacement.push_str(close);
    } else {
        replacement.push_str(indent);
        for _ in 0..fence_count {
            replacement.push(fence_char);
        }
    }
    if trailing_newline {
        replacement.push('\n');
    }

    let mut out = String::with_capacity(markdown.len() + replacement.len());
    out.push_str(&markdown[..block_range.start]);
    out.push_str(&replacement);
    out.push_str(&markdown[block_range.end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chained_circuitikz_and_round_trips_cleanly() {
        let src = r#"\begin{circuitikz}[american]
  \draw (0,0) to[V, l=$V_s$, i=$I_1$] (0,3)
        to[R, l={$R_1 = 10\,\Omega$}] (4,3)
        to[C, l=$C_1$, *-*] (4,0)
        -- (0,0);
  \draw (4,3) to[short, -o] (6,3);
  \draw (4,0) node[ground] {};
  \node at (6.5,3) {$V_{out}$};
\end{circuitikz}"#;
        let diagram = CircuitDiagram::parse(DiagramKind::Circuitikz, src);
        assert_eq!(diagram.env_options, "american");
        assert_eq!(diagram.components.len(), 5);
        assert_eq!(diagram.components[0].kind, ComponentKind::VoltageSource);
        assert_eq!(diagram.components[0].label, "$V_s$");
        assert_eq!(diagram.components[0].current, "$I_1$");
        assert_eq!(diagram.components[1].kind, ComponentKind::Resistor);
        assert_eq!(diagram.components[1].label, "$R_1 = 10\\,\\Omega$");
        assert_eq!(diagram.components[2].kind, ComponentKind::Capacitor);
        assert_eq!(diagram.components[2].start_terminal, Terminal::Dot);
        assert_eq!(diagram.components[2].end_terminal, Terminal::Dot);
        assert_eq!(diagram.components[3].kind, ComponentKind::Wire);
        assert_eq!(diagram.components[4].end_terminal, Terminal::Open);
        assert_eq!(diagram.nodes.len(), 2);
        assert_eq!(diagram.nodes[0].kind, NodeKind::Ground);
        assert_eq!(diagram.nodes[1].kind, NodeKind::Text);
        assert!(diagram.raw_lines.is_empty());

        let regenerated = diagram.to_latex();
        let reparsed = CircuitDiagram::parse(DiagramKind::Circuitikz, &regenerated);
        assert_eq!(diagram, reparsed);
    }

    #[test]
    fn parses_xor_logic_gate_with_named_pins_and_document_wrapper() {
        let src = r#"\documentclass{article}
\usepackage{circuitikz}

\begin{document}
\begin{circuitikz}
    % Draw the XOR gate
    \draw (0,0) node[xor port] (my_xor) {};

    % Label inputs and output
    \draw (my_xor.in 1) -- ++(-0.5,0) node[left] {A};
    \draw (my_xor.in 2) -- ++(-0.5,0) node[left] {B};
    \draw (my_xor.out) -- ++(0.5,0) node[right] {Y};
\end{circuitikz}
\end{document}"#;
        let diagram = CircuitDiagram::parse(DiagramKind::Circuitikz, src);
        assert_eq!(diagram.components.len(), 3);
        assert_eq!(diagram.nodes.len(), 4);
        assert_eq!(diagram.nodes[0].kind, NodeKind::XorGate);
        assert_eq!(diagram.nodes[0].name, "my_xor");
        assert_eq!(diagram.nodes[1].label, "A");
        assert_eq!(diagram.nodes[1].anchor, LabelAnchor::Left);
        assert_eq!(diagram.nodes[2].label, "B");
        assert_eq!(diagram.nodes[3].label, "Y");
        assert_eq!(diagram.nodes[3].anchor, LabelAnchor::Right);
        assert!(diagram.preamble.contains("\\documentclass{article}"));
        assert!(diagram.postamble.contains("\\end{document}"));
        // Only the two % comments are in raw_lines; every draw statement parsed cleanly!
        assert_eq!(diagram.raw_lines.len(), 2);
        assert!(diagram.raw_lines.iter().all(|l| l.starts_with('%')));
        let svg = diagram.to_svg(false).unwrap();
        assert!(svg.contains(">A<") && svg.contains(">B<") && svg.contains(">Y<"));
    }

    #[test]
    fn visual_edits_keep_part_spelling_direction_and_extra_options() {
        let source = r"\begin{circuitikz}
\draw (0,0) node[pnp, xscale=-1] (Q) {};
\draw (3,0) node[pmos] (M) {};
\draw (6,0) node[vee] {-5V};
\draw (0,3) to[zD, l_=$D_1$, i<=$I$, mirror] (2,3);
\draw (2,3) to[eC, v<=$V$, color=red] (4,3);
\draw (4,3) to[pR=$P$] (6,3);
\draw (6,3) to[vR] (8,3);
\end{circuitikz}";
        let diagram = CircuitDiagram::parse(DiagramKind::Circuitikz, source);
        assert!(diagram.raw_lines.is_empty(), "{:?}", diagram.raw_lines);
        let latex = diagram.to_latex();
        for kept in [
            "node[pnp, xscale=-1]",
            "node[pmos]",
            "node[vee]",
            "to[zD, l_=$D_1$, i<=$I$, mirror]",
            "to[eC, v<=$V$, color=red]",
            "to[pR, l=$P$]",
            "to[vR]",
        ] {
            assert!(latex.contains(kept), "{kept}\n{latex}");
        }
        let again = CircuitDiagram::parse(DiagramKind::Circuitikz, &latex);
        assert_eq!(again.to_latex(), latex);
        assert_eq!(diagram.nodes[0].pin_position("E"), Some([0.25, 0.75]));
        let mut changed = diagram.clone();
        changed.components[0].kind = ComponentKind::Resistor;
        assert!(changed.to_latex().contains("to[R, l_="));
    }

    #[test]
    fn preserves_unsupported_tikz_lines_without_data_loss() {
        let src = r#"\begin{tikzpicture}
  % Keep this comment
  \node[draw, rectangle] at (0,0) {Start};
  \draw[->] (1,0) -- (3,0);
  \draw[dashed, red] (0,0) parabola (3,2);
\end{tikzpicture}"#;
        let diagram = CircuitDiagram::parse(DiagramKind::Tikz, src);
        assert_eq!(diagram.nodes.len(), 1);
        assert_eq!(diagram.nodes[0].kind, NodeKind::Box);
        assert_eq!(diagram.components.len(), 1);
        assert_eq!(diagram.components[0].kind, ComponentKind::Arrow);
        assert_eq!(diagram.raw_lines.len(), 2);
        assert!(diagram.raw_lines[0].contains("Keep this comment"));
        assert!(diagram.raw_lines[1].contains("parabola"));

        let latex = diagram.to_latex();
        assert!(latex.contains("\\draw[dashed, red] (0,0) parabola (3,2);"));
        assert!(latex.contains("% Keep this comment"));
    }

    #[test]
    fn circuit_captions_and_decoration_keep_their_source_geometry() {
        let src = r"\draw (0,0) node[and port] (A) {};
\node at (A.in 1) {\scriptsize a};
\filldraw[white] (0.8,2.8) circle (0.06);
\draw (0.8,2.8) circle (0.06);
\draw[dashed,gray] (-0.2,-3.4) rectangle (9.8,3.4);
\node[draw,align=center] (callout) at (11.5,1.5) {gate\\interface};";
        let diagram = CircuitDiagram::parse(DiagramKind::Circuitikz, src);
        assert!(diagram.raw_lines.is_empty(), "{:?}", diagram.raw_lines);
        let svg = diagram.to_svg(false).unwrap();
        assert!(!svg.contains("scriptsize"));
        assert!(svg.contains(">a<") && svg.contains(">gate<") && svg.contains(">interface<"));
        assert!(svg.contains("r=\"3.60\""));
        assert!(diagram.bounds().0[1] <= -3.4);
        assert!(diagram.nodes[4].pin_points().is_empty());
        let latex = diagram.to_latex();
        assert!(latex.contains(r"\scriptsize a"));
        assert!(latex.contains("rectangle (9.8,3.4)"));
        assert_eq!(
            CircuitDiagram::parse(diagram.kind, &latex).to_latex(),
            latex
        );
    }

    #[test]
    fn full_size_export_fits_the_view_box() {
        let diagram =
            CircuitDiagram::parse(DiagramKind::Circuitikz, r"\draw (-200,-200) -- (200,200);");
        let svg = diagram.to_svg(false).unwrap();
        for attr in ["x1", "y1", "x2", "y2"] {
            let value = svg
                .split_once(&format!("{attr}=\""))
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap()
                .parse::<f32>()
                .unwrap();
            assert!((0.0..2400.).contains(&value), "{attr} is clipped in {svg}");
        }
    }

    #[test]
    fn every_device_pin_touches_a_drawn_lead_and_survives_latex_export() {
        for &kind in NodeKind::ALL {
            for angle in [0, 90, 180, 270] {
                let mut node = CircuitNode::new(kind, [1.5, -2.]);
                if node.pin_names().is_empty() {
                    continue;
                }
                node.rotation = angle;
                let mut cmds = vec![];
                node_primitives(&node, &mut cmds);
                let mut diagram = CircuitDiagram::default();
                for pin in node.pin_points() {
                    assert!(cmds.iter().any(|cmd|matches!(cmd,DrawCmd::Line{a,b,..} if clamp_point(*a)==pin||clamp_point(*b)==pin)),"{kind:?} at {angle}° missing {pin:?}");
                    diagram.components.push(CircuitComponent::new(
                        ComponentKind::Wire,
                        pin,
                        [5., pin[1]],
                    ));
                }
                diagram.nodes.push(node);
                let tex = diagram.to_latex();
                let reopened = CircuitDiagram::parse(diagram.kind, &tex);
                assert_eq!(diagram.components, reopened.components, "{tex}");
                assert_eq!(tex, reopened.to_latex());
            }
        }
    }

    #[test]
    fn restarting_a_path_never_bridges_disconnected_wires() {
        let d = CircuitDiagram::parse(
            DiagramKind::Circuitikz,
            r"\draw (0,0) to[V] (0,2) (0,2) to[R] (3,2) (3,2) to[R] (3,0) (3,0) -- (0,0)
               (8,0) -- (8,1);",
        );
        assert!(d.raw_lines.is_empty());
        assert_eq!(d.components.len(), 5);
        assert_eq!(d.components[4].from, [8., 0.]);
    }

    #[test]
    fn named_coordinate_in_a_path_is_available_to_later_branches() {
        let d = CircuitDiagram::parse(
            DiagramKind::Circuitikz,
            r"\draw (0,0) to[R] (2,0) coordinate (branch) -- (3,0);
\draw (branch) to[C] (2,-2);",
        );
        assert!(d.raw_lines.is_empty());
        assert_eq!(d.components[2].from, d.components[0].to);
    }

    #[test]
    fn parses_orthogonal_corners_and_all_templates_produce_valid_svg() {
        let corner =
            CircuitDiagram::parse(DiagramKind::Circuitikz, "\\draw (0,0) -| (2,3) |- (4,1);");
        assert_eq!(corner.components.len(), 4);
        assert_eq!(corner.components[0].to, [2.0, 0.0]);
        assert_eq!(corner.components[1].to, [2.0, 3.0]);

        for template in TEMPLATES {
            let parsed = CircuitDiagram::parse(template.kind, template.source);
            assert!(
                !parsed.components.is_empty() || !parsed.nodes.is_empty(),
                "template {} parsed empty",
                template.name
            );
            assert!(
                parsed.raw_lines.is_empty(),
                "template {} had unparsed lines: {:?}",
                template.name,
                parsed.raw_lines
            );
            let latex = parsed.to_latex();
            let reopened = CircuitDiagram::parse(template.kind, &latex);
            assert_eq!(reopened.components, parsed.components, "{}", template.name);
            assert_eq!(reopened.to_latex(), latex, "{}", template.name);
            let svg = parsed.to_svg(false).unwrap();
            assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>"));
        }
    }

    #[test]
    fn display_label_prettifies_latex_engineering_notation() {
        assert_eq!(display_label("$R_1 = 10\\,\\text{k}\\Omega$"), "R₁ = 10 kΩ");
        assert_eq!(display_label("$V_{out}$"), "Vₒᵤₜ");
        assert_eq!(display_label("$100\\,\\mu\\mathrm{F}$"), "100 μF");
    }

    #[test]
    fn fenced_diagram_discovery_and_in_place_replacement_preserve_surroundings() {
        let md = "# Lab π\n\nIntro paragraph.\n\n```circuitikz\n\\draw (0,0) to[R] (2,0);\n```\n\nMiddle.\n\n~~~tikz\n\\draw[->] (0,0) -- (2,0);\n~~~\n\nEnd.";
        let blocks = find_fenced_diagrams(md);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].kind, DiagramKind::Circuitikz);
        assert_eq!(blocks[1].kind, DiagramKind::Tikz);

        let updated = replace_fenced_block_body(
            md,
            blocks[1].block_range.clone(),
            "\\draw[<->] (0,0) -- (4,0);",
        )
        .unwrap();
        assert!(updated.contains("```circuitikz\n\\draw (0,0) to[R] (2,0);\n```"));
        assert!(updated.contains("~~~tikz\n\\draw[<->] (0,0) -- (4,0);\n~~~"));
        assert!(updated.starts_with("# Lab π\n\nIntro paragraph."));
        assert!(updated.ends_with("\n\nEnd."));

        let inside_char = md[..blocks[0].body_range.start + 3].chars().count();
        let found = find_fenced_diagram_at_char(md, inside_char).unwrap();
        assert_eq!(found.kind, DiagramKind::Circuitikz);
        assert!(find_fenced_diagram_at_char(md, 2).is_none());
    }
    #[test]
    fn filled_shapes_stay_below_the_labels_on_them() {
        let source = "\\draw[fill=gray!20] (0,1) -- (0,-1) -- (2,0) -- cycle;\n\\node at (0.8,0) {Mux};\n\\node[draw] (a) at (4,0) {A};\n\\fill (a.north) circle (0.1);";
        let latex = CircuitDiagram::parse(DiagramKind::Circuitikz, source).to_latex();
        let place = |part: &str| latex.find(part).expect(part);
        assert!(place("cycle") < place("Mux"));
        assert!(place("(a.north)") > place("(a)"));
        assert_eq!(latex.matches("cycle").count(), 1);
    }
}
