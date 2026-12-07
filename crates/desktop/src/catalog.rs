use crate::app::{App, Page};
use eframe::egui::{self, RichText};
use focusflow_integrations::catalog::{self, Diagram};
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
    pub fn ascii_catalog_window(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.catalog.dialog {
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
        if !self.catalog.open {
            return;
        }
        let mut open = true;
        let mut use_entry = None;
        egui::Window::new("ASCII Diagrams catalog")
            .open(&mut open)
            .default_width(760.)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to("ASCII Diagrams", catalog::CATALOG_PAGE);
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
                        self.catalog.load(ctx);
                    }
                    if self.catalog.dialog.is_some() {
                        ui.spinner();
                    }
                });
                if self.catalog.entries.is_empty() {
                    return;
                }
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.catalog.query)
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
                egui::ScrollArea::vertical().max_height(150.).show_rows(
                    ui,
                    29.,
                    self.catalog.matches.len(),
                    |ui, rows| {
                        for index in rows {
                            let index = self.catalog.matches[index];
                            let entry = &self.catalog.entries[index].diagram;
                            if ui
                                .add(
                                    egui::Button::new(&entry.name)
                                        .frame(false)
                                        .selected(self.catalog.selected == Some(index))
                                        .truncate()
                                        .min_size(egui::vec2(ui.available_width(), 29.)),
                                )
                                .clicked()
                            {
                                self.catalog.selected = Some(index);
                            }
                        }
                    },
                );
                if let Some(index) = self.catalog.selected {
                    let entry = &self.catalog.entries[index].diagram;
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if entry.url.starts_with("https://") {
                            ui.hyperlink_to("Original source", &entry.url);
                        }
                        if ui.button("Copy diagram").clicked() {
                            ctx.copy_text(entry.ascii.clone());
                        }
                        if ui
                            .add_enabled(
                                self.can_replace_editor(),
                                egui::Button::new("Use as note"),
                            )
                            .clicked()
                        {
                            use_entry = Some(index);
                        }
                    });
                    egui::ScrollArea::both()
                        .id_salt(index)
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
        self.catalog.open = open;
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
