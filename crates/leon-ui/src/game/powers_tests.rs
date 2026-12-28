//! The wall slide and jump, and going up through ground from below
//! (GAME-1).

use super::body::{Body, Powers};
use super::ground::Ground;
use super::input::Key;
use super::rect::Rect;
use super::test_support::{ON_FLOOR, ground, held, run, standing, steps};
use super::tuning::{JUMP_SPEED, SIDE, SLIDE, STEP, WALL_KICK, WALL_REACH};

const WALL: Powers = Powers {
    high: false,
    double: false,
    glide: false,
    dash: false,
    wall: true,
    small: false,
    jet: false,
    wrap: false,
};

#[test]
fn with_the_power_it_slides_down_walls_slowly_and_kicks_off_them() {
    // A wall from the window's top to the floor at x 300..320.
    let g = ground(&[Rect::new(300., 0., 20., 400.)]);
    let toward = held(&[Key::Right]);
    // Against the wall, high up, holding towards it.
    let mut body = Body::new(300. - SIDE, 50.);
    run(&mut body, &g, toward, WALL, 0.1, false);
    assert!(body.sliding(), "sliding");
    // At most 105 at first, 840 after 1.2 s.
    let early = SLIDE.0 + (SLIDE.1 - SLIDE.0) * 0.1 / SLIDE.2;
    assert!(body.vy <= early + 1., "slow at first: {}", body.vy);
    run(&mut body, &g, toward, WALL, 0.7, false);
    let later = SLIDE.0 + (SLIDE.1 - SLIDE.0) * 0.8 / SLIDE.2;
    assert!((body.vy - later).abs() < 20., "faster later: {}", body.vy);
    // Without the power: a plain fall.
    let mut plain = Body::new(300. - SIDE, 50.);
    run(&mut plain, &g, toward, Powers::default(), 0.3, false);
    assert!(!plain.sliding() && plain.vy > 400., "{}", plain.vy);
    // A jump against it kicks away and up; the keys do nothing a moment.
    let jump = held(&[Key::Right, Key::Jump]);
    body.step(jump, true, &g, WALL);
    assert!(
        (body.vx + WALL_KICK).abs() < 1. && body.vy < -JUMP_SPEED + 30.,
        "{} {}",
        body.vx,
        body.vy
    );
    for _ in 0..steps(0.08) {
        body.step(jump, false, &g, WALL);
    }
    assert!(
        (body.vx + WALL_KICK).abs() < 1.,
        "its kick kept, the key toward the wall ignored: {}",
        body.vx
    );
}

#[test]
fn a_single_kick_without_a_key_pushes_clearly_away() {
    let g = ground(&[Rect::new(300., 0., 20., 400.)]);
    let mut body = Body::new(300. - SIDE, 100.);
    run(&mut body, &g, held(&[Key::Right]), WALL, 0.1, false);
    let from = body.x;
    body.step(held(&[Key::Jump]), true, &g, WALL);
    run(&mut body, &g, held(&[Key::Jump]), WALL, 0.4, false);
    assert!(from - body.x > 20., "{} away", from - body.x);
}

/// Climbs `g`'s wall on the side `toward` (-1 left, 1 right), the key held
/// toward it, jump pressed at each touch and held for the rise; the height
/// of each touch.
fn climb(g: &Ground, start: (f32, f32), toward: f32) -> Vec<f32> {
    let key = if toward > 0. { Key::Right } else { Key::Left };
    let mut body = Body::new(start.0, start.1);
    let mut touches = Vec::new();
    let (mut was_on, mut holding) = (false, 0_usize);
    for _ in 0..steps(4.) {
        let on =
            super::collide::wall(g, body.rect(), WALL_REACH) == Some(toward) && !body.grounded();
        let press = on && !was_on;
        if press {
            touches.push(body.y);
            holding = steps(0.3);
        }
        let keys = if holding > 0 {
            held(&[key, Key::Jump])
        } else {
            held(&[key])
        };
        body.step(keys, press, g, WALL);
        holding = holding.saturating_sub(1);
        was_on = on;
        if touches.len() >= 5 {
            break;
        }
    }
    touches
}

#[test]
fn holding_toward_a_wall_and_jumping_at_each_touch_climbs_it() {
    // The window's right side, and a tall box's left side.
    let window = ground(&[]);
    let tall = ground(&[Rect::new(500., 0., 60., 400.)]);
    let cases = [
        ("window side", &window, (800. - SIDE - 1., 380.), 1.),
        ("box side", &tall, (500. - SIDE - 1., 380.), 1.),
    ];
    for (name, g, start, toward) in cases {
        let touches = climb(g, start, toward);
        assert_eq!(touches.len(), 5, "{name}: {touches:?}");
        for pair in touches.windows(2) {
            assert!(
                pair[1] < pair[0] - 10.,
                "{name}: each touch higher: {touches:?}"
            );
        }
    }
}

