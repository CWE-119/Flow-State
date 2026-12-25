//! Note tabs, a second note side by side, and reopening where you left off.

use crate::{app::App, document::Document, theme, widgets};
use eframe::egui::{self, Pos2, Rect, RichText, Vec2};
use flowstate_application::Command;
use std::{collections::HashSet, sync::Arc};

/// Device setting with the open tabs and the active note: "3,8,12;8".
pub const SESSION_SETTING: &str = "ui.notes.session";
const MAX_TABS: usize = 10;

#[derive(Default)]
pub struct Tabs {
    pub open: Vec<i64>,
    /// A note shown read-only beside the editor.
    pub beside: Option<i64>,
    pub(crate) beside_doc: Option<(i64, i64, Arc<Document>)>,
    beside_collapsed: HashSet<usize>,
    /// Tabs and active note from the last session, applied once notes have loaded.
    restore: Option<(Vec<i64>, Option<i64>)>,
    saved: String,
}

impl Tabs {
    pub fn restore_from(&mut self, value: &str) {
        let (tabs, active) = value.split_once(';').unwrap_or((value, ""));
        let open = tabs
            .split(',')
            .filter_map(|id| id.trim().parse().ok())
            .take(MAX_TABS)
            .collect();
        self.saved = value.to_owned();
        self.restore = Some((open, active.trim().parse().ok()));
    }
}

enum TabAction {
    Open(i64),
    Close(i64),
    CloseOthers(i64),
    Beside(i64),
}

impl App {
    /// Opens the last session's note the first time the Notes page has nothing open.
    pub fn restore_session(&mut self) -> bool {
        if self.has_editor || self.workspace.notes.is_empty() {
            return false;
        }
        let Some((open, active)) = self.tabs.restore.take() else {
            return false;
        };
        let exists = |id: &i64| self.workspace.notes.iter().any(|note| note.id == *id);
        self.tabs.open = open.into_iter().filter(exists).collect();
        match active.filter(exists) {
            Some(id) => {
                self.open_note(id);
                true
            }
            None => false,
        }
    }

    /// Keeps the tab list in step with the open note and saves the session when it changes.
    fn sync_tabs(&mut self) {
        let live: HashSet<i64> = self.workspace.notes.iter().map(|note| note.id).collect();
        // A note opened before the saved session arrived: keep it, and the old tabs too.
        if self.has_editor
            && !live.is_empty()
            && let Some((open, _)) = self.tabs.restore.take()
        {
            for id in open {
                if live.contains(&id) && !self.tabs.open.contains(&id) {
                    self.tabs.open.push(id);
                }
            }
        }
        if !self.workspace.notes.is_empty() {
            self.tabs.open.retain(|id| live.contains(id));
            if self.tabs.beside.is_some_and(|id| !live.contains(&id)) {
                self.tabs.beside = None;
            }
        }
        if self.has_editor && self.editor.id != 0 && !self.tabs.open.contains(&self.editor.id) {
            self.tabs.open.push(self.editor.id);
            if self.tabs.open.len() > MAX_TABS {
                let active = self.editor.id;
                if let Some(oldest) = self.tabs.open.iter().position(|id| *id != active) {
                    self.tabs.open.remove(oldest);
                }
            }
        }
        if self.tabs.restore.is_some() {
            return;
        }
        let session = format!(
            "{};{}",
            self.tabs
                .open
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(","),
            if self.has_editor && self.editor.id != 0 {
                self.editor.id.to_string()
            } else {
                String::new()
            }
        );
        if session != self.tabs.saved {
            self.tabs.saved = session.clone();
            self.send(Command::SetSetting {
                key: SESSION_SETTING.into(),
                value: session,
            });
        }
    }

