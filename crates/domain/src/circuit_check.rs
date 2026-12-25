//! Wiring checks, a DC operating point and a SPICE netlist for a drawn circuit.
//!
//! The solver is modified nodal analysis with ideal parts: sources hold their value, inductors,
//! fuses and ammeters are shorts, capacitors and voltmeters are open, diodes have a fixed
//! forward drop, and op amps hold their inputs equal. It teaches, it doesn't replace SPICE.
use crate::circuitikz::{
    CircuitComponent, CircuitDiagram, ComponentKind, NodeKind, Terminal, display_label,
};
use std::collections::{BTreeMap, HashMap};

type Point = [f32; 2];
type Key = (i32, i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    pub message: String,
    /// Where to look on the canvas.
    pub at: Point,
}

/// What one part does at the operating point. Current flows from its start to its end.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub component: usize,
    pub volts: f64,
    pub amps: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Operating {
    /// One point on each net, with its voltage.
    pub nets: Vec<(Point, f64)>,
    pub parts: Vec<Reading>,
    pub assumptions: Vec<String>,
}

fn key(p: Point) -> Key {
    ((p[0] * 100.).round() as i32, (p[1] * 100.).round() as i32)
}

struct Nets {
    parent: Vec<usize>,
    index: HashMap<Key, usize>,
    points: Vec<Point>,
}

impl Nets {
    fn id(&mut self, p: Point) -> usize {
        *self.index.entry(key(p)).or_insert_with(|| {
            self.parent.push(self.parent.len());
            self.points.push(p);
            self.parent.len() - 1
        })
    }
    fn root(&self, mut i: usize) -> usize {
        while self.parent[i] != i {
            i = self.parent[i];
        }
        i
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.parent[a.max(b)] = a.min(b);
    }
    fn net(&self, p: Point) -> usize {
        self.root(self.index[&key(p)])
    }
}

/// Is `p` strictly inside the segment, close enough to touch it?
fn on_wire(p: Point, a: Point, b: Point) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < 1e-4 {
        return false;
    }
    let along = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length;
    let away = ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / length;
    away < 0.006 && along > 0.006 && along < length - 0.006
}

fn is_part(c: &CircuitComponent) -> bool {
    c.kind.is_circuit_only()
}

fn nets(diagram: &CircuitDiagram) -> Nets {
    let mut nets = Nets {
        parent: Vec::new(),
        index: HashMap::new(),
        points: Vec::new(),
    };
    for c in &diagram.components {
        if is_part(c) || c.kind == ComponentKind::Wire {
            let (a, b) = (nets.id(c.from), nets.id(c.to));
            if c.kind == ComponentKind::Wire {
                nets.join(a, b);
            }
        }
    }
    for node in &diagram.nodes {
        if node.kind.is_circuit_only() {
            for pin in node.pin_points() {
                nets.id(pin);
            }
        }
    }
    // An end that lands on the middle of a wire touches it, like a T in a printed schematic.
    for i in 0..nets.points.len() {
        for wire in &diagram.components {
            if wire.kind == ComponentKind::Wire && on_wire(nets.points[i], wire.from, wire.to) {
                let end = nets.net(wire.from);
                nets.join(i, end);
            }
        }
    }
    nets
}

