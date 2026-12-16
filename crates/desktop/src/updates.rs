use crate::app::App;
use eframe::egui;
use flowstate_application::Command;
use flowstate_integrations::releases::{self, Release};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

type CheckResult = Result<Option<Release>, String>;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// Hidden credit, revealed from Settings → Updates & data.
/// Where the source is, as the AGPL asks interactive programs to say.
const SOURCE: &str = "https://github.com/CWE-119/focus-flow-dashboard";
const CREDIT: &str = "FlowState · crafted by I.E.S.S.A.C";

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
                    "FlowState {} is available in Settings → Updates",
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
        // Clicking the version five times shows who made FlowState.
        let taps_id = egui::Id::new("flowstate-version-taps");
        let mut taps = ui
            .ctx()
            .data(|data| data.get_temp::<u8>(taps_id))
            .unwrap_or(0);
        let version = ui.add(
            egui::Label::new(format!("Installed version {VERSION}"))
                .selectable(false)
                .sense(egui::Sense::click()),
        );
        if version.clicked() {
            taps = taps.saturating_add(1);
            ui.ctx().data_mut(|data| data.insert_temp(taps_id, taps));
        }
        if taps >= 5 {
            ui.label(
                egui::RichText::new(CREDIT)
                    .italics()
                    .color(ui.visuals().weak_text_color()),
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(
                    "FlowState is free software under the GNU AGPL v3 or later and comes with \
                     no warranty.",
                )
                .small()
                .color(ui.visuals().weak_text_color()),
            );
            ui.hyperlink_to(egui::RichText::new("Source code").small(), SOURCE);
            ui.hyperlink_to(
                egui::RichText::new("Licence").small(),
                format!("{SOURCE}/blob/main/LICENSE"),
            );
        });
        if ui
            .checkbox(
                &mut self.updates.automatic,
                "Check daily while FlowState is open",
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
                ui.strong(format!("FlowState {} is available", release.version));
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
