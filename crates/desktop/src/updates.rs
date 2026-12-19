use crate::app::{App, Page};
use anyhow::{Context as _, ensure};
use eframe::egui;
use flowstate_application::Command;
use flowstate_integrations::releases::{self, Release};
use std::{
    path::{Path, PathBuf},
    process::Command as Process,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

type CheckResult = Result<Option<Release>, String>;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// Where the source is, as the AGPL asks interactive programs to say.
const SOURCE: &str = "https://github.com/CWE-119/focus-flow-dashboard";
/// Hidden credit, revealed from Settings → Updates & data.
const CREDIT: &str = "Flow State · crafted by I.E.S.S.A.C";

/// Set by **Restart**: `main` starts FlowState again once the window has closed.
static RESTART: AtomicBool = AtomicBool::new(false);
/// The program file as it was at startup. After an update replaces it, the running
/// process's own path points at the deleted old file.
static EXECUTABLE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Records where FlowState runs from; call once at startup.
pub fn remember_executable() {
    let current = EXECUTABLE.get_or_init(|| std::env::current_exe().ok()?.canonicalize().ok());
    #[cfg(windows)]
    if let Some(exe) = current {
        let _ = std::fs::remove_file(exe.with_extension("old.exe"));
    }
    #[cfg(not(windows))]
    let _ = current;
}

fn executable() -> anyhow::Result<PathBuf> {
    remember_executable();
    EXECUTABLE
        .get()
        .cloned()
        .flatten()
        .context("Couldn't find the Flow State program file")
}

/// Starts FlowState again if **Restart** closed it.
pub fn restart_if_requested() {
    if RESTART.load(Ordering::SeqCst)
        && let Ok(program) = executable()
    {
        let _ = Process::new(program)
            .args(std::env::args_os().skip(1))
            .spawn();
    }
}

/// Forgets a restart when closing was cancelled to keep unsaved work.
pub fn cancel_restart() {
    RESTART.store(false, Ordering::SeqCst);
}

/// The checkout this copy was built from, when it is still on this computer.
fn source_checkout() -> Option<PathBuf> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).parent()?.parent()?;
    (workspace.join(".git").exists() && workspace.join("Cargo.toml").is_file())
        .then(|| workspace.to_path_buf())
}

/// What an update did, and what is left for the user.
#[derive(Clone)]
enum Outcome {
    /// The new program is in place; restarting starts it.
    Restart(String),
    /// An installer is running and FlowState should close for it.
    Quit(String),
    /// Nothing more for FlowState to do.
    Done(String),
}

struct Install {
    progress: Arc<Mutex<String>>,
    receiver: mpsc::Receiver<Result<Outcome, String>>,
}

#[derive(Default)]
pub struct Updates {
    pub automatic: bool,
    last_checked: Option<Instant>,
    receiver: Option<mpsc::Receiver<CheckResult>>,
    result: Option<CheckResult>,
    install: Option<Install>,
    installed: Option<Result<Outcome, String>>,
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

