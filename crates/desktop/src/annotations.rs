//! Draw, highlight and write on a note while you read it.
//!
//! Ink lies on the whole sheet, margins included, and moves with the text it was drawn on.
//! It is stored beside the note in the document the web app uses, never inside the Markdown.
mod draw;
mod edit;
mod fit;
mod flow;
mod ink;
mod mark;
mod surface;
#[cfg(test)]
mod tests;
mod tools;

use crate::{app::App, theme};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
pub use flow::Block;
use flow::{Flow, Moves};
use flowstate_application::Command;
use ink::Ideal;
use mark::{Dash, MOST_MARKS, MOST_POINTS, MOST_TEXT, Mark, STICKY_PADDING, Shape};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::{Duration, Instant},
};
use surface::{Gesture, Held, Typing};

/// Device setting with the tool in hand, its colours and widths.
pub const SETTING: &str = "ui.note.ink";
/// How long the pen has to rest before a rough stroke turns into a clean shape.
const HOLD: f64 = 0.45;
/// Layers are written once drawing pauses, not after every stroke.
const PAUSE: Duration = Duration::from_millis(600);
const HISTORY: usize = 200;
/// How close to a mark the pointer has to be to pick it up, in points on screen.
const NEAR: f32 = 7.;
const STICKY_INK: Color32 = Color32::from_rgb(44, 40, 30);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Tool {
    Select,
    #[default]
    Pen,
    Highlighter,
    Eraser,
    Text,
    Sticky,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
}

impl Tool {
    fn is_shape(self) -> bool {
        matches!(
            self,
            Self::Line | Self::Arrow | Self::Rectangle | Self::Ellipse
        )
    }
}

/// What the selection tool picks up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Grab {
    #[default]
    Everything,
    Ink,
    /// Shapes, text and sticky notes.
    Objects,
}

impl Grab {
    fn takes(self, mark: &Mark) -> bool {
        match self {
            Self::Everything => true,
            Self::Ink => matches!(mark.shape, Shape::Stroke { .. }),
            Self::Objects => !matches!(mark.shape, Shape::Stroke { .. }),
        }
    }
}

/// Everything about the tools that is remembered between sessions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kit {
    tool: Tool,
    shape: Tool,
    /// Pen, shape and text colour. Without one they use the page's own ink.
    color: Option<[u8; 3]>,
    pen: f32,
    marker: [u8; 3],
    marker_width: f32,
    line: f32,
    dash: Dash,
    filled: bool,
    text: f32,
    sticky: [u8; 3],
    eraser: f32,
    /// The eraser takes whole strokes instead of the part it touches.
    whole: bool,
    /// Take up the pen again after rubbing something out.
    back_to_pen: bool,
    /// Select with a freehand loop instead of a box.
    freehand: bool,
    grab: Grab,
    /// The line gets thinner where the pen moves fast or presses lightly.
    fountain: bool,
    /// Resting the pen turns a rough stroke into a clean shape.
    snap: bool,
    /// A quick zigzag rubs out what is under it.
    scribble: bool,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            tool: Tool::Pen,
            shape: Tool::Arrow,
            color: None,
            pen: 2.5,
            marker: [250, 210, 60],
            marker_width: 16.,
            line: 2.5,
            dash: Dash::Solid,
            filled: false,
            text: 16.,
            sticky: [255, 241, 168],
            eraser: 12.,
            whole: false,
            back_to_pen: false,
            freehand: true,
            grab: Grab::Everything,
            fountain: true,
            snap: true,
            scribble: false,
        }
    }
}

impl Kit {
    fn from_json(raw: &str) -> Self {
        let mut kit: Self = serde_json::from_str(raw).unwrap_or_default();
        let limit = |value: &mut f32, low: f32, high: f32| {
            *value = if value.is_finite() {
                value.clamp(low, high)
            } else {
                low
            };
        };
        limit(&mut kit.pen, 0.5, 24.);
        limit(&mut kit.line, 0.5, 24.);
        limit(&mut kit.marker_width, 4., 60.);
        limit(&mut kit.text, 8., 72.);
        limit(&mut kit.eraser, 3., 60.);
        if !kit.shape.is_shape() {
            kit.shape = Tool::Arrow;
        }
        kit
    }
}

/// The marks on a page and the text they lie on.
#[derive(Clone, Default)]
struct Page {
    marks: Vec<Arc<Mark>>,
    flow: Flow,
}

