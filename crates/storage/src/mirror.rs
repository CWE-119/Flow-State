//! The notes folder: every note as a plain Markdown file in a folder of the user's choice.
//!
//! The database stays the source of truth and the folder follows it, but changes made to the
//! files by other programs come back into the notes. A sync compares three states of a note:
//! the note now, its file now, and what both were when they last agreed. Nothing is ever lost:
//!
//! - text taken from a file leaves the text it replaces in the note's history;
//! - if note and file both changed, the file's text becomes a note of its own;
//! - deleting a file moves its note to Trash, and only while few files go missing at once;
//! - a folder that is missing or has lost its marker, such as an unmounted drive, is left alone.
use super::*;
use rusqlite::TransactionBehavior;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::Write,
    time::UNIX_EPOCH,
};

const FOLDER: &str = "mirror.folder";
/// Shows that the folder is really there, and not an empty mount point of the same name.
const MARKER: &str = ".flowstate";
const MARKER_TEXT: &str = "Flow State keeps the notes of a workspace in this folder.\n\
    Without this file it stops following the folder, so please leave it here.\n";
const MAX_FILES: usize = 20_000;
const MAX_DEPTH: usize = 24;
/// Up to this many files are forced to disk one by one. More of them, as when a folder is
/// chosen, would take minutes; an interrupted write leaves an empty file, which is written again.
const FLUSHED: usize = 50;

/// What one sync did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderReport {
    /// Files written, renamed or removed because a note changed.
    pub files: usize,
    /// Notes created, changed or moved because a file did.
    pub notes: usize,
    pub trashed: usize,
    /// Titles of the notes made from files that changed at the same time as their note.
    pub conflicts: Vec<String>,
    /// Many files went missing at once and were written again.
    pub restored: usize,
    /// Files that are too large or aren't text.
    pub skipped: usize,
}

