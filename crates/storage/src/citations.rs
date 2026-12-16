use super::*;
use flowstate_domain::{
    citations::{self, BibliographyFormat, Citation, Source},
    study::Reading,
};
use std::collections::{HashMap, HashSet};

pub(crate) fn readings(db: &Connection, workspace: Option<&str>) -> Result<Vec<Reading>> {
    let filter = if workspace.is_some() {
        "WHERE r.workspaceId=?1"
    } else {
        ""
    };
    let mut query = db.prepare(&format!(
        "SELECT r.id,r.workspaceId,r.title,r.url,r.completed,c.data
         FROM readings r LEFT JOIN native_reading_citations c ON c.reading_id=r.id
         {filter} ORDER BY r.completed,r.title,r.id",
    ))?;
    let mut rows = query.query(rusqlite::params_from_iter(workspace))?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        let data: Option<String> = row.get(5)?;
        result.push(Reading {
            id: row.get(0)?,
            workspace_id: row.get(1)?,
            title: row.get(2)?,
            url: row.get(3)?,
            completed: row.get(4)?,
            citation: data
                .map(|json| serde_json::from_str(&json))
                .transpose()
                .context("Invalid saved citation")?,
        });
    }
    Ok(result)
}

#[derive(Default)]
struct SourceIndex {
    dois: HashSet<String>,
    urls: HashMap<String, bool>,
    works: HashSet<(String, Vec<String>, Option<u16>)>,
    keys: HashSet<String>,
    next_suffix: HashMap<String, usize>,
}

fn url_key(value: &str) -> Option<String> {
    let mut url = citations::http_url(value)?;
    url.set_fragment(None);
    Some(url.to_string())
}

fn work_key(title: &str, citation: &Citation) -> (String, Vec<String>, Option<u16>) {
    (
        title
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase(),
        citation
            .authors
            .iter()
            .map(|author| author.to_lowercase())
            .collect(),
        citation.year,
    )
}

impl SourceIndex {
    fn add(&mut self, title: &str, url: &str, citation: Option<&Citation>) {
        let doi = citation
            .and_then(|value| citations::normalize_doi(&value.doi))
            .or_else(|| citations::normalize_doi(url));
        if let Some(key) = url_key(url) {
            let no_doi = self.urls.entry(key).or_default();
            *no_doi |= doi.is_none();
        }
        if let Some(doi) = doi {
            self.dois.insert(doi);
        }
        if let Some(citation) = citation {
            self.keys.insert(citation.key.to_ascii_lowercase());
            self.works.insert(work_key(title, citation));
        }
    }

    fn contains(&self, source: &Source) -> bool {
        let no_doi = source.citation.doi.is_empty();
        if !no_doi && self.dois.contains(&source.citation.doi) {
            return true;
        }
        match url_key(&source.url) {
            Some(key) => self
                .urls
                .get(&key)
                .is_some_and(|&existing_without_doi| no_doi || existing_without_doi),
            None => {
                no_doi
                    && self
                        .works
                        .contains(&work_key(&source.title, &source.citation))
            }
        }
    }

    fn reserve_key(&mut self, stem: &str) -> String {
        let normalized = stem.to_ascii_lowercase();
        if self.keys.insert(normalized.clone()) {
            return stem.into();
        }
        let suffix = self.next_suffix.entry(normalized).or_insert(2);
        loop {
            let key = format!("{stem}-{suffix}");
            *suffix += 1;
            if self.keys.insert(key.to_ascii_lowercase()) {
                return key;
            }
        }
    }
}

pub struct CitationImportReport {
    pub imported: usize,
    pub duplicates: usize,
    pub untitled: usize,
}

