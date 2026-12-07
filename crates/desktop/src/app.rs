use eframe::egui::{self, Color32, RichText};
use focusflow_application::{Command, Event, Worker};
use focusflow_domain::*;
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Notes,
    Diagrams,
    Tasks,
    Study,
    Canvas,
    Sharing,
    Plugins,
    Settings,
    Learning,
    Graph,
}
pub struct App {
    pub theme_index: usize,
    pub folders_open: bool,
    pub notes_open: bool,
    pub folder_filter: Option<i64>,
    pub focus_editor: bool,
    pub focus_title: bool,
    pub activity_year: i32,
    pub selected_date: Option<String>,
    pub audio: crate::audio::Audio,
    pub reminder: Reminder,
    pub reminder_open: bool,
    pub calendar: crate::connections::Connections,
    pub learning: crate::learning::Learning,
    pub worker: Worker,
    pub path: PathBuf,
    pub workspace: Workspace,
    pub page: Page,
    pub status: String,
    pub error: bool,
    pub ready: bool,
    pub editor: Note,
    pub baseline: Note,
    pub has_editor: bool,
    pub saving: bool,
    pub deleting_note: bool,
    pub pending_forms: std::collections::BTreeSet<focusflow_application::FormKind>,
    pub autosave_blocked: bool,
    pub last_edit: Instant,
    pub last_draft: Instant,
    pub search: String,
    pub results: Option<Vec<Note>>,
    pub preview: bool,
    pub folder_name: String,
    pub versions: Vec<Note>,
    pub versions_open: bool,
    pub drafts: Vec<Note>,
    pub trash: Vec<Note>,
    pub trash_open: bool,
    pub want_close: bool,
    pub close_after_save: bool,
    pub allow_close: bool,
    pub next_note: Option<i64>,
    pub assistant: crate::assistant::Assistant,
    pub task: Task,
    pub question: String,
    pub answer: String,
    pub reveal_card: bool,
    pub timer_started: Option<Instant>,
    pub timer_elapsed: Duration,
    pub timer_workspace: Option<String>,
    pub session_saving: bool,
    pub canvas_ui: crate::canvas::CanvasUi,
    pub board: Board,
    pub drawing_id: i64,
    pub drawing_title: String,
    pub current_stroke: Stroke,
    pub board_undo: Vec<Board>,
    pub board_redo: Vec<Board>,
    pub board_dirty: bool,
    pub board_inflight: Option<u64>,
    pub board_import: String,
    pub selected_shares: std::collections::BTreeSet<i64>,
    pub changes: Vec<Change>,
    pub plugin_paths: Vec<PathBuf>,
    pub plugins: Vec<focusflow_plugins::Plugin>,
    pub plugin_output: String,
    pub plugin_busy: bool,
    pub background_tx: mpsc::Sender<Background>,
    pub background_rx: mpsc::Receiver<Background>,
    pub palette: bool,
    pub palette_query: String,
    pub font_size: f32,
}
pub enum Background {
    Plugin(Result<String, String>),
    Migration(Result<String, String>),
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, path: PathBuf) -> Self {
        let ctx = cc.egui_ctx.clone();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply(&ctx, 0);
        let wake = ctx.clone();
        let worker = Worker::spawn(path.clone(), move || wake.request_repaint());
        let (background_tx, background_rx) = mpsc::channel();
        let app = Self {
            theme_index: 0,
            folders_open: true,
            notes_open: true,
            folder_filter: None,
            focus_editor: false,
            focus_title: false,
            activity_year: chrono::Datelike::year(&chrono::Local::now()),
            selected_date: None,
            audio: crate::audio::Audio::default(),
            reminder: Reminder::default(),
            reminder_open: false,
            calendar: crate::connections::Connections::default(),
            learning: crate::learning::Learning::default(),
            worker,
            path,
            workspace: Workspace::default(),
            page: Page::Home,
            status: "Opening workspace…".into(),
            error: false,
            ready: false,
            editor: Note::default(),
            baseline: Note::default(),
            has_editor: false,
            saving: false,
            deleting_note: false,
            pending_forms: Default::default(),
            autosave_blocked: false,
            last_edit: Instant::now(),
            last_draft: Instant::now(),
            search: String::new(),
            results: None,
            preview: false,
            folder_name: String::new(),
            versions: vec![],
            versions_open: false,
            drafts: vec![],
            trash: vec![],
            trash_open: false,
            want_close: false,
            close_after_save: false,
            allow_close: false,
            next_note: None,
            assistant: crate::assistant::Assistant::default(),
            task: Task {
                priority: "medium".into(),
                repeat_type: "none".into(),
                ..Default::default()
            },
            question: String::new(),
            answer: String::new(),
            reveal_card: false,
            timer_started: None,
            timer_elapsed: Duration::ZERO,
            timer_workspace: None,
            session_saving: false,
            canvas_ui: crate::canvas::CanvasUi::default(),
            board: Board {
                format: "focusflow-board-v2".into(),
                ..Default::default()
            },
            drawing_id: 0,
            drawing_title: "Untitled board".into(),
            current_stroke: Stroke {
                erase: false,
                color: [105, 221, 186],
                width: 3.,
                ..Default::default()
            },
            board_undo: vec![],
            board_redo: vec![],
            board_dirty: false,
            board_inflight: None,
            board_import: String::new(),
            selected_shares: Default::default(),
            changes: vec![],
            plugin_paths: vec![],
            plugins: vec![],
            plugin_output: String::new(),
            plugin_busy: false,
            background_tx,
            background_rx,
            palette: false,
            palette_query: String::new(),
            font_size: 16.,
        };
        app.send(Command::GetSetting("ai.providers".into()));
        app.send(Command::GetSetting("plugin.paths".into()));
        app.send(Command::GetSetting("ui.theme".into()));
        app.send(Command::GetSetting("calendar.connections".into()));
        app
    }
    pub fn send(&self, command: Command) {
        let _ = self.worker.commands.send(command);
    }
    pub fn dirty(&self) -> bool {
        self.has_editor && self.editor != self.baseline
    }
    pub fn can_replace_editor(&self) -> bool {
        !self.dirty() && !self.saving && !self.deleting_note
    }
    pub fn changed(&mut self) {
        self.last_edit = Instant::now();
        self.autosave_blocked = false;
    }
    pub fn info(&mut self, text: impl Into<String>) {
        self.status = text.into();
        self.error = false;
    }
    pub fn fail(&mut self, text: impl Into<String>) {
        self.status = text.into();
        self.error = true;
    }
    pub fn save(&mut self) {
        if self.saving || self.deleting_note || !self.has_editor {
            return;
        }
        if let Err(e) = self.editor.validate() {
            self.fail(e.to_string());
            return;
        }
        self.saving = true;
        self.send(Command::SaveNote(self.editor.clone()));
    }
    pub fn open_note(&mut self, id: i64) {
        if self.deleting_note {
            return;
        }
        if self.dirty() || self.saving {
            self.next_note = Some(id);
            self.save();
            return;
        }
        if id == 0 {
            self.editor = Note {
                title: "Untitled note".into(),
                ..Default::default()
            };
            self.baseline = Note::default();
        } else if let Some(n) = self.workspace.notes.iter().find(|n| n.id == id) {
            self.editor = n.clone();
            self.baseline = n.clone();
        } else {
            return;
        }
        self.assistant.selection.clear();
        self.has_editor = true;
        self.focus_title = id == 0;
        self.page = Page::Notes;
        self.versions.clear();
        self.versions_open = false;
        self.changed();
    }
    pub fn recover_draft(&mut self, mut draft: Note) {
        if !self.can_replace_editor() {
            self.fail("Save your current note before recovering another draft");
            return;
        }
        self.baseline = self
            .workspace
            .notes
            .iter()
            .find(|n| n.id == draft.id)
            .cloned()
            .unwrap_or_default();
        // Recovery is an explicit edit of the current saved revision; its previous content stays in history.
        draft.revision = self.baseline.revision;
        draft.updated_at = self.baseline.updated_at.clone();
        self.editor = draft;
        self.has_editor = true;
        self.assistant.selection.clear();
        self.versions.clear();
        self.versions_open = false;
        self.drafts.retain(|n| n.id != self.editor.id);
        self.changed();
    }
    fn events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.worker.events.try_recv() {
            match event {
                Event::FormSaved(form) => self.form_saved(form),
                Event::FormFailed { form, message } => {
                    self.pending_forms.remove(&form.kind());
                    self.fail(message);
                }
                Event::Workspace(w) => {
                    self.workspace = w;
                }
                Event::NoteSaved(note) => {
                    if let Some(existing) =
                        self.workspace.notes.iter_mut().find(|n| n.id == note.id)
                    {
                        *existing = note.clone();
                    } else {
                        self.workspace.notes.insert(0, note.clone());
                    }
                    if !self.search.is_empty() {
                        self.send(Command::Search(self.search.clone()));
                    }
                    self.drafts.retain(|draft| draft.id != self.editor.id);
                    // Keep typing performed while the worker saved an older draft.
                    let unchanged = self.editor.title == note.title
                        && self.editor.content == note.content
                        && self.editor.tags == note.tags
                        && self.editor.folder_id == note.folder_id
                        && self.editor.pinned == note.pinned;
                    self.editor.id = note.id;
                    self.editor.revision = note.revision;
                    self.editor.updated_at = note.updated_at.clone();
                    self.baseline = note;
                    self.saving = false;
                    self.info("Saved locally");
                    if unchanged && self.close_after_save && !self.board_dirty {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Event::SessionSaved => {
                    self.timer_elapsed = Duration::ZERO;
                    self.timer_workspace = None;
                    self.session_saving = false;
                }
                Event::Search { query, notes } => {
                    if query == self.search {
                        self.results = Some(notes);
                    }
                }
                Event::Drafts(d) => self.drafts = d,
                Event::Trash(notes) => self.trash = notes,
                Event::NoteDeleted(id) => {
                    self.deleting_note = false;
                    if self.editor.id == id {
                        self.editor = Note::default();
                        self.baseline = Note::default();
                        self.has_editor = false;
                    }
                    self.selected_shares.remove(&id);
                    self.results = None;
                    self.send(Command::Search(self.search.clone()));
                }
                Event::Versions { id, notes } => {
                    if self.has_editor && self.editor.id == id {
                        self.versions = notes;
                        self.versions_open = true;
                    }
                }
                Event::DrawingOpened {
                    summary,
                    board,
                    legacy,
                } => self.board_opened(summary, board, legacy),
                Event::DrawingSaved(summary) => self.board_saved(summary),
                Event::Info(s) => self.info(s),
                Event::Error(e) => self.fail(e),
                Event::CommandFailed { operation, message } => {
                    use focusflow_application::Operation;
                    match operation {
                        Operation::Note => {
                            self.saving = false;
                            self.autosave_blocked = true;
                            self.next_note = None;
                            self.close_after_save = false;
                        }
                        Operation::Draft => self.autosave_blocked = true,
                        Operation::Session => self.session_saving = false,
                        Operation::Drawing => self.board_save_failed(),
                        Operation::OpenDrawing => self.canvas_ui.opening = false,
                        Operation::DeleteNote => self.deleting_note = false,
                        Operation::Other => {}
                    }
                    self.fail(message);
                }
                Event::Ready => {
                    self.ready = true;
                    self.info("Local workspace ready");
                }
                Event::Changes(c) => self.changes = c,
                Event::ProjectNotes { workspace, ids } => {
                    if workspace == self.learning.selected {
                        self.learning.note_ids = ids;
                    }
                }
                Event::Setting { key, value } => {
                    if let Some(value) = value {
                        if key == "ui.theme"
                            && let Some(index) =
                                crate::theme::themes().iter().position(|t| t.name == value)
                        {
                            self.theme_index = index;
                            crate::theme::apply(ctx, index);
                        }
                        if key == "calendar.connections"
                            && let Ok(connections) = serde_json::from_str(&value)
                        {
                            self.calendar.saved = connections;
                        }
                        if key == "ai.providers" {
                            match serde_json::from_str(&value) {
                                Ok(v) => self.assistant.providers = v,
                                Err(e) => self.fail(format!("Could not load AI connections: {e}")),
                            }
                        }
                        if key == "plugin.paths"
                            && let Ok(paths) = serde_json::from_str::<Vec<PathBuf>>(&value)
                        {
                            self.plugin_paths = paths;
                            self.reload_plugins();
                        }
                    }
                }
            }
        }
        if !self.dirty()
            && !self.saving
            && let Some(id) = self.next_note.take()
        {
            self.open_note(id);
        }
        while let Ok(event) = self.background_rx.try_recv() {
            match event {
                Background::Plugin(result) => {
                    self.plugin_busy = false;
                    match result {
                        Ok(output) => self.plugin_output = output,
                        Err(e) => self.fail(e),
                    }
                }
                Background::Migration(result) => match result {
                    Ok(s) => self.info(s),
                    Err(e) => self.fail(e),
                },
            }
        }
        self.assistant.poll();
    }
    pub fn reload_plugins(&mut self) {
        self.plugins.clear();
        for path in self.plugin_paths.clone() {
            match focusflow_plugins::Plugin::load(&path) {
                Ok(p) => self.plugins.push(p),
                Err(e) => self.fail(format!("Plugin {}: {e}", path.display())),
            }
        }
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.want_close {
            egui::Window::new("Keep your work")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(
                        "There are unsaved changes. Notes also have a recoverable local draft.",
                    );
                    if self.board_dirty {
                        ui.label("Save your canvas before exiting to keep its changes.");
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!self.board_dirty, egui::Button::new("Save note and exit"))
                            .clicked()
                        {
                            self.close_after_save = true;
                            if self.dirty() {
                                self.save();
                            } else if !self.saving {
                                self.allow_close = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        if ui.button("Keep working").clicked() {
                            self.want_close = false;
                        }
                        if ui.button("Exit without saving").clicked() {
                            self.allow_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
        }
        if self.trash_open {
            let mut open = true;
            egui::Window::new("Trash").open(&mut open).show(ctx, |ui| {
                ui.label("Notes stay here with their annotations, revisions and workspace links.");
                if self.trash.is_empty() {
                    ui.label("Trash is empty");
                }
                for note in self.trash.clone() {
                    ui.horizontal(|ui| {
                        ui.label(&note.title);
                        if ui.button("Restore").clicked() {
                            self.send(Command::RestoreNote {
                                id: note.id,
                                revision: note.revision,
                            });
                        }
                    });
                }
            });
            self.trash_open = open;
        }
        if self.palette {
            egui::Window::new("Commands")
                .collapsible(false)
                .default_width(500.)
                .show(ctx, |ui| {
                    let response = ui.text_edit_singleline(&mut self.palette_query);
                    response.request_focus();
                    let q = self.palette_query.to_lowercase();
                    for (name, page) in [
                        ("New note", Page::Notes),
                        ("ASCII diagrams", Page::Diagrams),
                        ("Canvas", Page::Canvas),
                        ("Focus timer", Page::Home),
                        ("Tasks", Page::Tasks),
                        ("Share and backups", Page::Sharing),
                        ("AI connections", Page::Settings),
                    ] {
                        if name.to_lowercase().contains(&q) && ui.button(name).clicked() {
                            self.page = page;
                            if name == "New note" {
                                self.open_note(0);
                            }
                            self.palette = false;
                        }
                    }
                    for note in self
                        .workspace
                        .notes
                        .clone()
                        .into_iter()
                        .filter(|n| n.title.to_lowercase().contains(&q))
                        .take(12)
                    {
                        if ui.button(&note.title).clicked() {
                            self.open_note(note.id);
                            self.palette = false;
                        }
                    }
                    if ui.button("Close").clicked() {
                        self.palette = false;
                    }
                });
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.events(ctx);
        self.autosave_board(ctx);
        if ctx.input(|i| i.viewport().close_requested())
            && (!self.pending_forms.is_empty()
                || self.session_saving
                || self.deleting_note
                || self.board_inflight.is_some())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.info("Waiting for pending saves. Close again when saving finishes.");
        } else if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && (self.dirty() || self.saving || self.board_dirty)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.want_close = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            if self.page == Page::Canvas {
                self.save_board();
            } else {
                self.save();
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
            self.open_note(0);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            self.palette = !self.palette;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::J)) {
            self.assistant.open = !self.assistant.open;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::E)) {
            self.focus_editor = true;
        }
        if ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::D)
        }) {
            self.page = Page::Home;
        }
        if ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::N)
        }) {
            self.page = Page::Notes;
        }
        if ctx.input_mut(|i| {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::B,
            )
        }) {
            self.page = Page::Canvas;
        }
        if ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::T)
        }) {
            self.cycle_theme(ctx);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.palette = false;
        }
        if self.dirty()
            && !self.saving
            && !self.deleting_note
            && !self.autosave_blocked
            && self.last_draft.elapsed() > Duration::from_millis(750)
        {
            self.send(Command::SaveDraft(self.editor.clone()));
            self.last_draft = Instant::now();
        }
        if self.dirty()
            && !self.saving
            && !self.autosave_blocked
            && self.last_edit.elapsed() > Duration::from_secs(2)
            && self.editor.validate().is_ok()
        {
            self.save();
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if self.error { "!" } else { "●" }).color(if self.error {
                        Color32::LIGHT_RED
                    } else {
                        ui.visuals().hyperlink_color
                    }),
                );
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(if self.saving {
                            "Saving…"
                        } else if self.dirty() {
                            "Draft"
                        } else {
                            "Saved"
                        })
                        .small()
                        .color(ui.visuals().weak_text_color()),
                    );
                });
            });
        });
        if self.page != Page::Home {
            self.workspace_header(ctx);
        }
        self.poll_connections(ctx);
        if self.assistant.open {
            self.assistant_panel(ctx);
        }
        if self.page == Page::Notes {
            self.notes_sidebar(ctx);
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .inner_margin(if self.page == Page::Home { 0 } else { 24 })
                    .fill(ctx.style().visuals.panel_fill),
            )
            .show(ctx, |ui| {
                if self.page != Page::Home {
                    ui.add_space(12.);
                }
                ui.add_enabled_ui(self.ready, |ui| match self.page {
                    Page::Home => self.home(ui),
                    Page::Notes => self.note_editor(ui),
                    Page::Diagrams => self.diagrams(ui),
                    Page::Tasks => self.tasks(ui),
                    Page::Study => self.study(ui),
                    Page::Canvas => self.canvas(ui),
                    Page::Sharing => self.sharing(ui),
                    Page::Plugins => self.plugin_view(ui),
                    Page::Settings => self.settings(ui),
                    Page::Learning => self.learning_view(ui),
                    Page::Graph => self.graph_view(ui),
                });
            });
        self.dialogs(ctx);
        self.dashboard_dialogs(ctx);
        if self.dirty() || self.timer_started.is_some() || self.page == Page::Home {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}
