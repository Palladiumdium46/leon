//! The square never ends inside a flow box (GAME-1): random boxes moving
//! (weight, forces, returns, pans, zooms) under a square running, jumping,
//! dashing, dropping and falling at random, many seeds, through the real
//! carrying, push-out and physics.

use super::ground::Ground;
use super::input::Key;
use super::rect::Rect;
use super::rng::Rng;
use super::world::{Event, Power, World};

const WIDTH: f32 = 1000.;
const HEIGHT: f32 = 700.;

/// The boxes (with their ids), a floor far down, as a ground.
fn ground_of(boxes: &[Rect], ids: &[u64]) -> Ground {
    let mut solids = boxes.to_vec();
    solids.push(Rect::new(0., 660., WIDTH, 40.));
    let mut g = Ground::new(WIDTH, HEIGHT);
    g.rebuild(WIDTH, HEIGHT, &solids);
    g.set_objects(ids.iter().copied().zip(boxes.iter().copied()));
    g
}

/// How the boxes move this frame.
fn move_boxes(boxes: &mut [Rect], rng: &mut Rng, mode: usize, square: &Rect) {
    match mode {
        // Forces: each a little, any way.
        0 => {
            for b in boxes.iter_mut() {
                *b = b.shifted(rng.between(-3., 3.), rng.between(-3., 3.));
            }
        }
        // Weight: the box under the square sinks, then comes back.
        1 | 2 => {
            let dy = if mode == 1 {
                rng.between(0., 6.)
            } else {
                rng.between(-6., 0.)
            };
            for b in boxes.iter_mut() {
                if square.x < b.right()
                    && b.x < square.right()
                    && (b.y - square.bottom()).abs() < 30.
                {
                    *b = b.shifted(0., dy);
                }
            }
        }
        // A pan: all together, sometimes far.
        3 => {
            let (dx, dy) = (rng.between(-60., 60.), rng.between(-60., 60.));
            for b in boxes.iter_mut() {
                *b = b.shifted(dx, dy);
            }
        }
        // A zoom round a point.
        4 => {
            let k = rng.between(0.9, 1.1);
            let (cx, cy) = (rng.between(200., 800.), rng.between(150., 550.));
            for b in boxes.iter_mut() {
                *b = Rect::new(cx + (b.x - cx) * k, cy + (b.y - cy) * k, b.w * k, b.h * k);
            }
        }
        // A fast sweep: one box, far, any way.
        5 => {
            let i = rng.below(boxes.len());
            let way = rng.below(4);
            let far = rng.between(20., 150.);
            let (dx, dy) = [(far, 0.), (-far, 0.), (0., far), (0., -far)][way];
            boxes[i] = boxes[i].shifted(dx, dy);
        }
        // A box rising fast under the square.
        6 => {
            for b in boxes.iter_mut() {
                if square.x < b.right() && b.x < square.right() && b.y > square.bottom() {
                    *b = b.shifted(0., -rng.between(5., 45.));
                }
            }
        }
        _ => {}
    }
}

