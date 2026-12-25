//! Offscreen page captures for side-by-side visual review with the web app.
//!
//! ```sh
//! FLOWSTATE_SCREENSHOT_DB=/path/to/native.db FLOWSTATE_SCREENSHOT_DIR=/tmp/shots \
//!   cargo test -p flowstate-desktop --locked capture_pages -- --ignored
//! ```
//!
//! The database is opened directly, so point this at a disposable copy. Set
//! `FLOWSTATE_SCREENSHOT_SEED=1` with a path that doesn't exist yet to start from a demo workspace.
use crate::app::{App, Page};
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn harness(path: PathBuf, size: egui::Vec2) -> Harness<'static, App> {
    harness_at(path, size, 0.25)
}

/// `pace` is how much time passes with each frame, in seconds.
fn harness_at(path: PathBuf, size: egui::Vec2, pace: f32) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_step_dt(pace)
        .with_theme(egui::Theme::Light)
        .wgpu()
        .build_eframe(|cc| App::new(cc, path));
    let started = Instant::now();
    while !harness.state().ready || harness.state().workspace.notes.is_empty() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "workspace did not load"
        );
        harness.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    harness
}

fn capture(harness: &mut Harness<'_, App>, directory: &std::path::Path, name: &str) {
    // Let layout settle, deferred images load and worker replies arrive.
    // Debug builds rasterize diagrams slowly, so give previews half a second.
    for _ in 0..12 {
        harness.step();
        std::thread::sleep(Duration::from_millis(40));
    }
    let image = harness.render().expect("render page");
    image
        .save(directory.join(format!("{name}.png")))
        .expect("write screenshot");
}

/// Both window sizes, or the one `FLOWSTATE_SCREENSHOT_SIZE` (`wide` or `narrow`) asks for, so
/// that two processes can share the work.
fn sizes(wide: egui::Vec2, narrow: egui::Vec2) -> Vec<(&'static str, egui::Vec2)> {
    let only = std::env::var("FLOWSTATE_SCREENSHOT_SIZE").unwrap_or_default();
    [("", "wide", wide), ("-narrow", "narrow", narrow)]
        .into_iter()
        .filter(|(_, name, _)| only.is_empty() || only == *name)
        .map(|(suffix, _, size)| (suffix, size))
        .collect()
}

