//! The public ASCII Diagrams dataset is fetched on request and never bundled.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{io::Read, time::Duration};

pub const CATALOG_PAGE: &str = "https://asciidiagrams.github.io/";
const DATASET: &str = "https://asciidiagrams.github.io/agg.json";
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Deserialize)]
pub struct Diagram {
    pub name: String,
    pub url: String,
    pub ascii: String,
    #[serde(default)]
    codes: serde_json::Value,
}

impl Diagram {
    pub fn search_text(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}",
            self.name, self.url, self.ascii, self.codes
        )
        .to_lowercase()
    }

    pub fn note_markdown(&self) -> String {
        let longest_run = self
            .ascii
            .split(|ch| ch != '`')
            .map(str::len)
            .max()
            .unwrap_or(0);
        let fence = "`".repeat((longest_run + 1).max(3));
        let mut note = format!("{fence}text\n{}\n{fence}\n", self.ascii);
        if let Ok(url) = reqwest::Url::parse(&self.url)
            && url.scheme() == "https"
            && !url.as_str().contains(['<', '>'])
        {
            note.push_str(&format!("\n[Original source](<{url}>)\n"));
        }
        note
    }
}

pub fn load() -> Result<Vec<Diagram>> {
    let response = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(30))
        .build()?
        .get(DATASET)
        .send()
        .context("Could not fetch the ASCII Diagrams catalog")?
        .error_for_status()?;
    let mut json = Vec::new();
    response.take(MAX_BYTES as u64 + 1).read_to_end(&mut json)?;
    parse(&json)
}

fn parse(json: &[u8]) -> Result<Vec<Diagram>> {
    ensure!(json.len() <= MAX_BYTES, "ASCII catalog exceeds 16 MiB");
    let entries: Vec<Diagram> =
        serde_json::from_slice(json).context("Could not read the ASCII Diagrams catalog")?;
    ensure!(
        entries.len() <= 10_000,
        "ASCII catalog has too many entries"
    );
    Ok(entries)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_catalog_shape_without_trimming_diagram_cells() {
        let source = br#"[{"name":"Circuit","url":"https://example.com/circuit","ascii":"  +--+  \n  |  |\n","codes":[[{"content":"Figure"}]]}]"#;
        let entries = super::parse(source).unwrap();
        assert_eq!(entries[0].ascii, "  +--+  \n  |  |\n");
        assert!(entries[0].search_text().contains("figure"));
        assert!(
            entries[0]
                .note_markdown()
                .starts_with("```text\n  +--+  \n  |  |\n\n```")
        );
        assert!(
            entries[0]
                .note_markdown()
                .contains("[Original source](<https://example.com/circuit>)")
        );
    }
}
