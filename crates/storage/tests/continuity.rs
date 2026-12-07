use focusflow_domain::Note;
use focusflow_storage::{Snapshot, Store};

const REACT_BACKUP: &[u8] = include_bytes!("fixtures/react-backup.enc.json");
const PASSPHRASE: &str = "fixture-passphrase-2027";

#[test]
fn restores_a_backup_encrypted_by_the_react_app_after_confirming_the_preview() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("native.db")).unwrap();
    store
        .save_note(&Note {
            title: "Local original".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(Snapshot::open(REACT_BACKUP, "wrong password").is_err());
    let from_react = Snapshot::open(REACT_BACKUP, PASSPHRASE).unwrap();
    store.validate_snapshot(&from_react).unwrap();
    let preview = store.snapshot().unwrap().fingerprint().unwrap();
    let recovery = dir.path().join("recovery.enc.json");
    assert!(
        store
            .restore_snapshot(&from_react, "stale preview", &recovery, PASSPHRASE)
            .is_err()
    );
    assert!(!recovery.exists());
    store
        .restore_snapshot(&from_react, &preview, &recovery, PASSPHRASE)
        .unwrap();
    assert_eq!(store.note(77).unwrap().title, "React encrypted fixture");
    assert_eq!(store.notes("Measurement").unwrap()[0].id, 77);
    let original = Snapshot::read(&recovery, PASSPHRASE).unwrap();
    assert_eq!(original.fingerprint().unwrap(), preview);
    let mut damaged = REACT_BACKUP.to_vec();
    let mut raw: serde_json::Value = serde_json::from_slice(&damaged).unwrap();
    let content = raw["data"].as_str().unwrap();
    let prefix = if content.starts_with('A') { 'B' } else { 'A' };
    raw["data"] = format!("{prefix}{}", &content[1..]).into();
    damaged = serde_json::to_vec(&raw).unwrap();
    assert!(Snapshot::open(&damaged, PASSPHRASE).is_err());
}

#[test]
fn native_encrypted_restore_preserves_trash_and_excludes_preferences() {
    let dir = tempfile::tempdir().unwrap();
    let mut source = Store::open(&dir.path().join("source.db")).unwrap();
    let note = source
        .save_note(&Note {
            title: "Trash example".into(),
            ..Default::default()
        })
        .unwrap();
    source.delete_note(note.id, note.revision).unwrap();
    source
        .set_setting("calendar.connections", "device-specific config")
        .unwrap();
    let path = dir.path().join("portable.enc.json");
    source.encrypted_backup(&path, PASSPHRASE).unwrap();
    let snapshot = Snapshot::read(&path, PASSPHRASE).unwrap();
    let mut dest = Store::open(&dir.path().join("dest.db")).unwrap();
    let local = dest.snapshot().unwrap().fingerprint().unwrap();
    dest.restore_snapshot(
        &snapshot,
        &local,
        &dir.path().join("empty.enc.json"),
        PASSPHRASE,
    )
    .unwrap();
    assert!(dest.notes("").unwrap().is_empty());
    assert_eq!(dest.trashed_notes().unwrap()[0].title, "Trash example");
    assert!(dest.setting("calendar.connections").unwrap().is_none());
}
