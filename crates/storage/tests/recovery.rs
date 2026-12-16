use flowstate_domain::{Note, study::Project};
use flowstate_storage::Store;
use rusqlite::{Connection, params};
#[test]
fn trash_preserves_relationships_blocks_stale_writes_and_survives_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let mut store = Store::open(&path).unwrap();
    let first = store
        .save_note(&Note {
            title: "Physics".into(),
            content: "Searchable derivation".into(),
            ..Default::default()
        })
        .unwrap();
    let mut edit = first.clone();
    edit.content.push_str(" with evidence");
    let note = store.save_note(&edit).unwrap();
    store
        .save_project(&Project {
            id: "course".into(),
            name: "Physics".into(),
            kind: "course".into(),
            ..Default::default()
        })
        .unwrap();
    store.link_note("course", note.id).unwrap();
    store
        .create_card("Why?", "Evidence", Some(note.id))
        .unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO annotations(noteId,data) VALUES(?1,?2)",
        params![note.id.to_string(), r#"{"strokes":[1,2,3]}"#],
    )
    .unwrap();
    store
        .save_draft(&Note {
            content: "Unsaved draft".into(),
            ..note.clone()
        })
        .unwrap();
    assert!(store.delete_note(note.id, first.revision).is_err());
    store.delete_note(note.id, note.revision).unwrap();
    assert!(store.notes("").unwrap().is_empty());
    assert!(store.notes("Searchable").unwrap().is_empty());
    assert!(store.search_note_ids("Searchable").unwrap().is_empty());
    assert!(store.note(note.id).is_err());
    assert!(store.bundle(&[note.id]).is_err());
    assert!(store.save_note(&note).is_err());
    assert!(store.save_draft(&note).is_err());
    assert!(store.drafts().unwrap().is_empty());
    let trashed = store.trashed_notes().unwrap().remove(0);
    assert_eq!(trashed.revision, note.revision + 1);
    assert!(store.restore_note(note.id, note.revision).is_err());
    let backup = dir.path().join("backup.db");
    store.backup(&backup).unwrap();
    drop(store);
    let mut restored = Store::open(&backup).unwrap();
    let live = restored.restore_note(note.id, trashed.revision).unwrap();
    assert_eq!(live.content, note.content);
    assert_eq!(live.revision, note.revision + 2);
    assert_eq!(restored.versions(note.id).unwrap().len(), 1);
    assert_eq!(restored.project_notes("course").unwrap(), [note.id]);
    assert_eq!(
        restored.workspace().unwrap().cards[0].note_id,
        Some(note.id)
    );
    assert_eq!(restored.drafts().unwrap()[0].content, "Unsaved draft");
    assert_eq!(
        restored.bundle(&[note.id]).unwrap().notes[0].annotations,
        Some(serde_json::json!({"strokes":[1,2,3]}))
    );
    assert!(restored.restore_note(note.id, trashed.revision).is_err());
    restored.check().unwrap();
}

#[test]
fn note_flags_change_without_touching_content_and_reject_stale_revisions() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("workspace.db")).unwrap();
    let note = store
        .save_note(&Note {
            title: "Kirchhoff".into(),
            content: "Loop rule".into(),
            tags: "circuits, exam".into(),
            ..Default::default()
        })
        .unwrap();
    let pinned = store
        .set_note_flags(note.id, note.revision, true, true)
        .unwrap();
    assert!(pinned.pinned && pinned.important);
    assert_eq!(pinned.revision, note.revision + 1);
    assert_eq!(
        (pinned.content.as_str(), pinned.tags.as_str()),
        ("Loop rule", "circuits, exam")
    );
    assert!(
        store
            .set_note_flags(note.id, note.revision, false, false)
            .is_err()
    );
    let unchanged = store
        .set_note_flags(pinned.id, pinned.revision, true, true)
        .unwrap();
    assert_eq!(unchanged.revision, pinned.revision);
}
