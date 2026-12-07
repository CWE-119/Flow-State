//! Render and edit the same annotation document used by the React note preview.
use crate::app::App;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use focusflow_application::Command;
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tool {
    #[default]
    Pen,
    Highlighter,
    Line,
    Rectangle,
    Ellipse,
    Text,
    Select,
    Erase,
}

impl Tool {
    const OPTIONS: [(Self, &'static str); 8] = [
        (Self::Pen, "Pen"),
        (Self::Highlighter, "Highlighter"),
        (Self::Line, "Line"),
        (Self::Rectangle, "Rectangle"),
        (Self::Ellipse, "Ellipse"),
        (Self::Text, "Text"),
        (Self::Select, "Select"),
        (Self::Erase, "Erase object"),
    ];

    fn label(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(tool, _)| *tool == self)
            .unwrap()
            .1
    }
}

struct Layer {
    version: Option<String>,
    document: Value,
    undo: Vec<Vec<Value>>,
    redo: Vec<Vec<Value>>,
    dirty: bool,
    pending: bool,
}
impl Layer {
    fn new(id: i64, saved: Option<(String, Value)>) -> Self {
        let (version, document) = if let Some((version, document)) = saved {
            (Some(version), document)
        } else {
            (
                None,
                json!({"noteId": id.to_string(), "version": 2, "annotations": []}),
            )
        };
        Self {
            version,
            document,
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: false,
            pending: false,
        }
    }

