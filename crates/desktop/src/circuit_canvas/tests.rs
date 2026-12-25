use super::*;
use ComponentKind::Wire;
use circuitikz::Terminal;

fn editor(source: &str) -> ActiveCircuit {
    ActiveCircuit::open(
        0,
        0..source.len(),
        CircuitDiagram::parse(DiagramKind::Circuitikz, source),
        source,
    )
}

#[test]
fn branch_splits_a_wire_but_crossing_it_does_not() {
    let source = r"\draw (0,0) to[short,-o] (4,0);";
    let mut a = editor(source);
    let mut out = CircuitOutcome::default();
    a.place(Wire, [2., -1.], [2., 1.], false, &mut out);
    assert_eq!(a.diagram.components.len(), 2);
    a.undo(&mut out);
    assert_eq!(a.latex_buffer, source);
    a.place(Wire, [2., 0.], [2., 1.], true, &mut out);
    assert_eq!(a.pending_start, Some([2., 1.]));
    let c = &a.diagram.components;
    assert_eq!(c.len(), 3);
    assert_eq!(c[0].to, c[1].from);
    assert_eq!(c[0].end_terminal, Terminal::Dot);
    assert_eq!(c[1].end_terminal, Terminal::Open);
    let source = a.latex_buffer.clone();
    a.undo(&mut out);
    a.redo(&mut out);
    assert_eq!(a.diagram.components.len(), 3);
    assert_eq!(a.latex_buffer, source);
}

#[test]
fn move_rotate_and_duplicate_preserve_named_gate_pins() {
    let mut a = editor(TEMPLATES[2].source);
    a.selection = Some(Selection::Node(0));
    let mut out = CircuitOutcome::default();
    for turn in [false, true] {
        a.transform([1., 0.5], turn, &mut out);
        let reopened = editor(&a.latex_buffer);
        for pin in reopened.diagram.nodes[0].pin_points() {
            assert!(
                reopened
                    .diagram
                    .components
                    .iter()
                    .any(|c| c.from == pin || c.to == pin),
                "{}",
                a.latex_buffer
            );
        }
        assert!(
            reopened
                .diagram
                .components
                .iter()
                .all(|c| c.from[0] == c.to[0] || c.from[1] == c.to[1])
        );
    }
    a.duplicate(&mut out);
    assert_eq!(a.diagram.nodes[0].name, "my_xor");
    assert!(a.latex_buffer.contains("flowpin"));
    assert_eq!(
        a.diagram
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::XorGate)
            .count(),
        2
    );
}

#[test]
fn drag_starts_on_pressed_pin_and_uses_actual_release_position() {
    use egui::{Event, Modifiers, PointerButton};
    let ctx = egui::Context::default();
    let mut a = editor(r"\draw (0,0) node[xor port] (A) {};");
    a.needs_fit = false;
    a.last_size = Vec2::new(584., 384.);
    a.zoom = 50.;
    a.tool = CircuitTool::Component(Wire);
    let mut out = CircuitOutcome::default();
    let mut frame = |events| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600., 400.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_cad_viewport(ui, &mut a, &mut out, ui.available_size());
                });
            },
        );
    };
    let press = Pos2::new(253., 190.);
    let release = Pos2::new(150., 100.);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![]);
    frame(vec![Event::PointerMoved(press), button(press, true)]);
    frame(vec![Event::PointerMoved(Pos2::new(210., 144.))]);
    frame(vec![Event::PointerMoved(release), button(release, false)]);
    assert_eq!(a.diagram.components.len(), 2);
    assert_eq!(a.diagram.components[0].from, [-0.9, 0.24]);
    assert_eq!(a.diagram.components[0].to, [-3., 0.24]);
    assert_eq!(a.diagram.components[1].to, [-3., 2.]);
    assert!(a.latex_buffer.contains("(A.in 1)"));
}

