//! The game's square weighing on a box of the diagram (GAME-1): a moving
//! platform in the force simulation. It sinks and pulls its neighbours,
//! stays down while the square stands, springs back when it leaves.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{Bounds, point, px, size};
use leon_domain::{ConversationId, FlowId};

use super::model;
use crate::flow_model::{FlowModel, Node, Pt, Sim, View};
use crate::flow_weight::{IMPACT, Load, STAND};
use crate::game::Weight;

const VIEW: View = View {
    scale: 1.,
    tx: 0.,
    ty: 0.,
};

fn flow() -> FlowModel {
    model(&[
        (1, "planner", None),
        (2, "coder", Some(1)),
        (3, "coder", Some(1)),
        (4, "reviewer", Some(1)),
    ])
}

const WEIGHED: Node = Node::Conversation(ConversationId(3));
const PLANNER: Node = Node::Conversation(ConversationId(1));

/// Runs `frames` steps with `weight` on.
fn run(sim: &mut Sim, weight: Option<(Node, f32)>, frames: usize) {
    for _ in 0..frames {
        sim.tick(&[], weight);
    }
}

fn down(now: &HashMap<Node, Pt>, rest: &HashMap<Node, Pt>, node: Node) -> f32 {
    now[&node].y - rest[&node].y
}

#[test]
fn a_box_stood_on_sinks_pulls_its_neighbours_and_stays_down() {
    let mut sim = Sim::new(&flow());
    let rest = sim.positions();
    let standing = Some((WEIGHED, STAND));
    run(&mut sim, standing, 60);
    let now = sim.positions();
    let sunk = down(&now, &rest, WEIGHED);
    assert!((13. ..=19.).contains(&sunk), "{sunk} down");
    assert!(
        down(&now, &rest, PLANNER) > 2.,
        "its arrow pulls the planner"
    );
    // Standing five seconds: down, still, no frame asked.
    for _ in 0..300 {
        assert!(!sim.tick(&[], standing), "still while it stands");
    }
    let later = down(&sim.positions(), &rest, WEIGHED);
    assert!((later - sunk).abs() < 0.5, "{later} vs {sunk}");
}

#[test]
fn a_landing_never_throws_the_square_up() {
    for impact in [0., 0.5, 1.] {
        let mut sim = Sim::new(&flow());
        let rest = sim.positions();
        let depth = STAND + IMPACT * impact;
        let mut last = 0.;
        for frame in 0..300 {
            sim.tick(&[], Some((WEIGHED, depth)));
            let y = down(&sim.positions(), &rest, WEIGHED);
            assert!(
                y >= last,
                "{impact}: rose at frame {frame}: {last} then {y}"
            );
            last = y;
        }
        assert!(last > 10., "{impact}: {last} down");
    }
}

#[test]
fn a_weight_gone_from_a_still_diagram_still_brings_it_back() {
    let mut sim = Sim::new(&flow());
    let rest = sim.positions();
    let standing = Some((WEIGHED, STAND));
    // Standing until all is still: no frame asked for.
    while sim.tick(&[], standing) {}
    assert!(!sim.moving(), "still while it stands");
    // The square leaves: a step must run though nothing moves, then frames
    // until the diagram is back.
    assert!(sim.needs_step(false, None), "the weight's going is seen");
    let mut frames = 0;
    while sim.needs_step(false, None) {
        sim.tick(&[], None);
        frames += 1;
        assert!(frames < 600, "never back");
    }
    let now = sim.positions();
    assert!((now[&WEIGHED].y - rest[&WEIGHED].y).abs() <= 1., "back up");
}

#[test]
fn when_the_square_leaves_the_diagram_springs_back_and_stops() {
    let mut sim = Sim::new(&flow());
    let rest = sim.positions();
    run(&mut sim, Some((WEIGHED, STAND)), 60);
    let mut frames = 0;
    while sim.tick(&[], None) {
        frames += 1;
        assert!(frames < 600, "never still");
    }
    for (node, at) in sim.positions() {
        let was = rest[&node];
        assert!(
            (at.x - was.x).abs() <= 1. && (at.y - was.y).abs() <= 1.,
            "{node:?} at {at:?}, rested at {was:?}"
        );
    }
    assert!(!sim.moving());
    assert!(frames < 120, "back in {frames} frames");
}

#[test]
fn a_box_dragged_while_weighed_on_is_the_new_rest() {
    let mut sim = Sim::new(&flow());
    run(&mut sim, Some((WEIGHED, STAND)), 60);
    // Dragged 80 to the right and let go, the square still on it.
    let to = Pt {
        x: sim.positions()[&WEIGHED].x + 80.,
        y: sim.positions()[&WEIGHED].y,
    };
    for _ in 0..10 {
        sim.tick(&[(WEIGHED, to)], Some((WEIGHED, STAND)));
    }
    run(&mut sim, Some((WEIGHED, STAND)), 60);
    let now = sim.positions()[&WEIGHED];
    assert!(
        (now.x - to.x).abs() < 25.,
        "stays near where dropped: {now:?} vs {to:?}"
    );
    assert!(now.y > to.y + 5., "sinks from there: {now:?} vs {to:?}");
}

#[test]
fn the_box_under_the_square_is_found_at_once_and_kept_while_it_sinks() {
    let sim = Sim::new(&flow());
    let pos = sim.positions();
    let top = pos[&WEIGHED];
    let area = Bounds::new(point(px(0.), px(0.)), size(px(4000.), px(4000.)));
    let t0 = Instant::now();
    let mut load = Load::default();
    let on = |load: &mut Load, feet: (f32, f32), t: f32, landed: f32| {
        let now = t0 + Duration::from_secs_f32(t);
        load.set(
            Weight {
                at: Some(feet),
                landed,
            },
            now,
        );
        load.pull(FlowId(1), Some(area), VIEW, &pos, now)
    };
    // Landed at full speed: pulled deeper, as long as it stands.
    let first = on(&mut load, (top.x + 20., top.y), 0., 1.);
    assert_eq!(first.map(|w| w.0), Some(WEIGHED));
    assert!(first.is_some_and(|w| (w.1 - STAND - IMPACT).abs() < 0.01));
    let later = on(&mut load, (top.x + 20., top.y + 12.), 1., 0.);
    assert!(
        later.is_some_and(|w| (w.1 - STAND - IMPACT).abs() < 0.01),
        "never eased off under it: {later:?}"
    );
    // Its edge: still on it.
    assert!(on(&mut load, (top.x - 4., top.y + 12.), 1.1, 0.).is_some());
    // Jumped off: no weight.
    assert_eq!(on(&mut load, (top.x + 20., top.y - 60.), 1.2, 0.), None);
}