/// Jumps from the floor at x 100 (pressing jump again after `again`
/// seconds, if given), then lets it come to rest; where it ends.
fn jump_up(solids: &[Rect], powers: Powers, again: Option<f32>) -> f32 {
    let g = ground(solids);
    let mut body = standing(100., ON_FLOOR, &g);
    let jump = held(&[Key::Jump]);
    for i in 0..steps(2.) {
        let press = i == 0 || again.is_some_and(|t| i == steps(t));
        body.step(jump, press, &g, powers);
        assert!(
            body.through_pending() || !g.hits(&body.rect().grown(-0.05)),
            "left in the ground at step {i}: {:?}",
            body.rect()
        );
    }
    body.y
}

/// A jump-through case: its name, what is there, the powers, when a
/// second jump is pressed, where the square ends at rest.
type Case = (&'static str, Vec<Rect>, Powers, Option<f32>, f32);

#[test]
fn it_goes_up_through_ground_only_where_it_can_land_on_top() {
    let line = Rect::new(0., 340., 800., 12.);
    let paragraph = Rect::new(0., 200., 800., 152.);
    let tight = [line, Rect::new(0., 320., 800., 12.)];
    let high_line = Rect::new(0., 250., 800., 12.);
    // A paragraph's lines, 4 apart, the last at 340: `n` of them.
    let lines = |n: u8| -> Vec<Rect> {
        (0..n)
            .map(|k| Rect::new(0., 340. - 16. * f32::from(k), 800., 12.))
            .collect()
    };
    let high = Powers {
        high: true,
        ..Powers::default()
    };
    let double = Powers {
        double: true,
        ..Powers::default()
    };
    let cases: [Case; 9] = [
        // One line above the head: through it, standing on it.
        ("a line", vec![line], Powers::default(), None, 340. - SIDE),
        // A paragraph too tall to clear: a bump, back on the floor.
        (
            "a paragraph",
            vec![paragraph],
            Powers::default(),
            None,
            ON_FLOOR,
        ),
        // The higher jump clears the paragraph.
        (
            "a paragraph, higher jump",
            vec![paragraph],
            high,
            None,
            200. - SIDE,
        ),
        // Two lines a gap smaller than the square apart, as a
        // paragraph's: a bump; the higher jump goes through both, onto
        // the top one.
        (
            "two lines",
            tight.to_vec(),
            Powers::default(),
            None,
            ON_FLOOR,
        ),
        (
            "two lines, higher jump",
            tight.to_vec(),
            high,
            None,
            320. - SIDE,
        ),
        // Seven lines: through them with the higher jump; thirteen are
        // higher than even it reaches: a bump.
        (
            "seven lines, higher jump",
            lines(7),
            high,
            None,
            244. - SIDE,
        ),
        (
            "thirteen lines, higher jump",
            lines(13),
            high,
            None,
            ON_FLOOR,
        ),
        // A line too high for one jump: the double jump gets through it.
        ("out of reach", vec![high_line], double, None, ON_FLOOR),
        (
            "double jump",
            vec![high_line],
            double,
            Some(0.34),
            250. - SIDE,
        ),
    ];
    for (name, solids, powers, again, rest) in cases {
        let y = jump_up(&solids, powers, again);
        assert!((y - rest).abs() < 0.5, "{name}: rests at {y}, not {rest}");
    }
}

#[test]
fn down_and_jump_drop_through_ground_only_where_there_is_room_under() {
    let line = Rect::new(0., 300., 800., 12.);
    let paragraph = Rect::new(0., 150., 800., 150.);
    let close = Rect::new(0., 318., 800., 12.);
    // (name, what is there, where the square stands, where it ends)
    let cases = [
        ("a line", vec![line], 300. - SIDE, ON_FLOOR),
        (
            "a paragraph too tall",
            vec![paragraph],
            150. - SIDE,
            150. - SIDE,
        ),
        (
            "a gap too small under",
            vec![line, close],
            300. - SIDE,
            300. - SIDE,
        ),
    ];
    for (name, solids, y, rest) in cases {
        let g = ground(&solids);
        let mut body = standing(100., y, &g);
        assert!(body.grounded(), "{name}: standing");
        let keys = held(&[Key::Down, Key::Jump]);
        for i in 0..steps(1.) {
            body.step(keys, i == 0, &g, Powers::default());
            assert!(
                body.through_pending() || !g.hits(&body.rect().grown(-0.05)),
                "{name}: left in the ground at step {i}"
            );
        }
        assert!(
            (body.y - rest).abs() < 0.5,
            "{name}: rests at {}, not {rest}",
            body.y
        );
    }
}

/// Down alone, pressed standing, drops through what the square stands on;
/// held from the air, it lands and stays: a held Down never sinks it line
/// after line.
#[test]
fn a_press_of_down_standing_drops_through_held_from_the_air_it_lands() {
    let line = Rect::new(0., 300., 800., 12.);
    let g = ground(&[line]);
    // Standing on the line, Down pressed and held: through it, once.
    let mut body = standing(100., 300. - SIDE, &g);
    for _ in 0..steps(1.) {
        body.step(held(&[Key::Down]), false, &g, Powers::default());
    }
    assert!(
        (body.y - ON_FLOOR).abs() < 0.5,
        "dropped: rests at {}",
        body.y
    );
    // Falling onto the line with Down held: it lands on it and stays.
    let mut body = Body::new(100., 200.);
    for _ in 0..steps(1.) {
        body.step(held(&[Key::Down]), false, &g, Powers::default());
    }
    assert!(
        (body.y - (300. - SIDE)).abs() < 0.5,
        "landed and stayed: rests at {}",
        body.y
    );
}

/// Down held on after a drop goes on through every line it can, without
/// stopping on any; let go between two lines, it lands on the next.
#[test]
fn down_held_after_a_drop_falls_through_every_line() {
    let lines = [
        Rect::new(0., 280., 800., 12.),
        Rect::new(0., 340., 800., 12.),
    ];
    let g = ground(&lines);
    let on_second = 340. - SIDE;
    // Held throughout: through both, to the floor, never standing on the
    // second line.
    let mut body = standing(100., 280. - SIDE, &g);
    let mut stood = 0;
    for _ in 0..steps(2.) {
        body.step(held(&[Key::Down]), false, &g, Powers::default());
        if body.grounded() && (body.y - on_second).abs() < 0.5 {
            stood += 1;
        }
    }
    assert!((body.y - ON_FLOOR).abs() < 0.5, "on the floor: {}", body.y);
    assert_eq!(stood, 0, "stood on the second line");
    // Let go once past the first line: it lands on the second and stays.
    let mut body = standing(100., 280. - SIDE, &g);
    for _ in 0..steps(2.) {
        let keys = if body.y > 292. {
            held(&[])
        } else {
            held(&[Key::Down])
        };
        body.step(keys, false, &g, Powers::default());
    }
    assert!(
        (body.y - on_second).abs() < 0.5,
        "landed on the second: {}",
        body.y
    );
}

/// How much higher than where it starts `body` goes over `seconds`, the
/// jump pressed on the first step and held `held_for`, `keys` held too.
fn rise_held(body: &mut Body, g: &Ground, powers: Powers, keys: &[Key], held_for: f32) -> f32 {
    let from = body.y;
    let mut top = from;
    let mut with_jump = keys.to_vec();
    with_jump.push(Key::Jump);
    for i in 0..steps(0.8) {
        #[expect(clippy::cast_precision_loss)]
        let t = i as f32 * STEP;
        let input = if t < held_for {
            held(&with_jump)
        } else {
            held(keys)
        };
        body.step(input, i == 0, g, powers);
        top = top.min(body.y);
    }
    from - top
}

#[test]
fn a_double_jump_and_a_wall_kick_go_as_high_as_they_are_held() {
    let double = Powers {
        double: true,
        ..Powers::default()
    };
    // (held, height, its tolerance) for a double jump at a jump's top.
    for (held_for, height, by) in [(0., 13., 3.), (0.1, 32., 4.), (9., 70., 6.)] {
        let g = ground(&[]);
        let mut body = standing(100., ON_FLOOR, &g);
        run(&mut body, &g, held(&[Key::Jump]), double, 0.36, true);
        let got = rise_held(&mut body, &g, double, &[], held_for);
        assert!((got - height).abs() <= by, "double, held {held_for}: {got}");
    }
    // A wall kick, sliding high up a wall.
    for (held_for, height, by) in [(0., 19., 3.), (0.1, 43., 4.), (9., 100., 5.)] {
        let g = ground(&[Rect::new(300., 0., 20., 400.)]);
        let mut body = Body::new(300. - SIDE, 150.);
        run(&mut body, &g, held(&[Key::Right]), WALL, 0.1, false);
        assert!(body.sliding(), "sliding");
        let got = rise_held(&mut body, &g, WALL, &[Key::Right], held_for);
        assert!((got - height).abs() <= by, "kick, held {held_for}: {got}");
    }
}
