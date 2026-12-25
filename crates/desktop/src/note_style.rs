//! How a note page looks: typeface, measure, headings, tables and the paper it sits on.
//!
//! Fonts travel through the egui style as named text styles, so everything drawn inside the
//! page picks them up while the rest of the app keeps its own type.
use crate::{
    app::{App, Page},
    document::Document,
    paper::{self, LINES, PATTERNS, Pattern, SHEETS},
    settings::{group, row},
    theme,
    views::SettingsSection,
    widgets,
};
use eframe::egui::{self, Color32, FontFamily, FontId, RichText, TextStyle, vec2};
use flowstate_application::Command;
use serde::{Deserialize, Serialize};

pub const SETTING: &str = "ui.note.design";
pub const BODY_SIZE: f32 = 16.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    #[default]
    Inter,
    Garamond,
    Grotesk,
    Mono,
}

impl Face {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Inter, "Inter"),
        (Self::Garamond, "Garamond"),
        (Self::Grotesk, "Grotesk"),
        (Self::Mono, "Mono"),
    ];

    fn sample(self) -> FontFamily {
        match self {
            Self::Inter => FontFamily::Proportional,
            Self::Garamond => family("Serif"),
            Self::Grotesk => family("Display"),
            Self::Mono => FontFamily::Monospace,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableLook {
    #[default]
    Grid,
    Lines,
    Gradient,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteStyle {
    pub face: Face,
    pub size: f32,
    pub width: f32,
    /// Roman numerals in the margin beside main headings.
    pub numerals: bool,
    /// One size for every heading level.
    pub uniform: bool,
    pub table: TableLook,
    /// Paper colour. Without one the page keeps the app theme's background.
    pub sheet: Option<[u8; 3]>,
    /// Colour of the printed lines. Without one they are a shade of the ink.
    pub line: Option<[u8; 3]>,
    pub spacing: f32,
    pub strength: f32,
    /// The red rule of ruled paper, left of the text.
    pub margin_rule: bool,
    pub grain: f32,
    pub grain_size: f32,
}

impl Default for NoteStyle {
    fn default() -> Self {
        Self {
            face: Face::Inter,
            size: BODY_SIZE,
            width: 820.,
            numerals: false,
            uniform: false,
            table: TableLook::Grid,
            sheet: None,
            line: None,
            spacing: 22.,
            strength: 0.35,
            margin_rule: false,
            grain: 0.,
            grain_size: 1.,
        }
    }
}

struct Preset {
    name: &'static str,
    hint: &'static str,
    style: NoteStyle,
    pattern: Pattern,
    bands: bool,
}

/// A paper colour by name, for the presets below.
fn sheet(name: &str) -> Option<[u8; 3]> {
    SHEETS
        .iter()
        .find(|(own, _)| *own == name)
        .and_then(|(_, color)| *color)
}

fn line(name: &str) -> Option<[u8; 3]> {
    LINES
        .iter()
        .find(|(own, _)| *own == name)
        .and_then(|(_, color)| *color)
}

fn presets() -> [Preset; 8] {
    let base = NoteStyle::default();
    let preset = |name, hint, style, pattern| Preset {
        name,
        hint,
        style,
        pattern,
        bands: false,
    };
    [
        Preset {
            bands: true,
            ..preset(
                "Flow",
                "Coloured heading bands and a clean sans serif",
                base,
                Pattern::Plain,
            )
        },
        preset(
            "Manuscript",
            "Garamond, numbered sections and warm, grainy paper",
            NoteStyle {
                face: Face::Garamond,
                size: 19.,
                width: 900.,
                numerals: true,
                table: TableLook::Gradient,
                sheet: sheet("Cream"),
                grain: 0.35,
                ..base
            },
            Pattern::Grid,
        ),
        preset(
            "Exercise book",
            "White paper, blue lines and a red margin",
            NoteStyle {
                margin_rule: true,
                table: TableLook::Lines,
                sheet: sheet("White"),
                line: line("Blue"),
                spacing: 24.,
                ..base
            },
            Pattern::Lined,
        ),
        preset(
            "Lab book",
            "Ivory graph paper for measurements",
            NoteStyle {
                sheet: sheet("Ivory"),
                line: line("Teal"),
                strength: 0.3,
                ..base
            },
            Pattern::Graph,
        ),
        preset(
            "Cornell",
            "A cue column for questions beside your lines",
            NoteStyle {
                width: 960.,
                table: TableLook::Lines,
                sheet: sheet("Legal yellow"),
                ..base
            },
            Pattern::Cornell,
        ),
        preset(
            "Blueprint",
            "White on blue, for engineering work",
            NoteStyle {
                face: Face::Grotesk,
                sheet: sheet("Blueprint"),
                table: TableLook::Lines,
                strength: 0.45,
                ..base
            },
            Pattern::Graph,
        ),
        preset(
            "Chalkboard",
            "Large serif type on a green board",
            NoteStyle {
                face: Face::Garamond,
                size: 20.,
                width: 880.,
                sheet: sheet("Chalkboard"),
                table: TableLook::Lines,
                grain: 0.45,
                grain_size: 1.5,
                ..base
            },
            Pattern::Plain,
        ),
        preset(
            "Terminal",
            "Monospaced text and one heading size on a dark page",
            NoteStyle {
                face: Face::Mono,
                size: 15.,
                uniform: true,
                table: TableLook::Lines,
                sheet: sheet("Night"),
                ..base
            },
            Pattern::Dots,
        ),
    ]
}

fn named(name: &str) -> TextStyle {
    TextStyle::Name(name.into())
}

fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}

impl NoteStyle {
    /// Reads a saved style. Values outside the panel's ranges are pulled back in.
    pub fn from_json(raw: &str) -> Self {
        let mut style: Self = serde_json::from_str(raw).unwrap_or_default();
        let limit = |value: f32, low: f32, high: f32, or: f32| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                or
            }
        };
        style.size = limit(style.size, 13., 26., BODY_SIZE);
        style.width = limit(style.width, 520., 1200., 820.);
        style.grain = limit(style.grain, 0., 1., 0.);
        style.grain_size = limit(style.grain_size, 0.5, 4., 1.);
        style.spacing = limit(
            style.spacing,
            *paper::SPACING.start(),
            *paper::SPACING.end(),
            22.,
        );
        style.strength = limit(style.strength, 0., 1., 0.35);
        style
    }

    /// Sets the page's fonts, and the colours that suit its paper, for everything drawn in
    /// `ui` from here on.
    pub fn apply(&self, ui: &mut egui::Ui) {
        self.apply_type(ui);
        if let Some(sheet) = self.sheet {
            let colors = theme::visuals(paper::palette(ui.visuals(), paper::rgb(sheet)));
            // Interaction settings such as cursor blinking stay the app's own.
            let text_cursor = egui::style::TextCursorStyle {
                stroke: egui::Stroke::new(
                    ui.visuals().text_cursor.stroke.width,
                    colors.text_color(),
                ),
                ..ui.visuals().text_cursor.clone()
            };
            *ui.visuals_mut() = egui::Visuals {
                text_cursor,
                ..colors
            };
        }
    }

    /// Only the fonts, for a preview beside the editor.
    pub fn apply_type(&self, ui: &mut egui::Ui) {
        let (body, strong, italic, heading) = match self.face {
            Face::Inter => (
                FontFamily::Proportional,
                family("Display"),
                None,
                family("Display"),
            ),
            Face::Garamond => (
                family("Serif"),
                family("SerifBold"),
                Some(family("SerifItalic")),
                family("Serif"),
            ),
            Face::Grotesk => (
                family("Display"),
                family("Display"),
                None,
                family("Display"),
            ),
            Face::Mono => (
                FontFamily::Monospace,
                FontFamily::Monospace,
                None,
                FontFamily::Monospace,
            ),
        };
        let style = ui.style_mut();
        for (name, family) in [
            ("note", Some(body)),
            ("note-strong", Some(strong)),
            ("note-italic", italic),
            ("note-heading", Some(heading)),
        ] {
            match family {
                Some(family) => style
                    .text_styles
                    .insert(named(name), FontId::new(self.size, family)),
                None => style.text_styles.remove(&named(name)),
            };
        }
    }

    /// Paper grain over `view`: one small noise tile, repeated from `origin` so that it
    /// scrolls with the text.
    pub fn grain_shape(&self, ui: &egui::Ui, view: egui::Rect, origin: egui::Pos2) -> egui::Shape {
        if self.grain <= 0.01 {
            return egui::Shape::Noop;
        }
        const TILE: usize = 128;
        let id = egui::Id::new("note-grain");
        let texture = ui
            .data(|data| data.get_temp::<egui::TextureHandle>(id))
            .unwrap_or_else(|| {
                let mut seed = 0x9E37_79B9_u32;
                let pixels = (0..TILE * TILE)
                    .map(|_| {
                        seed ^= seed << 13;
                        seed ^= seed >> 17;
                        seed ^= seed << 5;
                        Color32::from_white_alpha((seed >> 24) as u8 / 2)
                    })
                    .collect();
                let texture = ui.ctx().load_texture(
                    "note-grain",
                    egui::ColorImage::new([TILE, TILE], pixels),
                    egui::TextureOptions::NEAREST,
                );
                ui.data_mut(|data| data.insert_temp(id, texture.clone()));
                texture
            });
        let visible = view.intersect(ui.clip_rect());
        if !visible.is_positive() {
            return egui::Shape::Noop;
        }
        // Each tile is its own quad, because not every renderer repeats textures.
        let tile = TILE as f32 * self.grain_size;
        let color = ui
            .visuals()
            .text_color()
            .gamma_multiply(0.04 + 0.2 * self.grain);
        let first = ((visible.min - origin) / tile).floor();
        let last = ((visible.max - origin) / tile).ceil();
        let mut mesh = egui::Mesh::with_texture(texture.id());
        for row in first.y as i32..last.y as i32 {
            for column in first.x as i32..last.x as i32 {
                let whole = egui::Rect::from_min_size(
                    origin + egui::vec2(column as f32, row as f32) * tile,
                    egui::Vec2::splat(tile),
                );
                let part = whole.intersect(visible);
                if part.is_positive() {
                    let uv = |p: egui::Pos2| ((p - whole.min) / tile).to_pos2();
                    let uv = egui::Rect::from_min_max(uv(part.min), uv(part.max));
                    mesh.add_rect_with_uv(part, uv, color);
                }
            }
        }
        egui::Shape::mesh(mesh)
    }
}

