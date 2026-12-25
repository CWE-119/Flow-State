//! Inline editor for CircuiTikZ and TikZ blocks in note preview.
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use flowstate_domain::circuitikz::{
    self, CircuitComponent, CircuitDiagram, CircuitNode, ComponentKind, DiagramKind, DrawCmd,
    FillStyle, MAX_ELEMENTS, NodeKind, StrokeStyle, SvgPalette, TEMPLATES, TextAlign,
    component_primitives, fmt_coord, node_primitives, snap_point,
};
use std::ops::Range;
mod analysis;
mod grid;
#[cfg(test)]
mod tests;
mod toolbar;
mod wiring;
use grid::Grid;
use wiring::{Route, move_all, split_wire};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaletteGroup {
    #[default]
    Passive,
    Sources,
    Logic,
    Nodes,
    Tikz,
    Geometry,
    Network,
}

impl PaletteGroup {
    const ALL: &'static [(Self, &'static str)] = &[
        (Self::Passive, "Passive parts"),
        (Self::Sources, "Power"),
        (Self::Logic, "Logic & active"),
        (Self::Nodes, "Nodes"),
        (Self::Tikz, "TikZ"),
        (Self::Geometry, "Geometry"),
        (Self::Network, "Network"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CircuitTool {
    #[default]
    Select,
    Pan,
    Delete,
    Component(ComponentKind),
    Node(NodeKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Component(usize),
    Node(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Endpoint {
    From,
    To,
}

#[derive(Clone, Debug)]
enum DragState {
    Pan,
    Move {
        selection: Selection,
        start: [f32; 2],
        endpoint: Option<Endpoint>,
        original: CircuitDiagram,
    },
    /// A selection rectangle; `keep` holds what Shift had already selected.
    Marquee {
        start: [f32; 2],
        to: [f32; 2],
        keep: Vec<Selection>,
    },
    PlaceComponent {
        kind: ComponentKind,
        from: [f32; 2],
        to: [f32; 2],
    },
}

pub struct ActiveCircuit {
    pub block_index: usize,
    pub source_range: Range<usize>,
    pub diagram: CircuitDiagram,
    pub latex_buffer: String,
    undo: Vec<String>,
    redo: Vec<String>,
    pub group: PaletteGroup,
    pub tool: CircuitTool,
    pub selection: Option<Selection>,
    /// The rest of a group selection, besides `selection`.
    others: Vec<Selection>,
    show_check: bool,
    analysis: Option<analysis::Analysis>,
    /// Where the pointer last was, so a paste lands there.
    pointer: Option<[f32; 2]>,
    drag: Option<DragState>,
    pending_start: Option<[f32; 2]>,
    pub zoom: f32,
    pub center: [f32; 2],
    needs_fit: bool,
    pub grid_step: f32,
    grid: Grid,
    snap_pins: bool,
    snap_grid: bool,
    show_grid: bool,
    show_details: bool,
    hide_rail: bool,
    last_size: Vec2,
    connected: bool,
    route: Route,
    search: String,
    pub show_latex: bool,
    pub tall: bool,
    pub dirty_since_open: bool,
    focus_label: bool,
}

impl ActiveCircuit {
    fn open(
        block_index: usize,
        source_range: Range<usize>,
        diagram: CircuitDiagram,
        source_text: &str,
    ) -> Self {
        let latex_buffer = if source_text.trim().is_empty() {
            diagram.to_latex()
        } else {
            source_text.to_owned()
        };
        let diagram_kind = diagram.kind;
        let default_group = if diagram.nodes.iter().any(|n| n.kind.is_network()) {
            PaletteGroup::Network
        } else if diagram.nodes.iter().any(|n| n.kind.is_geometry()) {
            PaletteGroup::Geometry
        } else if diagram.nodes.iter().any(|n| n.kind.is_logic_gate()) {
            PaletteGroup::Logic
        } else if diagram.kind == circuitikz::DiagramKind::Tikz {
            PaletteGroup::Tikz
        } else {
            PaletteGroup::Passive
        };
        Self {
            block_index,
            source_range,
            diagram,
            latex_buffer,
            undo: Vec::new(),
            redo: Vec::new(),
            group: default_group,
            tool: CircuitTool::Select,
            selection: None,
            others: Vec::new(),
            show_check: false,
            analysis: None,
            pointer: None,
            drag: None,
            pending_start: None,
            zoom: 48.0,
            center: [0.0, 0.0],
            needs_fit: true,
            grid_step: 0.5,
            grid: Grid::default(),
            snap_pins: true,
            snap_grid: true,
            show_grid: true,
            show_details: false,
            hide_rail: false,
            last_size: Vec2::ZERO,
            connected: true,
            route: if diagram_kind == DiagramKind::Circuitikz {
                Route::Horizontal
            } else {
                Route::Direct
            },
            search: String::new(),
            show_latex: false,
            tall: false,
            dirty_since_open: false,
            focus_label: false,
        }
    }

    fn push_undo(&mut self) {
        if self.undo.len() >= 80 {
            self.undo.remove(0);
        }
        self.undo.push(self.latex_buffer.clone());
        self.redo.clear();
    }

    fn sync_latex_and_emit(&mut self, outcome: &mut CircuitOutcome) {
        let latex = self.diagram.to_latex();
        self.latex_buffer = latex.clone();
        self.dirty_since_open = true;
        outcome.replace_block = Some((self.source_range.clone(), latex));
    }

    fn load_source(&mut self, source: String, outcome: &mut CircuitOutcome) {
        self.pending_start = None;
        self.pick(None);
        self.drag = None;
        let kind = self.diagram.kind;
        self.diagram = CircuitDiagram::parse(kind, &source);
        if kind != self.diagram.kind {
            self.route = if self.diagram.kind == DiagramKind::Tikz {
                Route::Direct
            } else {
                Route::Horizontal
            };
        }
        self.latex_buffer = source;
        self.dirty_since_open = true;
        outcome.replace_block = Some((self.source_range.clone(), self.latex_buffer.clone()));
    }

    fn undo(&mut self, outcome: &mut CircuitOutcome) {
        self.pending_start = None;
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.latex_buffer.clone());
            self.load_source(prev, outcome);
        }
    }

    fn redo(&mut self, outcome: &mut CircuitOutcome) {
        self.pending_start = None;
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.latex_buffer.clone());
            self.load_source(next, outcome);
        }
    }

    fn pick(&mut self, selection: Option<Selection>) {
        self.selection = selection;
        self.others.clear();
    }

    fn pick_all(&mut self, mut all: Vec<Selection>) {
        self.selection = all.pop();
        self.others = all;
    }

    /// Everything selected.
    fn selected(&self) -> Vec<Selection> {
        self.others.iter().copied().chain(self.selection).collect()
    }

    fn is_selected(&self, item: Selection) -> bool {
        self.selection == Some(item) || self.others.contains(&item)
    }

    /// Shift+click adds an item to the group or takes it out again.
    fn toggle_selected(&mut self, item: Selection) {
        let mut all = self.selected();
        if self.is_selected(item) {
            all.retain(|other| *other != item);
        } else {
            all.push(item);
        }
        self.pick_all(all);
    }

    fn every_item(&self) -> Vec<Selection> {
        (0..self.diagram.components.len())
            .map(Selection::Component)
            .chain((0..self.diagram.nodes.len()).map(Selection::Node))
            .collect()
    }

    /// The items inside a selection rectangle.
    fn within(&self, a: [f32; 2], b: [f32; 2]) -> Vec<Selection> {
        let inside = |p: [f32; 2]| (0..2).all(|i| p[i] >= a[i].min(b[i]) && p[i] <= a[i].max(b[i]));
        let mut found = self.every_item();
        found.retain(|item| match *item {
            Selection::Component(i) => {
                let c = &self.diagram.components[i];
                inside(c.from) && inside(c.to)
            }
            Selection::Node(i) => inside(self.diagram.nodes[i].pos),
        });
        found
    }

    /// The selected parts as a diagram of their own.
    fn fragment(&self) -> CircuitDiagram {
        let mut fragment = CircuitDiagram::empty(self.diagram.kind);
        for item in self.selected() {
            match item {
                Selection::Component(i) => {
                    fragment.components.push(self.diagram.components[i].clone())
                }
                Selection::Node(i) => fragment.nodes.push(self.diagram.nodes[i].clone()),
            }
        }
        fragment
    }

    /// Adds copies of a fragment's parts, moved by `delta`, and selects them.
    fn insert_fragment(
        &mut self,
        fragment: CircuitDiagram,
        delta: [f32; 2],
        outcome: &mut CircuitOutcome,
    ) {
        let shift = |p: [f32; 2]| [p[0] + delta[0], p[1] + delta[1]];
        let mut next = self.diagram.clone();
        let mut added = Vec::new();
        for mut c in fragment.components {
            c.from = shift(c.from);
            c.to = shift(c.to);
            added.push(Selection::Component(next.components.len()));
            next.components.push(c);
        }
        for mut n in fragment.nodes {
            // Two symbols can't share a TikZ name.
            n.name.clear();
            n.pos = shift(n.pos);
            added.push(Selection::Node(next.nodes.len()));
            next.nodes.push(n);
        }
        if self.commit_diagram(next, outcome) {
            self.pick_all(added);
            self.validate_selection();
            self.tool = CircuitTool::Select;
            self.pending_start = None;
        }
    }

    fn duplicate(&mut self, outcome: &mut CircuitOutcome) {
        if self.selection.is_some() {
            let fragment = self.fragment();
            self.insert_fragment(fragment, [self.grid_step, -self.grid_step], outcome);
        }
    }

    /// Pastes TikZ parts under the pointer, or a step away from where they were copied.
    fn paste(&mut self, text: &str, outcome: &mut CircuitOutcome) {
        let fragment = CircuitDiagram::parse(self.diagram.kind, text);
        if fragment.element_count() == 0 || text.len() > circuitikz::MAX_DIAGRAM_BYTES {
            outcome.status = Some(("The clipboard has no circuit parts to paste".into(), true));
            return;
        }
        if !fragment.raw_lines.is_empty() {
            outcome.status = Some((
                "Some pasted commands can't be drawn and were left out".into(),
                false,
            ));
        }
        let (min, max) = fragment.bounds();
        let delta = match self.pointer {
            Some(at) => self.grid.snap(
                [
                    at[0] - (min[0] + max[0]) / 2.,
                    at[1] - (min[1] + max[1]) / 2.,
                ],
                self.grid_step,
            ),
            None => [self.grid_step, -self.grid_step],
        };
        self.insert_fragment(fragment, delta, outcome);
    }

    fn transform(&mut self, delta: [f32; 2], rotate: bool, outcome: &mut CircuitOutcome) {
        let selected = self.selected();
        if !selected.is_empty() {
            let next = move_all(&self.diagram, &selected, delta, rotate, self.connected);
            self.commit_diagram(next, outcome);
        }
    }

    fn validate_selection(&mut self) {
        let (components, nodes) = (self.diagram.components.len(), self.diagram.nodes.len());
        let exists = |item: &Selection| match *item {
            Selection::Component(i) => i < components,
            Selection::Node(i) => i < nodes,
        };
        self.others.retain(exists);
        self.selection = self.selection.filter(exists).or_else(|| self.others.pop());
    }

    fn fit_view(&mut self, rect: Rect) {
        let (min, max) = self.diagram.bounds();
        self.center = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
        let world_w = (max[0] - min[0]).max(4.0);
        let world_h = (max[1] - min[1]).max(2.5);
        let avail_w = (rect.width() - 56.0).max(120.0);
        let avail_h = (rect.height() - 48.0).max(100.0);
        self.zoom = (avail_w / world_w).min(avail_h / world_h).clamp(0.1, 100.0);
        self.needs_fit = false;
    }

    fn world_to_screen(&self, rect: Rect, pt: [f32; 2]) -> Pos2 {
        Pos2::new(
            rect.center().x + (pt[0] - self.center[0]) * self.zoom,
            rect.center().y - (pt[1] - self.center[1]) * self.zoom,
        )
    }

    fn screen_to_world(&self, rect: Rect, pos: Pos2) -> [f32; 2] {
        [
            (pos.x - rect.center().x) / self.zoom + self.center[0],
            -(pos.y - rect.center().y) / self.zoom + self.center[1],
        ]
    }
}

#[derive(Default)]
pub struct InlineCircuitState {
    pub active: Option<ActiveCircuit>,
}

impl InlineCircuitState {
    pub fn reset_note(&mut self) {
        self.active = None;
    }

    pub fn is_open(&self) -> bool {
        self.active.is_some()
    }

    pub fn open_preview_block(
        &mut self,
        block_index: usize,
        source_range: Range<usize>,
        diagram: CircuitDiagram,
        source_text: &str,
    ) {
        self.active = Some(ActiveCircuit::open(
            block_index,
            source_range,
            diagram,
            source_text,
        ));
    }

    /// Escape cancels active drag/placement first, then switches to Select, then closes canvas.
    pub fn handle_escape(&mut self) -> bool {
        let Some(active) = &mut self.active else {
            return false;
        };
        let pending = active.pending_start.take().is_some();
        if let Some(drag) = active.drag.take() {
            match drag {
                DragState::Move { original, .. } => active.diagram = original,
                DragState::Marquee { keep, .. } => active.pick_all(keep),
                _ => {}
            }
            return false;
        }
        if pending {
            return false;
        }
        if active.tool != CircuitTool::Select {
            active.tool = CircuitTool::Select;
            return false;
        }
        if !active.others.is_empty() {
            active.pick(None);
            return false;
        }
        let dirty = active.dirty_since_open;
        self.active = None;
        dirty
    }
}

#[derive(Default)]
pub struct CircuitOutcome {
    pub open_block: Option<(usize, DiagramKind, String)>,
    pub replace_block: Option<(Range<usize>, String)>,
    pub status: Option<(String, bool)>,
    pub closed_dirty: bool,
    pub pdf_export: Option<(egui::Context, crate::export::PdfSource, std::path::PathBuf)>,
}

pub struct InlineHost<'a> {
    pub state: &'a mut InlineCircuitState,
    pub annotations_editing: bool,
    pub outcome: CircuitOutcome,
}