impl FolderReport {
    /// One line for the status bar, if there is something the user should know.
    pub fn summary(&self) -> Option<String> {
        let mut parts = Vec::new();
        if self.restored > 0 {
            parts.push(format!(
                "{} files had disappeared from the notes folder and were written again",
                self.restored
            ));
        }
        if self.notes > 0 {
            parts.push(format!("{} notes updated from the folder", self.notes));
        }
        if self.trashed > 0 {
            parts.push(format!(
                "{} notes moved to Trash because their files were deleted",
                self.trashed
            ));
        }
        for title in &self.conflicts {
            parts.push(format!(
                "A note and its file both changed; the file is now “{title}”"
            ));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// A file as it was when it last agreed with its note.
#[derive(Clone, PartialEq)]
struct Record {
    path: String,
    hash: String,
    modified: i64,
    size: i64,
    revision: i64,
}

/// Stops following the notes folder; its files stay.
pub(crate) fn disconnect(tx: &Transaction<'_>) -> Result<()> {
    tx.execute("DELETE FROM native_mirror", [])?;
    tx.execute("DELETE FROM native_settings WHERE key=?1", [FOLDER])?;
    Ok(())
}

struct FileState {
    modified: i64,
    size: i64,
}

/// What a file holds compared with what was last written there.
enum Disk {
    Same,
    Changed(String),
    /// Nothing, although it had text: a crash cut the writing short.
    Emptied,
    /// Too large, or not text. Such a file is somebody else's.
    Unreadable,
}

struct NoteState {
    title: String,
    folder: Option<i64>,
    revision: i64,
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn state(path: &Path) -> Result<FileState> {
    let meta = fs::symlink_metadata(path)?;
    Ok(FileState {
        modified: meta
            .modified()?
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos() as i64),
        size: meta.len() as i64,
    })
}

/// A name every common file system accepts, close to the title.
fn file_name(title: &str) -> String {
    let mut name: String = title
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    while name.len() > 180 {
        name.pop();
    }
    let trimmed = name.trim_end_matches([' ', '.']).trim_start();
    let name = match trimmed.strip_prefix('.') {
        Some(rest) => format!("_{rest}"),
        None => trimmed.to_owned(),
    };
    let device = name.split('.').next().unwrap_or_default().to_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4
            && (device.starts_with("COM") || device.starts_with("LPT"))
            && device.ends_with(|c: char| c.is_ascii_digit()));
    if name.is_empty() || reserved {
        format!("_{name}")
    } else {
        name
    }
}

/// Whether `stem` is `base`, or `base` with the number that tells two equal titles apart.
fn numbered(stem: &str, base: &str) -> bool {
    stem == base
        || stem
            .strip_prefix(base)
            .and_then(|rest| rest.strip_prefix(' '))
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

fn split(path: &str) -> (&str, &str) {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    (dir, name.rsplit_once('.').map_or(name, |(stem, _)| stem))
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// Every Markdown file below `root` by its path from there. Hidden files and folders, such as
/// `.git` or `.obsidian`, belong to other programs; links could lead out of the folder.
fn scan(root: &Path) -> Result<BTreeMap<String, FileState>> {
    let mut found = BTreeMap::new();
    let mut open = vec![(root.to_owned(), String::new(), 0)];
    while let Some((dir, prefix, depth)) = open.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let kind = entry.file_type()?;
            let path = join(&prefix, &name);
            if kind.is_dir() {
                if depth < MAX_DEPTH && name != "node_modules" {
                    open.push((entry.path(), path, depth + 1));
                }
            } else if kind.is_file()
                && Path::new(&name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            {
                // A file can vanish between listing and looking at it.
                if let Ok(state) = state(&entry.path()) {
                    found.insert(path, state);
                }
                ensure!(
                    found.len() <= MAX_FILES,
                    "The notes folder holds more than {MAX_FILES} Markdown files"
                );
            }
        }
    }
    Ok(found)
}

/// Replaces a file in one step, so that no program ever reads half of it.
fn write(path: &Path, text: &str, flush: bool) -> Result<FileState> {
    let parent = path.parent().context("Invalid note path")?;
    fs::create_dir_all(parent)?;
    let mut file = tempfile::Builder::new()
        .prefix(".flowstate-")
        .suffix(".tmp")
        .tempfile_in(parent)?;
    file.write_all(text.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Temporary files are private; keep what the file had, or what new files usually get.
        let mode = fs::metadata(path).map_or(0o644, |meta| meta.permissions().mode() & 0o777);
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(mode))?;
    }
    if flush {
        file.as_file().sync_all()?;
    }
    file.persist(path).map_err(|error| error.error)?;
    state(path)
}

/// Removes a file and the folders it leaves empty.
fn remove(root: &Path, path: &str) -> Result<()> {
    match fs::remove_file(root.join(path)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    clear_empty(root, split(path).0);
    Ok(())
}

fn clear_empty(root: &Path, mut dir: &str) {
    // `remove_dir` refuses folders that still hold something.
    while !dir.is_empty() && fs::remove_dir(root.join(dir)).is_ok() {
        dir = split(dir).0;
    }
}

impl Store {
    pub(crate) fn initialize_mirror(tx: &Transaction<'_>) -> Result<()> {
        Ok(tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS native_mirror(note_id INTEGER PRIMARY KEY, path TEXT NOT NULL,
               hash TEXT NOT NULL, modified INTEGER NOT NULL, size INTEGER NOT NULL, revision INTEGER NOT NULL);",
        )?)
    }

    pub fn notes_folder(&self) -> Result<Option<PathBuf>> {
        Ok(self
            .setting(FOLDER)?
            .filter(|path| !path.is_empty())
            .map(PathBuf::from))
    }

    /// Chooses the folder to keep notes in, or stops following one. The files stay either way.
    pub fn set_notes_folder(&mut self, folder: Option<&Path>) -> Result<()> {
        let path = match folder {
            None => String::new(),
            Some(folder) => {
                let folder = folder
                    .canonicalize()
                    .context("The folder cannot be opened")?;
                ensure!(folder.is_dir(), "Choose a folder");
                let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
                ensure!(
                    folder.parent().is_some()
                        && home.is_none_or(|home| Path::new(&home) != folder.as_path()),
                    "Choose a folder of its own for the notes, such as Documents/Notes"
                );
                scan(&folder)?;
                write(&folder.join(MARKER), MARKER_TEXT, true)
                    .context("Flow State cannot write to this folder")?;
                folder
                    .to_str()
                    .context("The folder's name must be valid text")?
                    .to_owned()
            }
        };
        if self.notes_folder()? != folder.map(|_| PathBuf::from(&path)) {
            self.db.execute("DELETE FROM native_mirror", [])?;
        }
        self.set_setting(FOLDER, &path)
    }

    /// Brings notes and files in line. Without a notes folder there is nothing to do.
    pub fn sync_folder(&mut self) -> Result<Option<FolderReport>> {
        let Some(root) = self.notes_folder()? else {
            return Ok(None);
        };
        ensure!(
            root.join(MARKER).is_file(),
            "The notes folder {} is not available. Notes are still saved in Flow State",
            root.display()
        );
        Sync::new(self, root)?.run().map(Some)
    }
}

struct Sync<'a> {
    store: &'a mut Store,
    root: PathBuf,
    files: BTreeMap<String, FileState>,
    /// Lower-case paths in use, because many file systems ignore case.
    taken: HashSet<String>,
    folders: HashMap<i64, Folder>,
    records: HashMap<i64, Record>,
    /// New or changed records, and `None` for those to forget.
    updates: HashMap<i64, Option<Record>>,
    report: FolderReport,
    written: usize,
}

impl<'a> Sync<'a> {
    fn new(store: &'a mut Store, root: PathBuf) -> Result<Self> {
        let files = scan(&root)?;
        let records = store
            .db
            .prepare("SELECT note_id,path,hash,modified,size,revision FROM native_mirror")?
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    Record {
                        path: row.get(1)?,
                        hash: row.get(2)?,
                        modified: row.get(3)?,
                        size: row.get(4)?,
                        revision: row.get(5)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self {
            taken: files.keys().map(|path| path.to_lowercase()).collect(),
            folders: Self::folders(store)?,
            files,
            records,
            updates: HashMap::new(),
            report: FolderReport::default(),
            written: 0,
            store,
            root,
        })
    }

