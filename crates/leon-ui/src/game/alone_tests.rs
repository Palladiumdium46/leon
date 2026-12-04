//! Leon out on its own (GAME-2): no game items, the powers chosen always
//! on, the game ignoring them, alone ↔ game keeping Leon where it is, and
//! no frame asked for at rest.

use gpui::Scene;
use leon_domain::CompanionPower;

use super::input::Key;
use super::play::Play;
use super::rect::Rect;
use super::scene::Shapes;
use super::test_support::{ON_FLOOR, ground, standing};
use super::tuning::STEP;
use super::world::World;

fn run(w: &mut World, g: &super::ground::Ground, seconds: f32) {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (seconds / STEP).round() as usize;
    for _ in 0..steps {
        w.frame(STEP, g);
    }
}

#[test]
fn leon_alone_has_no_flag_power_up_or_score_and_its_chosen_powers() {
    let g = ground(&[Rect::new(300., 330., 200., 10.)]);
    let powers = super::powers_of(&[CompanionPower::DoubleJump, CompanionPower::Dash]);
    let mut w = World::alone(&g, 3, true, powers);
    assert!(!w.in_game());
    assert_eq!(w.pickups.len(), 0);
    assert!(w.goal.right() < 0., "no flag on the window");
    assert!(w.powers().double && w.powers().dash && !w.powers().high);
    assert_eq!(w.active().count(), 0, "no power counting down, no chip");
    // Running about, reading new ground: still nothing of the game.
    w.press(Key::Right);
    run(&mut w, &g, 2.);
    let other = ground(&[]);
    w.ground_changed(&g, &other);
    run(&mut w, &other, 0.5);
    assert!(w.pickups.is_empty() && w.score == 0 && w.goal_time.is_none());
}

#[test]
fn alone_becomes_the_game_where_it_stands_and_back() {
    let g = ground(&[]);
    let powers = super::powers_of(&[CompanionPower::Glide]);
    let mut w = World::alone(&g, 5, true, powers);
    w.body = standing(420., ON_FLOOR, &g);
    w.join_game(&g);
    assert!(w.in_game());
    assert_eq!((w.body.x, w.body.y), (420., ON_FLOOR), "kept where it was");
    assert_eq!(w.pickups.len(), 1, "a power-up placed");
    assert!(w.goal.x >= 0., "a flag placed");
    assert!(!w.powers().glide, "the game ignores Leon's own powers");
    w.leave_game(powers);
    assert!(!w.in_game() && w.pickups.is_empty());
    assert_eq!((w.body.x, w.body.y), (420., ON_FLOOR));
    assert!(w.powers().glide, "its own powers back");
}

#[test]
fn leon_alone_at_rest_asks_for_no_frame() {
    let mut play = Play::new(
        (&Scene::default(), 1., (800., 500.)),
        &Shapes::default(),
        2,
        (true, Some(super::powers_of(&[]))),
    );
    // Its ground: a floor, read as the frames would.
    play.ground = ground(&[]);
    play.world.body = standing(200., ON_FLOOR, &play.ground);
    for _ in 0..240 {
        play.advance(1. / 60.);
    }
    assert!(!play.busy(), "at rest: no frame");
    play.world.press(Key::Right);
    play.advance(1. / 60.);
    assert!(play.busy(), "a key down: frames");
    play.world.release(Key::Right);
    for _ in 0..240 {
        play.advance(1. / 60.);
    }
    assert!(!play.busy(), "at rest again: none");
}

#[test]
fn leon_alone_at_rest_breathes_and_blinks_as_in_the_game() {
    let mut play = Play::new(
        (&Scene::default(), 1., (800., 500.)),
        &Shapes::default(),
        2,
        (false, Some(super::powers_of(&[]))),
    );
    play.ground = ground(&[]);
    play.world.body = standing(200., ON_FLOOR, &play.ground);
    for _ in 0..240 {
        play.advance(1. / 25.);
    }
    assert!(!play.busy(), "at rest");
    // Frames at the idle pace: its height breathes, its eyes blink.
    let mut heights = Vec::new();
    let mut shut = false;
    for _ in 0..200 {
        play.advance(1. / 25.);
        let shape = play.shape();
        heights.push(shape.sy);
        shut |= shape.open < 0.5;
    }
    let (low, high) = heights
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(*y), h.max(*y)));
    assert!(high - low > 0.04, "breathing: {low}..{high}");
    assert!(shut, "a blink in 8 s");
}

#[test]
fn leon_alone_takes_powers_chosen_again_at_once() {
    let g = ground(&[]);
    let mut w = World::alone(&g, 4, true, super::powers_of(&[CompanionPower::Dash]));
    w.body = standing(200., ON_FLOOR, &g);
    // Dashing when the dash is taken away: the dash ends there.
    w.press(Key::Right);
    w.press(Key::Dash);
    w.frame(STEP, &g);
    assert!(w.body.dashing());
    w.set_alone_powers(super::powers_of(&[CompanionPower::DoubleJump]));
    assert!(!w.body.dashing(), "the dash ended");
    assert!(w.powers().double && !w.powers().dash);
    // In the game, Leon's powers are not the game's.
    w.join_game(&g);
    w.set_alone_powers(super::powers_of(&[CompanionPower::Glide]));
    assert!(!w.powers().glide);
}

/// What Leon's click changes under it (the row it clicked now selected,
/// solid round it) moves it up or down, never aside; a moment later,
/// the shortest way out again.
#[test]
fn what_leon_s_click_changes_moves_it_up_not_aside() {
    let g = ground(&[]);
    // A selected row drawn over the square's right edge: out the left by
    // 6 px, or up onto it by 8.
    let row = ground(&[Rect::new(605., 392., 300., 8.)]);
    let at = |clicked: bool, later: f32| {
        let mut w = World::alone(&g, 3, true, super::powers_of(&[]));
        w.body = standing(600., ON_FLOOR, &g);
        if clicked {
            w.clicked();
        }
        w.clock += later;
        w.ground_changed(&g, &row);
        w.body.rect()
    };
    let r = at(true, 0.);
    assert!(
        (r.x - 600.).abs() < 0.01 && (r.bottom() - 392.).abs() < 0.01,
        "{r:?}"
    );
    for (clicked, later) in [(false, 0.), (true, 2.)] {
        let r = at(clicked, later);
        assert!((r.x - 594.).abs() < 0.01, "{clicked} {later}: {r:?}");
    }
}
