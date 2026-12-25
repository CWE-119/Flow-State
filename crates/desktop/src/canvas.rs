//! Native canvas tools. Expensive image decoding and stroke rasterization run off the UI thread.
use crate::{app::App, canvas_render};
use eframe::egui::{self, Color32, Pos2, Vec2};
use flowstate_application::Command;
use flowstate_domain::{
    Board, DrawingSummary,
    canvas::{CanvasObject, CanvasObjectKind, MAX_COORDINATE},
};
use std::{
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Tool {
    #[default]
    Select,
    Draw,
    Erase,
    Text,
    Pan,
}
enum Loaded {
    Raster(u64, Result<egui::ColorImage, String>),
    Image(u64, Result<egui::ColorImage, String>),
    PngExport(Result<(), String>),
    Import {
        replace: Option<String>,
        result: Result<(String, egui::ColorImage), String>,
    },
}
pub struct CanvasUi {
    tool: Tool,
    selected: HashSet<String>,
    moving_selection: bool,
    zoom: f32,
    pan: Vec2,
    raster_key: u64,
    ink_revision: u64,
    revision: u64,
    last_edit: Option<Instant>,
    pub opening: bool,
    initialized: bool,
    image_keys: HashMap<String, u64>,
    raster_pending: bool,
    raster: Option<egui::TextureHandle>,
    textures: HashMap<u64, Result<egui::TextureHandle, String>>,
    loading: HashSet<u64>,
    texture_bytes: usize,
    rx: mpsc::Receiver<Loaded>,
    tx: mpsc::Sender<Loaded>,
    importing: bool,
    exporting: bool,
}
impl Default for CanvasUi {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tool: Tool::Select,
            selected: HashSet::new(),
            moving_selection: false,
            zoom: 1.,
            pan: Vec2::ZERO,
            raster_key: 0,
            ink_revision: 0,
            revision: 0,
            last_edit: None,
            opening: false,
            initialized: false,
            image_keys: HashMap::new(),
            raster_pending: false,
            raster: None,
            textures: HashMap::new(),
            loading: HashSet::new(),
            texture_bytes: 0,
            rx,
            tx,
            importing: false,
            exporting: false,
        }
    }
}
fn key(value: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}
fn empty_board() -> Board {
    Board {
        format: "focusflow-board-v2".into(),
        ..Default::default()
    }
}
fn rotate(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.to_radians().sin_cos();
    egui::vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}
