//! Pen, mouse and keyboard on the page: what a press, a drag and a key do with each tool.
use super::*;
use draw::{Easel, draw, sticky};
use fit::{Fit, handles, resized};

/// Text being typed straight onto the page.
pub(super) struct Typing {
    /// The mark it replaces, if it was there before.
    pub(super) index: Option<usize>,
    pub(super) at: Pos2,
    pub(super) text: String,
    pub(super) size: f32,
    pub(super) wrap: Option<f32>,
    pub(super) paper: Option<Color32>,
    pub(super) color: Color32,
    pub(super) page_ink: bool,
    pub(super) started: bool,
}

/// A button that went down on the page and is still down.
pub(super) struct Held {
    button: egui::PointerButton,
    from: Pos2,
    /// It closed the menu with the tool's options. If it turns out to be a mere click, that
    /// was all it was for.
    closing: bool,
}

/// What the pointer is doing between a press and its release, in page units.
#[derive(Default)]
pub(super) enum Gesture {
    #[default]
    None,
    Draw {
        points: Vec<Pos2>,
        pressure: Vec<f32>,
        /// Where the pen has been resting, and since when.
        rest: (Pos2, f64),
        ideal: Option<Ideal>,
    },
    Shape {
        from: Pos2,
        to: Pos2,
    },
    Erase {
        last: Pos2,
        marks: Vec<Arc<Mark>>,
    },
    Loop(Vec<Pos2>),
    Move {
        from: Pos2,
        by: Vec2,
    },
    Resize {
        handle: usize,
        start: Rect,
        now: Rect,
    },
    /// A press that will place text when it is let go.
    Place(Pos2),
}

/// Turns page units into points on screen and back.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) origin: Pos2,
    pub(super) scale: f32,
}

impl Place {
    pub(super) fn out(self, point: Pos2, by: f32) -> Pos2 {
        self.origin + (point.to_vec2() + vec2(0., by)) * self.scale
    }

    pub(super) fn back(self, point: Pos2) -> Pos2 {
        ((point - self.origin) / self.scale).to_pos2()
    }

    pub(super) fn rect(self, rect: Rect, by: f32) -> Rect {
        Rect::from_min_max(self.out(rect.min, by), self.out(rect.max, by))
    }
}

impl Annotations {
    /// Draws the ink over the page and, while drawing is on, lets the pointer add to it.
    pub fn show(&mut self, ui: &mut egui::Ui, id: i64, sheet: &Sheet) {
        if id != self.current || !(self.visible || self.editing) {
            return;
        }
        let page_ink = ui.visuals().text_color();
        let Some(layer) = self.layers.get_mut(&id) else {
            return;
        };
        if self.editing && layer.is_blank() {
            layer.width = sheet.width;
            let height = sheet.area.bottom() - sheet.origin.y;
            layer.rest.insert(
                "canvas".into(),
                json!({"width": mark::tenth(sheet.width), "height": mark::tenth(height)}),
            );
        }
        let place = Place {
            origin: sheet.origin,
            scale: layer_scale(layer, sheet.width),
        };
        let page: Vec<Block> = sheet
            .blocks
            .iter()
            .map(|block| Block {
                top: block.top / place.scale,
                ..*block
            })
            .collect();
        let mut moves = layer.moves(&page);
        if self.editing && (layer.page.flow.is_empty() || !moves.is_still()) {
            layer.settle(&page, &moves);
            moves = layer.moves(&page);
        }
        let view = ui.clip_rect();
        let mut easel = Easel {
            painter: ui.painter().with_clip_rect(view),
            under: Vec::new(),
            ink: page_ink,
        };
        let hidden = self.typing.as_ref().and_then(|typing| typing.index);
        let changing = match &self.gesture {
            Gesture::Move { by, .. } => Some(Fit::moved(*by)),
            Gesture::Resize { start, now, .. } => Some(Fit::resized(*start, *now)),
            _ => None,
        };
        let marks: &[Arc<Mark>] = match &self.gesture {
            Gesture::Erase { marks, .. } => marks,
            _ => &layer.page.marks,
        };
        for (index, mark) in marks.iter().enumerate() {
            if !mark.visible || Some(index) == hidden {
                continue;
            }
            let step = moves.at(mark.bounds().center().y);
            if step.hidden {
                continue;
            }
            let by = step.by;
            if let Some(fit) = changing
                && self.selected.contains(&index)
            {
                draw(&mut easel, &fit.apply(mark), place, by);
                continue;
            }
            let reach = mark.width * place.scale + 14.;
            if place.rect(mark.bounds(), by).expand(reach).intersects(view) {
                draw(&mut easel, mark, place, by);
            }
        }
        if self.editing {
            self.interact(ui, id, sheet, place, &mut easel);
        }
        ui.painter().set(sheet.under, egui::Shape::Vec(easel.under));
    }