impl<'a> InlineHost<'a> {
    pub fn new(state: &'a mut InlineCircuitState, annotations_editing: bool) -> Self {
        Self {
            state,
            annotations_editing,
            outcome: CircuitOutcome::default(),
        }
    }

    pub fn is_active_block(&self, block_index: usize) -> bool {
        self.state
            .active
            .as_ref()
            .is_some_and(|active| active.block_index == block_index)
    }
}

/// Convert an `egui::Color32` to `#rrggbb` hex for SVG exports.
pub fn color_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// Build an `SvgPalette` directly from the active Flow State theme visuals.
pub fn svg_palette_from_visuals(visuals: &egui::Visuals) -> SvgPalette {
    SvgPalette {
        bg: color_hex(visuals.panel_fill),
        surface: color_hex(visuals.faint_bg_color),
        ink: color_hex(visuals.text_color()),
        muted: color_hex(visuals.weak_text_color()),
        accent: color_hex(visuals.hyperlink_color),
        grid: color_hex(visuals.widgets.noninteractive.bg_stroke.color),
        show_grid: false,
    }
}

// ---------------------------------------------------------------------------
// Sleek Interactive Inline CAD / Schematic Editor
// ---------------------------------------------------------------------------

fn import_source(path: &std::path::Path) -> anyhow::Result<String> {
    use std::io::Read;
    let mut source = String::new();
    std::fs::File::open(path)?
        .take(circuitikz::MAX_DIAGRAM_BYTES as u64 + 1)
        .read_to_string(&mut source)?;
    anyhow::ensure!(
        source.len() <= circuitikz::MAX_DIAGRAM_BYTES,
        "Diagram exceeds 64 KiB"
    );
    anyhow::ensure!(
        !source.lines().any(
            |line| line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~")
        ),
        "Import diagram source without Markdown fences"
    );
    anyhow::ensure!(
        CircuitDiagram::parse(DiagramKind::Circuitikz, &source).element_count() > 0,
        "No supported diagram elements found"
    );
    Ok(source)
}

