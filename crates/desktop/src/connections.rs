use crate::app::App;
use eframe::egui;
use focusflow_application::Command;
use focusflow_domain::Deadline;
use focusflow_integrations::{Connection, GoogleAuth, Provider};
use std::{
    collections::{BTreeMap, HashSet},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
type SyncResult = Result<(String, Vec<Deadline>), String>;
pub struct Connections {
    pub open: bool,
    pub saved: Vec<Connection>,
    pub editing: Connection,
    pub credential: String,
    pub session_credentials: BTreeMap<String, String>,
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
                ui.text_edit_singleline(&mut c.name);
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
                        egui::TextEdit::singleline(&mut c.base_url)
                            .hint_text("https://school.instructure.com"),
                    );
                    ui.end_row();
                } else {
                    ui.label("Calendar ID");
                    ui.text_edit_singleline(&mut c.calendar_id);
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
                        ui.text_edit_singleline(&mut c.client_id);
                        ui.end_row();
                        ui.label("Client secret env var");
                        ui.text_edit_singleline(&mut c.client_secret_env);
                        ui.end_row();
                    }
                }
                ui.label("Session credential");
                ui.add(
                    egui::TextEdit::singleline(&mut self.calendar.credential)
                        .password(true)
                        .hint_text("Token / key; kept in memory only"),
                );
                ui.end_row();
                ui.label("Or credential env var");
                ui.text_edit_singleline(&mut c.credential_env);
                ui.end_row();
            });
        ui.small("Canvas: use a personal access token allowed by your school. Google private calendars require OAuth calendar-read access; API keys only work for public calendars. Refresh-token mode renews access before each sync.");
        if ui.button("Save connection").clicked() {
            match self.calendar.editing.validate() {
                Ok(()) => {
                    let value = self.calendar.editing.clone();
                    let scope = value.scope();
                    if !self.calendar.credential.is_empty() {
                        self.calendar
                            .session_credentials
                            .insert(scope.clone(), std::mem::take(&mut self.calendar.credential));
                    }
                    if let Some(c) = self.calendar.saved.iter_mut().find(|c| c.scope() == scope) {
                        *c = value;
                    } else {
                        self.calendar.saved.push(value);
                    }
                    self.save_connections();
                    self.calendar.editing = Connection::default();
                    self.info("Connection saved. Sync to import deadlines.");
                }
                Err(e) => self.fail(e.to_string()),
            }
        }
        ui.separator();
        ui.checkbox(
            &mut self.calendar.auto_sync,
            "Sync saved connections every 15 minutes while this app is open",
        );
        ui.checkbox(
            &mut self.calendar.desktop_alerts,
            "Desktop warnings for deadlines within 24 hours (while app is running)",
        );
        if self.calendar.running {
            ui.spinner();
            ui.label("Syncing…");
        }
        if !self.calendar.result.is_empty() {
            ui.label(&self.calendar.result);
        }
    }
    fn save_connections(&self) {
        if let Ok(value) = serde_json::to_string(&self.calendar.saved) {
            self.send(Command::SetSetting {
                key: "calendar.connections".into(),
                value,
            });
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
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        if !self.calendar.running
            && self.calendar.auto_sync
            && self.calendar.last_sync.elapsed() > Duration::from_secs(900)
        {
            self.sync_connections(self.calendar.saved.clone(), ctx);
        }
        if self.calendar.desktop_alerts
            && self.calendar.last_alert_check.elapsed() > Duration::from_secs(30)
        {
            self.calendar.last_alert_check = Instant::now();
            let now = chrono::Utc::now();
            for d in &self.workspace.deadlines {
                let Some(at) = d.due_at() else {
                    continue;
                };
                let hours = (at - now).num_hours();
                if !(0..=24).contains(&hours) {
                    continue;
                }
                let key = format!(
                    "{}:{}:{}",
                    d.id,
                    d.end,
                    if hours <= 1 { "hour" } else { "day" }
                );
                if self.calendar.alerted.insert(key) {
                    let title = d.title.clone();
                    let body = format!("{} · due {}", d.context, d.end);
                    thread::spawn(move || {
                        let _ = notify_rust::Notification::new()
                            .summary(&title)
                            .body(&body)
                            .appname("FocusFlow")
                            .show();
                    });
                }
            }
        }
        ctx.request_repaint_after(Duration::from_secs(30));
    }
}
