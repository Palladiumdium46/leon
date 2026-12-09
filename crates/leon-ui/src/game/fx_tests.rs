//! The game's power effects (GAME-1): each power's sparks go their way
//! and age in its colours, a power's move bursts in them, and none show
//! with reduced motion.

use super::fx::{Emitter, Fx, Tint};
use super::world::{Event, Power};

/// The sparks' ages and places at `at` seconds into 0.1 s of `spark`
/// from a square in (50, 50) facing right.
fn sparks(power: Power, still: bool, at: f32) -> Vec<(u8, (f32, f32))> {
    let mut fx = Fx::new(still, 7);
    let from = Emitter {
        power,
        middle: (50., 50.),
        half: 5.5,
        facing: 1.,
    };
    for frame in 0_u8..6 {
        fx.trail(f32::from(frame) / 60., None, None, Some(from));
    }
    fx.dots(at)
        .filter_map(|d| match d.tint {
            Tint::Spark(p, age) if p == power => Some((age, d.at)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_power_sparks_from_its_side_ageing_and_not_with_reduced_motion() {
    // Which way each power's sparks went from the middle (below,
    // behind, above), and a moment they have all aged.
    type Way = fn((f32, f32)) -> bool;
    let went: [(Power, Way, f32); 4] = [
        (Power::Jet, |(_, y)| y > 55., 0.2),
        (Power::Dash, |(x, _)| x < 45., 0.17),
        (Power::Glide, |(_, y)| y < 51., 0.33),
        (Power::Wall, |(x, y)| x < 56. && y < 56., 0.25),
    ];
    for (power, way, late) in went {
        let young = sparks(power, false, 0.09);
        assert!(young.len() >= 10, "{power:?}: {young:?}");
        assert!(young.iter().any(|(age, _)| *age == 0), "{power:?}");
        assert!(young.iter().all(|(_, at)| way(*at)), "{power:?}: {young:?}");
        let old = sparks(power, false, late);
        assert!(!old.is_empty(), "{power:?}");
        assert!(old.iter().all(|(age, _)| *age > 0), "{power:?}: {old:?}");
        assert_eq!(sparks(power, true, 0.09), Vec::new(), "{power:?}");
    }
}

#[test]
fn a_power_move_bursts_in_its_colour() {
    let at = (50., 50.);
    let cases = [
        (Event::Jumped { at, high: true }, Some(Power::High)),
        (Event::Jumped { at, high: false }, None),
        (Event::Doubled { at }, Some(Power::Double)),
        (Event::Kicked { at, side: 1. }, Some(Power::Wall)),
    ];
    for (event, burst) in cases {
        let mut fx = Fx::new(false, 3);
        fx.react(&[event], 0., at);
        let powers: Vec<Power> = fx
            .dots(0.05)
            .filter_map(|d| match d.tint {
                Tint::Spark(power, _) => Some(power),
                _ => None,
            })
            .collect();
        match burst {
            Some(power) => {
                assert!(powers.len() >= 8, "{event:?}: {powers:?}");
                assert!(powers.iter().all(|p| *p == power), "{event:?}: {powers:?}");
            }
            None => assert_eq!(powers, Vec::new(), "{event:?}"),
        }
    }
}
