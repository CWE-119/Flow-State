//! Offscreen page captures for side-by-side visual review with the web app.
//!
//! ```sh
//! FOCUSFLOW_SCREENSHOT_DB=/path/to/native.db FOCUSFLOW_SCREENSHOT_DIR=/tmp/shots \
//!   cargo test -p focusflow-desktop --locked capture_pages -- --ignored
//! ```
//!
//! The database is opened directly, so point this at a disposable copy.
use crate::app::{App, Page};
use eframe::egui;
use egui_kittest::Harness;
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
    for _ in 0..6 {
        harness.step();
        std::thread::sleep(Duration::from_millis(20));
    }
    let image = harness.render().expect("render page");
    image
        .save(directory.join(format!("{name}.png")))
        .expect("write screenshot");
}

#[test]
#[ignore = "writes screenshots; run explicitly with FOCUSFLOW_SCREENSHOT_DB and _DIR"]
fn capture_pages() {
    let path = PathBuf::from(std::env::var("FOCUSFLOW_SCREENSHOT_DB").expect("database path"));
    let directory =
        PathBuf::from(std::env::var("FOCUSFLOW_SCREENSHOT_DIR").expect("output directory"));
    std::fs::create_dir_all(&directory).unwrap();
    let note = std::env::var("FOCUSFLOW_SCREENSHOT_NOTE").ok();

    for (suffix, size) in [
        ("", egui::vec2(1280., 880.)),
        ("-narrow", egui::vec2(520., 880.)),
    ] {
        let mut harness = harness(path.clone(), size);
        for (page, name) in [
            (Page::Home, "home"),
            (Page::Notes, "notes"),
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
            egui::Popup::open_id(&harness.ctx, pane.with("latex-popup"));
            capture(&mut harness, &directory, &format!("latex-gallery{suffix}"));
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
    }
}
