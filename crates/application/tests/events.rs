use focusflow_application::{Command, Event, Service};
use focusflow_domain::Note;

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
}

#[test]
fn failed_form_returns_original_input_and_no_success_receipt() {
    use focusflow_application::Form;
    use focusflow_domain::{Task, study::Reading};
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
    let form = Form::Folder("Physics".into());
    let events = service.execute(Command::SubmitForm(form.clone())).unwrap();
    assert!(matches!(events.last(), Some(Event::FormSaved(saved)) if saved == &form));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Workspace(w) if w.folders.len() == 1))
    );
}

#[test]
fn worker_failures_identify_the_operation_without_masking_the_next_save() {
    use focusflow_application::{Operation, Worker};
    use focusflow_domain::Task;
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
