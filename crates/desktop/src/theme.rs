//! The original React design tokens and font families, rendered natively.
use eframe::egui::{self, Color32, FontFamily, FontId, RichText};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};
#[derive(Deserialize)]
pub struct Theme {
    pub name: String,
    pub colors: BTreeMap<String, String>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub background: Color32,
    pub foreground: Color32,
    pub muted: Color32,
    pub muted_text: Color32,
    pub accent: Color32,
    pub border: Color32,
    pub selection: Color32,
    pub activity: [Color32; 4],
    /// Errors, overdue dates and high priority, from the theme's destructive token.
    pub danger: Color32,
    pub dark: bool,
}
/// Fallback for system palettes without a destructive color (read on Linux only).
#[cfg(target_os = "linux")]
pub const DANGER: Color32 = Color32::from_rgb(220, 38, 38);
/// The amber star the web app uses for important notes; readable on light and dark paper.
pub const IMPORTANT: Color32 = Color32::from_rgb(217, 152, 24);

/// Distinct, calm color for each knowledge lifecycle stage, legible on light and dark paper.
pub fn stage_color(stage: flowstate_domain::KnowledgeStage) -> Color32 {
    use flowstate_domain::KnowledgeStage;
    match stage {
        KnowledgeStage::Captured => Color32::from_rgb(138, 146, 158),
        KnowledgeStage::Processing => Color32::from_rgb(217, 146, 36),
        KnowledgeStage::Structured => Color32::from_rgb(66, 135, 214),
        KnowledgeStage::Validated => Color32::from_rgb(138, 102, 208),
        KnowledgeStage::Mastered => Color32::from_rgb(46, 160, 96),
    }
}
pub fn themes() -> &'static [Theme] {
    static THEMES: OnceLock<Vec<Theme>> = OnceLock::new();
    THEMES.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/themes.json")).expect("bundled theme tokens")
    })
}
impl Theme {
    pub fn palette(&self) -> Palette {
        let background = self.color("background");
        let foreground = self.color("foreground");
        let accent = self.color("primary");
        Palette {
            background,
            foreground,
            accent,
            muted: self.color("muted"),
            muted_text: self.color("muted-foreground"),
            border: self.color("border"),
            selection: surface(background, accent, 0.18),
            activity: [
                self.color("contribution-low"),
                self.color("contribution-medium"),
                self.color("contribution-high"),
                self.color("contribution-max"),
            ],
            danger: self.color("destructive"),
            dark: background.intensity() < 0.45,
        }
    }

    fn color(&self, key: &str) -> Color32 {
        let parts = self
            .colors
            .get(key)
            .expect("theme color")
            .split_whitespace()
            .map(|s| s.trim_end_matches('%').parse::<f32>().unwrap_or(0.))
            .collect::<Vec<_>>();
        let (h, s, l) = (parts[0] / 360., parts[1] / 100., parts[2] / 100.);
        let a = s * l.min(1. - l);
        let channel = |n: f32| {
            let k = (n + h * 12.) % 12.;
            ((l - a * (-1f32).max((k - 3.).min(9. - k).min(1.))) * 255.).round() as u8
        };
        Color32::from_rgb(channel(0.), channel(8.), channel(4.))
    }
}
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        (
            "Inter",
            include_bytes!("../assets/fonts/Inter.ttf").as_slice(),
        ),
        (
            "Display",
            include_bytes!("../assets/fonts/SpaceGrotesk.ttf").as_slice(),
        ),
        (
            "Accent",
            include_bytes!("../assets/fonts/PlayfairDisplay-Italic.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_static(bytes).into());
        if name == "Inter" {
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, name.into());
        } else {
            fonts
                .families
                .insert(FontFamily::Name(name.into()), vec![name.into()]);
        }
    }
    ctx.set_fonts(fonts);
}
pub fn apply(ctx: &egui::Context, theme: Palette) {
    let bg = theme.background;
    let fg = theme.foreground;
    let border = theme.border;
    let mode = if theme.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let mut style = egui::Style {
        visuals: mode.default_visuals(),
        ..Default::default()
    };
    style.visuals.panel_fill = bg;
    style.visuals.window_fill = bg;
    style.visuals.extreme_bg_color = bg;
    style.visuals.faint_bg_color = theme.muted;
    // Widget strokes below carry the foreground color. A global override would
    // also repaint placeholder text and `strong()` text in that color.
    style.visuals.weak_text_color = Some(theme.muted_text);
    style.visuals.hyperlink_color = theme.accent;
    style.visuals.error_fg_color = theme.danger;
    style.visuals.selection.bg_fill = theme.selection;
    style.visuals.selection.stroke = egui::Stroke::new(1.0f32, fg);
    style.visuals.window_corner_radius = egui::CornerRadius::same(9);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(7);
    style.visuals.window_stroke = egui::Stroke::new(1.0f32, border);
    style.visuals.window_shadow = egui::epaint::Shadow::NONE;
    for widget in [
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(5);
        widget.bg_fill = bg;
        widget.weak_bg_fill = Color32::TRANSPARENT;
        widget.bg_stroke = egui::Stroke::new(1.0f32, border);
        widget.fg_stroke = egui::Stroke::new(1.4f32, fg);
    }
    style.visuals.widgets.hovered.bg_fill = theme.muted;
    style.visuals.widgets.hovered.weak_bg_fill = theme.muted;
    style.visuals.widgets.active.bg_fill = theme.muted;
    style.spacing.item_spacing = egui::vec2(8., 8.);
    style.spacing.button_padding = egui::vec2(11., 6.);
    style.spacing.interact_size = egui::vec2(30., 30.);
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(14.));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(14.));
    style
        .text_styles
        .insert(egui::TextStyle::Small, FontId::proportional(12.));
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(28., FontFamily::Name("Display".into())),
    );
    ctx.set_style_of(mode, style);
    ctx.set_theme(mode);
}
pub fn display(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name("Display".into())))
}
pub fn accent(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name("Accent".into())))
}
pub fn tracking(ui: &mut egui::Ui, text: &str, size: f32, space: f32) -> egui::Response {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.,
        egui::TextFormat {
            font_id: FontId::proportional(size),
            color: ui.visuals().weak_text_color(),
            extra_letter_spacing: space,
            ..Default::default()
        },
    );
    ui.label(job)
}
pub fn card(ui: &egui::Ui, padding: i8) -> egui::Frame {
    egui::Frame::new()
        .corner_radius(9)
        .stroke(egui::Stroke::new(
            1.0f32,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .fill(ui.visuals().panel_fill)
        .inner_margin(padding)
}

/// Blend opaque theme surfaces, keeping hover and selection readable in light and dark palettes.
pub fn surface(base: Color32, foreground: Color32, mix: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * mix).round() as u8;
    Color32::from_rgb(
        channel(base.r(), foreground.r()),
        channel(base.g(), foreground.g()),
        channel(base.b(), foreground.b()),
    )
}
