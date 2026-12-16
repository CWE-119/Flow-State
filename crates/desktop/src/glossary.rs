use crate::app::App;
use eframe::egui::{self, RichText};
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
    pub open: bool,
    pub draft: GlossaryTerm,
    pub index: GlossaryIndex,
    query: String,
    remove: Option<String>,
}

impl GlossaryUi {
    pub fn reindex(&mut self, terms: &[GlossaryTerm]) {
        self.index = GlossaryIndex::new(terms);
    }
}

impl App {
    pub fn glossary_window(&mut self, ctx: &egui::Context) {
        if !self.glossary.open {
            return;
        }
        let mut open = true;
        let mut selected = None;
        let mut submit = false;
        let mut create_card = None;
        egui::Window::new("Glossary")
            .open(&mut open)
            .default_width(490.)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.add(
                    crate::widgets::field(&mut self.glossary.query)
                        .hint_text("Find a term")
                        .desired_width(f32::INFINITY),
                );
                let query = self.glossary.query.trim().to_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(224.)
                    .show(ui, |ui| {
                        for term in self
                            .workspace
                            .glossary
                            .iter()
                            .filter(|term| term.term.to_lowercase().contains(&query))
                        {
                            ui.push_id(&term.id, |ui| {
                                ui.horizontal(|ui| {
                                    if ui.link(&term.term).clicked() {
                                        selected = Some(term.clone());
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            crate::widgets::more_menu(ui, "Term actions", |ui| {
                                                if ui.button("Create recall card").clicked() {
                                                    create_card = Some(term.id.clone());
                                                    ui.close();
                                                }
                                                if ui.button("Remove…").clicked() {
                                                    self.glossary.remove = Some(term.id.clone());
                                                    ui.close();
                                                }
                                            });
                                        },
                                    );
                                });
                                ui.label(RichText::new(&term.description).small().weak());
                            });
                        }
                    });
                ui.separator();
                if let Some(term) = selected.take() {
                    self.glossary.draft = term;
                }
                ui.add(
                    crate::widgets::field(&mut self.glossary.draft.term)
                        .hint_text("Term")
                        .desired_width(f32::INFINITY),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut self.glossary.draft.description)
                        .hint_text("Definition")
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal_wrapped(|ui| {
                    let label = if self.glossary.draft.id.is_empty() {
                        "Add term"
                    } else {
                        "Save term"
                    };
                    submit = ui
                        .add_enabled(
                            !self.pending_forms.contains(&FormKind::Glossary),
                            egui::Button::new(label),
                        )
                        .clicked();
                    if !self.glossary.draft.id.is_empty() && ui.button("New term").clicked() {
                        self.glossary.draft = GlossaryTerm::default();
                    }
                });
                if let Some(id) = self.glossary.remove.clone() {
                    ui.separator();
                    ui.label("Remove this term from the glossary?");
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.glossary.remove = None;
                        }
                        if ui.button("Remove term").clicked() {
                            if self.glossary.draft.id == id {
                                self.glossary.draft = GlossaryTerm::default();
                            }
                            self.glossary.remove = None;
                            self.send(Command::RemoveGlossaryTerm(id));
                        }
                    });
                }
            });
        self.glossary.open = open;
        if submit {
            self.submit_form(Form::Glossary(self.glossary.draft.clone()));
        }
        if let Some(id) = create_card {
            self.send(Command::CreateGlossaryCard(id));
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
