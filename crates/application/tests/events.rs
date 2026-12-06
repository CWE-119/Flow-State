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
