//! The small and jet pack powers (GAME-1): small, the square runs between
//! lines too close for it, and grows back only where it fits; on the jet
//! pack, the jump held in the air climbs, let go it falls.

use super::body::Powers;
use super::input::Key;
use super::rect::Rect;
use super::test_support::{ON_FLOOR, ground, held, run, standing, steps};
use super::tuning::{JUMP_HEIGHT, SIDE, SMALL_SIDE};

/// A line 8 over a shelf from x 200: a gap the small square fits in, the
/// whole one not.
fn corridor() -> super::ground::Ground {
    ground(&[
        Rect::new(0., 320., 800., 12.),
        Rect::new(200., 300., 600., 12.),
    ])
}

fn small() -> Powers {
    Powers {
        small: true,
        ..Powers::default()
    }
}

#[test]
fn small_it_runs_between_lines_too_close_for_it() {
    let g = corridor();
    // (powers, whether it gets in under the line from x 200)
    let cases = [(Powers::default(), false), (small(), true)];
    for (powers, gets_in) in cases {
        let mut body = standing(100., 320. - SIDE, &g);
        run(&mut body, &g, held(&[Key::Right]), powers, 1.5, false);
        assert_eq!(body.x > 260., gets_in, "{powers:?}: at x {}", body.x);
        assert!((body.rect().bottom() - 320.).abs() < 0.5, "on the shelf");
        let side = if powers.small { SMALL_SIDE } else { SIDE };
        assert!((body.side() - side).abs() < 1e-3, "side {}", body.side());
    }
}

#[test]
fn it_grows_back_only_where_it_fits() {
    let g = corridor();
    let mut body = standing(100., 320. - SIDE, &g);
    run(&mut body, &g, held(&[Key::Right]), small(), 1.5, false);
    // The power gone under the line: small still.
    run(&mut body, &g, held(&[]), Powers::default(), 0.5, false);
    assert!((body.side() - SMALL_SIDE).abs() < 1e-3, "no room: small");
    // Out from under it: whole again, on its feet.
    run(
        &mut body,
        &g,
        held(&[Key::Left]),
        Powers::default(),
        2.,
        false,
    );
    assert!(body.x < 190., "out: x {}", body.x);
    assert!((body.side() - SIDE).abs() < 1e-3, "grown back");
    assert!((body.rect().bottom() - 320.).abs() < 0.5, "feet kept");
}

#[test]
fn the_jet_pack_climbs_while_the_jump_is_held_and_falls_let_go() {
    let jet = Powers {
        jet: true,
        ..Powers::default()
    };
    let g = ground(&[]);
    // Held: far higher than a jump, still climbing.
    let mut body = standing(100., ON_FLOOR, &g);
    let (top, _) = run(&mut body, &g, held(&[Key::Jump]), jet, 1.2, true);
    assert!(
        ON_FLOOR - top > 2. * JUMP_HEIGHT,
        "climbed {}",
        ON_FLOOR - top
    );
    assert!(body.vy < 0. && body.jetting(), "still climbing");
    // Let go: back down on the floor.
    run(&mut body, &g, held(&[]), jet, 2., false);
    assert!(body.grounded() && (body.y - ON_FLOOR).abs() < 0.5, "landed");
    // Without the power, the same keys: a jump, no higher.
    let mut body = standing(100., ON_FLOOR, &g);
    let (top, _) = run(
        &mut body,
        &g,
        held(&[Key::Jump]),
        Powers::default(),
        1.2,
        true,
    );
    assert!(
        ON_FLOOR - top < JUMP_HEIGHT + 5.,
        "a jump: {}",
        ON_FLOOR - top
    );
    let _ = steps(0.);
}
