//! Clean inline CircuiTikZ / TikZ diagram preview and sleek interactive schematic editor.
//! Preview renders directly on the app's background matching Screenshot 2's calm default view;
//! double-clicking the diagram or code block expands that block in place into a visual canvas.
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use flowstate_domain::circuitikz::{
    self, CircuitComponent, CircuitDiagram, CircuitNode, ComponentKind, DiagramKind, DrawCmd,
    FillStyle, MAX_ELEMENTS, NodeKind, StrokeStyle, SvgPalette, TEMPLATES, TextAlign,
    component_primitives, fmt_coord, node_primitives, snap_point,
};
use std::ops::Range;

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
        (Self::Passive, "Parts"),
        (Self::Sources, "Power"),
        (Self::Logic, "Logic"),
        (Self::Nodes, "Nodes"),
        (Self::Tikz, "TikZ"),
        (Self::Geometry, "Geom"),
        (Self::Network, "Net"),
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
    MoveComponent {
        index: usize,
        start_world: [f32; 2],
        orig_from: [f32; 2],
        orig_to: [f32; 2],
        pushed_undo: bool,
    },
    MoveEndpoint {
        index: usize,
        endpoint: Endpoint,
        pushed_undo: bool,
    },
    MoveNode {
        index: usize,
        start_world: [f32; 2],
        orig_pos: [f32; 2],
        pushed_undo: bool,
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
    undo: Vec<CircuitDiagram>,
    redo: Vec<CircuitDiagram>,
    pub group: PaletteGroup,
    pub tool: CircuitTool,
    pub selection: Option<Selection>,
    drag: Option<DragState>,
    pending_start: Option<[f32; 2]>,
    pub zoom: f32,
    pub center: [f32; 2],
    needs_fit: bool,
    pub grid_step: f32,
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
            drag: None,
            pending_start: None,
            zoom: 48.0,
            center: [0.0, 0.0],
            needs_fit: true,
            grid_step: 0.5,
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
        self.undo.push(self.diagram.clone());
        self.redo.clear();
    }

    fn sync_latex_and_emit(&mut self, outcome: &mut CircuitOutcome) {
        let latex = self.diagram.to_latex();
        self.latex_buffer = latex.clone();
        self.dirty_since_open = true;
        outcome.replace_block = Some((self.source_range.clone(), latex));
    }

    fn undo(&mut self, outcome: &mut CircuitOutcome) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.diagram.clone());
            self.diagram = prev;
            self.validate_selection();
            self.sync_latex_and_emit(outcome);
        }
    }

    fn redo(&mut self, outcome: &mut CircuitOutcome) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.diagram.clone());
            self.diagram = next;
            self.validate_selection();
            self.sync_latex_and_emit(outcome);
        }
    }

    fn validate_selection(&mut self) {
        match self.selection {
            Some(Selection::Component(i)) if i >= self.diagram.components.len() => {
                self.selection = None;
            }
            Some(Selection::Node(i)) if i >= self.diagram.nodes.len() => {
                self.selection = None;
            }
            _ => {}
        }
    }

    fn fit_view(&mut self, rect: Rect) {
        let (min, max) = self.diagram.bounds();
        self.center = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
        let world_w = (max[0] - min[0]).max(4.0);
        let world_h = (max[1] - min[1]).max(2.5);
        let avail_w = (rect.width() - 56.0).max(120.0);
        let avail_h = (rect.height() - 48.0).max(100.0);
        self.zoom = (avail_w / world_w).min(avail_h / world_h).clamp(24.0, 88.0);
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
        if active.drag.take().is_some() || active.pending_start.take().is_some() {
            return false;
        }
        if active.tool != CircuitTool::Select {
            active.tool = CircuitTool::Select;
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

pub fn show_inline_editor(
    ui: &mut egui::Ui,
    state: &mut InlineCircuitState,
    outcome: &mut CircuitOutcome,
) {
    let accent = ui.visuals().hyperlink_color;
    let border_subtle = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let palette_for_export = svg_palette_from_visuals(ui.visuals());
    let mut close_canvas = false;

    let Some(active) = &mut state.active else {
        return;
    };

    if !ui.ctx().wants_keyboard_input() {
        handle_canvas_shortcuts(ui.ctx(), active, outcome);
    }

    egui::Frame::new()
        .inner_margin(12)
        .fill(ui.visuals().faint_bg_color)
        .stroke(Stroke::new(1.0_f32, border_subtle))
        .corner_radius(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // 1) Clean Single-Row Header (allocated right-to-left + left-to-right; zero overlap)
            let header_h = ui.spacing().interact_size.y + 4.0;
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), header_h),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if ui
                        .button(RichText::new("Done").strong())
                        .on_hover_text("Close canvas (Esc)")
                        .clicked()
                    {
                        close_canvas = true;
                    }
                    ui.menu_button("Export", |ui| {
                        if ui.button("Copy LaTeX").clicked() {
                            ui.ctx().copy_text(active.diagram.to_latex());
                            outcome.status = Some(("CircuiTikZ LaTeX copied".into(), false));
                            ui.close();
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
                                    .and_then(|svg| {
                                        flowstate_storage::write_new_file(&path, svg.as_bytes())
                                    }) {
                                    Ok(()) => {
                                        outcome.status =
                                            Some(("Diagram SVG exported".into(), false))
                                    }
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
                                    Ok(()) => {
                                        outcome.status =
                                            Some(("Diagram PNG exported".into(), false))
                                    }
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
                                    Ok(()) => {
                                        outcome.status = Some(("LaTeX file exported".into(), false))
                                    }
                                    Err(e) => outcome.status = Some((e.to_string(), true)),
                                }
                            }
                        }
                    });
                    ui.toggle_value(&mut active.show_latex, "LaTeX")
                        .on_hover_text("Toggle live LaTeX editor");

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} Canvas", active.diagram.kind.display_name()))
                                .strong(),
                        );
                        ui.menu_button("Templates", |ui| {
                            for template in TEMPLATES {
                                if ui.button(template.name).clicked() {
                                    active.push_undo();
                                    active.diagram =
                                        CircuitDiagram::parse(template.kind, template.source);
                                    active.selection = None;
                                    active.needs_fit = true;
                                    active.sync_latex_and_emit(outcome);
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button("Clear canvas").clicked() {
                                active.push_undo();
                                active.diagram.components.clear();
                                active.diagram.nodes.clear();
                                active.diagram.raw_lines.clear();
                                active.selection = None;
                                active.sync_latex_and_emit(outcome);
                                ui.close();
                            }
                        });
                        if ui
                            .add_enabled(!active.undo.is_empty(), egui::Button::new("Undo").small())
                            .on_hover_text("Ctrl/Cmd+Z")
                            .clicked()
                        {
                            active.undo(outcome);
                        }
                        if ui
                            .add_enabled(!active.redo.is_empty(), egui::Button::new("Redo").small())
                            .on_hover_text("Ctrl/Cmd+Shift+Z")
                            .clicked()
                        {
                            active.redo(outcome);
                        }
                    });
                },
            );

            ui.add_space(8.0);

            // 2) Main Workspace: Sleek Left Symbol Rail + Spacious Theme-Matched CAD Viewport
            let canvas_height = if active.tall { 540.0 } else { 390.0 };
            let total_w = ui.available_width();
            let show_side_rail = total_w >= 540.0;
            let rail_w = if show_side_rail { 164.0 } else { total_w };
            let mut cursor_world: Option<[f32; 2]> = None;

            if show_side_rail {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    // Left visual component rail
                    ui.allocate_ui_with_layout(
                        Vec2::new(rail_w, canvas_height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            show_symbol_rail(ui, active, rail_w, canvas_height);
                        },
                    );
                    // Right interactive CAD viewport
                    let vp_w = (ui.available_width()).max(220.0);
                    cursor_world =
                        show_cad_viewport(ui, active, outcome, Vec2::new(vp_w, canvas_height));
                });
            } else {
                show_compact_palette(ui, active);
                ui.add_space(6.0);
                cursor_world = show_cad_viewport(
                    ui,
                    active,
                    outcome,
                    Vec2::new(total_w.max(200.0), canvas_height),
                );
            }

            // 3) Selected Element Inspector (appears cleanly only when an element is selected)
            show_selection_inspector(ui, active, outcome);

            // 4) Optional Bidirectional Live LaTeX Drawer
            if active.show_latex {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("LaTeX source").small().strong());
                    if !active.diagram.raw_lines.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "({} custom line(s) preserved)",
                                active.diagram.raw_lines.len()
                            ))
                            .small()
                            .weak(),
                        );
                    }
                });
                ui.add_space(2.0);
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut active.latex_buffer)
                        .id_salt(("circuit-inline-latex", active.block_index))
                        .font(egui::FontId::monospace(13.0))
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(6),
                );
                if edit.changed() {
                    active.diagram =
                        CircuitDiagram::parse(active.diagram.kind, &active.latex_buffer);
                    active.validate_selection();
                    active.dirty_since_open = true;
                    outcome.replace_block =
                        Some((active.source_range.clone(), active.latex_buffer.clone()));
                }
            }

            ui.add_space(8.0);

            // 5) Clean Bottom Status & View Bar (zero overlap)
            let footer_h = ui.spacing().interact_size.y;
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), footer_h),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.toggle_value(&mut active.tall, RichText::new("Tall").small());
                    if ui.small_button("+").on_hover_text("Zoom in").clicked() {
                        active.zoom = (active.zoom * 1.18).clamp(20.0, 120.0);
                    }
                    if ui
                        .small_button("Fit")
                        .on_hover_text("Fit view (F)")
                        .clicked()
                    {
                        active.needs_fit = true;
                    }
                    if ui.small_button("−").on_hover_text("Zoom out").clicked() {
                        active.zoom = (active.zoom * 0.85).clamp(20.0, 120.0);
                    }
                    ui.menu_button(
                        RichText::new(format!("Grid {}", fmt_coord(active.grid_step))).small(),
                        |ui| {
                            for step in [0.25_f32, 0.5, 1.0] {
                                if ui
                                    .selectable_value(&mut active.grid_step, step, fmt_coord(step))
                                    .changed()
                                {
                                    ui.close();
                                }
                            }
                        },
                    );

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if let Some(pt) = cursor_world {
                            ui.label(
                                RichText::new(format!(
                                    "({}, {})",
                                    fmt_coord(pt[0]),
                                    fmt_coord(pt[1])
                                ))
                                .monospace()
                                .small()
                                .color(accent),
                            );
                        }
                        let hint = match active.tool {
                            CircuitTool::Select => {
                                "Drag body or endpoints · Double-click to label · Del to delete"
                            }
                            CircuitTool::Pan => "Drag to pan · Ctrl+Scroll to zoom",
                            CircuitTool::Delete => "Click element to remove",
                            CircuitTool::Component(_) => {
                                if active.pending_start.is_some() {
                                    "Click end point to place · Right-click or Esc to cancel"
                                } else {
                                    "Drag or click two points · Right-click for Select"
                                }
                            }
                            CircuitTool::Node(_) => {
                                "Click grid point to place · Right-click for Select"
                            }
                        };
                        ui.add(egui::Label::new(RichText::new(hint).small().weak()).truncate());
                    });
                },
            );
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
                CircuitTool::Component(ComponentKind::Capacitor),
                "Capacitor",
            ),
            (CircuitTool::Component(ComponentKind::Inductor), "Inductor"),
            (CircuitTool::Component(ComponentKind::Diode), "Diode"),
            (CircuitTool::Component(ComponentKind::Led), "LED"),
            (CircuitTool::Component(ComponentKind::Switch), "Switch"),
            (CircuitTool::Component(ComponentKind::Lamp), "Lamp"),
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
            (CircuitTool::Node(NodeKind::Nmos), "NMOS"),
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