    pub fn note_tabs(&mut self, ui: &mut egui::Ui) {
        self.sync_tabs();
        if self.tabs.open.len() < 2 {
            return;
        }
        let mut action = None;
        let active = self.editor.id;
        let height = 32.;
        egui::ScrollArea::horizontal()
            .id_salt("note-tabs")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    for &id in &self.tabs.open {
                        let title = self
                            .workspace
                            .notes
                            .iter()
                            .find(|note| note.id == id)
                            .map_or("Untitled note", |note| note.title.as_str());
                        let title = if id == active {
                            self.editor.title.as_str()
                        } else {
                            title
                        };
                        if let Some(chosen) = tab(
                            ui,
                            id,
                            title,
                            id == active,
                            self.tabs.beside == Some(id),
                            height,
                        ) {
                            action = Some(chosen);
                        }
                    }
                });
            });
        match action {
            Some(TabAction::Open(id)) if id != self.editor.id => self.open_note(id),
            Some(TabAction::Close(id)) => {
                let index = self.tabs.open.iter().position(|tab| *tab == id);
                self.tabs.open.retain(|tab| *tab != id);
                if id == self.editor.id
                    && let Some(index) = index
                {
                    let next = self.tabs.open.get(index).or(self.tabs.open.last()).copied();
                    if let Some(next) = next {
                        self.open_note(next);
                    }
                }
            }
            Some(TabAction::CloseOthers(id)) => {
                self.tabs.open.retain(|tab| *tab == id);
                if id != self.editor.id {
                    self.open_note(id);
                }
            }
            Some(TabAction::Beside(id)) => self.open_beside(id),
            _ => {}
        }
    }

    pub fn open_beside(&mut self, id: i64) {
        self.tabs.beside = (self.tabs.beside != Some(id)).then_some(id);
        self.tabs.beside_collapsed.clear();
    }

    /// The note beside the editor, read-only; its links open in the main pane.
    pub fn beside_panel(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.tabs.beside else {
            return;
        };
        let Some(note) = self.workspace.notes.iter().find(|note| note.id == id) else {
            self.tabs.beside = None;
            return;
        };
        let (title, revision) = (note.title.clone(), note.revision);
        let width = ui.available_width();
        // Keep the reference accessible without squeezing the editor into a sliver.
        if width < 800. {
            let mut swap = false;
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 2))
                .fill(ui.visuals().faint_bg_color)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        theme::tracking(ui, "REFERENCE", 10., 1.);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::icon_button(ui, widgets::Icon::Close, "Close side view")
                                .clicked()
                            {
                                self.tabs.beside = None;
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    swap = ui
                                        .add(egui::Button::new(&title).truncate().frame(false))
                                        .on_hover_text("Switch to this reference note")
                                        .clicked();
                                },
                            );
                        });
                    });
                });
            if swap {
                self.swap_reference(id);
            }
            return;
        }
        let doc = match &self.tabs.beside_doc {
            Some((cached, cached_revision, doc))
                if *cached == id && *cached_revision == revision =>
            {
                doc.clone()
            }
            _ => {
                let doc = crate::reader::linked_document(
                    &note.content,
                    id,
                    &self.glossary.index,
                    &mut self.graph,
                    &self.workspace,
                    &self.explorer,
                );
                let doc = Arc::new(doc);
                self.tabs.beside_doc = Some((id, revision, doc.clone()));
                doc
            }
        };
        let mut link = None;
        let mut close = false;
        let mut swap = false;
        egui::SidePanel::right("note-beside")
            .resizable(true)
            .default_width(width * 0.45)
            .width_range(300.0..=(width - 400.).min(width * 0.7))
            .frame(egui::Frame::new())
            .show_inside(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                // The same bar as over the note itself, so both pages start at one height.
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 18,
                        right: 14,
                        top: 5,
                        bottom: 5,
                    })
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 34.),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                close = widgets::toggle_icon(
                                    ui,
                                    false,
                                    widgets::Icon::Close,
                                    "Close side view",
                                )
                                .clicked();
                                swap = ui
                                    .button("Edit")
                                    .on_hover_text(
                                        "Open this note in the editor and show the current one \
                                         here",
                                    )
                                    .clicked();
                                ui.with_layout(
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| theme::tracking(ui, "SIDE BY SIDE", 10., 1.0),
                                );
                            },
                        );
                    });
                ui.add(egui::Separator::default().spacing(1.));
                ui.spacing_mut().item_spacing.y = 8.;
                let style = self.reader.style;
                let highlight = !self.reader.plain_headings;
                // Beside the editor a reference stays plain too.
                let pattern = (!self.reader.editing).then_some(self.reader.paper);
                let cue = pattern == Some(crate::paper::Pattern::Cornell);
                let caps = crate::document::RenderCapabilities {
                    style,
                    cue,
                    ..crate::document::RenderCapabilities::from_plugins(&self.feature_plugins)
                };
                crate::paper::page(
                    ui,
                    &style,
                    pattern,
                    cue || doc.has_side_notes(),
                    egui::ScrollArea::vertical()
                        .id_salt(("beside-scroll", id))
                        .auto_shrink([false, false]),
                    |ui| {
                        ui.add_space(20.);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&title)
                                    .font(crate::note_style::heading_font(ui, style.size * 1.7)),
                            )
                            .wrap()
                            .selectable(true),
                        );
                        ui.add_space(8.);
                        link = doc.show_with_circuit(
                            ui,
                            &mut self.tabs.beside_collapsed,
                            None,
                            true,
                            highlight,
                            caps,
                            None,
                        );
                        ui.add_space(24.);
                    },
                );
            });
        if close {
            self.tabs.beside = None;
        } else if swap {
            self.swap_reference(id);
        }
        if let Some(destination) = link {
            self.follow_link(&destination, ui.ctx());
        }
    }

    fn swap_reference(&mut self, id: i64) {
        let current = (self.has_editor && self.editor.id != 0).then_some(self.editor.id);
        self.open_note(id);
        self.tabs.beside = current;
        self.tabs.beside_collapsed.clear();
    }
}

