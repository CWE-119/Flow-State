//! The strip of drawing tools under a note's bar, and the options of each tool.
use super::{Annotations, Dash, Grab, Kit, Mark, Tool};
use crate::{
    app::App,
    paper::rgb,
    shortcuts::{self, Action},
    theme,
    widgets::{self, Icon},
};
use eframe::egui::{self, Align, Color32, Layout, Pos2, RichText, Stroke, Vec2, vec2};
use serde_json::json;
use std::sync::Arc;

const COLORS: [(&str, Option<[u8; 3]>); 7] = [
    ("Page ink", None),
    ("Red", Some([214, 54, 48])),
    ("Orange", Some([222, 120, 28])),
    ("Green", Some([40, 138, 84])),
    ("Blue", Some([38, 98, 212])),
    ("Purple", Some([124, 72, 190])),
    ("Pink", Some([206, 60, 130])),
];
const MARKERS: [(&str, [u8; 3]); 5] = [
    ("Yellow", [250, 210, 60]),
    ("Green", [120, 214, 120]),
    ("Blue", [104, 186, 250]),
    ("Pink", [250, 128, 176]),
    ("Orange", [252, 166, 76]),
];
const NOTES: [(&str, [u8; 3]); 5] = [
    ("Yellow", [255, 241, 168]),
    ("Green", [208, 240, 200]),
    ("Blue", [202, 227, 250]),
    ("Pink", [252, 213, 226]),
    ("Grey", [233, 231, 224]),
];
const LINES: [f32; 4] = [1.5, 2.5, 4., 7.];
const MARKER_LINES: [f32; 4] = [10., 16., 24., 36.];
const ERASERS: [f32; 4] = [6., 12., 22., 38.];
const TEXTS: [(f32, &str); 4] = [(13., "S"), (16., "M"), (22., "L"), (32., "XL")];
const SHAPES: [(Tool, &str); 4] = [
    (Tool::Line, "Line (L)"),
    (Tool::Arrow, "Arrow (A)"),
    (Tool::Rectangle, "Rectangle (R)"),
    (Tool::Ellipse, "Ellipse (O)"),
];

/// Something the strip asks for that needs the rest of the app.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Done,
    Read,
    Reload,
}

impl App {
    /// The drawing tools. They take the place the formatting tools have while editing.
    pub fn ink_tools(&mut self, ui: &mut egui::Ui) {
        let can_read = self.plugin_enabled(flowstate_domain::FeaturePlugin::AiAssistant);
        let done = shortcuts::hint(ui.ctx(), Action::Annotate);
        match self.annotations.strip(ui, can_read, &done) {
            Some(Ask::Done) => self.annotations.finish(),
            Some(Ask::Read) => {
                let strokes = self.annotations.strokes();
                self.read_ink(ui.ctx(), strokes);
            }
            Some(Ask::Reload) => {
                let id = self.annotations.current;
                self.annotations.layers.remove(&id);
                self.send(flowstate_application::Command::LoadAnnotations(id));
            }
            None => {}
        }
    }
}

