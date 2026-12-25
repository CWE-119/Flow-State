//! Settings: a sidebar of sections and cards of labelled rows. Each row says what the
//! option does, and the control sits on the right.
use crate::{
    app::App,
    local_ai::{self, Status},
    theme,
    views::SettingsSection,
    widgets::{self, Icon},
};
use eframe::egui::{self, Align, Layout, RichText};
use flowstate_ai::{Protocol, Provider};
use flowstate_application::Command;

pub const FONT_SETTING: &str = "ui.editor.font";

struct Section {
    id: SettingsSection,
    icon: Icon,
    title: &'static str,
    blurb: &'static str,
    keywords: &'static str,
}

const SECTIONS: &[Section] = &[
    Section {
        id: SettingsSection::Appearance,
        icon: Icon::Highlight,
        title: "Appearance",
        blurb: "Theme and colours",
        keywords: "theme colour color dark light palette omarchy system",
    },
    Section {
        id: SettingsSection::Notes,
        icon: Icon::File,
        title: "Notes",
        blurb: "Paper, type and headings",
        keywords: "highlight headings bullets paper lined grid dots reader colour pattern page design font tables grain cornell graph millimetre",
    },
    Section {
        id: SettingsSection::Editor,
        icon: Icon::Pen,
        title: "Editor",
        blurb: "Text size and Vim",
        keywords: "font size vim keys bindings keyboard editor",
    },
    Section {
        id: SettingsSection::Ai,
        icon: Icon::Sparkle,
        title: "AI",
        blurb: "Offline AI and connections",
        keywords: "ai local offline ollama model handwriting vision openai anthropic key provider assistant",
    },
    Section {
        id: SettingsSection::Calendars,
        icon: Icon::Calendar,
        title: "Calendars",
        blurb: "Canvas and Google deadlines",
        keywords: "calendar canvas google deadline sync token",
    },
    Section {
        id: SettingsSection::Audio,
        icon: Icon::Speaker,
        title: "Audio",
        blurb: "Visualizer input",
        keywords: "audio microphone input device visualizer",
    },
    Section {
        id: SettingsSection::Updates,
        icon: Icon::History,
        title: "Updates & data",
        blurb: "Notes folder, storage, version",
        keywords: "update version release database path backup shortcuts commands folder files markdown sync storage space history size obsidian vault",
    },
];

/// A titled card that groups related rows.
pub(crate) fn group(ui: &mut egui::Ui, title: &str, blurb: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.);
    theme::card(ui, 16).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).strong().size(15.));
        if !blurb.is_empty() {
            ui.label(RichText::new(blurb).small().weak());
        }
        ui.add_space(8.);
        add(ui);
    });
    ui.add_space(10.);
}

/// One option: what it is on the left, the control on the right.
pub(crate) fn row(ui: &mut egui::Ui, title: &str, hint: &str, control: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width();
    if width < 480. {
        ui.label(RichText::new(title).strong());
        if !hint.is_empty() {
            ui.add(egui::Label::new(RichText::new(hint).small().weak()).wrap());
        }
        ui.horizontal_wrapped(control);
        return;
    }
    ui.horizontal(|ui| {
        // One width for every label, so the controls line up down the card.
        let label = (width * 0.42).min(300.);
        let height = if hint.is_empty() { 18. } else { 35. };
        ui.allocate_ui_with_layout(
            egui::vec2(label, height),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(label);
                ui.spacing_mut().item_spacing.y = 2.;
                ui.label(RichText::new(title).strong());
                if !hint.is_empty() {
                    ui.add(egui::Label::new(RichText::new(hint).small().weak()).wrap());
                }
            },
        );
        ui.add_space(12.);
        ui.with_layout(Layout::left_to_right(Align::Center), control);
    });
}

fn divider(ui: &mut egui::Ui) {
    ui.add_space(6.);
    ui.separator();
    ui.add_space(6.);
}

