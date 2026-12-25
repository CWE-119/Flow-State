use chrono::Timelike;
use eframe::egui::{self, RichText};
use flowstate_application::{Command, Event, Worker};
use flowstate_domain::*;
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Features,
    Tour,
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
    Help,
    Glossary,
    Templates,
    Handwriting,
    Trash,
}
pub struct App {
    pub appearance: crate::appearance::Appearance,
    pub continuity: crate::continuity::Continuity,
    pub updates: crate::updates::Updates,
    pub features: crate::features::Features,
    pub dock: crate::dock::Dock,
    pub settings_section: crate::views::SettingsSection,
    pub explorer: crate::explorer::Explorer,
    pub glossary: crate::glossary::GlossaryUi,
    pub graph: crate::graph::Graph,
    pub annotations: crate::annotations::Annotations,
    pub catalog: crate::catalog::Catalog,
    pub reader: crate::reader::Reader,
    pub tabs: crate::tabs::Tabs,
    pub exam: crate::exam::Exam,
    pub handwriting: crate::handwriting::Handwriting,
    pub local_ai: crate::local_ai::LocalAi,
    pub settings_state: crate::settings::SettingsState,
    pub focus_title: bool,
    pub activity_year: i32,
    pub selected_date: Option<String>,
    pub day_sessions: Vec<study::FocusSession>,
    pub audio: crate::audio::Audio,
    pub reminder: Reminder,
    pub reminder_open: bool,
    pub calendar: crate::connections::Connections,
    pub learning: crate::learning::Learning,
    pub intelligence: crate::intelligence::IntelligenceUi,
    pub planner: crate::planner::PlannerUi,
    pub worker: Worker,
    pub path: PathBuf,
    pub workspace: Workspace,
    pub page: Page,
    /// Pages visited before this one, for Back, and pages left by Back, for Forward.
    pub history: Vec<Page>,
    pub future: Vec<Page>,
    /// The page drawn last frame; a different `page` means the user navigated.
    shown_page: Page,
    /// The current change of page came from Back or Forward, so it isn't recorded.
    traveling: bool,
    pub status: String,
    status_at: Instant,
    pub error: bool,
    pub ready: bool,
    pub editor: Note,
    pub baseline: Note,
    pub has_editor: bool,
    pub saving: bool,
    pub deleting_note: bool,
    pub pending_forms: std::collections::BTreeSet<flowstate_application::FormKind>,
    pub autosave_blocked: bool,
    pub last_edit: Instant,
    pub last_draft: Instant,
    /// When the last frame started, to cap the frame rate (vsync is off).
    pub(crate) last_frame: Instant,
    pub search: String,
    pub results: Option<std::collections::HashSet<i64>>,
    pub versions: Vec<Note>,
    pub versions_open: bool,
    /// PDF exports finished on a background thread, waiting to be reported.
    pub export_results: std::sync::Arc<std::sync::Mutex<Vec<Result<String, String>>>>,
    pub drafts: Vec<Note>,
    pub trash: Vec<Note>,
    pub want_close: bool,
    pub close_after_save: bool,
    /// Closing waits for saves that are on their way.
    pub close_when_idle: bool,
    pub allow_close: bool,
    pub next_note: Option<(i64, Option<i64>)>,
    pub assistant: crate::assistant::Assistant,
    pub task: Task,
    pub task_ui: crate::tasks::Tasks,
    pub question: String,
    pub answer: String,
    pub reveal_card: bool,
    pub open_recall_form: bool,
    pub timer_started: Option<Instant>,
    pub timer_elapsed: Duration,
    pub timer_workspace: Option<String>,
    pub timer_note: Option<(i64, String)>,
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
    pub plugins: Vec<flowstate_plugins::Plugin>,
    pub feature_plugins: PluginConfig,
    pub plugin_output: String,
    pub plugin_busy: bool,
    pub background_tx: mpsc::Sender<Background>,
    pub background_rx: mpsc::Receiver<Background>,
    pub command_palette: crate::shortcuts::CommandPalette,
    pub dashboard: crate::dashboard::Dashboard,
    pub linter: crate::linter::LinterUi,
    pub workspace_rev: u64,
    pub editor_rev: u64,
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
        let wake = ctx.clone();
        let worker = Worker::spawn(path.clone(), move || wake.request_repaint());
        let (background_tx, background_rx) = mpsc::channel();
        let app = Self {
            appearance: crate::appearance::Appearance::new(&ctx),
            continuity: Default::default(),
            updates: Default::default(),
            features: Default::default(),
            dock: Default::default(),
            settings_section: Default::default(),
            explorer: Default::default(),
            glossary: Default::default(),
            graph: Default::default(),
            annotations: Default::default(),
            catalog: Default::default(),
            reader: crate::reader::Reader::new(&ctx),
            tabs: Default::default(),
            exam: Default::default(),
            handwriting: Default::default(),
            local_ai: Default::default(),
            settings_state: Default::default(),
            focus_title: false,
            activity_year: chrono::Datelike::year(&chrono::Local::now()),
            selected_date: None,
            day_sessions: Vec::new(),
            audio: crate::audio::Audio::default(),
            reminder: Reminder::default(),
            reminder_open: false,
            calendar: crate::connections::Connections::default(),
            learning: crate::learning::Learning::default(),
            intelligence: crate::intelligence::IntelligenceUi::default(),
            planner: crate::planner::PlannerUi::default(),
            worker,
            path,
            workspace: Workspace::default(),
            page: Page::Home,
            history: Vec::new(),
            future: Vec::new(),
            shown_page: Page::Home,
            traveling: false,
            status: "Opening workspace…".into(),
            status_at: Instant::now(),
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
            last_frame: Instant::now(),
            search: String::new(),
            results: None,
            versions: vec![],
            versions_open: false,
            export_results: Default::default(),
            drafts: vec![],
            trash: vec![],
            want_close: false,
            close_after_save: false,
            close_when_idle: false,
            allow_close: false,
            next_note: None,
            assistant: crate::assistant::Assistant::default(),
            task: Task::default(),
            task_ui: Default::default(),
            question: String::new(),
            answer: String::new(),
            reveal_card: false,
            open_recall_form: false,
            timer_started: None,
            timer_elapsed: Duration::ZERO,
            timer_workspace: None,
            timer_note: None,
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
            feature_plugins: PluginConfig::default(),
            plugin_output: String::new(),
            plugin_busy: false,
            background_tx,
            background_rx,
            command_palette: Default::default(),
            dashboard: Default::default(),
            linter: crate::linter::LinterUi::default(),
            workspace_rev: 0,
            editor_rev: 0,
            font_size: 16.,
        };
        app.send(Command::GetSetting("ai.providers".into()));
        app.send(Command::GetSetting("plugin.paths".into()));
        app.send(Command::GetSetting("ui.theme".into()));
        app.send(Command::GetSetting("ui.theme.source".into()));
        app.send(Command::LoadCalendarSettings);
        app.send(Command::GetSetting("continuity.auto".into()));
        app.send(Command::GetSetting("ui.note.paper".into()));
        app.send(Command::GetSetting(crate::reader::HIGHLIGHT_SETTING.into()));
        app.send(Command::GetSetting(crate::note_style::SETTING.into()));
        app.send(Command::GetSetting(crate::annotations::SETTING.into()));
        app.send(Command::GetSetting(crate::reader::SPLIT_SETTING.into()));
        app.send(Command::GetSetting(crate::tabs::SESSION_SETTING.into()));
        app.send(Command::GetSetting(crate::local_ai::VISION_SETTING.into()));
        app.send(Command::GetSetting(crate::local_ai::CHAT_SETTING.into()));
        app.send(Command::GetSetting(crate::settings::FONT_SETTING.into()));
        app.send(Command::GetSetting(crate::vim::SETTING.into()));
        app.send(Command::GetSetting("ui.updates.auto".into()));
        app.send(Command::GetSetting("ui.linter.disabled".into()));
        app.send(Command::GetSetting(PluginConfig::SETTING_KEY.into()));
        app.send(Command::GetSetting(
            flowstate_domain::intelligence::LEARNING_INTELLIGENCE_KEY.into(),
        ));
        app.send(Command::GetSetting(
            flowstate_domain::planner::ACADEMIC_PLANNER_KEY.into(),
        ));
        app
    }
    pub fn send(&self, command: Command) {
        let _ = self.worker.commands.send(command);
    }
    pub fn plugin_enabled(&self, plugin: FeaturePlugin) -> bool {
        self.feature_plugins.is_enabled(plugin)
    }
    pub fn save_feature_plugins(&self) {
        self.send(Command::SetSetting {
            key: PluginConfig::SETTING_KEY.into(),
            value: self.feature_plugins.serialize_disabled(),
        });
    }
    pub fn dirty(&self) -> bool {
        self.has_editor && self.editor != self.baseline
    }
    pub fn can_replace_editor(&self) -> bool {
        !self.dirty() && !self.saving && !self.deleting_note
    }
    pub fn changed(&mut self) {
        self.reader.edited(self.editor.content.len());
        self.editor_rev = self.editor_rev.wrapping_add(1);
        self.last_edit = Instant::now();
        self.autosave_blocked = false;
    }
    pub fn info(&mut self, text: impl Into<String>) {
        self.status = text.into();
        self.status_at = Instant::now();
        self.error = false;
    }
    pub fn fail(&mut self, text: impl Into<String>) {
        self.status = text.into();
        self.status_at = Instant::now();
        self.error = true;
    }
    /// Confirmations fade like the web app's toasts; errors stay until replaced.
    fn visible_status(&self, ctx: &egui::Context) -> &str {
        const SHOWN: Duration = Duration::from_secs(8);
        let age = self.status_at.elapsed();
        if self.error || age < SHOWN {
            if !self.error {
                ctx.request_repaint_after(SHOWN - age);
            }
            &self.status
        } else {
            ""
        }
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
        self.open_note_in_folder(id, None);
    }
    pub fn clear_editor(&mut self) {
        self.editor = Note::default();
        self.baseline = Note::default();
        self.has_editor = false;
        self.focus_title = false;
        self.reader.reset(false);
        self.assistant.selection.clear();
        self.versions.clear();
        self.versions_open = false;
        self.editor_rev = self.editor_rev.wrapping_add(1);
    }

    pub fn open_note_in_folder(&mut self, id: i64, folder: Option<i64>) {
        if self.deleting_note {
            return;
        }
        if self.dirty() || self.saving {
            self.next_note = Some((id, folder));
            self.save();
            return;
        }
        if id == 0 {
            self.editor = Note {
                title: "Untitled note".into(),
                folder_id: folder,
                ..Default::default()
            };
            self.baseline = self.editor.clone();
        } else if let Some(n) = self.workspace.notes.iter().find(|n| n.id == id) {
            self.editor = n.clone();
            self.baseline = n.clone();
        } else {
            return;
        }
        let jump_here = self
            .linter
            .pending_jump
            .is_some_and(|(target, _, _)| target == id || (target == 0 && id == 0));
        self.assistant.selection.clear();
        self.has_editor = true;
        self.focus_title = id == 0 && !jump_here;
        self.reader.reset(id == 0 || jump_here);
        self.explorer.close_drawer();
        self.explorer.reveal(self.editor.folder_id);
        if id != 0 {
            self.explorer.reveal_note(id);
            self.send(Command::MarkNoteViewed(id));
        }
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
        self.reader.reset(true);
        self.assistant.selection.clear();
        self.versions.clear();
        self.versions_open = false;
        self.drafts.retain(|n| n.id != self.editor.id);
        self.changed();
    }
    /// Takes over a workspace read from disk. Indexes over the notes are rebuilt only when
    /// something they are made from is different; ticking off a task leaves them alone.
    fn replace_workspace(&mut self, new: Workspace, notes_changed: bool) {
        let old = &self.workspace;
        let folders = old.folders != new.folders;
        let glossary = old.glossary != new.glossary;
        let sources = old.readings != new.readings;
        self.learning.week.invalidate();
        if glossary {
            self.glossary.reindex(&new.glossary);
        }
        if notes_changed || folders {
            self.explorer.rebuild(&new);
            self.graph.invalidate();
        }
        if notes_changed || folders || glossary {
            // Embeds, link previews and queries read other notes.
            self.reader.refresh_document();
            self.tabs.beside_doc = None;
        }
        self.workspace = new;
        if notes_changed || folders || glossary || sources {
            self.workspace_rev = self.workspace_rev.wrapping_add(1);
            self.linter.invalidate();
        }
        self.reconcile_task_selection();
    }
    /// The open note may have changed outside this window, for example in its file.
    fn follow_open_note(&mut self) {
        if !self.has_editor || self.editor.id == 0 || self.dirty() || self.saving {
            return;
        }
        let id = self.editor.id;
        match self.workspace.notes.iter().find(|note| note.id == id) {
            Some(note) if note.revision > self.editor.revision => {
                self.editor = note.clone();
                self.baseline = note.clone();
                self.changed();
            }
            Some(_) => {}
            None if !self.deleting_note => self.clear_editor(),
            None => {}
        }
    }
    fn events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.worker.events.try_recv() {
            match event {
                Event::FormSaved(form) => self.form_saved(form),
                Event::FormFailed { form, message } => {
                    self.pending_forms.remove(&form.kind());
                    if form.kind() == flowstate_application::FormKind::StudyAvailability {
                        self.send(Command::Refresh);
                    }
                    self.fail(message);
                }
                Event::Workspace(w) => self.replace_workspace(w, true),
                Event::WorkspaceChanged {
                    mut rest,
                    notes,
                    removed,
                } => {
                    let mut all = std::mem::take(&mut self.workspace.notes);
                    let changed = merge_notes(&mut all, notes, &removed);
                    rest.notes = all;
                    self.replace_workspace(rest, changed);
                    self.follow_open_note();
                }
                Event::Usage(usage) => self.settings_state.usage = Some(usage),
                Event::NotesFolder { path, problem } => {
                    self.settings_state.folder = path;
                    self.settings_state.folder_problem = problem;
                }
                Event::StudyWeek { request, result } => self.learning.week.receive(request, result),
                Event::NoteSaved(note) => {
                    let refresh_tree = if let Some(existing) =
                        self.workspace.notes.iter_mut().find(|n| n.id == note.id)
                    {
                        let changed = existing.folder_id != note.folder_id
                            || existing.title != note.title
                            || existing.pinned != note.pinned
                            || existing.important != note.important
                            || existing.stage != note.stage
                            || existing.tags != note.tags;
                        *existing = note.clone();
                        changed
                    } else {
                        self.workspace.notes.insert(0, note.clone());
                        true
                    };
                    if refresh_tree {
                        self.explorer.rebuild(&self.workspace);
                        self.graph.invalidate();
                        self.explorer.reveal(note.folder_id);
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
                        && self.editor.pinned == note.pinned
                        && self.editor.important == note.important
                        && self.editor.stage == note.stage;
                    self.editor.id = note.id;
                    self.editor.revision = note.revision;
                    self.editor.updated_at = note.updated_at.clone();
                    self.editor.last_viewed_at = note.last_viewed_at.clone();
                    self.baseline = note;
                    self.saving = false;
                    self.workspace_rev = self.workspace_rev.wrapping_add(1);
                    self.info("Saved locally");
                    if unchanged && self.close_after_save && !self.board_dirty {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Event::NoteViewed { id, at } => {
                    if let Some(note) = self.workspace.notes.iter_mut().find(|note| note.id == id) {
                        note.last_viewed_at.clone_from(&at);
                    }
                    if self.has_editor && self.editor.id == id {
                        self.editor.last_viewed_at.clone_from(&at);
                        self.baseline.last_viewed_at = at;
                    }
                }
                Event::NoteMoved(note) => {
                    if self.has_editor && self.editor.id == note.id && !self.dirty() {
                        self.editor = note.clone();
                        self.baseline = note;
                    }
                }
                Event::FolderRemoved(notes) => {
                    self.deleting_note = false;
                    if self.has_editor && notes.contains(&self.editor.id) {
                        self.clear_editor();
                    }
                    for id in notes {
                        self.selected_shares.remove(&id);
                        if let Some(results) = &mut self.results {
                            results.remove(&id);
                        }
                    }
                }
                Event::Annotations { id, layer } => self.annotations.loaded(id, layer),
                Event::AnnotationsSaved { id, version } => self.annotations.saved(id, version),
                Event::SessionSaved => {
                    self.timer_elapsed = Duration::ZERO;
                    self.timer_workspace = None;
                    self.timer_note = None;
                    self.session_saving = false;
                    if self.close_after_save && !self.dirty() && !self.saving && !self.board_dirty {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Event::ProjectResources {
                    workspace,
                    resources,
                } => {
                    if workspace == self.learning.selected {
                        self.learning.resources = resources;
                    }
                }
                Event::DaySessions { day, sessions } => {
                    if self.selected_date.as_ref() == Some(&day) {
                        self.day_sessions = sessions;
                    }
                }
                Event::Backlinks { id, notes } => {
                    if self.has_editor && self.editor.id == id {
                        self.reader.backlinks_for = Some(id);
                        self.reader.backlinks = notes;
                    }
                }
                Event::Mentions { id, notes } => {
                    if self.has_editor && self.editor.id == id {
                        self.reader.mentions = notes;
                    }
                }
                Event::Search { query, ids } => {
                    if query == self.search {
                        self.results = Some(ids.into_iter().collect());
                        self.explorer.invalidate_rows();
                    }
                }
                Event::Drafts(d) => self.drafts = d,
                Event::Trash(notes) => self.trash = notes,
                Event::NoteDeleted(id) => {
                    self.deleting_note = false;
                    if self.editor.id == id {
                        self.clear_editor();
                    }
                    self.selected_shares.remove(&id);
                    if let Some(results) = &mut self.results {
                        results.remove(&id);
                    }
                    self.explorer.invalidate_rows();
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
                Event::StudyHabits(hours) => self.learning.coach.hours = Some(hours),
                Event::OpenNote(id) => {
                    if self.can_replace_editor() {
                        self.page = Page::Notes;
                        self.open_note(id);
                    }
                }
                Event::Error(e) => self.fail(e),
                Event::CommandFailed { operation, message } => {
                    use flowstate_application::Operation;
                    match operation {
                        Operation::Note => {
                            self.saving = false;
                            self.autosave_blocked = true;
                            self.next_note = None;
                            self.close_after_save = false;
                        }
                        Operation::Draft => self.autosave_blocked = true,
                        Operation::Session => {
                            self.session_saving = false;
                            // Keep the exit dialog open so the session is not silently dropped.
                            self.close_after_save = false;
                        }
                        Operation::Drawing => self.board_save_failed(),
                        Operation::OpenDrawing => self.canvas_ui.opening = false,
                        Operation::DeleteNote => self.deleting_note = false,
                        Operation::Annotation(id) => {
                            self.annotations.failed(id);
                            // Stay open, so the ink isn't lost.
                            self.close_when_idle = false;
                            self.close_after_save = false;
                            self.allow_close = false;
                        }
                        Operation::CalendarSettings => self.calendar.settings_busy = false,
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
                        self.appearance.restore(&key, &value);
                        if key == "continuity.auto" {
                            self.continuity.auto_backup = value == "true";
                        }
                        if key == "ui.note.paper" {
                            self.reader.paper = crate::paper::Pattern::from_key(&value);
                        }
                        if key == crate::note_style::SETTING {
                            self.reader.style = crate::note_style::NoteStyle::from_json(&value);
                        }
                        if key == crate::annotations::SETTING {
                            self.annotations.restore(&value);
                        }
                        if key == crate::tabs::SESSION_SETTING {
                            self.tabs.restore_from(&value);
                        }
                        if key == crate::reader::HIGHLIGHT_SETTING {
                            self.reader.plain_headings = value == "off";
                        }
                        if key == crate::reader::SPLIT_SETTING {
                            self.reader.single_pane = value == "off";
                        }
                        if key == crate::local_ai::VISION_SETTING {
                            self.local_ai.vision = value.clone();
                        }
                        if key == crate::local_ai::CHAT_SETTING {
                            self.local_ai.chat = value.clone();
                        }
                        if key == crate::settings::FONT_SETTING
                            && let Ok(size) = value.parse::<f32>()
                        {
                            self.font_size = size.clamp(12., 26.);
                        }
                        if key == crate::vim::SETTING
                            && let Err(error) = self.reader.vim.restore(&value)
                        {
                            self.fail(error);
                        }
                        if key == "ui.updates.auto" {
                            self.updates.automatic = value == "true";
                        }
                        if key == "ui.linter.disabled" {
                            self.linter.restore_disabled(&value);
                        }
                        if key == PluginConfig::SETTING_KEY {
                            self.feature_plugins.restore_disabled(&value);
                        }
                        if key == flowstate_domain::intelligence::LEARNING_INTELLIGENCE_KEY {
                            self.intelligence.load(&value);
                        }
                        if key == flowstate_domain::planner::ACADEMIC_PLANNER_KEY {
                            self.planner.load(&value);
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
                Event::CalendarSettingsLoaded(settings) => self.restore_calendar_settings(settings),
                Event::CalendarSettingsSaved => {
                    self.calendar.settings_busy = false;
                    self.info("Calendar settings saved");
                }
            }
        }
        if !self.dirty()
            && !self.saving
            && let Some((id, folder)) = self.next_note.take()
        {
            self.open_note_in_folder(id, folder);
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
            match flowstate_plugins::Plugin::load(&path) {
                Ok(p) => self.plugins.push(p),
                Err(e) => self.fail(format!("Plugin {}: {e}", path.display())),
            }
        }
    }
}

/// The shortest time between frames: about 120 frames a second.
const FRAME: Duration = Duration::from_micros(8_333);

/// How many pages Back remembers.
const HISTORY: usize = 50;

impl App {
    /// Remembers the page that was left, whichever button or shortcut changed it.
    fn record_page(&mut self) {
        if self.page == self.shown_page {
            return;
        }
        if !std::mem::take(&mut self.traveling) {
            if self.history.last() != Some(&self.shown_page) {
                self.history.push(self.shown_page);
            }
            if self.history.len() > HISTORY {
                self.history.remove(0);
            }
            self.future.clear();
        }
        self.shown_page = self.page;
    }

    pub fn go_back(&mut self) {
        if let Some(page) = self.history.pop() {
            self.future.push(self.shown_page);
            self.page = page;
            self.traveling = true;
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(page) = self.future.pop() {
            self.history.push(self.shown_page);
            self.page = page;
            self.traveling = true;
        }
    }

    /// The page itself, between the header, the side panes and the status line.
    fn page_panel(&mut self, ctx: &egui::Context) {
        let central_margin = if matches!(self.page, Page::Home | Page::Notes | Page::Tour) {
            0
        } else {
            24
        };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .inner_margin(central_margin)
                    .fill(ctx.style().visuals.panel_fill),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(self.ready, |ui| match self.page {
                    Page::Home => self.home(ui),
                    Page::Features => self.feature_gallery(ui),
                    Page::Tour => self.library(ui),
                    Page::Notes => self.read_note(ui),
                    Page::Diagrams => self.diagrams(ui),
                    Page::Tasks => self.tasks(ui),
                    Page::Study => self.study(ui),
                    Page::Canvas => self.canvas(ui),
                    Page::Sharing => self.sharing(ui),
                    Page::Plugins => self.plugin_view(ui),
                    Page::Settings => self.settings(ui),
                    Page::Learning => self.learning_view(ui),
                    Page::Graph => self.graph_view(ui),
                    Page::Help => self.help(ui),
                    Page::Glossary => self.glossary_page(ui),
                    Page::Templates => self.templates(ui),
                    Page::Handwriting => self.handwriting_page(ui),
                    Page::Trash => self.trash_page(ui),
                });
            });
    }

    /// Nothing else may touch the workspace while a backup replaces it.
    fn restoring_page(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(ui.available_height() * 0.4);
            ui.vertical_centered(|ui| {
                ui.spinner();
                ui.add_space(8.);
                ui.label(RichText::new("Restoring your workspace…").size(18.));
                ui.label(
                    RichText::new("An encrypted copy of the current one is saved first.").weak(),
                );
            });
        });
    }

    /// Reading focus hides everything but the open note.
    pub fn reading_focus(&self) -> bool {
        self.page == Page::Notes && self.has_editor && self.reader.focus_mode
    }

    /// Closes the window; unsaved work still asks first, as with the window's own close.
    pub fn quit(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Keeps back-to-back frames, such as animations, at most 120 a second. Vsync is off so
    /// a hidden window never blocks; this stops visible animations from drawing flat out.
    fn pace(&mut self) {
        let since = self.last_frame.elapsed();
        if since < FRAME {
            std::thread::sleep(FRAME - since);
        }
        self.last_frame = Instant::now();
    }
}

/// Puts changed notes into the list and takes removed ones out, keeping the order they are read
/// in: pinned first, then the latest edit. Returns whether that made any difference.
fn merge_notes(all: &mut Vec<Note>, notes: Vec<Note>, removed: &[i64]) -> bool {
    let before = all.len();
    all.retain(|note| !removed.contains(&note.id));
    let mut changed = all.len() != before;
    for note in notes {
        match all.iter_mut().find(|known| known.id == note.id) {
            Some(known) if *known == note => {}
            Some(known) => {
                *known = note;
                changed = true;
            }
            None => {
                all.push(note);
                changed = true;
            }
        }
    }
    if changed {
        all.sort_by(|a, b| (b.pinned, &b.updated_at, b.id).cmp(&(a.pinned, &a.updated_at, a.id)));
    }
    changed
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pace();
        self.events(ctx);
        self.appearance.refresh(ctx);
        self.poll_continuity(ctx);
        if self.continuity.replacing {
            if ctx.input(|input| input.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            self.restoring_page(ctx);
            return;
        }
        self.autosave_board(ctx);
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing {
            self.flush_annotations();
        }
        let busy = !self.pending_forms.is_empty()
            || self.session_saving
            || self.deleting_note
            || self.annotations.pending()
            || self.continuity.busy()
            || self.board_inflight.is_some();
        if closing && busy {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_when_idle = true;
            self.info("Saving your work, then closing.");
        } else if !busy && std::mem::take(&mut self.close_when_idle) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if closing
            && !self.allow_close
            && (self.dirty()
                || self.saving
                || self.board_dirty
                || self.annotations.dirty()
                || self.timer_seconds() > 0)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.want_close = true;
        }
        self.shortcuts(ctx);
        self.poll_annotations();
        if self.dirty()
            && !self.saving
            && !self.deleting_note
            && !self.autosave_blocked
            && self.last_draft.elapsed() > Duration::from_millis(750)
            && self.last_edit > self.last_draft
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
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 4))
                    .fill(ctx.style().visuals.panel_fill),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (dot, _) =
                        ui.allocate_exact_size(egui::vec2(6., 12.), egui::Sense::hover());
                    ui.painter().circle_filled(
                        dot.center(),
                        2.6,
                        if self.error {
                            ui.visuals().error_fg_color
                        } else {
                            ui.visuals().weak_text_color()
                        },
                    );
                    let timer = self.timer_started.is_some() || !self.timer_elapsed.is_zero();
                    let vim_mode = (self.page == Page::Notes
                        && self.has_editor
                        && self.reader.editing
                        && self.reader.vim.enabled())
                    .then(|| self.reader.vim.mode_name());
                    let status_width = (ui.available_width()
                        - if timer { 205. } else { 125. }
                        - if vim_mode.is_some() { 86. } else { 0. })
                    .max(20.);
                    let status = self.visible_status(ui.ctx());
                    crate::widgets::row_label(ui, status_width, RichText::new(status).small())
                        .on_hover_text(status);
                    let pending = self.saving
                        || self.board_inflight.is_some()
                        || !self.pending_forms.is_empty();
                    let draft = self.dirty() || self.board_dirty;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.timer_indicator(ui);
                        if let Some(mode) = vim_mode {
                            ui.label(RichText::new(mode).monospace().small().weak());
                        }
                        if pending || draft {
                            ui.label(
                                RichText::new(if pending {
                                    "Saving…"
                                } else {
                                    "Unsaved changes"
                                })
                                .small()
                                .weak(),
                            );
                        }
                    });
                });
            });
        self.questions(ctx);
        let reading_focus = self.reading_focus();
        if !reading_focus {
            self.workspace_header(ctx);
            if self.plugin_enabled(FeaturePlugin::AcademicLinter) {
                self.problems_panel(ctx);
            }
        }
        self.poll_connections(ctx);
        self.poll_updates(ctx);
        self.local_ai.poll(ctx);
        self.poll_handwriting(ctx);
        self.poll_catalog();
        // A narrow window gives the whole page to an open pane or to the Explorer.
        let mut covered = self.side_pane(ctx);
        if !covered && !reading_focus && matches!(self.page, Page::Notes | Page::Graph) {
            covered = self.notes_sidebar(ctx);
        }
        if !covered {
            self.page_panel(ctx);
        }
        self.quick_open(ctx);
        self.poll_exports();
        self.record_page();
        if self.dirty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if let Some(start) = self.timer_started {
            let millis = (self.timer_elapsed + start.elapsed()).subsec_millis();
            ctx.request_repaint_after(Duration::from_millis(u64::from(1000 - millis)));
        } else if self.page == Page::Home {
            let now = chrono::Local::now();
            let millis = now.second() * 1000 + now.nanosecond() / 1_000_000;
            ctx.request_repaint_after(Duration::from_millis(u64::from(
                60_000_u32.saturating_sub(millis).max(1),
            )));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::App as _;

    #[test]
    fn back_and_forward_follow_the_pages_visited() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            dir.path().join("history.db"),
        );
        let visit = |app: &mut App, page: Option<Page>| {
            if let Some(page) = page {
                app.page = page;
            }
            app.record_page();
            app.page
        };
        visit(&mut app, Some(Page::Notes));
        visit(&mut app, Some(Page::Settings));
        assert_eq!(app.history, [Page::Home, Page::Notes]);
        app.go_back();
        assert_eq!(visit(&mut app, None), Page::Notes);
        app.go_back();
        assert_eq!(visit(&mut app, None), Page::Home);
        assert!(app.history.is_empty());
        app.go_forward();
        assert_eq!(visit(&mut app, None), Page::Notes);
        assert_eq!(app.future, [Page::Settings]);
        // Going somewhere new forgets the pages ahead.
        visit(&mut app, Some(Page::Canvas));
        assert!(app.future.is_empty());
        assert_eq!(app.history, [Page::Home, Page::Notes]);
    }

    #[test]
    fn every_native_page_draws_with_a_populated_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("routes.db");
        let note_id = {
            let mut store = flowstate_storage::Store::open(&path).unwrap();
            store.create_folder("Physics", None).unwrap();
            store
                .save_task(&Task {
                    title: "Finish lab report".into(),
                    category_id: Some("cat-study".into()),
                    ..Default::default()
                })
                .unwrap();
            store
                .save_reminder(&Reminder {
                    title: "Lab deadline".into(),
                    due_date: "2027-02-08T01:00:00Z".into(),
                    ..Default::default()
                })
                .unwrap();
            store
                .save_project(&flowstate_domain::study::Project {
                    id: "physics".into(),
                    name: "Physics".into(),
                    kind: "course".into(),
                    ..Default::default()
                })
                .unwrap();
            let tomorrow = chrono::Local::now()
                .date_naive()
                .succ_opt()
                .unwrap()
                .to_string();
            store
                .plan_study("physics", None, "Review lab worksheet", &tomorrow, 40, 60)
                .unwrap();
            let availability = flowstate_domain::study::StudyAvailability {
                enabled: true,
                weekdays: [30; 7],
                ..Default::default()
            };
            store
                .save_study_availability(&Default::default(), &availability)
                .unwrap();
            store
                .save_reading(&flowstate_domain::study::Reading {
                    workspace_id: "physics".into(),
                    title: "Experimental methods".into(),
                    url: "doi:10.5555/example.methods".into(),
                    ..Default::default()
                })
                .unwrap();
            store
                .save_project_session(25 * 60, Some("physics"))
                .unwrap();
            store
                .save_note(&Note {
                    title: "Equivalent circuit".into(),
                    content: "## Measurements\n\n| Trial | Voltage |\n| --- | --- |\n| A | 2 V |"
                        .into(),
                    ..Default::default()
                })
                .unwrap()
                .id
        };
        let ctx = egui::Context::default();
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), path);
        let mut frame = eframe::Frame::_new_kittest();
        let mut render = |app: &mut App, width: f32| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 880.),
                    )),
                    ..Default::default()
                },
                |ctx| app.update(ctx, &mut frame),
            )
        };
        let started = Instant::now();
        while !app.ready || app.workspace.notes.is_empty() {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "workspace worker did not start"
            );
            let _ = render(&mut app, 1280.);
            std::thread::sleep(Duration::from_millis(5));
        }
        app.open_note(note_id);
        for width in [1280., 520.] {
            for (page, heading) in [
                (Page::Home, "SESSION TIMER"),
                (Page::Features, "Explore Flow State"),
                (Page::Tour, "Editor tour"),
                (Page::Notes, "Equivalent circuit"),
                (Page::Graph, "Connected notes · Double-click to open"),
                (Page::Diagrams, "ASCII diagrams"),
                (Page::Tasks, "Finish lab report"),
                (Page::Learning, "Study & research"),
                (Page::Study, "Active recall"),
                (Page::Canvas, "Save board"),
                (Page::Sharing, "Share & backups"),
                (Page::Plugins, "Plugins"),
                (Page::Settings, "Settings"),
                (Page::Help, "Help"),
                (Page::Glossary, "Glossary"),
                (Page::Templates, "Start from a template"),
                (Page::Handwriting, "Handwriting"),
                (Page::Trash, "Trash"),
            ] {
                app.page = page;
                let _ = render(&mut app, width);
                let output = render(&mut app, width);
                assert!(output.shapes.iter().any(|shape|
                    matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == heading)
                ), "{heading} missing on {page:?} at {width}px");
            }
            app.page = Page::Study;
            for (tab, label) in [
                (
                    crate::intelligence::StudySubTab::QuestionBank,
                    "Question bank & validation engine",
                ),
                (
                    crate::intelligence::StudySubTab::ConceptMastery,
                    "Concept mastery tracking",
                ),
                (
                    crate::intelligence::StudySubTab::MistakeJournal,
                    "Mistake journal",
                ),
                (
                    crate::intelligence::StudySubTab::PrerequisiteGraph,
                    "Knowledge dependency graph",
                ),
            ] {
                app.intelligence.tab = tab;
                let output = render(&mut app, width);
                assert!(
                    output.shapes.iter().any(|shape| matches!(
                        &shape.shape,
                        egui::Shape::Text(text) if text.galley.job.text == label
                    )),
                    "{label} missing on {tab:?} at {width}px"
                );
            }
            app.intelligence.tab = crate::intelligence::StudySubTab::Recall;
            app.page = Page::Learning;
            app.learning.selected = "physics".into();
            app.learning.tab = 1;
            let output = render(&mut app, width);
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Next study action")));
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Availability · weekly limits")));
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Over capacity · 40 of 30 min booked")));
            app.learning.tab = 2;
            let output = render(&mut app, width);
            for label in ["Experimental methods", "Bibliography", "Open source"] {
                assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == label)), "{label} missing at {width}px");
            }
            app.learning.tab = 5;
            let output = render(&mut app, width);
            assert!(
                output.shapes.iter().any(|shape| matches!(
                    &shape.shape,
                    egui::Shape::Text(text)
                        if text.galley.job.text == "Capacity, commitments & adaptive routine"
                )),
                "Capacity & routine heading missing at {width}px"
            );
            app.learning.tab = 6;
            let output = render(&mut app, width);
            assert!(
                output.shapes.iter().any(|shape| matches!(
                    &shape.shape,
                    egui::Shape::Text(text) if text.galley.job.text == "Knowledge debt"
                )),
                "Knowledge debt heading missing at {width}px"
            );
            app.learning.tab = 3;
            let started = Instant::now();
            loop {
                let output = render(&mut app, width);
                if output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "25 min focused")) {
                    break;
                }
                assert!(
                    started.elapsed() < Duration::from_secs(5),
                    "Weekly review did not display recorded focus at {width}px"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    #[test]
    fn closing_with_an_unsaved_focus_timer_asks_and_saves_the_session_first() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            dir.path().join("timer-close.db"),
        );
        let mut frame = eframe::Frame::_new_kittest();
        let mut render = |app: &mut App, close: bool| {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 880.),
                )),
                ..Default::default()
            };
            if close {
                input
                    .viewports
                    .entry(egui::ViewportId::ROOT)
                    .or_default()
                    .events
                    .push(egui::ViewportEvent::Close);
            }
            ctx.run(input, |ctx| app.update(ctx, &mut frame))
                .viewport_output
                .remove(&egui::ViewportId::ROOT)
                .map(|viewport| viewport.commands)
                .unwrap_or_default()
        };
        let started = Instant::now();
        while !app.ready {
            assert!(started.elapsed() < Duration::from_secs(5));
            let _ = render(&mut app, false);
            std::thread::sleep(Duration::from_millis(5));
        }

        app.timer_elapsed = Duration::from_secs(25 * 60);
        let commands = render(&mut app, true);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(app.want_close && !app.allow_close);

        // Equivalent to choosing "Save and exit" with no note open.
        app.close_after_save = true;
        app.save_timer();
        let started = Instant::now();
        let mut closed = false;
        while !closed {
            assert!(started.elapsed() < Duration::from_secs(5));
            closed = render(&mut app, false).contains(&egui::ViewportCommand::Close);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.allow_close && app.timer_elapsed.is_zero());
        let store = flowstate_storage::Store::open(&dir.path().join("timer-close.db")).unwrap();
        assert_eq!(store.workspace().unwrap().focus_minutes, 25);
    }
}
