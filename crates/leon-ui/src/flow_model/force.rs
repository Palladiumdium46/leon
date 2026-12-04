//! The flow diagram's layout (FLOW-4, FLOW-6): the "force" mode of CS
//! Academy's graph editor, with its own rules and strengths
//! (<https://csacademy.com/app/graph_editor>, `CSAForceLayout` in its `bundle.js`
//! v742, read 2026-11-18). Every frame each box moves by the sum of:
//! - along each arrow, `EDGE · (d − IDEAL) / d` toward the other end;
//! - from each box it has no arrow with and is nearer than `IDEAL`,
//!   `CHARGE · (IDEAL − d) / d` away.
//!
//! CS Academy also pulls every node toward the middle of its canvas; Leon
//! leaves that out, so the diagram stays where its boxes are put.
//!
//! No momentum: a box moves by what pulls it, so it glides back to its place
//! when let go; as boxes only push the ones near them, one dragged far
//! enough finds a new place among the others. It is still once no box moves
//! more than `STILL` a frame. CS Academy's nodes are circles of radius 19
//! with arrows 140 long between their middles; boxes here are wide, so `d`
//! is the gap between two borders plus two of those radii, the whole scaled
//! so an arrow is [`LENGTH`] long between borders. Boxes never overlap.

use std::collections::HashMap;

use super::layout::{Pt, groups, reach, size_of};
use super::start::around;
use super::{FlowModel, Node};

/// CS Academy's `edgeStrength`.
const EDGE: f32 = 15.;
/// CS Academy's `chargeStrength`.
const CHARGE: f32 = 10.;
/// CS Academy's `idealEdgeDistance`, also its `repulsionDistance`.
const IDEAL: f32 = 140.;
/// CS Academy's node radius.
const RADIUS: f32 = 19.;
/// CS Academy's `idlePauseThreshold`.
const STILL: f32 = 0.05;
/// How long an arrow is, from border to border.
const LENGTH: f32 = 230.;
/// From CS Academy's units to the diagram's.
const SCALE: f32 = LENGTH / (IDEAL - 2. * RADIUS);
/// Most steps run at once when a flow first shows: it appears settled.
const SETTLE: usize = 3000;
/// Smallest gap between two boxes.
const GAP: f32 = 44.;
/// While the game's square weighs on a box, and until the diagram is back,
/// every box is tied to where it rested by a weak spring (this share of
/// the way a step)…
const ANCHOR: f32 = 0.15;
/// …and the weighed box to a place a little under that, by a stronger one.
const PULL: f32 = 0.4;
/// Back within this of where they rested, the boxes are put there.
const HOME: f32 = 1.;

/// A flow's boxes, moving under the forces.
#[derive(Debug, Clone)]
pub(crate) struct Sim {
    nodes: Vec<Node>,
    size: Vec<Pt>,
    at: Vec<Pt>,
    /// How far each box moved in the last step, the held one aside.
    step: Vec<Pt>,
    /// Pairs of boxes joined by an arrow.
    springs: Vec<(usize, usize)>,
    /// Where each box rested when the game's square came on the diagram,
    /// while it weighs or the diagram goes back (GAME-1).
    rest: Option<Vec<Pt>>,
    /// Whether the square weighed at the last step.
    weighed: bool,
}

impl Sim {
    /// The flow's boxes, settled.
    pub(crate) fn new(model: &FlowModel) -> Self {
        let mut sim = Self {
            nodes: Vec::new(),
            size: Vec::new(),
            at: Vec::new(),
            step: Vec::new(),
            springs: Vec::new(),
            rest: None,
            weighed: false,
        };
        sim.update(model);
        sim.settle();
        sim
    }

