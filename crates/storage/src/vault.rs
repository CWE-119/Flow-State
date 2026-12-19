//! Lossless Markdown and annotation sidecars in a standalone directory.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::Read,
    path::Component,
};

const MAX_NOTES: usize = 1000;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 24;

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Entry {
    file: String,
    title: String,
    tags: String,
    pinned: bool,
    important: bool,
    #[serde(default)]
    stage: KnowledgeStage,
    folders: Vec<String>,
}

impl Store {
    pub fn import_markdown(&mut self, paths: &[PathBuf]) -> Result<Vec<i64>> {
        ensure!(!paths.is_empty(), "Choose Markdown files or a vault folder");
        let mut files = Vec::new();
        let mut visited = 0;
        let mut manifest = HashMap::new();
        for path in paths {
            let meta = fs::symlink_metadata(path)?;
            if meta.is_dir() {
                let index = path.join("manifest.json");
                if regular_file(&index) {
                    let bytes = read_bounded(&index, MAX_TEXT)?;
                    if let Ok(entries) = serde_json::from_slice::<Vec<Entry>>(&bytes) {
                        for entry in entries.into_iter().take(MAX_NOTES) {
                            let relative = Path::new(&entry.file);
                            if relative
                                .components()
                                .all(|component| matches!(component, Component::Normal(_)))
                            {
                                manifest.insert(path.join(relative), entry);
                            }
                        }
                    }
                }
                collect_markdown(path, path, 0, &mut visited, &mut files)?;
            } else if meta.is_file() && markdown_file(path) {
                files.push((path.clone(), Vec::new()));
            }
        }
        ensure!(
            (1..=MAX_NOTES).contains(&files.len()),
            "Import 1–{MAX_NOTES} Markdown files at a time"
        );
        files.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        files.dedup_by(|a, b| a.0 == b.0);
        let mut total = 0;
        let mut imported = Vec::new();
        for (path, folders) in files {
            let entry = manifest.remove(&path).unwrap_or_default();
            let title = if entry.title.trim().is_empty() {
                path.file_stem()
                    .and_then(|name| name.to_str())
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or("Untitled")
                    .into()
            } else {
                entry.title
            };
            let content = read_bounded(&path, MAX_TEXT.min(MAX_BYTES - total))?;
            total += content.len();
            let note = Note {
                title,
                content: String::from_utf8(content)
                    .context("Markdown files must contain UTF-8 text")?,
                tags: entry.tags,
                pinned: entry.pinned,
                important: entry.important,
                stage: entry.stage,
                ..Note::default()
            };
            note.validate()?;
            let sidecar = path.with_extension("annotations.json");
            let annotation = if regular_file(&sidecar) {
                let bytes = read_bounded(&sidecar, MAX_TEXT.min(MAX_BYTES - total))?;
                total += bytes.len();
                let value: Value =
                    serde_json::from_slice(&bytes).context("Invalid annotation sidecar")?;
                ensure!(value.is_object(), "Invalid annotation sidecar");
                Some(value)
            } else {
                None
            };
            let folders = if entry.folders.is_empty() {
                folders
            } else {
                entry.folders
            };
            ensure!(
                folders.len() <= MAX_DEPTH,
                "Vault exceeds the folder depth limit"
            );
            imported.push((note, folders, annotation));
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut titles = tx
            .prepare("SELECT folderId,title FROM notes")?
            .query_map([], |row| {
                Ok((
                    row.get::<_, Option<i64>>(0)?,
                    row.get::<_, String>(1)?.to_lowercase(),
                ))
            })?
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        let mut known = HashMap::new();
        let mut ids = Vec::new();
        for (note, folders, annotation) in imported {
            let mut parent = None;
            for part in &folders {
                let name = part.trim().chars().take(60).collect::<String>();
                ensure!(!name.is_empty(), "Invalid vault folder name");
                let key = (parent, name.to_lowercase());
                let id = if let Some(&id) = known.get(&key) {
                    id
                } else {
                    let existing = tx.query_row(
                        "SELECT id FROM folders WHERE parentId IS ?1 AND name=?2 COLLATE NOCASE ORDER BY id LIMIT 1",
                        params![parent, name], |row| row.get(0)
                    ).optional()?;
                    let id = if let Some(id) = existing {
                        id
                    } else {
                        let id = super::folders::insert_folder(&tx, &name, parent, None)?;
                        record(&tx, "folder", id, "import")?;
                        id
                    };
                    known.insert(key, id);
                    id
                };
                parent = Some(id);
            }
            let mut title = note.title;
            let base = title.chars().take(230).collect::<String>();
            let mut suffix = 2;
            while !titles.insert((parent, title.to_lowercase())) {
                title = format!("{base} {suffix}");
                suffix += 1;
            }
            tx.execute(
                "INSERT INTO notes(title,content,tags,folderId,pinned,important,knowledgeStage) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![
                    title,
                    note.content,
                    note.tags,
                    parent,
                    note.pinned,
                    note.important,
                    note.stage.as_str()
                ],
            )?;
            let id = tx.last_insert_rowid();
            if let Some(mut annotation) = annotation {
                annotation["noteId"] = Value::String(id.to_string());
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
        ensure!(
            (1..=MAX_NOTES).contains(&ids.len()),
            "Select 1–{MAX_NOTES} notes"
        );
        ensure!(!destination.exists(), "Choose a new directory for export");
        let folders: HashMap<_, _> = self
            .folders()?
            .into_iter()
            .map(|folder| (folder.id, folder))
            .collect();
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let staging = tempfile::tempdir_in(parent)?;
        let mut files = Vec::new();
        let mut manifest = Vec::new();
        let mut total = 0;
        for id in ids.iter().copied() {
            let note = self.note(id)?;
            let mut dir = PathBuf::new();
            let mut ancestors = Vec::new();
            let mut folder_id = note.folder_id;
            let mut seen = HashSet::new();
            while let Some(folder) = folder_id.and_then(|folder| folders.get(&folder)) {
                ensure!(
                    seen.insert(folder.id) && seen.len() <= MAX_DEPTH,
                    "Invalid or excessively deep folder tree"
                );
                ancestors.push(folder);
                folder_id = folder.parent_id;
            }
            for folder in ancestors.iter().rev() {
                let name: String = folder
                    .name
                    .chars()
                    .take(36)
                    .map(|ch| {
                        if ch.is_ascii_alphanumeric() || ch == '-' {
                            ch
                        } else {
                            '_'
                        }
                    })
                    .collect();
                dir.push(format!("{name}-{}", folder.id));
            }
            fs::create_dir_all(staging.path().join(&dir))?;
            let file = dir.join(format!("note-{id}.md"));
            total += note.content.len();
            ensure!(
                total <= MAX_BYTES,
                "Vault exceeds 64 MiB; export fewer notes"
            );
            fs::write(staging.path().join(&file), &note.content)?;
            if let Some(raw) = self
                .db
                .query_row(
                    "SELECT data FROM annotations WHERE noteId=?1",
                    [id.to_string()],
                    |row| row.get::<_, String>(0),
                )
                .optional()?
            {
                total += raw.len();
                ensure!(
                    total <= MAX_BYTES && raw.len() <= MAX_TEXT,
                    "Vault annotation data exceeds the export limit"
                );
                let sidecar = file.with_extension("annotations.json");
                fs::write(staging.path().join(&sidecar), raw)?;
                files.push(sidecar);
            }
            let file_name = file
                .iter()
                .map(|part| part.to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            manifest.push(Entry {
                file: file_name,
                title: note.title,
                tags: note.tags,
                pinned: note.pinned,
                important: note.important,
                stage: note.stage,
                folders: ancestors
                    .iter()
                    .rev()
                    .map(|folder| folder.name.clone())
                    .collect(),
            });
            files.push(file);
        }
        let index = serde_json::to_vec_pretty(&manifest)?;
        ensure!(
            index.len() <= MAX_TEXT,
            "Vault index is too large; export fewer notes"
        );
        fs::write(staging.path().join("manifest.json"), index)?;
        files.push(PathBuf::from("manifest.json"));
        fs::create_dir(destination)?;
        for file in files {
            write_new_file(
                &destination.join(&file),
                &fs::read(staging.path().join(&file))?,
            )?;
        }
        Ok(())
    }
}

fn markdown_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

fn regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

fn read_bounded(path: &Path, max: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= max,
        "Vault file exceeds the import size limit"
    );
    Ok(bytes)
}

fn collect_markdown(
    root: &Path,
    dir: &Path,
    depth: usize,
    visited: &mut usize,
    files: &mut Vec<(PathBuf, Vec<String>)>,
) -> Result<()> {
    ensure!(depth <= MAX_DEPTH, "Vault exceeds the folder depth limit");
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        *visited += 1;
        ensure!(*visited <= 10_000, "Vault contains too many files");
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            if !entry.file_name().to_string_lossy().starts_with('.') {
                collect_markdown(root, &path, depth + 1, visited, files)?;
            }
        } else if kind.is_file() && markdown_file(&path) {
            let folders = dir
                .strip_prefix(root)?
                .iter()
                .map(|part| part.to_string_lossy().into_owned())
                .collect();
            files.push((path, folders));
            ensure!(
                files.len() <= MAX_NOTES,
                "Vault exceeds {MAX_NOTES} Markdown files"
            );
        }
    }
    Ok(())
}
