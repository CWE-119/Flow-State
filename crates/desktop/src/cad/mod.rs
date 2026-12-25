//! Engineering CAD in Markdown: ` ```openscad ` blocks become solids you can turn, measure,
//! re-dimension with sliders and export, without leaving the note.

pub mod project;
pub mod scad;
pub mod solid;
pub mod view;

use eframe::egui::{self, Color32, RichText};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A document link that writes new values into the note: the block's old text, a NUL,
/// then its new text.
pub const APPLY_LINK: &str = "flowstate-cad-apply:";

pub fn is_cad(language: &str) -> bool {
    matches!(language.to_ascii_lowercase().as_str(), "openscad" | "scad")
}

pub struct Material {
    pub name: &'static str,
    /// g/cm³
    pub density: f64,
}

pub const MATERIALS: &[Material] = &[
    Material {
        name: "PLA",
        density: 1.24,
    },
    Material {
        name: "PETG",
        density: 1.27,
    },
    Material {
        name: "ABS",
        density: 1.04,
    },
    Material {
        name: "ASA",
        density: 1.07,
    },
    Material {
        name: "Nylon PA12",
        density: 1.01,
    },
    Material {
        name: "Polycarbonate",
        density: 1.20,
    },
    Material {
        name: "Acrylic (PMMA)",
        density: 1.18,
    },
    Material {
        name: "SLA resin",
        density: 1.18,
    },
    Material {
        name: "Aluminium 6061",
        density: 2.70,
    },
    Material {
        name: "Aluminium 7075",
        density: 2.81,
    },
    Material {
        name: "Mild steel",
        density: 7.85,
    },
    Material {
        name: "Stainless steel 304",
        density: 8.00,
    },
    Material {
        name: "Tool steel",
        density: 7.80,
    },
    Material {
        name: "Cast iron",
        density: 7.20,
    },
    Material {
        name: "Brass",
        density: 8.50,
    },
    Material {
        name: "Copper",
        density: 8.96,
    },
    Material {
        name: "Titanium Ti-6Al-4V",
        density: 4.43,
    },
    Material {
        name: "Plywood",
        density: 0.60,
    },
    Material {
        name: "Oak",
        density: 0.75,
    },
    Material {
        name: "Concrete",
        density: 2.40,
    },
];

/// The material named in a `// material: …` comment.
pub fn named_material(source: &str) -> Option<usize> {
    let line = source.lines().find_map(|line| {
        let comment = line.split_once("//")?.1.trim();
        let lower = comment.to_ascii_lowercase();
        lower
            .strip_prefix("material:")
            .map(|rest| rest.trim().to_string())
    })?;
    let wanted = line.replace("aluminum", "aluminium");
    if wanted.is_empty() {
        return None;
    }
    let names: Vec<String> = MATERIALS
        .iter()
        .map(|m| m.name.to_ascii_lowercase())
        .collect();
    names
        .iter()
        .position(|name| *name == wanted)
        .or_else(|| names.iter().position(|name| name.starts_with(&wanted)))
        .or_else(|| {
            names
                .iter()
                .position(|name| wanted.starts_with(name.as_str()))
        })
        .or_else(|| names.iter().position(|name| name.contains(&wanted)))
        .or_else(|| {
            let first = wanted.split_whitespace().next()?;
            names.iter().position(|name| name.contains(first))
        })
}

/// The code with its `// material:` line set to `name` (added at the top if missing).
fn with_material(source: &str, name: &str) -> String {
    let mut found = false;
    let mut out: Vec<String> = source
        .split_inclusive('\n')
        .map(|line| {
            let is_material = line
                .split_once("//")
                .is_some_and(|(_, c)| c.trim().to_ascii_lowercase().starts_with("material:"));
            if is_material && !found {
                found = true;
                let (code, _) = line.split_once("//").unwrap_or((line, ""));
                let ending = if line.ends_with('\n') { "\n" } else { "" };
                format!("{code}// material: {name}{ending}")
            } else {
                line.to_string()
            }
        })
        .collect();
    if !found {
        out.insert(0, format!("// material: {name}\n"));
    }
    out.concat()
}