    fn folders(store: &Store) -> Result<HashMap<i64, Folder>> {
        Ok(store
            .folders()?
            .into_iter()
            .map(|folder| (folder.id, folder))
            .collect())
    }

    fn notes(&self) -> Result<BTreeMap<i64, NoteState>> {
        Ok(self
            .store
            .db
            .prepare(
                "SELECT id,title,folderId,COALESCE(revision,1) FROM notes
                 WHERE id NOT IN (SELECT note_id FROM native_trash)",
            )?
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    NoteState {
                        title: row.get(1)?,
                        folder: row.get(2)?,
                        revision: row.get(3)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    fn run(mut self) -> Result<FolderReport> {
        let result = self.reconcile();
        // What was done before an error is remembered, or it would count as changes next time.
        let saved = self.save_records();
        result?;
        saved?;
        Ok(self.report)
    }

    fn reconcile(&mut self) -> Result<()> {
        let mut notes = self.notes()?;
        let known: HashMap<String, i64> = self
            .records
            .iter()
            .map(|(id, record)| (record.path.clone(), *id))
            .collect();
        let mut fresh: Vec<String> = self
            .files
            .keys()
            .filter(|path| !known.contains_key(*path))
            .cloned()
            .collect();
        let mut missing: Vec<i64> = self
            .records
            .iter()
            .filter(|(id, record)| notes.contains_key(id) && !self.files.contains_key(&record.path))
            .map(|(id, _)| *id)
            .collect();
        missing.sort_unstable();
        self.follow_moved_files(&mut missing, &mut fresh, &mut notes)?;
        let accident = missing.len() > 5 && missing.len() * 2 > self.records.len();
        for id in missing {
            let record = self.records[&id].clone();
            let note = &notes[&id];
            if note.revision == record.revision && !accident {
                self.store.delete_note(id, note.revision)?;
                self.updates.insert(id, None);
                notes.remove(&id);
                self.report.trashed += 1;
            } else {
                if accident {
                    self.report.restored += 1;
                }
                self.write_note(id, note)?;
            }
        }
        let mut present: Vec<i64> = self.records.keys().copied().collect();
        present.sort_unstable();
        for id in present {
            let record = self.records[&id].clone();
            if self.updates.contains_key(&id) {
                continue;
            }
            match notes.get(&id) {
                Some(note) => self.settle(id, note, record)?,
                // The note went to Trash. Its file goes too, unless someone just changed it.
                None => {
                    self.updates.insert(id, None);
                    if self.files.contains_key(&record.path) {
                        match self.disk(&record) {
                            Disk::Changed(_) => fresh.push(record.path),
                            Disk::Unreadable => {}
                            Disk::Same | Disk::Emptied => {
                                remove(&self.root, &record.path)?;
                                self.forget_file(&record.path);
                                self.report.files += 1;
                            }
                        }
                    }
                }
            }
        }
        // Files that are already right are taken over, so choosing a folder twice is harmless.
        let mut unwritten: Vec<i64> = notes
            .keys()
            .filter(|id| !self.records.contains_key(id))
            .copied()
            .collect();
        unwritten.retain(|id| !self.updates.contains_key(id));
        // Files by the title they could stand for: "Same.md" and "Same 2.md" both for "Same".
        let mut offered: HashMap<String, Vec<String>> = HashMap::new();
        for path in &fresh {
            let (dir, stem) = split(path);
            offered
                .entry(join(dir, stem))
                .or_default()
                .push(path.clone());
            if let Some((base, _)) = stem
                .rsplit_once(' ')
                .filter(|(base, _)| numbered(stem, base))
            {
                offered
                    .entry(join(dir, base))
                    .or_default()
                    .push(path.clone());
            }
        }
        let mut adopted: HashSet<String> = HashSet::new();
        for id in unwritten {
            let note = &notes[&id];
            let title = join(&self.directory(note.folder), &file_name(&note.title));
            if let Some(paths) = offered.get(&title) {
                let text = self.store.note(id)?.content;
                let same = paths.iter().find(|path| {
                    !adopted.contains(*path)
                        && self.files[*path].size == text.len() as i64
                        && fs::read(self.root.join(path))
                            .is_ok_and(|bytes| bytes == text.as_bytes())
                });
                if let Some(path) = same {
                    adopted.insert(path.clone());
                    self.agree(id, path.clone(), &text, note.revision)?;
                    continue;
                }
            }
            self.write_note(id, note)?;
        }
        for path in fresh {
            if !adopted.contains(&path) {
                self.import(&path)?;
            }
        }
        Ok(())
    }

    /// A file that is gone while another one with the same text appeared was renamed or moved.
    fn follow_moved_files(
        &mut self,
        missing: &mut Vec<i64>,
        fresh: &mut Vec<String>,
        notes: &mut BTreeMap<i64, NoteState>,
    ) -> Result<()> {
        if missing.is_empty() || fresh.is_empty() {
            return Ok(());
        }
        let mut arrived: HashMap<String, Vec<String>> = HashMap::new();
        for path in fresh.iter() {
            // Only files of a size that went missing are worth reading.
            let size = self.files[path].size;
            if missing.iter().any(|id| self.records[id].size == size)
                && let Ok(bytes) = fs::read(self.root.join(path))
            {
                arrived.entry(hash(&bytes)).or_default().push(path.clone());
            }
        }
        let mut left = Vec::new();
        for id in std::mem::take(missing) {
            let record = self.records[&id].clone();
            let Some(paths) = arrived
                .get_mut(&record.hash)
                .filter(|paths| !paths.is_empty())
            else {
                left.push(id);
                continue;
            };
            // Of several copies, the one that kept its name is the file that moved.
            let stem = split(&record.path).1;
            let place = paths.iter().position(|path| split(path).1 == stem);
            let path = paths.remove(place.unwrap_or(0));
            fresh.retain(|other| *other != path);
            let note = &notes[&id];
            let mut revision = note.revision;
            if revision == record.revision {
                let (dir, new_stem) = split(&path);
                let mut value = self.store.note(id)?;
                if split(&record.path).0 != dir {
                    value.folder_id = self.folder_for(dir)?;
                }
                if new_stem != stem {
                    value.title = new_stem.to_owned();
                }
                revision = self.store.save_note(&value)?.revision;
                self.report.notes += 1;
            }
            let file = &self.files[&path];
            let moved = Record {
                modified: file.modified,
                size: file.size,
                revision,
                path,
                ..record
            };
            self.records.insert(id, moved.clone());
            self.updates.insert(id, Some(moved));
        }
        *missing = left;
        if !self.updates.is_empty() {
            *notes = self.notes()?;
        }
        Ok(())
    }

    /// Handles a note whose file is there.
    fn settle(&mut self, id: i64, note: &NoteState, record: Record) -> Result<()> {
        let changed = note.revision != record.revision;
        match self.disk(&record) {
            Disk::Unreadable => Ok(()),
            Disk::Emptied => self.write_note(id, note),
            Disk::Same if changed => self.write_note(id, note),
            Disk::Same => {
                let place = self.place(note, Some(&record.path));
                if place != record.path {
                    return self.write_note(id, note);
                }
                let file = &self.files[&record.path];
                if (file.modified, file.size) != (record.modified, record.size) {
                    let same = Record {
                        modified: file.modified,
                        size: file.size,
                        ..record
                    };
                    self.updates.insert(id, Some(same));
                }
                Ok(())
            }
            Disk::Changed(text) => {
                let mut value = self.store.note(id)?;
                if value.content == text {
                    return self.agree(id, record.path, &text, note.revision);
                }
                if changed {
                    // Both sides are somebody's work: the note keeps its text, and the file's
                    // text becomes a note next to it.
                    let title: String = value.title.chars().take(180).collect();
                    let copy = self.store.save_note(&Note {
                        title: format!(
                            "{title} (from the folder, {})",
                            chrono::Local::now().format("%Y-%m-%d %H.%M.%S")
                        ),
                        content: text,
                        folder_id: value.folder_id,
                        ..Note::default()
                    })?;
                    self.report.conflicts.push(copy.title.clone());
                    self.write_note(id, note)?;
                    let state = NoteState {
                        title: copy.title,
                        folder: copy.folder_id,
                        revision: copy.revision,
                    };
                    return self.write_note(copy.id, &state);
                }
                value.content = text;
                let saved = self.store.save_note_keeping(&value, true)?;
                self.report.notes += 1;
                self.agree(id, record.path, &saved.content, saved.revision)
            }
        }
    }

    fn disk(&mut self, record: &Record) -> Disk {
        let file = &self.files[&record.path];
        if (file.modified, file.size) == (record.modified, record.size) {
            return Disk::Same;
        }
        if file.size == 0 && record.size > 0 {
            return Disk::Emptied;
        }
        match self.read(&record.path) {
            None => Disk::Unreadable,
            Some(text) if hash(text.as_bytes()) == record.hash => Disk::Same,
            Some(text) => Disk::Changed(text),
        }
    }

    fn read(&mut self, path: &str) -> Option<String> {
        let text = (self.files[path].size <= MAX_TEXT as i64)
            .then(|| fs::read(self.root.join(path)).ok())
            .flatten()
            .and_then(|bytes| String::from_utf8(bytes).ok());
        if text.is_none() {
            self.report.skipped += 1;
        }
        text
    }

    fn import(&mut self, path: &str) -> Result<()> {
        let Some(text) = self.read(path) else {
            return Ok(());
        };
        let (dir, stem) = split(path);
        let note = Note {
            title: stem.trim().to_owned(),
            content: text,
            folder_id: self.folder_for(dir)?,
            ..Note::default()
        };
        if note.validate().is_err() {
            self.report.skipped += 1;
            return Ok(());
        }
        let note = self.store.save_note(&note)?;
        self.report.notes += 1;
        self.agree(note.id, path.to_owned(), &note.content, note.revision)
    }

    /// Notes that file and note are the same now.
    fn agree(&mut self, id: i64, path: String, text: &str, revision: i64) -> Result<()> {
        let file = state(&self.root.join(&path))?;
        self.updates.insert(
            id,
            Some(Record {
                hash: hash(text.as_bytes()),
                modified: file.modified,
                size: file.size,
                revision,
                path,
            }),
        );
        Ok(())
    }

    fn write_note(&mut self, id: i64, note: &NoteState) -> Result<()> {
        let old = self.records.get(&id).map(|record| record.path.clone());
        let path = self.place(note, old.as_deref());
        let text = self.store.note(id)?.content;
        self.written += 1;
        let file = write(&self.root.join(&path), &text, self.written <= FLUSHED)?;
        if let Some(old) = old.filter(|old| *old != path) {
            // Where case doesn't matter, "note.md" and "Note.md" are one file.
            if old.to_lowercase() != path.to_lowercase() {
                remove(&self.root, &old)?;
            }
            self.forget_file(&old);
        }
        self.taken.insert(path.to_lowercase());
        self.report.files += 1;
        self.updates.insert(
            id,
            Some(Record {
                hash: hash(text.as_bytes()),
                modified: file.modified,
                size: file.size,
                revision: note.revision,
                path,
            }),
        );
        Ok(())
    }

    fn forget_file(&mut self, path: &str) {
        self.files.remove(path);
        self.taken.remove(&path.to_lowercase());
    }

    /// Where a note's file belongs. It stays where it is while that still fits.
    fn place(&self, note: &NoteState, current: Option<&str>) -> String {
        let dir = self.directory(note.folder);
        let base = file_name(&note.title);
        if let Some(current) = current {
            let (at, stem) = split(current);
            if at == dir && numbered(stem, &base) {
                return current.to_owned();
            }
        }
        let own = current.map(str::to_lowercase);
        let mut path = join(&dir, &format!("{base}.md"));
        let mut number = 2;
        while self.taken.contains(&path.to_lowercase())
            && own.as_deref() != Some(path.to_lowercase().as_str())
        {
            path = join(&dir, &format!("{base} {number}.md"));
            number += 1;
        }
        path
    }

    fn directory(&self, folder: Option<i64>) -> String {
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        let mut next = folder;
        while let Some(folder) = next.and_then(|id| self.folders.get(&id)) {
            if !seen.insert(folder.id) || names.len() == MAX_DEPTH {
                break;
            }
            names.push(file_name(&folder.name));
            next = folder.parent_id;
        }
        names.reverse();
        names.join("/")
    }

    /// The folder a directory stands for, created with its parents if there is none yet.
    fn folder_for(&mut self, dir: &str) -> Result<Option<i64>> {
        let mut parent = None;
        for name in dir.split('/').filter(|name| !name.is_empty()) {
            let known = self.folders.values().find(|folder| {
                folder.parent_id == parent
                    && (file_name(&folder.name).eq_ignore_ascii_case(name)
                        || folder.name.eq_ignore_ascii_case(name))
            });
            parent = Some(match known {
                Some(folder) => folder.id,
                None => {
                    let short: String = name.chars().take(60).collect();
                    let short = short.trim();
                    let same = self.folders.values().find(|folder| {
                        folder.parent_id == parent && folder.name.eq_ignore_ascii_case(short)
                    });
                    match same {
                        Some(folder) => folder.id,
                        None => {
                            self.store.create_folder(short, parent)?;
                            self.folders = Self::folders(self.store)?;
                            self.folders
                                .values()
                                .find(|folder| folder.parent_id == parent && folder.name == short)
                                .map(|folder| folder.id)
                                .context("The folder was not created")?
                        }
                    }
                }
            });
        }
        Ok(parent)
    }

    fn save_records(&mut self) -> Result<()> {
        if self.updates.is_empty() {
            return Ok(());
        }
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for (id, record) in self.updates.drain() {
            match record {
                Some(record) => tx.execute(
                    "INSERT OR REPLACE INTO native_mirror VALUES(?1,?2,?3,?4,?5,?6)",
                    params![
                        id,
                        record.path,
                        record.hash,
                        record.modified,
                        record.size,
                        record.revision
                    ],
                )?,
                None => tx.execute("DELETE FROM native_mirror WHERE note_id=?1", [id])?,
            };
        }
        tx.commit()?;
        Ok(())
    }
}
