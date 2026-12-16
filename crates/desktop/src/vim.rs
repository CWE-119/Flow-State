//! Modal editing for the note body. Insert mode uses egui's native text input.
mod keymap;
mod motion;

use eframe::egui::{
    self, Context, Event, Id, Key,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};
use keymap::{Action, Insert, Keymap, Match, Operator, Preferences, Stroke};
use motion::{Find, Motion};
use std::{mem, ops::Range};

pub(crate) const SETTING: &str = "ui.editor.vim";
type Undo = egui::util::undoer::Undoer<(CCursorRange, String)>;

#[derive(Clone, Copy, Default)]
enum Mode {
    #[default]
    Normal,
    Insert,
    Visual {
        anchor: usize,
        at: usize,
        lines: bool,
    },
}

#[derive(Clone, Copy)]
enum Object {
    Inner,
    Around,
}

struct Register {
    text: String,
    lines: bool,
}

pub(crate) struct Vim {
    preferences: Preferences,
    draft: Option<Preferences>,
    settings_error: Option<String>,
    keymap: Keymap,
    mode: Mode,
    keys: Vec<Stroke>,
    count: Option<usize>,
    operator: Option<(Operator, usize)>,
    object: Option<Object>,
    pending_find: Option<(bool, bool)>,
    last_find: Option<Find>,
    column: Option<usize>,
    register: Option<Register>,
    deferred: Vec<Event>,
}

