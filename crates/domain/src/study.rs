use anyhow::{Result, ensure};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub citation: Option<Box<crate::citations::Citation>>,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudyAvailability {
    pub enabled: bool,
    /// Daily limits ordered Monday through Sunday.
    pub weekdays: [u16; 7],
    pub overrides: BTreeMap<NaiveDate, u16>,
}

impl Default for StudyAvailability {
    fn default() -> Self {
        Self {
            enabled: false,
            weekdays: [60; 7],
            overrides: BTreeMap::new(),
        }
    }
}

impl StudyAvailability {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.weekdays
                .iter()
                .chain(self.overrides.values())
                .all(|&minutes| minutes <= 480),
            "Study availability must be 0–480 minutes per day"
        );
        Ok(())
    }

    pub fn budget_on(&self, date: NaiveDate, daily_budget: i64) -> i64 {
        if self.enabled {
            i64::from(
                self.overrides
                    .get(&date)
                    .copied()
                    .unwrap_or(self.weekdays[date.weekday().num_days_from_monday() as usize]),
            )
        } else {
            daily_budget
        }
    }

    pub fn validate_budget(&self, daily_budget: i64) -> Result<()> {
        self.validate()?;
        ensure!(
            self.enabled || (15..=480).contains(&daily_budget),
            "Daily study budget must be 15–480 minutes"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoveStudyBlock {
    pub id: String,
    pub original_date: String,
    pub date: String,
    pub budget: i64,
}

#[derive(Debug, Clone, Default)]
pub struct StudyDay {
    pub planned: i64,
    pub completed: i64,
    pub focus: i64,
}

#[derive(Debug, Clone, Default)]
pub struct StudyWeek {
    pub days: [StudyDay; 7],
    pub overdue: i64,
    /// Grades are ordered Again, Hard, Good, Easy.
    pub grades: [i64; 4],
}

pub enum NextAction<'a> {
    Block(&'a StudyStep, NaiveDate),
    Recall(usize),
}

pub fn next_action<'a>(
    steps: &'a [StudyStep],
    cards: &[crate::Card],
    workspace: Option<&str>,
    today: NaiveDate,
    now: DateTime<Utc>,
) -> Option<NextAction<'a>> {
    let next = steps
        .iter()
        .filter(|step| !step.completed && workspace.is_none_or(|id| id == step.workspace_id))
        .filter_map(|step| Some((crate::local_day(&step.date)?, step)))
        .min_by_key(|(date, step)| (*date, &step.id));
    if let Some((date, step)) = next
        && date <= today
    {
        return Some(NextAction::Block(step, date));
    }
    let due = cards
        .iter()
        .filter(|card| workspace.is_none_or(|id| card.workspace_id.as_deref() == Some(id)))
        .filter(|card| card.is_due(now))
        .count();
    if due > 0 {
        Some(NextAction::Recall(due))
    } else {
        next.map(|(date, step)| NextAction::Block(step, date))
    }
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
    plan_with_availability(
        start,
        end,
        minutes,
        daily_budget,
        &StudyAvailability::default(),
        existing,
    )
}

pub fn plan_with_availability(
    start: NaiveDate,
    end: NaiveDate,
    minutes: i64,
    daily_budget: i64,
    availability: &StudyAvailability,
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
    availability.validate_budget(daily_budget)?;
    let mut workload = HashMap::new();
    for &(date, minutes) in existing {
        let used = workload.entry(date).or_insert(0_i64);
        *used = used.saturating_add(minutes.max(0));
    }
    let mut remaining = minutes;
    let mut result = Vec::new();
    for offset in 1..=days {
        let date = end - Duration::days(offset);
        let used = workload.get(&date).copied().unwrap_or(0);
        let available = (availability.budget_on(date, daily_budget) - used).max(0);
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
        "This plan is short by {remaining} min. Start earlier, reduce the estimate, or increase availability."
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

    #[test]
    fn daily_limits_and_overrides_skip_days_and_reserve_existing_work() {
        let mon = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        let tue = mon + Duration::days(1);
        let wed = mon + Duration::days(2);
        let thu = mon + Duration::days(3);
        let fri = mon + Duration::days(4);
        let mut schedule = StudyAvailability {
            enabled: true,
            weekdays: [60, 0, 35, 90, 70, 0, 0],
            overrides: BTreeMap::from([(thu, 0), (tue, 15)]),
        };
        let commitments = [(mon, 45), (wed, 13), (wed, 7)];
        assert_eq!(
            plan_with_availability(mon, fri, 36, 60, &schedule, &commitments).unwrap(),
            vec![(mon, 6), (tue, 15), (wed, 15)]
        );
        assert!(
            plan_with_availability(mon, fri, 46, 60, &schedule, &commitments)
                .unwrap_err()
                .to_string()
                .contains("short by 1 min")
        );
        schedule.enabled = false;
        assert_eq!(
            plan_with_availability(mon, fri, 36, 60, &schedule, &commitments).unwrap(),
            vec![(thu, 36)]
        );
        schedule.overrides.insert(wed, 481);
        assert!(schedule.validate().is_err());
    }

    #[test]
    fn next_action_prioritizes_missed_work_and_respects_workspace() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let now = today.and_hms_opt(12, 0, 0).unwrap().and_utc();
        let step = |id: &str, workspace: &str, offset, completed| StudyStep {
            id: id.into(),
            workspace_id: workspace.into(),
            date: (today + Duration::days(offset)).to_string(),
            completed,
            ..Default::default()
        };
        let cards = [crate::Card {
            workspace_id: Some("math".into()),
            due_at: now.to_rfc3339(),
            ..Default::default()
        }];
        let blocks = [
            step("physics", "physics", -4, false),
            step("complete", "math", -2, true),
            step("later", "math", 1, false),
        ];
        assert!(matches!(
            next_action(&blocks, &cards, Some("math"), today, now),
            Some(NextAction::Recall(1))
        ));
        assert!(
            matches!(next_action(&blocks, &cards, None, today, now), Some(NextAction::Block(step, _)) if step.id == "physics")
        );
        assert!(
            matches!(next_action(&blocks, &[], Some("math"), today, now), Some(NextAction::Block(step, _)) if step.id == "later")
        );
        let due_today = [step("today", "math", 0, false)];
        assert!(
            matches!(next_action(&due_today, &cards, Some("math"), today, now), Some(NextAction::Block(step, date)) if step.id == "today" && date == today)
        );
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
