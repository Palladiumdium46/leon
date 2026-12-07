//! What the small and jet pack powers do to the square (GAME-1), and its
//! fall: smaller while small, grown back only where it fits; climbing
//! while the jump is held in the air on the jet pack, else falling.

use super::{Body, Ground, Input, Powers, Rect, SIDE, STEP};
use crate::game::tuning::{
    FALL_BRAKE, FAST_FALL, GLIDE_FALL, GRAVITY, JET_CLIMB, JET_THRUST, MAX_FALL, SLIDE, SMALL_SIDE,
};

impl Body {
    /// Its side for `powers`, its feet and middle kept: small at once while
    /// the power lasts; grown back only where the whole square fits, else
    /// small a while more, until there is room (never while it goes
    /// through a line).
    pub(super) fn resize(&mut self, powers: Powers, ground: &Ground) {
        let side = if powers.small { SMALL_SIDE } else { SIDE };
        if (side - self.side).abs() < f32::EPSILON {
            return;
        }
        let shrink = self.side - side;
        let at = Rect::square(self.x + shrink / 2., self.y + shrink, side);
        if shrink < 0. && (self.through.is_some() || ground.hits(&at)) {
            return;
        }
        self.shift(at.x - self.x, at.y - self.y);
        self.side = side;
    }

    /// One step's fall: on the jet pack, the jump held in the air, it
    /// climbs up to `JET_CLIMB` (a jump's quicker start rises as usual);
    /// else gravity, slowed by a wall slide or a glide, quickened by Down.
    pub(super) fn fall(&mut self, input: Input, powers: Powers) {
        self.jetting = powers.jet && input.jumping() && !self.grounded;
        if self.jetting && self.vy > -JET_CLIMB {
            self.vy = (self.vy - JET_THRUST * STEP).max(-JET_CLIMB);
            self.gliding = false;
            self.lift.stop();
            return;
        }
        self.vy += GRAVITY * self.lift.gravity(self.vy, input.jumping()) * STEP;
        self.gliding = powers.glide && input.jumping() && self.vy > 0. && !self.grounded;
        let (slow, fast, time) = SLIDE;
        let most = if let Some(slid) = self.sliding {
            slow + (fast - slow) * (slid / time).min(1.)
        } else if self.gliding {
            GLIDE_FALL
        } else if input.down() {
            FAST_FALL
        } else {
            MAX_FALL
        };
        if self.vy > most {
            self.vy = (self.vy - FALL_BRAKE * STEP).max(most);
        }
    }
}
