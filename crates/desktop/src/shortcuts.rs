use crate::app::{App, Page};
use crate::reader::BlockAction;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Page(Page),
    NewNote,
    EditorTour,
    OpenNote,
    Edit,
    SplitEditor,
    InsertBlock,
    Block(BlockAction),
    Save,
    Explorer,
    Focus,
    PageDesign,
    Annotate,
    Assistant,
    Problems,
    Commands,
    Handwriting,
    Task,
    Reminder,
    Timer,
    SaveTimer,
    Theme,
    AiConnections,
    EditorSettings,
    Help,
    Back,
    Forward,
    Settings,
    Quit,
}

#[derive(Clone, Copy)]
struct Command {
    action: Action,
    label: &'static str,
    keys: Option<KeyboardShortcut>,
}

const fn command(action: Action, label: &'static str, modifiers: Modifiers, key: Key) -> Command {
    Command {
        action,
        label,
        keys: Some(KeyboardShortcut::new(modifiers, key)),
    }
}

const fn menu(action: Action, label: &'static str) -> Command {
    Command {
        action,
        label,
        keys: None,
    }
}

const CMD: Modifiers = Modifiers::COMMAND;
const SHIFT: Modifiers = CMD.plus(Modifiers::SHIFT);
const COMMANDS: &[Command] = &[
    command(Action::OpenNote, "Open note", CMD, Key::P),
    command(Action::NewNote, "New note", CMD, Key::N),
    command(Action::Edit, "Edit note", CMD, Key::E),
    command(
        Action::SplitEditor,
        "Toggle split preview on wide screens",
        SHIFT,
        Key::E,
    ),
    command(Action::InsertBlock, "Insert note block", CMD, Key::Slash),
    command(
        Action::Block(BlockAction::Up),
        "Move block up",
        Modifiers::ALT,
        Key::ArrowUp,
    ),
    command(
        Action::Block(BlockAction::Down),
        "Move block down",
        Modifiers::ALT,
        Key::ArrowDown,
    ),
    command(
        Action::Block(BlockAction::Duplicate),
        "Duplicate block",
        Modifiers::ALT.plus(Modifiers::SHIFT),
        Key::ArrowDown,
    ),
    menu(Action::Block(BlockAction::Copy), "Copy Markdown block"),
    menu(
        Action::Block(BlockAction::Recall),
        "Create recall card from block",
    ),
    command(Action::Save, "Save note or canvas", CMD, Key::S),
    command(Action::Explorer, "Toggle Explorer", CMD, Key::B),
    command(Action::Focus, "Toggle reading focus", SHIFT, Key::F),
    command(Action::PageDesign, "Page design", CMD, Key::G),
    command(Action::Annotate, "Draw on the page", SHIFT, Key::A),
    command(Action::Handwriting, "Capture handwriting", SHIFT, Key::H),
    command(Action::Task, "Quick add task", SHIFT, Key::J),
    command(Action::Reminder, "New reminder", SHIFT, Key::R),
    command(Action::Timer, "Start or pause timer", SHIFT, Key::Space),
    command(Action::SaveTimer, "Save focus session", SHIFT, Key::S),
    command(Action::Page(Page::Home), "Go to Focus", SHIFT, Key::D),
    command(Action::Page(Page::Notes), "Go to Notes", SHIFT, Key::N),
    command(Action::Page(Page::Canvas), "Go to Canvas", SHIFT, Key::B),
    command(Action::Assistant, "Toggle AI assistant", CMD, Key::J),
    command(Action::Problems, "Toggle Problems panel", SHIFT, Key::M),
    command(Action::Theme, "Cycle workspace palette", SHIFT, Key::T),
    command(Action::Commands, "Commands and shortcuts", CMD, Key::K),
    command(Action::Help, "Help", Modifiers::ALT, Key::Num0),
    command(Action::Back, "Go back", Modifiers::ALT, Key::ArrowLeft),
    command(
        Action::Forward,
        "Go forward",
        Modifiers::ALT,
        Key::ArrowRight,
    ),
    command(Action::Settings, "Settings", CMD, Key::Comma),
    command(Action::Quit, "Quit Flow State", CMD, Key::Q),
    menu(Action::Page(Page::Learning), "Study workspaces"),
    menu(Action::Page(Page::Study), "Active recall"),
    menu(Action::Page(Page::Graph), "Note graph"),
    menu(Action::Page(Page::Diagrams), "ASCII diagrams"),
    menu(Action::Page(Page::Tasks), "Manage tasks"),
    menu(Action::Page(Page::Sharing), "Share and backups"),
    menu(Action::Page(Page::Plugins), "Plugins"),
    menu(Action::Page(Page::Templates), "Start from a template"),
    menu(Action::Page(Page::Glossary), "Glossary"),
    menu(Action::AiConnections, "AI connections"),
    menu(Action::Page(Page::Features), "Explore features"),
    menu(Action::Page(Page::Tour), "Open editor tour"),
    menu(Action::EditorTour, "New note from editor tour"),
    menu(Action::EditorSettings, "Vim and editor settings"),
];

