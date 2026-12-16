use crate::{
    app::App,
    theme::{self, Palette},
};
use eframe::egui;
use flowstate_application::Command;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemeSource {
    #[default]
    Workspace,
    System,
    #[cfg(target_os = "linux")]
    Omarchy,
}

impl ThemeSource {
    pub(crate) const CHOICES: &[Self] = &[
        Self::Workspace,
        Self::System,
        #[cfg(target_os = "linux")]
        Self::Omarchy,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Workspace => "Workspace palette",
            Self::System => "System light / dark",
            #[cfg(target_os = "linux")]
            Self::Omarchy => "Omarchy colors",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Workspace => "workspace",
            Self::System => "system",
            #[cfg(target_os = "linux")]
            Self::Omarchy => "omarchy",
        }
    }
}

pub struct Appearance {
    pub(crate) source: ThemeSource,
    pub(crate) selected: usize,
    workspace: Palette,
    applied: Palette,
    #[cfg(target_os = "linux")]
    desktop: linux::DesktopAppearance,
}

impl Appearance {
    pub fn new(ctx: &egui::Context) -> Self {
        let workspace = theme::themes()[0].palette();
        theme::apply(ctx, workspace);
        Self {
            source: ThemeSource::Workspace,
            selected: 0,
            workspace,
            applied: workspace,
            #[cfg(target_os = "linux")]
            desktop: Default::default(),
        }
    }

    pub fn restore(&mut self, key: &str, value: &str) {
        match key {
            "ui.theme" => {
                if let Some(index) = theme::themes().iter().position(|t| t.name == value) {
                    self.select(index);
                }
            }
            "ui.theme.source" => {
                self.source = ThemeSource::CHOICES
                    .iter()
                    .copied()
                    .find(|source| source.key() == value)
                    .unwrap_or_default();
            }
            _ => {}
        }
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        self.workspace = theme::themes()[index].palette();
    }

    pub fn refresh(&mut self, ctx: &egui::Context) {
        let selected = if self.source == ThemeSource::Workspace {
            self.workspace
        } else {
            self.desktop_palette(ctx).unwrap_or(self.workspace)
        };
        if self.applied != selected {
            theme::apply(ctx, selected);
            self.applied = selected;
        }
    }

    fn desktop_palette(&mut self, ctx: &egui::Context) -> Option<Palette> {
        #[cfg(target_os = "linux")]
        {
            self.desktop.refresh(ctx, self.source);
            if self.source == ThemeSource::Omarchy
                && let Some(palette) = self.desktop.omarchy()
            {
                return Some(palette);
            }
        }
        let system = ctx.system_theme();
        #[cfg(target_os = "linux")]
        let system = self.desktop.system_theme().or(system);
        static LIGHT: std::sync::OnceLock<Palette> = std::sync::OnceLock::new();
        static DARK: std::sync::OnceLock<Palette> = std::sync::OnceLock::new();
        system.map(|system| match system {
            egui::Theme::Light => *LIGHT.get_or_init(|| theme::themes()[0].palette()),
            egui::Theme::Dark => *DARK.get_or_init(|| {
                theme::themes()
                    .iter()
                    .find(|theme| theme.name == "graphite")
                    .expect("bundled dark palette")
                    .palette()
            }),
        })
    }

    pub fn palette(&self) -> Palette {
        self.applied
    }
}

impl App {
    pub fn cycle_theme(&mut self, ctx: &egui::Context) {
        let index = (self.appearance.selected + 1) % theme::themes().len();
        self.set_theme_source(ThemeSource::Workspace, ctx);
        self.select_workspace_theme(index, ctx);
    }

