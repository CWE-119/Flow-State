//! Moving and stretching a selection.
use super::*;

/// The corners and sides a selection is stretched by, clockwise from the top left.
pub(super) fn handles(rect: Rect) -> [Pos2; 8] {
    [
        rect.left_top(),
        rect.center_top(),
        rect.right_top(),
        rect.right_center(),
        rect.right_bottom(),
        rect.center_bottom(),
        rect.left_bottom(),
        rect.left_center(),
    ]
}

/// The box after dragging a handle. Corners keep its proportions unless `free`.
pub(super) fn resized(start: Rect, handle: usize, to: Pos2, free: bool) -> Rect {
    const LEAST: f32 = 4.;
    let anchor = handles(start)[(handle + 4) % 8];
    let corner = handle.is_multiple_of(2);
    let size = start.size();
    let mut new = vec2(
        ((to.x - anchor.x).abs()).max(LEAST),
        ((to.y - anchor.y).abs()).max(LEAST),
    );
    if corner && !free {
        let share = |new: f32, old: f32| if old > 1. { new / old } else { 0. };
        let grow = share(new.x, size.x).max(share(new.y, size.y)).max(0.02);
        new = size * grow;
    }
    // A side handle leaves the other direction alone, and so does a flat selection.
    if matches!(handle, 1 | 5) || size.x < 1. {
        new.x = size.x;
    }
    if matches!(handle, 3 | 7) || size.y < 1. {
        new.y = size.y;
    }
    let left = matches!(handle, 0 | 6 | 7);
    let top = matches!(handle, 0..=2);
    let min = pos2(
        if left {
            start.right() - new.x
        } else {
            start.left()
        },
        if top {
            start.bottom() - new.y
        } else {
            start.top()
        },
    );
    Rect::from_min_size(min, new)
}

/// Moves or stretches marks from one box into another.
#[derive(Clone, Copy)]
pub(super) struct Fit {
    from: Pos2,
    to: Pos2,
    scale: Vec2,
}

impl Fit {
    pub(super) fn moved(by: Vec2) -> Self {
        Self {
            from: Pos2::ZERO,
            to: by.to_pos2(),
            scale: Vec2::splat(1.),
        }
    }

    pub(super) fn resized(from: Rect, to: Rect) -> Self {
        let share = |new: f32, old: f32| if old > 0.5 { new / old } else { 1. };
        Self {
            from: from.min,
            to: to.min,
            scale: vec2(
                share(to.width(), from.width()),
                share(to.height(), from.height()),
            ),
        }
    }

    pub(super) fn apply(self, mark: &Mark) -> Mark {
        mark.fitted(
            |point| self.to + (point - self.from) * self.scale,
            self.scale,
        )
    }
}