/// Fills a new database with a small, representative workspace.
fn seed_demo(path: &std::path::Path) {
    use flowstate_domain::{Folder, Note};
    let mut store = flowstate_storage::Store::open(path).expect("open demo database");
    for (name, parent, color) in [
        ("Physics", None, "#4f92c9"),
        ("Labs", Some("Physics"), "#58a55c"),
        ("Research", None, "#d6962a"),
    ] {
        let parent = parent.map(|parent| {
            let workspace = store.workspace().unwrap();
            workspace
                .folders
                .iter()
                .find(|f| f.name == parent)
                .unwrap()
                .id
        });
        store.create_folder(name, parent).unwrap();
        let workspace = store.workspace().unwrap();
        let folder = workspace.folders.iter().find(|f| f.name == name).unwrap();
        store
            .update_folder(&Folder {
                color: Some(color.into()),
                ..folder.clone()
            })
            .unwrap();
    }
    let folder = |store: &mut flowstate_storage::Store, name: &str| {
        let workspace = store.workspace().unwrap();
        workspace
            .folders
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.id)
    };
    let notes = [
        (
            "Equivalent circuit",
            Some("Physics"),
            "circuits, exam",
            true,
            false,
            "## Thevenin equivalent\n\nAny linear network seen from two terminals behaves like a **voltage source** in series with a resistance. See [[Kirchhoff laws]] and [[Lab 3 — RC transients]].\n\n> [!tip] Exam shortcut\n> Short every independent voltage source to find R_th.\n\n## Steps\n\n1. Remove the load.\n2. Measure the open-circuit voltage $V_{th}$.\n3. Find $R_{th}$ with sources deactivated.\n\n- Works for any linear network\n- Keeps the load current unchanged\n  - even for nonlinear loads\n\n| Trial | Voltage | Current |\n| --- | --- | --- |\n| A | 2.0 V | 0.40 mA |\n| B | 3.1 V | 0.62 mA |\n\n$$V_{th} = I_{sc} \\cdot R_{th}$$\n\n## Derivation\n\n$$\\begin{aligned}(x+1)^2 - (x-1)^2 &= x^2 + 2x + 1 - (x^2 - 2x + 1) \\\\ &= 4x \\\\ &= 2(2x+1)\\end{aligned}$$\n\n```python\ndef thevenin(v_oc, i_sc):\n    return v_oc, v_oc / i_sc\n\nprint(thevenin(5.0, 0.002))\n```\n\n- [x] Derive the formula\n- [ ] Check with the lab data\n",
        ),
        (
            "Kirchhoff laws",
            Some("Physics"),
            "circuits",
            false,
            true,
            "## Current law\n\nThe currents into a node sum to zero.\n\n$$\\sum_k I_k = 0$$\n\n## Voltage law\n\nThe voltages around a loop sum to zero.\n",
        ),
        (
            "Lab 3 — RC transients",
            Some("Labs"),
            "lab, circuits",
            false,
            false,
            "## Circuit\n\n\\begin{circuitikz}\n\\draw (0,0) to[sV, l=$v_s$] (0,2) to[R=$R$, i=$i$] (3,2) to[C=$C$, v^=$v_C$] (3,0) -- (0,0);\n\\draw (3,0) node[ground]{};\n\\end{circuitikz}\n\n## Charging curve\n\n```plot\ny = 5*(1 - exp(-x/2))\ny = 5*exp(-x/2)\nx from 0 to 10\n```\n\n## Solving for the time constant\n\n$$2t + 3 = 7$$\n\n$$2t = 4$$\n\n$$t = 3$$\n",
        ),
        (
            "Mounting plate",
            Some("Labs"),
            "cad, design",
            false,
            false,
            "## Parametric mounting plate\n\nDrag to turn the part; move the sliders to resize it.\n\n```openscad\n// material: Aluminium 6061\n/* [Plate] */\nwidth = 80;        // [40:5:200] Plate width (mm)\ndepth = 50;        // [30:5:150] Plate depth (mm)\nthickness = 5;     // [2:0.5:12] Thickness (mm)\ncorner_radius = 6; // [0:0.5:15] Corner radius (mm)\nhole_d = 5.5;      // [2:0.1:10] Mounting hole\nbore_d = 22;       // [0:1:40] Centre bore\n/* [Hidden] */\nedge = 8;\n$fn = 64;\n\ndifference() {\n    hull() for (x = [corner_radius, width - corner_radius], y = [corner_radius, depth - corner_radius])\n        translate([x, y, 0]) cylinder(r = corner_radius, h = thickness);\n    for (x = [edge, width - edge], y = [edge, depth - edge])\n        translate([x, y, -1]) cylinder(d = hole_d, h = thickness + 2);\n    translate([width / 2, depth / 2, -1]) cylinder(d = bore_d, h = thickness + 2);\n    translate([width / 2, depth / 2, thickness - 1.5]) cylinder(d = bore_d + 6, h = 2);\n}\n```\n",
        ),
        (
            "Logic analyzer lab",
            Some("Labs"),
            "lab, digital",
            false,
            false,
            "## Bus timing\n\n```wavedrom\n{ signal: [\n  { name: 'clk', wave: 'p.......' },\n  { name: 'addr', wave: 'x.3.x...', data: ['A0'] },\n  { name: 'data', wave: 'x...45.x', data: ['D0', 'D1'] },\n  { name: 'ready', wave: '0...1.0.' }\n], head: { text: 'Read', tick: 0 } }\n```\n\n## Input filter\n\nThe corner frequency is \\(f_c = 1/(2\\pi R C)\\):\n\n\\[\nf_c = \\frac{1}{2\\pi \\cdot 10\\,\\text{k}\\Omega \\cdot 100\\,\\text{nF}} \\approx 159\\,\\text{Hz}\n\\]\n\n```schemdraw\nimport schemdraw\nimport schemdraw.elements as elm\n\nwith schemdraw.Drawing() as d:\n    elm.SourceSin().up().label('$v_{in}$')\n    elm.Resistor().right().label('$10\\,k\\Omega$')\n    elm.Capacitor().down().label('$100\\,nF$').dot()\n    elm.Line().left()\n```\n",
        ),
        (
            "Literature review outline",
            Some("Research"),
            "research",
            false,
            false,
            "## Question\n\nHow do students use worked examples?\n\n## Sources\n\n- Sweller 1985\n- Renkl 2014\n",
        ),
        (
            "Weekly reflection",
            None,
            "",
            false,
            true,
            "## What went well\n\nFinished the circuits problem set.\n",
        ),
    ];
    for (title, place, tags, pinned, important, content) in notes {
        let folder_id = place.and_then(|name| folder(&mut store, name));
        store
            .save_note(&Note {
                title: title.into(),
                content: content.into(),
                folder_id,
                tags: tags.into(),
                pinned,
                important,
                ..Default::default()
            })
            .unwrap();
    }
    let workspace = store.workspace().unwrap();
    let id = |title: &str| {
        workspace
            .notes
            .iter()
            .find(|n| n.title == title)
            .map(|n| n.id)
    };
    for (question, answer, note) in [
        (
            "What two quantities define a Thevenin equivalent?",
            "$V_{th}$ and $R_{th}$.",
            "Equivalent circuit",
        ),
        (
            "How do you find $R_{th}$?",
            "Deactivate independent sources and measure the resistance at the terminals.",
            "Equivalent circuit",
        ),
        (
            "State Kirchhoff's current law.",
            "The currents into a node sum to zero.",
            "Kirchhoff laws",
        ),
        (
            "State Kirchhoff's voltage law.",
            "The voltages around a closed loop sum to zero.",
            "Kirchhoff laws",
        ),
        (
            "What is the RC time constant?",
            "$\\tau = RC$",
            "Lab 3 — RC transients",
        ),
    ] {
        store.create_card(question, answer, id(note)).unwrap();
    }
}