    /// Follows a change of the flow: a new box starts next to the box it
    /// links to, as placed around it, a box gone leaves, the others stay
    /// where they are; then the forces move them to their place.
    pub(crate) fn update(&mut self, model: &FlowModel) {
        let nodes = model.nodes.clone();
        let index: HashMap<Node, usize> = nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        let springs = links(model, &index);
        if nodes == self.nodes && springs == self.springs {
            return;
        }
        // Each agent's conversations next to each other around a box.
        let mut agent = vec![0; nodes.len()];
        for (g, group) in groups(model).iter().enumerate() {
            for n in group {
                agent[index[n]] = g;
            }
        }
        let (start, from) = around(&nodes, &springs, &agent, LENGTH);
        let old = |n: &Node| self.nodes.iter().position(|m| m == n);
        let at: Vec<Pt> = (0..nodes.len())
            .map(|i| match (old(&nodes[i]), from[i]) {
                (Some(o), _) => self.at[o],
                (None, Some(p)) => old(&nodes[p]).map_or(start[i], |o| Pt {
                    x: self.at[o].x + start[i].x - start[p].x,
                    y: self.at[o].y + start[i].y - start[p].y,
                }),
                (None, None) => start[i],
            })
            .collect();
        // A weight on: the boxes kept keep their rest, a new one rests
        // where it starts.
        self.rest = self.rest.as_ref().map(|rest| {
            (0..nodes.len())
                .map(|i| old(&nodes[i]).map_or(at[i], |o| rest[o]))
                .collect()
        });
        self.size = nodes.iter().map(|n| size_of(*n)).collect();
        self.step = vec![Pt { x: 0., y: 0. }; nodes.len()];
        (self.nodes, self.at, self.springs) = (nodes, at, springs);
        // One step tells whether they move, so the diagram keeps going.
        self.tick(&[], None);
    }

    /// Runs the forces until the flow is still.
    pub(crate) fn settle(&mut self) {
        for _ in 0..SETTLE {
            if !self.tick(&[], None) {
                break;
            }
        }
    }

    /// Whether the boxes are tied to where they rested: a weight is on, or
    /// the diagram is on its way back.
    pub(crate) fn tied(&self) -> bool {
        self.rest.is_some()
    }

    /// Whether a step must run: a box dragged, a weight on, the boxes tied
    /// (a weight just gone is seen only by a step, even when all was
    /// still), or something moving.
    pub(crate) fn needs_step(&self, dragging: bool, weight: Option<(Node, f32)>) -> bool {
        dragging || weight.is_some() || self.tied() || self.moving()
    }

    /// Whether some box still moves, or the diagram is on its way back to
    /// where it rested before the game's square weighed on it.
    pub(crate) fn moving(&self) -> bool {
        self.step.iter().any(|v| v.x.hypot(v.y) > STILL * SCALE)
            || (self.rest.is_some() && !self.weighed)
    }

    /// One step of the forces; `held` are boxes kept where given (their
    /// top-left corner): the one the user drags, under the mouse.
    /// `weight`: the box the game's square stands on and how far under its
    /// rest it is pulled (GAME-1): a moving platform. While it weighs, and
    /// until all is back, each box is tied to where it rested (`ANCHOR`),
    /// the weighed one to a place `weight.1` under it (`PULL`): it sinks,
    /// its arrows pull its neighbours after it, and once the weight is
    /// gone the ties bring every box back. Whether anything still moves, a
    /// held box included.
    pub(crate) fn tick(&mut self, held: &[(Node, Pt)], weight: Option<(Node, f32)>) -> bool {
        let held: Vec<(usize, Pt)> = held
            .iter()
            .filter_map(|(node, top_left)| {
                let i = self.nodes.iter().position(|n| n == node)?;
                Some((
                    i,
                    Pt {
                        x: top_left.x + self.size[i].x / 2.,
                        y: top_left.y + self.size[i].y / 2.,
                    },
                ))
            })
            .collect();
        let before = self.at.clone();
        let mut force = self.forces();
        self.tie(weight, &mut force);
        for i in 0..self.nodes.len() {
            match held.iter().find(|(h, _)| *h == i) {
                Some((_, at)) => self.at[i] = *at,
                None => add(&mut self.at[i], force[i].x, force[i].y),
            }
        }
        let fixed: Vec<bool> = (0..self.nodes.len())
            .map(|i| held.iter().any(|(h, _)| *h == i))
            .collect();
        apart(&mut self.at, &self.size, &fixed);
        // The box the square stands on never rises under it: its springs
        // settling may nudge it up a hair, the square would bounce.
        if let Some(w) = weight.and_then(|(node, _)| self.nodes.iter().position(|n| *n == node))
            && !fixed[w]
        {
            self.at[w].y = self.at[w].y.max(before[w].y);
        }
        if !held.is_empty() {
            self.rest_after_drag(weight, &held);
        }
        let moved_held = held.iter().any(|(i, at)| {
            (before[*i].x - at.x).abs() + (before[*i].y - at.y).abs() > STILL * SCALE
        });
        // What moved, once kept apart: forces held still by another box
        // move nothing.
        self.step = self
            .at
            .iter()
            .zip(&before)
            .zip(&fixed)
            .map(|((now, was), fixed)| {
                if *fixed {
                    Pt { x: 0., y: 0. }
                } else {
                    Pt {
                        x: now.x - was.x,
                        y: now.y - was.y,
                    }
                }
            })
            .collect();
        self.home();
        moved_held || self.moving()
    }

