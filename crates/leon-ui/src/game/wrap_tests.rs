//! The wrap power (GAME-1, GAME-2): out of one side of the window, in at
//! the other, up and down too; without it, the window's edges hold.

use leon_domain::CompanionPower;

use super::body::{Body, Powers};
use super::ground::Ground;
use super::input::Key;
use super::power::Power;
use super::test_support::{ON_FLOOR, ground, held, standing, steps};
use super::tuning::SIDE;

const WRAP: Powers = Powers {
    wrap: true,
    high: false,
    double: false,
    glide: false,
    dash: false,
    wall: false,
    small: false,
    jet: false,
};

/// Every y it went through in `seconds`, `keys` held.
fn path(body: &mut Body, g: &Ground, keys: &[Key], powers: Powers, seconds: f32) -> Vec<f32> {
    (0..steps(seconds))
        .map(|_| {
            body.step(held(keys), false, g, powers);
            body.y
        })
        .collect()
}

#[test]
fn running_off_a_side_comes_in_at_the_other() {
    let g = ground(&[]);
    // (from x, key, where it must be after: the other side)
    for (from, key, other) in [(5., Key::Left, 700.0..800.), (780., Key::Right, 0.0..100.)] {
        let wrapped = |x: f32| other.contains(&x);
        let mut body = standing(from, ON_FLOOR, &g);
        path(&mut body, &g, &[key], WRAP, 0.3);
        assert!(wrapped(body.x), "{key:?} from {from}: at {}", body.x);
        assert!(
            (body.y - ON_FLOOR).abs() < 0.01,
            "still on the floor: {}",
            body.y
        );
        let mut held_back = standing(from, ON_FLOOR, &g);
        path(&mut held_back, &g, &[key], Powers::default(), 0.3);
        assert!(
            (0.0..=800. - SIDE).contains(&held_back.x) && !wrapped(held_back.x),
            "{key:?} without it: held at the edge, {}",
            held_back.x
        );
    }
}

#[test]
fn falling_off_the_bottom_comes_in_at_the_top_and_flying_off_the_top_at_the_bottom() {
    // Nothing to stand on.
    let g = Ground::new(800., 500.);
    let mut falling = Body::new(400., 450.);
    let ys = path(&mut falling, &g, &[], WRAP, 0.5);
    assert!(ys.iter().any(|y| *y < 50.), "came in at the top: {ys:?}");
    let mut gone = Body::new(400., 450.);
    path(&mut gone, &g, &[], Powers::default(), 0.5);
    assert!(gone.y > 500., "without it, off the bottom: {}", gone.y);
    // Up on the jet pack, the jump held.
    let jet = Powers { jet: true, ..WRAP };
    let mut flying = Body::new(400., 60.);
    let ys = path(&mut flying, &g, &[Key::Jump], jet, 0.6);
    assert!(
        ys.iter().any(|y| *y > 400.),
        "came in at the bottom: {ys:?}"
    );
    let mut stopped = Body::new(400., 60.);
    let ys = path(
        &mut stopped,
        &g,
        &[Key::Jump],
        Powers { wrap: false, ..jet },
        0.6,
    );
    assert!(
        ys.iter().all(|y| *y >= 0. && *y < 100.),
        "without it, under the top: {ys:?}"
    );
}

/// Settings offers every power to Leon alone, the wrap too.
#[test]
fn every_power_can_be_leon_alone_s() {
    for c in CompanionPower::ALL {
        assert!(
            Power::ALL.iter().any(|p| p.companion() == c),
            "{c:?} is a power"
        );
    }
    assert_eq!(CompanionPower::ALL.len(), Power::ALL.len());
    assert!(super::alone::powers_of(&[CompanionPower::Wrap]).wrap);
}
