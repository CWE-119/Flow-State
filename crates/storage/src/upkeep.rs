//! Keeps refreshes small and the database file lean: which notes changed since the last
//! refresh, how much of a note's past is worth storing, and where the space goes.
use super::*;
use rusqlite::hooks::Action;
use std::{
    collections::HashSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

/// Above this many changed notes, reading all of them again is simpler and as fast.
const MANY: usize = 200;

/// Stores the text a save is about to replace, unless the last stored version is so recent
/// that both belong to the same burst of typing. Autosave runs every few seconds, so keeping
/// each one would store a long note hundreds of times. Losing much text at once is always kept.
pub(crate) const KEEP_VERSION: &str =
    "INSERT INTO note_versions(noteId,title,content,folderId,revision)
    SELECT id,title,content,folderId,revision FROM notes
    WHERE id=?1 AND (title IS NOT ?2 OR COALESCE(content,'') IS NOT ?3) AND (?4
      OR length(COALESCE(content,'')) - length(?3) > MAX(200, length(COALESCE(content,'')) / 5)
      OR NOT EXISTS(SELECT 1 FROM note_versions
        WHERE noteId=?1 AND datetime(savedAt) > datetime('now','-5 minutes')))";

/// The notes written through this connection since the last refresh.
pub(crate) struct Touched {
    notes: Arc<Mutex<HashSet<i64>>>,
    /// SQLite's counter for commits made by other connections.
    others: i64,
    /// Nothing has been read yet, so there is nothing to add a difference to.
    fresh: bool,
    /// Notes or folders were written since the notes folder was last brought in line.
    for_folder: Arc<AtomicBool>,
}

impl Touched {
    pub(crate) fn watch(db: &mut Connection) -> Result<Self> {
        let notes = Arc::new(Mutex::new(HashSet::new()));
        let seen = notes.clone();
        let for_folder = Arc::new(AtomicBool::new(true));
        let written = for_folder.clone();
        db.update_hook(Some(move |_: Action, _: &str, table: &str, row: i64| {
            if matches!(table, "notes" | "native_trash" | "folders") {
                written.store(true, Ordering::Relaxed);
            }
            // The row id of a trash entry is the id of its note.
            if table == "notes" || table == "native_trash" {
                seen.lock()
                    .unwrap_or_else(|poison| poison.into_inner())
                    .insert(row);
            }
        }))?;
        Ok(Self {
            notes,
            others: data_version(db)?,
            fresh: true,
            for_folder,
        })
    }
}

fn data_version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA data_version", [], |row| row.get(0))?)
}

/// The workspace as it is now. Notes make up nearly all of its size and seldom change, so a
/// refresh carries only the ones that did.
pub enum Refresh {
    All(Workspace),
    Changed {
        /// Everything except notes, which are left empty.
        rest: Workspace,
        notes: Vec<Note>,
        removed: Vec<i64>,
    },
}

/// What the workspace file consists of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub file: u64,
    pub notes: u64,
    pub versions: u64,
    pub version_bytes: u64,
    /// How many stored versions `compact` would remove.
    pub spare_versions: u64,
}

/// Versions that `compact` removes: all but the first in each slot of time. Slots are five
/// minutes long for the last week, an hour for the last three months, and a day before that.
const SPARE: &str = "SELECT id FROM (
    SELECT id, ROW_NUMBER() OVER (PARTITION BY noteId, slot ORDER BY id) AS place,
           ROW_NUMBER() OVER (PARTITION BY noteId ORDER BY id DESC) AS recent FROM (
      SELECT id, noteId, CASE
        WHEN age IS NULL THEN 'v' || id
        WHEN age < 7 THEN 'm' || CAST(strftime('%s',savedAt) / 300 AS INTEGER)
        WHEN age < 90 THEN 'h' || CAST(strftime('%s',savedAt) / 3600 AS INTEGER)
        ELSE 'd' || date(savedAt) END AS slot
      FROM (SELECT id, noteId, savedAt, julianday('now') - julianday(savedAt) AS age FROM note_versions)
    )) WHERE place > 1 AND recent > 1";