impl App {
    pub fn save_board(&mut self) {
        if self.board_inflight.is_some() || self.canvas_ui.opening {
            return;
        }
        if let Err(error) = flowstate_domain::validate_title(&self.drawing_title) {
            self.board_save_failed();
            self.fail(error.to_string());
            return;
        }
        let mut board = self.board.clone();
        board.format = "focusflow-board-v2".into();
        let command = Command::SaveDrawing {
            id: self.drawing_id,
            title: self.drawing_title.clone(),
            board,
        };
        if self.worker.commands.send(command).is_ok() {
            self.board_inflight = Some(self.canvas_ui.revision);
        } else {
            self.board_save_failed();
            self.fail("Workspace worker stopped. The board is still open.");
        }
    }
    pub fn board_saved(&mut self, summary: DrawingSummary) {
        self.drawing_id = summary.id;
        self.board_dirty = self.board_inflight.take() != Some(self.canvas_ui.revision);
        self.workspace
            .drawings
            .retain(|drawing| drawing.id != summary.id);
        self.workspace.drawings.insert(0, summary);
        self.info("Board saved");
    }
    pub fn board_save_failed(&mut self) {
        self.board_inflight = None;
        self.canvas_ui.last_edit = None;
    }
    pub fn board_opened(&mut self, summary: DrawingSummary, board: Board, legacy: bool) {
        let (id, title) = if legacy {
            (
                0,
                format!(
                    "{} (native copy)",
                    summary.title.chars().take(226).collect::<String>()
                ),
            )
        } else {
            (summary.id, summary.title)
        };
        self.install_board(board, id, title);
        if legacy {
            self.info("Opened a copy of the React drawing");
        }
    }
    fn board_changed(&mut self, ink: bool) {
        self.board_dirty = true;
        self.canvas_ui.revision = self.canvas_ui.revision.wrapping_add(1);
        self.canvas_ui.last_edit = Some(Instant::now());
        if ink {
            self.canvas_ui.ink_revision = self.canvas_ui.ink_revision.wrapping_add(1);
        }
    }
    pub fn autosave_board(&mut self, ctx: &egui::Context) {
        if self.board_dirty
            && self.board_inflight.is_none()
            && let Some(edit) = self.canvas_ui.last_edit
        {
            let remaining = Duration::from_secs(1).saturating_sub(edit.elapsed());
            if remaining.is_zero() {
                self.save_board();
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
    }
    fn push_board_history(&mut self) {
        // Bound undo memory as well as entry count when boards contain embedded images.
        let bytes = serde_json::to_vec(&self.board)
            .map(|v| v.len())
            .unwrap_or(1)
            .max(1);
        let capacity = (32 * 1024 * 1024 / bytes).clamp(1, 50);
        self.board_undo.push(self.board.clone());
        while self.board_undo.len() > capacity {
            self.board_undo.remove(0);
        }
        self.board_redo.clear();
    }
    fn install_board(&mut self, board: Board, id: i64, title: String) {
        self.board = board;
        self.drawing_id = id;
        self.drawing_title = title;
        self.board_dirty = false;
        self.board_undo.clear();
        self.board_redo.clear();
        self.current_stroke.points.clear();
        self.canvas_ui = CanvasUi {
            initialized: true,
            ..Default::default()
        };
    }
    fn append_board(&mut self, mut board: Board) -> bool {
        for object in &mut board.objects {
            object.id = uuid::Uuid::new_v4().to_string();
        }
        let mut candidate = self.board.clone();
        candidate.strokes.extend(board.strokes);
        candidate.objects.extend(board.objects);
        if let Err(e) = candidate.validate() {
            self.fail(e.to_string());
            return false;
        }
        self.push_board_history();
        self.board = candidate;
        self.board_changed(true);
        true
    }
    fn undo_board(&mut self) {
        if let Some(previous) = self.board_undo.pop() {
            self.board_redo.push(self.board.clone());
            self.board = previous;
            self.canvas_ui.image_keys.clear();
            self.board_changed(true);
            self.canvas_ui.selected.clear();
        }
    }
    fn redo_board(&mut self) {
        if let Some(next) = self.board_redo.pop() {
            self.board_undo.push(self.board.clone());
            self.board = next;
            self.canvas_ui.image_keys.clear();
            self.board_changed(true);
            self.canvas_ui.selected.clear();
        }
    }
    fn add_canvas_object(&mut self, object: CanvasObject) {
        let mut candidate = self.board.clone();
        candidate.objects.push(object.clone());
        if let Err(e) = candidate.validate() {
            self.fail(e.to_string());
            return;
        }
        self.push_board_history();
        self.board = candidate;
        self.board_changed(false);
        self.canvas_ui.selected = HashSet::from([object.id]);
    }
    fn poll_canvas(&mut self, ctx: &egui::Context) {
        while let Ok(result) = self.canvas_ui.rx.try_recv() {
            match result {
                Loaded::Raster(hash, result) => {
                    self.canvas_ui.raster_pending = false;
                    match result {
                        Ok(image) => {
                            self.canvas_ui.raster = Some(ctx.load_texture(
                                "canvas-ink",
                                image,
                                egui::TextureOptions::LINEAR,
                            ));
                            self.canvas_ui.raster_key = hash;
                        }
                        Err(e) => {
                            self.canvas_ui.raster_key = hash;
                            self.fail(e);
                        }
                    }
                }
                Loaded::Image(hash, result) => {
                    self.canvas_ui.loading.remove(&hash);
                    let texture = result.and_then(|image| {
                        let bytes = image.pixels.len() * 4;
                        if self.canvas_ui.texture_bytes + bytes > 64 * 1024 * 1024 {
                            return Err(
                                "Canvas image cache exceeds 64 MiB; open a smaller board".into()
                            );
                        }
                        self.canvas_ui.texture_bytes += bytes;
                        Ok(ctx.load_texture(
                            format!("canvas-image-{hash}"),
                            image,
                            egui::TextureOptions::LINEAR,
                        ))
                    });
                    self.canvas_ui.textures.insert(hash, texture);
                }
                Loaded::PngExport(result) => {
                    self.canvas_ui.exporting = false;
                    match result {
                        Ok(()) => self.info("Canvas PNG exported"),
                        Err(error) => self.fail(error),
                    }
                }
                Loaded::Import { replace, result } => {
                    self.canvas_ui.importing = false;
                    match result {
                        Ok((source, image)) => {
                            if let Some(id) = replace {
                                self.replace_canvas_image(&id, source);
                                continue;
                            }
                            let size = egui::vec2(image.size[0] as f32, image.size[1] as f32);
                            let scale = (800. / size.x.max(size.y)).min(1.);
                            self.add_canvas_object(CanvasObject {
                                id: uuid::Uuid::new_v4().to_string(),
                                position: [50., 50.],
                                rotation: 0.,
                                kind: CanvasObjectKind::Image {
                                    source,
                                    size: [size.x * scale, size.y * scale],
                                },
                            });
                        }
                        Err(e) => self.fail(e),
                    }
                }
            }
        }
    }
    fn choose_canvas_image(&mut self, ctx: &egui::Context, replace: Option<String>) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Image", &["png", "jpg", "jpeg"])
            .pick_file()
        {
            self.import_canvas_image(ctx, path, replace);
        }
    }
    fn import_canvas_image(
        &mut self,
        ctx: &egui::Context,
        path: std::path::PathBuf,
        replace: Option<String>,
    ) {
        if self.canvas_ui.importing {
            return;
        }
        self.canvas_ui.importing = true;
        let tx = self.canvas_ui.tx.clone();
        let wake = ctx.clone();
        thread::spawn(move || {
            let result = canvas_render::import_image(&path).map_err(|error| error.to_string());
            let _ = tx.send(Loaded::Import { replace, result });
            wake.request_repaint();
        });
    }
    fn replace_canvas_image(&mut self, id: &str, source: String) {
        let mut candidate = self.board.clone();
        let Some(CanvasObjectKind::Image {
            source: current, ..
        }) = candidate
            .objects
            .iter_mut()
            .find(|object| object.id == id)
            .map(|object| &mut object.kind)
        else {
            return;
        };
        *current = source;
        if let Err(error) = candidate.validate() {
            self.fail(error.to_string());
            return;
        }
        self.push_board_history();
        self.board = candidate;
        self.canvas_ui.image_keys.remove(id);
        self.board_changed(false);
    }
    fn request_board(&mut self, id: i64) {
        if self.worker.commands.send(Command::OpenDrawing(id)).is_ok() {
            self.canvas_ui.opening = true;
        } else {
            self.fail("Workspace worker stopped");
        }
    }
    pub fn canvas(&mut self, ui: &mut egui::Ui) {
        self.poll_canvas(ui.ctx());
        if self.ready && !self.canvas_ui.initialized {
            self.canvas_ui.initialized = true;
            if !self.board_dirty
                && let Some(drawing) = self.workspace.drawings.first()
            {
                self.request_board(drawing.id);
            }
        }
        if self.canvas_ui.opening {
            ui.spinner();
            ui.label("Opening board…");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(crate::widgets::field(&mut self.drawing_title))
                .changed()
            {
                self.board_changed(false);
            }
            let saving = self.board_inflight.is_some();
            if ui
                .add_enabled(
                    !saving,
                    egui::Button::new(if saving { "Saving…" } else { "Save board" }),
                )
                .clicked()
            {
                self.save_board();
            }
            let can_switch = !self.board_dirty && !saving && !self.canvas_ui.importing;
            if ui
                .add_enabled(can_switch, egui::Button::new("New"))
                .on_hover_text("Save the current board first")
                .clicked()
            {
                self.install_board(empty_board(), 0, "Untitled board".into());
            }
            let mut open_id = None;
            ui.add_enabled_ui(can_switch, |ui| {
                egui::ComboBox::from_id_salt("saved_boards")
                    .selected_text("Open board")
                    .show_ui(ui, |ui| {
                        for drawing in &self.workspace.drawings {
                            if ui
                                .selectable_label(drawing.id == self.drawing_id, &drawing.title)
                                .clicked()
                            {
                                open_id = Some(drawing.id);
                            }
                        }
                    });
            });
            if let Some(id) = open_id {
                self.request_board(id);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (tool, label) in [
                (Tool::Select, "Select V"),
                (Tool::Draw, "Draw D"),
                (Tool::Erase, "Erase E"),
                (Tool::Text, "Text T"),
                (Tool::Pan, "Pan"),
            ] {
                ui.selectable_value(&mut self.canvas_ui.tool, tool, label);
            }
            ui.color_edit_button_srgb(&mut self.current_stroke.color);
            crate::widgets::slider(
                ui,
                egui::Slider::new(&mut self.current_stroke.width, 1.0..=20.0).text("Width"),
            );
            if ui
                .add_enabled(!self.board_undo.is_empty(), egui::Button::new("Undo"))
                .clicked()
            {
                self.undo_board();
            }
            if ui
                .add_enabled(!self.board_redo.is_empty(), egui::Button::new("Redo"))
                .clicked()
            {
                self.redo_board();
            }
            if ui
                .add_enabled(!self.canvas_ui.importing, egui::Button::new("Add image"))
                .clicked()
            {
                self.choose_canvas_image(ui.ctx(), None);
            }
            if ui
                .add_enabled(
                    self.board.strokes.iter().any(|stroke| !stroke.erase),
                    egui::Button::new("Transcribe ink"),
                )
                .clicked()
            {
                self.capture_canvas_ink(ui.ctx());
            }
            if ui.button("Copy board").clicked() {
                ui.ctx()
                    .copy_text(serde_json::to_string(&self.board).unwrap_or_default());
            }
            ui.menu_button("Export", |ui| {
                if ui
                    .add_enabled(!self.canvas_ui.exporting, egui::Button::new("PNG"))
                    .clicked()
                {
                    ui.close();
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PNG image", &["png"])
                        .set_file_name("canvas.png")
                        .save_file()
                    {
                        self.canvas_ui.exporting = true;
                        let board = self.board.clone();
                        let tx = self.canvas_ui.tx.clone();
                        let ctx = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let result = crate::graphics::board_png(&board)
                                .and_then(|bytes| flowstate_storage::write_new_file(&path, &bytes))
                                .map_err(|error| error.to_string());
                            let _ = tx.send(Loaded::PngExport(result));
                            ctx.request_repaint();
                        });
                    }
                }
                for (label, name, vector) in [
                    ("SVG", "canvas.svg", true),
                    ("Board JSON", "canvas.flowstate.json", false),
                ] {
                    if ui.button(label).clicked() {
                        ui.close();
                        if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() {
                            let result = if vector {
                                self.board.svg().map(String::into_bytes)
                            } else {
                                serde_json::to_vec(&self.board).map_err(anyhow::Error::from)
                            };
                            match result
                                .and_then(|data| flowstate_storage::write_new_file(&path, &data))
                            {
                                Ok(()) => self.info("Canvas exported"),
                                Err(e) => self.fail(e.to_string()),
                            }
                        }
                    }
                }
            });
            if ui
                .add_enabled(
                    !self.board.strokes.is_empty() || !self.board.objects.is_empty(),
                    egui::Button::new("Clear"),
                )
                .on_hover_text("Clear board. Undo restores it.")
                .clicked()
            {
                self.push_board_history();
                self.board.strokes.clear();
                self.board.objects.clear();
                self.canvas_ui.selected.clear();
                self.board_changed(true);
            }
            crate::widgets::slider(
                ui,
                egui::Slider::new(&mut self.canvas_ui.zoom, 0.25..=4.).text("Zoom"),
            );
            if crate::widgets::small_button(ui, "Reset view").clicked() {
                self.canvas_ui.zoom = 1.;
                self.canvas_ui.pan = Vec2::ZERO;
            }
        });
        ui.collapsing("Paste board JSON", |ui| {
            ui.add(egui::TextEdit::multiline(&mut self.board_import).desired_rows(2));
            if ui.button("Append copied objects").clicked() {
                match Board::parse(&self.board_import) {
                    Ok(board) => {
                        if self.append_board(board) {
                            self.board_import.clear();
                        }
                    }
                    Err(e) => self.fail(e.to_string()),
                }
            }
        });
        ui.small("Scroll to zoom · Middle-drag to pan · Shift-click to select several objects");
        if !self.canvas_ui.selected.is_empty() {
            self.canvas_inspector_pane(ui);
        }
        if !ui.ctx().wants_keyboard_input() {
            self.canvas_shortcuts(ui);
        }
        if let Some(path) = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone())
        }) {
            self.import_canvas_image(ui.ctx(), path, None);
        }
        let (response, painter) = ui.allocate_painter(
            ui.available_size().max(egui::vec2(200., 150.)),
            egui::Sense::click_and_drag(),
        );
        let rect = response.rect;
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.
                && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
            {
                let local = pointer - rect.min;
                let old = self.canvas_ui.zoom;
                self.canvas_ui.zoom = (old * (scroll * 0.002).exp()).clamp(0.25, 4.);
                self.canvas_ui.pan =
                    local - (local - self.canvas_ui.pan) * (self.canvas_ui.zoom / old);
            }
        }
        let panning = response.dragged_by(egui::PointerButton::Middle)
            || (self.canvas_ui.tool == Tool::Pan && response.dragged());
        if panning {
            self.canvas_ui.pan += ui.input(|i| i.pointer.delta());
        }
        self.canvas_ui.pan = self
            .canvas_ui
            .pan
            .clamp(Vec2::splat(-400_000.), Vec2::splat(400_000.));
        painter.rect_filled(rect, 0., ui.visuals().faint_bg_color);
        let zoom = self.canvas_ui.zoom;
        let pan = self.canvas_ui.pan;
        let origin = rect.min + pan;
        let spacing = (24. * zoom).max(12.);
        for x in (0..(rect.width() / spacing) as usize + 1)
            .map(|i| rect.left() + pan.x.rem_euclid(spacing) + i as f32 * spacing)
        {
            for y in (0..(rect.height() / spacing) as usize + 1)
                .map(|i| rect.top() + pan.y.rem_euclid(spacing) + i as f32 * spacing)
            {
                painter.circle_filled(
                    egui::pos2(x, y),
                    0.7,
                    ui.visuals().widgets.noninteractive.bg_stroke.color,
                );
            }
        }
        let width = rect.width().ceil().clamp(1., 4096.) as u32;
        let height = rect.height().ceil().clamp(1., 4096.) as u32;
        let hash = key((
            width,
            height,
            zoom.to_bits(),
            pan.x.to_bits(),
            pan.y.to_bits(),
            self.canvas_ui.ink_revision,
        ));
        if hash != self.canvas_ui.raster_key
            && !self.canvas_ui.raster_pending
            && !self.board.strokes.is_empty()
        {
            self.canvas_ui.raster_pending = true;
            let strokes = self.board.strokes.clone();
            let tx = self.canvas_ui.tx.clone();
            let wake = ui.ctx().clone();
            thread::spawn(move || {
                let result =
                    canvas_render::raster_strokes(&strokes, width, height, zoom, [pan.x, pan.y])
                        .map_err(|e| e.to_string());
                let _ = tx.send(Loaded::Raster(hash, result));
                wake.request_repaint();
            });
        }
        if !self.board.strokes.is_empty()
            && let Some(texture) = &self.canvas_ui.raster
        {
            painter.image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let pick_at = if response.drag_started_by(egui::PointerButton::Primary) {
            ui.input(|i| i.pointer.press_origin())
        } else {
            response.interact_pointer_pos()
        };
        let mut hit = None;
        for object in &self.board.objects {
            let pos = origin + egui::vec2(object.position[0], object.position[1]) * zoom;
            let size = match &object.kind {
                CanvasObjectKind::Text { text, size, color } => {
                    let galley = painter.layout_no_wrap(
                        text.clone(),
                        egui::FontId::proportional(*size * zoom),
                        Color32::from_rgb(color[0], color[1], color[2]),
                    );
                    let size = galley.size();
                    painter.add(
                        egui::epaint::TextShape::new(pos, galley, Color32::WHITE)
                            .with_angle(object.rotation.to_radians()),
                    );
                    size
                }
                CanvasObjectKind::Image { source, size } => {
                    let hash = *self
                        .canvas_ui
                        .image_keys
                        .entry(object.id.clone())
                        .or_insert_with(|| key(source));
                    let size = egui::vec2(size[0], size[1]) * zoom;
                    if !self.canvas_ui.textures.contains_key(&hash)
                        && !self.canvas_ui.loading.contains(&hash)
                        && self.canvas_ui.loading.len() < 2
                    {
                        self.canvas_ui.loading.insert(hash);
                        let tx = self.canvas_ui.tx.clone();
                        let source = source.clone();
                        let wake = ui.ctx().clone();
                        thread::spawn(move || {
                            let _ = tx.send(Loaded::Image(
                                hash,
                                canvas_render::decode_image(&source).map_err(|e| e.to_string()),
                            ));
                            wake.request_repaint();
                        });
                    }
                    match self.canvas_ui.textures.get(&hash) {
                        Some(Ok(texture)) => {
                            let mut mesh = egui::Mesh::with_texture(texture.id());
                            for (v, uv) in [
                                (Vec2::ZERO, Pos2::ZERO),
                                (egui::vec2(size.x, 0.), egui::pos2(1., 0.)),
                                (size, egui::pos2(1., 1.)),
                                (egui::vec2(0., size.y), egui::pos2(0., 1.)),
                            ] {
                                mesh.vertices.push(egui::epaint::Vertex {
                                    pos: pos + rotate(v, object.rotation),
                                    uv,
                                    color: Color32::WHITE,
                                });
                            }
                            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
                            painter.add(egui::Shape::mesh(mesh));
                        }
                        other => {
                            painter.rect_stroke(
                                egui::Rect::from_min_size(pos, size),
                                0.,
                                egui::Stroke::new(1.0_f32, Color32::GRAY),
                                egui::StrokeKind::Inside,
                            );
                            painter.text(
                                pos,
                                egui::Align2::LEFT_TOP,
                                match other {
                                    Some(Err(_)) => "Image unavailable — select for details",
                                    _ => "Loading image…",
                                },
                                egui::FontId::proportional(12.),
                                ui.visuals().text_color(),
                            );
                        }
                    }
                    size
                }
            };
            if self.canvas_ui.selected.contains(&object.id) {
                let corners = [
                    Vec2::ZERO,
                    egui::vec2(size.x, 0.),
                    size,
                    egui::vec2(0., size.y),
                    Vec2::ZERO,
                ];
                painter.add(egui::Shape::line(
                    corners.map(|v| pos + rotate(v, object.rotation)).to_vec(),
                    egui::Stroke::new(1.5f32, ui.visuals().hyperlink_color),
                ));
            }
            if let Some(pointer) = pick_at {
                let local = rotate(pointer - pos, -object.rotation);
                if local.x >= 0. && local.y >= 0. && local.x <= size.x && local.y <= size.y {
                    hit = Some(object.id.clone());
                }
            }
        }
        if !panning {
            if self.canvas_ui.tool == Tool::Select {
                let shift = ui.input(|i| i.modifiers.shift);
                if response.clicked() {
                    if let Some(id) = hit {
                        if !shift {
                            self.canvas_ui.selected.clear();
                        }
                        if !shift || !self.canvas_ui.selected.remove(&id) {
                            self.canvas_ui.selected.insert(id);
                        }
                    } else if !shift {
                        self.canvas_ui.selected.clear();
                    }
                    ui.ctx().request_repaint();
                } else if response.drag_started_by(egui::PointerButton::Primary) {
                    self.canvas_ui.moving_selection = hit.is_some();
                    if let Some(id) = hit {
                        if !shift && !self.canvas_ui.selected.contains(&id) {
                            self.canvas_ui.selected.clear();
                        }
                        self.canvas_ui.selected.insert(id);
                        self.push_board_history();
                    }
                }
                if response.dragged_by(egui::PointerButton::Primary)
                    && self.canvas_ui.moving_selection
                    && !self.canvas_ui.selected.is_empty()
                {
                    let delta = ui.input(|i| i.pointer.delta()) / zoom;
                    self.move_canvas_selection(delta);
                }
                if response.drag_stopped() {
                    self.canvas_ui.moving_selection = false;
                }
            } else if self.canvas_ui.tool == Tool::Text
                && response.clicked()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let p = (pointer - origin) / zoom;
                self.add_canvas_object(CanvasObject {
                    id: uuid::Uuid::new_v4().to_string(),
                    position: [p.x, p.y],
                    rotation: 0.,
                    kind: CanvasObjectKind::Text {
                        text: "New text".into(),
                        size: 20.,
                        color: self.current_stroke.color,
                    },
                });
                self.canvas_ui.tool = Tool::Select;
            } else if matches!(self.canvas_ui.tool, Tool::Draw | Tool::Erase) {
                if response.drag_started_by(egui::PointerButton::Primary) {
                    self.current_stroke.points.clear();
                    self.current_stroke.erase = self.canvas_ui.tool == Tool::Erase;
                    if let Some(pointer) = ui.input(|i| i.pointer.press_origin()) {
                        let p = (pointer - origin) / zoom;
                        self.current_stroke.points.push([p.x, p.y]);
                    }
                }
                if response.clicked() {
                    self.current_stroke.points.clear();
                    self.current_stroke.erase = self.canvas_ui.tool == Tool::Erase;
                }
                if (response.dragged_by(egui::PointerButton::Primary)
                    || response.clicked()
                    || response.drag_stopped_by(egui::PointerButton::Primary))
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    let p = (pointer - origin) / zoom;
                    if self.current_stroke.points.len() < 50_000 {
                        self.current_stroke.points.push([p.x, p.y]);
                    }
                }
                if (response.clicked() || response.drag_stopped_by(egui::PointerButton::Primary))
                    && !self.current_stroke.points.is_empty()
                {
                    let mut candidate = self.board.clone();
                    candidate.strokes.push(self.current_stroke.clone());
                    if let Err(e) = candidate.validate() {
                        self.fail(e.to_string());
                    } else {
                        self.push_board_history();
                        self.board = candidate;
                        self.board_changed(true);
                    }
                    self.current_stroke.points.clear();
                }
            }
        }
        if self.current_stroke.points.len() > 1 {
            painter.add(egui::Shape::line(
                self.current_stroke
                    .points
                    .iter()
                    .map(|p| origin + egui::vec2(p[0], p[1]) * zoom)
                    .collect(),
                egui::Stroke::new(
                    self.current_stroke.width * zoom,
                    if self.current_stroke.erase {
                        Color32::GRAY
                    } else {
                        Color32::from_rgb(
                            self.current_stroke.color[0],
                            self.current_stroke.color[1],
                            self.current_stroke.color[2],
                        )
                    },
                ),
            ));
        }
    }
    fn move_canvas_selection(&mut self, mut delta: Vec2) {
        let selected = &self.canvas_ui.selected;
        for object in self
            .board
            .objects
            .iter()
            .filter(|o| selected.contains(&o.id))
        {
            delta.x = delta.x.clamp(
                -MAX_COORDINATE - object.position[0],
                MAX_COORDINATE - object.position[0],
            );
            delta.y = delta.y.clamp(
                -MAX_COORDINATE - object.position[1],
                MAX_COORDINATE - object.position[1],
            );
        }
        if delta != Vec2::ZERO {
            for object in self
                .board
                .objects
                .iter_mut()
                .filter(|o| selected.contains(&o.id))
            {
                object.position[0] += delta.x;
                object.position[1] += delta.y;
            }
            self.board_changed(false);
        }
    }

    fn copy_canvas_selection(&self, ctx: &egui::Context) {
        let objects: Vec<_> = self
            .board
            .objects
            .iter()
            .filter(|o| self.canvas_ui.selected.contains(&o.id))
            .cloned()
            .collect();
        if !objects.is_empty()
            && let Ok(json) = serde_json::to_string(&Board {
                objects,
                ..empty_board()
            })
        {
            ctx.copy_text(json);
        }
    }

    fn delete_canvas_selection(&mut self) {
        if !self.canvas_ui.selected.is_empty() {
            self.push_board_history();
            self.board
                .objects
                .retain(|o| !self.canvas_ui.selected.contains(&o.id));
            self.canvas_ui.selected.clear();
            self.board_changed(false);
        }
    }

    fn transform_canvas_selection(&mut self, angle: f32, scale: f32) {
        let mut board = self.board.clone();
        let mut group: Vec<_> = board
            .objects
            .iter_mut()
            .filter(|o| self.canvas_ui.selected.contains(&o.id))
            .collect();
        let sum = group
            .iter()
            .map(|o| Vec2::from(o.position))
            .fold(Vec2::ZERO, std::ops::Add::add);
        let center = sum / group.len() as f32;
        for object in &mut group {
            let position = center + rotate(Vec2::from(object.position) - center, angle) * scale;
            object.position = [position.x, position.y];
            object.rotation = (object.rotation + angle) % 360.;
            match &mut object.kind {
                CanvasObjectKind::Text { size, .. } => *size *= scale,
                CanvasObjectKind::Image { size, .. } => {
                    size[0] *= scale;
                    size[1] *= scale;
                }
            }
        }
        if let Err(error) = board.validate() {
            self.fail(error.to_string());
        } else {
            self.push_board_history();
            self.board = board;
            self.board_changed(false);
        }
    }

    /// The selection's settings: a column beside the board, or a strip under it when narrow.
    /// The board keeps its place, because it is anchored to its top left corner.
    fn canvas_inspector_pane(&mut self, ui: &mut egui::Ui) {
        let fill = crate::theme::surface(ui.visuals().panel_fill, ui.visuals().text_color(), 0.028);
        let frame = egui::Frame::new().inner_margin(12).fill(fill);
        let contents = |app: &mut Self, ui: &mut egui::Ui| {
            ui.horizontal(|ui| {
                ui.strong("Selection");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::icon_button(ui, crate::widgets::Icon::Close, "Deselect")
                        .clicked()
                    {
                        app.canvas_ui.selected.clear();
                    }
                });
            });
            egui::ScrollArea::vertical()
                .id_salt("canvas-inspector")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if !app.canvas_ui.selected.is_empty() {
                        app.canvas_inspector(ui);
                    }
                });
        };
        if ui.available_width() < 640. {
            egui::TopBottomPanel::bottom("canvas-selection-strip")
                .exact_height((ui.available_height() * 0.45).clamp(120., 260.))
                .frame(frame)
                .show_inside(ui, |ui| contents(self, ui));
        } else {
            egui::SidePanel::right("canvas-selection")
                .resizable(false)
                .exact_width(300.)
                .frame(frame)
                .show_inside(ui, |ui| contents(self, ui));
        }
    }

    fn canvas_inspector(&mut self, ui: &mut egui::Ui) {
        if self.canvas_ui.selected.len() > 1 {
            ui.label(format!(
                "{} objects selected",
                self.canvas_ui.selected.len()
            ));
            ui.horizontal_wrapped(|ui| {
                for (label, angle, scale) in [
                    ("Rotate left", -15., 1.),
                    ("Rotate right", 15., 1.),
                    ("Shrink", 0., 0.9),
                    ("Enlarge", 0., 1.1),
                ] {
                    if crate::widgets::small_button(ui, label).clicked() {
                        self.transform_canvas_selection(angle, scale);
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Copy selection").clicked() {
                    self.copy_canvas_selection(ui.ctx());
                }
                if ui.button("Delete selected").clicked() {
                    self.delete_canvas_selection();
                }
            });
            return;
        }
        let Some(index) = self
            .board
            .objects
            .iter()
            .position(|o| self.canvas_ui.selected.contains(&o.id))
        else {
            return;
        };
        let mut object = self.board.objects[index].clone();
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut object.position[0])
                        .range(-90_000.0..=90_000.0)
                        .prefix("X "),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut object.position[1])
                        .range(-90_000.0..=90_000.0)
                        .prefix("Y "),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut object.rotation)
                        .range(-360.0..=360.0)
                        .suffix("°"),
                )
                .changed();
            match &mut object.kind {
                CanvasObjectKind::Text { text, size, color } => {
                    changed |= ui
                        .add(
                            egui::TextEdit::multiline(text)
                                .desired_rows(2)
                                .desired_width(260.),
                        )
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(size).range(8.0..=200.).suffix(" pt"))
                        .changed();
                    changed |= ui.color_edit_button_srgb(color).changed();
                }
                CanvasObjectKind::Image { size, .. } => {
                    if ui
                        .add_enabled(
                            !self.canvas_ui.importing,
                            egui::Button::new("Replace image"),
                        )
                        .clicked()
                    {
                        self.choose_canvas_image(ui.ctx(), Some(object.id.clone()));
                    }
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut size[0])
                                .range(5.0..=10_000.)
                                .prefix("W "),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut size[1])
                                .range(5.0..=10_000.)
                                .prefix("H "),
                        )
                        .changed();
                    if let Some(Err(error)) = self
                        .canvas_ui
                        .image_keys
                        .get(&object.id)
                        .and_then(|id| self.canvas_ui.textures.get(id))
                    {
                        ui.label(error);
                    }
                }
            }
            if ui.button("Copy object").clicked() {
                self.copy_canvas_selection(ui.ctx());
            }
            if ui.button("Delete selected").clicked() {
                self.delete_canvas_selection();
            }
        });
        if changed && !self.canvas_ui.selected.is_empty() {
            let mut candidate = self.board.clone();
            candidate.objects[index] = object;
            if let Err(e) = candidate.validate() {
                self.fail(e.to_string());
            } else {
                self.push_board_history();
                self.board = candidate;
                self.board_changed(false);
            }
        }
    }
    fn canvas_shortcuts(&mut self, ui: &egui::Ui) {
        if ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
                || i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::Z,
                )
        }) {
            self.redo_board();
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
            self.undo_board();
        }
        for (key, tool) in [
            (egui::Key::V, Tool::Select),
            (egui::Key::D, Tool::Draw),
            (egui::Key::E, Tool::Erase),
            (egui::Key::T, Tool::Text),
        ] {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                self.canvas_ui.tool = tool;
            }
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)) {
            self.delete_canvas_selection();
        }
        if ui.input(|i| i.events.contains(&egui::Event::Copy)) {
            self.copy_canvas_selection(ui.ctx());
        }
        let pastes: Vec<_> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|event| {
                    if let egui::Event::Paste(text) = event {
                        Some(text.clone())
                    } else {
                        None
                    }
                })
                .collect()
        });
        for text in pastes {
            match Board::parse(&text) {
                Ok(board) => {
                    self.append_board(board);
                }
                Err(_) => {
                    self.info("Use Paste board JSON for canvas data, or the text tool for labels")
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Page;
    use eframe::App as _;
    use std::time::Duration;

    #[test]
    fn canvas_paste_edit_autosave_and_reopen_use_desktop_event_loop() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("canvas.db");
        let ctx = egui::Context::default();
        let mut app = App::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            path.clone(),
        );
        let mut frame = eframe::Frame::_new_kittest();
        let draw = |app: &mut App, frame: &mut eframe::Frame, events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(1360., 900.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.update(ctx, frame),
            );
        };
        let started = Instant::now();
        while !app.ready {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "Workspace readiness timed out"
            );
            draw(&mut app, &mut frame, vec![]);
            thread::sleep(Duration::from_millis(5));
        }
        draw(
            &mut app,
            &mut frame,
            vec![egui::Event::Key {
                key: egui::Key::B,
                physical_key: Some(egui::Key::B),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            }],
        );
        assert!(app.page == Page::Canvas);
        let legacy = r##"[{"id":"label","type":"text","text":"Ohm's law","fontSize":22,"fill":"#222222","x":80,"y":90}]"##;
        draw(
            &mut app,
            &mut frame,
            vec![egui::Event::Paste(legacy.into())],
        );
        assert_eq!(app.board.objects.len(), 1);
        assert!(app.board_dirty);
        // Trigger the same autosave deadline without waiting a full second in the test.
        app.canvas_ui.last_edit = Some(Instant::now() - Duration::from_secs(2));
        draw(&mut app, &mut frame, vec![]);
        while app.board_inflight.is_some() {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "Board save timed out"
            );
            draw(&mut app, &mut frame, vec![]);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.board_dirty);
        assert_ne!(app.drawing_id, 0);
        let id = app.drawing_id;
        let saved = flowstate_storage::Store::open(&path)
            .unwrap()
            .drawing(id)
            .unwrap();
        assert_eq!(
            Board::parse(&saved.data).unwrap().objects,
            app.board.objects
        );
        app.install_board(empty_board(), 0, "Untitled board".into());
        app.send(Command::OpenDrawing(id));
        while app.drawing_id != id {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "Board reopen timed out"
            );
            draw(&mut app, &mut frame, vec![]);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.board.objects.len(), 1);
        assert!(!app.board_dirty);
    }
}