fn hash(value: impl Hash) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// A finished model.
struct Built {
    prepared: view::Prepared,
    mesh: solid::Mesh,
    /// mm³
    volume: f64,
    bounds: solid::Aabb,
    notes: Vec<String>,
    echoes: Vec<String>,
    density: Option<f64>,
    /// The preview grid's cell size; `None` for an exact OpenSCAD mesh.
    cell: Option<f64>,
    elapsed: Duration,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Engine {
    Preview,
    OpenScad,
}

struct Running {
    key: u64,
    cancel: Arc<AtomicBool>,
    engine: Engine,
    started: Instant,
}

struct State {
    /// Hash of the block's code.
    source: u64,
    code_material: Option<usize>,
    parameters: Vec<scad::Parameter>,
    values: Vec<f64>,
    program_key: u64,
    program: String,
    /// A material picked here, overriding the code's.
    material: Option<usize>,
    view: view::View,
    engine: Engine,
    /// The build the panel wants, and the last one that finished (or failed).
    wanted: u64,
    finished: u64,
    running: Option<Running>,
    built: Option<Arc<Built>>,
    error: Option<String>,
    image: Option<(u64, egui::TextureHandle, view::Projection)>,
    raster: view::Buffers,
    interacting_until: Option<Instant>,
    sheets: Option<(u64, Vec<Sheet>)>,
    sheets_running: Option<u64>,
    sheets_ready: Option<(u64, Vec<RenderedSheet>)>,
    sliding: bool,
    /// A short message, such as where a file was saved.
    status: Option<(String, Instant)>,
}

/// One drawing view: its picture, how it was projected, and which view it is.
type Sheet = (egui::TextureHandle, view::Projection, view::View);
type RenderedSheet = (egui::ColorImage, view::Projection, view::View);

impl State {
    fn new() -> State {
        State {
            source: 0,
            code_material: None,
            parameters: Vec::new(),
            values: Vec::new(),
            program_key: 0,
            program: String::new(),
            material: None,
            view: view::View::HOME,
            engine: Engine::Preview,
            wanted: 0,
            finished: 0,
            running: None,
            built: None,
            error: None,
            image: None,
            raster: view::Buffers::default(),
            interacting_until: None,
            sheets: None,
            sheets_running: None,
            sheets_ready: None,
            sliding: false,
            status: None,
        }
    }
}

fn view_key(view: view::View) -> (u8, u32, u32, u32) {
    match view {
        view::View::Orbit { yaw, pitch, zoom } => {
            (0, yaw.to_bits(), pitch.to_bits(), zoom.to_bits())
        }
        view::View::Top => (1, 0, 0, 0),
        view::View::Front => (2, 0, 0, 0),
        view::View::Right => (3, 0, 0, 0),
    }
}

type Shared = Arc<Mutex<State>>;

/// Cells along the longest side of the preview grid.
const RESOLUTION: usize = 150;
const SLIDING_RESOLUTION: usize = 70;
const POINT_BUDGET: usize = 6_000_000;
const OPENSCAD_TIME: Duration = Duration::from_secs(180);

fn build_preview(program: &str, resolution: usize, cancel: &AtomicBool) -> anyhow::Result<Built> {
    let started = Instant::now();
    let model = scad::evaluate(program)?;
    let bounds = model
        .shape
        .bounds()
        .ok_or_else(|| anyhow::anyhow!("Nothing to draw: the code makes no 3D shapes"))?;
    let grid = solid::Grid::fit(&bounds, resolution, POINT_BUDGET)?;
    let mesh = solid::mesh(&model.shape, &grid, cancel)?;
    let prepared =
        view::Prepared::new_closed(&mesh).ok_or_else(|| anyhow::anyhow!("The model is empty"))?;
    Ok(Built {
        volume: mesh.volume().abs(),
        bounds: prepared.bounds,
        prepared,
        mesh,
        notes: model.notes,
        echoes: model.echoes,
        density: model.density,
        cell: Some(grid.cell),
        elapsed: started.elapsed(),
    })
}

fn build_exact(program: &str, cancel: &AtomicBool) -> anyhow::Result<Built> {
    let started = Instant::now();
    let directory = std::env::temp_dir().join(format!(
        "flowstate-cad-{}-{}",
        std::process::id(),
        hash((program, Instant::now()))
    ));
    std::fs::create_dir_all(&directory)?;
    let input = directory.join("model.scad");
    let output = directory.join("model.stl");
    std::fs::write(&input, program)?;
    let run = crate::cells::execute_for(
        "openscad",
        &["-o", &output.to_string_lossy(), &input.to_string_lossy()],
        "",
        cancel,
        256 * 1024,
        OPENSCAD_TIME,
    );
    let bytes = std::fs::read(&output);
    let _ = std::fs::remove_dir_all(&directory);
    let crate::cells::Run::Done { stderr, status, .. } = run else {
        anyhow::bail!("OpenSCAD didn't finish");
    };
    let echoes = stderr
        .lines()
        .filter_map(|line| line.strip_prefix("ECHO: "))
        .map(str::to_string)
        .take(200)
        .collect();
    let bytes = match (status, bytes) {
        (Some(0), Ok(bytes)) => bytes,
        _ => {
            let problem = stderr
                .lines()
                .rev()
                .find(|l| l.contains("ERROR") || l.contains("rror:") || l.contains("Stopped after"))
                .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
                .unwrap_or("OpenSCAD failed")
                .to_string();
            anyhow::bail!("{problem}");
        }
    };
    let mesh = solid::Mesh::from_stl(&bytes)?;
    let prepared = view::Prepared::new(&mesh).ok_or_else(|| anyhow::anyhow!("The STL is empty"))?;
    Ok(Built {
        volume: mesh.volume().abs(),
        bounds: prepared.bounds,
        prepared,
        mesh,
        notes: Vec::new(),
        echoes,
        density: None,
        cell: None,
        elapsed: started.elapsed(),
    })
}

fn start(
    ctx: &egui::Context,
    shared: &Shared,
    state: &mut State,
    program: String,
    resolution: usize,
) {
    if let Some(running) = state.running.take() {
        running.cancel.store(true, Ordering::Relaxed);
    }
    let key = state.wanted;
    let cancel = Arc::new(AtomicBool::new(false));
    let engine = state.engine;
    state.running = Some(Running {
        key,
        cancel: cancel.clone(),
        engine,
        started: Instant::now(),
    });
    let shared = shared.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let result = steady(|| match engine {
            Engine::Preview => build_preview(&program, resolution, &cancel),
            Engine::OpenScad => build_exact(&program, &cancel),
        });
        let Ok(mut state) = shared.lock() else {
            return;
        };
        // A newer build replaced this one.
        if state.running.as_ref().is_none_or(|r| r.key != key) {
            return;
        }
        state.running = None;
        state.finished = key;
        match result {
            Ok(built) => {
                state.built = Some(Arc::new(built));
                state.error = None;
                state.image = None;
                state.sheets_running = None;
                state.sheets_ready = None;
            }
            Err(error) => state.error = Some(error.to_string()),
        }
        ctx.request_repaint();
    });
}

/// Runs `build`, once more if it breaks down, and reports a second breakdown as an error. A
/// panic would otherwise end the thread and leave the block waiting for its model forever.
fn steady<T>(build: impl Fn() -> anyhow::Result<T>) -> anyhow::Result<T> {
    let attempt = || std::panic::catch_unwind(std::panic::AssertUnwindSafe(&build));
    attempt().or_else(|_| attempt()).unwrap_or_else(|_| {
        Err(anyhow::anyhow!(
            "Building this model broke down twice. A crash report is next to your workspace file. Change the code or the resolution to try again"
        ))
    })
}

fn mass_text(grams: f64) -> String {
    if grams >= 1000. {
        format!("{:.3} kg", grams / 1000.)
    } else if grams >= 10. {
        format!("{grams:.1} g")
    } else {
        format!("{grams:.2} g")
    }
}

