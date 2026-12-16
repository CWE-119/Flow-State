//! The exam coach: a study profile built from what FlowState already records, and a plan
//! to an exam that keeps a protected revision window for practice only.

use crate::study::{StudyAvailability, StudyStep};
use crate::{Card, Deadline, FocusDay};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use std::collections::HashMap;

/// The profile looks at the last four weeks.
pub const HISTORY_DAYS: i64 = 28;

/// How someone actually studies, from recorded focus, study blocks and recall cards.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Focus minutes per calendar day over the last four weeks.
    pub focus_per_day: f64,
    /// Days with any focus in the last four weeks.
    pub active_days: i64,
    pub session_minutes: f64,
    /// Study block minutes dated in the last four weeks, and how many were done.
    pub planned: i64,
    pub completed: i64,
    /// Done share of planned minutes; `None` until there is an hour of history.
    pub completion: Option<f64>,
    /// Study days in a row, up to yesterday, whose blocks were all missed.
    pub missed_streak: i64,
    /// Unfinished block minutes dated before today.
    pub overdue: i64,
    /// Start hours (0–23) with the most focus, best first.
    pub best_hours: Vec<u32>,
    pub cards: usize,
    pub due_cards: usize,
    pub weak_cards: usize,
}

/// Recall strength from 0 (new or lapsing) to 1 (well practised and easy).
pub fn mastery(card: &Card) -> f64 {
    let ease = ((card.ease - 1.3) / 1.2).clamp(0., 1.);
    let practice = (card.repetitions as f64 / 4.).clamp(0., 1.);
    practice * (0.4 + 0.6 * ease)
}

fn day(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.get(..10)?, "%Y-%m-%d").ok()
}

/// `hours` holds focus minutes by the local hour each session started.
pub fn profile(
    today: NaiveDate,
    now: DateTime<Utc>,
    activity: &[FocusDay],
    steps: &[StudyStep],
    cards: &[Card],
    hours: &[i64; 24],
) -> Profile {
    let since = today - Duration::days(HISTORY_DAYS);
    let recent = activity
        .iter()
        .filter(|d| day(&d.date).is_some_and(|date| date > since && date <= today));
    let (mut minutes, mut sessions, mut active_days) = (0, 0, 0);
    for focus in recent {
        minutes += focus.minutes.max(0);
        sessions += focus.sessions.max(0);
        active_days += i64::from(focus.minutes > 0);
    }
    let mut planned = 0;
    let mut completed = 0;
    let mut overdue = 0;
    // Per past day: (any block, any finished).
    let mut days: HashMap<NaiveDate, (bool, bool)> = HashMap::new();
    for step in steps {
        let Some(date) = day(&step.date) else {
            continue;
        };
        if date < today {
            if date >= since {
                planned += step.minutes;
                if step.completed {
                    completed += step.minutes;
                }
            }
            if !step.completed {
                overdue += step.minutes;
            }
            let entry = days.entry(date).or_default();
            entry.0 = true;
            entry.1 |= step.completed;
        }
    }
    let mut missed_streak = 0;
    for offset in 1..=HISTORY_DAYS {
        match days.get(&(today - Duration::days(offset))) {
            Some((true, false)) => missed_streak += 1,
            Some(_) => break,
            None => {}
        }
    }
    let mut order: Vec<u32> = (0..24).filter(|h| hours[*h as usize] > 0).collect();
    order.sort_by_key(|h| std::cmp::Reverse(hours[*h as usize]));
    let top = order.first().map_or(0, |h| hours[*h as usize]);
    let best_hours = order
        .into_iter()
        .filter(|h| hours[*h as usize] * 3 >= top)
        .take(3)
        .collect();
    Profile {
        focus_per_day: minutes as f64 / HISTORY_DAYS as f64,
        active_days,
        session_minutes: if sessions > 0 {
            minutes as f64 / sessions as f64
        } else {
            0.
        },
        planned,
        completed,
        completion: (planned >= 60).then(|| completed as f64 / planned as f64),
        missed_streak,
        overdue,
        best_hours,
        cards: cards.len(),
        due_cards: cards.iter().filter(|c| c.is_due(now)).count(),
        weak_cards: cards.iter().filter(|c| mastery(c) < 0.5).count(),
    }
}

