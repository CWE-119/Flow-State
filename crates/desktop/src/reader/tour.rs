//! Read the built-in example without adding a note, revision or tab to the workspace.
use super::{
    Action, App, CCursor, CCursorRange, Document, Page, RichText, heading_key, pane_id, shortcuts,
    theme,
};
use eframe::egui;
use std::{collections::HashSet, sync::OnceLock};

/// The tour can open over an active draft. Give it its own folds and jump target.
#[derive(Default)]
pub(super) struct Tour {
    jump: Option<usize>,
    collapsed: HashSet<usize>,
    top: bool,
    section: Option<usize>,
}

const TITLE: &str = "Editor tour";
const SOURCE: &str = include_str!("../../assets/editor-tour.md");

fn example() -> &'static Document {
    static DOC: OnceLock<Document> = OnceLock::new();
    DOC.get_or_init(|| Document::parse(SOURCE))
}

impl App {
    pub(crate) fn open_editor_tour(&mut self, section: Option<&str>) {
        let jump = section.and_then(|name| {
            example()
                .headings()
                .find(|(_, _, title)| *title == name)
                .map(|(index, _, _)| index)
        });
        self.reader.tour.jump = jump;
        self.reader.tour.top = jump.is_none();
        self.page = Page::Tour;
    }

    pub(crate) fn start_editor_tour_copy(&mut self) {
        if !self.can_replace_editor() {
            self.fail("Save the current note before starting the editor tour");
            return;
        }
        let folder = (self.page == Page::Notes && self.has_editor)
            .then_some(self.editor.folder_id)
            .flatten();
        let mut title = TITLE.to_owned();
        let mut number = 1;
        while self
            .workspace
            .notes
            .iter()
            .any(|note| note.folder_id == folder && note.title == title)
        {
            number += 1;
            title = format!("{} {number}", TITLE);
        }
        let start = (self.page == Page::Tour)
            .then_some(self.reader.tour.section)
            .flatten()
            .and_then(|index| example().headings().find(|(id, _, _)| *id == index))
            .and_then(|(_, level, title)| {
                SOURCE.find(&format!("{} {title}\n", "#".repeat(usize::from(level))))
            })
            .map_or(0, |byte| SOURCE[..byte].chars().count());
        self.open_note_in_folder(0, folder);
        self.editor.title = title;
        self.editor.content = SOURCE.into();
        self.focus_title = false;
        // Start at the example the user is viewing, even with Unicode above it.
        let mut state = egui::text_edit::TextEditState::default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(start))));
        state.store(&self.reader.ctx, pane_id().with("source"));
        self.reader.blocks.scroll_to_cursor = start != 0;
        self.changed();
    }

    pub(crate) fn library(&mut self, ui: &mut egui::Ui) {
        let doc = example();
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(20, 10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.page == Page::Tour {
                        if ui.button("Features").clicked() {
                            if self.history.last() == Some(&Page::Features) {
                                self.go_back();
                            } else {
                                self.page = Page::Features;
                            }
                        }
                        Self::outline_menu(ui, doc, "Jump to", &mut self.reader.tour.jump);
                        self.copy_tour_button(ui);
                        return;
                    }
                    if ui.available_width() > 450. {
                        ui.heading("Notes");
                        ui.add_space(8.);
                    }
                    if ui
                        .button("New note")
                        .on_hover_text(shortcuts::hint(ui.ctx(), Action::NewNote))
                        .clicked()
                    {
                        self.open_note(0);
                    }
                    if ui
                        .button("Open note")
                        .on_hover_text(shortcuts::hint(ui.ctx(), Action::OpenNote))
                        .clicked()
                    {
                        self.open_palette(true);
                    }
                    if ui.button("Templates").clicked() {
                        self.page = Page::Templates;
                    }
                    if self
                        .workspace
                        .notes
                        .iter()
                        .any(|note| !note.last_viewed_at.is_empty())
                    {
                        ui.menu_button("Recent", |ui| {
                            let mut recent: Vec<_> = self
                                .workspace
                                .notes
                                .iter()
                                .filter(|note| !note.last_viewed_at.is_empty())
                                .collect();
                            recent.sort_unstable_by(|a, b| b.last_viewed_at.cmp(&a.last_viewed_at));
                            for note in recent.into_iter().take(6) {
                                if ui.button(&note.title).clicked() {
                                    let id = note.id;
                                    ui.close();
                                    self.open_note(id);
                                    break;
                                }
                            }
                        });
                    }
                });
            });
        ui.add(egui::Separator::default().spacing(1.));
        let mut tops = Vec::new();
        let mut area = egui::ScrollArea::vertical()
            .id_salt("editor-tour")
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.reader.tour.top) {
            area = area.vertical_scroll_offset(0.);
        }
        let style = self.reader.style;
        let pattern = self.reader.paper;
        let scroll = crate::paper::page(
            ui,
            &style,
            Some(pattern),
            pattern == crate::paper::Pattern::Cornell || doc.has_side_notes(),
            area,
            |ui| tops = self.tour_body(ui, doc),
        );
        let outline = self.outline_rail(
            ui.ctx(),
            doc,
            &tops,
            super::outline::Outline {
                id: egui::Id::new("tour-outline"),
                view: scroll.inner_rect,
                title: TITLE,
                tabs: false,
                paper: style.sheet,
            },
        );
        self.reader.tour.section = tops
            .iter()
            .rev()
            .find(|(_, top)| *top <= scroll.inner_rect.top() + 50.)
            .map(|(index, _)| *index);
        if let Some(super::outline::OutlineAction::Jump(index)) = outline {
            self.reader.tour.jump = Some(index);
            ui.ctx().request_repaint();
        }
    }

    fn copy_tour_button(&mut self, ui: &mut egui::Ui) {
        let ink = ui.visuals().text_color();
        let paper = ui.visuals().panel_fill;
        if ui
            .add(egui::Button::new(RichText::new("Edit a copy").color(paper)).fill(ink))
            .clicked()
        {
            self.start_editor_tour_copy();
        }
    }

    /// Draws the tour and returns where its headings are on screen.
    fn tour_body(&mut self, ui: &mut egui::Ui, doc: &Document) -> Vec<(usize, f32)> {
        let compact = ui.available_width() < 540.;
        ui.add_space(if compact { 16. } else { 30. });
        theme::tracking(ui, "FLOWSTATE", 11., 1.3);
        ui.label(theme::display(TITLE, if compact { 30. } else { 44. }));
        if self.page != Page::Tour {
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui| {
                self.copy_tour_button(ui);
                Self::outline_menu(ui, doc, "Jump to", &mut self.reader.tour.jump);
                if ui.button("Features").clicked() {
                    self.page = Page::Features;
                }
                if ui
                    .button("Capture handwriting")
                    .on_hover_text(shortcuts::hint(ui.ctx(), Action::Handwriting))
                    .clicked()
                {
                    self.page = Page::Handwriting;
                }
            });
        }
        ui.add_space(16.);
        let jump = self.reader.tour.jump.take();
        let plain = self.reader.plain_headings;
        let caps = crate::document::RenderCapabilities {
            style: self.reader.style,
            cue: self.reader.paper == crate::paper::Pattern::Cornell,
            ..Default::default()
        };
        let collapsed = &mut self.reader.tour.collapsed;
        let (target, tops) = crate::document::heading_positions(|| {
            doc.show_with_circuit(ui, collapsed, jump, true, !plain, caps, None)
        });
        if let Some(section) = target.as_deref().and_then(|s| s.strip_prefix('#')) {
            let key = heading_key(section);
            self.reader.tour.jump = doc
                .headings()
                .find(|(_, _, title)| heading_key(title) == key)
                .map(|(index, _, _)| index);
            ui.ctx().request_repaint();
        } else if let Some(equation) = target
            .as_deref()
            .and_then(|s| s.strip_prefix(crate::document::TUTOR_LINK))
        {
            self.assistant.scope = crate::assistant::Scope::None;
            self.assistant.prompt = format!("{}\n\n$ {} $", crate::assistant::TUTOR_HINT, equation);
            self.assistant.open = true;
        } else if target
            .as_deref()
            .is_some_and(|s| s.starts_with(crate::cad::APPLY_LINK))
        {
            self.info("Choose Edit a copy to write CAD values into a note.");
        }
        ui.add_space(32.);
        tops
    }
}
