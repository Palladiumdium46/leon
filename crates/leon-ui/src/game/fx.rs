//! The game's effects (GAME-1): dust, confetti, rings, afterimages and
//! words floating up ("+1", a power's name). Each is born with its start and moves in closed form on
//! the game's clock, in fixed buffers that recycle the oldest: nothing is
//! stepped or allocated frame by frame. With reduced motion, no dust,
//! confetti or afterimages.

use std::f32::consts::PI;

mod sparks;

use super::rng::Rng;
use super::world::{Event, Power};
pub(crate) use sparks::Emitter;
use sparks::{DOWN, SPARK_EVERY, spark_size};

const PARTICLES: usize = 160;
const RINGS: usize = 12;
const GHOSTS: usize = 6;
const FLOATS: usize = 4;
/// Afterimages: one every this, each fading over `GHOST_LIFE`.
const GHOST_EVERY: f32 = 1. / 40.;
const GHOST_LIFE: f32 = 0.15;
/// Faster than this leaves afterimages.
pub(crate) const GHOST_SPEED: f32 = 600.;
/// Run puffs near the top speed, one every this.
const PUFF_EVERY: f32 = 0.1;
/// A landing softer than this raises no dust (nor squash).
pub(crate) const SOFT: f32 = 0.15;
/// Confetti's gravity.
const CONFETTI_FALL: f32 = 900.;
/// A picked power-up's mark shrinks into the square over this.
pub(crate) const ABSORB: f32 = 0.12;
/// A word floating up: "+1" at a flag reached, a power's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Word {
    PlusOne,
    Power(Power),
    /// "Timed flags from now on!", over the square at 10 points.
    Timed,
}

impl Word {
    /// How far it rises, over how long.
    fn rise(self) -> (f32, f32) {
        match self {
            Self::PlusOne => (20., 0.8),
            Self::Power(_) => (16., 1.),
            Self::Timed => (12., 2.2),
        }
    }
}
/// The square flashes this long when it picks one up.
pub(crate) const FLASH: f32 = 0.1;

/// What colour an effect takes; `paint` gives each its theme colour.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tint {
    #[default]
    Dust,
    Goal,
    Power(Power),
    /// One of the confetti's colours.
    Confetti(u8),
    /// A spark a power throws, by age: 0 just out, then 1, then 2 dying.
    Spark(Power, u8),
}

#[derive(Debug, Default, Clone, Copy)]
struct Particle {
    born: f32,
    life: f32,
    at: (f32, f32),
    v: (f32, f32),
    spin: f32,
    confetti: bool,
    tint: Tint,
}

/// A particle at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Dot {
    pub at: (f32, f32),
    /// Width and height; confetti are 2 × 3, dust square.
    pub size: (f32, f32),
    pub turn: f32,
    pub alpha: f32,
    pub tint: Tint,
}

#[derive(Debug, Default, Clone, Copy)]
struct Ring {
    born: f32,
    life: f32,
    at: (f32, f32),
    radius: (f32, f32),
    alpha: f32,
    tint: Tint,
}

/// A square's place and shape at one moment, for an afterimage.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct Ghost {
    pub born: f32,
    pub at: (f32, f32),
    pub shape: super::pose::Shape,
    /// Left by a dash: in the dash's colour.
    pub dash: bool,
}

#[derive(Debug, Clone, Copy)]
/// A word floating up.
struct Float {
    born: f32,
    at: (f32, f32),
    word: Word,
}

/// Every effect running.
#[derive(Debug)]
pub(crate) struct Fx {
    particles: [Particle; PARTICLES],
    rings: [Ring; RINGS],
    ghosts: [Ghost; GHOSTS],
    floats: [Option<Float>; FLOATS],
    next: [usize; 4],
    last_ghost: f32,
    last_puff: f32,
    last_spark: f32,
    /// A power-up being absorbed: its mark, its power, when.
    pub absorbed: Option<(super::rect::Rect, Power, f32)>,
    /// Until when the square flashes.
    pub flash_until: f32,
    /// No dust, confetti or afterimages.
    still: bool,
    rng: Rng,
}

impl Fx {
    pub(crate) fn new(still: bool, seed: u64) -> Self {
        Self {
            particles: [Particle::default(); PARTICLES],
            rings: [Ring::default(); RINGS],
            ghosts: [Ghost {
                born: f32::MIN,
                ..Ghost::default()
            }; GHOSTS],
            floats: [None; FLOATS],
            next: [0; 4],
            last_ghost: f32::MIN,
            last_puff: f32::MIN,
            last_spark: f32::MIN,
            absorbed: None,
            flash_until: f32::MIN,
            still,
            rng: Rng::new(seed),
        }
    }

    fn slot(&mut self, buffer: usize, len: usize) -> usize {
        let i = self.next[buffer] % len;
        self.next[buffer] = i + 1;
        i
    }

