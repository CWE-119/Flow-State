//! A live view shares the unsaved note and parsed document, never a second editor.
use super::{App, Page, SPLIT_SETTING, pane_id, theme};
use eframe::egui;
use std::collections::HashSet;

/// Width available after Explorer, a reference note and the assistant take their space.
const MIN_PANE: f32 = 480.;

#[derive(Default)]
pub(super) struct LivePreview {
    pub active: bool,
    available: bool,
    pub collapsed: HashSet<usize>,
    unlocked: bool,
    scroll: Option<egui::Id>,
    source_fraction: Option<f32>,
    extent: f32,
    pending: bool,
}

impl LivePreview {
    pub fn reset(&mut self) -> Option<egui::Id> {
        let old = self.scroll;
        *self = Self {
            unlocked: self.unlocked,
            ..Default::default()
        };
        old
    }

    fn source_scrolled(&mut self, offset: f32, extent: f32) {
        let fraction = (offset / extent.max(1.)).clamp(0., 1.);
        if self.source_fraction != Some(fraction) {
            self.source_fraction = Some(fraction);
            self.pending = true;
        }
    }

    /// Only follow when the editor moves. A user can still scroll Preview
    /// independently to inspect an equation without fighting a forced offset.
    pub fn follow_source(&mut self, scroll: egui::ScrollArea) -> egui::ScrollArea {
        if !self.unlocked && std::mem::take(&mut self.pending) {
            scroll.vertical_scroll_offset(self.source_fraction.unwrap_or(0.) * self.extent)
        } else {
            scroll
        }
    }

    pub fn rendered(&mut self, ui: &egui::Ui, id: egui::Id, extent: f32) {
        self.scroll = Some(id);
        let extent = extent.max(0.);
        if !self.unlocked && (self.extent - extent).abs() > 1. {
            self.pending = true;
            ui.ctx().request_repaint();
        }
        self.extent = extent;
    }
}

impl App {
    pub(crate) fn toggle_split_editor(&mut self) {
        if self.page != Page::Notes || !self.has_editor || !self.reader.editing {
            return;
        }
        if !self.reader.live.available {
            self.info("Widen the note area or close the reference note to use split preview.");
            return;
        }
        self.reader.single_pane = !self.reader.single_pane;
        self.reader.editing_focus = true;
        self.send(flowstate_application::Command::SetSetting {
            key: SPLIT_SETTING.into(),
            value: if self.reader.single_pane { "off" } else { "on" }.into(),
        });
    }

