use super::motion::Motion;
use eframe::egui::{self, Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operator {
    Delete,
    Change,
    Yank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Insert {
    Here,
    After,
    Start,
    End,
    Above,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Move(Motion),
    Insert(Insert),
    Operate(Operator),
    Visual { lines: bool },
    DeleteChar,
    Put { after: bool },
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stroke {
    Text(char),
    Control(Key),
    Named(Key),
}

impl Stroke {
    pub(super) fn from_key(key: Key, modifiers: Modifiers) -> Option<Self> {
        if modifiers.ctrl && !modifiers.mac_cmd && !modifiers.shift && !modifiers.alt {
            Some(Self::Control(key))
        } else if modifiers.is_none() && Self::named(key) {
            Some(Self::Named(key))
        } else {
            None
        }
    }

    fn named(key: Key) -> bool {
        matches!(
            key,
            Key::ArrowLeft
                | Key::ArrowDown
                | Key::ArrowUp
                | Key::ArrowRight
                | Key::Home
                | Key::End
                | Key::Backspace
                | Key::Delete
        )
    }

    fn parse(name: &str) -> Option<Self> {
        if let Some(key) = name.strip_prefix("C-").and_then(Key::from_name) {
            if matches!(
                key,
                Key::A | Key::C | Key::V | Key::X | Key::Y | Key::Z | Key::Escape | Key::Tab
            ) || crate::shortcuts::reserves_control_key(key)
            {
                return None;
            }
            return Some(Self::Control(key));
        }
        Key::from_name(name)
            .filter(|key| Self::named(*key))
            .map(Self::Named)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub(super) enabled: bool,
    overrides: BTreeMap<String, String>,
}

struct Binding {
    name: &'static str,
    label: &'static str,
    default: &'static str,
    action: Action,
}

const fn bind(
    name: &'static str,
    label: &'static str,
    default: &'static str,
    action: Action,
) -> Binding {
    Binding {
        name,
        label,
        default,
        action,
    }
}

const MOTIONS: &[Binding] = &[
    bind("left", "Left", "h", Action::Move(Motion::Left)),
    bind("down", "Down", "j", Action::Move(Motion::Down)),
    bind("up", "Up", "k", Action::Move(Motion::Up)),
    bind("right", "Right", "l", Action::Move(Motion::Right)),
    bind("word", "Next word", "w", Action::Move(Motion::Word)),
    bind(
        "back_word",
        "Previous word",
        "b",
        Action::Move(Motion::BackWord),
    ),
    bind(
        "end_word",
        "End of word",
        "e",
        Action::Move(Motion::EndWord),
    ),
    bind(
        "line_start",
        "Start of line",
        "0",
        Action::Move(Motion::LineStart),
    ),
    bind(
        "nonblank",
        "First nonblank character",
        "^",
        Action::Move(Motion::Nonblank),
    ),
    bind(
        "line_end",
        "End of line",
        "$",
        Action::Move(Motion::LineEnd),
    ),
    bind(
        "first_line",
        "First line",
        "gg",
        Action::Move(Motion::FirstLine),
    ),
    bind(
        "last_line",
        "Last line",
        "G",
        Action::Move(Motion::LastLine),
    ),
];

const EDITING: &[Binding] = &[
    bind(
        "insert",
        "Insert at cursor",
        "i",
        Action::Insert(Insert::Here),
    ),
    bind(
        "append",
        "Insert after cursor",
        "a",
        Action::Insert(Insert::After),
    ),
    bind(
        "insert_start",
        "Insert at first nonblank",
        "I",
        Action::Insert(Insert::Start),
    ),
    bind(
        "append_end",
        "Insert at end of line",
        "A",
        Action::Insert(Insert::End),
    ),
    bind(
        "open_above",
        "Open line above",
        "O",
        Action::Insert(Insert::Above),
    ),
    bind(
        "open_below",
        "Open line below",
        "o",
        Action::Insert(Insert::Below),
    ),
    bind(
        "visual",
        "Visual selection",
        "v",
        Action::Visual { lines: false },
    ),
    bind(
        "visual_lines",
        "Visual line selection",
        "V",
        Action::Visual { lines: true },
    ),
    bind(
        "delete",
        "Delete with motion",
        "d",
        Action::Operate(Operator::Delete),
    ),
    bind(
        "change",
        "Change with motion",
        "c",
        Action::Operate(Operator::Change),
    ),
    bind(
        "yank",
        "Yank with motion",
        "y",
        Action::Operate(Operator::Yank),
    ),
    bind(
        "delete_character",
        "Delete character",
        "x",
        Action::DeleteChar,
    ),
    bind(
        "paste_after",
        "Put after cursor",
        "p",
        Action::Put { after: true },
    ),
    bind(
        "paste_before",
        "Put before cursor",
        "P",
        Action::Put { after: false },
    ),
    bind("undo", "Undo", "u", Action::Undo),
    bind("redo", "Redo", "<C-r>", Action::Redo),
];

pub(super) enum Match {
    Action(Action),
    Prefix,
    None,
}

pub(super) struct Keymap(Vec<(Vec<Stroke>, Action, &'static str)>);

impl Keymap {
    pub(super) fn parse(preferences: &Preferences) -> Result<Self, String> {
        let mut keys: Vec<(Vec<Stroke>, Action, &'static str)> = Vec::new();
        for binding in MOTIONS.iter().chain(EDITING) {
            let raw = preferences
                .overrides
                .get(binding.name)
                .map_or(binding.default, String::as_str);
            let strokes =
                sequence(raw.trim()).map_err(|error| format!("{} · {error}", binding.label))?;
            if strokes.is_empty() {
                continue;
            }
            if let Some((_, _, label)) = keys
                .iter()
                .find(|(other, _, _)| other.starts_with(&strokes) || strokes.starts_with(other))
            {
                return Err(format!("{} conflicts with {label}", binding.label));
            }
            keys.push((strokes, binding.action, binding.label));
        }
        Ok(Self(keys))
    }

    pub(super) fn find(&self, keys: &[Stroke]) -> Match {
        for (sequence, action, _) in &self.0 {
            if sequence.starts_with(keys) {
                return if sequence.len() == keys.len() {
                    Match::Action(*action)
                } else {
                    Match::Prefix
                };
            }
        }
        Match::None
    }
}

fn sequence(mut value: &str) -> Result<Vec<Stroke>, &'static str> {
    let mut strokes = Vec::new();
    while let Some(ch) = value.chars().next() {
        value = &value[ch.len_utf8()..];
        let stroke = if ch == '<' {
            let (name, rest) = value.split_once('>').ok_or("Close the key name with >")?;
            value = rest;
            Stroke::parse(name).ok_or("Unsupported key or reserved app shortcut")?
        } else if ch.is_whitespace() || ch.is_control() {
            return Err("Use consecutive keys without spaces");
        } else {
            Stroke::Text(ch)
        };
        if strokes.is_empty() && matches!(stroke, Stroke::Text('1'..='9')) {
            return Err("Digits 1–9 start a motion count");
        }
        strokes.push(stroke);
        if strokes.len() > 4 {
            return Err("Use up to four keys");
        }
    }
    Ok(strokes)
}

impl Preferences {
    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = ui
            .checkbox(&mut self.enabled, "Vim mode in notes")
            .changed();
        ui.label("Use sequences like gg or <C-r>. Leave a binding blank to disable it.");
        for (label, bindings) in [("Motions", MOTIONS), ("Modes and editing", EDITING)] {
            egui::CollapsingHeader::new(label)
                .default_open(label == "Motions")
                .show(ui, |ui| {
                    egui::Grid::new(("vim-bindings", label))
                        .num_columns(2)
                        .show(ui, |ui| {
                            for binding in bindings {
                                ui.label(binding.label);
                                let mut value = self
                                    .overrides
                                    .get(binding.name)
                                    .map_or_else(|| binding.default.to_owned(), String::clone);
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut value)
                                            .id_salt(binding.name)
                                            .desired_width(105.)
                                            .char_limit(48)
                                            .hint_text(binding.default),
                                    )
                                    .changed()
                                {
                                    if value == binding.default {
                                        self.overrides.remove(binding.name);
                                    } else {
                                        self.overrides.insert(binding.name.to_owned(), value);
                                    }
                                    changed = true;
                                }
                                ui.end_row();
                            }
                        });
                });
        }
        changed
    }

    pub(super) fn reset(&mut self) {
        self.overrides.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaps_sequences_and_rejects_conflicts() {
        let mut prefs = Preferences::default();
        prefs.overrides.insert("left".into(), "gh".into());
        let keys = Keymap::parse(&prefs).ok().unwrap();
        assert!(matches!(keys.find(&[Stroke::Text('g')]), Match::Prefix));
        assert!(matches!(
            keys.find(&[Stroke::Text('g'), Stroke::Text('h')]),
            Match::Action(Action::Move(Motion::Left))
        ));
        prefs.overrides.insert("up".into(), "g".into());
        assert!(Keymap::parse(&prefs).is_err());
        prefs.overrides.insert("up".into(), "<C-e>".into());
        assert!(Keymap::parse(&prefs).is_err());
    }
}