/// A small coloured status dot followed by text.
fn status(ui: &mut egui::Ui, color: egui::Color32, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 10.), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.5, color);
        ui.label(text);
    });
}

fn badge(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(7, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(color));
        });
}

/// Ready-made connection settings, so users don't have to know base URLs.
const PRESETS: &[(&str, &str, Protocol, &str, &str)] = &[
    (
        "OpenAI",
        "https://api.openai.com/v1",
        Protocol::OpenAiCompatible,
        "gpt-4.1-mini",
        "OPENAI_API_KEY",
    ),
    (
        "Anthropic",
        "https://api.anthropic.com/v1",
        Protocol::Anthropic,
        "claude-sonnet-5-5",
        "ANTHROPIC_API_KEY",
    ),
    (
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        Protocol::OpenAiCompatible,
        "",
        "OPENROUTER_API_KEY",
    ),
    (
        "LM Studio (offline)",
        "http://127.0.0.1:1234/v1",
        Protocol::OpenAiCompatible,
        "",
        "",
    ),
    (
        "Ollama (custom)",
        "http://127.0.0.1:11434",
        Protocol::Ollama,
        "",
        "",
    ),
];

fn protocol_name(protocol: Protocol) -> &'static str {
    match protocol {
        Protocol::OpenAiCompatible => "OpenAI-compatible",
        Protocol::Ollama => "Ollama",
        Protocol::Anthropic => "Anthropic",
    }
}

fn host(base_url: &str) -> &str {
    base_url
        .split("://")
        .nth(1)
        .unwrap_or(base_url)
        .split('/')
        .next()
        .unwrap_or_default()
}

fn is_offline(provider: &Provider) -> bool {
    let host = host(&provider.base_url);
    let host = host.rsplit_once(':').map_or(host, |(name, _)| name);
    matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

#[derive(Default)]
pub struct SettingsState {
    pub search: String,
    /// The connection form is open (new or editing).
    pub editing_connection: bool,
    pub confirm_remove: Option<usize>,
    /// How the workspace file's space is used, once measured.
    pub usage: Option<flowstate_storage::Usage>,
    measuring: bool,
    pub confirm_compact: bool,
    /// The folder that holds every note as a file, if one was chosen.
    pub folder: Option<std::path::PathBuf>,
    pub folder_problem: Option<String>,
}

/// Shows a folder in the system's file manager.
fn open_folder(path: &std::path::Path) -> std::io::Result<()> {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|_| ())
}