fn font(ui: &egui::Ui, name: &str) -> Option<FontId> {
    ui.style().text_styles.get(&named(name)).cloned()
}

/// Body text size of the page being drawn.
pub fn size(ui: &egui::Ui) -> f32 {
    font(ui, "note").map_or(BODY_SIZE, |font| font.size)
}

/// The font for a run of text, and whether egui has to slant it for italics.
pub fn text_font(ui: &egui::Ui, strong: bool, emphasis: bool, code: bool) -> (FontId, bool) {
    let size = size(ui);
    if code {
        return (FontId::monospace(size - 1.), emphasis);
    }
    if strong {
        // Inter ships as one weight; the display face carries bold text.
        let font = font(ui, "note-strong").unwrap_or_else(|| FontId::new(size, family("Display")));
        return (font, emphasis);
    }
    if emphasis && let Some(font) = font(ui, "note-italic") {
        return (font, false);
    }
    (
        font(ui, "note").unwrap_or_else(|| FontId::proportional(size)),
        emphasis,
    )
}

/// Whether a page style applies here, as it does in the reader.
pub fn styled(ui: &egui::Ui) -> bool {
    ui.style().text_styles.contains_key(&named("note-heading"))
}

pub fn heading_font(ui: &egui::Ui, size: f32) -> FontId {
    let family = font(ui, "note-heading").map_or_else(|| family("Display"), |font| font.family);
    FontId::new(size, family)
}