#[test]
#[ignore = "Requires a GPU or software Vulkan renderer"]
fn capture_circuit() {
    let dir = std::env::var("FLOWSTATE_SCREENSHOT_DIR").unwrap();
    let sample = std::env::var_os("FLOWSTATE_CIRCUIT_SAMPLE")
        .map(|path| std::fs::read_to_string(path).unwrap());
    for width in [980, 650, 420] {
        let mut active = editor(sample.as_deref().unwrap_or(TEMPLATES[3].source));
        if sample.is_none() {
            active.selection = Some(Selection::Component(0));
        }
        active.show_check = true;
        active.needs_fit = true;
        if sample.is_none() && crate::export::has_svg_converter() && width == 980 {
            let svg = active.diagram.to_svg(false).unwrap();
            let path = std::path::Path::new(&dir).join("op-amp.pdf");
            crate::export::PdfSource::DiagramSvg(svg)
                .save(&path)
                .unwrap();
        }
        let mut init = true;
        let mut h = egui_kittest::Harness::builder()
            .with_size(Vec2::new(width as f32, 850.))
            .with_theme(egui::Theme::Light)
            .wgpu()
            .build_ui_state(
                move |ui, state| {
                    if init {
                        crate::theme::install_fonts(ui.ctx());
                        crate::theme::apply(ui.ctx(), crate::theme::themes()[0].palette());
                        init = false;
                    }
                    show_inline_editor(ui, state, &mut CircuitOutcome::default())
                },
                InlineCircuitState {
                    active: Some(active),
                },
            );
        for _ in 0..4 {
            h.step();
        }
        h.fit_contents();
        h.step();
        h.render()
            .unwrap()
            .save(format!("{dir}/canvas-{width}.png"))
            .unwrap();
    }
}

#[test]
fn repeated_nudges_slide_a_single_elbow_and_collapse_it_on_return() {
    let mut a = editor(r"\draw (0,0) node[ground] {}; \draw (0,0) -- (3,0);");
    a.selection = Some(Selection::Node(0));
    for i in [1, 1, 1, -1, -1, -1] {
        a.transform([0., i as f32 * 0.5], false, &mut CircuitOutcome::default());
        assert!(a.diagram.components.len() <= 2);
        assert_eq!(a.diagram.components[0].from, a.diagram.nodes[0].pos);
    }
    assert_eq!(a.diagram.components.len(), 1);
    assert_eq!(a.diagram.components[0].to, [3., 0.]);
}

#[test]
fn off_grid_branch_stays_level_and_endpoint_drag_keeps_terminal() {
    let mut a = editor(r"\draw (3,-1) -- (3,3); \draw (0,0) to[short,-o] (1,0);");
    for zoom in [30., 80., 200.] {
        a.zoom = zoom;
        let target = a.target([3.01, 0.25], Some([0., 0.24]), None);
        assert!(dist(target, [3., 0.24]) < 0.0001);
    }
    let next = wiring::reconnect(&a.diagram, 1, Endpoint::To, [3., 2.], Route::Vertical, true);
    assert_eq!(next.components[1].to, [0., 2.]);
    assert_eq!(next.components[2].end_terminal, Terminal::Open);
    assert_eq!(next.components[0].to, [3., 2.]);
}

#[test]
fn import_validates_source_before_replacing_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.tex");
    std::fs::write(&path, TEMPLATES[2].source).unwrap();
    assert_eq!(import_source(&path).unwrap(), TEMPLATES[2].source);
    for unsafe_text in [
        format!("{}\n```\n", TEMPLATES[2].source),
        "x".repeat(65537),
        "\\unknown".into(),
    ] {
        std::fs::write(&path, unsafe_text).unwrap();
        assert!(import_source(&path).is_err());
    }
}

#[test]
fn reader_templates_open_as_editable_circuits() {
    for (name, source) in crate::circuit::TEMPLATES {
        let a = editor(source);
        assert!(
            a.diagram.raw_lines.is_empty(),
            "{name} could not be edited: {:?}",
            a.diagram.raw_lines
        );
        let canonical = a.diagram.to_latex();
        assert_eq!(
            editor(&canonical).diagram.components,
            a.diagram.components,
            "{name}"
        );
        let svg = crate::circuit::svg(&canonical, [0; 3], [255; 3]).unwrap();
        assert!(svg.contains("<svg"));
    }
}