impl Store {
    pub fn save_reading(&mut self, value: &Reading) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let is_new = value.id.is_empty();
        let doi = citations::normalize_doi(&value.url);
        let existing = (!is_new).then(|| tx.query_row(
            "SELECT r.workspaceId,c.data FROM readings r LEFT JOIN native_reading_citations c ON c.reading_id=r.id WHERE r.id=?1",
            [&value.id], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
        ).optional()?.context("Reading no longer exists")).transpose()?;
        let workspace = existing
            .as_ref()
            .map_or(value.workspace_id.as_str(), |(workspace, _)| workspace);
        let saved = existing
            .as_ref()
            .and_then(|(_, data)| data.as_deref())
            .map(serde_json::from_str::<Citation>)
            .transpose()?;
        let citation = value.citation.as_deref().cloned().or_else(|| saved.clone());
        let (title, url, citation) = if citation.is_some() || doi.is_some() {
            ensure!(
                value.url.trim().is_empty()
                    || doi.is_some()
                    || citations::http_url(&value.url).is_some(),
                "Use an HTTP or HTTPS source URL or a DOI"
            );
            let mut citation = citation.unwrap_or_default();
            if let Some(doi) = doi {
                citation.doi = doi;
            }
            let source_doi = citation.doi.clone();
            let mut source = Source::new(&value.title, &value.url, &source_doi, citation)?;
            let mut index = SourceIndex::default();
            for row in readings(&tx, Some(workspace))?
                .iter()
                .filter(|row| row.id != value.id)
            {
                index.add(&row.title, &row.url, row.citation.as_deref());
            }
            ensure!(
                !index.contains(&source),
                "This citation is already in the workspace"
            );
            source.citation.key = saved.map_or_else(
                || index.reserve_key(&source.citation.key),
                |saved| saved.key,
            );
            (source.title, source.url, Some(source.citation))
        } else {
            validate_title(&value.title)?;
            let url = citations::http_url(&value.url)
                .context("Use an HTTP or HTTPS source URL or a DOI")?;
            ensure!(url.as_str().len() <= 4000, "URL too long");
            (value.title.clone(), url.to_string(), None)
        };
        let id = if is_new {
            insert_reading(
                &tx,
                workspace,
                &title,
                &url,
                value.completed,
                citation.as_ref(),
            )?
        } else {
            tx.execute(
                "UPDATE readings SET title=?1,url=?2 WHERE id=?3",
                params![title, url, value.id],
            )?;
            if let Some(citation) = citation {
                citation.validate()?;
                tx.execute(
                    "INSERT OR REPLACE INTO native_reading_citations VALUES(?1,?2)",
                    params![value.id, serde_json::to_string(&citation)?],
                )?;
            }
            value.id.clone()
        };
        record(&tx, "readings", id, "save")?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_reading_completed(&mut self, id: &str, completed: bool) -> Result<()> {
        ensure!(
            self.db.execute(
                "UPDATE readings SET completed=?1 WHERE id=?2",
                params![completed, id]
            )? == 1,
            "Reading no longer exists"
        );
        Ok(())
    }

    pub fn import_citations(
        &mut self,
        workspace: &str,
        bibliography: citations::BibliographyImport,
    ) -> Result<CitationImportReport> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        ensure!(
            tx.prepare("SELECT 1 FROM workspaces WHERE id=?1")?
                .exists([workspace])?,
            "Select a workspace for the imported citations"
        );
        let mut index = SourceIndex::default();
        for row in readings(&tx, Some(workspace))? {
            index.add(&row.title, &row.url, row.citation.as_deref());
        }
        let mut report = CitationImportReport {
            imported: 0,
            duplicates: 0,
            untitled: bibliography.untitled,
        };
        for mut source in bibliography.sources {
            if index.contains(&source) {
                report.duplicates += 1;
                continue;
            }
            source.citation.key = index.reserve_key(&source.citation.key);
            let id = insert_reading(
                &tx,
                workspace,
                &source.title,
                &source.url,
                false,
                Some(&source.citation),
            )?;
            record(&tx, "readings", id, "import")?;
            index.add(&source.title, &source.url, Some(&source.citation));
            report.imported += 1;
        }
        tx.commit()?;
        Ok(report)
    }

    pub fn export_citations(
        &self,
        workspace: &str,
        format: BibliographyFormat,
        path: &Path,
    ) -> Result<usize> {
        let sources = readings(&self.db, Some(workspace))?;
        ensure!(
            !sources.is_empty(),
            "There are no readings in this workspace to export"
        );
        let mut index = SourceIndex::default();
        for citation in sources
            .iter()
            .filter_map(|source| source.citation.as_deref())
        {
            index.keys.insert(citation.key.to_ascii_lowercase());
        }
        let mut output = String::new();
        for reading in &sources {
            let citation = match reading.citation.as_deref() {
                Some(citation) => citation.clone(),
                None => {
                    let stem = citations::citation_key(
                        &format!("reading-{}", reading.id),
                        &Citation::default(),
                    );
                    let key = index.reserve_key(&stem);
                    Citation {
                        key,
                        doi: citations::normalize_doi(&reading.url).unwrap_or_default(),
                        ..Default::default()
                    }
                }
            };
            let entry = match format {
                BibliographyFormat::BibTeX => {
                    citations::bibtex_entry(&reading.title, &reading.url, &citation)?
                }
                BibliographyFormat::Ris => {
                    citations::ris_entry(&reading.title, &reading.url, &citation)?
                }
            };
            output.push_str(&entry);
            output.push('\n');
            ensure!(
                output.len() <= citations::MAX_BIBLIOGRAPHY_BYTES,
                "Bibliography exceeds 8 MiB"
            );
        }
        write_new_file(path, output.as_bytes())?;
        Ok(sources.len())
    }
}

fn insert_reading(
    tx: &Transaction<'_>,
    workspace: &str,
    title: &str,
    url: &str,
    completed: bool,
    citation: Option<&Citation>,
) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO readings(id,workspaceId,title,url,completed) VALUES(?1,?2,?3,?4,?5)",
        params![id, workspace, title, url, completed],
    )?;
    if let Some(citation) = citation {
        citation.validate()?;
        tx.execute(
            "INSERT INTO native_reading_citations VALUES(?1,?2)",
            params![id, serde_json::to_string(citation)?],
        )?;
    }
    Ok(id)
}
