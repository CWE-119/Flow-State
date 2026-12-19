use flowstate_domain::*;
use flowstate_storage::{Store, migrate_copy};
use rusqlite::Connection;
fn note(title: &str, content: &str) -> Note {
    Note {
        title: title.into(),
        content: content.into(),
        ..Default::default()
    }
}
#[test]
fn revisions_search_and_recovery_survive_restart() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("work.db");
    let mut store = Store::open(&path).unwrap();
    let first = store
        .save_note(&note("First", "hello 🦀\n  +---+\n  | x |\n"))
        .unwrap();
    let mut edited = first.clone();
    edited.content.push_str("searchable token");
    let saved = store.save_note(&edited).unwrap();
    assert_eq!(saved.revision, 2);
    assert!(store.save_note(&first).is_err());
    assert_eq!(store.notes("searchable").unwrap().len(), 1);
    assert_eq!(store.versions(first.id).unwrap()[0].content, first.content);
    edited.content = "unsaved work".into();
    store.save_draft(&edited).unwrap();
    drop(store);
    let store = Store::open(&path).unwrap();
    assert_eq!(store.drafts().unwrap()[0].content, "unsaved work");
    store.check().unwrap();
}
#[test]
fn migration_preserves_unknown_tables_and_wal_without_overwriting_source() {
    let d = tempfile::tempdir().unwrap();
    let source = d.path().join("old.db");
    let target = d.path().join("new.db");
    let mut original = Store::open(&source).unwrap();
    let n = original
        .save_note(&note("Legacy", "Keep this exactly\n  │\n"))
        .unwrap();
    let extra = Connection::open(&source).unwrap();
    extra.execute_batch("CREATE TABLE future_records(id INTEGER, data BLOB); INSERT INTO future_records VALUES(7,x'010203');").unwrap();
    let report = migrate_copy(&source, &target).unwrap();
    assert_eq!(report.table_rows["future_records"], 1);
    let mut migrated = Store::open(&target).unwrap();
    assert_eq!(migrated.note(n.id).unwrap(), n);
    let mut changed = n.clone();
    changed.content = "New version only".into();
    migrated.save_note(&changed).unwrap();
    assert_eq!(original.note(n.id).unwrap().content, n.content);
    assert!(migrate_copy(&source, &target).is_err());
    assert_eq!(
        Connection::open(&target)
            .unwrap()
            .query_row("SELECT data FROM future_records", [], |r| r
                .get::<_, Vec<u8>>(0))
            .unwrap(),
        [1, 2, 3]
    );
}
#[test]
fn sharing_remaps_ids_and_is_atomic_on_conflicts() {
    let d = tempfile::tempdir().unwrap();
    let mut a = Store::open(&d.path().join("a.db")).unwrap();
    let mut b = Store::open(&d.path().join("b.db")).unwrap();
    a.save_note(&note("Skip", "not selected")).unwrap();
    let n = a.save_note(&note("Diagram", "  A --> B\n\n")).unwrap();
    let bundle = a.bundle(&[n.id]).unwrap();
    let ids = b.import_bundle(&bundle).unwrap();
    assert_ne!(ids[0], n.id);
    assert_eq!(b.note(ids[0]).unwrap().content, n.content);
    let mut conflict = bundle.clone();
    conflict.notes.insert(
        0,
        SharedNote {
            original_id: 99,
            title: "New".into(),
            content: "must roll back".into(),
            tags: String::new(),
            stage: KnowledgeStage::Captured,
            annotations: None,
        },
    );
    assert!(b.import_bundle(&conflict).is_err());
    assert_eq!(b.notes("").unwrap().len(), 1);
}
#[test]
fn recurrence_creates_exactly_one_next_occurrence() {
    let d = tempfile::tempdir().unwrap();
    let mut s = Store::open(&d.path().join("work.db")).unwrap();
    s.save_task(&Task {
        title: "Read".into(),
        priority: "medium".into(),
        due_date: "2026-12-06".into(),
        repeat_type: "daily".into(),
        ..Default::default()
    })
    .unwrap();
    let mut t = s.workspace().unwrap().tasks[0].clone();
    t.completed = true;
    s.save_task(&t).unwrap();
    s.save_task(&t).unwrap();
    t.completed = false;
    s.save_task(&t).unwrap();
    t.completed = true;
    s.save_task(&t).unwrap();
    let tasks = s.workspace().unwrap().tasks;
    assert_eq!(tasks.len(), 2);
    assert!(tasks.iter().any(|t| t.due_date == "2026-12-07"));
}
#[test]
fn backup_is_independent_and_export_refuses_overwrite() {
    let d = tempfile::tempdir().unwrap();
    let mut s = Store::open(&d.path().join("work.db")).unwrap();
    let n = s.save_note(&note("../../unsafe", "hello")).unwrap();
    let backup = d.path().join("backup.db");
    s.backup(&backup).unwrap();
    assert!(s.backup(&backup).is_err());
    assert_eq!(Store::open(&backup).unwrap().notes("").unwrap().len(), 1);
    let export = d.path().join("export");
    s.export_markdown(&[n.id], &export).unwrap();
    assert!(export.join(format!("note-{}.md", n.id)).is_file());
    assert!(s.export_markdown(&[n.id], &export).is_err());
}