impl Annotations {
    fn strip(&mut self, ui: &mut egui::Ui, can_read: bool, done: &str) -> Option<Ask> {
        let mut ask = None;
        let before = self.kit.clone();
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 32.),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                if ui
                    .button("Done")
                    .on_hover_text(format!("Stop drawing ({done} or Esc)"))
                    .clicked()
                {
                    ask = Some(Ask::Done);
                }
                ask = ask.or(self.more(ui, can_read));
                let (undo, redo) = self
                    .layers
                    .get(&self.current)
                    .map_or((false, false), |layer| {
                        (!layer.undo.is_empty(), !layer.redo.is_empty())
                    });
                for (ready, icon, name, forward) in [
                    (redo, Icon::Redo, "Redo (Ctrl+Shift+Z)", true),
                    (undo, Icon::Undo, "Undo (Ctrl+Z)", false),
                ] {
                    let button =
                        ui.add_enabled_ui(ready, |ui| widgets::toggle_icon(ui, false, icon, name));
                    if button.inner.clicked() {
                        self.finish_typing();
                        self.undo(forward);
                    }
                }
                ui.add_space(6.);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    self.tools(ui);
                    ui.add_space(4.);
                    ui.separator();
                    ui.add_space(4.);
                    // What doesn't fit beside the tools is in the menu, which has everything.
                    if ui.available_width() >= 372. {
                        self.quick_options(ui);
                    }
                    self.options_menu(ui);
                });
            },
        );
        if self.kit != before {
            self.kit_changed = true;
        }
        ask
    }

    fn tools(&mut self, ui: &mut egui::Ui) {
        let shape = self.kit.shape;
        for (tool, icon, name) in [
            (Tool::Select, Icon::Lasso, "Select (V)"),
            (Tool::Pen, Icon::Pen, "Pen (P)"),
            (Tool::Highlighter, Icon::Highlight, "Highlighter (H)"),
            (Tool::Eraser, Icon::Eraser, "Eraser (E)"),
            (Tool::Text, Icon::Text, "Text (T)"),
            (Tool::Sticky, Icon::Sticky, "Sticky note (N)"),
            (shape, Icon::Shapes, "Shapes (L, A, R, O)"),
        ] {
            if widgets::toggle_icon(ui, self.kit.tool == tool, icon, name).clicked() {
                // A second click on the tool in hand shows what can be set about it.
                if self.kit.tool == tool {
                    self.options_open = !self.options_open;
                } else {
                    self.pick(tool);
                }
            }
        }
    }

    /// What is changed most often, straight in the strip.
    fn quick_options(&mut self, ui: &mut egui::Ui) {
        let ink = ui.visuals().text_color();
        match self.kit.tool {
            Tool::Select => {
                if self.selected.is_empty() {
                    grab_mode(ui, &mut self.kit);
                    ui.add_space(6.);
                    ui.label(
                        RichText::new("Circle or click what to change")
                            .small()
                            .weak(),
                    );
                } else {
                    self.selection_tools(ui);
                }
            }
            Tool::Pen => {
                pen_colors(ui, &mut self.kit.color);
                ui.add_space(6.);
                let color = self.kit.color.map_or(ink, rgb);
                dots(ui, &mut self.kit.pen, &LINES, color, 1.);
            }
            Tool::Highlighter => {
                fixed_colors(ui, &mut self.kit.marker, &MARKERS);
                ui.add_space(6.);
                let color = rgb(self.kit.marker);
                dots(ui, &mut self.kit.marker_width, &MARKER_LINES, color, 0.42);
            }
            Tool::Eraser => {
                let color = ui.visuals().weak_text_color();
                dots(ui, &mut self.kit.eraser, &ERASERS, color, 0.45);
                ui.add_space(6.);
                widgets::switch(ui, &mut self.kit.whole);
                ui.label("Whole strokes");
            }
            Tool::Text => {
                pen_colors(ui, &mut self.kit.color);
                ui.add_space(6.);
                text_sizes(ui, &mut self.kit.text);
            }
            Tool::Sticky => fixed_colors(ui, &mut self.kit.sticky, &NOTES),
            _ => {
                self.shapes(ui);
                ui.add_space(6.);
                pen_colors(ui, &mut self.kit.color);
            }
        }
        ui.add_space(4.);
    }

    fn shapes(&mut self, ui: &mut egui::Ui) {
        for (tool, name) in SHAPES {
            if shape_button(ui, tool, self.kit.tool == tool, name).clicked() {
                self.pick(tool);
            }
        }
    }

    /// Everything about the tool in hand, in a menu under one button.
    fn options_menu(&mut self, ui: &mut egui::Ui) {
        let button = widgets::toggle_icon(
            ui,
            self.options_open,
            Icon::Settings,
            "Options of this tool",
        );
        let mut open = self.options_open;
        widgets::dropdown(&button, &mut open, |ui| self.options(ui));
        self.options_open = open;
    }

    fn options(&mut self, ui: &mut egui::Ui) {
        ui.set_width(296.);
        ui.spacing_mut().item_spacing = vec2(6., 8.);
        let tool = self.kit.tool;
        match tool {
            Tool::Select => {
                title(ui, "SELECT");
                ui.horizontal(|ui| grab_mode(ui, &mut self.kit));
                ui.horizontal(|ui| {
                    for (grab, name) in [
                        (Grab::Everything, "Everything"),
                        (Grab::Ink, "Ink only"),
                        (Grab::Objects, "Shapes and text"),
                    ] {
                        ui.selectable_value(&mut self.kit.grab, grab, name);
                    }
                });
                if !self.selected.is_empty() {
                    ui.add_space(2.);
                    title(ui, "SELECTED INK");
                    ui.horizontal_wrapped(|ui| self.selection_tools(ui));
                }
            }
            Tool::Pen => {
                title(ui, "PEN");
                ui.horizontal(|ui| pen_colors(ui, &mut self.kit.color));
                width(ui, "Thickness", &mut self.kit.pen, 0.5..=24.);
                option(
                    ui,
                    &mut self.kit.fountain,
                    "Fountain pen",
                    "Fast and light strokes get thinner.",
                );
                option(
                    ui,
                    &mut self.kit.snap,
                    "Hold to straighten",
                    "Rest the pen at the end of a stroke to turn it into a clean line, arrow or shape.",
                );
                option(
                    ui,
                    &mut self.kit.scribble,
                    "Scribble to erase",
                    "A quick zigzag over ink rubs it out.",
                );
            }
            Tool::Highlighter => {
                title(ui, "HIGHLIGHTER");
                ui.horizontal(|ui| fixed_colors(ui, &mut self.kit.marker, &MARKERS));
                width(ui, "Thickness", &mut self.kit.marker_width, 4.0..=60.);
                option(
                    ui,
                    &mut self.kit.snap,
                    "Hold to straighten",
                    "Rest at the end of a stroke to make it straight.",
                );
            }
            Tool::Eraser => {
                title(ui, "ERASER");
                width(ui, "Size", &mut self.kit.eraser, 3.0..=60.);
                option(
                    ui,
                    &mut self.kit.whole,
                    "Whole strokes",
                    "Take a stroke away as soon as you touch it.",
                );
                option(
                    ui,
                    &mut self.kit.back_to_pen,
                    "Back to the pen",
                    "Take up the pen again after rubbing something out.",
                );
                note(ui, "The right mouse button always rubs out.");
            }
            Tool::Text => {
                title(ui, "TEXT");
                ui.horizontal(|ui| pen_colors(ui, &mut self.kit.color));
                width(ui, "Size", &mut self.kit.text, 8.0..=72.);
                note(ui, "Click the page and type. Click text to change it.");
            }
            Tool::Sticky => {
                title(ui, "STICKY NOTE");
                ui.horizontal(|ui| fixed_colors(ui, &mut self.kit.sticky, &NOTES));
                note(ui, "Click the page to stick a note there.");
            }
            _ => {
                title(ui, "SHAPES");
                ui.horizontal(|ui| self.shapes(ui));
                ui.horizontal(|ui| pen_colors(ui, &mut self.kit.color));
                width(ui, "Thickness", &mut self.kit.line, 0.5..=24.);
                ui.horizontal(|ui| {
                    for (dash, name) in [
                        (Dash::Solid, "Solid"),
                        (Dash::Dashed, "Dashed"),
                        (Dash::Dotted, "Dotted"),
                    ] {
                        ui.selectable_value(&mut self.kit.dash, dash, name);
                    }
                });
                option(
                    ui,
                    &mut self.kit.filled,
                    "Filled",
                    "Tint the inside of rectangles and ellipses.",
                );
                note(ui, "Hold Shift for level lines, squares and circles.");
            }
        }
    }

    /// What can be done with the selected marks.
    fn selection_tools(&mut self, ui: &mut egui::Ui) {
        let chosen: Vec<&Arc<Mark>> = self
            .selected
            .iter()
            .filter_map(|index| self.marks().get(*index))
            .collect();
        let locked = chosen.iter().any(|mark| mark.locked);
        // Shown as current only when everything selected has the same colour.
        let same = |same: &dyn Fn(&Mark) -> bool| chosen.iter().all(|mark| same(mark));
        let current = COLORS.map(|(_, color)| {
            same(&|mark| match color {
                Some(color) => !mark.page_ink && mark.color == rgb(color),
                None => mark.page_ink,
            })
        });
        let mut color = None;
        ui.add_enabled_ui(!locked, |ui| {
            for ((name, preset), current) in COLORS.into_iter().zip(current) {
                let fill = preset.map_or(ui.visuals().text_color(), rgb);
                if widgets::swatch(ui, fill, name, current).clicked() {
                    color = Some(preset);
                }
            }
        });
        if let Some(color) = color {
            let ink = ui.visuals().text_color();
            self.change_marks(|mark| {
                mark.color = color.map_or(ink, rgb);
                mark.page_ink = color.is_none();
            });
        }
        ui.add_space(6.);
        if widgets::toggle_icon(ui, false, Icon::Copy, "Duplicate (Ctrl+D)").clicked() {
            self.duplicate();
        }
        if arrow_button(ui, true, "Bring to front").clicked() {
            self.restack(true);
        }
        if arrow_button(ui, false, "Send to back").clicked() {
            self.restack(false);
        }
        if widgets::toggle_icon(
            ui,
            locked,
            Icon::Pin,
            if locked {
                "Unlock"
            } else {
                "Lock, so it can't be moved or rubbed out"
            },
        )
        .clicked()
        {
            self.lock_selected(!locked);
        }
        let bin = ui.add_enabled_ui(!locked, |ui| {
            widgets::toggle_icon(ui, false, Icon::Trash, "Delete (Del)")
        });
        if bin.inner.clicked() {
            self.remove_selected();
        }
    }

    /// Changes every selected mark that isn't locked, as one step to undo.
    fn change_marks(&mut self, change: impl Fn(&mut Mark)) {
        let mut marks = self.marks().to_vec();
        for index in &self.selected {
            if let Some(mark) = marks.get_mut(*index)
                && !mark.locked
            {
                let mut new = (**mark).clone();
                change(&mut new);
                *mark = Arc::new(new);
            }
        }
        self.edit(marks);
    }

    fn lock_selected(&mut self, locked: bool) {
        let mut marks = self.marks().to_vec();
        for index in &self.selected {
            if let Some(mark) = marks.get_mut(*index) {
                let mut new = (**mark).clone();
                new.locked = locked;
                *mark = Arc::new(new);
            }
        }
        self.edit(marks);
    }

    /// Moves the selected marks above or below all others.
    fn restack(&mut self, front: bool) {
        let (mut chosen, mut rest) = (Vec::new(), Vec::new());
        for (index, mark) in self.marks().iter().enumerate() {
            if self.selected.contains(&index) {
                chosen.push(mark.clone());
            } else {
                rest.push(mark.clone());
            }
        }
        let (count, others) = (chosen.len(), rest.len());
        self.selected = if front {
            rest.append(&mut chosen);
            (others..others + count).collect()
        } else {
            chosen.append(&mut rest);
            rest = chosen;
            (0..count).collect()
        };
        self.edit(rest);
    }

    /// Rarely needed actions, and what to do when saving failed.
    fn more(&mut self, ui: &mut egui::Ui, can_read: bool) -> Option<Ask> {
        let mut ask = None;
        let any = self.any(self.current);
        widgets::more_menu(ui, "More drawing actions", |ui| {
            ui.set_min_width(200.);
            let label = if self.visible { "Hide ink" } else { "Show ink" };
            if ui.add_enabled(any, egui::Button::new(label)).clicked() {
                self.visible = !self.visible;
                if !self.visible {
                    ask = Some(Ask::Done);
                }
                ui.close();
            }
            if ui
                .add_enabled(any, egui::Button::new("Select everything"))
                .clicked()
            {
                self.select_all();
                ui.close();
            }
            if ui
                .add_enabled(any, egui::Button::new("Copy all ink"))
                .on_hover_text("Paste it on another note with Ctrl+V")
                .clicked()
            {
                self.copy_all(ui.ctx());
                ui.close();
            }
            let readable = can_read && !self.strokes().is_empty();
            if ui
                .add_enabled(readable, egui::Button::new("Turn ink into text"))
                .on_hover_text("Reads your handwriting, equations included, with offline AI")
                .on_disabled_hover_text(if can_read {
                    "Write something with the pen first"
                } else {
                    "Needs the AI Assistant plugin"
                })
                .clicked()
            {
                ask = Some(Ask::Read);
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(any, egui::Button::new("Clear the page"))
                .on_hover_text("Undo brings everything back")
                .clicked()
            {
                self.selected.clear();
                self.edit(Vec::new());
                ui.close();
            }
        });
        if self
            .layers
            .get(&self.current)
            .is_some_and(|layer| layer.failed)
        {
            let warning = RichText::new("Not saved").color(ui.visuals().error_fg_color);
            ui.menu_button(warning, |ui| {
                ui.set_max_width(270.);
                ui.label("Your ink is still here, but it could not be written to the workspace.");
                if ui.button("Try again").clicked() {
                    if let Some(layer) = self.layers.get_mut(&self.current) {
                        layer.failed = false;
                    }
                    ui.close();
                }
                if ui.button("Copy all ink").clicked() {
                    self.copy_all(ui.ctx());
                    ui.close();
                }
                if ui
                    .button("Go back to the saved ink")
                    .on_hover_text("Drops what you drew since the last save")
                    .clicked()
                {
                    ask = Some(Ask::Reload);
                    ui.close();
                }
            });
        }
        ask
    }

    fn copy_all(&self, ctx: &egui::Context) {
        let marks: Vec<_> = self
            .marks()
            .iter()
            .enumerate()
            .map(|(layer, mark)| mark.to_json(layer))
            .collect();
        ctx.copy_text(json!({ "annotations": marks }).to_string());
    }
}

