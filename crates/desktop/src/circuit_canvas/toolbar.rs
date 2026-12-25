//! Compact controls shared by the full and narrow inline editor.
use super::*;
use crate::widgets::{self, Icon};

fn glyph(ui: &mut egui::Ui, tool: CircuitTool, text: &str, hint: &str, active: &mut ActiveCircuit) {
    let selected = active.tool == tool;
    let wide = !text.is_empty();
    let (r, response) = ui.allocate_exact_size(
        Vec2::new(if wide { 69. } else { 29. }, 28.),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, hint)
    });
    let v = ui.visuals();
    let accent = selection_color(v);
    let ink = if selected { accent } else { v.text_color() };
    let painter = ui.painter();
    if selected || response.hovered() || response.has_focus() {
        painter.rect_filled(
            r,
            6.,
            crate::theme::surface(v.panel_fill, ink, if selected { 0.13 } else { 0.06 }),
        );
    }
    let center = Pos2::new(r.left() + 14.5, r.center().y);
    let pt = |x, y| center + Vec2::new(x, y);
    let stroke = Stroke::new(1.55_f32, ink);
    match tool {
        CircuitTool::Select => {
            painter.add(egui::Shape::line(
                vec![
                    pt(-5., -7.),
                    pt(6., 0.),
                    pt(1., 1.),
                    pt(4., 6.),
                    pt(1., 7.),
                    pt(-2., 2.),
                    pt(-5., 5.),
                    pt(-5., -7.),
                ],
                stroke,
            ));
        }
        CircuitTool::Pan => {
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let end = center + 7. * d;
                let side = d.rot90() * 2.5;
                painter.line_segment([center, end], stroke);
                painter.add(egui::Shape::line(
                    vec![end - d * 2.5 + side, end, end - d * 2.5 - side],
                    stroke,
                ));
            }
        }
        CircuitTool::Delete => widgets::draw(
            ui,
            Rect::from_center_size(center, Vec2::splat(16.)),
            Icon::Trash,
            ink,
        ),
        _ => {
            painter.add(egui::Shape::line(
                vec![pt(-4., 5.), pt(0., 5.), pt(0., -5.), pt(4., -5.)],
                stroke,
            ));
            for p in [pt(-6., 5.), pt(6., -5.)] {
                painter.circle_stroke(p, 2., stroke);
            }
        }
    }
    if wide {
        painter.text(
            pt(11., 0.),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(12.),
            ink,
        );
    }
    if response
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        active.tool = tool;
        active.pending_start = None;
    }
}

fn history(ui: &mut egui::Ui, redo: bool, enabled: bool) -> bool {
    let hint = if redo {
        "Redo  ·  Ctrl/Cmd+Shift+Z"
    } else {
        "Undo  ·  Ctrl/Cmd+Z"
    };
    let (rect, response) = ui.allocate_exact_size(
        Vec2::splat(27.),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, hint));
    let p = ui.painter();
    let ink = ui.visuals().text_color();
    if enabled && response.hovered() {
        p.rect_filled(rect, 5., ui.visuals().faint_bg_color);
    }
    let stroke = Stroke::new(
        1.55_f32,
        if enabled {
            ink
        } else {
            ink.gamma_multiply(0.3)
        },
    );
    let pt = |x: f32, y| rect.center() + Vec2::new(if redo { -x } else { x }, y);
    p.add(egui::Shape::line(
        vec![pt(-2., -7.), pt(-6., -3.), pt(-2., 1.)],
        stroke,
    ));
    p.add(egui::Shape::line(
        vec![
            pt(-6., -3.),
            pt(2., -3.),
            pt(4., -2.5),
            pt(5.5, -1.),
            pt(6., 1.),
            pt(5.5, 3.),
            pt(4., 4.5),
            pt(2., 5.),
            pt(-1., 5.),
        ],
        stroke,
    ));
    response.on_hover_text(hint).clicked() && enabled
}

