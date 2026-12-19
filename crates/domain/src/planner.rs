//! Phase 4 — Academic Planning domain engine (gated by `FeaturePlugin::AcademicPlanner`).
//!
//! Provides:
//! - Fixed commitments & protected sleep schedule (`Commitment`, `ScheduleProfile`)
//! - Academic workload estimation (`SyllabusGoal`, `WorkloadEstimate`)
//! - Constraint-based daily capacity & free-window scheduler (`ConstraintSchedule`, `solve_schedule`)
//! - Adaptive daily/weekly routine generator (`RoutineBlock`, `RoutineCategory`)
//! - Knowledge debt tracking & realistic daily recovery budget (`KnowledgeDebtReport`)

use crate::{
    Card, Deadline, KnowledgeStage, Note,
    intelligence::{LearningIntelligenceStore, MasteryStatus},
    study::StudyStep,
};
use anyhow::{Result, ensure};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Persistence key in SQLite `native_settings` (included in encrypted backups & sync).
pub const ACADEMIC_PLANNER_KEY: &str = "academic.planner.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitmentKind {
    University,
    Work,
    Commute,
    Meals,
    Personal,
    Exercise,
}

impl CommitmentKind {
    pub const ALL: [Self; 6] = [
        Self::University,
        Self::Work,
        Self::Commute,
        Self::Meals,
        Self::Personal,
        Self::Exercise,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::University => "University / Class",
            Self::Work => "Work",
            Self::Commute => "Commute",
            Self::Meals => "Meals",
            Self::Personal => "Personal",
            Self::Exercise => "Exercise / Health",
        }
    }
}

/// Recurring weekly fixed commitment block (minutes from midnight: 0..=1440).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commitment {
    pub id: String,
    pub title: String,
    pub kind: CommitmentKind,
    /// Monday (0) through Sunday (6).
    pub weekdays: [bool; 7],
    /// Start minute from 00:00 (0..1440).
    pub start_min: u16,
    /// End minute from 00:00 (1..=1440, must be > start_min).
    pub end_min: u16,
}

impl Commitment {
    pub fn duration_min(&self) -> u16 {
        self.end_min.saturating_sub(self.start_min)
    }