fn title(ui: &mut egui::Ui, text: &str) {
    theme::tracking(ui, text, 10., 1.);
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
}

/// A switch with a line about what it does.
fn option(ui: &mut egui::Ui, on: &mut bool, name: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - 50.);
            ui.spacing_mut().item_spacing.y = 1.;
            ui.label(name);
            ui.label(RichText::new(hint).small().weak());
        });
        widgets::switch(ui, on);
    });
}

fn width(ui: &mut egui::Ui, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(66., 24.), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(66.);
            ui.label(name);
        });
        ui.spacing_mut().slider_width = 150.;
        widgets::slider(
            ui,
            egui::Slider::new(value, range)
                .logarithmic(true)
                .max_decimals(1),
        );
    });
}

fn grab_mode(ui: &mut egui::Ui, kit: &mut Kit) {
    ui.selectable_value(&mut kit.freehand, true, "Freehand");
    ui.selectable_value(&mut kit.freehand, false, "Box");
}

fn text_sizes(ui: &mut egui::Ui, size: &mut f32) {
    for (points, name) in TEXTS {
        ui.selectable_value(size, points, name)
            .on_hover_text(format!("{points} points"));
    }
}

/// Colours for ink. The first one follows the page, so it stays readable on any paper.
fn pen_colors(ui: &mut egui::Ui, color: &mut Option<[u8; 3]>) {
    let ready = COLORS.iter().any(|(_, preset)| preset == color);
    for (name, preset) in COLORS {
        let fill = preset.map_or(ui.visuals().text_color(), rgb);
        if widgets::swatch(ui, fill, name, *color == preset).clicked() {
            *color = preset;
        }
    }
    let mut own = color.unwrap_or([120, 90, 60]);
    if widgets::own_color(ui, &mut own, !ready).changed() {
        *color = Some(own);
    }
}