fn template_menu(ui: &mut egui::Ui, active: &mut ActiveCircuit, outcome: &mut CircuitOutcome) {
    ui.menu_button(RichText::new("Templates").small(), |ui| {
        for (kind, label) in [
            (DiagramKind::Circuitikz, "Electrical"),
            (DiagramKind::Tikz, "Diagrams and science"),
        ] {
            ui.menu_button(label, |ui| {
                for template in TEMPLATES.iter().filter(|t| t.kind == kind) {
                    if ui.button(template.name).clicked() {
                        active.push_undo();
                        active.load_source(template.source.to_owned(), outcome);
                        active.route = if template.kind == DiagramKind::Tikz {
                            Route::Direct
                        } else {
                            Route::Horizontal
                        };
                        active.needs_fit = true;
                        ui.close();
                    }
                }
            });
        }
        ui.separator();
        if ui
            .button("Import .tex or .tikz…")
            .on_hover_text("Replace this diagram. Undo restores the original.")
            .clicked()
        {
            ui.close();
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("LaTeX / TikZ", &["tex", "tikz", "circuitikz"])
                .pick_file()
            {
                match import_source(&path) {
                    Ok(source) => {
                        active.push_undo();
                        active.load_source(source, outcome);
                        active.needs_fit = true;
                        active.show_latex = true;
                    }
                    Err(e) => outcome.status = Some((e.to_string(), true)),
                }
            }
        }
        if ui.button("Clear canvas").clicked() {
            active.push_undo();
            active.diagram = CircuitDiagram::empty(active.diagram.kind);
            active.pending_start = None;
            active.selection = None;
            active.sync_latex_and_emit(outcome);
            ui.close();
        }
    });
}

fn export_menu(ui: &mut egui::Ui, active: &ActiveCircuit, outcome: &mut CircuitOutcome) {
    let palette_for_export = svg_palette_from_visuals(ui.visuals());
    ui.menu_button(RichText::new("Export").small(), |ui| {
        if ui.button("Copy LaTeX").clicked() {
            ui.ctx().copy_text(active.latex_buffer.clone());
            outcome.status = Some(("CircuiTikZ LaTeX copied".into(), false));
            ui.close();
        }
        if active.can_check()
            && ui
                .button("Copy SPICE netlist")
                .on_hover_text("For ngspice, LTspice or KiCad")
                .clicked()
        {
            ui.ctx()
                .copy_text(flowstate_domain::circuit_check::spice_netlist(
                    &active.diagram,
                ));
            outcome.status = Some(("SPICE netlist copied".into(), false));
            ui.close();
        }
        if ui.button("Copy image").clicked() {
            match active
                .diagram
                .to_svg_with_palette(&palette_for_export)
                .and_then(|svg| crate::graphics::svg_clipboard_image(&svg))
            {
                Ok(image) => {
                    ui.ctx().copy_image(image);
                    outcome.status = Some(("Diagram copied".into(), false));
                }
                Err(e) => outcome.status = Some((e.to_string(), true)),
            }
            ui.close();
        }
        ui.separator();
        let svg_pdf = crate::export::has_svg_converter();
        if ui
            .add_enabled(
                svg_pdf || crate::export::engine().is_some(),
                egui::Button::new("Export PDF…"),
            )
            .on_disabled_hover_text("Install rsvg-convert, Tectonic or TeX Live for PDF export")
            .on_hover_text(if svg_pdf {
                "Export a vector PDF of this canvas using rsvg-convert"
            } else {
                "Typeset trusted LaTeX with the local TeX engine"
            })
            .clicked()
        {
            ui.close();
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("diagram.pdf")
                .save_file()
            {
                use crate::export::PdfSource;
                let source = if svg_pdf {
                    active
                        .diagram
                        .to_svg_with_palette(&palette_for_export)
                        .map(PdfSource::DiagramSvg)
                } else {
                    Ok(PdfSource::Latex(active.diagram.to_standalone_tex()))
                };
                match source {
                    Ok(source) => outcome.pdf_export = Some((ui.ctx().clone(), source, path)),
                    Err(e) => outcome.status = Some((e.to_string(), true)),
                }
            }
        }
        if ui.button("Export SVG…").clicked() {
            ui.close();
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("diagram.svg")
                .save_file()
            {
                match active
                    .diagram
                    .to_svg_with_palette(&palette_for_export)
                    .and_then(|svg| flowstate_storage::write_new_file(&path, svg.as_bytes()))
                {
                    Ok(()) => outcome.status = Some(("Diagram SVG exported".into(), false)),
                    Err(e) => outcome.status = Some((e.to_string(), true)),
                }
            }
        }
        if ui.button("Export PNG…").clicked() {
            ui.close();
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("diagram.png")
                .save_file()
            {
                match active
                    .diagram
                    .to_svg_with_palette(&palette_for_export)
                    .and_then(|svg| crate::graphics::svg_png(&svg))
                    .and_then(|png| flowstate_storage::write_new_file(&path, &png))
                {
                    Ok(()) => outcome.status = Some(("Diagram PNG exported".into(), false)),
                    Err(e) => outcome.status = Some((e.to_string(), true)),
                }
            }
        }
        if ui.button("Export .tex…").clicked() {
            ui.close();
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("diagram.tex")
                .save_file()
            {
                let tex = active.diagram.to_standalone_tex();
                match flowstate_storage::write_new_file(&path, tex.as_bytes()) {
                    Ok(()) => outcome.status = Some(("LaTeX file exported".into(), false)),
                    Err(e) => outcome.status = Some((e.to_string(), true)),
                }
            }
        }
    });
}

fn header(
    ui: &mut egui::Ui,
    active: &mut ActiveCircuit,
    outcome: &mut CircuitOutcome,
    custom: usize,
) -> bool {
    let width = ui.available_width();
    let mut close = false;
    ui.horizontal_wrapped(|ui| {
        if width >= 440. {
            crate::widgets::inline_icon(
                ui,
                crate::widgets::Icon::Graph,
                selection_color(ui.visuals()),
            );
            ui.label(RichText::new(active.diagram.kind.display_name()).strong());
        }
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
            |ui| {
                let ink = ui.visuals().text_color();
                let paper = ui.visuals().panel_fill;
                let done = egui::Button::new(RichText::new("Done").small().strong().color(paper))
                    .fill(ink)
                    .corner_radius(6);
                close = ui.add(done).on_hover_text("Close canvas  ·  Esc").clicked();
                ui.add_space(4.);
                let source = if custom > 0 {
                    format!("LaTeX · {custom}")
                } else {
                    "LaTeX".to_owned()
                };
                let tip = if custom > 0 {
                    "Some commands only appear in LaTeX. Images show the canvas."
                } else {
                    "Edit LaTeX source"
                };
                ui.toggle_value(&mut active.show_latex, RichText::new(source).small())
                    .on_hover_text(tip);
                export_menu(ui, active, outcome);
                template_menu(ui, active, outcome);
            },
        );
    });
    close
}

pub fn show_inline_editor(
    ui: &mut egui::Ui,
    state: &mut InlineCircuitState,
    outcome: &mut CircuitOutcome,
) {
    let border_subtle = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let mut close_canvas = false;

    let Some(active) = &mut state.active else {
        return;
    };

    if active.latex_buffer.len() > circuitikz::MAX_DIAGRAM_BYTES {
        ui.horizontal_wrapped(|ui| {
            ui.label("This diagram exceeds 64 KiB. Edit its source in the note.");
            if ui.button("Close").clicked() {
                state.active = None;
            }
        });
        return;
    }
    if active.drag.is_none()
        && !ui.ctx().wants_keyboard_input()
        && !egui::Popup::is_any_open(ui.ctx())
    {
        handle_canvas_shortcuts(ui.ctx(), active, outcome);
    }

    egui::Frame::new()
        .inner_margin(10)
        .fill(ui.visuals().panel_fill)
        .stroke(Stroke::new(1.0_f32, border_subtle))
        .corner_radius(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            let total_w = ui.available_width();
            let show_side_rail = total_w >= 555. && !active.hide_rail;
            let custom = active
                .diagram
                .raw_lines
                .iter()
                .filter(|s| !s.trim_start().starts_with('%'))
                .count();
            ui.spacing_mut().item_spacing = Vec2::new(5., 5.);
            ui.spacing_mut().button_padding = Vec2::new(8., 4.);
            ui.spacing_mut().interact_size.y = 27.;
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
            close_canvas = header(ui, active, outcome, custom);
            ui.separator();
            toolbar::tools(ui, active, outcome, show_side_rail);
            ui.add_space(2.);
            active.refresh_analysis();
            let canvas_height = if active.tall {
                552.
            } else if show_side_rail {
                390.
            } else {
                350.
            };
            let rail_w = if total_w >= 750. { 156. } else { 136. };
            let mut cursor_world: Option<[f32; 2]> = None;

            if show_side_rail {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    // Left visual component rail
                    ui.allocate_ui_with_layout(
                        Vec2::new(rail_w, canvas_height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            show_symbols(ui, active, rail_w, canvas_height, false);
                        },
                    );
                    // Right interactive CAD viewport
                    let vp_w = (ui.available_width()).max(220.0);
                    cursor_world =
                        show_cad_viewport(ui, active, outcome, Vec2::new(vp_w, canvas_height));
                });
            } else {
                cursor_world = show_cad_viewport(
                    ui,
                    active,
                    outcome,
                    Vec2::new(total_w.max(200.0), canvas_height),
                );
            }

            toolbar::status(ui, active, cursor_world);
            show_selection_inspector(ui, active, outcome);
            analysis::panel(ui, active);

            // 4) Optional Bidirectional Live LaTeX Drawer
            if active.show_latex {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("LaTeX source").small().strong());
                    if custom > 0 {
                        ui.label(
                            RichText::new(format!("({} custom line(s) preserved)", custom))
                                .small()
                                .weak(),
                        );
                    }
                });
                ui.add_space(2.0);
                let mut source = active.latex_buffer.clone();
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut source)
                        .id_salt(("circuit-inline-latex", active.block_index))
                        .font(egui::FontId::monospace(13.0))
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(6),
                );
                if edit.changed() {
                    if source.len() <= circuitikz::MAX_DIAGRAM_BYTES {
                        active.push_undo();
                        active.load_source(source, outcome);
                    } else {
                        outcome.status = Some(("Diagram source exceeds 64 KiB".into(), true));
                    }
                }
            }
        });

    if close_canvas
        && let Some(closed) = state.active.take()
        && closed.dirty_since_open
    {
        outcome.closed_dirty = true;
    }
}