#[test]
#[ignore = "writes screenshots; run explicitly with FLOWSTATE_SCREENSHOT_DB and _DIR"]
fn capture_pages() {
    let path = PathBuf::from(std::env::var("FLOWSTATE_SCREENSHOT_DB").expect("database path"));
    let seeded = std::env::var_os("FLOWSTATE_SCREENSHOT_SEED").is_some() && !path.exists();
    if seeded {
        seed_demo(&path);
    }
    let directory =
        PathBuf::from(std::env::var("FLOWSTATE_SCREENSHOT_DIR").expect("output directory"));
    std::fs::create_dir_all(&directory).unwrap();
    let note = std::env::var("FLOWSTATE_SCREENSHOT_NOTE").ok();

    for (suffix, size) in sizes(egui::vec2(1280., 880.), egui::vec2(520., 880.)) {
        let mut harness = harness(path.clone(), size);
        for (page, name) in [
            (Page::Home, "home"),
            (Page::Notes, "notes"),
            (Page::Features, "features"),
            (Page::Graph, "graph"),
            (Page::Tasks, "tasks"),
            (Page::Learning, "learning"),
            (Page::Study, "study"),
            (Page::Canvas, "canvas"),
            (Page::Sharing, "sharing"),
            (Page::Settings, "settings"),
            (Page::Handwriting, "handwriting"),
            (Page::Templates, "templates"),
            (Page::Glossary, "glossary"),
            (Page::Trash, "trash"),
            (Page::Help, "help"),
        ] {
            harness.state_mut().page = page;
            capture(&mut harness, &directory, &format!("{name}{suffix}"));
        }
        for (section, name) in [
            (crate::views::SettingsSection::Ai, "settings-ai"),
            (crate::views::SettingsSection::Notes, "settings-notes"),
            (crate::views::SettingsSection::Editor, "settings-editor"),
            (crate::views::SettingsSection::Updates, "settings-updates"),
        ] {
            harness.state_mut().page = Page::Settings;
            harness.state_mut().settings_section = section;
            capture(&mut harness, &directory, &format!("{name}{suffix}"));
        }
        harness.state_mut().settings_section = Default::default();
        {
            let app = harness.state_mut();
            app.page = Page::Learning;
            app.learning.tab = 4;
            app.learning.selected = app
                .workspace
                .projects
                .first()
                .map(|p| p.id.clone())
                .unwrap_or_default();
            app.learning.coach.title = "Physics II".into();
            app.learning.coach.exam =
                (chrono::Local::now().date_naive() + chrono::Duration::days(100)).to_string();
            app.learning.coach.learn_hours = 40.;
        }
        capture(&mut harness, &directory, &format!("coach{suffix}"));
        harness.state_mut().learning.tab = 0;
        let id = {
            let app = harness.state();
            note.as_deref()
                .and_then(|title| app.workspace.notes.iter().find(|n| n.title == title))
                .or_else(|| app.workspace.notes.first())
                .map(|n| n.id)
        };
        if let Some(id) = id {
            harness.state_mut().page = Page::Notes;
            harness.state_mut().open_note(id);
            capture(&mut harness, &directory, &format!("note{suffix}"));
            harness.state_mut().start_editing();
            capture(&mut harness, &directory, &format!("note-edit{suffix}"));

            let pane = egui::Id::new("note-pane");
            if let Some(body) = harness.ctx.read_response(pane.with("source")) {
                let grip = body.rect.left_top() + egui::vec2(10., 20.);
                harness
                    .input_mut()
                    .events
                    .push(egui::Event::PointerMoved(grip));
                harness.step();
                if let Some(handle) = harness.query_by_label("Block actions") {
                    handle.click();
                    capture(&mut harness, &directory, &format!("block-actions{suffix}"));
                    harness.key_press(egui::Key::Escape);
                    harness.step();
                }
                harness.input_mut().events.push(egui::Event::PointerGone);
                harness.step();
            }
            egui::Popup::open_id(&harness.ctx, pane.with("latex-popup"));
            capture(&mut harness, &directory, &format!("latex-gallery{suffix}"));
            harness.state_mut().reader.latex_query = "frac".into();
            capture(&mut harness, &directory, &format!("latex-search{suffix}"));
            harness.state_mut().reader.latex_query.clear();
            egui::Popup::close_id(&harness.ctx, pane.with("latex-popup"));

            // Put the cursor inside the first equation to show the live preview.
            let content = harness.state().editor.content.clone();
            if let Some(byte) = content.find('$') {
                let cursor = content[..byte].chars().count() + 2;
                let source = pane.with("source");
                let mut state =
                    egui::TextEdit::load_state(&harness.ctx, source).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(cursor),
                    )));
                state.store(&harness.ctx, source);
                harness
                    .ctx
                    .memory_mut(|memory| memory.request_focus(source));
                capture(&mut harness, &directory, &format!("latex-preview{suffix}"));
            }
            harness.state_mut().toggle_note_editing();
        }

        let lab = harness
            .state()
            .workspace
            .notes
            .iter()
            .find(|note| note.title.starts_with("Lab 3"))
            .map(|note| note.id);
        if let (Some(id), Some(lab)) = (id, lab) {
            // A plot and a flagged step, with tabs for both notes and the first one beside.
            harness.state_mut().open_note(lab);
            capture(&mut harness, &directory, &format!("note-plot{suffix}"));
            harness.state_mut().open_beside(id);
            capture(&mut harness, &directory, &format!("note-beside{suffix}"));
            harness.state_mut().open_beside(id);
            harness.state_mut().open_note(id);
            let content = harness.state().editor.content.clone();
            let flagged = crate::document::Document::parse(&content).flagged_steps();
            harness.state_mut().reader.jump = flagged.first().copied();
            capture(&mut harness, &directory, &format!("note-check{suffix}"));
        }
        if let Some(id) = id {
            // Hover actions on an Explorer row, then the delete confirmation.
            harness.state_mut().open_note(id);
            harness
                .input_mut()
                .events
                .push(egui::Event::PointerMoved(egui::pos2(120., 240.)));
            capture(&mut harness, &directory, &format!("explorer-hover{suffix}"));
            harness.state_mut().explorer.delete_note = Some(id);
            capture(&mut harness, &directory, &format!("confirm-delete{suffix}"));
            harness.state_mut().explorer.delete_note = None;
            harness.state_mut().reader.plain_headings = true;
            capture(&mut harness, &directory, &format!("note-plain{suffix}"));
            harness.state_mut().reader.plain_headings = false;
        }

        // Creating a folder and a note from the Explorer header.
        harness.state_mut().page = Page::Notes;
        harness.state_mut().explorer.start_folder(None);
        capture(
            &mut harness,
            &directory,
            &format!("explorer-new-folder{suffix}"),
        );
        harness.state_mut().explorer.new_folder = None;
        harness.state_mut().open_note(0);
        capture(
            &mut harness,
            &directory,
            &format!("explorer-new-note{suffix}"),
        );

        // Only create an editable example in a freshly seeded demo workspace.
        if seeded {
            let app = harness.state_mut();
            app.clear_editor();
            app.tabs = Default::default();
            capture(&mut harness, &directory, &format!("tour{suffix}"));
            // Hovering the outline at the page's edge opens its sections.
            let rail = harness
                .ctx
                .memory(|memory| memory.area_rect(egui::Id::new("tour-outline").with("rail")));
            if let Some(rail) = rail {
                harness
                    .input_mut()
                    .events
                    .push(egui::Event::PointerMoved(rail.center()));
                capture(&mut harness, &directory, &format!("tour-outline{suffix}"));
                harness
                    .input_mut()
                    .events
                    .push(egui::Event::PointerMoved(egui::pos2(5., 5.)));
            }
            // Jump to the showcase sections through the outline.

            for (section, name) in [
                ("Text, lists and tasks", "tour-lists"),
                ("A simple curve", "tour-plot"),
                ("Sliders and animation", "tour-sliders"),
                ("Calculus: slope, tangent and area", "tour-calculus"),
                ("Inequalities", "tour-regions"),
                ("Vector fields", "tour-field"),
                ("Surfaces in 3D", "tour-surface"),
                ("Circuits", "tour-circuits"),
                ("Timing diagrams and registers", "tour-wavedrom"),
                ("Flowcharts, sequences and charts", "tour-mermaid"),
                ("CAD parts", "tour-cad"),
                ("Symbols", "tour-symbols"),
                ("Graph an equation", "tour-equation"),
                ("Pieces and limits", "tour-pieces"),
                ("Measurements and best fits", "tour-fit"),
                ("Complex numbers", "tour-complex"),
                ("Matrices", "tour-matrix"),
                ("Heights, slopes and flow", "tour-contours"),
                ("Geometry & force diagrams", "tour-geometry"),
            ] {
                harness.state_mut().open_editor_tour(Some(section));
                for _ in 0..4 {
                    harness.step();
                }
                capture(&mut harness, &directory, &format!("{name}{suffix}"));
            }
            harness.state_mut().start_editor_tour_copy();
            capture(&mut harness, &directory, &format!("tour-edit{suffix}"));
            if suffix.is_empty() {
                harness.set_size(egui::vec2(1920., 1080.));
                capture(&mut harness, &directory, "tour-edit-wide");
            }
        }
    }
}

