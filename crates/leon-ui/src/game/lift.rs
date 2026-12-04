//! A jump's height from how long its key is held (GAME-1), after Celeste:
//! a jump keeps its speed while the key is held, `LIFT_TIME` at most, then
//! gravity takes over, lighter at the top while still held. Let go while
//! rising (never before `MIN_LIFT`, so the quickest tap still hops), its
//! speed drops to `CUT_SPEED` of itself and gravity is `CUT_FACTOR` times
//! heavier until the top: a tap hops about 19, a full hold 100, and in
//! between the height goes with the time held.

use super::tuning::{
    CUT_FACTOR, CUT_SPEED, FALL_FACTOR, HANG_FACTOR, HANG_SPEED, LIFT_TIME, MIN_LIFT, STEP, rise,
};

/// The rise of the last jump, while it goes up.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct Lift {
    /// Seconds since the jump, while it rises; `None` once at its top, or
    /// when it went up some other way (a dash).
    since: Option<f32>,
    /// Let go: slowed, heavier until the top.
    cut: bool,
}

impl Lift {
    /// A jump just started.
    pub(crate) fn start(&mut self) {
        *self = Self {
            since: Some(0.),
            cut: false,
        };
    }

    /// The jump is over: a head bump, a dash.
    pub(crate) fn stop(&mut self) {
        *self = Self::default();
    }

    /// Its speed `vy` (negative up) once the key's state, `held`, is
    /// looked at: cut when let go while rising.
    pub(crate) fn let_go(&mut self, vy: f32, held: bool) -> f32 {
        match self.since {
            Some(_) if vy >= 0. => {
                self.stop();
                vy
            }
            Some(t) if !held && !self.cut && t >= MIN_LIFT => {
                self.cut = true;
                vy * CUT_SPEED
            }
            _ => vy,
        }
    }

    /// Gravity's factor for the step starting at `vy`, `held` the key's
    /// state: none while the jump keeps its speed; moves its time on.
    pub(crate) fn gravity(&mut self, vy: f32, held: bool) -> f32 {
        if let Some(t) = self.since {
            self.since = Some(t + STEP);
            if !self.cut && t < LIFT_TIME && (held || t < MIN_LIFT) {
                return 0.;
            }
        }
        let mut factor = match (vy < 0., self.cut) {
            (true, true) => CUT_FACTOR,
            (true, false) => 1.,
            (false, _) => FALL_FACTOR,
        };
        if held && vy.abs() < HANG_SPEED && !self.cut {
            factor *= HANG_FACTOR;
        }
        factor
    }

    /// How much higher a speed `vy` still rises, `held` as it is.
    pub(crate) fn room(&self, vy: f32, held: bool) -> f32 {
        let up = (-vy).max(0.);
        match self.since {
            None => rise(up, 1., held),
            Some(_) if self.cut => rise(up, CUT_FACTOR, false),
            Some(t) if held => up * (LIFT_TIME - t).max(0.) + rise(up, 1., true),
            Some(t) => up * (MIN_LIFT - t).max(0.) + rise(up * CUT_SPEED, CUT_FACTOR, false),
        }
    }
}

/// How high a jump at `speed` rises held all the way.
pub(crate) fn height(speed: f32) -> f32 {
    speed * LIFT_TIME + rise(speed, 1., true)
}
