//! Practice exams built from weak spots, and study numbers built from your own cards and
//! focus sessions rather than a form.

use crate::{app::App, theme};
use eframe::egui::{self, RichText};
use focusflow_application::Command;
use focusflow_domain::{Card, Grade};
use std::collections::{HashMap, HashSet};

const QUESTIONS: usize = 10;

#[derive(Default)]
pub struct Exam {
    /// Card ids in exam order; empty when no exam is running.
    questions: Vec<String>,
    revealed: HashSet<String>,
    /// true for "got it", false for "missed it".
    marks: HashMap<String, bool>,
    /// The last finished exam: score, out of, and topics to review.
    summary: Option<(usize, usize, Vec<String>)>,
}

/// How well a card is known, from 0 (new or keeps lapsing) to 1 (solid).
pub fn mastery(card: &Card) -> f64 {
    let ease = ((card.ease - 1.3) / 1.2).clamp(0., 1.);
    let practice = (card.repetitions as f64 / 4.).clamp(0., 1.);
    practice * (0.4 + 0.6 * ease)
}

/// The `count` weakest cards, with a little shuffle so exams vary between attempts.
pub fn weakest<'a>(cards: &[&'a Card], count: usize, seed: u64) -> Vec<&'a Card> {
    let jitter = |id: &str| {
        let hash = id.bytes().fold(seed ^ 0x9e37_79b9_7f4a_7c15, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        });
        (hash % 1000) as f64 / 1000. * 0.25
    };
    let mut ranked: Vec<(f64, &Card)> = cards
        .iter()
        .map(|card| (1. - mastery(card) + jitter(&card.id), *card))
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    ranked
        .into_iter()
        .take(count)
        .map(|(_, card)| card)
        .collect()
}

impl App {
    fn topic(&self, card: &Card) -> String {
        card.note_id
            .and_then(|id| self.workspace.notes.iter().find(|note| note.id == id))
            .map_or_else(|| "Unlinked cards".to_owned(), |note| note.title.clone())
    }

