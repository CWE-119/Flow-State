use anyhow::{Context, Result, ensure};
use focusflow_domain::citations::{Citation, CitationKind, Source, doi_url, normalize_doi};
use serde::Deserialize;
use std::{io::Read, time::Duration};

const LIMIT: u64 = 2 * 1024 * 1024;

#[derive(Deserialize)]
struct Response {
    message: Work,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Work {
    title: Vec<String>,
    author: Vec<Author>,
    issued: Issued,
    #[serde(rename = "container-title")]
    venue: Vec<String>,
    publisher: String,
    volume: String,
    issue: String,
    page: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "DOI")]
    doi: String,
    #[serde(rename = "URL")]
    url: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Author {
    family: String,
    given: String,
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Issued {
    #[serde(rename = "date-parts")]
    parts: Vec<Vec<i32>>,
}

pub fn lookup(value: &str) -> Result<Source> {
    let doi = normalize_doi(value).context("Enter a DOI or a doi.org link")?;
    let resolver = doi_url(&doi).context("Invalid DOI")?;
    let path = resolver
        .strip_prefix("https://doi.org/")
        .context("Unexpected DOI link")?;
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("FocusFlow-Native/Citation-Lookup")
        .timeout(Duration::from_secs(12))
        .build()?;
    let response = client
        .get(format!("https://api.crossref.org/works/{path}"))
        .send()
        .context("Could not reach Crossref")?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        anyhow::bail!(
            "Crossref has no record for this DOI. You can add the DOI and title manually."
        );
    }
    let mut bytes = Vec::new();
    response
        .error_for_status()?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= LIMIT,
        "Crossref response exceeds 2 MiB"
    );
    parse_work(&bytes, &doi)
}

fn parse_work(bytes: &[u8], requested: &str) -> Result<Source> {
    let Response { message: work } =
        serde_json::from_slice(bytes).context("Could not read Crossref metadata")?;
    ensure!(
        normalize_doi(&work.doi).as_deref() == Some(requested),
        "Crossref returned a different DOI"
    );
    let title = work
        .title
        .first()
        .context("Crossref returned a record without a title")?;
    let kind = match work.kind.as_str() {
        "journal-article" => CitationKind::Article,
        "book" | "monograph" | "edited-book" => CitationKind::Book,
        "book-chapter" => CitationKind::Chapter,
        "proceedings-article" | "proceedings" => CitationKind::Conference,
        "dissertation" => CitationKind::Thesis,
        "report" => CitationKind::Report,
        _ => CitationKind::Misc,
    };
    let authors = work
        .author
        .into_iter()
        .filter_map(|author| {
            if !author.family.is_empty() && !author.given.is_empty() {
                Some(format!("{}, {}", author.family, author.given))
            } else {
                [author.family, author.name, author.given]
                    .into_iter()
                    .find(|name| !name.is_empty())
            }
        })
        .collect();
    let year = work
        .issued
        .parts
        .first()
        .and_then(|part| part.first())
        .and_then(|&year| u16::try_from(year).ok())
        .filter(|year| (1..=9999).contains(year));
    Source::new(
        title,
        &work.url,
        requested,
        Citation {
            kind,
            authors,
            year,
            venue: work.venue.into_iter().next().unwrap_or_default(),
            publisher: work.publisher,
            volume: work.volume,
            issue: work.issue,
            pages: work.page,
            ..Default::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_maps_citation_fields_and_checks_the_requested_doi() {
        let response = br#"{"message":{"title":["Lab measurements"],"author":[{"family":"Martin","given":"Alex"}],"issued":{"date-parts":[[2025,3,1]]},"container-title":["Lab Reports"],"type":"journal-article","DOI":"10.1234/LAB.1","URL":"http://dx.doi.org/10.1234/LAB.1","page":"18-22"}}"#;
        let source = parse_work(response, "10.1234/lab.1").unwrap();
        assert_eq!(source.title, "Lab measurements");
        assert_eq!(source.citation.authors, ["Martin, Alex"]);
        assert_eq!(source.citation.year, Some(2025));
        assert_eq!(source.citation.kind, CitationKind::Article);
        assert!(parse_work(response, "10.1234/lab.2").is_err());
    }
}
