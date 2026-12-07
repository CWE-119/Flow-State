use crate::app::{App, Page};
use eframe::egui::{self, RichText};
use focusflow_ai::{Cancellation, Event, Protocol, Provider, Request};
use focusflow_application::Command;
use std::{sync::mpsc, thread};
#[derive(PartialEq)]
pub enum Scope {
    None,
    Selection,
    Note,
}
pub struct Assistant {
    pub open: bool,
    pub providers: Vec<Provider>,
    pub selected: usize,
    pub editing: Provider,
    pub session_key: String,
    pub prompt: String,
    pub selection: String,
    pub scope: Scope,
    pub output: String,
    pub running: bool,
    pub error: String,
    pub usage: String,
    pub cancel: Cancellation,
    pub rx: Option<mpsc::Receiver<Message>>,
}
pub enum Message {
    Event(Event),
    Finished(Result<(), String>),
}
impl Default for Assistant {
    fn default() -> Self {
        Self {
            open: false,
            providers: vec![],
            selected: 0,
            editing: Provider::default(),
            session_key: String::new(),
            prompt: String::new(),
            selection: String::new(),
            scope: Scope::Selection,
            output: String::new(),
            running: false,
            error: String::new(),
            usage: String::new(),
            cancel: Cancellation::default(),
            rx: None,
        }
    }
}
impl Assistant {
    pub fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(message) = rx.try_recv() {
                match message {
                    Message::Event(Event::Text(t)) => self.output.push_str(&t),
                    Message::Event(Event::Usage(u)) => self.usage = u.to_string(),
                    Message::Event(Event::Done) => {}
                    Message::Finished(result) => {
                        self.running = false;
                        if let Err(e) = result {
                            self.error = e;
                        }
                    }
                }
            }
        }
    }
}
impl Drop for Assistant {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
impl App {
    pub fn assistant_panel(&mut self, ctx: &egui::Context) {
        let width = ctx.content_rect().width();
        if width < 1180. {
            let mut open = self.assistant.open;
            egui::Window::new("Assistant")
                .open(&mut open)
                .default_width(340.)
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14., 56.))
                .show(ctx, |ui| self.assistant_contents(ui));
            self.assistant.open &= open;
        } else {
            let fill = crate::theme::surface(
                ctx.style().visuals.panel_fill,
                ctx.style().visuals.text_color(),
                0.028,
            );
            egui::SidePanel::right("assistant")
                .default_width(345.)
                .width_range(290. ..=(width * 0.32).clamp(325., 480.))
                .frame(egui::Frame::new().inner_margin(14).fill(fill))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Assistant");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::widgets::icon_button(
                                ui,
                                crate::widgets::Icon::Close,
                                "Close assistant",
                            )
                            .clicked()
                            {
                                self.assistant.open = false;
                            }
                        });
                    });
                    self.assistant_contents(ui);
                });
        }
    }
    fn assistant_contents(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.label(
            RichText::new("You choose what leaves your workspace.")
                .small()
                .color(ui.visuals().weak_text_color()),
        );
        ui.separator();
        if self.assistant.providers.is_empty() {
            ui.label("Add a local or hosted AI connection in Settings.");
            if ui.button("Configure connection").clicked() {
                self.settings_section = crate::views::SettingsSection::Ai;
                self.page = Page::Settings;
            }
            return;
        }
        self.assistant.selected = self
            .assistant
            .selected
            .min(self.assistant.providers.len() - 1);
        egui::ComboBox::from_id_salt("active_provider")
            .selected_text(&self.assistant.providers[self.assistant.selected].name)
            .show_ui(ui, |ui| {
                for (i, p) in self.assistant.providers.iter().enumerate() {
                    if ui
                        .selectable_value(&mut self.assistant.selected, i, &p.name)
                        .changed()
                    {
                        self.assistant.session_key.clear();
                    }
                }
            });
        ui.horizontal_wrapped(|ui| {
            ui.label("Context");
            ui.selectable_value(&mut self.assistant.scope, Scope::None, "None");
            ui.selectable_value(&mut self.assistant.scope, Scope::Selection, "Selection");
            ui.selectable_value(&mut self.assistant.scope, Scope::Note, "Note");
        });
        let context = match self.assistant.scope {
            Scope::None => String::new(),
            Scope::Selection => self.assistant.selection.clone(),
            Scope::Note => {
                if self.has_editor {
                    format!(
                        "[Note {}: {}]\n{}",
                        self.editor.id, self.editor.title, self.editor.content
                    )
                } else {
                    String::new()
                }
            }
        };
        ui.collapsing(format!("Preview context · {} bytes", context.len()), |ui| {
            egui::ScrollArea::vertical()
                .max_height(150.)
                .show(ui, |ui| {
                    ui.label(&context);
                });
        });
        ui.horizontal_wrapped(|ui|{for (label,prompt) in [("Explain","Explain the selected material clearly."),("Summarize","Summarize the material, citing note IDs where present."),("Recall cards","Create question and answer pairs to help me recall this material."),("Diagram","Create a clear ASCII diagram of this material. Preserve alignment and output plain text."),("Improve","Suggest a clearer version of the selected writing.")]{if ui.small_button(label).clicked(){self.assistant.prompt=prompt.into();}}});
        ui.add(
            egui::TextEdit::multiline(&mut self.assistant.prompt)
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .hint_text("How can I help?"),
        );
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.assistant.running,
                    egui::Button::new("Send to provider"),
                )
                .clicked()
            {
                let provider = self.assistant.providers[self.assistant.selected].clone();
                let key = self.assistant.session_key.clone();
                let request = Request {
                    prompt: self.assistant.prompt.clone(),
                    context: context.clone(),
                    max_tokens: 4096,
                };
                self.assistant.output.clear();
                self.assistant.error.clear();
                self.assistant.usage.clear();
                self.assistant.running = true;
                self.assistant.cancel = Cancellation::default();
                let cancel = self.assistant.cancel.clone();
                let (tx, rx) = mpsc::channel();
                self.assistant.rx = Some(rx);
                let wake = ctx.clone();
                thread::spawn(move || {
                    let result =
                        focusflow_ai::generate(&provider, &request, &key, &cancel, |event| {
                            let _ = tx.send(Message::Event(event));
                            wake.request_repaint();
                        });
                    let _ = tx.send(Message::Finished(result.map_err(|e| e.to_string())));
                    wake.request_repaint();
                });
            }
            if self.assistant.running && ui.button("Cancel").clicked() {
                self.assistant.cancel.cancel();
            }
        });
        if !self.assistant.error.is_empty() {
            ui.colored_label(egui::Color32::LIGHT_RED, &self.assistant.error);
        }
        if self.assistant.running {
            ui.spinner();
        }
        ui.separator();
        if !self.assistant.output.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy response").clicked() {
                    ctx.copy_text(self.assistant.output.clone());
                }
                if ui
                    .add_enabled(
                        !self.assistant.running && self.can_replace_editor() && !self.saving,
                        egui::Button::new("Save as new note"),
                    )
                    .clicked()
                {
                    self.open_note(0);
                    self.editor.title = "AI response".into();
                    self.editor.content = self.assistant.output.clone();
                    self.changed();
                }
            });
            ui.label(
                RichText::new("Review generated content before using it.")
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
            egui::ScrollArea::vertical()
                .id_salt("ai_response")
                .show(ui, |ui| {
                    crate::notes::markdown(ui, &self.assistant.output);
                });
        }
    }
    pub fn provider_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("AI connections");
        ui.label("Connect a local model or a hosted text provider. Models and endpoints are configurable.");
        for (i, p) in self.assistant.providers.clone().iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&p.name)
                        .strong()
                        .color(ui.visuals().hyperlink_color),
                );
                ui.label(&p.model);
                if ui.small_button("Edit").clicked() {
                    self.assistant.editing = p.clone();
                }
                if ui.small_button("Remove").clicked() {
                    self.assistant.providers.remove(i);
                    self.assistant.session_key.clear();
                    self.save_providers();
                }
            });
        }
        ui.separator();
        let p = &mut self.assistant.editing;
        egui::Grid::new("provider_fields")
            .num_columns(2)
            .spacing([18., 12.])
            .show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut p.name);
                ui.end_row();
                ui.label("Protocol");
                egui::ComboBox::from_id_salt("protocol")
                    .selected_text(format!("{:?}", p.protocol))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut p.protocol,
                            Protocol::OpenAiCompatible,
                            "OpenAI-compatible",
                        );
                        ui.selectable_value(&mut p.protocol, Protocol::Ollama, "Ollama");
                        ui.selectable_value(&mut p.protocol, Protocol::Anthropic, "Anthropic");
                    });
                ui.end_row();
                ui.label("Base URL");
                ui.add(egui::TextEdit::singleline(&mut p.base_url).desired_width(360.));
                ui.end_row();
                ui.label("Model ID");
                ui.text_edit_singleline(&mut p.model);
                ui.end_row();
                ui.label("Credential variable");
                ui.add(
                    egui::TextEdit::singleline(&mut p.key_env)
                        .hint_text("Optional environment variable name"),
                );
                ui.end_row();
            });
        ui.label(RichText::new("Compatible / Anthropic base URLs usually end in /v1. Ollama uses http://127.0.0.1:11434. Credentials are never stored in connection profiles.").small().color(ui.visuals().weak_text_color()));
        if ui.button("Save connection").clicked() {
            match self.assistant.editing.endpoint() {
                Ok(_) => {
                    if let Some(p) = self
                        .assistant
                        .providers
                        .iter_mut()
                        .find(|p| p.name == self.assistant.editing.name)
                    {
                        *p = self.assistant.editing.clone();
                    } else {
                        self.assistant
                            .providers
                            .push(self.assistant.editing.clone());
                    }
                    self.save_providers();
                }
                Err(e) => self.fail(e.to_string()),
            }
        }
        ui.add_space(12.);
        ui.label("Session key for the currently selected assistant connection");
        ui.add(
            egui::TextEdit::singleline(&mut self.assistant.session_key)
                .password(true)
                .desired_width(400.)
                .hint_text("Optional; kept only until the app closes"),
        );
    }
    fn save_providers(&self) {
        if let Ok(value) = serde_json::to_string(&self.assistant.providers) {
            self.send(Command::SetSetting {
                key: "ai.providers".into(),
                value,
            });
        }
    }
}
