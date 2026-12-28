//! The game's feel in numbers (GAME-1): logical pixels and seconds.
//! Gravity by Pittman's formula, g = 2H/t²; timings, and a jump's speed
//! kept while held, after Celeste's.

/// One step of the physics: 120 a second, whatever the frame rate.
pub(crate) const STEP: f32 = 1. / 120.;
/// The most time one frame moves the game on: after a stall, the game
/// slows down rather than jumping ahead.
pub(crate) const MAX_FRAME: f32 = 0.1;
/// The square's side.
pub(crate) const SIDE: f32 = 11.;

/// A jump held: 100 high (`lift`), its top about 0.37 s after leaving
/// the ground.
pub(crate) const JUMP_HEIGHT: f32 = 100.;
/// Gravity: Pittman's 2H/t² for 100 high in 0.36 s, 1543.
pub(crate) const GRAVITY: f32 = 2. * JUMP_HEIGHT / (0.36 * 0.36);
/// The jump's speed, kept while its key is held, `LIFT_TIME` at most…
pub(crate) const JUMP_SPEED: f32 = 400.;
pub(crate) const LIFT_TIME: f32 = 0.115;
/// …and `MIN_LIFT` at least, so the quickest tap hops about 19.
pub(crate) const MIN_LIFT: f32 = 0.035;
/// Let go while rising: the speed drops to this share of itself…
pub(crate) const CUT_SPEED: f32 = 0.45;
/// …and gravity is this many times heavier until the top.
pub(crate) const CUT_FACTOR: f32 = 3.1;
/// Gravity's factor falling.
pub(crate) const FALL_FACTOR: f32 = 1.8;
/// Gravity's factor near a jump's top while it is held.
pub(crate) const HANG_FACTOR: f32 = 0.5;
/// "Near the top": slower than this, up or down.
pub(crate) const HANG_SPEED: f32 = 70.;
/// The fastest fall, and with Down held.
pub(crate) const MAX_FALL: f32 = 840.;
pub(crate) const FAST_FALL: f32 = 1260.;
/// How fast a fall over its limit slows to it (a glide opening).
pub(crate) const FALL_BRAKE: f32 = 3000.;

/// How high a speed `v` up rises against gravity times `factor`, the hang
/// at the top (half gravity under `HANG_SPEED`) included when `hang`.
pub(crate) fn rise(v: f32, factor: f32, hang: bool) -> f32 {
    let v = v.max(0.);
    let top = if hang { v.min(HANG_SPEED) } else { 0. };
    (v * v + top * top) / (2. * GRAVITY * factor)
}

/// Running: the top speed, speeding up, slowing down and turning.
pub(crate) const RUN: f32 = 300.;
pub(crate) const RUN_ACCEL: f32 = 3300.;
/// Slowing back to the top speed from over it.
pub(crate) const RUN_REDUCE: f32 = 1330.;
/// Control in the air, as a share of the ground's.
pub(crate) const AIR_CONTROL: f32 = 0.65;
/// A jump's push the way the keys point; it may go over the top speed.
pub(crate) const JUMP_BOOST: f32 = 130.;

/// A jump still counts this long after running off an edge…
pub(crate) const COYOTE: f32 = 0.10;
/// …and this long before landing.
pub(crate) const BUFFER: f32 = 0.12;
/// A head clipping a corner, or feet a ledge's top, by this much at most
/// slips past it.
pub(crate) const CORNER: f32 = 4.;

/// The dash: its speed, how long, its speed after, the freeze before it.
pub(crate) const DASH_SPEED: f32 = 800.;
pub(crate) const DASH_TIME: f32 = 0.15;
pub(crate) const DASH_END: f32 = 530.;
pub(crate) const DASH_FREEZE: f32 = 0.033;

/// The higher jump: 210 high held all the way.
pub(crate) const HIGH_SPEED: f32 = 645.;
/// The double jump: 70 high held all the way, from whatever speed.
pub(crate) const DOUBLE_SPEED: f32 = 318.;
/// Gliding: the fastest fall, and the run's factor.
pub(crate) const GLIDE_FALL: f32 = 70.;
pub(crate) const GLIDE_RUN: f32 = 1.15;

/// The wall slide and jump, after Celeste: a wall this near counts; the
/// slide's fastest fall goes from the first to the second over the third
/// (seconds); the kick's speed away (two thirds of the run's), and how long
/// the keys do nothing after it: short, so a key held toward the wall
/// brings the square back to it before the jump's top, to kick again
/// higher.
pub(crate) const WALL_REACH: f32 = 4.;
pub(crate) const SLIDE: (f32, f32, f32) = (105., 840., 1.2);
pub(crate) const WALL_KICK: f32 = 200.;
pub(crate) const WALL_FORCE: f32 = 0.09;

/// How long each power lasts: higher jump, double jump, glide, dash, wall
/// jump, small, jet pack, wrap.
pub(crate) const POWER_TIME: [f32; 8] = [15., 20., 15., 15., 20., 15., 12., 15.];

/// Small: the square's side while it lasts, about half of `SIDE`, under a
/// line's gap of text.
pub(crate) const SMALL_SIDE: f32 = 6.;
/// The jet pack: the climb it holds while the jump is held in the air, how
/// fast it gets there, and how far up through a line it may then go.
pub(crate) const JET_CLIMB: f32 = 250.;
pub(crate) const JET_THRUST: f32 = 2400.;
pub(crate) const JET_ROOM: f32 = 30.;
/// Hit-stops: reaching a destination, picking a power up.
pub(crate) const REACH_STOP: f32 = 0.05;
pub(crate) const PICK_STOP: f32 = 0.04;

/// `from` moved towards `to` by `by` at most.
pub(crate) fn approach(from: f32, to: f32, by: f32) -> f32 {
    if from < to {
        (from + by).min(to)
    } else {
        (from - by).max(to)
    }
}
