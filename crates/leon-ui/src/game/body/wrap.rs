//! The wrap power (GAME-1): out of one side of the window, in at the
//! other, its speed kept.

use super::{Body, Ground, STEP};

impl Body {
    /// With the wrap power, before a step's move: going past the window's
    /// left or right edge, or its top, it comes in at the other side; past
    /// its bottom, at its top. Pushed out of what is where it comes in.
    pub(super) fn wrap(&mut self, ground: &Ground) {
        let r = self.rect();
        let (dx, dy) = (self.vx * STEP, self.vy * STEP);
        let dx = if dx < 0. && r.x + dx <= 0. {
            ground.width - r.right()
        } else if dx > 0. && r.right() + dx >= ground.width {
            -r.x
        } else {
            0.
        };
        let dy = if dy < 0. && r.y + dy <= 0. {
            ground.height - r.bottom()
        } else if dy > 0. && !self.grounded && r.bottom() + dy > ground.height {
            -r.y
        } else {
            0.
        };
        if dx == 0. && dy == 0. {
            return;
        }
        self.shift(dx, dy);
        self.hold();
        self.through = None;
        self.settle(ground, None);
    }
}
