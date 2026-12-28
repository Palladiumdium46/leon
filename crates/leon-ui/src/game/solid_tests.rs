//! Solid things stay solid (GAME-1): a flow diagram box can't be entered
//! from any side, and no speed goes through a thin floor or wall.

use super::body::{Body, Powers};
use super::build::{Builder, Kind, Prim};
use super::input::Key;
use super::rect::Rect;
use super::test_support::{ON_FLOOR, ground, held, standing, steps};
use super::tuning::SIDE;

/// A flow diagram box as the view reports it: a large bordered card,
/// solid whole, not only its top and bottom borders.
#[test]
fn a_reported_box_is_solid_whole() {
    let card = Rect::new(100., 100., 250., 82.);
    let window = Rect::new(0., 0., 1000., 800.);
    let prim = |kind| Prim {
        kind,
        at: card,
        clip: window,
        order: 1,
    };
    let mut out = Vec::new();
    Builder::default().build(&[prim(Kind::Object)], 1000., 800., &mut out);
    assert_eq!(out, vec![card]);
    let bordered = Kind::Fill {
        shows: true,
        opaque: true,
        border: [1.; 4],
    };
    Builder::default().build(&[prim(bordered)], 1000., 800., &mut out);
    assert!(
        out.iter().all(|r| r.h <= 1.),
        "a card not reported: its edges only"
    );
}

/// Never inside `box_`, step after step, whatever it does.
fn never_inside(name: &str, body: &mut Body, keys: &[Key], jump: bool, box_: Rect) {
    let g = ground(&[box_]);
    let input = held(keys);
    for i in 0..steps(1.5) {
        body.step(input, jump && i == 0, &g, Powers::default());
        assert!(
            body.through_pending() || !body.rect().grown(-0.05).overlaps(&box_),
            "{name}: inside the box at step {i}: {:?}",
            body.rect()
        );
    }
}

#[test]
fn a_flow_box_cannot_be_entered_from_any_side() {
    // 250 × 82 at zoom 1, standing on the floor.
    let box_ = Rect::new(300., 318., 250., 82.);
    let g = ground(&[box_]);
    // Running at it from the left and from the right.
    let mut left = standing(200., ON_FLOOR, &g);
    never_inside("from the left", &mut left, &[Key::Right], false, box_);
    assert!(left.x + SIDE <= 300.01, "stopped at its side: {}", left.x);
    let mut right = standing(650., ON_FLOOR, &g);
    never_inside("from the right", &mut right, &[Key::Left], false, box_);
    assert!(right.x >= 549.99, "{}", right.x);
    // Falling on it from above: stands on top.
    let mut above = Body::new(400., 100.);
    never_inside("from above", &mut above, &[Key::Down], false, box_);
    assert!(
        (above.y - (318. - SIDE)).abs() < 0.01,
        "on its top: {}",
        above.y
    );
    // Jumping into it from below: a box hanging over the floor, too tall
    // to clear with a jump.
    let hanging = Rect::new(300., 250., 250., 82.);
    let g = ground(&[hanging]);
    let mut below = standing(400., ON_FLOOR, &g);
    never_inside("from below", &mut below, &[Key::Jump], true, hanging);
    assert!(
        (below.y - ON_FLOOR).abs() < 0.01,
        "bumped back down: {}",
        below.y
    );
}

#[test]
fn no_speed_goes_through_a_thin_floor_or_wall() {
    // A 1 px floor at y 300, a 1 px wall at x 500.
    let floor = Rect::new(0., 300., 800., 1.);
    let wall = Rect::new(500., 0., 1., 400.);
    let g = ground(&[floor, wall]);
    // Falling at the fastest (Down held, 1260 px/s: 10.5 px a step) from
    // the window's top.
    let mut falling = Body::new(100., 0.);
    for _ in 0..steps(1.) {
        falling.step(held(&[Key::Down]), false, &g, Powers::default());
    }
    assert!(
        (falling.y - (300. - SIDE)).abs() < 0.01,
        "on the floor: {}",
        falling.y
    );
    // Dashing into the wall.
    let dash = Powers {
        dash: true,
        ..Powers::default()
    };
    let mut dashing = Body::new(400., 200.);
    dashing.start_dash(held(&[Key::Right]));
    for _ in 0..steps(0.3) {
        dashing.step(held(&[Key::Right]), false, &g, dash);
    }
    assert!(
        dashing.x + SIDE <= 500.01,
        "stopped at the wall: {}",
        dashing.x
    );
}

/// A flow box moving a long way in one frame (its weight, its way back,
/// the forces) into the square pushes it out the side it was on, never
/// through to the other side, as shortest-way-out did from past the
/// box's middle.
#[test]
fn a_box_moving_into_the_square_pushes_it_back_out_its_side() {
    let window = |r: Rect| {
        let mut g = super::ground::Ground::new(800., 500.);
        g.rebuild(800., 500., &[r]);
        g
    };
    let box_at = |y: f32| Rect::new(300., y, 110., 36.);
    // (the box before, after, where the square is, where it must end)
    let cases = [
        // Under the square, rising 30: on its top.
        (
            box_at(300.),
            box_at(270.),
            Rect::square(340., 289., SIDE),
            270. - SIDE,
        ),
        // Over the square (it was under the box), falling 30: under it.
        (
            box_at(250.),
            box_at(280.),
            Rect::square(340., 286., SIDE),
            316.,
        ),
    ];
    for (was, now, square, y) in cases {
        let mut body = Body::new(square.x, square.y);
        assert!(body.settle(&window(now), Some(&window(was))));
        assert!(
            (body.y - y).abs() < 0.01,
            "{was:?} → {now:?}: at {}, not {y}",
            body.y
        );
    }
}

/// Sliding down a box's side, held against it, the square falls past its
/// bottom: the thin floor of the box's bottom border, under the square's
/// side by a float's rounding, never holds it in the air beside the box.
#[test]
fn a_box_s_bottom_edge_never_holds_the_square_beside_it() {
    let box_ = Rect::new(300., 200., 250., 82.);
    let border = Rect::new(300., 281., 250., 1.);
    let g = ground(&[box_, border]);
    for (name, at, key) in [
        ("right side", 550. - 0.01, Key::Left),
        ("left side", 300. - SIDE + 0.01, Key::Right),
    ] {
        let mut body = Body::new(at, 230.);
        for _ in 0..steps(1.) {
            body.step(held(&[key]), false, &g, Powers::default());
        }
        assert!(
            (body.y - ON_FLOOR).abs() < 0.01,
            "{name}: fell to the floor, not held at {}",
            body.y
        );
    }
}