    fn marks(&self) -> &[Value] {
        self.document["annotations"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    fn edit(&mut self, marks: Vec<Value>) {
        if self.marks() != marks {
            if self.undo.len() == 8 {
                self.undo.remove(0);
            }
            self.undo.push(self.marks().to_vec());
            self.redo.clear();
            self.document["annotations"] = Value::Array(marks);
            self.dirty = true;
        }
    }

    fn undo(&mut self, redo: bool) {
        let current = self.marks().to_vec();
        let (source, target) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(marks) = source.pop() {
            target.push(current);
            self.document["annotations"] = Value::Array(marks);
            self.dirty = true;
        }
    }

    fn command(&mut self, id: i64) -> Option<Command> {
        if self.pending || !self.dirty {
            return None;
        }
        self.pending = true;
        Some(Command::SaveAnnotations {
            id,
            base: self.version.clone(),
            layer: self.document.clone(),
        })
    }
}

pub struct Annotations {
    pub editing: bool,
    visible: bool,
    tool: Tool,
    width: f32,
    color: Color32,
    text: String,
    current: i64,
    selected: Option<usize>,
    layers: HashMap<i64, Layer>,
    asked: bool,
    gesture: Vec<Pos2>,
}

impl Default for Annotations {
    fn default() -> Self {
        Self {
            editing: false,
            visible: true,
            tool: Tool::Pen,
            width: 3.,
            color: Color32::from_rgb(226, 79, 74),
            text: String::new(),
            current: 0,
            selected: None,
            layers: HashMap::new(),
            asked: false,
            gesture: Vec::new(),
        }
    }
}

impl Annotations {
    fn select_note(&mut self, id: i64) -> bool {
        if id != self.current {
            self.current = id;
            self.asked = false;
            self.selected = None;
            self.gesture.clear();
        }
        let ask = id > 0 && !self.asked && !self.layers.contains_key(&id);
        self.asked |= ask;
        ask
    }

    pub fn loaded(&mut self, id: i64, saved: Option<(String, Value)>) {
        if self.layers.len() >= 5
            && let Some(key) = self.layers.iter().find_map(|(&id, layer)| {
                (id != self.current && !layer.pending && !layer.dirty).then_some(id)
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
            layer.pending = false;
            layer.dirty = false;
        }
    }

    pub fn failed(&mut self, id: i64) {
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.pending = false;
        }
    }

    pub fn pending(&self) -> bool {
        self.layers.values().any(|layer| layer.pending)
    }

    pub fn dirty(&self) -> bool {
        self.layers.values().any(|layer| layer.dirty)
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, id: i64) -> Option<Command> {
        if !self.editing || id <= 0 {
            return None;
        }
        let Some(layer) = self.layers.get_mut(&id) else {
            ui.label("Loading annotations…");
            return None;
        };
        let mut retry = false;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.visible, "Show layer");
            egui::ComboBox::from_id_salt("annotation-tool")
                .selected_text(self.tool.label())
                .show_ui(ui, |ui| {
                    for (tool, label) in Tool::OPTIONS {
                        ui.selectable_value(&mut self.tool, tool, label);
                    }
                });
            ui.color_edit_button_srgba(&mut self.color);
            ui.add(
                egui::DragValue::new(&mut self.width)
                    .range(1.0..=24.0)
                    .suffix(" px"),
            );
            if self.tool == Tool::Text {
                ui.add(
                    egui::TextEdit::singleline(&mut self.text)
                        .hint_text("Text to place on the page")
                        .char_limit(240),
                );
            }
            if !layer.pending {
                if layer.dirty {
                    retry = ui.button("Retry save").clicked();
                }
                ui.menu_button("Layers", |ui| {
                    if ui
                        .add_enabled(!layer.undo.is_empty(), egui::Button::new("Undo"))
                        .clicked()
                    {
                        layer.undo(false);
                        self.selected = None;
                        retry = true;
                    }
                    if ui
                        .add_enabled(!layer.redo.is_empty(), egui::Button::new("Redo"))
                        .clicked()
                    {
                        layer.undo(true);
                        self.selected = None;
                        retry = true;
                    }
                    let mut picked = None;
                    egui::ScrollArea::vertical()
                        .max_height(180.)
                        .show(ui, |ui| {
                            for (index, mark) in layer.marks().iter().enumerate().rev() {
                                let label = mark["text"]
                                    .as_str()
                                    .or(mark["type"].as_str())
                                    .unwrap_or("Mark");
                                if ui
                                    .selectable_label(self.selected == Some(index), label)
                                    .clicked()
                                {
                                    picked = Some(index);
                                    self.tool = Tool::Select;
                                }
                            }
                        });
                    if let Some(index) = picked {
                        self.selected = Some(index);
                    }
                    if let Some(index) = self
                        .selected
                        .filter(|&index| layer.marks().get(index).is_some_and(Value::is_object))
                    {
                        let mut marks = layer.marks().to_vec();
                        let mut visible = marks[index]["visible"].as_bool().unwrap_or(true);
                        let mut locked = marks[index]["locked"].as_bool().unwrap_or(false);
                        let mut changed = ui.checkbox(&mut visible, "Visible").changed();
                        changed |= ui.checkbox(&mut locked, "Locked").changed();
                        if changed {
                            marks[index]["visible"] = json!(visible);
                            marks[index]["locked"] = json!(locked);
                        }
                        if !locked {
                            if let Some(text) = marks[index]["text"].as_str() {
                                let mut text = text.to_owned();
                                if ui
                                    .add(egui::TextEdit::singleline(&mut text).char_limit(240))
                                    .changed()
                                {
                                    marks[index]["text"] = json!(text);
                                    changed = true;
                                }
                            }
                            if ui.button("Bring to front").clicked() {
                                let mark = marks.remove(index);
                                marks.push(mark);
                                self.selected = Some(marks.len() - 1);
                                changed = true;
                            }
                            if ui.button("Send to back").clicked() {
                                let mark = marks.remove(index);
                                marks.insert(0, mark);
                                self.selected = Some(0);
                                changed = true;
                            }
                            if ui.button("Remove mark").clicked() {
                                marks.remove(index);
                                self.selected = None;
                                changed = true;
                            }
                        }
                        if changed {
                            for (position, mark) in marks.iter_mut().enumerate() {
                                if mark.is_object() {
                                    mark["layer"] = json!(position);
                                }
                            }
                            layer.edit(marks);
                            retry = true;
                        }
                    }
                    if ui.button("Copy layer JSON").clicked() {
                        ui.ctx().copy_text(layer.document.to_string());
                    }
                });
            }
        });
        if retry { layer.command(id) } else { None }
    }

    fn overlay(&mut self, ui: &mut egui::Ui, id: i64, rect: Rect) -> Option<Command> {
        if !self.visible {
            return None;
        }
        let layer = self.layers.get_mut(&id)?;
        let original_width = scalar(&layer.document["canvas"], "width").max(1.);
        let scale = if original_width > 1. {
            (rect.width() / original_width).clamp(0.05, 8.)
        } else {
            1.
        };
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
        let canvas = |point: Pos2| rect.min + point.to_vec2() * scale;
        for mark in layer
            .marks()
            .iter()
            .filter(|mark| mark["visible"] != Value::Bool(false))
        {
            draw(&painter, mark, canvas, scale);
        }
        if !self.editing || layer.pending {
            return None;
        }
        if let Some(mark) = self.selected.and_then(|index| layer.marks().get(index)) {
            let bounds = bounds(mark, canvas, scale);
            painter.rect_stroke(
                bounds.expand(3.),
                2.,
                ui.visuals().selection.stroke,
                egui::StrokeKind::Outside,
            );
        }
        let response = ui.interact(
            rect,
            egui::Id::new(("annotation-drawing", id)),
            egui::Sense::click_and_drag(),
        );
        let point = response
            .interact_pointer_pos()
            .map(|point| Pos2::ZERO + (rect.clamp(point) - rect.min) / scale);
        let hit = |point: Pos2, marks: &[Value]| {
            marks.iter().rposition(|mark| {
                mark["visible"] != Value::Bool(false)
                    && bounds(mark, canvas, scale)
                        .expand(6.)
                        .contains(canvas(point))
            })
        };
        if response.drag_started() {
            self.gesture.clear();
            if let Some(point) = point {
                self.gesture.push(point);
                if self.tool == Tool::Select {
                    self.selected = hit(point, layer.marks());
                }
            }
        } else if response.dragged()
            && let Some(point) = point
            && self
                .gesture
                .last()
                .is_none_or(|previous| previous.distance(point) >= 1.)
            && self.gesture.len() < 8192
        {
            self.gesture.push(point);
        }
        let color = format!(
            "#{:02x}{:02x}{:02x}",
            self.color.r(),
            self.color.g(),
            self.color.b()
        );
        let tool = self.tool;
        let brush = self.width;
        let mut updated = None;
        if response.clicked()
            && let Some(point) = point
        {
            match tool {
                Tool::Select => self.selected = hit(point, layer.marks()),
                Tool::Erase => {
                    if let Some(index) = hit(point, layer.marks())
                        && layer.marks()[index]["locked"] != Value::Bool(true)
                    {
                        let mut marks = layer.marks().to_vec();
                        marks.remove(index);
                        self.selected = None;
                        updated = Some(marks);
                    }
                }
                _ => updated = new_mark(tool, brush, &color, &self.text, &[point], layer.marks()),
            }
        } else if response.drag_stopped() {
            if let (Some(start), Some(end)) = (self.gesture.first(), self.gesture.last()) {
                if tool == Tool::Select {
                    if let Some(index) = self.selected
                        && layer.marks()[index]["locked"] != Value::Bool(true)
                    {
                        let mut marks = layer.marks().to_vec();
                        translate(&mut marks[index], *end - *start);
                        updated = Some(marks);
                    }
                } else if tool == Tool::Erase {
                    let mut marks = layer.marks().to_vec();
                    marks.retain(|mark| {
                        let area = bounds(mark, canvas, scale).expand(6.);
                        mark["locked"] == Value::Bool(true)
                            || mark["visible"] == Value::Bool(false)
                            || !self
                                .gesture
                                .iter()
                                .any(|&point| area.contains(canvas(point)))
                    });
                    self.selected = None;
                    updated = Some(marks);
                } else {
                    updated = new_mark(
                        tool,
                        brush,
                        &color,
                        &self.text,
                        &self.gesture,
                        layer.marks(),
                    );
                }
            }
            self.gesture.clear();
        } else if response.dragged()
            && let Some(mark) = make_mark(tool, brush, &color, &self.text, &self.gesture)
        {
            draw(&painter, &mark, canvas, scale);
        }
        if let Some(marks) = updated {
            if original_width <= 1. {
                layer.document["canvas"] = json!({"width": rect.width(), "height": rect.height()});
            }
            layer.edit(marks);
            return layer.command(id);
        }
        None
    }
}