    pub fn applies_on(&self, weekday_idx: usize) -> bool {
        self.weekdays.get(weekday_idx).copied().unwrap_or(false)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleProfile {
    /// Sleep start minute from midnight (e.g. 23:00 = 1380).
    pub sleep_start_min: u16,
    /// Sleep end minute from midnight (e.g. 07:00 = 420).
    pub sleep_end_min: u16,
    /// Daily maximum study minutes (cap even when more free hours exist).
    pub max_daily_study_min: u16,
    /// Preferred focus block duration in minutes (e.g. 45).
    pub session_duration_min: u16,
    /// Protected daily contingency / decompression buffer in minutes.
    pub contingency_buffer_min: u16,
    /// Warn when scheduled workload exceeds this % of available capacity (default 80%).
    pub overload_threshold_pct: u8,
    /// Dedicated daily budget for clearing Knowledge Debt (default 45 min).
    pub daily_debt_recovery_min: u16,
    /// Rest days (Mon=0..Sun=6) where 0 study blocks are scheduled.
    pub rest_days: [bool; 7],
}

impl Default for ScheduleProfile {
    fn default() -> Self {
        Self {
            sleep_start_min: 23 * 60,
            sleep_end_min: 7 * 60,
            max_daily_study_min: 240,
            session_duration_min: 45,
            contingency_buffer_min: 60,
            overload_threshold_pct: 80,
            daily_debt_recovery_min: 45,
            rest_days: [false, false, false, false, false, false, true],
        }
    }
}

impl ScheduleProfile {
    /// Total protected sleep minutes per 24h day. Sleep is never cut by the scheduler.
    pub fn sleep_duration_min(&self) -> u16 {
        let start = self.sleep_start_min % 1440;
        let end = self.sleep_end_min % 1440;
        if start == end {
            0
        } else if start > end {
            (1440 - start) + end
        } else {
            end - start
        }
    }

    /// Protected sleep intervals within [0, 1440) for a single calendar day.
    pub fn sleep_intervals(&self) -> Vec<(u16, u16)> {
        let start = self.sleep_start_min % 1440;
        let end = self.sleep_end_min % 1440;
        if start == end {
            Vec::new()
        } else if start > end {
            vec![(0, end), (start, 1440)]
        } else {
            vec![(start, end)]
        }
    }
}

/// Syllabus / examination goal tracked for workload estimation & constraint scheduling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyllabusGoal {
    pub id: String,
    pub title: String,
    pub workspace_id: Option<String>,
    /// Target deadline date in `YYYY-MM-DD`.
    pub deadline_date: String,
    /// Total syllabus scope in hours.
    pub syllabus_hours: f64,
    /// Hours already completed.
    pub completed_hours: f64,
    /// Importance from 1 (low) to 5 (critical).
    pub importance: u8,
    /// Optional explicit mastery override (0..=100) when not linked to concepts.
    pub manual_mastery_pct: f64,
    /// Number of unfinished prerequisite concepts (higher => schedule conceptual learning earlier).
    pub pending_prerequisites: u16,
}

impl SyllabusGoal {
    pub fn deadline(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(self.deadline_date.trim(), "%Y-%m-%d").ok()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AcademicPlannerStore {
    pub profile: ScheduleProfile,
    pub commitments: Vec<Commitment>,
    pub goals: Vec<SyllabusGoal>,
}

impl AcademicPlannerStore {
    pub fn from_json(raw: &str) -> Self {
        serde_json::from_str(raw).unwrap_or_default()
    }

    pub fn to_json(&self) -> Result<String> {
        let json = serde_json::to_string(self)?;
        ensure!(
            json.len() <= crate::MAX_TEXT,
            "Academic planner data exceeds storage limit"
        );
        Ok(json)
    }

    pub fn add_commitment(&mut self, mut c: Commitment) -> Result<()> {
        crate::validate_title(&c.title)?;
        c.start_min = c.start_min.min(1439);
        c.end_min = c.end_min.min(1440);
        ensure!(
            c.end_min > c.start_min,
            "Commitment end time must be after start time"
        );
        ensure!(
            c.weekdays.iter().any(|&d| d),
            "Select at least one weekday for the commitment"
        );
        self.commitments.push(c);
        Ok(())
    }

    pub fn add_goal(&mut self, goal: SyllabusGoal) -> Result<()> {
        crate::validate_title(&goal.title)?;
        ensure!(
            goal.deadline().is_some(),
            "Use YYYY-MM-DD for the goal deadline"
        );
        ensure!(
            goal.syllabus_hours > 0.0 && goal.syllabus_hours <= 2000.0,
            "Syllabus scope must be between 0.1 and 2000 hours"
        );
        self.goals.push(goal);
        Ok(())
    }

    /// Merge overlapping busy intervals on a weekday (sleep + fixed commitments).
    pub fn busy_intervals(&self, weekday_idx: usize) -> Vec<(u16, u16)> {
        let mut intervals = self.profile.sleep_intervals();
        for c in &self.commitments {
            if c.applies_on(weekday_idx) && c.end_min > c.start_min {
                intervals.push((c.start_min, c.end_min));
            }
        }
        intervals.sort_by_key(|&(s, e)| (s, e));
        let mut merged: Vec<(u16, u16)> = Vec::new();
        for (s, e) in intervals {
            if let Some(last) = merged.last_mut()
                && s <= last.1
            {
                last.1 = last.1.max(e);
                continue;
            }
            merged.push((s, e));
        }
        merged
    }

    /// Concrete free clock windows `(start_min, end_min)` outside sleep and fixed commitments.
    pub fn free_windows(&self, weekday_idx: usize) -> Vec<(u16, u16)> {
        if self
            .profile
            .rest_days
            .get(weekday_idx)
            .copied()
            .unwrap_or(false)
        {
            return Vec::new();
        }
        let busy = self.busy_intervals(weekday_idx);
        let mut windows = Vec::new();
        let mut cursor = 0_u16;
        for (s, e) in busy {
            if s > cursor && s - cursor >= 15 {
                windows.push((cursor, s));
            }
            cursor = cursor.max(e);
        }
        if cursor < 1440 && 1440 - cursor >= 15 {
            windows.push((cursor, 1440));
        }
        windows
    }

    /// Available daily study minutes on `weekday_idx` (Mon=0..Sun=6):
    /// `min(max_daily_study, max(0, free_awake_minutes - contingency_buffer))`.
    pub fn daily_capacity_min(&self, weekday_idx: usize) -> u16 {
        if self
            .profile
            .rest_days
            .get(weekday_idx)
            .copied()
            .unwrap_or(false)
        {
            return 0;
        }
        let raw_free: u32 = self
            .free_windows(weekday_idx)
            .iter()
            .map(|&(s, e)| u32::from(e.saturating_sub(s)))
            .sum();
        let after_buffer = raw_free.saturating_sub(u32::from(self.profile.contingency_buffer_min));
        after_buffer.min(u32::from(self.profile.max_daily_study_min)) as u16
    }

    /// Weekly weekday limits array (Mon..Sun) ready to sync into `StudyAvailability`.
    pub fn weekly_capacity_array(&self) -> [u16; 7] {
        let mut out = [0_u16; 7];
        for (idx, slot) in out.iter_mut().enumerate() {
            *slot = self.daily_capacity_min(idx).min(480);
        }
        out
    }

    /// Total fixed commitment minutes (excluding sleep) on a weekday.
    pub fn committed_minutes(&self, weekday_idx: usize) -> u16 {
        let mut intervals: Vec<(u16, u16)> = self
            .commitments
            .iter()
            .filter(|c| c.applies_on(weekday_idx) && c.end_min > c.start_min)
            .map(|c| (c.start_min, c.end_min))
            .collect();
        intervals.sort_by_key(|&(s, e)| (s, e));
        let mut total = 0_u16;
        let mut prev_end = 0_u16;
        for (s, e) in intervals {
            let start = s.max(prev_end);
            if e > start {
                total = total.saturating_add(e - start);
                prev_end = e;
            }
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutineCategory {
    Conceptual,
    ProblemSolving,
    ActiveRecall,
    MockExam,
    DebtRecovery,
}

impl RoutineCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Conceptual => "Conceptual learning",
            Self::ProblemSolving => "Problem solving",
            Self::ActiveRecall => "Active recall",
            Self::MockExam => "Mock examination",
            Self::DebtRecovery => "Debt recovery",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkloadEstimate {
    pub goal_id: String,
    pub title: String,
    pub workspace_id: Option<String>,
    pub deadline: NaiveDate,
    pub days_left: i64,
    pub available_study_days: usize,
    pub effective_mastery_pct: f64,
    pub remaining_minutes: i64,
    pub required_daily_minutes: i64,
    pub conceptual_minutes: i64,
    pub problem_solving_minutes: i64,
    pub recall_minutes: i64,
    pub mock_exam_minutes: i64,
    pub priority_score: f64,
}

/// Estimate effort and 4-category breakdown for all syllabus goals plus auto-detected deadlines.
pub fn estimate_workloads(
    store: &AcademicPlannerStore,
    intelligence: &LearningIntelligenceStore,
    deadlines: &[Deadline],
    today: NaiveDate,
    now: DateTime<Utc>,
) -> Vec<WorkloadEstimate> {
    let mut estimates = Vec::new();
    for goal in &store.goals {
        let Some(deadline) = goal.deadline() else {
            continue;
        };
        let days_left = (deadline - today).num_days();
        if days_left < 0 {
            continue;
        }
        // Derive mastery from linked workspace concepts when available, else manual_mastery_pct.
        let ws_concepts: Vec<f64> = goal
            .workspace_id
            .as_deref()
            .map(|wid| {
                intelligence
                    .concepts
                    .iter()
                    .filter(|c| c.workspace_id.as_deref() == Some(wid))
                    .map(|c| c.effective_mastery(now))
                    .collect()
            })
            .unwrap_or_default();
        let mastery_pct = if ws_concepts.is_empty() {
            goal.manual_mastery_pct.clamp(0.0, 100.0)
        } else {
            ws_concepts.iter().sum::<f64>() / ws_concepts.len() as f64
        };
        let base_remaining_h = (goal.syllabus_hours - goal.completed_hours).max(0.0);
        // Scale remaining work slightly by mastery gap and pending prerequisites.
        let mastery_factor = 0.75 + 0.50 * (1.0 - mastery_pct / 100.0);
        let prereq_extra_min = i64::from(goal.pending_prerequisites) * 30;
        let remaining_minutes =
            ((base_remaining_h * 60.0 * mastery_factor).round() as i64 + prereq_extra_min).max(15);

        let available_study_days = (0..days_left.max(1))
            .filter(|&offset| {
                let d = today + Duration::days(offset);
                let wd = d.weekday().num_days_from_monday() as usize;
                store.daily_capacity_min(wd) > 0
            })
            .count()
            .max(1);
        let required_daily_minutes =
            (remaining_minutes + available_study_days as i64 - 1) / available_study_days as i64;

        // Blueprint §5.2 mix: conceptual, problem solving, active recall, mock examination.
        let (c_w, p_w, r_w, _m_w) = if mastery_pct < 45.0 {
            (0.38, 0.36, 0.16, 0.10)
        } else if days_left <= 7 {
            (0.15, 0.35, 0.25, 0.25)
        } else {
            (0.30, 0.40, 0.18, 0.12)
        };
        let conceptual = (remaining_minutes as f64 * c_w).round() as i64;
        let problem = (remaining_minutes as f64 * p_w).round() as i64;
        let recall = (remaining_minutes as f64 * r_w).round() as i64;
        let mock = (remaining_minutes - conceptual - problem - recall).max(0);

        let urgency = 30.0 / (days_left.max(1) as f64);
        let priority_score =
            f64::from(goal.importance) * 2.0 + urgency + (100.0 - mastery_pct) * 0.04;

        estimates.push(WorkloadEstimate {
            goal_id: goal.id.clone(),
            title: goal.title.clone(),
            workspace_id: goal.workspace_id.clone(),
            deadline,
            days_left,
            available_study_days,
            effective_mastery_pct: mastery_pct,
            remaining_minutes,
            required_daily_minutes,
            conceptual_minutes: conceptual,
            problem_solving_minutes: problem,
            recall_minutes: recall,
            mock_exam_minutes: mock,
            priority_score,
        });
    }

    // Surface upcoming calendar/Canvas deadlines that do not yet have a manual SyllabusGoal.
    for dl in deadlines {
        let Some(day) = dl.due_day() else {
            continue;
        };
        let days_left = (day - today).num_days();
        if !(0..=30).contains(&days_left) {
            continue;
        }
        let already = store.goals.iter().any(|g| {
            g.title.eq_ignore_ascii_case(&dl.title)
                || g.deadline_date == day.format("%Y-%m-%d").to_string()
                    && g.title.to_lowercase().contains(&dl.title.to_lowercase())
        });
        if already {
            continue;
        }
        let remaining_minutes = 180_i64;
        let available_study_days = (0..days_left.max(1))
            .filter(|&offset| {
                let d = today + Duration::days(offset);
                store.daily_capacity_min(d.weekday().num_days_from_monday() as usize) > 0
            })
            .count()
            .max(1);
        estimates.push(WorkloadEstimate {
            goal_id: format!("deadline:{}", dl.id),
            title: dl.title.clone(),
            workspace_id: None,
            deadline: day,
            days_left,
            available_study_days,
            effective_mastery_pct: 50.0,
            remaining_minutes,
            required_daily_minutes: (remaining_minutes + available_study_days as i64 - 1)
                / available_study_days as i64,
            conceptual_minutes: 55,
            problem_solving_minutes: 70,
            recall_minutes: 35,
            mock_exam_minutes: 20,
            priority_score: 6.0 + 30.0 / (days_left.max(1) as f64),
        });
    }

    estimates.sort_by(|a, b| {
        b.priority_score
            .total_cmp(&a.priority_score)
            .then_with(|| a.deadline.cmp(&b.deadline))
    });
    estimates
}

/// Knowledge debt snapshot (Blueprint §9.3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KnowledgeDebtReport {
    pub unprocessed_notes: usize,
    pub unprocessed_note_ids: Vec<(i64, String)>,
    pub unresolved_concepts: usize,
    pub overdue_cards: usize,
    pub overdue_questions: usize,
    pub open_mistakes: usize,
    pub overdue_study_minutes: i64,
    /// Total estimated minutes required to clear all debt.
    pub recovery_minutes: i64,
    /// Realistic daily recovery allocation from `ScheduleProfile`.
    pub daily_recovery_budget_min: i64,
    /// Estimated study days needed to clear debt at the daily budget.
    pub estimated_clear_days: i64,
}

pub fn compute_knowledge_debt(
    notes: &[Note],
    cards: &[Card],
    steps: &[StudyStep],
    intelligence: &LearningIntelligenceStore,
    profile: &ScheduleProfile,
    today: NaiveDate,
    now: DateTime<Utc>,
) -> KnowledgeDebtReport {
    let unprocessed_note_ids: Vec<(i64, String)> = notes
        .iter()
        .filter(|n| {
            matches!(
                n.stage,
                KnowledgeStage::Captured | KnowledgeStage::Processing
            )
        })
        .map(|n| (n.id, n.title.clone()))
        .collect();
    let unprocessed_notes = unprocessed_note_ids.len();

    let unresolved_concepts = intelligence
        .concepts
        .iter()
        .filter(|c| matches!(c.status(now), MasteryStatus::Pending | MasteryStatus::Weak))
        .count();
    let overdue_cards = cards.iter().filter(|c| c.is_due(now)).count();
    let overdue_questions = intelligence
        .questions
        .iter()
        .filter(|q| q.is_due(now))
        .count();
    let open_mistakes = intelligence.mistakes.iter().filter(|m| !m.resolved).count();
    let overdue_study_minutes: i64 = steps
        .iter()
        .filter(|s| !s.completed && crate::local_day(&s.date).is_some_and(|d| d < today))
        .map(|s| s.minutes.max(0))
        .sum();

    let recovery_minutes = (unprocessed_notes as i64) * 20
        + (unresolved_concepts as i64) * 25
        + ((overdue_cards + overdue_questions) as i64) * 2
        + (open_mistakes as i64) * 10
        + overdue_study_minutes;
    let daily_budget = i64::from(profile.daily_debt_recovery_min.max(15));
    let estimated_clear_days = if recovery_minutes == 0 {
        0
    } else {
        (recovery_minutes + daily_budget - 1) / daily_budget
    };

    KnowledgeDebtReport {
        unprocessed_notes,
        unprocessed_note_ids,
        unresolved_concepts,
        overdue_cards,
        overdue_questions,
        open_mistakes,
        overdue_study_minutes,
        recovery_minutes,
        daily_recovery_budget_min: daily_budget,
        estimated_clear_days,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutineBlock {
    pub date: NaiveDate,
    pub start_min: u16,
    pub end_min: u16,
    pub minutes: u16,
    pub title: String,
    pub category: RoutineCategory,
    pub workspace_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DaySchedule {
    pub date: NaiveDate,
    pub capacity_min: u16,
    pub existing_booked_min: u16,
    pub scheduled_min: u16,
    pub load_pct: f32,
    pub overloaded: bool,
    pub blocks: Vec<RoutineBlock>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConstraintSchedule {
    pub days: Vec<DaySchedule>,
    pub warnings: Vec<String>,
    pub unscheduled_minutes: i64,
}

pub fn format_clock(minutes: u16) -> String {
    let m = minutes % 1440;
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Parse `HH:MM` (24-hour clock) into minutes from midnight (`0..=1440`).
pub fn parse_clock(raw: &str) -> Option<u16> {
    let (h_str, m_str) = raw.trim().split_once(':')?;
    let h: u16 = h_str.trim().parse().ok()?;
    let m: u16 = m_str.trim().parse().ok()?;
    if h == 24 && m == 0 {
        return Some(1440);
    }
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Constraint-based scheduler + adaptive routine generator over `horizon_days`.
///
/// Guarantees:
/// - Never cuts protected sleep or overlaps fixed commitments.
/// - Respects rest days, daily max study cap, contingency buffer, and existing unfinished blocks.
/// - Allocates realistic daily debt recovery slots when Knowledge Debt > 0.
/// - Places blocks in concrete free clock windows of size `session_duration_min` (with 10 min breaks).
/// - Emits warnings when daily load exceeds `overload_threshold_pct` or deadlines cannot fit.
pub fn generate_adaptive_routine(
    store: &AcademicPlannerStore,
    workloads: &[WorkloadEstimate],
    debt: &KnowledgeDebtReport,
    existing_steps: &[StudyStep],
    today: NaiveDate,
    horizon_days: usize,
) -> ConstraintSchedule {
    let session_len = store.profile.session_duration_min.clamp(15, 120);
    let break_len = 10_u16;
    let threshold = f32::from(store.profile.overload_threshold_pct.clamp(50, 100));

    let mut existing_by_day: HashMap<NaiveDate, u16> = HashMap::new();
    for step in existing_steps.iter().filter(|s| !s.completed) {
        if let Some(day) = crate::local_day(&step.date) {
            let entry = existing_by_day.entry(day).or_insert(0);
            *entry = entry.saturating_add(step.minutes.clamp(0, 1440) as u16);
        }
    }

    // Track remaining pool per workload by category so the routine mixes study modes cleanly.
    struct Pool {
        title: String,
        workspace_id: Option<String>,
        deadline: NaiveDate,
        conceptual: i64,
        problem: i64,
        recall: i64,
        mock: i64,
    }
    let mut pools: Vec<Pool> = workloads
        .iter()
        .map(|w| Pool {
            title: w.title.clone(),
            workspace_id: w.workspace_id.clone(),
            deadline: w.deadline,
            conceptual: w.conceptual_minutes,
            problem: w.problem_solving_minutes,
            recall: w.recall_minutes,
            mock: w.mock_exam_minutes,
        })
        .collect();

    let mut debt_remaining = debt.recovery_minutes;
    let mut days = Vec::with_capacity(horizon_days);
    let mut warnings = Vec::new();

    for offset in 0..horizon_days {
        let date = today + Duration::days(offset as i64);
        let wd = date.weekday().num_days_from_monday() as usize;
        let capacity = store.daily_capacity_min(wd);
        let existing_booked = existing_by_day.get(&date).copied().unwrap_or(0);
        let mut remaining_budget = capacity.saturating_sub(existing_booked);
        let mut windows = store.free_windows(wd);
        let mut blocks = Vec::new();
        let mut scheduled = 0_u16;

        let mut try_place = |minutes: u16,
                             title: String,
                             category: RoutineCategory,
                             workspace_id: Option<String>,
                             blocks: &mut Vec<RoutineBlock>,
                             scheduled: &mut u16,
                             remaining_budget: &mut u16|
         -> bool {
            if minutes == 0 || *remaining_budget < 15 {
                return false;
            }
            let alloc = minutes.min(*remaining_budget);
            for win in &mut windows {
                if win.1.saturating_sub(win.0) >= alloc {
                    let start = win.0;
                    let end = start + alloc;
                    win.0 = (end + break_len).min(win.1);
                    blocks.push(RoutineBlock {
                        date,
                        start_min: start,
                        end_min: end,
                        minutes: alloc,
                        title,
                        category,
                        workspace_id,
                    });
                    *scheduled = scheduled.saturating_add(alloc);
                    *remaining_budget = remaining_budget.saturating_sub(alloc);
                    return true;
                }
            }
            false
        };

        // 1) Realistic daily Knowledge Debt recovery block (never overrides rest days or sleep).
        if debt_remaining > 0 && remaining_budget >= 15 {
            let debt_slot = (debt_remaining as u16)
                .min(store.profile.daily_debt_recovery_min)
                .min(session_len)
                .min(remaining_budget);
            if debt_slot >= 15
                && try_place(
                    debt_slot,
                    "Knowledge debt recovery (notes, weak concepts & mistakes)".into(),
                    RoutineCategory::DebtRecovery,
                    None,
                    &mut blocks,
                    &mut scheduled,
                    &mut remaining_budget,
                )
            {
                debt_remaining = (debt_remaining - i64::from(debt_slot)).max(0);
            }
        }

        // 2) Fill remaining study capacity across active workloads in priority order,
        //    rotating categories (Conceptual -> ProblemSolving -> ActiveRecall -> MockExam).
        let mut progress = true;
        let mut cycle_idx = 0usize;
        while remaining_budget >= 15 && progress {
            progress = false;
            for pool in &mut pools {
                if remaining_budget < 15 || pool.deadline < date {
                    continue;
                }
                let order = match cycle_idx % 4 {
                    0 => [
                        RoutineCategory::Conceptual,
                        RoutineCategory::ProblemSolving,
                        RoutineCategory::ActiveRecall,
                        RoutineCategory::MockExam,
                    ],
                    1 => [
                        RoutineCategory::ProblemSolving,
                        RoutineCategory::ActiveRecall,
                        RoutineCategory::Conceptual,
                        RoutineCategory::MockExam,
                    ],
                    2 => [
                        RoutineCategory::ActiveRecall,
                        RoutineCategory::ProblemSolving,
                        RoutineCategory::MockExam,
                        RoutineCategory::Conceptual,
                    ],
                    _ => [
                        RoutineCategory::MockExam,
                        RoutineCategory::ProblemSolving,
                        RoutineCategory::ActiveRecall,
                        RoutineCategory::Conceptual,
                    ],
                };
                let mut picked = None;
                for cat in order {
                    let avail = match cat {
                        RoutineCategory::Conceptual => pool.conceptual,
                        RoutineCategory::ProblemSolving => pool.problem,
                        RoutineCategory::ActiveRecall => pool.recall,
                        RoutineCategory::MockExam => pool.mock,
                        RoutineCategory::DebtRecovery => 0,
                    };
                    if avail >= 15 {
                        picked = Some((cat, avail));
                        break;
                    }
                }
                if let Some((cat, avail)) = picked {
                    let alloc = (avail as u16).min(session_len).min(remaining_budget);
                    if alloc >= 15
                        && try_place(
                            alloc,
                            format!("{} · {}", cat.label(), pool.title),
                            cat,
                            pool.workspace_id.clone(),
                            &mut blocks,
                            &mut scheduled,
                            &mut remaining_budget,
                        )
                    {
                        match cat {
                            RoutineCategory::Conceptual => {
                                pool.conceptual = (pool.conceptual - i64::from(alloc)).max(0);
                            }
                            RoutineCategory::ProblemSolving => {
                                pool.problem = (pool.problem - i64::from(alloc)).max(0);
                            }
                            RoutineCategory::ActiveRecall => {
                                pool.recall = (pool.recall - i64::from(alloc)).max(0);
                            }
                            RoutineCategory::MockExam => {
                                pool.mock = (pool.mock - i64::from(alloc)).max(0);
                            }
                            RoutineCategory::DebtRecovery => {}
                        }
                        progress = true;
                    }
                }
            }
            cycle_idx += 1;
        }

        let total_used = existing_booked.saturating_add(scheduled);
        let load_pct = if capacity > 0 {
            (f32::from(total_used) / f32::from(capacity)) * 100.0
        } else if total_used > 0 {
            100.0
        } else {
            0.0
        };
        let overloaded = capacity > 0 && load_pct >= threshold;
        if overloaded {
            warnings.push(format!(
                "{} is at {:.0}% of study capacity ({} / {} min). Consider trimming scope or shifting a deadline — sleep remains protected.",
                date.format("%a %b %-d"),
                load_pct,
                total_used,
                capacity
            ));
        }

        days.push(DaySchedule {
            date,
            capacity_min: capacity,
            existing_booked_min: existing_booked,
            scheduled_min: scheduled,
            load_pct,
            overloaded,
            blocks,
        });
    }

    // Check if any goal due inside the horizon still has unscheduled work.
    let horizon_end = today + Duration::days(horizon_days as i64);
    let mut unscheduled_minutes = 0_i64;
    for pool in &pools {
        let left = pool.conceptual + pool.problem + pool.recall + pool.mock;
        if pool.deadline < horizon_end && left >= 15 {
            unscheduled_minutes += left;
            warnings.push(format!(
                "“{}” (due {}) still needs {} min beyond available capacity. Reprioritize or extend deadline without cutting sleep.",
                pool.title, pool.deadline, left
            ));
        }
    }

    ConstraintSchedule {
        days,
        warnings,
        unscheduled_minutes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intelligence::Concept;

    #[test]
    fn capacity_protects_sleep_fixed_commitments_and_rest_days() {
        let mut store = AcademicPlannerStore::default();
        // Default: sleep 23:00-07:00 (8h), buffer 1h, max study 4h (240 min), Sunday rest.
        assert_eq!(store.profile.sleep_duration_min(), 480);
        // Add university 09:00-15:00 Mon-Fri (6h) + commute 08:15-09:00 (45m).
        store
            .add_commitment(Commitment {
                id: "uni".into(),
                title: "University".into(),
                kind: CommitmentKind::University,
                weekdays: [true, true, true, true, true, false, false],
                start_min: 9 * 60,
                end_min: 15 * 60,
            })
            .unwrap();
        store
            .add_commitment(Commitment {
                id: "commute".into(),
                title: "Commute".into(),
                kind: CommitmentKind::Commute,
                weekdays: [true, true, true, true, true, false, false],
                start_min: 8 * 60 + 15,
                end_min: 9 * 60,
            })
            .unwrap();

        // Monday awake free: 07:00-08:15 (75m) + 15:00-23:00 (480m) = 555m - 60m buffer = 495m -> capped at 240m.
        assert_eq!(store.daily_capacity_min(0), 240);
        // Sunday is a rest day -> 0 capacity.
        assert_eq!(store.daily_capacity_min(6), 0);
        // Free windows must never intersect sleep (23:00..07:00) or university (09:00..15:00).
        let mon_windows = store.free_windows(0);
        assert_eq!(mon_windows, vec![(420, 495), (900, 1380)]);
    }

    #[test]
    fn workload_debt_and_adaptive_routine_respect_constraints_and_warn_on_overload() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(); // Monday
        let now = Utc::now();
        let mut store = AcademicPlannerStore::default();
        store.profile.max_daily_study_min = 180;
        store.profile.session_duration_min = 45;
        store.profile.overload_threshold_pct = 80;
        store
            .add_commitment(Commitment {
                id: "uni".into(),
                title: "Lectures".into(),
                kind: CommitmentKind::University,
                weekdays: [true, true, true, true, true, false, false],
                start_min: 9 * 60,
                end_min: 15 * 60,
            })
            .unwrap();
        store
            .add_goal(SyllabusGoal {
                id: "g1".into(),
                title: "Linear Algebra Midterm".into(),
                workspace_id: Some("math".into()),
                deadline_date: (today + Duration::days(5)).format("%Y-%m-%d").to_string(),
                syllabus_hours: 14.0,
                completed_hours: 2.0,
                importance: 5,
                manual_mastery_pct: 40.0,
                pending_prerequisites: 2,
            })
            .unwrap();

        let mut intel = LearningIntelligenceStore::default();
        let mut c = Concept::new("eig".into(), "Eigenvalues".into());
        c.workspace_id = Some("math".into());
        intel.concepts.push(c);

        let notes = vec![
            Note {
                id: 1,
                title: "Raw lecture 1".into(),
                stage: KnowledgeStage::Captured,
                ..Default::default()
            },
            Note {
                id: 2,
                title: "Mastered notes".into(),
                stage: KnowledgeStage::Mastered,
                ..Default::default()
            },
        ];

        let debt = compute_knowledge_debt(&notes, &[], &[], &intel, &store.profile, today, now);
        assert_eq!(debt.unprocessed_notes, 1);
        assert_eq!(debt.unresolved_concepts, 1);
        assert_eq!(debt.recovery_minutes, 45);
        assert_eq!(debt.estimated_clear_days, 1);

        let workloads = estimate_workloads(&store, &intel, &[], today, now);
        assert_eq!(workloads.len(), 1);
        assert!(workloads[0].conceptual_minutes > 0);
        assert!(workloads[0].problem_solving_minutes > 0);

        let schedule = generate_adaptive_routine(&store, &workloads, &debt, &[], today, 7);
        assert_eq!(schedule.days.len(), 7);
        // Every scheduled block on Monday must sit outside 09:00-15:00 and outside sleep.
        for block in &schedule.days[0].blocks {
            assert!(block.start_min >= 420 && block.end_min <= 1380);
            assert!(block.end_min <= 540 || block.start_min >= 900);
        }
        // First block on day 0 should clear knowledge debt.
        assert_eq!(
            schedule.days[0].blocks[0].category,
            RoutineCategory::DebtRecovery
        );
        // High workload should trigger overload warning without exceeding daily capacity.
        assert!(schedule.days[0].scheduled_min <= 180);
        assert!(!schedule.warnings.is_empty());
        // Sunday (offset 6) must have 0 blocks.
        assert!(schedule.days[6].blocks.is_empty());
    }
}