    /// Adds the ties to where the boxes rested, while a weight is on or
    /// its after-effect lasts; the rest is taken when a weight comes.
    fn tie(&mut self, weight: Option<(Node, f32)>, force: &mut [Pt]) {
        let weighed = weight
            .and_then(|(node, depth)| Some((self.nodes.iter().position(|n| *n == node)?, depth)));
        self.weighed = weighed.is_some();
        if self.weighed && self.rest.is_none() {
            self.rest = Some(self.at.clone());
        }
        let Some(rest) = &self.rest else {
            return;
        };
        for (i, (f, r)) in force.iter_mut().zip(rest).enumerate() {
            let (k, depth) = match weighed {
                Some((w, depth)) if w == i => (PULL, depth),
                _ => (ANCHOR, 0.),
            };
            add(
                f,
                k * (r.x - self.at[i].x),
                k * (r.y + depth - self.at[i].y),
            );
        }
    }

    /// The user dragged boxes while the square weighed (or the diagram went
    /// back): the layout now is the one to rest in; the weighed box keeps
    /// how far it was under its rest, unless it is the one dragged.
    fn rest_after_drag(&mut self, weight: Option<(Node, f32)>, held: &[(usize, Pt)]) {
        let Some(rest) = &mut self.rest else {
            return;
        };
        let weighed = weight.and_then(|(node, _)| self.nodes.iter().position(|n| *n == node));
        for (i, r) in rest.iter_mut().enumerate() {
            let dragged = held.iter().any(|(h, _)| *h == i);
            if Some(i) == weighed && !dragged {
                r.x = self.at[i].x;
            } else {
                *r = self.at[i];
            }
        }
    }

    /// No weight and every box back within `HOME` of where it rested: put
    /// there, the ties gone; still short of it, untied.
    fn home(&mut self) {
        let Some(rest) = &self.rest else {
            return;
        };
        if self.weighed {
            return;
        }
        let back = rest
            .iter()
            .zip(&self.at)
            .all(|(r, a)| (r.x - a.x).abs() <= HOME && (r.y - a.y).abs() <= HOME);
        if back {
            self.at.clone_from(rest);
            self.rest = None;
        } else if !self.step.iter().any(|v| v.x.hypot(v.y) > STILL * SCALE) {
            // Held off by the forces (a box dragged meanwhile): they settle
            // it from here, untied.
            self.rest = None;
        }
    }

    /// How far the forces move each box this step.
    fn forces(&self) -> Vec<Pt> {
        let mut step = vec![Pt { x: 0., y: 0. }; self.nodes.len()];
        for i in 0..self.nodes.len() {
            for j in i + 1..self.nodes.len() {
                let (ux, uy, gap) = self.between(i, j);
                let d = units(gap);
                let pull = if self.springs.contains(&(i, j)) {
                    EDGE * (d - IDEAL) / d
                } else if d < IDEAL {
                    CHARGE * (d - IDEAL) / d
                } else {
                    0.
                } * SCALE;
                add(&mut step[i], ux * pull, uy * pull);
                add(&mut step[j], -ux * pull, -uy * pull);
            }
        }
        step
    }

