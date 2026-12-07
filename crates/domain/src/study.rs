use anyhow::{Result, ensure};
use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub description: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Reading {
    pub id: String,
    pub workspace_id: String,
    pub title: String,
    pub url: String,
    pub completed: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StudyStep {
    pub id: String,
    pub workspace_id: String,
    pub deadline_id: Option<String>,
    pub title: String,
    pub date: String,
    pub minutes: i64,
    pub completed: bool,
    pub target_end: String,
}

#[derive(Debug, Clone)]
pub enum StudyLink {
    Note(i64),
    Deadline(String),
    Session(i64),
}

#[derive(Debug, Clone)]
pub enum StudyItem {
    Workspace(String),
    Reading(String),
    Step(String),
    Card { id: String, revision: i64 },
}

#[derive(Debug, Clone)]
pub struct PlanRequest {
    pub workspace: String,
    pub deadline: Option<String>,
    pub title: String,
    pub start: Option<String>,
    pub end: String,
    pub minutes: i64,
    pub budget: i64,
}

#[derive(Debug, Clone)]
pub struct FocusSession {
    pub id: i64,
    pub date: String,
    pub minutes: i64,
    pub title: String,
    pub started_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct StudyResources {
    pub deadlines: Vec<String>,
    pub sessions: Vec<i64>,
    pub recent_sessions: Vec<FocusSession>,
}
/// Plan backwards from an exclusive deadline, preserving existing daily workload.
pub fn plan(
    start: NaiveDate,
    end: NaiveDate,
    minutes: i64,
    daily_budget: i64,
    existing: &[(NaiveDate, i64)],
) -> Result<Vec<(NaiveDate, i64)>> {
    let days = (end - start).num_days();
    ensure!(
        (1..=366).contains(&days),
        "Deadline must be tomorrow through one year from the start date"
    );
    ensure!(
        (1..=60000).contains(&minutes),
        "Estimated study time must be 1–60000 minutes"
    );
    ensure!(
        (15..=480).contains(&daily_budget),
        "Daily study budget must be 15–480 minutes"
    );
    let mut remaining = minutes;
    let mut result = Vec::new();
    for offset in 1..=days {
        let date = end - Duration::days(offset);
        let used: i64 = existing
            .iter()
            .filter(|(d, _)| *d == date)
            .map(|(_, m)| *m)
            .sum();
        let available = (daily_budget - used).max(0);
        let amount = available.min(remaining);
        if amount > 0 {
            result.push((date, amount));
            remaining -= amount;
        }
        if remaining == 0 {
            break;
        }
    }
    ensure!(
        remaining == 0,
        "This plan exceeds your available study time by {remaining} minutes. Start earlier or raise the daily budget."
    );
    result.reverse();
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn respects_other_course_workload() {
        let start = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        let end = start + Duration::days(3);
        let steps = plan(start, end, 90, 60, &[(end - Duration::days(1), 45)]).unwrap();
        assert_eq!(steps.iter().map(|(_, m)| m).sum::<i64>(), 90);
        assert_eq!(steps.last().unwrap().1, 15);
        assert!(plan(start, end, 200, 60, &[]).is_err());
    }
}

/// Extract wiki-link targets once per note, including display aliases and anchors.
/// Unclosed links are ignored and duplicate targets are collapsed.
pub fn wiki_targets(content: &str) -> Vec<String> {
    use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};
    let mut seen = std::collections::HashSet::new();
    Parser::new_ext(content, Options::ENABLE_WIKILINKS)
        .filter_map(|event| {
            let Event::Start(Tag::Link {
                link_type: LinkType::WikiLink { .. },
                dest_url,
                ..
            }) = event
            else {
                return None;
            };
            let target = dest_url.split('#').next().unwrap_or_default().trim();
            (!target.is_empty() && seen.insert(target.to_lowercase())).then(|| target.to_owned())
        })
        .collect()
}

pub fn mentions_title(content: &str, title: &str) -> bool {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
    let title = title.trim().to_lowercase();
    let word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let mut excluded = 0usize;
    !title.is_empty()
        && Parser::new_ext(content, Options::ENABLE_WIKILINKS).any(|event| match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Link { .. } | Tag::Image { .. }) => {
                excluded += 1;
                false
            }
            Event::End(TagEnd::CodeBlock | TagEnd::Link | TagEnd::Image) => {
                excluded = excluded.saturating_sub(1);
                false
            }
            Event::Text(text) if excluded == 0 => {
                let text = text.to_lowercase();
                text.match_indices(&title).any(|(index, _)| {
                    !text[..index].chars().next_back().is_some_and(word)
                        && !text[index + title.len()..].chars().next().is_some_and(word)
                })
            }
            _ => false,
        })
}

#[cfg(test)]
mod link_tests {
    #[test]
    fn aliases_anchors_unicode_and_unclosed_links() {
        assert_eq!(
            super::wiki_targets("[[α|Alpha]] [[Note#Section]] [[α]] `[[Not a link]]` [[ missing"),
            vec!["α", "Note"]
        );
    }
}