fn group_tools(group: PaletteGroup) -> Vec<(CircuitTool, &'static str)> {
    match group {
        PaletteGroup::Passive => vec![
            (CircuitTool::Component(ComponentKind::Resistor), "Resistor"),
            (
                CircuitTool::Component(ComponentKind::VariableResistor),
                "Variable R",
            ),
            (
                CircuitTool::Component(ComponentKind::Capacitor),
                "Capacitor",
            ),
            (
                CircuitTool::Component(ComponentKind::Electrolytic),
                "Polar cap",
            ),
            (CircuitTool::Component(ComponentKind::Inductor), "Inductor"),
            (CircuitTool::Component(ComponentKind::Diode), "Diode"),
            (CircuitTool::Component(ComponentKind::Zener), "Zener"),
            (CircuitTool::Component(ComponentKind::Led), "LED"),
            (CircuitTool::Component(ComponentKind::Switch), "Switch"),
            (CircuitTool::Component(ComponentKind::Lamp), "Lamp"),
            (CircuitTool::Component(ComponentKind::Fuse), "Fuse"),
        ],
        PaletteGroup::Sources => vec![
            (
                CircuitTool::Component(ComponentKind::VoltageSource),
                "Voltage",
            ),
            (
                CircuitTool::Component(ComponentKind::SinusoidalSource),
                "AC Sine",
            ),
            (
                CircuitTool::Component(ComponentKind::CurrentSource),
                "Current",
            ),
            (CircuitTool::Component(ComponentKind::Battery), "Battery"),
            (
                CircuitTool::Component(ComponentKind::ControlledVoltage),
                "Controlled V",
            ),
            (
                CircuitTool::Component(ComponentKind::ControlledCurrent),
                "Controlled I",
            ),
            (CircuitTool::Component(ComponentKind::Ammeter), "Ammeter"),
            (
                CircuitTool::Component(ComponentKind::Voltmeter),
                "Voltmeter",
            ),
        ],
        PaletteGroup::Logic => vec![
            (CircuitTool::Node(NodeKind::AndGate), "AND"),
            (CircuitTool::Node(NodeKind::OrGate), "OR"),
            (CircuitTool::Node(NodeKind::NotGate), "NOT"),
            (CircuitTool::Node(NodeKind::NandGate), "NAND"),
            (CircuitTool::Node(NodeKind::NorGate), "NOR"),
            (CircuitTool::Node(NodeKind::XorGate), "XOR"),
            (CircuitTool::Node(NodeKind::XnorGate), "XNOR"),
            (CircuitTool::Node(NodeKind::BufferGate), "Buffer"),
            (CircuitTool::Node(NodeKind::OpAmp), "Op-Amp"),
            (CircuitTool::Node(NodeKind::Npn), "NPN BJT"),
            (CircuitTool::Node(NodeKind::Pnp), "PNP BJT"),
            (CircuitTool::Node(NodeKind::Nmos), "NMOS"),
            (CircuitTool::Node(NodeKind::Pmos), "PMOS"),
        ],
        PaletteGroup::Nodes => vec![
            (CircuitTool::Node(NodeKind::Ground), "Ground"),
            (CircuitTool::Node(NodeKind::Vcc), "VCC"),
            (CircuitTool::Node(NodeKind::Junction), "Junction"),
            (CircuitTool::Node(NodeKind::Text), "Label"),
        ],
        PaletteGroup::Tikz => vec![
            (CircuitTool::Component(ComponentKind::Arrow), "Arrow"),
            (
                CircuitTool::Component(ComponentKind::BidirectionalArrow),
                "Bi-Arrow",
            ),
            (CircuitTool::Component(ComponentKind::DashedLine), "Dashed"),
            (CircuitTool::Node(NodeKind::Box), "Box"),
            (CircuitTool::Node(NodeKind::Circle), "Circle"),
            (CircuitTool::Node(NodeKind::Text), "Label"),
        ],
        PaletteGroup::Geometry => vec![
            (CircuitTool::Component(ComponentKind::Arrow), "Vector"),
            (
                CircuitTool::Component(ComponentKind::DashedLine),
                "Aux Line",
            ),
            (
                CircuitTool::Component(ComponentKind::DashedArrow),
                "Dash Vec",
            ),
            (
                CircuitTool::Component(ComponentKind::DimensionLine),
                "Dimension",
            ),
            (CircuitTool::Node(NodeKind::Triangle), "Triangle"),
            (CircuitTool::Node(NodeKind::RightAngle), "Right ∠"),
            (CircuitTool::Node(NodeKind::AngleArc), "Angle θ"),
            (CircuitTool::Node(NodeKind::PointMarker), "Point"),
            (CircuitTool::Node(NodeKind::Circle), "Circle"),
            (CircuitTool::Node(NodeKind::Box), "Rect"),
        ],
        PaletteGroup::Network => vec![
            (CircuitTool::Node(NodeKind::ClientHost), "Client"),
            (CircuitTool::Node(NodeKind::Router), "Router"),
            (CircuitTool::Node(NodeKind::Switch), "Switch"),
            (CircuitTool::Node(NodeKind::Server), "Server"),
            (CircuitTool::Node(NodeKind::Database), "Database"),
            (CircuitTool::Node(NodeKind::Cloud), "Cloud"),
            (CircuitTool::Component(ComponentKind::Arrow), "Link →"),
            (
                CircuitTool::Component(ComponentKind::BidirectionalArrow),
                "Duplex ↔",
            ),
            (
                CircuitTool::Component(ComponentKind::DashedArrow),
                "Async ⇢",
            ),
        ],
    }
}

fn show_symbols(
    ui: &mut egui::Ui,
    active: &mut ActiveCircuit,
    width: f32,
    max_h: f32,
    popup: bool,
) {
    ui.set_width(width);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(6, 3))
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(6)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                crate::widgets::inline_icon(
                    ui,
                    crate::widgets::Icon::Search,
                    ui.visuals().weak_text_color(),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut active.search)
                        .frame(false)
                        .font(egui::TextStyle::Small)
                        .desired_width(width - 42.)
                        .hint_text("Find symbol"),
                );
            });
        });
    if active.search.is_empty() {
        let selected = PaletteGroup::ALL
            .iter()
            .find(|g| g.0 == active.group)
            .unwrap()
            .1;
        egui::ComboBox::from_id_salt(("circuit-groups", active.block_index))
            .width(width - 4.)
            .selected_text(RichText::new(selected).small().strong())
            .show_ui(ui, |ui| {
                for &(group, name) in PaletteGroup::ALL {
                    ui.selectable_value(&mut active.group, group, name);
                }
            });
    }
    ui.add_space(4.);
    // Scrollable visual symbol list (each button paints a real mini schematic preview!)
    let list_h = ui.available_height().clamp(100., max_h);
    egui::ScrollArea::vertical()
        .id_salt(("circuit-symbol-rail", active.block_index))
        .max_height(list_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.;
            let tools = if active.search.is_empty() {
                group_tools(active.group)
            } else {
                let query = active.search.to_lowercase();
                PaletteGroup::ALL
                    .iter()
                    .flat_map(|(g, _)| group_tools(*g))
                    .filter(|(_, name)| name.to_lowercase().contains(&query))
                    .collect()
            };
            if tools.is_empty() {
                ui.weak("No matching symbols");
            }
            for (tool, label) in tools {
                if symbol_tool_button(ui, width - 6.0, tool, label, active.tool == tool) {
                    active.tool = tool;
                    active.pending_start = None;
                    active.search.clear();
                    if popup {
                        ui.close();
                    }
                }
            }
        });
}