pub(crate) fn reserves_control_key(key: Key) -> bool {
    COMMANDS
        .iter()
        .filter_map(|command| command.keys)
        .any(|binding| binding.logical_key == key && binding.modifiers.matches_exact(CMD))
}

pub fn hint(ctx: &egui::Context, action: Action) -> String {
    COMMANDS
        .iter()
        .find(|c| c.action == action)
        .and_then(|c| c.keys.as_ref())
        .map(|keys| ctx.format_shortcut(keys))
        .unwrap_or_default()
}

/// Every command that has keys, for the help page.
pub fn table(ctx: &egui::Context) -> Vec<(&'static str, String)> {
    COMMANDS
        .iter()
        .filter_map(|command| {
            let keys = command.keys.as_ref()?;
            Some((command.label, ctx.format_shortcut(keys)))
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Choice {
    Action(Action),
    Note(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaletteMode {
    Commands,
    Notes,
}

#[derive(Default)]
pub struct CommandPalette {
    mode: Option<PaletteMode>,
    query: String,
    focus: bool,
    selected: usize,
    /// It was on screen last frame, so the click that opened it can't close it.
    shown: bool,
    /// The header's search box, which the list drops down from.
    pub(crate) anchor: Option<egui::Rect>,
}

impl CommandPalette {
    pub(crate) fn is_open(&self) -> bool {
        self.mode.is_some()
    }
}

impl App {
    pub fn open_palette(&mut self, notes_only: bool) {
        self.command_palette = CommandPalette {
            mode: Some(if notes_only {
                PaletteMode::Notes
            } else {
                PaletteMode::Commands
            }),
            focus: true,
            anchor: self.command_palette.anchor,
            ..Default::default()
        };
    }

    pub fn find_notes(&mut self, query: &str) {
        self.open_palette(true);
        self.command_palette.query = query.into();
    }

    pub fn shortcuts(&mut self, ctx: &egui::Context) {
        let mut actions = Vec::new();
        let editing_body = self.editing_note_body(ctx);
        // Alt+arrows move by word in some text fields; only navigate outside them.
        let typing = ctx.wants_keyboard_input();
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                let egui::Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat,
                    ..
                } = event
                else {
                    return true;
                };
                let action = if *key == Key::F1 && modifiers.matches_exact(Modifiers::NONE) {
                    Some(Action::Commands)
                } else {
                    COMMANDS.iter().find_map(|command| {
                        if matches!(command.action, Action::Block(_)) && !editing_body {
                            return None;
                        }
                        if matches!(command.action, Action::Back | Action::Forward) && typing {
                            return None;
                        }
                        command
                            .keys
                            .filter(|keys| {
                                keys.logical_key == *key && modifiers.matches_exact(keys.modifiers)
                            })
                            .map(|_| command.action)
                    })
                };
                if let Some(action) = action
                    && !*repeat
                {
                    actions.push(action);
                }
                action.is_none()
            });
        });
        // The mouse's side buttons go back and forward, as in a browser.
        let (back, forward) = ctx.input(|input| {
            (
                input.pointer.button_pressed(egui::PointerButton::Extra1),
                input.pointer.button_pressed(egui::PointerButton::Extra2),
            )
        });
        if back {
            actions.push(Action::Back);
        }
        if forward {
            actions.push(Action::Forward);
        }
        for action in actions {
            if self.command_palette.mode.is_some()
                && !matches!(action, Action::OpenNote | Action::Commands)
            {
                self.command_palette.mode = None;
            }
            self.run_action(ctx, action);
        }
        if ctx.input(|input| input.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(ctx) {
            if self.command_palette.mode.take().is_some() {
                return;
            }
            if self.dock.asking {
                self.dismiss_questions();
                return;
            }
            if self.page == Page::Notes && self.annotations.escape() {
                return;
            }
            if self.page == Page::Notes && self.reader.circuit.is_open() {
                if self.reader.circuit.handle_escape() && (self.dirty() || self.editor.id == 0) {
                    self.save();
                }
                return;
            }
            if self.page == Page::Notes && self.reader.editing && self.reader.dismiss_completion() {
                return;
            }
            if self.keep_vim_focus(ctx) {
                return;
            }
            if self.page == Page::Notes && self.reader.editing {
                self.toggle_note_editing();
            } else if self.page == Page::Notes && self.reader.focus_mode {
                self.reader.focus_mode = false;
            } else if self.page == Page::Home && self.reminder_open {
                self.reminder_open = false;
            } else if self.page == Page::Home && self.dashboard.expanded.is_some() {
                self.dashboard.expanded = None;
            } else if !typing && let Some(pane) = self.pane() {
                self.close_pane(pane);
            }
        }
    }

    fn run_action(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Page(Page::Tour) => self.open_editor_tour(None),
            Action::Page(page) => self.page = page,
            Action::NewNote => self.open_note(0),
            Action::EditorTour => self.start_editor_tour_copy(),
            Action::OpenNote | Action::Commands => {
                let notes = action == Action::OpenNote;
                if self.command_palette.mode
                    == Some(if notes {
                        PaletteMode::Notes
                    } else {
                        PaletteMode::Commands
                    })
                {
                    self.command_palette.mode = None;
                } else {
                    self.open_palette(notes);
                }
            }
            Action::Save if self.page == Page::Canvas => self.save_board(),
            Action::Save => self.save(),
            Action::Edit => self.toggle_note_editing(),
            Action::SplitEditor => self.toggle_split_editor(),
            Action::InsertBlock => self.open_note_insert(),
            Action::Block(action) => self.edit_block(ctx, None, action),
            Action::Explorer if matches!(self.page, Page::Notes | Page::Graph) => {
                let width = ctx.content_rect().width();
                if self.page == Page::Notes && std::mem::take(&mut self.reader.focus_mode) {
                    self.explorer.focus_search(width);
                } else {
                    self.explorer.toggle_panel(width);
                }
            }
            Action::Explorer => {}
            Action::Focus => self.toggle_reading_focus(),
            Action::PageDesign => {
                if self.page == Page::Notes {
                    self.toggle_page_design();
                }
            }
            Action::Annotate => self.toggle_annotating(),
            Action::Assistant => {
                if self.plugin_enabled(flowstate_domain::FeaturePlugin::AiAssistant) {
                    self.reader.focus_mode = false;
                    self.assistant.open = !self.assistant.open;
                } else {
                    self.info("Enable AI Assistant plugin in More → Plugins");
                }
            }
            Action::Problems => {
                if self.plugin_enabled(flowstate_domain::FeaturePlugin::AcademicLinter) {
                    self.toggle_problems_panel();
                } else {
                    self.info("Enable Academic Linter plugin in More → Plugins");
                }
            }
            Action::Handwriting => {
                if self.plugin_enabled(flowstate_domain::FeaturePlugin::AiAssistant) {
                    self.page = Page::Handwriting;
                } else {
                    self.info("Enable AI Assistant plugin in More → Plugins");
                }
            }
            Action::Task => self.quick_add_task(),
            Action::Reminder => self.open_new_reminder(),
            Action::Timer => self.toggle_timer(),
            Action::SaveTimer => self.save_timer(),
            Action::Theme => self.cycle_theme(ctx),
            Action::AiConnections => {
                self.page = Page::Settings;
                self.settings_state.search.clear();
                self.settings_section = crate::views::SettingsSection::Ai;
            }
            Action::EditorSettings => {
                self.page = Page::Settings;
                self.settings_state.search.clear();
                self.settings_section = crate::views::SettingsSection::Editor;
            }
            Action::Help => self.page = Page::Help,
            Action::Back => self.go_back(),
            Action::Forward => self.go_forward(),
            Action::Settings => {
                if self.page == Page::Settings {
                    self.go_back();
                } else {
                    self.page = Page::Settings;
                }
            }
            Action::Quit => self.quit(ctx),
        }
    }

    /// The search box, dropped down from the header. Clicking elsewhere closes it.
    pub fn quick_open(&mut self, ctx: &egui::Context) {
        let Some(mode) = self.command_palette.mode else {
            return;
        };
        let notes_only = mode == PaletteMode::Notes;
        let mut choice = None;
        let screen = ctx.content_rect();
        let width = (screen.width() - 24.).clamp(180., 560.);
        let anchor = self
            .command_palette
            .anchor
            .filter(|anchor| screen.contains_rect(*anchor) && !self.reading_focus());
        let top = anchor.map_or(screen.top() + 10., |anchor| anchor.top() - 1.);
        let middle = anchor.map_or(screen.center().x, |anchor| anchor.center().x);
        let left = (middle - width * 0.5).clamp(
            screen.left() + 12.,
            (screen.right() - width - 12.).max(screen.left() + 12.),
        );
        let area = egui::Area::new(egui::Id::new("workspace-quick-open"))
            .order(egui::Order::Foreground)
            .movable(false)
            .constrain(true)
            .fixed_pos(egui::pos2(left, top))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.set_width(width - 18.);
                        choice = self.palette_contents(ui, notes_only);
                    });
            });
        let opened = std::mem::replace(&mut self.command_palette.shown, true);
        if choice.is_some() || (opened && area.response.clicked_elsewhere()) {
            self.command_palette.mode = None;
        }
        match choice {
            Some(Choice::Action(action)) => self.run_action(ctx, action),
            Some(Choice::Note(id)) => self.open_note(id),
            None => {}
        }
    }

    fn palette_contents(&mut self, ui: &mut egui::Ui, notes_only: bool) -> Option<Choice> {
        let ctx = ui.ctx().clone();
        let mut choice = None;
        let up = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp));
        let down = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown));
        let response = ui.add(
            crate::widgets::field(&mut self.command_palette.query)
                .hint_text(if notes_only {
                    "Find a note"
                } else {
                    "Search notes and commands"
                })
                .char_limit(240)
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.command_palette.focus) {
            response.request_focus();
        }
        let enter = (response.has_focus() || response.lost_focus())
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        let query = self.command_palette.query.trim().to_lowercase();
        let matches = |value: &str| value.to_lowercase().contains(&query);
        let folder = |note: &flowstate_domain::Note| {
            let path = self.explorer.folder_path(note.folder_id);
            (!path.is_empty()).then_some(path)
        };
        let mut rows = Vec::new();
        if !notes_only && query.is_empty() {
            // Before anything is typed, the notes you were just reading come first.
            let mut recent: Vec<_> = self
                .workspace
                .notes
                .iter()
                .filter(|note| !note.last_viewed_at.is_empty())
                .collect();
            recent.sort_unstable_by(|a, b| b.last_viewed_at.cmp(&a.last_viewed_at));
            rows.extend(
                recent
                    .into_iter()
                    .take(4)
                    .map(|note| (Choice::Note(note.id), note.title.as_str(), folder(note))),
            );
        }
        if !notes_only {
            for command in COMMANDS.iter().filter(|c| c.action != Action::Commands) {
                if matches!(command.action, Action::Block(_))
                    && !(self.page == Page::Notes && self.has_editor && self.reader.editing)
                {
                    continue;
                }
                let key = command.keys.as_ref().map(|keys| ctx.format_shortcut(keys));
                if matches(command.label) || key.as_deref().is_some_and(matches) {
                    rows.push((Choice::Action(command.action), command.label, key));
                }
            }
        }
        if notes_only || !query.is_empty() {
            rows.extend(
                self.workspace
                    .notes
                    .iter()
                    .filter(|n| matches(&n.title))
                    .take(30)
                    .map(|n| (Choice::Note(n.id), n.title.as_str(), folder(n))),
            );
        }
        if rows.is_empty() {
            self.command_palette.selected = 0;
            ui.label(RichText::new("No matches").weak());
            return None;
        }
        let index = &mut self.command_palette.selected;
        if response.changed() {
            *index = 0;
        } else if up {
            *index = index.saturating_sub(1);
        } else if down {
            *index += 1;
        }
        *index = (*index).min(rows.len() - 1);
        if enter {
            choice = Some(rows[*index].0);
        }
        egui::ScrollArea::vertical()
            .max_height((ctx.content_rect().height() - 200.).clamp(120., 430.))
            .show(ui, |ui| {
                for (row, (action, label, keys)) in rows.into_iter().enumerate() {
                    let result = ui.add(
                        egui::Button::new(label)
                            .shortcut_text(keys.unwrap_or_default())
                            .min_size(egui::vec2(ui.available_width(), 28.))
                            .selected(row == *index)
                            .frame(row == *index)
                            .truncate(),
                    );
                    if row == *index && (up || down || response.changed()) {
                        result.scroll_to_me(None);
                    }
                    if result.clicked() {
                        choice = Some(action);
                    }
                }
            });
        choice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(app: &mut App, ctx: &egui::Context, modifier: Modifiers, key: Key, repeat: bool) {
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat,
                    modifiers: modifier,
                }],
                ..Default::default()
            },
            |ctx| app.shortcuts(ctx),
        );
    }

    #[test]
    fn shifted_navigation_keeps_the_current_note_and_focus_is_reversible() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            dir.path().join("keys.db"),
        );
        app.editor.id = 7;
        app.has_editor = true;
        press(&mut app, &ctx, SHIFT, Key::N, false);
        assert_eq!(app.page, Page::Notes);
        assert_eq!(app.editor.id, 7);
        assert!(!app.reader.editing);
        press(&mut app, &ctx, SHIFT, Key::F, false);
        assert!(app.reader.focus_mode);
        press(&mut app, &ctx, CMD, Key::E, false);
        assert!(app.reader.editing);
        press(&mut app, &ctx, Modifiers::NONE, Key::Escape, false);
        assert!(!app.reader.editing);
        assert!(app.reader.focus_mode);
        press(&mut app, &ctx, Modifiers::NONE, Key::Escape, false);
        assert!(!app.reader.focus_mode);
    }

    #[test]
    fn command_and_note_pickers_toggle_independently() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            dir.path().join("picker.db"),
        );
        press(&mut app, &ctx, Modifiers::NONE, Key::F1, false);
        assert_eq!(app.command_palette.mode, Some(PaletteMode::Commands));
        press(&mut app, &ctx, CMD, Key::P, false);
        assert_eq!(app.command_palette.mode, Some(PaletteMode::Notes));
        press(&mut app, &ctx, CMD, Key::P, true);
        assert_eq!(app.command_palette.mode, Some(PaletteMode::Notes));
        press(&mut app, &ctx, Modifiers::NONE, Key::Escape, false);
        assert!(app.command_palette.mode.is_none());
    }

    #[test]
    fn guide_shows_shortcuts_and_runs_a_filtered_command_on_enter() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            dir.path().join("guide.db"),
        );
        app.page = Page::Notes;
        app.has_editor = true;
        app.open_palette(false);
        let render = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(470., 520.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.quick_open(ctx),
            )
        };
        let _ = render(&mut app, vec![]);
        let output = render(&mut app, vec![]);
        assert!(output.shapes.iter().any(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return false;
            };
            text.galley.job.text == "Toggle reading focus"
                && shape
                    .clip_rect
                    .contains(text.pos + text.galley.rect.max.to_vec2())
        }));
        let _ = render(&mut app, vec![egui::Event::Text("reading focus".into())]);
        assert_eq!(app.command_palette.query, "reading focus");
        let _ = render(
            &mut app,
            vec![egui::Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(app.reader.focus_mode);
        assert!(app.command_palette.mode.is_none());
    }
}