    fn start(
        &mut self,
        ctx: &egui::Context,
        job: impl FnOnce(&dyn Fn(&str)) -> anyhow::Result<Outcome> + Send + 'static,
    ) {
        let (sender, receiver) = mpsc::channel();
        let progress = Arc::new(Mutex::new(String::from("Starting…")));
        self.installed = None;
        self.install = Some(Install {
            progress: progress.clone(),
            receiver,
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let report = |text: &str| {
                *progress.lock().unwrap() = text.to_string();
                ctx.request_repaint();
            };
            let _ = sender.send(job(&report).map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
    }

    /// An update is waiting: a newer release, or an installed one that needs a restart.
    pub fn pending(&self) -> Option<&'static str> {
        match (&self.installed, &self.result) {
            (Some(Ok(Outcome::Restart(_))), _) => Some("Restart to update"),
            (_, Some(Ok(Some(_)))) if self.install.is_none() => Some("Update available"),
            _ => None,
        }
    }
}

/// Puts `new` where FlowState runs from. Linux and macOS replace the file in one step;
/// Windows renames the running program aside first, since it can't be overwritten.
fn replace_running(new: &Path) -> anyhow::Result<PathBuf> {
    let current = executable()?;
    replace(new, &current)?;
    Ok(current)
}

fn replace(new: &Path, current: &Path) -> anyhow::Result<()> {
    if new.canonicalize().ok().as_deref() == Some(current) {
        return Ok(());
    }
    let folder = current.parent().context("No folder for the program")?;
    let staged = folder.join(".flowstate-update");
    std::fs::copy(new, &staged).with_context(|| {
        format!(
            "Flow State can't write to {}; install the update from the downloaded package",
            folder.display()
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(windows)]
    {
        let old = current.with_extension("old.exe");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(current, &old)?;
    }
    std::fs::rename(&staged, current)?;
    Ok(())
}

/// Downloads the release package, checks it against the release's SHA-256 list, and
/// installs it the way this system expects.
fn install_release(release: &Release, report: &dyn Fn(&str)) -> anyhow::Result<Outcome> {
    let url = release
        .package
        .as_deref()
        .context("This release has no package for this computer")?;
    let name = url.rsplit('/').next().unwrap_or(url);
    let sums = release
        .checksums
        .as_deref()
        .context("This release has no checksums, so Flow State can't verify it")?;
    report(&format!("Downloading Flow State {}…", release.version));
    let bytes = releases::download(url, releases::PACKAGE_LIMIT)?;
    report("Checking the download…");
    let sums = String::from_utf8(releases::download(sums, 1024 * 1024)?)?;
    releases::verify(&bytes, name, &sums)?;
    let folder = std::env::temp_dir().join(format!("flowstate-update-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let package = folder.join(name);
    std::fs::write(&package, &bytes)?;
    match std::env::consts::OS {
        "linux" => {
            report("Installing…");
            let status = Process::new("tar")
                .arg("-xzf")
                .arg(&package)
                .arg("-C")
                .arg(&folder)
                .status()
                .context("Couldn't run tar to unpack the update")?;
            ensure!(status.success(), "Couldn't unpack the update");
            let installed = replace_running(&folder.join("FlowState").join("flowstate"))?;
            let _ = std::fs::remove_dir_all(&folder);
            Ok(Outcome::Restart(format!(
                "Flow State {} is installed at {}.",
                release.version,
                installed.display()
            )))
        }
        "windows" => {
            let log = folder.join("flowstate-install.log");
            Process::new("msiexec")
                .arg("/i")
                .arg(&package)
                .arg("/l*v")
                .arg(&log)
                .spawn()
                .context("Couldn't open the installer")?;
            Ok(Outcome::Quit(format!(
                "The Flow State {} installer is open. Flow State closes so it can finish.",
                release.version
            )))
        }
        _ => {
            let downloads = directories::UserDirs::new()
                .and_then(|dirs| dirs.download_dir().map(Path::to_path_buf))
                .unwrap_or(folder);
            let saved = downloads.join(name);
            std::fs::write(&saved, &bytes)?;
            let _ = Process::new("open").arg("-R").arg(&saved).spawn();
            Ok(Outcome::Done(format!(
                "Saved {}. Open it and move Flow State into Applications, replacing this copy.",
                saved.display()
            )))
        }
    }
}

/// Runs a program and returns its output, or its last lines as the error.
fn run(command: &mut Process, what: &str) -> anyhow::Result<()> {
    let output = command
        .output()
        .with_context(|| format!("Couldn't start {what}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let tail: Vec<&str> = text.lines().rev().take(8).collect();
    ensure!(
        output.status.success(),
        "{what} failed:\n{}",
        tail.into_iter().rev().collect::<Vec<_>>().join("\n")
    );
    Ok(())
}

/// `git pull` and a release build of the checkout this copy came from, installed here.
fn update_from_source(checkout: &Path, report: &dyn Fn(&str)) -> anyhow::Result<Outcome> {
    report("Getting the latest code (git pull)…");
    run(
        Process::new("git")
            .arg("-C")
            .arg(checkout)
            .args(["pull", "--ff-only"]),
        "git pull",
    )?;
    report("Building Flow State. This can take a few minutes…");
    let cargo = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".cargo/bin/cargo"))
        .filter(|cargo| cargo.is_file())
        .unwrap_or_else(|| "cargo".into());
    run(
        Process::new(cargo).current_dir(checkout).args([
            "build",
            "-p",
            "flowstate-desktop",
            "--release",
            "--locked",
        ]),
        "The build",
    )?;
    report("Installing…");
    let built = checkout
        .join("target")
        .join("release")
        .join(format!("flowstate{}", std::env::consts::EXE_SUFFIX));
    let installed = replace_running(&built)?;
    Ok(Outcome::Restart(format!(
        "The latest code is built and installed at {}.",
        installed.display()
    )))
}

impl App {
    pub fn poll_updates(&mut self, ctx: &egui::Context) {
        if let Some(receiver) = &self.updates.receiver {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("Update check stopped".into())),
            };
            if let Some(result) = result {
                if let Ok(Some(release)) = &result {
                    self.info(format!(
                        "Flow State {} is available in Settings → Updates",
                        release.version
                    ));
                }
                self.updates.receiver = None;
                self.updates.result = Some(result);
            }
        }
        if let Some(install) = &self.updates.install {
            let result = match install.receiver.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("The update stopped".into())),
            };
            if let Some(result) = result {
                self.updates.install = None;
                if let Ok(Outcome::Quit(message)) = &result {
                    self.info(message.clone());
                    self.quit(ctx);
                }
                self.updates.installed = Some(result);
            }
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

    /// Opens Settings → Updates & data and checks for a newer release.
    pub fn check_for_updates(&mut self, ctx: &egui::Context) {
        self.page = Page::Settings;
        self.settings_state.search.clear();
        self.settings_section = crate::views::SettingsSection::Updates;
        if self.updates.receiver.is_none() && self.updates.install.is_none() {
            self.updates.check(ctx);
        }
    }

    /// Closes Flow State and starts the updated copy.
    pub fn restart(&mut self, ctx: &egui::Context) {
        RESTART.store(true, Ordering::SeqCst);
        self.quit(ctx);
    }

    pub fn update_settings(&mut self, ui: &mut egui::Ui) {
        // Clicking the version five times shows who made Flow State.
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
                    "Flow State is free software under the GNU AGPL v3 or later and comes with \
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
                "Check daily while Flow State is open",
            )
            .changed()
        {
            self.send(Command::SetSetting {
                key: "ui.updates.auto".into(),
                value: self.updates.automatic.to_string(),
            });
        }
        let busy = self.updates.install.is_some();
        if self.updates.receiver.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Checking for updates…");
            });
        } else if ui
            .add_enabled(!busy, egui::Button::new("Check for updates"))
            .clicked()
        {
            self.updates.check(ui.ctx());
        }
        let mut install = None;
        match &self.updates.result {
            Some(Ok(Some(release))) => {
                ui.strong(format!("Flow State {} is available", release.version));
                ui.horizontal_wrapped(|ui| {
                    if release.package.is_some()
                        && release.checksums.is_some()
                        && ui
                            .add_enabled(!busy, egui::Button::new("Download and install"))
                            .on_hover_text(
                                "Downloads the package for this computer, checks its SHA-256 \
                                 checksum, and installs it",
                            )
                            .clicked()
                    {
                        install = Some(release.clone());
                    }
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
                ui.label("You have the newest released version.");
            }
            Some(Err(error)) => {
                ui.label(error);
            }
            None => {}
        }
        if let Some(release) = install {
            self.updates
                .start(ui.ctx(), move |report| install_release(&release, report));
        }
        if let Some(checkout) = source_checkout() {
            ui.add_space(6.);
            ui.separator();
            ui.strong("Built from source");
            ui.label(
                egui::RichText::new(format!(
                    "This copy was built from {}. Update from source gets the newest code \
                     with git pull, builds it, and installs it here.",
                    checkout.display()
                ))
                .small()
                .color(ui.visuals().weak_text_color()),
            );
            if ui
                .add_enabled(!busy, egui::Button::new("Update from source"))
                .clicked()
            {
                self.updates.start(ui.ctx(), move |report| {
                    update_from_source(&checkout, report)
                });
            }
        }
        if let Some(install) = &self.updates.install {
            let progress = install.progress.lock().unwrap().clone();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(progress);
            });
        }
        let mut restart = false;
        match &self.updates.installed {
            Some(Ok(Outcome::Restart(message))) => {
                ui.label(format!("{message} Restart Flow State to use it."));
                restart = ui.button("Restart now").clicked();
            }
            Some(Ok(Outcome::Quit(message) | Outcome::Done(message))) => {
                ui.label(message);
            }
            Some(Err(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            None => {}
        }
        if restart {
            self.restart(ui.ctx());
        }
    }

    /// A header button while an update is waiting.
    pub fn update_badge(&mut self, ui: &mut egui::Ui) {
        if let Some(label) = self.updates.pending()
            && ui
                .add(egui::Button::new(label).selected(true))
                .on_hover_text("Open Settings → Updates & data")
                .clicked()
        {
            if label == "Restart to update" {
                self.restart(ui.ctx());
            } else {
                self.check_for_updates(ui.ctx());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_replaces_the_program_file_in_one_step() {
        let dir = tempfile::tempdir().unwrap();
        let (new, current) = (dir.path().join("new"), dir.path().join("flowstate"));
        std::fs::write(&new, b"new build").unwrap();
        std::fs::write(&current, b"old build").unwrap();
        // A running program keeps its open file; the name now points at the new one.
        let running = std::fs::File::open(&current).unwrap();
        replace(&new, &current).unwrap();
        assert_eq!(std::fs::read(&current).unwrap(), b"new build");
        assert!(!dir.path().join(".flowstate-update").exists());
        drop(running);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&current).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        // Installing a build over itself does nothing.
        replace(&current, &current).unwrap();
        assert_eq!(std::fs::read(&current).unwrap(), b"new build");
        assert!(source_checkout().is_some(), "tests run from a checkout");
    }
}
