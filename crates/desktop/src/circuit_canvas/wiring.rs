//! Geometry shared by the pointer preview, placement and editing gestures.
use super::*;
use circuitikz::Terminal;

type Point = [f32; 2];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    Direct,
    Horizontal,
    Vertical,
}

impl Route {
    pub(super) fn segments(self, kind: ComponentKind, a: Point, b: Point) -> Vec<CircuitComponent> {
        if same(a, b) {
            return vec![];
        }
        if kind == ComponentKind::Wire && self != Self::Direct && a[0] != b[0] && a[1] != b[1] {
            let elbow = if self == Self::Horizontal {
                [b[0], a[1]]
            } else {
                [a[0], b[1]]
            };
            if !same(a, elbow) && !same(elbow, b) {
                return vec![
                    CircuitComponent::new(kind, a, elbow),
                    CircuitComponent::new(kind, elbow, b),
                ];
            }
        }
        vec![CircuitComponent::new(kind, a, b)]
    }
}

fn same(a: Point, b: Point) -> bool {
    dist(a, b) < 0.0001
}

fn projection(p: Point, a: Point, b: Point) -> Option<Point> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy);
    (0.0 < t && t < 1.0).then_some([a[0] + t * dx, a[1] + t * dy])
}

impl ActiveCircuit {
    pub(super) fn target(&self, world: Point, origin: Option<Point>, skip: Option<usize>) -> Point {
        self.target_in(&self.diagram, world, origin, skip)
    }

