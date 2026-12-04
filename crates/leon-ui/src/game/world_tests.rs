//! A game's start, destinations, power-ups, hit-stops, falling off,
//! quitting, drawing between steps and the ground moving under it
//! (GAME-1).

use super::body::Body;
use super::ground::Ground;
use super::input::Key;
use super::place::{self, Reach};
use super::rect::{Rect, distance};
use super::timer::TIMED_FROM;
use super::tuning::{JUMP_HEIGHT, MAX_FRAME, POWER_TIME, SIDE, STEP};
use super::world::{Event, ITEM, Pickup, Power, QUIT_TIME, World};

/// A window 1200 × 600: a floor at 580 on the left half, shelves a jump
/// apart up to the right of it, and a tall tower on the right no jump
/// reaches. The bottom right is open.
fn ground() -> Ground {
    let mut ground = Ground::new(1200., 600.);
    ground.rebuild(
        1200.,
        600.,
        &[
            Rect::new(0., 580., 600., 20.),
            Rect::new(0., 520., 300., 10.),
            Rect::new(320., 440., 300., 10.),
            Rect::new(640., 360., 200., 10.),
            Rect::new(1000., 100., 200., 10.),
        ],
    );
    ground
}

/// Runs whole frames of 1/60 s for `seconds`.
fn play(world: &mut World, ground: &Ground, seconds: f32) {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * 60.).round() as usize;
    for _ in 0..frames {
        world.frame(1. / 60., ground);
    }
}

/// A game with the square standing at (`x`, `y`), things placed from there.
fn at(ground: &Ground, x: f32, y: f32, seed: u64) -> World {
    let mut world = World::new(ground, seed, false);
    world.start = (x, y);
    world.body = Body::new(x, y);
    world.body.place(ground);
    world.place(ground);
    world
}

/// Gives the square `power`: a power-up under it, picked up.
fn grant(world: &mut World, power: Power, ground: &Ground) {
    let me = world.body.rect();
    world.pickups = vec![Pickup {
        power,
        at: Rect::square(me.x, me.y, ITEM),
    }];
    world.frame(STEP * 1.5, ground);
    play(world, ground, 0.1);
}

/// Whether `item` sits on a top the square can get to from where it is,
/// with a plain jump.
fn reachable(world: &World, ground: &Ground, item: &Rect) -> bool {
    reachable_up_to(world, ground, item, 0.)
}

/// Whether `item` is on, or at most `lift` over, a top the square can get
/// to from where it is, with a plain jump.
fn reachable_up_to(world: &World, ground: &Ground, item: &Rect, lift: f32) -> bool {
    let mut platforms = Vec::new();
    place::platforms(ground, ITEM, &mut Vec::new(), &mut platforms);
    let mut seen = vec![false; platforms.len()];
    let reach = Reach {
        height: JUMP_HEIGHT,
        glide: false,
    };
    if let Some(from) = place::under(&platforms, &world.body.rect()) {
        place::reach_from(&platforms, from, reach, &mut seen, &mut Vec::new());
    }
    platforms.iter().zip(&seen).any(|(p, ok)| {
        let over = p.y - item.bottom();
        *ok && (-0.5..=lift + 0.5).contains(&over) && p.x0 <= item.x && item.right() <= p.x1
    })
}

#[test]
fn the_start_is_a_random_spot_on_the_ground() {
    let g = ground();
    let starts: Vec<(f32, f32)> = (0..20)
        .map(|seed| {
            let world = World::new(&g, seed, false);
            let start = Rect::square(world.start.0, world.start.1, SIDE);
            assert!(
                !g.hits(&start) && g.support(&start).is_some(),
                "seed {seed}: {start:?}"
            );
            assert!(start.y >= 60. - SIDE, "seed {seed}: not cramped at the top");
            assert_eq!(world.body.rect(), start, "seed {seed}: it starts there");
            world.start
        })
        .collect();
    assert!(starts.windows(2).any(|w| w[0] != w[1]), "picked at random");
}

