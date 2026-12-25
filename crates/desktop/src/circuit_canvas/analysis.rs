//! The check panel: wiring problems and the DC operating point, drawn over the schematic.
use super::*;
use flowstate_domain::circuit_check::{self, Issue, Operating, Severity};

/// Results for one version of the source, so nothing is solved twice.
pub(super) struct Analysis {
    source: String,
    issues: Vec<Issue>,
    solved: Result<Operating, Issue>,
}

fn color(ui: &egui::Ui, severity: Severity) -> Color32 {
    match severity {
        Severity::Error => ui.visuals().error_fg_color,
        Severity::Warning => crate::theme::IMPORTANT,
        Severity::Note => ui.visuals().weak_text_color(),
    }
}

impl ActiveCircuit {
    /// Only drawings with electrical parts have something to solve.
    pub(super) fn can_check(&self) -> bool {
        self.diagram
            .components
            .iter()
            .any(|c| c.kind.is_circuit_only())
    }

    pub(super) fn refresh_analysis(&mut self) {
        if !self.show_check || !self.can_check() {
            self.analysis = None;
        } else if self
            .analysis
            .as_ref()
            .is_none_or(|a| a.source != self.latex_buffer)
            && self.drag.is_none()
        {
            self.analysis = Some(Analysis {
                source: self.latex_buffer.clone(),
                issues: circuit_check::check(&self.diagram),
                solved: circuit_check::solve(&self.diagram),
            });
        }
    }
}

/// Net voltages and problem markers over the drawing.
pub(super) fn overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    active: &ActiveCircuit,
    to_screen: impl Fn([f32; 2]) -> Pos2,
) {
    let Some(analysis) = &active.analysis else {
        return;
    };
    if active.drag.is_some() {
        return;
    }
    if let Ok(result) = &analysis.solved {
        let accent = selection_color(ui.visuals());
        let mut taken: Vec<Rect> = Vec::new();
        for (point, volts) in &result.nets {
            let galley = painter.layout_no_wrap(
                circuit_check::engineering(*volts, "V"),
                egui::FontId::proportional(11.),
                accent,
            );
            // Keep the badges off each other when nets sit close together.
            let mut rect = Rect::from_min_size(
                to_screen(*point) + Vec2::new(7., -galley.size().y - 9.),
                galley.size() + Vec2::new(8., 4.),
            );
            while taken.iter().any(|other| other.intersects(rect)) {
                rect = rect.translate(Vec2::new(0., -rect.height() - 2.));
            }
            taken.push(rect);
            painter.rect(
                rect,
                4.,
                crate::theme::surface(ui.visuals().panel_fill, accent, 0.1),
                Stroke::new(1.0_f32, accent.gamma_multiply(0.5)),
                egui::StrokeKind::Inside,
            );
            painter.galley(rect.min + Vec2::new(4., 2.), galley, accent);
        }
    }
    for issue in &analysis.issues {
        if issue.severity != Severity::Note {
            painter.circle_stroke(
                to_screen(issue.at),
                10.,
                Stroke::new(2.0_f32, color(ui, issue.severity)),
            );
        }
    }
}

pub(super) fn panel(ui: &mut egui::Ui, active: &mut ActiveCircuit) {
    let Some(analysis) = &active.analysis else {
        return;
    };
    let mut focus = None;
    let mut select = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(10, 8))
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(6)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let solved_error = analysis.solved.as_ref().err();
            let problems = analysis
                .issues
                .iter()
                .filter(|issue| issue.severity != Severity::Note)
                .count();
            ui.label(
                RichText::new(match problems {
                    0 => "Wiring looks complete".to_owned(),
                    1 => "1 wiring problem".to_owned(),
                    n => format!("{n} wiring problems"),
                })
                .small()
                .strong(),
            );
            let rows = (analysis.issues.iter().map(|issue| (issue, issue.severity)))
                // Something the solver still needs is a next step, not a fault.
                .chain(solved_error.map(|issue| (issue, Severity::Note)));
            for (issue, severity) in rows.take(12) {
                let text = RichText::new(&issue.message)
                    .small()
                    .color(color(ui, severity));
                if ui
                    .add(egui::Button::new(text).frame(false))
                    .on_hover_text("Show on the canvas")
                    .clicked()
                {
                    focus = Some(issue.at);
                }
            }
            if let Ok(result) = &analysis.solved {
                ui.add_space(4.);
                ui.label(RichText::new("DC operating point").small().strong());
                egui::ScrollArea::vertical()
                    .id_salt(("circuit-readings", active.block_index))
                    .max_height(150.)
                    .show(ui, |ui| {
                        egui::Grid::new(("circuit-dc", active.block_index))
                            .num_columns(4)
                            .spacing([18., 3.])
                            .striped(true)
                            .show(ui, |ui| {
                                for reading in &result.parts {
                                    let part = &active.diagram.components[reading.component];
                                    let label = circuitikz::display_label(&part.label);
                                    let name = if label.is_empty() {
                                        part.kind.label().to_owned()
                                    } else {
                                        format!("{} {label}", part.kind.label())
                                    };
                                    let name = name.replace(['{', '}'], "");
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new(name).small())
                                                .frame(false),
                                        )
                                        .clicked()
                                    {
                                        select = Some(reading.component);
                                    }
                                    for (value, unit) in [
                                        (reading.volts.abs(), "V"),
                                        (reading.amps.abs(), "A"),
                                        ((reading.volts * reading.amps).abs(), "W"),
                                    ] {
                                        ui.label(
                                            RichText::new(circuit_check::engineering(value, unit))
                                                .small()
                                                .monospace(),
                                        );
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                if !result.assumptions.is_empty() {
                    ui.label(
                        RichText::new(format!("{}.", result.assumptions.join(". ")))
                            .small()
                            .weak(),
                    );
                }
            }
        });
    if let Some(at) = focus {
        active.center = at;
    }
    if let Some(index) = select {
        active.pick(Some(Selection::Component(index)));
    }
}