fn millimetres(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn style(dark: bool) -> view::Style {
    view::Style {
        body: if dark {
            [150, 172, 206]
        } else {
            [168, 188, 218]
        },
        edge: if dark { [12, 16, 24] } else { [28, 34, 46] },
        background: None,
    }
}

/// Draws a CAD block. Returns a document link when the user applies new values.
pub fn show(ui: &mut egui::Ui, index: usize, code: &str) -> Option<String> {
    let id = ui.id().with(("cad-block", index));
    let shared: Shared = ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(State::new())))
            .clone()
    });
    let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
    let state = &mut *guard;
    let source = hash(code);
    if state.source != source {
        state.source = source;
        state.code_material = named_material(code);
        state.parameters = scad::parameters(code);
        state.values = state.parameters.iter().map(|p| p.value).collect();
        state.program_key = 0;
        state.material = None;
        state.engine = Engine::Preview;
    }
    let mut values_hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut values_hasher);
    for value in &state.values {
        value.to_bits().hash(&mut values_hasher);
    }
    let program_key = values_hasher.finish().max(1);
    if state.program_key != program_key {
        state.program = scad::with_values(code, &state.parameters, &state.values);
        state.program_key = program_key;
    }
    let program = state.program.clone();
    let resolution = if state.sliding {
        SLIDING_RESOLUTION
    } else {
        RESOLUTION
    };
    let engine_resolution = if state.engine == Engine::Preview {
        resolution
    } else {
        0
    };
    state.wanted = hash((program_key, state.engine, engine_resolution));
    let running = state.running.as_ref().map(|r| r.key);
    if running != Some(state.wanted) && state.finished != state.wanted {
        start(ui.ctx(), &shared, state, program.clone(), resolution);
    }
    let code_material = state.code_material;
    let mut link = None;
    egui::Frame::new()
        .inner_margin(10)
        .corner_radius(6)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            header(ui, state);
            ui.add_space(4.);
            if ui.available_width() >= 640. {
                ui.horizontal_top(|ui| {
                    let side = 250.;
                    let width = ui.available_width() - side - 14.;
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        viewport(ui, state, width);
                    });
                    ui.add_space(6.);
                    ui.vertical(|ui| {
                        ui.set_width(side);
                        link = panel(ui, id, state, code, &program, code_material);
                    });
                });
            } else {
                let width = ui.available_width();
                viewport(ui, state, width);
                ui.add_space(6.);
                link = panel(ui, id, state, code, &program, code_material);
            }
            sheets(ui, id, &shared, state);
            messages(ui, state);
        });
    link
}

fn header(ui: &mut egui::Ui, state: &mut State) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("CAD model").strong());
        if let Some(running) = &state.running {
            ui.spinner();
            let text = match running.engine {
                Engine::Preview => "Building the preview…".to_string(),
                Engine::OpenScad => format!(
                    "Rendering with OpenSCAD… {} s",
                    running.started.elapsed().as_secs()
                ),
            };
            ui.label(RichText::new(text).small().weak());
            if running.engine == Engine::OpenScad {
                if crate::widgets::small_button(ui, "Stop").clicked() {
                    running.cancel.store(true, Ordering::Relaxed);
                }
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        } else if let Some(built) = &state.built {
            let what = if built.cell.is_some() {
                "Built-in preview"
            } else {
                "Exact mesh from OpenSCAD"
            };
            ui.label(
                RichText::new(format!(
                    "{what} · {} triangles · {:.1} s",
                    built.prepared.triangle_count(),
                    built.elapsed.as_secs_f32()
                ))
                .small()
                .weak(),
            );
        }
    });
}

fn viewport(ui: &mut egui::Ui, state: &mut State, width: f32) {
    let height = (width * 0.62).clamp(220., 440.);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6, ui.visuals().faint_bg_color);
    let mut interacted = false;
    if let view::View::Orbit { yaw, pitch, zoom } = &mut state.view {
        if response.dragged() {
            let delta = response.drag_delta();
            if delta != egui::Vec2::ZERO {
                *yaw -= delta.x * 0.45;
                *pitch = (*pitch + delta.y * 0.45).clamp(-89., 89.);
                interacted = true;
            }
        }
        if response.hovered() {
            let factor = ui.input(|i| i.zoom_delta());
            if (factor - 1.).abs() > 1e-4 {
                *zoom = (*zoom * factor).clamp(0.2, 12.);
                interacted = true;
            }
        }
    }
    if response.double_clicked() {
        state.view = view::View::HOME;
    }
    if interacted || state.sliding {
        state.interacting_until = Some(Instant::now() + Duration::from_millis(140));
    }
    let Some(built) = state.built.clone() else {
        let text = match (&state.error, &state.running) {
            (Some(error), None) => RichText::new(error).color(ui.visuals().error_fg_color),
            _ => RichText::new("Building the model…").weak(),
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text.text(),
            egui::FontId::proportional(14.),
            text_color(ui, &state.error),
        );
        return;
    };
    let interactive = match state.interacting_until {
        Some(until) => {
            let now = Instant::now();
            if now < until {
                ui.ctx().request_repaint_after(
                    until.saturating_duration_since(now) + Duration::from_millis(10),
                );
                true
            } else {
                state.interacting_until = None;
                false
            }
        }
        None => false,
    };
    let ppp = ui.ctx().pixels_per_point();
    let full_size = [(width * ppp) as usize, (height * ppp) as usize];
    let (render_size, render_margin, quality) = if interactive {
        // Keep interactive drag/zoom responsive even on HiDPI screens, then sharpen once idle.
        let scale = (520.0 / full_size[0].max(1) as f32).min(1.0);
        (
            [
                ((full_size[0] as f32 * scale).round() as usize).max(64),
                ((full_size[1] as f32 * scale).round() as usize).max(64),
            ],
            16. * ppp * scale,
            view::Quality::Interactive,
        )
    } else {
        (full_size, 16. * ppp, view::Quality::Sharp)
    };
    let dark = ui.visuals().dark_mode;
    let key = hash((
        Arc::as_ptr(&built) as usize,
        view_key(state.view),
        render_size,
        dark,
        quality,
    ));
    if ui.is_rect_visible(rect) && state.image.as_ref().is_none_or(|(k, ..)| *k != key) {
        let (image, projection) = view::render_into(
            &built.prepared,
            state.view,
            render_size[0],
            render_size[1],
            render_margin,
            &style(dark),
            quality,
            &mut state.raster,
        );
        match &mut state.image {
            Some((old, texture, old_projection)) => {
                texture.set(image, egui::TextureOptions::LINEAR);
                *old = key;
                *old_projection = projection;
            }
            None => {
                let texture =
                    ui.ctx()
                        .load_texture("cad-view", image, egui::TextureOptions::LINEAR);
                state.image = Some((key, texture, projection));
            }
        }
    }
    if let Some((_, texture, projection)) = &state.image {
        painter.image(
            texture.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
            Color32::WHITE,
        );
        // Axis triad.
        let origin = rect.left_bottom() + egui::vec2(30., -30.);
        let colors = [
            Color32::from_rgb(220, 68, 68),
            Color32::from_rgb(60, 170, 80),
            Color32::from_rgb(70, 120, 230),
        ];
        for ((direction, color), label) in projection
            .axes()
            .into_iter()
            .zip(colors)
            .zip(["X", "Y", "Z"])
        {
            let end = origin + direction * 18.;
            painter.line_segment([origin, end], egui::Stroke::new(2.0_f32, color));
            painter.text(
                end + direction * 7.,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.),
                color,
            );
        }
    }
    if state.running.is_some() {
        painter.text(
            rect.right_top() + egui::vec2(-10., 10.),
            egui::Align2::RIGHT_TOP,
            "Updating…",
            egui::FontId::proportional(11.),
            ui.visuals().weak_text_color(),
        );
    }
    response.on_hover_text("Drag to turn · pinch or Ctrl+scroll to zoom · double-click to reset");
    ui.horizontal(|ui| {
        for (label, view) in [
            ("Home", view::View::HOME),
            (
                "Top",
                view::View::Orbit {
                    yaw: 0.,
                    pitch: 89.,
                    zoom: 1.,
                },
            ),
            (
                "Front",
                view::View::Orbit {
                    yaw: 0.,
                    pitch: 0.,
                    zoom: 1.,
                },
            ),
            (
                "Right",
                view::View::Orbit {
                    yaw: 90.,
                    pitch: 0.,
                    zoom: 1.,
                },
            ),
        ] {
            if crate::widgets::small_button(ui, label).clicked() {
                state.view = view;
            }
        }
        if let view::View::Orbit { zoom, .. } = &mut state.view {
            ui.separator();
            if crate::widgets::small_button(ui, "−")
                .on_hover_text("Zoom out")
                .clicked()
            {
                *zoom = (*zoom / 1.25).max(0.2);
            }
            if crate::widgets::small_button(ui, "+")
                .on_hover_text("Zoom in")
                .clicked()
            {
                *zoom = (*zoom * 1.25).min(12.);
            }
        }
    });
}

