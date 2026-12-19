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
    /// Content-relative top Y of each logical source line in the editor (wrap-aware).
    source_line_ys: Vec<f32>,
    /// Strictly monotonic `(source_y, preview_y)` anchor pairs for piecewise-linear sync.
    anchors: Vec<(f32, f32)>,
    source_offset: f32,
    source_extent: f32,
    preview_extent: f32,
    #[cfg(test)]
    preview_top: f32,
    last_source_offset: Option<f32>,
    last_preview_offset: Option<f32>,
    pending_preview: Option<f32>,
    pending_source: Option<f32>,
    applied_source_this_frame: bool,
    applied_preview_this_frame: bool,
    source_moved_this_frame: bool,
    force_resync_preview: bool,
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

    pub fn record_source_lines(&mut self, output: &egui::text_edit::TextEditOutput) {
        let margin_top = (output.galley_pos.y - output.response.rect.top()).max(0.0);
        self.source_line_ys.clear();
        let mut new_line = true;
        for placed in &output.galley.rows {
            if new_line {
                self.source_line_ys.push(margin_top + placed.rect().min.y);
                new_line = false;
            }
            if placed.ends_with_newline {
                new_line = true;
            }
        }
        if new_line {
            self.source_line_ys
                .push(margin_top + output.galley.size().y);
        }
    }

    /// Apply a pending preview-driven scroll offset to the source editor without echoing back.
    fn follow_preview(&mut self, scroll: egui::ScrollArea) -> egui::ScrollArea {
        self.applied_source_this_frame = false;
        if !self.unlocked
            && let Some(target) = self.pending_source.take()
        {
            self.applied_source_this_frame = true;
            self.last_source_offset = Some(target);
            scroll.vertical_scroll_offset(target)
        } else {
            scroll
        }
    }

    fn source_scrolled(&mut self, offset: f32, extent: f32) {
        let extent = extent.max(0.0);
        let offset = offset.clamp(0.0, extent);
        let moved = !self.applied_source_this_frame
            && self
                .last_source_offset
                .is_some_and(|prev| (offset - prev).abs() > 0.5);
        self.source_offset = offset;
        self.source_extent = extent;
        self.last_source_offset = Some(offset);
        self.source_moved_this_frame = moved;
        if !self.unlocked && (moved || std::mem::take(&mut self.force_resync_preview)) {
            self.pending_preview = Some(self.map_source_to_preview(offset));
        }
    }

    /// Apply a pending editor-driven scroll offset to Preview in the same frame (zero-frame lag).
    pub fn follow_source(&mut self, scroll: egui::ScrollArea) -> egui::ScrollArea {
        self.applied_preview_this_frame = false;
        if !self.unlocked
            && let Some(target) = self.pending_preview.take()
        {
            self.applied_preview_this_frame = true;
            self.last_preview_offset = Some(target);
            scroll.vertical_scroll_offset(target)
        } else {
            scroll
        }
    }

    pub fn rendered(
        &mut self,
        ui: &egui::Ui,
        id: egui::Id,
        preview_offset: f32,
        extent: f32,
        #[cfg(test)] viewport_top: f32,
        block_anchors: &[(usize, f32)],
    ) {
        self.scroll = Some(id);
        #[cfg(test)]
        {
            self.preview_top = viewport_top;
        }
        let extent = extent.max(0.0);
        let preview_offset = preview_offset.clamp(0.0, extent);
        let layout_changed = (self.preview_extent - extent).abs() > 1.0;
        let old_anchors_empty = self.anchors.len() < 2;
        self.preview_extent = extent;
        self.rebuild_anchors(block_anchors);

        let user_scrolled_preview = !self.applied_preview_this_frame
            && !self.source_moved_this_frame
            && self
                .last_preview_offset
                .is_some_and(|prev| (preview_offset - prev).abs() > 0.5);

        if !self.unlocked {
            if user_scrolled_preview {
                // Bidirectional sync: scrolling Preview smoothly scrolls the Editor to match.
                let target_src = self.map_preview_to_source(preview_offset);
                if (target_src - self.source_offset).abs() > 1.0 {
                    self.pending_source = Some(target_src);
                    ui.ctx().request_repaint();
                }
            } else if layout_changed || old_anchors_empty || self.source_moved_this_frame {
                // Keep Preview glued to the active source block when images/CAD/plots change height
                // or after initial anchors are built.
                let desired = self.map_source_to_preview(self.source_offset);
                if (desired - preview_offset).abs() > 1.5 {
                    self.pending_preview = Some(desired);
                    ui.ctx().request_repaint();
                }
            }
        }
        self.last_preview_offset = Some(preview_offset);
    }

    fn rebuild_anchors(&mut self, block_anchors: &[(usize, f32)]) {
        self.anchors.clear();
        self.anchors.push((0.0, 0.0));
        if self.source_extent <= 0.5 || self.preview_extent <= 0.5 {
            return;
        }
        let mut last_s = 0.0_f32;
        let mut last_p = 0.0_f32;
        for &(line, preview_y) in block_anchors {
            let Some(&source_y) = self.source_line_ys.get(line) else {
                continue;
            };
            if source_y <= last_s + 0.5 || preview_y <= last_p + 0.5 {
                continue;
            }
            if source_y >= self.source_extent - 1.0 || preview_y >= self.preview_extent - 1.0 {
                continue;
            }
            self.anchors.push((source_y, preview_y));
            last_s = source_y;
            last_p = preview_y;
        }
        if self.source_extent > last_s + 0.5 && self.preview_extent > last_p + 0.5 {
            self.anchors.push((self.source_extent, self.preview_extent));
        }
    }

    fn map_source_to_preview(&self, source_y: f32) -> f32 {
        if self.preview_extent <= 0.0 {
            return 0.0;
        }
        if self.anchors.len() < 2 {
            let fraction = (source_y / self.source_extent.max(1.0)).clamp(0.0, 1.0);
            return fraction * self.preview_extent;
        }
        let s = source_y.clamp(0.0, self.source_extent);
        let idx = self
            .anchors
            .partition_point(|&(anchor_s, _)| anchor_s <= s)
            .saturating_sub(1);
        let (s0, p0) = self.anchors[idx];
        let Some(&(s1, p1)) = self.anchors.get(idx + 1) else {
            return p0.clamp(0.0, self.preview_extent);
        };
        let t = ((s - s0) / (s1 - s0).max(1e-4)).clamp(0.0, 1.0);
        (p0 + t * (p1 - p0)).clamp(0.0, self.preview_extent)
    }

    fn map_preview_to_source(&self, preview_y: f32) -> f32 {
        if self.source_extent <= 0.0 {
            return 0.0;
        }
        if self.anchors.len() < 2 {
            let fraction = (preview_y / self.preview_extent.max(1.0)).clamp(0.0, 1.0);
            return fraction * self.source_extent;
        }
        let p = preview_y.clamp(0.0, self.preview_extent);
        let idx = self
            .anchors
            .partition_point(|&(_, anchor_p)| anchor_p <= p)
            .saturating_sub(1);
        let (s0, p0) = self.anchors[idx];
        let Some(&(s1, p1)) = self.anchors.get(idx + 1) else {
            return s0.clamp(0.0, self.source_extent);
        };
        let t = ((p - p0) / (p1 - p0).max(1e-4)).clamp(0.0, 1.0);
        (s0 + t * (s1 - s0)).clamp(0.0, self.source_extent)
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
            self.reader.live.last_source_offset = None;
            self.reader.live.last_preview_offset = None;
            self.reader.live.pending_preview = None;
            self.reader.live.pending_source = None;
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
        let mut source_scroll = egui::ScrollArea::vertical()
            .id_salt("source-scroll")
            .min_scrolled_height(0.)
            .auto_shrink([false, false]);
        if split {
            source_scroll = self.reader.live.follow_preview(source_scroll);
        }
        let editor = source_scroll.show_viewport(&mut source, |ui, viewport| {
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
                .on_hover_text("Keep Editor and Preview aligned by section and block")
                .changed()
            {
                self.reader.live.unlocked = !follow;
                self.reader.live.force_resync_preview = follow;
                self.reader.live.pending_source = None;
                self.reader.live.pending_preview = None;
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
        let ctx = harness.ctx.clone();
        let set_scroll = |id, y| {
            let mut state = State::load(&ctx, id).unwrap();
            state.offset.y = y;
            state.store(&ctx, id);
        };
        set_scroll(source, 400.);
        harness.step();
        harness.step();
        let expected = harness.state().reader.live.map_source_to_preview(400.);
        let offset = State::load(&harness.ctx, preview).unwrap().offset.y;
        assert!(offset > 0.);
        assert!(
            (offset - expected).abs() < 2.,
            "offset {offset} vs anchored {expected}"
        );
        // Bidirectional sync: scrolling Preview moves the Editor to the corresponding anchor.
        set_scroll(preview, 900.);
        harness.step();
        harness.step();
        let expected_src = harness.state().reader.live.map_preview_to_source(900.);
        let src_after = State::load(&harness.ctx, source).unwrap().offset.y;
        assert!(
            (src_after - expected_src).abs() < 2.,
            "source {src_after} vs anchored {expected_src}"
        );
        let offset = State::load(&harness.ctx, preview).unwrap().offset.y;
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
    fn sync_scroll_aligns_blocks_accurately_across_uneven_content_heights() {
        use egui::scroll_area::State;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("uneven-scroll.db");
        // Huge multi-line table (short in source per row, taller in preview) followed by dense prose
        // and a distinct target heading so percentage-based sync would drift far off target.
        let mut content = String::from("# Overview\n\n| A | B | C |\n| --- | --- | --- |\n");
        for i in 0..25 {
            content.push_str(&format!(
                "| Row {i} | Value {i} | Long explanation cell {i} |\n"
            ));
        }
        content.push_str("\n## Target Anchor\n\n");
        for i in 0..60 {
            content.push_str(&format!("Paragraph line {i} with plain prose.\n\n"));
        }
        let target_line = content
            .lines()
            .position(|l| l == "## Target Anchor")
            .unwrap();
        let note = Store::open(&path)
            .unwrap()
            .save_note(&Note {
                title: "Uneven".into(),
                content,
                ..Default::default()
            })
            .unwrap();
        let mut harness = workspace(&path, 1280.);
        harness.state_mut().open_note(note.id);
        harness.state_mut().start_editing();
        harness.step();
        harness.step();
        let source_id = harness.state().reader.edit_scroll.unwrap();
        let preview_id = harness.state().reader.live.scroll.unwrap();
        let target_src_y = harness.state().reader.live.source_line_ys[target_line];
        assert!(target_src_y > 100., "target_src_y = {target_src_y}");
        let mut s = State::load(&harness.ctx, source_id).unwrap();
        s.offset.y = target_src_y;
        s.store(&harness.ctx, source_id);
        harness.step();
        harness.step();
        let preview_offset = State::load(&harness.ctx, preview_id).unwrap().offset.y;
        // Find the rendered "Target Anchor" heading top in the Preview pane.
        let heading_top = harness
            .output()
            .shapes
            .iter()
            .find_map(|shape| {
                let egui::Shape::Text(text) = &shape.shape else {
                    return None;
                };
                (text.galley.job.text == "Target Anchor" && text.pos.x > 640.).then_some(text.pos.y)
            })
            .expect("Target Anchor heading should be visible in synced Preview");
        let preview_top = harness.state().reader.live.preview_top;
        assert!(
            (heading_top - preview_top).abs() < 35.,
            "expected Target Anchor near preview top ({preview_top}), got {heading_top} (preview_offset={preview_offset})"
        );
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