fn show_symbol_rail(ui: &mut egui::Ui, active: &mut ActiveCircuit, width: f32, max_h: f32) {
    // 2x2 core action buttons (Select, Wire, Pan, Delete)
    let half = (width - 6.0) * 0.5;
    egui::Grid::new(("circuit-core-tools", active.block_index))
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            for (idx, (tool, label, tip)) in [
                (CircuitTool::Select, "Select", "Select / move (V)"),
                (
                    CircuitTool::Component(ComponentKind::Wire),
                    "Wire",
                    "Draw wire (W)",
                ),
                (CircuitTool::Pan, "Pan", "Pan view (H)"),
                (CircuitTool::Delete, "Delete", "Delete element (X)"),
            ]
            .into_iter()
            .enumerate()
            {
                let selected = active.tool == tool;
                if ui
                    .add_sized(
                        [half, 26.0],
                        egui::Button::new(RichText::new(label).small()).selected(selected),
                    )
                    .on_hover_text(tip)
                    .clicked()
                {
                    active.tool = tool;
                    active.pending_start = None;
                }
                if idx == 1 {
                    ui.end_row();
                }
            }
        });

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    // Compact category selector tabs
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
        for &(group, label) in PaletteGroup::ALL {
            ui.selectable_value(&mut active.group, group, RichText::new(label).small());
        }
    });

    ui.add_space(6.0);

    // Scrollable visual symbol list (each button paints a real mini schematic preview!)
    let list_h = (max_h - 118.0).max(120.0);
    egui::ScrollArea::vertical()
        .id_salt(("circuit-symbol-rail", active.block_index))
        .max_height(list_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (tool, label) in group_tools(active.group) {
                if symbol_tool_button(ui, width - 6.0, tool, label, active.tool == tool) {
                    active.tool = tool;
                    active.pending_start = None;
                }
            }
        });
}

