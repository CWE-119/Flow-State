//! Phase 3 — Learning Intelligence UI (gated by `FeaturePlugin::LearningIntelligence`).
//!
//! Renders four tabs alongside Active Recall inside `Page::Study`:
//! 1. Question Bank & Validation Engine
//! 2. Concept Mastery Tracker (FSRS decay + weakest-first recommendations)
//! 3. Mistake Journal (auto-logged + manual, categorized, due-tracked)
//! 4. Knowledge Dependency Graph (layered prerequisite DAG + gap diagnosis)

use crate::{app::App, learning::pick_workspace, theme};
use chrono::{Duration, Utc};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use flowstate_domain::intelligence::{
    AttemptInput, Concept, LEARNING_INTELLIGENCE_KEY, LearningIntelligenceStore, MasteryStatus,
    MistakeCategory, MistakeRecord, Question, QuestionKind, ValidationOutcome, ValidationResult,
    validate_answer,
};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudySubTab {
    #[default]
    Recall,
    QuestionBank,
    ConceptMastery,
    MistakeJournal,
    PrerequisiteGraph,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum QuestionKindDraft {
    #[default]
    MultipleChoice,
    Numeric,
    ShortAnswer,
    Proof,
}

impl QuestionKindDraft {
    const ALL: [Self; 4] = [
        Self::MultipleChoice,
        Self::Numeric,
        Self::ShortAnswer,
        Self::Proof,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::MultipleChoice => "Multiple choice",
            Self::Numeric => "Numeric (unit/tolerance)",
            Self::ShortAnswer => "Short answer",
            Self::Proof => "Proof / Derivation",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MistakeFilter {
    #[default]
    Unresolved,
    Due,
    All,
    Category(MistakeCategory),
}

pub struct IntelligenceUi {
    pub tab: StudySubTab,
    pub store: LearningIntelligenceStore,
    pub workspace_filter: Option<String>,

    // Question bank creation form
    new_q_kind: QuestionKindDraft,
    new_q_prompt: String,
    new_q_explanation: String,
    new_q_concept: Option<String>,
    new_q_note: Option<i64>,
    new_q_difficulty: u8,
    new_q_choices: [String; 4],
    new_q_correct_idx: usize,
    new_q_expected_num: String,
    new_q_tolerance: String,
    new_q_unit: String,
    new_q_expected_text: String,
    new_q_keywords: String,
    new_q_proof_steps: String,
    new_q_proof_ref: String,

    // Active question practice state
    active_question_id: Option<String>,
    practice_input: String,
    practice_choice: Option<usize>,
    practice_started: Option<Instant>,
    last_validation: Option<ValidationResult>,
    mistake_cat_override: Option<MistakeCategory>,
    mistake_reason_note: String,
    due_only: bool,

    // Concept creation form
    new_concept_title: String,
    new_concept_desc: String,
    new_concept_note: Option<i64>,

    // Manual mistake form & filter
    mistake_filter: MistakeFilter,
    new_mistake_prompt: String,
    new_mistake_wrong: String,
    new_mistake_correct: String,
    new_mistake_reason: String,
    new_mistake_cat: MistakeCategory,
    new_mistake_concept: Option<String>,

    // Prerequisite graph selection & edge editor
    selected_graph_concept: Option<String>,
    edge_prereq: Option<String>,
    edge_dependent: Option<String>,
}

impl Default for IntelligenceUi {
    fn default() -> Self {
        Self {
            tab: StudySubTab::Recall,
            store: LearningIntelligenceStore::default(),
            workspace_filter: None,
            new_q_kind: QuestionKindDraft::MultipleChoice,
            new_q_prompt: String::new(),
            new_q_explanation: String::new(),
            new_q_concept: None,
            new_q_note: None,
            new_q_difficulty: 3,
            new_q_choices: Default::default(),
            new_q_correct_idx: 0,
            new_q_expected_num: String::new(),
            new_q_tolerance: "0.01".into(),
            new_q_unit: String::new(),
            new_q_expected_text: String::new(),
            new_q_keywords: String::new(),
            new_q_proof_steps: String::new(),
            new_q_proof_ref: String::new(),
            active_question_id: None,
            practice_input: String::new(),
            practice_choice: None,
            practice_started: None,
            last_validation: None,
            mistake_cat_override: None,
            mistake_reason_note: String::new(),
            due_only: false,
            new_concept_title: String::new(),
            new_concept_desc: String::new(),
            new_concept_note: None,
            mistake_filter: MistakeFilter::Unresolved,
            new_mistake_prompt: String::new(),
            new_mistake_wrong: String::new(),
            new_mistake_correct: String::new(),
            new_mistake_reason: String::new(),
            new_mistake_cat: MistakeCategory::Conceptual,
            new_mistake_concept: None,
            selected_graph_concept: None,
            edge_prereq: None,
            edge_dependent: None,
        }
    }
}

impl IntelligenceUi {
    pub fn load(&mut self, raw: &str) {
        self.store = LearningIntelligenceStore::from_json(raw);
    }

    fn reset_practice(&mut self, question_id: Option<String>) {
        self.active_question_id = question_id;
        self.practice_input.clear();
        self.practice_choice = None;
        self.practice_started = Some(Instant::now());
        self.last_validation = None;
        self.mistake_cat_override = None;
        self.mistake_reason_note.clear();
    }
}

fn status_color(status: MasteryStatus, visuals: &egui::Visuals) -> Color32 {
    match status {
        MasteryStatus::Mastered => Color32::from_rgb(65, 160, 95),
        MasteryStatus::Learning => visuals.hyperlink_color,
        MasteryStatus::Weak => visuals.error_fg_color,
        MasteryStatus::Pending => visuals.weak_text_color(),
    }
}

fn concept_title<'a>(concepts: &'a [Concept], id: Option<&str>) -> &'a str {
    id.and_then(|cid| concepts.iter().find(|c| c.id == cid))
        .map_or("Unassigned", |c| c.title.as_str())
}

impl App {
    pub fn save_intelligence(&mut self) {
        match self.intelligence.store.to_json() {
            Ok(value) => self.send(flowstate_application::Command::SetSetting {
                key: LEARNING_INTELLIGENCE_KEY.into(),
                value,
            }),
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn study_subtabs(&mut self, ui: &mut egui::Ui) {
        let now = Utc::now();
        let due_q = self
            .intelligence
            .store
            .questions
            .iter()
            .filter(|q| q.is_due(now))
            .count();
        let open_m = self
            .intelligence
            .store
            .mistakes
            .iter()
            .filter(|m| !m.resolved)
            .count();
        let weak_c = self
            .intelligence
            .store
            .concepts
            .iter()
            .filter(|c| c.status(now) == MasteryStatus::Weak)
            .count();

        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.intelligence.tab,
                StudySubTab::Recall,
                "Active recall",
            );
            let qb_label = if due_q > 0 {
                format!("Question bank ({due_q} due)")
            } else {
                format!(
                    "Question bank ({})",
                    self.intelligence.store.questions.len()
                )
            };
            ui.selectable_value(
                &mut self.intelligence.tab,
                StudySubTab::QuestionBank,
                qb_label,
            );
            let cm_label = if weak_c > 0 {
                format!("Concept mastery ({weak_c} weak)")
            } else {
                format!(
                    "Concept mastery ({})",
                    self.intelligence.store.concepts.len()
                )
            };
            ui.selectable_value(
                &mut self.intelligence.tab,
                StudySubTab::ConceptMastery,
                cm_label,
            );
            let mj_label = if open_m > 0 {
                format!("Mistake journal ({open_m} open)")
            } else {
                "Mistake journal".into()
            };
            ui.selectable_value(
                &mut self.intelligence.tab,
                StudySubTab::MistakeJournal,
                mj_label,
            );
            ui.selectable_value(
                &mut self.intelligence.tab,
                StudySubTab::PrerequisiteGraph,
                "Prerequisite graph",
            );
        });
        ui.separator();
    }

    pub fn question_bank_view(&mut self, ui: &mut egui::Ui) {
        let now = Utc::now();
        ui.heading("Question bank & validation engine");
        ui.label(
            RichText::new(
                "Structured active validation across multiple-choice, numeric, short-answer, and proof prompts. \
                 Every attempt updates concept mastery and automatically logs mistakes.",
            )
            .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(6.);

        ui.horizontal_wrapped(|ui| {
            pick_workspace(
                ui,
                "qb-workspace-filter",
                &mut self.intelligence.workspace_filter,
                &self.workspace.projects,
                "All workspaces",
            );
            ui.checkbox(&mut self.intelligence.due_only, "Due only");
        });

        let mut changed = false;
        let concepts_snapshot = self.intelligence.store.concepts.clone();
        let notes_snapshot: Vec<(i64, String)> = self
            .workspace
            .notes
            .iter()
            .map(|n| (n.id, n.title.clone()))
            .collect();

        // Create structured question form
        egui::CollapsingHeader::new("Add structured question")
            .default_open(self.intelligence.store.questions.is_empty())
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Type:");
                    for kind in QuestionKindDraft::ALL {
                        ui.selectable_value(
                            &mut self.intelligence.new_q_kind,
                            kind,
                            kind.label(),
                        );
                    }
                });
                ui.add(
                    egui::TextEdit::multiline(&mut self.intelligence.new_q_prompt)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text("Question prompt (e.g. Find the current through a 10 Ω resistor at 5 V)"),
                );
                match self.intelligence.new_q_kind {
                    QuestionKindDraft::MultipleChoice => {
                        for (idx, choice) in self.intelligence.new_q_choices.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.radio_value(
                                    &mut self.intelligence.new_q_correct_idx,
                                    idx,
                                    format!("Option {}", (b'A' + idx as u8) as char),
                                );
                                ui.add(
                                    crate::widgets::field(choice)
                                        .hint_text("Choice text")
                                        .desired_width(360.),
                                );
                            });
                        }
                    }
                    QuestionKindDraft::Numeric => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Expected:");
                            ui.add(
                                crate::widgets::field(&mut self.intelligence.new_q_expected_num)
                                    .hint_text("e.g. 0.5")
                                    .desired_width(110.),
                            );
                            ui.label("± Tolerance:");
                            ui.add(
                                crate::widgets::field(&mut self.intelligence.new_q_tolerance)
                                    .hint_text("0.01")
                                    .desired_width(80.),
                            );
                            ui.label("Unit:");
                            ui.add(
                                crate::widgets::field(&mut self.intelligence.new_q_unit)
                                    .hint_text("A, V, m/s")
                                    .desired_width(90.),
                            );
                        });
                    }
                    QuestionKindDraft::ShortAnswer => {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.intelligence.new_q_expected_text)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text("Reference answer"),
                        );
                        ui.add(
                            crate::widgets::field(&mut self.intelligence.new_q_keywords)
                                .hint_text("Required keywords (comma-separated, e.g. matching, left, null)")
                                .desired_width(f32::INFINITY),
                        );
                    }
                    QuestionKindDraft::Proof => {
                        ui.add(
                            crate::widgets::field(&mut self.intelligence.new_q_proof_steps)
                                .hint_text("Key derivation steps (comma-separated, e.g. base case, inductive hypothesis)")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add(
                            egui::TextEdit::multiline(&mut self.intelligence.new_q_proof_ref)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .hint_text("Reference proof / derivation"),
                        );
                    }
                }
                ui.add(
                    crate::widgets::field(&mut self.intelligence.new_q_explanation)
                        .hint_text("Explanation shown after grading (optional)")
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("new-q-concept")
                        .selected_text(format!(
                            "Concept: {}",
                            concept_title(
                                &concepts_snapshot,
                                self.intelligence.new_q_concept.as_deref()
                            )
                        ))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.intelligence.new_q_concept,
                                None,
                                "No concept",
                            );
                            for c in &concepts_snapshot {
                                ui.selectable_value(
                                    &mut self.intelligence.new_q_concept,
                                    Some(c.id.clone()),
                                    &c.title,
                                );
                            }
                        });
                    egui::ComboBox::from_id_salt("new-q-note")
                        .selected_text(
                            self.intelligence
                                .new_q_note
                                .and_then(|nid| notes_snapshot.iter().find(|(id, _)| *id == nid))
                                .map_or("Source note: None".to_owned(), |(_, t)| {
                                    format!("Note: {t}")
                                }),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.intelligence.new_q_note, None, "None");
                            for (nid, title) in &notes_snapshot {
                                ui.selectable_value(
                                    &mut self.intelligence.new_q_note,
                                    Some(*nid),
                                    title,
                                );
                            }
                        });
                    ui.label("Difficulty:");
                    ui.add(egui::DragValue::new(&mut self.intelligence.new_q_difficulty).range(1..=5));
                    if crate::widgets::primary_button(ui, "Add question").clicked() {
                        let prompt = self.intelligence.new_q_prompt.trim().to_owned();
                        if prompt.is_empty() {
                            self.fail("Enter a question prompt");
                        } else {
                            let built = match self.intelligence.new_q_kind {
                                QuestionKindDraft::MultipleChoice => {
                                    let choices: Vec<String> = self
                                        .intelligence
                                        .new_q_choices
                                        .iter()
                                        .map(|s| s.trim().to_owned())
                                        .filter(|s| !s.is_empty())
                                        .collect();
                                    if choices.len() < 2 {
                                        Err("Add at least two answer choices")
                                    } else {
                                        Ok(QuestionKind::MultipleChoice {
                                            correct_index: self
                                                .intelligence
                                                .new_q_correct_idx
                                                .min(choices.len() - 1),
                                            choices,
                                        })
                                    }
                                }
                                QuestionKindDraft::Numeric => {
                                    match self.intelligence.new_q_expected_num.trim().parse::<f64>()
                                    {
                                        Ok(expected) if expected.is_finite() => {
                                            let tol = self
                                                .intelligence
                                                .new_q_tolerance
                                                .trim()
                                                .parse::<f64>()
                                                .unwrap_or(0.01)
                                                .abs();
                                            Ok(QuestionKind::Numeric {
                                                expected,
                                                tolerance: tol,
                                                unit: self.intelligence.new_q_unit.trim().to_owned(),
                                            })
                                        }
                                        _ => Err("Enter a valid numeric expected value"),
                                    }
                                }
                                QuestionKindDraft::ShortAnswer => {
                                    let expected =
                                        self.intelligence.new_q_expected_text.trim().to_owned();
                                    if expected.is_empty() {
                                        Err("Enter a reference short answer")
                                    } else {
                                        let keywords = self
                                            .intelligence
                                            .new_q_keywords
                                            .split(',')
                                            .map(|s| s.trim().to_owned())
                                            .filter(|s| !s.is_empty())
                                            .collect();
                                        Ok(QuestionKind::ShortAnswer { expected, keywords })
                                    }
                                }
                                QuestionKindDraft::Proof => {
                                    let reference =
                                        self.intelligence.new_q_proof_ref.trim().to_owned();
                                    if reference.is_empty() {
                                        Err("Enter a reference proof or derivation")
                                    } else {
                                        let key_steps = self
                                            .intelligence
                                            .new_q_proof_steps
                                            .split(',')
                                            .map(|s| s.trim().to_owned())
                                            .filter(|s| !s.is_empty())
                                            .collect();
                                        Ok(QuestionKind::Proof {
                                            key_steps,
                                            reference,
                                        })
                                    }
                                }
                            };
                            match built {
                                Ok(kind) => {
                                    let mut q = Question::new(
                                        uuid::Uuid::new_v4().to_string(),
                                        prompt,
                                        kind,
                                        now,
                                    );
                                    q.explanation =
                                        self.intelligence.new_q_explanation.trim().to_owned();
                                    q.concept_id = self.intelligence.new_q_concept.clone();
                                    q.workspace_id = self.intelligence.workspace_filter.clone();
                                    q.note_id = self.intelligence.new_q_note;
                                    q.difficulty = self.intelligence.new_q_difficulty;
                                    self.intelligence.store.questions.insert(0, q);
                                    self.intelligence.new_q_prompt.clear();
                                    self.intelligence.new_q_explanation.clear();
                                    self.intelligence.new_q_choices = Default::default();
                                    self.intelligence.new_q_expected_num.clear();
                                    self.intelligence.new_q_expected_text.clear();
                                    self.intelligence.new_q_keywords.clear();
                                    self.intelligence.new_q_proof_steps.clear();
                                    self.intelligence.new_q_proof_ref.clear();
                                    changed = true;
                                    self.info("Question added to bank");
                                }
                                Err(msg) => self.fail(msg),
                            }
                        }
                    }
                });
            });

        ui.add_space(10.);

        // Active practice card (if a question is selected)
        if let Some(qid) = self.intelligence.active_question_id.clone()
            && let Some(question) = self
                .intelligence
                .store
                .questions
                .iter()
                .find(|q| q.id == qid)
                .cloned()
        {
            theme::card(ui, 14).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!(
                        "{} · Difficulty {}/5",
                        question.kind.label(),
                        question.difficulty
                    ));
                    if let Some(cid) = question.concept_id.as_deref() {
                        ui.label(
                            RichText::new(format!(
                                "Concept: {}",
                                concept_title(&self.intelligence.store.concepts, Some(cid))
                            ))
                            .small()
                            .color(ui.visuals().hyperlink_color),
                        );
                        let gaps = self.intelligence.store.diagnose_prerequisite_gaps(cid, now);
                        if !gaps.is_empty() {
                            let names = gaps
                                .iter()
                                .map(|g| g.title.as_str())
                                .collect::<Vec<_>>()
                                .join(", ");
                            ui.label(
                                RichText::new(format!("⚠ Weak prerequisites: {names}"))
                                    .small()
                                    .color(ui.visuals().warn_fg_color),
                            );
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::widgets::small_button(ui, "Close").clicked() {
                            self.intelligence.active_question_id = None;
                            self.intelligence.last_validation = None;
                        }
                    });
                });
                ui.add_space(6.);
                ui.label(theme::display(&question.prompt, 18.));
                ui.add_space(8.);

                match &question.kind {
                    QuestionKind::MultipleChoice { choices, .. } => {
                        for (idx, choice) in choices.iter().enumerate() {
                            let label = format!("{}. {choice}", (b'A' + idx as u8) as char);
                            ui.radio_value(
                                &mut self.intelligence.practice_choice,
                                Some(idx),
                                label,
                            );
                        }
                    }
                    QuestionKind::Numeric { unit, .. } => {
                        ui.horizontal(|ui| {
                            ui.add(
                                crate::widgets::field(&mut self.intelligence.practice_input)
                                    .hint_text(if unit.is_empty() {
                                        "Enter numeric value (e.g. 0.5 or 1/2)".into()
                                    } else {
                                        format!("Value with unit (e.g. 0.5 {unit})")
                                    })
                                    .desired_width(260.),
                            );
                        });
                    }
                    QuestionKind::ShortAnswer { .. } => {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.intelligence.practice_input)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .hint_text("Write your concise conceptual answer…"),
                        );
                    }
                    QuestionKind::Proof { .. } => {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.intelligence.practice_input)
                                .desired_rows(4)
                                .desired_width(f32::INFINITY)
                                .hint_text("Outline your derivation or proof steps…"),
                        );
                    }
                }

                ui.add_space(6.);
                let is_proof = matches!(question.kind, QuestionKind::Proof { .. });
                let mut record_outcome: Option<(ValidationResult, Option<MistakeCategory>)> = None;

                if self.intelligence.last_validation.is_none() {
                    if crate::widgets::primary_button(ui, "Validate answer").clicked() {
                        let result = validate_answer(
                            &question,
                            &self.intelligence.practice_input,
                            self.intelligence.practice_choice,
                            None,
                        );
                        if !is_proof {
                            record_outcome = Some((result.clone(), result.suggested_category));
                        }
                        self.intelligence.mistake_cat_override = result.suggested_category;
                        self.intelligence.last_validation = Some(result);
                    }
                } else if let Some(val) = self.intelligence.last_validation.clone() {
                    let badge_color = match val.outcome {
                        ValidationOutcome::Correct => Color32::from_rgb(65, 160, 95),
                        ValidationOutcome::Partial => ui.visuals().warn_fg_color,
                        ValidationOutcome::Incorrect => ui.visuals().error_fg_color,
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} ({:.0}%)",
                                val.outcome.label(),
                                val.score * 100.0
                            ))
                            .strong()
                            .color(badge_color),
                        );
                        ui.label(&val.feedback);
                    });
                    ui.label(
                        RichText::new(format!("Reference: {}", val.reference_answer))
                            .small()
                            .weak(),
                    );
                    if is_proof {
                        ui.add_space(4.);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Confirm proof self-grade:");
                            for (label, outcome) in [
                                ("Verified", ValidationOutcome::Correct),
                                ("Partial", ValidationOutcome::Partial),
                                ("Needs rework", ValidationOutcome::Incorrect),
                            ] {
                                if ui.button(label).clicked() {
                                    let confirmed = validate_answer(
                                        &question,
                                        &self.intelligence.practice_input,
                                        None,
                                        Some(outcome),
                                    );
                                    record_outcome =
                                        Some((confirmed.clone(), confirmed.suggested_category));
                                    self.intelligence.last_validation = Some(confirmed);
                                }
                            }
                        });
                    }
                    if val.outcome != ValidationOutcome::Correct {
                        ui.add_space(4.);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Mistake category:").small());
                            for cat in MistakeCategory::ALL {
                                ui.selectable_value(
                                    &mut self.intelligence.mistake_cat_override,
                                    Some(cat),
                                    cat.label(),
                                );
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.add(
                                crate::widgets::field(&mut self.intelligence.mistake_reason_note)
                                    .hint_text("Add root-cause note to Mistake Journal…")
                                    .desired_width(340.),
                            );
                            if ui.button("Update mistake note").clicked()
                                && let Some(m) =
                                    self.intelligence.store.mistakes.iter_mut().find(|m| {
                                        m.question_id.as_deref() == Some(&question.id)
                                            && !m.resolved
                                    })
                            {
                                if let Some(cat) = self.intelligence.mistake_cat_override {
                                    m.category = cat;
                                }
                                if !self.intelligence.mistake_reason_note.trim().is_empty() {
                                    m.reason =
                                        self.intelligence.mistake_reason_note.trim().to_owned();
                                }
                                changed = true;
                                self.info("Updated mistake journal entry");
                            }
                        });
                    }
                    ui.add_space(4.);
                    if ui.button("Practice again").clicked() {
                        self.intelligence.reset_practice(Some(question.id.clone()));
                    }
                }

                if let Some((result, cat)) = record_outcome {
                    let secs = self
                        .intelligence
                        .practice_started
                        .map_or(10.0, |t| t.elapsed().as_secs_f64());
                    let answer_text = match &question.kind {
                        QuestionKind::MultipleChoice { choices, .. } => self
                            .intelligence
                            .practice_choice
                            .and_then(|i| choices.get(i))
                            .cloned()
                            .unwrap_or_default(),
                        _ => self.intelligence.practice_input.clone(),
                    };
                    self.intelligence.store.record_attempt(&AttemptInput {
                        question_id: &question.id,
                        user_answer: &answer_text,
                        validation: &result,
                        response_secs: secs,
                        mistake_category: cat,
                        mistake_reason: &self.intelligence.mistake_reason_note,
                        now,
                    });
                    changed = true;
                }
            });
            ui.add_space(10.);
        }

        // Question list
        let filtered: Vec<Question> = self
            .intelligence
            .store
            .questions
            .iter()
            .filter(|q| {
                self.intelligence
                    .workspace_filter
                    .as_ref()
                    .is_none_or(|w| q.workspace_id.as_ref() == Some(w))
                    && (!self.intelligence.due_only || q.is_due(now))
            })
            .cloned()
            .collect();

        if filtered.is_empty() {
            ui.label(
                RichText::new("No matching questions yet. Add structured questions above to start active validation.")
                    .weak(),
            );
        } else {
            let mut open_practice = None;
            let mut delete_id = None;
            for q in &filtered {
                let due = q.is_due(now);
                egui::Frame::group(ui.style())
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(&q.prompt);
                            ui.label(
                                RichText::new(format!("[{}]", q.kind.label()))
                                    .small()
                                    .weak(),
                            );
                            if due {
                                ui.label(
                                    RichText::new("Due")
                                        .small()
                                        .color(ui.visuals().hyperlink_color),
                                );
                            }
                            if let Some(cid) = q.concept_id.as_deref() {
                                ui.label(
                                    RichText::new(concept_title(
                                        &self.intelligence.store.concepts,
                                        Some(cid),
                                    ))
                                    .small()
                                    .weak(),
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if crate::widgets::small_button(ui, "Delete").clicked() {
                                        delete_id = Some(q.id.clone());
                                    }
                                    if ui.button("Practice").clicked() {
                                        open_practice = Some(q.id.clone());
                                    }
                                },
                            );
                        });
                        ui.label(
                            RichText::new(format!(
                                "Difficulty {}/5 · Stability {:.1}d · Reps {} · Lapses {}",
                                q.difficulty, q.stability_days, q.reps, q.lapses
                            ))
                            .small()
                            .weak(),
                        );
                    });
                ui.add_space(4.);
            }
            if let Some(id) = open_practice {
                self.intelligence.reset_practice(Some(id));
            }
            if let Some(id) = delete_id {
                self.intelligence.store.questions.retain(|q| q.id != id);
                if self.intelligence.active_question_id.as_deref() == Some(id.as_str()) {
                    self.intelligence.active_question_id = None;
                }
                changed = true;
            }
        }

        if changed {
            self.save_intelligence();
        }
    }

    pub fn concept_mastery_view(&mut self, ui: &mut egui::Ui) {
        let now = Utc::now();
        ui.heading("Concept mastery tracking");
        ui.label(
            RichText::new(
                "Mastery rises only from validated question attempts and decays over time unless reinforced.",
            )
            .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(6.);

        let mut changed = false;
        let notes_snapshot: Vec<(i64, String)> = self
            .workspace
            .notes
            .iter()
            .map(|n| (n.id, n.title.clone()))
            .collect();

        ui.horizontal_wrapped(|ui| {
            pick_workspace(
                ui,
                "cm-workspace-filter",
                &mut self.intelligence.workspace_filter,
                &self.workspace.projects,
                "All workspaces",
            );
        });

        // Summary counters
        let scoped: Vec<Concept> = self
            .intelligence
            .store
            .concepts
            .iter()
            .filter(|c| {
                self.intelligence
                    .workspace_filter
                    .as_ref()
                    .is_none_or(|w| c.workspace_id.as_ref() == Some(w))
            })
            .cloned()
            .collect();
        let mastered = scoped
            .iter()
            .filter(|c| c.status(now) == MasteryStatus::Mastered)
            .count();
        let learning = scoped
            .iter()
            .filter(|c| c.status(now) == MasteryStatus::Learning)
            .count();
        let weak = scoped
            .iter()
            .filter(|c| c.status(now) == MasteryStatus::Weak)
            .count();
        let pending = scoped
            .iter()
            .filter(|c| c.status(now) == MasteryStatus::Pending)
            .count();

        ui.horizontal_wrapped(|ui| {
            for (val, label) in [
                (mastered.to_string(), "Mastered"),
                (learning.to_string(), "Learning"),
                (weak.to_string(), "Weak"),
                (pending.to_string(), "Pending"),
            ] {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(8)
                    .show(ui, |ui| {
                        ui.set_min_width(92.);
                        ui.label(theme::display(&val, 20.));
                        ui.label(RichText::new(label).small().weak());
                    });
            }
        });
        ui.add_space(10.);

        // Recommended next concepts
        let recs: Vec<(String, String, f64, usize)> = self
            .intelligence
            .store
            .recommend_next_concepts(self.intelligence.workspace_filter.as_deref(), now, 4)
            .into_iter()
            .map(|(c, gaps)| {
                (
                    c.id.clone(),
                    c.title.clone(),
                    c.effective_mastery(now),
                    gaps,
                )
            })
            .collect();
        if !recs.is_empty() {
            theme::card(ui, 12).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong("Recommended next concepts");
                for (cid, title, score, gaps) in recs {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{title} · {score:.0}%"));
                        if gaps > 0 {
                            ui.label(
                                RichText::new(format!("({gaps} weak prerequisite(s))"))
                                    .small()
                                    .color(ui.visuals().warn_fg_color),
                            );
                        } else {
                            ui.label(
                                RichText::new("Prerequisites solid")
                                    .small()
                                    .color(Color32::from_rgb(65, 160, 95)),
                            );
                        }
                        if crate::widgets::small_button(ui, "Inspect in graph").clicked() {
                            self.intelligence.selected_graph_concept = Some(cid);
                            self.intelligence.tab = StudySubTab::PrerequisiteGraph;
                        }
                    });
                }
            });
            ui.add_space(10.);
        }

        // Add concept form
        egui::CollapsingHeader::new("Add concept")
            .default_open(self.intelligence.store.concepts.is_empty())
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        crate::widgets::field(&mut self.intelligence.new_concept_title)
                            .hint_text("Concept title (e.g. Eigenvalues & Eigenvectors)")
                            .desired_width(280.),
                    );
                    egui::ComboBox::from_id_salt("new-concept-note")
                        .selected_text(
                            self.intelligence
                                .new_concept_note
                                .and_then(|nid| notes_snapshot.iter().find(|(id, _)| *id == nid))
                                .map_or("Link note: None".to_owned(), |(_, t)| {
                                    format!("Note: {t}")
                                }),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.intelligence.new_concept_note,
                                None,
                                "None",
                            );
                            for (nid, title) in &notes_snapshot {
                                ui.selectable_value(
                                    &mut self.intelligence.new_concept_note,
                                    Some(*nid),
                                    title,
                                );
                            }
                        });
                });
                ui.add(
                    crate::widgets::field(&mut self.intelligence.new_concept_desc)
                        .hint_text("Short definition or learning objective (optional)")
                        .desired_width(f32::INFINITY),
                );
                if crate::widgets::primary_button(ui, "Add concept").clicked() {
                    let title = self.intelligence.new_concept_title.trim().to_owned();
                    if title.is_empty() {
                        self.fail("Enter a concept title");
                    } else {
                        let mut c = Concept::new(uuid::Uuid::new_v4().to_string(), title);
                        c.description = self.intelligence.new_concept_desc.trim().to_owned();
                        c.workspace_id = self.intelligence.workspace_filter.clone();
                        c.note_id = self.intelligence.new_concept_note;
                        self.intelligence.store.concepts.push(c);
                        self.intelligence.new_concept_title.clear();
                        self.intelligence.new_concept_desc.clear();
                        self.intelligence.new_concept_note = None;
                        changed = true;
                        self.info("Concept added");
                    }
                }
            });

        ui.add_space(10.);

        // Mastery table
        let mut remove_id = None;
        let mut open_note_id = None;
        for c in &scoped {
            let eff = c.effective_mastery(now);
            let status = c.status(now);
            let col = status_color(status, ui.visuals());
            let gaps = self
                .intelligence
                .store
                .diagnose_prerequisite_gaps(&c.id, now);
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&c.title);
                        ui.label(RichText::new(status.label()).small().strong().color(col));
                        ui.label(
                            RichText::new(format!(
                                "{eff:.0}% · Acc {:.0}% ({}/{}) · Avg {:.1}s · S={:.1}d",
                                c.accuracy_pct(),
                                c.correct,
                                c.attempts,
                                c.avg_response_secs,
                                c.stability_days
                            ))
                            .small()
                            .weak(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::widgets::small_button(ui, "Remove").clicked() {
                                remove_id = Some(c.id.clone());
                            }
                            if let Some(nid) = c.note_id
                                && crate::widgets::small_button(ui, "Open note").clicked()
                            {
                                open_note_id = Some(nid);
                            }
                        });
                    });
                    if !c.description.is_empty() {
                        ui.label(RichText::new(&c.description).small().weak());
                    }
                    let bar_w = (ui.available_width() - 16.).clamp(120., 440.);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(bar_w, 7.), egui::Sense::hover());
                    let track =
                        theme::surface(ui.visuals().panel_fill, ui.visuals().text_color(), 0.09);
                    ui.painter().rect_filled(rect, 3.5, track);
                    let fill_w =
                        (rect.width() * (eff as f32 / 100.0)).max(if eff > 0.0 { 6. } else { 0. });
                    if fill_w > 0.0 {
                        ui.painter().rect_filled(
                            Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height())),
                            3.5,
                            col,
                        );
                    }
                    if !gaps.is_empty() {
                        let names = gaps
                            .iter()
                            .map(|g| g.title.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        ui.label(
                            RichText::new(format!("Prerequisite gaps: {names}"))
                                .small()
                                .color(ui.visuals().warn_fg_color),
                        );
                    }
                });
            ui.add_space(4.);
        }
        if let Some(id) = remove_id {
            self.intelligence.store.remove_concept(&id);
            changed = true;
        }
        if let Some(nid) = open_note_id {
            self.open_note(nid);
        }
        if changed {
            self.save_intelligence();
        }
    }

    pub fn mistake_journal_view(&mut self, ui: &mut egui::Ui) {
        let now = Utc::now();
        ui.heading("Mistake journal");
        ui.label(
            RichText::new(
                "Automatically captures every missed validation attempt with root cause, category, repetition count, and review date.",
            )
            .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(6.);

        let mut changed = false;
        let concepts_snapshot = self.intelligence.store.concepts.clone();

        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.intelligence.mistake_filter,
                MistakeFilter::Unresolved,
                "Unresolved",
            );
            ui.selectable_value(
                &mut self.intelligence.mistake_filter,
                MistakeFilter::Due,
                "Due",
            );
            ui.selectable_value(
                &mut self.intelligence.mistake_filter,
                MistakeFilter::All,
                "All",
            );
            for cat in MistakeCategory::ALL {
                ui.selectable_value(
                    &mut self.intelligence.mistake_filter,
                    MistakeFilter::Category(cat),
                    cat.label(),
                );
            }
        });

        // Manual entry
        egui::CollapsingHeader::new("Log mistake manually").show(ui, |ui| {
            ui.add(
                crate::widgets::field(&mut self.intelligence.new_mistake_prompt)
                    .hint_text("Problem or question")
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    crate::widgets::field(&mut self.intelligence.new_mistake_wrong)
                        .hint_text("Your wrong answer")
                        .desired_width(220.),
                );
                ui.add(
                    crate::widgets::field(&mut self.intelligence.new_mistake_correct)
                        .hint_text("Correct answer")
                        .desired_width(220.),
                );
            });
            ui.add(
                crate::widgets::field(&mut self.intelligence.new_mistake_reason)
                    .hint_text("Why did this happen?")
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                for cat in MistakeCategory::ALL {
                    ui.selectable_value(&mut self.intelligence.new_mistake_cat, cat, cat.label());
                }
                egui::ComboBox::from_id_salt("new-mistake-concept")
                    .selected_text(format!(
                        "Concept: {}",
                        concept_title(
                            &concepts_snapshot,
                            self.intelligence.new_mistake_concept.as_deref()
                        )
                    ))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.intelligence.new_mistake_concept,
                            None,
                            "None",
                        );
                        for c in &concepts_snapshot {
                            ui.selectable_value(
                                &mut self.intelligence.new_mistake_concept,
                                Some(c.id.clone()),
                                &c.title,
                            );
                        }
                    });
                if crate::widgets::primary_button(ui, "Record mistake").clicked() {
                    let prompt = self.intelligence.new_mistake_prompt.trim().to_owned();
                    if prompt.is_empty() {
                        self.fail("Enter the problem or question");
                    } else {
                        self.intelligence.store.mistakes.insert(
                            0,
                            MistakeRecord {
                                id: uuid::Uuid::new_v4().to_string(),
                                question_id: None,
                                concept_id: self.intelligence.new_mistake_concept.clone(),
                                workspace_id: self.intelligence.workspace_filter.clone(),
                                prompt,
                                user_answer: self.intelligence.new_mistake_wrong.trim().to_owned(),
                                correct_answer: self
                                    .intelligence
                                    .new_mistake_correct
                                    .trim()
                                    .to_owned(),
                                reason: self.intelligence.new_mistake_reason.trim().to_owned(),
                                category: self.intelligence.new_mistake_cat,
                                repetition_count: 1,
                                created_at: now.to_rfc3339(),
                                next_review_at: (now + Duration::days(1)).to_rfc3339(),
                                resolved: false,
                            },
                        );
                        self.intelligence.new_mistake_prompt.clear();
                        self.intelligence.new_mistake_wrong.clear();
                        self.intelligence.new_mistake_correct.clear();
                        self.intelligence.new_mistake_reason.clear();
                        changed = true;
                        self.info("Mistake recorded");
                    }
                }
            });
        });

        ui.add_space(10.);

        let filter = self.intelligence.mistake_filter;
        let ws = self.intelligence.workspace_filter.clone();
        let mut retry_question = None;
        let mut delete_mistake = None;
        let mut shown = 0usize;

        for m in &mut self.intelligence.store.mistakes {
            if ws
                .as_ref()
                .is_some_and(|w| m.workspace_id.as_ref() != Some(w))
            {
                continue;
            }
            let keep = match filter {
                MistakeFilter::Unresolved => !m.resolved,
                MistakeFilter::Due => m.is_due(now),
                MistakeFilter::All => true,
                MistakeFilter::Category(cat) => m.category == cat,
            };
            if !keep {
                continue;
            }
            shown += 1;
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&m.prompt);
                        ui.label(
                            RichText::new(format!("[{}]", m.category.label()))
                                .small()
                                .color(ui.visuals().warn_fg_color),
                        );
                        ui.label(
                            RichText::new(format!("Repeated {}×", m.repetition_count))
                                .small()
                                .weak(),
                        );
                        if m.is_due(now) {
                            ui.label(
                                RichText::new("Due for review")
                                    .small()
                                    .color(ui.visuals().error_fg_color),
                            );
                        }
                        if m.resolved {
                            ui.label(
                                RichText::new("Resolved")
                                    .small()
                                    .color(Color32::from_rgb(65, 160, 95)),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::widgets::small_button(ui, "Delete").clicked() {
                                delete_mistake = Some(m.id.clone());
                            }
                            let toggle_label = if m.resolved { "Reopen" } else { "Resolve" };
                            if crate::widgets::small_button(ui, toggle_label).clicked() {
                                m.resolved = !m.resolved;
                                changed = true;
                            }
                            if let Some(qid) = m.question_id.clone()
                                && crate::widgets::small_button(ui, "Retry question").clicked()
                            {
                                retry_question = Some(qid);
                            }
                        });
                    });
                    if !m.user_answer.is_empty() || !m.correct_answer.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("Wrong: {}", m.user_answer))
                                    .small()
                                    .color(ui.visuals().error_fg_color),
                            );
                            ui.label(
                                RichText::new(format!("Correct: {}", m.correct_answer))
                                    .small()
                                    .color(Color32::from_rgb(65, 160, 95)),
                            );
                        });
                    }
                    if !m.reason.is_empty() {
                        ui.label(
                            RichText::new(format!("Reason: {}", m.reason))
                                .small()
                                .weak(),
                        );
                    }
                });
            ui.add_space(4.);
        }

        if shown == 0 {
            ui.label(RichText::new("No mistakes match this filter.").weak());
        }
        if let Some(id) = delete_mistake {
            self.intelligence.store.mistakes.retain(|m| m.id != id);
            changed = true;
        }
        if let Some(qid) = retry_question {
            self.intelligence.reset_practice(Some(qid));
            self.intelligence.tab = StudySubTab::QuestionBank;
        }
        if changed {
            self.save_intelligence();
        }
    }

    pub fn prerequisite_graph_view(&mut self, ui: &mut egui::Ui) {
        let now = Utc::now();
        ui.heading("Knowledge dependency graph");
        ui.label(
            RichText::new(
                "Directed academic prerequisites (foundation → advanced). Click any concept to diagnose prerequisite gaps.",
            )
            .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(6.);

        let mut changed = false;
        let concepts_snapshot = self.intelligence.store.concepts.clone();

        // Add prerequisite edge bar
        ui.horizontal_wrapped(|ui| {
            pick_workspace(
                ui,
                "pg-workspace-filter",
                &mut self.intelligence.workspace_filter,
                &self.workspace.projects,
                "All workspaces",
            );
            egui::ComboBox::from_id_salt("edge-prereq")
                .selected_text(format!(
                    "Prerequisite: {}",
                    concept_title(&concepts_snapshot, self.intelligence.edge_prereq.as_deref())
                ))
                .show_ui(ui, |ui| {
                    for c in &concepts_snapshot {
                        ui.selectable_value(
                            &mut self.intelligence.edge_prereq,
                            Some(c.id.clone()),
                            &c.title,
                        );
                    }
                });
            ui.label("→");
            egui::ComboBox::from_id_salt("edge-dependent")
                .selected_text(format!(
                    "Dependent: {}",
                    concept_title(
                        &concepts_snapshot,
                        self.intelligence.edge_dependent.as_deref()
                    )
                ))
                .show_ui(ui, |ui| {
                    for c in &concepts_snapshot {
                        ui.selectable_value(
                            &mut self.intelligence.edge_dependent,
                            Some(c.id.clone()),
                            &c.title,
                        );
                    }
                });
            if ui.button("Add prerequisite").clicked() {
                match (
                    self.intelligence.edge_prereq.clone(),
                    self.intelligence.edge_dependent.clone(),
                ) {
                    (Some(pre), Some(dep)) => {
                        match self.intelligence.store.add_prerequisite(&pre, &dep) {
                            Ok(()) => {
                                changed = true;
                                self.info("Prerequisite edge added");
                            }
                            Err(e) => self.fail(e.to_string()),
                        }
                    }
                    _ => self.fail("Choose both a prerequisite and a dependent concept"),
                }
            }
        });

        // Legend
        ui.horizontal_wrapped(|ui| {
            for status in [
                MasteryStatus::Mastered,
                MasteryStatus::Learning,
                MasteryStatus::Weak,
                MasteryStatus::Pending,
            ] {
                let col = status_color(status, ui.visuals());
                ui.label(
                    RichText::new(format!("● {}", status.label()))
                        .small()
                        .color(col),
                );
            }
        });
        ui.add_space(6.);

        // Layered DAG canvas
        let layers = self
            .intelligence
            .store
            .topological_layers(self.intelligence.workspace_filter.as_deref());

        if layers.is_empty() {
            ui.label(
                RichText::new(
                    "No concepts yet. Create concepts in the Concept mastery tab, then connect prerequisites here.",
                )
                .weak(),
            );
        } else {
            let max_rows = layers.values().map(Vec::len).max().unwrap_or(1);
            let canvas_h = (max_rows as f32 * 86. + 50.).clamp(240., 520.);
            let canvas_w = ui.available_width().max(320.);
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(canvas_w, canvas_h), egui::Sense::click());
            let painter = ui.painter_at(rect);
            let bg = theme::surface(ui.visuals().panel_fill, ui.visuals().text_color(), 0.03);
            painter.rect_filled(rect, 8., bg);
            painter.rect_stroke(
                rect,
                8.,
                ui.visuals().widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            );

            let by_id: HashMap<&str, &Concept> = self
                .intelligence
                .store
                .concepts
                .iter()
                .map(|c| (c.id.as_str(), c))
                .collect();

            let col_count = layers.len().max(1) as f32;
            let node_w = ((canvas_w - 48.) / col_count - 36.).clamp(115., 185.);
            let node_h = 54.0_f32;
            let mut node_rects: HashMap<String, Rect> = HashMap::new();

            for (col_idx, (_, ids)) in layers.iter().enumerate() {
                let x = rect.min.x + 24. + col_idx as f32 * ((canvas_w - 48.) / col_count);
                let step_y = (canvas_h - 32.) / ids.len().max(1) as f32;
                for (row_idx, id) in ids.iter().enumerate() {
                    let cy = rect.min.y + 16. + step_y * (row_idx as f32 + 0.5);
                    let nrect = Rect::from_center_size(
                        Pos2::new(x + node_w * 0.5, cy),
                        Vec2::new(node_w, node_h),
                    );
                    node_rects.insert(id.clone(), nrect);
                }
            }

            // Draw directed edges with arrowheads
            let edge_color = ui.visuals().weak_text_color();
            for edge in &self.intelligence.store.prerequisites {
                let (Some(from_r), Some(to_r)) = (
                    node_rects.get(&edge.prerequisite_id),
                    node_rects.get(&edge.dependent_id),
                ) else {
                    continue;
                };
                let start = Pos2::new(from_r.max.x, from_r.center().y);
                let end = Pos2::new(to_r.min.x, to_r.center().y);
                painter.line_segment([start, end], Stroke::new(1.5_f32, edge_color));
                let dir = (end - start).normalized();
                let perp = Vec2::new(-dir.y, dir.x);
                let tip = end;
                let left = tip - dir * 8. + perp * 4.;
                let right = tip - dir * 8. - perp * 4.;
                painter.line_segment([tip, left], Stroke::new(1.5_f32, edge_color));
                painter.line_segment([tip, right], Stroke::new(1.5_f32, edge_color));
            }

            // Draw concept nodes and detect clicks
            let mut clicked_id = None;
            for (id, nrect) in &node_rects {
                let Some(&concept) = by_id.get(id.as_str()) else {
                    continue;
                };
                let status = concept.status(now);
                let accent = status_color(status, ui.visuals());
                let selected =
                    self.intelligence.selected_graph_concept.as_deref() == Some(id.as_str());
                let fill = theme::surface(
                    ui.visuals().panel_fill,
                    accent,
                    if selected { 0.22 } else { 0.1 },
                );
                painter.rect_filled(*nrect, 6., fill);
                painter.rect_stroke(
                    *nrect,
                    6.,
                    Stroke::new(if selected { 2.0_f32 } else { 1.2_f32 }, accent),
                    egui::StrokeKind::Inside,
                );
                let title_pos = Pos2::new(nrect.min.x + 8., nrect.min.y + 8.);
                let mut short_title = concept.title.clone();
                if short_title.chars().count() > 20 {
                    short_title = format!("{}…", short_title.chars().take(19).collect::<String>());
                }
                painter.text(
                    title_pos,
                    egui::Align2::LEFT_TOP,
                    short_title,
                    egui::FontId::proportional(12.5),
                    ui.visuals().text_color(),
                );
                painter.text(
                    Pos2::new(nrect.min.x + 8., nrect.max.y - 18.),
                    egui::Align2::LEFT_TOP,
                    format!(
                        "{} · {:.0}%",
                        status.label(),
                        concept.effective_mastery(now)
                    ),
                    egui::FontId::proportional(10.5),
                    accent,
                );
                if response.clicked()
                    && response
                        .interact_pointer_pos()
                        .is_some_and(|p| nrect.contains(p))
                {
                    clicked_id = Some(id.clone());
                }
            }
            if let Some(id) = clicked_id {
                self.intelligence.selected_graph_concept = Some(id);
            }
        }

        // Inspector + prerequisite gap diagnosis for selected node
        if let Some(sel_id) = self.intelligence.selected_graph_concept.clone()
            && let Some(concept) = self
                .intelligence
                .store
                .concepts
                .iter()
                .find(|c| c.id == sel_id)
                .cloned()
        {
            ui.add_space(8.);
            theme::card(ui, 12).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong(format!(
                    "Diagnosis: {} ({} · {:.0}%)",
                    concept.title,
                    concept.status(now).label(),
                    concept.effective_mastery(now)
                ));
                let gaps: Vec<(String, f64, MasteryStatus)> = self
                    .intelligence
                    .store
                    .diagnose_prerequisite_gaps(&sel_id, now)
                    .into_iter()
                    .map(|g| (g.title.clone(), g.effective_mastery(now), g.status(now)))
                    .collect();
                if gaps.is_empty() {
                    ui.label(
                        RichText::new(
                            "All prerequisites are solid (or this is a foundational concept). Ready for direct testing.",
                        )
                        .color(Color32::from_rgb(65, 160, 95)),
                    );
                } else {
                    ui.label(
                        RichText::new("Strengthen these weak prerequisites before drilling this concept:")
                            .color(ui.visuals().warn_fg_color),
                    );
                    for (title, score, status) in gaps {
                        ui.label(format!("• {title} — {} ({score:.0}%)", status.label()));
                    }
                }
                let edges: Vec<(String, String)> = self
                    .intelligence
                    .store
                    .prerequisites
                    .iter()
                    .filter(|e| e.dependent_id == sel_id || e.prerequisite_id == sel_id)
                    .map(|e| (e.prerequisite_id.clone(), e.dependent_id.clone()))
                    .collect();
                if !edges.is_empty() {
                    ui.add_space(4.);
                    ui.label(RichText::new("Connected prerequisite edges:").small().weak());
                    let mut remove_edge = None;
                    for (pre, dep) in edges {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "{} → {}",
                                concept_title(&self.intelligence.store.concepts, Some(&pre)),
                                concept_title(&self.intelligence.store.concepts, Some(&dep))
                            ));
                            if crate::widgets::small_button(ui, "Remove").clicked() {
                                remove_edge = Some((pre, dep));
                            }
                        });
                    }
                    if let Some((pre, dep)) = remove_edge {
                        self.intelligence
                            .store
                            .prerequisites
                            .retain(|e| !(e.prerequisite_id == pre && e.dependent_id == dep));
                        changed = true;
                    }
                }
            });
        }

        if changed {
            self.save_intelligence();
        }
    }
}
