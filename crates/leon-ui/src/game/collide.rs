//! How the square's moves meet the ground (GAME-1): blocked from every
//! side, with a few pixels' help past corners and ledges, up through a
//! line or a box from below when its jump lands it on top, down through
//! one when there is room under it, and pushed out of what comes over it. Pure: rectangles in, rectangles out.

use super::ground::Ground;
use super::rect::Rect;
use super::tuning::CORNER;

/// Going through ground: up from below, to stand on it; down, dropped
/// through what it stood on. Its top's y once past.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Through {
    Up(f32),
    Down(f32),
}

/// Where a square going through ground is after moving to `y` at speed
/// `vy`, and whether it is past: up, once its top reaches the top it goes
/// to (put there if it stops short); down, once under what it left.
pub(crate) fn pass(through: Through, y: f32, vy: f32) -> (f32, bool) {
    match through {
        Through::Up(top) if y > top && vy >= 0. => (top, true),
        Through::Up(top) => (y, y <= top),
        Through::Down(top) => (y, y >= top),
    }
}

/// What a move up or down met.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Upright {
    /// Nothing in the way, or a corner slipped past.
    Moved,
    /// Stopped by what is under it.
    Landed,
    /// Stopped by what is over its head.
    Bumped,
    /// Going up through what is over its head, to stand on it with its top
    /// at this y.
    Through(f32),
}

/// `body` moved across by `dx`, and whether something stopped it. Feet
/// clipping a ledge's top by `CORNER` at most step up onto it.
pub(crate) fn across(ground: &Ground, body: Rect, dx: f32) -> (Rect, bool) {
    if dx == 0. {
        return (body, false);
    }
    let (moved, hit) = ground.sweep_x(&body, dx);
    let body = body.shifted(moved, 0.);
    if hit.is_none() || moved.abs() >= dx.abs() {
        return (body, false);
    }
    let rest = dx - moved;
    for lift in steps(CORNER) {
        let lifted = body.shifted(0., -lift);
        if ground.hits(&lifted) {
            break;
        }
        let (more, _) = ground.sweep_x(&lifted, rest);
        if more.abs() > 0.01 {
            return (lifted.shifted(more, 0.), false);
        }
    }
    (body, true)
}

/// `body` moved up or down by `dy`, and what it met. Rising, `room` is how
/// much higher its jump can still take it: a head under a line or a box
/// slips past its corner by `CORNER` at most, else goes up through it when
/// the square fits on top of it within `room` — with `stack` (the higher
/// jump, a dash), on top of all that is stacked right over it too, too close to
/// stand between, as a paragraph's lines — else bumps.
pub(crate) fn upright(
    ground: &Ground,
    body: Rect,
    dy: f32,
    (room, stack): (f32, bool),
) -> (Rect, Upright) {
    if dy == 0. {
        return (body, Upright::Moved);
    }
    let (moved, hit) = ground.sweep_y(&body, dy);
    let Some(hit) = hit.filter(|_| moved.abs() < dy.abs()) else {
        return (body.shifted(0., moved), Upright::Moved);
    };
    if dy > 0. {
        return (body.shifted(0., moved), Upright::Landed);
    }
    let first = if body.centre().0 < hit.centre().0 {
        -1.
    } else {
        1.
    };
    for nudge in steps(CORNER) {
        for way in [first, -first] {
            let beside = body.shifted(way * nudge, 0.);
            if !ground.hits(&beside) && !ground.hits(&beside.shifted(0., dy)) {
                return (beside.shifted(0., dy), Upright::Moved);
            }
        }
    }
    // On top of what it hit, or, where more is in the way (a paragraph's
    // next line, closer than the square is tall), on top of all of it.
    let mut on_top = Rect {
        y: hit.y - body.h,
        ..body
    };
    while body.y - on_top.y <= room {
        let mut over: Option<f32> = None;
        ground.each_overlapping(&on_top, |r| over = Some(over.map_or(r.y, |y| y.min(r.y))));
        match over {
            None => return (body.shifted(0., dy), Upright::Through(on_top.y)),
            Some(y) if stack => on_top.y = y - body.h,
            Some(_) => break,
        }
    }
    (body.shifted(0., moved), Upright::Bumped)
}

