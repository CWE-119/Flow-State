//! SQLite boundary. All mutations are transactional and independent of the UI.
mod learning;
mod recovery;
mod transfer;
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use focusflow_domain::*;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::Duration as StdDuration,
};
pub use transfer::{MigrationReport, migrate_copy, write_new_file};
use uuid::Uuid;

pub struct Store {
    pub(crate) db: Connection,
    pub path: PathBuf,
}
fn note(row: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        id: row.get(0)?,
        title: row.get(1)?,
        content: row.get(2)?,
        folder_id: row.get(3)?,
        revision: row.get(4)?,
        pinned: row.get(5)?,
        tags: row.get(6)?,
        updated_at: row.get(7)?,
    })
}
const NOTE_COLUMNS: &str = "id, title, COALESCE(content,''), folderId, COALESCE(revision,1), COALESCE(pinned,0), COALESCE(tags,''), COALESCE(updatedAt,'')";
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
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
        )?;
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("legacy.sql"))?;
        for (table, definition) in [
            ("folders", "position INTEGER"),
            ("folders", "parentId INTEGER"),
            ("notes", "revision INTEGER DEFAULT 1"),
            ("notes", "pinned INTEGER DEFAULT 0"),
            ("notes", "important INTEGER DEFAULT 0"),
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
        tx.execute_batch("CREATE TABLE IF NOT EXISTS native_settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS native_changes(sequence INTEGER PRIMARY KEY AUTOINCREMENT, entity TEXT NOT NULL, entity_id TEXT NOT NULL, action TEXT NOT NULL, at TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS native_provider_items(scope TEXT NOT NULL, deadline_id TEXT NOT NULL REFERENCES deadlines(id) ON DELETE CASCADE, PRIMARY KEY(scope,deadline_id));
            CREATE TABLE IF NOT EXISTS native_trash(note_id INTEGER PRIMARY KEY REFERENCES notes(id) ON DELETE CASCADE, deleted_at TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS native_drafts(note_id INTEGER PRIMARY KEY, data TEXT NOT NULL);
            CREATE VIRTUAL TABLE IF NOT EXISTS native_notes_fts USING fts5(title, content, tags, content='notes', content_rowid='id');
            CREATE TRIGGER IF NOT EXISTS native_notes_ai AFTER INSERT ON notes BEGIN INSERT INTO native_notes_fts(rowid,title,content,tags) VALUES(new.id,new.title,new.content,new.tags); END;
            CREATE TRIGGER IF NOT EXISTS native_notes_ad AFTER DELETE ON notes BEGIN INSERT INTO native_notes_fts(native_notes_fts,rowid,title,content,tags) VALUES('delete',old.id,old.title,old.content,old.tags); END;
            CREATE TRIGGER IF NOT EXISTS native_notes_au AFTER UPDATE ON notes BEGIN
              INSERT INTO native_notes_fts(native_notes_fts,rowid,title,content,tags) VALUES('delete',old.id,old.title,old.content,old.tags);
              INSERT INTO native_notes_fts(rowid,title,content,tags) VALUES(new.id,new.title,new.content,new.tags); END;")?;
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
        Ok(Self {
            db,
            path: path.to_owned(),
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
    pub fn save_note(&mut self, value: &Note) -> Result<Note> {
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
            tx.execute("INSERT INTO notes(title,content,folderId,pinned,tags,revision,updatedAt) VALUES(?1,?2,?3,?4,?5,1,?6)",params![value.title,value.content,value.folder_id,value.pinned,value.tags,now])?;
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
            tx.execute("INSERT INTO note_versions(noteId,title,content,folderId,revision) SELECT id,title,content,folderId,revision FROM notes WHERE id=?1", [value.id])?;
            tx.execute("UPDATE notes SET title=?1,content=?2,folderId=?3,pinned=?4,tags=?5,revision=revision+1,updatedAt=?6 WHERE id=?7",params![value.title,value.content,value.folder_id,value.pinned,value.tags,now,value.id])?;
            value.id
        };
        tx.execute("DELETE FROM native_drafts WHERE note_id=?1", [value.id])?;
        record(&tx, "note", id, "save")?;
        tx.commit()?;
        self.note(id)
    }
    pub fn versions(&self, id: i64) -> Result<Vec<Note>> {
        let mut stmt = self.db.prepare("SELECT noteId,title,COALESCE(content,''),folderId,COALESCE(revision,1),0,'',savedAt FROM note_versions WHERE noteId=?1 ORDER BY id DESC LIMIT 100")?;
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
    pub fn create_folder(&mut self, name: &str, parent: Option<i64>) -> Result<()> {
        let name = name.trim();
        validate_title(name)?;
        let tx = self.db.transaction()?;
        if let Some(parent) = parent {
            ensure!(
                tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM folders WHERE id=?1)",
                    [parent],
                    |row| row.get::<_, bool>(0)
                )?,
                "Parent folder no longer exists"
            );
        }
        tx.execute(
            "INSERT INTO folders(name,parentId) VALUES(?1,?2)",
            params![name, parent],
        )?;
        record(&tx, "folder", tx.last_insert_rowid(), "create")?;
        tx.commit()?;
        Ok(())
    }
    pub fn save_task(&mut self, task: &Task) -> Result<()> {
        validate_title(&task.title)?;
        ensure!(
            ["low", "medium", "high"].contains(&task.priority.as_str()),
            "Invalid priority"
        );
        ensure!(
            ["none", "daily", "weekly", "monthly"].contains(&task.repeat_type.as_str()),
            "Invalid recurrence"
        );
        if !task.due_date.is_empty() {
            NaiveDate::parse_from_str(&task.due_date, "%Y-%m-%d")
                .context("Use YYYY-MM-DD for the due date")?;
        }
        let tx = self.db.transaction()?;
        let id = if task.id == 0 {
            tx.execute("INSERT INTO todos(title,completed,priority,dueDate,repeatType) VALUES(?1,?2,?3,?4,?5)",params![task.title,task.completed,task.priority,task.due_date,task.repeat_type])?;
            tx.last_insert_rowid()
        } else {
            let was_complete: bool =
                tx.query_row("SELECT completed FROM todos WHERE id=?1", [task.id], |r| {
                    r.get(0)
                })?;
            tx.execute("UPDATE todos SET title=?1,completed=?2,priority=?3,dueDate=?4,repeatType=?5,updatedAt=?6 WHERE id=?7",params![task.title,task.completed,task.priority,task.due_date,task.repeat_type,Utc::now().to_rfc3339(),task.id])?;
            if task.completed && !was_complete && task.repeat_type != "none" {
                ensure!(!task.due_date.is_empty(), "Recurring tasks need a due date");
                let date = NaiveDate::parse_from_str(&task.due_date, "%Y-%m-%d")?;
                let next = match task.repeat_type.as_str() {
                    "daily" => date.checked_add_signed(Duration::days(1)),
                    "weekly" => date.checked_add_signed(Duration::weeks(1)),
                    _ => date.checked_add_months(chrono::Months::new(1)),
                }
                .context("Due date out of range")?;
                // Exactly once for each completion transition, with a persistent occurrence key.
                let key = format!("task.occurrence.{}.{}", task.id, task.due_date);
                if tx.execute(
                    "INSERT OR IGNORE INTO native_settings VALUES(?1,'true')",
                    [key],
                )? > 0
                {
                    tx.execute(
                        "INSERT INTO todos(title,priority,dueDate,repeatType) VALUES(?1,?2,?3,?4)",
                        params![
                            task.title,
                            task.priority,
                            next.to_string(),
                            task.repeat_type
                        ],
                    )?;
                }
            }
            task.id
        };
        record(&tx, "task", id, "save")?;
        tx.commit()?;
        Ok(())
    }
    pub fn create_card(
        &mut self,
        question: &str,
        answer: &str,
        note_id: Option<i64>,
    ) -> Result<()> {
        ensure!(
            !question.trim().is_empty() && question.len() <= 2000,
            "Question needs 1–2000 bytes"
        );
        ensure!(
            !answer.trim().is_empty() && answer.len() <= 12000,
            "Answer needs 1–12000 bytes"
        );
        self.db.execute("INSERT INTO flashcards(id,question,answer,noteId,dueAt,createdAt) VALUES(?1,?2,?3,?4,?5,?5)",params![Uuid::new_v4().to_string(),question,answer,note_id,Utc::now().to_rfc3339()])?;
        Ok(())
    }
    pub fn review_card(&mut self, id: &str, revision: i64, grade: Grade) -> Result<()> {
        let card = self
            .workspace()?
            .cards
            .into_iter()
            .find(|c| c.id == id)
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
        let tx = self.db.transaction()?;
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
            drawing.data.len() <= focusflow_domain::canvas::MAX_BOARD_BYTES,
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
        ensure!(
            (1..=86400).contains(&seconds),
            "Session duration must be between one second and one day"
        );
        let now = Utc::now();
        let tx = self.db.transaction()?;
        tx.execute("INSERT INTO history(action,data,date,duration,startTime,endTime) VALUES('focus_session','Native focus session',?1,?2,?3,?4)",params![chrono::Local::now().format("%Y-%m-%d").to_string(),(seconds + 30) / 60,(now-Duration::seconds(seconds)).to_rfc3339(),now.to_rfc3339()])?;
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
        let notes = self.notes("")?;
        let folders = self
            .db
            .prepare("SELECT id,name,parentId FROM folders ORDER BY name")?
            .query_map([], |r| {
                Ok(Folder {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    parent_id: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let tasks = self.db.prepare("SELECT id,title,completed,COALESCE(priority,'medium'),COALESCE(dueDate,''),COALESCE(repeatType,'none') FROM todos ORDER BY completed, dueDate, id DESC")?.query_map([], |r| Ok(Task{id:r.get(0)?,title:r.get(1)?,completed:r.get(2)?,priority:r.get(3)?,due_date:r.get(4)?,repeat_type:r.get(5)?}))?.collect::<rusqlite::Result<_>>()?;
        let cards = self.db.prepare("SELECT id,question,answer,noteId,dueAt,interval,ease,repetitions,revision FROM flashcards ORDER BY dueAt")?.query_map([], |r|Ok(Card{id:r.get(0)?,question:r.get(1)?,answer:r.get(2)?,note_id:r.get(3)?,due_at:r.get(4)?,interval:r.get(5)?,ease:r.get(6)?,repetitions:r.get(7)?,revision:r.get(8)?}))?.collect::<rusqlite::Result<_>>()?;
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
            "SELECT COALESCE(SUM(duration),0),COUNT(*) FROM history WHERE action='focus_session'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let reminders = self.reminders()?;
        let deadlines = self.deadlines()?;
        let activity = self.activity()?;
        let (projects, study_steps, readings) = self.learning()?;
        Ok(Workspace {
            notes,
            folders,
            tasks,
            cards,
            drawings,
            focus_minutes,
            sessions,
            reminders,
            deadlines,
            activity,
            projects,
            study_steps,
            readings,
            project_minutes: self.db.prepare("SELECT ws.workspaceId, COALESCE(SUM(h.duration),0) FROM workspace_sessions ws JOIN history h ON h.id=ws.historyId WHERE h.action='focus_session' GROUP BY ws.workspaceId")?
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
