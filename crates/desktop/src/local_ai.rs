//! The offline default AI: a local Ollama server on loopback. Discovery, model choice,
//! and on-request downloads, shared by Settings, the assistant, handwriting, and the coach.
use eframe::egui;
use flowstate_ai::{
    Cancellation, Protocol, Provider,
    handwriting::{self, LocalModel, PullProgress},
};
use std::{
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

pub const BASE_URL: &str = "http://127.0.0.1:11434";
pub const VISION_SETTING: &str = "ai.local.vision";
pub const CHAT_SETTING: &str = "ai.local.chat";

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Unknown,
    Checking,
    Ready(Vec<LocalModel>),
    Missing(String),
}

pub struct Pull {
    pub model: String,
    pub progress: Arc<Mutex<PullProgress>>,
    pub cancel: Cancellation,
    done: mpsc::Receiver<Result<(), String>>,
}

pub struct LocalAi {
    pub status: Status,
    probe: Option<mpsc::Receiver<Result<Vec<LocalModel>, String>>>,
    checked: Option<Instant>,
    pub pull: Option<Pull>,
    pub pull_error: String,
    /// The user's choice; empty means pick the best installed model.
    pub vision: String,
    pub chat: String,
    pub pull_name: String,
}
impl Default for LocalAi {
    fn default() -> Self {
        Self {
            status: Status::Unknown,
            probe: None,
            checked: None,
            pull: None,
            pull_error: String::new(),
            vision: String::new(),
            chat: String::new(),
            pull_name: handwriting::SUGGESTED_MODEL.into(),
        }
    }
}