struct Layer {
    version: Option<String>,
    /// The stored document without its marks.
    rest: Map<String, Value>,
    /// Width of the text column the ink was drawn on; zero for an empty page.
    width: f32,
    page: Page,
    undo: Vec<Page>,
    redo: Vec<Page>,
    /// Counts changes. The layer is safe on disk when `saved` has caught up.
    changed: u64,
    saved: u64,
    sent: Option<u64>,
    failed: bool,
    edited: Instant,
    /// The last layout and how far it moved the ink.
    placed: Option<(Vec<Block>, Moves)>,
}

impl Layer {
    fn new(id: i64, saved: Option<(String, Value)>) -> Self {
        let (version, document) = match saved {
            Some((version, document)) => (Some(version), document),
            None => (None, json!({"noteId": id.to_string(), "version": 2})),
        };
        let marks = document["annotations"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|mark| Arc::new(Mark::from_json(mark)))
            .collect();
        let width = document["canvas"]["width"].as_f64().unwrap_or(0.);
        let flow = Flow::from_json(&document["flow"]);
        let mut rest = document.as_object().cloned().unwrap_or_default();
        rest.remove("annotations");
        rest.remove("flow");
        Self {
            version,
            rest,
            width: if width.is_finite() && width > 1. {
                width as f32
            } else {
                0.
            },
            page: Page { marks, flow },
            undo: Vec::new(),
            redo: Vec::new(),
            changed: 0,
            saved: 0,
            sent: None,
            failed: false,
            edited: Instant::now(),
            placed: None,
        }
    }

    fn dirty(&self) -> bool {
        self.changed != self.saved
    }

    /// Nothing was ever drawn on it, so it takes the size of the page it is on.
    fn is_blank(&self) -> bool {
        self.page.marks.is_empty() && self.undo.is_empty() && self.redo.is_empty()
    }

    fn document(&self) -> Value {
        let mut document = Value::Object(self.rest.clone());
        document["annotations"] = self
            .page
            .marks
            .iter()
            .enumerate()
            .map(|(index, mark)| mark.to_json(index))
            .collect();
        if !self.page.flow.is_empty() {
            document["flow"] = self.page.flow.to_json();
        }
        document
    }

    fn edit(&mut self, marks: Vec<Arc<Mark>>) {
        if marks.len() == self.page.marks.len()
            && marks
                .iter()
                .zip(&self.page.marks)
                .all(|(new, old)| Arc::ptr_eq(new, old) || new == old)
        {
            return;
        }
        if self.undo.len() == HISTORY {
            self.undo.remove(0);
        }
        self.undo.push(self.page.clone());
        self.redo.clear();
        self.page.marks = marks;
        self.touch();
    }

    fn touch(&mut self) {
        self.changed += 1;
        self.edited = Instant::now();
        self.failed = false;
    }

    fn step(&mut self, forward: bool) -> bool {
        let (from, to) = if forward {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(page) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(&mut self.page, page));
        self.placed = None;
        self.touch();
        true
    }

    /// How far each block has moved since the ink was drawn.
    fn moves(&mut self, page: &[Block]) -> Moves {
        if let Some((last, moves)) = &self.placed
            && last == page
        {
            return moves.clone();
        }
        let moves = self.page.flow.moves(page);
        self.placed = Some((page.to_vec(), moves.clone()));
        moves
    }

    /// Takes the present layout as the one the ink lies on, before the ink is changed.
    fn settle(&mut self, page: &[Block], moves: &Moves) {
        for mark in &mut self.page.marks {
            let by = moves.at(mark.bounds().center().y).by;
            if by.abs() > 0.05 {
                *mark = Arc::new(mark.moved(vec2(0., by)));
            }
        }
        self.page.flow = Flow::of(page);
        self.placed = None;
    }

    fn command(&mut self, id: i64) -> Option<Command> {
        if self.sent.is_some() || !self.dirty() {
            return None;
        }
        self.sent = Some(self.changed);
        Some(Command::SaveAnnotations {
            id,
            base: self.version.clone(),
            layer: self.document(),
        })
    }
}

/// The blocks of a note from their fingerprints and from where the drawn ones are on screen.
pub fn blocks(prints: &[u32], drawn: &[(usize, f32)], origin: f32) -> Vec<Block> {
    let mut drawn = drawn.iter().peekable();
    let mut top = 0.;
    prints
        .iter()
        .enumerate()
        .map(|(index, &print)| {
            let shown = drawn.next_if(|(block, _)| *block == index);
            if let Some((_, screen)) = shown {
                top = screen - origin;
            }
            Block {
                print,
                top,
                folded: shown.is_none(),
            }
        })
        .collect()
}