    pub fn theme_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Appearance", |ui| {
            for &source in ThemeSource::CHOICES {
                if ui
                    .selectable_label(self.appearance.source == source, source.label())
                    .clicked()
                {
                    self.set_theme_source(source, ui.ctx());
                }
            }
            if self.appearance.source == ThemeSource::Workspace {
                ui.separator();
                for (index, theme) in theme::themes().iter().enumerate() {
                    let name = theme.name.replace('-', " ");
                    if ui
                        .selectable_label(self.appearance.selected == index, name)
                        .clicked()
                    {
                        self.select_workspace_theme(index, ui.ctx());
                        ui.close();
                    }
                }
            }
        });
    }

    pub(crate) fn set_theme_source(&mut self, source: ThemeSource, ctx: &egui::Context) {
        if self.appearance.source != source {
            self.appearance.source = source;
            self.appearance.refresh(ctx);
            self.send(Command::SetSetting {
                key: "ui.theme.source".into(),
                value: source.key().into(),
            });
        }
    }

    pub(crate) fn select_workspace_theme(&mut self, index: usize, ctx: &egui::Context) {
        self.appearance.select(index);
        self.appearance.refresh(ctx);
        self.send(Command::SetSetting {
            key: "ui.theme".into(),
            value: theme::themes()[index].name.clone(),
        });
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{Palette, ThemeSource, theme};
    use eframe::egui::{self, Color32};
    use serde::Deserialize;
    use std::{
        collections::HashMap,
        fs::File,
        io::Read,
        path::Path,
        sync::mpsc,
        time::{Duration, Instant},
    };

    const REFRESH_INTERVAL: Duration = Duration::from_secs(2);
    type ProbeRequest = (ThemeSource, mpsc::Sender<DesktopColors>);

    #[derive(Default)]
    pub struct DesktopAppearance {
        result: Option<DesktopColors>,
        pending: Option<mpsc::Receiver<DesktopColors>>,
        probe: Option<mpsc::Sender<ProbeRequest>>,
        last: Option<(Instant, ThemeSource)>,
    }

    struct DesktopColors {
        system: Option<egui::Theme>,
        omarchy: Option<Palette>,
    }

    impl DesktopAppearance {
        pub fn refresh(&mut self, ctx: &egui::Context, source: ThemeSource) {
            if let Some(pending) = &self.pending {
                match pending.try_recv() {
                    Ok(result) => self.result = Some(result),
                    Err(mpsc::TryRecvError::Empty) => return,
                    Err(mpsc::TryRecvError::Disconnected) => self.probe = None,
                }
                self.pending = None;
            }
            let remaining = self.last.and_then(|(time, previous)| {
                (source == previous)
                    .then(|| REFRESH_INTERVAL.checked_sub(time.elapsed()))
                    .flatten()
            });
            if let Some(remaining) = remaining {
                ctx.request_repaint_after(remaining);
                return;
            }
            let probe = self.probe.get_or_insert_with(|| start_probe(ctx.clone()));
            let (reply, response) = mpsc::channel();
            self.last = Some((Instant::now(), source));
            ctx.request_repaint_after(REFRESH_INTERVAL);
            if probe.send((source, reply)).is_ok() {
                self.pending = Some(response);
            } else {
                self.probe = None;
            }
        }

        pub fn omarchy(&self) -> Option<Palette> {
            self.result.as_ref()?.omarchy
        }

        pub fn system_theme(&self) -> Option<egui::Theme> {
            self.result.as_ref()?.system
        }
    }

    fn start_probe(ctx: egui::Context) -> mpsc::Sender<ProbeRequest> {
        let (sender, receiver) = mpsc::channel::<ProbeRequest>();
        std::thread::spawn(move || {
            let mut portal = None;
            while let Ok((source, reply)) = receiver.recv() {
                let omarchy = (source == ThemeSource::Omarchy)
                    .then(omarchy_palette)
                    .flatten();
                let system = if omarchy.is_some() {
                    None
                } else {
                    read_system_theme(&mut portal)
                };
                let _ = reply.send(DesktopColors { system, omarchy });
                ctx.request_repaint();
            }
        });
        sender
    }

    fn read_system_theme(
        connection: &mut Option<zbus::blocking::Connection>,
    ) -> Option<egui::Theme> {
        use zbus::{blocking::connection::Builder, zvariant::OwnedValue};
        if connection.is_none() {
            *connection = Some(
                Builder::session()
                    .ok()?
                    .method_timeout(Duration::from_secs(1))
                    .build()
                    .ok()?,
            );
        }
        let namespace = "org.freedesktop.appearance";
        let reply = connection.as_ref()?.call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "ReadAll",
            &(&[namespace][..],),
        );
        if reply.is_err() {
            *connection = None;
        }
        let values: HashMap<String, HashMap<String, OwnedValue>> =
            reply.ok()?.body().deserialize().ok()?;
        match u32::try_from(values.get(namespace)?.get("color-scheme")?).ok()? {
            1 => Some(egui::Theme::Dark),
            2 => Some(egui::Theme::Light),
            _ => None,
        }
    }

    fn omarchy_palette() -> Option<Palette> {
        let dirs = directories::BaseDirs::new()?;
        dirs.state_dir()
            .and_then(read_omarchy)
            .or_else(|| read_omarchy(dirs.config_dir()))
    }

    fn read_omarchy(root: &Path) -> Option<Palette> {
        let dir = root.join("omarchy/current/theme");
        let path = dir.join("colors.toml");
        if !path.is_file() {
            return None;
        }
        let mut contents = String::new();
        File::open(path)
            .ok()?
            .take(64 * 1024 + 1)
            .read_to_string(&mut contents)
            .ok()?;
        if contents.len() > 64 * 1024 {
            return None;
        }
        parse_palette(&contents, dir.join("light.mode").is_file())
    }

    #[derive(Deserialize)]
    struct OmarchyColors {
        background: String,
        foreground: String,
        accent: Option<String>,
        muted: Option<String>,
        color1: Option<String>,
        selection: Option<String>,
        selection_background: Option<String>,
        mode: Option<String>,
    }

    fn parse_palette(contents: &str, light_marker: bool) -> Option<Palette> {
        let colors: OmarchyColors = toml::from_str(contents).ok()?;
        let hex = |value: &str| {
            let color = Color32::from_hex(value).ok()?;
            (color.a() == 255).then_some(color)
        };
        let background = hex(&colors.background)?;
        let foreground = hex(&colors.foreground)?;
        let dark = match colors.mode.as_deref() {
            Some("light") => false,
            Some("dark") => true,
            _ => !light_marker && background.intensity() < 0.45,
        };
        let accent = colors.accent.as_deref().and_then(hex).unwrap_or(foreground);
        Some(Palette {
            background,
            foreground,
            accent,
            border: theme::surface(background, foreground, 0.2),
            muted: theme::surface(background, foreground, 0.08),
            muted_text: colors
                .muted
                .as_deref()
                .and_then(hex)
                .unwrap_or_else(|| theme::surface(background, foreground, 0.68)),
            selection: colors
                .selection
                .or(colors.selection_background)
                .as_deref()
                .and_then(hex)
                .unwrap_or_else(|| theme::surface(background, accent, 0.28)),
            activity: [0.28, 0.47, 0.7, 1.0].map(|mix| theme::surface(background, accent, mix)),
            danger: colors
                .color1
                .as_deref()
                .and_then(hex)
                .unwrap_or(theme::DANGER),
            dark,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn reads_current_and_legacy_omarchy_palettes() {
            let root = tempfile::tempdir().unwrap();
            let dir = root.path().join("omarchy/current/theme");
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("colors.toml");
            std::fs::write(
                &path,
                r##"
                mode = "dark"
                background = "#282828"
                foreground = "#ebdbb2"
                accent = "#458588"
                selection = "#3e3e3e"
                unrelated = true
            "##,
            )
            .unwrap();
            let dark = read_omarchy(root.path()).unwrap();
            assert!(dark.dark);
            assert_eq!(dark.accent, Color32::from_rgb(69, 133, 136));
            std::fs::write(
                &path,
                "background = '#eee'\nforeground = '#222'\nselection_background = '#ddd'",
            )
            .unwrap();
            std::fs::write(dir.join("light.mode"), "").unwrap();
            let light = read_omarchy(root.path()).unwrap();
            assert!(!light.dark);
            assert_eq!(light.selection, Color32::from_gray(221));
            std::fs::write(path, "background = 'invalid'").unwrap();
            assert!(read_omarchy(root.path()).is_none());
        }
    }
}
