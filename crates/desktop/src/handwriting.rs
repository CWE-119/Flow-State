//! Capture photos or canvas ink and review the transcription before changing a note.
use crate::{
    app::{App, Page},
    canvas_render,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use eframe::egui::{self, ColorImage, RichText};
use focusflow_ai::{Cancellation, Event, Provider};
use focusflow_domain::{MAX_TEXT, Stroke};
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
#[derive(Default)]
pub struct Handwriting {
    pub open: bool,
    model: String,
    provider: Option<usize>,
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
                "Draw letters or equations on the canvas first"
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
                "The canvas has no visible ink to transcribe"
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
        self.open = true;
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
    fn transcribe(&mut self, ctx: &egui::Context, provider: Provider) {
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
        thread::spawn(move || {
            let mut result = String::new();
            let response =
                focusflow_ai::handwriting::transcribe(&provider, &png, &cancel, |event| {
                    if let Event::Text(text) = event {
                        result.push_str(&text);
                        if result.len() > 256 * 1024 {
                            cancel.cancel();
                        }
                    }
                })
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
        self.handwriting
            .prepare(ctx, Source::Ink(self.board.strokes.clone()));
    }
    pub fn handwriting_window(&mut self, ctx: &egui::Context) {
        self.handwriting.poll(ctx);
        if !self.handwriting.open {
            return;
        }
        let mut open = true;
        let width = (ctx.content_rect().width() - 70.).clamp(360., 720.);
        egui::Window::new("Handwriting capture")
            .open(&mut open)
            .default_width(width)
            .max_width(width + 14.)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 170.).max(240.))
                    .show(ui, |ui| {
                        ui.label(
                            "Transcribe an image or canvas ink with a local Ollama vision model.",
                        );
                        if ui
                            .add_enabled(
                                self.handwriting.worker.is_none(),
                                egui::Button::new("Choose photo"),
                            )
                            .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("Image", &["png", "jpg", "jpeg"])
                                .pick_file()
                        {
                            self.handwriting.prepare(ctx, Source::Photo(path));
                        }
                        if let Some(preview) = &self.handwriting.preview {
                            let size = preview.size_vec2();
                            let scale = (260. / size.y).min(ui.available_width() / size.x).min(1.);
                            ui.add(
                                egui::Image::new(preview)
                                    .fit_to_exact_size(size * scale)
                                    .alt_text("Source handwriting"),
                            );
                        }
                        ui.separator();
                        let choices: Vec<_> = self
                            .assistant
                            .providers
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| focusflow_ai::handwriting::local_endpoint(p).is_ok())
                            .collect();
                        let label = choices
                            .iter()
                            .find(|(i, _)| Some(*i) == self.handwriting.provider)
                            .map(|(_, p)| p.name.as_str())
                            .unwrap_or("Enter a local model");
                        egui::ComboBox::from_id_salt("handwriting-provider")
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.handwriting.provider,
                                    None,
                                    "Enter a local model",
                                );
                                for (i, p) in &choices {
                                    ui.selectable_value(
                                        &mut self.handwriting.provider,
                                        Some(*i),
                                        &p.name,
                                    );
                                }
                            });
                        let provider = choices
                            .iter()
                            .find(|(i, _)| Some(*i) == self.handwriting.provider)
                            .map(|(_, p)| (*p).clone());
                        if provider.is_none() {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.handwriting.model)
                                    .hint_text("Installed Ollama vision model name")
                                    .char_limit(200),
                            );
                        }
                        let provider = provider.unwrap_or_else(|| Provider {
                            model: self.handwriting.model.trim().into(),
                            ..Default::default()
                        });
                        ui.horizontal_wrapped(|ui| {
                            let valid = self.handwriting.png.is_some()
                                && self.handwriting.worker.is_none()
                                && !provider.model.is_empty();
                            if ui
                                .add_enabled(valid, egui::Button::new("Transcribe locally"))
                                .clicked()
                            {
                                self.handwriting.transcribe(ctx, provider);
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
                        if !self.handwriting.error.is_empty() {
                            ui.colored_label(ui.visuals().error_fg_color, &self.handwriting.error);
                        }
                        if self.handwriting.result.is_empty() {
                            return;
                        }
                        ui.separator();
                        ui.strong("Review transcription");
                        ui.label(
                            RichText::new(
                                "Compare uncertain words, equations, and units with the image.",
                            )
                            .weak(),
                        );
                        ui.add(
                            egui::TextEdit::multiline(&mut self.handwriting.result)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .desired_rows(7),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Copy Markdown").clicked() {
                                ctx.copy_text(self.handwriting.result.clone());
                            }
                            if ui
                                .add_enabled(
                                    self.can_replace_editor(),
                                    egui::Button::new("New note"),
                                )
                                .clicked()
                            {
                                self.open_note(0);
                                self.editor.title = "Handwritten notes".into();
                                self.editor.content = self.handwriting.result.clone();
                                self.reader.editing = false;
                                self.focus_title = false;
                                self.changed();
                                self.handwriting.open = false;
                            }
                            let insert = self.has_editor
                                && !self.deleting_note
                                && self.editor.content.len() + self.handwriting.result.len() + 25
                                    <= MAX_TEXT;
                            if ui
                                .add_enabled(insert, egui::Button::new("Append to current note"))
                                .on_hover_text(&self.editor.title)
                                .clicked()
                            {
                                self.editor.content.push_str("\n\n## Handwritten notes\n\n");
                                self.editor.content.push_str(&self.handwriting.result);
                                self.page = Page::Notes;
                                self.changed();
                                self.handwriting.open = false;
                            }
                        });
                    });
            });
        self.handwriting.open &= open;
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
