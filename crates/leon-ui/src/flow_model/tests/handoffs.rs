//! Which conversation carries on whose work (FLOW-4): hand-off lines, the
//! springs they change, the arrows they make faint, and what a hovered box
//! lights up.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use leon_core::{ConversationView, TranscriptView};
use leon_domain::{ConversationId, Entry};

use super::{conversation, model, transcript};
use crate::flow_model::{DIM, EdgeKind, FAINT, FlowModel, Node, Rect, Sim, build, draw, rect};

fn node(id: i64) -> Node {
    if id == 0 {
        Node::You
    } else {
        Node::Conversation(ConversationId(id))
    }
}

/// The planner (1) starts everything: a helper exploring (2), a coder
/// carrying on the helper's work (3), a reviewer carrying on the coder's
/// (4), a coder carrying on the planner's own (5), and one naming a
/// conversation gone from the flow (6). Each got a request and answered.
fn flow() -> FlowModel {
    let rows: [(i64, Option<i64>); 6] = [
        (1, None),
        (2, None),
        (3, Some(2)),
        (4, Some(3)),
        (5, Some(1)),
        (6, Some(99)),
    ];
    let conversations: Vec<ConversationView> = rows
        .iter()
        .map(|(id, continues)| {
            let mut c = conversation(*id, (*id > 1).then_some(1));
            c.conversation.continues = continues.map(ConversationId);
            c
        })
        .collect();
    let message = |from, answer| Entry::FromAgent {
        from: ConversationId(from),
        text: "Done".into(),
        answer,
    };
    let mut transcripts: HashMap<ConversationId, Arc<TranscriptView>> = (2..=6)
        .map(|id| (ConversationId(id), transcript(vec![message(1, false)])))
        .collect();
    // Their answers, in the planner's transcript.
    transcripts.insert(
        ConversationId(1),
        transcript((2..=6).map(|id| message(id, true)).collect()),
    );
    let refs: Vec<&ConversationView> = conversations.iter().collect();
    build(&refs, &transcripts)
}

/// A hand-off line goes from the conversation carried on to the one that
/// carries it on, without messages; none when that is the conversation
/// that started it, or one no longer in the flow.
#[test]
fn hand_off_lines_come_from_what_the_agents_said() {
    let m = flow();
    let handoffs: Vec<(Node, Node, usize)> = m
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::HandOff)
        .map(|e| (e.from, e.to, e.items.len()))
        .collect();
    assert_eq!(handoffs, [(node(2), node(3), 0), (node(3), node(4), 0)]);
    // Which pairs no longer pull, either way round.
    let cases = [
        (1, 3, true),
        (3, 1, true),
        (1, 4, true),
        (1, 2, false),
        (2, 3, false),
        (3, 4, false),
        (1, 5, false),
        (1, 6, false),
        (0, 1, false),
    ];
    for (a, b, loose) in cases {
        assert_eq!(m.loose(node(a), node(b)), loose, "{a} {b}");
    }
}

/// A box hangs from the box it carries on: that pair pulls, the pair of it
/// and the one that started it does not, arrows or not. Every other pair
/// joined by "started" or arrows pulls as before.
#[test]
fn a_hand_off_pulls_in_place_of_the_starter() {
    let m = flow();
    let index: HashMap<Node, usize> = m.nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let springs = crate::flow_model::force::links(&m, &index);
    let cases = [
        (0, 1, true),
        (1, 2, true),
        (2, 3, true),
        (3, 4, true),
        (1, 5, true),
        (1, 6, true),
        (1, 3, false),
        (1, 4, false),
        (2, 4, false),
    ];
    for (a, b, pulls) in cases {
        let (i, j) = (index[&node(a)], index[&node(b)]);
        assert_eq!(
            springs.contains(&(i.min(j), i.max(j))),
            pulls,
            "{a} {b}: {springs:?}"
        );
    }
    assert_eq!(springs.len(), 6, "{springs:?}");
}

/// Every message is still drawn and counted; the arrows between a box and
/// the one that started it, when it carries on a third one's work, are
/// faint, and so is their label. A hand-off line has no label.
#[test]
fn arrows_a_hand_off_sets_loose_are_faint() {
    let m = flow();
    let rects: HashMap<Node, Rect> = Sim::new(&m)
        .positions()
        .into_iter()
        .map(|(n, p)| (n, rect(n, p)))
        .collect();
    let drawing = draw(&m, &rects);
    let lines: Vec<(Node, Node, EdgeKind, bool)> = drawing
        .lines
        .iter()
        .map(|l| {
            let e = &m.edges[l.edges[0]];
            (e.from, e.to, e.kind, l.faint)
        })
        .collect();
    let mut expected = vec![
        (node(2), node(3), EdgeKind::HandOff, false),
        (node(3), node(4), EdgeKind::HandOff, false),
    ];
    for (id, faint) in [(2, false), (3, true), (4, true), (5, false), (6, false)] {
        expected.push((node(1), node(id), EdgeKind::Prompt, faint));
        expected.push((node(id), node(1), EdgeKind::Report, faint));
    }
    assert_eq!(lines.len(), expected.len(), "{lines:?}");
    for line in &expected {
        assert!(lines.contains(line), "{line:?} in {lines:?}");
    }
    // One label per pair of boxes that sent messages, none on a hand-off.
    assert_eq!(drawing.labels.len(), 5);
    for (_, labelled) in &drawing.labels {
        let kinds: Vec<EdgeKind> = labelled
            .iter()
            .map(|l| m.edges[drawing.lines[*l].edges[0]].kind)
            .collect();
        assert_eq!(kinds, [EdgeKind::Prompt, EdgeKind::Report]);
    }
}

