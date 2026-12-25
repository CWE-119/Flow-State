//! Drawing and snapping share a lattice, including the half-cell offsets.
use super::*;

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Grid {
    #[default]
    Square,
    Diamond,
    Isometric,
    Triangular,
}

impl Grid {
    pub(super) const OPTIONS: [(Self, &'static str); 4] = [
        (Self::Square, "Square"),
        (Self::Diamond, "45°"),
        (Self::Isometric, "Isometric"),
        (Self::Triangular, "Triangular"),
    ];

    fn pitch(self, step: f32) -> [f32; 2] {
        match self {
            Self::Square => [step, step],
            Self::Diamond => [
                step * std::f32::consts::FRAC_1_SQRT_2,
                step * std::f32::consts::SQRT_2,
            ],
            Self::Isometric => [step * 0.8660254, step],
            Self::Triangular => [step, step * 0.8660254],
        }
    }

    fn vertex(self, x: i32, y: i32, pitch: [f32; 2]) -> [f32; 2] {
        let mut p = [x as f32, y as f32];
        match self {
            Self::Square => {}
            Self::Diamond | Self::Isometric => p[1] += 0.5 * x.rem_euclid(2) as f32,
            Self::Triangular => p[0] += 0.5 * y.rem_euclid(2) as f32,
        }
        [p[0] * pitch[0], p[1] * pitch[1]]
    }

    pub(super) fn snap(self, world: [f32; 2], step: f32) -> [f32; 2] {
        if self == Self::Square {
            return snap_point(world, step);
        }
        let pitch = self.pitch(step);
        let [x, y] = [0, 1].map(|i| (world[i].clamp(-200., 200.) / pitch[i]).round() as i32);
        let mut best = world;
        let mut distance = f32::INFINITY;
        for ix in x - 1..=x + 1 {
            for iy in y - 1..=y + 1 {
                let candidate = self.vertex(ix, iy, pitch);
                let d = dist(candidate, world);
                if d < distance {
                    distance = d;
                    best = candidate;
                }
            }
        }
        snap_point(best, 0.01)
    }

    pub(super) fn paint(
        self,
        painter: &egui::Painter,
        rect: Rect,
        active: &ActiveCircuit,
        visuals: &egui::Visuals,
    ) {
        let mut step = active.grid_step;
        let zoom = active.zoom;
        let center = active.center;
        // Thin the grid at low zoom instead of making it disappear.
        while step * zoom < 8.0_f32.max(rect.width() / 128.).max(rect.height() / 128.) {
            step *= 2.;
        }
        let pitch = self.pitch(step);
        let ranges = [0, 1].map(|i| {
            let half = rect.size()[i] * 0.5 / zoom;
            let lo = ((center[i] - half) / pitch[i]).floor() as i32;
            let hi = ((center[i] + half) / pitch[i]).ceil() as i32;
            lo..=hi
        });
        let ink = visuals.weak_text_color();
        let color = |alpha| Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), alpha);
        let zero = active.world_to_screen(rect, [0., 0.]);
        let axis = Stroke::new(1.0_f32, color(25));
        if rect.x_range().contains(zero.x) {
            painter.vline(zero.x, rect.y_range(), axis);
        }
        if rect.y_range().contains(zero.y) {
            painter.hline(rect.x_range(), zero.y, axis);
        }
        let major = color(55);
        let minor = color(26);
        for x in ranges[0].clone() {
            for y in ranges[1].clone() {
                let p = self.vertex(x, y, pitch);
                let screen = active.world_to_screen(rect, p.map(|v| (v * 100.).round() / 100.));
                let bold = x % 2 == 0 && y % 2 == 0;
                painter.circle_filled(
                    screen,
                    if bold { 1.05 } else { 0.75 },
                    if bold { major } else { minor },
                );
            }
        }
    }
}

#[test]
fn drawn_vertices_are_snap_targets_on_both_sides_of_zero() {
    for (grid, _) in Grid::OPTIONS {
        for x in -5..=5 {
            for y in -5..=5 {
                let p = grid.vertex(x, y, grid.pitch(0.5));
                assert!(
                    dist(grid.snap([p[0] + 0.04, p[1] - 0.03], 0.5), p) < 0.01,
                    "{grid:?} {p:?}"
                );
            }
        }
    }
}
