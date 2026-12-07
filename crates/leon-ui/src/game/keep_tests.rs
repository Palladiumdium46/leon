//! The ground read again (GAME-1): the flag and the power-ups keep their
//! place on the screen, nudged out of what comes over them, re-placed only
//! with no free spot near; floating flags; the game's card as ground.

use super::ground::Ground;
use super::keep::NUDGE;
use super::place::{self, Reach};
use super::placing::FLOAT_LOW;
use super::rect::{Rect, distance};
use super::scene::CARD;
use super::test_support::{ON_FLOOR, ground, standing};
use super::tuning::{JUMP_HEIGHT, SIDE};
use super::world::{Event, ITEM, World};

/// A shelf over the floor.
const SHELF: Rect = Rect::new(100., 300., 300., 10.);

/// A game on the floor and `SHELF`, the square at x 600, the flag on the
/// shelf, timed.
fn game() -> (Ground, World) {
    let g = ground(&[SHELF]);
    let mut world = World::new(&g, 4, false);
    world.body = standing(600., ON_FLOOR, &g);
    world.goal = Rect::square(200., SHELF.y - ITEM, ITEM);
    world.goal_since = 0.;
    world.goal_time = Some((3., 5.));
    world.pickups.clear();
    world.events.clear();
    (g, world)
}

fn moved(world: &World) -> bool {
    world
        .events
        .iter()
        .any(|e| matches!(e, Event::Moved { .. }))
}

#[test]
fn the_flag_keeps_its_place_when_the_view_changes() {
    let (g, mut world) = game();
    let goal = world.goal;
    // Another page: the shelf gone, other things elsewhere. The flag
    // floats where it was, its time running on.
    let other = ground(&[Rect::new(500., 200., 200., 10.)]);
    world.ground_changed(&g, &other);
    assert_eq!(world.goal, goal, "kept on the screen");
    assert!(!moved(&world), "not re-placed");
    assert_eq!(world.goal_time, Some((3., 5.)), "its time runs on");
    // Its shelf scrolled a little: carried with it.
    let (g, mut world) = game();
    let scrolled = ground(&[SHELF.shifted(0., -12.)]);
    world.ground_changed(&g, &scrolled);
    assert_eq!(world.goal, goal.shifted(0., -12.));
}

#[test]
fn something_over_the_flag_nudges_it_or_moves_it_elsewhere() {
    // A line of text drawn over it, with room just above.
    let (g, mut world) = game();
    let goal = world.goal;
    let over = ground(&[SHELF, Rect::new(150., goal.y - 2., 120., 10.)]);
    world.ground_changed(&g, &over);
    assert!(!over.hits(&world.goal), "out of it");
    assert!(
        distance(world.goal.centre(), goal.centre()) <= NUDGE,
        "near"
    );
    assert!(!moved(&world), "nudged, not re-placed");
    // A big block over it: no free spot near, it goes elsewhere, seen
    // going, its time running on.
    let (g, mut world) = game();
    let block = ground(&[SHELF, Rect::new(60., 200., 380., 160.)]);
    world.clock = 7.;
    world.ground_changed(&g, &block);
    assert!(!block.hits(&world.goal));
    assert!(distance(world.goal.centre(), goal.centre()) > NUDGE);
    assert!(moved(&world), "a puff where it was");
    assert!((world.goal_since - 7.).abs() < 1e-4, "pops in, hint shown");
    assert_eq!(world.goal_time, Some((3., 5.)), "its time runs on");
}

#[test]
fn floating_flags_have_room_and_are_within_a_jump() {
    let g = ground(&[SHELF, Rect::new(450., 330., 200., 10.)]);
    let mut floating = 0;
    for seed in 0..40 {
        let mut world = World::new(&g, seed, false);
        world.body = standing(600., ON_FLOOR, &g);
        world.pickups.clear();
        let mut platforms = Vec::new();
        place::platforms(&g, ITEM, &mut Vec::new(), &mut platforms);
        let allowed = vec![true; platforms.len()];
        world.platforms = platforms.clone();
        let Some(at) = world.floating_spot(&g, &allowed, &[]) else {
            continue;
        };
        floating += 1;
        assert!(!g.hits(&at.grown(3.)), "seed {seed}: room round {at:?}");
        let under = platforms
            .iter()
            .filter(|p| p.x0 <= at.x && at.right() <= p.x1 + ITEM && p.y > at.bottom())
            .map(|p| p.y)
            .fold(f32::MAX, f32::min);
        let high = under - at.bottom();
        let most = Reach::of(world.powers()).height * 0.8;
        assert!(
            (FLOAT_LOW..=most).contains(&high),
            "seed {seed}: {high} over its ground"
        );
        assert!(high < JUMP_HEIGHT, "a plain jump gets there");
        let way_up = Rect::new(at.x, at.y, ITEM, under - at.y - 0.5);
        assert!(!g.hits(&way_up), "seed {seed}: nothing in the way");
    }
    assert!(floating > 30, "found {floating} times in 40");
    // About 40 % of the flags float.
    let afloat = (0..100)
        .filter(|&seed| {
            let world = World::new(&g, seed, false);
            g.support(&world.goal).is_none()
        })
        .count();
    assert!((25..=55).contains(&afloat), "{afloat} in 100 float");
}

