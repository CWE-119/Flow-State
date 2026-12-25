//! The notes folder, seen from outside: what other programs find there and what comes back.
use flowstate_domain::Note;
use flowstate_storage::{FolderReport, Store};
use std::{fs, path::PathBuf};

struct Setup {
    _dir: tempfile::TempDir,
    root: PathBuf,
    store: Store,
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Notes");
    fs::create_dir(&root).unwrap();
    let store = Store::open(&dir.path().join("w.db")).unwrap();
    Setup {
        root: root.canonicalize().unwrap(),
        _dir: dir,
        store,
    }
}

impl Setup {
    fn link(&mut self) -> FolderReport {
        let root = self.root.clone();
        self.store.set_notes_folder(Some(&root)).unwrap();
        self.sync()
    }
    fn sync(&mut self) -> FolderReport {
        self.store.sync_folder().unwrap().unwrap()
    }
    /// A sync right after another one must find nothing to do.
    fn quiet(&mut self) {
        assert_eq!(self.sync(), FolderReport::default());
    }
    fn note(&mut self, title: &str, content: &str, folder: Option<i64>) -> Note {
        self.store
            .save_note(&Note {
                title: title.into(),
                content: content.into(),
                folder_id: folder,
                ..Note::default()
            })
            .unwrap()
    }
    fn titled(&self, title: &str) -> Note {
        let notes = self.store.notes("").unwrap();
        notes
            .into_iter()
            .find(|note| note.title == title)
            .unwrap_or_else(|| panic!("no note “{title}”"))
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    }
    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn files(&self) -> Vec<String> {
        fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    out.push(format!("{}/", path.strip_prefix(root).unwrap().display()));
                    walk(&path, root, out);
                } else {
                    out.push(path.strip_prefix(root).unwrap().display().to_string());
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &self.root, &mut out);
        out.retain(|path| path != ".flowstate");
        out.sort();
        out
    }
}

#[test]
fn notes_become_readable_files_in_their_folders() {
    let mut s = setup();
    s.store.create_folder("Physics", None).unwrap();
    let physics = s.store.folders().unwrap()[0].id;
    s.store.create_folder("Labs 1/2", Some(physics)).unwrap();
    let labs = s.store.folders().unwrap();
    let labs = labs.iter().find(|f| f.name == "Labs 1/2").unwrap().id;
    s.note("Ohm: U = R·I?", "one", Some(labs));
    s.note("Same", "two", None);
    s.note("Same", "three", None);
    s.note("..hidden", "four", None);
    s.note("con", "five", None);
    assert_eq!(s.link().files, 5);
    assert_eq!(
        s.files(),
        [
            "Physics/",
            "Physics/Labs 1-2/",
            "Physics/Labs 1-2/Ohm- U = R·I-.md",
            "Same 2.md",
            "Same.md",
            "_.hidden.md",
            "_con.md"
        ]
    );
    s.quiet();
}

#[test]
fn edits_travel_both_ways() {
    let mut s = setup();
    let note = s.note("Essay", "first", None);
    s.link();
    // From the note to the file.
    let note = s
        .store
        .save_note(&Note {
            content: "second".into(),
            ..note
        })
        .unwrap();
    s.sync();
    assert_eq!(s.read("Essay.md"), "second");
    // From the file to the note; what it replaces stays in the history.
    s.write("Essay.md", "written elsewhere");
    assert_eq!(s.sync().notes, 1);
    let now = s.store.note(note.id).unwrap();
    assert_eq!(now.content, "written elsewhere");
    assert_eq!(s.store.versions(note.id).unwrap()[0].content, "second");
    s.quiet();
    // Saving a file without changing it is not an edit.
    s.write("Essay.md", "written elsewhere");
    s.quiet();
    assert_eq!(s.store.note(note.id).unwrap().revision, now.revision);
}

#[test]
fn when_both_sides_changed_both_texts_survive() {
    let mut s = setup();
    let note = s.note("Essay", "start", None);
    s.link();
    s.store
        .save_note(&Note {
            content: "mine".into(),
            ..note
        })
        .unwrap();
    s.write("Essay.md", "theirs, and longer");
    let report = s.sync();
    assert_eq!(report.conflicts.len(), 1);
    assert_eq!(s.titled("Essay").content, "mine");
    assert_eq!(s.read("Essay.md"), "mine");
    assert_eq!(s.titled(&report.conflicts[0]).content, "theirs, and longer");
    assert!(report.summary().unwrap().contains("both changed"));
    s.quiet();
}