fn text_color(ui: &egui::Ui, error: &Option<String>) -> Color32 {
    if error.is_some() {
        ui.visuals().error_fg_color
    } else {
        ui.visuals().weak_text_color()
    }
}

fn panel(
    ui: &mut egui::Ui,
    id: egui::Id,
    state: &mut State,
    code: &str,
    program: &str,
    code_material: Option<usize>,
) -> Option<String> {
    let mut link = None;
    if !state.parameters.is_empty() {
        ui.label(RichText::new("Parameters").strong());
        let mut changed = false;
        let mut sliding = false;
        let mut group = "";
        for (parameter, value) in state.parameters.iter().zip(state.values.iter_mut()) {
            if parameter.group != group {
                group = &parameter.group;
                ui.label(RichText::new(group).small().weak());
            }
            let label = if parameter.label.is_empty() {
                parameter.name.as_str()
            } else {
                parameter.label.as_str()
            };
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                ui.add(egui::Label::new(RichText::new(label).small()).truncate())
                    .on_hover_text(format!("{label} ({})", parameter.name));
                ui.spacing_mut().slider_width = (ui.available_width() - 70.).max(60.);
                let response = if parameter.boolean {
                    let mut on = *value != 0.;
                    let response = ui.checkbox(&mut on, parameter.name.as_str());
                    *value = f64::from(u8::from(on));
                    response
                } else if let Some((min, step, max)) = parameter.range {
                    let mut slider = egui::Slider::new(value, min..=max);
                    if step > 0. {
                        slider = slider.step_by(step);
                    }
                    crate::widgets::slider(ui, slider)
                } else {
                    let speed = (parameter.value.abs() * 0.01).max(0.01);
                    ui.add(egui::DragValue::new(value).speed(speed))
                };
                changed |= response.changed();
                sliding |= response.dragged();
            });
        }
        if changed {
            state.engine = Engine::Preview;
        }
        state.sliding = sliding;
    }
    let modified = state
        .values
        .iter()
        .zip(&state.parameters)
        .any(|(v, p)| *v != p.value)
        || state.material.is_some_and(|m| Some(m) != code_material);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(modified, egui::Button::new("Apply to note"))
            .on_hover_text("Write these values into the code in the note")
            .clicked()
        {
            let mut changed = scad::with_values(code, &state.parameters, &state.values);
            if let Some(material) = state.material.filter(|m| Some(*m) != code_material) {
                changed = with_material(&changed, MATERIALS[material].name);
            }
            link = Some(format!("{APPLY_LINK}{code}\u{0}{changed}"));
        }
        if ui
            .add_enabled(modified, egui::Button::new("Reset"))
            .clicked()
        {
            state.values = state.parameters.iter().map(|p| p.value).collect();
            state.material = None;
        }
        if ui
            .button("Copy code")
            .on_hover_text("Copy the code with these values")
            .clicked()
        {
            ui.ctx().copy_text(program.to_string());
        }
    });
    ui.add_space(6.);
    let built = state.built.clone();
    let chosen = state.material.or(code_material);
    let code_density = built.as_ref().and_then(|b| b.density);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Material").small());
        let selected = match (chosen, code_density) {
            (Some(m), _) => MATERIALS[m].name.to_string(),
            (None, Some(d)) => format!("density = {d} g/cm³"),
            (None, None) => "Choose…".into(),
        };
        egui::ComboBox::from_id_salt(id.with("material"))
            .selected_text(selected)
            .width(ui.available_width() - 8.)
            .show_ui(ui, |ui| {
                for (index, material) in MATERIALS.iter().enumerate() {
                    if ui
                        .selectable_label(
                            chosen == Some(index),
                            format!("{} · {} g/cm³", material.name, material.density),
                        )
                        .clicked()
                    {
                        state.material = Some(index);
                    }
                }
            });
    });
    let density = chosen.map(|m| MATERIALS[m].density).or(code_density);
    if let Some(built) = &built {
        let approximate = if built.cell.is_some() { "≈ " } else { "" };
        let size = built.bounds.size();
        egui::Grid::new(id.with("numbers"))
            .num_columns(2)
            .spacing([10., 3.])
            .show(ui, |ui| {
                ui.label(RichText::new("Size").small().weak());
                ui.label(
                    RichText::new(format!(
                        "{} × {} × {} mm",
                        millimetres(size[0]),
                        millimetres(size[1]),
                        millimetres(size[2])
                    ))
                    .small(),
                );
                ui.end_row();
                ui.label(RichText::new("Volume").small().weak());
                ui.label(
                    RichText::new(format!("{approximate}{:.2} cm³", built.volume / 1000.)).small(),
                );
                ui.end_row();
                ui.label(RichText::new("Mass").small().weak());
                match density {
                    Some(density) => ui.label(
                        RichText::new(format!(
                            "{approximate}{}",
                            mass_text(built.volume / 1000. * density)
                        ))
                        .small(),
                    ),
                    None => ui.label(RichText::new("Choose a material").small().weak()),
                };
                ui.end_row();
            });
        if let Some(cell) = built.cell {
            ui.label(RichText::new("ⓘ How exact is this?").small().weak())
                .on_hover_text(format!(
                    "The built-in preview samples the shape on a {} mm grid, so sharp edges are \
                     rounded by about that much and the volume is slightly low. Render with \
                     OpenSCAD for an exact mesh.",
                    millimetres(cell)
                ));
        }
    }
    ui.add_space(6.);
    ui.horizontal_wrapped(|ui| {
        if let Some(built) = &built {
            if ui
                .button("Save STL…")
                .on_hover_text("A mesh for 3D printing or other CAD tools, in millimetres")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("STL mesh", &["stl"])
                    .set_file_name("model.stl")
                    .save_file()
            {
                state.status = Some((
                    match std::fs::write(&path, built.mesh.stl()) {
                        Ok(()) => format!("Saved {}", path.display()),
                        Err(error) => format!("Couldn't save the STL: {error}"),
                    },
                    Instant::now(),
                ));
            }
            if ui
                .button("Save drawing…")
                .on_hover_text("An SVG drawing sheet with top, front, right and 3D views, dimensions and a title block")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("SVG drawing", &["svg"])
                    .set_file_name("drawing.svg")
                    .save_file()
            {
                let title = path
                    .file_stem()
                    .map_or("Part".into(), |s| s.to_string_lossy().into_owned());
                let material = chosen.map(|m| MATERIALS[m].name.to_string()).or_else(|| {
                    code_density.map(|d| format!("density {d} g/cm³"))
                });
                let result = drawing(built, &title, material.as_deref(), density)
                    .and_then(|svg| Ok(std::fs::write(&path, svg)?));
                state.status = Some((
                    match result {
                        Ok(()) => format!("Saved {}", path.display()),
                        Err(error) => format!("Couldn't save the drawing: {error}"),
                    },
                    Instant::now(),
                ));
            }
        }
        if crate::cells::installed("openscad") {
            match state.engine {
                Engine::Preview => {
                    if ui
                        .button("Render with OpenSCAD")
                        .on_hover_text(
                            "Builds the exact mesh with the OpenSCAD program on this computer \
                             (stops after 3 minutes)",
                        )
                        .clicked()
                    {
                        state.engine = Engine::OpenScad;
                        ui.ctx().request_repaint();
                    }
                }
                Engine::OpenScad => {
                    if ui.button("Built-in preview").clicked() {
                        state.engine = Engine::Preview;
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
    });
    if !crate::cells::installed("openscad") {
        ui.label(
            RichText::new("Install OpenSCAD to render exact meshes as well.")
                .small()
                .weak(),
        );
    }
    if let Some((text, when)) = &state.status {
        if when.elapsed() < Duration::from_secs(6) {
            ui.label(RichText::new(text).small().weak());
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        } else {
            state.status = None;
        }
    }
    link
}

/// Which model axes run across and up each drawing view.
fn view_axes(view: view::View) -> (usize, usize, &'static str) {
    match view {
        view::View::Top => (0, 1, "Top"),
        view::View::Front => (0, 2, "Front"),
        _ => (1, 2, "Right"),
    }
}

/// The screen rectangle (in points) covered by the model's box in a view.
fn footprint(projection: &view::Projection, bounds: &solid::Aabb, ppp: f32) -> egui::Rect {
    let mut rect = egui::Rect::NOTHING;
    for corner in 0..8 {
        let p: [f64; 3] = std::array::from_fn(|i| {
            if corner >> i & 1 == 0 {
                bounds.min[i]
            } else {
                bounds.max[i]
            }
        });
        rect.extend_with((projection.screen(p) / ppp).to_pos2());
    }
    rect
}

fn sheets(ui: &mut egui::Ui, id: egui::Id, shared: &Shared, state: &mut State) {
    let Some(built) = state.built.clone() else {
        return;
    };
    egui::CollapsingHeader::new(RichText::new("Drawing views").small())
        .id_salt(id.with("sheets"))
        .default_open(true)
        .show(ui, |ui| {
            let gap = 8.;
            let width = ((ui.available_width() - 2. * gap) / 3.).max(80.);
            let height = (width * 0.78).clamp(80., 230.);
            let ppp = ui.ctx().pixels_per_point();
            let size = [(width * ppp) as usize, (height * ppp) as usize];
            let dark = ui.visuals().dark_mode;
            let key = hash((Arc::as_ptr(&built) as usize, size, dark));

            // Upload completed background orthographic renders into GPU textures without blocking.
            if let Some((ready_key, rendered)) = state.sheets_ready.take() {
                if let Some((old_key, existing)) = &mut state.sheets
                    && existing.len() == rendered.len()
                {
                    *old_key = ready_key;
                    for ((texture, old_proj, old_view), (image, proj, v)) in
                        existing.iter_mut().zip(rendered)
                    {
                        texture.set(image, egui::TextureOptions::LINEAR);
                        *old_proj = proj;
                        *old_view = v;
                    }
                } else {
                    let views = rendered
                        .into_iter()
                        .map(|(image, proj, v)| {
                            let texture = ui.ctx().load_texture(
                                "cad-sheet",
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            (texture, proj, v)
                        })
                        .collect();
                    state.sheets = Some((ready_key, views));
                }
            }

            // Render the three orthographic sheets asynchronously in parallel so the UI stays smooth.
            let stale = state.sheets.as_ref().is_none_or(|(k, _)| *k != key);
            if stale && !state.sliding && state.sheets_running != Some(key) {
                state.sheets_running = Some(key);
                let built = built.clone();
                let shared = shared.clone();
                let ctx = ui.ctx().clone();
                let margin = 30. * ppp;
                std::thread::spawn(move || {
                    let s = style(dark);
                    let rendered = std::thread::scope(|scope| {
                        let handles: Vec<_> =
                            [view::View::Top, view::View::Front, view::View::Right]
                                .into_iter()
                                .map(|v| {
                                    let prepared = &built.prepared;
                                    let s = &s;
                                    scope.spawn(move || {
                                        let (img, proj) =
                                            view::render(prepared, v, size[0], size[1], margin, s);
                                        (img, proj, v)
                                    })
                                })
                                .collect();
                        handles
                            .into_iter()
                            .filter_map(|h| h.join().ok())
                            .collect::<Vec<_>>()
                    });
                    if let Ok(mut guard) = shared.lock()
                        && guard.sheets_running == Some(key)
                    {
                        guard.sheets_running = None;
                        guard.sheets_ready = Some((key, rendered));
                        ctx.request_repaint();
                    }
                });
            }

            let Some((_, views)) = &state.sheets else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Rendering drawing views…").small().weak());
                });
                return;
            };
            let ink = ui.visuals().text_color();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (texture, projection, v) in views {
                    ui.vertical(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(rect, 4, ui.visuals().faint_bg_color);
                        painter.image(
                            texture.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
                            Color32::WHITE,
                        );
                        let (across, up, name) = view_axes(*v);
                        let foot =
                            footprint(projection, &built.bounds, ppp).translate(rect.min.to_vec2());
                        let size = built.bounds.size();
                        dimension(
                            &painter,
                            foot.left_bottom(),
                            foot.right_bottom(),
                            egui::vec2(0., 12.),
                            &millimetres(size[across]),
                            ink,
                        );
                        dimension(
                            &painter,
                            foot.right_top(),
                            foot.right_bottom(),
                            egui::vec2(12., 0.),
                            &millimetres(size[up]),
                            ink,
                        );
                        ui.label(RichText::new(name).small().weak());
                    });
                }
            });
        });
}