fn fixed_colors(ui: &mut egui::Ui, color: &mut [u8; 3], presets: &[(&str, [u8; 3])]) {
    let ready = presets.iter().any(|(_, preset)| preset == color);
    for (name, preset) in presets {
        if widgets::swatch(ui, rgb(*preset), name, color == preset).clicked() {
            *color = *preset;
        }
    }
    let mut own = *color;
    if widgets::own_color(ui, &mut own, !ready).changed() {
        *color = own;
    }
}

/// Ready-made widths as dots of that size.
fn dots(ui: &mut egui::Ui, value: &mut f32, widths: &[f32], color: Color32, scale: f32) {
    for width in widths {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.), egui::Sense::click());
        let on = (*value - width).abs() < 0.05;
        let name = format!("{width} points");
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, ui.is_enabled(), on, &name)
        });
        let visuals = ui.visuals();
        if on || response.hovered() || response.has_focus() {
            let fill = theme::surface(
                visuals.panel_fill,
                visuals.text_color(),
                if on { 0.14 } else { 0.07 },
            );
            ui.painter().rect_filled(rect, 5., fill);
        }
        ui.painter()
            .circle_filled(rect.center(), (width * scale * 0.5 + 1.).min(10.), color);
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(name)
            .clicked()
        {
            *value = *width;
        }
    }
}

