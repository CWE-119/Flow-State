use crate::app::{App, Page};
use eframe::egui::{self, RichText};
use flowstate_integrations::catalog::{self, Diagram};
use std::sync::mpsc;

struct Entry {
    diagram: Diagram,
    search: String,
}

#[derive(Default)]
pub struct Catalog {
    pub open: bool,
    dialog: Option<mpsc::Receiver<Result<Vec<Entry>, String>>>,
    entries: Vec<Entry>,
    matches: Vec<usize>,
    query: String,
    selected: Option<usize>,
}

impl Catalog {
    fn load(&mut self, ctx: &egui::Context) {
        let (sender, receiver) = mpsc::channel();
        self.dialog = Some(receiver);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = catalog::load()
                .map(|diagrams| {
                    diagrams
                        .into_iter()
                        .map(|diagram| {
                            let search = diagram.search_text();
                            Entry { diagram, search }
                        })
                        .collect()
                })
                .map_err(|error| format!("{error:#}"));
            let _ = sender.send(result);
            ctx.request_repaint();
        });
    }

    fn filter(&mut self) {
        let tokens: Vec<_> = self
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        self.matches = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                tokens
                    .iter()
                    .all(|word| entry.search.contains(word))
                    .then_some(index)
            })
            .collect();
        if self
            .selected
            .is_none_or(|index| !self.matches.contains(&index))
        {
            self.selected = self.matches.first().copied();
        }
    }
}

impl App {
    pub fn poll_catalog(&mut self) {
        let Some(rx) = &self.catalog.dialog else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(entries)) => {
                self.catalog.entries = entries;
                self.catalog.dialog = None;
                self.catalog.filter();
            }
            Ok(Err(error)) => {
                self.catalog.dialog = None;
                self.fail(error);
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.catalog.dialog = None;
                self.fail("Catalog request stopped");
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    /// The public ASCII diagram catalog, open inside the diagrams page.
    pub fn catalog_section(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut use_entry = None;
        crate::theme::card(ui, 14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.strong("ASCII Diagrams catalog");
                if ui
                    .add_enabled(
                        self.catalog.dialog.is_none(),
                        egui::Button::new(if self.catalog.entries.is_empty() {
                            "Load catalog"
                        } else {
                            "Refresh"
                        }),
                    )
                    .clicked()
                {
                    self.catalog.load(&ctx);
                }
                if self.catalog.dialog.is_some() {
                    ui.spinner();
                }
                ui.hyperlink_to("Website", catalog::CATALOG_PAGE);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::icon_button(ui, crate::widgets::Icon::Close, "Close catalog")
                        .clicked()
                    {
                        self.catalog.open = false;
                    }
                });
            });
            if self.catalog.entries.is_empty() {
                ui.label(
                    RichText::new("Downloads the public list when you load it. Nothing is sent.")
                        .small()
                        .weak(),
                );
                return;
            }
            if ui
                .add(
                    crate::widgets::field(&mut self.catalog.query)
                        .hint_text("Search titles, projects, tags or diagram text")
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                self.catalog.filter();
            }
            ui.label(
                RichText::new(format!(
                    "{} of {} diagrams",
                    self.catalog.matches.len(),
                    self.catalog.entries.len()
                ))
                .small()
                .weak(),
            );
            egui::ScrollArea::vertical()
                .id_salt("catalog-rows")
                .max_height(150.)
                .show_rows(ui, 30., self.catalog.matches.len(), |ui, rows| {
                    let width = ui.available_width();
                    for row in rows {
                        let index = self.catalog.matches[row];
                        let name = &self.catalog.entries[index].diagram.name;
                        if crate::widgets::list_row(
                            ui,
                            self.catalog.selected == Some(index),
                            name,
                            width,
                        )
                        .clicked()
                        {
                            self.catalog.selected = Some(index);
                        }
                    }
                });
            if let Some(index) = self.catalog.selected {
                let entry = &self.catalog.entries[index].diagram;
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(self.can_replace_editor(), egui::Button::new("Use as note"))
                        .clicked()
                    {
                        use_entry = Some(index);
                    }
                    if ui.button("Copy diagram").clicked() {
                        ctx.copy_text(entry.ascii.clone());
                    }
                    if entry.url.starts_with("https://") {
                        ui.hyperlink_to("Original source", &entry.url);
                    }
                });
                egui::ScrollArea::both()
                    .id_salt(("catalog-entry", index))
                    .max_height(310.)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&entry.ascii).monospace())
                                .extend()
                                .selectable(true),
                        );
                    });
            }
        });
        if let Some(index) = use_entry {
            let entry = &self.catalog.entries[index].diagram;
            let title = entry.name.chars().take(240).collect::<String>();
            let content = entry.note_markdown();
            self.open_note(0);
            self.editor.title = if title.trim().is_empty() {
                "ASCII diagram".into()
            } else {
                title
            };
            self.editor.content = content;
            self.changed();
            self.reader.editing = false;
            self.page = Page::Notes;
            self.catalog.open = false;
        }
    }
}