#[test]
fn destinations_and_power_ups_go_where_the_square_can_get() {
    let g = ground();
    for seed in 0..40 {
        let world = at(&g, 100., 520. - SIDE, seed);
        let d = distance(world.goal.centre(), world.body.rect().centre());
        assert!((260. ..=900.).contains(&d), "seed {seed}: {d} away");
        assert!(
            world.goal.y > 150.,
            "seed {seed}: not on the tower {:?}",
            world.goal
        );
        // On a top, or floating within a jump of one (higher with a
        // power lying around).
        let powers = world
            .pickups
            .iter()
            .fold(world.powers(), |powers, p| p.power.add_to(powers));
        let lift = Reach::of(powers).height * 0.8;
        assert!(
            reachable_up_to(&world, &g, &world.goal, lift),
            "seed {seed}: {:?}",
            world.goal
        );
        assert!(!world.pickups.is_empty() && world.pickups.len() <= 4);
        for p in &world.pickups {
            assert!(reachable(&world, &g, &p.at), "seed {seed}: {p:?}");
            assert!(!g.hits(&p.at));
        }
    }
}

#[test]
fn reaching_and_picking_up_hold_the_world_still_a_moment() {
    let g = ground();
    let mut world = at(&g, 100., 520. - SIDE, 7);
    let me = world.body.rect();
    world.goal = Rect::square(me.x, me.y, ITEM);
    world.frame(STEP * 1.5, &g);
    assert!(
        world
            .events
            .iter()
            .any(|e| matches!(e, Event::Reached { .. }))
    );
    assert!(world.moving(), "held still: a hit-stop");
    // During the hit-stop the square does not move, the clock does.
    world.press(Key::Right);
    let (x, clock) = (world.body.x, world.clock);
    world.frame(0.03, &g);
    assert!((world.body.x - x).abs() < f32::EPSILON && world.clock > clock);
    play(&mut world, &g, 0.2);
    assert!(world.body.x > x, "moving again");
    // A power-up picked up runs for its time.
    world.input.release_all();
    grant(&mut world, Power::Wall, &g);
    let left: Vec<_> = world.active().collect();
    assert_eq!(left.len(), 1);
    assert!(
        left[0].1 < POWER_TIME[4] && left[0].1 > POWER_TIME[4] - 0.12,
        "{left:?}"
    );
}

#[test]
fn the_dash_key_works_only_with_the_dash_power() {
    let g = ground();
    let dashed = |world: &mut World| {
        world.press(Key::Dash);
        world.frame(STEP * 1.5, &g);
        world.release(Key::Dash);
        world.events.iter().any(|e| matches!(e, Event::Dashed))
    };
    let mut world = at(&g, 100., 520. - SIDE, 2);
    assert!(!dashed(&mut world), "no power: no dash");
    grant(&mut world, Power::Dash, &g);
    assert!(dashed(&mut world), "with the power");
}

#[test]
fn falling_off_the_bottom_starts_again_at_the_start() {
    let g = ground();
    let mut world = at(&g, 100., 520. - SIDE, 4);
    // Over the open bottom right, nothing under it.
    world.body = Body::new(900., 400.);
    let mut spawned = false;
    for _ in 0..120 {
        world.frame(1. / 60., &g);
        spawned |= world
            .events
            .iter()
            .any(|e| matches!(e, Event::Spawned { .. }));
    }
    assert!(spawned, "it popped in again");
    assert_eq!((world.body.x, world.body.y), (100., 520. - SIDE));
}

/// A world in each state quitting must leave.
fn states() -> Vec<(&'static str, World, Ground)> {
    let g = ground();
    let fresh = || at(&g, 100., 520. - SIDE, 3);
    let mut spawning = fresh();
    spawning.frame(0.05, &g);
    let mut held = fresh();
    held.press(Key::Right);
    held.press(Key::Jump);
    held.press(Key::Down);
    let mut dashing = fresh();
    grant(&mut dashing, Power::Dash, &g);
    dashing.press(Key::Right);
    dashing.press(Key::Dash);
    play(&mut dashing, &g, 0.08);
    let mut stopped = fresh();
    let me = stopped.body.rect();
    stopped.goal = Rect::square(me.x, me.y, ITEM);
    stopped.frame(STEP * 1.5, &g);
    let mut celebrating = fresh();
    let me = celebrating.body.rect();
    celebrating.goal = Rect::square(me.x, me.y, ITEM);
    play(&mut celebrating, &g, 0.15);
    let mut inactive = fresh();
    inactive.press(Key::Left);
    inactive.input.release_all();
    vec![
        ("spawning", spawning, g.clone()),
        ("keys held", held, g.clone()),
        ("mid-dash", dashing, g.clone()),
        ("hit-stop", stopped, g.clone()),
        ("celebrating", celebrating, g.clone()),
        ("window inactive", inactive, g),
    ]
}