pub fn roman(mut number: usize) -> String {
    let mut text = String::new();
    for (value, digits) in [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while number >= value && text.len() < 24 {
            text.push_str(digits);
            number -= value;
        }
    }
    text
}

impl App {
    pub fn save_note_style(&mut self) {
        if let Ok(value) = serde_json::to_string(&self.reader.style) {
            self.send(Command::SetSetting {
                key: SETTING.into(),
                value,
            });
        }
    }

    /// Opens or closes the page design menu of the note being read. Elsewhere it goes to the
    /// same controls in Settings.
    pub fn toggle_page_design(&mut self) {
        if self.page == Page::Notes && self.has_editor && !self.reader.editing {
            self.reader.design_open = !self.reader.design_open;
        } else {
            self.open_page_settings();
        }
    }

    pub(crate) fn open_page_settings(&mut self) {
        self.settings_section = SettingsSection::Notes;
        self.page = Page::Settings;
    }

    pub(crate) fn set_paper(&mut self, pattern: Pattern) {
        self.reader.paper = pattern;
        self.send(Command::SetSetting {
            key: "ui.note.paper".into(),
            value: pattern.key().into(),
        });
    }

    pub fn apply_note_preset(&mut self, name: &str) {
        let Some(preset) = presets().into_iter().find(|preset| preset.name == name) else {
            return;
        };
        self.reader.style = preset.style;
        self.save_note_style();
        self.set_paper(preset.pattern);
        if self.reader.plain_headings == preset.bands {
            self.toggle_highlight();
        }
    }