fn symbol_tool_button(
    ui: &mut egui::Ui,
    width: f32,
    tool: CircuitTool,
    label: &str,
    selected: bool,
) -> bool {
    let height = 29.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
    let visuals = ui.visuals();
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, label)
    });
    let painter = ui.painter();
    if selected || response.hovered() || response.has_focus() {
        let color = if selected {
            selection_color(visuals)
        } else {
            visuals.text_color()
        };
        painter.rect_filled(
            rect,
            5.,
            crate::theme::surface(
                visuals.panel_fill,
                color,
                if selected { 0.13 } else { 0.06 },
            ),
        );
    }

    // Draw miniature schematic symbol in the left 44x24 preview box
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.min.x + 3.0, rect.min.y + 2.0),
        Vec2::new(36.0, height - 4.0),
    );
    let mut cmds = Vec::new();
    match tool {
        CircuitTool::Component(kind) => {
            let mut sample = CircuitComponent::new(kind, [-1.1, 0.0], [1.1, 0.0]);
            sample.label.clear();
            component_primitives(&sample, &mut cmds);
        }
        CircuitTool::Node(kind) => {
            let mut sample = CircuitNode::new(kind, [0.0, 0.0]);
            sample.label = match kind {
                NodeKind::Text => "Aa".into(),
                NodeKind::Box | NodeKind::Circle => String::new(),
                _ => String::new(),
            };
            node_primitives(&sample, &mut cmds);
        }
        _ => {}
    }
    let scale = match tool {
        CircuitTool::Node(NodeKind::Box | NodeKind::OpAmp) => 11.0,
        CircuitTool::Node(k) if k.is_logic_gate() => 14.0,
        CircuitTool::Node(NodeKind::Npn | NodeKind::Pnp | NodeKind::Nmos | NodeKind::Pmos) => 12.0,
        CircuitTool::Node(NodeKind::Ground | NodeKind::Vcc) => 18.0,
        _ => 15.0,
    };
    let icon_painter = ui.painter_at(icon_rect);
    let to_icon = |pt: [f32; 2]| -> Pos2 {
        Pos2::new(
            icon_rect.center().x + pt[0] * scale,
            icon_rect.center().y - pt[1] * scale,
        )
    };
    paint_primitives(&icon_painter, to_icon, scale, &cmds, visuals, selected);

    painter.text(
        Pos2::new(icon_rect.max.x + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        if selected {
            selection_color(visuals)
        } else {
            visuals.text_color()
        },
    );

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

fn selection_color(visuals: &egui::Visuals) -> Color32 {
    let accent = visuals.hyperlink_color;
    if accent != visuals.text_color() {
        accent
    } else if visuals.dark_mode {
        Color32::from_rgb(113, 194, 255)
    } else {
        Color32::from_rgb(20, 99, 181)
    }
}

// At overview scale omit redundant captions attached directly to gate pins.
// Input names and net names elsewhere in the drawing remain visible.
fn compact_caption(diagram: &CircuitDiagram, node: &CircuitNode) -> bool {
    if !node.is_caption() {
        return false;
    }
    let text = circuitikz::display_label(&node.label);
    let pin = matches!(
        text.to_ascii_lowercase().as_str(),
        "a" | "b" | "in" | "out" | "in 1" | "in 2"
    );
    diagram
        .nodes
        .iter()
        .filter(|n| n.kind.is_logic_gate())
        .any(|gate| {
            (node.pos == gate.pos && text.eq_ignore_ascii_case(gate.kind.label()))
                || (pin && gate.pin_points().contains(&node.pos))
        })
}

fn show_cad_viewport(
    ui: &mut egui::Ui,
    active: &mut ActiveCircuit,
    outcome: &mut CircuitOutcome,
    size: Vec2,
) -> Option<[f32; 2]> {
    let accent = selection_color(ui.visuals());
    let bg = crate::theme::surface(ui.visuals().panel_fill, ui.visuals().text_color(), 0.018);
    let border_subtle = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());

    if active.last_size != size {
        active.needs_fit = true;
        active.last_size = size;
    }
    if active.needs_fit {
        active.fit_view(rect);
    }

    if response.hovered() {
        let factor = ui.input(|i| i.zoom_delta());
        if factor != 1. {
            let pointer = ui.ctx().pointer_hover_pos().unwrap_or(rect.center());
            let before = active.screen_to_world(rect, pointer);
            active.zoom = (active.zoom * factor).clamp(0.1, 240.);
            let after = active.screen_to_world(rect, pointer);
            active.center[0] += before[0] - after[0];
            active.center[1] += before[1] - after[1];
        }
    }
    handle_pointer_interactions(ui, rect, &response, active, outcome);
    active.pointer = response
        .hover_pos()
        .map(|pos| active.screen_to_world(rect, pos));
    let cursor_world = response.hover_pos().map(|pos| {
        active.target(
            active.screen_to_world(rect, pos),
            active.pending_start,
            None,
        )
    });

    // Paint viewport on the app's own background color (matches theme seamlessly!).
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, bg);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0_f32, border_subtle),
        egui::StrokeKind::Inside,
    );

    if active.show_grid {
        active.grid.paint(&painter, rect, active, ui.visuals());
    }

    let to_screen = |pt: [f32; 2]| active.world_to_screen(rect, pt);

    // Components
    for (index, comp) in active.diagram.components.iter().enumerate() {
        let selected = active.is_selected(Selection::Component(index));
        let mut cmds = Vec::new();
        component_primitives(comp, &mut cmds);
        paint_primitives(
            &painter,
            to_screen,
            active.zoom,
            &cmds,
            ui.visuals(),
            selected,
        );
        if selected {
            for end in [comp.from, comp.to] {
                let p = to_screen(end);
                painter.circle_filled(p, 5.5, accent);
                painter.circle_stroke(p, 5.5, Stroke::new(1.5_f32, bg));
            }
        }
    }

    // Nodes
    for (index, node) in active.diagram.nodes.iter().enumerate() {
        let selected = active.is_selected(Selection::Node(index));
        let mut cmds = Vec::new();
        if !selected
            && !active.show_details
            && active.zoom < 59.
            && compact_caption(&active.diagram, node)
        {
            continue;
        }
        active.diagram.draw_node(node, &mut cmds);
        paint_primitives(
            &painter,
            to_screen,
            active.zoom,
            &cmds,
            ui.visuals(),
            selected,
        );
        if selected {
            let p = to_screen(node.pos);
            painter.circle_stroke(p, 16.0, Stroke::new(1.4_f32, accent));
            painter.circle_filled(p, 4.0, accent);
        }
    }

    if active.snap_pins && matches!(active.tool, CircuitTool::Component(_)) {
        for node in &active.diagram.nodes {
            if node.kind == NodeKind::Text {
                continue;
            }
            for pin in node.pin_points() {
                painter.circle_filled(to_screen(pin), 3.5, bg);
                painter.circle_stroke(to_screen(pin), 3.5, Stroke::new(1.3_f32, accent));
            }
        }
        for comp in &active.diagram.components {
            for pin in [comp.from, comp.to] {
                painter.circle_filled(to_screen(pin), 2.5, accent);
            }
        }
    }
    let preview = |kind, from, to| {
        let mut cmds = Vec::new();
        for comp in active.route.segments(kind, from, to) {
            component_primitives(&comp, &mut cmds);
        }
        paint_primitives(&painter, to_screen, active.zoom, &cmds, ui.visuals(), true);
        painter.circle_filled(to_screen(from), 4., accent);
        painter.circle_stroke(to_screen(to), 6., Stroke::new(2.0_f32, accent));
    };
    match (
        &active.drag,
        active.tool,
        active.pending_start,
        cursor_world,
    ) {
        (Some(DragState::PlaceComponent { kind, from, to }), _, _, _) => preview(*kind, *from, *to),
        (None, CircuitTool::Component(kind), Some(from), Some(to)) => preview(kind, from, to),
        (None, CircuitTool::Component(_), None, Some(pt)) => {
            painter.circle_stroke(to_screen(pt), 5.0, Stroke::new(1.5_f32, accent));
        }
        (None, CircuitTool::Node(kind), _, Some(pt)) => {
            let preview = CircuitNode::new(kind, pt);
            let mut cmds = Vec::new();
            node_primitives(&preview, &mut cmds);
            paint_primitives(&painter, to_screen, active.zoom, &cmds, ui.visuals(), true);
        }
        _ => {}
    }

    analysis::overlay(ui, &painter, active, to_screen);
    if let Some(DragState::Marquee { start, to, .. }) = &active.drag {
        painter.rect(
            Rect::from_two_pos(to_screen(*start), to_screen(*to)),
            2.,
            accent.gamma_multiply(0.1),
            Stroke::new(1.0_f32, accent),
            egui::StrokeKind::Inside,
        );
    }

    if response.hovered() {
        let icon = match active.tool {
            CircuitTool::Pan => egui::CursorIcon::Grab,
            CircuitTool::Select => egui::CursorIcon::Default,
            CircuitTool::Delete => egui::CursorIcon::PointingHand,
            CircuitTool::Component(_) | CircuitTool::Node(_) => egui::CursorIcon::Crosshair,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    cursor_world
}

fn show_selection_inspector(
    ui: &mut egui::Ui,
    active: &mut ActiveCircuit,
    outcome: &mut CircuitOutcome,
) {
    let Some(selection) = active.selection else {
        return;
    };
    if !active.others.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{} selected", active.others.len() + 1))
                    .small()
                    .strong(),
            );
            if ui.button("Rotate").on_hover_text("R").clicked() {
                active.transform([0., 0.], true, outcome);
            }
            if ui.button("Duplicate").on_hover_text("Ctrl/Cmd+D").clicked() {
                active.duplicate(outcome);
            }
            if ui.button("Copy").on_hover_text("Ctrl/Cmd+C").clicked() {
                ui.ctx().copy_text(active.fragment().to_latex());
            }
            if ui.button("Delete").on_hover_text("Delete").clicked() {
                delete_selected(active, outcome);
            }
        });
        return;
    }
    let label_id = ui.make_persistent_id(("circuit-prop-label", active.block_index));
    let mut changed = false;
    let mut delete_now = false;

    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(10, 6))
        .fill(ui.visuals().panel_fill)
        .stroke(Stroke::new(
            1.0_f32,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(6)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.menu_button("Position", |ui| {
                    let origin = match selection {
                        Selection::Component(i) => active.diagram.components[i].from,
                        Selection::Node(i) => active.diagram.nodes[i].pos,
                    };
                    if matches!(selection, Selection::Component(_)) {
                        ui.weak("Move by start point");
                    }
                    let mut xy = origin;
                    for (axis, value) in ["X", "Y"].into_iter().zip(&mut xy) {
                        ui.add(
                            egui::DragValue::new(value)
                                .prefix(format!("{axis}  "))
                                .speed(0.05)
                                .range(-200.0..=200.0)
                                .fixed_decimals(2),
                        );
                    }
                    if xy != origin {
                        active.transform([xy[0] - origin[0], xy[1] - origin[1]], false, outcome);
                    }
                });
                let Some(selection) = active.selection else {
                    return;
                };
                if let Selection::Node(i) = selection
                    && let Some(shape) = &active.diagram.nodes[i].outline
                {
                    ui.weak(match shape {
                        circuitikz::Outline::Circle { .. } => "Circle",
                        circuitikz::Outline::Rectangle { .. } => "Boundary",
                    });
                    if ui.button("Duplicate").clicked() {
                        active.duplicate(outcome);
                    }
                    if ui.button("Delete").clicked() {
                        delete_now = true;
                    }
                    return;
                }
                let (label, hint) = match selection {
                    Selection::Component(i) => {
                        let c = &mut active.diagram.components[i];
                        egui::ComboBox::from_id_salt(("circuit-comp-kind", i))
                            .width(96.)
                            .selected_text(c.kind.label())
                            .show_ui(ui, |ui| {
                                for &kind in ComponentKind::ALL {
                                    changed |= ui
                                        .selectable_value(&mut c.kind, kind, kind.label())
                                        .changed();
                                }
                            });
                        (&mut c.label, "$R_1$")
                    }
                    Selection::Node(i) => {
                        let n = &mut active.diagram.nodes[i];
                        egui::ComboBox::from_id_salt(("circuit-node-kind", i))
                            .width(96.)
                            .selected_text(n.kind.label())
                            .show_ui(ui, |ui| {
                                for &kind in NodeKind::ALL {
                                    changed |= ui
                                        .selectable_value(&mut n.kind, kind, kind.label())
                                        .changed();
                                }
                            });
                        (&mut n.label, "$V_{out}$")
                    }
                };
                ui.label(RichText::new("Label").small().weak());
                let resp = ui.add(
                    egui::TextEdit::singleline(label)
                        .id(label_id)
                        .hint_text(hint)
                        .desired_width(106.),
                );
                if std::mem::take(&mut active.focus_label) {
                    resp.request_focus();
                }
                changed |= resp.changed();
                if let Selection::Component(i) = selection {
                    let c = &mut active.diagram.components[i];
                    if c.kind.is_circuit_only() || c.kind == ComponentKind::Wire {
                        ui.menu_button("Terminals", |ui| {
                            for (name, t) in [
                                ("Start", &mut c.start_terminal),
                                ("End", &mut c.end_terminal),
                            ] {
                                if ui.button(format!("{name} · {}", t.label())).clicked() {
                                    *t = t.cycle();
                                    changed = true;
                                }
                            }
                            ui.separator();
                            for (name, v, hint) in [
                                ("Current", &mut c.current, "$I_1$"),
                                ("Voltage", &mut c.voltage, "$V_1$"),
                            ] {
                                ui.label(name);
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(v)
                                            .hint_text(hint)
                                            .desired_width(140.),
                                    )
                                    .changed();
                            }
                        });
                    }
                }
                if ui
                    .button("Rotate")
                    .on_hover_text("Rotate 90° (R)")
                    .clicked()
                {
                    active.transform([0., 0.], true, outcome);
                }
                ui.menu_button("More", |ui| {
                    if let Some(Selection::Component(i)) = active.selection
                        && ui.button("Flip ends").clicked()
                    {
                        let comp = &mut active.diagram.components[i];
                        std::mem::swap(&mut comp.from, &mut comp.to);
                        std::mem::swap(&mut comp.start_terminal, &mut comp.end_terminal);
                        changed = true;
                        ui.close();
                    }
                    if ui.button("Duplicate").on_hover_text("Ctrl/Cmd+D").clicked() {
                        active.duplicate(outcome);
                        ui.close();
                    }
                    if ui
                        .button("Delete")
                        .on_hover_text("Delete or Backspace")
                        .clicked()
                    {
                        delete_now = true;
                        ui.close();
                    }
                });
            });
        });

    if delete_now {
        delete_selected(active, outcome);
    } else if changed {
        if active.diagram.to_latex().len() > circuitikz::MAX_DIAGRAM_BYTES {
            active.diagram = CircuitDiagram::parse(active.diagram.kind, &active.latex_buffer);
            active.validate_selection();
            outcome.status = Some(("Diagram source exceeds 64 KiB".into(), true));
        } else {
            active.push_undo();
            active.sync_latex_and_emit(outcome);
        }
    }
}