pub(super) fn tools(
    ui: &mut egui::Ui,
    active: &mut ActiveCircuit,
    outcome: &mut CircuitOutcome,
    rail: bool,
) {
    let w = ui.available_width();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        ui.spacing_mut().button_padding = Vec2::new(7., 4.);
        let wide = w > 515.;
        glyph(
            ui,
            CircuitTool::Select,
            if wide { "Select" } else { "" },
            "Select and move  ·  V",
            active,
        );
        glyph(
            ui,
            CircuitTool::Component(ComponentKind::Wire),
            if wide { "Wire" } else { "" },
            "Draw wire  ·  W",
            active,
        );
        glyph(ui, CircuitTool::Pan, "", "Pan  ·  H", active);
        glyph(ui, CircuitTool::Delete, "", "Delete tool  ·  X", active);
        if !rail {
            let label = match active.tool {
                CircuitTool::Component(kind) if kind != ComponentKind::Wire => kind.label(),
                CircuitTool::Node(kind) => kind.label(),
                _ => "Symbols",
            };
            ui.menu_button(RichText::new(label).small(), |ui| {
                ui.set_width(184.);
                show_symbols(ui, active, 184., 235., true);
            });
        }
        ui.separator();
        if history(ui, false, !active.undo.is_empty()) {
            active.undo(outcome);
        }
        if history(ui, true, !active.redo.is_empty()) {
            active.redo(outcome);
        }
        let roomy = w > 440.;
        if roomy && active.can_check() {
            ui.toggle_value(&mut active.show_check, RichText::new("Check").small())
                .on_hover_text("Find wiring problems and solve the DC voltages and currents");
        }
        let menus = |ui: &mut egui::Ui| {
            ui.menu_button(RichText::new("View").small(), |ui| {
                if !roomy && active.can_check() {
                    ui.checkbox(&mut active.show_check, "Check and solve");
                }
                ui.checkbox(&mut active.show_grid, "Show grid");
                ui.checkbox(&mut active.show_details, "Show all pin labels")
                    .on_hover_text("Otherwise repeated pin captions appear as you zoom in.");
                ui.checkbox(&mut active.tall, "Tall canvas");
                ui.checkbox(&mut active.hide_rail, "Compact symbols");
                ui.separator();
                ui.weak("Grid");
                for (grid, name) in Grid::OPTIONS {
                    ui.selectable_value(&mut active.grid, grid, name);
                }
                ui.separator();
                ui.weak("Step (cm)");
                for step in [0.1_f32, 0.25, 0.5, 1., 2.] {
                    ui.selectable_value(&mut active.grid_step, step, fmt_coord(step));
                }
            });
            ui.menu_button(RichText::new("Snap").small(), |ui| {
                ui.checkbox(&mut active.snap_pins, "Pins and wires");
                ui.checkbox(&mut active.snap_grid, "Snap to grid");
                ui.checkbox(&mut active.connected, "Keep wires connected");
                ui.separator();
                ui.weak("Wire route  ·  Space");
                for (route, name) in routes() {
                    ui.selectable_value(&mut active.route, route, name);
                }
            });
            if matches!(active.tool, CircuitTool::Component(ComponentKind::Wire)) && w > 515. {
                let name = match active.route {
                    Route::Horizontal => "Horizontal first",
                    Route::Vertical => "Vertical first",
                    Route::Direct => "Straight",
                };
                ui.menu_button(RichText::new(name).small(), |ui| {
                    for (route, label) in routes() {
                        if ui
                            .selectable_value(&mut active.route, route, label)
                            .changed()
                        {
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("Space cycles wire routes");
            }
        };
        if ui.available_width() > 105. {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), menus);
        } else {
            ui.scope(menus);
        }
    });
}

fn routes() -> [(Route, &'static str); 3] {
    [
        (Route::Horizontal, "Horizontal first"),
        (Route::Vertical, "Vertical first"),
        (Route::Direct, "Straight"),
    ]
}

pub(super) fn status(ui: &mut egui::Ui, active: &mut ActiveCircuit, cursor: Option<[f32; 2]>) {
    let hint = match active.tool {
        CircuitTool::Select => {
            "Drag to move or box-select  ·  Shift adds  ·  Double-click to label"
        }
        CircuitTool::Pan => "Drag to pan  ·  Ctrl + scroll to zoom",
        CircuitTool::Delete => "Click to delete  ·  Esc to cancel",
        CircuitTool::Component(ComponentKind::Wire) if active.pending_start.is_some() => {
            "Click to finish  ·  Shift to continue"
        }
        CircuitTool::Component(ComponentKind::Wire) => "Connect two pins  ·  Space changes route",
        CircuitTool::Component(_) => "Drag or click two endpoints",
        CircuitTool::Node(_) => "Click to place  ·  Esc to cancel",
    };
    let w = ui.available_width();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        ui.spacing_mut().button_padding = Vec2::new(7., 3.);
        if w > 320. {
            let text = if w < 490. {
                match active.tool {
                    CircuitTool::Select => "Select",
                    CircuitTool::Pan => "Pan",
                    CircuitTool::Delete => "Delete",
                    CircuitTool::Component(k) => k.label(),
                    CircuitTool::Node(k) => k.label(),
                }
            } else {
                hint
            };
            ui.label(RichText::new(text).weak().small())
                .on_hover_text(hint);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::toggle_icon(ui, active.tall, Icon::Expand, "Toggle tall canvas").clicked() {
                active.tall = !active.tall;
            }
            if ui
                .button(RichText::new("Fit").small())
                .on_hover_text("Fit diagram  ·  F")
                .clicked()
            {
                active.needs_fit = true;
            }
            if ui.button("+").on_hover_text("Zoom in").clicked() {
                active.zoom = (active.zoom * 1.2).min(240.);
            }
            ui.label(RichText::new(format!("{:.0}%", active.zoom * 100. / 60.)).small());
            if ui.button("−").on_hover_text("Zoom out").clicked() {
                active.zoom = (active.zoom / 1.2).max(0.1);
            }
            if ui.available_width() > 135.
                && let Some([x, y]) = cursor
            {
                ui.label(
                    RichText::new(format!("{}, {} cm", fmt_coord(x), fmt_coord(y)))
                        .small()
                        .weak(),
                );
            }
        });
    });
}