impl App {
    pub fn settings(&mut self, ui: &mut egui::Ui) {
        let compact = ui.available_width() < 680.;
        if compact {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Settings").size(22.).strong());
                let current = SECTIONS
                    .iter()
                    .find(|s| s.id == self.settings_section)
                    .unwrap_or(&SECTIONS[0]);
                egui::ComboBox::from_id_salt("settings-section")
                    .width(180.)
                    .height(460.)
                    .selected_text(current.title)
                    .show_ui(ui, |ui| {
                        ui.set_width(220.);
                        self.settings_nav(ui, true);
                    });
            });
        }
        let full = ui.available_rect_before_wrap();
        let mut content = full;
        if !compact {
            let nav = egui::Rect::from_min_size(full.min, egui::vec2(220., full.height()));
            let mut nav_ui = ui.new_child(egui::UiBuilder::new().max_rect(nav));
            egui::ScrollArea::vertical()
                .id_salt("settings-nav")
                .show(&mut nav_ui, |ui| self.settings_nav(ui, false));
            ui.painter().vline(
                nav.right() + 8.,
                full.y_range(),
                egui::Stroke::new(1_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
            );
            content.min.x = nav.right() + 18.;
        }
        // Page design shows a sample beside its controls, or above them in a narrow window.
        if self.settings_section == SettingsSection::Notes {
            let mut sample = content;
            if content.width() >= 860. {
                sample.min.x = content.right() - (content.width() * 0.42).min(560.);
                content.max.x = sample.left() - 18.;
            } else {
                sample.max.y = sample.top() + (content.height() * 0.32).clamp(120., 230.);
                content.min.y = sample.bottom() + 10.;
            }
            self.page_sample(ui, sample);
        }
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(content));
        egui::ScrollArea::vertical()
            .id_salt(("settings", self.settings_section as u8))
            .auto_shrink([false, false])
            .show(&mut body, |ui| {
                let width = ui.available_width().min(760.);
                ui.set_max_width(width);
                let section = SECTIONS
                    .iter()
                    .find(|s| s.id == self.settings_section)
                    .unwrap_or(&SECTIONS[0]);
                ui.add_space(4.);
                if !compact {
                    ui.label(RichText::new(section.title).size(22.).strong());
                }
                ui.label(RichText::new(section.blurb).weak());
                ui.add_space(10.);
                match self.settings_section {
                    SettingsSection::Appearance => self.appearance_settings(ui),
                    SettingsSection::Notes => self.note_settings(ui),
                    SettingsSection::Editor => self.editor_settings(ui),
                    SettingsSection::Ai => self.ai_settings(ui),
                    SettingsSection::Calendars => group(
                        ui,
                        "Deadline sources",
                        "Import Canvas LMS work and Google Calendar events as deadlines.",
                        |ui| self.connection_settings(ui),
                    ),
                    SettingsSection::Audio => self.audio_settings(ui),
                    SettingsSection::Updates => self.data_settings(ui),
                }
                ui.add_space(24.);
            });
        ui.advance_cursor_after_rect(full);
    }

    fn settings_nav(&mut self, ui: &mut egui::Ui, compact: bool) {
        if !compact {
            ui.add_space(4.);
            ui.label(RichText::new("Settings").size(22.).strong());
            ui.add_space(8.);
        }
        ui.add(
            widgets::field(&mut self.settings_state.search)
                .hint_text("Search settings")
                .desired_width(ui.available_width() - 16.)
                .char_limit(40),
        );
        ui.add_space(8.);
        let query = self.settings_state.search.trim().to_lowercase();
        let matches: Vec<&Section> = SECTIONS
            .iter()
            .filter(|s| {
                query.is_empty()
                    || s.title.to_lowercase().contains(&query)
                    || s.keywords.contains(&query)
            })
            .collect();
        if matches.len() == 1 && !query.is_empty() {
            self.settings_section = matches[0].id;
        }
        if matches.is_empty() {
            ui.label(RichText::new("No settings match").weak());
        }
        for section in matches {
            let selected = self.settings_section == section.id;
            let height = 46.;
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), height),
                egui::Sense::click(),
            );
            let visuals = ui.visuals();
            if selected || response.hovered() {
                let fill = if selected {
                    visuals.selection.bg_fill.gamma_multiply(0.55)
                } else {
                    visuals.widgets.hovered.weak_bg_fill
                };
                ui.painter().rect_filled(rect, 7., fill);
            }
            let color = if selected {
                visuals.strong_text_color()
            } else {
                visuals.text_color()
            };
            let icon_rect = egui::Rect::from_center_size(
                rect.left_center() + egui::vec2(18., 0.),
                egui::vec2(16., 16.),
            );
            widgets::draw(ui, icon_rect, section.icon, color);
            let x = rect.left() + 36.;
            ui.painter().text(
                egui::pos2(x, rect.top() + 9.),
                egui::Align2::LEFT_TOP,
                section.title,
                egui::FontId::proportional(14.),
                color,
            );
            ui.painter().text(
                egui::pos2(x, rect.top() + 27.),
                egui::Align2::LEFT_TOP,
                section.blurb,
                egui::FontId::proportional(11.),
                visuals.weak_text_color(),
            );
            if response.clicked() {
                self.settings_section = section.id;
                if compact {
                    self.settings_state.search.clear();
                    ui.close();
                }
            }
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, section.title)
            });
            ui.add_space(2.);
        }
    }

    fn appearance_settings(&mut self, ui: &mut egui::Ui) {
        group(
            ui,
            "Colour theme",
            "Pick where Flow State takes its colours from.",
            |ui| {
                row(ui, "Colours come from", "", |ui| {
                    for &source in crate::appearance::ThemeSource::CHOICES {
                        if ui
                            .selectable_label(self.appearance.source == source, source.label())
                            .clicked()
                        {
                            self.set_theme_source(source, ui.ctx());
                        }
                    }
                });
                if self.appearance.source == crate::appearance::ThemeSource::Workspace {
                    divider(ui);
                    ui.label(RichText::new("Palette").strong());
                    ui.add_space(6.);
                    let themes = theme::themes();
                    let columns = ((ui.available_width() + 8.) / 150.).floor().max(1.) as usize;
                    egui::Grid::new("theme-swatches")
                        .spacing([8., 8.])
                        .show(ui, |ui| {
                            for (index, item) in themes.iter().enumerate() {
                                let palette = item.palette();
                                let selected = self.appearance.selected == index;
                                let (rect, response) = ui.allocate_exact_size(
                                    egui::vec2(142., 54.),
                                    egui::Sense::click(),
                                );
                                let painter = ui.painter();
                                painter.rect_filled(rect, 8., palette.background);
                                let stroke = if selected {
                                    egui::Stroke::new(2_f32, palette.accent)
                                } else {
                                    egui::Stroke::new(1_f32, palette.border)
                                };
                                painter.rect_stroke(rect, 8., stroke, egui::StrokeKind::Inside);
                                painter.text(
                                    rect.left_top() + egui::vec2(10., 8.),
                                    egui::Align2::LEFT_TOP,
                                    item.name.replace('-', " "),
                                    egui::FontId::proportional(12.5),
                                    palette.foreground,
                                );
                                for (i, color) in
                                    [palette.accent, palette.muted, palette.activity[2]]
                                        .into_iter()
                                        .enumerate()
                                {
                                    painter.circle_filled(
                                        rect.left_bottom() + egui::vec2(16. + i as f32 * 16., -13.),
                                        5.,
                                        color,
                                    );
                                }
                                if response.on_hover_text(item.name.as_str()).clicked() {
                                    self.select_workspace_theme(index, ui.ctx());
                                }
                                if (index + 1) % columns == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                }
            },
        );
    }

    fn note_settings(&mut self, ui: &mut egui::Ui) {
        self.page_design(ui);
        group(
            ui,
            "Diagrams and circuits",
            "Fenced blocks preview natively and export to LaTeX.",
            |ui| {
                for (name, fence) in [
                    ("CircuiTikZ circuits", "```circuitikz"),
                    ("Mermaid diagrams", "```mermaid"),
                    ("Plots", "```plot"),
                    ("Database diagrams", "```dbml"),
                ] {
                    row(ui, name, "", |ui| {
                        ui.label(RichText::new(fence).monospace().weak());
                    });
                }
            },
        );
    }

    fn editor_settings(&mut self, ui: &mut egui::Ui) {
        group(ui, "Text", "", |ui| {
            row(
                ui,
                "Editor text size",
                "Size of the Markdown source while you edit.",
                |ui| {
                    let response = crate::widgets::slider(
                        ui,
                        egui::Slider::new(&mut self.font_size, 12.0..=26.0)
                            .step_by(1.)
                            .suffix(" pt"),
                    );
                    if response.drag_stopped() || (response.changed() && !response.dragged()) {
                        self.send(Command::SetSetting {
                            key: FONT_SETTING.into(),
                            value: format!("{}", self.font_size),
                        });
                    }
                },
            );
            ui.add_space(6.);
            ui.label(
                RichText::new("The quick brown fox: $E = mc^2$")
                    .font(egui::FontId::monospace(self.font_size))
                    .weak(),
            );
        });
        group(
            ui,
            "Vim mode",
            "Modal editing for notes. Change bindings below, then save.",
            |ui| {
                let saving = self
                    .pending_forms
                    .contains(&flowstate_application::FormKind::Setting);
                if let Some(value) = self.reader.vim.settings(ui, saving) {
                    self.submit_form(flowstate_application::Form::Setting {
                        key: crate::vim::SETTING.into(),
                        value,
                    });
                }
            },
        );
    }

    fn ai_settings(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.local_ai.ensure_checked(&ctx);
        group(
            ui,
            "Offline AI (default)",
            "Runs on this computer with Ollama. Handwriting, the assistant and the exam coach use it unless you pick a connection.",
            |ui| {
                ui.horizontal(|ui| {
                    let (color, text) = match &self.local_ai.status {
                        Status::Ready(models) if models.is_empty() => {
                            (theme::IMPORTANT, "Running, no models installed")
                        }
                        Status::Ready(_) => (egui::Color32::from_rgb(52, 168, 83), "Running"),
                        Status::Missing(_) => (ui.visuals().error_fg_color, "Not running"),
                        _ => (ui.visuals().weak_text_color(), "Checking…"),
                    };
                    status(ui, color, text);
                    if !matches!(self.local_ai.status, Status::Missing(_)) {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Check again").clicked() {
                                self.local_ai.refresh(&ctx);
                            }
                        });
                    }
                });
                match self.local_ai.status.clone() {
                    Status::Missing(_) => {
                        ui.add_space(6.);
                        crate::local_ai::setup_card(ui, &mut self.local_ai, false);
                    }
                    Status::Ready(models) => {
                        divider(ui);
                        let vision: Vec<String> = models
                            .iter()
                            .filter(|m| m.vision)
                            .map(|m| m.name.clone())
                            .collect();
                        let all: Vec<String> = models.iter().map(|m| m.name.clone()).collect();
                        let auto_vision = self.local_ai.vision_model();
                        let auto_chat = self.local_ai.chat_model();
                        let choice = |ui: &mut egui::Ui,
                                      id: &str,
                                      value: &mut String,
                                      options: &[String],
                                      best: Option<String>|
                         -> bool {
                            let mut changed = false;
                            let shown = if value.is_empty() {
                                match &best {
                                    Some(best) => format!("Automatic ({best})"),
                                    None => "Automatic".into(),
                                }
                            } else {
                                value.clone()
                            };
                            egui::ComboBox::from_id_salt(id)
                                .selected_text(shown)
                                .width(230.)
                                .show_ui(ui, |ui| {
                                    changed |= ui
                                        .selectable_value(
                                            value,
                                            String::new(),
                                            "Automatic (best installed)",
                                        )
                                        .changed();
                                    for option in options {
                                        changed |= ui
                                            .selectable_value(value, option.clone(), option)
                                            .changed();
                                    }
                                });
                            changed
                        };
                        let mut vision_choice = self.local_ai.vision.clone();
                        let mut chat_choice = self.local_ai.chat.clone();
                        let mut save = Vec::new();
                        row(
                            ui,
                            "Handwriting model",
                            "Reads photos and ink: text, maths, and circuit drawings. Needs a vision model.",
                            |ui| {
                                if vision.is_empty() {
                                    ui.label(RichText::new("No vision model installed").weak());
                                } else if choice(
                                    ui,
                                    "local-vision",
                                    &mut vision_choice,
                                    &vision,
                                    auto_vision,
                                ) {
                                    save.push((local_ai::VISION_SETTING, vision_choice.clone()));
                                }
                            },
                        );
                        divider(ui);
                        row(
                            ui,
                            "Assistant model",
                            "Answers questions and writes the study coach's advice.",
                            |ui| {
                                if choice(ui, "local-chat", &mut chat_choice, &all, auto_chat) {
                                    save.push((local_ai::CHAT_SETTING, chat_choice.clone()));
                                }
                            },
                        );
                        self.local_ai.vision = vision_choice;
                        self.local_ai.chat = chat_choice;
                        for (key, value) in save {
                            self.send(Command::SetSetting {
                                key: key.into(),
                                value,
                            });
                        }
                        divider(ui);
                        row(
                            ui,
                            "Download a model",
                            "qwen2.5vl:7b reads handwriting well (about 6 GB). Downloads only when you click.",
                            |ui| {
                                let busy = self.local_ai.pull.is_some();
                                ui.add(
                                    widgets::field(&mut self.local_ai.pull_name)
                                        .desired_width(150.)
                                        .char_limit(120),
                                );
                                if ui
                                    .add_enabled(!busy, egui::Button::new("Download"))
                                    .clicked()
                                {
                                    let name = self.local_ai.pull_name.trim().to_owned();
                                    self.local_ai.start_pull(&ctx, name);
                                }
                            },
                        );
                        crate::local_ai::pull_progress(ui, &self.local_ai);
                        if !self.local_ai.pull_error.is_empty() {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                &self.local_ai.pull_error,
                            );
                        }
                        if !models.is_empty() {
                            divider(ui);
                            ui.label(RichText::new("Installed").strong());
                            ui.horizontal_wrapped(|ui| {
                                for model in &models {
                                    let color = if model.vision {
                                        ui.visuals().hyperlink_color
                                    } else {
                                        ui.visuals().weak_text_color()
                                    };
                                    badge(ui, &model.name, color);
                                }
                            });
                            ui.label(
                                RichText::new("Highlighted models can read images.")
                                    .small()
                                    .weak(),
                            );
                        }
                    }
                    _ => {}
                }
            },
        );
        self.connection_list(ui);
    }

    fn connection_list(&mut self, ui: &mut egui::Ui) {
        group(
            ui,
            "Other connections",
            "Hosted or custom models you can pick instead of offline AI. Online connections only receive what you send.",
            |ui| {
                if self.assistant.providers.is_empty() && !self.settings_state.editing_connection {
                    ui.label(RichText::new("No connections yet.").weak());
                }
                for (index, provider) in self.assistant.providers.clone().iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&provider.name).strong());
                                if is_offline(provider) {
                                    badge(ui, "offline", egui::Color32::from_rgb(52, 168, 83));
                                } else {
                                    badge(ui, "online", theme::IMPORTANT);
                                }
                            });
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {}",
                                    protocol_name(provider.protocol),
                                    if provider.model.is_empty() {
                                        "no model"
                                    } else {
                                        &provider.model
                                    },
                                    host(&provider.base_url)
                                ))
                                .small()
                                .weak(),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.settings_state.confirm_remove == Some(index) {
                                if widgets::danger_button(ui, "Remove", true).clicked() {
                                    self.assistant.providers.remove(index);
                                    self.assistant.session_key.clear();
                                    self.assistant.local |= self.assistant.providers.is_empty();
                                    self.save_providers();
                                    self.settings_state.confirm_remove = None;
                                }
                                if ui.button("Keep").clicked() {
                                    self.settings_state.confirm_remove = None;
                                }
                            } else {
                                if ui.button("Remove").clicked() {
                                    self.settings_state.confirm_remove = Some(index);
                                }
                                if ui.button("Edit").clicked() {
                                    self.assistant.editing = provider.clone();
                                    self.settings_state.editing_connection = true;
                                }
                            }
                        });
                    });
                    divider(ui);
                }
                if self.settings_state.editing_connection {
                    self.connection_form(ui);
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Add");
                        for (name, url, protocol, model, key) in PRESETS {
                            if ui.button(*name).clicked() {
                                self.assistant.editing = Provider {
                                    name: (*name).trim_end_matches(" (offline)").into(),
                                    base_url: (*url).into(),
                                    model: (*model).into(),
                                    protocol: *protocol,
                                    key_env: (*key).into(),
                                };
                                self.settings_state.editing_connection = true;
                            }
                        }
                        if ui.button("Custom…").clicked() {
                            self.assistant.editing = Provider {
                                name: String::new(),
                                base_url: "https://".into(),
                                model: String::new(),
                                protocol: Protocol::OpenAiCompatible,
                                key_env: String::new(),
                            };
                            self.settings_state.editing_connection = true;
                        }
                    });
                }
            },
        );
        group(
            ui,
            "Session key",
            "For the connection the assistant is using. Kept in memory only, until Flow State closes.",
            |ui| {
                ui.add(
                    widgets::field(&mut self.assistant.session_key)
                        .password(true)
                        .desired_width(ui.available_width().min(420.))
                        .hint_text("Paste an API key (optional)"),
                );
            },
        );
    }

    fn connection_form(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.assistant.editing;
        ui.label(RichText::new("Connection").strong());
        ui.add_space(4.);
        let field = |ui: &mut egui::Ui, value: &mut String, hint: &str| {
            ui.add(
                widgets::field(value)
                    .hint_text(hint)
                    .desired_width(300.)
                    .char_limit(300),
            );
        };
        row(ui, "Name", "Shown in pickers.", |ui| {
            field(ui, &mut p.name, "My provider")
        });
        row(ui, "Protocol", "", |ui| {
            egui::ComboBox::from_id_salt("protocol")
                .selected_text(protocol_name(p.protocol))
                .width(300.)
                .show_ui(ui, |ui| {
                    for protocol in [
                        Protocol::OpenAiCompatible,
                        Protocol::Anthropic,
                        Protocol::Ollama,
                    ] {
                        ui.selectable_value(&mut p.protocol, protocol, protocol_name(protocol));
                    }
                });
        });
        row(
            ui,
            "Address",
            "Usually ends in /v1. Plain http is allowed only on this computer.",
            |ui| field(ui, &mut p.base_url, "https://api.example.com/v1"),
        );
        row(ui, "Model", "The model ID your provider uses.", |ui| {
            field(ui, &mut p.model, "model-name")
        });
        row(
            ui,
            "Key variable",
            "Name of an environment variable that holds the key. Keys are never saved.",
            |ui| field(ui, &mut p.key_env, "OPENAI_API_KEY"),
        );
        let problem = p.endpoint().err().map(|e| e.to_string());
        if let Some(problem) = &problem {
            ui.label(
                RichText::new(problem)
                    .small()
                    .color(ui.visuals().warn_fg_color),
            );
        }
        ui.add_space(6.);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(problem.is_none(), egui::Button::new("Save connection"))
                .clicked()
            {
                let editing = self.assistant.editing.clone();
                if let Some(existing) = self
                    .assistant
                    .providers
                    .iter_mut()
                    .find(|p| p.name == editing.name)
                {
                    *existing = editing;
                } else {
                    self.assistant.providers.push(editing);
                }
                self.save_providers();
                self.settings_state.editing_connection = false;
            }
            if ui.button("Cancel").clicked() {
                self.settings_state.editing_connection = false;
            }
        });
    }

    fn audio_settings(&mut self, ui: &mut egui::Ui) {
        group(
            ui,
            "Audio input",
            "The dashboard visualizer listens only after you press Play. Samples stay on this device.",
            |ui| {
                row(ui, "Input device", "", |ui| {
                    egui::ComboBox::from_id_salt("audio_device")
                        .width(240.)
                        .selected_text(
                            self.audio
                                .devices
                                .get(self.audio.selected)
                                .map(String::as_str)
                                .unwrap_or("Default input"),
                        )
                        .show_ui(ui, |ui| {
                            for (index, name) in self.audio.devices.iter().enumerate() {
                                ui.selectable_value(&mut self.audio.selected, index, name);
                            }
                        });
                    if ui.button("Refresh").clicked() {
                        self.audio.refresh();
                    }
                });
            },
        );
    }

    fn folder_settings(&mut self, ui: &mut egui::Ui) {
        group(
            ui,
            "Notes folder",
            "Keeps every note as a Markdown file in a folder too, and follows what other programs change there.",
            |ui| {
                let folder = self.settings_state.folder.clone();
                let mut choose = false;
                match &folder {
                    None => row(
                        ui,
                        "Not in use",
                        "Markdown files already in the folder become notes.",
                        |ui| choose = ui.button("Choose folder…").clicked(),
                    ),
                    Some(path) => {
                        let shown = path.display().to_string();
                        row(ui, "Folder", &shown, |ui| {
                            if ui.button("Open").clicked()
                                && let Err(error) = open_folder(path)
                            {
                                self.fail(format!("Could not open the folder: {error}"));
                            }
                            if ui.button("Sync now").clicked() {
                                self.send(Command::SyncFolder);
                                self.send(Command::Usage);
                            }
                            choose = ui.button("Change…").clicked();
                            if ui
                                .button("Stop using")
                                .on_hover_text("The files stay where they are")
                                .clicked()
                            {
                                self.send(Command::SetNotesFolder(None));
                            }
                        });
                        ui.add_space(6.);
                        match &self.settings_state.folder_problem {
                            Some(problem) => {
                                ui.colored_label(ui.visuals().error_fg_color, problem);
                            }
                            None => {
                                ui.label(
                                    RichText::new(
                                        "Up to date. Deleting a file moves its note to Trash; if a note and \
                                         its file change at the same time, both texts are kept.",
                                    )
                                    .small()
                                    .weak(),
                                );
                            }
                        }
                    }
                }
                if choose && let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.send(Command::SetNotesFolder(Some(path)));
                }
            },
        );
    }

    fn storage_settings(&mut self, ui: &mut egui::Ui) {
        group(ui, "Storage", "", |ui| {
            let Some(usage) = self.settings_state.usage else {
                // Measured once when the page opens, and again after every change made here.
                if self.ready && !std::mem::replace(&mut self.settings_state.measuring, true) {
                    self.send(Command::Usage);
                }
                ui.weak("Measuring…");
                return;
            };
            let size = |bytes: u64| {
                if bytes < 100_000 {
                    format!("{:.0} KB", bytes as f64 / 1e3)
                } else {
                    format!("{:.1} MB", bytes as f64 / 1e6)
                }
            };
            let details = format!(
                "Notes {} · {} earlier versions {}",
                size(usage.notes),
                usage.versions,
                size(usage.version_bytes)
            );
            row(
                ui,
                &format!("Workspace file: {}", size(usage.file)),
                &details,
                |ui| {
                    if self.settings_state.confirm_compact {
                        return;
                    }
                    if usage.spare_versions > 0 {
                        if ui.button("Clean up history…").clicked() {
                            self.settings_state.confirm_compact = true;
                        }
                    } else {
                        ui.weak("Nothing to clean up");
                    }
                },
            );
            if self.settings_state.confirm_compact {
                ui.add_space(8.);
                ui.label(format!(
                    "This permanently removes {} of {} earlier versions that lie close together. Every \
                     note keeps its latest version, one for every five minutes of the last week, one an \
                     hour for three months and one a day before that. Notes themselves don't change.",
                    usage.spare_versions, usage.versions
                ));
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if ui.button("Remove them").clicked() {
                        self.settings_state.confirm_compact = false;
                        self.send(Command::Compact);
                    }
                    if ui.button("Keep everything").clicked() {
                        self.settings_state.confirm_compact = false;
                    }
                });
            }
        });
    }

    fn data_settings(&mut self, ui: &mut egui::Ui) {
        self.folder_settings(ui);
        self.storage_settings(ui);
        group(ui, "Updates", "", |ui| self.update_settings(ui));
        group(
            ui,
            "Your data",
            "Everything is stored in one local database file.",
            |ui| {
                let path = self.path.display().to_string();
                row(ui, "Workspace database", &path, |ui| {
                    if ui.button("Copy path").clicked() {
                        ui.ctx().copy_text(path.clone());
                    }
                });
                divider(ui);
                row(
                    ui,
                    "Commands and shortcuts",
                    "Search every action and its keyboard shortcut.",
                    |ui| {
                        if ui.button("Open").clicked() {
                            self.open_palette(false);
                        }
                    },
                );
            },
        );
    }
}
