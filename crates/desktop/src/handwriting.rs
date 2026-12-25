//! Capture photos or canvas ink and review the transcription before changing a note.
use crate::{
    app::{App, Page},
    canvas_render,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use eframe::egui::{self, ColorImage, RichText};
use flowstate_ai::{Cancellation, Event, Provider, handwriting::Mode};
use flowstate_domain::{FeaturePlugin, MAX_TEXT, Stroke};
use std::{io::Cursor, path::PathBuf, sync::mpsc, thread};

struct Prepared {
    png: String,
    preview: ColorImage,
}
enum Source {
    Photo(PathBuf),
    Ink(Vec<Stroke>),
}
enum Outcome {
    Prepared(Result<Prepared, String>),
    Transcribed(Result<String, String>),
}
/// Which AI reads the page. Local is the offline default.
#[derive(Clone, Copy, Default, PartialEq)]
enum Engine {
    #[default]
    Local,
    Provider(usize),
}
#[derive(Default)]
pub struct Handwriting {
    engine: Engine,
    mode: Mode,
    preview_result: bool,
    preview: Option<egui::TextureHandle>,
    png: Option<String>,
    result: String,
    error: String,
    worker: Option<mpsc::Receiver<Outcome>>,
    cancel: Option<Cancellation>,
}

fn prepare(source: Source) -> anyhow::Result<Prepared> {
    match source {
        Source::Photo(path) => {
            let (url, preview) = canvas_render::import_image(&path)?;
            let png = url
                .strip_prefix("data:image/png;base64,")
                .ok_or_else(|| anyhow::anyhow!("Could not prepare PNG"))?
                .into();
            Ok(Prepared { png, preview })
        }
        Source::Ink(mut strokes) => {
            let (mut left, mut top, mut right, mut bottom) = (
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            );
            for stroke in strokes.iter_mut().filter(|s| !s.erase) {
                stroke.color = [0, 0, 0];
                for [x, y] in &stroke.points {
                    left = left.min(x - stroke.width);
                    top = top.min(y - stroke.width);
                    right = right.max(x + stroke.width);
                    bottom = bottom.max(y + stroke.width);
                }
            }
            anyhow::ensure!(
                left.is_finite(),
                "Draw letters or equations with the pen first"
            );
            let zoom = (1500. / (right - left).max(bottom - top).max(1.)).min(3.);
            let size = [
                ((right - left) * zoom).ceil() as u32 + 40,
                ((bottom - top) * zoom).ceil() as u32 + 40,
            ];
            let ink = canvas_render::raster_strokes(
                &strokes,
                size[0],
                size[1],
                zoom,
                [20. - left * zoom, 20. - top * zoom],
            )?;
            anyhow::ensure!(
                ink.pixels.iter().any(|p| p.a() > 0),
                "There is no visible ink to read"
            );
            let gray = ink
                .pixels
                .iter()
                .map(|pixel| 255 - pixel.a())
                .collect::<Vec<_>>();
            let image = image::GrayImage::from_raw(size[0], size[1], gray)
                .ok_or_else(|| anyhow::anyhow!("Could not prepare canvas image"))?;
            let mut png = Cursor::new(Vec::new());
            image.write_to(&mut png, image::ImageFormat::Png)?;
            let preview =
                ColorImage::from_gray([size[0] as usize, size[1] as usize], image.as_raw());
            Ok(Prepared {
                png: STANDARD.encode(png.into_inner()),
                preview,
            })
        }
    }
}
impl Handwriting {
    fn prepare(&mut self, ctx: &egui::Context, source: Source) {
        if self.worker.is_some() {
            return;
        }
        self.error.clear();
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        let wake = ctx.clone();
        thread::spawn(move || {
            let result = prepare(source).map_err(|e| e.to_string());
            let _ = tx.send(Outcome::Prepared(result));
            wake.request_repaint();
        });
    }
    fn transcribe(&mut self, ctx: &egui::Context, provider: Provider, session_key: String) {
        let Some(png) = self.png.clone() else {
            return;
        };
        if self.worker.is_some() {
            return;
        }
        self.error.clear();
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        let cancel = Cancellation::default();
        self.cancel = Some(cancel.clone());
        let wake = ctx.clone();
        let mode = self.mode;
        thread::spawn(move || {
            let mut result = String::new();
            let response = flowstate_ai::handwriting::recognize(
                &provider,
                &png,
                mode,
                &session_key,
                &cancel,
                |event| {
                    if let Event::Text(text) = event {
                        result.push_str(&text);
                        if result.len() > 256 * 1024 {
                            cancel.cancel();
                        }
                    }
                },
            )
            .and_then(|()| {
                let clean = result.trim().to_owned();
                anyhow::ensure!(!clean.is_empty(), "The model returned an empty transcript");
                Ok(clean)
            })
            .map_err(|error| error.to_string());
            let _ = tx.send(Outcome::Transcribed(response));
            wake.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.worker else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.worker = None;
                self.cancel = None;
                self.error = "Handwriting worker stopped".into();
                return;
            }
        };
        self.worker = None;
        self.cancel = None;
        match result {
            Outcome::Prepared(Ok(prepared)) => {
                self.preview = Some(ctx.load_texture(
                    "handwriting-source",
                    prepared.preview,
                    egui::TextureOptions::LINEAR,
                ));
                self.png = Some(prepared.png);
                self.result.clear();
            }
            Outcome::Transcribed(Ok(text)) => self.result = text,
            Outcome::Prepared(Err(error)) | Outcome::Transcribed(Err(error)) => self.error = error,
        }
    }
}
impl App {
    pub fn capture_canvas_ink(&mut self, ctx: &egui::Context) {
        self.read_ink(ctx, self.board.strokes.clone());
    }

    /// Opens the handwriting page with these strokes to turn into text.
    pub fn read_ink(&mut self, ctx: &egui::Context, strokes: Vec<Stroke>) {
        self.handwriting.prepare(ctx, Source::Ink(strokes));
        self.page = Page::Handwriting;
    }

    pub fn poll_handwriting(&mut self, ctx: &egui::Context) {
        self.handwriting.poll(ctx);
    }

    pub fn handwriting_page(&mut self, ui: &mut egui::Ui) {
        ui.heading("Handwriting");
        if !self.plugin_enabled(FeaturePlugin::AiAssistant) {
            ui.label(RichText::new("The AI Assistant plugin reads handwriting. It is off.").weak());
            if ui.button("Enable AI Assistant plugin").clicked() {
                self.feature_plugins
                    .set_enabled(FeaturePlugin::AiAssistant, true);
                self.save_feature_plugins();
            }
            return;
        }
        ui.label(
            RichText::new(
                "Turn a photo, canvas ink or what you wrote on a note into Markdown, LaTeX equations and CircuiTikZ circuits. Local AI runs offline on this computer.",
            )
            .weak(),
        );
        ui.add_space(10.);
        egui::ScrollArea::vertical()
            .id_salt("handwriting-page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width().min(1320.);
                if width < 820. {
                    ui.set_max_width(width);
                    self.handwriting_source(ui);
                    ui.add_space(12.);
                    self.handwriting_review(ui);
                    return;
                }
                ui.horizontal_top(|ui| {
                    let side = (width * 0.42).floor();
                    let column = egui::Layout::top_down(egui::Align::Min);
                    ui.allocate_ui_with_layout(egui::vec2(side, 0.), column, |ui| {
                        ui.set_width(side);
                        self.handwriting_source(ui);
                    });
                    ui.add_space(12.);
                    let rest = width - side - 12. - ui.spacing().item_spacing.x * 2.;
                    ui.allocate_ui_with_layout(egui::vec2(rest, 0.), column, |ui| {
                        ui.set_width(rest);
                        self.handwriting_review(ui);
                    });
                });
            });
    }

    /// The page to read and how to read it.
    fn handwriting_source(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        crate::theme::card(ui, 16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.strong("Source");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let idle = self.handwriting.worker.is_none();
                    if ui
                        .add_enabled(idle, egui::Button::new("Choose photo"))
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Image", &["png", "jpg", "jpeg"])
                            .pick_file()
                    {
                        self.handwriting.prepare(&ctx, Source::Photo(path));
                    }
                    let ink = idle && !self.board.strokes.is_empty();
                    if ui
                        .add_enabled(ink, egui::Button::new("Use canvas ink"))
                        .on_disabled_hover_text("Draw on the Canvas page first")
                        .clicked()
                    {
                        self.capture_canvas_ink(&ctx);
                    }
                });
            });
            ui.add_space(6.);
            let size = egui::vec2(ui.available_width(), 300.);
            if let Some(preview) = &self.handwriting.preview {
                let image = preview.size_vec2();
                let scale = (size.y / image.y).min(size.x / image.x).min(1.);
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Image::new(preview)
                            .fit_to_exact_size(image * scale)
                            .alt_text("Source handwriting"),
                    );
                });
            } else {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(size.x, 170.), egui::Sense::hover());
                let weak = ui.visuals().weak_text_color();
                crate::widgets::dashed_rect(ui.painter(), rect.shrink(1.), weak);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Choose a photo, or draw on the canvas and capture it",
                    egui::FontId::proportional(13.),
                    weak,
                );
            }
            ui.add_space(8.);
            self.recognition_controls(ui, &ctx);
            if !self.handwriting.error.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &self.handwriting.error);
            }
        });
    }

    /// The transcription, to compare with the source before it goes into a note.
    fn handwriting_review(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        crate::theme::card(ui, 16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong("Review transcription");
            if self.handwriting.result.is_empty() {
                ui.label(
                    RichText::new("The recognized text appears here, ready to check and correct.")
                        .weak(),
                );
                return;
            }
            ui.label(
                RichText::new("Compare uncertain words, equations, and units with the image.")
                    .weak(),
            );
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.handwriting.preview_result, false, "Markdown");
                ui.selectable_value(&mut self.handwriting.preview_result, true, "Preview");
            });
            if self.handwriting.preview_result {
                crate::theme::card(ui, 10).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    crate::notes::markdown(ui, &self.handwriting.result);
                });
            } else {
                ui.add(
                    egui::TextEdit::multiline(&mut self.handwriting.result)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(f32::INFINITY)
                        .desired_rows(12),
                );
            }
            // Check the transcribed working before it goes into a note.
            let doc = crate::document::Document::parse(&self.handwriting.result);
            let (findings, equations) = doc.step_report();
            if let Some(first) = findings.first() {
                ui.horizontal_wrapped(|ui| {
                    crate::widgets::inline_icon(
                        ui,
                        crate::widgets::Icon::Warning,
                        crate::theme::IMPORTANT,
                    );
                    ui.label(RichText::new("Step check:").strong());
                    ui.label(&first.hint);
                })
                .response
                .on_hover_text(&first.why);
            } else if equations {
                ui.label(
                    RichText::new("Step check: no slips found in the equations.")
                        .small()
                        .weak(),
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.can_replace_editor(), egui::Button::new("New note"))
                    .clicked()
                {
                    self.open_note(0);
                    self.editor.title = "Handwritten notes".into();
                    self.editor.content = self.handwriting.result.clone();
                    self.reader.editing = false;
                    self.focus_title = false;
                    self.changed();
                }
                let insert = self.has_editor
                    && !self.deleting_note
                    && self.editor.content.len() + self.handwriting.result.len() + 25 <= MAX_TEXT;
                if ui
                    .add_enabled(insert, egui::Button::new("Append to current note"))
                    .on_hover_text(&self.editor.title)
                    .clicked()
                {
                    self.editor.content.push_str("\n\n## Handwritten notes\n\n");
                    self.editor.content.push_str(&self.handwriting.result);
                    self.page = Page::Notes;
                    self.changed();
                }
                if ui.button("Copy Markdown").clicked() {
                    ctx.copy_text(self.handwriting.result.clone());
                }
            });
        });
    }
}

