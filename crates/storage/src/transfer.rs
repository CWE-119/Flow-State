use super::*;
use rusqlite::{OpenFlags, backup::Backup};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write};

#[derive(Debug, Serialize, Deserialize)]
pub struct MigrationReport {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub table_rows: BTreeMap<String, i64>,
}
pub fn write_new_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path)
        .map_err(|e| e.error)
        .context("Destination already exists or cannot be written")?;
    Ok(())
}
fn counts(db: &Connection) -> Result<BTreeMap<String, i64>> {
    let names = db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'native_%'")?.query_map([],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    names
        .into_iter()
        .map(|name| {
            let count = db.query_row(
                &format!("SELECT COUNT(*) FROM \"{}\"", name.replace('"', "\"\"")),
                [],
                |r| r.get(0),
            )?;
            Ok((name, count))
        })
        .collect()
}
/// Online SQLite backup includes committed WAL pages. Never copy just the .db file.
/// Refuses to overwrite destinations and never opens the source for writes.
pub fn migrate_copy(source: &Path, destination: &Path) -> Result<MigrationReport> {
    ensure!(source.is_file(), "Source database does not exist");
    ensure!(
        !destination.exists(),
        "Destination already exists; choose a new file"
    );
    let source_db = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    source_db.busy_timeout(StdDuration::from_secs(5))?;
    ensure!(
        source_db.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='notes'",
            [],
            |r| r.get::<_, i64>(0)
        )? == 1,
        "Not a FocusFlow workspace"
    );
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let file = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut target = Connection::open(file.path())?;
        let backup = Backup::new(&source_db, &mut target)?;
        backup.run_to_completion(128, StdDuration::from_millis(10), None)?;
    }
    let table_rows;
    {
        let copied = Connection::open(file.path())?;
        table_rows = counts(&copied)?;
    }
    // Migration touches only the temporary copy. The original remains a rollback copy.
    {
        let target = Store::open_inner(file.path(), true)?;
        target.check()?;
        let after = counts(&target.db)?;
        for (table, before) in &table_rows {
            ensure!(
                after.get(table) == Some(before),
                "Migration changed row count in {table}"
            );
        }
        target
            .db
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode=DELETE;")?;
    }
    file.as_file().sync_all()?;
    file.persist_noclobber(destination).map_err(|e| e.error)?;
    Ok(MigrationReport {
        source: source.to_owned(),
        destination: destination.to_owned(),
        table_rows,
    })
}
impl Store {
    pub fn backup(&self, destination: &Path) -> Result<()> {
        ensure!(!destination.exists(), "Backup destination already exists");
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let file = tempfile::NamedTempFile::new_in(parent)?;
        {
            let mut target = Connection::open(file.path())?;
            Backup::new(&self.db, &mut target)?.run_to_completion(
                128,
                StdDuration::from_millis(10),
                None,
            )?;
            ensure!(
                target.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
                "Backup verification failed"
            );
        }
        file.as_file().sync_all()?;
        file.persist_noclobber(destination).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn bundle(&self, ids: &[i64]) -> Result<ShareBundle> {
        ensure!(!ids.is_empty() && ids.len() <= 1000, "Select 1–1000 notes");
        let mut notes = Vec::new();
        for id in ids {
            let n = self.note(*id)?;
            let annotation: Option<String> = self
                .db
                .query_row(
                    "SELECT data FROM annotations WHERE noteId=?1",
                    [id.to_string()],
                    |r| r.get(0),
                )
                .optional()?;
            notes.push(SharedNote {
                original_id: n.id,
                title: n.title,
                content: n.content,
                tags: n.tags,
                annotations: annotation.map(|v| serde_json::from_str(&v)).transpose()?,
            });
        }
        Ok(ShareBundle {
            format: "focusflow-share-v1".into(),
            notes,
        })
    }
    pub fn import_bundle(&mut self, bundle: &ShareBundle) -> Result<Vec<i64>> {
        ensure!(
            bundle.format == "focusflow-share-v1",
            "Unsupported sharing format"
        );
        ensure!(
            !bundle.notes.is_empty() && bundle.notes.len() <= 1000,
            "Bundle must contain 1–1000 notes"
        );
        let mut titles = std::collections::HashSet::new();
        for n in &bundle.notes {
            Note {
                title: n.title.clone(),
                content: n.content.clone(),
                tags: n.tags.clone(),
                ..Default::default()
            }
            .validate()?;
            ensure!(
                titles.insert(n.title.to_lowercase()),
                "Bundle has ambiguous duplicate titles"
            );
        }
        let tx = self.db.transaction()?;
        let mut ids = Vec::new();
        for n in &bundle.notes {
            ensure!(
                !tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM notes WHERE lower(title)=lower(?1))",
                    [&n.title],
                    |r| r.get::<_, bool>(0)
                )?,
                "A note named '{}' already exists. Rename it before importing to keep wiki links unambiguous.",
                n.title
            );
            tx.execute(
                "INSERT INTO notes(title,content,tags) VALUES(?1,?2,?3)",
                params![n.title, n.content, n.tags],
            )?;
            let id = tx.last_insert_rowid();
            if let Some(annotation) = &n.annotations {
                let mut annotation = annotation.clone();
                let object = annotation
                    .as_object_mut()
                    .context("Invalid annotation document")?;
                object.insert("noteId".into(), Value::String(id.to_string()));
                tx.execute(
                    "INSERT INTO annotations(noteId,data) VALUES(?1,?2)",
                    params![id.to_string(), serde_json::to_string(&annotation)?],
                )?;
            }
            record(&tx, "note", id, "import")?;
            ids.push(id);
        }
        tx.commit()?;
        Ok(ids)
    }
    pub fn export_markdown(&self, ids: &[i64], destination: &Path) -> Result<()> {
        ensure!(!destination.exists(), "Choose a new directory for export");
        let bundle = self.bundle(ids)?;
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let staging = tempfile::tempdir_in(parent)?;
        let mut manifest = Vec::new();
        for n in bundle.notes {
            // Stable numeric filenames avoid path traversal and Unicode/case collisions.
            let file = format!("note-{}.md", n.original_id);
            fs::write(staging.path().join(&file), &n.content)?;
            if let Some(annotation) = n.annotations {
                fs::write(
                    staging
                        .path()
                        .join(format!("note-{}.annotations.json", n.original_id)),
                    serde_json::to_vec_pretty(&annotation)?,
                )?;
            }
            manifest.push(
                serde_json::json!({"file":file,"title":n.title,"id":n.original_id,"tags":n.tags}),
            );
        }
        fs::write(
            staging.path().join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        // create_dir is exclusive; copy only into the directory this operation created.
        fs::create_dir(destination)?;
        for file in fs::read_dir(staging.path())? {
            let file = file?;
            fs::copy(file.path(), destination.join(file.file_name()))?;
        }
        Ok(())
    }
}
