use crate::app::{App, Page};
use eframe::egui::{self, RichText};
use flowstate_ai::{Cancellation, Event, Provider, Request};
use flowstate_application::Command;
use std::{sync::mpsc, thread};
/// A tutor's nudge rather than a solution, as Derive's checker gives.
pub const TUTOR_HINT: &str = "Act as a patient tutor. Find the first step in my working that is wrong and give one sentence that points at the mistake. Do not give the answer or the corrected step. If every step is right, say so briefly.";
/// Exam-style questions drawn from the student's own notes.
pub const PRACTICE_EXAM: &str = "Write a practice exam from this material: six exam-style questions of increasing difficulty, mixing short answers, calculations and one explain-why question, with marks for each. Put the worked answers after a heading \"Answers\" so I can try the questions first.";

#[derive(PartialEq)]
pub enum Scope {
    None,
    Selection,
    Note,
}
pub struct Assistant {
    pub open: bool,
    pub providers: Vec<Provider>,
    /// The offline local model is the default; otherwise `selected` names a connection.
    pub local: bool,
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
            local: true,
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
    /// Returns the currently selected chat provider and session key (local Ollama or configured remote).
    pub fn active_chat_provider(&self) -> Option<(Provider, String)> {
        if self.assistant.local {
            self.local_ai
                .chat_provider()
                .map(|provider| (provider, String::new()))
        } else {
            self.assistant
                .providers
                .get(self.assistant.selected)
                .cloned()
                .map(|provider| (provider, self.assistant.session_key.clone()))
        }
    }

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
            self.assistant.local = true;
        }
        self.assistant.selected = self
            .assistant
            .selected
            .min(self.assistant.providers.len().saturating_sub(1));
        let local_name = match self.local_ai.chat_model() {
            Some(model) => format!("Local AI · {model} (offline)"),
            None => "Local AI (offline)".into(),
        };
        let selected_name = if self.assistant.local {
            local_name.clone()
        } else {
            self.assistant.providers[self.assistant.selected]
                .name
                .clone()
        };
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("active_provider")
                .selected_text(selected_name)
                .width((ui.available_width() - 34.).max(120.))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.assistant.local, true, local_name);
                    for (i, p) in self.assistant.providers.iter().enumerate() {
                        let chosen = !self.assistant.local && self.assistant.selected == i;
                        if ui.selectable_label(chosen, &p.name).clicked() {
                            self.assistant.local = false;
                            self.assistant.selected = i;
                            self.assistant.session_key.clear();
                        }
                    }
                });
            if crate::widgets::icon_button(ui, crate::widgets::Icon::Settings, "AI settings")
                .clicked()
            {
                self.settings_section = crate::views::SettingsSection::Ai;
                self.page = Page::Settings;
            }
        });
        let provider = if self.assistant.local {
            if !crate::local_ai::setup_card(ui, &mut self.local_ai, false) {
                return;
            }
            self.local_ai.chat_provider()
        } else {
            self.assistant
                .providers
                .get(self.assistant.selected)
                .cloned()
        };
        let Some(provider) = provider else {
            return;
        };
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
        ui.horizontal_wrapped(|ui|{for (label,prompt) in [("Explain","Explain the selected material clearly."),("Summarize","Summarize the material, citing note IDs where present."),("Recall cards","Create question and answer pairs to help me recall this material."),("Diagram","Create a clear ASCII diagram of this material. Preserve alignment and output plain text."),("Improve","Suggest a clearer version of the selected writing."),("Hint",TUTOR_HINT),("Practice exam",PRACTICE_EXAM)]{if ui.small_button(label).clicked(){self.assistant.prompt=prompt.into();}}});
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
                let key = if self.assistant.local {
                    String::new()
                } else {
                    self.assistant.session_key.clone()
                };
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
                        flowstate_ai::generate(&provider, &request, &key, &cancel, |event| {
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
    pub(crate) fn save_providers(&self) {
        if let Ok(value) = serde_json::to_string(&self.assistant.providers) {
            self.send(Command::SetSetting {
                key: "ai.providers".into(),
                value,
            });
        }
    }
}