#[test]
fn legacy_source_is_rejected_until_explicitly_copied() {
    let d = tempfile::tempdir().unwrap();
    let source = d.path().join("legacy.db");
    let destination = d.path().join("native.db");
    let db = Connection::open(&source).unwrap();
    db.execute_batch(include_str!("../src/legacy.sql")).unwrap();
    db.execute(
        "INSERT INTO notes(title,content) VALUES('Original','Do not modify')",
        [],
    )
    .unwrap();
    drop(db);
    let before = std::fs::read(&source).unwrap();
    assert!(Store::open(&source).is_err());
    migrate_copy(&source, &destination).unwrap();
    assert_eq!(std::fs::read(&source).unwrap(), before);
    assert_eq!(
        Store::open(&destination).unwrap().notes("").unwrap()[0].title,
        "Original"
    );
}
#[test]
fn calendar_sync_is_atomic_and_removes_cancelled_items_only_from_its_scope() {
    let d = tempfile::tempdir().unwrap();
    let mut s = Store::open(&d.path().join("work.db")).unwrap();
    let a = Deadline {
        id: "a".into(),
        title: "Exam".into(),
        source: "google".into(),
        end: "2026-12-10".into(),
        ..Default::default()
    };
    let b = Deadline {
        id: "b".into(),
        title: "Lab".into(),
        source: "canvas".into(),
        end: "2026-12-11".into(),
        ..Default::default()
    };
    s.import_deadlines("google:one", std::slice::from_ref(&a))
        .unwrap();
    s.import_deadlines("canvas:school", std::slice::from_ref(&b))
        .unwrap();
    let mut invalid = a.clone();
    invalid.end = "bad date".into();
    assert!(s.import_deadlines("google:one", &[invalid]).is_err());
    assert_eq!(s.deadlines().unwrap().len(), 2);
    s.import_deadlines("google:one", &[]).unwrap();
    let remaining = s.deadlines().unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, "b");
}
#[test]
fn study_plans_persist_and_focus_time_uses_legacy_minutes() {
    let d = tempfile::tempdir().unwrap();
    let mut s = Store::open(&d.path().join("work.db")).unwrap();
    s.save_project(&study::Project {
        id: "course".into(),
        name: "Engineering".into(),
        kind: "course".into(),
        description: "Mechanics".into(),
    })
    .unwrap();
    let end = (chrono::Local::now().date_naive() + chrono::Duration::days(3)).to_string();
    s.plan_study("course", None, "Exam preparation", &end, 90, 60)
        .unwrap();
    let (_, steps, _) = s.learning().unwrap();
    assert_eq!(steps.iter().map(|s| s.minutes).sum::<i64>(), 90);
    assert!(
        s.plan_study("course", None, "Too much", &end, 120, 60)
            .is_err()
    );
    assert_eq!(s.learning().unwrap().1.len(), steps.len());
    s.save_session(1500).unwrap();
    assert_eq!(s.workspace().unwrap().focus_minutes, 25);
    assert_eq!(s.activity().unwrap()[0].minutes, 25);
}