/// Ink shrinks on a page narrower than the one it was drawn on, but never grows.
fn layer_scale(layer: &Layer, width: f32) -> f32 {
    if layer.width > 1. {
        (width / layer.width).clamp(0.2, 1.)
    } else {
        1.
    }
}

/// Where the page is on screen.
pub struct Sheet {
    /// Top left corner of the text, from which ink is measured.
    pub origin: Pos2,
    /// Width of the text column.
    pub width: f32,
    /// All of the paper, which is how far you can draw.
    pub area: Rect,
    /// The blocks of text on it, measured from `origin`.
    pub blocks: Vec<Block>,
    /// A place in the painting order between the paper and the text, for highlights.
    pub under: egui::layers::ShapeIdx,
}

pub struct Annotations {
    pub editing: bool,
    visible: bool,
    kit: Kit,
    /// The kit changed since it was last saved.
    kit_changed: bool,
    current: i64,
    selected: BTreeSet<usize>,
    layers: HashMap<i64, Layer>,
    asked: bool,
    gesture: Gesture,
    /// The press the gesture began with.
    held: Option<Held>,
    typing: Option<Typing>,
    /// The menu with the options of the tool in hand is open.
    options_open: bool,
}

impl Default for Annotations {
    fn default() -> Self {
        Self {
            editing: false,
            visible: true,
            kit: Kit::default(),
            kit_changed: false,
            current: 0,
            selected: BTreeSet::new(),
            layers: HashMap::new(),
            asked: false,
            gesture: Gesture::None,
            held: None,
            typing: None,
            options_open: false,
        }
    }
}

impl Annotations {
    pub fn restore(&mut self, raw: &str) {
        self.kit = Kit::from_json(raw);
    }

    /// Returns whether the note's layer has to be read first.
    fn select_note(&mut self, id: i64) -> bool {
        if id != self.current {
            self.finish_typing();
            self.current = id;
            self.asked = false;
            self.selected.clear();
            self.gesture = Gesture::None;
            self.editing = false;
        }
        let ask = id > 0 && !self.asked && !self.layers.contains_key(&id);
        self.asked |= ask;
        ask
    }

    pub fn loaded(&mut self, id: i64, saved: Option<(String, Value)>) {
        if self.layers.len() >= 5
            && let Some(key) = self.layers.iter().find_map(|(&id, layer)| {
                (id != self.current && layer.sent.is_none() && !layer.dirty()).then_some(id)
            })
        {
            self.layers.remove(&key);
        }
        self.layers
            .entry(id)
            .or_insert_with(|| Layer::new(id, saved));
    }