fn show_compact_palette(ui: &mut egui::Ui, active: &mut ActiveCircuit) {
    ui.horizontal_wrapped(|ui| {
        for (tool, label) in [
            (CircuitTool::Select, "Select"),
            (CircuitTool::Component(ComponentKind::Wire), "Wire"),
            (CircuitTool::Pan, "Pan"),
            (CircuitTool::Delete, "Delete"),
        ] {
            if ui
                .selectable_label(active.tool == tool, RichText::new(label).small())
                .clicked()
            {
                active.tool = tool;
                active.pending_start = None;
            }
        }
        ui.separator();
        for &(group, label) in PaletteGroup::ALL {
            ui.selectable_value(&mut active.group, group, RichText::new(label).small());
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (tool, label) in group_tools(active.group) {
            if ui
                .selectable_label(active.tool == tool, RichText::new(label).small())
                .clicked()
            {
                active.tool = tool;
                active.pending_start = None;
            }
        }
    });
}

/// Draw a sleek palette button containing a real miniature vector schematic symbol + readable name.
fn symbol_tool_button(
    ui: &mut egui::Ui,
    width: f32,
    tool: CircuitTool,
    label: &str,
    selected: bool,
) -> bool {
    let height = 30.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
    let visuals = ui.visuals();
    let bg = if selected {
        crate::theme::surface(visuals.panel_fill, visuals.hyperlink_color, 0.16)
    } else if response.hovered() {
        crate::theme::surface(visuals.panel_fill, visuals.text_color(), 0.06)
    } else {
        visuals.panel_fill
    };
    let border = if selected {
        Stroke::new(1.2_f32, visuals.hyperlink_color)
    } else {
        Stroke::new(1.0_f32, visuals.widgets.noninteractive.bg_stroke.color)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 5.0, bg);
    painter.rect_stroke(rect, 5.0, border, egui::StrokeKind::Inside);

    // Draw miniature schematic symbol in the left 44x24 preview box
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.min.x + 6.0, rect.min.y + 3.0),
        Vec2::new(42.0, height - 6.0),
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
        CircuitTool::Node(NodeKind::Npn | NodeKind::Nmos) => 12.0,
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
            visuals.hyperlink_color
        } else {
            visuals.text_color()
        },
    );

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