    fn interact(
        &mut self,
        ui: &mut egui::Ui,
        id: i64,
        sheet: &Sheet,
        place: Place,
        easel: &mut Easel,
    ) {
        // It senses clicks as well, or egui would pass a press near a link or a scroll bar on
        // to them. Strokes start at the press itself, not after egui's drag threshold.
        let response = ui.interact(
            sheet.area,
            egui::Id::new(("page-ink", id)),
            egui::Sense::click_and_drag(),
        );
        self.keys(ui);
        self.selection_box(ui, place);
        let pointer = ui.input(|input| {
            let moves: Vec<Pos2> = input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::PointerMoved(at) => Some(*at),
                    _ => None,
                })
                .collect();
            let force = input.events.iter().rev().find_map(|event| match event {
                egui::Event::Touch { force, .. } => *force,
                _ => None,
            });
            Pointer {
                moves,
                force,
                time: input.time,
                frame: input.stable_dt,
                shift: input.modifiers.shift,
                twice: input
                    .pointer
                    .button_double_clicked(egui::PointerButton::Primary),
            }
        });
        // The middle button drags the page, as in the canvas.
        if response.dragged_by(egui::PointerButton::Middle) {
            ui.scroll_with_delta(vec2(0., response.drag_delta().y));
            return;
        }
        // The right button always rubs out, like the other end of a pencil.
        for (button, rubbing) in [
            (egui::PointerButton::Primary, false),
            (egui::PointerButton::Secondary, true),
        ] {
            let (pressed, down, origin) = ui.input(|input| {
                (
                    input.pointer.button_pressed(button),
                    input.pointer.button_down(button),
                    input.pointer.press_origin(),
                )
            });
            // A quick tap can begin and end within one frame.
            let ours = response.is_pointer_button_down_on() || response.clicked_by(button);
            if pressed
                && ours
                && self.held.is_none()
                && let Some(press) = origin.or(response.interact_pointer_pos())
            {
                if let Some(focused) = ui.memory(|memory| memory.focused()) {
                    ui.memory_mut(|memory| memory.surrender_focus(focused));
                }
                // A click that closes any other menu isn't meant for the page.
                let closing = std::mem::take(&mut self.options_open);
                if closing || !egui::Popup::is_any_open(ui.ctx()) {
                    self.held = Some(Held {
                        button,
                        from: press,
                        closing,
                    });
                    self.press(place, place.back(press), &pointer, rubbing);
                }
            }
            if let Some(held) = &self.held
                && held.button == button
            {
                let still = held.closing
                    && response
                        .interact_pointer_pos()
                        .is_none_or(|at| at.distance(held.from) < 4.);
                let path: Vec<Pos2> = pointer.moves.iter().map(|at| place.back(*at)).collect();
                self.drag(&path, place.scale, &pointer);
                if !down {
                    self.held = None;
                    if still {
                        self.gesture = Gesture::None;
                    }
                    self.release(ui.visuals().text_color(), place, &pointer);
                } else if matches!(self.gesture, Gesture::Draw { .. }) {
                    // The rest that snaps a shape has to be noticed without any movement.
                    ui.ctx().request_repaint_after(Duration::from_millis(60));
                }
            }
        }
        self.preview(ui, place, &response, easel);
        self.type_text(ui, place, sheet);
    }

    fn press(&mut self, place: Place, at: Pos2, pointer: &Pointer, rubbing: bool) {
        if self.typing.is_some() {
            // The first click elsewhere only puts the text down.
            self.finish_typing();
            return;
        }
        let near = NEAR / place.scale;
        let tool = if rubbing { Tool::Eraser } else { self.kit.tool };
        self.gesture = match tool {
            Tool::Pen | Tool::Highlighter => {
                self.selected.clear();
                Gesture::Draw {
                    points: vec![at],
                    pressure: vec![pointer.force.map_or(0.6, share_of_force)],
                    rest: (at, pointer.time),
                    ideal: None,
                }
            }
            Tool::Eraser => {
                self.selected.clear();
                let marks = self.marks().to_vec();
                let mut gesture = Gesture::Erase { last: at, marks };
                rub(
                    &mut gesture,
                    &[at],
                    self.kit.eraser / place.scale,
                    self.kit.whole,
                );
                gesture
            }
            Tool::Text | Tool::Sticky => Gesture::Place(at),
            tool if tool.is_shape() => {
                self.selected.clear();
                Gesture::Shape { from: at, to: at }
            }
            _ => {
                let bounds = self.selection();
                if let Some(bounds) = bounds
                    && let Some(handle) = handles(place.rect(bounds, 0.))
                        .iter()
                        .position(|spot| spot.distance(place.out(at, 0.)) < 9.)
                {
                    Gesture::Resize {
                        handle,
                        start: bounds,
                        now: bounds,
                    }
                } else if bounds.is_some_and(|bounds| bounds.expand(4.).contains(at))
                    && !pointer.shift
                {
                    Gesture::Move {
                        from: at,
                        by: Vec2::ZERO,
                    }
                } else if let Some(index) = self.hit(at, near) {
                    if pointer.shift {
                        if !self.selected.remove(&index) {
                            self.selected.insert(index);
                        }
                    } else {
                        self.selected = BTreeSet::from([index]);
                    }
                    Gesture::Move {
                        from: at,
                        by: Vec2::ZERO,
                    }
                } else {
                    if !pointer.shift {
                        self.selected.clear();
                    }
                    Gesture::Loop(vec![at])
                }
            }
        };
    }

    fn drag(&mut self, path: &[Pos2], scale: f32, pointer: &Pointer) {
        let kit = &self.kit;
        match &mut self.gesture {
            Gesture::Draw {
                points,
                pressure,
                rest,
                ideal,
            } => {
                let Some(&end) = path.last().or(points.last()) else {
                    return;
                };
                if end.distance(rest.0) * scale > 3. {
                    *rest = (end, pointer.time);
                }
                if let Some(shape) = ideal {
                    // A snapped line still follows the pen; other shapes stay put.
                    if let Ideal::Line([from, to]) | Ideal::Arrow([from, to]) = shape
                        && end.distance(*to) * scale > 8.
                    {
                        *to = if pointer.shift {
                            ink::constrained(*from, end)
                        } else {
                            end
                        };
                    }
                    return;
                }
                if pointer.shift {
                    let from = points[0];
                    *points = vec![from, ink::constrained(from, end)];
                    *pressure = vec![1.; 2];
                    return;
                }
                let events = path.len().max(1) as f32;
                for &next in path {
                    let last = points[points.len() - 1];
                    // A little lag takes the shake out of the line.
                    let next = last.lerp(next, 0.62);
                    let moved = next.distance(last);
                    if moved * scale < 0.6 || points.len() >= MOST_POINTS - 1 {
                        continue;
                    }
                    let share = pointer.force.map_or_else(
                        || {
                            let speed = moved * scale * events / (pointer.frame * 1000.).max(1.);
                            (1.3 - speed * 0.34).clamp(0.45, 1.3)
                        },
                        share_of_force,
                    );
                    let before = pressure.last().copied().unwrap_or(share);
                    points.push(next);
                    pressure.push(before + (share - before) * 0.22);
                }
                if kit.snap && pointer.time - rest.1 > HOLD {
                    let mut whole = points.clone();
                    whole.push(end);
                    let read = ink::recognise(&whole);
                    let fits = kit.tool == Tool::Pen || matches!(read, Some(Ideal::Line(_)));
                    *ideal = read.filter(|_| fits);
                    // Try again only after the pen has moved on.
                    rest.1 = f64::INFINITY;
                }
            }
            Gesture::Shape { from, to } => {
                if let Some(&end) = path.last() {
                    *to = match (pointer.shift, kit.tool) {
                        (false, _) => end,
                        (true, Tool::Line | Tool::Arrow) => ink::constrained(*from, end),
                        (true, _) => ink::squared(*from, end),
                    };
                }
            }
            Gesture::Erase { .. } => {
                rub(&mut self.gesture, path, kit.eraser / scale, kit.whole);
            }
            Gesture::Loop(points) => {
                for &next in path {
                    if points
                        .last()
                        .is_none_or(|last| last.distance(next) * scale > 2.)
                        && points.len() < MOST_POINTS
                    {
                        points.push(next);
                    }
                }
            }
            Gesture::Move { from, by } => {
                if let Some(end) = path.last() {
                    *by = *end - *from;
                    if pointer.shift {
                        // Shift keeps it level or upright.
                        if by.x.abs() > by.y.abs() {
                            by.y = 0.;
                        } else {
                            by.x = 0.;
                        }
                    }
                }
            }
            Gesture::Resize { handle, start, now } => {
                if let Some(end) = path.last() {
                    *now = resized(*start, *handle, *end, pointer.shift);
                }
            }
            Gesture::None | Gesture::Place(_) => {}
        }
    }

    fn release(&mut self, page_ink: Color32, place: Place, pointer: &Pointer) {
        let near = NEAR / place.scale;
        let mut marks = self.marks().to_vec();
        match std::mem::take(&mut self.gesture) {
            Gesture::Draw {
                points,
                pressure,
                ideal,
                ..
            } => {
                if ideal.is_none() && self.kit.scribble && self.kit.tool == Tool::Pen {
                    let before = marks.len();
                    if ink::is_scribble(&points) {
                        marks.retain(|mark| !covered(mark, &points, near));
                    }
                    if marks.len() != before {
                        self.edit(marks);
                        return;
                    }
                }
                if let Some(mark) = self.drawn(points, pressure, ideal, page_ink) {
                    self.add(mark);
                }
            }
            Gesture::Shape { from, to } => {
                if from.distance(to) * place.scale > 3.
                    && let Some(mark) = self.shaped(from, to, page_ink)
                {
                    self.add(mark);
                }
            }
            Gesture::Erase { marks, .. } => {
                self.edit(marks);
                if self.kit.back_to_pen && self.kit.tool == Tool::Eraser {
                    self.pick(Tool::Pen);
                }
            }
            Gesture::Loop(points) => {
                let area = mark::around(&points);
                if area.size().length() * place.scale < 5. {
                    return;
                }
                let (freehand, grab) = (self.kit.freehand, self.kit.grab);
                let found = marks.iter().enumerate().filter_map(|(index, mark)| {
                    let samples = mark.samples();
                    let inside = samples
                        .iter()
                        .filter(|point| {
                            if freehand {
                                ink::inside(&points, **point)
                            } else {
                                area.contains(**point)
                            }
                        })
                        .count();
                    (mark.visible && !mark.locked && grab.takes(mark) && inside * 2 > samples.len())
                        .then_some(index)
                });
                let found: Vec<usize> = found.collect();
                self.selected.extend(found);
            }
            Gesture::Move { from, by } => {
                if by.length() * place.scale > 1.5 {
                    self.change_selected(Fit::moved(by));
                } else if pointer.twice {
                    self.edit_text_at(from, near);
                }
            }
            Gesture::Resize { start, now, .. } => {
                if start != now {
                    self.change_selected(Fit::resized(start, now));
                }
            }
            Gesture::Place(at) => {
                if !self.edit_text_at(at, near) {
                    self.start_typing(at, page_ink);
                }
            }
            Gesture::None => {}
        }
    }

    fn color(&self, page_ink: Color32) -> (Color32, bool) {
        match self.kit.color {
            Some(color) => (crate::paper::rgb(color), false),
            None => (page_ink, true),
        }
    }

    fn drawn(
        &self,
        points: Vec<Pos2>,
        pressure: Vec<f32>,
        ideal: Option<Ideal>,
        page_ink: Color32,
    ) -> Option<Mark> {
        let highlighter = self.kit.tool == Tool::Highlighter;
        let (color, own) = if highlighter {
            (crate::paper::rgb(self.kit.marker), false)
        } else {
            self.color(page_ink)
        };
        let width = if highlighter {
            self.kit.marker_width
        } else {
            self.kit.pen
        };
        let stroke = |points, pressure, straight| Shape::Stroke {
            points,
            pressure,
            highlighter,
            straight,
        };
        let shape = match ideal {
            Some(Ideal::Line(ends)) if highlighter => stroke(ends.to_vec(), Vec::new(), true),
            Some(Ideal::Line(ends)) => Shape::Line { ends, arrow: false },
            Some(Ideal::Arrow(ends)) => Shape::Line { ends, arrow: true },
            Some(Ideal::Rect(rect)) => Shape::Rect(rect),
            Some(Ideal::Ellipse { center, radius }) => Shape::Ellipse { center, radius },
            Some(Ideal::Corners(corners)) => stroke(corners, Vec::new(), true),
            None => {
                let shares = if self.kit.fountain && !highlighter {
                    tapered(pressure)
                } else {
                    Vec::new()
                };
                let (points, shares) = ink::simplify(&points, &shares, 0.35);
                stroke(points, shares, false)
            }
        };
        let mut mark = Mark::new(shape, color, width);
        mark.page_ink = own;
        Some(mark)
    }

    fn shaped(&self, from: Pos2, to: Pos2, page_ink: Color32) -> Option<Mark> {
        let bounds = Rect::from_two_pos(from, to);
        let shape = match self.kit.tool {
            Tool::Line | Tool::Arrow => Shape::Line {
                ends: [from, to],
                arrow: self.kit.tool == Tool::Arrow,
            },
            Tool::Rectangle => Shape::Rect(bounds),
            Tool::Ellipse => Shape::Ellipse {
                center: bounds.center(),
                radius: bounds.size() * 0.5,
            },
            _ => return None,
        };
        let (color, own) = self.color(page_ink);
        let mut mark = Mark::new(shape, color, self.kit.line);
        mark.page_ink = own;
        mark.dash = self.kit.dash;
        mark.filled =
            self.kit.filled && matches!(mark.shape, Shape::Rect(_) | Shape::Ellipse { .. });
        Some(mark)
    }

    fn start_typing(&mut self, at: Pos2, page_ink: Color32) {
        self.selected.clear();
        let sticky = self.kit.tool == Tool::Sticky;
        let (color, own) = if sticky {
            (STICKY_INK, false)
        } else {
            self.color(page_ink)
        };
        self.typing = Some(Typing {
            index: None,
            at: if sticky {
                at
            } else {
                // The click is where the text's middle goes, as with a pen.
                at - vec2(0., self.kit.text * 0.7)
            },
            text: String::new(),
            size: if sticky { 14. } else { self.kit.text },
            wrap: sticky.then_some(168.),
            paper: sticky.then(|| crate::paper::rgb(self.kit.sticky)),
            color,
            page_ink: own,
            started: false,
        });
    }

    /// Opens the text at a point for editing.
    fn edit_text_at(&mut self, at: Pos2, near: f32) -> bool {
        let Some(index) = self.hit(at, near) else {
            return false;
        };
        let mark = self.marks()[index].clone();
        let Shape::Text {
            at,
            text,
            size,
            wrap,
            paper,
        } = &mark.shape
        else {
            return false;
        };
        if mark.locked {
            return false;
        }
        self.selected.clear();
        self.gesture = Gesture::None;
        self.typing = Some(Typing {
            index: Some(index),
            at: *at,
            text: text.clone(),
            size: *size,
            wrap: *wrap,
            paper: *paper,
            color: mark.color,
            page_ink: mark.page_ink,
            started: false,
        });
        true
    }

    /// The text field of `typing`, in the text's own place, size and colour.
    fn type_text(&mut self, ui: &mut egui::Ui, place: Place, sheet: &Sheet) {
        let page_ink = ui.visuals().text_color();
        let Some(typing) = &mut self.typing else {
            return;
        };
        let scale = place.scale;
        let padding = if typing.paper.is_some() {
            STICKY_PADDING
        } else {
            0.
        };
        let corner = place.out(typing.at, 0.);
        let font = egui::FontId::proportional(typing.size * scale);
        let color = if typing.page_ink {
            page_ink
        } else {
            typing.color
        };
        let galley = ui.painter().layout(
            typing.text.clone(),
            font.clone(),
            color,
            typing.wrap.map_or(f32::INFINITY, |wrap| wrap * scale),
        );
        let room = (sheet.area.right() - corner.x - 12.).max(60.);
        let width = typing.wrap.map_or_else(
            || (galley.size().x + typing.size * scale * 2.).clamp(90., room.max(90.)),
            |wrap| wrap * scale,
        );
        let height = galley.size().y.max(typing.size * scale * 1.3);
        let text = Rect::from_min_size(corner + Vec2::splat(padding * scale), vec2(width, height));
        if let Some(paper) = typing.paper {
            sticky(ui.painter(), text.expand(padding * scale), paper, scale);
        } else {
            ui.painter().rect_stroke(
                text.expand(3.),
                3.,
                Stroke::new(1_f32, page_ink.gamma_multiply(0.35)),
                egui::StrokeKind::Outside,
            );
        }
        let id = egui::Id::new("page-ink-text");
        let mut field = ui.new_child(egui::UiBuilder::new().max_rect(text).id_salt("ink-text"));
        field.visuals_mut().text_cursor.stroke.color = color;
        let edit = field.add(
            egui::TextEdit::multiline(&mut typing.text)
                .id(id)
                .frame(false)
                .margin(egui::Margin::ZERO)
                .font(font)
                .text_color(color)
                .desired_width(width)
                .desired_rows(1)
                .char_limit(MOST_TEXT),
        );
        if !std::mem::replace(&mut typing.started, true) {
            edit.request_focus();
        } else if edit.lost_focus() {
            self.finish_typing();
        }
    }

    /// The mark being drawn, the eraser's ring and the dot under a hovering pen.
    fn preview(
        &mut self,
        ui: &egui::Ui,
        place: Place,
        response: &egui::Response,
        easel: &mut Easel,
    ) {
        let page_ink = easel.ink;
        let hover = response.hover_pos().or(response.interact_pointer_pos());
        match &self.gesture {
            Gesture::Draw {
                points,
                pressure,
                ideal,
                ..
            } => {
                let drawn = self.drawn(points.clone(), pressure.clone(), ideal.clone(), page_ink);
                if let Some(mark) = drawn {
                    draw(easel, &mark, place, 0.);
                }
            }
            Gesture::Shape { from, to } => {
                if let Some(mark) = self.shaped(*from, *to, page_ink) {
                    draw(easel, &mark, place, 0.);
                }
            }
            Gesture::Loop(points) if points.len() > 1 => {
                let line: Vec<Pos2> = if self.kit.freehand {
                    points
                        .iter()
                        .chain(points.first())
                        .map(|point| place.out(*point, 0.))
                        .collect()
                } else {
                    mark::corners(
                        place.rect(Rect::from_two_pos(points[0], points[points.len() - 1]), 0.),
                    )
                    .to_vec()
                };
                easel.painter.extend(egui::Shape::dashed_line(
                    &line,
                    Stroke::new(1.25_f32, page_ink),
                    5.,
                    4.,
                ));
            }
            _ => {}
        }
        let Some(hover) = hover.filter(|at| ui.clip_rect().contains(*at)) else {
            return;
        };
        if !response.contains_pointer() && self.held.is_none() {
            return;
        }
        let painter = &easel.painter;
        let icon = match self.kit.tool {
            Tool::Pen | Tool::Highlighter => {
                let (color, width) = if self.kit.tool == Tool::Pen {
                    (self.color(page_ink).0, self.kit.pen)
                } else {
                    (
                        crate::paper::rgb(self.kit.marker).gamma_multiply(0.6),
                        self.kit.marker_width,
                    )
                };
                painter.circle_filled(hover, (width * place.scale * 0.5).max(1.5), color);
                egui::CursorIcon::Crosshair
            }
            Tool::Eraser => {
                painter.circle(
                    hover,
                    self.kit.eraser,
                    page_ink.gamma_multiply(0.08),
                    Stroke::new(1.25_f32, page_ink.gamma_multiply(0.7)),
                );
                egui::CursorIcon::None
            }
            Tool::Text => egui::CursorIcon::Text,
            Tool::Select => self.select_cursor(place, hover),
            _ => egui::CursorIcon::Crosshair,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    fn select_cursor(&self, place: Place, hover: Pos2) -> egui::CursorIcon {
        use egui::CursorIcon as Icon;
        let Some(bounds) = self.selection() else {
            return Icon::Crosshair;
        };
        let shown = place.rect(bounds, 0.);
        if let Some(handle) = handles(shown)
            .iter()
            .position(|spot| spot.distance(hover) < 9.)
        {
            return [
                Icon::ResizeNwSe,
                Icon::ResizeVertical,
                Icon::ResizeNeSw,
                Icon::ResizeHorizontal,
            ][handle % 4];
        }
        if shown.expand(4.).contains(hover) {
            Icon::Move
        } else {
            Icon::Crosshair
        }
    }

    fn selection_box(&self, ui: &egui::Ui, place: Place) {
        if self.kit.tool != Tool::Select {
            return;
        }
        let Some(bounds) = self.selection() else {
            return;
        };
        let shown = match &self.gesture {
            Gesture::Move { by, .. } => bounds.translate(*by),
            Gesture::Resize { now, .. } => *now,
            _ => bounds,
        };
        let shown = place.rect(shown, 0.);
        let ink = ui.visuals().text_color();
        let paper = ui.visuals().panel_fill;
        ui.painter().extend(egui::Shape::dashed_line(
            &mark::corners(shown.expand(4.)),
            Stroke::new(1.25_f32, ink.gamma_multiply(0.8)),
            5.,
            4.,
        ));
        for spot in handles(shown) {
            ui.painter().rect(
                Rect::from_center_size(spot, Vec2::splat(8.)),
                2.,
                paper,
                Stroke::new(1.25_f32, ink),
                egui::StrokeKind::Middle,
            );
        }
    }
}

struct Pointer {
    /// Every position since the last frame, on screen.
    moves: Vec<Pos2>,
    /// How hard a pen or finger presses, where the device says so.
    force: Option<f32>,
    time: f64,
    frame: f32,
    shift: bool,
    twice: bool,
}

fn share_of_force(force: f32) -> f32 {
    0.35 + force.clamp(0., 1.) * 1.05
}

/// A fountain pen's line starts and ends thin.
fn tapered(mut pressure: Vec<f32>) -> Vec<f32> {
    let count = pressure.len();
    let taper = 5.min(count / 3);
    for step in 0..taper {
        let share = 0.4 + 0.6 * step as f32 / taper as f32;
        pressure[step] *= share;
        pressure[count - 1 - step] *= share;
    }
    pressure
}

/// Rubs along `path` in a working copy, which is kept when the pointer is let go.
fn rub(gesture: &mut Gesture, path: &[Pos2], radius: f32, whole: bool) {
    let Gesture::Erase { last, marks } = gesture else {
        return;
    };
    let mut line = vec![*last];
    line.extend_from_slice(path);
    let mut left = Vec::with_capacity(marks.len());
    let mut touched = false;
    for mark in marks.iter() {
        match mark.erased(&line, radius, whole) {
            Some(pieces) => {
                touched = true;
                left.extend(pieces.into_iter().map(Arc::new));
            }
            None => left.push(mark.clone()),
        }
    }
    if touched {
        left.truncate(MOST_MARKS);
        *marks = left;
    }
    *last = line[line.len() - 1];
}

/// Whether a scribble goes over most of a mark.
fn covered(mark: &Mark, scribble: &[Pos2], near: f32) -> bool {
    let samples = mark.samples();
    let under = samples
        .iter()
        .filter(|point| ink::distance(scribble, **point) <= near)
        .count();
    mark.visible && !mark.locked && !samples.is_empty() && under * 5 >= samples.len() * 3
}