#[test]
fn focus_sessions_are_attributed_atomically_and_measured_separately_from_plans() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("workspace.db")).unwrap();
    store
        .save_project(&study::Project {
            id: "physics".into(),
            name: "Physics".into(),
            kind: "course".into(),
            ..Default::default()
        })
        .unwrap();
    store.save_project_session(1500, Some("physics")).unwrap();
    store.save_session(600).unwrap();
    assert!(store.save_project_session(600, Some("missing")).is_err());
    let workspace = store.workspace().unwrap();
    assert_eq!(workspace.focus_minutes, 35);
    assert_eq!(workspace.sessions, 2);
    assert_eq!(workspace.project_minutes["physics"], 25);
    assert!(workspace.study_steps.is_empty());
}

#[test]
fn removing_one_calendar_scope_preserves_a_shared_legacy_event() {
    let d = tempfile::tempdir().unwrap();
    let mut store = Store::open(&d.path().join("workspace.db")).unwrap();
    let item = Deadline {
        id: "shared".into(),
        title: "Exam".into(),
        source: "google".into(),
        end: "2026-12-12".into(),
        ..Default::default()
    };
    store
        .import_deadlines("old-account", std::slice::from_ref(&item))
        .unwrap();
    store
        .import_deadlines("other-account", std::slice::from_ref(&item))
        .unwrap();
    store.import_deadlines("old-account", &[]).unwrap();
    assert_eq!(store.deadlines().unwrap().len(), 1);
    store.import_deadlines("other-account", &[]).unwrap();
    assert!(store.deadlines().unwrap().is_empty());
}

#[test]
fn card_review_schedules_once_and_rejects_stale_or_unknown_cards() {
    let d = tempfile::tempdir().unwrap();
    let mut store = Store::open(&d.path().join("review.db")).unwrap();
    store
        .create_card("Capital of Austria?", "Vienna", None)
        .unwrap();
    let card = store.workspace().unwrap().cards.pop().unwrap();

    store
        .review_card(&card.id, card.revision, Grade::Good)
        .unwrap();
    let reviewed = store.workspace().unwrap().cards.pop().unwrap();
    assert_eq!(reviewed.revision, card.revision + 1);
    assert_eq!(reviewed.repetitions, card.repetitions + 1);
    assert!(!reviewed.is_due(chrono::Utc::now()));

    let stale = store
        .review_card(&card.id, card.revision, Grade::Good)
        .unwrap_err();
    assert!(stale.to_string().contains("Card changed"), "{stale}");
    let early = store
        .review_card(&card.id, reviewed.revision, Grade::Good)
        .unwrap_err();
    assert!(early.to_string().contains("not due"), "{early}");
    let missing = store
        .review_card("no-such-card", 1, Grade::Good)
        .unwrap_err();
    assert!(missing.to_string().contains("Card not found"), "{missing}");
}

#[test]
fn knowledge_lifecycle_stage_persists_across_saves_reopen_and_sharing() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("lifecycle.db");
    let mut store = Store::open(&db).unwrap();
    let saved = store
        .save_note(&Note {
            title: "Laplace Transform".into(),
            content: "# Laplace Transform\n\nReconstructed in own words.".into(),
            stage: KnowledgeStage::Structured,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(saved.stage, KnowledgeStage::Structured);

    let mut updated = saved.clone();
    updated.stage = KnowledgeStage::Mastered;
    let mastered = store.save_note(&updated).unwrap();
    assert_eq!(mastered.stage, KnowledgeStage::Mastered);

    let bundle = store.bundle(&[mastered.id]).unwrap();
    assert_eq!(bundle.notes[0].stage, KnowledgeStage::Mastered);
    drop(store);

    let reopened = Store::open(&db).unwrap();
    assert_eq!(
        reopened.note(mastered.id).unwrap().stage,
        KnowledgeStage::Mastered
    );

    let db2 = dir.path().join("imported.db");
    let mut store2 = Store::open(&db2).unwrap();
    let ids = store2.import_bundle(&bundle).unwrap();
    assert_eq!(store2.note(ids[0]).unwrap().stage, KnowledgeStage::Mastered);
}