    pub(super) fn note_page(&mut self, ui: &mut egui::Ui) {
        let can_split = ui.available_width() >= 2. * MIN_PANE && self.tabs.beside.is_none();
        self.reader.live.available = can_split;
        let spacing = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.;
        let view = pane_id();
        let doc = self
            .reader
            .document(&self.editor.content, &self.glossary.index);
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(20, 10))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = spacing;
                self.note_header(ui, view, Some(&doc), can_split);
            });

        let split = self.reader.editing && can_split && !self.reader.single_pane;
        self.reader.live.active = split;
        if split {
            self.split_header(ui);
        } else {
            self.reader.live.source_fraction = None;
        }
        ui.add(egui::Separator::default().spacing(1.));
        ui.spacing_mut().item_spacing.y = spacing;
        if !self.reader.editing {
            self.preview(ui, false);
            return;
        }

        let area = ui.available_rect_before_wrap();
        let mid = area.center().x.round();
        let mut left = area;
        if split {
            left.max.x = mid;
        }
        // Keep this UI and TextEdit ID stable across resizes and Split toggles.
        let mut source = ui.new_child(
            egui::UiBuilder::new()
                .id(view.with("source-panel"))
                .max_rect(left),
        );
        source.shrink_clip_rect(left);
        let editor = egui::ScrollArea::vertical()
            .id_salt("source-scroll")
            .min_scrolled_height(0.)
            .auto_shrink([false, false])
            .show_viewport(&mut source, |ui, viewport| {
                self.note_source(ui, view.with("source"), viewport.height());
            });
        self.reader.edit_scroll = Some(editor.id);
        if split {
            let mut right = area;
            right.min.x = mid + 1.;
            let mut preview = ui.new_child(
                egui::UiBuilder::new()
                    .id(view.with("live-panel"))
                    .max_rect(right),
            );
            preview.shrink_clip_rect(right);
            self.reader.live.source_scrolled(
                editor.state.offset.y,
                editor.content_size.y - editor.inner_rect.height(),
            );
            // Read after TextEdit has consumed this frame's events. changed()
            // invalidates the document immediately, including for Vim edits.
            self.preview(&mut preview, true);
            ui.painter().vline(
                mid,
                area.y_range(),
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
        }
        ui.advance_cursor_after_rect(area);
    }

    fn split_header(&mut self, ui: &mut egui::Ui) {
        let (bar, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.), egui::Sense::hover());
        let mid = bar.center().x.round();
        let ink = ui.visuals().text_color();
        let line = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter()
            .rect_filled(bar, 0., theme::surface(ui.visuals().panel_fill, ink, 0.025));
        ui.painter().hline(bar.x_range(), bar.top(), line);
        ui.painter().vline(mid, bar.y_range(), line);
        let mut left = bar.shrink2(egui::vec2(20., 0.));
        let mut right = left;
        left.max.x = mid - 8.;
        right.min.x = mid + 20.;
        let row = |rect| {
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center))
        };
        let mut edit = ui.new_child(row(left));
        theme::tracking(&mut edit, "EDIT", 11., 1.1);
        edit.add_space(5.);
        self.format_toolbar(&mut edit, pane_id().with("source"));
        let mut preview = ui.new_child(row(right));
        theme::tracking(&mut preview, "PREVIEW", 11., 1.1);
        preview.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut follow = !self.reader.live.unlocked;
            if ui
                .checkbox(&mut follow, "Sync scroll")
                .on_hover_text("Follow the editor as it scrolls")
                .changed()
            {
                self.reader.live.unlocked = !follow;
                self.reader.live.pending = follow;
                self.reader.editing_focus = true;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, vec2};
    use egui_kittest::{Harness, kittest::Queryable};
    use flowstate_domain::Note;
    use flowstate_storage::Store;
    use std::time::{Duration, Instant};

    fn workspace(path: &std::path::Path, width: f32) -> Harness<'static, App> {
        let mut harness = Harness::builder()
            .with_size(vec2(width, 760.))
            .build_eframe(|cc| App::new(cc, path.to_owned()));
        let start = Instant::now();
        while !harness.state().ready {
            assert!(start.elapsed() < Duration::from_secs(5));
            harness.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        harness.state_mut().page = Page::Notes;
        harness.step();
        harness.step();
        harness
    }

    fn cursor(harness: &Harness<'_, App>) -> usize {
        egui::TextEdit::load_state(&harness.ctx, pane_id().with("source"))
            .unwrap()
            .cursor
            .char_range()
            .unwrap()
            .primary
            .index
    }

    #[test]
    fn live_preview_renders_the_current_keystroke_and_preserves_undo_across_resizes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("live.db");
        let note = Store::open(&path)
            .unwrap()
            .save_note(&Note {
                title: "Algebra".into(),
                content: "## Proof".into(),
                ..Default::default()
            })
            .unwrap();
        let mut harness = workspace(&path, 1280.);
        let source = pane_id().with("source");
        harness.state_mut().open_note(note.id);
        harness.step();
        assert!(!harness.state().reader.live.active);
        harness.get_by_label("Edit").click();
        harness.step();
        harness.step();
        assert!(harness.state().reader.live.active);
        let left = harness.ctx.read_response(source).unwrap().rect;
        assert!((475. ..=510.).contains(&left.width()));
        harness.input_mut().events.push(Event::Text(" α".into()));
        harness.step();
        assert_eq!(harness.state().editor.content, "## Proof α");
        assert!(harness.output().shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Text(t) if t.pos.x > left.right() && t.galley.job.text == "Proof α")
        }));
        let pos = cursor(&harness);
        assert_eq!(pos, "## Proof α".chars().count());

        harness.set_size(vec2(520., 680.)).step();
        harness.step();
        assert!(!harness.state().reader.live.active);
        assert!(harness.query_by_label("Split").is_none());
        assert!(
            harness.ctx.read_response(source).unwrap().rect.width() > 510.,
            "{:?}",
            harness.ctx.read_response(source).unwrap().rect
        );
        harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::E);
        harness.step();
        assert!(!harness.state().reader.single_pane);
        assert_eq!(pos, cursor(&harness));
        assert!(harness.ctx.memory(|m| m.has_focus(source)));
        harness.set_size(vec2(2600., 920.)).step();
        harness.step();
        assert!(harness.state().reader.live.active);
        assert_eq!(
            harness.ctx.read_response(source).unwrap().rect.width(),
            960.
        );
        assert_eq!(pos, cursor(&harness));
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        harness.step();
        assert_eq!(harness.state().editor.content, note.content);
        harness.state_mut().open_beside(note.id);
        harness.step();
        assert!(!harness.state().reader.live.active);
        harness.set_size(vec2(520., 680.)).step();
        harness.step();
        assert!(
            harness.ctx.read_response(source).unwrap().rect.width() > 510.,
            "{:?}",
            harness.ctx.read_response(source).unwrap().rect
        );
        harness.get_by_label("Close side view").click();
        harness.step();
        harness.step();
        assert!(harness.state().tabs.beside.is_none());
        harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
        harness.step();
        assert!(!harness.state().reader.editing);
        assert!(harness.query_by_label("Edit").is_some());
    }

    #[test]
    fn split_choice_survives_restart_and_explorer_reopens_in_both_layouts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.db");
        let mut harness = workspace(&path, 1280.);
        harness.state_mut().open_note(0);
        harness.step();
        harness.step();
        assert!(harness.state().reader.live.active);
        harness.get_by_label("Split").click();
        harness.step();
        harness.step();
        assert!(!harness.state().reader.live.active);
        let store = Store::open(&path).unwrap();
        let start = Instant::now();
        while store.setting(SPLIT_SETTING).unwrap().as_deref() != Some("off") {
            assert!(start.elapsed() < Duration::from_secs(5));
            harness.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(harness);
        let mut harness = workspace(&path, 1280.);
        while !harness.state().reader.single_pane {
            assert!(start.elapsed() < Duration::from_secs(5));
            harness.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        harness.state_mut().open_note(0);
        harness.step();
        assert!(!harness.state().reader.live.active);
        harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::E);
        harness.step();
        assert!(harness.state().reader.live.active);
        for width in [1280., 520.] {
            harness.set_size(vec2(width, 760.)).step();
            harness.step();
            if width == 520. {
                harness.get_by_label_contains("Show Explorer").click();
                harness.step();
                harness.step();
            }
            harness.get_by_label_contains("Hide Explorer").click();
            harness.step();
            harness.step();
            harness.get_by_label_contains("Show Explorer").click();
            harness.step();
            harness.step();
            assert!(harness.query_by_label_contains("Hide Explorer").is_some());
        }
    }

    #[test]
    fn preview_follows_relative_scroll_only_while_linked_and_resets_on_navigation() {
        use egui::scroll_area::State;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scroll.db");
        let note = Store::open(&path)
            .unwrap()
            .save_note(&Note {
                title: "Long source".into(),
                content: "## Heading\n\nSome text.\n\n".repeat(60),
                ..Default::default()
            })
            .unwrap();
        let mut harness = workspace(&path, 1280.);
        harness.state_mut().open_note(note.id);
        harness.state_mut().start_editing();
        harness.step();
        harness.step();
        let source = harness.state().reader.edit_scroll.unwrap();
        let preview = harness.state().reader.live.scroll.unwrap();
        assert_ne!(source, preview);
        let set_scroll = |id, y| {
            let mut state = State::load(&harness.ctx, id).unwrap();
            state.offset.y = y;
            state.store(&harness.ctx, id);
        };
        set_scroll(source, 400.);
        harness.step();
        harness.step();
        let live = &harness.state().reader.live;
        let offset = State::load(&harness.ctx, preview).unwrap().offset.y;
        assert!(offset > 0.);
        assert!((offset - live.extent * live.source_fraction.unwrap()).abs() < 1.);
        harness.get_by_label("Sync scroll").click();
        harness.step();
        harness.step();
        let mut source_state = State::load(&harness.ctx, source).unwrap();
        source_state.offset.y = 0.;
        source_state.store(&harness.ctx, source);
        harness.step();
        harness.step();
        assert_eq!(State::load(&harness.ctx, preview).unwrap().offset.y, offset);
        harness.get_by_label("Sync scroll").click();
        harness.step();
        harness.step();
        assert_eq!(State::load(&harness.ctx, preview).unwrap().offset.y, 0.);
        harness.state_mut().open_note(0);
        assert!(State::load(&harness.ctx, preview).is_none());
    }

    #[test]
    fn tour_is_read_only_until_copied_and_preserves_existing_notes_and_drafts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tour.db");
        let mut store = Store::open(&path).unwrap();
        store
            .save_note(&Note {
                title: "Editor tour".into(),
                content: "Personal notes".into(),
                ..Default::default()
            })
            .unwrap();
        let mut harness = workspace(&path, 1280.);
        assert!(!harness.state().has_editor);
        assert!(!harness.state().dirty());
        assert_eq!(store.workspace().unwrap().notes.len(), 1);
        harness.get_by_label("Edit a copy").click();
        harness.step();
        harness.step();
        let app = harness.state();
        assert_eq!(app.editor.title, "Editor tour 2");
        assert!(app.reader.live.active && app.dirty());
        assert_eq!(cursor(&harness), 0);
        let doc = app.reader.cached.as_ref().unwrap();
        // The tour shows the step checker catching one deliberate slip.
        assert_eq!(doc.flagged_steps().len(), 1);
        assert!(
            doc.headings()
                .any(|(_, _, name)| name == "Graphs you can play with")
        );
        assert!(app.editor.content.contains("```circuitikz"));
        let text = app.editor.content.clone();
        harness
            .input_mut()
            .events
            .push(Event::Text("My draft\n".into()));
        harness.step();
        harness.state_mut().start_editor_tour_copy();
        assert_eq!(harness.state().editor.content, format!("My draft\n{text}"));
        assert_eq!(
            store.workspace().unwrap().notes[0].content,
            "Personal notes"
        );
    }
}