/// The note page in each preset, its design menu and the plain editor, from a fresh demo
/// workspace.
#[test]
#[ignore = "writes screenshots; run explicitly with FLOWSTATE_SCREENSHOT_DIR"]
fn capture_note_design() {
    let directory =
        PathBuf::from(std::env::var("FLOWSTATE_SCREENSHOT_DIR").expect("output directory"));
    std::fs::create_dir_all(&directory).unwrap();
    for (suffix, size) in sizes(egui::vec2(1400., 1000.), egui::vec2(520., 900.)) {
        let path = directory.join(format!("note-design{suffix}.db"));
        if !path.exists() {
            seed_demo(&path);
            flowstate_storage::Store::open(&path)
                .unwrap()
                .save_note(&flowstate_domain::Note {
                    title: "Node voltages".into(),
                    content: include_str!("../assets/note-showcase.md").into(),
                    tags: "circuits".into(),
                    ..Default::default()
                })
                .unwrap();
        }
        let mut harness = harness(path, size);
        let id = harness
            .state()
            .workspace
            .notes
            .iter()
            .find(|note| note.title == "Node voltages")
            .map(|note| note.id)
            .unwrap();
        let app = harness.state_mut();
        app.page = Page::Notes;
        app.open_note(id);
        for name in [
            "Flow",
            "Manuscript",
            "Exercise book",
            "Lab book",
            "Cornell",
            "Blueprint",
            "Chalkboard",
            "Terminal",
        ] {
            harness.state_mut().apply_note_preset(name);
            let file = name.to_lowercase().replace(' ', "-");
            capture(&mut harness, &directory, &format!("design-{file}{suffix}"));
            if name != "Manuscript" {
                continue;
            }
            harness.state_mut().reader.design_open = true;
            capture(&mut harness, &directory, &format!("design-menu{suffix}"));
            harness.state_mut().reader.design_open = false;
            for (heading, file) in [(1, "queries"), (3, "end")] {
                let block = harness
                    .state_mut()
                    .note_document()
                    .headings()
                    .nth(heading)
                    .map(|(block, _, _)| block);
                harness.state_mut().reader.jump = block;
                capture(&mut harness, &directory, &format!("design-{file}{suffix}"));
            }
            harness.state_mut().start_editing();
            capture(&mut harness, &directory, &format!("design-edit{suffix}"));
            harness.state_mut().toggle_note_editing();
            harness.state_mut().open_page_settings();
            capture(
                &mut harness,
                &directory,
                &format!("design-settings{suffix}"),
            );
            harness.state_mut().page = Page::Notes;
        }
        harness.state_mut().apply_note_preset("Flow");
        harness.step();
    }
}