/// A dimension line with extension lines, arrowheads and its value.
fn dimension(
    painter: &egui::Painter,
    a: egui::Pos2,
    b: egui::Pos2,
    offset: egui::Vec2,
    text: &str,
    color: Color32,
) {
    let away = offset.normalized();
    let (a2, b2) = (a + offset, b + offset);
    let thin = egui::Stroke::new(0.7_f32, color.gamma_multiply(0.6));
    painter.line_segment([a + away * 2., a2 + away * 3.], thin);
    painter.line_segment([b + away * 2., b2 + away * 3.], thin);
    painter.line_segment([a2, b2], egui::Stroke::new(1.0_f32, color));
    let along = (b2 - a2).normalized();
    let side = egui::vec2(-along.y, along.x);
    for (tip, direction) in [(a2, along), (b2, -along)] {
        painter.add(egui::Shape::convex_polygon(
            vec![
                tip,
                tip + direction * 6. + side * 2.4,
                tip + direction * 6. - side * 2.4,
            ],
            color,
            egui::Stroke::NONE,
        ));
    }
    let middle = a2 + (b2 - a2) / 2.;
    let (anchor, at) = if offset.y.abs() > offset.x.abs() {
        (egui::Align2::CENTER_TOP, middle + egui::vec2(0., 2.))
    } else {
        (egui::Align2::LEFT_CENTER, middle + egui::vec2(3., 0.))
    };
    painter.text(at, anchor, text, egui::FontId::proportional(10.), color);
}

