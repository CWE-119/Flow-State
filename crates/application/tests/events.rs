use flowstate_application::{Command, Event, Service};
use flowstate_domain::{Note, Workspace};

/// The workspace a refresh carries, with only the changed notes if it lists just those.
fn refreshed(event: &Event) -> Option<Workspace> {
    match event {
        Event::Workspace(workspace) => Some(workspace.clone()),
        Event::WorkspaceChanged { rest, notes, .. } => Some(Workspace {
            notes: notes.clone(),
            ..rest.clone()
        }),
        _ => None,
    }
}

#[test]
fn autosave_returns_only_changed_note_and_refresh_remains_consistent() {
    let dir = tempfile::tempdir().unwrap();
    let mut service = Service::open(&dir.path().join("workspace.db")).unwrap();
    let events = service
        .execute(Command::SaveNote(Note {
            title: "Autosave".into(),
            content: "First draft".into(),
            ..Default::default()
        }))
        .unwrap();
    assert_eq!(
        events.len(),
        1,
        "Autosave must not reload the entire workspace"
    );
    let Event::NoteSaved(mut saved) = events[0].clone() else {
        panic!("Expected saved note")
    };
    saved.content = "Second draft".into();
    service.execute(Command::SaveNote(saved.clone())).unwrap();
    let events = service.execute(Command::Refresh).unwrap();
    let Event::Workspace(workspace) = &events[0] else {
        panic!("Expected workspace")
    };
    assert_eq!(workspace.notes.len(), 1);
    assert_eq!(workspace.notes[0].content, "Second draft");
    assert_eq!(workspace.notes[0].revision, saved.revision + 1);
    let found = service.execute(Command::Search("Second".into())).unwrap();
    assert!(
        matches!(found.as_slice(), [Event::Search { query, ids }] if query == "Second" && ids == &[saved.id])
    );
}

#[test]
fn failed_form_returns_original_input_and_no_success_receipt() {
    use flowstate_application::Form;
    use flowstate_domain::{Task, study::Reading};
    let dir = tempfile::tempdir().unwrap();
    let mut service = Service::open(&dir.path().join("workspace.db")).unwrap();
    for form in [
        Form::Task(Task {
            title: "Keep typed text".into(),
            due_date: "invalid".into(),
            priority: "medium".into(),
            repeat_type: "none".into(),
            ..Default::default()
        }),
        Form::Reading(Reading {
            title: "Keep paper".into(),
            url: "https://example.com".into(),
            workspace_id: "missing".into(),
            ..Default::default()
        }),
    ] {
        let events = service.execute(Command::SubmitForm(form.clone())).unwrap();
        assert!(
            matches!(&events[..], [Event::FormFailed { form: submitted, .. }] if submitted == &form)
        );
    }
    let form = Form::Folder {
        name: "Physics".into(),
        parent: None,
    };
    let events = service.execute(Command::SubmitForm(form.clone())).unwrap();
    assert!(matches!(events.last(), Some(Event::FormSaved(saved)) if saved == &form));
    assert!(
        events
            .iter()
            .any(|event| refreshed(event).is_some_and(|w| w.folders.len() == 1))
    );
}

#[test]
fn worker_failures_identify_the_operation_without_masking_the_next_save() {
    use flowstate_application::{Operation, Worker};
    use flowstate_domain::Task;
    use std::time::Duration;
    let dir = tempfile::tempdir().unwrap();
    let worker = Worker::spawn(dir.path().join("workspace.db"), || {});
    while !matches!(
        worker.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::Ready
    ) {}
    worker
        .commands
        .send(Command::SaveTask(Task::default()))
        .unwrap();
    worker
        .commands
        .send(Command::SaveNote(Note {
            title: "Still saving".into(),
            ..Default::default()
        }))
        .unwrap();
    assert!(matches!(
        worker.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::CommandFailed {
            operation: Operation::Other,
            ..
        }
    ));
    assert!(
        matches!(worker.events.recv_timeout(Duration::from_secs(5)).unwrap(), Event::NoteSaved(note) if note.title == "Still saving")
    );
}