    /// Study numbers and the practice exam, under the recall card on the Study page.
    pub fn practice(&mut self, ui: &mut egui::Ui, cards: Vec<Card>) {
        ui.add_space(28.);
        theme::tracking(ui, "YOUR STUDY, IN NUMBERS", 11., 1.1);
        ui.add_space(6.);
        let mut topics: HashMap<String, (f64, usize)> = HashMap::new();
        for card in &cards {
            let entry = topics.entry(self.topic(card)).or_default();
            entry.0 += mastery(card);
            entry.1 += 1;
        }
        let solid = cards.iter().filter(|card| mastery(card) >= 0.75).count();
        let hours = self.workspace.focus_minutes as f64 / 60.;
        ui.horizontal_wrapped(|ui| {
            for (value, label) in [
                (format!("{hours:.1} h"), "focused"),
                (self.workspace.sessions.to_string(), "focus sessions"),
                (format!("{solid} / {}", cards.len()), "cards solid"),
                (topics.len().to_string(), "topics"),
            ] {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(8)
                    .show(ui, |ui| {
                        ui.set_min_width(110.);
                        ui.label(theme::display(&value, 22.));
                        ui.label(RichText::new(label).small().weak());
                    });
            }
        });
        let mut ranked: Vec<(String, f64, usize)> = topics
            .into_iter()
            .map(|(topic, (total, count))| (topic, total / count as f64, count))
            .collect();
        ranked.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        if !ranked.is_empty() {
            ui.add_space(10.);
            ui.label(RichText::new("Mastery by topic, weakest first").strong());
            for (topic, score, count) in ranked.iter().take(8) {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(220., 22.),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_width(220.);
                            ui.add(egui::Label::new(format!("{topic}  ({count})")).truncate());
                        },
                    );
                    let color = if *score < 0.4 {
                        ui.visuals().error_fg_color
                    } else if *score < 0.75 {
                        theme::IMPORTANT
                    } else {
                        egui::Color32::from_rgb(70, 150, 90)
                    };
                    let width = (ui.available_width() - 60.).clamp(80., 320.);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(width, 8.), egui::Sense::hover());
                    let track =
                        theme::surface(ui.visuals().panel_fill, ui.visuals().text_color(), 0.08);
                    ui.painter().rect_filled(rect, 4., track);
                    let filled = egui::Rect::from_min_size(
                        rect.min,
                        egui::vec2((rect.width() * *score as f32).max(8.), rect.height()),
                    );
                    ui.painter().rect_filled(filled, 4., color);
                    ui.label(RichText::new(format!("{:.0}%", score * 100.)).small());
                });
            }
        }

        ui.add_space(24.);
        theme::tracking(ui, "PRACTICE EXAM", 11., 1.1);
        ui.label(
            RichText::new("Questions from your weakest cards. Mark yourself honestly: the ones you miss come back sooner.")
                .small()
                .weak(),
        );
        ui.add_space(6.);
        if self.exam.questions.is_empty() {
            if let Some((score, total, review)) = &self.exam.summary {
                ui.label(theme::display(format!("You scored {score} / {total}"), 20.));
                if !review.is_empty() {
                    ui.label(format!("Review next: {}", review.join(", ")));
                }
                ui.add_space(6.);
            }
            let count = QUESTIONS.min(cards.len());
            if ui
                .add_enabled(
                    count > 0,
                    egui::Button::new(format!("Start a {count}-question exam")),
                )
                .on_disabled_hover_text("Create recall cards first")
                .clicked()
            {
                let seed = chrono::Utc::now().timestamp() as u64;
                let refs: Vec<&Card> = cards.iter().collect();
                self.exam = Exam {
                    questions: weakest(&refs, count, seed)
                        .into_iter()
                        .map(|card| card.id.clone())
                        .collect(),
                    ..Default::default()
                };
            }
            return;
        }
        let by_id: HashMap<&str, &Card> =
            cards.iter().map(|card| (card.id.as_str(), card)).collect();
        let questions = self.exam.questions.clone();
        for (number, id) in questions.iter().enumerate() {
            let Some(card) = by_id.get(id.as_str()) else {
                continue;
            };
            egui::Frame::group(ui.style())
                .inner_margin(14.)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{}.", number + 1)).strong());
                        ui.label(RichText::new(&card.question).strong());
                    });
                    ui.label(RichText::new(self.topic(card)).small().weak());
                    if self.exam.revealed.contains(id) {
                        crate::notes::markdown(ui, &card.answer);
                        ui.horizontal(|ui| {
                            let mark = self.exam.marks.get(id).copied();
                            if ui.selectable_label(mark == Some(true), "Got it").clicked() {
                                self.exam.marks.insert(id.clone(), true);
                            }
                            if ui
                                .selectable_label(mark == Some(false), "Missed it")
                                .clicked()
                            {
                                self.exam.marks.insert(id.clone(), false);
                            }
                        });
                    } else if ui.button("Show answer").clicked() {
                        self.exam.revealed.insert(id.clone());
                    }
                });
            ui.add_space(6.);
        }
        let marked = self.exam.marks.len();
        let score = self.exam.marks.values().filter(|got| **got).count();
        ui.horizontal(|ui| {
            ui.label(format!("{score} right of {marked} marked"));
            if ui.button("Finish exam").clicked() {
                let mut review = Vec::new();
                for (id, got) in &self.exam.marks {
                    if !got && let Some(card) = by_id.get(id.as_str()) {
                        self.send(Command::ReviewCard {
                            id: card.id.clone(),
                            revision: card.revision,
                            grade: Grade::Again,
                        });
                        let topic = self.topic(card);
                        if !review.contains(&topic) {
                            review.push(topic);
                        }
                    }
                }
                self.exam = Exam {
                    summary: Some((score, marked.max(1), review)),
                    ..Default::default()
                };
            }
            if ui.button("Cancel").clicked() {
                self.exam = Exam::default();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, ease: f64, repetitions: i64) -> Card {
        Card {
            id: id.into(),
            ease,
            repetitions,
            ..Default::default()
        }
    }

    #[test]
    fn exams_draw_the_weakest_cards_first() {
        assert_eq!(mastery(&card("new", 2.5, 0)), 0.);
        assert!(mastery(&card("solid", 2.5, 6)) > 0.99);
        let cards = [
            card("solid", 2.6, 8),
            card("lapsing", 1.3, 1),
            card("new", 2.5, 0),
            card("ok", 2.2, 3),
        ];
        let refs: Vec<&Card> = cards.iter().collect();
        let picked: Vec<&str> = weakest(&refs, 2, 7).iter().map(|c| c.id.as_str()).collect();
        assert!(picked.contains(&"new") && picked.contains(&"lapsing"));
    }
}
