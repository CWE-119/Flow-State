//! WaveDrom timing diagrams, drawn natively.
//!
//! A ```` ```wavedrom ```` block holds WaveJSON, the relaxed JSON (JSON5) that the WaveDrom
//! editor uses. Signals, clocks, levels, data, `x`, `z`, gaps, groups, `period`, `phase`,
//! `head`/`foot` text with ticks, and `config.hscale` are drawn, as are `reg` bit fields.
//! [WaveDrom tutorial](https://wavedrom.com/tutorial.html)

use anyhow::{Context, Result, anyhow, ensure};
use serde_json::Value;
use std::fmt::Write as _;

/// Half a clock cycle at `hscale: 1`.
const BRICK: f32 = 20.;
/// Vertical pitch of one lane.
const ROW: f32 = 30.;
/// Height between a signal's low and high level.
const SWING: f32 = 20.;
/// Width of a sloped transition.
const SLOPE: f32 = 3.;
const FONT: f32 = 11.;
const MAX_CYCLES: f32 = 1024.;
const MAX_LANES: usize = 256;
/// Colour of the high-impedance (`z`) level, as in WaveDrom.
const Z_COLOR: &str = "#3f7fcf";
/// Previews rasterize at twice their size; this keeps diagram text near body-text size.
const DISPLAY: f32 = 0.7;

pub fn is_wavedrom(language: &str) -> bool {
    matches!(
        language.trim().to_ascii_lowercase().as_str(),
        "wavedrom" | "wavejson"
    )
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Text of a WaveJSON string, number, or `['tspan', {…}, 'text', …]` markup.
fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Array(items) => {
            let tag = matches!(items.first(), Some(Value::String(tag)) if tag == "tspan");
            items
                .iter()
                .skip(usize::from(tag))
                .map(text_of)
                .collect::<String>()
        }
        _ => String::new(),
    }
}