#[test]
fn legacy_board_opens_as_copy_and_native_copy_reopens_for_update() {
    use flowstate_domain::Drawing;
    use flowstate_storage::Store;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let mut store = Store::open(&path).unwrap();
    let original = r##"[{"id":"text-1","type":"text","text":"Lab results","fontSize":20,"fill":"#222222","x":30,"y":70}]"##;
    let original_id = store
        .save_drawing(&Drawing {
            id: 0,
            title: "Lab board".into(),
            data: original.into(),
        })
        .unwrap();
    let mut service = Service::open(&path).unwrap();
    let events = service.execute(Command::OpenDrawing(original_id)).unwrap();
    let [
        Event::DrawingOpened {
            board,
            legacy: true,
            ..
        },
    ] = events.as_slice()
    else {
        panic!("Legacy drawing should open as an editable copy");
    };
    let mut board = board.clone();
    board.objects[0].position = [80., 95.];
    let events = service
        .execute(Command::SaveDrawing {
            id: 0,
            title: "Lab board (native copy)".into(),
            board: board.clone(),
        })
        .unwrap();
    let [Event::DrawingSaved(summary)] = events.as_slice() else {
        panic!("Saving a board should return its summary only");
    };
    assert_ne!(summary.id, original_id);
    assert_eq!(store.drawing(original_id).unwrap().data, original);
    let events = service.execute(Command::OpenDrawing(summary.id)).unwrap();
    assert!(
        matches!(events.as_slice(), [Event::DrawingOpened { board: reopened, legacy: false, .. }] if reopened == &board)
    );
    service
        .execute(Command::SaveDrawing {
            id: summary.id,
            title: "Lab board revised".into(),
            board,
        })
        .unwrap();
    let workspace = store.workspace().unwrap();
    assert_eq!(workspace.drawings.len(), 2);
    assert_eq!(workspace.drawings[0].title, "Lab board revised");
}

#[test]
fn nested_folder_form_preserves_parent_and_rejects_missing_destination() {
    use flowstate_application::Form;
    let dir = tempfile::tempdir().unwrap();
    let mut service = Service::open(&dir.path().join("workspace.db")).unwrap();
    let events = service
        .execute(Command::CreateFolder {
            name: "Course".into(),
            parent: None,
        })
        .unwrap();
    let [Event::Workspace(workspace)] = events.as_slice() else {
        panic!("Expected folder in workspace");
    };
    let parent = workspace.folders[0].id;
    let events = service
        .execute(Command::SubmitForm(Form::Folder {
            name: "Lectures".into(),
            parent: Some(parent),
        }))
        .unwrap();
    assert!(events.iter().filter_map(refreshed).any(|workspace| {
        workspace
            .folders
            .iter()
            .any(|folder| folder.name == "Lectures" && folder.parent_id == Some(parent))
    }));
    let missing = Form::Folder {
        name: "Invalid destination".into(),
        parent: Some(parent + 1000),
    };
    let events = service
        .execute(Command::SubmitForm(missing.clone()))
        .unwrap();
    assert!(matches!(events.as_slice(), [Event::FormFailed {form,..}] if form==&missing));
}