/// Reads the value in a label: `$10\,k\Omega$`, `R_1 = 4.7k`, `4k7`, `1e3`, `100 nF`, `+5V`.
pub fn parse_value(label: &str) -> Option<f64> {
    let text = display_label(label).replace('−', "-");
    let text = text.rsplit(['=', '\n']).next()?.trim();
    // Scientific notation (`1e3`, `4.7e-6`) or plain number.
    let mut end = 0usize;
    let bytes = text.as_bytes();
    while end < bytes.len() {
        let ch = bytes[end] as char;
        if ch.is_ascii_digit() || ch == '.' || (end == 0 && matches!(ch, '+' | '-')) {
            end += 1;
        } else if matches!(ch, 'e' | 'E') && end > 0 {
            let mut next = end + 1;
            if next < bytes.len() && matches!(bytes[next] as char, '+' | '-') {
                next += 1;
            }
            if next < bytes.len() && (bytes[next] as char).is_ascii_digit() {
                end = next;
                while end < bytes.len() && (bytes[end] as char).is_ascii_digit() {
                    end += 1;
                }
            }
            break;
        } else {
            break;
        }
    }
    let number: f64 = text[..end].parse().ok()?;
    let unit = text[end..].trim_start();
    let mut chars = unit.chars();
    let Some(first) = chars.next() else {
        return Some(number);
    };
    let rest = chars.as_str();
    // European shorthand such as `4k7`, `2R2`, `3u3`, `4n7`, `1M5`, `2p2`.
    if !rest.is_empty()
        && rest.bytes().all(|b| b.is_ascii_digit())
        && !text[..end].contains('.')
        && !text[..end].contains(['e', 'E'])
    {
        let scale = match first {
            'G' => Some(1e9),
            'M' => Some(1e6),
            'k' | 'K' => Some(1e3),
            'R' | 'r' | 'Ω' => Some(1.),
            'm' => Some(1e-3),
            'u' | 'µ' | 'μ' => Some(1e-6),
            'n' => Some(1e-9),
            'p' => Some(1e-12),
            _ => None,
        };
        if let Some(scale) = scale {
            let combined: f64 = format!("{}.{rest}", &text[..end]).parse().ok()?;
            return Some(combined * scale);
        }
    }
    let scale = match first {
        'G' => 1e9,
        'M' => 1e6,
        'k' | 'K' => 1e3,
        'm' => 1e-3,
        'u' | 'µ' | 'μ' => 1e-6,
        'n' => 1e-9,
        'p' => 1e-12,
        'Ω' | 'V' | 'A' | 'F' | 'H' | 'W' => return Some(number),
        _ if unit.to_ascii_lowercase().starts_with("ohm") => return Some(number),
        _ => return None,
    };
    let rest = rest.trim_start();
    let known = matches!(rest, "" | "Ω" | "V" | "A" | "F" | "H" | "W")
        || rest.eq_ignore_ascii_case("ohm")
        || rest.eq_ignore_ascii_case("ohms");
    known.then_some(number * scale)
}

/// `4.7 kΩ`-style engineering notation.
pub fn engineering(value: f64, unit: &str) -> String {
    if value.abs() < 1e-12 {
        return format!("0 {unit}");
    }
    let (scale, prefix) = [
        (1e9, "G"),
        (1e6, "M"),
        (1e3, "k"),
        (1., ""),
        (1e-3, "m"),
        (1e-6, "µ"),
        (1e-9, "n"),
        (1e-12, "p"),
    ]
    .into_iter()
    .find(|(scale, _)| value.abs() >= scale * 0.9995)
    .unwrap_or((1e-12, "p"));
    let scaled = value / scale;
    let digits = if scaled.abs() >= 100. {
        0
    } else if scaled.abs() >= 10. {
        1
    } else {
        2
    };
    let number = format!("{scaled:.digits$}");
    let number = if number.contains('.') {
        number.trim_end_matches('0').trim_end_matches('.')
    } else {
        &number
    };
    format!("{number} {prefix}{unit}")
}

/// The value of a part, from its label or, for sources, its voltage or current annotation.
fn value(c: &CircuitComponent) -> Option<f64> {
    parse_value(&c.label).or_else(|| match c.kind {
        ComponentKind::VoltageSource | ComponentKind::Battery => parse_value(&c.voltage),
        ComponentKind::CurrentSource => parse_value(&c.current),
        _ => None,
    })
}

fn name(c: &CircuitComponent, index: usize) -> String {
    let label = display_label(&c.label).replace(['{', '}'], "");
    let label = label.split('=').next().unwrap_or_default().trim();
    if label.is_empty() {
        format!("{} {}", c.kind.label(), index + 1)
    } else {
        label.to_owned()
    }
}

fn middle(c: &CircuitComponent) -> Point {
    [(c.from[0] + c.to[0]) / 2., (c.from[1] + c.to[1]) / 2.]
}