    pub fn saved(&mut self, id: i64, version: String) {
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.version = Some(version);
            if let Some(sent) = layer.sent.take() {
                layer.saved = sent;
            }
        }
    }

    pub fn failed(&mut self, id: i64) {
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.sent = None;
            layer.failed = true;
        }
    }

    pub fn pending(&self) -> bool {
        self.layers.values().any(|layer| layer.sent.is_some())
    }

    pub fn dirty(&self) -> bool {
        self.layers.values().any(Layer::dirty)
    }

    /// Layers to write now. `all` doesn't wait for a pause in drawing. A layer that could not
    /// be written waits until someone asks for another try.
    fn due(&mut self, all: bool) -> Vec<Command> {
        let resting = matches!(self.gesture, Gesture::None);
        self.layers
            .iter_mut()
            .filter(|(_, layer)| {
                !layer.failed && (all || (resting && layer.edited.elapsed() >= PAUSE))
            })
            .filter_map(|(id, layer)| layer.command(*id))
            .collect()
    }

    /// Whether the open note has any ink on it.
    pub fn any(&self, id: i64) -> bool {
        self.layers
            .get(&id)
            .is_some_and(|layer| !layer.page.marks.is_empty())
    }

    /// Layers that could not be written are tried again.
    pub fn retry(&mut self) {
        for layer in self.layers.values_mut() {
            layer.failed = false;
        }
    }

    pub fn finish(&mut self) {
        self.finish_typing();
        self.editing = false;
        self.gesture = Gesture::None;
        self.selected.clear();
    }

    /// Goes one step back out of drawing. Returns false when there was nothing to leave.
    pub fn escape(&mut self) -> bool {
        if !self.editing {
            return false;
        }
        if self.typing.is_some() {
            self.finish_typing();
        } else if !matches!(self.gesture, Gesture::None) {
            self.gesture = Gesture::None;
        } else if !self.selected.is_empty() {
            self.selected.clear();
        } else {
            self.finish();
        }
        true
    }

    /// The selected pen strokes, or all of them, for the handwriting reader.
    fn strokes(&self) -> Vec<flowstate_domain::Stroke> {
        let Some(layer) = self.layers.get(&self.current) else {
            return Vec::new();
        };
        layer
            .page
            .marks
            .iter()
            .enumerate()
            .filter(|(index, mark)| {
                mark.is_ink()
                    && mark.visible
                    && (self.selected.is_empty() || self.selected.contains(index))
            })
            .map(|(_, mark)| flowstate_domain::Stroke {
                points: mark
                    .curve()
                    .iter()
                    .map(|point| [point.at.x, point.at.y])
                    .collect(),
                color: [0, 0, 0],
                width: mark.width.clamp(1., 12.),
                erase: false,
            })
            .collect()
    }

    /// The lowest point any ink reaches, in points below the text's top.
    pub fn depth(&self, id: i64, width: f32) -> f32 {
        let Some(layer) = self.layers.get(&id).filter(|_| self.visible) else {
            return 0.;
        };
        let moves = layer.placed.as_ref().map(|(_, moves)| moves);
        let lowest = layer
            .page
            .marks
            .iter()
            .filter(|mark| mark.visible)
            .filter_map(|mark| {
                let bounds = mark.bounds();
                let step = moves.map_or(Default::default(), |moves| moves.at(bounds.center().y));
                (!step.hidden).then_some(bounds.bottom() + step.by)
            })
            .fold(0_f32, f32::max);
        lowest * layer_scale(layer, width)
    }

    /// Puts typed text on the page.
    fn finish_typing(&mut self) {
        let Some(typing) = self.typing.take() else {
            return;
        };
        let Some(layer) = self.layers.get_mut(&self.current) else {
            return;
        };
        let mut marks = layer.page.marks.clone();
        let text = typing.text.trim_end().to_owned();
        let kept = !text.trim().is_empty();
        let shape = Shape::Text {
            at: typing.at,
            text,
            size: typing.size,
            wrap: typing.wrap,
            paper: typing.paper,
        };
        match typing.index.filter(|index| *index < marks.len()) {
            Some(index) if kept => {
                let mut mark = (*marks[index]).clone();
                mark.shape = shape;
                marks[index] = Arc::new(mark);
            }
            Some(index) => {
                marks.remove(index);
                self.selected.clear();
            }
            None if kept && marks.len() < MOST_MARKS => {
                let mut mark = Mark::new(shape, typing.color, 1.);
                mark.page_ink = typing.page_ink;
                marks.push(Arc::new(mark));
            }
            None => {}
        }
        layer.edit(marks);
    }
}

impl App {
    /// Turns drawing on the open note on or off.
    pub fn toggle_annotating(&mut self) {
        if self.annotations.editing {
            self.annotations.finish();
            return;
        }
        if self.page != crate::app::Page::Notes || !self.has_editor {
            self.info("Open a note to draw on it.");
            return;
        }
        if self.reader.editing {
            self.toggle_note_editing();
        }
        if self.editor.id == 0 {
            self.info("Give the note a moment to save, then draw on it.");
            return;
        }
        self.reader.circuit.active = None;
        self.annotations.editing = true;
        self.annotations.visible = true;
    }

    /// Reads the open note's ink and writes what has changed.
    pub fn poll_annotations(&mut self) {
        let id = if self.has_editor { self.editor.id } else { 0 };
        if self.annotations.select_note(id) {
            self.send(Command::LoadAnnotations(id));
        }
        for command in self.annotations.due(false) {
            self.send(command);
        }
        if std::mem::take(&mut self.annotations.kit_changed)
            && let Ok(value) = serde_json::to_string(&self.annotations.kit)
        {
            self.send(Command::SetSetting {
                key: SETTING.into(),
                value,
            });
        }
    }

    /// Writes all ink at once, before the window closes.
    pub fn flush_annotations(&mut self) {
        self.annotations.finish_typing();
        for command in self.annotations.due(true) {
            self.send(command);
        }
    }
}