fn messages(ui: &mut egui::Ui, state: &State) {
    if let Some(error) = &state.error
        && state.built.is_some()
    {
        ui.label(
            RichText::new(format!("The latest change didn't build: {error}"))
                .small()
                .color(ui.visuals().error_fg_color),
        );
    }
    let Some(built) = &state.built else {
        return;
    };
    for note in &built.notes {
        ui.label(
            RichText::new(format!("Preview note: {note}"))
                .small()
                .weak(),
        );
    }
    if !built.echoes.is_empty() {
        let mut text = built
            .echoes
            .iter()
            .take(20)
            .map(|e| format!("ECHO: {e}"))
            .collect::<Vec<_>>()
            .join("\n");
        if built.echoes.len() > 20 {
            text.push_str(&format!("\n… {} more", built.echoes.len() - 20));
        }
        ui.label(RichText::new(text).small().monospace());
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// An A4 landscape drawing sheet (third-angle projection) as SVG, measured in millimetres.
fn drawing(
    built: &Built,
    title: &str,
    material: Option<&str>,
    density: Option<f64>,
) -> anyhow::Result<String> {
    use base64::Engine as _;
    let size = built.bounds.size();
    let [x, y, z] = size;
    let gap = 24.;
    let fit = ((165. - gap) / (x + y).max(1e-6)).min((150. - gap) / (y + z).max(1e-6));
    // The largest standard scale that fits.
    let scales = [
        50., 20., 10., 5., 2., 1., 0.5, 0.2, 0.1, 0.05, 0.02, 0.01, 0.005, 0.002, 0.001,
    ];
    let scale = scales.iter().copied().find(|s| *s <= fit).unwrap_or(fit);
    let scale_text = if scale >= 1. {
        format!("{}:1", millimetres(scale))
    } else {
        format!("1:{}", millimetres(1. / scale))
    };
    let light = view::Style {
        body: [208, 214, 224],
        edge: [25, 25, 25],
        background: None,
    };
    const PER_MM: f64 = 8.;
    let picture = |v: view::View, w: f64, h: f64| -> anyhow::Result<String> {
        let (pw, ph) = ((w * PER_MM).clamp(8., 2400.), (h * PER_MM).clamp(8., 2400.));
        let (image, _) = view::render(&built.prepared, v, pw as usize, ph as usize, 0., &light);
        Ok(base64::engine::general_purpose::STANDARD.encode(view::png(&image)?))
    };
    let (left, top) = (26., 16.);
    let top_view = (left, top, x * scale, y * scale);
    let front = (left, top + y * scale + gap, x * scale, z * scale);
    let right = (left + x * scale + gap, front.1, y * scale, z * scale);
    let mut svg = String::new();
    svg.push_str(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"297mm\" height=\"210mm\" viewBox=\"0 0 297 210\" \
         font-family=\"Helvetica, Arial, sans-serif\">\n<rect width=\"297\" height=\"210\" fill=\"white\"/>\n\
         <rect x=\"10\" y=\"10\" width=\"277\" height=\"190\" fill=\"none\" stroke=\"black\" stroke-width=\"0.5\"/>\n",
    );
    for ((vx, vy, vw, vh), v) in [
        (top_view, view::View::Top),
        (front, view::View::Front),
        (right, view::View::Right),
    ] {
        svg.push_str(&format!(
            "<image x=\"{vx:.2}\" y=\"{vy:.2}\" width=\"{vw:.2}\" height=\"{vh:.2}\" href=\"data:image/png;base64,{}\"/>\n",
            picture(v, vw, vh)?
        ));
    }
    let line = |x1: f64, y1: f64, x2: f64, y2: f64, width: f64| {
        format!(
            "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"black\" stroke-width=\"{width}\"/>\n"
        )
    };
    let arrow = |x: f64, y: f64, dx: f64, dy: f64| {
        let (sx, sy) = (-dy, dx);
        format!(
            "<polygon points=\"{x:.2},{y:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"black\"/>\n",
            x + dx * 2.5 + sx * 0.8,
            y + dy * 2.5 + sy * 0.8,
            x + dx * 2.5 - sx * 0.8,
            y + dy * 2.5 - sy * 0.8
        )
    };
    // Horizontal dimension under a view, vertical dimension left of a view. Short ones get
    // their arrows outside, pointing in.
    let across = |(vx, vy, vw, vh): (f64, f64, f64, f64), value: f64| {
        let y = vy + vh + 7.;
        let inward = if vw < 8. { -1. } else { 1. };
        let mut out = line(vx, vy + vh + 1., vx, y + 1.5, 0.18);
        out += &line(vx + vw, vy + vh + 1., vx + vw, y + 1.5, 0.18);
        let reach = if vw < 8. { 5. } else { 0. };
        out += &line(vx - reach, y, vx + vw + reach, y, 0.25);
        out += &arrow(vx, y, inward, 0.);
        out += &arrow(vx + vw, y, -inward, 0.);
        out += &format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"3.2\" text-anchor=\"middle\">{}</text>\n",
            vx + vw / 2.,
            y - 1.2,
            millimetres(value)
        );
        out
    };
    let upright = |(vx, vy, _vw, vh): (f64, f64, f64, f64), value: f64| {
        let x = vx - 7.;
        let inward = if vh < 8. { -1. } else { 1. };
        let reach = if vh < 8. { 5. } else { 0. };
        let mut out = line(vx - 1., vy, x - 1.5, vy, 0.18);
        out += &line(vx - 1., vy + vh, x - 1.5, vy + vh, 0.18);
        out += &line(x, vy - reach, x, vy + vh + reach, 0.25);
        out += &arrow(x, vy, 0., inward);
        out += &arrow(x, vy + vh, 0., -inward);
        let (tx, ty) = (x - 1.2, vy + vh / 2.);
        out += &format!(
            "<text x=\"{tx:.2}\" y=\"{ty:.2}\" font-size=\"3.2\" text-anchor=\"middle\" transform=\"rotate(-90 {tx:.2} {ty:.2})\">{}</text>\n",
            millimetres(value)
        );
        out
    };
    svg.push_str(&upright(top_view, y));
    svg.push_str(&across(front, x));
    svg.push_str(&upright(front, z));
    svg.push_str(&across(right, y));
    for ((vx, vy, vw, _), name) in [(top_view, "TOP"), (front, "FRONT"), (right, "RIGHT")] {
        svg.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" font-size=\"2.6\" fill=\"#555\" text-anchor=\"middle\">{name}</text>\n",
            vx + vw / 2.,
            vy - 2.
        ));
    }
    // A shaded 3D view, not to scale.
    let (iw, ih) = (88., 66.);
    svg.push_str(&format!(
        "<image x=\"196\" y=\"16\" width=\"{iw}\" height=\"{ih}\" href=\"data:image/png;base64,{}\"/>\n",
        picture(view::View::HOME, iw, ih)?
    ));
    // Title block.
    let mass = density.map_or("—".to_string(), |d| mass_text(built.volume / 1000. * d));
    let approximate = if built.cell.is_some() { "≈ " } else { "" };
    let rows = [
        ("TITLE", escape(title)),
        ("MATERIAL", escape(material.unwrap_or("—"))),
        (
            "SIZE",
            format!(
                "{} × {} × {} mm",
                millimetres(x),
                millimetres(y),
                millimetres(z)
            ),
        ),
        (
            "VOLUME / MASS",
            format!(
                "{approximate}{:.2} cm³ / {approximate}{mass}",
                built.volume / 1000.
            ),
        ),
        ("SCALE / PROJECTION", format!("{scale_text} / third angle")),
        (
            "DATE",
            format!("{} · Flow State", chrono::Local::now().format("%Y-%m-%d")),
        ),
    ];
    let (bx, by, bw) = (167., 158., 120.);
    let row_height = 7.;
    svg.push_str(&format!(
        "<rect x=\"{bx}\" y=\"{by}\" width=\"{bw}\" height=\"{}\" fill=\"none\" stroke=\"black\" stroke-width=\"0.4\"/>\n",
        rows.len() as f64 * row_height
    ));
    for (i, (label, value)) in rows.iter().enumerate() {
        let ry = by + i as f64 * row_height;
        if i > 0 {
            svg.push_str(&line(bx, ry, bx + bw, ry, 0.2));
        }
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"2\" fill=\"#555\">{label}</text>\n<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"{}\">{value}</text>\n",
            bx + 1.5,
            ry + 2.6,
            bx + 1.5,
            ry + 6.,
            if i == 0 { 3.4 } else { 3. }
        ));
    }
    svg.push_str("</svg>\n");
    Ok(svg)
}

