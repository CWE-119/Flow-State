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
    let mut harness = Harness::builder()
        .with_size(size)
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

    for (suffix, size) in [
        ("", egui::vec2(1280., 880.)),
        ("-narrow", egui::vec2(520., 880.)),
    ] {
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
        harness.state_mut().handwriting.open = true;
        capture(&mut harness, &directory, &format!("handwriting{suffix}"));
        harness.state_mut().handwriting.open = false;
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
