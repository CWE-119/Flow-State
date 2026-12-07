use focusflow_domain::{Folder, GlossaryTerm, Note};
use focusflow_storage::Store;
use std::fs;

#[test]
fn nested_vault_round_trips_text_and_annotation_ids() {
    let dir = tempfile::tempdir().unwrap();
    let import = dir.path().join("react-export");
    let chapter = import.join("Physics").join("Waves");
    fs::create_dir_all(&chapter).unwrap();
    fs::write(chapter.join("Frequency.md"), "## Frequency\n\n$λ f=v$\n").unwrap();
    fs::write(
        chapter.join("Frequency.annotations.json"),
        r#"{"noteId":"old","version":2,"annotations":[{"type":"text","text":"check units"}]}"#,
    )
    .unwrap();
    let mut first = Store::open(&dir.path().join("native.db")).unwrap();
    let note_id = first
        .import_markdown(std::slice::from_ref(&import))
        .unwrap()[0];
    let saved = first.note(note_id).unwrap();
    assert_eq!(saved.title, "Frequency");
    let folders = first.folders().unwrap();
    let leaf = folders
        .iter()
        .find(|folder| folder.name == "Waves")
        .unwrap();
    assert_eq!(saved.folder_id, Some(leaf.id));
    assert_eq!(
        leaf.parent_id,
        Some(
            folders
                .iter()
                .find(|folder| folder.name == "Physics")
                .unwrap()
                .id
        )
    );
    assert_eq!(
        first.bundle(&[note_id]).unwrap().notes[0]
            .annotations
            .as_ref()
            .unwrap()["noteId"],
        note_id.to_string()
    );
    first.import_markdown(&[import]).unwrap();
    assert!(
        first
            .notes("")
            .unwrap()
            .iter()
            .any(|note| note.title == "Frequency 2")
    );
    let export = dir.path().join("native-export");
    first.export_markdown(&[note_id], &export).unwrap();
    let mut reopened = Store::open(&dir.path().join("reopened.db")).unwrap();
    let imported = reopened.import_markdown(&[export]).unwrap()[0];
    assert_eq!(reopened.note(imported).unwrap().content, saved.content);
    assert_eq!(reopened.folders().unwrap().len(), 2);
    assert_eq!(
        reopened.bundle(&[imported]).unwrap().notes[0]
            .annotations
            .as_ref()
            .unwrap()["annotations"][0]["text"],
        "check units"
    );
}

#[test]
fn folders_can_be_reordered_and_removed_with_recoverable_content() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("work.db")).unwrap();
    store.create_folder("A", None).unwrap();
    store.create_folder("B", None).unwrap();
    let folders = store.folders().unwrap();
    let (a, b) = (folders[0].id, folders[1].id);
    store.shift_folder(b, false).unwrap();
    assert_eq!(store.folders().unwrap()[0].id, b);
    store.create_folder("Child", Some(a)).unwrap();
    let child = store
        .folders()
        .unwrap()
        .into_iter()
        .find(|folder| folder.parent_id == Some(a))
        .unwrap()
        .id;
    assert!(
        store
            .update_folder(&Folder {
                id: a,
                name: "A".into(),
                parent_id: Some(child),
                ..Default::default()
            })
            .is_err()
    );
    let note = store
        .save_note(&Note {
            title: "Lab".into(),
            folder_id: Some(child),
            important: true,
            ..Default::default()
        })
        .unwrap();
    store.mark_note_viewed(note.id).unwrap();
    assert!(!store.note(note.id).unwrap().last_viewed_at.is_empty());
    store.save_draft(&note).unwrap();
    assert_eq!(store.remove_folder(a).unwrap(), [note.id]);
    assert!(store.drafts().unwrap().is_empty());
    let trashed = store.trashed_notes().unwrap().pop().unwrap();
    assert!(
        store
            .restore_note(trashed.id, trashed.revision)
            .unwrap()
            .important
    );
    assert_eq!(store.note(note.id).unwrap().folder_id, None);
    assert_eq!(store.drafts().unwrap()[0].folder_id, None);
}

