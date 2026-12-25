use super::*;
use crate::app::Page;
use eframe::egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::{Harness, kittest::Queryable};
use flowstate_domain::Note;
use flowstate_storage::Store;

struct Desk {
    app: Harness<'static, App>,
    path: std::path::PathBuf,
    id: i64,
    _dir: tempfile::TempDir,
}

impl Desk {
    /// An open note, ready to be drawn on.
    fn new(content: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ink.db");
        let note = Store::open(&path)
            .unwrap()
            .save_note(&Note {
                title: "Waves".into(),
                content: content.into(),
                ..Default::default()
            })
            .unwrap();
        let db = path.clone();
        let app = Harness::builder()
            .with_size(vec2(1100., 760.))
            .build_eframe(|cc| App::new(cc, db));
        let mut desk = Self {
            app,
            path,
            id: note.id,
            _dir: dir,
        };
        desk.wait(|app| app.ready);
        desk.app.state_mut().page = Page::Notes;
        desk.app.state_mut().open_note(note.id);
        desk.wait(|app| app.has_editor && app.annotations.layers.contains_key(&note.id));
        desk.app.state_mut().toggle_annotating();
        desk.app.step();
        assert!(desk.app.state().annotations.editing);
        desk
    }

    fn wait(&mut self, done: impl Fn(&App) -> bool) {
        let start = Instant::now();
        while !done(self.app.state()) {
            assert!(start.elapsed() < Duration::from_secs(10));
            self.app.step();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn marks(&self) -> Vec<Arc<Mark>> {
        self.app.state().annotations.marks().to_vec()
    }

    fn drag(&mut self, button: PointerButton, points: &[Pos2], hold: usize) {
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.app.event(Event::PointerMoved(points[0]));
        self.app.step();
        self.app.event(press(points[0], true));
        self.app.step();
        for point in &points[1..] {
            self.app.event(Event::PointerMoved(*point));
            self.app.step();
        }
        for _ in 0..hold {
            self.app.step();
        }
        self.app.event(press(points[points.len() - 1], false));
        self.app.step();
        self.app.step();
    }

    fn draw(&mut self, points: &[Pos2]) {
        self.drag(PointerButton::Primary, points, 0);
    }

    fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.app.key_press_modifiers(modifiers, key);
        self.app.step();
        self.app.step();
    }
}

fn wave(from: Pos2) -> Vec<Pos2> {
    (0..24_u8)
        .map(|step| {
            let step = f32::from(step);
            from + vec2(step * 6., 14. * (step * 0.7).sin())
        })
        .collect()
}

#[test]
fn a_stroke_is_drawn_saved_undone_and_drawn_again() {
    let mut desk = Desk::new("First paragraph.\n\nSecond paragraph.");
    desk.draw(&wave(pos2(420., 420.)));
    let marks = desk.marks();
    assert_eq!(marks.len(), 1);
    assert!(marks[0].is_ink() && marks[0].page_ink);
    assert!((marks[0].bounds().width() - 138.).abs() < 6.);

    // It reaches the workspace by itself once the pen rests.
    let changed = desk.app.state().annotations.layers[&desk.id].changed;
    assert_eq!(changed, 1);
    desk.wait(|app| !app.annotations.dirty() && !app.annotations.pending());
    let stored = Store::open(&desk.path)
        .unwrap()
        .annotations(desk.id)
        .unwrap();
    let (_, layer) = stored.unwrap();
    assert_eq!(layer["annotations"].as_array().unwrap().len(), 1);
    assert_eq!(layer["annotations"][0]["type"], "stroke");
    assert!(layer["canvas"]["width"].as_f64().unwrap() > 300.);
    assert_eq!(layer["flow"].as_array().unwrap().len(), 2);

    desk.key(Modifiers::COMMAND, Key::Z);
    assert!(desk.marks().is_empty());
    desk.key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(desk.marks().len(), 1);
    desk.key(Modifiers::NONE, Key::Escape);
    assert!(!desk.app.state().annotations.editing);
}

#[test]
fn the_margins_and_the_space_below_the_text_take_ink_too() {
    let mut desk = Desk::new("One line.");
    let view = desk.app.ctx.content_rect();
    desk.draw(&wave(pos2(view.left() + 290., 400.)));
    desk.draw(&wave(pos2(500., view.bottom() - 70.)));
    let marks = desk.marks();
    assert_eq!(marks.len(), 2, "{view:?}");
    assert!(marks[0].bounds().left() < 0., "in the left margin");
    assert!(marks[1].bounds().top() > 200., "far below the line");
}

#[test]
fn text_is_typed_straight_onto_the_page() {
    let mut desk = Desk::new("Text.");
    desk.key(Modifiers::NONE, Key::T);
    desk.draw(&[pos2(500., 500.)]);
    assert!(desk.app.state().annotations.typing.is_some());
    desk.app.event(Event::Text("λ = v / f".into()));
    desk.app.step();
    // Letters go into the text now, not to the tools.
    desk.app.event(Event::Text("p".into()));
    desk.app.key_press(Key::P);
    desk.app.step();
    assert_eq!(desk.app.state().annotations.kit.tool, Tool::Text);
    desk.key(Modifiers::NONE, Key::Escape);
    let marks = desk.marks();
    assert!(
        matches!(&marks[0].shape, Shape::Text { text, .. } if text == "λ = v / fp"),
        "{:?}",
        marks[0].shape
    );

    // Clicking it again opens it, and emptying it removes it.
    let place = desk.marks()[0].bounds().center();
    let origin = pos2(500., 500.) - (marks[0].bounds().left_center() - Pos2::ZERO);
    desk.draw(&[origin + place.to_vec2()]);
    assert!(desk.app.state().annotations.typing.is_some());
    desk.app
        .state_mut()
        .annotations
        .typing
        .as_mut()
        .unwrap()
        .text = String::new();
    desk.key(Modifiers::NONE, Key::Escape);
    assert!(desk.marks().is_empty());
}

#[test]
fn holding_the_pen_still_makes_a_clean_line() {
    let mut desk = Desk::new("Text.");
    let rough: Vec<Pos2> = (0..20_u8)
        .map(|step| {
            let step = f32::from(step);
            pos2(420. + step * 10., 480. + 2. * (step * 1.3).sin())
        })
        .collect();
    desk.drag(PointerButton::Primary, &rough, 4);
    let marks = desk.marks();
    let Shape::Line { ends, arrow: false } = marks[0].shape else {
        panic!("{:?}", marks[0].shape);
    };
    assert!((ends[0].y - ends[1].y).abs() < 0.1, "{ends:?}");
}

#[test]
fn the_right_button_rubs_out_only_what_it_touches() {
    let mut desk = Desk::new("Text.");
    let line = |y: f32| -> Vec<Pos2> {
        (0..20_u8)
            .map(|x| pos2(420. + f32::from(x) * 12., y))
            .collect()
    };
    desk.draw(&line(480.));
    desk.draw(&line(560.));
    assert_eq!(desk.marks().len(), 2);
    let across = [pos2(530., 440.), pos2(530., 470.), pos2(530., 500.)];
    desk.drag(PointerButton::Secondary, &across, 0);
    // The first line is in two pieces now, the second one is untouched.
    assert_eq!(desk.marks().len(), 3);
    assert_eq!(desk.app.state().annotations.kit.tool, Tool::Pen);
    desk.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(desk.marks().len(), 2);
}

#[test]
fn selected_ink_moves_copies_and_disappears() {
    let mut desk = Desk::new("Text.");
    desk.key(Modifiers::NONE, Key::R);
    desk.draw(&[pos2(450., 450.), pos2(500., 500.), pos2(550., 520.)]);
    assert!(matches!(desk.marks()[0].shape, Shape::Rect(_)));
    desk.key(Modifiers::NONE, Key::V);
    // On the outline, then a drag from there.
    desk.draw(&[pos2(450., 480.)]);
    assert_eq!(desk.app.state().annotations.selected.len(), 1);
    let before = desk.marks()[0].bounds();
    desk.draw(&[pos2(480., 480.), pos2(500., 500.), pos2(510., 520.)]);
    let moved = desk.marks()[0].bounds();
    assert!(
        (moved.min - before.min - vec2(30., 40.)).length() < 1.,
        "{moved:?}"
    );
    desk.key(Modifiers::NONE, Key::ArrowRight);
    desk.key(Modifiers::SHIFT, Key::ArrowDown);
    let nudged = desk.marks()[0].bounds();
    assert!((nudged.min - moved.min - vec2(1., 10.)).length() < 0.1);
    desk.key(Modifiers::COMMAND, Key::D);
    assert_eq!(desk.marks().len(), 2);
    desk.key(Modifiers::NONE, Key::Delete);
    assert_eq!(desk.marks().len(), 1);
    // The corner handle makes it bigger and leaves the opposite corner alone.
    desk.key(Modifiers::COMMAND, Key::A);
    let small = desk.marks()[0].bounds();
    let corner = pos2(550., 520.) + vec2(31., 50.);
    desk.draw(&[corner, corner + vec2(20., 10.), corner + vec2(50., 35.)]);
    let big = desk.marks()[0].bounds();
    assert!((big.min - small.min).length() < 1.);
    assert!(big.width() > small.width() * 1.3, "{small:?} {big:?}");
}

#[test]
fn ink_stays_beside_its_paragraph_when_the_note_changes() {
    let mut desk = Desk::new("First paragraph.\n\nSecond paragraph.\n\nThird paragraph.");
    desk.draw(&wave(pos2(420., 420.)));
    let id = desk.id;
    desk.key(Modifiers::NONE, Key::Escape);
    let app = desk.app.state_mut();
    app.editor.content = format!("A new start.\n\nAnd more.\n\n{}", app.editor.content);
    app.changed();
    desk.app.step();
    desk.app.step();
    let layer = &desk.app.state().annotations.layers[&id];
    let (_, moves) = layer.placed.as_ref().unwrap();
    let bounds = layer.page.marks[0].bounds();
    let step = moves.at(bounds.center().y);
    assert!(step.by > 30. && !step.hidden, "{step:?}");

    // Drawing again takes the new place as the ink's own.
    desk.app.state_mut().toggle_annotating();
    desk.app.step();
    desk.app.step();
    let now = desk.marks()[0].bounds();
    assert!((now.top() - bounds.top() - step.by).abs() < 0.2);
}

#[test]
fn the_strip_offers_every_tool_and_finishes() {
    let mut desk = Desk::new("Text.");
    for tool in [
        "Select (V)",
        "Highlighter (H)",
        "Eraser (E)",
        "Text (T)",
        "Sticky note (N)",
        "Shapes (L, A, R, O)",
        "Pen (P)",
    ] {
        desk.app.get_by_label(tool).click();
        desk.app.step();
        desk.app.step();
    }
    assert_eq!(desk.app.state().annotations.kit.tool, Tool::Pen);
    desk.app.get_by_label("Red").click();
    desk.app.step();
    desk.app.step();
    desk.draw(&wave(pos2(420., 420.)));
    assert_eq!(desk.marks()[0].color, Color32::from_rgb(214, 54, 48));
    // Editing the text puts the pen away.
    desk.app.state_mut().toggle_note_editing();
    desk.app.step();
    assert!(!desk.app.state().annotations.editing && desk.app.state().reader.editing);
}