/// A toggle button showing the shape it draws.
fn shape_button(ui: &mut egui::Ui, tool: Tool, on: bool, name: &str) -> egui::Response {
    button(ui, on, name, |painter, at, stroke| match tool {
        Tool::Line => {
            painter.line_segment([at(4., 19.), at(20., 5.)], stroke);
        }
        Tool::Arrow => {
            painter.line_segment([at(4., 19.), at(20., 5.)], stroke);
            painter.add(egui::Shape::line(
                vec![at(12., 5.), at(20., 5.), at(20., 13.)],
                stroke,
            ));
        }
        Tool::Rectangle => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(3., 6.), at(21., 18.)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        _ => {
            painter.add(egui::epaint::EllipseShape::stroke(
                at(12., 12.),
                (at(21., 18.5) - at(12., 12.)).abs(),
                stroke,
            ));
        }
    })
}

/// A sheet with an arrow to the top or the bottom of the pile.
fn arrow_button(ui: &mut egui::Ui, up: bool, name: &str) -> egui::Response {
    button(ui, false, name, |painter, at, stroke| {
        let y = |y: f32| if up { y } else { 24. - y };
        painter.line_segment([at(4., y(3.5)), at(20., y(3.5))], stroke);
        painter.line_segment([at(12., y(21.)), at(12., y(8.))], stroke);
        painter.add(egui::Shape::line(
            vec![at(6.5, y(13.5)), at(12., y(8.)), at(17.5, y(13.5))],
            stroke,
        ));
    })
}

/// The look of `widgets::toggle_icon` for a picture of one's own on a 24-point grid.
fn button(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    draw: impl FnOnce(&egui::Painter, &dyn Fn(f32, f32) -> Pos2, Stroke),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), on, name)
    });
    let visuals = ui.visuals();
    let hot = response.hovered() || response.has_focus();
    let (fill, ink) = if on {
        (visuals.text_color(), visuals.panel_fill)
    } else if hot {
        (
            theme::surface(visuals.panel_fill, visuals.text_color(), 0.1),
            visuals.text_color(),
        )
    } else {
        (Color32::TRANSPARENT, visuals.text_color())
    };
    ui.painter().rect_filled(rect, 5., fill);
    let area = rect.shrink(7.);
    let at = |x: f32, y: f32| area.min + vec2(x, y) * area.width() / 24.;
    draw(ui.painter(), &at, Stroke::new(1.5_f32, ink));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(name)
}