impl Default for Vim {
    fn default() -> Self {
        let preferences = Preferences::default();
        Self {
            keymap: Keymap::parse(&preferences).expect("default Vim bindings"),
            preferences,
            draft: None,
            settings_error: None,
            mode: Mode::Normal,
            keys: Vec::new(),
            count: None,
            operator: None,
            object: None,
            pending_find: None,
            last_find: None,
            column: None,
            register: None,
            deferred: Vec::new(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Input {
    pub(crate) changed: bool,
    pub(crate) moved: bool,
}

impl Vim {
    pub(crate) fn enabled(&self) -> bool {
        self.preferences.enabled
    }

    pub(crate) fn mode_name(&self) -> &'static str {
        if self.pending_find.is_some() {
            return "FIND CHAR";
        }
        match self.mode {
            Mode::Normal => "NORMAL",
            Mode::Insert => "INSERT",
            Mode::Visual { lines: false, .. } => "VISUAL",
            Mode::Visual { lines: true, .. } => "VISUAL LINE",
        }
    }

    pub(crate) fn inserting(&self) -> bool {
        !self.enabled() || matches!(self.mode, Mode::Insert)
    }

    pub(crate) fn normal_mode(&self) -> bool {
        self.enabled() && matches!(self.mode, Mode::Normal)
    }

    pub(crate) fn reset(&mut self) {
        self.mode = Mode::Normal;
        self.clear_command();
        self.column = None;
        self.deferred.clear();
    }

    fn clear_command(&mut self) {
        self.keys.clear();
        self.count = None;
        self.operator = None;
        self.object = None;
        self.pending_find = None;
    }

    pub(crate) fn begin_insert(&mut self) {
        self.clear_command();
        self.column = None;
        self.mode = Mode::Insert;
    }

    pub(crate) fn mouse_selection(&mut self) {
        self.clear_command();
        self.column = None;
        if matches!(self.mode, Mode::Visual { .. }) {
            self.mode = Mode::Normal;
        }
    }

    pub(crate) fn restore(&mut self, value: &str) -> Result<(), String> {
        let mut preferences = serde_json::from_str::<Preferences>(value)
            .map_err(|error| format!("Could not load Vim settings. {error}"))?;
        preferences.preserve_existing_bindings();
        self.keymap = Keymap::parse(&preferences)?;
        self.preferences = preferences;
        self.draft = None;
        self.settings_error = None;
        self.reset();
        Ok(())
    }

    pub(crate) fn settings(&mut self, ui: &mut egui::Ui, saving: bool) -> Option<String> {
        let draft = self.draft.get_or_insert_with(|| self.preferences.clone());
        let mut save = false;
        ui.add_enabled_ui(!saving, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut draft.enabled, "Vim mode in notes");
                save = ui
                    .add_enabled(
                        *draft != self.preferences,
                        egui::Button::new("Save Vim settings"),
                    )
                    .clicked();
                if ui.button("Restore default bindings").clicked() {
                    draft.reset();
                    self.settings_error = None;
                }
            });
            if let Some(error) = &self.settings_error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            } else {
                ui.label("Use sequences like gg or <C-r>. Leave a binding blank to disable it.");
            }
            if draft.bindings(ui) {
                self.settings_error = None;
            }
        });
        if save {
            match Keymap::parse(draft) {
                Ok(_) => match serde_json::to_string(draft) {
                    Ok(value) => return Some(value),
                    Err(error) => self.settings_error = Some(error.to_string()),
                },
                Err(error) => self.settings_error = Some(error),
            }
        }
        None
    }

    pub(crate) fn input(
        &mut self,
        ctx: &Context,
        id: Id,
        text: &mut String,
        blocked: bool,
    ) -> Input {
        if !self.enabled() {
            return Input::default();
        }
        if blocked || !ctx.memory(|memory| memory.has_focus(id)) {
            self.clear_command();
            self.deferred.clear();
            return Input::default();
        }
        if self.deferred.is_empty() && !ctx.input(|input| input.events.iter().any(editor_input)) {
            return Input::default();
        }
        let mut input = mem::take(&mut self.deferred);
        input.extend(ctx.input_mut(|input| mem::take(&mut input.events)));
        let mut events = input.into_iter();
        let mut forwarded = Vec::new();
        let mut native_edit = false;
        let mut edit = Edit::new(
            text,
            egui::TextEdit::load_state(ctx, id).unwrap_or_default(),
        );
        if let Mode::Visual { anchor, at, .. } = self.mode
            && (!edit.text.is_char_boundary(anchor) || !edit.text.is_char_boundary(at))
        {
            self.reset();
        }

        while let Some(event) = events.next() {
            if matches!(
                event,
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                }
            ) {
                if native_edit {
                    // Commit native typing before interpreting commands after Escape.
                    self.deferred.push(event);
                    self.deferred.extend(events);
                    ctx.request_repaint();
                    break;
                }
                self.escape(&mut edit);
                continue;
            }
            if matches!(self.mode, Mode::Insert) {
                native_edit |= editor_input(&event);
                forwarded.push(event);
                continue;
            }
            match event {
                Event::Text(text) => {
                    for (offset, ch) in text.char_indices() {
                        if matches!(self.mode, Mode::Insert) {
                            forwarded.push(Event::Text(text[offset..].into()));
                            native_edit = true;
                            break;
                        }
                        self.stroke(ctx, &mut edit, Stroke::Text(ch));
                    }
                }
                Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    ..
                } => match (key, modifiers) {
                    (Key::Z, mods) if mods.command => {
                        self.reset();
                        edit.history(mods.shift);
                    }
                    (Key::Y, mods) if mods.command => {
                        self.reset();
                        edit.history(true);
                    }
                    (Key::A, mods) if mods.command => {
                        self.reset();
                        edit.select(edit.text.len(), 0);
                    }
                    _ => {
                        if let Some(stroke) = Stroke::from_key(key, modifiers) {
                            self.stroke(ctx, &mut edit, stroke);
                        }
                    }
                },
                Event::Copy | Event::Cut => {
                    let range = edit.selection();
                    if !range.is_empty() {
                        ctx.copy_text(edit.text[range.clone()].to_owned());
                        if matches!(event, Event::Cut) {
                            edit.replace(range.clone(), "", range.start);
                            self.reset();
                        }
                    }
                }
                Event::Paste(text) => {
                    let range = edit.selection();
                    let at = range.start + text.len();
                    edit.replace(range, &text, at);
                    edit.go(motion::normal(edit.text, edit.position()));
                    self.reset();
                }
                Event::Ime(_) => {}
                other => forwarded.push(other),
            }
        }
        ctx.input_mut(|input| input.events = forwarded);
        edit.finish(ctx, id)
    }

    fn escape(&mut self, edit: &mut Edit<'_>) {
        let at = match self.mode {
            Mode::Insert => {
                let at = edit.position();
                motion::previous(edit.text, at).max(motion::line_start(edit.text, at))
            }
            Mode::Visual { at, .. } => at.min(edit.text.len()),
            Mode::Normal => edit.position(),
        };
        self.reset();
        edit.go(motion::normal(edit.text, at));
    }

    fn stroke(&mut self, ctx: &Context, edit: &mut Edit<'_>, stroke: Stroke) {
        // A target character is literal, including digits and remapped keys.
        if let Some((forward, till)) = self.pending_find.take() {
            if let Stroke::Text(character) = stroke {
                let find = Find {
                    forward,
                    till,
                    character,
                };
                self.last_find = Some(find);
                self.find(ctx, edit, find, false);
            } else {
                self.clear_command();
            }
            return;
        }
        if self.keys.is_empty()
            && let Stroke::Text(digit @ '0'..='9') = stroke
            && (digit != '0' || self.count.is_some())
        {
            let value = self.count.unwrap_or(0);
            self.count = Some(
                value
                    .saturating_mul(10)
                    .saturating_add(digit as usize - '0' as usize),
            );
            return;
        }
        self.keys.push(stroke);
        let action = match self.keymap.find(&self.keys) {
            Match::Action(action) => Some(action),
            Match::Prefix => return,
            Match::None if self.keys.len() == 1 => arrow(stroke).map(Action::Move),
            Match::None => None,
        };
        self.keys.clear();
        let count = self.count.take();
        let Some(action) = action else {
            self.clear_command();
            return;
        };
        let at = self.position(edit);
        if let Some(object) = self.object.take() {
            let operator = self.operator.take();
            if let Action::Move(word @ (Motion::Word | Motion::BigWord)) = action {
                let steps = operator
                    .map_or(1, |(_, n)| n)
                    .saturating_mul(count.unwrap_or(1));
                let span = motion::word_object(
                    edit.text,
                    at,
                    word == Motion::BigWord,
                    matches!(object, Object::Around),
                    steps,
                );
                if !span.is_empty() {
                    if let Some((operator, _)) = operator {
                        self.operate(ctx, edit, operator, span, false);
                    } else {
                        self.select(
                            edit,
                            span.start,
                            motion::previous(edit.text, span.end),
                            false,
                        );
                    }
                }
            }
            return;
        }
        if (self.operator.is_some() || matches!(self.mode, Mode::Visual { .. }))
            && let Action::Insert(where_ @ (Insert::Here | Insert::After)) = action
        {
            // Resolve the configured keys for i/a and w/W in context. For
            // example, remapping w to m also makes cim change the inner word.
            self.object = Some(if where_ == Insert::Here {
                Object::Inner
            } else {
                Object::Around
            });
            self.count = count;
            self.column = None;
            return;
        }
        if !matches!(action, Action::Find { .. } | Action::RepeatFind { .. })
            && let Some((operator, before_count)) = self.operator.take()
        {
            let steps = before_count.saturating_mul(count.unwrap_or(1));
            match action {
                Action::Move(motion) => {
                    let word = matches!(motion, Motion::Word | Motion::BigWord);
                    let change_word = operator == Operator::Change
                        && word
                        && at < edit.text.len()
                        && !edit.text[at..].starts_with(char::is_whitespace);
                    let target = if change_word {
                        let big = motion == Motion::BigWord;
                        let end = motion::word_end(edit.text, at, big);
                        if steps == 1 {
                            end
                        } else {
                            let next_end = if big {
                                Motion::EndBigWord
                            } else {
                                Motion::EndWord
                            };
                            next_end.target(edit.text, end, Some(steps - 1), &mut self.column)
                        }
                    } else {
                        let count = if before_count == 1 {
                            count
                        } else {
                            Some(steps)
                        };
                        motion.target(edit.text, at, count, &mut self.column)
                    };
                    let inclusive = motion.inclusive() || change_word;
                    let span = if motion.linewise() {
                        motion::lines(edit.text, at, target)
                    } else {
                        let end = at.max(target);
                        let end_of_line = motion::line_end(edit.text, at);
                        let end = if word && !inclusive && steps == 1 && at < end_of_line {
                            end.min(end_of_line)
                        } else {
                            end
                        };
                        at.min(target)..if inclusive {
                            motion::next(edit.text, end)
                        } else {
                            end
                        }
                    };
                    self.operate(ctx, edit, operator, span, motion.linewise());
                }
                Action::Operate(again) if again == operator => {
                    let last = motion::move_lines(edit.text, at, steps.saturating_sub(1), true);
                    let span = motion::lines(edit.text, at, last);
                    self.operate(ctx, edit, operator, span, true);
                }
                _ => {}
            }
            return;
        }
        if !matches!(action, Action::Move(_)) {
            self.column = None;
        }
        match action {
            Action::Move(motion) => {
                let target = motion.target(edit.text, at, count, &mut self.column);
                self.move_to(edit, target);
            }
            Action::Find { forward, till } => {
                self.pending_find = Some((forward, till));
                self.count = count;
            }
            Action::RepeatFind { reverse } => {
                if let Some(mut find) = self.last_find {
                    find.forward ^= reverse;
                    self.count = count;
                    self.find(ctx, edit, find, true);
                } else {
                    self.clear_command();
                }
            }
            Action::Insert(where_) => self.insert(edit, at, where_),
            Action::Visual { lines } => match self.mode {
                Mode::Visual {
                    lines: previous, ..
                } if previous == lines => self.escape(edit),
                Mode::Visual { anchor, .. } => self.select(edit, anchor, at, lines),
                _ => self.select(edit, at, at, lines),
            },
            Action::Operate(operator) => {
                if let Mode::Visual { lines, .. } = self.mode {
                    let span = edit.selection();
                    self.operate(ctx, edit, operator, span, lines);
                } else {
                    self.operator = Some((operator, count.unwrap_or(1)));
                }
            }
            Action::DeleteChar => {
                if let Mode::Visual { lines, .. } = self.mode {
                    let span = edit.selection();
                    self.operate(ctx, edit, Operator::Delete, span, lines);
                } else {
                    let end = Motion::Right.target(edit.text, at, count, &mut None);
                    self.operate(ctx, edit, Operator::Delete, at..end, false);
                }
            }
            Action::Put { after } => self.put(edit, at, count.unwrap_or(1), after),
            Action::Undo | Action::Redo => {
                self.reset();
                edit.history(action == Action::Redo);
            }
        }
    }

    fn position(&self, edit: &Edit<'_>) -> usize {
        let at = match self.mode {
            Mode::Visual { at, .. } => at.min(edit.text.len()),
            _ => edit.position(),
        };
        motion::normal(edit.text, at)
    }

    fn move_to(&mut self, edit: &mut Edit<'_>, target: usize) {
        let target = motion::normal(edit.text, target);
        if let Mode::Visual { anchor, lines, .. } = self.mode {
            self.select(edit, anchor, target, lines);
        } else {
            edit.go(target);
        }
    }

    fn find(&mut self, ctx: &Context, edit: &mut Edit<'_>, find: Find, repeat: bool) {
        let at = self.position(edit);
        let operator = self.operator.take();
        let steps = operator
            .map_or(1, |(_, n)| n)
            .saturating_mul(self.count.take().unwrap_or(1));
        self.column = None;
        let Some(target) = find.target(edit.text, at, steps, repeat) else {
            return;
        };
        if let Some((operator, _)) = operator {
            let span = if find.forward {
                at..motion::next(edit.text, target)
            } else {
                target..at
            };
            self.operate(ctx, edit, operator, span, false);
        } else {
            self.move_to(edit, target);
        }
    }

    fn select(&mut self, edit: &mut Edit<'_>, anchor: usize, at: usize, lines: bool) {
        self.mode = Mode::Visual { anchor, at, lines };
        let range = if lines {
            motion::lines(edit.text, anchor, at)
        } else {
            anchor.min(at)..motion::next(edit.text, anchor.max(at))
        };
        if at < anchor {
            edit.select(range.start, range.end);
        } else {
            edit.select(range.end, range.start);
        }
    }

    fn insert(&mut self, edit: &mut Edit<'_>, at: usize, where_: Insert) {
        let at = match where_ {
            Insert::Here => at,
            Insert::After => motion::next(edit.text, at).min(motion::line_end(edit.text, at)),
            Insert::Start => motion::nonblank(edit.text, at),
            Insert::End => motion::line_end(edit.text, at),
            Insert::Above => {
                let start = motion::line_start(edit.text, at);
                edit.replace(start..start, "\n", start);
                start
            }
            Insert::Below => {
                let end = motion::line_end(edit.text, at);
                if edit.replace(end..end, "\n", end + 1) {
                    end + 1
                } else {
                    end
                }
            }
        };
        edit.go(at);
        self.begin_insert();
    }

    fn operate(
        &mut self,
        ctx: &Context,
        edit: &mut Edit<'_>,
        operator: Operator,
        mut span: Range<usize>,
        lines: bool,
    ) {
        self.mode = Mode::Normal;
        if !span.is_empty() {
            let mut captured = edit.text[span.clone()].to_owned();
            if lines && !captured.ends_with('\n') {
                captured.push('\n');
            }
            if operator == Operator::Yank {
                ctx.copy_text(captured.clone());
            }
            self.register = Some(Register {
                text: captured,
                lines,
            });
        }
        let start = span.start;
        match operator {
            Operator::Yank => edit.go(motion::normal(edit.text, start)),
            Operator::Change => {
                let replacement = if lines && edit.text[span.clone()].ends_with("\r\n") {
                    "\r\n"
                } else if lines && edit.text[span.clone()].ends_with('\n') {
                    "\n"
                } else {
                    ""
                };
                edit.replace(span, replacement, start);
                edit.go(start);
                self.begin_insert();
            }
            Operator::Delete => {
                if lines && span.end == edit.text.len() && !edit.text.ends_with('\n') {
                    span.start = motion::previous(edit.text, span.start);
                }
                let at = span.start;
                edit.replace(span, "", at);
                edit.go(motion::normal(edit.text, at));
            }
        }
    }

    fn put(&mut self, edit: &mut Edit<'_>, at: usize, count: usize, after: bool) {
        let Some(register) = &self.register else {
            return;
        };
        let (range, newline) = if matches!(self.mode, Mode::Visual { .. }) {
            (edit.selection(), false)
        } else if register.lines {
            let (insertion, newline) = if after {
                motion::following_line(edit.text, at)
                    .map_or((edit.text.len(), !edit.text.is_empty()), |start| {
                        (start, false)
                    })
            } else {
                (motion::line_start(edit.text, at), false)
            };
            (insertion..insertion, newline)
        } else {
            let insertion = if after {
                motion::next(edit.text, at).min(motion::line_end(edit.text, at))
            } else {
                at
            };
            (insertion..insertion, false)
        };
        let available = flowstate_domain::MAX_TEXT.saturating_sub(edit.text.len() - range.len());
        let count = count.min(available / register.text.len().max(1));
        if count == 0 {
            return;
        }
        let mut inserted = register.text.repeat(count);
        let mut offset = 0;
        if register.lines && range.end == edit.text.len() && !edit.text.ends_with('\n') {
            // A linewise register includes a line break. At EOF that break
            // separates the old last line from the new one, without adding
            // a second empty line or splitting a CRLF pair.
            let ending = if inserted.ends_with("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            inserted.truncate(inserted.len() - ending.len());
            if newline {
                inserted.insert_str(0, ending);
                offset = ending.len();
            }
        }
        let at = if register.lines {
            range.start + offset
        } else {
            range.start + motion::previous(&inserted, inserted.len())
        };
        edit.replace(range, &inserted, at);
        self.mode = Mode::Normal;
    }
}

