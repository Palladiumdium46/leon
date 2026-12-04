//! What the game's tests share (GAME-1): a small window with a floor, a
//! square standing on it, steps run with keys held.

use super::body::{Body, Powers};
use super::ground::Ground;
use super::input::{Input, Key};
use super::rect::Rect;
use super::tuning::{SIDE, STEP};

/// A window 800 × 500 with a floor at y 400 and these solids.
pub(super) fn ground(solids: &[Rect]) -> Ground {
    let mut all = vec![Rect::new(0., 400., 800., 100.)];
    all.extend_from_slice(solids);
    let mut ground = Ground::new(800., 500.);
    ground.rebuild(800., 500., &all);
    ground
}

/// The y of a square standing on the floor.
pub(super) const ON_FLOOR: f32 = 400. - SIDE;

pub(super) fn steps(seconds: f32) -> usize {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (seconds / STEP).round() as usize;
    n
}

/// A square at rest on what is under `x`, `y`.
pub(super) fn standing(x: f32, y: f32, ground: &Ground) -> Body {
    let mut body = Body::new(x, y);
    body.place(ground);
    body
}

/// Runs `seconds` with `input` held; `press` jumps on the first step.
/// Gives the highest point (smallest y) and when it came.
pub(super) fn run(
    body: &mut Body,
    ground: &Ground,
    input: Input,
    powers: Powers,
    seconds: f32,
    press: bool,
) -> (f32, f32) {
    let mut top = (body.y, 0.);
    for i in 0..steps(seconds) {
        body.step(input, press && i == 0, ground, powers);
        if body.y < top.0 {
            #[expect(clippy::cast_precision_loss)]
            let at = (i + 1) as f32 * STEP;
            top = (body.y, at);
        }
    }
    top
}

pub(super) fn held(keys: &[Key]) -> Input {
    let mut input = Input::default();
    for key in keys {
        input.press(*key);
    }
    input.take_jump();
    input
}