#[test]
fn backlinks_follow_real_wiki_links_and_exclude_trash_and_code() {
    let dir = tempfile::tempdir().unwrap();
    let mut service = Service::open(&dir.path().join("workspace.db")).unwrap();
    let mut save = |title: &str, content: &str| {
        let events = service
            .execute(Command::SaveNote(Note {
                title: title.into(),
                content: content.into(),
                ..Default::default()
            }))
            .unwrap();
        let [Event::NoteSaved(note)] = events.as_slice() else {
            panic!("Expected note save")
        };
        note.clone()
    };
    let source = save("Lab", "## Results");
    let linked = save("Review", "See [[Physics/Lab#Results|last week]].");
    save("Syntax example", "`[[Lab]]`");
    let removed = save("Deleted", "[[Lab]]");
    service
        .execute(Command::DeleteNote {
            id: removed.id,
            revision: removed.revision,
        })
        .unwrap();
    let events = service
        .execute(Command::Backlinks {
            id: source.id,
            title: source.title,
            full: "Physics/Lab".into(),
        })
        .unwrap();
    assert!(
        matches!(events.as_slice(),[Event::Backlinks{id,notes}] if *id==source.id && notes==&[(linked.id,linked.title)])
    );
}

#[test]
fn a_project_creates_its_folder_and_notes_and_opens_the_chosen_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut service = Service::open(&dir.path().join("workspace.db")).unwrap();
    // A folder with the same name elsewhere must not be mistaken for the new one.
    service
        .execute(Command::CreateFolder {
            name: "Course".into(),
            parent: None,
        })
        .unwrap();
    let events = service
        .execute(Command::CreateProject {
            name: "Bracket".into(),
            parent: None,
            notes: vec![
                ("Requirements".into(), "# Requirements".into()),
                ("CAD model".into(), "```openscad\ncube(10);\n```".into()),
            ],
            open: 1,
        })
        .unwrap();
    let [first, Event::OpenNote(opened), Event::Info(info)] = events.as_slice() else {
        panic!("Expected workspace, open and info events, got {events:?}");
    };
    let workspace = refreshed(first).expect("workspace");
    let folder = workspace
        .folders
        .iter()
        .find(|f| f.name == "Bracket")
        .expect("project folder");
    let notes: Vec<_> = workspace
        .notes
        .iter()
        .filter(|n| n.folder_id == Some(folder.id))
        .collect();
    assert_eq!(notes.len(), 2);
    let cad = notes.iter().find(|n| n.title == "CAD model").unwrap();
    assert_eq!(*opened, cad.id);
    assert!(info.contains("2 notes"), "{info}");
}

#[test]
fn the_worker_follows_the_notes_folder_on_its_own() {
    use flowstate_application::Worker;
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Notes");
    std::fs::create_dir(&root).unwrap();
    let worker = Worker::spawn(dir.path().join("workspace.db"), || {});
    let wait = |what: &str, wanted: &mut dyn FnMut(&Event) -> bool| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(12) {
            if let Ok(event) = worker.events.recv_timeout(Duration::from_millis(100))
                && wanted(&event)
            {
                return;
            }
        }
        panic!("no {what}");
    };
    worker
        .commands
        .send(Command::SetNotesFolder(Some(root.clone())))
        .unwrap();
    wait("folder", &mut |event| {
        matches!(
            event,
            Event::NotesFolder {
                path: Some(_),
                problem: None
            }
        )
    });
    std::fs::write(root.join("Outside.md"), "written by another program").unwrap();
    wait("imported note", &mut |event| {
        refreshed(event).is_some_and(|w| w.notes.iter().any(|note| note.title == "Outside"))
    });
    worker
        .commands
        .send(Command::SaveNote(Note {
            title: "Inside".into(),
            content: "written here".into(),
            ..Default::default()
        }))
        .unwrap();
    let start = Instant::now();
    while std::fs::read_to_string(root.join("Inside.md"))
        .ok()
        .as_deref()
        != Some("written here")
    {
        assert!(start.elapsed() < Duration::from_secs(12), "no file");
        std::thread::sleep(Duration::from_millis(50));
    }
    // The marker is gone, as with an unmounted drive: say so once and touch nothing.
    std::fs::remove_file(root.join(".flowstate")).unwrap();
    wait("warning", &mut |event| {
        matches!(
            event,
            Event::NotesFolder {
                problem: Some(_),
                ..
            }
        )
    });
}