/// Runs one seed for `frames`; the first frame the square ends inside a
/// box, with what happened.
fn run(seed: u64, frames: usize) -> Option<String> {
    let mut rng = Rng::new(seed);
    let mut boxes: Vec<Rect> = (0..6)
        .map(|_| Rect::new(rng.between(50., 850.), rng.between(150., 600.), 110., 36.))
        .collect();
    let mut ids: Vec<u64> = (0..6).collect();
    let mut next = 6;
    let mut ground = ground_of(&boxes, &ids);
    let mut world = World::new(&ground, seed, true);
    world.grant(Power::Dash, 1000.);
    world.grant(Power::Double, 1000.);
    let keys = [Key::Left, Key::Right, Key::Jump, Key::Down, Key::Dash];
    let mut mode = 0;
    for frame in 0..frames {
        if rng.below(20) == 0 {
            mode = rng.below(8);
        }
        for key in keys {
            if rng.below(12) == 0 {
                if rng.below(2) == 0 {
                    world.press(key);
                } else {
                    world.release(key);
                }
            }
        }
        let before = ground;
        let was = world.body.rect();
        // Dropping through a box at the frame's start: ending past it, or
        // under it when it moved meanwhile, is the drop, not a crossing.
        let passing = world.body.through_pending();
        let old = boxes.clone();
        let old_ids_before = ids.clone();
        move_boxes(&mut boxes, &mut rng, mode, &was);
        // Boxes push each other apart in the diagram: one moved into
        // another stays where it was.
        for i in 0..boxes.len() {
            let into = (0..boxes.len()).any(|j| j != i && boxes[i].overlaps(&boxes[j]));
            if into && !old[i].overlaps(&old[(i + 1) % old.len()]) {
                boxes[i] = old[i];
            }
        }
        // Keep them in the window: one going out is a new box elsewhere.
        for (b, id) in boxes.iter_mut().zip(&mut ids) {
            if b.w < 40.
                || b.w > 300.
                || b.y < 40.
                || b.bottom() > 640.
                || b.x < 0.
                || b.right() > WIDTH
            {
                *b = Rect::new(rng.between(50., 850.), rng.between(150., 600.), 110., 36.);
                *id = next;
                next += 1;
            }
        }
        let old_ids = ids.clone();
        ground = ground_of(&boxes, &ids);
        world.ground_changed(&before, &ground);
        world.frame(1. / 60., &ground);
        let me = world.body.rect().grown(-0.05);
        // Out of a side of the window with the wrap, in at the other: a
        // jump across the window, not a crossing (where it lands is judged
        // below).
        let wrapped = (me.x - was.x).abs() > WIDTH / 2. || (me.y - was.y).abs() > HEIGHT / 2.;
        if passing
            || world.body.through_pending()
            || world
                .events
                .iter()
                .any(|e| matches!(e, Event::Dropped { .. }))
        {
            continue;
        }
        let across = |a: &Rect, b: &Rect| a.x < b.right() && b.x < a.right();
        // A box that swept into the square pushed it, out of a squeeze
        // too: where that puts it is judged below, never inside a box.
        let pushed = old
            .iter()
            .zip(&boxes)
            .any(|(o, b)| super::follow::swept(o, b, &was));
        for ((o, b), (was_id, id)) in old
            .iter()
            .zip(&boxes)
            .zip(old_ids_before.iter().zip(&old_ids))
        {
            if was_id != id {
                continue;
            }
            let above = was.bottom() <= o.y + 1. && across(&was, o);
            let below = me.y >= b.bottom() - 1. && across(&me, b);
            let rows = |a: &Rect, b: &Rect| a.y < b.bottom() && b.y < a.bottom();
            let left =
                was.right() <= o.x + 1. && rows(&was, o) && me.x >= b.right() - 1. && rows(&me, b);
            let right =
                was.x >= o.right() - 1. && rows(&was, o) && me.right() <= b.x + 1. && rows(&me, b);
            if !pushed && !wrapped && (above && below || left || right) {
                return Some(format!(
                    "seed {seed} frame {frame} mode {mode}: square went across {o:?} ({was:?}) to under {b:?} ({me:?}) old {old:?} new {boxes:?}"
                ));
            }
        }
        if let Some(b) = boxes.iter().find(|b| b.overlaps(&me)) {
            return Some(format!(
                "seed {seed} frame {frame} mode {mode}: square {me:?} (was {was:?}) inside {b:?}"
            ));
        }
    }
    None
}

#[test]
fn the_square_never_ends_inside_a_box() {
    let failures: Vec<String> = (1..=300).filter_map(|seed| run(seed, 1200)).collect();
    assert!(
        failures.is_empty(),
        "{} seeds failed:\n{}",
        failures.len(),
        failures
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