/// The mounting plate that new engineering projects start with.
pub const PLATE: &str = r#"// Parametric mounting plate
// material: Aluminium 6061

/* [Plate] */
// Plate width (mm)
width = 80;        // [40:5:200]
// Plate depth (mm)
depth = 50;        // [30:5:150]
thickness = 5;     // [2:0.5:12] Thickness (mm)
corner_radius = 6; // [0:0.5:15] Corner radius (mm)

/* [Holes] */
hole_d = 5.5;      // [2:0.1:10] Mounting hole (M5 clearance)
edge = 8;          // [4:0.5:20] Hole inset from the edges
bore_d = 22;       // [0:1:40] Centre bore for a bearing or shaft

/* [Hidden] */
$fn = 64;

module rounded_plate(w, d, t, r) {
    if (r > 0)
        hull()
            for (x = [r, w - r], y = [r, d - r])
                translate([x, y, 0]) cylinder(r = r, h = t);
    else
        cube([w, d, t]);
}

difference() {
    rounded_plate(width, depth, thickness, corner_radius);
    for (x = [edge, width - edge], y = [edge, depth - edge])
        translate([x, y, -1]) cylinder(d = hole_d, h = thickness + 2);
    if (bore_d > 0)
        translate([width / 2, depth / 2, -1]) cylinder(d = bore_d, h = thickness + 2);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_that_breaks_down_is_tried_again_and_then_reported() {
        let tries = std::cell::Cell::new(0);
        let once = steady(|| {
            tries.set(tries.get() + 1);
            assert!(tries.get() > 1, "a passing fault");
            Ok(7)
        });
        assert_eq!(once.unwrap(), 7);
        let always = steady(|| -> anyhow::Result<()> { panic!("a lasting fault") });
        assert!(always.unwrap_err().to_string().contains("broke down twice"));
    }

    #[test]
    fn materials_and_values_round_trip_through_the_code() {
        assert_eq!(
            named_material("// material: Aluminum 6061\ncube(1);").map(|m| MATERIALS[m].name),
            Some("Aluminium 6061")
        );
        assert_eq!(
            named_material("cube(1); // Material: steel").map(|m| MATERIALS[m].name),
            Some("Mild steel")
        );
        assert_eq!(named_material("cube(1);"), None);
        let changed = with_material("// material: PLA\ncube(1);\n", "PETG");
        assert_eq!(changed, "// material: PETG\ncube(1);\n");
        assert_eq!(
            with_material("cube(1);\n", "Brass"),
            "// material: Brass\ncube(1);\n"
        );
    }

    #[test]
    fn previews_measure_and_draw_a_mounting_plate() {
        let program = crate::cad::scad::with_values(PLATE, &[], &[]);
        let built = build_preview(&program, 120, &AtomicBool::new(false)).expect("builds");
        let size = built.bounds.size();
        assert!(
            (size[0] - 80.).abs() < 0.5 && (size[1] - 50.).abs() < 0.5,
            "{size:?}"
        );
        assert!((size[2] - 5.).abs() < 0.3, "{size:?}");
        // 80 × 50 × 5 with r = 6 corners, four 5.5 mm holes and a 22 mm bore.
        let corners = (4. - std::f64::consts::PI) * 36.;
        let holes = 4. * std::f64::consts::PI * 2.75f64.powi(2) + std::f64::consts::PI * 121.;
        let expected = (80. * 50. - corners - holes) * 5.;
        assert!(
            (built.volume - expected).abs() < 0.03 * expected,
            "{} vs {expected}",
            built.volume
        );
        assert!(built.notes.is_empty(), "{:?}", built.notes);
        let svg = drawing(&built, "Plate <A>", Some("Aluminium 6061"), Some(2.7)).expect("draws");
        assert!(svg.contains("Plate &lt;A&gt;") && svg.contains("data:image/png;base64,"));
        assert!(svg.contains(">80<") && svg.contains(">50<") && svg.contains(">5<"));
        crate::graphics::tests::rasterizes(&svg);
    }

    /// Writes the sample drawing and a few views for a visual check:
    /// `FLOWSTATE_DIAGRAM_DIR=… cargo test -p flowstate-desktop dump_cad_previews -- --ignored`
    #[test]
    #[ignore]
    fn dump_cad_previews() {
        let Ok(dir) = std::env::var("FLOWSTATE_DIAGRAM_DIR") else {
            return;
        };
        std::fs::create_dir_all(&dir).expect("create preview directory");
        let dir = std::path::Path::new(&dir);
        let built = build_preview(PLATE, RESOLUTION, &AtomicBool::new(false)).expect("builds");
        let svg = drawing(&built, "Mounting plate", Some("Aluminium 6061"), Some(2.7)).unwrap();
        std::fs::write(dir.join("cad-drawing.svg"), &svg).unwrap();
        crate::graphics::tests::render_svg(&svg)
            .save_png(dir.join("cad-drawing.png"))
            .unwrap();
        for (name, v) in [
            ("cad-home", view::View::HOME),
            (
                "cad-below",
                view::View::Orbit {
                    yaw: 200.,
                    pitch: -35.,
                    zoom: 1.,
                },
            ),
            ("cad-top", view::View::Top),
        ] {
            let (image, _) = view::render(&built.prepared, v, 640, 420, 16., &style(false));
            std::fs::write(dir.join(format!("{name}.png")), view::png(&image).unwrap()).unwrap();
        }
    }
}