#[test]
fn overview_keeps_signal_names_and_moves_gate_captions_with_the_device() {
    let mut a = editor(
        r"\draw (0,0) node[and port] (A) {};
        \node[left] at (A.in 1) {\scriptsize a};
        \node[right] at (A.out) {\scriptsize enable};
        \node at (0,0) {\scriptsize AND};
        \node at (3,1) {\scriptsize out};",
    );
    assert!(compact_caption(&a.diagram, &a.diagram.nodes[1]));
    assert!(!compact_caption(&a.diagram, &a.diagram.nodes[2]));
    assert!(compact_caption(&a.diagram, &a.diagram.nodes[3]));
    assert!(!compact_caption(&a.diagram, &a.diagram.nodes[4]));
    a.selection = Some(Selection::Node(0));
    a.transform([1., 1.], false, &mut CircuitOutcome::default());
    let nodes = &a.diagram.nodes;
    assert_eq!(nodes[1].pos, nodes[0].pin_position("in 1").unwrap());
    assert_eq!(nodes[2].pos, nodes[0].pin_position("out").unwrap());
    assert_eq!(nodes[3].pos, nodes[0].pos);
    assert_eq!(nodes[4].pos, [3., 1.]);
}

#[test]
fn empty_boundary_is_selectable_at_its_edges_only() {
    let a = editor(r"\draw[dashed,gray] (-4,-4) rectangle (4,4);");
    assert_eq!(hit_test(&a, [0., 0.]), None);
    assert_eq!(hit_test(&a, [4., 1.]), Some(Selection::Node(0)));
}

#[test]
fn a_group_moves_rotates_and_pastes_as_one_drawing() {
    let source = r"\draw (0,0) to[R=$1k$] (2,0) to[zD] (4,0) -- (6,0) -- (6,3);";
    let mut a = editor(source);
    let mut out = CircuitOutcome::default();
    a.pick_all(a.within([-0.5, -0.5], [4.5, 0.5]));
    assert_eq!(a.selected().len(), 2);
    a.transform([0., 1.], false, &mut out);
    let c = &a.diagram.components;
    assert_eq!((c[0].from, c[1].to), ([0., 1.], [4., 1.]));
    // The free wire followed the group and stayed orthogonal, up to the untouched corner.
    let wires: Vec<_> = c.iter().filter(|c| c.kind == Wire).collect();
    assert!(wires.iter().any(|w| w.from == [4., 1.]));
    assert!(
        wires
            .iter()
            .all(|w| w.from[0] == w.to[0] || w.from[1] == w.to[1])
    );
    assert!(wires.iter().any(|w| w.to == [6., 3.]));

    a.transform([0., 0.], true, &mut out);
    let c = &a.diagram.components;
    assert_eq!(c[0].to, c[1].from, "parts in a group stay joined");
    assert_eq!(c[0].from[0], c[0].to[0]);

    let copied = a.fragment().to_latex();
    let before = a.diagram.element_count();
    a.pointer = Some([10., 10.]);
    a.paste(&copied, &mut out);
    assert_eq!(a.diagram.element_count(), before + 2);
    assert_eq!(a.selected().len(), 2);
    assert!(a.latex_buffer.contains("to[zD]"));
    a.paste("just some words", &mut out);
    assert_eq!(a.diagram.element_count(), before + 2);
    delete_selected(&mut a, &mut out);
    assert_eq!(a.diagram.element_count(), before);
    a.undo(&mut out);
    assert_eq!(a.diagram.element_count(), before + 2);
}

#[test]
fn dragging_a_box_selects_and_shift_extends() {
    use egui::{Event, Modifiers, PointerButton};
    let ctx = egui::Context::default();
    let mut a = editor(r"\draw (-3,0) to[R] (-1,0); \draw (1,0) to[C] (3,0);");
    a.needs_fit = false;
    a.last_size = Vec2::new(584., 384.);
    a.zoom = 50.;
    let mut out = CircuitOutcome::default();
    let mut drag = |a: &mut ActiveCircuit, from: Pos2, to: Pos2, modifiers: Modifiers| {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        };
        for events in [
            vec![],
            vec![Event::PointerMoved(from), button(from, true)],
            vec![Event::PointerMoved(from.lerp(to, 0.5))],
            vec![Event::PointerMoved(to), button(to, false)],
        ] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600., 400.))),
                    modifiers,
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show_cad_viewport(ui, a, &mut out, ui.available_size());
                    });
                },
            );
        }
    };
    drag(
        &mut a,
        Pos2::new(130., 160.),
        Pos2::new(270., 240.),
        Modifiers::NONE,
    );
    assert_eq!(a.selected(), [Selection::Component(0)]);
    drag(
        &mut a,
        Pos2::new(330., 160.),
        Pos2::new(470., 240.),
        Modifiers::SHIFT,
    );
    assert_eq!(a.selected().len(), 2);
    assert!(a.drag.is_none() && !a.dirty_since_open);
}