/// Each box starts next to, and settles near, the box it carries on: a
/// chain of hand-offs comes out of the planner as an arm.
#[test]
fn a_chain_of_hand_offs_comes_out_as_an_arm() {
    let m = flow();
    let sim = Sim::new(&m);
    assert!(!sim.moving());
    let pos = sim.positions();
    let rects: Vec<Rect> = pos.iter().map(|(n, p)| rect(*n, *p)).collect();
    assert!(!crate::flow_model::force::overlapping(&rects), "{pos:?}");
    let middle = |id| {
        let r = rect(node(id), pos[&node(id)]);
        (r.x + r.w / 2., r.y + r.h / 2.)
    };
    let apart = |a, b| {
        let ((ax, ay), (bx, by)) = (middle(a), middle(b));
        (bx - ax).hypot(by - ay)
    };
    for (me, carried_on, starter) in [(3, 2, 1), (4, 3, 1)] {
        assert!(apart(me, carried_on) < apart(me, starter), "{me}: {pos:?}");
    }
    assert!(apart(4, 1) > apart(3, 1), "{pos:?}");
}

/// A box an agent starts while the diagram shows moves to its place, off
/// the others: the forces run again after the flow changes.
#[test]
fn a_box_added_later_moves_to_its_place() {
    let mut rows = vec![
        (1, "planner", None),
        (2, "coder", Some(1)),
        (3, "coder", Some(1)),
        (4, "reviewer", Some(1)),
        (5, "reviewer", Some(1)),
    ];
    let mut sim = Sim::new(&model(&rows));
    for id in 6..=9 {
        rows.push((id, "tester", Some(1)));
        sim.update(&model(&rows));
        assert!(sim.moving(), "box {id}");
        sim.settle();
        let rects: Vec<Rect> = sim.positions().iter().map(|(n, p)| rect(*n, *p)).collect();
        assert!(!crate::flow_model::force::overlapping(&rects), "box {id}");
    }
}

/// Hovering a box of a chain of hand-offs lights up the chain, both ways,
/// and the boxes it has arrows with; a box in no chain, nothing.
#[test]
fn a_hovered_box_lights_up_its_chain_and_whom_it_talks_to() {
    let m = flow();
    let cases: &[(i64, Option<&[i64]>)] = &[
        (0, None),
        (1, None),
        (2, Some(&[1, 2, 3, 4])),
        (3, Some(&[1, 2, 3, 4])),
        (4, Some(&[1, 2, 3, 4])),
        // Carrying on the work of the one that started it: no chain.
        (5, None),
        (6, None),
    ];
    for (hovered, expected) in cases {
        let expected: Option<HashSet<Node>> =
            expected.map(|ids| ids.iter().copied().map(node).collect());
        assert_eq!(m.lit(node(*hovered)), expected, "{hovered}");
    }
}

/// With no box hovered, the arrows a hand-off sets loose are faint; with
/// one, those between two lit boxes show in full, faint ones too, and every
/// other line is dimmed, a hand-off line too.
#[test]
fn lines_show_as_strongly_as_the_hovered_box_says() {
    let m = flow();
    let rects: HashMap<Node, Rect> = Sim::new(&m)
        .positions()
        .into_iter()
        .map(|(n, p)| (n, rect(n, p)))
        .collect();
    let drawing = draw(&m, &rects);
    let strength = |from: i64, to: i64, kind: EdgeKind, hovered: Option<i64>| {
        let line = drawing
            .lines
            .iter()
            .find(|l| {
                let e = &m.edges[l.edges[0]];
                (e.from, e.to, e.kind) == (node(from), node(to), kind)
            })
            .unwrap();
        line.strength(&m, hovered.and_then(|h| m.lit(node(h))).as_ref())
    };
    let cases = [
        (1, 2, EdgeKind::Prompt, None, 1.),
        (1, 3, EdgeKind::Prompt, None, FAINT),
        (3, 1, EdgeKind::Report, None, FAINT),
        (2, 3, EdgeKind::HandOff, None, 1.),
        (1, 3, EdgeKind::Prompt, Some(3), 1.),
        (1, 4, EdgeKind::Prompt, Some(3), 1.),
        (3, 4, EdgeKind::HandOff, Some(3), 1.),
        (1, 5, EdgeKind::Prompt, Some(3), DIM),
        (1, 2, EdgeKind::Prompt, Some(4), 1.),
        (1, 6, EdgeKind::Prompt, Some(4), DIM),
        // A box in no chain, or "You", lights nothing up: nothing fades.
        (2, 3, EdgeKind::HandOff, Some(5), 1.),
        (1, 3, EdgeKind::Prompt, Some(5), FAINT),
        (1, 3, EdgeKind::Prompt, Some(1), FAINT),
        (1, 3, EdgeKind::Prompt, Some(0), FAINT),
    ];
    for (from, to, kind, hovered, expected) in cases {
        let got = strength(from, to, kind, hovered);
        assert!(
            (got - expected).abs() < f32::EPSILON,
            "{from} → {to} {kind:?}, {hovered:?} hovered: {got}"
        );
    }
}
