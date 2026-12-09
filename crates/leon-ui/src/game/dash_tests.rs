//! The dash (GAME-1), through the world as the keys reach it: on the
//! ground standing or running, right after landing, in the air after a
//! jump, a wall kick, a double jump or a walk off a ledge, and a press a
//! moment early still dashing.

use super::input::Key;
use super::rect::Rect;
use super::test_support::{ON_FLOOR, ground, standing};
use super::tuning::{DASH_TIME, SIDE, STEP};
use super::world::{Power, World};

/// A world on `solids` (and the floor), the square standing at `x`, the
/// dash and `more` powers granted.
fn world(solids: &[Rect], x: f32, more: &[Power]) -> (super::ground::Ground, World) {
    let g = ground(solids);
    let mut w = World::new(&g, 1, true);
    w.body = standing(x, ON_FLOOR, &g);
    w.pickups.clear();
    w.goal = Rect::square(5., 5., 12.);
    w.grant(Power::Dash, 100.);
    for p in more {
        w.grant(*p, 100.);
    }
    (g, w)
}

/// Runs `seconds` of steps.
fn run(w: &mut World, g: &super::ground::Ground, seconds: f32) {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (seconds / STEP).round() as usize;
    for _ in 0..steps {
        w.frame(STEP, g);
    }
}

/// Presses and lets go of the dash; whether a dash started within two
/// steps.
fn dash(w: &mut World, g: &super::ground::Ground) -> bool {
    w.press(Key::Dash);
    w.release(Key::Dash);
    let mut dashed = false;
    for _ in 0..2 {
        w.frame(STEP, g);
        dashed |= w.body.dashing();
    }
    dashed
}

#[test]
fn on_the_ground_it_dashes_every_time() {
    let (g, mut w) = world(&[], 200., &[]);
    for k in 0..4 {
        assert!(dash(&mut w, &g), "standing, dash {k}");
        run(&mut w, &g, DASH_TIME + 0.1);
    }
    // Running, D held.
    w.press(Key::Right);
    run(&mut w, &g, 0.2);
    for k in 0..3 {
        assert!(dash(&mut w, &g), "running, dash {k}");
        run(&mut w, &g, DASH_TIME + 0.1);
    }
}

#[test]
fn in_the_air_it_dashes_once_after_any_way_up() {
    // After a jump.
    let (g, mut w) = world(&[], 200., &[]);
    w.press(Key::Jump);
    run(&mut w, &g, 0.15);
    assert!(dash(&mut w, &g), "after a jump");
    run(&mut w, &g, DASH_TIME);
    assert!(!dash(&mut w, &g), "once per time in the air");
    // After a double jump.
    let (g, mut w) = world(&[], 200., &[Power::Double]);
    w.press(Key::Jump);
    run(&mut w, &g, 0.3);
    w.release(Key::Jump);
    w.press(Key::Jump);
    run(&mut w, &g, 0.1);
    assert!(dash(&mut w, &g), "after a double jump");
    // After a wall kick.
    let wall = Rect::new(300., 0., 20., 400.);
    let (g, mut w) = world(&[wall], 300. - SIDE, &[Power::Wall]);
    w.body = super::body::Body::new(300. - SIDE, 100.);
    w.press(Key::Right);
    run(&mut w, &g, 0.1);
    w.press(Key::Jump);
    run(&mut w, &g, 0.05);
    assert!(dash(&mut w, &g), "after a wall kick");
    // Walked off a ledge.
    let ledge = Rect::new(0., 300., 200., 10.);
    let (g, mut w) = world(&[ledge], 150., &[]);
    w.body = standing(150., 300. - SIDE, &g);
    w.press(Key::Right);
    run(&mut w, &g, 0.3);
    assert!(!w.body.grounded(), "off the ledge");
    assert!(dash(&mut w, &g), "falling off a ledge");
}

#[test]
fn a_dash_pressed_a_moment_early_still_comes() {
    // Pressed in the air with the dash used, just before landing: it
    // dashes on landing.
    let (g, mut w) = world(&[], 200., &[]);
    w.press(Key::Jump);
    run(&mut w, &g, 0.1);
    w.release(Key::Jump);
    assert!(dash(&mut w, &g));
    let mut early = false;
    for _ in 0..240 {
        if !early && !w.body.grounded() && w.body.y > ON_FLOOR - 8. && w.body.vy > 0. {
            w.press(Key::Dash);
            w.release(Key::Dash);
            early = true;
        }
        w.frame(STEP, &g);
        if early && w.body.dashing() {
            return;
        }
    }
    panic!("the early press was lost (pressed: {early})");
}

#[test]
fn shift_held_before_a_jump_then_pressed_again_dashes_in_the_air() {
    let (g, mut w) = world(&[], 200., &[]);
    assert!(dash(&mut w, &g), "on the ground");
    run(&mut w, &g, DASH_TIME + 0.1);
    w.press(Key::Jump);
    run(&mut w, &g, 0.12);
    assert!(dash(&mut w, &g), "again in the air");
}

/// A play on the floor, the square standing at x 200 with the dash.
fn play_with_dash() -> super::play::Play {
    let mut play = super::play::Play::new(
        (&gpui::Scene::default(), 1., (800., 500.)),
        &super::scene::Shapes::default(),
        3,
        (true, None),
    );
    play.ground = ground(&[]);
    play.world.body = standing(200., ON_FLOOR, &play.ground);
    play.world.pickups.clear();
    play.world.goal = Rect::square(5., 5., 12.);
    play.world.grant(Power::Dash, 100.);
    for _ in 0..60 {
        play.advance(1. / 60.);
    }
    play
}

#[test]
fn a_ground_dash_draws_nothing_under_the_floor_and_an_air_dash_spins() {
    let mut play = play_with_dash();
    play.world.press(Key::Right);
    play.world.press(Key::Dash);
    for frame in 0..30 {
        play.advance(1. / 120.);
        let shape = play.shape();
        if play.world.body.grounded() {
            assert!(
                shape.reach_below() - shape.lift <= 1e-4,
                "frame {frame}: under the floor by {}",
                shape.reach_below() - shape.lift
            );
            assert!(
                shape.turn.abs() < 30.,
                "frame {frame}: no roll, {}",
                shape.turn
            );
        }
    }
    // In the air: a whole turn.
    let mut play = play_with_dash();
    play.world.press(Key::Jump);
    for _ in 0..12 {
        play.advance(1. / 60.);
    }
    play.world.press(Key::Dash);
    let mut most: f32 = 0.;
    for _ in 0..30 {
        play.advance(1. / 120.);
        most = most.max(play.shape().turn.abs());
    }
    assert!(most > 90., "spins in the air: {most}");
}

#[test]
fn a_dash_up_goes_through_a_paragraph_it_can_clear() {
    // Lines 4 apart, the last at 340: two clear, thirteen too many.
    let lines = |n: u8| -> Vec<Rect> {
        (0..n)
            .map(|k| Rect::new(0., 340. - 16. * f32::from(k), 800., 12.))
            .collect()
    };
    for (n, rest) in [(2, 324. - SIDE), (13, ON_FLOOR)] {
        let (g, mut w) = world(&lines(n), 200., &[]);
        // Jumping, then dashing up before the head meets the lines.
        w.press(Key::Jump);
        run(&mut w, &g, 0.04);
        assert!(dash(&mut w, &g), "{n} lines: no dash");
        w.release(Key::Jump);
        run(&mut w, &g, 1.5);
        let y = w.body.rect().y;
        assert!(
            (y - rest).abs() < 0.5,
            "{n} lines: rests at {y}, not {rest}"
        );
    }
}