impl App {
    pub fn annotation_tools(&mut self, ui: &mut egui::Ui, id: i64) {
        if self.annotations.select_note(id) {
            self.send(Command::LoadAnnotations(id));
        }
        if let Some(command) = self.annotations.toolbar(ui, id) {
            self.send(command);
        }
    }

    pub fn annotation_overlay(&mut self, ui: &mut egui::Ui, id: i64, rect: Rect) {
        if let Some(command) = self.annotations.overlay(ui, id, rect) {
            self.send(command);
        }
    }
}

fn scalar(mark: &Value, key: &str) -> f32 {
    mark[key].as_f64().unwrap_or(0.).clamp(-50_000., 50_000.) as f32
}

fn points(mark: &Value) -> impl Iterator<Item = Pos2> + '_ {
    mark["points"]
        .as_array()
        .into_iter()
        .flat_map(|points| points.as_chunks::<2>().0)
        .take(8192)
        .filter_map(|pair| {
            let x = pair[0].as_f64()?.clamp(-50_000., 50_000.) as f32;
            let y = pair[1].as_f64()?.clamp(-50_000., 50_000.) as f32;
            Some(egui::pos2(x, y))
        })
}

fn bounds(mark: &Value, transform: impl Fn(Pos2) -> Pos2, scale: f32) -> Rect {
    let position = transform(egui::pos2(scalar(mark, "x"), scalar(mark, "y")));
    match mark["type"].as_str().unwrap_or("") {
        "stroke" | "line" => points(mark)
            .map(transform)
            .fold(Rect::NOTHING, |rect, point| {
                rect.union(Rect::from_min_max(point, point))
            }),
        "rect" => Rect::from_min_size(
            position,
            Vec2::new(
                scalar(mark, "width").max(0.),
                scalar(mark, "height").max(0.),
            ) * scale,
        ),
        "circle" => Rect::from_center_size(
            position,
            Vec2::new(scalar(mark, "radiusX").abs(), scalar(mark, "radiusY").abs()) * 2. * scale,
        ),
        "text" => Rect::from_min_size(
            position,
            Vec2::new(
                mark["text"].as_str().map_or(1, |text| text.chars().count()) as f32 * 0.55,
                1.3,
            ) * scalar(mark, "fontSize").clamp(4., 80.)
                * scale,
        ),
        _ => Rect::NOTHING,
    }
}