    /// Takes a changed style over at once and saves it when the pointer is let go, because a
    /// dragged slider changes it on every frame.
    fn change_style(&mut self, ui: &egui::Ui, style: NoteStyle) {
        if self.reader.style != style {
            self.reader.style = style;
            self.reader.style_unsaved = true;
        }
        if self.reader.style_unsaved && !ui.input(|input| input.pointer.any_down()) {
            self.reader.style_unsaved = false;
            self.save_note_style();
        }
    }

    /// The menu under a note's page design button: what changes from note to note.
    pub(crate) fn page_design_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_width(372.);
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        theme::tracking(ui, "PRESETS", 10., 1.);
        self.preset_cards(ui);
        ui.add_space(6.);
        theme::tracking(ui, "PAPER", 10., 1.);
        let mut style = self.reader.style;
        sheet_swatches(ui, &mut style);
        ui.add_space(6.);
        theme::tracking(ui, "PATTERN", 10., 1.);
        self.pattern_tiles(ui);
        ui.add_space(4.);
        ui.horizontal(|ui| {
            widgets::switch(ui, &mut style.margin_rule);
            ui.label("Red margin line");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.link("All page settings").clicked() {
                    self.reader.design_open = false;
                    self.open_page_settings();
                }
            });
        });
        self.change_style(ui, style);
    }

    fn preset_cards(&mut self, ui: &mut egui::Ui) {
        let gap = ui.spacing().item_spacing.x;
        let columns = ((ui.available_width() + gap) / 92.).floor().clamp(2., 8.);
        let width = ((ui.available_width() + gap) / columns - gap)
            .floor()
            .min(120.);
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for preset in presets() {
                let current = self.reader.style == preset.style
                    && self.reader.paper == preset.pattern
                    && self.reader.plain_headings != preset.bands;
                if preset_card(ui, &preset, current, width).clicked() {
                    chosen = Some(preset.name);
                }
            }
        });
        if let Some(name) = chosen {
            self.apply_note_preset(name);
        }
    }

    fn pattern_tiles(&mut self, ui: &mut egui::Ui) {
        let gap = ui.spacing().item_spacing.x;
        let columns = ((ui.available_width() + gap) / 78.).floor().clamp(2., 9.);
        let width = ((ui.available_width() + gap) / columns - gap)
            .floor()
            .min(92.);
        let style = self.reader.style;
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for (pattern, name, _, hint) in PATTERNS {
                let current = self.reader.paper == pattern;
                let response = tile(ui, vec2(width, 40.), name, hint, current, |ui, rect| {
                    let app = ui.style().clone();
                    style.apply(ui);
                    paper::tile(ui, rect, &style, pattern);
                    ui.set_style(app);
                });
                if response.clicked() {
                    chosen = Some(pattern);
                }
            }
        });
        if let Some(pattern) = chosen {
            self.set_paper(pattern);
        }
    }

    /// Everything about the note page, for Settings. A sample shows each change.
    pub fn page_design(&mut self, ui: &mut egui::Ui) {
        group(
            ui,
            "Presets",
            "A starting point for paper, type and headings. Change anything below afterwards.",
            |ui| self.preset_cards(ui),
        );
        let mut style = self.reader.style;
        group(
            ui,
            "Paper",
            "Fills the whole page when you read a note. The editor stays plain.",
            |ui| {
                row(ui, "Colour", "Text and links adapt to it.", |ui| {
                    ui.vertical(|ui| sheet_swatches(ui, &mut style));
                });
                ui.add_space(10.);
                ui.label(RichText::new("Pattern").strong());
                ui.add_space(4.);
                self.pattern_tiles(ui);
                ui.add_space(10.);
                row(ui, "Line colour", "", |ui| {
                    line_swatches(ui, &mut style);
                });
                row(ui, "Line spacing", "", |ui| {
                    widgets::slider(
                        ui,
                        egui::Slider::new(&mut style.spacing, paper::SPACING)
                            .step_by(1.)
                            .suffix(" pt"),
                    );
                });
                row(ui, "Line strength", "", |ui| {
                    widgets::slider(ui, percent(&mut style.strength));
                });
                row(ui, "Red margin line", "", |ui| {
                    widgets::switch(ui, &mut style.margin_rule);
                });
                row(ui, "Grain", "The tooth of real paper.", |ui| {
                    widgets::slider(ui, percent(&mut style.grain));
                });
                if style.grain > 0.01 {
                    row(ui, "Grain size", "", |ui| {
                        widgets::slider(
                            ui,
                            egui::Slider::new(&mut style.grain_size, 0.5..=4.).max_decimals(1),
                        );
                    });
                }
            },
        );
        group(ui, "Text", "", |ui| {
            row(ui, "Typeface", "", |ui| {
                for (face, name) in Face::ALL {
                    ui.selectable_value(
                        &mut style.face,
                        face,
                        RichText::new(name).font(FontId::new(15., face.sample())),
                    );
                }
            });
            row(ui, "Text size", "", |ui| {
                widgets::slider(
                    ui,
                    egui::Slider::new(&mut style.size, 13.0..=26.)
                        .step_by(1.)
                        .suffix(" pt"),
                );
            });
            row(ui, "Line width", "How far a line of text runs.", |ui| {
                widgets::slider(
                    ui,
                    egui::Slider::new(&mut style.width, 520.0..=1200.)
                        .step_by(20.)
                        .suffix(" pt"),
                );
            });
        });
        group(ui, "Headings and tables", "", |ui| {
            row(
                ui,
                "Coloured bands",
                "Headings on a band of colour, and matching list markers.",
                |ui| {
                    let mut bands = !self.reader.plain_headings;
                    if widgets::switch(ui, &mut bands).changed() {
                        self.toggle_highlight();
                    }
                },
            );
            row(ui, "Roman numerals", "Number the main sections.", |ui| {
                widgets::switch(ui, &mut style.numerals);
            });
            row(ui, "One size for every level", "", |ui| {
                widgets::switch(ui, &mut style.uniform);
            });
            row(ui, "Tables", "", |ui| {
                for (look, name) in [
                    (TableLook::Grid, "Grid"),
                    (TableLook::Lines, "Lines"),
                    (TableLook::Gradient, "Gradient"),
                ] {
                    ui.selectable_value(&mut style.table, look, name);
                }
            });
        });
        self.change_style(ui, style);
    }

    /// A short note on the chosen paper, filling `rect`.
    pub(crate) fn page_sample(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let doc = self
            .reader
            .sample
            .get_or_insert_with(|| std::sync::Arc::new(Document::parse(SAMPLE)))
            .clone();
        let (style, pattern) = (self.reader.style, self.reader.paper);
        let bands = !self.reader.plain_headings;
        let border = ui.visuals().widgets.noninteractive.bg_stroke;
        let mut page = ui.new_child(egui::UiBuilder::new().id_salt("page-sample").max_rect(rect));
        page.shrink_clip_rect(rect);
        paper::page(
            &mut page,
            &style,
            Some(pattern),
            doc.has_side_notes(),
            egui::ScrollArea::vertical()
                .id_salt("page-sample-scroll")
                .auto_shrink([false, false]),
            |ui| {
                ui.add_space(18.);
                ui.label(
                    RichText::new("Magnetic fields").font(heading_font(ui, style.size * 1.75)),
                );
                ui.add_space(6.);
                let caps = crate::document::RenderCapabilities {
                    style,
                    ..Default::default()
                };
                doc.show_with_circuit(ui, &mut Default::default(), None, true, bands, caps, None);
                ui.add_space(24.);
            },
        );
        ui.painter()
            .rect_stroke(rect, 9., border, egui::StrokeKind::Inside);
    }
}

