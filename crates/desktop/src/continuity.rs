use crate::app::{App, Page};
use anyhow::{Result, ensure};
use eframe::egui::{self, RichText};
use focusflow_application::Command;
use focusflow_integrations::github::Repository;
use focusflow_storage::{Snapshot, Store, write_new_file};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone)]
struct Remote {
    repo: Repository,
    sha: Option<String>,
    react: bool,
}

#[derive(Clone)]
struct Preview {
    source: String,
    local_hash: String,
    local_counts: BTreeMap<String, usize>,
    snapshot: Option<Arc<Snapshot>>,
    remote: Option<Remote>,
}

#[derive(Clone)]
struct SyncAnchor {
    repo: Repository,
    sha: String,
    hash: String,
}

enum ResultEvent {
    Preview(Preview),
    Saved(String),
    Synchronized(SyncAnchor, Option<&'static str>),
    Restored(PathBuf, Option<SyncAnchor>),
}

#[derive(Default)]
pub struct Continuity {
    pub open: bool,
    pub auto_backup: bool,
    pub replacing: bool,
    running: bool,
    passphrase: Zeroizing<String>,
    token: Zeroizing<String>,
    owner: String,
    repo: String,
    preview: Option<Preview>,
    confirm: bool,
    snapshots: Option<Vec<PathBuf>>,
    last_backup: Option<Instant>,
    auto_sync: bool,
    last_sync: Option<Instant>,
    anchor: Option<SyncAnchor>,
    rx: Option<mpsc::Receiver<Result<ResultEvent>>>,
}

impl Continuity {
    fn run(
        &mut self,
        ctx: &egui::Context,
        work: impl FnOnce() -> Result<ResultEvent> + Send + 'static,
    ) {
        if self.running {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.running = true;
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }

    pub fn busy(&self) -> bool {
        self.running
    }
}

fn backup_dir(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".native-backups");
    PathBuf::from(name)
}

fn backup_file(path: &Path, reason: &str) -> PathBuf {
    backup_dir(path).join(format!(
        "{}-{}-{reason}.enc.json",
        chrono::Utc::now().format("%Y%m%d-%H%M%S"),
        uuid::Uuid::new_v4(),
    ))
}

fn local_key(path: &Path) -> Result<Zeroizing<String>> {
    let path = backup_dir(path).join("device.key");
    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            ensure!(
                meta.is_file() && meta.len() <= 128,
                "Invalid local backup key file"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                ensure!(
                    meta.permissions().mode() & 0o077 == 0,
                    "The local backup key must be readable only by you"
                );
            }
            let key = Zeroizing::new(fs::read_to_string(path)?);
            ensure!(key.len() >= 64, "Invalid local backup key");
            Ok(key)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let key = Zeroizing::new(format!("{}{}", uuid::Uuid::new_v4(), uuid::Uuid::new_v4()));
            write_new_file(&path, key.as_bytes())?;
            Ok(key)
        }
        Err(error) => Err(error.into()),
    }
}

fn snapshots(path: &Path) -> Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(backup_dir(path)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut files = Vec::new();
    for entry in entries.take(5000) {
        let entry = entry?;
        let name = entry.file_name();
        if entry.file_type()?.is_file() && name.to_string_lossy().ends_with(".enc.json") {
            files.push(entry.path());
        }
    }
    files.sort_unstable_by(|a, b| b.cmp(a));
    Ok(files)
}

fn preview(
    store: &Store,
    title: String,
    snapshot: Option<Snapshot>,
    remote: Option<Remote>,
) -> Result<ResultEvent> {
    if let Some(snapshot) = &snapshot {
        store.validate_snapshot(snapshot)?;
    }
    let local = store.snapshot()?;
    let local_hash = local.fingerprint()?;
    if let (Some(remote), Some(snapshot)) = (&remote, &snapshot)
        && !remote.react
        && let Some(sha) = &remote.sha
        && snapshot.fingerprint()? == local_hash
    {
        return Ok(ResultEvent::Synchronized(
            SyncAnchor {
                repo: remote.repo.clone(),
                sha: sha.clone(),
                hash: local_hash,
            },
            Some("Local and GitHub workspaces match"),
        ));
    }
    Ok(ResultEvent::Preview(Preview {
        source: title,
        local_hash,
        local_counts: local.counts(),
        snapshot: snapshot.map(Arc::new),
        remote,
    }))
}

