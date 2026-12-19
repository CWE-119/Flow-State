//! Phase 3 — Learning Intelligence domain engine (gated by `FeaturePlugin::LearningIntelligence`).
//!
//! Provides:
//! - Multi-type structured Question Bank (Multiple Choice, Numeric with tolerance/unit, Short Answer, Proof/Derivation)
//! - Deterministic Question Validation Engine with partial credit and mistake categorization
//! - Concept Mastery Tracking with FSRS-inspired stability & retrievability decay (reading never inflates mastery)
//! - Mistake Journal auto-populated on misses with repetition counts, root causes, and review scheduling
//! - Knowledge Dependency Graph (directed prerequisite DAG with cycle prevention and gap diagnosis)

use anyhow::{Result, ensure};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// Persistence key in SQLite `native_settings` (included in encrypted backups & sync).
pub const LEARNING_INTELLIGENCE_KEY: &str = "learning.intelligence.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasteryStatus {
    Pending,
    Weak,
    Learning,
    Mastered,
}

impl MasteryStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Weak => "Weak",
            Self::Learning => "Learning",
            Self::Mastered => "Mastered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MistakeCategory {
    Conceptual,
    Calculation,
    Memory,
    Misreading,
    Methodology,
}

impl MistakeCategory {
    pub const ALL: [Self; 5] = [
        Self::Conceptual,
        Self::Calculation,
        Self::Memory,
        Self::Misreading,
        Self::Methodology,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Conceptual => "Conceptual",
            Self::Calculation => "Calculation",
            Self::Memory => "Memory",
            Self::Misreading => "Misreading",
            Self::Methodology => "Methodology",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuestionKind {
    MultipleChoice {
        choices: Vec<String>,
        correct_index: usize,
    },
    Numeric {
        expected: f64,
        tolerance: f64,
        unit: String,
    },
    ShortAnswer {
        expected: String,
        keywords: Vec<String>,
    },
    Proof {
        key_steps: Vec<String>,
        reference: String,
    },
}

impl QuestionKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::MultipleChoice { .. } => "Multiple choice",
            Self::Numeric { .. } => "Numeric",
            Self::ShortAnswer { .. } => "Short answer",
            Self::Proof { .. } => "Proof / Derivation",
        }
    }

    pub fn reference_answer(&self) -> String {
        match self {
            Self::MultipleChoice {
                choices,
                correct_index,
            } => choices
                .get(*correct_index)
                .cloned()
                .unwrap_or_else(|| format!("Option {}", correct_index + 1)),
            Self::Numeric {
                expected,
                tolerance,
                unit,
            } => {
                let unit_suffix = if unit.trim().is_empty() {
                    String::new()
                } else {
                    format!(" {}", unit.trim())
                };
                if *tolerance > 0.0 {
                    format!("{expected} ± {tolerance}{unit_suffix}")
                } else {
                    format!("{expected}{unit_suffix}")
                }
            }
            Self::ShortAnswer { expected, .. } => expected.clone(),
            Self::Proof { reference, .. } => reference.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub prompt: String,
    pub kind: QuestionKind,
    pub explanation: String,
    pub concept_id: Option<String>,
    pub workspace_id: Option<String>,
    pub note_id: Option<i64>,
    /// Difficulty from 1 (easy) to 5 (hard).
    pub difficulty: u8,
    /// FSRS-inspired stability in days (interval until 90% retrievability).
    pub stability_days: f64,
    /// FSRS-inspired difficulty parameter in [1.0, 10.0].
    pub fsrs_difficulty: f64,
    pub reps: u32,
    pub lapses: u32,
    pub due_at: String,
}

impl Question {
    pub fn new(id: String, prompt: String, kind: QuestionKind, now: DateTime<Utc>) -> Self {
        Self {
            id,
            prompt,
            kind,
            explanation: String::new(),
            concept_id: None,
            workspace_id: None,
            note_id: None,
            difficulty: 3,
            stability_days: 1.0,
            fsrs_difficulty: 5.0,
            reps: 0,
            lapses: 0,
            due_at: now.to_rfc3339(),
        }
    }

    pub fn is_due(&self, now: DateTime<Utc>) -> bool {
        DateTime::parse_from_rfc3339(&self.due_at).is_ok_and(|dt| dt <= now)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationOutcome {
    Correct,
    Partial,
    Incorrect,
}

impl ValidationOutcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Correct => "Correct",
            Self::Partial => "Partial",
            Self::Incorrect => "Incorrect",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationResult {
    pub outcome: ValidationOutcome,
    /// Normalized score in [0.0, 1.0].
    pub score: f64,
    pub feedback: String,
    pub suggested_category: Option<MistakeCategory>,
    pub reference_answer: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Concept {
    pub id: String,
    pub title: String,
    pub description: String,
    pub workspace_id: Option<String>,
    pub note_id: Option<i64>,
    /// Raw mastery score in [0.0, 100.0] based strictly on validated recall/question attempts.
    pub mastery_score: f64,
    /// FSRS memory stability in days; controls how slowly mastery decays over time.
    pub stability_days: f64,
    pub attempts: u32,
    pub correct: u32,
    pub avg_response_secs: f64,
    pub last_tested_at: Option<String>,
}

impl Concept {
    pub fn new(id: String, title: String) -> Self {
        Self {
            id,
            title,
            description: String::new(),
            workspace_id: None,
            note_id: None,
            mastery_score: 0.0,
            stability_days: 3.0,
            attempts: 0,
            correct: 0,
            avg_response_secs: 0.0,
            last_tested_at: None,
        }
    }

    /// Time-decayed mastery in [0.0, 100.0] using FSRS power-law forgetting curve:
    /// `R(t, S) = (1 + t / (9 * S))^-1`.
    pub fn effective_mastery(&self, now: DateTime<Utc>) -> f64 {
        if self.attempts == 0 {
            return 0.0;
        }
        let elapsed_days = self
            .last_tested_at
            .as_deref()
            .and_then(|ts| DateTime::parse_from_rfc3339(ts).ok())
            .map(|dt| (now - dt.with_timezone(&Utc)).num_seconds().max(0) as f64 / 86_400.0)
            .unwrap_or(0.0);
        let stability = self.stability_days.max(0.5);
        let retrievability = 1.0 / (1.0 + elapsed_days / (9.0 * stability));
        // Keep a 35% conceptual floor for previously demonstrated mastery while decaying recall.
        (self.mastery_score * (0.35 + 0.65 * retrievability)).clamp(0.0, 100.0)
    }

    pub fn status(&self, now: DateTime<Utc>) -> MasteryStatus {
        if self.attempts == 0 {
            return MasteryStatus::Pending;
        }
        let score = self.effective_mastery(now);
        if score >= 80.0 && self.attempts >= 2 {
            MasteryStatus::Mastered
        } else if score >= 50.0 {
            MasteryStatus::Learning
        } else {
            MasteryStatus::Weak
        }
    }

    pub fn accuracy_pct(&self) -> f64 {
        if self.attempts == 0 {
            0.0
        } else {
            (self.correct as f64 / self.attempts as f64) * 100.0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MistakeRecord {
    pub id: String,
    pub question_id: Option<String>,
    pub concept_id: Option<String>,
    pub workspace_id: Option<String>,
    pub prompt: String,
    pub user_answer: String,
    pub correct_answer: String,
    pub reason: String,
    pub category: MistakeCategory,
    pub repetition_count: u32,
    pub created_at: String,
    pub next_review_at: String,
    pub resolved: bool,
}

impl MistakeRecord {
    pub fn is_due(&self, now: DateTime<Utc>) -> bool {
        !self.resolved
            && DateTime::parse_from_rfc3339(&self.next_review_at).is_ok_and(|dt| dt <= now)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PrerequisiteEdge {
    pub prerequisite_id: String,
    pub dependent_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LearningIntelligenceStore {
    pub concepts: Vec<Concept>,
    pub prerequisites: Vec<PrerequisiteEdge>,
    pub questions: Vec<Question>,
    pub mistakes: Vec<MistakeRecord>,
}

/// Parse a numeric answer supporting decimals, scientific notation, and simple fractions `a/b`,
/// returning `(value, remaining_unit_text)`.
pub fn parse_numeric_input(raw: &str) -> Option<(f64, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Split leading numeric token (possibly a fraction like `-3/4` or scientific `1.2e-3`).
    let mut end = 0;
    let bytes = trimmed.as_bytes();
    while end < bytes.len() {
        let ch = bytes[end] as char;
        if ch.is_ascii_digit() || matches!(ch, '.' | '+' | '-' | 'e' | 'E' | '/') {
            end += 1;
        } else {
            break;
        }
    }
    if end == 0 {
        return None;
    }
    let num_str = &trimmed[..end];
    let unit = trimmed[end..].trim().to_owned();
    let value = if let Some((a, b)) = num_str.split_once('/') {
        let num: f64 = a.trim().parse().ok()?;
        let den: f64 = b.trim().parse().ok()?;
        if den.abs() < f64::EPSILON {
            return None;
        }
        num / den
    } else {
        num_str.parse::<f64>().ok()?
    };
    value.is_finite().then_some((value, unit))
}

fn normalize_text(raw: &str) -> String {
    raw.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c.is_whitespace() {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Deterministic validation engine for structured questions.
///
/// For `Proof` questions, `self_grade` allows the learner to confirm self-evaluation after
/// comparing against the reference derivation; when `None`, step-keyword coverage gives a
/// preliminary score.
pub fn validate_answer(
    question: &Question,
    user_input: &str,
    selected_choice: Option<usize>,
    self_grade: Option<ValidationOutcome>,
) -> ValidationResult {
    let reference = question.kind.reference_answer();
    match &question.kind {
        QuestionKind::MultipleChoice {
            choices,
            correct_index,
        } => {
            let chosen = selected_choice.or_else(|| {
                let t = user_input.trim();
                if t.len() == 1 {
                    let b = t.as_bytes()[0].to_ascii_uppercase();
                    if b.is_ascii_uppercase() {
                        return Some((b - b'A') as usize);
                    }
                }
                t.parse::<usize>().ok().and_then(|n| n.checked_sub(1))
            });
            if chosen == Some(*correct_index) {
                ValidationResult {
                    outcome: ValidationOutcome::Correct,
                    score: 1.0,
                    feedback: if question.explanation.trim().is_empty() {
                        "Correct choice.".into()
                    } else {
                        question.explanation.clone()
                    },
                    suggested_category: None,
                    reference_answer: reference,
                }
            } else {
                let picked = chosen
                    .and_then(|i| choices.get(i))
                    .map(|s| format!("You chose “{s}”. "))
                    .unwrap_or_default();
                ValidationResult {
                    outcome: ValidationOutcome::Incorrect,
                    score: 0.0,
                    feedback: format!(
                        "{picked}Expected “{reference}”. {}",
                        question.explanation.trim()
                    )
                    .trim()
                    .to_owned(),
                    suggested_category: Some(MistakeCategory::Conceptual),
                    reference_answer: reference,
                }
            }
        }
        QuestionKind::Numeric {
            expected,
            tolerance,
            unit,
        } => {
            let Some((val, got_unit)) = parse_numeric_input(user_input) else {
                return ValidationResult {
                    outcome: ValidationOutcome::Incorrect,
                    score: 0.0,
                    feedback: format!("Could not parse a number. Expected {reference}."),
                    suggested_category: Some(MistakeCategory::Misreading),
                    reference_answer: reference,
                };
            };
            let tol = tolerance.abs().max(1e-9);
            let diff = (val - expected).abs();
            let value_ok = diff <= tol;
            let expected_unit = unit.trim();
            let unit_ok = expected_unit.is_empty()
                || got_unit.is_empty()
                || got_unit.eq_ignore_ascii_case(expected_unit);
            if value_ok && unit_ok {
                let unit_note = if !expected_unit.is_empty() && got_unit.is_empty() {
                    format!(" (Remember to include units: {expected_unit}.)")
                } else {
                    String::new()
                };
                ValidationResult {
                    outcome: ValidationOutcome::Correct,
                    score: 1.0,
                    feedback: format!("Within tolerance ({val} vs {expected} ± {tol}).{unit_note}"),
                    suggested_category: None,
                    reference_answer: reference,
                }
            } else if value_ok && !unit_ok {
                ValidationResult {
                    outcome: ValidationOutcome::Partial,
                    score: 0.6,
                    feedback: format!(
                        "Magnitude {val} is right, but unit “{got_unit}” does not match “{expected_unit}”."
                    ),
                    suggested_category: Some(MistakeCategory::Misreading),
                    reference_answer: reference,
                }
            } else if (val + expected).abs() <= tol {
                ValidationResult {
                    outcome: ValidationOutcome::Incorrect,
                    score: 0.25,
                    feedback: format!("Sign flip detected ({val} vs {reference})."),
                    suggested_category: Some(MistakeCategory::Calculation),
                    reference_answer: reference,
                }
            } else {
                ValidationResult {
                    outcome: ValidationOutcome::Incorrect,
                    score: 0.0,
                    feedback: format!("Off by {diff:.4}. Expected {reference}."),
                    suggested_category: Some(MistakeCategory::Calculation),
                    reference_answer: reference,
                }
            }
        }
        QuestionKind::ShortAnswer { expected, keywords } => {
            let got_norm = normalize_text(user_input);
            let exp_norm = normalize_text(expected);
            if got_norm.is_empty() {
                return ValidationResult {
                    outcome: ValidationOutcome::Incorrect,
                    score: 0.0,
                    feedback: format!("No answer entered. Reference: {expected}"),
                    suggested_category: Some(MistakeCategory::Memory),
                    reference_answer: reference,
                };
            }
            if !exp_norm.is_empty() && got_norm == exp_norm {
                return ValidationResult {
                    outcome: ValidationOutcome::Correct,
                    score: 1.0,
                    feedback: "Exact conceptual match.".into(),
                    suggested_category: None,
                    reference_answer: reference,
                };
            }
            let active_keywords: Vec<String> = if keywords.is_empty() {
                exp_norm
                    .split_whitespace()
                    .filter(|w| w.len() >= 4)
                    .map(str::to_owned)
                    .collect()
            } else {
                keywords
                    .iter()
                    .map(|k| normalize_text(k))
                    .filter(|k| !k.is_empty())
                    .collect()
            };
            if active_keywords.is_empty() {
                let matched = got_norm.contains(&exp_norm) || exp_norm.contains(&got_norm);
                return ValidationResult {
                    outcome: if matched {
                        ValidationOutcome::Correct
                    } else {
                        ValidationOutcome::Incorrect
                    },
                    score: if matched { 1.0 } else { 0.0 },
                    feedback: if matched {
                        "Matches expected answer.".into()
                    } else {
                        format!("Expected: {expected}")
                    },
                    suggested_category: (!matched).then_some(MistakeCategory::Memory),
                    reference_answer: reference,
                };
            }
            let mut missing = Vec::new();
            let mut hits = 0usize;
            for kw in &active_keywords {
                if got_norm.contains(kw) {
                    hits += 1;
                } else {
                    missing.push(kw.as_str());
                }
            }
            let ratio = hits as f64 / active_keywords.len() as f64;
            if ratio >= 0.75 {
                ValidationResult {
                    outcome: ValidationOutcome::Correct,
                    score: ratio,
                    feedback: format!("Covered {hits}/{} key concepts.", active_keywords.len()),
                    suggested_category: None,
                    reference_answer: reference,
                }
            } else if ratio >= 0.4 {
                ValidationResult {
                    outcome: ValidationOutcome::Partial,
                    score: ratio,
                    feedback: format!(
                        "Partial match ({hits}/{} key concepts). Missing: {}",
                        active_keywords.len(),
                        missing.join(", ")
                    ),
                    suggested_category: Some(MistakeCategory::Conceptual),
                    reference_answer: reference,
                }
            } else {
                ValidationResult {
                    outcome: ValidationOutcome::Incorrect,
                    score: ratio,
                    feedback: format!(
                        "Missing key concepts: {}. Reference: {expected}",
                        missing.join(", ")
                    ),
                    suggested_category: Some(MistakeCategory::Memory),
                    reference_answer: reference,
                }
            }
        }
        QuestionKind::Proof {
            key_steps,
            reference: ref_proof,
        } => {
            if let Some(outcome) = self_grade {
                let (score, cat) = match outcome {
                    ValidationOutcome::Correct => (1.0, None),
                    ValidationOutcome::Partial => (0.55, Some(MistakeCategory::Methodology)),
                    ValidationOutcome::Incorrect => (0.0, Some(MistakeCategory::Methodology)),
                };
                return ValidationResult {
                    outcome,
                    score,
                    feedback: match outcome {
                        ValidationOutcome::Correct => "Derivation verified.".into(),
                        ValidationOutcome::Partial => {
                            "Partial derivation — review the missing steps and log why.".into()
                        }
                        ValidationOutcome::Incorrect => {
                            "Derivation needs rework — added to Mistake Journal.".into()
                        }
                    },
                    suggested_category: cat,
                    reference_answer: ref_proof.clone(),
                };
            }
            let got_norm = normalize_text(user_input);
            let steps: Vec<String> = key_steps
                .iter()
                .map(|s| normalize_text(s))
                .filter(|s| !s.is_empty())
                .collect();
            if steps.is_empty() {
                let has_work = got_norm.split_whitespace().count() >= 5;
                return ValidationResult {
                    outcome: if has_work {
                        ValidationOutcome::Partial
                    } else {
                        ValidationOutcome::Incorrect
                    },
                    score: if has_work { 0.5 } else { 0.0 },
                    feedback:
                        "Compare your derivation with the reference proof and confirm self-grade."
                            .into(),
                    suggested_category: Some(MistakeCategory::Methodology),
                    reference_answer: ref_proof.clone(),
                };
            }
            let hits = steps
                .iter()
                .filter(|s| got_norm.contains(s.as_str()))
                .count();
            let ratio = hits as f64 / steps.len() as f64;
            let outcome = if ratio >= 0.75 {
                ValidationOutcome::Correct
            } else if ratio >= 0.4 {
                ValidationOutcome::Partial
            } else {
                ValidationOutcome::Incorrect
            };
            ValidationResult {
                outcome,
                score: ratio,
                feedback: format!(
                    "Detected {hits}/{} key derivation steps. Compare with reference proof to confirm.",
                    steps.len()
                ),
                suggested_category: (outcome != ValidationOutcome::Correct)
                    .then_some(MistakeCategory::Methodology),
                reference_answer: ref_proof.clone(),
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct AttemptInput<'a> {
    pub question_id: &'a str,
    pub user_answer: &'a str,
    pub validation: &'a ValidationResult,
    pub response_secs: f64,
    pub mistake_category: Option<MistakeCategory>,
    pub mistake_reason: &'a str,
    pub now: DateTime<Utc>,
}

impl LearningIntelligenceStore {
    pub fn from_json(raw: &str) -> Self {
        serde_json::from_str(raw).unwrap_or_default()
    }

    pub fn to_json(&self) -> Result<String> {
        let json = serde_json::to_string(self)?;
        ensure!(
            json.len() <= crate::MAX_TEXT,
            "Learning intelligence data exceeds storage limit"
        );
        Ok(json)
    }

    /// Returns true if adding `prerequisite_id -> dependent_id` would create a cycle.
    pub fn would_create_cycle(&self, prerequisite_id: &str, dependent_id: &str) -> bool {
        if prerequisite_id == dependent_id {
            return true;
        }
        // Check if `prerequisite_id` is already reachable from `dependent_id`.
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
        for edge in &self.prerequisites {
            adj.entry(edge.prerequisite_id.as_str())
                .or_default()
                .push(edge.dependent_id.as_str());
        }
        let mut visited = HashSet::new();
        let mut queue = VecDeque::from([dependent_id]);
        while let Some(curr) = queue.pop_front() {
            if curr == prerequisite_id {
                return true;
            }
            if !visited.insert(curr) {
                continue;
            }
            if let Some(nexts) = adj.get(curr) {
                for &n in nexts {
                    queue.push_back(n);
                }
            }
        }
        false
    }

    pub fn add_prerequisite(&mut self, prerequisite_id: &str, dependent_id: &str) -> Result<()> {
        ensure!(
            self.concepts.iter().any(|c| c.id == prerequisite_id)
                && self.concepts.iter().any(|c| c.id == dependent_id),
            "Both prerequisite and dependent concepts must exist"
        );
        ensure!(
            !self.would_create_cycle(prerequisite_id, dependent_id),
            "Cannot add prerequisite: it would create a circular dependency"
        );
        let edge = PrerequisiteEdge {
            prerequisite_id: prerequisite_id.to_owned(),
            dependent_id: dependent_id.to_owned(),
        };
        if !self.prerequisites.contains(&edge) {
            self.prerequisites.push(edge);
        }
        Ok(())
    }

    pub fn remove_concept(&mut self, concept_id: &str) {
        self.concepts.retain(|c| c.id != concept_id);
        self.prerequisites
            .retain(|e| e.prerequisite_id != concept_id && e.dependent_id != concept_id);
        for q in &mut self.questions {
            if q.concept_id.as_deref() == Some(concept_id) {
                q.concept_id = None;
            }
        }
    }

    /// Recursively diagnose weak or unmastered prerequisite concepts that should be strengthened
    /// before continuing to drill `concept_id`.
    pub fn diagnose_prerequisite_gaps(
        &self,
        concept_id: &str,
        now: DateTime<Utc>,
    ) -> Vec<&Concept> {
        let mut parents: HashMap<&str, Vec<&str>> = HashMap::new();
        for edge in &self.prerequisites {
            parents
                .entry(edge.dependent_id.as_str())
                .or_default()
                .push(edge.prerequisite_id.as_str());
        }
        let by_id: HashMap<&str, &Concept> =
            self.concepts.iter().map(|c| (c.id.as_str(), c)).collect();
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        if let Some(ps) = parents.get(concept_id) {
            for &p in ps {
                queue.push_back(p);
            }
        }
        let mut gaps = Vec::new();
        while let Some(id) = queue.pop_front() {
            if !visited.insert(id) {
                continue;
            }
            if let Some(&concept) = by_id.get(id)
                && matches!(
                    concept.status(now),
                    MasteryStatus::Pending | MasteryStatus::Weak
                )
            {
                gaps.push(concept);
            }
            if let Some(ps) = parents.get(id) {
                for &p in ps {
                    queue.push_back(p);
                }
            }
        }
        gaps.sort_by(|a, b| {
            a.effective_mastery(now)
                .total_cmp(&b.effective_mastery(now))
                .then_with(|| a.title.cmp(&b.title))
        });
        gaps
    }

    /// Topological depth per concept for clean left-to-right layered prerequisite visualization.
    pub fn topological_layers(&self, workspace_id: Option<&str>) -> BTreeMap<usize, Vec<String>> {
        let allowed: HashSet<&str> = self
            .concepts
            .iter()
            .filter(|c| workspace_id.is_none_or(|w| c.workspace_id.as_deref() == Some(w)))
            .map(|c| c.id.as_str())
            .collect();
        let mut indegree: HashMap<&str, usize> = allowed.iter().map(|&id| (id, 0)).collect();
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
        for edge in &self.prerequisites {
            if allowed.contains(edge.prerequisite_id.as_str())
                && allowed.contains(edge.dependent_id.as_str())
            {
                adj.entry(edge.prerequisite_id.as_str())
                    .or_default()
                    .push(edge.dependent_id.as_str());
                *indegree.entry(edge.dependent_id.as_str()).or_insert(0) += 1;
            }
        }
        let mut depth: HashMap<&str, usize> = HashMap::new();
        let mut queue: VecDeque<&str> = indegree
            .iter()
            .filter_map(|(&id, &deg)| (deg == 0).then_some(id))
            .collect();
        while let Some(u) = queue.pop_front() {
            let d = *depth.entry(u).or_insert(0);
            if let Some(neighbors) = adj.get(u) {
                for &v in neighbors {
                    let entry = depth.entry(v).or_insert(0);
                    *entry = (*entry).max(d + 1);
                    if let Some(deg) = indegree.get_mut(v) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(v);
                        }
                    }
                }
            }
        }
        let mut layers: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for c in &self.concepts {
            if allowed.contains(c.id.as_str()) {
                let layer = depth.get(c.id.as_str()).copied().unwrap_or(0);
                layers.entry(layer).or_default().push(c.id.clone());
            }
        }
        layers
    }

    /// Recommend the next concepts to study: prefers weak/pending concepts whose prerequisites
    /// are already solid (or have no weak gaps), weakest first.
    pub fn recommend_next_concepts(
        &self,
        workspace_id: Option<&str>,
        now: DateTime<Utc>,
        limit: usize,
    ) -> Vec<(&Concept, usize)> {
        let mut scored: Vec<(&Concept, usize, f64)> = self
            .concepts
            .iter()
            .filter(|c| workspace_id.is_none_or(|w| c.workspace_id.as_deref() == Some(w)))
            .filter(|c| c.status(now) != MasteryStatus::Mastered)
            .map(|c| {
                let gaps = self.diagnose_prerequisite_gaps(&c.id, now).len();
                (c, gaps, c.effective_mastery(now))
            })
            .collect();
        scored.sort_by(|a, b| {
            a.1.cmp(&b.1)
                .then_with(|| a.2.total_cmp(&b.2))
                .then_with(|| a.0.title.cmp(&b.0.title))
        });
        scored
            .into_iter()
            .take(limit)
            .map(|(c, gaps, _)| (c, gaps))
            .collect()
    }

    /// Central Learning Intelligence feedback loop:
    /// 1) Updates FSRS scheduling for the question.
    /// 2) Updates Concept Mastery (exponential accuracy + FSRS stability + response speed).
    /// 3) On `Incorrect` or `Partial`, automatically creates or increments a Mistake Journal entry.
    pub fn record_attempt(&mut self, attempt: &AttemptInput<'_>) {
        let AttemptInput {
            question_id,
            user_answer,
            validation,
            response_secs,
            mistake_category,
            mistake_reason,
            now,
        } = *attempt;
        let Some(q_idx) = self.questions.iter().position(|q| q.id == question_id) else {
            return;
        };
        let (concept_id, workspace_id, prompt) = {
            let q = &mut self.questions[q_idx];
            // FSRS-inspired stability & difficulty update.
            match validation.outcome {
                ValidationOutcome::Correct => {
                    q.reps += 1;
                    let gain = (2.4 - 0.12 * q.fsrs_difficulty).clamp(1.25, 2.6);
                    q.stability_days = (q.stability_days * gain).clamp(1.0, 365.0);
                    q.fsrs_difficulty = (q.fsrs_difficulty - 0.25).clamp(1.0, 10.0);
                }
                ValidationOutcome::Partial => {
                    q.reps += 1;
                    q.stability_days = (q.stability_days * 1.1).clamp(0.5, 60.0);
                    q.fsrs_difficulty = (q.fsrs_difficulty + 0.35).clamp(1.0, 10.0);
                }
                ValidationOutcome::Incorrect => {
                    q.lapses += 1;
                    q.stability_days = (q.stability_days * 0.35).clamp(0.5, 7.0);
                    q.fsrs_difficulty = (q.fsrs_difficulty + 0.85).clamp(1.0, 10.0);
                }
            }
            let next_hours = (q.stability_days * 24.0).round() as i64;
            q.due_at = (now + Duration::hours(next_hours.max(4))).to_rfc3339();
            (
                q.concept_id.clone(),
                q.workspace_id.clone(),
                q.prompt.clone(),
            )
        };

        // 2) Update Concept Mastery (reading alone never calls this).
        if let Some(cid) = concept_id.as_deref()
            && let Some(concept) = self.concepts.iter_mut().find(|c| c.id == cid)
        {
            let prev_eff = concept.effective_mastery(now);
            let prev_attempts = concept.attempts;
            concept.attempts += 1;
            if validation.outcome == ValidationOutcome::Correct {
                concept.correct += 1;
            }
            let clamped_secs = response_secs.clamp(0.5, 1800.0);
            concept.avg_response_secs = if prev_attempts == 0 {
                clamped_secs
            } else {
                (concept.avg_response_secs * prev_attempts as f64 + clamped_secs)
                    / concept.attempts as f64
            };
            let attempt_score = (validation.score * 100.0).clamp(0.0, 100.0);
            let alpha = if prev_attempts < 3 { 0.48 } else { 0.32 };
            concept.mastery_score = if prev_attempts == 0 {
                attempt_score
            } else {
                (prev_eff * (1.0 - alpha) + attempt_score * alpha).clamp(0.0, 100.0)
            };
            match validation.outcome {
                ValidationOutcome::Correct => {
                    concept.stability_days = (concept.stability_days * 1.65).clamp(2.0, 180.0);
                }
                ValidationOutcome::Partial => {
                    concept.stability_days = (concept.stability_days * 0.95).clamp(1.5, 60.0);
                }
                ValidationOutcome::Incorrect => {
                    concept.stability_days = (concept.stability_days * 0.5).clamp(1.0, 14.0);
                }
            }
            concept.last_tested_at = Some(now.to_rfc3339());
        }

        // 3) Mistake Journal feedback loop.
        if validation.outcome != ValidationOutcome::Correct {
            let category = mistake_category
                .or(validation.suggested_category)
                .unwrap_or(MistakeCategory::Conceptual);
            let reason = if mistake_reason.trim().is_empty() {
                validation.feedback.clone()
            } else {
                mistake_reason.trim().to_owned()
            };
            if let Some(existing) = self
                .mistakes
                .iter_mut()
                .find(|m| m.question_id.as_deref() == Some(question_id) && !m.resolved)
            {
                existing.repetition_count += 1;
                existing.user_answer = user_answer.trim().to_owned();
                existing.category = category;
                existing.reason = reason;
                existing.next_review_at = (now + Duration::hours(12)).to_rfc3339();
            } else {
                self.mistakes.insert(
                    0,
                    MistakeRecord {
                        id: uuid::Uuid::new_v4().to_string(),
                        question_id: Some(question_id.to_owned()),
                        concept_id,
                        workspace_id,
                        prompt,
                        user_answer: user_answer.trim().to_owned(),
                        correct_answer: validation.reference_answer.clone(),
                        reason,
                        category,
                        repetition_count: 1,
                        created_at: now.to_rfc3339(),
                        next_review_at: (now + Duration::days(1)).to_rfc3339(),
                        resolved: false,
                    },
                );
            }
        } else {
            // Answering a previously missed question cleanly resolves open mistake records.
            for m in &mut self.mistakes {
                if m.question_id.as_deref() == Some(question_id) && !m.resolved {
                    m.resolved = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_all_four_question_types_and_detects_sign_and_unit_errors() {
        let now = Utc::now();
        let mcq = Question::new(
            "q1".into(),
            "Derivative of sin(x)?".into(),
            QuestionKind::MultipleChoice {
                choices: vec!["cos(x)".into(), "-cos(x)".into(), "tan(x)".into()],
                correct_index: 0,
            },
            now,
        );
        assert_eq!(
            validate_answer(&mcq, "", Some(0), None).outcome,
            ValidationOutcome::Correct
        );
        assert_eq!(
            validate_answer(&mcq, "", Some(1), None).outcome,
            ValidationOutcome::Incorrect
        );

        let num = Question::new(
            "q2".into(),
            "Current through 10 ohm at 5V?".into(),
            QuestionKind::Numeric {
                expected: 0.5,
                tolerance: 0.01,
                unit: "A".into(),
            },
            now,
        );
        assert_eq!(
            validate_answer(&num, "1/2 A", None, None).outcome,
            ValidationOutcome::Correct
        );
        let unit_err = validate_answer(&num, "0.5 V", None, None);
        assert_eq!(unit_err.outcome, ValidationOutcome::Partial);
        assert_eq!(
            unit_err.suggested_category,
            Some(MistakeCategory::Misreading)
        );
        let sign_err = validate_answer(&num, "-0.5 A", None, None);
        assert_eq!(sign_err.outcome, ValidationOutcome::Incorrect);
        assert_eq!(
            sign_err.suggested_category,
            Some(MistakeCategory::Calculation)
        );

        let short = Question::new(
            "q3".into(),
            "Difference between INNER JOIN and LEFT JOIN?".into(),
            QuestionKind::ShortAnswer {
                expected: "INNER JOIN keeps matching rows; LEFT JOIN keeps all left rows".into(),
                keywords: vec!["matching".into(), "left".into(), "null".into()],
            },
            now,
        );
        assert_eq!(
            validate_answer(
                &short,
                "INNER JOIN keeps matching rows while LEFT JOIN keeps all left rows with NULLs",
                None,
                None
            )
            .outcome,
            ValidationOutcome::Correct
        );
        assert_eq!(
            validate_answer(&short, "keeps matching rows only", None, None).outcome,
            ValidationOutcome::Incorrect
        );

        let proof = Question::new(
            "q4".into(),
            "Prove sqrt(2) is irrational".into(),
            QuestionKind::Proof {
                key_steps: vec!["contradiction".into(), "even".into(), "coprime".into()],
                reference: "Assume p/q coprime, p^2 = 2q^2, both even, contradiction.".into(),
            },
            now,
        );
        assert_eq!(
            validate_answer(
                &proof,
                "Assume coprime p/q, p is even, contradiction",
                None,
                None
            )
            .outcome,
            ValidationOutcome::Correct
        );
    }

    #[test]
    fn feedback_loop_updates_mastery_logs_mistakes_and_diagnoses_prerequisites() {
        let now = Utc::now();
        let mut store = LearningIntelligenceStore::default();
        store
            .concepts
            .push(Concept::new("vec".into(), "Vectors".into()));
        store
            .concepts
            .push(Concept::new("lin".into(), "Linear Transformations".into()));
        store
            .concepts
            .push(Concept::new("eig".into(), "Eigenvalues".into()));
        store.add_prerequisite("vec", "lin").unwrap();
        store.add_prerequisite("lin", "eig").unwrap();
        // Cycle prevention must reject eig -> vec.
        assert!(store.add_prerequisite("eig", "vec").is_err());

        // Before testing prerequisites, diagnosing `eig` surfaces both `vec` and `lin`.
        let gaps = store.diagnose_prerequisite_gaps("eig", now);
        assert_eq!(gaps.len(), 2);

        let mut q = Question::new(
            "q-vec".into(),
            "Dot product of orthogonal vectors?".into(),
            QuestionKind::Numeric {
                expected: 0.0,
                tolerance: 1e-6,
                unit: String::new(),
            },
            now,
        );
        q.concept_id = Some("vec".into());
        store.questions.push(q.clone());

        // Miss once -> logs mistake, concept becomes Weak.
        let miss = validate_answer(&q, "1", None, None);
        store.record_attempt(&AttemptInput {
            question_id: "q-vec",
            user_answer: "1",
            validation: &miss,
            response_secs: 12.0,
            mistake_category: None,
            mistake_reason: "",
            now,
        });
        assert_eq!(store.mistakes.len(), 1);
        assert_eq!(store.mistakes[0].repetition_count, 1);
        assert_eq!(store.concepts[0].status(now), MasteryStatus::Weak);

        // Answer correctly twice -> resolves mistake and advances mastery.
        let hit = validate_answer(&q, "0", None, None);
        store.record_attempt(&AttemptInput {
            question_id: "q-vec",
            user_answer: "0",
            validation: &hit,
            response_secs: 4.0,
            mistake_category: None,
            mistake_reason: "",
            now: now + Duration::hours(2),
        });
        store.record_attempt(&AttemptInput {
            question_id: "q-vec",
            user_answer: "0",
            validation: &hit,
            response_secs: 3.0,
            mistake_category: None,
            mistake_reason: "",
            now: now + Duration::hours(4),
        });
        assert!(store.mistakes[0].resolved);
        assert!(store.concepts[0].effective_mastery(now + Duration::hours(4)) > 60.0);

        // Decay after 90 days reduces effective mastery without losing history.
        let decayed = store.concepts[0].effective_mastery(now + Duration::days(90));
        let fresh = store.concepts[0].effective_mastery(now + Duration::hours(4));
        assert!(decayed < fresh);

        // Topological layers place vec -> 0, lin -> 1, eig -> 2.
        let layers = store.topological_layers(None);
        assert_eq!(layers.get(&0).unwrap(), &vec!["vec".to_string()]);
        assert_eq!(layers.get(&1).unwrap(), &vec!["lin".to_string()]);
        assert_eq!(layers.get(&2).unwrap(), &vec!["eig".to_string()]);
    }
}