impl Store {
    /// Reads the workspace, leaving out notes the previous refresh already delivered.
    pub fn refresh(&mut self) -> Result<Refresh> {
        let others = data_version(&self.db)?;
        let ids = std::mem::take(
            &mut *self
                .touched
                .notes
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()),
        );
        let all = self.touched.fresh || others != self.touched.others || ids.len() > MANY;
        let read = |store: &Self| -> Result<Refresh> {
            if all {
                return Ok(Refresh::All(store.workspace()?));
            }
            let mut find = store.db.prepare_cached(&format!(
                "SELECT {NOTE_COLUMNS} FROM notes WHERE id=?1 AND id NOT IN (SELECT note_id FROM native_trash)"
            ))?;
            let (mut notes, mut removed) = (Vec::new(), Vec::new());
            for id in &ids {
                match find.query_row([id], note).optional()? {
                    Some(note) => notes.push(note),
                    None => removed.push(*id),
                }
            }
            Ok(Refresh::Changed {
                rest: store.workspace_without_notes()?,
                notes,
                removed,
            })
        };
        let result = read(self);
        // After a failed read the next refresh starts from everything again.
        self.touched.fresh = result.is_err();
        self.touched.others = others;
        result
    }

    /// Whether notes or folders were written since this was last asked.
    pub fn take_folder_changes(&self) -> bool {
        self.touched.for_folder.swap(false, Ordering::Relaxed)
    }

    pub fn usage(&self) -> Result<Usage> {
        let count = |sql: &str| -> Result<u64> {
            Ok(self
                .db
                .query_row(sql, [], |row| row.get::<_, i64>(0))?
                .max(0) as u64)
        };
        Ok(Usage {
            file: count("SELECT page_count * page_size FROM pragma_page_count, pragma_page_size")?,
            notes: count("SELECT COALESCE(SUM(length(CAST(content AS BLOB))),0) FROM notes")?,
            versions: count("SELECT COUNT(*) FROM note_versions")?,
            version_bytes: count(
                "SELECT COALESCE(SUM(length(CAST(content AS BLOB))),0) FROM note_versions",
            )?,
            spare_versions: count(&format!("SELECT COUNT(*) FROM ({SPARE})"))?,
        })
    }

    /// Thins out old versions and gives the freed space back to the disk. Every note keeps its
    /// latest version. Returns how many versions were removed.
    pub fn compact(&mut self) -> Result<usize> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let removed = tx.execute(
            &format!("DELETE FROM note_versions WHERE id IN ({SPARE})"),
            [],
        )?;
        tx.commit()?;
        self.db.execute_batch("VACUUM; PRAGMA optimize;")?;
        // The write-ahead log now holds a copy of the whole file.
        self.db
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("w.db")).unwrap();
        (dir, store)
    }

    fn changed(store: &mut Store) -> (Vec<String>, Vec<i64>) {
        match store.refresh().unwrap() {
            Refresh::All(_) => panic!("read every note again"),
            Refresh::Changed {
                rest,
                notes,
                removed,
            } => {
                assert!(rest.notes.is_empty());
                (notes.into_iter().map(|note| note.title).collect(), removed)
            }
        }
    }

    fn titled(title: &str) -> Note {
        Note {
            title: title.into(),
            content: "text".into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_refresh_carries_only_the_notes_that_changed() {
        let (dir, mut store) = store();
        let first = store.save_note(&titled("First")).unwrap();
        store.save_note(&titled("Second")).unwrap();
        assert!(matches!(store.refresh().unwrap(), Refresh::All(w) if w.notes.len() == 2));
        store
            .save_task(&Task {
                title: "Task".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(changed(&mut store), (vec![], vec![]));
        let first = store
            .save_note(&Note {
                title: "Renamed".into(),
                ..first
            })
            .unwrap();
        assert_eq!(changed(&mut store), (vec!["Renamed".into()], vec![]));
        store.delete_note(first.id, first.revision).unwrap();
        assert_eq!(changed(&mut store), (vec![], vec![first.id]));
        store.restore_note(first.id, first.revision + 1).unwrap();
        assert_eq!(changed(&mut store).0, ["Renamed"]);
        // Another connection's edits can't be tracked, so everything is read again.
        Store::open(&dir.path().join("w.db"))
            .unwrap()
            .save_note(&titled("Elsewhere"))
            .unwrap();
        assert!(matches!(store.refresh().unwrap(), Refresh::All(w) if w.notes.len() == 3));
    }

    #[test]
    fn a_burst_of_autosaves_stores_one_version() {
        let (_dir, mut store) = store();
        let mut note = store.save_note(&titled("Essay")).unwrap();
        for index in 0..30 {
            note.content.push_str(&format!(" word{index}"));
            note = store.save_note(&note).unwrap();
        }
        let versions = store.versions(note.id).unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].content, "text");
        // Pinning changes no text, so there is nothing to go back to.
        store
            .db
            .execute(
                "UPDATE note_versions SET savedAt=datetime('now','-1 hour')",
                [],
            )
            .unwrap();
        note = store
            .set_note_flags(note.id, note.revision, true, false)
            .unwrap();
        assert_eq!(store.versions(note.id).unwrap().len(), 1);
        note.content = "x".repeat(2000);
        note = store.save_note(&note).unwrap();
        assert_eq!(store.versions(note.id).unwrap().len(), 2);
        // Losing most of the text is kept, however recent the last version is.
        note.content = "oops".into();
        store.save_note(&note).unwrap();
        assert_eq!(store.versions(note.id).unwrap()[0].content.len(), 2000);
    }

    #[test]
    fn compacting_thins_old_versions_and_keeps_the_latest() {
        let (_dir, mut store) = store();
        let note = store.save_note(&titled("Essay")).unwrap();
        for index in 0..600 {
            store
                .db
                .execute(
                    "INSERT INTO note_versions(noteId,title,content,revision,savedAt)
                     VALUES(?1,'Essay',?2,?3,datetime('now','-30 days','start of day',?4))",
                    params![
                        note.id,
                        "a long paragraph ".repeat(100),
                        index,
                        format!("+{} seconds", index * 12)
                    ],
                )
                .unwrap();
        }
        let before = store.usage().unwrap();
        assert_eq!(before.versions, 600);
        let removed = store.compact().unwrap();
        assert_eq!(removed as u64, before.spare_versions);
        let after = store.usage().unwrap();
        // Two hours of typing a month ago leave the start of each hour and the last version.
        assert_eq!((after.versions, after.spare_versions), (3, 0));
        assert_eq!(store.versions(note.id).unwrap()[0].revision, 599);
        assert!(after.file * 3 < before.file, "{before:?} {after:?}");
        store.check().unwrap();
    }
}
