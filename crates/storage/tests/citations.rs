use focusflow_domain::{
    citations::{BibliographyFormat, parse_bibliography},
    study::{Project, Reading},
};
use focusflow_storage::{Snapshot, Store};

fn add_workspace(store: &mut Store, id: &str) -> anyhow::Result<()> {
    store.save_project(&Project {
        id: id.into(),
        name: id.into(),
        kind: "research".into(),
        ..Default::default()
    })
}

#[test]
fn import_deduplicates_dois_without_discarding_distinct_works_or_overwriting_files()
-> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let mut store = Store::open(&directory.path().join("test.db"))?;
    add_workspace(&mut store, "Lab")?;
    add_workspace(&mut store, "Archive")?;
    let first = r#"@article{Study2025,title={Measured period},author={Rivera, Sam},year={2025},doi={10.5555/PERIOD.1}}"#;
    let duplicate = "TY  - JOUR\nTI  - A different display title\nDO  - https://dx.doi.org/10.5555/period.1\nER  -\n";
    let second = first.replace("PERIOD.1", "PERIOD.2");
    assert_eq!(
        store
            .import_citations(
                "Lab",
                parse_bibliography(first, BibliographyFormat::BibTeX)?
            )?
            .imported,
        1
    );
    assert_eq!(
        store
            .import_citations(
                "Lab",
                parse_bibliography(duplicate, BibliographyFormat::Ris)?
            )?
            .duplicates,
        1
    );
    assert_eq!(
        store
            .import_citations(
                "Lab",
                parse_bibliography(&second, BibliographyFormat::BibTeX)?
            )?
            .imported,
        1
    );
    assert_eq!(
        store
            .import_citations(
                "Archive",
                parse_bibliography(first, BibliographyFormat::BibTeX)?
            )?
            .imported,
        1
    );
    let items = store.workspace()?.readings;
    let original = items
        .iter()
        .find(|item| {
            item.workspace_id == "Lab" && item.citation.as_ref().unwrap().doi.ends_with(".1")
        })
        .unwrap();
    store.set_reading_completed(&original.id, true)?;
    let mut updated = original.clone();
    updated.title = "Notes on measured period".into();
    store.save_reading(&updated)?;
    let saved = store
        .workspace()?
        .readings
        .into_iter()
        .find(|item| item.id == original.id)
        .unwrap();
    assert!(saved.completed);
    assert_eq!(saved.citation, original.citation);

    store.save_reading(&Reading {
        workspace_id: "Lab".into(),
        title: "Course manual".into(),
        url: "https://example.org/manual".into(),
        ..Default::default()
    })?;
    let export = directory.path().join("sources.bib");
    assert_eq!(
        store.export_citations("Lab", BibliographyFormat::BibTeX, &export)?,
        3
    );
    let raw = std::fs::read_to_string(&export)?;
    let parsed = parse_bibliography(&raw, BibliographyFormat::BibTeX)?;
    assert!(
        parsed
            .sources
            .iter()
            .any(|source| source.citation.key == "Study2025-2")
    );
    assert!(
        store
            .export_citations("Archive", BibliographyFormat::BibTeX, &export)
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&export)?, raw);
    Ok(())
}

#[test]
fn citation_snapshots_restore_relationships_and_open_earlier_native_snapshots() -> anyhow::Result<()>
{
    let directory = tempfile::tempdir()?;
    let mut original = Store::open(&directory.path().join("original.db"))?;
    add_workspace(&mut original, "Engineering")?;
    let earlier = original.snapshot()?;
    original.save_reading(&Reading {
        workspace_id: "Engineering".into(),
        title: "Test results".into(),
        url: "doi:10.5555/Results.1".into(),
        ..Default::default()
    })?;
    let passphrase = "citation fixture passphrase";
    let bundle = original.snapshot()?.seal(passphrase)?;
    let restored = Snapshot::open(&bundle, passphrase)?;
    let mut destination = Store::open(&directory.path().join("destination.db"))?;
    destination.validate_snapshot(&restored)?;
    let before = destination.snapshot()?.fingerprint()?;
    destination.restore_snapshot(
        &restored,
        &before,
        &directory.path().join("before.enc.json"),
        passphrase,
    )?;
    assert_eq!(
        destination.workspace()?.readings,
        original.workspace()?.readings
    );
    let before = destination.snapshot()?.fingerprint()?;
    destination.restore_snapshot(
        &earlier,
        &before,
        &directory.path().join("before-earlier.enc.json"),
        passphrase,
    )?;
    assert!(destination.workspace()?.readings.is_empty());
    assert_eq!(
        destination.snapshot()?.fingerprint()?,
        earlier.fingerprint()?
    );
    Ok(())
}