fn show_cad_viewport(
    ui: &mut egui::Ui,
    active: &mut ActiveCircuit,
    outcome: &mut CircuitOutcome,
    size: Vec2,
) -> Option<[f32; 2]> {
    let accent = ui.visuals().hyperlink_color;
    let bg = ui.visuals().panel_fill;
    let border_subtle = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());

    if active.needs_fit {
        active.fit_view(rect);
    }

    // Ctrl+Scroll zooms around cursor without hijacking normal note vertical scroll.
    if response.hovered() {
        let (zoom_delta, modifiers) = ui.ctx().input(|i| (i.smooth_scroll_delta.y, i.modifiers));
        if (modifiers.ctrl || modifiers.command) && zoom_delta.abs() > 0.1 {
            let pointer = ui.ctx().pointer_hover_pos().unwrap_or(rect.center());
            let before = active.screen_to_world(rect, pointer);
            let factor = (1.0 + zoom_delta * 0.004).clamp(0.75, 1.35);
            active.zoom = (active.zoom * factor).clamp(20.0, 120.0);
            let after = active.screen_to_world(rect, pointer);
            active.center[0] += before[0] - after[0];
            active.center[1] += before[1] - after[1];
        }
    }

    let cursor_world = response
        .hover_pos()
        .map(|pos| snap_point(active.screen_to_world(rect, pos), active.grid_step));

    handle_pointer_interactions(ui, rect, &response, active, outcome);

    // Paint viewport on the app's own background color (matches theme seamlessly!).
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, bg);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0_f32, border_subtle),
        egui::StrokeKind::Inside,
    );

    paint_grid(
        &painter,
        rect,
        active.center,
        active.zoom,
        active.grid_step,
        ui.visuals(),
    );

    let to_screen = |pt: [f32; 2]| active.world_to_screen(rect, pt);

    // Components
    for (index, comp) in active.diagram.components.iter().enumerate() {
        let selected = active.selection == Some(Selection::Component(index));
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
        let selected = active.selection == Some(Selection::Node(index));
        let mut cmds = Vec::new();
        node_primitives(node, &mut cmds);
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

    // Live ghost / rubber-band preview while placing
    match (
        &active.drag,
        active.tool,
        active.pending_start,
        cursor_world,
    ) {
        (Some(DragState::PlaceComponent { kind, from, to }), _, _, _) => {
            let preview = CircuitComponent::new(*kind, *from, *to);
            let mut cmds = Vec::new();
            component_primitives(&preview, &mut cmds);
            paint_primitives(&painter, to_screen, active.zoom, &cmds, ui.visuals(), true);
            for end in [*from, *to] {
                painter.circle_filled(to_screen(end), 4.5, accent);
            }
        }
        (None, CircuitTool::Component(kind), Some(from), Some(to)) => {
            let preview = CircuitComponent::new(kind, from, to);
            let mut cmds = Vec::new();
            component_primitives(&preview, &mut cmds);
            paint_primitives(&painter, to_screen, active.zoom, &cmds, ui.visuals(), true);
            painter.circle_filled(to_screen(from), 4.5, accent);
            painter.circle_filled(to_screen(to), 4.5, accent);
        }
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
    ui.add_space(8.0);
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
            ui.horizontal_wrapped(|ui| match selection {
                Selection::Component(index) => {
                    if index >= active.diagram.components.len() {
                        return;
                    }
                    let mut kind = active.diagram.components[index].kind;
                    egui::ComboBox::from_id_salt(("circuit-comp-kind", index))
                        .width(96.0)
                        .selected_text(kind.label())
                        .show_ui(ui, |ui| {
                            for option in ComponentKind::ALL {
                                if ui
                                    .selectable_value(&mut kind, *option, option.label())
                                    .changed()
                                {
                                    active.push_undo();
                                    active.diagram.components[index].kind = kind;
                                    changed = true;
                                }
                            }
                        });

                    ui.label(RichText::new("Label").small().weak());
                    let label_resp = ui.add(
                        egui::TextEdit::singleline(&mut active.diagram.components[index].label)
                            .id(label_id)
                            .hint_text("$R_1$")
                            .desired_width(105.0),
                    );
                    if std::mem::take(&mut active.focus_label) {
                        label_resp.request_focus();
                    }
                    if label_resp.changed() {
                        changed = true;
                    }

                    if active.diagram.components[index].kind != ComponentKind::Arrow
                        && active.diagram.components[index].kind
                            != ComponentKind::BidirectionalArrow
                    {
                        ui.label(RichText::new("i").small().weak());
                        if ui
                            .add(
                                egui::TextEdit::singleline(
                                    &mut active.diagram.components[index].current,
                                )
                                .hint_text("$I_1$")
                                .desired_width(58.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.label(RichText::new("v").small().weak());
                        if ui
                            .add(
                                egui::TextEdit::singleline(
                                    &mut active.diagram.components[index].voltage,
                                )
                                .hint_text("$V_1$")
                                .desired_width(58.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        let s_label = format!(
                            "Start: {}",
                            active.diagram.components[index].start_terminal.label()
                        );
                        if ui.small_button(s_label).clicked() {
                            active.push_undo();
                            let next = active.diagram.components[index].start_terminal.cycle();
                            active.diagram.components[index].start_terminal = next;
                            changed = true;
                        }
                        let e_label = format!(
                            "End: {}",
                            active.diagram.components[index].end_terminal.label()
                        );
                        if ui.small_button(e_label).clicked() {
                            active.push_undo();
                            let next = active.diagram.components[index].end_terminal.cycle();
                            active.diagram.components[index].end_terminal = next;
                            changed = true;
                        }
                    }

                    if ui.small_button("Flip").clicked() {
                        active.push_undo();
                        let comp = &mut active.diagram.components[index];
                        std::mem::swap(&mut comp.from, &mut comp.to);
                        std::mem::swap(&mut comp.start_terminal, &mut comp.end_terminal);
                        changed = true;
                    }
                    if ui.small_button("Delete").clicked() {
                        delete_now = true;
                    }
                }
                Selection::Node(index) => {
                    if index >= active.diagram.nodes.len() {
                        return;
                    }
                    let mut kind = active.diagram.nodes[index].kind;
                    egui::ComboBox::from_id_salt(("circuit-node-kind", index))
                        .width(96.0)
                        .selected_text(kind.label())
                        .show_ui(ui, |ui| {
                            for option in NodeKind::ALL {
                                if ui
                                    .selectable_value(&mut kind, *option, option.label())
                                    .changed()
                                {
                                    active.push_undo();
                                    active.diagram.nodes[index].kind = kind;
                                    changed = true;
                                }
                            }
                        });

                    ui.label(RichText::new("Label").small().weak());
                    let label_resp = ui.add(
                        egui::TextEdit::singleline(&mut active.diagram.nodes[index].label)
                            .id(label_id)
                            .hint_text("$V_{out}$")
                            .desired_width(130.0),
                    );
                    if std::mem::take(&mut active.focus_label) {
                        label_resp.request_focus();
                    }
                    if label_resp.changed() {
                        changed = true;
                    }
                    if ui
                        .small_button(format!(
                            "Rotate ({}°)",
                            active.diagram.nodes[index].rotation
                        ))
                        .on_hover_text("Rotate 90° (R)")
                        .clicked()
                    {
                        active.push_undo();
                        active.diagram.nodes[index].rotation =
                            (active.diagram.nodes[index].rotation + 90).rem_euclid(360);
                        changed = true;
                    }
                    if ui.small_button("Delete").clicked() {
                        delete_now = true;
                    }
                }
            });
        });

    if delete_now {
        delete_selected(active, outcome);
    } else if changed {
        active.sync_latex_and_emit(outcome);
    }
}

fn delete_selected(active: &mut ActiveCircuit, outcome: &mut CircuitOutcome) {
    let Some(sel) = active.selection.take() else {
        return;
    };
    active.push_undo();
    match sel {
        Selection::Component(i) if i < active.diagram.components.len() => {
            active.diagram.components.remove(i);
            active.sync_latex_and_emit(outcome);
        }
        Selection::Node(i) if i < active.diagram.nodes.len() => {
            active.diagram.nodes.remove(i);
            active.sync_latex_and_emit(outcome);
        }
        _ => {}
    }
}

fn handle_canvas_shortcuts(
    ctx: &egui::Context,
    active: &mut ActiveCircuit,
    outcome: &mut CircuitOutcome,
) {
    use egui::Key;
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
            if key == Key::Z && !shift {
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
                if active.tool == CircuitTool::Select
                    && let Some(Selection::Node(idx)) = active.selection
                    && idx < active.diagram.nodes.len()
                {
                    active.push_undo();
                    active.diagram.nodes[idx].rotation =
                        (active.diagram.nodes[idx].rotation + 90).rem_euclid(360);
                    active.sync_latex_and_emit(outcome);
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
        active.drag = None;
        active.pending_start = None;
        active.tool = CircuitTool::Select;
        return;
    }

    if response.double_clicked()
        && active.tool == CircuitTool::Select
        && let Some(pos) = response.interact_pointer_pos()
    {
        let world = active.screen_to_world(rect, pos);
        if let Some(hit) = hit_test(&active.diagram, world, active.zoom) {
            active.selection = Some(hit);
            active.focus_label = true;
            return;
        }
    }

    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let world = active.screen_to_world(rect, pos);
        let snapped = snap_point(world, active.grid_step);
        match active.tool {
            CircuitTool::Pan => {
                active.drag = Some(DragState::Pan);
            }
            CircuitTool::Select => {
                if let Some(Selection::Component(idx)) = active.selection
                    && let Some(comp) = active.diagram.components.get(idx)
                {
                    let handle_thresh = 14.0 / active.zoom;
                    if dist(world, comp.from) <= handle_thresh {
                        active.drag = Some(DragState::MoveEndpoint {
                            index: idx,
                            endpoint: Endpoint::From,
                            pushed_undo: false,
                        });
                        return;
                    }
                    if dist(world, comp.to) <= handle_thresh {
                        active.drag = Some(DragState::MoveEndpoint {
                            index: idx,
                            endpoint: Endpoint::To,
                            pushed_undo: false,
                        });
                        return;
                    }
                }
                if let Some(hit) = hit_test(&active.diagram, world, active.zoom) {
                    active.selection = Some(hit);
                    match hit {
                        Selection::Component(idx) => {
                            let comp = &active.diagram.components[idx];
                            active.drag = Some(DragState::MoveComponent {
                                index: idx,
                                start_world: world,
                                orig_from: comp.from,
                                orig_to: comp.to,
                                pushed_undo: false,
                            });
                        }
                        Selection::Node(idx) => {
                            let node = &active.diagram.nodes[idx];
                            active.drag = Some(DragState::MoveNode {
                                index: idx,
                                start_world: world,
                                orig_pos: node.pos,
                                pushed_undo: false,
                            });
                        }
                    }
                } else {
                    active.selection = None;
                }
            }
            CircuitTool::Component(kind) => {
                let from = active.pending_start.unwrap_or(snapped);
                active.drag = Some(DragState::PlaceComponent {
                    kind,
                    from,
                    to: snapped,
                });
            }
            CircuitTool::Node(_) | CircuitTool::Delete => {}
        }
    }

    if response.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let world = active.screen_to_world(rect, pos);
        let snapped = snap_point(world, active.grid_step);
        let step = active.grid_step;
        let delta = response.drag_delta();
        let zoom = active.zoom;
        let mut modified = false;

        if let Some(mut drag) = active.drag.take() {
            match &mut drag {
                DragState::Pan => {
                    active.center[0] -= delta.x / zoom;
                    active.center[1] += delta.y / zoom;
                }
                DragState::MoveComponent {
                    index,
                    start_world,
                    orig_from,
                    orig_to,
                    pushed_undo,
                } => {
                    let dx = circuitikz::snap_coord(world[0] - start_world[0], step);
                    let dy = circuitikz::snap_coord(world[1] - start_world[1], step);
                    let new_from = [orig_from[0] + dx, orig_from[1] + dy];
                    let new_to = [orig_to[0] + dx, orig_to[1] + dy];
                    let changed = active
                        .diagram
                        .components
                        .get(*index)
                        .is_some_and(|comp| comp.from != new_from || comp.to != new_to);
                    if changed {
                        if !*pushed_undo {
                            *pushed_undo = true;
                            active.push_undo();
                        }
                        if let Some(comp) = active.diagram.components.get_mut(*index) {
                            comp.from = new_from;
                            comp.to = new_to;
                        }
                        modified = true;
                    }
                }
                DragState::MoveEndpoint {
                    index,
                    endpoint,
                    pushed_undo,
                } => {
                    let changed = active.diagram.components.get(*index).is_some_and(|comp| {
                        let current = match endpoint {
                            Endpoint::From => comp.from,
                            Endpoint::To => comp.to,
                        };
                        current != snapped
                    });
                    if changed {
                        if !*pushed_undo {
                            *pushed_undo = true;
                            active.push_undo();
                        }
                        if let Some(comp) = active.diagram.components.get_mut(*index) {
                            match endpoint {
                                Endpoint::From => comp.from = snapped,
                                Endpoint::To => comp.to = snapped,
                            }
                        }
                        modified = true;
                    }
                }
                DragState::MoveNode {
                    index,
                    start_world,
                    orig_pos,
                    pushed_undo,
                } => {
                    let dx = circuitikz::snap_coord(world[0] - start_world[0], step);
                    let dy = circuitikz::snap_coord(world[1] - start_world[1], step);
                    let new_pos = [orig_pos[0] + dx, orig_pos[1] + dy];
                    let changed = active
                        .diagram
                        .nodes
                        .get(*index)
                        .is_some_and(|node| node.pos != new_pos);
                    if changed {
                        if !*pushed_undo {
                            *pushed_undo = true;
                            active.push_undo();
                        }
                        if let Some(node) = active.diagram.nodes.get_mut(*index) {
                            node.pos = new_pos;
                        }
                        modified = true;
                    }
                }
                DragState::PlaceComponent { to, .. } => {
                    *to = snapped;
                }
            }
            active.drag = Some(drag);
        }
        if modified {
            active.sync_latex_and_emit(outcome);
        }
    }

    if response.drag_stopped_by(egui::PointerButton::Primary) {
        if let Some(DragState::PlaceComponent { kind, from, to }) = active.drag.take() {
            if dist(from, to) >= active.grid_step * 0.45 {
                if active.diagram.element_count() < MAX_ELEMENTS {
                    active.push_undo();
                    active
                        .diagram
                        .components
                        .push(CircuitComponent::new(kind, from, to));
                    active.selection =
                        Some(Selection::Component(active.diagram.components.len() - 1));
                    active.pending_start = None;
                    active.sync_latex_and_emit(outcome);
                } else {
                    outcome.status = Some(("Maximum diagram element limit reached".into(), true));
                }
            } else {
                active.pending_start = Some(from);
            }
        } else {
            active.drag = None;
        }
    }

    if response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let world = active.screen_to_world(rect, pos);
        let snapped = snap_point(world, active.grid_step);
        match active.tool {
            CircuitTool::Select => {
                active.selection = hit_test(&active.diagram, world, active.zoom);
            }
            CircuitTool::Delete => {
                if let Some(hit) = hit_test(&active.diagram, world, active.zoom) {
                    active.selection = Some(hit);
                    delete_selected(active, outcome);
                }
            }
            CircuitTool::Node(kind) => {
                if active.diagram.element_count() < MAX_ELEMENTS {
                    active.push_undo();
                    active.diagram.nodes.push(CircuitNode::new(kind, snapped));
                    active.selection = Some(Selection::Node(active.diagram.nodes.len() - 1));
                    if matches!(kind, NodeKind::Box | NodeKind::Circle | NodeKind::Text) {
                        active.focus_label = true;
                    }
                    active.sync_latex_and_emit(outcome);
                } else {
                    outcome.status = Some(("Maximum diagram element limit reached".into(), true));
                }
            }
            CircuitTool::Component(kind) => {
                if let Some(from) = active.pending_start.take() {
                    if dist(from, snapped) >= active.grid_step * 0.45 {
                        if active.diagram.element_count() < MAX_ELEMENTS {
                            active.push_undo();
                            active
                                .diagram
                                .components
                                .push(CircuitComponent::new(kind, from, snapped));
                            active.selection =
                                Some(Selection::Component(active.diagram.components.len() - 1));
                            if ui.input(|i| i.modifiers.shift) {
                                active.pending_start = Some(snapped);
                            }
                            active.sync_latex_and_emit(outcome);
                        } else {
                            outcome.status =
                                Some(("Maximum diagram element limit reached".into(), true));
                        }
                    } else {
                        active.pending_start = Some(from);
                    }
                } else {
                    active.pending_start = Some(snapped);
                }
            }
            CircuitTool::Pan => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Hit Testing & Theme-Matched Vector Painting
// ---------------------------------------------------------------------------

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

fn hit_test(diagram: &CircuitDiagram, world: [f32; 2], zoom: f32) -> Option<Selection> {
    let threshold = (18.0 / zoom).max(0.32);
    let mut best: Option<(f32, Selection)> = None;

    for (idx, node) in diagram.nodes.iter().enumerate() {
        let radius = match node.kind {
            NodeKind::OpAmp | NodeKind::Box => 0.85,
            k if k.is_logic_gate() => 0.78,
            NodeKind::Npn | NodeKind::Nmos | NodeKind::Circle => 0.60,
            _ => threshold,
        };
        let d = dist(world, node.pos);
        if d <= radius && best.is_none_or(|(best_d, _)| d < best_d) {
            best = Some((d, Selection::Node(idx)));
        }
    }

    for (idx, comp) in diagram.components.iter().enumerate() {
        let d = dist_to_segment(world, comp.from, comp.to);
        let limit = if comp.kind == ComponentKind::Wire {
            threshold * 0.85
        } else {
            threshold.max(0.38)
        };
        if d <= limit && best.is_none_or(|(best_d, _)| d < best_d) {
            best = Some((d, Selection::Component(idx)));
        }
    }

    best.map(|(_, sel)| sel)
}

fn paint_grid(
    painter: &egui::Painter,
    rect: Rect,
    center: [f32; 2],
    zoom: f32,
    step: f32,
    visuals: &egui::Visuals,
) {
    let step = if step > 0.0 && step * zoom >= 12.0 {
        step
    } else {
        1.0
    };
    let half_w = rect.width() * 0.5 / zoom;
    let half_h = rect.height() * 0.5 / zoom;
    let min_x = ((center[0] - half_w) / step).floor() as i32;
    let max_x = ((center[0] + half_w) / step).ceil() as i32;
    let min_y = ((center[1] - half_h) / step).floor() as i32;
    let max_y = ((center[1] + half_h) / step).ceil() as i32;

    if (max_x - min_x).abs() > 140 || (max_y - min_y).abs() > 140 {
        return;
    }

    let ink = visuals.weak_text_color();
    let minor_color = Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 34);
    let major_color = Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 74);
    let axis_color = Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 42);

    let ox = rect.center().x + (0.0 - center[0]) * zoom;
    let oy = rect.center().y - (0.0 - center[1]) * zoom;
    if (rect.min.x..=rect.max.x).contains(&ox) {
        painter.line_segment(
            [Pos2::new(ox, rect.min.y), Pos2::new(ox, rect.max.y)],
            Stroke::new(1.0_f32, axis_color),
        );
    }
    if (rect.min.y..=rect.max.y).contains(&oy) {
        painter.line_segment(
            [Pos2::new(rect.min.x, oy), Pos2::new(rect.max.x, oy)],
            Stroke::new(1.0_f32, axis_color),
        );
    }

    for ix in min_x..=max_x {
        let wx = ix as f32 * step;
        let sx = rect.center().x + (wx - center[0]) * zoom;
        let major_x = (wx - wx.round()).abs() < 1e-3;
        for iy in min_y..=max_y {
            let wy = iy as f32 * step;
            let sy = rect.center().y - (wy - center[1]) * zoom;
            let major = major_x && (wy - wy.round()).abs() < 1e-3;
            painter.circle_filled(
                Pos2::new(sx, sy),
                if major { 1.4 } else { 0.85 },
                if major { major_color } else { minor_color },
            );
        }
    }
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
    let accent = visuals.hyperlink_color;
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
                let font_px = (*size * scale).clamp(10.0, 22.0);
                painter.text(
                    to_screen(*pos),
                    anchor,
                    text,
                    egui::FontId::proportional(font_px),
                    stroke_color(*style),
                );
            }
        }
    }
}