fn editor_input(event: &Event) -> bool {
    matches!(
        event,
        Event::Text(_)
            | Event::Paste(_)
            | Event::Copy
            | Event::Cut
            | Event::Ime(_)
            | Event::Key { pressed: true, .. }
    )
}

fn arrow(stroke: Stroke) -> Option<Motion> {
    Some(match stroke {
        Stroke::Named(Key::ArrowLeft) => Motion::Left,
        Stroke::Named(Key::ArrowDown) => Motion::Down,
        Stroke::Named(Key::ArrowUp) => Motion::Up,
        Stroke::Named(Key::ArrowRight) => Motion::Right,
        Stroke::Named(Key::Home) => Motion::LineStart,
        Stroke::Named(Key::End) => Motion::LineEnd,
        _ => return None,
    })
}

struct Edit<'a> {
    text: &'a mut String,
    widget: TextEditState,
    initial: CCursorRange,
    cursor: CCursorRange,
    undo: Option<Undo>,
    changed: bool,
}

impl<'a> Edit<'a> {
    fn new(text: &'a mut String, widget: TextEditState) -> Self {
        let initial = widget.cursor.char_range().unwrap_or_default();
        Self {
            text,
            widget,
            initial,
            cursor: initial,
            undo: None,
            changed: false,
        }
    }