/// Graphs in a note, on light and on dark paper, and the graph an equation opens.
#[test]
#[ignore = "writes screenshots; run explicitly with FLOWSTATE_SCREENSHOT_DIR"]
fn capture_plots() {
    use egui_kittest::kittest::Queryable as _;
    let directory =
        PathBuf::from(std::env::var("FLOWSTATE_SCREENSHOT_DIR").expect("output directory"));
    std::fs::create_dir_all(&directory).unwrap();
    let notes = [
        (
            "Charging curve",
            "A capacitor charges through a resistor.\n\n$$v = V (1 - e^{-t/(R C)})$$\n\nThe time constant sets the pace.\n",
        ),
        (
            "Curves",
            "```plot\na = 1 from 0 to 3\ny = sin(a*x)\ny = x^2/8 - 1\ny = cos(x)/2\nx from -6 to 6\n```\n\n```plot\nx^2 + y^2 = 9\ny > x\n```\n",
        ),
        (
            "Space",
            "```plot\nz = sin(x)*cos(y)\n```\n\n```plot\ndy/dx = x - y\ny(0) = 1\nx from -3 to 3\n```\n",
        ),
    ];
    for (suffix, size) in sizes(egui::vec2(1400., 1000.), egui::vec2(520., 900.)) {
        let path = directory.join(format!("plots{suffix}.db"));
        if !path.exists() {
            let mut store = flowstate_storage::Store::open(&path).unwrap();
            for (title, content) in notes {
                store
                    .save_note(&flowstate_domain::Note {
                        title: title.into(),
                        content: content.into(),
                        ..Default::default()
                    })
                    .unwrap();
            }
        }
        let mut harness = harness(path, size);
        for (title, _) in notes {
            let app = harness.state_mut();
            let found = app.workspace.notes.iter().find(|note| note.title == title);
            let id = found.unwrap().id;
            app.page = Page::Notes;
            app.open_note(id);
            for preset in ["Flow", "Chalkboard"] {
                harness.state_mut().apply_note_preset(preset);
                harness.run_steps(3);
                if title == "Charging curve"
                    && let Some(link) = harness.query_by_label("Visualize")
                {
                    link.click();
                }
                let file = format!("{title}-{preset}").to_lowercase().replace(' ', "-");
                capture(&mut harness, &directory, &format!("plot-{file}{suffix}"));
            }
        }
    }
}

