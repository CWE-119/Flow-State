//! UI-independent workspace models and invariants.
pub mod canvas;
pub mod circuit_check;
pub mod circuitikz;
pub mod citations;
pub mod coach;
pub mod completion;
pub mod diagrams;
pub mod intelligence;
pub mod linter;
pub mod note_query;
pub mod planner;
pub mod plugins;
pub mod study;
use anyhow::{Result, ensure};
use chrono::{DateTime, Duration, Utc};
pub use plugins::{FeaturePlugin, PluginConfig, PluginPreset, PluginWeight};
use serde::{Deserialize, Serialize};

pub const MAX_TEXT: usize = 2 * 1024 * 1024;
pub fn validate_title(title: &str) -> Result<()> {
    ensure!(
        !title.trim().is_empty() && title.chars().count() <= 240,
        "Title must contain 1–240 characters"
    );
    Ok(())
}
/// Five-stage knowledge lifecycle (Academic OS Blueprint §4.1):
/// Captured → Processing → Structured → Validated → Mastered.
#[derive(
    Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeStage {
    #[default]
    Captured,
    Processing,
    Structured,
    Validated,
    Mastered,
}

impl KnowledgeStage {
    pub const ALL: [Self; 5] = [
        Self::Captured,
        Self::Processing,
        Self::Structured,
        Self::Validated,
        Self::Mastered,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Captured => "captured",
            Self::Processing => "processing",
            Self::Structured => "structured",
            Self::Validated => "validated",
            Self::Mastered => "mastered",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "processing" => Self::Processing,
            "structured" => Self::Structured,
            "validated" => Self::Validated,
            "mastered" => Self::Mastered,
            _ => Self::Captured,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Captured => "Captured",
            Self::Processing => "Processing",
            Self::Structured => "Structured",
            Self::Validated => "Validated",
            Self::Mastered => "Mastered",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Captured => "Raw lecture notes, references, or unfinished ideas",
            Self::Processing => "Actively studying, solving examples, and clarifying concepts",
            Self::Structured => "Reconstructed in your own words with equations and diagrams",
            Self::Validated => "Verified through practice problems or active recall",
            Self::Mastered => "Long-term understanding (return to review if recall decays)",
        }
    }

    pub fn step_index(self) -> u8 {
        match self {
            Self::Captured => 1,
            Self::Processing => 2,
            Self::Structured => 3,
            Self::Validated => 4,
            Self::Mastered => 5,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Captured => Self::Processing,
            Self::Processing => Self::Structured,
            Self::Structured => Self::Validated,
            Self::Validated | Self::Mastered => Self::Mastered,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Captured | Self::Processing => Self::Captured,
            Self::Structured => Self::Processing,
            Self::Validated => Self::Structured,
            Self::Mastered => Self::Validated,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub content: String,
    pub folder_id: Option<i64>,
    pub revision: i64,
    pub pinned: bool,
    #[serde(default)]
    pub important: bool,
    #[serde(default)]
    pub stage: KnowledgeStage,
    #[serde(default)]
    pub last_viewed_at: String,
    pub tags: String,
    pub updated_at: String,
}
/// Tags as the native app stores them: a comma-separated list.
///
/// The web app stores a JSON array such as `["circuits","exam"]` in the same
/// column; those values are converted so migrated notes show plain tags.
pub fn normalize_tags(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('[')
        && let Ok(tags) = serde_json::from_str::<Vec<String>>(trimmed)
    {
        return tags
            .iter()
            .map(|tag| tag.trim().trim_start_matches('#').replace(',', " "))
            .filter(|tag| !tag.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
    }
    raw.to_owned()
}

impl Note {
    /// Individual tags without the leading `#`, in display order.
    pub fn tag_list(&self) -> impl Iterator<Item = &str> {
        self.tags
            .split(',')
            .map(|tag| tag.trim().trim_start_matches('#').trim())
            .filter(|tag| !tag.is_empty())
    }

    pub fn validate(&self) -> Result<()> {
        validate_title(&self.title)?;
        ensure!(
            self.content.len() <= MAX_TEXT,
            "Note exceeds the 2 MiB limit"
        );
        ensure!(self.tags.len() <= 4096, "Tags exceed the limit");
        Ok(())
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Folder {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub position: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct GlossaryTerm {
    pub id: String,
    pub term: String,
    pub description: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub completed: bool,
    pub priority: String,
    pub due_date: String,
    pub repeat_type: String,
    pub repeat_interval: u32,
    pub repeat_days: Vec<u8>,
    pub repeat_limit: Option<u32>,
    pub repeat_count: u32,
    pub repeat_end_date: String,
    pub category_id: Option<String>,
}

impl Default for Task {
    fn default() -> Self {
        Self {
            id: 0,
            title: String::new(),
            completed: false,
            priority: "medium".into(),
            due_date: String::new(),
            repeat_type: "none".into(),
            repeat_interval: 1,
            repeat_days: Vec::new(),
            repeat_limit: None,
            repeat_count: 0,
            repeat_end_date: String::new(),
            category_id: None,
        }
    }
}

impl Task {
    pub fn due_day(&self) -> Option<chrono::NaiveDate> {
        local_day(&self.due_date)
    }
}

pub fn local_day(value: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .or_else(|| {
            DateTime::parse_from_rfc3339(value)
                .ok()
                .map(|date| date.with_timezone(&chrono::Local).date_naive())
        })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskCategory {
    pub id: String,
    pub name: String,
    pub color: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Card {
    pub id: String,
    pub question: String,
    pub answer: String,
    pub note_id: Option<i64>,
    #[serde(default)]
    pub workspace_id: Option<String>,
    #[serde(default)]
    pub glossary_id: Option<String>,
    pub due_at: String,
    pub interval: f64,
    pub ease: f64,
    pub repetitions: i64,
    pub revision: i64,
}

impl Card {
    pub fn is_due(&self, now: DateTime<Utc>) -> bool {
        DateTime::parse_from_rfc3339(&self.due_at).is_ok_and(|due| due <= now)
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Grade {
    Again,
    Hard,
    Good,
    Easy,
}
pub fn review(card: &Card, grade: Grade, now: DateTime<Utc>) -> Card {
    let mut next = card.clone();
    match grade {
        Grade::Again => {
            next.interval = 0.;
            next.repetitions = 0;
            next.ease = (next.ease - 0.2).max(1.3);
        }
        Grade::Hard => {
            next.repetitions += 1;
            next.interval = (next.interval * 1.2).ceil().max(1.);
            next.ease = (next.ease - 0.15).max(1.3);
        }
        Grade::Good => {
            next.repetitions += 1;
            next.interval = match next.repetitions {
                1 => 1.,
                2 => 6.,
                _ => (next.interval * next.ease).ceil(),
            };
        }
        Grade::Easy => {
            next.repetitions += 1;
            next.interval = if next.interval == 0. {
                4.
            } else {
                (next.interval * next.ease * 1.3).ceil()
            };
            next.ease += 0.15;
        }
    }
    next.interval = next.interval.min(3650.);
    next.due_at = (now
        + if matches!(grade, Grade::Again) {
            Duration::minutes(10)
        } else {
            Duration::days(next.interval as i64)
        })
    .to_rfc3339();
    next.revision += 1;
    next
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Drawing {
    pub id: i64,
    pub title: String,
    pub data: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawingSummary {
    pub id: i64,
    pub title: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Stroke {
    pub points: Vec<[f32; 2]>,
    pub color: [u8; 3],
    pub width: f32,
    #[serde(default)]
    pub erase: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Board {
    pub format: String,
    pub strokes: Vec<Stroke>,
    #[serde(default)]
    pub objects: Vec<canvas::CanvasObject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_source: Option<serde_json::Value>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Workspace {
    pub notes: Vec<Note>,
    pub folders: Vec<Folder>,
    #[serde(default)]
    pub glossary: Vec<GlossaryTerm>,
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub task_categories: Vec<TaskCategory>,
    pub cards: Vec<Card>,
    pub drawings: Vec<DrawingSummary>,
    pub focus_minutes: i64,
    pub sessions: i64,
    pub reminders: Vec<Reminder>,
    pub deadlines: Vec<Deadline>,
    pub activity: Vec<FocusDay>,
    pub projects: Vec<study::Project>,
    pub study_steps: Vec<study::StudyStep>,
    #[serde(default)]
    pub study_availability: study::StudyAvailability,
    pub readings: Vec<study::Reading>,
    pub project_minutes: std::collections::BTreeMap<String, i64>,
}
/// The languages of fenced blocks that draw something, with other names people use for them.
const DRAWN: [(&str, &[&str]); 16] = [
    (
        "circuitikz",
        &["circuit", "circuits", "circuit-tikz", "ckt"],
    ),
    ("tikz", &["tikzpicture", "pgf"]),
    ("geometry", &[]),
    ("network", &[]),
    ("plot", &["graph-plot", "function-plot"]),
    ("openscad", &["scad"]),
    ("mermaid", &["mermaidjs"]),
    ("dbml", &[]),
    ("svg", &[]),
    ("wavedrom", &["wavejson", "wave"]),
    ("schemdraw", &[]),
    ("glossary", &[]),
    ("question", &[]),
    ("notes", &[]),
    ("latex", &[]),
    ("tex", &[]),
];

/// The language a fence means: its first word, in lower case, without a slip such as `circutikz`
/// in the long names nothing else resembles. Languages that draw nothing stay as they are.
pub fn fence_language(info: &str) -> &str {
    let word = info
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_matches(['{', '}', '.']);
    let lower = word.to_ascii_lowercase();
    for (name, others) in DRAWN {
        if lower == name || others.contains(&lower.as_str()) {
            return name;
        }
    }
    if lower.len() >= 6 {
        for name in ["circuitikz", "openscad", "schemdraw", "wavedrom", "mermaid"] {
            let slips = if name.len() >= 9 { 2 } else { 1 };
            if edits(&lower, name) <= slips {
                return name;
            }
        }
    }
    info
}

/// How many letters to add, drop, change or swap with their neighbour to turn `a` into `b`.
fn edits(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut best = (rows[i - 1][j] + 1)
                .min(row[j - 1] + 1)
                .min(rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            row.push(best);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// Explicitly selected content only. No provider credentials or arbitrary paths.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareBundle {
    pub format: String,
    pub notes: Vec<SharedNote>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedNote {
    pub original_id: i64,
    pub title: String,
    pub content: String,
    pub tags: String,
    #[serde(default)]
    pub stage: KnowledgeStage,
    pub annotations: Option<serde_json::Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    pub sequence: i64,
    pub entity: String,
    pub entity_id: String,
    pub action: String,
    pub at: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fence_languages_forgive_slips() {
        for info in [
            "circuitikz",
            "circutikz",
            "CircuiTikZ",
            "circuittikz",
            "circuit",
        ] {
            assert_eq!(super::fence_language(info), "circuitikz", "{info}");
        }
        assert_eq!(super::fence_language("mermiad"), "mermaid");
        assert_eq!(super::fence_language("scad"), "openscad");
        for info in ["python", "text", "hdl", "", "rust ignore", "scheme"] {
            assert_eq!(super::fence_language(info), info);
        }
    }

    #[test]
    fn web_tag_arrays_become_native_tag_lists() {
        assert_eq!(normalize_tags(r#"["circuits","exam"]"#), "circuits, exam");
        assert_eq!(normalize_tags(r##"[" #lab ", "", "a,b"]"##), "lab, a b");
        assert_eq!(normalize_tags("circuits, exam"), "circuits, exam");
        assert_eq!(normalize_tags("[draft"), "[draft");
        let note = Note {
            tags: "#circuits, , exam ".into(),
            ..Default::default()
        };
        assert_eq!(note.tag_list().collect::<Vec<_>>(), ["circuits", "exam"]);
    }
    #[test]
    fn recall_grades_follow_existing_schedule() {
        let now = Utc::now();
        let card = Card {
            id: "a".into(),
            question: "Q".into(),
            answer: "A".into(),
            note_id: None,
            due_at: now.to_rfc3339(),
            interval: 0.,
            ease: 2.5,
            repetitions: 0,
            revision: 1,
            ..Default::default()
        };
        let first = review(&card, Grade::Good, now);
        assert_eq!(first.interval, 1.);
        assert_eq!(review(&first, Grade::Good, now).interval, 6.);
        assert_eq!(review(&first, Grade::Again, now).repetitions, 0);
        assert_eq!(review(&card, Grade::Easy, now).interval, 4.);
    }
    #[test]
    fn knowledge_stage_transitions_and_parses_losslessly() {
        let mut stage = KnowledgeStage::default();
        assert_eq!(stage, KnowledgeStage::Captured);
        for expected in KnowledgeStage::ALL {
            assert_eq!(KnowledgeStage::from_str_lossy(expected.as_str()), expected);
            assert_eq!(stage, expected);
            stage = stage.next();
        }
        assert_eq!(KnowledgeStage::Mastered.next(), KnowledgeStage::Mastered);
        assert_eq!(KnowledgeStage::Mastered.prev(), KnowledgeStage::Validated);
        assert_eq!(KnowledgeStage::Captured.prev(), KnowledgeStage::Captured);
        assert_eq!(
            KnowledgeStage::from_str_lossy("unknown"),
            KnowledgeStage::Captured
        );
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Reminder {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub due_date: String,
    pub completed: bool,
}
impl Reminder {
    pub fn due_day(&self) -> Option<chrono::NaiveDate> {
        local_day(&self.due_date)
    }

    pub fn due_at(&self) -> Option<DateTime<Utc>> {
        local_due_at(&self.due_date)
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Deadline {
    pub id: String,
    pub title: String,
    pub context: String,
    pub source: String,
    pub start: Option<String>,
    pub end: String,
    pub url: Option<String>,
}
impl Deadline {
    pub fn due_day(&self) -> Option<chrono::NaiveDate> {
        local_day(&self.end)
    }

    /// All-day due dates expire at the end of that day in the user's local timezone.
    pub fn due_at(&self) -> Option<DateTime<Utc>> {
        local_due_at(&self.end)
    }
}

fn local_due_at(value: &str) -> Option<DateTime<Utc>> {
    use chrono::TimeZone;
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|d| d.with_timezone(&Utc))
        .or_else(|| {
            let date = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()?;
            chrono::Local
                .from_local_datetime(&date.and_hms_opt(23, 59, 59)?)
                .latest()
                .map(|d| d.with_timezone(&Utc))
        })
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusDay {
    pub date: String,
    pub minutes: i64,
    pub sessions: i64,
}
