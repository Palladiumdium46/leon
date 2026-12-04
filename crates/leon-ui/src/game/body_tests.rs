//! The square's moves (GAME-1), step by step on small grounds: the feel's
//! numbers as `tuning` gives them.

use super::body::{Body, Powers};
use super::ground::Ground;
use super::input::{Input, Key};
use super::rect::Rect;
use super::test_support::{ON_FLOOR, ground, held, run, standing, steps};
use super::tuning::{DASH_END, FAST_FALL, GLIDE_FALL, MAX_FALL, SIDE, STEP};

/// How high a jump from the floor rises with its key held `held`
/// seconds, and when its top comes.
fn jump_held(powers: Powers, held_for: f32) -> (f32, f32) {
    let floor = ground(&[]);
    let mut body = standing(100., ON_FLOOR, &floor);
    let mut top = (body.y, 0.);
    for i in 0..steps(1.5) {
        #[expect(clippy::cast_precision_loss)]
        let t = i as f32 * STEP;
        let keys = if t < held_for {
            held(&[Key::Jump])
        } else {
            held(&[])
        };
        body.step(keys, i == 0, &floor, powers);
        if body.y < top.0 {
            top = (body.y, t + STEP);
        }
    }
    assert!(body.grounded(), "back on the floor");
    (ON_FLOOR - top.0, top.1)
}

#[test]
fn a_jump_s_height_goes_with_how_long_it_is_held() {
    let high = Powers {
        high: true,
        ..Powers::default()
    };
    let plain = Powers::default();
    // (powers, seconds held, height, its tolerance): a key let go before
    // the first step, a frame, a quick tap, then longer.
    let cases = [
        (plain, 0., 19., 2.),
        (plain, 1. / 60., 19., 2.),
        (plain, 0.05, 23., 2.),
        (plain, 0.1, 43., 3.),
        (plain, 0.2, 75., 4.),
        (plain, 9., 100., 3.),
        (high, 0., 35., 3.),
        (high, 0.1, 73., 4.),
        (high, 0.2, 130., 6.),
        (high, 9., 210., 5.),
    ];
    for (powers, held_for, height, by) in cases {
        let (got, _) = jump_held(powers, held_for);
        assert!(
            (got - height).abs() <= by,
            "high {}, held {held_for}: {got} high, not {height}",
            powers.high
        );
    }
    // Held all the way, its top comes at about 0.37 s.
    let (_, at) = jump_held(plain, 9.);
    assert!((at - 0.37).abs() <= 0.05, "top at {at}");
    // Higher the longer it is held.
    let mut last = 0.;
    for k in 0..30_u8 {
        let (got, _) = jump_held(plain, f32::from(k) * 0.01);
        assert!(got >= last - 0.01, "held {k}0 ms: {got} under {last}");
        last = got;
    }
}

#[test]
fn a_double_jump_adds_about_seventy() {
    let floor = ground(&[]);
    let powers = Powers {
        double: true,
        ..Powers::default()
    };
    let mut body = standing(100., ON_FLOOR, &floor);
    let input = held(&[Key::Jump]);
    run(&mut body, &floor, input, powers, 0.36, true);
    let before = body.y;
    let (top, _) = run(&mut body, &floor, input, powers, 0.8, true);
    assert!((before - top - 70.).abs() <= 6., "{}", before - top);
    // Only one in the air.
    let mut body = standing(100., ON_FLOOR, &floor);
    run(&mut body, &floor, input, powers, 0.36, true);
    run(&mut body, &floor, input, powers, 0.05, true);
    let (again, _) = run(&mut body, &floor, input, powers, 0.3, true);
    assert!(again >= body.y - 40., "a third jump would rise again");
}

#[test]
fn coyote_time_and_a_buffered_jump_forgive_late_and_early_presses() {
    // A shelf from x 0 to 200 at y 300; run right off it.
    let shelf = ground(&[Rect::new(0., 300., 200., 10.)]);
    for (late, jumps) in [(0.06, true), (0.16, false)] {
        let mut body = standing(185., 300. - SIDE, &shelf);
        let right = held(&[Key::Right]);
        let mut left_at = None;
        for i in 0..steps(0.5) {
            body.step(right, false, &shelf, Powers::default());
            if !body.grounded() && left_at.is_none() {
                left_at = Some(i);
            }
            if left_at.is_some_and(|at| i == at + steps(late)) {
                body.step(
                    held(&[Key::Jump, Key::Right]),
                    true,
                    &shelf,
                    Powers::default(),
                );
                break;
            }
        }
        assert_eq!(
            body.vy < -300.,
            jumps,
            "pressed {late} s after the edge: vy {}",
            body.vy
        );
    }
    // Pressed a little before landing: it jumps on landing.
    for (early, jumps) in [(0.08, true), (0.2, false)] {
        let floor = ground(&[]);
        let mut body = Body::new(100., 200.);
        let none = Input::default();
        while (ON_FLOOR - body.y) / body.vy.max(1.) > early {
            body.step(none, false, &floor, Powers::default());
        }
        body.step(held(&[Key::Jump]), true, &floor, Powers::default());
        run(
            &mut body,
            &floor,
            held(&[Key::Jump]),
            Powers::default(),
            early + 0.05,
            false,
        );
        assert_eq!(
            body.y < ON_FLOOR - 5.,
            jumps,
            "pressed {early} s early: y {}",
            body.y
        );
    }
}