/// Wiring slips that make a schematic wrong or ambiguous, most serious first.
pub fn check(diagram: &CircuitDiagram) -> Vec<Issue> {
    let mut issues = Vec::new();
    if !diagram.components.iter().any(is_part) {
        return issues;
    }
    let nets = nets(diagram);
    let mut degree: HashMap<Key, usize> = HashMap::new();
    for c in &diagram.components {
        if is_part(c) || c.kind == ComponentKind::Wire {
            *degree.entry(key(c.from)).or_default() += 1;
            *degree.entry(key(c.to)).or_default() += 1;
        }
    }
    for node in &diagram.nodes {
        if node.kind.is_circuit_only() {
            for pin in node.pin_points() {
                *degree.entry(key(pin)).or_default() += 1;
            }
        }
    }
    let labelled = |p: Point| {
        diagram.nodes.iter().any(|n| {
            matches!(n.kind, NodeKind::Text | NodeKind::Junction)
                && (n.pos[0] - p[0]).hypot(n.pos[1] - p[1]) < 0.7
        })
    };
    let touches = |p: Point| {
        diagram
            .components
            .iter()
            .any(|w| w.kind == ComponentKind::Wire && on_wire(p, w.from, w.to))
    };
    for (index, c) in diagram.components.iter().enumerate() {
        let part = is_part(c);
        if part && nets.net(c.from) == nets.net(c.to) {
            let source = matches!(
                c.kind,
                ComponentKind::VoltageSource
                    | ComponentKind::SinusoidalSource
                    | ComponentKind::Battery
                    | ComponentKind::ControlledVoltage
            );
            issues.push(Issue {
                severity: if source {
                    Severity::Error
                } else {
                    Severity::Warning
                },
                message: format!(
                    "{} is short-circuited: a wire joins both of its ends",
                    name(c, index)
                ),
                at: middle(c),
            });
        }
        if !part && c.kind != ComponentKind::Wire {
            continue;
        }
        for (p, terminal) in [(c.from, c.start_terminal), (c.to, c.end_terminal)] {
            if degree[&key(p)] == 1 && terminal == Terminal::None && !labelled(p) && !touches(p) {
                issues.push(Issue {
                    severity: Severity::Warning,
                    message: if part {
                        format!("{} has an unconnected end", name(c, index))
                    } else {
                        "This wire ends in the air. Connect it or mark it as a terminal".into()
                    },
                    at: p,
                });
            }
        }
    }
    for node in &diagram.nodes {
        for pin in node.pin_names() {
            let Some(p) = node.pin_position(pin) else {
                continue;
            };
            if degree[&key(p)] == 1 && *pin != "out" && !labelled(p) && !touches(p) {
                issues.push(Issue {
                    severity: Severity::Warning,
                    message: format!("{} pin {pin} is not connected", node.kind.label()),
                    at: p,
                });
            }
        }
    }
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    for (index, c) in diagram.components.iter().enumerate() {
        let label = name(c, index);
        if !is_part(c)
            || c.label.trim().is_empty()
            || !label.starts_with(|ch: char| ch.is_alphabetic())
        {
            continue;
        }
        if let Some(first) = names.insert(label.clone(), index) {
            issues.push(Issue {
                severity: Severity::Warning,
                message: format!("Two parts are named {label}"),
                at: middle(c),
            });
            names.insert(label, first);
        }
    }
    if !diagram.nodes.iter().any(|n| n.kind == NodeKind::Ground) {
        issues.push(Issue {
            severity: Severity::Note,
            message: "No ground: voltages are measured from the first source's negative side"
                .into(),
            at: diagram
                .components
                .iter()
                .find(|c| is_part(c))
                .map_or([0., 0.], |c| c.from),
        });
    }
    issues.sort_by_key(|issue| issue.severity);
    issues
}