/// The protected revision window for an exam `days_left` days away: eight weeks from six
/// months out, four weeks from three months, two weeks from one month, otherwise a third.
pub fn recommended_revision_days(days_left: i64) -> i64 {
    match days_left {
        d if d >= 182 => 56,
        d if d >= 91 => 28,
        d if d >= 30 => 14,
        d => (d / 3).max(0),
    }
}

#[derive(Debug, Clone)]
pub struct ExamRequest {
    pub today: NaiveDate,
    pub exam: NaiveDate,
    /// Learning still to do, in minutes.
    pub learn_minutes: i64,
    /// Days before the exam kept for practice, past papers, recall and mock exams.
    pub revision_days: i64,
    /// Minutes a day when no weekly availability is set.
    pub daily_budget: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Warning {
    /// Learning needs more minutes a day than the user has been managing.
    BehindPace {
        needed: i64,
        realistic: i64,
    },
    /// There is learning left but no study time before revision starts.
    NoLearningTime,
    ShortRevision {
        days: i64,
        recommended: i64,
    },
    MissedStreak(i64),
    Overdue(i64),
    Overloaded {
        date: NaiveDate,
        minutes: i64,
        limit: i64,
    },
    WeakCards {
        count: usize,
        days_left: i64,
    },
    Unplanned {
        title: String,
        date: NaiveDate,
    },
    ExamPassed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExamPlan {
    pub days_left: i64,
    /// The first day of the revision window.
    pub revision_start: NaiveDate,
    /// Study days (days with time free) from today until revision starts.
    pub learn_days: i64,
    pub learn_capacity: i64,
    /// Even minutes per study day to finish learning in time.
    pub learn_daily: i64,
    pub revise_days: i64,
    /// Practice time planned for the window: three quarters of its free time.
    pub revise_minutes: i64,
    pub revise_daily: i64,
    /// What the user has managed per study day lately (budget × completion rate).
    pub realistic_daily: i64,
    pub warnings: Vec<Warning>,
}

/// Free minutes per day between `start` (inclusive) and `end` (exclusive), after the
/// unfinished blocks already planned.
fn free_days(
    start: NaiveDate,
    end: NaiveDate,
    budget: i64,
    availability: &StudyAvailability,
    booked: &HashMap<NaiveDate, i64>,
) -> Vec<(NaiveDate, i64)> {
    let mut out = Vec::new();
    let mut date = start;
    while date < end {
        let free = availability.budget_on(date, budget) - booked.get(&date).copied().unwrap_or(0);
        if free > 0 {
            out.push((date, free));
        }
        date += Duration::days(1);
    }
    out
}

fn round_up(minutes: i64, step: i64) -> i64 {
    (minutes + step - 1) / step * step
}

/// Plans an exam from today: learning first, then the revision window.
pub fn plan_exam(
    request: &ExamRequest,
    profile: &Profile,
    steps: &[StudyStep],
    availability: &StudyAvailability,
    deadlines: &[Deadline],
) -> ExamPlan {
    let today = request.today;
    let days_left = (request.exam - today).num_days();
    let mut warnings = Vec::new();
    if days_left <= 0 {
        warnings.push(Warning::ExamPassed);
    }
    let revision_days = request.revision_days.clamp(0, days_left.max(0));
    let revision_start = request.exam - Duration::days(revision_days);
    let mut booked: HashMap<NaiveDate, i64> = HashMap::new();
    for step in steps.iter().filter(|s| !s.completed) {
        if let Some(date) = day(&step.date) {
            *booked.entry(date).or_default() += step.minutes;
        }
    }
    let budget = request.daily_budget;
    let learning = free_days(today, revision_start, budget, availability, &booked);
    let revision = free_days(revision_start, request.exam, budget, availability, &booked);
    let learn_days = learning.len() as i64;
    let learn_capacity: i64 = learning.iter().map(|(_, m)| m).sum();
    let learn_daily = if learn_days > 0 {
        round_up((request.learn_minutes + learn_days - 1) / learn_days, 5)
    } else {
        0
    };
    let revise_capacity: i64 = revision.iter().map(|(_, m)| m).sum();
    let revise_days = revision.len() as i64;
    let revise_minutes = round_up(revise_capacity * 3 / 4, 15).min(revise_capacity);
    let revise_daily = if revise_days > 0 {
        round_up(revise_minutes / revise_days, 5)
    } else {
        0
    };
    // What a study day has actually yielded lately.
    let average_budget = if learn_days > 0 {
        learn_capacity as f64 / learn_days as f64
    } else {
        budget as f64
    };
    let realistic_daily = (average_budget * profile.completion.unwrap_or(1.)).round() as i64;
    if request.learn_minutes > 0 && learn_days == 0 && days_left > 0 {
        warnings.push(Warning::NoLearningTime);
    } else if request.learn_minutes > 0
        && (request.learn_minutes > learn_capacity || learn_daily > realistic_daily)
    {
        warnings.push(Warning::BehindPace {
            needed: learn_daily,
            realistic: realistic_daily,
        });
    }
    let recommended = recommended_revision_days(days_left);
    if days_left > 0 && revision_days < recommended {
        warnings.push(Warning::ShortRevision {
            days: revision_days,
            recommended,
        });
    }
    if profile.missed_streak >= 2 {
        warnings.push(Warning::MissedStreak(profile.missed_streak));
    }
    if profile.overdue > 0 {
        warnings.push(Warning::Overdue(profile.overdue));
    }
    let mut upcoming: Vec<(&NaiveDate, &i64)> = booked
        .iter()
        .filter(|(date, _)| **date >= today && **date < today + Duration::days(14))
        .collect();
    upcoming.sort();
    if let Some((date, minutes)) = upcoming.into_iter().find(|(date, minutes)| {
        let limit = availability.budget_on(**date, budget).max(15);
        **minutes > limit + 15
    }) {
        warnings.push(Warning::Overloaded {
            date: *date,
            minutes: *minutes,
            limit: availability.budget_on(*date, budget),
        });
    }
    if (0..=14).contains(&days_left) && profile.weak_cards > 0 {
        warnings.push(Warning::WeakCards {
            count: profile.weak_cards,
            days_left,
        });
    }
    for deadline in deadlines {
        let Some(date) = deadline.due_day() else {
            continue;
        };
        let soon = date >= today && date <= today + Duration::days(120);
        let planned = steps
            .iter()
            .any(|s| s.deadline_id.as_deref() == Some(deadline.id.as_str()));
        if soon && !planned && is_exam(&deadline.title) {
            warnings.push(Warning::Unplanned {
                title: deadline.title.clone(),
                date,
            });
        }
    }
    ExamPlan {
        days_left,
        revision_start,
        learn_days,
        learn_capacity,
        learn_daily,
        revise_days,
        revise_minutes,
        revise_daily,
        realistic_daily,
        warnings,
    }
}

/// Whether a deadline's title names an exam or test.
pub fn is_exam(title: &str) -> bool {
    let lower = title.to_lowercase();
    [
        "exam",
        "test",
        "midterm",
        "final",
        "quiz",
        "assessment",
        "prüfung",
        "klausur",
        "examen",
        "matura",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    fn step(on: &str, minutes: i64, completed: bool) -> StudyStep {
        StudyStep {
            id: format!("{on}-{minutes}-{completed}"),
            date: on.into(),
            minutes,
            completed,
            ..StudyStep::default()
        }
    }

    #[test]
    fn revision_windows_scale_with_the_time_left() {
        assert_eq!(recommended_revision_days(200), 56);
        assert_eq!(recommended_revision_days(120), 28);
        assert_eq!(recommended_revision_days(45), 14);
        assert_eq!(recommended_revision_days(21), 7);
        assert_eq!(recommended_revision_days(0), 0);
    }

    #[test]
    fn the_profile_reads_completion_streaks_hours_and_cards() {
        let today = date("2026-12-16");
        let now = today.and_hms_opt(12, 0, 0).unwrap().and_utc();
        let activity = [
            FocusDay {
                date: "2026-12-10".into(),
                minutes: 90,
                sessions: 2,
            },
            FocusDay {
                date: "2026-11-01".into(),
                minutes: 500,
                sessions: 5,
            },
        ];
        let steps = [
            step("2026-12-12", 60, true),
            step("2026-12-14", 60, false),
            step("2026-12-15", 30, false),
            step("2026-12-18", 45, false),
        ];
        let mut hours = [0; 24];
        hours[9] = 300;
        hours[20] = 120;
        hours[14] = 40;
        let cards = [
            Card {
                due_at: "2026-12-01T00:00:00Z".into(),
                ease: 2.5,
                repetitions: 5,
                ..Card::default()
            },
            Card {
                due_at: "2027-01-01T00:00:00Z".into(),
                ease: 1.3,
                repetitions: 1,
                ..Card::default()
            },
        ];
        let p = profile(today, now, &activity, &steps, &cards, &hours);
        assert!((p.focus_per_day - 90. / 28.).abs() < 1e-9);
        assert_eq!((p.active_days, p.session_minutes), (1, 45.));
        assert_eq!((p.planned, p.completed, p.overdue), (150, 60, 90));
        assert_eq!(p.completion, Some(0.4));
        assert_eq!(p.missed_streak, 2);
        assert_eq!(p.best_hours, vec![9, 20]);
        assert_eq!((p.cards, p.due_cards, p.weak_cards), (2, 1, 1));
    }

    #[test]
    fn exam_plans_protect_revision_and_warn_when_behind() {
        let today = date("2026-12-16");
        let profile = Profile {
            focus_per_day: 30.,
            active_days: 10,
            session_minutes: 30.,
            planned: 600,
            completed: 300,
            completion: Some(0.5),
            missed_streak: 0,
            overdue: 0,
            best_hours: vec![9],
            cards: 0,
            due_cards: 0,
            weak_cards: 0,
        };
        let exam = today + Duration::days(100);
        let request = ExamRequest {
            today,
            exam,
            learn_minutes: 40 * 60,
            revision_days: recommended_revision_days(100),
            daily_budget: 60,
        };
        let availability = StudyAvailability::default();
        let plan = plan_exam(&request, &profile, &[], &availability, &[]);
        assert_eq!(plan.revision_start, exam - Duration::days(28));
        assert_eq!(plan.learn_days, 72);
        assert_eq!(plan.learn_daily, 35);
        assert_eq!(plan.revise_days, 28);
        assert_eq!(plan.revise_minutes, 28 * 60 * 3 / 4);
        // Completing half of a 60-minute day gives 30 minutes, short of the 35 needed.
        assert_eq!(
            plan.warnings,
            vec![Warning::BehindPace {
                needed: 35,
                realistic: 30
            }]
        );
        // A short window and an exam deadline without a plan are flagged too.
        let short = ExamRequest {
            revision_days: 7,
            learn_minutes: 600,
            ..request.clone()
        };
        let deadlines = [Deadline {
            id: "d1".into(),
            title: "Physics final exam".into(),
            end: (today + Duration::days(30)).to_string(),
            ..Deadline::default()
        }];
        let busy = [step(&(today + Duration::days(2)).to_string(), 200, false)];
        let plan = plan_exam(&short, &profile, &busy, &availability, &deadlines);
        assert!(plan.warnings.contains(&Warning::ShortRevision {
            days: 7,
            recommended: 28
        }));
        assert!(plan.warnings.iter().any(
            |w| matches!(w, Warning::Unplanned { title, .. } if title == "Physics final exam")
        ));
        assert!(plan.warnings.iter().any(|w| matches!(
            w,
            Warning::Overloaded {
                minutes: 200,
                limit: 60,
                ..
            }
        )));
        // No time left to learn before revision.
        let squeezed = ExamRequest {
            exam: today + Duration::days(3),
            revision_days: 3,
            ..request
        };
        let plan = plan_exam(&squeezed, &profile, &[], &availability, &[]);
        assert!(plan.warnings.contains(&Warning::NoLearningTime));
        assert!(is_exam("Klausur Mathe") && !is_exam("Lab report"));
    }
}