#[test]
fn quitting_works_whatever_the_game_is_doing() {
    for (state, mut world, g) in states() {
        world.quit();
        assert!(!world.input.any(), "{state}: keys let go");
        world.press(Key::Right);
        world.press(Key::Jump);
        assert!(!world.input.any(), "{state}: no key once quitting");
        let at = (world.body.x, world.body.y);
        world.frame(QUIT_TIME / 2., &g);
        assert_eq!(
            (world.body.x, world.body.y),
            at,
            "{state}: the square stops"
        );
        assert!(!world.finished(), "{state}: folding away");
        world.frame(QUIT_TIME, &g);
        assert!(world.finished(), "{state}: gone");
    }
}

#[test]
fn frames_draw_the_square_between_its_steps() {
    let g = ground();
    // In the air: falling.
    let mut world = at(&g, 100., 520. - SIDE, 1);
    world.body = Body::new(100., 200.);
    world.frame(STEP * 10., &g);
    // Half a step left over: drawn half way between its last two steps.
    world.frame(STEP * 0.5, &g);
    let (_, y0) = world.body.prev;
    let y1 = world.body.y;
    assert!(y1 > y0, "falling");
    let (_, y) = world.drawn_at();
    assert!((y - (y0 + (y1 - y0) * 0.5)).abs() < 0.05, "{y0} {y} {y1}");
    // A stall moves the game on by `MAX_FRAME` at most.
    let clock = world.clock;
    world.frame(5., &g);
    assert!((world.clock - clock - MAX_FRAME).abs() < 1e-4);
}

#[test]
fn the_ground_carries_pushes_and_drops_the_square() {
    let g = ground();
    let shelf = Rect::new(0., 520., 300., 10.);
    let with = |shelf: Option<Rect>, over: Option<Rect>| {
        let mut after = Ground::new(1200., 600.);
        let mut solids: Vec<Rect> = g
            .solids()
            .iter()
            .copied()
            .filter(|r| *r != Rect::new(0., 520., 300., 10.))
            .collect();
        solids.extend(shelf);
        solids.extend(over);
        after.rebuild(1200., 600., &solids);
        after
    };
    let y = 520. - SIDE;
    // Scrolled up 10, or down 12: carried with it.
    for dy in [-10., 12.] {
        let mut world = at(&g, 100., y, 5);
        world.ground_changed(&g, &with(Some(shelf.shifted(0., dy)), None));
        assert!(
            (world.body.y - (y + dy)).abs() < 0.01,
            "{dy}: {}",
            world.body.y
        );
    }
    // Gone: it falls, onto the floor below.
    let mut world = at(&g, 100., y, 5);
    let gone = with(None, None);
    world.ground_changed(&g, &gone);
    play(&mut world, &gone, 1.);
    assert!(
        (world.body.y - (580. - SIDE)).abs() < 0.01,
        "{}",
        world.body.y
    );
    // Something drawn over it: pushed out the shortest way, up.
    let over = with(None, Some(Rect::new(0., 575., 400., 5.)));
    world.ground_changed(&gone, &over);
    assert!(!over.hits(&world.body.rect()));
    assert!(
        (world.body.y - (575. - SIDE)).abs() < 0.01,
        "{}",
        world.body.y
    );
}