fn tab(
    ui: &mut egui::Ui,
    id: i64,
    title: &str,
    active: bool,
    beside: bool,
    height: f32,
) -> Option<TabAction> {
    let visuals = ui.visuals();
    let ink = if active {
        visuals.text_color()
    } else {
        visuals.weak_text_color()
    };
    let font = egui::FontId::proportional(13.);
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_owned(), font, ink);
    job.wrap.max_width = 170.;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let size = Vec2::new(galley.size().x + 44., height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let close_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 15., rect.center().y),
        Vec2::splat(18.),
    );
    let close = ui.interact(
        close_rect,
        egui::Id::new(("tab-close", id)),
        egui::Sense::click(),
    );
    let hot = ui.rect_contains_pointer(rect);
    let visuals = ui.visuals();
    let fill = if active {
        visuals.panel_fill
    } else if hot {
        theme::surface(visuals.panel_fill, visuals.text_color(), 0.06)
    } else {
        theme::surface(visuals.panel_fill, visuals.text_color(), 0.025)
    };
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::CornerRadius {
            nw: 6,
            ne: 6,
            sw: 0,
            se: 0,
        },
        fill,
    );
    if active {
        painter.hline(
            rect.x_range(),
            rect.top() + 1.,
            egui::Stroke::new(2.0_f32, visuals.hyperlink_color),
        );
    }
    let mut x = rect.left() + 12.;
    if beside {
        painter.circle_filled(
            Pos2::new(x + 2., rect.center().y),
            3.,
            visuals.hyperlink_color,
        );
        x += 9.;
    }
    painter.galley(
        Pos2::new(x, rect.center().y - galley.size().y * 0.5),
        galley,
        ink,
    );
    if active || hot {
        if close.hovered() {
            painter.circle_filled(
                close_rect.center(),
                9.,
                theme::surface(fill, visuals.text_color(), 0.12),
            );
        }
        let c = close_rect.center();
        let stroke = egui::Stroke::new(1.25_f32, ink);
        painter.line_segment([c + Vec2::new(-3.5, -3.5), c + Vec2::new(3.5, 3.5)], stroke);
        painter.line_segment([c + Vec2::new(-3.5, 3.5), c + Vec2::new(3.5, -3.5)], stroke);
    }
    let mut action = None;
    if close.on_hover_text("Close tab").clicked() || response.middle_clicked() {
        action = Some(TabAction::Close(id));
    } else if response.clicked() {
        action = Some(TabAction::Open(id));
    }
    response.on_hover_text(title).context_menu(|ui| {
        if ui
            .button(if beside {
                "Close side view"
            } else {
                "Open beside"
            })
            .clicked()
        {
            action = Some(TabAction::Beside(id));
            ui.close();
        }
        if ui.button("Close").clicked() {
            action = Some(TabAction::Close(id));
            ui.close();
        }
        if ui.button("Close others").clicked() {
            action = Some(TabAction::CloseOthers(id));
            ui.close();
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_restore_tabs_and_the_active_note() {
        let mut tabs = Tabs::default();
        tabs.restore_from("3, 8,x,12;8");
        assert_eq!(tabs.restore, Some((vec![3, 8, 12], Some(8))));
        tabs.restore_from(";");
        assert_eq!(tabs.restore, Some((vec![], None)));
    }
}
