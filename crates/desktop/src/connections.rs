use crate::app::App;
use eframe::egui;
use focusflow_application::Command;
use focusflow_domain::Deadline;
use focusflow_integrations::{Connection, GoogleAuth, Provider};
use focusflow_storage::CalendarSettings;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
type SyncResult = Result<(String, Vec<Deadline>), String>;

#[derive(Serialize, Deserialize, Default)]
struct Preferences {
    profiles: Vec<Connection>,
    auto_sync: bool,
    desktop_alerts: bool,
}

pub struct Connections {
    pub open: bool,
    pub saved: Vec<Connection>,
    pub editing: Connection,
    pub credential: String,
    pub session_credentials: BTreeMap<String, String>,
    remembered_credentials: BTreeMap<String, String>,
    remember_credential: bool,
    pub settings_busy: bool,
    pub running: bool,
    pub result: String,
    pub auto_sync: bool,
    pub desktop_alerts: bool,
    pub last_sync: Instant,
    pub last_alert_check: Instant,
    pub alerted: HashSet<String>,
    pub rx: Option<mpsc::Receiver<SyncResult>>,
}
impl Default for Connections {
    fn default() -> Self {
        Self {
            open: false,
            saved: vec![],
            editing: Connection::default(),
            credential: String::new(),
            session_credentials: BTreeMap::new(),
            remembered_credentials: BTreeMap::new(),
            remember_credential: false,
            settings_busy: true,
            running: false,
            result: String::new(),
            auto_sync: false,
            desktop_alerts: false,
            last_sync: Instant::now(),
            last_alert_check: Instant::now(),
            alerted: HashSet::new(),
            rx: None,
        }
    }
}
impl App {
    pub fn connection_settings(&mut self, ui: &mut egui::Ui) {
        if self.calendar.settings_busy {
            ui.spinner();
            ui.label("Reading or saving calendar settings…");
            return;
        }
        ui.label("Import Canvas LMS assignments, quizzes, discussions, and Google Calendar event end dates.");
        for (index, connection) in self.calendar.saved.clone().iter().enumerate() {
            ui.horizontal(|ui| {
                ui.strong(&connection.name);
                if ui
                    .add_enabled(!self.calendar.running, egui::Button::new("Sync"))
                    .clicked()
                {
                    self.sync_connections(vec![connection.clone()], ui.ctx());
                }
                if ui.button("Edit").clicked() {
                    self.calendar.editing = connection.clone();
                    self.calendar.remember_credential = self
                        .calendar
                        .remembered_credentials
                        .contains_key(&connection.scope());
                    self.calendar.credential = self
                        .calendar
                        .session_credentials
                        .get(&connection.scope())
                        .cloned()
                        .unwrap_or_default();
                }
                if ui.button("Disconnect").clicked() {
                    self.calendar.saved.remove(index);
                    self.calendar
                        .session_credentials
                        .remove(&connection.scope());
                    self.calendar
                        .remembered_credentials
                        .remove(&connection.scope());
                    self.save_connections();
                }
            });
        }
        ui.separator();
        let c = &mut self.calendar.editing;
        egui::Grid::new("calendar_connection")
            .num_columns(2)
            .spacing([16., 10.])
            .show(ui, |ui| {
                ui.label("Name");
                ui.add(crate::widgets::field(&mut c.name));
                ui.end_row();
                ui.label("Provider");
                egui::ComboBox::from_id_salt("calendar_provider")
                    .selected_text(match c.provider {
                        Provider::Canvas => "Canvas LMS",
                        Provider::Google => "Google Calendar",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut c.provider, Provider::Canvas, "Canvas LMS");
                        ui.selectable_value(&mut c.provider, Provider::Google, "Google Calendar");
                    });
                ui.end_row();
                if c.provider == Provider::Canvas {
                    ui.label("School Canvas URL");
                    ui.add(
                        crate::widgets::field(&mut c.base_url)
                            .hint_text("https://school.instructure.com"),
                    );
                    ui.end_row();
                } else {
                    ui.label("Calendar ID");
                    ui.add(crate::widgets::field(&mut c.calendar_id));
                    ui.end_row();
                    ui.label("Authorization");
                    egui::ComboBox::from_id_salt("google_auth")
                        .selected_text(format!("{:?}", c.google_auth))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut c.google_auth,
                                GoogleAuth::AccessToken,
                                "OAuth access token",
                            );
                            ui.selectable_value(
                                &mut c.google_auth,
                                GoogleAuth::RefreshToken,
                                "OAuth refresh token",
                            );
                            ui.selectable_value(
                                &mut c.google_auth,
                                GoogleAuth::PublicApiKey,
                                "Public calendar API key",
                            );
                        });
                    ui.end_row();
                    if c.google_auth == GoogleAuth::RefreshToken {
                        ui.label("OAuth client ID");
                        ui.add(crate::widgets::field(&mut c.client_id));
                        ui.end_row();
                        ui.label("Client secret env var");
                        ui.add(crate::widgets::field(&mut c.client_secret_env));
                        ui.end_row();
                    }
                }
                ui.label("Credential");
                ui.add(
                    crate::widgets::field(&mut self.calendar.credential)
                        .password(true)
                        .hint_text("Token or API key"),
                );
                ui.end_row();
                ui.label("Or credential env var");
                ui.add(crate::widgets::field(&mut c.credential_env));
                ui.end_row();
            });
        ui.checkbox(
            &mut self.calendar.remember_credential,
            "Remember this credential on this device",
        )
        .on_hover_text("Encrypted locally and excluded from portable backups");
        ui.small("Canvas: use a personal access token allowed by your school. Google private calendars require OAuth calendar-read access; API keys only work for public calendars. Refresh-token mode renews access before each sync.");
        if ui.button("Save connection").clicked() {
            match self.calendar.editing.validate() {
                Ok(()) => {
                    let value = self.calendar.editing.clone();
                    let scope = value.scope();
                    let credential = std::mem::take(&mut self.calendar.credential);
                    if self.calendar.remember_credential && !credential.is_empty() {
                        self.calendar
                            .remembered_credentials
                            .insert(scope.clone(), credential.clone());
                    } else {
                        self.calendar.remembered_credentials.remove(&scope);
                    }
                    if credential.is_empty() {
                        self.calendar.session_credentials.remove(&scope);
                    } else {
                        self.calendar
                            .session_credentials
                            .insert(scope.clone(), credential);
                    }
                    if let Some(c) = self.calendar.saved.iter_mut().find(|c| c.scope() == scope) {
                        *c = value;
                    } else {
                        self.calendar.saved.push(value);
                    }
                    self.save_connections();
                    self.calendar.editing = Connection::default();
                    self.calendar.remember_credential = false;
                }
                Err(e) => self.fail(e.to_string()),
            }
        }
        ui.separator();
        let auto_changed = ui
            .checkbox(
                &mut self.calendar.auto_sync,
                "Sync saved connections every 15 minutes while this app is open",
            )
            .changed();
        let alerts_changed = ui
            .checkbox(
                &mut self.calendar.desktop_alerts,
                "App and desktop warnings for deadlines and reminders within 24 hours",
            )
            .changed();
        if auto_changed || alerts_changed {
            self.save_connections();
        }
        if self.calendar.running {
            ui.spinner();
            ui.label("Syncing…");
        }
        if !self.calendar.result.is_empty() {
            ui.label(&self.calendar.result);
        }
    }
    pub fn restore_calendar_settings(&mut self, settings: CalendarSettings) {
        self.calendar.settings_busy = false;
        if !settings.preferences.is_empty() {
            match serde_json::from_str::<Preferences>(&settings.preferences).or_else(|_| {
                serde_json::from_str::<Vec<Connection>>(&settings.preferences).map(|profiles| {
                    Preferences {
                        profiles,
                        ..Default::default()
                    }
                })
            }) {
                Ok(preferences) => {
                    self.calendar.saved = preferences.profiles;
                    self.calendar.auto_sync = preferences.auto_sync;
                    self.calendar.desktop_alerts = preferences.desktop_alerts;
                }
                Err(_) => self.fail("Could not read saved calendar preferences"),
            }
        }
        self.calendar.session_credentials = settings.credentials.clone();
        self.calendar.remembered_credentials = settings.credentials;
        if settings.credentials_unavailable {
            self.calendar.result = "Saved credentials could not be opened on this device. Re-enter the affected credentials before syncing.".into();
        }
    }

    fn save_connections(&mut self) {
        let preferences = Preferences {
            profiles: self.calendar.saved.clone(),
            auto_sync: self.calendar.auto_sync,
            desktop_alerts: self.calendar.desktop_alerts,
        };
        if let Ok(preferences) = serde_json::to_string(&preferences) {
            let command = Command::SaveCalendarSettings(CalendarSettings {
                preferences,
                credentials: self.calendar.remembered_credentials.clone(),
                ..Default::default()
            });
            self.calendar.settings_busy = self.worker.commands.send(command).is_ok();
            if !self.calendar.settings_busy {
                self.fail("Workspace worker stopped before saving calendar settings");
            }
        }
    }
    fn sync_connections(&mut self, connections: Vec<Connection>, ctx: &egui::Context) {
        if self.calendar.running {
            return;
        }
        self.calendar.running = true;
        self.calendar.last_sync = Instant::now();
        let credentials = self.calendar.session_credentials.clone();
        let (tx, rx) = mpsc::channel();
        self.calendar.rx = Some(rx);
        let wake = ctx.clone();
        thread::spawn(move || {
            for c in connections {
                let result = focusflow_integrations::sync(
                    &c,
                    credentials
                        .get(&c.scope())
                        .map(String::as_str)
                        .unwrap_or(""),
                )
                .map(|items| (c.scope(), items))
                .map_err(|e| format!("{}: {e}", c.name));
                let _ = tx.send(result);
                wake.request_repaint();
            }
        });
    }
    pub fn poll_connections(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.calendar.rx {
            loop {
                match rx.try_recv() {
                    Ok(Ok((scope, items))) => {
                        self.calendar.result = format!(
                            "Received {} deadlines; applying verified batch",
                            items.len()
                        );
                        self.send(Command::ImportDeadlines { scope, items });
                    }
                    Ok(Err(error)) => {
                        self.calendar.result = error;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.calendar.running = false;
                        self.calendar.rx = None;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        if !self.calendar.running
            && self.calendar.auto_sync
            && !self.calendar.saved.is_empty()
            && self.calendar.last_sync.elapsed() > Duration::from_secs(900)
        {
            self.sync_connections(self.calendar.saved.clone(), ctx);
        }
        if self.calendar.desktop_alerts
            && self.calendar.last_alert_check.elapsed() > Duration::from_secs(30)
        {
            self.calendar.last_alert_check = Instant::now();
            let now = chrono::Utc::now();
            let deadlines = self.workspace.deadlines.iter().map(|item| {
                (
                    format!("deadline:{}", item.id),
                    &item.title,
                    &item.end,
                    item.due_at(),
                )
            });
            let reminders = self
                .workspace
                .reminders
                .iter()
                .filter(|item| !item.completed)
                .map(|item| {
                    (
                        format!("reminder:{}", item.id),
                        &item.title,
                        &item.due_date,
                        item.due_at(),
                    )
                });
            let mut alerts = Vec::new();
            for (id, title, due, at) in deadlines.chain(reminders) {
                let Some(at) = at else {
                    continue;
                };
                let remaining = (at - now).num_seconds();
                if !(0..=86_400).contains(&remaining) {
                    continue;
                }
                let key = format!(
                    "{}:{}:{}",
                    id,
                    due,
                    if remaining <= 3600 { "hour" } else { "day" }
                );
                if self.calendar.alerted.insert(key) {
                    alerts.push((title.clone(), due.clone()));
                }
            }
            if let [(title, due)] = alerts.as_slice() {
                self.info(format!("{title} · due {due}"));
            } else if !alerts.is_empty() {
                self.info(format!(
                    "{} deadlines and reminders are coming up",
                    alerts.len()
                ));
            }
            if !alerts.is_empty() {
                thread::spawn(move || {
                    for (title, due) in alerts {
                        let _ = notify_rust::Notification::new()
                            .summary(&title)
                            .body(&format!("Due {due}"))
                            .appname("FocusFlow")
                            .show();
                    }
                });
            }
        }
        ctx.request_repaint_after(Duration::from_secs(30));
    }
}