#[test]
fn flags_are_timed_from_ten_points_fair_but_tight() {
    use super::timer::{FLOOR, limit};
    // (score, way in pixels, seconds)
    let cases = [
        (9, 440., None),
        (10, 440., Some(4.5)),
        (20, 440., Some(4.5 * 0.98_f32.powi(10))),
        (10, 0., Some(FLOOR)),
        (
            60,
            2000.,
            Some(FLOOR.max((2.5 + 2000. / 220.) * 0.98_f32.powi(50))),
        ),
    ];
    for (score, way, expected) in cases {
        let got = limit(score, way);
        match (got, expected) {
            (Some(g), Some(e)) => assert!((g - e).abs() < 0.01, "{score} {way}: {g}, not {e}"),
            (g, e) => assert_eq!(g, e, "{score} {way}"),
        }
    }
    // The 10th flag reached times the 11th; the 9th does not time the 10th.
    let g = ground();
    for (before, timed) in [(8, false), (9, true)] {
        let mut world = at(&g, 100., 520. - SIDE, 6);
        world.score = before;
        let me = world.body.rect();
        world.goal = Rect::square(me.x, me.y, ITEM);
        world.frame(STEP * 1.5, &g);
        assert_eq!(world.score, before + 1);
        assert_eq!(
            world.goal_time.is_some(),
            timed,
            "after {} points",
            before + 1
        );
        let told = world.events.iter().any(|e| matches!(e, Event::Timed));
        assert_eq!(told, timed, "the banner at 10 points only");
    }
}

#[test]
fn a_flag_run_out_goes_elsewhere_the_streak_back_to_ten() {
    let g = ground();
    let mut world = at(&g, 100., 520. - SIDE, 8);
    world.score = 12;
    world.goal_since = 0.;
    world.goal_time = Some((0.02, 4.));
    let old = world.goal;
    let mut expired = false;
    for _ in 0..6 {
        world.frame(STEP, &g);
        expired |= world
            .events
            .iter()
            .any(|e| matches!(e, Event::Expired { .. }));
    }
    assert!(expired, "it ran out");
    assert_ne!(world.goal, old, "marked somewhere else");
    assert_eq!(world.score, TIMED_FROM, "the streak back to ten");
    assert!(
        world
            .goal_time
            .is_some_and(|(left, total)| total >= 3. && left <= total)
    );
}

#[test]
fn a_flag_s_time_stops_during_hit_stops_and_before_it_shows() {
    let g = ground();
    let mut world = at(&g, 100., 520. - SIDE, 9);
    world.score = 15;
    world.goal_since = 0.;
    world.goal_time = Some((2., 4.));
    // A power-up picked: a hit-stop.
    let me = world.body.rect();
    world.pickups = vec![Pickup {
        power: Power::Glide,
        at: Rect::square(me.x, me.y, ITEM),
    }];
    world.frame(STEP * 1.5, &g);
    let left = world.goal_time.map(|t| t.0);
    world.frame(0.03, &g);
    assert_eq!(world.goal_time.map(|t| t.0), left, "held still");
    play(&mut world, &g, 0.2);
    assert!(world.goal_time.is_some_and(|t| t.0 < 1.85), "running again");
    // Not yet shown (popping in): not running.
    world.goal_since = world.clock + 1.;
    let left = world.goal_time.map(|t| t.0);
    play(&mut world, &g, 0.3);
    assert_eq!(world.goal_time.map(|t| t.0), left, "not shown yet");
}

#[test]
fn a_power_picked_again_adds_its_time_up_to_three_times_it() {
    use super::world::{STACK, stacked};
    // (left, base time, after)
    let cases = [
        (0., 15., 15.),
        (5., 15., 20.),
        (40., 15., 45.),
        (45., 15., 45.),
    ];
    for (left, time, after) in cases {
        assert!(
            (stacked(left, time) - after).abs() < 1e-4,
            "{left} + {time}"
        );
    }
    assert!((STACK - 3.).abs() < f32::EPSILON);
    // Picked twice in a row: twice its time, its bar's whole too.
    let g = ground();
    let mut world = at(&g, 100., 520. - SIDE, 12);
    for _ in 0..2 {
        grant(&mut world, Power::Glide, &g);
    }
    let left = world
        .active()
        .find(|(p, _)| *p == Power::Glide)
        .map(|(_, l)| l);
    assert!(
        left.is_some_and(|l| l > POWER_TIME[2] * 2. - 0.3),
        "{left:?}"
    );
    assert!((world.total(Power::Glide) - left.unwrap_or(0.)).abs() < 0.2);
}