#[test]
fn new_renamed_and_moved_files_keep_their_note() {
    let mut s = setup();
    s.link();
    s.write("Course/Week 1/Kirchhoff.md", "currents add up to zero");
    s.write(".obsidian/plugin.md", "not a note");
    s.write("picture.png", "not a note either");
    assert_eq!(s.sync().notes, 1);
    let note = s.titled("Kirchhoff");
    assert_eq!(s.store.folders().unwrap().len(), 2);
    fs::create_dir(s.root.join("Archive")).unwrap();
    fs::rename(
        s.root.join("Course/Week 1/Kirchhoff.md"),
        s.root.join("Archive/Kirchhoff laws.md"),
    )
    .unwrap();
    s.sync();
    let moved = s.store.note(note.id).unwrap();
    assert_eq!(moved.title, "Kirchhoff laws");
    let folders = s.store.folders().unwrap();
    let archive = folders.iter().find(|f| f.name == "Archive").unwrap();
    assert_eq!(moved.folder_id, Some(archive.id));
    s.quiet();
    // Renaming in the app moves the file and leaves no empty folder behind.
    s.store
        .save_note(&Note {
            title: "Laws".into(),
            folder_id: None,
            ..moved
        })
        .unwrap();
    s.sync();
    assert!(!s.root.join("Archive").exists());
    assert_eq!(s.read("Laws.md"), "currents add up to zero");
    s.quiet();
}

#[test]
fn renaming_a_folder_moves_its_files() {
    let mut s = setup();
    s.store.create_folder("Physics", None).unwrap();
    let mut folder = s.store.folders().unwrap()[0].clone();
    s.note("Ohm", "U = RI", Some(folder.id));
    s.link();
    folder.name = "Circuits".into();
    s.store.update_folder(&folder).unwrap();
    s.sync();
    assert_eq!(s.files(), ["Circuits/", "Circuits/Ohm.md"]);
    s.quiet();
}

#[test]
fn deletions_go_through_the_trash() {
    let mut s = setup();
    let first = s.note("First", "1", None);
    s.note("Second", "2", None);
    s.note("Third", "3", None);
    s.link();
    fs::remove_file(s.root.join("First.md")).unwrap();
    assert_eq!(s.sync().trashed, 1);
    let trash = s.store.trashed_notes().unwrap();
    assert_eq!(trash[0].id, first.id);
    // Restoring the note brings its file back.
    s.store.restore_note(first.id, trash[0].revision).unwrap();
    s.sync();
    assert_eq!(s.read("First.md"), "1");
    // Deleting a note in the app removes its file, unless that was just edited.
    let second = s.titled("Second");
    s.store.delete_note(second.id, second.revision).unwrap();
    let third = s.titled("Third");
    s.store.delete_note(third.id, third.revision).unwrap();
    s.write("Third.md", "3, with more to say");
    s.sync();
    assert_eq!(s.files(), ["First.md", "Third.md"]);
    assert_eq!(s.titled("Third").content, "3, with more to say");
    s.quiet();
}

#[test]
fn accidents_never_delete_notes() {
    let mut s = setup();
    for index in 0..12 {
        s.note(&format!("Note {index}"), "text", None);
    }
    s.link();
    // Another program empties the folder.
    for index in 0..12 {
        fs::remove_file(s.root.join(format!("Note {index}.md"))).unwrap();
    }
    let report = s.sync();
    assert_eq!((report.restored, report.trashed), (12, 0));
    assert_eq!(s.files().len(), 12);
    // A crash leaves a file without its text.
    s.write("Note 3.md", "");
    s.sync();
    assert_eq!(s.read("Note 3.md"), "text");
    assert_eq!(s.titled("Note 3").content, "text");
    s.quiet();
    // The drive is not mounted: its empty mount point is not an empty notes folder.
    fs::rename(&s.root, s.root.with_extension("away")).unwrap();
    fs::create_dir(&s.root).unwrap();
    let error = s.store.sync_folder().unwrap_err().to_string();
    assert!(error.contains("not available"), "{error}");
    assert_eq!(s.store.notes("").unwrap().len(), 12);
    assert!(s.files().is_empty());
}

#[test]
fn choosing_a_folder_again_duplicates_nothing() {
    let mut s = setup();
    s.write("Physics/Ohm.md", "U = RI");
    s.write("Reading list.md", "- a book");
    s.note("Reading list", "- a book", None);
    s.note("Reading list", "- another book", None);
    s.link();
    assert_eq!(s.store.notes("").unwrap().len(), 3);
    s.quiet();
    s.store.set_notes_folder(None).unwrap();
    assert_eq!(s.store.sync_folder().unwrap(), None);
    assert_eq!(s.files().len(), 4, "the files stay");
    s.link();
    assert_eq!(s.store.notes("").unwrap().len(), 3);
    s.quiet();
}

#[test]
fn files_that_are_not_text_are_left_alone() {
    let mut s = setup();
    fs::write(s.root.join("binary.md"), [0xff, 0xfe, 0x00]).unwrap();
    let note = s.note("Fine", "text", None);
    assert_eq!(s.link().skipped, 1);
    fs::write(s.root.join("Fine.md"), [0xff, 0xfe, 0x00, 0x01]).unwrap();
    s.sync();
    assert_eq!(s.store.note(note.id).unwrap().content, "text");
    assert_eq!(fs::read(s.root.join("binary.md")).unwrap(), [0xff, 0xfe, 0]);
    assert!(s.store.set_notes_folder(Some("/".as_ref())).is_err());
}