/// Single-line letters as a pen would write them, in a box one unit wide and high.
fn letter(letter: char) -> &'static [&'static [(f32, f32)]] {
    match letter {
        'a' => &[&[
            (0.75, 0.48),
            (0.4, 0.4),
            (0.12, 0.7),
            (0.35, 1.0),
            (0.72, 0.8),
            (0.75, 0.45),
            (0.78, 0.9),
            (0.95, 1.0),
        ]],
        'c' => &[&[
            (0.85, 0.5),
            (0.5, 0.38),
            (0.15, 0.6),
            (0.2, 0.9),
            (0.55, 1.0),
            (0.9, 0.85),
        ]],
        'e' => &[&[
            (0.15, 0.7),
            (0.78, 0.66),
            (0.7, 0.42),
            (0.35, 0.4),
            (0.12, 0.7),
            (0.35, 1.0),
            (0.85, 0.88),
        ]],
        'h' => &[
            &[(0.12, 0.0), (0.1, 1.0)],
            &[(0.1, 0.66), (0.42, 0.42), (0.7, 0.54), (0.76, 1.0)],
        ],
        'k' => &[
            &[(0.12, 0.0), (0.1, 1.0)],
            &[(0.75, 0.42), (0.14, 0.75)],
            &[(0.3, 0.66), (0.82, 1.0)],
        ],
        'm' => &[&[
            (0.05, 0.44),
            (0.08, 1.0),
            (0.1, 0.6),
            (0.3, 0.42),
            (0.44, 0.58),
            (0.46, 1.0),
            (0.48, 0.6),
            (0.7, 0.42),
            (0.84, 0.58),
            (0.9, 1.0),
        ]],
        'o' => &[&[
            (0.5, 0.4),
            (0.15, 0.6),
            (0.2, 0.92),
            (0.55, 1.0),
            (0.85, 0.75),
            (0.7, 0.45),
            (0.46, 0.4),
        ]],
        'r' => &[&[
            (0.14, 0.42),
            (0.18, 1.0),
            (0.2, 0.64),
            (0.45, 0.42),
            (0.72, 0.46),
        ]],
        's' => &[&[
            (0.75, 0.46),
            (0.4, 0.4),
            (0.22, 0.56),
            (0.5, 0.7),
            (0.74, 0.86),
            (0.45, 1.0),
            (0.14, 0.92),
        ]],
        't' => &[
            &[(0.42, 0.08), (0.4, 0.85), (0.62, 1.0), (0.82, 0.92)],
            &[(0.12, 0.4), (0.76, 0.38)],
        ],
        'u' => &[&[
            (0.12, 0.42),
            (0.16, 0.86),
            (0.42, 1.0),
            (0.7, 0.8),
            (0.74, 0.42),
            (0.76, 0.86),
            (0.92, 1.0),
        ]],
        'A' => &[
            &[(0.02, 1.0), (0.46, 0.0), (0.9, 1.0)],
            &[(0.2, 0.66), (0.74, 0.64)],
        ],
        'I' => &[
            &[(0.5, 0.0), (0.48, 1.0)],
            &[(0.24, 0.0), (0.76, 0.0)],
            &[(0.22, 1.0), (0.76, 1.0)],
        ],
        'R' => &[&[
            (0.14, 1.0),
            (0.12, 0.02),
            (0.6, 0.02),
            (0.78, 0.26),
            (0.5, 0.5),
            (0.18, 0.52),
            (0.84, 1.0),
        ]],
        'V' => &[&[(0.04, 0.02), (0.44, 1.0), (0.9, 0.0)]],
        '1' => &[&[(0.24, 0.22), (0.5, 0.0), (0.5, 1.0)]],
        '2' => &[&[
            (0.16, 0.26),
            (0.42, 0.0),
            (0.76, 0.24),
            (0.52, 0.62),
            (0.12, 1.0),
            (0.86, 0.96),
        ]],
        '3' => &[&[
            (0.18, 0.1),
            (0.55, 0.0),
            (0.74, 0.24),
            (0.4, 0.46),
            (0.78, 0.7),
            (0.5, 1.0),
            (0.12, 0.9),
        ]],
        '6' => &[&[
            (0.7, 0.02),
            (0.26, 0.4),
            (0.18, 0.8),
            (0.5, 1.0),
            (0.78, 0.76),
            (0.5, 0.54),
            (0.22, 0.72),
        ]],
        '=' => &[&[(0.1, 0.46), (0.86, 0.43)], &[(0.12, 0.74), (0.86, 0.71)]],
        '+' => &[&[(0.1, 0.58), (0.86, 0.56)], &[(0.48, 0.22), (0.48, 0.94)]],
        '!' => &[&[(0.42, 0.0), (0.38, 0.7)], &[(0.36, 0.96), (0.4, 1.0)]],
        _ => &[],
    }
}

