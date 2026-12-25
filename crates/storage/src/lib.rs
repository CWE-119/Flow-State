//! SQLite boundary. All mutations are transactional and independent of the UI.
mod annotations;
mod citations;
mod continuity;
mod device_settings;
mod folders;
mod glossary;
mod learning;
mod mirror;
mod recovery;
mod study_review;
mod tasks;
mod transfer;
mod upkeep;
mod vault;
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Duration, NaiveDate, Utc};
pub use continuity::{MAX_ENCRYPTED_BYTES, Snapshot};
pub use device_settings::CalendarSettings;
use flowstate_domain::*;
pub use mirror::FolderReport;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::Duration as StdDuration,
};
pub use transfer::{MigrationReport, migrate_copy, write_new_file};
pub use upkeep::{Refresh, Usage};
use uuid::Uuid;

pub struct Store {
    pub(crate) db: Connection,
    pub path: PathBuf,
    touched: upkeep::Touched,
}
fn note(row: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        id: row.get(0)?,
        title: row.get(1)?,
        content: row.get(2)?,
        folder_id: row.get(3)?,
        revision: row.get(4)?,
        pinned: row.get(5)?,
        tags: normalize_tags(&row.get::<_, String>(6)?),
        updated_at: row.get(7)?,
        important: row.get(8)?,
        last_viewed_at: row.get(9)?,
        stage: KnowledgeStage::from_str_lossy(&row.get::<_, String>(10)?),
    })
}
const NOTE_COLUMNS: &str = "id, title, COALESCE(content,''), folderId, COALESCE(revision,1), COALESCE(pinned,0), COALESCE(tags,''), COALESCE(updatedAt,''), COALESCE(important,0), COALESCE(lastViewedAt,''), COALESCE(knowledgeStage,'captured')";
const CARD_COLUMNS: &str = "id, question, answer, noteId, dueAt, interval, ease, repetitions, revision, workspaceId, glossaryId";
fn card(r: &rusqlite::Row<'_>) -> rusqlite::Result<Card> {
    Ok(Card {
        id: r.get(0)?,
        question: r.get(1)?,
        answer: r.get(2)?,
        note_id: r.get(3)?,
        due_at: r.get(4)?,
        interval: r.get(5)?,
        ease: r.get(6)?,
        repetitions: r.get(7)?,
        revision: r.get(8)?,
        workspace_id: r.get(9)?,
        glossary_id: r.get(10)?,
    })
}
fn record(tx: &Transaction<'_>, entity: &str, id: impl ToString, action: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO native_changes(entity, entity_id, action, at) VALUES(?1,?2,?3,?4)",
        params![entity, id.to_string(), action, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}
fn note_search_terms(query: &str) -> String {
    let terms = query
        .split_whitespace()
        .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ");
    if terms.is_empty() {
        "\"\"".to_string()
    } else {
        terms
    }
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_inner(path, false)
    }
    pub(crate) fn open_inner(path: &Path, importing: bool) -> Result<Self> {
        if path.is_file() && std::fs::metadata(path)?.len() > 0 && !importing {
            let existing =
                Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            existing.busy_timeout(StdDuration::from_secs(5))?;
            let native: bool = existing.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='native_settings')", [], |r|r.get(0))?;
            ensure!(
                native,
                "This is not a native workspace. Use Migrate / restore to create a separate native copy first."
            );
            let version: Option<String> = existing
                .query_row(
                    "SELECT value FROM native_settings WHERE key='schema_version'",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            ensure!(
                matches!(version.as_deref(), Some("1" | "2")),
                "Unsupported native schema version; use a compatible app version"
            );
        }
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let mut db = Connection::open(path)?;
        db.busy_timeout(StdDuration::from_secs(5))?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA temp_store=MEMORY; PRAGMA cache_size=-16000;",
        )?;
        // Take the write lock up front: a deferred transaction that reads first fails at
        // once with "database is locked" if another connection writes before it does.
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("legacy.sql"))?;
        for (table, definition) in [
            ("folders", "position INTEGER"),
            ("folders", "color TEXT"),
            ("folders", "parentId INTEGER"),
            ("notes", "revision INTEGER DEFAULT 1"),
            ("notes", "pinned INTEGER DEFAULT 0"),
            ("notes", "important INTEGER DEFAULT 0"),
            ("notes", "knowledgeStage TEXT DEFAULT 'captured'"),
            ("notes", "tags TEXT"),
            ("notes", "lastViewedAt TEXT"),
            ("todos", "dueDate TEXT"),
            ("todos", "repeatType TEXT DEFAULT 'none'"),
            ("todos", "repeatInterval INTEGER"),
            ("todos", "repeatDays TEXT"),
            ("todos", "repeatLimit INTEGER"),
            ("todos", "repeatCount INTEGER"),
            ("todos", "repeatEndDate TEXT"),
            ("todos", "categoryId TEXT"),
        ] {
            let column = definition.split_whitespace().next().unwrap();
            let exists = tx
                .prepare(&format!("PRAGMA table_info({table})"))?
                .query_map([], |r| r.get::<_, String>(1))?
                .collect::<rusqlite::Result<Vec<_>>>()?
                .iter()
                .any(|n| n == column);
            if !exists {
                tx.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {definition}"))?;
            }
        }
        if !importing {
            tasks::initialize(&tx)?;
        }
        tx.execute_batch("CREATE TABLE IF NOT EXISTS native_settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS native_changes(sequence INTEGER PRIMARY KEY AUTOINCREMENT, entity TEXT NOT NULL, entity_id TEXT NOT NULL, action TEXT NOT NULL, at TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS native_provider_items(scope TEXT NOT NULL, deadline_id TEXT NOT NULL REFERENCES deadlines(id) ON DELETE CASCADE, PRIMARY KEY(scope,deadline_id));
            CREATE TABLE IF NOT EXISTS native_trash(note_id INTEGER PRIMARY KEY REFERENCES notes(id) ON DELETE CASCADE, deleted_at TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS native_drafts(note_id INTEGER PRIMARY KEY, data TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS native_study_sources(step_id TEXT PRIMARY KEY REFERENCES study_steps(id) ON DELETE CASCADE, deadline_id TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS native_reading_citations(reading_id TEXT PRIMARY KEY REFERENCES readings(id) ON DELETE CASCADE, data TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS idx_readings_workspace ON readings(workspaceId);
            CREATE INDEX IF NOT EXISTS idx_note_versions_note ON note_versions(noteId, id);
            CREATE VIRTUAL TABLE IF NOT EXISTS native_notes_fts USING fts5(title, content, tags, content='notes', content_rowid='id');
            CREATE TRIGGER IF NOT EXISTS native_notes_ai AFTER INSERT ON notes BEGIN INSERT INTO native_notes_fts(rowid,title,content,tags) VALUES(new.id,new.title,new.content,new.tags); END;
            CREATE TRIGGER IF NOT EXISTS native_notes_ad AFTER DELETE ON notes BEGIN INSERT INTO native_notes_fts(native_notes_fts,rowid,title,content,tags) VALUES('delete',old.id,old.title,old.content,old.tags); END;
            DROP TRIGGER IF EXISTS native_notes_au;
            CREATE TRIGGER IF NOT EXISTS native_notes_text AFTER UPDATE OF title,content,tags ON notes
              WHEN old.title IS NOT new.title OR old.content IS NOT new.content OR old.tags IS NOT new.tags BEGIN
              INSERT INTO native_notes_fts(native_notes_fts,rowid,title,content,tags) VALUES('delete',old.id,old.title,old.content,old.tags);
              INSERT INTO native_notes_fts(rowid,title,content,tags) VALUES(new.id,new.title,new.content,new.tags); END;")?;
        Self::initialize_mirror(&tx)?;
        let indexed: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM native_settings WHERE key='fts_ready')",
            [],
            |r| r.get(0),
        )?;
        if !indexed {
            tx.execute(
                "INSERT INTO native_notes_fts(native_notes_fts) VALUES('rebuild')",
                [],
            )?;
            tx.execute("INSERT INTO native_settings VALUES('fts_ready','true')", [])?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO native_settings VALUES('schema_version','2')",
            [],
        )?;
        tx.commit()?;
        let touched = upkeep::Touched::watch(&mut db)?;
        Ok(Self {
            db,
            path: path.to_owned(),
            touched,
        })
    }
    pub fn note(&self, id: i64) -> Result<Note> {
        Ok(self.db.query_row(
            &format!("SELECT {NOTE_COLUMNS} FROM notes WHERE id=?1 AND id NOT IN (SELECT note_id FROM native_trash)"),
            [id],
            note,
        )?)
    }
    pub fn notes(&self, query: &str) -> Result<Vec<Note>> {
        let mut stmt = self.db.prepare(&format!("SELECT {NOTE_COLUMNS} FROM notes WHERE id NOT IN (SELECT note_id FROM native_trash) AND (?1='' OR id IN (SELECT rowid FROM native_notes_fts WHERE native_notes_fts MATCH ?2)) ORDER BY pinned DESC, updatedAt DESC, id DESC"))?;
        let terms = note_search_terms(query);
        Ok(stmt
            .query_map(params![query.trim(), terms], note)?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn search_note_ids(&self, query: &str) -> Result<Vec<i64>> {
        let mut stmt = self.db.prepare("SELECT id FROM notes WHERE id NOT IN (SELECT note_id FROM native_trash) AND (?1='' OR id IN (SELECT rowid FROM native_notes_fts WHERE native_notes_fts MATCH ?2))")?;
        Ok(stmt
            .query_map(params![query.trim(), note_search_terms(query)], |row| {
                row.get(0)
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn backlinks(&self, id: i64, title: &str, path: &str) -> Result<Vec<(i64, String)>> {
        let mut stmt = self.db.prepare("SELECT id,title,content FROM notes WHERE id<>?1 AND id NOT IN (SELECT note_id FROM native_trash) AND instr(content,'[[')>0 ORDER BY title")?;
        let mut rows = stmt.query([id])?;
        let mut links = Vec::new();
        while let Some(row) = rows.next()? {
            let content: String = row.get(2)?;
            if study::wiki_targets(&content).iter().any(|target| {
                target.eq_ignore_ascii_case(title) || target.eq_ignore_ascii_case(path)
            }) {
                links.push((row.get(0)?, row.get(1)?));
            }
        }
        Ok(links)
    }

    pub fn unlinked_mentions(
        &self,
        id: i64,
        title: &str,
        linked: &[(i64, String)],
    ) -> Result<Vec<(i64, String)>> {
        let linked: std::collections::HashSet<_> = linked.iter().map(|(id, _)| *id).collect();
        let mut stmt = self.db.prepare(
            "SELECT id,title,COALESCE(content,'') FROM notes WHERE id<>?1 AND id NOT IN (SELECT note_id FROM native_trash) ORDER BY updatedAt DESC",
        )?;
        let mut rows = stmt.query([id])?;
        let mut mentions = Vec::new();
        while let Some(row) = rows.next()? {
            let candidate: i64 = row.get(0)?;
            if !linked.contains(&candidate)
                && study::mentions_title(&row.get::<_, String>(2)?, title)
            {
                mentions.push((candidate, row.get(1)?));
                if mentions.len() == 100 {
                    break;
                }
            }
        }
        Ok(mentions)
    }
    pub fn save_note(&mut self, value: &Note) -> Result<Note> {
        self.save_note_keeping(value, false)
    }
    /// Saves a note. The text it replaces goes to the note's history when it starts a burst of
    /// edits or a large part of it is about to disappear, and always with `keep`.
    pub(crate) fn save_note_keeping(&mut self, value: &Note, keep: bool) -> Result<Note> {
        value.validate()?;
        let tx = self.db.transaction()?;
        if let Some(folder) = value.folder_id {
            ensure!(
                tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM folders WHERE id=?1)",
                    [folder],
                    |r| r.get::<_, bool>(0)
                )?,
                "Folder does not exist"
            );
        }
        let now = Utc::now().to_rfc3339();
        let id = if value.id == 0 {
            tx.execute(
                "INSERT INTO notes(title,content,folderId,pinned,tags,revision,updatedAt,important,knowledgeStage) VALUES(?1,?2,?3,?4,?5,1,?6,?7,?8)",
                params![
                    value.title,
                    value.content,
                    value.folder_id,
                    value.pinned,
                    value.tags,
                    now,
                    value.important,
                    value.stage.as_str()
                ],
            )?;
            tx.last_insert_rowid()
        } else {
            let current: i64 =
                tx.query_row("SELECT revision FROM notes WHERE id=?1 AND id NOT IN (SELECT note_id FROM native_trash)", [value.id], |r| {
                    r.get(0)
                })?;
            ensure!(
                current == value.revision,
                "This note changed elsewhere. Reload or save your draft as a new note."
            );
            tx.execute(
                upkeep::KEEP_VERSION,
                params![value.id, value.title, value.content, keep],
            )?;
            tx.execute(
                "UPDATE notes SET title=?1,content=?2,folderId=?3,pinned=?4,tags=?5,revision=revision+1,updatedAt=?6,important=?7,knowledgeStage=?8 WHERE id=?9",
                params![
                    value.title,
                    value.content,
                    value.folder_id,
                    value.pinned,
                    value.tags,
                    now,
                    value.important,
                    value.stage.as_str(),
                    value.id
                ],
            )?;
            value.id
        };
        tx.execute("DELETE FROM native_drafts WHERE note_id=?1", [value.id])?;
        record(&tx, "note", id, "save")?;
        tx.commit()?;
        self.note(id)
    }
    pub fn versions(&self, id: i64) -> Result<Vec<Note>> {
        let mut stmt = self.db.prepare("SELECT noteId,title,COALESCE(content,''),folderId,COALESCE(revision,1),0,'',COALESCE(savedAt,''),0,'','captured' FROM note_versions WHERE noteId=?1 ORDER BY id DESC LIMIT 100")?;
        Ok(stmt
            .query_map([id], note)?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn save_draft(&self, value: &Note) -> Result<()> {
        ensure!(value.content.len() <= MAX_TEXT, "Draft too large");
        if value.id != 0 {
            self.note(value.id)?;
        }
        self.db.execute(
            "INSERT OR REPLACE INTO native_drafts VALUES(?1,?2)",
            params![value.id, serde_json::to_string(value)?],
        )?;
        Ok(())
    }
    pub fn drafts(&self) -> Result<Vec<Note>> {
        let mut stmt = self.db.prepare("SELECT data FROM native_drafts WHERE note_id NOT IN (SELECT note_id FROM native_trash)")?;
        stmt.query_map([], |r| r.get::<_, String>(0))?
            .map(|v| Ok(serde_json::from_str(&v?)?))
            .collect()
    }
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row(
                "SELECT value FROM native_settings WHERE key=?1",
                [key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        ensure!(value.len() <= MAX_TEXT, "Setting too large");
        self.db.execute(
            "INSERT OR REPLACE INTO native_settings VALUES(?1,?2)",
            params![key, value],
        )?;
        Ok(())
    }
    pub fn create_card(
        &mut self,
        question: &str,
        answer: &str,
        note_id: Option<i64>,
    ) -> Result<()> {
        self.save_card(&Card {
            question: question.into(),
            answer: answer.into(),
            note_id,
            ..Default::default()
        })
    }
    pub fn save_card(&mut self, card: &Card) -> Result<()> {
        ensure!(
            !card.question.trim().is_empty() && card.question.len() <= 2000,
            "Question needs 1–2000 bytes"
        );
        ensure!(
            !card.answer.trim().is_empty() && card.answer.len() <= 12000,
            "Answer needs 1–12000 bytes"
        );
        let tx = self.db.transaction()?;
        let id = if card.id.is_empty() {
            let id = Uuid::new_v4().to_string();
            tx.execute("INSERT INTO flashcards(id,question,answer,noteId,workspaceId,glossaryId,dueAt,createdAt) VALUES(?1,?2,?3,?4,?5,?6,?7,?7)",params![id,card.question,card.answer,card.note_id,card.workspace_id,card.glossary_id,Utc::now().to_rfc3339()])?;
            id
        } else {
            ensure!(tx.execute("UPDATE flashcards SET question=?1,answer=?2,noteId=?3,workspaceId=?4,glossaryId=?5,revision=revision+1 WHERE id=?6 AND revision=?7",params![card.question,card.answer,card.note_id,card.workspace_id,card.glossary_id,card.id,card.revision])? == 1, "Card changed; reopen it before editing");
            card.id.clone()
        };
        record(&tx, "card", id, "save")?;
        tx.commit()?;
        Ok(())
    }
    pub fn review_card(&mut self, id: &str, revision: i64, grade: Grade) -> Result<()> {
        let tx = self.db.transaction()?;
        let card = tx
            .query_row(
                &format!("SELECT {CARD_COLUMNS} FROM flashcards WHERE id=?1"),
                [id],
                card,
            )
            .optional()?
            .context("Card not found")?;
        ensure!(
            card.revision == revision,
            "Card changed; reload the review queue"
        );
        let now = Utc::now();
        ensure!(
            DateTime::parse_from_rfc3339(&card.due_at)? <= now,
            "Card is not due yet"
        );
        let next = review(&card, grade, now);
        ensure!(tx.execute("UPDATE flashcards SET dueAt=?1,interval=?2,ease=?3,repetitions=?4,revision=?5 WHERE id=?6 AND revision=?7",params![next.due_at,next.interval,next.ease,next.repetitions,next.revision,id,revision])? == 1,"Card changed during review");
        tx.execute(
            "INSERT INTO card_reviews(id,cardId,grade,reviewedAt) VALUES(?1,?2,?3,?4)",
            params![
                Uuid::new_v4().to_string(),
                id,
                format!("{grade:?}").to_lowercase(),
                now.to_rfc3339()
            ],
        )?;
        record(&tx, "card", id, "review")?;
        tx.commit()?;
        Ok(())
    }
    pub fn drawing(&self, id: i64) -> Result<Drawing> {
        Ok(self.db.query_row(
            "SELECT id,title,data FROM drawings WHERE id=?1",
            [id],
            |r| {
                Ok(Drawing {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    data: r.get(2)?,
                })
            },
        )?)
    }
    pub fn save_drawing(&mut self, drawing: &Drawing) -> Result<i64> {
        validate_title(&drawing.title)?;
        ensure!(
            drawing.data.len() <= flowstate_domain::canvas::MAX_BOARD_BYTES,
            "Drawing too large"
        );
        let _: Value = serde_json::from_str(&drawing.data)?;
        let tx = self.db.transaction()?;
        let id = if drawing.id == 0 {
            tx.execute(
                "INSERT INTO drawings(title,data) VALUES(?1,?2)",
                params![drawing.title, drawing.data],
            )?;
            tx.last_insert_rowid()
        } else {
            ensure!(
                tx.execute(
                    "UPDATE drawings SET title=?1,data=?2,updatedAt=?3 WHERE id=?4",
                    params![
                        drawing.title,
                        drawing.data,
                        Utc::now().to_rfc3339(),
                        drawing.id
                    ]
                )? == 1,
                "Drawing no longer exists"
            );
            drawing.id
        };
        record(&tx, "drawing", id, "save")?;
        tx.commit()?;
        Ok(id)
    }
    pub fn save_session(&mut self, seconds: i64) -> Result<()> {
        self.save_project_session(seconds, None)
    }
    pub fn save_project_session(&mut self, seconds: i64, workspace: Option<&str>) -> Result<()> {
        self.save_focus_session(seconds, workspace, None)
    }

    pub fn save_focus_session(
        &mut self,
        seconds: i64,
        workspace: Option<&str>,
        note: Option<(i64, &str)>,
    ) -> Result<()> {
        ensure!(
            (1..=86400).contains(&seconds),
            "Session duration must be between one second and one day"
        );
        let now = Utc::now();
        let tx = self.db.transaction()?;
        let data = match note {
            Some((id, title)) => serde_json::json!({ "details": format!("Focus session: {title}"), "metadata": { "noteId": id } }).to_string(),
            None => "Native focus session".into(),
        };
        tx.execute("INSERT INTO history(action,data,date,duration,startTime,endTime) VALUES('focus_session',?1,?2,?3,?4,?5)",params![data,chrono::Local::now().format("%Y-%m-%d").to_string(),(seconds + 30) / 60,(now-Duration::seconds(seconds)).to_rfc3339(),now.to_rfc3339()])?;
        let id = tx.last_insert_rowid();
        if let Some(workspace) = workspace {
            tx.execute(
                "INSERT INTO workspace_sessions(workspaceId,historyId) VALUES(?1,?2)",
                params![workspace, id],
            )?;
        }
        record(&tx, "session", id, "save")?;
        tx.commit()?;
        Ok(())
    }
    pub fn workspace(&self) -> Result<Workspace> {
        Ok(Workspace {
            notes: self.notes("")?,
            ..self.workspace_without_notes()?
        })
    }
    pub(crate) fn workspace_without_notes(&self) -> Result<Workspace> {
        let cards = self
            .db
            .prepare(&format!(
                "SELECT {CARD_COLUMNS} FROM flashcards ORDER BY dueAt"
            ))?
            .query_map([], card)?
            .collect::<rusqlite::Result<_>>()?;
        let drawings = self
            .db
            .prepare("SELECT id,title FROM drawings ORDER BY updatedAt DESC, id DESC")?
            .query_map([], |r| {
                Ok(DrawingSummary {
                    id: r.get(0)?,
                    title: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let (focus_minutes, sessions) = self.db.query_row(
            "SELECT COALESCE(SUM(duration),0),COUNT(*) FROM history WHERE action IN ('focus_session','note_session')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let reminders = self.reminders()?;
        let deadlines = self.deadlines()?;
        let activity = self.activity()?;
        let (projects, study_steps, readings) = self.learning()?;
        Ok(Workspace {
            notes: Vec::new(),
            folders: self.folders()?,
            glossary: self.glossary()?,
            tasks: self.task_list()?,
            task_categories: self.task_categories()?,
            cards,
            drawings,
            focus_minutes,
            sessions,
            reminders,
            deadlines,
            activity,
            projects,
            study_steps,
            study_availability: learning::study_availability(&self.db)?,
            readings,
            project_minutes: self.db.prepare("SELECT ws.workspaceId, COALESCE(SUM(h.duration),0) FROM workspace_sessions ws JOIN history h ON h.id=ws.historyId WHERE h.action IN ('focus_session','note_session') GROUP BY ws.workspaceId")?
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
                .collect::<rusqlite::Result<_>>()?,
        })
    }
    pub fn changes(&self) -> Result<Vec<Change>> {
        Ok(self.db.prepare("SELECT sequence,entity,entity_id,action,at FROM native_changes ORDER BY sequence DESC LIMIT 200")?.query_map([],|r|Ok(Change{sequence:r.get(0)?,entity:r.get(1)?,entity_id:r.get(2)?,action:r.get(3)?,at:r.get(4)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn check(&self) -> Result<()> {
        let check: String = self
            .db
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        ensure!(check == "ok", "Database integrity check failed: {check}");
        if self
            .db
            .prepare("PRAGMA foreign_key_check")?
            .query([])?
            .next()?
            .is_some()
        {
            bail!("Database has foreign-key violations");
        }
        Ok(())
    }
}