fn delete_selected(active: &mut ActiveCircuit, outcome: &mut CircuitOutcome) {
    let gone = active.selected();
    if gone.is_empty() {
        return;
    }
    active.push_undo();
    active.pick(None);
    let mut index = 0;
    active.diagram.components.retain(|_| {
        index += 1;
        !gone.contains(&Selection::Component(index - 1))
    });
    index = 0;
    active.diagram.nodes.retain(|_| {
        index += 1;
        !gone.contains(&Selection::Node(index - 1))
    });
    active.sync_latex_and_emit(outcome);
}

fn handle_canvas_shortcuts(
    ctx: &egui::Context,
    active: &mut ActiveCircuit,
    outcome: &mut CircuitOutcome,
) {
    use egui::Key;
    // The platform turns Ctrl/Cmd+C, X and V into these events.
    let clipboard: Vec<egui::Event> = ctx.input(|i| {
        i.events
            .iter()
            .filter(|ev| {
                matches!(
                    ev,
                    egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)
                )
            })
            .cloned()
            .collect()
    });
    for event in clipboard {
        match event {
            egui::Event::Paste(text) => active.paste(&text, outcome),
            _ if active.selection.is_some() => {
                ctx.copy_text(active.fragment().to_latex());
                if event == egui::Event::Cut {
                    delete_selected(active, outcome);
                }
            }
            _ => {}
        }
    }
    let (cmd, shift, keys) = ctx.input(|i| {
        let keys: Vec<Key> = i
            .events
            .iter()
            .filter_map(|ev| match ev {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => Some(*key),
                _ => None,
            })
            .collect();
        (i.modifiers.command, i.modifiers.shift, keys)
    });
    for key in keys {
        if cmd {
            if key == Key::D && !shift {
                active.duplicate(outcome);
            } else if key == Key::A && !shift {
                active.pick_all(active.every_item());
                active.tool = CircuitTool::Select;
            } else if key == Key::Z && !shift {
                active.undo(outcome);
            } else if (key == Key::Z && shift) || key == Key::Y {
                active.redo(outcome);
            }
            continue;
        }
        match key {
            Key::Delete | Key::Backspace => delete_selected(active, outcome),
            Key::V => {
                active.tool = CircuitTool::Select;
                active.pending_start = None;
            }
            Key::H => {
                active.tool = CircuitTool::Pan;
                active.pending_start = None;
            }
            Key::X => {
                active.tool = CircuitTool::Delete;
                active.pending_start = None;
            }
            Key::W => {
                active.tool = CircuitTool::Component(ComponentKind::Wire);
                active.pending_start = None;
            }
            Key::R => {
                if active.tool == CircuitTool::Select && active.selection.is_some() {
                    active.transform([0., 0.], true, outcome);
                } else {
                    active.tool = CircuitTool::Component(ComponentKind::Resistor);
                    active.pending_start = None;
                }
            }
            Key::C => {
                active.tool = CircuitTool::Component(ComponentKind::Capacitor);
                active.pending_start = None;
            }
            Key::L => {
                active.tool = CircuitTool::Component(ComponentKind::Inductor);
                active.pending_start = None;
            }
            Key::S => {
                active.tool = CircuitTool::Component(ComponentKind::VoltageSource);
                active.pending_start = None;
            }
            Key::D => {
                active.tool = CircuitTool::Component(ComponentKind::Diode);
                active.pending_start = None;
            }
            Key::A => {
                active.tool = CircuitTool::Component(ComponentKind::Arrow);
                active.pending_start = None;
            }
            Key::G => {
                active.tool = CircuitTool::Node(NodeKind::Ground);
                active.pending_start = None;
            }
            Key::B => {
                active.tool = CircuitTool::Node(NodeKind::Box);
                active.pending_start = None;
            }
            Key::O => {
                active.tool = CircuitTool::Node(NodeKind::Circle);
                active.pending_start = None;
            }
            Key::T => {
                active.tool = CircuitTool::Node(NodeKind::Text);
                active.pending_start = None;
            }
            Key::Space => {
                active.route = match active.route {
                    Route::Direct => Route::Horizontal,
                    Route::Horizontal => Route::Vertical,
                    Route::Vertical => Route::Direct,
                }
            }
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
                if active.tool == CircuitTool::Select =>
            {
                let step = if shift {
                    active.grid_step * 5.
                } else {
                    active.grid_step
                };
                let delta = match key {
                    Key::ArrowLeft => [-step, 0.],
                    Key::ArrowRight => [step, 0.],
                    Key::ArrowUp => [0., step],
                    _ => [0., -step],
                };
                active.transform(delta, false, outcome);
            }
            Key::F => active.needs_fit = true,
            _ => {}
        }
    }
}

