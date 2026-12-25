//! What can be done with the marks on a page, from the keyboard or the tools.
use super::*;
use fit::Fit;

impl Annotations {
    pub(super) fn marks(&self) -> &[Arc<Mark>] {
        self.layers
            .get(&self.current)
            .map(|layer| layer.page.marks.as_slice())
            .unwrap_or_default()
    }

    pub(super) fn edit(&mut self, marks: Vec<Arc<Mark>>) {
        if let Some(layer) = self.layers.get_mut(&self.current) {
            layer.edit(marks);
        }
    }

    pub(super) fn add(&mut self, mark: Mark) {
        let mut marks = self.marks().to_vec();
        if marks.len() < MOST_MARKS {
            marks.push(Arc::new(mark));
            self.edit(marks);
        }
    }

    pub(super) fn change_selected(&mut self, fit: Fit) {
        let mut marks = self.marks().to_vec();
        for index in &self.selected {
            if let Some(mark) = marks.get_mut(*index)
                && !mark.locked
            {
                *mark = Arc::new(fit.apply(mark));
            }
        }
        self.edit(marks);
    }

    /// The box around everything selected.
    pub(super) fn selection(&self) -> Option<Rect> {
        let marks = self.marks();
        let bounds = self
            .selected
            .iter()
            .filter_map(|index| marks.get(*index))
            .fold(Rect::NOTHING, |rect, mark| rect.union(mark.bounds()));
        bounds.is_finite().then_some(bounds)
    }

    /// The topmost mark at a point.
    pub(super) fn hit(&self, at: Pos2, near: f32) -> Option<usize> {
        self.marks()
            .iter()
            .rposition(|mark| mark.visible && mark.distance(at) <= near)
    }