const SAMPLE: &str = include_str!("../assets/page-sample.md");

fn percent(value: &mut f32) -> egui::Slider<'_> {
    egui::Slider::new(value, 0.0..=1.)
        .custom_formatter(|value, _| format!("{:.0} %", value * 100.))
        .custom_parser(|text| {
            text.trim_end_matches(['%', ' '])
                .parse::<f64>()
                .ok()
                .map(|value| value / 100.)
        })
}

/// A picture to choose with its name underneath.
fn tile(
    ui: &mut egui::Ui,
    picture: egui::Vec2,
    name: &str,
    hint: &str,
    current: bool,
    draw: impl FnOnce(&mut egui::Ui, egui::Rect),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(picture + vec2(0., 19.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::RadioButton,
            ui.is_enabled(),
            current,
            name,
        )
    });
    if ui.is_rect_visible(rect) {
        let frame = egui::Rect::from_min_size(rect.min, picture);
        let ink = ui.visuals().text_color();
        let weak = ui.visuals().weak_text_color();
        let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
        draw(ui, frame);
        let hot = response.hovered() || response.has_focus();
        let stroke = if current {
            egui::Stroke::new(2_f32, ink)
        } else if hot {
            egui::Stroke::new(1_f32, weak)
        } else {
            egui::Stroke::new(1_f32, border)
        };
        ui.painter()
            .rect_stroke(frame, 5., stroke, egui::StrokeKind::Inside);
        ui.painter().text(
            egui::pos2(rect.center().x, rect.bottom()),
            egui::Align2::CENTER_BOTTOM,
            name,
            FontId::proportional(11.),
            if current { ink } else { weak },
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint)
}