fn handle_pointer_interactions(
    ui: &egui::Ui,
    rect: Rect,
    response: &egui::Response,
    active: &mut ActiveCircuit,
    outcome: &mut CircuitOutcome,
) {
    if response.dragged_by(egui::PointerButton::Middle)
        || (response.dragged_by(egui::PointerButton::Secondary) && active.drag.is_none())
    {
        let delta = response.drag_delta();
        active.center[0] -= delta.x / active.zoom;
        active.center[1] += delta.y / active.zoom;
        return;
    }

    if response.secondary_clicked() {
        if let Some(DragState::Move { original, .. }) = active.drag.take() {
            active.diagram = original;
        }
        active.pending_start = None;
        active.tool = CircuitTool::Select;
        return;
    }

    if response.double_clicked()
        && active.tool == CircuitTool::Select
        && let Some(pos) = response.interact_pointer_pos()
    {
        let world = active.screen_to_world(rect, pos);
        if let Some(hit) = hit_test(active, world) {
            active.pick(Some(hit));
            active.focus_label = true;
            return;
        }
    }

    use egui::PointerButton::Primary;
    if response.drag_started_by(Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let world = active.screen_to_world(rect, origin);
        active.drag = match active.tool {
            CircuitTool::Pan => Some(DragState::Pan),
            CircuitTool::Select => {
                let handle = if let Some(Selection::Component(i)) = active.selection
                    && let Some(c) = active.diagram.components.get(i)
                {
                    let (a, b) = (dist(world, c.from), dist(world, c.to));
                    (a.min(b) * active.zoom <= 9.).then_some((
                        Selection::Component(i),
                        if a < b { Endpoint::From } else { Endpoint::To },
                    ))
                } else {
                    None
                };
                let handle = handle.filter(|_| active.others.is_empty());
                let hit = handle.map(|h| h.0).or_else(|| hit_test(active, world));
                let shift = ui.input(|i| i.modifiers.shift);
                match hit {
                    Some(selection) => {
                        // Dragging any member moves the whole group.
                        if !active.is_selected(selection) {
                            if shift {
                                active.toggle_selected(selection);
                            } else {
                                active.pick(Some(selection));
                            }
                        }
                        Some(DragState::Move {
                            selection,
                            start: world,
                            endpoint: handle.map(|h| h.1),
                            original: active.diagram.clone(),
                        })
                    }
                    None => {
                        let keep = if shift { active.selected() } else { Vec::new() };
                        active.pick_all(keep.clone());
                        Some(DragState::Marquee {
                            start: world,
                            to: world,
                            keep,
                        })
                    }
                }
            }
            CircuitTool::Component(kind) => {
                let from = active
                    .pending_start
                    .unwrap_or_else(|| active.target(world, None, None));
                Some(DragState::PlaceComponent {
                    kind,
                    from,
                    to: from,
                })
            }
            _ => None,
        };
    }
    let stopped = response.drag_stopped_by(Primary);
    if response.dragged_by(Primary) || stopped {
        let Some(mut drag) = active.drag.take() else {
            return;
        };
        let pos = ui
            .input(|i| i.pointer.latest_pos())
            .or_else(|| response.interact_pointer_pos());
        let Some(pos) = pos else {
            if let DragState::Move { original, .. } = drag {
                active.diagram = original;
            }
            return;
        };
        let world = active.screen_to_world(rect, pos);
        let shift = ui.input(|i| i.modifiers.shift);
        match &mut drag {
            DragState::Pan => {
                let delta = response.drag_delta();
                active.center[0] -= delta.x / active.zoom;
                active.center[1] += delta.y / active.zoom;
            }
            DragState::Move {
                selection,
                start,
                original,
                endpoint,
            } => {
                let next = if let (Selection::Component(i), Some(end)) = (*selection, *endpoint) {
                    let c = &original.components[i];
                    let fixed = match end {
                        Endpoint::From => c.to,
                        Endpoint::To => c.from,
                    };
                    // The previous frame's provisional elbow is not a snap target.
                    let target = active.target_in(original, world, Some(fixed), Some(i));
                    wiring::reconnect(
                        original,
                        i,
                        end,
                        target,
                        active.route,
                        stopped && active.snap_pins,
                    )
                } else {
                    let delta = [world[0] - start[0], world[1] - start[1]];
                    let delta = if active.snap_grid {
                        active.grid.snap(delta, active.grid_step)
                    } else {
                        snap_point(delta, 0.01)
                    };
                    move_all(original, &active.selected(), delta, false, active.connected)
                };
                if stopped {
                    active.diagram = std::mem::take(original);
                    if !rect.contains(pos) {
                        return;
                    }
                    active.commit_diagram(next, outcome);
                    active.validate_selection();
                    return;
                }
                active.diagram = next;
            }
            DragState::Marquee { start, to, keep } => {
                *to = world;
                let mut all = keep.clone();
                for item in active.within(*start, world) {
                    if !all.contains(&item) {
                        all.push(item);
                    }
                }
                active.pick_all(all);
            }
            DragState::PlaceComponent { kind, from, to } => {
                *to = active.target(world, Some(*from), None);
                if stopped && rect.contains(pos) {
                    active.place(*kind, *from, *to, shift, outcome);
                }
            }
        }
        if !stopped {
            active.drag = Some(drag);
        }
        return;
    }
    if response.clicked_by(Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let world = active.screen_to_world(rect, pos);
        let snapped = active.target(world, active.pending_start, None);
        match active.tool {
            CircuitTool::Select => match hit_test(active, world) {
                Some(hit) if ui.input(|i| i.modifiers.shift) => active.toggle_selected(hit),
                hit => active.pick(hit),
            },
            CircuitTool::Delete => {
                active.pick(hit_test(active, world));
                delete_selected(active, outcome);
            }
            CircuitTool::Node(kind) => {
                let mut next = active.diagram.clone();
                if matches!(kind, NodeKind::Junction | NodeKind::Ground | NodeKind::Vcc)
                    && active.snap_pins
                {
                    split_wire(&mut next, snapped);
                }
                next.nodes.push(CircuitNode::new(kind, snapped));
                if active.commit_diagram(next, outcome) {
                    active.pick(Some(Selection::Node(active.diagram.nodes.len() - 1)));
                    active.focus_label =
                        matches!(kind, NodeKind::Box | NodeKind::Circle | NodeKind::Text);
                }
            }
            CircuitTool::Component(kind) => {
                if let Some(from) = active.pending_start.take() {
                    active.place(
                        kind,
                        from,
                        snapped,
                        ui.input(|i| i.modifiers.shift),
                        outcome,
                    );
                } else {
                    active.pending_start = Some(snapped);
                }
            }
            CircuitTool::Pan => {}
        }
    }
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn dist_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len_sq = abx * abx + aby * aby;
    if len_sq < 1e-6 {
        return dist(p, a);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len_sq).clamp(0.0, 1.0);
    let proj = [a[0] + abx * t, a[1] + aby * t];
    dist(p, proj)
}

