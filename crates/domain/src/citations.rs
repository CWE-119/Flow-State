use anyhow::{Context, Result, ensure};
use biblatex::{
    Bibliography, Chunk, ChunksExt, Entry, EntryType, Field, RawBibliography, RawChunk, Spanned,
};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use url::Url;

const DOI_ESCAPE: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'\\')
    .add(b'%')
    .add(b'`')
    .add(b'{')
    .add(b'}');
pub const MAX_BIBLIOGRAPHY_BYTES: usize = 8 * 1024 * 1024;
const BIBTEX_LINK_ESCAPE: &AsciiSet = &CONTROLS.add(b'{').add(b'}').add(b'\\');

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CitationKind {
    Article,
    Book,
    Chapter,
    Conference,
    Thesis,
    Report,
    #[default]
    Misc,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub key: String,
    pub kind: CitationKind,
    pub authors: Vec<String>,
    pub year: Option<u16>,
    pub venue: String,
    pub publisher: String,
    pub volume: String,
    pub issue: String,
    pub pages: String,
    pub doi: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub title: String,
    pub url: String,
    pub citation: Citation,
}

#[derive(Clone, Copy, Debug)]
pub enum BibliographyFormat {
    BibTeX,
    Ris,
}

pub struct BibliographyImport {
    pub sources: Vec<Source>,
    pub untitled: usize,
}

impl Citation {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.key.is_empty() && self.key.len() <= 100 && self.key.bytes().all(key_character),
            "Invalid citation key"
        );
        ensure!(
            self.authors.iter().all(|name| name.len() <= 512)
                && self
                    .authors
                    .iter()
                    .map(|name| name.len() + 1)
                    .sum::<usize>()
                    <= 256 * 1024,
            "Citation author list is too large"
        );
        ensure!(
            [
                &self.venue,
                &self.publisher,
                &self.volume,
                &self.issue,
                &self.pages
            ]
            .iter()
            .all(|field| field.len() <= 2000),
            "Citation metadata is too large"
        );
        ensure!(
            self.year.is_none_or(|year| (1..=9999).contains(&year)),
            "Invalid publication year"
        );
        ensure!(
            self.doi.is_empty() || normalize_doi(&self.doi).as_deref() == Some(&self.doi),
            "Invalid citation DOI"
        );
        Ok(())
    }

    pub fn short_author_list(&self) -> String {
        let mut authors = self
            .authors
            .iter()
            .take(3)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("; ");
        if self.authors.len() > 3 {
            authors.push_str(" et al.");
        }
        authors
    }

    pub fn reference(&self, title: &str) -> String {
        let authors = self.short_author_list();
        let year = self
            .year
            .map(|year| format!("({year})"))
            .unwrap_or_default();
        let doi = doi_url(&self.doi).unwrap_or_default();
        let journal = if self.issue.is_empty() {
            self.volume.clone()
        } else if self.volume.is_empty() {
            format!("Issue {}", self.issue)
        } else {
            format!("{}({})", self.volume, self.issue)
        };
        let pages = self.pages.replace("--", "–");
        [
            &authors,
            &year,
            title,
            &self.venue,
            &self.publisher,
            &journal,
            &pages,
            &doi,
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

fn key_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':' | b'.')
}

pub fn citation_key(suggested: &str, citation: &Citation) -> String {
    let clean = |text: &str| {
        text.bytes()
            .filter(|&byte| key_character(byte))
            .take(80)
            .map(char::from)
            .collect::<String>()
    };
    let key = clean(suggested);
    if !key.is_empty() {
        return key;
    }
    let surname = citation
        .authors
        .first()
        .map(|name| name.split(',').next().unwrap_or(name))
        .unwrap_or("");
    let surname = clean(surname);
    let stem = if surname.is_empty() {
        "source"
    } else {
        surname.as_str()
    };
    format!(
        "{stem}{}",
        citation.year.map(|y| y.to_string()).unwrap_or_default()
    )
}