impl App {
    /// Mode, engine, setup help, and the Recognize button.
    fn recognition_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Recognize");
            for mode in Mode::ALL {
                let hint = match mode {
                    Mode::Auto => "Text, equations, and circuits on one page",
                    Mode::Text => "Mostly writing; equations stay inline",
                    Mode::Math => "Derivations and formulas, symbol by symbol",
                    Mode::Circuit => "A hand-drawn circuit becomes CircuiTikZ",
                };
                ui.selectable_value(&mut self.handwriting.mode, mode, mode.label())
                    .on_hover_text(hint);
            }
        });
        let local = self.local_ai.vision_model();
        let engine_label = |engine: Engine, app: &App| match engine {
            Engine::Local => match &local {
                Some(model) => format!("Local AI · {model} (offline)"),
                None => "Local AI (offline)".into(),
            },
            Engine::Provider(index) => app
                .assistant
                .providers
                .get(index)
                .map(|p| {
                    if flowstate_ai::handwriting::is_local(p) {
                        format!("{} (offline)", p.name)
                    } else {
                        format!("{} (online)", p.name)
                    }
                })
                .unwrap_or_else(|| "Removed connection".into()),
        };
        if let Engine::Provider(index) = self.handwriting.engine
            && index >= self.assistant.providers.len()
        {
            self.handwriting.engine = Engine::Local;
        }
        let selected = engine_label(self.handwriting.engine, self);
        let mut engine = self.handwriting.engine;
        ui.horizontal(|ui| {
            ui.label("Using");
            egui::ComboBox::from_id_salt("handwriting-engine")
                .selected_text(selected)
                .width(300.)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut engine,
                        Engine::Local,
                        engine_label(Engine::Local, self),
                    );
                    for index in 0..self.assistant.providers.len() {
                        let label = engine_label(Engine::Provider(index), self);
                        ui.selectable_value(&mut engine, Engine::Provider(index), label);
                    }
                });
        });
        self.handwriting.engine = engine;
        let provider = match engine {
            Engine::Local => {
                if !crate::local_ai::setup_card(ui, &mut self.local_ai, true) {
                    None
                } else {
                    self.local_ai.vision_provider()
                }
            }
            Engine::Provider(index) => {
                let provider = self.assistant.providers[index].clone();
                if !flowstate_ai::handwriting::is_local(&provider) {
                    let host = provider
                        .base_url
                        .split("://")
                        .nth(1)
                        .unwrap_or(&provider.base_url)
                        .split(['/', ':'])
                        .next()
                        .unwrap_or_default()
                        .to_owned();
                    crate::widgets::callout(
                        ui,
                        crate::theme::IMPORTANT,
                        &format!(
                            "This image will be sent to {host}. The model must accept images."
                        ),
                    );
                }
                Some(provider)
            }
        };
        ui.horizontal_wrapped(|ui| {
            let valid = provider.is_some()
                && self.handwriting.png.is_some()
                && self.handwriting.worker.is_none();
            let label = if self.handwriting.result.is_empty() {
                "Recognize"
            } else {
                "Recognize again"
            };
            if ui
                .add_enabled(valid, egui::Button::new(label))
                .on_disabled_hover_text(if self.handwriting.png.is_none() {
                    "Choose a photo or capture canvas ink first"
                } else {
                    "Set up an AI first"
                })
                .clicked()
                && let Some(provider) = provider
            {
                let key = if matches!(engine, Engine::Provider(_)) {
                    self.assistant.session_key.clone()
                } else {
                    String::new()
                };
                self.handwriting.transcribe(ctx, provider, key);
            }
            if self.handwriting.worker.is_some() {
                ui.spinner();
            }
            if let Some(cancel) = &self.handwriting.cancel
                && ui.button("Cancel").clicked()
            {
                cancel.cancel();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canvas_capture_crops_ink_and_rejects_a_fully_erased_page() {
        let pen = Stroke {
            points: vec![[500., 800.], [550., 805.]],
            width: 4.,
            color: [255, 255, 255],
            erase: false,
        };
        let image = prepare(Source::Ink(vec![pen.clone()])).unwrap();
        assert!(image.png.starts_with("iVBORw0KGgo"));
        assert!(image.preview.size[0] < 300 && image.preview.size[1] < 100);
        assert!(image.preview.pixels.iter().any(|p| p.r() < 80));
        assert_eq!(image.preview.pixels[0], egui::Color32::WHITE);
        let erase = Stroke {
            erase: true,
            width: 8.,
            ..pen.clone()
        };
        assert!(prepare(Source::Ink(vec![pen, erase])).is_err());
    }
}
