//! How the square is drawn (GAME-1): clearly alive at 11 pixels. It
//! stretches as it jumps and squashes as it lands, leans and drifts as it
//! runs (lagging as it starts, overshooting as it stops), breathes when
//! idle, teeters past an edge, flips on a double jump, glides flat, pops
//! in and folds away, all round the middle of its bottom, width × height
//! kept about 1; its eyes look where it goes and blink. Recoveries go
//! through springs; the rest is closed form on the game's clock.

use super::body::Body;
use super::fx::{SOFT, back_out, ease_out};
use super::tuning::{MAX_FALL, RUN, SIDE};
use super::world::{Event, QUIT_TIME};

/// Popping in, a double jump's turn, and a dash's: one whole turn each.
const SPAWN_TIME: f32 = 0.25;
const FLIP_TIME: f32 = 0.28;
const DASH_SPIN: f32 = super::tuning::DASH_TIME;
/// Heights as factors: a jump's stretch, a full landing's squash (at
/// impact 1), a skid's squash, the glide's pose.
const JUMP_STRETCH: f32 = 1.4;
const LAND_SQUASH: f32 = 0.5;
const SKID: f32 = 0.8;
const GLIDE: f32 = 0.75;
/// A drop asked where there is no room: a little squash.
const REFUSED: f32 = 0.85;
/// Falling stretches by this at full speed.
const FALL_STRETCH: f32 = 0.25;
/// The lean at full run (degrees); the teeter past an edge and the
/// glide's sway (degrees, hertz).
const LEAN: f32 = 12.;
const TEETER: (f32, f32) = (5., 3.);
const SWAY: (f32, f32) = (4., 2.);
/// Breathing when idle: its share of the height, its rate.
const BREATH: (f32, f32) = (0.04, 0.5);
/// How far the drift lags or overshoots at most, in pixels.
const DRIFT: f32 = 3.;
/// How far the eyes look ahead and up or down, in pixels; a blink.
const LOOK: (f32, f32) = (1.4, 0.9);
const BLINK: f32 = 0.12;

/// The square's shape at one moment: its width and height factors, its
/// turn (degrees, clockwise), an overall scale, how far it is drawn off
/// its place across (the drift), where its eyes look (pixels) and how open
/// they are (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shape {
    pub sx: f32,
    pub sy: f32,
    pub turn: f32,
    pub scale: f32,
    pub drift: f32,
    pub look: (f32, f32),
    pub open: f32,
    /// How far it is drawn up, as a share of its side: standing, turned, so
    /// no corner goes under what it stands on.
    pub lift: f32,
}

impl Shape {
    /// How far its turned corners reach under its feet, as a share of its
    /// side, before any lift.
    pub(crate) fn reach_below(&self) -> f32 {
        let (w, h) = (self.sx * self.scale, self.sy * self.scale);
        let (sin, cos) = self.turn.to_radians().sin_cos();
        w / 2. * sin.abs() + (-h * cos).max(0.)
    }
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            sx: 1.,
            sy: 1.,
            turn: 0.,
            scale: 1.,
            drift: 0.,
            look: (0., 0.),
            open: 1.,
            lift: 0.,
        }
    }
}

/// A damped spring towards a target.
#[derive(Debug, Clone, Copy)]
struct Spring {
    at: f32,
    speed: f32,
    /// Its rate (rad/s) and damping ratio.
    omega: f32,
    zeta: f32,
}

impl Spring {
    fn new(at: f32, hertz: f32, zeta: f32) -> Self {
        Self {
            at,
            speed: 0.,
            omega: std::f32::consts::TAU * hertz,
            zeta,
        }
    }

    /// Moves it on by `dt` towards `target`, pushed by `push` (an
    /// acceleration), in small steps.
    fn update(&mut self, target: f32, push: f32, dt: f32) {
        let mut left = dt;
        while left > 0. {
            let h = left.min(1. / 240.);
            left -= h;
            let pull = -self.omega * self.omega * (self.at - target)
                - 2. * self.zeta * self.omega * self.speed
                + push;
            self.speed += pull * h;
            self.at += self.speed * h;
        }
    }

    fn settled(&self, target: f32) -> bool {
        (self.at - target).abs() < 0.002 && self.speed.abs() < 0.02
    }
}

/// What the square's look remembers between frames.
#[derive(Debug)]
pub(crate) struct Pose {
    /// Its height factor; its width is the inverse.
    height: Spring,
    lean: Spring,
    drift: Spring,
    look: (Spring, Spring),
    flip: Option<(f32, f32, f32)>,
    spawned: f32,
    /// Its speed across at the last update, for the drift.
    last_vx: f32,
    targets: [f32; 5],
}

impl Pose {
    pub(crate) fn new() -> Self {
        Self {
            height: Spring::new(1., 5., 0.4),
            lean: Spring::new(0., 5., 0.45),
            drift: Spring::new(0., 6., 0.45),
            look: (Spring::new(0., 10., 0.7), Spring::new(0., 10., 0.7)),
            flip: None,
            spawned: 0.,
            last_vx: 0.,
            targets: [1., 0., 0., 0., 0.],
        }
    }

