//! The sparks a power throws (GAME-1): while it works (the jet pack's
//! flame, the dash's streak, the glide's wind, a wall slide's sparks) and
//! in a burst at its move (a higher jump, a double jump, a wall kick,
//! shrinking or growing back). Each turns from white-hot to its power's
//! colour as it ages.

use super::super::world::Power;
use super::{Fx, PARTICLES, Particle, Tint};

/// A power's sparks: two every this, under a 60 Hz frame so each such
/// frame has its own.
pub(super) const SPARK_EVERY: f32 = 0.012;
/// Straight down, as an angle (y down).
pub(super) const DOWN: f32 = std::f32::consts::FRAC_PI_2;

/// How big a power's spark is born: the jet pack's flame biggest.
pub(super) fn spark_size(power: Power) -> f32 {
    match power {
        Power::Jet => 4.,
        Power::Dash => 3.,
        Power::High | Power::Double | Power::Glide | Power::Wall | Power::Small | Power::Wrap => {
            2.5
        }
    }
}

/// Where a power at work throws its sparks from: the square's middle,
/// half its side, the way it faces (on a wall, the wall's side).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Emitter {
    pub power: Power,
    pub middle: (f32, f32),
    pub half: f32,
    pub facing: f32,
}

impl Fx {
    /// `count` of `power`'s sparks thrown from `at`, each within `spread`
    /// of the direction `towards` (radians, y down).
    pub(crate) fn burst(
        &mut self,
        now: f32,
        at: (f32, f32),
        power: Power,
        count: usize,
        (towards, spread): (f32, f32),
    ) {
        if self.still {
            return;
        }
        for _ in 0..count {
            let angle = towards + self.rng.between(-spread, spread);
            let speed = self.rng.between(70., 150.);
            let v = (speed * angle.cos(), speed * angle.sin());
            let life = self.rng.between(0.25, 0.4);
            self.spark(now, at, v, life, power);
        }
    }

    fn spark(&mut self, now: f32, at: (f32, f32), v: (f32, f32), life: f32, power: Power) {
        let i = self.slot(0, PARTICLES);
        self.particles[i] = Particle {
            born: now,
            life,
            at,
            v,
            spin: 0.,
            confetti: false,
            tint: Tint::Spark(power, 0),
        };
    }

    /// Two of a power's sparks from `from`: the jet pack's flame shooting
    /// down from the feet, the dash's streak back from its back, the
    /// glide's wind rising off each side, a wall slide's sparks up off the
    /// wall at its feet.
    pub(super) fn sparks(&mut self, now: f32, from: Emitter) {
        let Emitter {
            power,
            middle: (x, y),
            half,
            facing,
        } = from;
        for k in 0..2 {
            let side = if k == 0 { -1. } else { 1. };
            let (at, v, life) = match power {
                Power::Jet => (
                    (x + self.rng.between(-2., 2.), y + half),
                    (self.rng.between(-25., 25.), self.rng.between(120., 220.)),
                    self.rng.between(0.18, 0.3),
                ),
                Power::Dash => (
                    (x - facing * half, y + self.rng.between(-half, half)),
                    (
                        -facing * self.rng.between(80., 180.),
                        self.rng.between(-20., 20.),
                    ),
                    self.rng.between(0.15, 0.25),
                ),
                Power::Glide => (
                    (x + side * (half + 1.), y + self.rng.between(-1., 1.)),
                    (
                        -facing * self.rng.between(20., 50.),
                        -self.rng.between(30., 60.),
                    ),
                    self.rng.between(0.3, 0.45),
                ),
                Power::Wall | Power::High | Power::Double | Power::Small | Power::Wrap => (
                    (x + facing * half, y + half - self.rng.between(0., half)),
                    (
                        -facing * self.rng.between(10., 50.),
                        -self.rng.between(40., 90.),
                    ),
                    self.rng.between(0.2, 0.35),
                ),
            };
            self.spark(now, at, v, life, power);
        }
    }
}