fn background_sync(db: &Path, anchor: SyncAnchor, token: &str, key: &str) -> Result<ResultEvent> {
    let store = Store::open(db)?;
    let backup = anchor.repo.download(token, false)?;
    let sha = backup.as_ref().map(|backup| backup.sha.clone());
    let remote = backup
        .map(|backup| Snapshot::open(&backup.bytes, key))
        .transpose()?;
    let remote_hash = remote.as_ref().map(Snapshot::fingerprint).transpose()?;
    if sha.as_ref() != Some(&anchor.sha) || remote_hash.as_ref() != Some(&anchor.hash) {
        return preview(
            &store,
            "GitHub changed · review before syncing".into(),
            remote,
            Some(Remote {
                repo: anchor.repo,
                sha,
                react: false,
            }),
        );
    }
    let local = store.snapshot()?;
    let hash = local.fingerprint()?;
    if hash == anchor.hash {
        return Ok(ResultEvent::Synchronized(anchor, None));
    }
    let sha = anchor
        .repo
        .upload(token, Some(&anchor.sha), &local.seal(key)?)?;
    Ok(ResultEvent::Synchronized(
        SyncAnchor {
            repo: anchor.repo,
            sha,
            hash,
        },
        Some("Encrypted workspace synced to GitHub"),
    ))
}

