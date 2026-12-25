//! A slim outline at the edge of a note: one dash per heading, the current section
//! brighter. Hovering it opens the sections and open tabs, to jump between them.
use super::{App, Document};
use eframe::egui::{self, Pos2, Rect, RichText, Sense, Vec2};

/// Where an outline goes and what its panel lists.
pub(super) struct Outline<'a> {
    pub id: egui::Id,
    /// The visible part of the page.
    pub view: Rect,
    pub title: &'a str,
    /// List the other open notes and "New tab…".
    pub tabs: bool,
    /// The colour of the paper the rail lies on, if it isn't the app's own background.
    pub paper: Option<[u8; 3]>,
}

/// What the reader picked in the outline.
pub(super) enum OutlineAction {
    Jump(usize),
    Open(i64),
    NewTab,
}

/// The heading whose section is at the top of the view: the last one that has
/// scrolled above a line a quarter of the way down.
fn current_heading(headings: &[(usize, u8, &str)], tops: &[(usize, f32)], view: Rect) -> usize {
    let probe = view.top() + view.height() * 0.25;
    tops.iter()
        .take_while(|(_, top)| *top <= probe)
        .last()
        .or(tops.first())
        .map(|(index, _)| *index)
        .unwrap_or(headings[0].0)
}

fn dash_width(level: u8) -> f32 {
    match level {
        1 => 16.,
        2 => 12.,
        3 => 9.,
        _ => 6.,
    }
}

