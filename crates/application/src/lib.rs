mod forms;
pub use forms::{Form, FormKind};
// Shared command boundary used by the desktop and CLI. Storage stays on its worker thread.
use anyhow::{Context, Result, ensure};
use flowstate_domain::*;
use flowstate_storage::{CalendarSettings, FolderReport, Refresh, Store, Usage, write_new_file};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, Clone)]
pub enum Command {
    Refresh,
    Reload,
    SubmitForm(Form),
    SaveReminder(Reminder),
    EditReminder(Reminder),
    SetReminderCompleted {
        id: i64,
        completed: bool,
    },
    DeleteReminder(i64),
    ImportDeadlines {
        scope: String,
        items: Vec<Deadline>,
    },
    SaveProject(study::Project),
    SaveReading(study::Reading),
    SetReadingCompleted {
        id: String,
        completed: bool,
    },
    ImportBibliography {
        workspace: String,
        path: PathBuf,
        format: citations::BibliographyFormat,
    },
    ExportBibliography {
        workspace: String,
        path: PathBuf,
        format: citations::BibliographyFormat,
    },
    PlanStudyWindow(study::PlanRequest),
    /// Re-plans the missed `title` blocks into the days from today until `until`.
    RebalanceStudy {
        workspace: String,
        title: String,
        until: String,
        budget: i64,
    },
    /// Focus minutes by start hour over the last 60 days, for the exam coach.
    StudyHabits,
    SaveStudyAvailability {
        expected: study::StudyAvailability,
        value: study::StudyAvailability,
    },
    MoveStudyBlock(study::MoveStudyBlock),
    StudyWeek {
        request: u128,
        workspace: Option<String>,
        monday: chrono::NaiveDate,
    },
    LinkStudyItem {
        workspace: String,
        target: study::StudyLink,
        linked: bool,
    },
    RemoveStudyItem(study::StudyItem),
    ProjectResources(String),
    DaySessions(String),
    SaveCard(Card),
    PlanStudy {
        workspace: String,
        deadline_id: Option<String>,
        title: String,
        end: String,
        minutes: i64,
        budget: i64,
    },
    CompleteStep {
        id: String,
        completed: bool,
    },
    LinkNote {
        workspace: String,
        note: i64,
    },
    ProjectNotes(String),
    Search(String),
    Backlinks {
        id: i64,
        title: String,
        full: String,
    },
    NoteMentions {
        id: i64,
        title: String,
        full: String,
    },
    SaveNote(Note),
    DeleteNote {
        id: i64,
        revision: i64,
    },
    Trash,
    RestoreNote {
        id: i64,
        revision: i64,
    },
    SaveDraft(Note),
    CreateFolder {
        name: String,
        parent: Option<i64>,
    },
    /// A folder with starter notes, created together; the note at `open` opens afterwards.
    CreateProject {
        name: String,
        parent: Option<i64>,
        notes: Vec<(String, String)>,
        open: usize,
    },
    UpdateFolder(Folder),
    ShiftFolder {
        id: i64,
        later: bool,
    },
    RemoveFolder(i64),
    MoveNote {
        id: i64,
        revision: i64,
        folder: Option<i64>,
    },
    /// Pin or mark a note important without opening it.
    SetNoteFlags {
        id: i64,
        revision: i64,
        pinned: bool,
        important: bool,
    },
    MarkNoteViewed(i64),
    LoadAnnotations(i64),
    SaveAnnotations {
        id: i64,
        base: Option<String>,
        layer: serde_json::Value,
    },
    SaveGlossaryTerm(GlossaryTerm),
    RemoveGlossaryTerm(String),
    CreateGlossaryCard(String),
    SaveTask(Task),
    EditTask(Task),
    SetTaskCompleted {
        id: i64,
        completed: bool,
    },
    DeleteTask(i64),
    SaveTaskCategory(TaskCategory),
    DeleteTaskCategory(String),
    CreateCard {
        question: String,
        answer: String,
        note_id: Option<i64>,
    },
    ReviewCard {
        id: String,
        revision: i64,
        grade: Grade,
    },
    OpenDrawing(i64),
    SaveDrawing {
        id: i64,
        title: String,
        board: Board,
    },
    SaveSession {
        seconds: i64,
        workspace: Option<String>,
    },
    SaveNoteSession {
        seconds: i64,
        workspace: Option<String>,
        note: (i64, String),
    },
    Backup(PathBuf),
    ExportBundle {
        ids: Vec<i64>,
        path: PathBuf,
    },
    ImportBundle(PathBuf),
    ImportMarkdown(Vec<PathBuf>),
    ExportMarkdown {
        ids: Vec<i64>,
        path: PathBuf,
    },
    Versions(i64),
    SetSetting {
        key: String,
        value: String,
    },
    GetSetting(String),
    LoadCalendarSettings,
    SaveCalendarSettings(CalendarSettings),
    Changes,
    /// How the workspace file's space is used.
    Usage,
    /// Thins out old note versions and shrinks the workspace file.
    Compact,
    /// Keep every note as a Markdown file in this folder too, or stop doing so.
    SetNotesFolder(Option<PathBuf>),
    SyncFolder,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Note,
    Draft,
    Session,
    Drawing,
    OpenDrawing,
    DeleteNote,
    Annotation(i64),
    CalendarSettings,
    Other,
}
impl Command {
    fn operation(&self) -> Operation {
        match self {
            Self::SaveNote(_) => Operation::Note,
            Self::SaveDraft(_) => Operation::Draft,
            Self::SaveSession { .. } | Self::SaveNoteSession { .. } => Operation::Session,
            Self::SaveDrawing { .. } => Operation::Drawing,
            Self::OpenDrawing(_) => Operation::OpenDrawing,
            Self::DeleteNote { .. } | Self::RemoveFolder(_) => Operation::DeleteNote,
            Self::SaveAnnotations { id, .. } | Self::LoadAnnotations(id) => {
                Operation::Annotation(*id)
            }
            Self::LoadCalendarSettings | Self::SaveCalendarSettings(_) => {
                Operation::CalendarSettings
            }
            _ => Operation::Other,
        }
    }
}
#[derive(Debug, Clone)]
pub enum Event {
    Workspace(Workspace),
    /// Everything but the notes, and the notes that differ from the ones sent before.
    WorkspaceChanged {
        rest: Workspace,
        notes: Vec<Note>,
        removed: Vec<i64>,
    },
    Usage(Usage),
    /// The notes folder, and why it can't be used at the moment.
    NotesFolder {
        path: Option<PathBuf>,
        problem: Option<String>,
    },
    ProjectResources {
        workspace: String,
        resources: study::StudyResources,
    },
    DaySessions {
        day: String,
        sessions: Vec<study::FocusSession>,
    },
    StudyWeek {
        request: u128,
        result: Result<study::StudyWeek, String>,
    },
    FormSaved(Form),
    FormFailed {
        form: Form,
        message: String,
    },
    Search {
        query: String,
        ids: Vec<i64>,
    },
    Backlinks {
        id: i64,
        notes: Vec<(i64, String)>,
    },
    Mentions {
        id: i64,
        notes: Vec<(i64, String)>,
    },
    NoteSaved(Note),
    NoteMoved(Note),
    NoteViewed {
        id: i64,
        at: String,
    },
    FolderRemoved(Vec<i64>),
    Annotations {
        id: i64,
        layer: Option<(String, serde_json::Value)>,
    },
    AnnotationsSaved {
        id: i64,
        version: String,
    },
    NoteDeleted(i64),
    Trash(Vec<Note>),
    DrawingOpened {
        summary: DrawingSummary,
        board: Board,
        legacy: bool,
    },
    DrawingSaved(DrawingSummary),
    Drafts(Vec<Note>),
    Versions {
        id: i64,
        notes: Vec<Note>,
    },
    Setting {
        key: String,
        value: Option<String>,
    },
    CalendarSettingsLoaded(CalendarSettings),
    CalendarSettingsSaved,
    Changes(Vec<Change>),
    Info(String),
    /// Open this note, for example after creating a project.
    OpenNote(i64),
    StudyHabits([i64; 24]),
    Error(String),
    CommandFailed {
        operation: Operation,
        message: String,
    },
    Ready,
    SessionSaved,
    ProjectNotes {
        workspace: String,
        ids: Vec<i64>,
    },
}
/// How often the notes folder is looked at for changes by other programs.
const FOLDER_PAUSE: Duration = Duration::from_secs(3);

