//! Read the built-in example without adding a note, revision or tab to the workspace.
use super::{
    Action, App, CCursor, CCursorRange, Document, Page, RichText, heading_key, pane_id,
    reading_column, shortcuts, theme,
};
use eframe::egui;
use std::sync::OnceLock;

const TITLE: &str = "Editor tour";
const SOURCE: &str = include_str!("../../assets/editor-tour.md");

fn example() -> &'static Document {
    static DOC: OnceLock<Document> = OnceLock::new();
    DOC.get_or_init(|| Document::parse(SOURCE))
}

impl App {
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
        self.open_note_in_folder(0, folder);
        self.editor.title = title;
        self.editor.content = SOURCE.into();
        self.reader.templates = false;
        self.focus_title = false;
        // The normal editor opens at the end. The tour starts at its first example.
        let mut state = egui::text_edit::TextEditState::default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(0))));
        state.store(&self.reader.ctx, pane_id().with("source"));
        self.changed();
    }

    pub(super) fn library(&mut self, ui: &mut egui::Ui) {
        let doc = example();
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(20, 10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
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
                        self.reader.templates = true;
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
        let scroll = egui::ScrollArea::vertical()
            .id_salt("editor-tour")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(20, 0))
                    .show(ui, |ui| {
                        reading_column(ui, |ui| tops = self.tour_body(ui, doc))
                    });
            });
        let outline = self.outline_rail(
            ui.ctx(),
            doc,
            &tops,
            super::outline::Outline {
                id: egui::Id::new("tour-outline"),
                view: scroll.inner_rect,
                title: TITLE,
                tabs: false,
            },
        );
        self.apply_outline(ui.ctx(), outline);
    }

    /// Draws the tour and returns where its headings are on screen.
    fn tour_body(&mut self, ui: &mut egui::Ui, doc: &Document) -> Vec<(usize, f32)> {
        let compact = ui.available_width() < 540.;
        ui.add_space(if compact { 16. } else { 30. });
        theme::tracking(ui, "EDITOR TOUR", 11., 1.3);
        ui.label(theme::display(
            "The charging capacitor",
            if compact { 30. } else { 44. },
        ));
        ui.label(
            RichText::new(
                "Explore a worked lab note. Edit a copy to try the examples in your own workspace.",
            )
            .weak(),
        );
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            let ink = ui.visuals().text_color();
            let paper = ui.visuals().panel_fill;
            if ui
                .add(egui::Button::new(RichText::new("Edit a copy").color(paper)).fill(ink))
                .clicked()
            {
                self.start_editor_tour_copy();
            }
            self.outline_menu(ui, doc, "Jump to");
            if ui
                .button("Capture handwriting")
                .on_hover_text(shortcuts::hint(ui.ctx(), Action::Handwriting))
                .clicked()
            {
                self.handwriting.open = true;
            }
        });
        ui.add_space(16.);
        let jump = self.reader.jump.take();
        let plain = self.reader.plain_headings;
        let collapsed = &mut self.reader.collapsed;
        let (target, tops) =
            crate::document::heading_positions(|| doc.show(ui, collapsed, jump, true, !plain));
        if let Some(section) = target.as_deref().and_then(|s| s.strip_prefix('#')) {
            let key = heading_key(section);
            self.reader.jump = doc
                .headings()
                .find(|(_, _, title)| heading_key(title) == key)
                .map(|(index, _, _)| index);
            ui.ctx().request_repaint();
        }
        ui.add_space(32.);
        tops
    }
}