    fn byte(&self, cursor: CCursor) -> usize {
        self.text
            .char_indices()
            .nth(cursor.index)
            .map_or(self.text.len(), |(byte, _)| byte)
    }

    fn position(&self) -> usize {
        self.byte(self.cursor.primary)
    }

    fn selection(&self) -> Range<usize> {
        let [start, end] = self.cursor.sorted_cursors();
        self.byte(start)..self.byte(end)
    }

    fn select(&mut self, at: usize, anchor: usize) {
        let cursor = |byte| CCursor::new(self.text[..byte].chars().count());
        self.cursor = CCursorRange::two(cursor(anchor), cursor(at));
    }

    fn go(&mut self, at: usize) {
        let cursor = CCursor::new(self.text[..at].chars().count());
        self.cursor = CCursorRange::one(cursor);
    }

    fn checkpoint(&mut self) {
        self.undo
            .get_or_insert_with(|| self.widget.undoer())
            .add_undo(&(self.cursor, self.text.clone()));
    }

    fn replace(&mut self, range: Range<usize>, replacement: &str, at: usize) -> bool {
        if self.text[range.clone()] == *replacement {
            return true;
        }
        let size = self.text.len() - range.len() + replacement.len();
        if size > flowstate_domain::MAX_TEXT && size > self.text.len() {
            return false;
        }
        self.checkpoint();
        self.text.replace_range(range, replacement);
        self.go(at.min(self.text.len()));
        self.checkpoint();
        self.changed = true;
        true
    }

