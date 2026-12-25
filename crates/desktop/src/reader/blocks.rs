//! Edit whole Markdown blocks in the existing source buffer. Source offsets are
//! taken before preview transformations so a move never serializes a rendered note.
use super::{App, CCursor, CCursorRange, Page, pane_id};
use crate::{document, shortcuts};
use eframe::egui;
use pulldown_cmark::Event;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockAction {
    Up,
    Down,
    Duplicate,
    Copy,
    Recall,
    DropBefore(usize),
}

#[derive(Default)]
pub(super) struct Blocks {
    spans: Option<Vec<Span>>,
    pinned: Option<usize>,
    pub(super) scroll_to_cursor: bool,
}

struct Span {
    bytes: Range<usize>,
    chars: Range<usize>,
}

impl Blocks {
    pub(super) fn invalidate(&mut self) {
        self.spans = None;
        self.pinned = None;
    }

    fn spans(&mut self, text: &str) -> &[Span] {
        self.spans.get_or_insert_with(|| parse(text))
    }
}

/// Track top-level constructs only. A callout, table, list (including nested
/// items) or fenced program stays intact even if it contains blank lines.
fn parse(text: &str) -> Vec<Span> {
    let mut spans = vec![];
    let mut depth = 0;
    let (mut byte, mut character) = (0, 0);
    // Properties at the top aren't Markdown and never move.
    let text = &*flowstate_domain::note_query::blank_front_matter(text);
    for (event, raw) in document::markdown(text).into_offset_iter() {
        let top_level = depth == 0;
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        if !top_level || raw.start < byte {
            continue;
        }
        // Parser offsets can omit indentation. Move it with the source, but
        // leave the surrounding line endings and blank lines in their slots.
        let start = text[..raw.start].rfind('\n').map_or(0, |i| i + 1);
        if start < byte {
            continue;
        }
        let mut end = raw.end;
        let source = text[start..].trim_start();
        for (open, close) in [("\\begin{circuitikz}", "\\end{circuitikz}"), ("$$", "$$")] {
            if let Some(rest) = source.strip_prefix(open)
                && let Some(offset) = rest.find(close)
            {
                end = end.max(text.len() - rest.len() + offset + close.len());
            }
        }
        let body = text[start..end].trim_end_matches(['\n', '\r']);
        if body.is_empty() {
            continue;
        }
        let end = start + body.len();
        let first = character + text[byte..start].chars().count();
        character = first + body.chars().count();
        byte = end;
        spans.push(Span {
            bytes: start..end,
            chars: first..character,
        });
    }
    spans
}

fn block_at(spans: &[Span], caret: usize) -> Option<usize> {
    // End of a line still belongs to the preceding block. Empty lines do not.
    let index = spans.partition_point(|span| span.chars.end < caret);
    spans
        .get(index)
        .filter(|s| s.chars.start <= caret)
        .map(|_| index)
}

