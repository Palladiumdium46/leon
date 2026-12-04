//! The game's square weighing on the flow diagram (GAME-1, FLOW-4): a
//! moving platform. The game only says where the square stands, in window
//! pixels, and how hard it landed (`game::Weight`); the flow finds the box
//! under that point and pulls it down in the force simulation
//! (`Sim::tick`'s weight): the box sinks, its arrows drag its neighbours
//! after it, and when the square leaves the weight stops and the diagram
//! springs back to where it rested. A harder landing pulls it a little
//! deeper for as long as the square stands there: the pull never eases off
//! under the square, so the box never rises under it. Nothing here moves a
//! box: it only says which box and how hard.

use std::time::Instant;

use gpui::{Bounds, Pixels};
use leon_domain::FlowId;

use crate::flow_model::{Node, Pt, View, rect};
use crate::game::Weight;

/// How far under its rest the square standing pulls a box, in screen
/// pixels…
pub(crate) const STAND: f32 = 20.;
/// …and how much more after a full-speed landing, as long as it stands.
pub(crate) const IMPACT: f32 = 8.;
/// The square's feet are on a box's top when this near it, in pixels…
const ON_TOP: f32 = 8.;
/// …and over it when its middle is over it or less than half the
/// square's width beside it.
const BESIDE: f32 = 5.5;
/// It stays on its box while its feet are this near the box's top: the
/// square follows a sinking box a frame late.
const LEAVE: f32 = 16.;
/// The workspace redraws when the square moved this far since.
const REDRAW: f32 = 2.;

/// Where the square stands and the box it weighs on.
#[derive(Debug, Default)]
pub(crate) struct Load {
    at: Option<(f32, f32)>,
    /// Where it stood at the last redraw asked.
    told: Option<(f32, f32)>,
    /// The last landing: how hard, when.
    landed: Option<(f32, Instant)>,
    /// The box weighed on: in which flow, which, since when, how hard it
    /// landed on it.
    on: Option<(FlowId, Node, Instant, f32)>,
}

impl Load {
    /// The square stands at `weight.at` (or nowhere) at `now`; whether the
    /// flow should be drawn again for it.
    pub(crate) fn set(&mut self, weight: Weight, now: Instant) -> bool {
        self.at = weight.at;
        if weight.landed > 0. {
            self.landed = Some((weight.landed, now));
        }
        let far = match (self.at, self.told) {
            (Some(a), Some(b)) => (a.0 - b.0).hypot(a.1 - b.1) > REDRAW,
            (a, b) => a.is_some() != b.is_some(),
        };
        if far || weight.landed > 0. {
            self.told = self.at;
            return true;
        }
        false
    }

    /// The box the square weighs on, if any.
    pub(crate) fn weighed(&self) -> Option<Node> {
        self.on.map(|(_, node, _, _)| node)
    }

    /// The weight on flow `id` at `now`: the box under the square and how
    /// far under its rest to pull it, in diagram units; `None` when the
    /// square stands on no box. `area` is where the diagram is painted in
    /// the window, `view` its pan and zoom, `pos` each box's corner.
    pub(crate) fn pull(
        &mut self,
        id: FlowId,
        area: Option<Bounds<Pixels>>,
        view: View,
        pos: &std::collections::HashMap<Node, Pt>,
        now: Instant,
    ) -> Option<(Node, f32)> {
        let feet = self.at.zip(area).map(|(at, area)| Pt {
            x: (at.0 - f32::from(area.origin.x) - view.tx) / view.scale,
            y: (at.1 - f32::from(area.origin.y) - view.ty) / view.scale,
        });
        let side = BESIDE / view.scale;
        let under = |node: Node, near: f32| {
            let (feet, corner) = (feet?, pos.get(&node)?);
            let r = rect(node, *corner);
            let over = feet.x >= r.x - side && feet.x <= r.x + r.w + side;
            (over && (feet.y - r.y).abs() <= near / view.scale).then_some(())
        };
        let stays = self
            .on
            .filter(|(flow, node, _, _)| *flow == id && under(*node, LEAVE).is_some());
        self.on = stays.or_else(|| {
            let node = pos.keys().copied().find(|n| under(*n, ON_TOP).is_some())?;
            let impact = self
                .landed
                .filter(|(_, at)| now.saturating_duration_since(*at).as_secs_f32() < 0.2)
                .map_or(0., |(impact, _)| impact);
            Some((id, node, now, impact))
        });
        let (_, node, _, impact) = self.on?;
        Some((node, (STAND + IMPACT * impact) / view.scale))
    }
}