/// Where `body`, standing on `support`, can drop down through it: its top's
/// y just under it, when the square fits there and `support` is thin
/// enough that `room` (a jump's height) covers its height and the
/// square's, as going up through it would.
pub(crate) fn drop_through(ground: &Ground, body: Rect, support: Rect, room: f32) -> Option<f32> {
    let under = Rect {
        y: support.bottom(),
        ..body
    };
    (under.y - body.y <= room && !ground.hits(&under)).then_some(under.y)
}

/// The side (-1 left, 1 right) of a wall within `reach` of `body`; the
/// nearer when both.
pub(crate) fn wall(ground: &Ground, body: Rect, reach: f32) -> Option<f32> {
    let gap = |way: f32| {
        let (moved, hit) = ground.sweep_x(&body, way * reach);
        hit.map(|_| moved.abs())
    };
    match (gap(-1.), gap(1.)) {
        (Some(l), Some(r)) => Some(if l <= r { -1. } else { 1. }),
        (Some(_), None) => Some(-1.),
        (None, Some(_)) => Some(1.),
        (None, None) => None,
    }
}

/// How far to move `body` out of what overlaps it; `None` when nothing
/// overlaps it. First back out the side it was on before what came over
/// it moved there (`before`, the ground of the frame before: a box rising
/// under the square, however far it moved in a frame, puts it on top,
/// never through to the other side), then the shortest way that leaves it
/// free, up as a last resort.
pub(crate) fn push_out(
    ground: &Ground,
    before: Option<&Ground>,
    body: Rect,
    allowed: impl Fn(&Rect) -> bool,
) -> Option<(f32, f32)> {
    let (over, count) = ground.overlapping::<8>(&body);
    if count == 0 {
        return None;
    }
    let over = &over[..count];
    let came = over.iter().filter_map(|r| {
        let was = before?.counterpart(r)?;
        Some(if body.bottom() <= was.y + 0.5 {
            (0., r.y - body.bottom())
        } else if body.y >= was.bottom() - 0.5 {
            (0., r.bottom() - body.y)
        } else if body.right() <= was.x + 0.5 {
            (r.x - body.right(), 0.)
        } else if body.x >= was.right() - 0.5 {
            (r.right() - body.x, 0.)
        } else {
            return None;
        })
    });
    let mut ways: Vec<(f32, f32)> = over
        .iter()
        .flat_map(|r| {
            [
                (0., r.y - body.bottom()),
                (0., r.bottom() - body.y),
                (r.x - body.right(), 0.),
                (r.right() - body.x, 0.),
            ]
        })
        .collect();
    ways.sort_by(|a, b| (a.0.abs() + a.1.abs()).total_cmp(&(b.0.abs() + b.1.abs())));
    let up = (1..=200_u8).map(|k| (0., -2. * f32::from(k)));
    // Back out the side it came from, as it came; else never past the
    // middle of what it overlaps.
    let free = |&(dx, dy): &(f32, f32)| {
        let at = body.shifted(dx, dy);
        !ground.hits(&at) && allowed(&at)
    };
    let came: Vec<(f32, f32)> = came.collect();
    came.into_iter()
        .find(free)
        .or_else(|| {
            ways.into_iter()
                .chain(up)
                .find(|way| free(way) && !past_middle(over, &body, &body.shifted(way.0, way.1)))
        })
        .or(Some((0., 0.)))
}

/// Whether `at` is past one of the solids `over` that `body` overlaps,
/// from the half of it `body`'s middle is in: out of a line that grew over
/// its top, the square is not pushed up through it, nor down through one
/// it sinks into.
fn past_middle(over: &[Rect], body: &Rect, at: &Rect) -> bool {
    let middle = body.y + body.h / 2.;
    over.iter().any(|r| {
        let lower = middle > r.y + r.h / 2.;
        if lower {
            at.bottom() <= r.y + 0.5
        } else {
            at.y >= r.bottom() - 0.5
        }
    })
}

/// 1, 2… up to `most` pixels.
fn steps(most: f32) -> impl Iterator<Item = f32> {
    (1..=u8::MAX).map(f32::from).take_while(move |n| *n <= most)
}
