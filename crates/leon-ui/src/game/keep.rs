//! What the game's pieces do when the ground is read again (GAME-1): the
//! interface moved, changed page, or the game's card was dragged. The
//! square rides what it stood on (a flow box or the card however far it
//! moved, `follow`; other ground when it moved a little) and is put back
//! on its side of what came over it. The flag and the power-ups keep
//! their place on the screen: carried with what they stand on, else left
//! where they are, floating if their ground went; only when something
//! solid comes over one does it move, to the nearest free spot within
//! `NUDGE`, or, with none, elsewhere, visibly. A timed flag's time runs on.

use super::collide;
use super::follow::{crosses, pushed, ridden};
use super::ground::Ground;
use super::rect::Rect;
use super::world::{Event, World};

/// How far a flag or a power-up is nudged out of what came over it at
/// most.
pub(crate) const NUDGE: f32 = 40.;
/// The nudge looks this finely.
const NUDGE_STEP: f32 = 2.;

impl World {
    /// The ground was read again, `before` the one read last.
    /// Just after Leon's click, nothing moves it aside (`keeps_across`).
    pub(crate) fn ground_changed(&mut self, before: &Ground, ground: &Ground) {
        let was = self.body.rect();
        let upright = self.keeps_across();
        let aside = |dx: f32| if upright { 0. } else { dx };
        if let Some((dx, dy)) = carry(&was, before, ground) {
            self.body.shift(aside(dx), dy);
        }
        let through = |at: &Rect| crosses(&was, at, before, ground);
        // Dropping down through a line, or up through one onto it: it
        // overlaps it on purpose, nothing pushes it back (the line drawn
        // again would snap it up, again and again).
        let passing = self.body.through_pending();
        if !passing
            && let Some(way) = pushed(&self.body.rect(), &was, before, ground)
            && let Some((dx, dy)) = squeezed(ground, self.body.rect(), way, &through)
        {
            self.body.pushed_by(aside(dx), dy);
        }
        let x = self.body.rect().x;
        let out = (!passing)
            .then(|| {
                collide::push_out(ground, Some(before), self.body.rect(), |at| {
                    !through(at) && (!upright || (at.x - x).abs() < 0.01)
                })
            })
            .flatten();
        if let Some((dx, dy)) = out {
            self.body.pushed_by(dx, dy);
        }
        if !self.in_game() {
            return;
        }
        if let Some(at) = kept(&self.goal, before, ground) {
            self.goal = at;
        } else {
            self.events.push(Event::Moved { at: self.goal });
            self.move_goal(ground, false);
        }
        let mut i = 0;
        while i < self.pickups.len() {
            let was = self.pickups[i].at;
            if let Some(at) = kept(&was, before, ground) {
                self.pickups[i].at = at;
                i += 1;
                continue;
            }
            self.events.push(Event::Moved { at: was });
            if let Some(at) = self.pickup_spot(ground, Some(i)) {
                self.pickups[i].at = at;
                self.events.push(Event::Moved { at });
                i += 1;
            } else {
                self.pickups.remove(i);
            }
        }
    }
}

/// Where a named solid pushing `body` by `way` puts it: there, or, when
/// something is in the way, squeezed out over it, out to a side, or on
/// past it the same way; never back through a named solid (`through`). `None` when nowhere
/// near is free.
fn squeezed(
    ground: &Ground,
    body: Rect,
    way: (f32, f32),
    through: &impl Fn(&Rect) -> bool,
) -> Option<(f32, f32)> {
    let length = way.0.hypot(way.1).max(1e-3);
    let on = (way.0 / length, way.1 / length);
    let up = (1..=150_u8).map(|k| (way.0, way.1 - 2. * f32::from(k)));
    let aside = (1..=150_u8).flat_map(|k| {
        let k = 2. * f32::from(k);
        [(way.0 - k, way.1), (way.0 + k, way.1)]
    });
    let ahead = (1..=200_u8).map(|k| {
        let k = 2. * f32::from(k);
        (way.0 + on.0 * k, way.1 + on.1 * k)
    });
    std::iter::once(way)
        .chain(up)
        .chain(aside)
        .chain(ahead)
        .find(|(dx, dy)| {
            let at = body.shifted(*dx, *dy);
            !ground.hits(&at) && !through(&at)
        })
}

/// How far `item` moves with what it stood on in `before`: a named
/// solid's move (`follow::ridden`), else the ground's (`Ground::carried`).
fn carry(item: &Rect, before: &Ground, ground: &Ground) -> Option<(f32, f32)> {
    ridden(item, before, ground).or_else(|| ground.carried(item, before))
}

/// Where a flag or a power-up at `item` goes: carried with what it stood
/// on, or where it is, or nudged out of what came over it; `None` when
/// there is no free spot near.
fn kept(item: &Rect, before: &Ground, ground: &Ground) -> Option<Rect> {
    let carried = carry(item, before, ground)
        .map(|(dx, dy)| item.shifted(dx, dy))
        .filter(|at| free(ground, at));
    carried
        .or_else(|| free(ground, item).then_some(*item))
        .or_else(|| nudged(ground, item))
}

/// Whether `at` overlaps nothing solid, inside the window (its bottom
/// too: a line scrolled down past it carries nothing out of sight), and is
/// not hidden under a scrim.
pub(crate) fn free(ground: &Ground, at: &Rect) -> bool {
    at.x >= 0.
        && at.y >= 0.
        && at.right() <= ground.width
        && at.bottom() <= ground.height
        && !ground.hits(at)
        && ground.shown(at)
}

/// The free spot nearest `item` within `NUDGE`, if any.
pub(crate) fn nudged(ground: &Ground, item: &Rect) -> Option<Rect> {
    #[expect(clippy::cast_possible_truncation, reason = "a small count")]
    let steps = (NUDGE / NUDGE_STEP) as i16;
    let mut best: Option<(f32, Rect)> = None;
    for i in -steps..=steps {
        for j in -steps..=steps {
            let (dx, dy) = (f32::from(i) * NUDGE_STEP, f32::from(j) * NUDGE_STEP);
            let far = dx.hypot(dy);
            if far > NUDGE || best.is_some_and(|(f, _)| f <= far) {
                continue;
            }
            let at = item.shifted(dx, dy);
            if free(ground, &at) {
                best = Some((far, at));
            }
        }
    }
    best.map(|(_, at)| at)
}