#[test]
fn glossary_cards_keep_the_definition_after_term_removal() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("definitions.db")).unwrap();
    store
        .save_glossary_term(&GlossaryTerm {
            id: String::new(),
            term: "Period".into(),
            description: "Time for one cycle".into(),
        })
        .unwrap();
    let term = store.glossary().unwrap().pop().unwrap();
    store.create_glossary_card(&term.id).unwrap();
    store.remove_glossary_term(&term.id).unwrap();
    assert_eq!(
        store.workspace().unwrap().cards[0].answer,
        "Time for one cycle"
    );
}

#[test]
fn react_annotation_documents_keep_geometry_and_reject_stale_saves() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("annotations.db")).unwrap();
    let note = store
        .save_note(&Note {
            title: "Lab".into(),
            ..Default::default()
        })
        .unwrap();
    let layer = serde_json::json!({
        "version": 2,
        "canvas": {"width": 780, "height": 1200},
        "annotations": [{"id":"mark", "type":"stroke", "points":[10,15,20,25], "strokeWidth":6, "opacity":0.3}]
    });
    let token = store
        .save_annotations(note.id, None, layer.clone())
        .unwrap();
    let (loaded_token, mut loaded) = store.annotations(note.id).unwrap().unwrap();
    assert_eq!(loaded_token, token);
    assert_eq!(loaded["annotations"], layer["annotations"]);
    loaded["annotations"][0]["locked"] = true.into();
    let updated = store
        .save_annotations(note.id, Some(&token), loaded)
        .unwrap();
    assert_ne!(updated, token);
    assert!(
        store
            .save_annotations(note.id, Some(&token), layer)
            .is_err()
    );
    assert_eq!(
        store.annotations(note.id).unwrap().unwrap().1["annotations"][0]["locked"],
        true
    );
}

#[test]
fn study_links_and_card_edits_keep_underlying_data_and_review_schedule() {
    use focusflow_domain::{
        Card,
        study::{Project, StudyItem, StudyLink},
    };
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("study.db")).unwrap();
    store
        .save_project(&Project {
            id: "lab".into(),
            name: "Lab course".into(),
            kind: "course".into(),
            ..Default::default()
        })
        .unwrap();
    let note = store
        .save_note(&Note {
            title: "Cycles".into(),
            ..Default::default()
        })
        .unwrap();
    store
        .set_study_link("lab", &StudyLink::Note(note.id), true)
        .unwrap();
    store
        .save_focus_session(120, None, Some((note.id, &note.title)))
        .unwrap();
    let session = store.focus_sessions(None).unwrap().pop().unwrap();
    assert_eq!(session.title, "Focus session: Cycles");
    store
        .set_study_link("lab", &StudyLink::Session(session.id), true)
        .unwrap();
    assert_eq!(
        store.project_resources("lab").unwrap().sessions,
        [session.id]
    );
    store
        .save_card(&Card {
            question: "How long?".into(),
            answer: "One cycle".into(),
            note_id: Some(note.id),
            workspace_id: Some("lab".into()),
            ..Default::default()
        })
        .unwrap();
    let mut card = store.workspace().unwrap().cards.pop().unwrap();
    let due = card.due_at.clone();
    card.question = "What is a period?".into();
    store.save_card(&card).unwrap();
    assert!(store.save_card(&card).is_err());
    store
        .remove_study_item(&StudyItem::Workspace("lab".into()))
        .unwrap();
    let snapshot = store.workspace().unwrap();
    assert_eq!(snapshot.notes[0].id, note.id);
    assert_eq!(snapshot.sessions, 1);
    assert_eq!(snapshot.cards[0].due_at, due);
    assert_eq!(snapshot.cards[0].workspace_id, None);
}