    /// What `events` do to it, at `now`.
    /// Starts what `events` set off at `now`, the square facing `facing`,
    /// on the ground when `grounded`.
    pub(crate) fn react(&mut self, events: &[Event], now: f32, (facing, grounded): (f32, bool)) {
        for event in events {
            match *event {
                Event::Jumped { .. } | Event::Kicked { .. } | Event::Dropped { .. } => {
                    self.kick(JUMP_STRETCH);
                }
                Event::Landed { impact, .. } if impact >= SOFT => {
                    self.kick(1. - LAND_SQUASH * impact);
                }
                Event::Turned { .. } => self.kick(SKID),
                Event::Refused => self.kick(REFUSED),
                Event::Doubled { .. } => {
                    self.kick(JUMP_STRETCH);
                    self.flip = Some((now, facing, FLIP_TIME));
                }
                // A whole turn in the air; on the ground it would roll
                // through the floor: none.
                Event::Dashed if !grounded => self.flip = Some((now, facing, DASH_SPIN)),
                Event::Spawned { .. } => {
                    self.spawned = now;
                    self.kick(1.);
                }
                Event::Landed { .. }
                | Event::Dashed
                | Event::Reached { .. }
                | Event::Expired { .. }
                | Event::Moved { .. }
                | Event::Timed
                | Event::Picked { .. }
                | Event::Ended { .. } => {}
            }
        }
    }

    fn kick(&mut self, height: f32) {
        self.height.at = height;
        self.height.speed = 0.;
    }

    /// Moves the springs on by `dt` for `body` as it is.
    pub(crate) fn update(&mut self, body: &Body, dt: f32) {
        let height = if body.gliding() {
            GLIDE
        } else if !body.grounded() && body.vy > 0. {
            1. + FALL_STRETCH * (body.vy / MAX_FALL).min(1.3)
        } else {
            1.
        };
        let lean = if body.grounded() {
            LEAN * (body.vx / RUN).clamp(-1., 1.)
        } else {
            LEAN * 0.4 * (body.vx / RUN).clamp(-1., 1.)
        };
        let accel = if dt > 0. {
            (body.vx - self.last_vx) / dt
        } else {
            0.
        };
        self.last_vx = body.vx;
        let look_x = LOOK.0
            * if body.vx.abs() > 1. {
                body.vx.signum()
            } else {
                body.facing
            };
        let look_y = LOOK.1 * (body.vy / 400.).clamp(-1., 1.);
        self.targets = [height, lean, 0., look_x, look_y];
        self.height.update(height, 0., dt);
        self.lean.update(lean, 0., dt);
        // Pushed back by speeding up, forward by slowing down.
        self.drift.update(0., -accel, dt);
        self.drift.at = self.drift.at.clamp(-DRIFT, DRIFT);
        self.look.0.update(look_x, 0., dt);
        self.look.1.update(look_y, 0., dt);
    }

    /// Whether the springs are at rest.
    pub(crate) fn settled(&self) -> bool {
        let [height, lean, drift, x, y] = self.targets;
        self.height.settled(height)
            && self.lean.settled(lean)
            && self.drift.settled(drift)
            && self.look.0.settled(x)
            && self.look.1.settled(y)
    }

    /// Its shape at `now`: `idle` standing still, `teeter` idle past an
    /// edge, `gliding`, `quitting` since when.
    pub(crate) fn shape(&self, now: f32, state: State, quitting: Option<f32>) -> Shape {
        let tau = std::f32::consts::TAU;
        let wave = |(amount, hertz): (f32, f32)| amount * (tau * hertz * now).sin();
        let mut turn = self.lean.at;
        if state.teeter {
            turn += wave(TEETER);
        }
        if state.gliding {
            turn += wave(SWAY);
        }
        if let Some((at, facing, time)) = self.flip {
            let u = (now - at) / time;
            if u < 1. {
                turn += 360. * ease_out(u) * facing;
            }
        }
        let mut sy = self.height.at.max(0.2);
        if state.idle {
            sy *= 1. + wave(BREATH);
        }
        let (mut sx, mut sy) = (1. / sy, sy);
        if let Some(at) = quitting {
            let u = ((now - at) / QUIT_TIME).clamp(0., 1.);
            sx += (1.4 - sx) * u;
            sy *= 1. - u;
        }
        Shape {
            sx,
            sy,
            turn,
            scale: back_out((now - self.spawned) / SPAWN_TIME),
            drift: self.drift.at,
            look: (self.look.0.at, self.look.1.at),
            open: blink(now),
            lift: 0.,
        }
    }
}

/// What the square is doing, for its shape.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct State {
    pub idle: bool,
    pub teeter: bool,
    pub gliding: bool,
}

/// How open the eyes are at `now`: a blink of `BLINK` every 3 to 4.5 s,
/// irregular.
fn blink(now: f32) -> f32 {
    // Each 3.7 s period blinks once, at a point drawn from its number.
    let period = 3.7;
    let n = (now / period).floor();
    let at = period * (0.2 + 0.6 * (n * 12.989_8).sin().abs());
    let t = now - n * period - at;
    if (0. ..BLINK).contains(&t) {
        let u = t / BLINK;
        (2. * u - 1.).abs().max(0.1)
    } else {
        1.
    }
}

/// The eyes' size and place, as shares of the square's side: each eye's
/// width and height, and its middle's distance across from the middle and
/// up from it.
pub(crate) const EYES: (f32, f32, f32, f32) = (1.6 / SIDE, 2.6 / SIDE, 2.1 / SIDE, 1.2 / SIDE);