impl LocalAi {
    /// Checks the server again in the background.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if self.probe.is_some() {
            return;
        }
        self.status = match &self.status {
            Status::Ready(models) => Status::Ready(models.clone()),
            _ => Status::Checking,
        };
        let (tx, rx) = mpsc::channel();
        self.probe = Some(rx);
        self.checked = Some(Instant::now());
        let wake = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(handwriting::local_models(BASE_URL).map_err(|e| e.to_string()));
            wake.request_repaint();
        });
    }

    /// Probes once, and again after a minute while something needs the answer.
    pub fn ensure_checked(&mut self, ctx: &egui::Context) {
        let stale = self
            .checked
            .is_none_or(|at| at.elapsed() > Duration::from_secs(60));
        if stale {
            self.refresh(ctx);
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.probe
            && let Ok(result) = rx.try_recv()
        {
            self.probe = None;
            self.status = match result {
                Ok(models) => Status::Ready(models),
                Err(error) => Status::Missing(error),
            };
        }
        if let Some(pull) = &self.pull {
            match pull.done.try_recv() {
                Ok(result) => {
                    if let Err(error) = result {
                        self.pull_error = error;
                    }
                    self.pull = None;
                    self.refresh(ctx);
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pull = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn models(&self) -> &[LocalModel] {
        match &self.status {
            Status::Ready(models) => models,
            _ => &[],
        }
    }

    fn installed(&self, name: &str) -> bool {
        self.models().iter().any(|model| model.name == name)
    }

    pub fn vision_model(&self) -> Option<String> {
        if !self.vision.is_empty() && self.installed(&self.vision) {
            return Some(self.vision.clone());
        }
        handwriting::pick_vision(self.models()).map(|model| model.name.clone())
    }

    pub fn chat_model(&self) -> Option<String> {
        if !self.chat.is_empty() && self.installed(&self.chat) {
            return Some(self.chat.clone());
        }
        handwriting::pick_chat(self.models()).map(|model| model.name.clone())
    }

    pub fn provider(model: String) -> Provider {
        Provider {
            name: "Local AI".into(),
            base_url: BASE_URL.into(),
            model,
            protocol: Protocol::Ollama,
            key_env: String::new(),
        }
    }

    pub fn vision_provider(&self) -> Option<Provider> {
        self.vision_model().map(Self::provider)
    }

    pub fn chat_provider(&self) -> Option<Provider> {
        self.chat_model().map(Self::provider)
    }

    /// Downloads a model. Only called from a button the user pressed.
    pub fn start_pull(&mut self, ctx: &egui::Context, model: String) {
        if self.pull.is_some() {
            return;
        }
        self.pull_error.clear();
        let progress = Arc::new(Mutex::new(PullProgress {
            status: "Starting download".into(),
            ..Default::default()
        }));
        let cancel = Cancellation::default();
        let (tx, rx) = mpsc::channel();
        let (shared, stop, wake, name) =
            (progress.clone(), cancel.clone(), ctx.clone(), model.clone());
        thread::spawn(move || {
            let result = handwriting::pull(BASE_URL, &name, &stop, |update| {
                if let Ok(mut state) = shared.lock() {
                    *state = update;
                }
                wake.request_repaint_after(Duration::from_millis(250));
            })
            .map_err(|e| e.to_string());
            let _ = tx.send(result);
            wake.request_repaint();
        });
        self.pull = Some(Pull {
            model,
            progress,
            cancel,
            done: rx,
        });
    }
}

/// Download progress, with Cancel, while a model is downloading.
pub fn pull_progress(ui: &mut egui::Ui, local: &LocalAi) {
    let Some(pull) = &local.pull else {
        return;
    };
    let state = pull.progress.lock().map(|p| p.clone()).unwrap_or_default();
    let fraction = if state.total > 0 {
        state.completed as f32 / state.total as f32
    } else {
        0.
    };
    ui.label(format!("Downloading {} · {}", pull.model, state.status));
    ui.horizontal(|ui| {
        ui.add(
            egui::ProgressBar::new(fraction)
                .desired_width((ui.available_width() - 80.).max(120.))
                .text(if state.total > 0 {
                    format!(
                        "{:.1} / {:.1} GB",
                        state.completed as f64 / 1e9,
                        state.total as f64 / 1e9
                    )
                } else {
                    String::new()
                }),
        );
        if ui.button("Cancel").clicked() {
            pull.cancel.cancel();
        }
    });
}

/// Setup steps when the server or a vision model is missing. Returns true when ready.
pub fn setup_card(ui: &mut egui::Ui, local: &mut LocalAi, need_vision: bool) -> bool {
    let ctx = ui.ctx().clone();
    local.ensure_checked(&ctx);
    let ready = if need_vision {
        local.vision_model().is_some()
    } else {
        local.chat_model().is_some()
    };
    if ready {
        return true;
    }
    crate::theme::card(ui, 12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        match &local.status {
            Status::Unknown | Status::Checking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Looking for local AI on this computer…");
                });
            }
            Status::Missing(_) => {
                ui.strong("Set up offline AI");
                ui.label("Flow State uses Ollama to run AI on this computer. Nothing leaves your device.");
                ui.label("1. Install Ollama from ollama.com (Linux: curl -fsSL https://ollama.com/install.sh | sh).");
                ui.label(format!(
                    "2. Download a vision model: ollama pull {}",
                    handwriting::SUGGESTED_MODEL
                ));
                ui.horizontal(|ui| {
                    if ui.button("Copy commands").clicked() {
                        ui.ctx().copy_text(format!(
                            "curl -fsSL https://ollama.com/install.sh | sh\nollama pull {}",
                            handwriting::SUGGESTED_MODEL
                        ));
                    }
                    if ui.button("Check again").clicked() {
                        local.refresh(&ctx);
                    }
                });
            }
            Status::Ready(_) => {
                ui.strong(if need_vision {
                    "Download a model that reads handwriting"
                } else {
                    "Download a local model"
                });
                ui.label("Ollama is running. A vision model reads text, maths and circuit drawings (about 6 GB).");
                if local.pull.is_some() {
                    pull_progress(ui, local);
                } else {
                    ui.horizontal(|ui| {
                        ui.add(
                            crate::widgets::field(&mut local.pull_name)
                                .desired_width(180.)
                                .char_limit(120),
                        );
                        if ui.button("Download").clicked() {
                            let name = local.pull_name.trim().to_owned();
                            local.start_pull(&ctx, name);
                        }
                    });
                }
                if !local.pull_error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &local.pull_error);
                }
            }
        }
    });
    false
}