fn hit_test(active: &ActiveCircuit, world: [f32; 2]) -> Option<Selection> {
    let diagram = &active.diagram;
    let zoom = active.zoom;
    let threshold = 9.0 / zoom;
    let mut best: Option<(f32, Selection)> = None;

    for (idx, node) in diagram.nodes.iter().enumerate() {
        if !active.show_details && zoom < 59. && compact_caption(diagram, node) {
            continue;
        }
        if let Some(circuitikz::Outline::Rectangle { size, .. }) = node.outline {
            let gap = [0, 1].map(|i| (node.pos[i] - world[i]).abs() - size[i] / 2.);
            let d = gap[0].max(gap[1]).abs();
            if d <= threshold && best.is_none_or(|(prev, _)| d < prev) {
                best = Some((d, Selection::Node(idx)));
            }
            continue;
        }
        if let Some(circuitikz::Outline::Circle { radius, .. }) = node.outline {
            let d = (dist(world, node.pos) - radius).abs();
            if d <= threshold && best.is_none_or(|(prev, _)| d < prev) {
                best = Some((d, Selection::Node(idx)));
            }
            continue;
        }
        let radius = match node.kind {
            NodeKind::OpAmp | NodeKind::Box => 0.85,
            k if k.is_logic_gate() => 0.78,
            NodeKind::Npn | NodeKind::Pnp | NodeKind::Nmos | NodeKind::Pmos | NodeKind::Circle => {
                0.60
            }
            _ => threshold,
        };
        let d = if node.kind == NodeKind::Text {
            let mut label = Vec::new();
            diagram.draw_node(node, &mut label);
            if let Some(DrawCmd::Text {
                pos,
                text,
                size,
                align,
                ..
            }) = label.first()
            {
                let width = text.chars().count() as f32 * size.max(9. / zoom) * 0.54;
                let left = match align {
                    TextAlign::Left => pos[0],
                    TextAlign::Right => pos[0] - width,
                    TextAlign::Center => pos[0] - width / 2.,
                };
                dist(world, [world[0].clamp(left, left + width), pos[1]])
            } else {
                continue;
            }
        } else {
            dist(world, node.pos)
        };
        if d <= radius && best.is_none_or(|(best_d, _)| d < best_d) {
            best = Some((d, Selection::Node(idx)));
        }
    }

    for (idx, comp) in diagram.components.iter().enumerate() {
        let d = dist_to_segment(world, comp.from, comp.to);
        let limit = if comp.kind == ComponentKind::Wire {
            threshold * 0.85
        } else {
            threshold.max(0.25)
        };
        if d <= limit && best.is_none_or(|(best_d, _)| d < best_d) {
            best = Some((d, Selection::Component(idx)));
        }
    }

    best.map(|(_, sel)| sel)
}

fn paint_primitives(
    painter: &egui::Painter,
    to_screen: impl Fn([f32; 2]) -> Pos2,
    scale: f32,
    cmds: &[DrawCmd],
    visuals: &egui::Visuals,
    highlighted: bool,
) {
    let ink = visuals.text_color();
    let secondary = visuals.weak_text_color();
    let accent = selection_color(visuals);
    let bg = visuals.panel_fill;
    let surface = visuals.faint_bg_color;

    let stroke_color = |style: StrokeStyle| -> Color32 {
        if highlighted {
            return accent;
        }
        match style {
            StrokeStyle::Wire | StrokeStyle::Component | StrokeStyle::Label => ink,
            StrokeStyle::Secondary => secondary,
            StrokeStyle::Accent => accent,
        }
    };
    let fill_color = |style: FillStyle| -> Color32 {
        match style {
            FillStyle::Background => bg,
            FillStyle::Surface => surface,
            FillStyle::Ink => {
                if highlighted {
                    accent
                } else {
                    ink
                }
            }
            FillStyle::Accent => accent,
        }
    };

    for cmd in cmds {
        match cmd {
            DrawCmd::Line { a, b, width, style } => {
                painter.line_segment(
                    [to_screen(*a), to_screen(*b)],
                    Stroke::new(*width, stroke_color(*style)),
                );
            }
            DrawCmd::Polyline {
                points,
                width,
                closed,
                fill,
                stroke,
            } => {
                if points.is_empty() {
                    continue;
                }
                let screen_pts: Vec<Pos2> = points.iter().map(|&p| to_screen(p)).collect();
                if *closed {
                    let fill_c = fill.map(fill_color).unwrap_or(Color32::TRANSPARENT);
                    let stroke_s = stroke
                        .map(|st| Stroke::new(*width, stroke_color(st)))
                        .unwrap_or(Stroke::NONE);
                    painter.add(egui::Shape::convex_polygon(screen_pts, fill_c, stroke_s));
                } else if let Some(st) = stroke {
                    painter.add(egui::Shape::line(
                        screen_pts,
                        Stroke::new(*width, stroke_color(*st)),
                    ));
                }
            }
            DrawCmd::Circle {
                center,
                radius,
                width,
                fill,
                stroke,
            } => {
                let c = to_screen(*center);
                let r = (*radius * scale).max(1.5);
                if let Some(f) = fill {
                    painter.circle_filled(c, r, fill_color(*f));
                }
                if let Some(st) = stroke {
                    painter.circle_stroke(c, r, Stroke::new(*width, stroke_color(*st)));
                }
            }
            DrawCmd::Rect {
                center,
                size,
                rounding,
                width,
                fill,
                stroke,
            } => {
                let c = to_screen(*center);
                let rect = Rect::from_center_size(c, Vec2::new(size[0] * scale, size[1] * scale));
                let r = (*rounding * scale).max(2.0);
                if let Some(f) = fill {
                    painter.rect_filled(rect, r, fill_color(*f));
                }
                if let Some(st) = stroke {
                    painter.rect_stroke(
                        rect,
                        r,
                        Stroke::new(*width, stroke_color(*st)),
                        egui::StrokeKind::Middle,
                    );
                }
            }
            DrawCmd::Text {
                pos,
                text,
                size,
                align,
                style,
            } => {
                let anchor = match align {
                    TextAlign::Center => egui::Align2::CENTER_CENTER,
                    TextAlign::Left => egui::Align2::LEFT_CENTER,
                    TextAlign::Right => egui::Align2::RIGHT_CENTER,
                };
                let font_px = (*size * scale).clamp(
                    if *size < 0.2 {
                        7.
                    } else if *size < 0.22 {
                        9.
                    } else {
                        10.
                    },
                    22.0,
                );
                let color = stroke_color(*style);
                let mut job = egui::text::LayoutJob::default();
                for (run, level) in circuitikz::label_runs(text) {
                    let size = if level == 0 { font_px } else { font_px * 0.72 };
                    job.append(
                        &run,
                        0.,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(size),
                            color,
                            valign: match level {
                                1 => egui::Align::TOP,
                                _ => egui::Align::BOTTOM,
                            },
                            ..Default::default()
                        },
                    );
                }
                let galley = painter.layout_job(job);
                let rect = anchor.anchor_size(to_screen(*pos), galley.size());
                painter.galley(rect.min, galley, color);
            }
        }
    }
}
