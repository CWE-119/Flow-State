//! Modal editing for the note body. Insert mode uses egui's native text input.
mod keymap;
mod motion;

use eframe::egui::{
    self, Context, Event, Id, Key,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};
use keymap::{Action, Insert, Keymap, Match, Operator, Preferences, Stroke};
use motion::Motion;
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
        let preferences = serde_json::from_str::<Preferences>(value)
            .map_err(|error| format!("Could not load Vim settings. {error}"))?;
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
            if draft.show(ui) {
                self.settings_error = None;
            }
            ui.horizontal_wrapped(|ui| {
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
        });
        if let Some(error) = &self.settings_error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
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
            self.operator = None;
            return;
        };
        let at = match self.mode {
            Mode::Visual { at, .. } => motion::normal(edit.text, at.min(edit.text.len())),
            _ => motion::normal(edit.text, edit.position()),
        };
        if let Some((operator, before_count)) = self.operator.take() {
            let steps = before_count.saturating_mul(count.unwrap_or(1));
            match action {
                Action::Move(motion) => {
                    let change_word = operator == Operator::Change
                        && motion == Motion::Word
                        && !edit.text[at..].starts_with(char::is_whitespace);
                    let target = if change_word {
                        let end = motion::word_end(edit.text, at);
                        if steps == 1 {
                            end
                        } else {
                            Motion::EndWord.target(
                                edit.text,
                                end,
                                Some(steps - 1),
                                &mut self.column,
                            )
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
                        let end = if motion == Motion::Word
                            && !inclusive
                            && steps == 1
                            && at < end_of_line
                        {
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
                let target = motion::normal(edit.text, target);
                if let Mode::Visual { anchor, lines, .. } = self.mode {
                    self.select(edit, anchor, target, lines);
                } else {
                    edit.go(target);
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
        let available = focusflow_domain::MAX_TEXT
            .saturating_sub(edit.text.len() - range.len() + usize::from(newline));
        let count = count.min(available / register.text.len().max(1));
        if count == 0 {
            return;
        }
        let mut inserted = register.text.repeat(count);
        if newline {
            inserted.insert(0, '\n');
        }
        let at = if register.lines {
            range.start + usize::from(newline)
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
        if size > focusflow_domain::MAX_TEXT && size > self.text.len() {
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