/// Solves the DC operating point, or says which part stops it.
pub fn solve(diagram: &CircuitDiagram) -> Result<Operating, Issue> {
    let fail = |message: String, at: Point| Issue {
        severity: Severity::Error,
        message,
        at,
    };
    let nets = nets(diagram);
    let parts: Vec<(usize, &CircuitComponent)> = diagram
        .components
        .iter()
        .enumerate()
        .filter(|(_, c)| is_part(c))
        .collect();
    if parts.is_empty() {
        return Err(fail("Place some parts first".into(), [0., 0.]));
    }
    let mut assumptions = Vec::new();
    let mut assume = |text: &str| {
        if !assumptions.iter().any(|known| known == text) {
            assumptions.push(text.to_owned());
        }
    };
    let grounds: Vec<usize> = diagram
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Ground)
        .map(|n| nets.net(n.pos))
        .collect();
    let reference = grounds.first().copied().unwrap_or_else(|| {
        let source = parts.iter().find(|(_, c)| {
            matches!(
                c.kind,
                ComponentKind::VoltageSource
                    | ComponentKind::Battery
                    | ComponentKind::SinusoidalSource
                    | ComponentKind::CurrentSource
            )
        });
        nets.net(source.map_or(parts[0].1.from, |(_, c)| c.from))
    });
    // Matrix columns: one per net other than the reference, then one current per fixed voltage.
    let mut column: BTreeMap<usize, usize> = BTreeMap::new();
    for i in 0..nets.points.len() {
        let root = nets.root(i);
        if root != reference && !grounds.contains(&root) {
            let next = column.len();
            column.entry(root).or_insert(next);
        }
    }
    let at = |p: Point| column.get(&nets.net(p)).copied();

    /// A branch that fixes a voltage: V(plus) − V(minus) = volts.
    struct Fixed {
        plus: Option<usize>,
        minus: Option<usize>,
        volts: f64,
        part: Option<usize>,
    }
    let mut conductances = Vec::new();
    let mut currents = Vec::new();
    let mut fixed = Vec::new();
    let mut diodes = Vec::new();
    for &(index, c) in &parts {
        let (a, b) = (at(c.from), at(c.to));
        let missing = |what: &str| {
            fail(
                format!("Give {} a value, such as {what}", name(c, index)),
                middle(c),
            )
        };
        let source = |volts: f64| Fixed {
            plus: b,
            minus: a,
            volts,
            part: Some(index),
        };
        match c.kind {
            ComponentKind::Resistor | ComponentKind::VariableResistor | ComponentKind::Lamp => {
                let ohms = value(c).ok_or_else(|| missing("10k"))?;
                if ohms <= 0. {
                    return Err(missing("10k"));
                }
                conductances.push((a, b, 1. / ohms, index));
            }
            ComponentKind::VoltageSource | ComponentKind::Battery => {
                fixed.push(source(value(c).ok_or_else(|| missing("5V"))?));
            }
            ComponentKind::SinusoidalSource => {
                assume("AC sources are 0 V at DC");
                fixed.push(source(0.));
            }
            ComponentKind::CurrentSource => {
                currents.push((a, b, value(c).ok_or_else(|| missing("10mA"))?, index));
            }
            ComponentKind::Inductor => {
                assume("Inductors are shorts at DC");
                fixed.push(source(0.));
            }
            ComponentKind::Fuse | ComponentKind::Ammeter => fixed.push(source(0.)),
            ComponentKind::Capacitor | ComponentKind::Electrolytic => {
                assume("Capacitors are open at DC");
            }
            ComponentKind::Voltmeter => {}
            ComponentKind::Switch => {
                if matches!(c.token.as_str(), "ospst" | "ncs" | "opening switch") {
                    fixed.push(source(0.));
                } else {
                    assume("Switches are open, as drawn");
                }
            }
            ComponentKind::Diode | ComponentKind::Zener => {
                assume("Diodes drop 0.7 V when they conduct");
                let breakdown = (c.kind == ComponentKind::Zener).then(|| value(c)).flatten();
                diodes.push((a, b, 0.7, breakdown, index));
            }
            ComponentKind::Led => {
                assume("LEDs drop 2 V when they conduct");
                diodes.push((a, b, 2., None, index));
            }
            ComponentKind::ControlledVoltage | ComponentKind::ControlledCurrent => {
                return Err(fail(
                    "Controlled sources aren't simulated yet. Export a SPICE netlist instead"
                        .into(),
                    middle(c),
                ));
            }
            _ => {}
        }
    }
    let mut opamps = Vec::new();
    for node in &diagram.nodes {
        let pin = |name| node.pin_position(name).and_then(at);
        match node.kind {
            NodeKind::OpAmp => {
                assume("Op amps are ideal and never saturate");
                opamps.push((pin("+"), pin("-"), pin("out"), node.pos));
            }
            NodeKind::Vcc => {
                let volts = parse_value(&node.label).ok_or_else(|| {
                    fail(
                        "Label this supply with a voltage, such as +5V".into(),
                        node.pos,
                    )
                })?;
                fixed.push(Fixed {
                    plus: at(node.pos),
                    minus: None,
                    volts,
                    part: None,
                });
            }
            NodeKind::Ground | NodeKind::Junction => {}
            kind if kind.is_circuit_only() => {
                return Err(fail(
                    format!(
                        "{} isn't simulated yet. Export a SPICE netlist instead",
                        kind.label()
                    ),
                    node.pos,
                ));
            }
            _ => {}
        }
    }

    // Diode states: 0 off, 1 forward, 2 breakdown. Change one wrong state at a time.
    let mut states = vec![0u8; diodes.len()];
    let count = column.len();
    let mut answer = None;
    for _ in 0..200 {
        let conducting: Vec<usize> = (0..diodes.len()).filter(|&i| states[i] != 0).collect();
        let size = count + fixed.len() + conducting.len() + opamps.len();
        let mut m = vec![vec![0.0f64; size + 1]; size];
        // A tiny leak to ground keeps nets behind a capacitor defined.
        for (i, row) in m.iter_mut().enumerate().take(count) {
            row[i] += 1e-12;
        }
        for &(a, b, g, _) in &conductances {
            for (p, q) in [(a, b), (b, a)] {
                if let Some(p) = p {
                    m[p][p] += g;
                    if let Some(q) = q {
                        m[p][q] -= g;
                    }
                }
            }
        }
        for &(a, b, amps, _) in &currents {
            if let Some(a) = a {
                m[a][size] -= amps;
            }
            if let Some(b) = b {
                m[b][size] += amps;
            }
        }
        let mut voltage = |row: usize, plus: Option<usize>, minus: Option<usize>, volts: f64| {
            // The unknown is the current leaving `plus` into the branch.
            for (net, sign) in [(plus, 1.), (minus, -1.)] {
                if let Some(net) = net {
                    m[net][row] += sign;
                    m[row][net] += sign;
                }
            }
            m[row][size] = volts;
        };
        for (i, f) in fixed.iter().enumerate() {
            voltage(count + i, f.plus, f.minus, f.volts);
        }
        for (i, &d) in conducting.iter().enumerate() {
            let (a, b, forward, breakdown, _) = diodes[d];
            let volts = if states[d] == 1 {
                forward
            } else {
                -breakdown.unwrap_or_default()
            };
            voltage(count + fixed.len() + i, a, b, volts);
        }
        for (i, &(plus, minus, out, _)) in opamps.iter().enumerate() {
            let row = count + fixed.len() + conducting.len() + i;
            if let Some(out) = out {
                m[out][row] += 1.;
            }
            if let Some(plus) = plus {
                m[row][plus] += 1.;
            }
            if let Some(minus) = minus {
                m[row][minus] -= 1.;
            }
        }
        let Some(x) = eliminate(m) else {
            let (message, at) = match opamps.first() {
                Some(op) => (
                    "This op amp has no feedback path to settle its output",
                    op.3,
                ),
                None => (
                    "No single solution. Look for sources joined in a loop without a resistor",
                    fixed
                        .iter()
                        .find_map(|f| f.part)
                        .map_or([0., 0.], |i| middle(&diagram.components[i])),
                ),
            };
            return Err(fail(message.into(), at));
        };
        let volt = |net: Option<usize>| net.map_or(0., |i| x[i]);
        let wrong = (0..diodes.len()).find_map(|d| {
            let (a, b, forward, breakdown, _) = diodes[d];
            let across = volt(a) - volt(b);
            let amps = conducting
                .iter()
                .position(|&c| c == d)
                .map(|i| x[count + fixed.len() + i]);
            let next = match states[d] {
                0 if across > forward + 1e-6 => 1,
                0 if breakdown.is_some_and(|v| across < -v - 1e-6) => 2,
                1 if amps.unwrap_or_default() < -1e-9 => 0,
                2 if amps.unwrap_or_default() > 1e-9 => 0,
                same => same,
            };
            (next != states[d]).then_some((d, next))
        });
        if let Some((d, next)) = wrong {
            states[d] = next;
            continue;
        }
        answer = Some((x, conducting));
        break;
    }
    let Some((x, conducting)) = answer else {
        let (.., index) = diodes[0];
        return Err(fail(
            "The diodes don't settle to one state".into(),
            middle(&diagram.components[index]),
        ));
    };
    let volt = |net: Option<usize>| net.map_or(0., |i| x[i]);
    let mut amps: HashMap<usize, f64> = HashMap::new();
    for &(a, b, g, index) in &conductances {
        amps.insert(index, (volt(a) - volt(b)) * g);
    }
    for &(_, _, i, index) in &currents {
        amps.insert(index, i);
    }
    for (i, f) in fixed.iter().enumerate() {
        if let Some(index) = f.part {
            // `plus` is the part's end, so current entering there runs from end to start.
            amps.insert(index, -x[count + i]);
        }
    }
    for (i, &d) in conducting.iter().enumerate() {
        amps.insert(diodes[d].4, x[count + fixed.len() + i]);
    }
    let clean = |v: f64| if v.abs() < 1e-9 { 0. } else { v };
    let mut seen = std::collections::BTreeSet::new();
    Ok(Operating {
        nets: (0..nets.points.len())
            .filter(|&i| seen.insert(nets.root(i)))
            .map(|i| (nets.points[i], clean(volt(at(nets.points[i])))))
            .collect(),
        parts: parts
            .iter()
            .map(|&(index, c)| Reading {
                component: index,
                volts: clean(volt(at(c.from)) - volt(at(c.to))),
                amps: clean(amps.get(&index).copied().unwrap_or_default()),
            })
            .collect(),
        assumptions,
    })
}