    pub(super) fn target_in(
        &self,
        diagram: &CircuitDiagram,
        world: Point,
        origin: Option<Point>,
        skip: Option<usize>,
    ) -> Point {
        let grid = if self.snap_grid {
            self.grid.snap(world, self.grid_step)
        } else {
            world.map(|x| (x.clamp(-200., 200.) * 100.).round() / 100.)
        };
        let mut point = grid;
        if self.snap_pins
            && let Some(a) = origin
        {
            for i in 0..2 {
                if (a[i] - world[i]).abs() * self.zoom <= 6. {
                    point[i] = a[i];
                }
            }
        }
        if self.snap_pins {
            let points = diagram
                .nodes
                .iter()
                .filter(|n| n.kind != NodeKind::Text)
                .flat_map(CircuitNode::pin_points)
                .chain(
                    diagram
                        .components
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| Some(*i) != skip)
                        .flat_map(|(_, c)| [c.from, c.to]),
                );
            if let Some(p) = points
                .filter(|p| dist(world, *p) * self.zoom <= 10.)
                .min_by(|a, b| dist(world, *a).total_cmp(&dist(world, *b)))
            {
                return p;
            }
            // Snap along the wire, preserving its off-grid transverse coordinate.
            if let Some(p) = diagram
                .components
                .iter()
                .enumerate()
                .filter(|(i, c)| Some(*i) != skip && c.kind == ComponentKind::Wire)
                .filter_map(|(_, c)| {
                    let near = projection(world, c.from, c.to)?;
                    if dist(world, near) * self.zoom > 7. {
                        return None;
                    }
                    let snapped = projection(point, c.from, c.to).unwrap_or(near);
                    Some((dist(world, near), snapped))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
            {
                return p.1;
            }
        }
        point
    }

    pub(super) fn place(
        &mut self,
        kind: ComponentKind,
        from: Point,
        to: Point,
        chain: bool,
        outcome: &mut CircuitOutcome,
    ) {
        let parts = self.route.segments(kind, from, to);
        if parts.is_empty() {
            self.pending_start = Some(from);
            return;
        }
        let mut next = self.diagram.clone();
        if self.snap_pins && (kind == ComponentKind::Wire || kind.is_circuit_only()) {
            split_wire(&mut next, from);
            split_wire(&mut next, to);
        }
        for part in parts {
            if kind == ComponentKind::Wire
                && next.components.iter().any(|c| {
                    c.kind == kind
                        && ((same(c.from, part.from) && same(c.to, part.to))
                            || (same(c.from, part.to) && same(c.to, part.from)))
                })
            {
                outcome.status = Some(("Wire already exists".into(), false));
                return;
            }
            next.components.push(part);
        }
        if self.commit_diagram(next, outcome) {
            self.pick(Some(Selection::Component(
                self.diagram.components.len() - 1,
            )));
            self.pending_start = chain.then_some(to);
        }
    }

    pub(super) fn commit_diagram(
        &mut self,
        mut next: CircuitDiagram,
        outcome: &mut CircuitOutcome,
    ) -> bool {
        if next == self.diagram {
            return false;
        }
        let invalid = |p: Point| {
            p.iter()
                .any(|v| !v.is_finite() || v.abs() > circuitikz::MAX_COORD)
        };
        if next.nodes.iter().any(|n| invalid(n.pos))
            || next
                .components
                .iter()
                .any(|c| invalid(c.from) || invalid(c.to))
        {
            outcome.status = Some(("Keep the diagram within ±200 units".into(), true));
            return false;
        }
        // Remove only leads collapsed by this edit. Keep the selection on
        // the same part if a lead before it disappears.
        let mut removed = Vec::new();
        if next.components.len() >= self.diagram.components.len() {
            let mut idx = 0;
            next.components.retain(|c| {
                let old = self.diagram.components.get(idx);
                let collapsed = c.kind == ComponentKind::Wire
                    && same(c.from, c.to)
                    && old.is_some_and(|o| o.kind == ComponentKind::Wire && !same(o.from, o.to));
                if collapsed {
                    removed.push(idx);
                }
                idx += 1;
                !collapsed
            });
        }
        if next.element_count() > MAX_ELEMENTS
            || next.to_latex().len() > circuitikz::MAX_DIAGRAM_BYTES
        {
            outcome.status = Some(("Diagram too large to save safely".into(), true));
            return false;
        }
        self.push_undo();
        self.diagram = next;
        let mut selected = self.selected();
        selected.retain(|item| !matches!(item, Selection::Component(i) if removed.contains(i)));
        for item in &mut selected {
            if let Selection::Component(i) = item {
                *i -= removed.iter().filter(|gone| **gone < *i).count();
            }
        }
        self.pick_all(selected);
        self.validate_selection();
        self.sync_latex_and_emit(outcome);
        true
    }
}

// A branch creates a real shared endpoint. A crossing without a click stays disconnected.
pub(super) fn split_wire(diagram: &mut CircuitDiagram, point: Point) {
    let Some(c) = diagram.components.iter_mut().find(|c| {
        c.kind == ComponentKind::Wire
            && !same(point, c.from)
            && !same(point, c.to)
            && projection(point, c.from, c.to).is_some_and(|p| same(p, point))
    }) else {
        return;
    };
    let mut tail = CircuitComponent::new(ComponentKind::Wire, point, c.to);
    tail.end_terminal = c.end_terminal;
    c.to = point;
    c.end_terminal = Terminal::Dot;
    diagram.components.push(tail);
}

pub(super) fn reconnect(
    base: &CircuitDiagram,
    i: usize,
    end: Endpoint,
    target: Point,
    route: Route,
    split: bool,
) -> CircuitDiagram {
    let mut next = base.clone();
    let c = &mut next.components[i];
    let (a, b) = match end {
        Endpoint::From => (target, c.to),
        Endpoint::To => (c.from, target),
    };
    if same(a, b) || (same(c.from, a) && same(c.to, b)) {
        return next;
    }
    let mut parts = route.segments(c.kind, a, b);
    c.from = a;
    c.to = parts[0].to;
    if parts.len() == 2 {
        let mut tail = parts.pop().unwrap();
        tail.end_terminal = c.end_terminal;
        c.end_terminal = Terminal::None;
        next.components.push(tail);
    }
    if split {
        split_wire(&mut next, target);
    }
    next
}

/// Moves or rotates the selected parts together and keeps the wires attached to them.
pub(super) fn move_all(
    base: &CircuitDiagram,
    selected: &[Selection],
    delta: Point,
    rotate: bool,
    connected: bool,
) -> CircuitDiagram {
    let mut next = base.clone();
    let is_selected = |item: Selection| selected.contains(&item);
    // One part turns around its own middle; a group turns around a shared grid point.
    let pivot = match *selected {
        [Selection::Node(i)] => base.nodes[i].pos,
        [Selection::Component(i)] => {
            let c = &base.components[i];
            [(c.from[0] + c.to[0]) / 2., (c.from[1] + c.to[1]) / 2.]
        }
        _ => {
            let mut part = CircuitDiagram::empty(base.kind);
            for item in selected {
                match *item {
                    Selection::Component(i) => part.components.push(base.components[i].clone()),
                    Selection::Node(i) => part.nodes.push(base.nodes[i].clone()),
                }
            }
            let (min, max) = part.bounds();
            snap_point([(min[0] + max[0]) / 2., (min[1] + max[1]) / 2.], 0.5)
        }
    };
    let place = |p: Point| {
        if rotate {
            [pivot[0] - (p[1] - pivot[1]), pivot[1] + (p[0] - pivot[0])]
        } else {
            [p[0] + delta[0], p[1] + delta[1]]
        }
    };
    let mut changes: Vec<(Point, Point)> = Vec::new();
    for item in selected {
        match *item {
            Selection::Node(i) => {
                let node = &mut next.nodes[i];
                let before = node.pin_points();
                node.pos = place(node.pos);
                if rotate {
                    node.rotation = (node.rotation + 90).rem_euclid(360);
                    if let Some(circuitikz::Outline::Rectangle { size, .. }) = &mut node.outline {
                        size.swap(0, 1);
                    }
                }
                if node.kind != NodeKind::Text {
                    changes.extend(before.into_iter().zip(node.pin_points()));
                }
            }
            Selection::Component(i) => {
                let c = &mut next.components[i];
                let (a, b) = (c.from, c.to);
                c.from = place(a);
                c.to = place(b);
                changes.extend([(a, c.from), (b, c.to)]);
            }
        }
    }
    let mut unique: Vec<(Point, Point)> = Vec::new();
    for change in changes {
        if !unique.iter().any(|(old, _)| same(*old, change.0)) {
            unique.push(change);
        }
    }
    let mut changes = unique;
    if !connected || changes.is_empty() {
        return next;
    }
    for item in selected {
        let Selection::Node(i) = *item else { continue };
        if !base.nodes[i].kind.is_logic_gate() {
            continue;
        }
        let center = base.nodes[i].pos;
        let new_center = next.nodes[i].pos;
        for (j, caption) in next.nodes.iter_mut().enumerate() {
            if !caption.is_caption() || is_selected(Selection::Node(j)) {
                continue;
            }
            if same(caption.pos, center) {
                caption.pos = new_center;
            } else if let Some((_, pin)) = changes.iter().find(|(old, _)| same(caption.pos, *old)) {
                caption.pos = *pin;
            }
        }
    }
    // Only adjust ends which were attached when the gesture began. A wire swept
    // over another pin mid-drag must never pick it up.
    // Slide a free elbow along its other leg instead of adding a new bend
    // for every nudge. Never slide a branch, terminal or anchored corner.
    let mut corners = Vec::new();
    for (i, c) in base.components.iter().enumerate() {
        if is_selected(Selection::Component(i)) || c.kind != ComponentKind::Wire {
            continue;
        }
        for (p, q, terminal) in [
            (c.from, c.to, c.end_terminal),
            (c.to, c.from, c.start_terminal),
        ] {
            if terminal != Terminal::None || changes.iter().any(|(a, _)| same(*a, q)) {
                continue;
            }
            let Some((_, end)) = changes.iter().find(|(a, _)| same(*a, p)) else {
                continue;
            };
            if base
                .nodes
                .iter()
                .any(|n| n.pin_points().iter().any(|pin| same(*pin, q)))
            {
                continue;
            }
            let mut neighbors = base
                .components
                .iter()
                .enumerate()
                .filter(|(j, w)| *j != i && (same(w.from, q) || same(w.to, q)));
            let Some((_, w)) = neighbors.next() else {
                continue;
            };
            if neighbors.next().is_some() || w.kind != ComponentKind::Wire {
                continue;
            }
            let (far, other_terminal) = if same(w.from, q) {
                (w.to, w.start_terminal)
            } else {
                (w.from, w.end_terminal)
            };
            if other_terminal != Terminal::None || changes.iter().any(|(a, _)| same(*a, far)) {
                continue;
            }
            if p[0] == q[0] && q[1] == far[1] {
                corners.push((q, [end[0], q[1]]));
            } else if p[1] == q[1] && q[0] == far[0] {
                corners.push((q, [q[0], end[1]]));
            }
        }
    }
    changes.extend(corners);
    let moved = |p: Point| {
        changes
            .iter()
            .find(|(old, _)| same(*old, p))
            .map(|(_, new)| *new)
    };
    let mut extra = Vec::new();
    for (i, c) in next.components.iter_mut().enumerate() {
        if is_selected(Selection::Component(i)) || c.kind != ComponentKind::Wire {
            continue;
        }
        let (a, b) = (c.from, c.to);
        let (na, nb) = (moved(a), moved(b));
        if na.is_none() && nb.is_none() {
            continue;
        }
        c.from = na.unwrap_or(a);
        c.to = nb.unwrap_or(b);
        if (a[0] == b[0] || a[1] == b[1]) && c.from[0] != c.to[0] && c.from[1] != c.to[1] {
            let first_horizontal = (a[1] == b[1]) == na.is_some();
            let elbow = if first_horizontal {
                [c.to[0], c.from[1]]
            } else {
                [c.from[0], c.to[1]]
            };
            let mut tail = CircuitComponent::new(ComponentKind::Wire, elbow, c.to);
            tail.end_terminal = c.end_terminal;
            c.to = elbow;
            c.end_terminal = Terminal::None;
            extra.push(tail);
        }
    }
    // Components or pins in direct contact stay fixed. Bridge the space opened
    // by moving one of them instead of stretching a resistor or another symbol.
    for (a, b) in changes {
        let fixed = base.components.iter().enumerate().any(|(i, c)| {
            !is_selected(Selection::Component(i))
                && c.kind != ComponentKind::Wire
                && (same(a, c.from) || same(a, c.to))
        }) || base.nodes.iter().enumerate().any(|(i, n)| {
            !is_selected(Selection::Node(i))
                && n.kind != NodeKind::Text
                && n.pin_points().iter().any(|p| same(*p, a))
        });
        if fixed {
            extra.extend(Route::Horizontal.segments(ComponentKind::Wire, a, b));
        }
    }
    next.components.extend(extra);
    next
}