fn number(value: Option<&Value>) -> Option<f32> {
    match value? {
        Value::Number(number) => number.as_f64().map(|v| v as f32),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// WaveDrom's default fills for data `3`–`9`; `=` and `2` use the paper colour. The flag
/// says the fill is light, so its text stays dark in a dark theme.
fn data_fill(kind: u8, paper: &str) -> (String, bool) {
    let fill = match kind {
        3 => "#ffffb4",
        4 => "#ffe0b9",
        5 => "#b9e0ff",
        6 => "#ccfdfe",
        7 => "#cdfdc5",
        8 => "#f0c1fb",
        9 => "#f6b4b9",
        _ => return (paper.to_owned(), false),
    };
    (fill.to_owned(), true)
}

enum Lane {
    Wave {
        name: String,
        wave: Vec<char>,
        data: Vec<String>,
        period: f32,
        phase: f32,
    },
    /// `{}` or a lane with a name but no wave: an empty row.
    Blank(String),
}

impl Lane {
    fn name(&self) -> &str {
        match self {
            Lane::Wave { name, .. } | Lane::Blank(name) => name,
        }
    }
}

struct Group {
    label: String,
    depth: usize,
    first: usize,
    last: usize,
}

struct Lanes {
    lanes: Vec<Lane>,
    groups: Vec<Group>,
    deepest: usize,
    arrows: bool,
}

impl Lanes {
    fn collect(&mut self, items: &[Value], depth: usize) -> Result<()> {
        for item in items {
            ensure!(
                self.lanes.len() < MAX_LANES,
                "The diagram has more lanes than the preview allows"
            );
            match item {
                Value::Object(map) => {
                    let name = map.get("name").map(text_of).unwrap_or_default();
                    self.arrows |= map.contains_key("node");
                    let Some(wave) = map.get("wave").and_then(Value::as_str) else {
                        self.lanes.push(Lane::Blank(name));
                        continue;
                    };
                    let data = match map.get("data") {
                        Some(Value::Array(items)) => items.iter().map(text_of).collect(),
                        Some(Value::String(text)) => {
                            text.split_whitespace().map(str::to_owned).collect()
                        }
                        Some(other) => vec![text_of(other)],
                        None => Vec::new(),
                    };
                    self.lanes.push(Lane::Wave {
                        name,
                        wave: wave.chars().collect(),
                        data,
                        period: number(map.get("period")).unwrap_or(1.).clamp(0.25, 64.),
                        phase: number(map.get("phase")).unwrap_or(0.),
                    });
                }
                Value::Array(inner) => {
                    let (label, rest) = match inner.split_first() {
                        Some((Value::String(label), rest)) => (label.clone(), rest),
                        _ => (String::new(), inner.as_slice()),
                    };
                    let first = self.lanes.len();
                    self.deepest = self.deepest.max(depth + 1);
                    self.collect(rest, depth + 1)?;
                    if self.lanes.len() > first {
                        self.groups.push(Group {
                            label,
                            depth,
                            first,
                            last: self.lanes.len() - 1,
                        });
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Low,
    High,
    /// High impedance, drawn at mid level.
    Z,
    /// Unknown, drawn hatched.
    X,
    /// `=` or `2`–`9`: a data box with the `index`th label.
    Data {
        kind: u8,
        index: usize,
    },
    Clock {
        rising: bool,
        arrow: bool,
    },
    /// `u` (pull up) and `d` (pull down), drawn dashed.
    Pull(bool),
}

/// One state per cycle, plus the cycles marked with a gap (`|`).
fn cells(wave: &[char]) -> (Vec<State>, Vec<usize>) {
    let mut states = Vec::with_capacity(wave.len());
    let mut gaps = Vec::new();
    let mut data = 0;
    for (index, &c) in wave.iter().enumerate() {
        let previous = states.last().copied();
        let state = match c {
            '.' => previous.unwrap_or(State::X),
            '|' => {
                gaps.push(index);
                previous.unwrap_or(State::X)
            }
            'p' | 'P' | 'n' | 'N' => State::Clock {
                rising: c.eq_ignore_ascii_case(&'p'),
                arrow: c.is_ascii_uppercase(),
            },
            '0' | 'l' | 'L' => State::Low,
            '1' | 'h' | 'H' => State::High,
            'z' => State::Z,
            'u' => State::Pull(true),
            'd' => State::Pull(false),
            '=' | '2'..='9' => {
                let state = State::Data {
                    kind: c.to_digit(10).map_or(2, |digit| digit as u8),
                    index: data,
                };
                data += 1;
                state
            }
            _ => State::X,
        };
        states.push(state);
    }
    (states, gaps)
}

struct Pens<'a> {
    ink: &'a str,
    paper: &'a str,
}

/// Draws one signal whose lane starts at `top`.
fn signal(
    out: &mut String,
    pens: &Pens,
    (wave, data, period, phase): (&[char], &[String], f32, f32),
    left: f32,
    top: f32,
    cycle: f32,
) {
    let y_top = top + (ROW - SWING) / 2.;
    let y_bottom = y_top + SWING;
    let y_mid = y_top + SWING / 2.;
    let x = |cell: f32| left + (cell * period - phase) * cycle;
    let (states, gaps) = cells(wave);
    let mut segments: Vec<(State, usize, usize)> = Vec::new();
    for (index, &state) in states.iter().enumerate() {
        match segments.last_mut() {
            Some((last, _, end)) if *last == state && !matches!(state, State::Clock { .. }) => {
                *end = index + 1;
            }
            _ => segments.push((state, index, index + 1)),
        }
    }
    let level = |state: State| match state {
        State::Low | State::Pull(false) => Some(y_bottom),
        State::High | State::Pull(true) => Some(y_top),
        State::Z => Some(y_mid),
        _ => None,
    };
    // A clock cell starts at its first level's opposite and ends at its second level.
    let entry = |state: State| match state {
        State::Clock { rising, .. } => Some(if rising { y_bottom } else { y_top }),
        other => level(other),
    };
    let exit = entry;
    let ink = pens.ink;
    for (n, &(state, start, end)) in segments.iter().enumerate() {
        let previous = n.checked_sub(1).map(|p| segments[p].0);
        let next = segments.get(n + 1).map(|segment| segment.0);
        let (x0, x1) = (x(start as f32), x(end as f32));
        match state {
            State::Low | State::High | State::Z | State::Pull(_) => {
                let y = level(state).unwrap_or(y_mid);
                let mut d = String::new();
                match previous {
                    // The data box already narrowed to this level.
                    Some(State::Data { .. } | State::X) | None => {
                        let _ = write!(d, "M{x0:.1},{y:.1}");
                    }
                    Some(previous) => match exit(previous) {
                        Some(from) if (from - y).abs() > 0.1 => {
                            let run = if matches!(previous, State::Clock { .. }) {
                                0.
                            } else {
                                SLOPE
                            };
                            let _ = write!(d, "M{x0:.1},{from:.1} L{:.1},{y:.1}", x0 + run);
                        }
                        _ => {
                            let _ = write!(d, "M{x0:.1},{y:.1}");
                        }
                    },
                }
                let _ = write!(d, " L{x1:.1},{y:.1}");
                let stroke = if state == State::Z { Z_COLOR } else { ink };
                let dash = if matches!(state, State::Pull(_)) {
                    r#" stroke-dasharray="3 2""#
                } else {
                    ""
                };
                let _ = write!(
                    out,
                    r#"<path d="{d}" fill="none" stroke="{stroke}" stroke-width="1.2"{dash}/>"#
                );
            }
            State::Data { .. } | State::X => {
                let from = previous.and_then(exit).unwrap_or(y_mid);
                let to = next.and_then(entry).unwrap_or(y_mid);
                let s = SLOPE.min((x1 - x0) / 3.);
                let (fill, light) = match state {
                    State::Data { kind, .. } => data_fill(kind, pens.paper),
                    _ => ("url(#wd-x)".to_owned(), false),
                };
                let _ = write!(
                    out,
                    r#"<path d="M{x0:.1},{from:.1} L{:.1},{y_top:.1} L{:.1},{y_top:.1} L{x1:.1},{to:.1} L{:.1},{y_bottom:.1} L{:.1},{y_bottom:.1} Z" fill="{fill}" stroke="{ink}" stroke-width="1"/>"#,
                    x0 + s,
                    x1 - s,
                    x1 - s,
                    x0 + s,
                );
                if let State::Data { index, .. } = state
                    && let Some(label) = data.get(index).filter(|label| !label.is_empty())
                {
                    let color = if light { "#1d1d1f" } else { ink };
                    let _ = write!(
                        out,
                        r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" fill="{color}">{}</text>"#,
                        (x0 + x1) / 2.,
                        y_mid + 4.,
                        escape(label)
                    );
                }
            }
            State::Clock { rising, arrow } => {
                let half = (x0 + x1) / 2.;
                let (first, second) = if rising {
                    (y_top, y_bottom)
                } else {
                    (y_bottom, y_top)
                };
                let from = previous.and_then(exit).unwrap_or(second);
                let _ = write!(
                    out,
                    r#"<path d="M{x0:.1},{from:.1} L{x0:.1},{first:.1} L{half:.1},{first:.1} L{half:.1},{second:.1} L{x1:.1},{second:.1}" fill="none" stroke="{ink}" stroke-width="1.2"/>"#
                );
                if arrow {
                    let tip = if rising { y_mid - 4. } else { y_mid + 4. };
                    let base = if rising { y_mid + 3. } else { y_mid - 3. };
                    let _ = write!(
                        out,
                        r#"<path d="M{:.1},{base:.1} L{x0:.1},{tip:.1} L{:.1},{base:.1} Z" fill="{ink}"/>"#,
                        x0 - 3.5,
                        x0 + 3.5,
                    );
                }
            }
        }
    }
    for gap in gaps {
        let middle = x(gap as f32 + 0.5);
        let (low, high) = (y_bottom + 3., y_top - 3.);
        let _ = write!(
            out,
            r#"<path d="M{:.1},{low:.1} L{middle:.1},{high:.1} L{:.1},{high:.1} L{:.1},{low:.1} Z" fill="{}"/><path d="M{:.1},{low:.1} L{middle:.1},{high:.1} M{middle:.1},{low:.1} L{:.1},{high:.1}" fill="none" stroke="{ink}" stroke-width="1"/>"#,
            middle - 4.,
            middle + 4.,
            middle,
            pens.paper,
            middle - 4.,
            middle + 4.,
        );
    }
}

pub fn svg(source: &str, ink: [u8; 3], paper: [u8; 3]) -> Result<String> {
    ensure!(
        source.len() <= 64 * 1024,
        "The diagram exceeds the preview limit"
    );
    let root: Value = json5::from_str(source.trim())
        .map_err(|error| anyhow!("WaveJSON could not be read: {error}"))?;
    if root.get("reg").is_some() {
        return register(&root, ink, paper);
    }
    let signals = root.get("signal").and_then(Value::as_array).context(
        "WaveJSON needs a signal list, such as { signal: [{ name: 'clk', wave: 'p...' }] }",
    )?;
    let mut lanes = Lanes {
        lanes: Vec::new(),
        groups: Vec::new(),
        deepest: 0,
        arrows: root.get("edge").is_some(),
    };
    lanes.collect(signals, 0)?;
    ensure!(!lanes.lanes.is_empty(), "The signal list is empty");
    let hscale = number(root.pointer("/config/hscale"))
        .unwrap_or(1.)
        .clamp(0.5, 8.);
    let cycle = 2. * BRICK * hscale;
    let cycles = lanes
        .lanes
        .iter()
        .filter_map(|lane| match lane {
            Lane::Wave {
                wave,
                period,
                phase,
                ..
            } => Some(wave.len() as f32 * period - phase),
            Lane::Blank(_) => None,
        })
        .fold(1f32, f32::max)
        .ceil()
        .min(MAX_CYCLES);
    let ink_hex = hex(ink);
    let paper_hex = hex(paper);
    let head = root.get("head");
    let foot = root.get("foot");
    let caption = |part: Option<&Value>| {
        part.and_then(|part| part.get("text"))
            .map(text_of)
            .filter(|text| !text.trim().is_empty())
    };
    let (head_text, foot_text) = (caption(head), caption(foot));
    let tick = number(head.and_then(|head| head.get("tick")));
    let tock = number(foot.and_then(|foot| foot.get("tock")));
    let every =
        number(head.and_then(|head| head.get("every"))).map_or(1, |every| every.max(1.) as usize);

    let group_width = lanes.deepest as f32 * 16.;
    let longest = lanes
        .lanes
        .iter()
        .map(|lane| lane.name().chars().count())
        .max()
        .unwrap_or(0);
    let name_width = if longest > 0 {
        longest as f32 * FONT * 0.62 + 14.
    } else {
        4.
    };
    let left = group_width + name_width;
    let wave_width = cycles * cycle;
    let mut y = 6.;
    let mut advance = |by: f32| {
        y += by;
        y
    };
    let head_y = head_text.as_ref().map(|_| advance(20.) - 5.);
    let tick_y = tick.map(|_| advance(14.) - 3.);
    let lanes_top = advance(0.);
    let lanes_bottom = advance(lanes.lanes.len() as f32 * ROW);
    let tock_y = tock.map(|_| advance(14.) - 3.);
    let foot_y = foot_text.as_ref().map(|_| advance(20.) - 5.);
    let notes: &[&str] = if lanes.arrows {
        &["Arrows between nodes (node and edge) aren't drawn in this preview."]
    } else {
        &[]
    };
    let notes_y = advance(0.) + 12.;
    let height = advance(notes.len() as f32 * 14. + 6.);
    let width = left + wave_width + 12.;

    let mut out = String::new();
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.1}" height="{:.1}" viewBox="0 0 {width:.1} {height:.1}"><defs><pattern id="wd-x" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="5" height="5" fill="{paper_hex}"/><line x1="0" y1="0" x2="0" y2="5" stroke="{ink_hex}" stroke-opacity="0.55" stroke-width="1.2"/></pattern><clipPath id="wd-clip"><rect x="{left:.1}" y="0" width="{wave_width:.1}" height="{height:.1}"/></clipPath></defs><g font-family="Inter, sans-serif" font-size="{FONT}">"#,
        width * DISPLAY,
        height * DISPLAY,
    );
    for step in 0..=cycles as usize {
        let x = left + step as f32 * cycle;
        let _ = write!(
            out,
            r#"<line x1="{x:.1}" y1="{lanes_top:.1}" x2="{x:.1}" y2="{lanes_bottom:.1}" stroke="{ink_hex}" stroke-opacity="0.14" stroke-dasharray="2 3"/>"#
        );
    }
    let center = left + wave_width / 2.;
    for (text, y) in [(&head_text, head_y), (&foot_text, foot_y)] {
        if let (Some(text), Some(y)) = (text, y) {
            let _ = write!(
                out,
                r#"<text x="{center:.1}" y="{y:.1}" text-anchor="middle" font-size="13" font-weight="bold" fill="{ink_hex}">{}</text>"#,
                escape(text)
            );
        }
    }
    let mut numbers = |start: Option<f32>, y: Option<f32>, offset: f32, count: usize| {
        let (Some(start), Some(y)) = (start, y) else {
            return;
        };
        for step in (0..count).step_by(every) {
            let x = left + (step as f32 + offset) * cycle;
            let _ = write!(
                out,
                r#"<text x="{x:.1}" y="{y:.1}" text-anchor="middle" font-size="10" fill="{ink_hex}" fill-opacity="0.7">{}</text>"#,
                start as i64 + step as i64
            );
        }
    };
    numbers(tick, tick_y, 0., cycles as usize + 1);
    numbers(tock, tock_y, 0.5, cycles as usize);
    for group in &lanes.groups {
        let x = group.depth as f32 * 16. + 12.;
        let y1 = lanes_top + group.first as f32 * ROW + 4.;
        let y2 = lanes_top + (group.last + 1) as f32 * ROW - 4.;
        let _ = write!(
            out,
            r#"<path d="M{:.1},{y1:.1} L{x:.1},{y1:.1} L{x:.1},{y2:.1} L{:.1},{y2:.1}" fill="none" stroke="{ink_hex}" stroke-opacity="0.6"/>"#,
            x + 4.,
            x + 4.,
        );
        if !group.label.is_empty() {
            let _ = write!(
                out,
                r#"<text transform="translate({:.1},{:.1}) rotate(-90)" text-anchor="middle" font-size="10" fill="{ink_hex}">{}</text>"#,
                x - 3.,
                (y1 + y2) / 2.,
                escape(&group.label)
            );
        }
    }
    let pens = Pens {
        ink: &ink_hex,
        paper: &paper_hex,
    };
    let _ = write!(out, r#"<g clip-path="url(#wd-clip)">"#);
    for (index, lane) in lanes.lanes.iter().enumerate() {
        if let Lane::Wave {
            wave,
            data,
            period,
            phase,
            ..
        } = lane
        {
            let top = lanes_top + index as f32 * ROW;
            signal(
                &mut out,
                &pens,
                (wave, data, *period, *phase),
                left,
                top,
                cycle,
            );
        }
    }
    out.push_str("</g>");
    for (index, lane) in lanes.lanes.iter().enumerate() {
        if !lane.name().is_empty() {
            let _ = write!(
                out,
                r#"<text x="{:.1}" y="{:.1}" fill="{ink_hex}">{}</text>"#,
                group_width + 2.,
                lanes_top + index as f32 * ROW + ROW / 2. + 4.,
                escape(lane.name())
            );
        }
    }
    for (index, note) in notes.iter().enumerate() {
        let _ = write!(
            out,
            r#"<text x="4" y="{:.1}" font-size="10" fill="{ink_hex}" fill-opacity="0.7">{}</text>"#,
            notes_y + index as f32 * 14.,
            escape(note)
        );
    }
    out.push_str("</g></svg>");
    Ok(out)
}

/// A `reg` bit-field diagram: fields from bit 0 upwards, drawn with the most significant bit
/// on the left of each lane.
fn register(root: &Value, ink: [u8; 3], paper: [u8; 3]) -> Result<String> {
    struct Field {
        lsb: u32,
        bits: u32,
        name: String,
        attr: String,
        kind: Option<u8>,
    }
    let list = root
        .get("reg")
        .and_then(Value::as_array)
        .context("`reg` needs a list of fields, such as reg: [{ bits: 8, name: 'DATA' }]")?;
    let mut fields = Vec::new();
    let mut lsb = 0u32;
    for field in list {
        let bits = number(field.get("bits"))
            .context("Each reg field needs `bits`")?
            .round() as u32;
        ensure!(
            bits > 0 && lsb + bits <= 1024,
            "Reg fields need between 1 and 1024 bits in total"
        );
        let attr = match field.get("attr") {
            Some(Value::Array(items)) => items.iter().map(text_of).collect::<Vec<_>>().join(" "),
            Some(other) => text_of(other),
            None => String::new(),
        };
        fields.push(Field {
            lsb,
            bits,
            name: field.get("name").map(text_of).unwrap_or_default(),
            attr,
            kind: number(field.get("type")).map(|kind| kind as u8),
        });
        lsb += bits;
    }
    ensure!(!fields.is_empty(), "The reg list is empty");
    let config = root.get("config");
    let setting = |key: &str| number(config.and_then(|config| config.get(key)));
    let total = setting("bits").map_or(lsb, |bits| bits as u32).max(lsb);
    let lanes = setting("lanes")
        .map_or(1, |lanes| lanes as u32)
        .clamp(1, 16);
    let per_lane = total.div_ceil(lanes).max(1);
    let hspace = setting("hspace").unwrap_or(640.).clamp(160., 2400.);
    let bit_width = hspace / per_lane as f32;
    let (margin, lane_height, box_height) = (16., 70., 28.);
    let ink_hex = hex(ink);
    let paper_hex = hex(paper);
    let width = hspace + 2. * margin;
    let height = margin + lanes as f32 * lane_height;
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.1}" height="{:.1}" viewBox="0 0 {width:.1} {height:.1}"><g font-family="Inter, sans-serif" font-size="{FONT}">"#,
        width * DISPLAY,
        height * DISPLAY,
    );
    for lane in 0..lanes {
        let low = lane * per_lane;
        let high = low + per_lane - 1;
        let top = margin + lane as f32 * lane_height + 14.;
        let bottom = top + box_height;
        let left_of = |bit: u32| margin + (high - bit) as f32 * bit_width;
        for field in &fields {
            let first = field.lsb.max(low);
            let last = (field.lsb + field.bits - 1).min(high);
            if first > last {
                continue;
            }
            let x0 = left_of(last);
            let x1 = left_of(first) + bit_width;
            let (fill, light) = match (field.name.is_empty(), field.kind) {
                (true, _) => (format!(r#"{ink_hex}" fill-opacity="0.12"#), false),
                (false, Some(kind)) => data_fill(kind, &paper_hex),
                (false, None) => (paper_hex.clone(), false),
            };
            let _ = write!(
                out,
                r#"<rect x="{x0:.1}" y="{top:.1}" width="{:.1}" height="{box_height:.1}" fill="{fill}" stroke="{ink_hex}"/>"#,
                x1 - x0
            );
            let middle = (x0 + x1) / 2.;
            if !field.name.is_empty() {
                let color = if light { "#1d1d1f" } else { &ink_hex };
                let _ = write!(
                    out,
                    r#"<text x="{middle:.1}" y="{:.1}" text-anchor="middle" fill="{color}">{}</text>"#,
                    top + box_height / 2. + 4.,
                    escape(&field.name)
                );
            }
            let mut index = |bit: u32| {
                let _ = write!(
                    out,
                    r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="9" fill="{ink_hex}" fill-opacity="0.7">{bit}</text>"#,
                    left_of(bit) + bit_width / 2.,
                    top - 4.
                );
            };
            index(first);
            if last != first {
                index(last);
            }
            if !field.attr.is_empty() {
                let _ = write!(
                    out,
                    r#"<text x="{middle:.1}" y="{:.1}" text-anchor="middle" font-size="10" fill="{ink_hex}">{}</text>"#,
                    bottom + 13.,
                    escape(&field.attr)
                );
            }
        }
        // Bit ticks go on top of the field fills.
        for bit in low..high {
            let x = left_of(bit);
            let _ = write!(
                out,
                r#"<path d="M{x:.1},{top:.1} v4 M{x:.1},{bottom:.1} v-4" stroke="{ink_hex}" stroke-opacity="0.5"/>"#
            );
        }
    }
    out.push_str("</g></svg>");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: [u8; 3] = [20, 20, 20];
    const PAPER: [u8; 3] = [255, 255, 255];

    #[test]
    fn signals_clocks_and_data_draw_with_labels() {
        let svg = svg(
            "{ signal: [\n  { name: 'clk', wave: 'P.......' },\n  { name: 'dat', wave: 'x.345x|=.x', data: ['head', 'body', 'tail', 'data'] },\n  { name: 'req', wave: '0.1..0|1.0' },\n  {},\n  { name: 'ack', wave: '1.....|01.', phase: 0.5, period: 1 },\n], head: { text: 'Bus cycle', tick: 0 }, config: { hscale: 2 } }",
            INK,
            PAPER,
        )
        .expect("timing diagram");
        for text in ["head", "body", "tail", "data", "Bus cycle", "clk", "ack"] {
            assert!(svg.contains(&format!(">{text}<")), "{text} missing");
        }
        assert!(svg.contains("url(#wd-x)"), "x is hatched");
        assert!(svg.contains("#ffffb4"), "data 3 is yellow");
        // Ticks run from 0 to the number of cycles.
        assert!(svg.contains(">10<"));
        crate::graphics::tests::rasterizes(&svg);
    }

    #[test]
    fn groups_gaps_and_arrows_are_handled() {
        let svg = svg(
            "{ signal: [['Master', ['ctrl', { name: 'write', wave: '01.0' }], { name: 'addr', wave: 'x3.x', data: 'A1' }], { name: 'z', wave: 'z.1|0z', node: '.a..b' }], edge: ['a~>b'] }",
            INK,
            PAPER,
        )
        .expect("grouped diagram");
        assert!(svg.contains(">Master<") && svg.contains(">ctrl<") && svg.contains(">A1<"));
        assert!(svg.contains(Z_COLOR));
        assert!(
            svg.contains("aren't drawn"),
            "unsupported arrows are mentioned"
        );
    }

    #[test]
    fn register_fields_and_errors() {
        let svg = svg(
            "{reg: [{bits: 7, name: 'opcode', attr: 'OP-IMM'}, {bits: 5, name: 'rd', type: 4}, {bits: 3}, {bits: 17, name: 'imm'}], config: {lanes: 2}}",
            INK,
            PAPER,
        )
        .expect("register diagram");
        for text in [">opcode<", ">rd<", ">imm<", ">OP-IMM<", ">31<", ">0<"] {
            assert!(svg.contains(text), "{text} missing");
        }
        crate::graphics::tests::rasterizes(&svg);
        let error = super::svg("{ signal: [ { name: 'a' wave: '01' } ] }", INK, PAPER)
            .expect_err("missing comma");
        assert!(error.to_string().starts_with("WaveJSON could not be read"));
        assert!(super::svg("{ foo: 1 }", INK, PAPER).is_err());
    }

    #[test]
    fn dots_extend_the_previous_state() {
        let (states, gaps) = cells(&['=', '.', '=', '|', 'p', '.']);
        assert_eq!(
            states[..3],
            [
                State::Data { kind: 2, index: 0 },
                State::Data { kind: 2, index: 0 },
                State::Data { kind: 2, index: 1 }
            ]
        );
        assert_eq!(states[3], states[2]);
        assert_eq!(gaps, [3]);
        assert_eq!(states[5], states[4]);
    }
}
