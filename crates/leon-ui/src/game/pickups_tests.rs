//! Power-ups lying around (GAME-1): each new flag adds one until there are
//! `MOST_PICKUPS`, those lying there stay put until picked up, and one
//! whose ground goes moves elsewhere, visibly.

use super::ground::Ground;
use super::placing::{MOST_ALIKE, MOST_PICKUPS};
use super::rect::Rect;
use super::test_support::{ON_FLOOR, ground, standing};
use super::tuning::STEP;
use super::world::{Event, ITEM, Pickup, Power, World};

/// The floor and two shelves a jump above it.
fn map() -> Ground {
    ground(&[
        Rect::new(100., 320., 200., 10.),
        Rect::new(450., 330., 200., 10.),
    ])
}

/// Runs whole frames of 1/60 s for `seconds`.
fn play(world: &mut World, ground: &Ground, seconds: f32) {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * 60.).round() as usize;
    for _ in 0..frames {
        world.frame(1. / 60., ground);
    }
}

/// The flag put under the square and reached; the world let go again.
fn reach_flag(world: &mut World, ground: &Ground) {
    let me = world.body.rect();
    world.goal = Rect::square(me.x, me.y, ITEM);
    world.goal_since = world.clock;
    let score = world.score;
    world.frame(STEP * 1.5, ground);
    assert_eq!(world.score, score + 1, "flag reached");
    play(world, ground, 0.5);
}

/// Every power-up apart from the others, the flag and the ground; no
/// kind more than `MOST_ALIKE` times.
fn check_apart(world: &World, ground: &Ground) {
    for (i, p) in world.pickups.iter().enumerate() {
        assert!(!ground.hits(&p.at), "{p:?} in the ground");
        assert!(!p.at.overlaps(&world.goal), "{p:?} on the flag");
        for q in &world.pickups[i + 1..] {
            assert!(!p.at.overlaps(&q.at), "{p:?} on {q:?}");
        }
    }
    for kind in Power::ALL {
        let alike = world.pickups.iter().filter(|p| p.power == kind).count();
        assert!(alike <= MOST_ALIKE, "{alike} × {kind:?}");
    }
}

#[test]
fn each_flag_adds_one_power_up_and_those_lying_there_stay() {
    for seed in 0..12 {
        let g = map();
        let mut world = World::new(&g, seed, false);
        world.body = standing(380., ON_FLOOR, &g);
        assert_eq!(world.pickups.len(), 1, "seed {seed}: one to start with");
        for flag in 1..=6 {
            let before: Vec<Pickup> = world.pickups.clone();
            reach_flag(&mut world, &g);
            for p in &before {
                assert!(
                    world.pickups.contains(p),
                    "seed {seed}, flag {flag}: {p:?} kept"
                );
            }
            let want = (before.len() + 1).min(MOST_PICKUPS);
            assert_eq!(world.pickups.len(), want, "seed {seed}, flag {flag}");
            check_apart(&world, &g);
        }
    }
}

#[test]
fn a_power_up_picked_up_frees_a_place_for_the_next_flag() {
    let g = map();
    let mut world = World::new(&g, 3, false);
    world.body = standing(380., ON_FLOOR, &g);
    for _ in 0..MOST_PICKUPS {
        reach_flag(&mut world, &g);
    }
    assert_eq!(world.pickups.len(), MOST_PICKUPS, "full");
    let picked = world.pickups[0];
    world.body = standing(picked.at.x, picked.at.bottom() - 20., &g);
    world.frame(STEP * 1.5, &g);
    assert!(!world.pickups.contains(&picked), "picked up");
    assert_eq!(world.pickups.len(), MOST_PICKUPS - 1);
    play(&mut world, &g, 0.5);
    reach_flag(&mut world, &g);
    assert_eq!(world.pickups.len(), MOST_PICKUPS, "the place taken again");
    check_apart(&world, &g);
}

#[test]
fn a_power_up_stays_put_unless_something_covers_it() {
    let g = map();
    let mut world = World::new(&g, 5, false);
    world.body = standing(380., ON_FLOOR, &g);
    let shelf = Rect::square(150., 320. - ITEM, ITEM);
    world.pickups = vec![Pickup {
        power: Power::Glide,
        at: shelf,
    }];
    world.events.clear();
    // Its shelf gone: it floats where it was.
    let gone = ground(&[Rect::new(450., 330., 200., 10.)]);
    world.ground_changed(&g, &gone);
    assert_eq!(world.pickups[0].at, shelf, "kept on the screen");
    // A block over it, no free spot near: elsewhere, visibly.
    let block = ground(&[Rect::new(60., 220., 300., 170.)]);
    world.ground_changed(&gone, &block);
    assert_eq!(world.pickups.len(), 1, "still there");
    let moved = world.pickups[0];
    assert_eq!(moved.power, Power::Glide);
    assert_ne!(moved.at, shelf, "elsewhere");
    assert!(!block.hits(&moved.at));
    let puffs = world
        .events
        .iter()
        .filter(|e| matches!(e, Event::Moved { .. }))
        .count();
    assert_eq!(puffs, 2, "a puff where it was and where it lands");
}