/// Moves the pointer along `path` with the button held.
fn pull(harness: &mut Harness<'_, App>, path: &[egui::Pos2], hold: usize) {
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    harness.event(egui::Event::PointerMoved(path[0]));
    harness.step();
    harness.event(press(path[0], true));
    harness.step();
    for side in path.windows(2) {
        let steps = (side[0].distance(side[1]) / 7.).ceil().max(1.);
        for step in 1..=steps as u16 {
            let at = side[0].lerp(side[1], f32::from(step) / steps);
            harness.event(egui::Event::PointerMoved(at));
            harness.step();
        }
    }
    for _ in 0..hold {
        harness.step();
    }
    harness.event(press(path[path.len() - 1], false));
    harness.step();
}

fn write(harness: &mut Harness<'_, App>, mut at: egui::Pos2, size: f32, text: &str) {
    for character in text.chars() {
        for stroke in letter(character) {
            let path: Vec<_> = stroke
                .iter()
                .map(|(x, y)| at + egui::vec2(x * 0.62, *y) * size)
                .collect();
            pull(harness, &path, 0);
        }
        at.x += size * if character == ' ' { 0.42 } else { 0.72 };
    }
}

/// Draws on a note with the real tools and captures the page and the tools' menus.
#[test]
#[ignore = "captures handwriting on a note for visual review"]
fn capture_ink() {
    let directory =
        PathBuf::from(std::env::var("FLOWSTATE_SCREENSHOT_DIR").expect("output directory"));
    std::fs::create_dir_all(&directory).unwrap();
    for (suffix, size) in sizes(egui::vec2(1400., 1000.), egui::vec2(520., 900.)) {
        let path = directory.join(format!("ink{suffix}.db"));
        if !path.exists() {
            seed_demo(&path);
            flowstate_storage::Store::open(&path)
                .unwrap()
                .save_note(&flowstate_domain::Note {
                    title: "Node voltages".into(),
                    content: include_str!("../assets/note-showcase.md").into(),
                    tags: "circuits".into(),
                    ..Default::default()
                })
                .unwrap();
        }
        let mut harness = harness_at(path, size, 1. / 60.);
        let id = harness
            .state()
            .workspace
            .notes
            .iter()
            .find(|note| note.title == "Node voltages")
            .map(|note| note.id)
            .unwrap();
        harness.state_mut().page = Page::Notes;
        harness.state_mut().open_note(id);
        harness.state_mut().apply_note_preset("Manuscript");
        capture(&mut harness, &directory, &format!("ink-before{suffix}"));
        harness.state_mut().toggle_annotating();
        for _ in 0..4 {
            harness.step();
        }
        let key = |harness: &mut Harness<'_, App>, key| {
            harness.key_press(key);
            harness.step();
            harness.step();
        };
        // Where things are on the page in this window.
        let wide = suffix.is_empty();
        let (writing, arrow, marker, ring, sticky) = if wide {
            (
                egui::pos2(1110., 326.),
                egui::pos2(1050., 384.),
                [egui::pos2(596., 688.), egui::pos2(712., 688.)],
                egui::pos2(803., 438.),
                egui::pos2(1122., 612.),
            )
        } else {
            (
                egui::pos2(320., 262.),
                egui::pos2(230., 270.),
                [egui::pos2(34., 736.), egui::pos2(150., 736.)],
                egui::pos2(175., 405.),
                egui::pos2(300., 760.),
            )
        };
        write(&mut harness, writing, 26., "R1 + R2");
        write(&mut harness, writing + egui::vec2(0., 36.), 26., "= 3 mA!");
        key(&mut harness, egui::Key::A);
        let tail = writing + egui::vec2(-8., 30.);
        pull(&mut harness, &[tail, tail.lerp(arrow, 0.5), arrow], 0);
        key(&mut harness, egui::Key::H);
        pull(&mut harness, &marker, 40);
        key(&mut harness, egui::Key::P);
        if !wide {
            harness.get_by_label("Options of this tool").click();
            for _ in 0..6 {
                harness.step();
            }
        }
        harness.get_by_label("Red").click();
        harness.step();
        harness.step();
        let ring: Vec<_> = (0..=30_u8)
            .map(|step| {
                let turn = std::f32::consts::TAU * f32::from(step) / 29. - 2.;
                ring + egui::vec2(34., 18.) * egui::Vec2::angled(turn)
            })
            .collect();
        pull(&mut harness, &ring, 0);
        key(&mut harness, egui::Key::N);
        pull(&mut harness, &[sticky], 0);
        harness.event(egui::Event::Text(
            "Ask on Monday: why does the current split like this?".into(),
        ));
        harness.step();
        key(&mut harness, egui::Key::Escape);
        key(&mut harness, egui::Key::P);
        capture(&mut harness, &directory, &format!("ink{suffix}"));
        key(&mut harness, egui::Key::V);
        pull(&mut harness, &[ring[4]], 0);
        capture(&mut harness, &directory, &format!("ink-select{suffix}"));
        key(&mut harness, egui::Key::P);
        harness.get_by_label("Pen (P)").click();
        capture(&mut harness, &directory, &format!("ink-options{suffix}"));
        harness.get_by_label("Pen (P)").click();
        harness.step();
        key(&mut harness, egui::Key::Escape);
        capture(&mut harness, &directory, &format!("ink-read{suffix}"));
    }
}
