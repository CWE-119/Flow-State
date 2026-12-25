//! A practice question inside a note, checked on this device.
//!
//! ```question
//! What is $2\,k\Omega$ in parallel with $3\,k\Omega$?
//! answer: 1.2 kohm
//! tolerance: 2%
//! hint: Product over sum.
//! why: $R = \frac{2 \cdot 3}{2 + 3}\,k\Omega$
//! ```
//!
//! Lines such as `- [x] Right` and `- [ ] Wrong` make it multiple choice.
use crate::document::Document;
use eframe::egui::{self, RichText};
use flowstate_domain::intelligence::{
    Question, QuestionKind, ValidationOutcome, parse_numeric_input, validate_answer,
};
use std::sync::Arc;

#[derive(Debug)]
pub struct Quiz {
    prompt: Document,
    question: Question,
    hint: Option<Document>,
    why: Option<Document>,
    source: String,
}

#[derive(Clone, Default)]
struct Attempt {
    source: String,
    text: String,
    choice: Option<usize>,
    outcome: Option<ValidationOutcome>,
    hint: bool,
    answer: bool,
}

impl Quiz {
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut prompt = String::new();
        let mut fields: Vec<(&str, String)> = Vec::new();
        let mut choices = Vec::new();
        let mut correct = Vec::new();
        for line in source.lines() {
            let text = line.trim();
            if let Some((mark, choice)) = text
                .strip_prefix("- [")
                .and_then(|rest| rest.split_once(']'))
            {
                if mark.eq_ignore_ascii_case("x") {
                    correct.push(choices.len());
                }
                choices.push(choice.trim().to_owned());
                continue;
            }
            let field = text.split_once(':').and_then(|(key, value)| {
                ["answer", "tolerance", "keywords", "hint", "why"]
                    .into_iter()
                    .find(|name| key.trim().eq_ignore_ascii_case(name))
                    .map(|name| (name, value.trim().to_owned()))
            });
            match (field, fields.last_mut()) {
                (Some(field), _) => fields.push(field),
                (None, Some((_, value))) => {
                    value.push('\n');
                    value.push_str(line);
                }
                (None, None) => {
                    prompt.push_str(line);
                    prompt.push('\n');
                }
            }
        }
        let field = |name: &str| {
            fields
                .iter()
                .find(|(key, value)| *key == name && !value.trim().is_empty())
                .map(|(_, value)| value.trim())
        };
        if prompt.trim().is_empty() {
            return Err("Write the question on the first line".into());
        }
        let kind = if !choices.is_empty() {
            let [correct_index] = correct[..] else {
                return Err("Mark exactly one choice as right with - [x]".into());
            };
            QuestionKind::MultipleChoice {
                choices,
                correct_index,
            }
        } else {
            let answer = field("answer").ok_or("Add a line such as “answer: 42 V”")?;
            match parse_numeric_input(answer) {
                Some((expected, unit)) => {
                    let tolerance = match field("tolerance") {
                        None => expected.abs() * 0.01,
                        Some(text) => {
                            let (number, scale) = match text.strip_suffix('%') {
                                Some(percent) => (percent, expected.abs() / 100.),
                                None => (text, 1.),
                            };
                            parse_numeric_input(number)
                                .map(|(value, _)| value.abs() * scale)
                                .ok_or_else(|| format!("“{text}” isn't a tolerance"))?
                        }
                    };
                    QuestionKind::Numeric {
                        expected,
                        tolerance,
                        unit,
                    }
                }
                None => QuestionKind::ShortAnswer {
                    expected: answer.to_owned(),
                    keywords: field("keywords")
                        .map(|words| {
                            words
                                .split(',')
                                .map(|word| word.trim().to_owned())
                                .filter(|word| !word.is_empty())
                                .collect()
                        })
                        .unwrap_or_default(),
                },
            }
        };
        Ok(Self {
            question: Question::new(
                "note".into(),
                prompt.trim().to_owned(),
                kind,
                chrono::Utc::now(),
            ),
            prompt: Document::parse(&prompt),
            hint: field("hint").map(Document::parse),
            why: field("why").map(Document::parse),
            source: source.to_owned(),
        })
    }

    fn check(&self, text: &str, choice: Option<usize>) -> ValidationOutcome {
        // 1.2 kohm and 1200 ohm are the same answer.
        if let QuestionKind::Numeric {
            expected,
            tolerance,
            unit,
        } = &self.question.kind
            && let Some((value, typed)) = parse_numeric_input(text)
            && let (Some((scale, base)), Some((own_scale, own_base))) = (si(&typed), si(unit))
            && base == own_base
        {
            let close = (value * scale / own_scale - expected).abs()
                <= tolerance.max(1e-12 * expected.abs());
            return if close {
                ValidationOutcome::Correct
            } else {
                ValidationOutcome::Incorrect
            };
        }
        validate_answer(&self.question, text, choice, None).outcome
    }
}