fn reorder(
    text: &str,
    spans: &[Span],
    from: usize,
    action: BlockAction,
    caret: usize,
) -> Option<(String, usize)> {
    let source = spans.get(from)?;
    let offset = if caret <= source.chars.end {
        caret.saturating_sub(source.chars.start)
    } else {
        0
    };
    let eol = if text
        .split_once('\n')
        .is_some_and(|(first, _)| first.ends_with('\r'))
    {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = String::with_capacity(text.len());
    if action == BlockAction::Duplicate {
        out.push_str(&text[..source.bytes.end]);
        out.push_str(eol);
        out.push_str(eol);
        let cursor = out.chars().count() + offset;
        out.push_str(&text[source.bytes.start..]);
        return Some((out, cursor));
    }
    let to = match action {
        BlockAction::Up => from.checked_sub(1)?,
        BlockAction::Down => from + 1,
        BlockAction::DropBefore(slot) => slot - usize::from(slot > from),
        BlockAction::Copy | BlockAction::Duplicate | BlockAction::Recall => return None,
    };
    if to == from || to >= spans.len() {
        return None;
    }
    let first = from.min(to);
    let last = from.max(to);
    out.push_str(&text[..spans[first].bytes.start]);
    // Tight boundaries such as "# Title\nText" can join two paragraphs
    // after a move. Add a blank line only at changed, tight boundaries.
    let tight = |slot: usize| {
        let gap = &text[spans[slot - 1].bytes.end..spans[slot].bytes.start];
        gap == "\n" || gap == "\r\n"
    };
    if first > 0 && tight(first) {
        out.push_str(eol);
    }
    let (left, gap, right) = if from < to {
        (
            spans[from + 1].bytes.start..spans[to].bytes.end,
            from + 1,
            source.bytes.clone(),
        )
    } else {
        (
            source.bytes.clone(),
            from,
            spans[to].bytes.start..spans[from - 1].bytes.end,
        )
    };
    let left_start = out.len();
    out.push_str(&text[left]);
    out.push_str(&text[spans[gap - 1].bytes.end..spans[gap].bytes.start]);
    if tight(gap) {
        out.push_str(eol);
    }
    let start = if from < to { out.len() } else { left_start };
    let cursor = out[..start].chars().count() + offset;
    out.push_str(&text[right]);
    if last + 1 < spans.len() && tight(last + 1) {
        out.push_str(eol);
    }
    out.push_str(&text[spans[last].bytes.end..]);
    Some((out, cursor))
}

fn popup_id() -> egui::Id {
    pane_id().with("block-actions")
}

impl App {
    pub(crate) fn editing_note_body(&self, ctx: &egui::Context) -> bool {
        self.page == Page::Notes
            && self.has_editor
            && self.reader.editing
            && !self.command_palette.is_open()
            && !egui::Popup::is_any_open(ctx)
            && ctx.memory(|m| m.has_focus(pane_id().with("source")))
    }

    pub(crate) fn edit_block(
        &mut self,
        ctx: &egui::Context,
        index: Option<usize>,
        action: BlockAction,
    ) {
        if self.page != Page::Notes || !self.has_editor || !self.reader.editing {
            return;
        }
        let id = pane_id().with("source");
        let Some(mut state) = egui::TextEdit::load_state(ctx, id) else {
            return;
        };
        let cursor = state.cursor.char_range().unwrap_or_default();
        let caret = cursor.primary.index;
        let text = &self.editor.content;
        let spans = self.reader.blocks.spans(text);
        let Some(from) = index.or_else(|| block_at(spans, caret)) else {
            self.info("Place the cursor inside a block first.");
            return;
        };
        ctx.memory_mut(|m| m.request_focus(id));
        if matches!(action, BlockAction::Copy | BlockAction::Recall) {
            let Some(span) = spans.get(from) else { return };
            let block = &text[span.bytes.clone()];
            if action == BlockAction::Copy {
                ctx.copy_text(block.to_owned());
                self.info("Copied Markdown block");
            } else if self.editor.id == 0 {
                self.info("Save the note to link a recall card.");
            } else if !self.question.is_empty() || !self.answer.is_empty() {
                self.info("Finish your current recall draft before starting another.");
            } else if block.len() > 12_000 {
                self.fail("This block exceeds the 12,000-byte answer limit. Select a shorter passage in the note.");
            } else {
                self.answer = block.to_owned();
                self.open_recall_form = true;
                self.page = Page::Study;
                self.info("Block added as the answer. Write a question and review the card.");
            }
            return;
        }
        let Some((updated, at)) = reorder(text, spans, from, action, caret) else {
            return;
        };
        if updated.len() > flowstate_domain::MAX_TEXT && updated.len() > text.len() {
            self.fail("This change would exceed the note size limit.");
            return;
        }
        let mut undo = state.undoer();
        undo.add_undo(&(cursor, text.clone()));
        self.editor.content = updated;
        let next = CCursorRange::one(CCursor::new(at));
        state.cursor.set_char_range(Some(next));
        undo.add_undo(&(next, self.editor.content.clone()));
        state.set_undoer(undo);
        state.store(ctx, id);
        self.reader.vim.mouse_selection();
        self.reader.blocks.scroll_to_cursor = true;
        self.changed();
        ctx.request_repaint();
    }
    pub(super) fn block_handle(
        &mut self,
        ui: &mut egui::Ui,
        output: &egui::text_edit::TextEditOutput,
    ) {
        let id = pane_id().with("block-grip");
        let popup = popup_id();
        let open = egui::Popup::is_id_open(ui.ctx(), popup);
        if self.command_palette.is_open() || (!open && egui::Popup::is_any_open(ui.ctx())) {
            return;
        }
        let blocks = &mut self.reader.blocks;
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let rect = output.response.rect.intersect(ui.clip_rect());
        // Do no work for a keyboard-only edit. One hover builds the offsets,
        // subsequent pointer motion reuses them until the buffer changes.
        if blocks.pinned.is_none()
            && (pointer.is_none_or(|p| !rect.contains(p))
                || (blocks.spans.is_none()
                    && !ui.input(|i| {
                        i.pointer.any_pressed()
                            || i.events
                                .iter()
                                .any(|e| matches!(e, egui::Event::PointerMoved(_)))
                    })))
        {
            return;
        }
        let pinned = blocks.pinned;
        let spans = blocks.spans(&self.editor.content);
        let at_pointer =
            pointer.map(|p| output.galley.cursor_from_pos(p - output.galley_pos).index);
        let Some(index) = pinned.or_else(|| block_at(spans, at_pointer?)) else {
            return;
        };
        let Some(span) = spans.get(index) else { return };
        let row = |at| {
            output
                .galley
                .pos_from_cursor(CCursor::new(at))
                .translate(output.galley_pos.to_vec2())
        };
        let first = row(span.chars.start);
        if pinned.is_none()
            && pointer.is_some_and(|p| p.y < first.top() || p.y > row(span.chars.end).bottom())
        {
            return;
        }
        let center = egui::pos2(output.galley_pos.x - 10., first.center().y);
        let grip = egui::Rect::from_center_size(center, egui::vec2(18., first.height().max(16.)));
        let response = ui
            .interact(grip, id, egui::Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text("Drag to reorder. Click for block actions.");
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Block actions")
        });
        let active = response.hovered() || open || response.dragged();
        let color = if active {
            ui.visuals().text_color()
        } else {
            ui.visuals().weak_text_color()
        };
        if active {
            ui.painter()
                .rect_filled(grip, 3., ui.visuals().widgets.hovered.weak_bg_fill);
        }
        for x in [-2., 2.] {
            for y in [-4., 0., 4.] {
                ui.painter()
                    .circle_filled(center + egui::vec2(x, y), 1.15, color);
            }
        }

        let mut requested = None;
        if (response.dragged() || response.drag_stopped())
            && let (Some(p), Some(at)) = (pointer, at_pointer)
            && rect.contains(p)
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let mut slot = spans.partition_point(|s| s.chars.end < at);
            if let Some(target) = spans.get(slot) {
                let middle = (row(target.chars.start).top() + row(target.chars.end).bottom()) / 2.;
                if p.y > middle {
                    slot += 1;
                }
            }
            let y = if let Some(next) = spans.get(slot) {
                row(next.chars.start).top() - 1.
            } else {
                row(spans.last().unwrap().chars.end).bottom() + 1.
            };
            if slot != index && slot != index + 1 {
                ui.painter().hline(
                    output.galley_pos.x..=rect.right() - 6.,
                    y,
                    egui::Stroke::new(2_f32, ui.visuals().selection.stroke.color),
                );
                if response.drag_stopped_by(egui::PointerButton::Primary) {
                    requested = Some(BlockAction::DropBefore(slot));
                }
            }
        }
        egui::Popup::menu(&response).id(popup).show(|ui| {
            for (label, action, enabled) in [
                ("Move up", BlockAction::Up, index != 0),
                ("Move down", BlockAction::Down, index + 1 < spans.len()),
                ("Duplicate", BlockAction::Duplicate, true),
                ("Copy Markdown", BlockAction::Copy, true),
                (
                    "Create recall card",
                    BlockAction::Recall,
                    self.editor.id != 0,
                ),
            ] {
                let keys = shortcuts::hint(ui.ctx(), shortcuts::Action::Block(action));
                let mut button = egui::Button::new(label);
                if !keys.is_empty() {
                    button = button.shortcut_text(keys);
                }
                if ui.add_enabled(enabled, button).clicked() {
                    requested = Some(action);
                    ui.close();
                }
            }
        });
        let still_open = egui::Popup::is_id_open(ui.ctx(), popup);
        blocks.pinned = (response.is_pointer_button_down_on() || response.dragged() || still_open)
            .then_some(index);
        if let Some(action) = requested {
            self.edit_block(ui.ctx(), Some(index), action);
        } else if response.drag_stopped()
            || (open && !still_open && ui.input(|i| i.key_pressed(egui::Key::Escape)))
        {
            output.response.request_focus();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton};
    use egui_kittest::{Harness, kittest::Queryable};
    use std::time::{Duration, Instant};

    #[test]
    fn structured_blocks_move_intact_and_preserve_source_offsets() {
        let parts = [
            "## Results",
            "α   β  \nnext line",
            "- [ ] First\n  - Nested\n- Second",
            "> [!tip] Details\n>\n> More",
            "| A | B |\n|---|---|\n| 1 | 2 |",
            "```rust\nlet x = 2;\n\n// blank above\n```",
            "$$\nE=mc^2\n\n+ W\n$$",
            "\\begin{circuitikz}\n\n\\draw (0,0) -- (1,0);\n\\end{circuitikz}",
            "---",
        ];
        for eol in ["\n", "\r\n"] {
            let parts = parts.map(|s| s.replace('\n', eol));
            let original = format!("{eol}{}{eol}", parts.join(&eol.repeat(2)));
            let spans = parse(&original);
            assert_eq!(
                spans
                    .iter()
                    .map(|s| &original[s.bytes.clone()])
                    .collect::<Vec<_>>(),
                parts
            );
            for (from, span) in spans.iter().enumerate() {
                assert_eq!(block_at(&spans, span.chars.start), Some(from));
                assert_eq!(block_at(&spans, span.chars.end), Some(from));
                assert_eq!(block_at(&spans, span.chars.end + eol.len()), None);
                for slot in 0..=spans.len() {
                    let change = reorder(
                        &original,
                        &spans,
                        from,
                        BlockAction::DropBefore(slot),
                        span.chars.start + 1,
                    );
                    if slot == from || slot == from + 1 {
                        assert!(change.is_none());
                        continue;
                    }
                    let (text, cursor) = change.unwrap();
                    let mut expected = parts.to_vec();
                    let moved = expected.remove(from);
                    let to = slot - usize::from(slot > from);
                    expected.insert(to, moved);
                    assert_eq!(text, format!("{eol}{}{eol}", expected.join(&eol.repeat(2))));
                    let reordered = parse(&text);
                    assert_eq!(cursor, reordered[to].chars.start + 1);
                }
            }
        }
    }

    #[test]
    fn moving_a_tight_heading_keeps_separate_paragraphs() {
        let text = "First\n## Section\nLast";
        let spans = parse(text);
        let (moved, _) = reorder(text, &spans, 1, BlockAction::Up, 0).unwrap();
        assert_eq!(moved, "## Section\n\nFirst\n\nLast");
        assert_eq!(parse(&moved).len(), 3);
        assert!(reorder(text, &spans, 0, BlockAction::Up, 0).is_none());
        assert!(reorder(text, &spans, 2, BlockAction::Down, 0).is_none());
        assert!(parse("  \n\n").is_empty());
    }

    #[test]
    fn keyboard_and_drag_edits_use_note_undo_and_keep_focus() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blocks.db");
        let content = "αlpha\n\nBeta\n\nGamma";
        let note = flowstate_storage::Store::open(&path)
            .unwrap()
            .save_note(&flowstate_domain::Note {
                title: "Block controls".into(),
                content: content.into(),
                ..Default::default()
            })
            .unwrap();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1100., 760.))
            .build_eframe(|cc| App::new(cc, path));
        let start = Instant::now();
        while !harness.state().ready || harness.state().workspace.notes.is_empty() {
            assert!(start.elapsed() < Duration::from_secs(5));
            harness.step();
            std::thread::sleep(Duration::from_millis(5));
        }
        harness.state_mut().open_note(note.id);
        harness.state_mut().start_editing();
        harness.step();
        harness.step();
        let source = pane_id().with("source");
        let body = harness.ctx.read_response(source).unwrap().rect;
        let top = body.left_top() + egui::vec2(10., 20.);
        let end = top + egui::vec2(35., 135.);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        for event in [
            Event::PointerMoved(top),
            button(top, true),
            Event::PointerMoved(end),
            button(end, false),
        ] {
            harness.input_mut().events.push(event);
            harness.step();
        }
        assert_eq!(harness.state().editor.content, "Beta\n\nGamma\n\nαlpha");
        assert!(harness.ctx.memory(|m| m.has_focus(source)));
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        harness.step();
        assert_eq!(harness.state().editor.content, content);

        harness
            .state_mut()
            .reader
            .vim
            .restore(r#"{"enabled":true}"#)
            .unwrap();
        harness.input_mut().events.push(Event::Text("gg".into()));
        harness.step();
        harness.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
        harness.step();
        assert_eq!(harness.state().editor.content, "Beta\n\nαlpha\n\nGamma");
        harness.key_press_modifiers(Modifiers::ALT | Modifiers::SHIFT, Key::ArrowDown);
        harness.step();
        assert_eq!(
            harness.state().editor.content,
            "Beta\n\nαlpha\n\nαlpha\n\nGamma"
        );
        harness.input_mut().events.push(Event::Text("uu".into()));
        harness.step();
        assert_eq!(harness.state().editor.content, content);
        let title = pane_id().with("title");
        harness.ctx.memory_mut(|m| m.request_focus(title));
        harness.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
        harness.step();
        assert_eq!(harness.state().editor.content, content);

        harness.input_mut().events.push(Event::PointerMoved(top));
        harness.step();
        harness.get_by_label("Block actions").click();
        harness.step();
        harness.step();
        harness.get_by_label("Create recall card").click();
        harness.step();
        assert_eq!(harness.state().page, Page::Study);
        assert_eq!(harness.state().answer, "αlpha");
        assert_eq!(harness.state().editor.id, note.id);
        assert!(harness.state().workspace.cards.is_empty());

        // A second block must not overwrite an unfinished card.
        harness.state_mut().page = Page::Notes;
        let ctx = harness.ctx.clone();
        harness
            .state_mut()
            .edit_block(&ctx, Some(1), BlockAction::Recall);
        assert_eq!(harness.state().answer, "αlpha");
        assert_eq!(harness.state().page, Page::Notes);
    }
}