impl App {
    /// Draws the outline at the right edge of `place.view`. `tops` are the headings'
    /// screen positions from this frame.
    pub(super) fn outline_rail(
        &self,
        ctx: &egui::Context,
        doc: &Document,
        tops: &[(usize, f32)],
        place: Outline<'_>,
    ) -> Option<OutlineAction> {
        let Outline {
            id,
            view,
            title,
            tabs,
            paper,
        } = place;
        let headings: Vec<(usize, u8, &str)> = doc.headings().collect();
        if headings.len() < 2 || view.width() < 420. || view.height() < 160. {
            return None;
        }
        let current = current_heading(&headings, tops, view);
        let step = (view.height() * 0.6 / headings.len() as f32).clamp(3., 8.);
        let size = Vec2::new(26., headings.len() as f32 * step + 12.);
        let corner = Pos2::new(
            view.right() - size.x - 6.,
            (view.center().y - size.y / 2.).max(view.top() + 8.),
        );
        let mut action = None;
        let rail = egui::Area::new(id.with("rail"))
            .order(egui::Order::Middle)
            .fixed_pos(corner)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                let (ink, weak) = match paper {
                    Some(paper) => {
                        let colors = crate::paper::palette(ui.visuals(), crate::paper::rgb(paper));
                        (colors.foreground, colors.muted_text)
                    }
                    None => (ui.visuals().text_color(), ui.visuals().weak_text_color()),
                };
                let faint = weak.gamma_multiply(0.7);
                for (row, (index, level, _)) in headings.iter().enumerate() {
                    let y = rect.top() + 6. + (row as f32 + 0.5) * step;
                    let width = dash_width(*level);
                    let active = *index == current;
                    ui.painter().line_segment(
                        [
                            Pos2::new(rect.right() - 4. - width, y),
                            Pos2::new(rect.right() - 4., y),
                        ],
                        egui::Stroke::new(
                            if active { 2.5_f32 } else { 1.5 },
                            if active { ink } else { faint },
                        ),
                    );
                }
                // Clicking a dash goes straight to its heading.
                if response.clicked()
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    let row = ((pointer.y - rect.top() - 6.) / step).floor();
                    if row >= 0. {
                        action = headings
                            .get(row as usize)
                            .map(|(index, _, _)| OutlineAction::Jump(*index));
                    }
                }
                response
            })
            .inner;

        let panel_id = id.with("outline-panel");
        let last_panel: Option<Rect> = ctx.data(|data| data.get_temp(panel_id));
        let over_panel = ctx
            .pointer_hover_pos()
            .zip(last_panel)
            .is_some_and(|(pointer, panel)| panel.expand(12.).contains(pointer));
        if !rail.hovered() && !over_panel {
            ctx.data_mut(|data| data.remove::<Rect>(panel_id));
            return action;
        }
        let width = 280.;
        let height = (view.height() - 24.).min(520.);
        let top = (rail.rect.center().y - height / 2.).clamp(
            view.top() + 8.,
            (view.bottom() - height - 8.).max(view.top() + 8.),
        );
        let panel = egui::Area::new(panel_id)
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(rail.rect.left() - width - 4., top))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(width - 16.);
                    // Rows are about 22 points; show them all when they fit.
                    let rows = headings.len() + if tabs { self.tabs.open.len() + 2 } else { 0 };
                    let wanted = (rows as f32 * 22. + 30.).min(height - 16.);
                    egui::ScrollArea::vertical()
                        .max_height(wanted)
                        .min_scrolled_height(wanted)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if let Some(picked) =
                                self.outline_panel(ui, &headings, current, title, tabs)
                            {
                                action = Some(picked);
                            }
                        });
                });
            });
        ctx.data_mut(|data| data.insert_temp(panel_id, panel.response.rect));
        action
    }

    fn outline_panel(
        &self,
        ui: &mut egui::Ui,
        headings: &[(usize, u8, &str)],
        current: usize,
        title: &str,
        tabs: bool,
    ) -> Option<OutlineAction> {
        let mut action = None;
        let ink = ui.visuals().text_color();
        let weak = ui.visuals().weak_text_color();
        ui.spacing_mut().item_spacing.y = 2.;
        ui.spacing_mut().interact_size.y = 20.;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("⏷ {title}")).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(headings.len().to_string())
                        .small()
                        .color(weak),
                );
            });
        });
        let base = headings
            .iter()
            .map(|(_, level, _)| *level)
            .min()
            .unwrap_or(1);
        for (index, level, heading) in headings {
            let active = *index == current;
            let indent = 14. + f32::from(level - base) * 12.;
            let row = ui
                .horizontal(|ui| {
                    ui.add_space(indent);
                    ui.add(
                        egui::Label::new(RichText::new(*heading).color(if active {
                            ink
                        } else {
                            weak
                        }))
                        .truncate()
                        .sense(Sense::click()),
                    )
                })
                .inner;
            let rect = row.rect.expand2(Vec2::new(4., 1.));
            if row.hovered() {
                ui.painter()
                    .rect_filled(rect, 4., ui.visuals().faint_bg_color);
            }
            if active {
                // `rect` starts at the text; the marker sits in the indent before it.
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left() - 6., rect.top() + 2.),
                        Pos2::new(rect.left() - 6., rect.bottom() - 2.),
                    ],
                    egui::Stroke::new(2_f32, ink),
                );
            }
            if row.clicked() {
                action = Some(OutlineAction::Jump(*index));
            }
        }
        if tabs {
            let others: Vec<(i64, &str)> = self
                .tabs
                .open
                .iter()
                .filter(|id| **id != self.editor.id)
                .filter_map(|id| {
                    self.workspace
                        .notes
                        .iter()
                        .find(|note| note.id == *id)
                        .map(|note| (note.id, note.title.as_str()))
                })
                .collect();
            for (id, title) in others {
                if ui
                    .add(
                        egui::Label::new(RichText::new(format!("⏵ {title}")).color(weak))
                            .truncate()
                            .sense(Sense::click()),
                    )
                    .on_hover_text("Switch to this tab")
                    .clicked()
                {
                    action = Some(OutlineAction::Open(id));
                }
            }
            ui.add_space(4.);
            if ui
                .add(
                    egui::Label::new(RichText::new("+  New tab…").color(weak))
                        .sense(Sense::click()),
                )
                .on_hover_text("Open another note in a tab")
                .clicked()
            {
                action = Some(OutlineAction::NewTab);
            }
        }
        action
    }

    pub(super) fn apply_outline(&mut self, ctx: &egui::Context, action: Option<OutlineAction>) {
        match action {
            Some(OutlineAction::Jump(index)) => {
                self.reader.jump = Some(index);
                ctx.request_repaint();
            }
            Some(OutlineAction::Open(id)) => self.open_note(id),
            Some(OutlineAction::NewTab) => self.open_palette(true),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_section_is_the_last_heading_scrolled_past() {
        let headings = [(0, 1, "A"), (4, 2, "B"), (9, 2, "C")];
        let view = Rect::from_min_size(Pos2::new(0., 100.), Vec2::new(800., 400.));
        // Probe line at 200.
        assert_eq!(
            current_heading(&headings, &[(0, 120.), (4, 260.), (9, 500.)], view),
            0
        );
        assert_eq!(
            current_heading(&headings, &[(0, -300.), (4, 150.), (9, 420.)], view),
            4
        );
        assert_eq!(current_heading(&headings, &[(4, 300.), (9, 420.)], view), 4);
        assert_eq!(current_heading(&headings, &[], view), 0);
    }
}