/// Splits a unit such as `kohm` into its scale and base unit.
fn si(unit: &str) -> Option<(f64, &'static str)> {
    const BASES: [&str; 18] = [
        "ohms", "ohm", "Ω", "Hz", "Pa", "V", "A", "W", "F", "H", "N", "J", "C", "T", "K", "s", "m",
        "g",
    ];
    let unit = unit.trim();
    BASES.iter().find_map(|name| {
        let scale = match unit.strip_suffix(name)? {
            "" => 1.,
            "p" => 1e-12,
            "n" => 1e-9,
            "u" | "µ" | "μ" => 1e-6,
            "m" => 1e-3,
            "k" => 1e3,
            "M" => 1e6,
            "G" => 1e9,
            _ => return None,
        };
        let base = if matches!(*name, "ohms" | "Ω") {
            "ohm"
        } else {
            name
        };
        Some((scale, base))
    })
}

/// Draws the question. Returns its prompt when the student asks the tutor for help.
pub fn show(ui: &mut egui::Ui, index: usize, quiz: &Quiz, allow_ask: bool) -> Option<String> {
    let id = ui.id().with(("note-question", index));
    let shared: Arc<egui::mutex::Mutex<Attempt>> = ui.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<egui::mutex::Mutex<Attempt>>>(id)
            .clone()
    });
    let mut attempt = shared.lock();
    if attempt.source != quiz.source {
        *attempt = Attempt {
            source: quiz.source.clone(),
            ..Default::default()
        };
    }
    let mut ask = false;
    let border = ui.visuals().widgets.noninteractive.bg_stroke;
    egui::Frame::new()
        .inner_margin(14)
        .stroke(border)
        .corner_radius(6)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            crate::theme::tracking(ui, "QUESTION", 10., 1.);
            quiz.prompt
                .show(ui, &mut Default::default(), None, false, false);
            let mut submit = false;
            if let QuestionKind::MultipleChoice { choices, .. } = &quiz.question.kind {
                for (index, choice) in choices.iter().enumerate() {
                    if ui
                        .radio(attempt.choice == Some(index), choice.replace('$', ""))
                        .clicked()
                    {
                        attempt.choice = Some(index);
                        attempt.outcome = None;
                    }
                }
            } else {
                let field = ui.add(
                    crate::widgets::field(&mut attempt.text)
                        .id(id.with("answer"))
                        .hint_text("Your answer")
                        .desired_width(260.),
                );
                if field.changed() {
                    attempt.outcome = None;
                }
                submit = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            }
            ui.horizontal_wrapped(|ui| {
                let ready = attempt.choice.is_some() || !attempt.text.trim().is_empty();
                if (ui.add_enabled(ready, egui::Button::new("Check")).clicked() || submit) && ready
                {
                    attempt.outcome = Some(quiz.check(&attempt.text, attempt.choice));
                }
                if quiz.hint.is_some() && ui.link("Hint").clicked() {
                    attempt.hint = !attempt.hint;
                }
                let label = if attempt.answer {
                    "Hide answer"
                } else {
                    "Show answer"
                };
                if ui.link(label).clicked() {
                    attempt.answer = !attempt.answer;
                }
                if allow_ask {
                    ask = ui
                        .link("Ask the tutor")
                        .on_hover_text("Ask your AI connection for a hint, not the answer")
                        .clicked();
                }
            });
            // A wrong answer never gives the right one away; that is what Show answer is for.
            match attempt.outcome {
                Some(ValidationOutcome::Correct) => {
                    ui.colored_label(
                        crate::theme::stage_color(flowstate_domain::KnowledgeStage::Mastered),
                        "Correct",
                    );
                }
                Some(ValidationOutcome::Partial) => {
                    ui.colored_label(
                        crate::theme::IMPORTANT,
                        "Partly right. Check the unit and what is missing.",
                    );
                }
                Some(ValidationOutcome::Incorrect) => {
                    ui.colored_label(ui.visuals().error_fg_color, "Not yet. Try again.");
                }
                None => {}
            }
            if attempt.hint
                && let Some(hint) = &quiz.hint
            {
                ui.push_id("hint", |ui| {
                    hint.show(ui, &mut Default::default(), None, false, false)
                });
            }
            if attempt.answer {
                ui.label(RichText::new(quiz.question.kind.reference_answer()).strong());
                if let Some(why) = &quiz.why {
                    ui.push_id("why", |ui| {
                        why.show(ui, &mut Default::default(), None, false, false)
                    });
                }
            }
        });
    ask.then(|| quiz.question.prompt.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_are_read_and_checked() {
        let quiz = Quiz::parse(
            "What is 2k parallel 3k?\nanswer: 1200 ohm\ntolerance: 2%\nhint: Product\nover sum",
        )
        .unwrap();
        assert_eq!(quiz.check("1210 ohm", None), ValidationOutcome::Correct);
        assert_eq!(quiz.check("5000 ohm", None), ValidationOutcome::Incorrect);
        assert_eq!(quiz.check("1.2 kohm", None), ValidationOutcome::Correct);
        assert_eq!(quiz.check("1.2 mohm", None), ValidationOutcome::Incorrect);
        assert!(quiz.hint.is_some());
        let choice = Quiz::parse("Pick one\n- [ ] A\n- [x] B").unwrap();
        assert_eq!(choice.check("", Some(1)), ValidationOutcome::Correct);
        assert_eq!(choice.check("", Some(0)), ValidationOutcome::Incorrect);
        for bad in ["", "Only a prompt", "Two\n- [x] A\n- [x] B", "answer: 3"] {
            assert!(Quiz::parse(bad).is_err(), "{bad}");
        }
    }
}