impl App {
    pub fn poll_continuity(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.continuity.rx {
            let result = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(anyhow::anyhow!("Backup worker stopped")))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.continuity.rx = None;
                self.continuity.running = false;
                self.continuity.replacing = false;
                match result {
                    Ok(ResultEvent::Preview(preview)) => {
                        if self.continuity.auto_sync && !self.continuity.open {
                            self.info("GitHub workspace needs review in Encrypted backups & sync");
                        }
                        self.continuity.preview = Some(preview);
                        self.continuity.confirm = false;
                    }
                    Ok(ResultEvent::Saved(message)) => {
                        self.continuity.snapshots = None;
                        self.info(message);
                    }
                    Ok(ResultEvent::Synchronized(anchor, message)) => {
                        self.continuity.anchor = Some(anchor);
                        self.continuity.preview = None;
                        if let Some(message) = message {
                            self.info(message);
                        }
                    }
                    Ok(ResultEvent::Restored(backup, anchor)) => {
                        self.continuity.anchor = anchor;
                        self.continuity.preview = None;
                        self.continuity.snapshots = None;
                        self.editor = Default::default();
                        self.baseline = Default::default();
                        self.has_editor = false;
                        self.next_note = None;
                        self.reader.reset(false);
                        self.annotations = Default::default();
                        self.explorer = Default::default();
                        self.graph = Default::default();
                        self.learning = Default::default();
                        self.task = Default::default();
                        self.task_ui = Default::default();
                        self.dashboard = Default::default();
                        self.selected_date = None;
                        self.day_sessions.clear();
                        self.reminder = Default::default();
                        self.reminder_open = false;
                        self.versions.clear();
                        self.versions_open = false;
                        self.selected_shares.clear();
                        self.search.clear();
                        self.results = None;
                        self.drawing_id = 0;
                        self.drawing_title = "Untitled board".into();
                        self.canvas_ui = Default::default();
                        self.board = focusflow_domain::Board {
                            format: "focusflow-board-v2".into(),
                            ..Default::default()
                        };
                        self.board_undo.clear();
                        self.board_redo.clear();
                        self.ready = false;
                        self.page = Page::Sharing;
                        self.send(Command::Reload);
                        self.info(format!(
                            "Workspace restored. Recovery copy: {}",
                            backup.display()
                        ));
                    }
                    Err(error) => self.fail(format!("{error:#}")),
                }
            }
        }
        if self.ready
            && self.continuity.auto_backup
            && !self.continuity.running
            && self
                .continuity
                .last_backup
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(86_400))
        {
            self.continuity.last_backup = Some(Instant::now());
            let db = self.path.clone();
            self.continuity.run(ctx, move || {
                let store = Store::open(&db)?;
                if snapshots(&db)?
                    .iter()
                    .filter(|path| {
                        path.file_name()
                            .is_some_and(|name| name.to_string_lossy().ends_with("-auto.enc.json"))
                    })
                    .any(|path| {
                        fs::metadata(path)
                            .ok()
                            .and_then(|meta| meta.modified().ok())
                            .and_then(|time| time.elapsed().ok())
                            .is_some_and(|age| age < Duration::from_secs(86_400))
                    })
                {
                    return Ok(ResultEvent::Saved(
                        "Encrypted daily backup is up to date".into(),
                    ));
                }
                let key = local_key(&db)?;
                store.encrypted_backup(&backup_file(&db, "auto"), &key)?;
                let automatic = snapshots(&db)?.into_iter().filter(|path| {
                    path.file_name()
                        .is_some_and(|name| name.to_string_lossy().ends_with("-auto.enc.json"))
                });
                for old in automatic.skip(30) {
                    fs::remove_file(old)?;
                }
                Ok(ResultEvent::Saved("Encrypted local backup saved".into()))
            });
        }
        if self.ready
            && self.continuity.auto_sync
            && !self.continuity.running
            && self.continuity.preview.is_none()
            && self
                .continuity
                .last_sync
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(900))
            && let Some(anchor) = self.continuity.anchor.clone()
            && Repository::new(&self.continuity.owner, &self.continuity.repo)
                .is_ok_and(|repo| repo == anchor.repo)
            && !self.continuity.token.is_empty()
            && !self.continuity.passphrase.is_empty()
        {
            self.continuity.last_sync = Some(Instant::now());
            let db = self.path.clone();
            let token = self.continuity.token.clone();
            let key = self.continuity.passphrase.clone();
            self.continuity
                .run(ctx, move || background_sync(&db, anchor, &token, &key));
        }
    }

    pub fn continuity_window(&mut self, ctx: &egui::Context) {
        if !self.continuity.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Encrypted backups & sync")
            .open(&mut open)
            .default_width(560.)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(580.)
                    .show(ui, |ui| {
                        if self.continuity.running {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Working…");
                            });
                        }
                        ui.add_enabled_ui(!self.continuity.running && self.ready, |ui| {
                            self.continuity_controls(ui);
                            self.continuity_preview(ui);
                        });
                    });
            });
        self.continuity.open = open;
        if !open && !self.continuity.auto_sync {
            self.continuity.passphrase.zeroize();
            self.continuity.token.zeroize();
            self.continuity.preview = None;
            self.continuity.confirm = false;
        }
    }

    fn continuity_controls(&mut self, ui: &mut egui::Ui) {
        ui.strong("Local recovery");
        if ui
            .checkbox(
                &mut self.continuity.auto_backup,
                "Save an encrypted snapshot daily while FocusFlow is open",
            )
            .changed()
        {
            self.send(Command::SetSetting {
                key: "continuity.auto".into(),
                value: self.continuity.auto_backup.to_string(),
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Back up now").clicked() {
                let db = self.path.clone();
                self.continuity.run(ui.ctx(), move || {
                    let store = Store::open(&db)?;
                    store.encrypted_backup(&backup_file(&db, "manual"), &local_key(&db)?)?;
                    Ok(ResultEvent::Saved("Encrypted local backup saved".into()))
                });
            }
            if ui.button("Browse local snapshots").clicked() {
                match snapshots(&self.path) {
                    Ok(snapshots) => self.continuity.snapshots = Some(snapshots),
                    Err(error) => self.fail(error.to_string()),
                }
            }
        });
        let mut local = None;
        if let Some(files) = &self.continuity.snapshots {
            egui::ScrollArea::vertical()
                .id_salt("native-backup-list")
                .max_height(104.)
                .show(ui, |ui| {
                    for path in files.iter().take(70) {
                        let label = path.file_name().unwrap_or_default().to_string_lossy();
                        if ui.link(label).clicked() {
                            local = Some(path.clone());
                        }
                    }
                    if files.is_empty() {
                        ui.label("No local snapshots yet.");
                    }
                });
        }
        if let Some(path) = local {
            let db = self.path.clone();
            self.continuity.run(ui.ctx(), move || {
                let store = Store::open(&db)?;
                let key = local_key(&db)?;
                let value = Snapshot::read(&path, &key)?;
                preview(&store, "Local recovery snapshot".into(), Some(value), None)
            });
        }
        ui.separator();
        ui.strong("Portable backup");
        ui.add(
            egui::TextEdit::singleline(&mut *self.continuity.passphrase)
                .password(true)
                .hint_text("Backup passphrase")
                .desired_width(f32::INFINITY),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Export encrypted").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("focusflow.enc.json")
                    .save_file()
            {
                let db = self.path.clone();
                let key = self.continuity.passphrase.clone();
                self.continuity.run(ui.ctx(), move || {
                    Store::open(&db)?.encrypted_backup(&path, &key)?;
                    Ok(ResultEvent::Saved("Portable backup saved".into()))
                });
            }
            if ui.button("Preview encrypted file").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Encrypted backup", &["json"])
                    .pick_file()
            {
                let db = self.path.clone();
                let key = self.continuity.passphrase.clone();
                self.continuity.run(ui.ctx(), move || {
                    let value = Snapshot::read(&path, &key)?;
                    let store = Store::open(&db)?;
                    preview(&store, "Portable backup".into(), Some(value), None)
                });
            }
        });
        ui.separator();
        ui.strong("Private GitHub repository");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.continuity.owner)
                    .hint_text("Owner")
                    .desired_width(130.),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.continuity.repo)
                    .hint_text("Repository")
                    .desired_width(175.),
            );
        });
        ui.add(
            egui::TextEdit::singleline(&mut *self.continuity.token)
                .password(true)
                .hint_text("GitHub token")
                .desired_width(f32::INFINITY),
        );
        ui.label(
            RichText::new(
                "Use the same backup passphrase on each device. Credentials are kept in memory.",
            )
            .weak()
            .small(),
        );
        ui.checkbox(&mut self.continuity.auto_sync, "Sync every 15 minutes after the first successful comparison")
            .on_hover_text("While FocusFlow is open, unchanged remote backups can accept newer local work. Changes from another device wait for review.");
        ui.horizontal_wrapped(|ui| {
            for (label, react) in [
                ("Compare native workspace", false),
                ("Preview React backup", true),
            ] {
                if ui.button(label).clicked() {
                    let repo = match Repository::new(&self.continuity.owner, &self.continuity.repo)
                    {
                        Ok(repo) => repo,
                        Err(error) => {
                            self.fail(error.to_string());
                            continue;
                        }
                    };
                    let token = self.continuity.token.clone();
                    let key = self.continuity.passphrase.clone();
                    let db = self.path.clone();
                    self.continuity.last_sync = Some(Instant::now());
                    self.continuity.run(ui.ctx(), move || {
                        let store = Store::open(&db)?;
                        let remote = repo.download(&token, react)?;
                        let sha = remote.as_ref().map(|backup| backup.sha.clone());
                        let value = remote
                            .map(|backup| Snapshot::open(&backup.bytes, &key))
                            .transpose()?;
                        ensure!(
                            !react || value.is_some(),
                            "This repository has no React workspace backup"
                        );
                        let title = if react {
                            "GitHub React backup"
                        } else {
                            "GitHub native backup"
                        };
                        preview(
                            &store,
                            title.into(),
                            value,
                            Some(Remote { repo, sha, react }),
                        )
                    });
                }
            }
        });
    }

    fn continuity_preview(&mut self, ui: &mut egui::Ui) {
        let Some(preview) = self.continuity.preview.clone() else {
            return;
        };
        ui.separator();
        ui.heading(&preview.source);
        let mut matches_repository = true;
        if let Some(remote) = &preview.remote {
            ui.label(remote.repo.display_name());
            matches_repository = Repository::new(&self.continuity.owner, &self.continuity.repo)
                .is_ok_and(|repo| repo == remote.repo);
            if !matches_repository {
                ui.label("Compare the current repository before uploading or restoring.");
            }
        }
        if let Some(snapshot) = &preview.snapshot {
            ui.label(format!("Created {}", snapshot.created_at));
            let remote = snapshot.counts();
            egui::Grid::new("restore-counts")
                .striped(true)
                .show(ui, |ui| {
                    for table in [
                        "notes",
                        "folders",
                        "todos",
                        "drawings",
                        "workspaces",
                        "flashcards",
                    ] {
                        ui.label(table);
                        ui.label(format!(
                            "{} local",
                            preview.local_counts.get(table).copied().unwrap_or(0)
                        ));
                        ui.label(format!(
                            "{} in backup",
                            remote.get(table).copied().unwrap_or(0)
                        ));
                        ui.end_row();
                    }
                });
        } else {
            ui.label("No native backup exists in this repository.");
        }
        let can_restore = self.can_replace_editor()
            && !self.board_dirty
            && self.board_inflight.is_none()
            && self.pending_forms.is_empty()
            && !self.session_saving
            && self.timer_started.is_none()
            && self.timer_elapsed.is_zero()
            && !self.annotations.dirty();
        if let Some(remote) = preview.remote.clone().filter(|remote| !remote.react)
            && ui
                .add_enabled(
                    matches_repository,
                    egui::Button::new("Upload my current workspace"),
                )
                .clicked()
        {
            let db = self.path.clone();
            let token = self.continuity.token.clone();
            let key = self.continuity.passphrase.clone();
            let expected = preview.local_hash.clone();
            self.continuity.run(ui.ctx(), move || {
                let store = Store::open(&db)?;
                let snapshot = store.snapshot()?;
                ensure!(
                    snapshot.fingerprint()? == expected,
                    "Workspace changed since preview. Compare it again."
                );
                if let Some(old) = preview.snapshot {
                    let copy = backup_file(&db, "before-upload");
                    write_new_file(&copy, &old.seal(&local_key(&db)?)?)?;
                }
                let sha =
                    remote
                        .repo
                        .upload(&token, remote.sha.as_deref(), &snapshot.seal(&key)?)?;
                Ok(ResultEvent::Synchronized(
                    SyncAnchor {
                        repo: remote.repo,
                        sha,
                        hash: expected,
                    },
                    Some("Encrypted native workspace uploaded"),
                ))
            });
            self.continuity.preview = None;
            return;
        }
        if preview.snapshot.is_some() {
            ui.checkbox(
                &mut self.continuity.confirm,
                "Replace this workspace after saving an encrypted recovery copy",
            );
        }
        if ui
            .add_enabled(
                can_restore
                    && matches_repository
                    && self.continuity.confirm
                    && preview.snapshot.is_some(),
                egui::Button::new("Restore previewed workspace"),
            )
            .clicked()
            && let Some(snapshot) = preview.snapshot
        {
            self.continuity.replacing = true;
            let db = self.path.clone();
            let token = self.continuity.token.clone();
            self.continuity.run(ui.ctx(), move || {
                let mut anchor = None;
                if let Some(remote) = preview.remote {
                    let current = remote.repo.download(&token, remote.react)?;
                    ensure!(
                        current.as_ref().map(|backup| &backup.sha) == remote.sha.as_ref(),
                        "GitHub changed since preview. Compare it again."
                    );
                    if !remote.react
                        && let Some(sha) = remote.sha
                    {
                        anchor = Some(SyncAnchor {
                            repo: remote.repo,
                            sha,
                            hash: snapshot.fingerprint()?,
                        });
                    }
                }
                let mut store = Store::open(&db)?;
                let backup = backup_file(&db, "before-restore");
                store.restore_snapshot(
                    &snapshot,
                    &preview.local_hash,
                    &backup,
                    &local_key(&db)?,
                )?;
                Ok(ResultEvent::Restored(backup, anchor))
            });
        }
    }
}
