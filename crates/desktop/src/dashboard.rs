use crate::{
    app::{App, Page},
    theme,
    widgets::{Icon, icon_button},
};
use chrono::{Datelike, Duration as Days, Local, NaiveDate, Utc};
use eframe::egui::{self, Color32, RichText};
use focusflow_application::Command;
use focusflow_domain::*;
use std::time::{Duration, Instant};
impl App {
    pub fn cycle_theme(&mut self, ctx: &egui::Context) {
        self.theme_index = (self.theme_index + 1) % theme::themes().len();
        theme::apply(ctx, self.theme_index);
        self.send(Command::SetSetting {
            key: "ui.theme".into(),
            value: theme::themes()[self.theme_index].name.clone(),
        });
    }
    pub fn workspace_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("workspace_header")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(16)
                    .stroke(egui::Stroke::new(
                        1.0f32,
                        ctx.style().visuals.widgets.noninteractive.bg_stroke.color,
                    )),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if icon_button(ui, Icon::Back, "Back to Focus").clicked() {
                        self.page = Page::Home;
                    }
                    if matches!(self.page, Page::Notes | Page::Graph) {
                        if icon_button(ui, Icon::Folder, "Toggle folders").clicked() {
                            self.folders_open = !self.folders_open;
                        }
                        if icon_button(ui, Icon::File, "Toggle note list").clicked() {
                            self.notes_open = !self.notes_open;
                        }
                    }
                    ui.label(theme::display(
                        match self.page {
                            Page::Notes | Page::Graph => "NOTES",
                            Page::Canvas => "CANVAS",
                            Page::Study | Page::Learning => "STUDY",
                            Page::Diagrams => "DIAGRAMS",
                            Page::Tasks => "TASKS",
                            Page::Sharing => "CONTINUITY",
                            Page::Plugins => "PLUGINS",
                            _ => "SETTINGS",
                        },
                        36.,
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.page == Page::Notes && ui.button("+ New Note").clicked() {
                            self.open_note(0);
                        }
                        if icon_button(ui, Icon::Theme, "Cycle theme").clicked() {
                            self.cycle_theme(ctx);
                        }
                        ui.menu_button("•••", |ui| {
                            self.tools_menu(ui);
                        });
                        if icon_button(ui, Icon::Graph, "Graph view").clicked() {
                            self.page = if self.page == Page::Graph {
                                Page::Notes
                            } else {
                                Page::Graph
                            };
                        }
                        if icon_button(ui, Icon::Search, "Search notes / commands").clicked() {
                            self.palette = true;
                        }
                        if ui.button("AI").clicked() {
                            self.assistant.open = !self.assistant.open;
                        }
                    });
                });
            });
    }
    fn tools_menu(&mut self, ui: &mut egui::Ui) {
        for (label, page) in [
            ("Study & research", Page::Learning),
            ("Active recall", Page::Study),
            ("Canvas", Page::Canvas),
            ("ASCII diagrams", Page::Diagrams),
            ("Tasks", Page::Tasks),
            ("Share & backups", Page::Sharing),
            ("Plugins", Page::Plugins),
            ("Connections & settings", Page::Settings),
        ] {
            if ui.button(label).clicked() {
                self.page = page;
                ui.close();
            }
        }
        if ui.button("Daily note").clicked() {
            let title = format!("Daily {}", Local::now().format("%Y-%m-%d"));
            if let Some(n) = self.workspace.notes.iter().find(|n| n.title == title) {
                self.open_note(n.id);
            } else if !self.dirty() {
                self.open_note(0);
                self.editor.title = title;
                self.editor.content = "## Focus\n- \n\n## Notes\n\n## Tasks\n- [ ] ".into();
            }
            ui.close();
        }
    }
    pub fn home(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let padding = if width >= 1200. {
            64.
        } else if width >= 768. {
            48.
        } else {
            24.
        };
        egui::ScrollArea::vertical().id_salt("dashboard").auto_shrink([false,false]).show(ui,|ui|{
            egui::Frame::new().inner_margin(egui::Margin::same(padding as i8)).show(ui,|ui|{
                let mut job=egui::text::LayoutJob::default();job.append("FOCUS",0.,egui::TextFormat{font_id:egui::FontId::new(if width>=1200.{128.}else{96.},egui::FontFamily::Name("Display".into())),extra_letter_spacing:-6.4,color:ui.visuals().text_color(),..Default::default()});
                if ui.add(egui::Label::new(job).sense(egui::Sense::click())).on_hover_text("Open Notes").clicked(){self.page=Page::Notes;}
                ui.horizontal(|ui|{ui.label(theme::accent("Track your productivity",24.).color(ui.visuals().weak_text_color()));ui.add_space(6.);if ui.add(egui::Button::new(RichText::new("—  O P E N  N O T E S  ↗").size(10.)).frame(false)).clicked(){self.page=Page::Notes;}});
                ui.add_space(40.);
                let available=ui.available_width();
                if available>=850.{
                    let left=(available-24.)*5./12.;let right=available-left-24.;
                    ui.horizontal_top(|ui|{
                        ui.spacing_mut().item_spacing.x=24.;
                        ui.allocate_ui_with_layout(egui::vec2(left,922.),egui::Layout::top_down(egui::Align::Min),|ui|{ui.set_width(left);self.timer_card(ui);ui.add_space(16.);self.clock_card(ui);ui.add_space(16.);self.audio_card(ui);});
                        ui.allocate_ui_with_layout(egui::vec2(right,922.),egui::Layout::top_down(egui::Align::Min),|ui|{ui.set_width(right);self.task_card(ui,376.);ui.add_space(16.);self.reminder_card(ui,376.);ui.add_space(16.);self.stats_cards(ui);});
                    });
                }else{self.timer_card(ui);ui.add_space(16.);self.clock_card(ui);ui.add_space(16.);self.task_card(ui,300.);ui.add_space(16.);self.reminder_card(ui,260.);ui.add_space(16.);self.stats_cards(ui);}
                ui.add_space(24.);self.activity_grid(ui);ui.add_space(12.);
                theme::card(ui,16).show(ui,|ui|{ui.set_width(ui.available_width());ui.horizontal(|ui|{
                    ui.vertical(|ui|{ui.strong("Study schedule");let due=self.workspace.cards.iter().filter(|c|chrono::DateTime::parse_from_rfc3339(&c.due_at).map(|d|d<=Utc::now()).unwrap_or(false)).count();let today=Local::now().format("%Y-%m-%d").to_string();let steps:Vec<_>=self.workspace.study_steps.iter().filter(|s|!s.completed&&s.date<=today).collect();ui.label(RichText::new(format!("{due} recall cards due · {} study blocks due · {} planned minutes",steps.len(),steps.iter().map(|s|s.minutes).sum::<i64>())).size(12.).color(ui.visuals().weak_text_color()));});
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.link("Backups & sync").clicked(){self.page=Page::Sharing;}
if ui.link("Workspaces").clicked(){self.page=Page::Learning;}
if ui.link("Review cards").clicked(){self.page=Page::Study;}
if ui.link("Study next").on_hover_text("Open the earliest unfinished study block due today; otherwise review due recall cards").clicked(){
    let today=Local::now().format("%Y-%m-%d").to_string();
    if let Some(step)=self.workspace.study_steps.iter().filter(|s|!s.completed && s.date<=today).min_by_key(|s|&s.date) {
        self.learning.selected=step.workspace_id.clone();self.learning.tab=1;self.page=Page::Learning;
        self.send(Command::ProjectNotes(self.learning.selected.clone()));
    } else if self.workspace.cards.iter().any(|c|chrono::DateTime::parse_from_rfc3339(&c.due_at).is_ok_and(|d|d<=Utc::now())) {
        self.page=Page::Study;
    } else {self.learning.tab=1;self.page=Page::Learning;}
}});
                });});
                ui.add_space(48.);ui.separator();ui.add_space(16.);ui.horizontal(|ui|{
                    ui.label(RichText::new("Built with intention. Stay focused.").color(ui.visuals().weak_text_color()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if icon_button(ui,Icon::Help,"Commands and shortcuts").clicked(){self.palette=true;}
if icon_button(ui,Icon::Theme,"Cycle theme").clicked(){self.cycle_theme(ui.ctx());}ui.menu_button("Tools",|ui|self.tools_menu(ui));if ui.button("Ask AI").clicked(){self.assistant.open=true;}});
                });
            });
        });
    }
    fn timer_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, 32).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(228.);
            ui.horizontal(|ui| {
                theme::tracking(ui, "SESSION TIMER", 12., 1.2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8., 8.), egui::Sense::hover());
                    ui.painter().circle_filled(
                        r.center(),
                        4.,
                        if self.timer_started.is_some() {
                            Color32::from_rgb(34, 197, 94)
                        } else {
                            ui.visuals().weak_text_color()
                        },
                    );
                });
            });
            let elapsed =
                self.timer_elapsed + self.timer_started.map(|t| t.elapsed()).unwrap_or_default();
            let seconds = elapsed.as_secs();
            if let Some(project) = self
                .workspace
                .projects
                .iter()
                .find(|p| Some(&p.id) == self.timer_workspace.as_ref())
            {
                ui.label(RichText::new(&project.name).small());
            }
            ui.add_space(23.);
            ui.label(theme::display(
                format!(
                    "{:02}:{:02}:{:02}",
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60
                ),
                72.,
            ));
            ui.add_space(30.);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 120.).max(100.);
                let label = if self.timer_started.is_some() {
                    "Ⅱ   PAUSE"
                } else {
                    "▷   START"
                };
                if ui
                    .add_enabled(
                        !self.session_saving,
                        egui::Button::new(RichText::new(label).size(14.))
                            .min_size(egui::vec2(w, 48.)),
                    )
                    .clicked()
                {
                    if let Some(start) = self.timer_started.take() {
                        self.timer_elapsed += start.elapsed();
                    } else {
                        self.timer_started = Some(Instant::now());
                    }
                }
                if ui
                    .add_enabled_ui(seconds > 0 && !self.session_saving, |ui| {
                        let r = icon_button(ui, Icon::Save, "Save focus session");
                        r.clicked()
                    })
                    .inner
                {
                    if let Some(start) = self.timer_started.take() {
                        self.timer_elapsed += start.elapsed();
                    }
                    self.session_saving = true;
                    self.send(Command::SaveSession {
                        seconds: seconds.min(86400) as i64,
                        workspace: self.timer_workspace.clone(),
                    });
                }
                if !self.session_saving && icon_button(ui, Icon::Reset, "Reset timer").clicked() {
                    self.timer_workspace = None;
                    self.timer_started = None;
                    self.timer_elapsed = Duration::ZERO;
                }
            });
        });
    }
    fn clock_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui,24).show(ui,|ui|{
            ui.set_width(ui.available_width());ui.set_min_height(310.);
            ui.horizontal(|ui|{theme::tracking(ui,"CURRENT TIME",12.,1.2);ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{theme::tracking(ui,&format!("{} UPCOMING",self.workspace.deadlines.len()),10.,1.);});});
            ui.add_space(10.);ui.label(theme::display(Local::now().format("%H:%M").to_string(),48.));ui.label(theme::accent(Local::now().format("%A, %B %-d").to_string(),18.).color(ui.visuals().weak_text_color()));
            ui.add_space(12.);ui.separator();ui.horizontal(|ui|{theme::tracking(ui,"END DATES",10.,1.);ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.add(egui::Button::new("Connections").frame(false)).clicked(){self.calendar.open=true;}});});
            egui::ScrollArea::vertical().id_salt("end_dates").max_height(132.).show(ui,|ui|{
                if self.workspace.deadlines.is_empty(){ui.add_space(26.);ui.label(RichText::new("No upcoming dates. Add a connection to import your calendar and assignments.").size(12.).color(ui.visuals().weak_text_color()));}
                for deadline in self.workspace.deadlines.clone().into_iter().filter(|d|d.due_at().is_some_and(|at|at>Utc::now()-Days::days(7))).take(50){
                    let delta=deadline.due_at().map(|at|at-Utc::now()).unwrap_or_default();let when=if delta.num_seconds()<0{"Overdue".into()}else if delta.num_hours()<24{format!("Due in {}h",delta.num_hours().max(1))}else{format!("Due in {}d",delta.num_days())};
                    let color=if delta.num_hours()<24{Color32::from_rgb(180,65,45)}else{ui.visuals().text_color()};
                    if ui.add(egui::Button::new(RichText::new(format!("{}  ·  {}",deadline.title,when)).size(12.).color(color)).frame(false)).clicked(){self.selected_date=Some(deadline.due_at().unwrap().with_timezone(&Local).format("%Y-%m-%d").to_string());}
                    ui.label(RichText::new(&deadline.context).size(10.).color(ui.visuals().weak_text_color()));
                }
            });
        });
    }
    fn audio_card(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, 16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(186.);
            ui.horizontal(|ui| {
                theme::tracking(ui, "AUDIO VISUALIZER", 12., 1.2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        if self.audio.running() {
                            Icon::Pause
                        } else {
                            Icon::Play
                        },
                        "Start / stop audio input",
                    )
                    .clicked()
                    {
                        if self.audio.running() {
                            self.audio.stop();
                        } else if let Err(e) = self.audio.start() {
                            self.audio.error = e.to_string();
                        }
                    }
                    if ui
                        .small_button(if self.audio.fire { "Bars" } else { "ASCII" })
                        .clicked()
                    {
                        self.audio.fire = !self.audio.fire;
                    }
                    if icon_button(ui, Icon::Settings, "Audio input settings").clicked() {
                        self.page = Page::Settings;
                    }
                });
            });
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 135.), egui::Sense::hover());
            if self.audio.running() {
                let values = self.audio.spectrum();
                let width = rect.width() / 32.;
                for (i, v) in values.iter().enumerate() {
                    if self.audio.fire {
                        for y in 0..(*v * 10.) as usize {
                            ui.painter().text(
                                egui::pos2(
                                    rect.left() + i as f32 * width,
                                    rect.bottom() - y as f32 * 12.,
                                ),
                                egui::Align2::CENTER_BOTTOM,
                                if y % 2 == 0 { "*" } else { "#" },
                                egui::FontId::monospace(12.),
                                ui.visuals().hyperlink_color,
                            );
                        }
                    } else {
                        let bar = egui::Rect::from_min_max(
                            egui::pos2(
                                rect.left() + i as f32 * width,
                                rect.bottom() - v * rect.height(),
                            ),
                            egui::pos2(rect.left() + (i + 1) as f32 * width - 3., rect.bottom()),
                        );
                        ui.painter()
                            .rect_filled(bar, 0., ui.visuals().hyperlink_color);
                    }
                }
                ui.ctx().request_repaint_after(Duration::from_millis(40));
            } else {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Click play to visualize your selected audio input",
                    egui::FontId::proportional(12.),
                    ui.visuals().weak_text_color(),
                );
            }
            if !self.audio.error.is_empty() {
                ui.colored_label(Color32::from_rgb(180, 65, 45), &self.audio.error);
            }
        });
    }
    fn task_card(&mut self, ui: &mut egui::Ui, height: f32) {
        theme::card(ui, 24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(height - 50.);
            ui.horizontal(|ui| {
                theme::tracking(ui, "TODAY'S TASKS", 12., 1.2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Expand, "Manage tasks").clicked() {
                        self.page = Page::Tasks;
                    }
                    ui.label(
                        RichText::new(format!(
                            "{}/{}",
                            self.workspace.tasks.iter().filter(|t| t.completed).count(),
                            self.workspace.tasks.len()
                        ))
                        .size(12.)
                        .color(ui.visuals().weak_text_color()),
                    );
                });
            });
            ui.add_space(4.);
            ui.horizontal(|ui| {
                ui.add(
                    egui::Button::new(
                        RichText::new(format!("All · {}", self.workspace.tasks.len())).size(11.),
                    )
                    .selected(true)
                    .corner_radius(20),
                );
            });
            egui::ScrollArea::vertical()
                .id_salt("dashboard_tasks")
                .max_height(height - 160.)
                .show(ui, |ui| {
                    ui.set_min_height(height - 160.);
                    if self.workspace.tasks.is_empty() {
                        ui.add_space(28.);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("No tasks yet").color(ui.visuals().weak_text_color()),
                            );
                        });
                    }
                    for mut task in self.workspace.tasks.clone().into_iter().take(100) {
                        if ui.checkbox(&mut task.completed, &task.title).changed() {
                            self.send(Command::SaveTask(task));
                        }
                    }
                });
            ui.horizontal(|ui| {
                let response = ui.add_sized(
                    [ui.available_width() - 80., 38.],
                    egui::TextEdit::singleline(&mut self.task.title).hint_text("Quick add task…"),
                );
                if icon_button(ui, Icon::Plus, "Add task").clicked()
                    || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.send(Command::SaveTask(self.task.clone()));
                    self.task.title.clear();
                }
                if icon_button(ui, Icon::Settings, "Task options").clicked() {
                    self.page = Page::Tasks;
                }
            });
        });
    }
    fn reminder_card(&mut self, ui: &mut egui::Ui, height: f32) {
        theme::card(ui, 24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(height - 50.);
            ui.horizontal(|ui| {
                theme::tracking(ui, "REMINDERS", 12., 1.2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}/{}",
                            self.workspace
                                .reminders
                                .iter()
                                .filter(|r| r.completed)
                                .count(),
                            self.workspace.reminders.len()
                        ))
                        .size(12.)
                        .color(ui.visuals().weak_text_color()),
                    );
                });
            });
            egui::ScrollArea::vertical()
                .id_salt("dashboard_reminders")
                .max_height(height - 126.)
                .show(ui, |ui| {
                    ui.set_min_height(height - 126.);
                    if self.workspace.reminders.is_empty() {
                        ui.add_space(32.);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("No upcoming reminders")
                                    .color(ui.visuals().weak_text_color()),
                            );
                        });
                    }
                    for mut r in self.workspace.reminders.clone() {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut r.completed, &r.title).changed() {
                                self.send(Command::SaveReminder(r.clone()));
                            }
                            ui.label(
                                RichText::new(&r.due_date)
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            );
                        });
                    }
                });
            if ui
                .add_sized(
                    [ui.available_width(), 36.],
                    egui::Button::new("+  Add Reminder"),
                )
                .clicked()
            {
                self.reminder_open = true;
            }
        });
    }
    fn stats_cards(&self, ui: &mut egui::Ui) {
        let today = Local::now().date_naive();
        let today_key = today.to_string();
        let week = (today - Days::days(today.weekday().num_days_from_sunday() as i64)).to_string();
        let today_minutes = self
            .workspace
            .activity
            .iter()
            .find(|d| d.date == today_key)
            .map(|d| d.minutes)
            .unwrap_or(0);
        let week_count: i64 = self
            .workspace
            .activity
            .iter()
            .filter(|d| d.date >= week && d.date <= today_key)
            .map(|d| d.sessions)
            .sum();
        let mut streak = 0;
        while self
            .workspace
            .activity
            .iter()
            .any(|d| d.date == (today - Days::days(streak)).to_string() && d.sessions > 0)
        {
            streak += 1;
        }
        let average = if self.workspace.sessions > 0 {
            self.workspace.focus_minutes / self.workspace.sessions
        } else {
            0
        };
        ui.columns(4, |cols| {
            for (col, (label, value, sub)) in cols.iter_mut().zip([
                (
                    "TODAY",
                    format!("{}h {}m", today_minutes / 60, today_minutes % 60),
                    "focused",
                ),
                ("SESSIONS", week_count.to_string(), "this week"),
                ("STREAK", streak.to_string(), "days"),
                ("AVERAGE", format!("{average}m"), "per session"),
            ]) {
                theme::card(col, 16).show(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(88.);
                    theme::tracking(ui, label, 10., 1.);
                    ui.add_space(3.);
                    ui.label(theme::display(value, 30.));
                    ui.label(
                        RichText::new(sub)
                            .size(12.)
                            .color(ui.visuals().weak_text_color()),
                    );
                });
            }
        });
    }
    fn activity_grid(&mut self, ui: &mut egui::Ui) {
        theme::card(ui, 24).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::tracking(ui, "ACTIVITY", 12., 1.2);
                ui.add_space(100.);
                if ui.small_button("‹").clicked() {
                    self.activity_year -= 1;
                }
                ui.label(self.activity_year.to_string());
                if ui.small_button("›").clicked() {
                    self.activity_year += 1;
                }
            });
            ui.add_space(20.);
            let cols = if ui.available_width() > 900. { 6 } else { 3 };
            let months = [
                "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
            ];
            for row in 0..12 / cols {
                ui.columns(cols, |columns| {
                    for (i, col) in columns.iter_mut().enumerate() {
                        let month = row * cols + i + 1;
                        theme::tracking(col, months[month - 1], 11., 1.2);
                        let (rect, _) =
                            col.allocate_exact_size(egui::vec2(108., 80.), egui::Sense::hover());
                        if let Some(first) =
                            NaiveDate::from_ymd_opt(self.activity_year, month as u32, 1)
                        {
                            for day in 0..31 {
                                let date = first + Days::days(day);
                                if date.month() != month as u32 {
                                    break;
                                }
                                let offset = day + first.weekday().num_days_from_sunday() as i64;
                                let x = offset / 7;
                                let y = offset % 7;
                                let key = date.to_string();
                                let minutes = self
                                    .workspace
                                    .activity
                                    .iter()
                                    .find(|d| d.date == key)
                                    .map(|d| d.minutes)
                                    .unwrap_or(0);
                                let theme = &theme::themes()[self.theme_index];
                                let color = if minutes == 0 {
                                    theme.color("muted")
                                } else {
                                    theme.color(if minutes < 30 {
                                        "contribution-low"
                                    } else if minutes < 90 {
                                        "contribution-medium"
                                    } else if minutes < 180 {
                                        "contribution-high"
                                    } else {
                                        "contribution-max"
                                    })
                                };
                                let cell = egui::Rect::from_min_size(
                                    rect.min + egui::vec2(x as f32 * 16., y as f32 * 11.),
                                    egui::vec2(12., 8.),
                                );
                                col.painter().rect_filled(cell, 0., color);
                                let response = col
                                    .interact(
                                        cell,
                                        egui::Id::new(("day", &key)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_text(format!("{key}: {minutes} focused minutes"));
                                if response.clicked() {
                                    self.selected_date = Some(key);
                                }
                            }
                        }
                    }
                });
                ui.add_space(12.);
            }
        });
    }
    pub fn dashboard_dialogs(&mut self, ctx: &egui::Context) {
        if self.reminder_open {
            let mut open = true;
            egui::Window::new("Add reminder")
                .open(&mut open)
                .default_width(430.)
                .show(ctx, |ui| {
                    ui.text_edit_singleline(&mut self.reminder.title);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.reminder.due_date)
                            .hint_text("Due date: YYYY-MM-DD"),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut self.reminder.description)
                            .hint_text("Details"),
                    );
                    if ui.button("Save reminder").clicked() {
                        self.send(Command::SaveReminder(self.reminder.clone()));
                        self.reminder = Reminder::default();
                        self.reminder_open = false;
                    }
                });
            if !open {
                self.reminder_open = false;
            }
        }
        if let Some(date) = self.selected_date.clone() {
            let mut open = true;
            egui::Window::new(format!("Activity · {date}"))
                .open(&mut open)
                .default_width(550.)
                .show(ctx, |ui| {
                    let minutes = self
                        .workspace
                        .activity
                        .iter()
                        .find(|d| d.date == date)
                        .map(|d| d.minutes)
                        .unwrap_or(0);
                    ui.heading(format!("{minutes} focused minutes"));
                    for d in self.workspace.deadlines.iter().filter(|d| {
                        d.due_at().is_some_and(|t| {
                            t.with_timezone(&Local).format("%Y-%m-%d").to_string() == date
                        })
                    }) {
                        ui.separator();
                        ui.strong(&d.title);
                        ui.label(format!("{} · {}", d.context, d.end));
                        if let Some(url) = &d.url {
                            ui.hyperlink_to("Open source", url);
                        }
                    }
                    for r in self
                        .workspace
                        .reminders
                        .iter()
                        .filter(|r| r.due_date.starts_with(&date))
                    {
                        ui.label(format!("Reminder: {}", r.title));
                    }
                });
            if !open {
                self.selected_date = None;
            }
        }
        if self.calendar.open {
            let mut open = true;
            egui::Window::new("Calendar & assignment connections")
                .open(&mut open)
                .default_width(620.)
                .show(ctx, |ui| self.connection_settings(ui));
            self.calendar.open = open;
        }
    }
}