    /// The direction from box `i` to box `j`, and the length of a straight
    /// line between their borders along it (negative when they overlap).
    fn between(&self, i: usize, j: usize) -> (f32, f32, f32) {
        let (dx, dy) = (self.at[j].x - self.at[i].x, self.at[j].y - self.at[i].y);
        let d = dx.hypot(dy);
        // Two boxes at the same spot: apart along x, the same way each time.
        let (ux, uy) = if d < 0.01 { (1., 0.) } else { (dx / d, dy / d) };
        let gap = d - reach(self.size[i], ux, uy) - reach(self.size[j], ux, uy);
        (ux, uy, gap)
    }

    /// Each box's top-left corner.
    pub(crate) fn positions(&self) -> HashMap<Node, Pt> {
        self.nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                (
                    *n,
                    Pt {
                        x: self.at[i].x - self.size[i].x / 2.,
                        y: self.at[i].y - self.size[i].y / 2.,
                    },
                )
            })
            .collect()
    }
}

/// A gap between two borders, as a distance between the middles of two of
/// CS Academy's nodes; never nearer than one radius.
fn units(gap: f32) -> f32 {
    (gap / SCALE + 2. * RADIUS).max(RADIUS)
}

/// Pairs of boxes joined by arrows, by "started" or by a hand-off, once
/// each; not a box and the one that started it when it carries on a third
/// one's work: it hangs from that one (FLOW-4).
pub(super) fn links(model: &FlowModel, index: &HashMap<Node, usize>) -> Vec<(usize, usize)> {
    let mut parents: Vec<(&Node, &Node)> = model.parent.iter().collect();
    parents.sort_by_key(|(child, _)| index.get(child).copied());
    let mut out: Vec<(usize, usize)> = Vec::new();
    let pairs = parents
        .into_iter()
        .map(|(child, parent)| (*parent, *child))
        .chain(model.edges.iter().map(|e| (e.from, e.to)));
    for (a, b) in pairs.filter(|(a, b)| !model.loose(*a, *b)) {
        let (Some(&i), Some(&j)) = (index.get(&a), index.get(&b)) else {
            continue;
        };
        let pair = (i.min(j), i.max(j));
        if i != j && !out.contains(&pair) {
            out.push(pair);
        }
    }
    out
}

/// Pushes overlapping boxes apart, along the axis where they overlap
/// least, keeping `GAP` between them; a fixed box does not move.
fn apart(at: &mut [Pt], size: &[Pt], fixed: &[bool]) {
    for i in 0..at.len() {
        for j in i + 1..at.len() {
            let (dx, dy) = (at[j].x - at[i].x, at[j].y - at[i].y);
            let over_x = f32::midpoint(size[i].x, size[j].x) + GAP - dx.abs();
            let over_y = f32::midpoint(size[i].y, size[j].y) + GAP - dy.abs();
            if over_x <= 0. || over_y <= 0. {
                continue;
            }
            let (mx, my) = if over_x < over_y {
                (over_x * if dx >= 0. { 1. } else { -1. }, 0.)
            } else {
                (0., over_y * if dy >= 0. { 1. } else { -1. })
            };
            let (share_i, share_j) = match (fixed[i], fixed[j]) {
                (true, true) => (0., 0.),
                (true, false) => (0., 1.),
                (false, true) => (1., 0.),
                (false, false) => (0.5, 0.5),
            };
            at[i].x -= mx * share_i;
            at[i].y -= my * share_i;
            at[j].x += mx * share_j;
            at[j].y += my * share_j;
        }
    }
}

fn add(p: &mut Pt, x: f32, y: f32) {
    p.x += x;
    p.y += y;
}

/// No two boxes overlap.
#[cfg(test)]
pub(crate) fn overlapping(rects: &[super::layout::Rect]) -> bool {
    rects.iter().enumerate().any(|(i, a)| {
        rects[i + 1..]
            .iter()
            .any(|b| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h)
    })
}