fn draw(
    painter: &egui::Painter,
    mark: &Value,
    transform: impl Fn(Pos2) -> Pos2 + Copy,
    scale: f32,
) {
    let Some(kind) = mark["type"].as_str() else {
        return;
    };
    let color = mark["color"]
        .as_str()
        .and_then(|hex| Color32::from_hex(hex).ok())
        .unwrap_or(Color32::RED);
    let opacity = mark["opacity"].as_f64().unwrap_or(1.).clamp(0., 1.) as f32;
    let color = color.gamma_multiply(opacity);
    let stroke = Stroke::new(scalar(mark, "strokeWidth").clamp(0.5, 96.) * scale, color);
    match kind {
        "stroke" | "line" => {
            let vertices = points(mark).map(transform).collect::<Vec<_>>();
            if let [point] = vertices.as_slice() {
                painter.circle_filled(*point, stroke.width * 0.5, color);
            } else if vertices.len() > 1 {
                painter.add(egui::Shape::line(vertices, stroke));
            }
        }
        "rect" => {
            painter.rect_stroke(
                bounds(mark, transform, scale),
                0.,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        "circle" => {
            let bbox = bounds(mark, transform, scale);
            painter.add(egui::epaint::EllipseShape::stroke(
                bbox.center(),
                bbox.size() * 0.5,
                stroke,
            ));
        }
        "text" => {
            if let Some(text) = mark["text"].as_str() {
                painter.text(
                    bounds(mark, transform, scale).min,
                    egui::Align2::LEFT_TOP,
                    text.chars().take(240).collect::<String>(),
                    egui::FontId::proportional(scalar(mark, "fontSize").clamp(4., 80.) * scale),
                    color,
                );
            }
        }
        _ => {}
    }
}

fn make_mark(tool: Tool, width: f32, color: &str, text: &str, points: &[Pos2]) -> Option<Value> {
    let start = points.first()?;
    let end = points.last()?;
    let bounds = Rect::from_two_pos(*start, *end);
    Some(match tool {
        Tool::Pen | Tool::Highlighter => json!({
            "type": "stroke", "tool": if tool == Tool::Pen { "pen" } else { "highlighter" },
            "points": points.iter().flat_map(|p| [p.x, p.y]).collect::<Vec<_>>(), "color": color,
            "strokeWidth": if tool == Tool::Pen { width } else { width * 4. }, "opacity": if tool == Tool::Pen { 1. } else { 0.3 },
        }),
        Tool::Line => {
            json!({"type": "line", "points":[start.x,start.y,end.x,end.y], "color":color,"strokeWidth":width})
        }
        Tool::Rectangle => {
            json!({"type":"rect","x":bounds.min.x,"y":bounds.min.y,"width":bounds.width(),"height":bounds.height(),"color":color,"strokeWidth":width})
        }
        Tool::Ellipse => {
            json!({"type":"circle","x":bounds.center().x,"y":bounds.center().y,"radiusX":bounds.width()/2.,"radiusY":bounds.height()/2.,"color":color,"strokeWidth":width})
        }
        Tool::Text if !text.trim().is_empty() => {
            json!({"type":"text","x":start.x,"y":start.y,"text":text,"fontSize":16.,"color":color})
        }
        _ => return None,
    })
}

fn new_mark(
    tool: Tool,
    width: f32,
    color: &str,
    text: &str,
    points: &[Pos2],
    existing: &[Value],
) -> Option<Vec<Value>> {
    if existing.len() >= 2000 {
        return None;
    }
    let mut mark = make_mark(tool, width, color, text, points)?;
    mark["id"] = json!(uuid::Uuid::new_v4().to_string());
    mark["layer"] = json!(existing.len());
    let mut marks = existing.to_vec();
    marks.push(mark);
    Some(marks)
}

fn translate(mark: &mut Value, offset: Vec2) {
    if let Some(points) = mark["points"].as_array_mut() {
        for pair in points.as_chunks_mut::<2>().0 {
            pair[0] = json!(pair[0].as_f64().unwrap_or(0.) + f64::from(offset.x));
            pair[1] = json!(pair[1].as_f64().unwrap_or(0.) + f64::from(offset.y));
        }
    } else if mark.is_object() {
        mark["x"] = json!(scalar(mark, "x") + offset.x);
        mark["y"] = json!(scalar(mark, "y") + offset.y);
    }
}
