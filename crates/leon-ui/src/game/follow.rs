//! The named solids followed from frame to frame (GAME-1): the flow
//! diagram's boxes and the game's card, by their ids, however far or fast
//! they move and whatever the zoom. What stands on one rides it; one that
//! comes over the square, or sweeps past it between two frames, puts the
//! square back on the side it was on: on top when it rises under it,
//! ahead of it when it sweeps into it, never through it.

use super::ground::{Ground, TOUCH};
use super::rect::Rect;

/// A named solid moving farther than this in a frame jumped there.
const JUMPED: f32 = 200.;

/// How far `item` moves with the named solid it stood on in `before`: as
/// the point under its middle moves, the solid scaled as it may be (a
/// zoom); `None` when it stood on none, or that one no longer shows.
pub(crate) fn ridden(item: &Rect, before: &Ground, ground: &Ground) -> Option<(f32, f32)> {
    let stood = before.support(item)?;
    let &(id, was) = before.objects().iter().find(|(_, at)| at.same(&stood))?;
    let now = ground.object(id)?;
    let k = now.w / was.w.max(1.);
    let middle = now.x + (item.x + item.w / 2. - was.x) * k;
    let (dx, dy) = (middle - item.w / 2. - item.x, now.y - item.bottom());
    // Riding it into another named solid: up or down with it as far as the
    // ground lets it, then across as far; it slides off, or stays on what
    // stopped it.
    let at = item.shifted(dx, dy);
    let blocked = ground.hits(&at)
        || ground
            .objects()
            .iter()
            .any(|&(other, there)| other != id && swept(item, &at, &there));
    if !blocked {
        return Some((dx, dy));
    }
    let (upright, _) = ground.sweep_y(item, dy);
    let (across, _) = ground.sweep_x(&item.shifted(0., upright), dx);
    Some((across, upright))
}

/// How far `body` must move out of the named solids that came over it or
/// swept past it since `before`, `was` where it was then: back to the side
/// of each it was on. `None` when none did.
pub(crate) fn pushed(
    body: &Rect,
    was: &Rect,
    before: &Ground,
    ground: &Ground,
) -> Option<(f32, f32)> {
    let mut total = (0., 0.);
    for &(id, now) in ground.objects() {
        let Some(old) = before.object(id) else {
            continue;
        };
        // Moved too far for one frame: it jumped (a new layout), it did
        // not sweep; what it lands on is the push-out's.
        if jumped(&old, &now) {
            continue;
        }
        let at = body.shifted(total.0, total.1);
        if !swept(&old, &now, &at) {
            continue;
        }
        let way = if was.bottom() <= old.y + 0.5 {
            (0., (now.y - at.bottom()).min(0.))
        } else if was.y >= old.bottom() - 0.5 {
            (0., (now.bottom() - at.y).max(0.))
        } else if was.right() <= old.x + 0.5 {
            ((now.x - at.right()).min(0.), 0.)
        } else if was.x >= old.right() - 0.5 {
            ((now.right() - at.x).max(0.), 0.)
        } else {
            continue;
        };
        total = (total.0 + way.0, total.1 + way.1);
    }
    (total != (0., 0.)).then_some(total)
}

/// Whether `at` is past a named solid from the side `was` was on, before
/// the ground changed: through it.
pub(crate) fn crosses(was: &Rect, at: &Rect, before: &Ground, ground: &Ground) -> bool {
    let across = |a: &Rect, b: &Rect| a.x < b.right() && b.x < a.right();
    let rows = |a: &Rect, b: &Rect| a.y < b.bottom() && b.y < a.bottom();
    ground.objects().iter().any(|&(id, now)| {
        let Some(old) = before.object(id).filter(|old| !jumped(old, &now)) else {
            return false;
        };
        let down = was.bottom() <= old.y + 0.5 && at.y >= now.bottom() - 0.5;
        let up = was.y >= old.bottom() - 0.5 && at.bottom() <= now.y + 0.5;
        let right = was.right() <= old.x + 0.5 && at.x >= now.right() - 0.5;
        let left = was.x >= old.right() - 0.5 && at.right() <= now.x + 0.5;
        ((down || up) && across(was, &old) && across(at, &now))
            || ((right || left) && rows(was, &old) && rows(at, &now))
    })
}

/// Whether a named solid going from `old` to `now` moved too far for one
/// frame to have swept the way: it jumped there (a new layout).
fn jumped(old: &Rect, now: &Rect) -> bool {
    (now.x - old.x).abs() + (now.y - old.y).abs() > JUMPED
}

/// Whether a solid going from `old` to `now` (each side moving evenly)
/// overlaps `body` at some point on the way.
pub(crate) fn swept(old: &Rect, now: &Rect, body: &Rect) -> bool {
    // Each side's place at t is a + b t; the overlap needs four of them
    // past `body`'s sides: an interval of t each, all in 0..1.
    let mut span = (0_f32, 1_f32);
    let mut keep = |a: f32, b: f32, limit: f32, before: bool| {
        // before: a + b t < limit; else a + b t > limit.
        let (a, b, limit) = if before {
            (a, b, limit)
        } else {
            (-a, -b, -limit)
        };
        let limit = limit - TOUCH;
        if b.abs() < 1e-6 {
            if a >= limit {
                span = (1., 0.);
            }
        } else if b > 0. {
            span.1 = span.1.min((limit - a) / b);
        } else {
            span.0 = span.0.max((limit - a) / b);
        }
    };
    keep(old.x, now.x - old.x, body.right(), true);
    keep(old.right(), now.right() - old.right(), body.x, false);
    keep(old.y, now.y - old.y, body.bottom(), true);
    keep(old.bottom(), now.bottom() - old.bottom(), body.y, false);
    span.0 <= span.1
}

#[cfg(test)]
mod tests {
    use super::swept;
    use crate::game::rect::Rect;

    #[test]
    fn a_solid_s_way_is_swept_whole() {
        let body = Rect::new(100., 100., 10., 10.);
        let at = |x, y| Rect::new(x, y, 40., 20.);
        // (from, to, swept)
        let cases = [
            (at(80., 95.), at(80., 95.), true),
            (at(0., 95.), at(200., 95.), true),
            (at(0., 30.), at(200., 30.), false),
            (at(80., 200.), at(80., 40.), true),
            (at(0., 0.), at(200., 200.), true),
            (at(0., 200.), at(200., 400.), false),
            // Standing on it: touching is no overlap.
            (at(80., 110.), at(80., 110.), false),
        ];
        for (from, to, expected) in cases {
            assert_eq!(swept(&from, &to, &body), expected, "{from:?} → {to:?}");
        }
    }
}
