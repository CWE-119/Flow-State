use crate::{app::App, widgets};
use eframe::egui::{self, Align, Layout, RichText};
use flowstate_application::{Command, Form, FormKind};
use flowstate_domain::GlossaryTerm;
use regex::{Regex, RegexBuilder};
use std::{collections::HashMap, ops::Range, sync::Arc};

#[derive(Default)]
pub struct GlossaryIndex {
    pattern: Option<Regex>,
    definitions: HashMap<String, Arc<str>>,
}

impl GlossaryIndex {
    fn new(entries: &[GlossaryTerm]) -> Self {
        let mut definitions = HashMap::new();
        let mut terms: Vec<_> = entries
            .iter()
            .filter(|term| !term.term.is_empty() && !term.description.is_empty())
            .take(1000)
            .collect();
        terms.sort_by_key(|term| std::cmp::Reverse(term.term.len()));
        let mut escaped = Vec::new();
        for term in terms {
            definitions.insert(
                term.term.to_lowercase(),
                Arc::from(term.description.as_str()),
            );
            escaped.push(regex::escape(&term.term));
        }
        let pattern = if escaped.is_empty() {
            None
        } else {
            RegexBuilder::new(&escaped.join("|"))
                .case_insensitive(true)
                .build()
                .ok()
        };
        Self {
            pattern,
            definitions,
        }
    }

    pub fn matches<'a>(
        &'a self,
        text: &'a str,
    ) -> impl Iterator<Item = (Range<usize>, Arc<str>)> + 'a {
        self.pattern
            .iter()
            .flat_map(move |pattern| pattern.find_iter(text))
            .filter_map(move |hit| {
                let word = |ch: char| ch.is_alphanumeric() || ch == '_';
                let before = text[..hit.start()].chars().next_back();
                let after = text[hit.end()..].chars().next();
                if before.is_some_and(word) || after.is_some_and(word) {
                    return None;
                }
                let definition = self.definitions.get(&hit.as_str().to_lowercase())?;
                Some((hit.range(), definition.clone()))
            })
    }
}

#[derive(Default)]
pub struct GlossaryUi {
    pub draft: GlossaryTerm,
    pub index: GlossaryIndex,
    query: String,
    pub(crate) remove: Option<String>,
}

impl GlossaryUi {
    pub fn reindex(&mut self, terms: &[GlossaryTerm]) {
        self.index = GlossaryIndex::new(terms);
    }
}

impl App {
    pub fn glossary_page(&mut self, ui: &mut egui::Ui) {
        ui.heading("Glossary");
        ui.label(
            RichText::new("Terms you define here show their meaning wherever a note uses them.")
                .weak(),
        );
        ui.add_space(10.);
        if ui.available_width() < 760. {
            egui::ScrollArea::vertical()
                .id_salt("glossary-page")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.glossary_form(ui);
                    ui.add_space(12.);
                    self.glossary_terms(ui, 460.);
                });
            return;
        }
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            let side = (ui.available_width() * 0.4).clamp(300., 420.);
            let list = (ui.available_width() - side - 24.).min(720.);
            let column = Layout::top_down(Align::Min);
            ui.allocate_ui_with_layout(egui::vec2(list, height), column, |ui| {
                ui.set_width(list);
                self.glossary_terms(ui, height - 48.);
            });
            ui.add_space(16.);
            ui.allocate_ui_with_layout(egui::vec2(side, height), column, |ui| {
                ui.set_width(side);
                self.glossary_form(ui);
            });
        });
    }

    fn glossary_terms(&mut self, ui: &mut egui::Ui, height: f32) {
        ui.add(
            widgets::field(&mut self.glossary.query)
                .hint_text("Find a term")
                .desired_width(ui.available_width() - 18.),
        );
        ui.add_space(4.);
        let query = self.glossary.query.trim().to_lowercase();
        let mut selected = None;
        let mut card = None;
        let mut remove = None;
        egui::ScrollArea::vertical()
            .id_salt("glossary-terms")
            .max_height(height.max(120.))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut shown = 0;
                for term in self.workspace.glossary.iter().filter(|term| {
                    term.term.to_lowercase().contains(&query)
                        || term.description.to_lowercase().contains(&query)
                }) {
                    shown += 1;
                    ui.push_id(&term.id, |ui| {
                        ui.horizontal(|ui| {
                            if ui.link(RichText::new(&term.term).strong()).clicked() {
                                selected = Some(term.clone());
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                widgets::more_menu(ui, "Term actions", |ui| {
                                    if ui.button("Create recall card").clicked() {
                                        card = Some(term.id.clone());
                                        ui.close();
                                    }
                                    if ui.button("Remove…").clicked() {
                                        remove = Some(term.id.clone());
                                        ui.close();
                                    }
                                });
                            });
                        });
                        ui.label(RichText::new(&term.description).weak());
                        ui.separator();
                    });
                }
                if shown == 0 {
                    ui.label(
                        RichText::new(if query.is_empty() {
                            "No terms yet. Add the first one."
                        } else {
                            "No matching terms"
                        })
                        .weak(),
                    );
                }
            });
        if let Some(term) = selected {
            self.glossary.draft = term;
        }
        if remove.is_some() {
            self.glossary.remove = remove;
        }
        if let Some(id) = card {
            self.send(Command::CreateGlossaryCard(id));
        }
    }

    fn glossary_form(&mut self, ui: &mut egui::Ui) {
        let mut submit = false;
        let editing = !self.glossary.draft.id.is_empty();
        crate::theme::card(ui, 16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong(if editing { "Edit term" } else { "New term" });
            ui.add(
                widgets::field(&mut self.glossary.draft.term)
                    .hint_text("Term")
                    .desired_width(f32::INFINITY),
            );
            ui.add(
                egui::TextEdit::multiline(&mut self.glossary.draft.description)
                    .hint_text("Definition")
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                submit = ui
                    .add_enabled(
                        !self.pending_forms.contains(&FormKind::Glossary),
                        egui::Button::new(if editing { "Save term" } else { "Add term" }),
                    )
                    .clicked();
                if editing && ui.button("New term").clicked() {
                    self.glossary.draft = GlossaryTerm::default();
                }
            });
        });
        if submit {
            self.submit_form(Form::Glossary(self.glossary.draft.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn definitions_match_words_and_choose_longer_phrases() {
        let terms = ["cell", "cell membrane", "C++"].map(|term| GlossaryTerm {
            term: term.into(),
            description: format!("Definition of {term}"),
            ..Default::default()
        });
        let index = GlossaryIndex::new(&terms);
        let text = "CELL MEMBRANE, cellist, cell, C++.";
        assert_eq!(
            index
                .matches(text)
                .map(|(range, _)| &text[range])
                .collect::<Vec<_>>(),
            ["CELL MEMBRANE", "cell", "C++"],
        );
    }
}