    fn history(&mut self, redo: bool) {
        let undo = self.undo.get_or_insert_with(|| self.widget.undoer());
        let mut current = (self.cursor, self.text.clone());
        loop {
            let choice = if redo {
                undo.redo(&current)
            } else {
                undo.undo(&current)
            };
            let Some(previous) = choice else {
                break;
            };
            if previous.1 != *self.text {
                self.cursor = previous.0;
                self.text.clone_from(&previous.1);
                self.changed = true;
                break;
            }
            if *previous == current {
                break;
            }
            // Egui can also save cursor-only changes as undo points.
            current.0 = previous.0;
        }
    }

    fn finish(mut self, ctx: &Context, id: Id) -> Input {
        self.widget.cursor.set_char_range(Some(self.cursor));
        if let Some(undo) = self.undo {
            self.widget.set_undoer(undo);
        }
        self.widget.store(ctx, id);
        Input {
            changed: self.changed,
            moved: self.cursor != self.initial,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(vim: &mut Vim, text: &mut String, keys: &str) -> CCursorRange {
        let ctx = Context::default();
        let mut edit = Edit::new(text, TextEditState::default());
        for ch in keys.chars() {
            vim.stroke(&ctx, &mut edit, Stroke::Text(ch));
        }
        edit.cursor
    }

    #[test]
    fn character_search_respects_lines_operators_repeats_and_literal_counts() {
        let mut vim = Vim::default();
        let mut text = "a1b1c1d\nx".to_owned();
        assert_eq!(run(&mut vim, &mut text, "2f1;,").primary.index, 3);
        assert_eq!(run(&mut vim, &mut text, "t1;").primary.index, 2);
        assert_eq!(run(&mut vim, &mut text, "$F1").primary.index, 5);
        assert_eq!(run(&mut vim, &mut text, "$2T1").primary.index, 4);
        run(&mut vim, &mut text, "dfx");
        assert_eq!(text, "a1b1c1d\nx");
        run(&mut vim, &mut text, "2df1");
        assert_eq!(text, "c1d\nx");
        let mut text = "x=e\u{301} + y".to_owned();
        let selection = run(&mut vim, &mut text, "vfe");
        assert_eq!(selection.slice_str(&text), "x=e\u{301}");
        vim.reset();
        run(&mut vim, &mut text, "dt+");
        assert_eq!(text, "+ y");
    }

    #[test]
    fn word_objects_follow_remapped_keys_and_visual_selections() {
        let mut vim = Vim::default();
        vim.restore(r#"{"enabled":true,"overrides":{"word":"t","up":"Wk"}}"#)
            .unwrap();
        let mut text = "café.α + β".to_owned();
        let selected = run(&mut vim, &mut text, "llvit");
        assert_eq!(selected.slice_str(&text), "café");
        vim.reset();
        run(&mut vim, &mut text, "lcit");
        assert_eq!(text, ".α + β");
        assert!(vim.inserting());
        vim.reset();
        run(&mut vim, &mut text, "di?");
        assert_eq!(text, ".α + β");
        assert!(vim.operator.is_none() && vim.object.is_none());
    }

    #[test]
    fn editor_settings_validate_and_save_custom_keys_across_restarts() {
        use crate::{
            app::{App, Page},
            views::SettingsSection,
        };
        use egui::{Key, Modifiers};
        use egui_kittest::{Harness, kittest::Queryable};
        use std::time::{Duration, Instant};

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vim-settings.db");
        let launch = || {
            Harness::builder()
                .with_size(egui::vec2(1100., 860.))
                .build_eframe(|cc| App::new(cc, path.clone()))
        };
        let wait_for = |app: &mut Harness<'_, App>, ready: fn(&App) -> bool| {
            let start = Instant::now();
            while !ready(app.state()) {
                assert!(start.elapsed() < Duration::from_secs(5));
                app.step();
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let mut app = launch();
        wait_for(&mut app, |app| app.ready);
        app.state_mut().page = Page::Settings;
        app.state_mut().settings_section = SettingsSection::Editor;
        app.step();
        app.step();
        app.get_by_label("Vim mode in notes").click();
        app.step();
        for key in ["k", "m"] {
            app.get_by_label("Down").click();
            app.step();
            app.key_press_modifiers(Modifiers::COMMAND, Key::A);
            app.get_by_label("Down").type_text(key);
            app.step();
            assert_eq!(app.get_by_label("Down").value().as_deref(), Some(key));
            app.get_by_label("Save Vim settings").click();
            app.step();
            if key == "k" {
                assert!(
                    app.state()
                        .reader
                        .vim
                        .settings_error
                        .as_deref()
                        .unwrap()
                        .contains("conflicts")
                );
                assert!(!app.state().reader.vim.enabled());
            }
        }
        wait_for(&mut app, |app| app.reader.vim.enabled());
        assert!(app.state().pending_forms.is_empty());
        drop(app);
        let mut reopened = launch();
        wait_for(&mut reopened, |app| app.reader.vim.enabled());
        let cursor = run(
            &mut reopened.state_mut().reader.vim,
            &mut "a\nb".into(),
            "m",
        );
        assert_eq!(cursor.primary.index, 2);
    }

    #[test]
    fn linewise_put_preserves_final_newline_and_word_objects_accept_counts() {
        for (source, expected) in [
            ("one\ntwo", "two\none"),
            ("one\r\ntwo", "two\r\none"),
            ("one\ntwo\n", "two\none\n"),
        ] {
            let mut text = source.to_owned();
            run(&mut Vim::default(), &mut text, "ddp");
            assert_eq!(text, expected);
        }
        let mut text = "x²/y  +3.0  result".to_owned();
        run(&mut Vim::default(), &mut text, "l2daW");
        assert_eq!(text, "result");
    }
}