/// Gaussian elimination with partial pivoting; `None` for a singular system.
fn eliminate(mut m: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let n = m.len();
    for i in 0..n {
        let pivot = (i..n).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))?;
        if m[pivot][i].abs() < 1e-11 && !(m[pivot][i].abs() > 5e-13 && isolated(&m, pivot, i)) {
            return None;
        }
        m.swap(i, pivot);
        let row = m[i].clone();
        for other in m.iter_mut().skip(i + 1) {
            let factor = other[i] / row[i];
            if factor != 0. {
                for (value, above) in other.iter_mut().zip(&row).skip(i) {
                    *value -= factor * above;
                }
            }
        }
    }
    let mut x = vec![0.; n];
    for i in (0..n).rev() {
        let sum: f64 = (i + 1..n).map(|j| m[i][j] * x[j]).sum();
        x[i] = (m[i][n] - sum) / m[i][i];
        if !x[i].is_finite() {
            return None;
        }
    }
    Some(x)
}

/// A row held only by the leak to ground: an unconnected net, which rests at 0 V.
fn isolated(m: &[Vec<f64>], row: usize, column: usize) -> bool {
    m[row]
        .iter()
        .enumerate()
        .all(|(j, value)| j == column || value.abs() < 1e-9)
}

/// A SPICE deck: values where the labels have them, and a comment for every part left out.
pub fn spice_netlist(diagram: &CircuitDiagram) -> String {
    use std::fmt::Write;
    let nets = nets(diagram);
    let ground: Vec<usize> = diagram
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Ground)
        .map(|n| nets.net(n.pos))
        .collect();
    let mut numbers: BTreeMap<usize, usize> = BTreeMap::new();
    let mut number = |p: Point| {
        let root = nets.net(p);
        if ground.contains(&root) {
            return "0".to_owned();
        }
        let next = numbers.len() + 1;
        format!("n{}", numbers.entry(root).or_insert(next))
    };
    let mut out = String::from("* Drawn in Flow State\n");
    if ground.is_empty() {
        out.push_str("* No ground was drawn. Rename one net to 0 before running.\n");
    }
    let mut counts: HashMap<char, usize> = HashMap::new();
    let mut reference = |letter: char| {
        let n = counts.entry(letter).or_default();
        *n += 1;
        format!("{letter}{n}")
    };
    let mut models = std::collections::BTreeSet::new();
    for (index, c) in diagram.components.iter().enumerate() {
        if !is_part(c) {
            continue;
        }
        let (a, b) = (number(c.from), number(c.to));
        let label = name(c, index);
        let amount = value(c).map_or_else(|| "1".to_owned(), |v| format!("{v:e}"));
        let note = if value(c).is_none() {
            format!(" ; {label}, value assumed")
        } else {
            format!(" ; {label}")
        };
        let _ = match c.kind {
            ComponentKind::Resistor | ComponentKind::VariableResistor | ComponentKind::Lamp => {
                writeln!(out, "{} {a} {b} {amount}{note}", reference('R'))
            }
            ComponentKind::Capacitor | ComponentKind::Electrolytic => {
                writeln!(out, "{} {a} {b} {amount}{note}", reference('C'))
            }
            ComponentKind::Inductor => {
                writeln!(out, "{} {a} {b} {amount}{note}", reference('L'))
            }
            // Drawn with the plus at the end of the part.
            ComponentKind::VoltageSource | ComponentKind::Battery => {
                writeln!(out, "{} {b} {a} DC {amount}{note}", reference('V'))
            }
            ComponentKind::SinusoidalSource => writeln!(
                out,
                "{} {b} {a} SIN(0 {amount} 1k) AC 1{note}, 1 kHz assumed",
                reference('V')
            ),
            ComponentKind::CurrentSource => {
                writeln!(out, "{} {a} {b} DC {amount}{note}", reference('I'))
            }
            ComponentKind::Ammeter | ComponentKind::Fuse => {
                writeln!(out, "{} {a} {b} DC 0 ; {label}", reference('V'))
            }
            ComponentKind::Diode | ComponentKind::Zener | ComponentKind::Led => {
                let model = match c.kind {
                    ComponentKind::Led => ".model DLED D(IS=1e-18 N=2)".to_owned(),
                    ComponentKind::Zener => {
                        format!(".model DZ D(BV={})", value(c).unwrap_or(5.1))
                    }
                    _ => ".model DSI D".to_owned(),
                };
                let id = model.split_whitespace().nth(1).unwrap_or("DSI").to_owned();
                models.insert(model);
                writeln!(out, "{} {a} {b} {id} ; {label}", reference('D'))
            }
            _ => writeln!(out, "* {label} ({}) between {a} and {b}", c.kind.label()),
        };
    }
    for node in &diagram.nodes {
        let mut pins = node
            .pin_names()
            .iter()
            .filter_map(|pin| Some((*pin, node.pin_position(pin)?)))
            .map(|(pin, p)| (pin, number(p)))
            .collect::<Vec<_>>();
        let _ = match node.kind {
            NodeKind::Vcc => {
                let supply = number(node.pos);
                writeln!(
                    out,
                    "{} {supply} 0 DC {} ; {}",
                    reference('V'),
                    parse_value(&node.label).unwrap_or(5.),
                    display_label(&node.label)
                )
            }
            NodeKind::OpAmp => {
                let [minus, plus, output] = [0, 1, 2].map(|i| std::mem::take(&mut pins[i].1));
                writeln!(
                    out,
                    "{} {output} 0 {plus} {minus} 1e6 ; ideal op amp",
                    reference('E')
                )
            }
            NodeKind::Npn | NodeKind::Pnp => {
                let model = if node.kind == NodeKind::Npn {
                    "QN NPN"
                } else {
                    "QP PNP"
                };
                models.insert(format!(".model {model}"));
                writeln!(
                    out,
                    "{} {} {} {} {}",
                    reference('Q'),
                    pins[1].1,
                    pins[0].1,
                    pins[2].1,
                    &model[..2]
                )
            }
            NodeKind::Nmos | NodeKind::Pmos => {
                let model = if node.kind == NodeKind::Nmos {
                    "MN NMOS(VTO=1)"
                } else {
                    "MP PMOS(VTO=-1)"
                };
                models.insert(format!(".model {model}"));
                writeln!(
                    out,
                    "{} {} {} {} {} {}",
                    reference('M'),
                    pins[1].1,
                    pins[0].1,
                    pins[2].1,
                    pins[2].1,
                    &model[..2]
                )
            }
            kind if kind.is_logic_gate() => writeln!(
                out,
                "* {} gate: {}",
                kind.label(),
                pins.iter()
                    .map(|(pin, net)| format!("{pin}={net}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => Ok(()),
        };
    }
    for model in models {
        let _ = writeln!(out, "{model}");
    }
    out.push_str(".op\n.end\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circuitikz::{DiagramKind, TEMPLATES};

    fn circuit(body: &str) -> CircuitDiagram {
        let diagram = CircuitDiagram::parse(DiagramKind::Circuitikz, body);
        assert!(diagram.raw_lines.is_empty(), "{:?}", diagram.raw_lines);
        diagram
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6 * b.abs().max(1.), "{a} is not {b}");
    }

    fn amps(result: &Operating, component: usize) -> f64 {
        result
            .parts
            .iter()
            .find(|r| r.component == component)
            .unwrap()
            .amps
    }

    #[test]
    fn values_are_read_from_engineering_labels() {
        for (label, expected) in [
            (r"$10\,\mathrm{k}\Omega$", 1e4),
            ("4.7k", 4700.),
            ("$R_1 = 330\\,\\Omega$", 330.),
            ("$5V$", 5.),
            (r"$100\,\mu F$", 1e-4),
            ("2.2 Mohm", 2.2e6),
            ("-12 V", -12.),
            ("10mA", 0.01),
            ("4k7", 4700.),
            ("2R2", 2.2),
            ("1M5", 1.5e6),
            ("3u3", 3.3e-6),
            ("4.7e-6 F", 4.7e-6),
            ("1e3 ohm", 1000.),
        ] {
            let value = parse_value(label).unwrap_or_else(|| panic!("{label}"));
            near(value, expected);
        }
        for label in ["$R_1$", "", "R1", "5 apples", "3 dB"] {
            assert_eq!(parse_value(label), None, "{label}");
        }
        assert_eq!(engineering(0.00125, "A"), "1.25 mA");
        assert_eq!(engineering(4700., "Ω"), "4.7 kΩ");
        assert_eq!(engineering(100., "V"), "100 V");
    }

    #[test]
    fn a_divider_solves_with_and_without_ground() {
        let body =
            r"\draw (0,0) to[V, l=$9V$] (0,4) -- (3,4) to[R=$2k$] (3,2) to[R=$1k$] (3,0) -- (0,0);";
        for ground in ["", r"\draw (0,0) node[ground] {};"] {
            let d = circuit(&format!("{body}{ground}"));
            let result = solve(&d).unwrap();
            let middle = result.nets.iter().find(|(p, _)| *p == [3., 2.]).unwrap();
            near(middle.1, 3.);
            near(amps(&result, 2), 0.003);
            // The source pushes the same current from its minus to its plus side.
            near(amps(&result, 0), 0.003);
        }
    }

    #[test]
    fn diodes_op_amps_and_current_sources_reach_the_textbook_answer() {
        let led = circuit(
            r"\draw (0,0) to[battery1, l=$5V$] (0,2) to[R=$300$] (3,2) to[leD] (3,0) -- (0,0);",
        );
        near(amps(&solve(&led).unwrap(), 1), 0.01);
        let reversed = circuit(
            r"\draw (0,0) to[battery1, l=$5V$] (0,2) to[R=$300$] (3,2) -- (4,2); \draw (4,0) to[D] (4,2); \draw (4,0) -- (0,0);",
        );
        near(amps(&solve(&reversed).unwrap(), 1), 0.);
        let zener = circuit(
            r"\draw (0,0) to[battery1, l=$12V$] (0,2) to[R=$700$] (3,2); \draw (3,0) to[zD, l=$5V$] (3,2); \draw (3,0) -- (0,0);",
        );
        near(amps(&solve(&zener).unwrap(), 1), 0.01);
        // Inverting amplifier with a gain of −5 and 0.5 V in.
        let amplifier = circuit(
            r"\draw (4,0) node[op amp] (A) {};
              \draw (A.-) to[R=$1k$] (0,0.5); \draw (0,-1) to[V, l=$0.5V$] (0,0.5);
              \draw (0,-1) node[ground] {}; \draw (A.+) -- (3,-1); \draw (3,-1) node[ground] {};
              \draw (A.-) -- (3,2); \draw (3,2) to[R=$5k$] (5,2); \draw (5,2) -- (A.out);",
        );
        let result = solve(&amplifier).unwrap();
        let out = result.nets.iter().map(|(_, v)| *v).fold(0., f64::min);
        near(out, -2.5);
        let shunt =
            circuit(r"\draw (0,0) to[I, l=$2mA$] (0,2) to[R=$1k$] (2,2) -- (2,0) -- (0,0);");
        near(amps(&solve(&shunt).unwrap(), 1), 0.002);
    }

    #[test]
    fn problems_are_named_where_they_happen() {
        let d = circuit(
            r"\draw (0,0) to[V, l=$5V$] (0,2) -- (2,2) -- (2,0) -- (0,0); \draw (2,2) to[R=$R_1$] (5,2);",
        );
        let issues = check(&d);
        assert_eq!(issues[0].severity, Severity::Error);
        assert!(issues[0].message.contains("short-circuited"));
        assert!(
            issues
                .iter()
                .any(|i| i.message.contains("R₁ has an unconnected end") && i.at == [5., 2.])
        );
        assert!(solve(&d).unwrap_err().message.contains("Give R₁ a value"));
        let clash = circuit(
            r"\draw (0,0) to[V, l=$5V$] (0,2) -- (2,2); \draw (2,0) to[V, l=$3V$] (2,2); \draw (2,0) -- (0,0);",
        );
        assert!(solve(&clash).unwrap_err().message.contains("loop"));
        // A crossing isn't a connection, but an end that lands on a wire is.
        let tee = circuit(
            r"\draw (0,0) -- (4,0); \draw (2,0) to[R=$1k$] (2,2) to[V, l=$1V$] (6,2) -- (6,-1) -- (0,-1) -- (0,0);",
        );
        near(amps(&solve(&tee).unwrap(), 1).abs(), 0.001);
    }

    #[test]
    fn netlists_name_every_part_and_templates_never_panic() {
        let d = circuit(
            r"\draw (0,0) to[V, l=$9V$] (0,2) to[R=$1k$] (2,2) to[C=$C_1$] (2,0) -- (0,0); \draw (0,0) node[ground] {};",
        );
        let deck = spice_netlist(&d);
        assert!(deck.contains("V1 n1 0 DC 9e0"), "{deck}");
        assert!(deck.contains("R1 n1 n2 1e3"), "{deck}");
        assert!(deck.contains("C1 n2 0 1 ; C₁, value assumed"), "{deck}");
        for template in TEMPLATES {
            let d = CircuitDiagram::parse(DiagramKind::Circuitikz, template.source);
            check(&d);
            let _ = solve(&d);
            spice_netlist(&d);
        }
    }
}