    /// Keys that work while drawing and nothing is being typed.
    pub(super) fn keys(&mut self, ui: &egui::Ui) {
        use egui::{Key, Modifiers};
        if self.typing.is_some() || ui.memory(|memory| memory.focused().is_some()) {
            return;
        }
        let command = Modifiers::COMMAND;
        let mut tool = None;
        let (mut undo, mut redo, mut remove, mut all, mut double) =
            (false, false, false, false, false);
        let (mut thicker, mut nudge) = (0_i8, Vec2::ZERO);
        let mut clipboard = Vec::new();
        ui.input_mut(|input| {
            for (key, choice) in [
                (Key::V, Tool::Select),
                (Key::P, Tool::Pen),
                (Key::D, Tool::Pen),
                (Key::H, Tool::Highlighter),
                (Key::E, Tool::Eraser),
                (Key::T, Tool::Text),
                (Key::N, Tool::Sticky),
                (Key::L, Tool::Line),
                (Key::A, Tool::Arrow),
                (Key::R, Tool::Rectangle),
                (Key::O, Tool::Ellipse),
            ] {
                if input.consume_key(Modifiers::NONE, key) {
                    tool = Some(choice);
                }
            }
            redo = input.consume_key(command | Modifiers::SHIFT, Key::Z)
                || input.consume_key(command, Key::Y);
            undo = input.consume_key(command, Key::Z);
            all = input.consume_key(command, Key::A);
            double = input.consume_key(command, Key::D);
            remove = input.consume_key(Modifiers::NONE, Key::Delete)
                || input.consume_key(Modifiers::NONE, Key::Backspace);
            thicker += i8::from(input.consume_key(Modifiers::NONE, Key::CloseBracket));
            thicker -= i8::from(input.consume_key(Modifiers::NONE, Key::OpenBracket));
            if !self.selected.is_empty() {
                // Shift comes first, because a plain arrow matches with Shift held as well.
                for (key, by) in [
                    (Key::ArrowLeft, vec2(-1., 0.)),
                    (Key::ArrowRight, vec2(1., 0.)),
                    (Key::ArrowUp, vec2(0., -1.)),
                    (Key::ArrowDown, vec2(0., 1.)),
                ] {
                    if input.consume_key(Modifiers::SHIFT, key) {
                        nudge += by * 10.;
                    } else if input.consume_key(Modifiers::NONE, key) {
                        nudge += by;
                    }
                }
            }
            input.events.retain(|event| {
                let ours = matches!(
                    event,
                    egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)
                );
                if ours {
                    clipboard.push(event.clone());
                }
                !ours
            });
        });
        if let Some(tool) = tool {
            self.pick(tool);
        }
        if undo || redo {
            self.undo(redo);
        }
        if all {
            self.select_all();
        }
        if double {
            self.duplicate();
        }
        if remove {
            self.remove_selected();
        }
        if thicker != 0 {
            self.resize_tool(f32::from(thicker));
        }
        if nudge != Vec2::ZERO {
            self.change_selected(Fit::moved(nudge));
        }
        for event in clipboard {
            match event {
                egui::Event::Copy => self.copy(ui.ctx()),
                egui::Event::Cut => {
                    self.copy(ui.ctx());
                    self.remove_selected();
                }
                egui::Event::Paste(text) => self.paste(&text),
                _ => {}
            }
        }
    }

    pub(super) fn pick(&mut self, tool: Tool) {
        self.finish_typing();
        if self.kit.tool != tool {
            self.kit.tool = tool;
            self.kit_changed = true;
        }
        if tool.is_shape() {
            self.kit.shape = tool;
        }
        if tool != Tool::Select {
            self.selected.clear();
        }
        self.gesture = Gesture::None;
    }

    pub(super) fn select_all(&mut self) {
        self.pick(Tool::Select);
        self.selected = (0..self.marks().len())
            .filter(|index| self.marks()[*index].visible && !self.marks()[*index].locked)
            .collect();
    }

    pub(super) fn resize_tool(&mut self, step: f32) {
        let kit = &mut self.kit;
        let (value, by, low, high) = match kit.tool {
            Tool::Highlighter => (&mut kit.marker_width, 2., 4., 60.),
            Tool::Eraser => (&mut kit.eraser, 3., 3., 60.),
            Tool::Text => (&mut kit.text, 2., 8., 72.),
            tool if tool.is_shape() => (&mut kit.line, 0.5, 0.5, 24.),
            _ => (&mut kit.pen, 0.5, 0.5, 24.),
        };
        *value = (*value + step * by).clamp(low, high);
        self.kit_changed = true;
    }

    pub(super) fn undo(&mut self, forward: bool) {
        self.selected.clear();
        if let Some(layer) = self.layers.get_mut(&self.current) {
            layer.step(forward);
        }
    }

    pub(super) fn remove_selected(&mut self) {
        let mut index = 0;
        let mut marks = self.marks().to_vec();
        marks.retain(|mark| {
            let gone = self.selected.contains(&index) && !mark.locked;
            index += 1;
            !gone
        });
        self.selected.clear();
        self.edit(marks);
    }

    pub(super) fn duplicate(&mut self) {
        let copies: Vec<Mark> = self
            .selected
            .iter()
            .filter_map(|index| self.marks().get(*index))
            .map(|mark| mark.duplicate(vec2(16., 16.)))
            .collect();
        self.insert(copies);
    }

    /// Adds marks and selects them.
    pub(super) fn insert(&mut self, new: Vec<Mark>) {
        let mut marks = self.marks().to_vec();
        if new.is_empty() || marks.len() + new.len() > MOST_MARKS {
            return;
        }
        let first = marks.len();
        marks.extend(new.into_iter().map(Arc::new));
        self.pick(Tool::Select);
        self.selected = (first..marks.len()).collect();
        self.edit(marks);
    }

    pub(super) fn copy(&self, ctx: &egui::Context) {
        let copied: Vec<Value> = self
            .selected
            .iter()
            .filter_map(|index| self.marks().get(*index))
            .enumerate()
            .map(|(layer, mark)| mark.to_json(layer))
            .collect();
        if !copied.is_empty() {
            ctx.copy_text(json!({ "annotations": copied }).to_string());
        }
    }

    /// Pastes copied ink, or any other text as text on the page.
    pub(super) fn paste(&mut self, text: &str) {
        let copied: Option<Vec<Mark>> =
            serde_json::from_str::<Value>(text).ok().and_then(|value| {
                let marks = value.get("annotations")?.as_array()?;
                Some(
                    marks
                        .iter()
                        .map(|mark| Mark::from_json(mark).duplicate(vec2(16., 16.)))
                        .collect(),
                )
            });
        if let Some(copied) = copied {
            self.insert(copied);
        }
    }
}