fn preset_card(ui: &mut egui::Ui, preset: &Preset, current: bool, width: f32) -> egui::Response {
    tile(
        ui,
        vec2(width, 50.),
        preset.name,
        preset.hint,
        current,
        |ui, rect| {
            let app = ui.style().clone();
            preset.style.apply(ui);
            paper::tile(ui, rect, &preset.style, preset.pattern);
            let ink = ui.visuals().text_color();
            let left = rect.left_center() + vec2(12., 0.);
            if preset.bands {
                let band =
                    egui::Rect::from_min_size(left - vec2(4., 12.), vec2(rect.width() - 16., 24.));
                let blue =
                    theme::surface(ui.visuals().panel_fill, crate::document::tone_color(0), 0.5);
                ui.painter().rect_filled(band, 3., blue);
            }
            let mut from = left;
            if preset.style.numerals {
                let numeral = ui.painter().text(
                    from,
                    egui::Align2::LEFT_CENTER,
                    "II",
                    heading_font(ui, 15.),
                    ui.visuals().weak_text_color(),
                );
                from.x = numeral.right() + 6.;
            }
            ui.painter().text(
                from,
                egui::Align2::LEFT_CENTER,
                "Aa",
                heading_font(ui, 19.),
                ink,
            );
            ui.set_style(app);
        },
    )
}

fn sheet_swatches(ui: &mut egui::Ui, style: &mut NoteStyle) {
    let ready = SHEETS.iter().any(|(_, color)| *color == style.sheet);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5., 4.);
        for (name, color) in SHEETS {
            let fill = color.map_or(ui.visuals().panel_fill, paper::rgb);
            if widgets::swatch(ui, fill, name, style.sheet == color).clicked() {
                style.sheet = color;
            }
        }
        let mut own = style.sheet.unwrap_or([247, 240, 221]);
        if widgets::own_color(ui, &mut own, !ready).changed() {
            style.sheet = Some(own);
        }
    });
}

fn line_swatches(ui: &mut egui::Ui, style: &mut NoteStyle) {
    let ready = LINES.iter().any(|(_, color)| *color == style.line);
    ui.spacing_mut().item_spacing.x = 5.;
    for (name, color) in LINES {
        let fill = color.map_or(ui.visuals().weak_text_color(), paper::rgb);
        if widgets::swatch(ui, fill, name, style.line == color).clicked() {
            style.line = color;
        }
    }
    let mut own = style.line.unwrap_or([58, 124, 204]);
    if widgets::own_color(ui, &mut own, !ready).changed() {
        style.line = Some(own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_styles_survive_bad_values() {
        let style = NoteStyle {
            face: Face::Garamond,
            size: 19.,
            sheet: Some([1, 2, 3]),
            ..Default::default()
        };
        let raw = serde_json::to_string(&style).unwrap();
        assert_eq!(NoteStyle::from_json(&raw), style);
        assert_eq!(NoteStyle::from_json("not json"), NoteStyle::default());
        let odd = NoteStyle::from_json(r#"{"size": 900, "spacing": 0, "width": 1, "sheet": null}"#);
        assert_eq!((odd.size, odd.spacing, odd.width), (26., 14., 520.));
        assert_eq!(odd.sheet, None);
        for preset in presets() {
            let raw = serde_json::to_string(&preset.style).unwrap();
            assert_eq!(NoteStyle::from_json(&raw), preset.style, "{}", preset.name);
        }
        assert_eq!(roman(14), "XIV");
        assert_eq!(roman(49), "XLIX");
    }
}