#[test]
fn corners_and_ledges_let_a_few_pixels_slip() {
    // A block over the square's head: its left edge `overlap` past the
    // square's right side.
    for (overlap, slips) in [(3., true), (6., false)] {
        let block = Rect::new(100. + SIDE - overlap, 300., 100., 10.);
        let g = ground(&[block]);
        let mut body = standing(100., ON_FLOOR, &g);
        run(
            &mut body,
            &g,
            held(&[Key::Jump]),
            Powers::default(),
            0.4,
            true,
        );
        assert_eq!(body.y < 300., slips, "overlap {overlap}: y {}", body.y);
    }
    // A step in the way: climbed when low enough.
    for (height, climbs) in [(3., true), (6., false)] {
        let g = ground(&[Rect::new(200., 400. - height, 300., height)]);
        let mut body = standing(150., ON_FLOOR, &g);
        run(
            &mut body,
            &g,
            held(&[Key::Right]),
            Powers::default(),
            0.5,
            false,
        );
        assert_eq!(body.x > 210., climbs, "a {height} step: x {}", body.x);
    }
}

#[test]
fn a_head_bump_ends_the_jump() {
    // A ceiling 39 above the square's head, too thick to jump through.
    let g = ground(&[Rect::new(0., 200., 800., 150.)]);
    let mut body = standing(100., ON_FLOOR, &g);
    let jump = held(&[Key::Jump]);
    body.step(jump, true, &g, Powers::default());
    let mut lowest_head = f32::MAX;
    let mut falling_at = None;
    for i in 0..steps(0.4) {
        body.step(jump, false, &g, Powers::default());
        lowest_head = lowest_head.min(body.y);
        if body.vy > 0. && falling_at.is_none() {
            falling_at = Some(i);
        }
    }
    assert!(
        lowest_head >= 350. - 0.01,
        "never through it: {lowest_head}"
    );
    // Without the ceiling it would rise for 0.36 s; bumped, it falls at once.
    assert!(
        falling_at.is_some_and(|i| i < steps(0.12)),
        "{falling_at:?}"
    );
}

#[test]
fn the_dash_bursts_once_per_time_in_the_air() {
    let floor = ground(&[]);
    let mut body = Body::new(100., 100.);
    let right = held(&[Key::Right]);
    let dash = Powers {
        dash: true,
        ..Powers::default()
    };
    assert!(!body.can_dash(Powers::default()), "only with the power");
    assert!(body.can_dash(dash));
    body.start_dash(right);
    let start = body.x;
    run(&mut body, &floor, right, Powers::default(), 0.15, false);
    let gone = body.x - start;
    assert!((gone - 120.).abs() <= 8., "800 px/s for 0.15 s: {gone}");
    assert!(
        (body.vx - DASH_END).abs() <= 40.,
        "ends near 530: {}",
        body.vx
    );
    assert!(!body.can_dash(dash), "once in the air");
    run(
        &mut body,
        &floor,
        Input::default(),
        Powers::default(),
        1.,
        false,
    );
    assert!(body.grounded() && body.can_dash(dash), "back on landing");
    // Up and right: 8 ways, the same speed.
    body.start_dash(held(&[Key::Right, Key::JumpAlt]));
    assert!((body.vx.hypot(body.vy) - 800.).abs() < 1. && body.vy < 0.);
}

#[test]
fn falls_have_their_limits() {
    let glide = Powers {
        glide: true,
        ..Powers::default()
    };
    let cases = [
        (vec![], Powers::default(), MAX_FALL),
        (vec![Key::Down], Powers::default(), FAST_FALL),
        (vec![Key::Jump], glide, GLIDE_FALL),
    ];
    let tall = Ground::new(800., 4000.);
    for (keys, powers, most) in cases {
        let mut body = Body::new(100., 0.);
        run(&mut body, &tall, held(&keys), powers, 1.2, false);
        assert!((body.vy - most).abs() <= 1., "{keys:?}: {}", body.vy);
    }
}
