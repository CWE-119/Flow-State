use chrono::{Local, TimeZone};
use focusflow_domain::{Reminder, Task, TaskCategory};
use focusflow_storage::{Store, migrate_copy};
use rusqlite::Connection;

#[test]
fn migrated_iso_tasks_keep_categories_and_recurrence_on_edit_and_completion() {
    let dir = tempfile::tempdir().unwrap();
    let legacy_path = dir.path().join("react.db");
    let legacy = Connection::open(&legacy_path).unwrap();
    legacy
        .execute_batch(include_str!("../src/legacy.sql"))
        .unwrap();
    // React serializes the user's local date with Date.toISOString().
    let due = Local
        .with_ymd_and_hms(2027, 2, 8, 12, 0, 0)
        .single()
        .unwrap()
        .to_utc()
        .to_rfc3339();
    legacy
        .execute_batch(
            "INSERT INTO schema_migrations(id) VALUES ('004_task_categories');
         INSERT INTO categories(id,name,color) VALUES ('cat-lab','Lab','#123456');",
        )
        .unwrap();
    legacy.execute(
        "INSERT INTO todos(title,dueDate,repeatType,repeatInterval,repeatDays,repeatLimit,repeatEndDate,categoryId)
         VALUES ('Read paper',?1,'weekly',2,'[1,4]',2,'2027-02-11','cat-lab')",
        [&due],
    ).unwrap();

    let native = dir.path().join("native.db");
    let report = migrate_copy(&legacy_path, &native).unwrap();
    assert_eq!(report.table_rows["categories"], 1);
    let mut store = Store::open(&native).unwrap();
    let snapshot = store.workspace().unwrap();
    assert_eq!(snapshot.task_categories.len(), 1);
    let mut task = snapshot.tasks[0].clone();
    assert_eq!(task.due_day().unwrap().to_string(), "2027-02-08");
    assert_eq!(task.category_id.as_deref(), Some("cat-lab"));

    task.title = "Read methods".into();
    store.edit_task(&task).unwrap();
    store.set_task_completed(task.id, true).unwrap();
    store.set_task_completed(task.id, false).unwrap();
    store.set_task_completed(task.id, true).unwrap();
    store.edit_task(&task).unwrap();

    let snapshot = store.workspace().unwrap();
    assert_eq!(snapshot.tasks.len(), 2);
    let original = snapshot.tasks.iter().find(|row| row.id == task.id).unwrap();
    assert!(
        original.completed,
        "editing a stale form must preserve completion"
    );
    assert_eq!(original.due_date, due);
    let next = snapshot.tasks.iter().find(|row| row.id != task.id).unwrap();
    assert_eq!(next.due_date, "2027-02-11");
    assert_eq!(next.repeat_interval, 2);
    assert_eq!(next.repeat_days, [1, 4]);
    assert_eq!(next.repeat_limit, Some(2));
    assert_eq!(next.repeat_count, 1);
    assert_eq!(next.category_id.as_deref(), Some("cat-lab"));
    store.set_task_completed(next.id, true).unwrap();
    assert_eq!(store.workspace().unwrap().tasks.len(), 2);

    store.delete_task_category("cat-lab").unwrap();
    let snapshot = store.workspace().unwrap();
    assert!(snapshot.task_categories.is_empty());
    assert!(snapshot.tasks.iter().all(|row| row.category_id.is_none()));
    assert_eq!(
        legacy
            .query_row("SELECT title,dueDate,completed FROM todos", [], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            })
            .unwrap(),
        ("Read paper".into(), due, false),
    );
}

#[test]
fn categories_and_yearly_recurrence_survive_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let mut store = Store::open(&path).unwrap();
    assert_eq!(store.workspace().unwrap().task_categories.len(), 3);
    store.delete_task_category("cat-work").unwrap();
    store
        .save_task_category(&TaskCategory {
            name: "Research".into(),
            color: "#234ABC".into(),
            ..Default::default()
        })
        .unwrap();
    let mut category = store
        .workspace()
        .unwrap()
        .task_categories
        .into_iter()
        .find(|row| row.name == "Research")
        .unwrap();
    category.name = "Fieldwork".into();
    store.save_task_category(&category).unwrap();
    store
        .save_task(&Task {
            title: "Equipment review".into(),
            due_date: "2028-02-29".into(),
            repeat_type: "yearly".into(),
            repeat_end_date: "2029-02-28".into(),
            category_id: Some(category.id.clone()),
            ..Default::default()
        })
        .unwrap();
    let first = store.workspace().unwrap().tasks[0].id;
    store.set_task_completed(first, true).unwrap();
    drop(store);

    let mut reopened = Store::open(&path).unwrap();
    let snapshot = reopened.workspace().unwrap();
    assert!(
        snapshot
            .task_categories
            .iter()
            .all(|row| row.id != "cat-work")
    );
    assert!(snapshot.task_categories.contains(&category));
    let next = snapshot.tasks.iter().find(|row| row.id != first).unwrap();
    assert_eq!(next.due_date, "2029-02-28");
    reopened.set_task_completed(next.id, true).unwrap();
    assert_eq!(reopened.workspace().unwrap().tasks.len(), 2);
    reopened.delete_task(first).unwrap();
    assert_eq!(reopened.workspace().unwrap().tasks.len(), 1);
}

#[test]
fn reminder_edits_keep_completion_and_the_local_calendar_date() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("workspace.db")).unwrap();
    let timestamp = Local
        .with_ymd_and_hms(2027, 2, 8, 0, 15, 0)
        .single()
        .unwrap()
        .to_utc()
        .to_rfc3339();
    store
        .save_reminder(&Reminder {
            title: "Submit lab".into(),
            due_date: timestamp.clone(),
            ..Default::default()
        })
        .unwrap();
    let mut draft = store.reminders().unwrap().pop().unwrap();
    store.set_reminder_completed(draft.id, true).unwrap();
    draft.description = "Include uncertainty calculations".into();
    store.edit_reminder(&draft).unwrap();
    let saved = store.reminders().unwrap().pop().unwrap();
    assert!(saved.completed);
    assert_eq!(saved.description, draft.description);
    assert_eq!(saved.due_date, timestamp);
    assert_eq!(saved.due_day().unwrap().to_string(), "2027-02-08");
    store.delete_reminder(saved.id).unwrap();
    assert!(store.reminders().unwrap().is_empty());
}