    /// Dust from `at`: `count` puffs outward at `speed`, a little up.
    pub(crate) fn dust(&mut self, now: f32, at: (f32, f32), count: usize, speed: (f32, f32)) {
        if self.still {
            return;
        }
        for k in 0..count {
            let side = if k % 2 == 0 { -1. } else { 1. };
            let v = (
                side * self.rng.between(speed.0, speed.1),
                -self.rng.between(10., 40.),
            );
            let life = self.rng.between(0.30, 0.45);
            let i = self.slot(0, PARTICLES);
            self.particles[i] = Particle {
                born: now,
                life,
                at,
                v,
                spin: 0.,
                confetti: false,
                tint: Tint::Dust,
            };
        }
    }

    fn confetti(&mut self, now: f32, at: (f32, f32)) {
        if self.still {
            return;
        }
        for k in 0_u8..14 {
            let angle = self.rng.between(-70., 70.).to_radians();
            let speed = self.rng.between(140., 260.);
            let v = (speed * angle.sin(), -speed * angle.cos());
            let (spin, life) = (self.rng.between(-12., 12.), self.rng.between(0.7, 1.0));
            let i = self.slot(0, PARTICLES);
            self.particles[i] = Particle {
                born: now,
                life,
                at,
                v,
                spin,
                confetti: true,
                tint: Tint::Confetti(k % 4),
            };
        }
    }

    fn ring(&mut self, now: f32, at: (f32, f32), radius: (f32, f32), life: f32, tint: Tint) {
        let i = self.slot(1, RINGS);
        self.rings[i] = Ring {
            born: now,
            life,
            at,
            radius,
            alpha: 0.7,
            tint,
        };
    }

    fn float(&mut self, now: f32, at: (f32, f32), word: Word) {
        let i = self.slot(3, FLOATS);
        self.floats[i] = Some(Float {
            born: now,
            at,
            word,
        });
    }