pub struct Service {
    store: Store,
    /// There is a notes folder to keep in line.
    folder: bool,
    folder_problem: Option<String>,
}
impl Service {
    pub fn open(path: &std::path::Path) -> Result<Self> {
        let store = Store::open(path)?;
        Ok(Self {
            folder: store.notes_folder()?.is_some(),
            store,
            folder_problem: None,
        })
    }
    pub fn execute(&mut self, command: Command) -> Result<Vec<Event>> {
        let mut events = Vec::new();
        let mut refresh = true;
        match command {
            Command::Refresh => {}
            Command::Reload => {
                self.store.refresh()?;
                events.push(Event::Workspace(self.store.workspace()?));
                events.push(Event::Drafts(self.store.drafts()?));
                events.push(Event::Trash(self.store.trashed_notes()?));
                events.push(Event::Ready);
                refresh = false;
            }
            Command::SubmitForm(form) => {
                // A failed form is acknowledged without clearing unrelated pending saves.
                return Ok(match self.execute(form.command()) {
                    Ok(mut events) => {
                        events.push(Event::FormSaved(form));
                        events
                    }
                    Err(error) => vec![Event::FormFailed {
                        form,
                        message: format!("{error:#}"),
                    }],
                });
            }
            Command::SaveReminder(r) => self.store.save_reminder(&r)?,
            Command::EditReminder(r) => self.store.edit_reminder(&r)?,
            Command::SetReminderCompleted { id, completed } => {
                self.store.set_reminder_completed(id, completed)?
            }
            Command::DeleteReminder(id) => self.store.delete_reminder(id)?,
            Command::ImportDeadlines { scope, items } => {
                self.store.import_deadlines(&scope, &items)?;
                events.push(Event::Info(format!("Synced {} deadlines", items.len())));
            }
            Command::SaveProject(p) => self.store.save_project(&p)?,
            Command::SaveReading(r) => self.store.save_reading(&r)?,
            Command::SetReadingCompleted { id, completed } => {
                self.store.set_reading_completed(&id, completed)?
            }
            Command::ImportBibliography {
                workspace,
                path,
                format,
            } => {
                use std::io::Read;
                let mut text = String::new();
                std::fs::File::open(&path)?
                    .take(citations::MAX_BIBLIOGRAPHY_BYTES as u64 + 1)
                    .read_to_string(&mut text)
                    .context("Could not read a UTF-8 bibliography")?;
                let bibliography = citations::parse_bibliography(&text, format)?;
                let report = self.store.import_citations(&workspace, bibliography)?;
                events.push(Event::Info(format!(
                    "Imported {} sources · {} duplicates · {} without titles",
                    report.imported, report.duplicates, report.untitled
                )));
            }
            Command::ExportBibliography {
                workspace,
                path,
                format,
            } => {
                let count = self.store.export_citations(&workspace, format, &path)?;
                events.push(Event::Info(format!(
                    "Exported {count} sources to {}",
                    path.display()
                )));
                refresh = false;
            }
            Command::PlanStudyWindow(plan) => self.store.plan_study_window(&plan)?,
            Command::RebalanceStudy {
                workspace,
                title,
                until,
                budget,
            } => {
                let minutes = self
                    .store
                    .rebalance_study(&workspace, &title, &until, budget)?;
                events.push(Event::Info(if minutes == 0 {
                    "Nothing missed to rebalance".into()
                } else {
                    format!("Moved {minutes} missed minutes into the days before {until}")
                }));
            }
            Command::StudyHabits => {
                let since =
                    (chrono::Local::now().date_naive() - chrono::Duration::days(60)).to_string();
                events.push(Event::StudyHabits(self.store.focus_hours(&since)?));
                refresh = false;
            }
            Command::SaveStudyAvailability { expected, value } => {
                self.store.save_study_availability(&expected, &value)?
            }
            Command::LinkStudyItem {
                workspace,
                target,
                linked,
            } => {
                self.store.set_study_link(&workspace, &target, linked)?;
                events.push(Event::ProjectNotes {
                    workspace: workspace.clone(),
                    ids: self.store.project_notes(&workspace)?,
                });
                events.push(Event::ProjectResources {
                    workspace: workspace.clone(),
                    resources: self.store.project_resources(&workspace)?,
                });
            }
            Command::RemoveStudyItem(item) => self.store.remove_study_item(&item)?,
            Command::ProjectResources(workspace) => {
                events.push(Event::ProjectResources {
                    resources: self.store.project_resources(&workspace)?,
                    workspace,
                });
                refresh = false;
            }
            Command::DaySessions(day) => {
                events.push(Event::DaySessions {
                    sessions: self.store.focus_sessions(Some(&day))?,
                    day,
                });
                refresh = false;
            }
            Command::StudyWeek {
                request,
                workspace,
                monday,
            } => {
                events.push(Event::StudyWeek {
                    request,
                    result: self
                        .store
                        .study_week(workspace.as_deref(), monday)
                        .map_err(|error| error.to_string()),
                });
                refresh = false;
            }
            Command::MoveStudyBlock(value) => self.store.move_study_block(&value)?,
            Command::SaveCard(card) => self.store.save_card(&card)?,
            Command::PlanStudy {
                workspace,
                deadline_id,
                title,
                end,
                minutes,
                budget,
            } => {
                self.store.plan_study(
                    &workspace,
                    deadline_id.as_deref(),
                    &title,
                    &end,
                    minutes,
                    budget,
                )?;
                events.push(Event::Info(
                    "Study plan created within your daily workload budget".into(),
                ));
            }
            Command::CompleteStep { id, completed } => self.store.complete_step(&id, completed)?,
            Command::LinkNote { workspace, note } => self.store.link_note(&workspace, note)?,
            Command::ProjectNotes(workspace) => {
                let ids = self.store.project_notes(&workspace)?;
                events.push(Event::ProjectNotes { workspace, ids });
                refresh = false;
            }
            Command::Backlinks { id, title, full } => {
                events.push(Event::Backlinks {
                    id,
                    notes: self.store.backlinks(id, &title, &full)?,
                });
                refresh = false;
            }
            Command::NoteMentions { id, title, full } => {
                let linked = self.store.backlinks(id, &title, &full)?;
                let name = self.store.note(id)?.title;
                events.push(Event::Mentions {
                    id,
                    notes: self.store.unlinked_mentions(id, &name, &linked)?,
                });
                refresh = false;
            }
            Command::Search(q) => {
                let ids = self.store.search_note_ids(&q)?;
                events.push(Event::Search { query: q, ids });
                refresh = false;
            }
            Command::SaveNote(n) => {
                events.push(Event::NoteSaved(self.store.save_note(&n)?));
                refresh = false;
            }
            Command::DeleteNote { id, revision } => {
                self.store.delete_note(id, revision)?;
                events.push(Event::NoteDeleted(id));
                events.push(Event::Drafts(self.store.drafts()?));
                events.push(Event::Trash(self.store.trashed_notes()?));
                events.push(Event::Info(
                    "Moved to Trash. Related records are preserved.".into(),
                ));
            }
            Command::Trash => {
                events.push(Event::Trash(self.store.trashed_notes()?));
                refresh = false;
            }
            Command::RestoreNote { id, revision } => {
                self.store.restore_note(id, revision)?;
                events.push(Event::Trash(self.store.trashed_notes()?));
                events.push(Event::Drafts(self.store.drafts()?));
                events.push(Event::Info("Note restored with its related records".into()));
            }
            Command::SaveDraft(n) => {
                self.store.save_draft(&n)?;
                refresh = false;
            }
            Command::CreateFolder { name, parent } => self.store.create_folder(&name, parent)?,
            Command::CreateProject {
                name,
                parent,
                notes,
                open,
            } => {
                self.store.create_folder(&name, parent)?;
                let folder = self
                    .store
                    .folders()?
                    .into_iter()
                    .filter(|folder| {
                        folder.parent_id == parent && folder.name.eq_ignore_ascii_case(name.trim())
                    })
                    .map(|folder| folder.id)
                    .max()
                    .context("The project folder was not created")?;
                let mut opened = None;
                for (index, (title, content)) in notes.iter().enumerate() {
                    let note = self.store.save_note(&Note {
                        title: title.clone(),
                        content: content.clone(),
                        folder_id: Some(folder),
                        ..Note::default()
                    })?;
                    if index == open {
                        opened = Some(note.id);
                    }
                }
                events.push(self.refreshed()?);
                events.extend(opened.map(Event::OpenNote));
                events.push(Event::Info(format!(
                    "Created “{}” with {} notes",
                    name.trim(),
                    notes.len()
                )));
                refresh = false;
            }
            Command::UpdateFolder(folder) => self.store.update_folder(&folder)?,
            Command::ShiftFolder { id, later } => self.store.shift_folder(id, later)?,
            Command::RemoveFolder(id) => {
                events.push(Event::FolderRemoved(self.store.remove_folder(id)?));
                events.push(Event::Trash(self.store.trashed_notes()?));
                events.push(Event::Drafts(self.store.drafts()?));
            }
            Command::MoveNote {
                id,
                revision,
                folder,
            } => events.push(Event::NoteMoved(
                self.store.move_note(id, revision, folder)?,
            )),
            Command::SetNoteFlags {
                id,
                revision,
                pinned,
                important,
            } => events.push(Event::NoteMoved(
                self.store.set_note_flags(id, revision, pinned, important)?,
            )),
            Command::MarkNoteViewed(id) => {
                events.push(Event::NoteViewed {
                    id,
                    at: self.store.mark_note_viewed(id)?,
                });
                refresh = false;
            }
            Command::LoadAnnotations(id) => {
                events.push(Event::Annotations {
                    id,
                    layer: self.store.annotations(id)?,
                });
                refresh = false;
            }
            Command::SaveAnnotations { id, base, layer } => {
                events.push(Event::AnnotationsSaved {
                    id,
                    version: self.store.save_annotations(id, base.as_deref(), layer)?,
                });
                refresh = false;
            }
            Command::SaveGlossaryTerm(term) => self.store.save_glossary_term(&term)?,
            Command::RemoveGlossaryTerm(id) => self.store.remove_glossary_term(&id)?,
            Command::CreateGlossaryCard(id) => {
                self.store.create_glossary_card(&id)?;
                events.push(Event::Info("Glossary recall card added".into()));
            }
            Command::SaveTask(t) => self.store.save_task(&t)?,
            Command::EditTask(t) => self.store.edit_task(&t)?,
            Command::SetTaskCompleted { id, completed } => {
                self.store.set_task_completed(id, completed)?
            }
            Command::DeleteTask(id) => self.store.delete_task(id)?,
            Command::SaveTaskCategory(category) => self.store.save_task_category(&category)?,
            Command::DeleteTaskCategory(id) => self.store.delete_task_category(&id)?,
            Command::CreateCard {
                question,
                answer,
                note_id,
            } => self.store.create_card(&question, &answer, note_id)?,
            Command::ReviewCard {
                id,
                revision,
                grade,
            } => self.store.review_card(&id, revision, grade)?,
            Command::OpenDrawing(id) => {
                let drawing = self.store.drawing(id)?;
                let legacy = drawing.data.trim_start().starts_with('[');
                let board = Board::parse(&drawing.data)?;
                events.push(Event::DrawingOpened {
                    summary: DrawingSummary {
                        id,
                        title: drawing.title,
                    },
                    board,
                    legacy,
                });
                refresh = false;
            }
            Command::SaveDrawing { id, title, board } => {
                board.validate()?;
                let drawing = Drawing {
                    id,
                    title,
                    data: serde_json::to_string(&board)?,
                };
                let id = self.store.save_drawing(&drawing)?;
                events.push(Event::DrawingSaved(DrawingSummary {
                    id,
                    title: drawing.title,
                }));
                refresh = false;
            }
            Command::SaveSession { seconds, workspace } => {
                self.store
                    .save_project_session(seconds, workspace.as_deref())?;
                events.push(Event::SessionSaved);
                events.push(Event::Info("Focus session saved".into()));
            }
            Command::SaveNoteSession {
                seconds,
                workspace,
                note,
            } => {
                self.store.save_focus_session(
                    seconds,
                    workspace.as_deref(),
                    Some((note.0, &note.1)),
                )?;
                events.push(Event::SessionSaved);
            }
            Command::Backup(path) => {
                self.store.backup(&path)?;
                events.push(Event::Info(format!("Verified backup: {}", path.display())));
                refresh = false;
            }
            Command::ExportBundle { ids, path } => {
                let bundle = self.store.bundle(&ids)?;
                write_new_file(&path, &serde_json::to_vec_pretty(&bundle)?)?;
                events.push(Event::Info(format!(
                    "Shared {} notes to {}. External URLs are references, not bundled files.",
                    ids.len(),
                    path.display()
                )));
                refresh = false;
            }
            Command::ImportBundle(path) => {
                ensure!(
                    std::fs::metadata(&path)?.len() <= 32 * 1024 * 1024,
                    "Share bundle exceeds 32 MiB"
                );
                let value: ShareBundle = serde_json::from_slice(&std::fs::read(path)?)?;
                let ids = self.store.import_bundle(&value)?;
                events.push(Event::Info(format!(
                    "Imported {} notes; existing notes were not overwritten",
                    ids.len()
                )));
            }
            Command::ImportMarkdown(paths) => {
                let ids = self.store.import_markdown(&paths)?;
                events.push(Event::Info(format!(
                    "Imported {} Markdown notes",
                    ids.len()
                )));
            }
            Command::ExportMarkdown { ids, path } => {
                self.store.export_markdown(&ids, &path)?;
                events.push(Event::Info(format!(
                    "Markdown and annotation sidecars exported to {}",
                    path.display()
                )));
                refresh = false;
            }
            Command::Versions(id) => {
                events.push(Event::Versions {
                    id,
                    notes: self.store.versions(id)?,
                });
                refresh = false;
            }
            Command::SetSetting { key, value } => {
                self.store.set_setting(&key, &value)?;
                // Interface settings show their effect at once and change with every click.
                if !key.starts_with("ui.") {
                    events.push(Event::Info("Settings saved".into()));
                }
                refresh = false;
            }
            Command::GetSetting(key) => {
                let value = self.store.setting(&key)?;
                events.push(Event::Setting { key, value });
                refresh = false;
            }
            Command::LoadCalendarSettings => {
                events.push(Event::CalendarSettingsLoaded(
                    self.store.calendar_settings()?,
                ));
                refresh = false;
            }
            Command::SaveCalendarSettings(settings) => {
                self.store.save_calendar_settings(&settings)?;
                events.push(Event::CalendarSettingsSaved);
                refresh = false;
            }
            Command::Changes => {
                events.push(Event::Changes(self.store.changes()?));
                refresh = false;
            }
            Command::SetNotesFolder(folder) => {
                self.store.set_notes_folder(folder.as_deref())?;
                self.folder = folder.is_some();
                self.folder_problem = None;
                self.store.take_folder_changes();
                if self.folder {
                    events.extend(self.sync_folder());
                }
                events.push(self.folder_state()?);
                refresh = false;
            }
            Command::SyncFolder => {
                events.extend(self.sync_folder());
                events.push(self.folder_state()?);
                refresh = false;
            }
            Command::Usage => {
                events.push(Event::Usage(self.store.usage()?));
                refresh = false;
            }
            Command::Compact => {
                let before = self.store.usage()?.file;
                let removed = self.store.compact()?;
                let usage = self.store.usage()?;
                events.push(Event::Info(format!(
                    "Removed {removed} old versions and freed {:.1} MB",
                    before.saturating_sub(usage.file) as f64 / 1e6
                )));
                events.push(Event::Usage(usage));
                refresh = false;
            }
        }
        if refresh {
            events.push(self.refreshed()?);
        }
        Ok(events)
    }
    fn folder_state(&self) -> Result<Event> {
        Ok(Event::NotesFolder {
            path: self.store.notes_folder()?,
            problem: self.folder_problem.clone(),
        })
    }
    /// Brings the notes folder in line and says what came of it.
    fn sync_folder(&mut self) -> Vec<Event> {
        let result = self.store.sync_folder();
        let problem = result.as_ref().err().map(|error| format!("{error:#}"));
        let mut events = Vec::new();
        if problem != self.folder_problem {
            self.folder_problem = problem.clone();
            events.extend(problem.map(Event::Error));
            events.extend(self.folder_state());
        }
        let report = result.ok().flatten().unwrap_or_default();
        let FolderReport { notes, trashed, .. } = &report;
        if *notes > 0 || *trashed > 0 || !report.conflicts.is_empty() {
            events.extend(self.refreshed());
            events.extend(self.store.trashed_notes().map(Event::Trash));
        }
        events.extend(report.summary().map(Event::Info));
        // Its own writes are no news to the folder.
        self.store.take_folder_changes();
        events
    }
    fn refreshed(&mut self) -> Result<Event> {
        Ok(match self.store.refresh()? {
            Refresh::All(workspace) => Event::Workspace(workspace),
            Refresh::Changed {
                rest,
                notes,
                removed,
            } => Event::WorkspaceChanged {
                rest,
                notes,
                removed,
            },
        })
    }
}
pub struct Worker {
    pub commands: Sender<Command>,
    pub events: Receiver<Event>,
}
impl Worker {
    pub fn spawn(path: PathBuf, wake: impl Fn() + Send + 'static) -> Self {
        let (commands, rx) = mpsc::channel::<Command>();
        let (tx, events) = mpsc::channel();
        thread::spawn(move || {
            let mut service = match Service::open(&path) {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(Event::Error(format!("Could not open workspace: {e:#}")));
                    wake();
                    return;
                }
            };
            let startup = (|| -> Result<()> {
                tx.send(service.refreshed()?).context("UI closed")?;
                tx.send(Event::Drafts(service.store.drafts()?))
                    .context("UI closed")?;
                tx.send(service.folder_state()?).context("UI closed")?;
                tx.send(Event::Ready).context("UI closed")?;
                Ok(())
            })();
            if let Err(e) = startup {
                let _ = tx.send(Event::Error(e.to_string()));
            }
            wake();
            let mut looked = Instant::now()
                .checked_sub(FOLDER_PAUSE)
                .unwrap_or_else(Instant::now);
            loop {
                let next = if service.folder {
                    // Waiting commands go first; the folder can wait for a quiet moment.
                    rx.recv_timeout(FOLDER_PAUSE.saturating_sub(looked.elapsed()))
                } else {
                    rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                let command = match next {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Disconnected) => {
                        if service.folder && service.store.take_folder_changes() {
                            service.sync_folder();
                        }
                        return;
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        let events = service.sync_folder();
                        looked = Instant::now();
                        if !events.is_empty() {
                            for event in events {
                                if tx.send(event).is_err() {
                                    return;
                                }
                            }
                            wake();
                        }
                        continue;
                    }
                };
                let operation = command.operation();
                match service.execute(command) {
                    Ok(events) => {
                        for event in events {
                            if tx.send(event).is_err() {
                                return;
                            }
                        }
                    }
                    Err(e) => {
                        if tx
                            .send(Event::CommandFailed {
                                operation,
                                message: format!("{e:#}"),
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                }
                wake();
            }
        });
        Self { commands, events }
    }
}