pub fn http_url(value: &str) -> Option<Url> {
    let url = Url::parse(value.trim()).ok()?;
    (matches!(url.scheme(), "https" | "http")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

pub fn normalize_doi(value: &str) -> Option<String> {
    let value = value.trim();
    let doi = if let Some(url) = http_url(value) {
        if !matches!(url.host_str(), Some("doi.org" | "dx.doi.org")) {
            return None;
        }
        percent_decode_str(url.path().strip_prefix('/')?)
            .decode_utf8()
            .ok()?
            .into_owned()
    } else {
        let naked = match value.split_once(':') {
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("doi") => rest.trim(),
            _ => value,
        };
        naked.into()
    };
    let (prefix, suffix) = doi.strip_prefix("10.")?.split_once('/')?;
    (!prefix.is_empty()
        && prefix.bytes().all(|byte| byte.is_ascii_digit())
        && !suffix.is_empty()
        && doi.len() <= 1500
        && !doi.chars().any(|ch| ch.is_whitespace() || ch.is_control())
        && !suffix
            .split('/')
            .any(|segment| matches!(segment, "." | "..")))
    .then(|| doi.to_ascii_lowercase())
}

pub fn doi_url(value: &str) -> Option<String> {
    let doi = normalize_doi(value)?;
    Some(format!(
        "https://doi.org/{}",
        utf8_percent_encode(&doi, DOI_ESCAPE)
    ))
}

fn compact(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn year(value: &str) -> Option<u16> {
    let digits = value.trim().as_bytes().get(..4)?;
    std::str::from_utf8(digits)
        .ok()?
        .parse::<u16>()
        .ok()
        .filter(|&year| (1..=9999).contains(&year))
}

impl Source {
    pub fn new(title: &str, link: &str, doi: &str, mut citation: Citation) -> Result<Self> {
        let title = compact(title);
        ensure!(
            !title.is_empty() && title.len() <= 4000,
            "Citation title needs 1–4000 bytes"
        );
        citation.doi = normalize_doi(doi)
            .or_else(|| normalize_doi(link))
            .unwrap_or_default();
        citation.pages = compact(&citation.pages).replace(['–', '—'], "--");
        let url = http_url(link)
            .filter(|url| !matches!(url.host_str(), Some("doi.org" | "dx.doi.org")))
            .map(|link| link.to_string())
            .or_else(|| doi_url(&citation.doi))
            .unwrap_or_default();
        ensure!(url.len() <= 4000, "Citation URL exceeds 4000 bytes");
        citation.key = citation_key(&citation.key, &citation);
        citation.validate()?;
        Ok(Self {
            title,
            url,
            citation,
        })
    }
}

pub fn parse_bibliography(text: &str, format: BibliographyFormat) -> Result<BibliographyImport> {
    ensure!(
        text.len() <= MAX_BIBLIOGRAPHY_BYTES,
        "Bibliography exceeds 8 MiB"
    );
    let text = text.trim_start_matches('\u{feff}');
    let mut parsed = BibliographyImport {
        sources: Vec::new(),
        untitled: 0,
    };
    match format {
        BibliographyFormat::BibTeX => {
            for entry in parse_bibtex(text)?.iter() {
                let field = |name| {
                    entry
                        .get(name)
                        .map(ChunksExt::format_verbatim)
                        .unwrap_or_default()
                };
                let title = field("title");
                if title.trim().is_empty() {
                    parsed.untitled += 1;
                    continue;
                }
                let authors = entry
                    .author()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|person| {
                        let family = compact(&format!("{} {}", person.prefix, person.name));
                        [&family, &person.suffix, &person.given_name]
                            .into_iter()
                            .filter(|part| !part.is_empty())
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .collect();
                let kind = match entry.entry_type {
                    EntryType::Article => CitationKind::Article,
                    EntryType::Book => CitationKind::Book,
                    EntryType::InBook | EntryType::InCollection => CitationKind::Chapter,
                    EntryType::InProceedings | EntryType::Proceedings => CitationKind::Conference,
                    EntryType::MastersThesis | EntryType::PhdThesis | EntryType::Thesis => {
                        CitationKind::Thesis
                    }
                    EntryType::TechReport | EntryType::Report => CitationKind::Report,
                    _ => CitationKind::Misc,
                };
                parsed.sources.push(Source::new(
                    &title,
                    &field("url"),
                    &field("doi"),
                    Citation {
                        key: entry.key.clone(),
                        kind,
                        authors,
                        year: year(&field("year")).or_else(|| year(&field("date"))),
                        venue: entry
                            .journal()
                            .ok()
                            .or_else(|| entry.book_title().ok())
                            .map(ChunksExt::format_verbatim)
                            .unwrap_or_default(),
                        publisher: [field("publisher"), field("institution"), field("school")]
                            .into_iter()
                            .find(|field| !field.is_empty())
                            .unwrap_or_default(),
                        volume: field("volume"),
                        issue: field("number"),
                        pages: field("pages"),
                        doi: String::new(),
                    },
                )?);
            }
        }
        BibliographyFormat::Ris => parse_ris(text, &mut parsed)?,
    }
    ensure!(
        !parsed.sources.is_empty(),
        "No titled citations found in the bibliography"
    );
    Ok(parsed)
}

fn parse_bibtex(text: &str) -> Result<Bibliography> {
    let mut raw = RawBibliography::parse(text).context("Could not parse BibTeX")?;
    const IMPORTED: &[&str] = &[
        "title",
        "author",
        "year",
        "date",
        "journal",
        "journaltitle",
        "booktitle",
        "publisher",
        "institution",
        "school",
        "volume",
        "number",
        "pages",
        "doi",
        "url",
    ];
    for entry in &mut raw.entries {
        // Import self-contained citation fields. Local file paths and cross-entry data stay outside the library.
        entry.v.fields.retain(|field| {
            IMPORTED
                .iter()
                .any(|key| field.key.v.eq_ignore_ascii_case(key))
        });
    }
    let abbreviations: HashMap<_, _> = raw
        .abbreviations
        .iter()
        .map(|item| (item.key.v, &item.value.v))
        .collect();
    let mut memo = HashMap::new();
    let mut bytes = 0_usize;
    for field in raw.entries.iter().flat_map(|entry| &entry.v.fields) {
        let (size, _) = expanded_field(&field.value.v, &abbreviations, &mut memo, 0)?;
        bytes = bytes.saturating_add(size);
        ensure!(
            bytes <= MAX_BIBLIOGRAPHY_BYTES,
            "Expanded bibliography exceeds 8 MiB"
        );
    }
    Bibliography::from_raw(raw).context("Could not resolve BibTeX citation fields")
}

fn expanded_field<'a>(
    field: &Field<'a>,
    abbreviations: &HashMap<&'a str, &Field<'a>>,
    memo: &mut HashMap<&'a str, (usize, usize)>,
    depth: usize,
) -> Result<(usize, usize)> {
    const MAX_EXPANSION_DEPTH: usize = 32;
    ensure!(
        depth <= MAX_EXPANSION_DEPTH,
        "BibTeX abbreviations have too many indirections"
    );
    let mut size = 0_usize;
    let mut nesting = 0;
    for chunk in field {
        let (bytes, levels) = match chunk.v {
            RawChunk::Normal(value) => (value.len(), 0),
            RawChunk::Abbreviation(name) => {
                if let Some(&cached) = memo.get(name) {
                    cached
                } else if let Some(field) = abbreviations.get(name) {
                    let (bytes, levels) = expanded_field(field, abbreviations, memo, depth + 1)?;
                    memo.insert(name, (bytes, levels + 1));
                    (bytes, levels + 1)
                } else {
                    (name.len(), 0)
                }
            }
        };
        size = size.saturating_add(bytes);
        nesting = nesting.max(levels);
        ensure!(
            size <= MAX_BIBLIOGRAPHY_BYTES,
            "Expanded BibTeX field exceeds 8 MiB"
        );
        ensure!(
            depth + nesting <= MAX_EXPANSION_DEPTH,
            "BibTeX abbreviations have too many indirections"
        );
    }
    Ok((size, nesting))
}

fn parse_ris(text: &str, parsed: &mut BibliographyImport) -> Result<()> {
    let mut fields: Vec<(&str, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if let Some((tag, value)) = line.split_once("  -").filter(|(tag, _)| {
            tag.len() == 2
                && tag
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        }) {
            match tag {
                "TY" => ensure!(
                    fields.is_empty(),
                    "Missing RIS end tag before line {}",
                    index + 1
                ),
                _ => ensure!(
                    !fields.is_empty(),
                    "Expected an RIS type tag at line {}",
                    index + 1
                ),
            }
            if tag == "ER" {
                let field = |tags: &[&str]| {
                    tags.iter()
                        .find_map(|wanted| {
                            fields
                                .iter()
                                .find(|(tag, value)| tag == wanted && !value.is_empty())
                                .map(|(_, value)| value.as_str())
                        })
                        .unwrap_or("")
                };
                let title = field(&["TI", "T1", "CT", "BT"]);
                if title.is_empty() {
                    parsed.untitled += 1;
                } else {
                    let kind = match field(&["TY"]) {
                        "JOUR" | "JFULL" | "EJOUR" | "MGZN" => CitationKind::Article,
                        "BOOK" | "EBOOK" | "EDBOOK" => CitationKind::Book,
                        "CHAP" | "ECHAP" => CitationKind::Chapter,
                        "CONF" | "CPAPER" => CitationKind::Conference,
                        "THES" => CitationKind::Thesis,
                        "RPRT" => CitationKind::Report,
                        _ => CitationKind::Misc,
                    };
                    let start = field(&["SP"]);
                    let end = field(&["EP"]);
                    let pages = if start.is_empty() {
                        end.into()
                    } else if end.is_empty() || start == end {
                        start.into()
                    } else {
                        format!("{start}--{end}")
                    };
                    parsed.sources.push(Source::new(
                        title,
                        field(&["UR", "L1"]),
                        field(&["DO"]),
                        Citation {
                            key: field(&["ID"]).into(),
                            kind,
                            authors: fields
                                .iter()
                                .filter(|(tag, value)| {
                                    matches!(*tag, "AU" | "A1") && !value.is_empty()
                                })
                                .map(|(_, value)| value.clone())
                                .collect(),
                            year: year(field(&["PY", "Y1", "DA"])),
                            venue: field(&["JF", "JO", "T2", "JA"]).into(),
                            publisher: field(&["PB"]).into(),
                            volume: field(&["VL"]).into(),
                            issue: field(&["IS"]).into(),
                            pages,
                            doi: String::new(),
                        },
                    )?);
                }
                fields.clear();
            } else {
                fields.push((tag, value.trim().to_owned()));
            }
        } else if let Some((_, value)) = fields.last_mut() {
            value.push(' ');
            value.push_str(line.trim());
        } else {
            anyhow::bail!("Expected an RIS type tag at line {}", index + 1);
        }
    }
    ensure!(
        fields.is_empty(),
        "The final RIS record is missing its end tag"
    );
    Ok(())
}

pub fn bibtex_entry(title: &str, url: &str, citation: &Citation) -> Result<String> {
    citation.validate()?;
    let entry_type = match citation.kind {
        CitationKind::Article => EntryType::Article,
        CitationKind::Book => EntryType::Book,
        CitationKind::Chapter => EntryType::InCollection,
        CitationKind::Conference => EntryType::InProceedings,
        CitationKind::Thesis => EntryType::PhdThesis,
        CitationKind::Report => EntryType::TechReport,
        CitationKind::Misc => EntryType::Misc,
    };
    let mut entry = Entry::new(citation.key.clone(), entry_type);
    let venue_field = match citation.kind {
        CitationKind::Article => "journal",
        CitationKind::Chapter | CitationKind::Conference => "booktitle",
        _ => "series",
    };
    let publisher_field = match citation.kind {
        CitationKind::Thesis => "school",
        CitationKind::Report => "institution",
        _ => "publisher",
    };
    let year = citation
        .year
        .map(|year| year.to_string())
        .unwrap_or_default();
    for (key, value) in [
        ("title", title),
        ("year", year.as_str()),
        (venue_field, &citation.venue),
        (publisher_field, &citation.publisher),
        ("volume", &citation.volume),
        ("number", &citation.issue),
        ("pages", &citation.pages),
        ("doi", &citation.doi),
        ("url", url),
    ] {
        if !value.is_empty() {
            let value = if matches!(key, "url" | "doi") {
                utf8_percent_encode(value, BIBTEX_LINK_ESCAPE).to_string()
            } else {
                value.to_owned()
            };
            let chunk = if key == "title" {
                Chunk::Verbatim(value)
            } else {
                Chunk::Normal(value)
            };
            entry.set(key, vec![Spanned::zero(chunk)]);
        }
    }
    if !citation.authors.is_empty() {
        let mut authors = Vec::new();
        for (index, author) in citation.authors.iter().enumerate() {
            if index != 0 {
                authors.push(Spanned::zero(Chunk::Normal(" and ".into())));
            }
            let chunk = if author.contains(',') {
                Chunk::Normal(author.clone())
            } else {
                Chunk::Verbatim(author.clone())
            };
            authors.push(Spanned::zero(chunk));
        }
        entry.set("author", authors);
    }
    Ok(entry.to_bibtex_string()?)
}

pub fn ris_entry(title: &str, url: &str, citation: &Citation) -> Result<String> {
    use std::fmt::Write;
    citation.validate()?;
    let kind = match citation.kind {
        CitationKind::Article => "JOUR",
        CitationKind::Book => "BOOK",
        CitationKind::Chapter => "CHAP",
        CitationKind::Conference => "CPAPER",
        CitationKind::Thesis => "THES",
        CitationKind::Report => "RPRT",
        CitationKind::Misc => "GEN",
    };
    let mut text = format!("TY  - {kind}\n");
    let mut field = |tag, value: &str| {
        if !value.is_empty() {
            let _ = writeln!(text, "{tag}  - {}", compact(value));
        }
    };
    let year = citation
        .year
        .map(|year| year.to_string())
        .unwrap_or_default();
    let (start, end) = citation
        .pages
        .split_once("--")
        .unwrap_or((&citation.pages, ""));
    field("ID", &citation.key);
    field("TI", title);
    for author in &citation.authors {
        field("AU", author);
    }
    for (tag, value) in [
        ("PY", year.as_str()),
        ("T2", &citation.venue),
        ("PB", &citation.publisher),
        ("VL", &citation.volume),
        ("IS", &citation.issue),
        ("SP", start),
        ("EP", end),
        ("DO", &citation.doi),
        ("UR", url),
    ] {
        field(tag, value);
    }
    text.push_str("ER  -\n");
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bibliography_round_trip_keeps_citation_metadata_and_multiline_titles() -> Result<()> {
        let bib = r#"@string{lab = "Lab Reports"}
            @article{Garcia2025, title = {Measurement under
              varying loads}, author = {Garc{\'{i}}a, Ana and {Systems Laboratory}},
              year = {2025}, journal = lab, volume = {4}, number = {2}, pages = {11--18},
              doi = {https://dx.doi.org/10.1234/LOAD.1}}"#;
        let parsed = parse_bibliography(bib, BibliographyFormat::BibTeX)?;
        let entry = &parsed.sources[0];
        assert_eq!(entry.title, "Measurement under varying loads");
        assert_eq!(
            entry.citation.authors,
            ["García, Ana", "Systems Laboratory"]
        );
        assert_eq!(entry.citation.venue, "Lab Reports");
        assert_eq!(entry.citation.pages, "11--18");
        assert_eq!(entry.url, "https://doi.org/10.1234/load.1");
        let bibtex = bibtex_entry(&entry.title, &entry.url, &entry.citation)?;
        let ris = ris_entry(&entry.title, &entry.url, &entry.citation)?;
        assert_eq!(
            parse_bibliography(&bibtex, BibliographyFormat::BibTeX)?
                .sources
                .as_slice(),
            std::slice::from_ref(entry)
        );
        assert_eq!(
            parse_bibliography(&ris, BibliographyFormat::Ris)?
                .sources
                .as_slice(),
            std::slice::from_ref(entry)
        );
        Ok(())
    }

    #[test]
    fn metadata_parsing_reports_incomplete_records_and_normalizes_identifiers() -> Result<()> {
        let ris = "\u{feff}TY  - JOUR\r\nTI  - Measuring\r\n      period accurately\r\nDO  - DOI:10.1234/A+B\r\nPY  - 2026/02/01/\r\nER  -\r\nTY  - GEN\r\nER  -\r\n";
        let parsed = parse_bibliography(ris, BibliographyFormat::Ris)?;
        assert_eq!(parsed.untitled, 1);
        assert_eq!(parsed.sources[0].title, "Measuring period accurately");
        assert_eq!(parsed.sources[0].citation.year, Some(2026));
        assert_eq!(
            normalize_doi("https://doi.org/10.1234/A%2BB").as_deref(),
            Some("10.1234/a+b")
        );
        assert!(
            parse_bibliography("TY  - JOUR\nTI  - Partial record", BibliographyFormat::Ris)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn large_collaborations_have_compact_references_and_complete_exports() -> Result<()> {
        let citation = Citation {
            key: "Lab2026".into(),
            authors: (0..1000)
                .map(|number| format!("Author{number}, Alex"))
                .collect(),
            ..Default::default()
        };
        assert!(citation.short_author_list().ends_with(" et al."));
        assert!(citation.reference("A physics collaboration").len() < 160);
        let export = bibtex_entry("A physics collaboration", "", &citation)?;
        assert_eq!(
            parse_bibliography(&export, BibliographyFormat::BibTeX)?.sources[0]
                .citation
                .authors
                .len(),
            1000
        );
        Ok(())
    }
}