    /// What `events` start, at `now`; `square` is the square's middle.
    pub(crate) fn react(&mut self, events: &[Event], now: f32, square: (f32, f32)) {
        for event in events {
            match *event {
                Event::Landed { at, impact } if impact >= SOFT => {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "0 to 6"
                    )]
                    let count = 4 + (6. * impact).round() as usize;
                    let push = 0.5 + impact;
                    self.dust(now, at, count, (40. * push, 120. * push));
                }
                Event::Dashed => self.ring(now, square, (3., 20.), 0.25, Tint::Power(Power::Dash)),
                Event::Landed { .. } | Event::Refused => {}
                Event::Jumped { at, high } => {
                    self.dust(now, at, 4, (30., 70.));
                    if high {
                        self.burst(now, at, Power::High, 10, (DOWN, 1.2));
                    }
                }
                Event::Doubled { at } => {
                    self.ring(now, at, (3., 14.), 0.25, Tint::Power(Power::Double));
                    self.burst(now, at, Power::Double, 10, (DOWN, PI));
                }
                Event::Turned { at } => self.dust(now, at, 3, (40., 90.)),
                Event::Kicked { at, side } => {
                    let wall = (at.0 + side * 5.5, at.1 - 5.);
                    self.dust(now, wall, 4, (30., 80.));
                    let away = if side > 0. { PI } else { 0. };
                    self.burst(now, wall, Power::Wall, 8, (away, 1.));
                }
                Event::Spawned { at } => self.dust(now, at, 6, (30., 80.)),
                Event::Dropped { at } => self.dust(now, at, 3, (20., 50.)),
                Event::Reached { goal } => {
                    let middle = goal.centre();
                    self.confetti(now, middle);
                    self.ring(now, middle, (6., 36.), 0.35, Tint::Goal);
                    self.float(now, (middle.0, goal.y - 2.), Word::PlusOne);
                }
                Event::Timed => self.float(now, (square.0, square.1 - 14.), Word::Timed),
                Event::Expired { goal: at } | Event::Moved { at } => {
                    let middle = at.centre();
                    self.dust(now, middle, 6, (30., 80.));
                    self.ring(now, middle, (4., 16.), 0.3, Tint::Dust);
                }
                Event::Picked { power, at } => {
                    self.absorbed = Some((at, power, now));
                    self.flash_until = now + FLASH;
                    self.ring(now, square, (4., 28.), 0.3, Tint::Power(power));
                    self.float(now, (square.0, square.1 - 10.), Word::Power(power));
                }
                Event::Ended { .. } => self.dust(now, square, 6, (30., 80.)),
            }
        }
    }

    /// The trail of a fast square: an afterimage every `GHOST_EVERY`
    /// while it goes faster than `GHOST_SPEED` or dashes; a puff behind
    /// it every `PUFF_EVERY` while it runs near its top speed or on its
    /// feet's side; a power's sparks while it works.
    pub(crate) fn trail(
        &mut self,
        now: f32,
        ghost: Option<Ghost>,
        puff: Option<(f32, f32)>,
        sparks: Option<Emitter>,
    ) {
        if self.still {
            return;
        }
        if let Some(ghost) = ghost
            && now - self.last_ghost >= GHOST_EVERY
        {
            self.last_ghost = now;
            let i = self.slot(2, GHOSTS);
            self.ghosts[i] = ghost;
        }
        if let Some(at) = puff
            && now - self.last_puff >= PUFF_EVERY
        {
            self.last_puff = now;
            self.dust(now, at, 1, (10., 30.));
        }
        if let Some(from) = sparks
            && now - self.last_spark >= SPARK_EVERY
        {
            self.last_spark = now;
            self.sparks(now, from);
        }
    }

    /// Whether anything still shows at `now`.
    pub(crate) fn alive(&self, now: f32) -> bool {
        self.particles.iter().any(|p| now - p.born < p.life)
            || self.rings.iter().any(|r| now - r.born < r.life)
            || self.ghosts.iter().any(|g| now - g.born < GHOST_LIFE)
            || self
                .floats
                .iter()
                .flatten()
                .any(|f| now - f.born < f.word.rise().1)
            || self.absorbed.is_some_and(|(_, _, at)| now - at < ABSORB)
    }

    /// The particles alive at `now`.
    pub(crate) fn dots(&self, now: f32) -> impl Iterator<Item = Dot> + '_ {
        self.particles.iter().filter_map(move |p| {
            let t = now - p.born;
            if t < 0. || t >= p.life {
                return None;
            }
            let u = t / p.life;
            Some(if p.confetti {
                Dot {
                    at: (
                        p.at.0 + p.v.0 * t,
                        p.at.1 + p.v.1 * t + CONFETTI_FALL * t * t / 2.,
                    ),
                    size: (2., 3.),
                    turn: p.spin * t,
                    alpha: ((1. - u) / 0.3).min(1.),
                    tint: p.tint,
                }
            } else if let Tint::Spark(power, _) = p.tint {
                // Bright and big when thrown, then its colours, gone.
                let drag = (1. - (-8. * t).exp()) / 8.;
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "0 to 2"
                )]
                let age = (3. * u).min(2.) as u8;
                let size = 1. + (spark_size(power) - 1.) * (1. - u);
                Dot {
                    at: (p.at.0 + p.v.0 * drag, p.at.1 + p.v.1 * drag),
                    size: (size, size),
                    turn: 0.,
                    alpha: 0.95 * (1. - u * u),
                    tint: Tint::Spark(power, age),
                }
            } else {
                let drag = (1. - (-8. * t).exp()) / 8.;
                Dot {
                    at: (p.at.0 + p.v.0 * drag, p.at.1 + p.v.1 * drag),
                    size: (2.5 * (1. - u), 2.5 * (1. - u)),
                    turn: 0.,
                    alpha: 0.45 * (1. - u),
                    tint: p.tint,
                }
            })
        })
    }

    /// The rings at `now`: middle, radius, opacity, colour; each grows
    /// fast then slow (ease-out) and fades.
    pub(crate) fn rings(
        &self,
        now: f32,
    ) -> impl Iterator<Item = ((f32, f32), f32, f32, Tint)> + '_ {
        self.rings.iter().filter_map(move |r| {
            let u = (now - r.born) / r.life;
            (0. ..1.).contains(&u).then(|| {
                let grown = ease_out(u);
                let radius = r.radius.0 + (r.radius.1 - r.radius.0) * grown;
                (r.at, radius, r.alpha * (1. - u), r.tint)
            })
        })
    }

    /// The afterimages at `now`, with their opacity.
    pub(crate) fn ghosts(&self, now: f32) -> impl Iterator<Item = (Ghost, f32)> + '_ {
        self.ghosts.iter().filter_map(move |g| {
            let u = (now - g.born) / GHOST_LIFE;
            (0. ..1.).contains(&u).then_some((*g, 0.25 * (1. - u)))
        })
    }

    /// The words floating at `now`: where (risen), opacity, which.
    pub(crate) fn words(&self, now: f32) -> impl Iterator<Item = ((f32, f32), f32, Word)> + '_ {
        self.floats.iter().flatten().filter_map(move |f| {
            let (rise, life) = f.word.rise();
            let u = (now - f.born) / life;
            (0. ..1.).contains(&u).then(|| {
                let alpha = ((1. - u) / 0.3).min(1.);
                ((f.at.0, f.at.1 - rise * ease_out(u)), alpha, f.word)
            })
        })
    }
}

/// Fast then slow: 0 to 1 (cubic ease-out).
pub(crate) fn ease_out(u: f32) -> f32 {
    1. - (1. - u.clamp(0., 1.)).powi(3)
}

/// Past 1 and back: 0 to 1 (back-out).
pub(crate) fn back_out(u: f32) -> f32 {
    const C1: f32 = 1.701_58;
    let v = u.clamp(0., 1.) - 1.;
    1. + (C1 + 1.) * v * v * v + C1 * v * v
}
