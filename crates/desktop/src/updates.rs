use crate::app::App;
use eframe::egui;
use focusflow_application::Command;
use focusflow_integrations::releases::{self, Release};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

type CheckResult = Result<Option<Release>, String>;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Default)]
pub struct Updates {
    pub automatic: bool,
    last_checked: Option<Instant>,
    receiver: Option<mpsc::Receiver<CheckResult>>,
    result: Option<CheckResult>,
}

impl Updates {
    fn check(&mut self, ctx: &egui::Context) {
        let (sender, receiver) = mpsc::channel();
        self.last_checked = Some(Instant::now());
        self.receiver = Some(receiver);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
                ("linux", "x86_64") => Some("linux-x64.tar.gz"),
                ("windows", "x86_64") => Some("windows-x64.msi"),
                ("macos", "aarch64") => Some("macos-arm64.zip"),
                _ => None,
            };
            let _ = sender.send(releases::check(VERSION, platform).map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
    }
}

impl App {
    pub fn poll_updates(&mut self, ctx: &egui::Context) {
        if let Some(receiver) = &self.updates.receiver {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => Err("Update check stopped".into()),
            };
            if let Ok(Some(release)) = &result {
                self.info(format!(
                    "FocusFlow {} is available in Settings → Updates",
                    release.version
                ));
            }
            self.updates.receiver = None;
            self.updates.result = Some(result);
        }
        if self.updates.automatic
            && self
                .updates
                .last_checked
                .is_none_or(|last| last.elapsed() >= INTERVAL)
        {
            self.updates.check(ctx);
        }
    }

    pub fn update_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("Installed version {VERSION}"));
        if ui
            .checkbox(
                &mut self.updates.automatic,
                "Check daily while FocusFlow is open",
            )
            .changed()
        {
            self.send(Command::SetSetting {
                key: "ui.updates.auto".into(),
                value: self.updates.automatic.to_string(),
            });
        }
        if self.updates.receiver.is_some() {
            ui.spinner();
        } else if ui.button("Check for updates").clicked() {
            self.updates.check(ui.ctx());
        }
        match &self.updates.result {
            Some(Ok(Some(release))) => {
                ui.strong(format!("FocusFlow {} is available", release.version));
                ui.horizontal_wrapped(|ui| {
                    if let Some(package) = &release.package {
                        ui.hyperlink_to("Download package", package);
                    }
                    ui.hyperlink_to("Release notes and packages", &release.page);
                    if let Some(checksums) = &release.checksums {
                        ui.hyperlink_to("SHA-256 checksums", checksums);
                    }
                });
            }
            Some(Ok(None)) => {
                ui.label("No newer native release found");
            }
            Some(Err(error)) => {
                ui.label(error);
            }
            None => {}
        }
    }
}