#[test]
fn the_game_s_card_is_ground_that_carries_and_pushes() {
    let card = Rect::new(300., 250., 230., 92.);
    let with = |card: Rect| {
        let mut g = ground(&[card]);
        g.set_objects([(CARD, card)].into_iter());
        g
    };
    // Standing on the card, dragged far: carried along.
    let g = with(card);
    let mut world = World::new(&g, 2, false);
    world.body = standing(350., card.y - SIDE, &g);
    let to = card.shifted(-220., 60.);
    let after = with(to);
    world.ground_changed(&g, &after);
    assert!((world.body.x - 130.).abs() < 0.01 && (world.body.y - (to.y - SIDE)).abs() < 0.01);
    assert!(after.support(&world.body.rect()).is_some(), "still on it");
    // Folded to its title bar: still on its top.
    let folded = Rect { h: 30., ..to };
    let small = with(folded);
    world.ground_changed(&after, &small);
    assert!(small.support(&world.body.rect()).is_some());
    // Dropped over the square: the square is pushed out.
    let g = with(card);
    let mut world = World::new(&g, 2, false);
    world.body = standing(700., ON_FLOOR, &g);
    let over = Rect::new(650., 330., 230., 92.);
    let after = with(over);
    world.ground_changed(&g, &after);
    assert!(!after.hits(&world.body.rect()), "out of the card");
    // Flags and power-ups never inside it.
    for seed in 0..30 {
        let world = World::new(&g, seed, false);
        assert!(!world.goal.overlaps(&card), "seed {seed}: flag in the card");
        assert!(world.pickups.iter().all(|p| !p.at.overlaps(&card)));
    }
}

#[test]
fn under_a_scrim_things_go_only_in_its_panel() {
    // A drawer's panel with two lines in it; under the scrim, nothing.
    let panel = Rect::new(150., 80., 500., 300.);
    let mut g = ground(&[
        Rect::new(200., 330., 300., 10.),
        Rect::new(250., 260., 300., 10.),
    ]);
    g.set_open(&[panel]);
    for seed in 0..30 {
        let world = World::new(&g, seed, false);
        assert!(
            panel.contains(&world.goal),
            "seed {seed}: flag {:?}",
            world.goal
        );
        for p in &world.pickups {
            assert!(panel.contains(&p.at), "seed {seed}: {p:?}");
        }
    }
    // Open over a flag left outside it: the flag goes into the panel.
    let (before, mut world) = game();
    world.goal = Rect::square(700., ON_FLOOR, ITEM);
    world.ground_changed(&before, &g);
    assert!(panel.contains(&world.goal), "{:?}", world.goal);
    assert!(moved(&world), "seen going");
}

/// Scrolling up and down a page of lines, by small and big steps: the flag
/// and the power-ups always stay in the window, none lost. A line scrolled
/// near the bottom once carried its flag past the window's edge, a few
/// pixels at a time.
#[test]
fn scrolling_keeps_the_flag_and_power_ups_in_the_window() {
    use super::rng::Rng;
    let lines: Vec<Rect> = (0..60_u8)
        .map(|k| {
            let indent = f32::from(k % 3) * 30.;
            let width = 300. + f32::from(k % 5) * 40.;
            Rect::new(40. + indent, 20. + f32::from(k) * 22., width, 12.)
        })
        .collect();
    let page = |offset: f32| {
        let mut ground = Ground::new(800., 500.);
        let shown: Vec<Rect> = lines
            .iter()
            .map(|r| r.shifted(0., offset))
            .filter(|r| r.y > 0. && r.bottom() < 500.)
            .collect();
        ground.rebuild(800., 500., &shown);
        ground
    };
    let inside = |r: &Rect| r.x >= 0. && r.y >= 0. && r.right() <= 800. && r.bottom() <= 500.;
    for seed in 1..=60_u64 {
        let mut rng = Rng::new(seed);
        let mut offset = 0.;
        let mut g = page(offset);
        let mut world = World::new(&g, seed, false);
        let pickups = world.pickups.len();
        for frame in 0..300 {
            let step = [-60., -30., -8., -3., 0., 3., 8., 30., 60.][rng.below(9)];
            offset = f32::clamp(offset + step, -1000., 200.);
            let next = page(offset);
            world.ground_changed(&g, &next);
            g = next;
            assert!(
                inside(&world.goal),
                "seed {seed} frame {frame}: flag {:?}",
                world.goal
            );
            for p in &world.pickups {
                assert!(
                    inside(&p.at),
                    "seed {seed} frame {frame}: power-up {:?}",
                    p.at
                );
            }
            assert_eq!(
                world.pickups.len(),
                pickups,
                "seed {seed} frame {frame}: one lost"
            );
        }
    }
}
