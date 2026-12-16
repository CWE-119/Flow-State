use crate::{app::App, theme};
use eframe::egui::{self, RichText};
use flowstate_application::{Command, Form, FormKind};
use flowstate_domain::{
    citations::{self, BibliographyFormat, Source},
    study::{Reading, StudyItem},
};
use std::sync::mpsc;

enum SourceAction {
    Edit(Reading),
    TakeNotes(Reading),
    Remove(String, String),
    CopyBibTeX(Reading),
}

#[derive(Default)]
pub struct CitationLookup {
    workspace: Option<String>,
    input: String,
    pending: Option<mpsc::Receiver<Result<Source, String>>>,
    result: Option<Result<Source, String>>,
    submitted: Option<Reading>,
}

impl CitationLookup {
    pub fn saved(&mut self, reading: &Reading) {
        if self.submitted.as_ref() == Some(reading) {
            *self = Self::default();
        }
    }
}

impl App {
    pub fn study_readings(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Reading & sources");
            self.bibliography_menu(ui);
        });
        let editing = !self.learning.reading.id.is_empty();
        egui::CollapsingHeader::new(if editing {
            "Edit reading"
        } else {
            "Add reading"
        })
        .id_salt("reading-form")
        .open(editing.then_some(true))
        .show(ui, |ui| {
            ui.add(
                crate::widgets::field(&mut self.learning.reading.title)
                    .hint_text("Reading title")
                    .desired_width(360.),
            );
            ui.add(
                crate::widgets::field(&mut self.learning.reading.url)
                    .hint_text("Source URL or DOI")
                    .desired_width(360.),
            );
            ui.horizontal(|ui| {
                let ready = !self.pending_forms.contains(&FormKind::Reading)
                    && (editing || !self.learning.selected.is_empty());
                if ui
                    .add_enabled(
                        ready,
                        egui::Button::new(if editing {
                            "Save reading"
                        } else {
                            "Add reading"
                        }),
                    )
                    .clicked()
                {
                    let mut reading = self.learning.reading.clone();
                    if !editing {
                        reading.workspace_id.clone_from(&self.learning.selected);
                    }
                    self.submit_form(Form::Reading(reading));
                }
                if editing && ui.button("Cancel edit").clicked() {
                    self.learning.reading = Reading::default();
                }
            });
        });
        ui.add(
            crate::widgets::field(&mut self.learning.source_query)
                .hint_text("Find sources by title, author, or DOI")
                .desired_width(360.),
        );
        ui.separator();

        let query = self.learning.source_query.trim().to_lowercase();
        let can_take_notes = self.can_replace_editor();
        let mut found = false;
        let mut action = None;
        for reading in self.workspace.readings.iter().filter(|reading| {
            (self.learning.selected.is_empty() || reading.workspace_id == self.learning.selected)
                && matches_query(reading, &query)
        }) {
            found = true;
            ui.push_id(&reading.id, |ui| {
                theme::card(ui, 10).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        let mut completed = reading.completed;
                        if ui.checkbox(&mut completed, &reading.title).changed() {
                            self.send(Command::SetReadingCompleted {
                                id: reading.id.clone(),
                                completed,
                            });
                        }
                        if let Some(url) = citations::http_url(&reading.url) {
                            ui.hyperlink_to("Open source", url.as_str());
                        }
                        if ui
                            .add_enabled(can_take_notes, egui::Button::new("Take notes"))
                            .clicked()
                        {
                            action = Some(SourceAction::TakeNotes(reading.clone()));
                        }
                        crate::widgets::more_menu(ui, "Source actions", |ui| {
                            if let Some(citation) = &reading.citation {
                                if ui.button("Copy citation").clicked() {
                                    ui.ctx().copy_text(citation.reference(&reading.title));
                                    ui.close();
                                }
                                if ui.button("Copy citation key").clicked() {
                                    ui.ctx().copy_text(citation.key.clone());
                                    ui.close();
                                }
                                if ui.button("Copy BibTeX").clicked() {
                                    action = Some(SourceAction::CopyBibTeX(reading.clone()));
                                    ui.close();
                                }
                            }
                            if ui.button("Edit").clicked() {
                                action = Some(SourceAction::Edit(reading.clone()));
                                ui.close();
                            }
                            if ui.button("Remove reading…").clicked() {
                                action = Some(SourceAction::Remove(
                                    reading.id.clone(),
                                    reading.title.clone(),
                                ));
                                ui.close();
                            }
                        });
                    });
                    if let Some(citation) = &reading.citation {
                        let brief = citation.short_author_list();
                        let year = citation
                            .year
                            .map(|year| year.to_string())
                            .unwrap_or_default();
                        let name = [&brief, &year, &citation.venue]
                            .into_iter()
                            .filter(|item| !item.is_empty())
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .join(" · ");
                        if !name.is_empty() {
                            ui.label(RichText::new(name).small().weak());
                        }
                    }
                });
            });
        }
        if !found {
            ui.label(if query.is_empty() {
                "No readings in this view"
            } else {
                "No matching sources"
            });
        }
        match action {
            Some(SourceAction::Edit(reading)) => self.learning.reading = reading,
            Some(SourceAction::TakeNotes(reading)) => {
                self.open_note(0);
                self.editor.title = reading.title.chars().take(240).collect();
                self.editor.content = reading_note(&reading);
                self.changed();
            }
            Some(SourceAction::Remove(id, name)) => {
                self.learning.remove = Some((StudyItem::Reading(id), name))
            }
            Some(SourceAction::CopyBibTeX(reading)) => {
                if let Some(citation) = reading.citation {
                    match citations::bibtex_entry(&reading.title, &reading.url, &citation) {
                        Ok(text) => ui.ctx().copy_text(text),
                        Err(error) => self.fail(error.to_string()),
                    }
                }
            }
            None => {}
        }
    }

    fn bibliography_menu(&mut self, ui: &mut egui::Ui) {
        if self.learning.selected.is_empty() {
            ui.add_enabled(false, egui::Button::new("Bibliography"))
                .on_disabled_hover_text("Select a study workspace to import or export citations");
            return;
        }
        ui.menu_button("Bibliography", |ui| {
            if ui.button("Look up DOI…").clicked() {
                if self.learning.citation_lookup.workspace.is_none() {
                    self.learning.citation_lookup.workspace = Some(self.learning.selected.clone());
                }
                ui.close();
            }
            if ui.button("Import BibTeX or RIS…").clicked() {
                ui.close();
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Bibliography", &["bib", "bibtex", "ris"])
                    .pick_file()
                {
                    let extension = path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    let format = match extension.as_str() {
                        "bib" | "bibtex" => BibliographyFormat::BibTeX,
                        "ris" => BibliographyFormat::Ris,
                        _ => {
                            self.fail("Choose a BibTeX (.bib) or RIS (.ris) file");
                            return;
                        }
                    };
                    self.send(Command::ImportBibliography {
                        workspace: self.learning.selected.clone(),
                        path,
                        format,
                    });
                }
            }
            for (label, extension, format) in [
                ("Export BibTeX…", "bib", BibliographyFormat::BibTeX),
                ("Export RIS…", "ris", BibliographyFormat::Ris),
            ] {
                if ui.button(label).clicked() {
                    ui.close();
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(format!("sources.{extension}"))
                        .add_filter("Bibliography", &[extension])
                        .save_file()
                    {
                        self.send(Command::ExportBibliography {
                            workspace: self.learning.selected.clone(),
                            path,
                            format,
                        });
                    }
                }
            }
        });
    }

    pub fn citation_lookup_window(&mut self, ctx: &egui::Context) {
        let lookup = &mut self.learning.citation_lookup;
        let Some(workspace) = lookup.workspace.as_ref() else {
            return;
        };
        let project = self
            .workspace
            .projects
            .iter()
            .find(|project| &project.id == workspace);
        if let Some(receiver) = &lookup.pending {
            match receiver.try_recv() {
                Ok(result) => {
                    lookup.result = Some(result);
                    lookup.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    lookup.result = Some(Err("DOI lookup stopped".into()));
                    lookup.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let mut open = true;
        let mut submitted = None;
        let form_pending = self.pending_forms.contains(&FormKind::Reading);
        egui::Window::new("Look up DOI")
            .open(&mut open)
            .default_width(475.)
            .show(ctx, |ui| {
                if let Some(project) = project {
                    ui.label(format!("Add to {}", project.name));
                }
                ui.horizontal_wrapped(|ui| {
                    let response = ui.add_enabled(
                        lookup.pending.is_none() && !form_pending,
                        crate::widgets::field(&mut lookup.input)
                            .hint_text("DOI or doi.org link")
                            .desired_width(275.),
                    );
                    if response.changed() {
                        lookup.result = None;
                    }
                    let can_search = lookup.pending.is_none()
                        && !form_pending
                        && !lookup.input.trim().is_empty();
                    if ui
                        .add_enabled(can_search, egui::Button::new("Look up in Crossref"))
                        .clicked()
                        || (can_search
                            && response.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                    {
                        let (send, receive) = mpsc::channel();
                        let value = lookup.input.clone();
                        let wake = ctx.clone();
                        lookup.result = None;
                        lookup.pending = Some(receive);
                        std::thread::spawn(move || {
                            let result = flowstate_integrations::crossref::lookup(&value)
                                .map_err(|error| format!("{error:#}"));
                            let _ = send.send(result);
                            wake.request_repaint();
                        });
                    }
                });
                if lookup.pending.is_some() {
                    ui.spinner();
                }
                match &lookup.result {
                    Some(Ok(source)) => {
                        ui.separator();
                        ui.label(source.citation.reference(&source.title));
                        if ui
                            .add_enabled(
                                project.is_some() && !form_pending,
                                egui::Button::new("Add reading"),
                            )
                            .clicked()
                        {
                            submitted = Some(Reading {
                                workspace_id: workspace.clone(),
                                title: source.title.clone(),
                                url: source.url.clone(),
                                citation: Some(Box::new(source.citation.clone())),
                                ..Default::default()
                            });
                        }
                    }
                    Some(Err(error)) => {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                    None => {}
                }
            });
        if !open {
            *lookup = CitationLookup::default();
        } else if let Some(reading) = submitted {
            lookup.submitted = Some(reading.clone());
            self.submit_form(Form::Reading(reading));
        }
    }
}

fn matches_query(reading: &Reading, query: &str) -> bool {
    query.is_empty()
        || reading.title.to_lowercase().contains(query)
        || reading.url.to_lowercase().contains(query)
        || reading.citation.as_ref().is_some_and(|citation| {
            [&citation.key, &citation.doi, &citation.venue]
                .into_iter()
                .chain(&citation.authors)
                .any(|value| value.to_lowercase().contains(query))
        })
}

fn reading_note(reading: &Reading) -> String {
    let mut note = String::new();
    if let Some(citation) = &reading.citation {
        for ch in citation.reference(&reading.title).chars() {
            if matches!(
                ch,
                '\\' | '`' | '*' | '_' | '<' | '>' | '[' | ']' | '$' | '~'
            ) {
                note.push('\\');
            }
            note.push(ch);
        }
        note.push_str("\n\n");
    }
    if let Some(url) = citations::http_url(&reading.url) {
        note.push_str(&format!(
            "[Open source](<{}>)\n\n",
            url.as_str().replace('<', "%3C").replace('>', "%3E")
        ));
    }
    note.push_str(
        "## Key ideas\n\n## Evidence and page references\n\n## Questions\n\n## My synthesis\n",
    );
    note
}
