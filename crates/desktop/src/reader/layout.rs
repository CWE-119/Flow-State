//! A live view shares the unsaved note and parsed document, never a second editor.
use super::{App, Page, SPLIT_SETTING, pane_id};
use eframe::egui;
use std::collections::HashSet;

/// Width available after Explorer, a reference note and the assistant take their space.
const MIN_PANE: f32 = 480.;
/// The widest the source gets on its own.
const MAX_COLUMN: f32 = 980.;

/// What the reader moved last.
#[derive(Clone, Copy, Default, PartialEq)]
enum Lead {
    #[default]
    Source,
    Preview,
    Caret,
}

#[derive(Default)]
pub(super) struct LivePreview {
    pub active: bool,
    available: bool,
    pub collapsed: HashSet<usize>,
    unlocked: bool,
    scroll: Option<egui::Id>,
    /// Content-relative top Y of each logical source line in the editor (wrap-aware).
    source_line_ys: Vec<f32>,
    /// Pairs of heights in the source and in Preview that show the same text, in order.
    texts: Vec<(f32, f32)>,
    /// Pairs of scroll offsets that belong together, both strictly rising.
    anchors: Vec<(f32, f32)>,
    /// Where the text cursor is in the source: its line's top and its place in the text.
    caret: Option<(f32, usize)>,
    /// The cursor or the text at it has moved, so Preview has to show that place.
    caret_moved: bool,
    /// What keeps its place when heights change, as when a drawing finishes.
    lead: Lead,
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
        let caret = output.cursor_range.map(|range| {
            let place = output.galley.pos_from_cursor(range.primary);
            let top = output.galley_pos.y - output.response.rect.top() + place.min.y;
            (top.max(0.), range.primary.index)
        });
        self.caret_moved |= caret.is_some()
            && self.caret.is_some()
            && caret.map(|c| c.1) != self.caret.map(|c| c.1);
        self.caret = caret.or(self.caret);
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
        if self.caret_moved {
            self.lead = Lead::Caret;
        } else if moved {
            self.lead = Lead::Source;
        }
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
        view: egui::Rect,
        block_anchors: &[(usize, f32)],
    ) {
        self.scroll = Some(id);
        #[cfg(test)]
        {
            self.preview_top = view.top();
        }
        let extent = extent.max(0.0);
        let preview_offset = preview_offset.clamp(0.0, extent);
        let layout_changed = (self.preview_extent - extent).abs() > 1.0;
        let old_anchors_empty = self.anchors.len() < 2;
        self.preview_extent = extent;
        self.rebuild_anchors(block_anchors, view.height());
        let caret_moved = std::mem::take(&mut self.caret_moved);

        let user_scrolled_preview = !self.applied_preview_this_frame
            && !self.source_moved_this_frame
            && self
                .last_preview_offset
                .is_some_and(|prev| (preview_offset - prev).abs() > 0.5);

        if !self.unlocked {
            if user_scrolled_preview {
                self.lead = Lead::Preview;
                // Bidirectional sync: scrolling Preview smoothly scrolls the Editor to match.
                let target_src = self.map_preview_to_source(preview_offset);
                if (target_src - self.source_offset).abs() > 1.0 {
                    self.pending_source = Some(target_src);
                    ui.ctx().request_repaint();
                }
            } else if self.lead == Lead::Caret && !self.source_moved_this_frame {
                if (caret_moved || layout_changed)
                    && let Some(target) = self.show_caret(preview_offset, view.height())
                {
                    self.pending_preview = Some(target);
                    ui.ctx().request_repaint();
                }
            } else if layout_changed && self.lead == Lead::Preview {
                // Preview stays where the reader put it and the source comes along.
                let target = self.map_preview_to_source(preview_offset);
                if (target - self.source_offset).abs() > 1.5 {
                    self.pending_source = Some(target);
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

    fn rebuild_anchors(&mut self, block_anchors: &[(usize, f32)], view: f32) {
        self.texts.clear();
        self.texts.push((0., 0.));
        let end = (self.source_extent + view, self.preview_extent + view);
        for &(line, preview_y) in block_anchors {
            let Some(&source_y) = self.source_line_ys.get(line) else {
                continue;
            };
            let (last_s, last_p) = self.texts.last().copied().unwrap_or_default();
            if source_y > last_s + 0.5
                && preview_y > last_p + 0.5
                && source_y < end.0 - 1.
                && preview_y < end.1 - 1.
            {
                self.texts.push((source_y, preview_y));
            }
        }
        self.texts.push(end);

        self.anchors.clear();
        self.anchors.push((0., 0.));
        if self.source_extent <= 0.5 || self.preview_extent <= 0.5 {
            return;
        }
        // Both views line up at their tops. Over the last stretch that line moves down to
        // their bottoms, as the last blocks can never reach the top.
        let stretch = (2. * view).min(self.source_extent);
        let begin = self.source_extent - stretch;
        for &(source_y, preview_y) in &self.texts {
            let into = ((source_y - begin) / (stretch + view)).max(0.);
            let down = into * view;
            let (s, p) = (source_y - down, preview_y - down);
            let (last_s, last_p) = self.anchors.last().copied().unwrap_or_default();
            if s > last_s + 0.5
                && p > last_p + 0.5
                && s < self.source_extent - 1.
                && p < self.preview_extent - 1.
            {
                self.anchors.push((s, p));
            }
        }
        self.anchors.push((self.source_extent, self.preview_extent));
    }

    /// The Preview offset that shows what the text cursor is on at the cursor's own height, if
    /// Preview doesn't show it well already.
    fn show_caret(&self, offset: f32, view: f32) -> Option<f32> {
        let (caret, _) = self.caret?;
        let at = self
            .texts
            .partition_point(|&(source_y, _)| source_y <= caret)
            .clamp(1, self.texts.len().checked_sub(1)?);
        let ((s0, p0), (s1, p1)) = (self.texts[at - 1], self.texts[at]);
        let place = p0 + (p1 - p0) * ((caret - s0) / (s1 - s0).max(1e-4)).clamp(0., 1.);
        let seen = place - offset;
        if (view * 0.08..=view * 0.85).contains(&seen)
            || (offset <= 0. && (0. ..view).contains(&seen))
        {
            return None;
        }
        let height = (caret - self.source_offset).clamp(view * 0.1, view * 0.8);
        let target = (place - height).clamp(0., self.preview_extent);
        ((target - offset).abs() > 1.5).then_some(target)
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
        let doc = self.note_document();
        let mut split = false;
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 20,
                right: 20,
                top: 5,
                bottom: 5,
            })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                self.note_bar(ui, view, &doc, can_split);
                // Read after the bar, whose buttons change it, so the switch shows at once.
                split = self.reader.editing && can_split && !self.reader.single_pane;
                if self.reader.editing {
                    self.edit_tools(ui, split);
                } else if self.annotations.editing {
                    self.ink_tools(ui);
                }
            });

        self.reader.live.active = split;
        if !split {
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
        self.reader.design_open = false;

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
            // Long lines are hard to follow, so a wide window keeps a readable column.
            let room = ui.available_rect_before_wrap();
            let mut column = room;
            column.set_width(room.width().min(MAX_COLUMN));
            column.set_center(room.center());
            let mut text = ui.new_child(
                egui::UiBuilder::new()
                    .id(view.with("source-column"))
                    .max_rect(column),
            );
            self.note_source(&mut text, view.with("source"), viewport.height());
            ui.advance_cursor_after_rect(egui::Rect::from_min_max(
                room.min,
                egui::pos2(room.right(), text.min_rect().bottom()),
            ));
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

    /// Formatting on the left; with a live preview, its scroll lock on the right.
    fn edit_tools(&mut self, ui: &mut egui::Ui, split: bool) {
        let (bar, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.), egui::Sense::hover());
        let row = |rect, layout| egui::UiBuilder::new().max_rect(rect).layout(layout);
        let mut left = bar;
        if split {
            let mut end = ui.new_child(row(bar, egui::Layout::right_to_left(egui::Align::Center)));
            let mut follow = !self.reader.live.unlocked;
            let sync = end
                .checkbox(&mut follow, "Sync scroll")
                .on_hover_text("Keep Editor and Preview on the same text, also while you type");
            if sync.changed() {
                self.reader.live.unlocked = !follow;
                self.reader.live.force_resync_preview = follow;
                self.reader.live.pending_source = None;
                self.reader.live.pending_preview = None;
                self.reader.editing_focus = true;
            }
            left.max.x = sync.rect.left() - 12.;
        }
        let mut tools = ui.new_child(row(left, egui::Layout::left_to_right(egui::Align::Center)));
        self.format_toolbar(&mut tools, pane_id().with("source"));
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
        assert!((475. ..=510.).contains(&left.width()), "{left:?}");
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
    fn last_blocks_and_the_text_cursor_stay_in_view() {
        let mut live = LivePreview {
            source_line_ys: (0..100).map(|line| line as f32 * 20.).collect(),
            source_extent: 1500.,
            preview_extent: 3500.,
            ..Default::default()
        };
        // A tall drawing sits between lines 40 and 50, and line 90 starts the last block.
        let blocks = [(0, 0.), (10, 200.), (40, 800.), (50, 2600.), (90, 3600.)];
        live.rebuild_anchors(&blocks, 500.);
        assert!(
            live.anchors
                .windows(2)
                .all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1),
            "{:?}",
            live.anchors
        );
        for offset in [0., 150., 420., 800., 990., 1300., 1500.] {
            let there = live.map_source_to_preview(offset);
            assert!((live.map_preview_to_source(there) - offset).abs() < 0.5);
        }
        assert_eq!(live.map_source_to_preview(1500.), 3500.);
        assert!((live.map_source_to_preview(200.) - 200.).abs() < 0.5);
        // The last block shows up at the same height in both views.
        let (s, p) = *live.anchors.iter().rev().nth(1).unwrap();
        assert!(((1800. - s) - (3600. - p)).abs() < 0.5);

        live.caret = Some((1000., 0));
        live.source_offset = 800.;
        assert_eq!(live.show_caret(2400., 500.), None);
        assert_eq!(live.show_caret(800., 500.), Some(2400.));
    }

    #[test]
    fn preview_follows_the_text_cursor_when_the_source_needs_no_scrolling() {
        use egui::scroll_area::State;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("caret.db");
        let note = Store::open(&path)
            .unwrap()
            .save_note(&Note {
                title: "Tall equations".into(),
                content: "$$\\begin{matrix}1\\\\2\\\\3\\\\4\\\\5\\\\6\\\\7\\\\8\\end{matrix}$$\n\n"
                    .repeat(12),
                ..Default::default()
            })
            .unwrap();
        let mut harness = workspace(&path, 1280.);
        harness.state_mut().open_note(note.id);
        harness.state_mut().start_editing();
        for _ in 0..4 {
            harness.step();
        }
        let preview = harness.state().reader.live.scroll.unwrap();
        let offset =
            |harness: &Harness<'_, App>| State::load(&harness.ctx, preview).unwrap().offset.y;
        for key in [Key::Home, Key::End] {
            harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::CTRL, key);
            for _ in 0..4 {
                harness.step();
            }
        }
        assert!(harness.state().reader.live.preview_extent > 200.);
        let end = offset(&harness);
        assert!(end > 100., "{end}");
        harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::CTRL, Key::Home);
        for _ in 0..4 {
            harness.step();
        }
        assert!(offset(&harness) < end / 2.);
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
