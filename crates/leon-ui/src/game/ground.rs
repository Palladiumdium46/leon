//! Where the game's square can go (GAME-1): solid rectangles, solid on
//! every side, read from what the window drew (`build`), never drawn. The
//! window's sides are walls and its top a ceiling; its bottom is open (the
//! square falls off and starts again). A
//! coarse grid of buckets keeps a query to the few rectangles near it.

use super::rect::Rect;

/// A bucket's side, in logical pixels.
const BUCKET: f32 = 64.;
/// How thick the window's walls and ceiling are.
const WALL: f32 = 1000.;
/// How far the ground may move under something and still carry it.
const CARRY: f32 = 48.;
/// A side this close to another touches it.
pub(crate) const TOUCH: f32 = 0.05;

/// The solid rectangles of one frame, the window's edges first.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ground {
    /// The window's size, in logical pixels.
    pub width: f32,
    pub height: f32,
    rects: Vec<Rect>,
    /// While a drawer or a dialog's scrim shows, its panels: the only
    /// places a flag or a power-up may be; empty for anywhere.
    open: Vec<Rect>,
    /// The solids a view named (the flow diagram's boxes, the game's card),
    /// by their ids, while they show whole.
    objects: Vec<(u64, Rect)>,
    buckets: Vec<Vec<u32>>,
    cols: usize,
    rows: usize,
}

/// How many of the rectangles are the window's edges.
const EDGES: usize = 3;

impl Ground {
    /// Nothing but the window's edges, for a window `width` × `height`.
    pub(crate) fn new(width: f32, height: f32) -> Self {
        let mut ground = Self::default();
        ground.rebuild(width, height, &[]);
        ground
    }

    /// The window's edges and `solids`, in place of what it held; its
    /// buffers are kept, so a rebuild allocates nothing once warm.
    pub(crate) fn rebuild(&mut self, width: f32, height: f32, solids: &[Rect]) {
        self.width = width;
        self.height = height;
        self.rects.clear();
        self.rects.extend([
            Rect::new(-WALL, -WALL, WALL, height + 2. * WALL),
            Rect::new(width, -WALL, WALL, height + 2. * WALL),
            Rect::new(-WALL, -WALL, width + 2. * WALL, WALL),
        ]);
        let window = Rect::new(0., 0., width, height);
        self.rects
            .extend(solids.iter().filter_map(|r| r.intersect(&window)));
        self.cols = count(width);
        self.rows = count(height);
        let total = self.cols * self.rows;
        self.buckets.resize_with(total, Vec::new);
        self.buckets.truncate(total);
        for bucket in &mut self.buckets {
            bucket.clear();
        }
        for (i, rect) in self.rects.iter().enumerate() {
            let Ok(i) = u32::try_from(i) else { break };
            let (cols, rows) = span(rect, self.cols, self.rows);
            for row in rows {
                for col in cols.clone() {
                    self.buckets[row * self.cols + col].push(i);
                }
            }
        }
    }

    /// Where a flag or a power-up may be: only in `open`'s rectangles,
    /// unless it is empty.
    pub(crate) fn set_open(&mut self, open: &[Rect]) {
        self.open.clear();
        self.open.extend_from_slice(open);
    }

    /// Whether `at` is where a flag or a power-up may be: not hidden under
    /// a scrim.
    pub(crate) fn shown(&self, at: &Rect) -> bool {
        self.open.is_empty() || self.open.iter().any(|o| o.contains(at))
    }

    /// The named solids among `objects` that show whole, in place of those
    /// held.
    pub(crate) fn set_objects(&mut self, objects: impl Iterator<Item = (u64, Rect)>) {
        self.objects.clear();
        let shown: Vec<(u64, Rect)> = objects
            .filter(|(_, at)| self.rects[EDGES..].iter().any(|r| r.same(at)))
            .collect();
        self.objects = shown;
    }

    /// The named solids that show whole.
    pub(crate) fn objects(&self) -> &[(u64, Rect)] {
        &self.objects
    }

    /// The named solid `id`, if it shows whole.
    pub(crate) fn object(&self, id: u64) -> Option<Rect> {
        self.objects
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, at)| *at)
    }

    /// What the window shows that is solid, its edges left out.
    pub(crate) fn solids(&self) -> &[Rect] {
        self.rects.get(EDGES..).unwrap_or_default()
    }

    /// Calls `f` with each rectangle that may overlap `area`, some more
    /// than once.
    fn near(&self, area: &Rect, mut f: impl FnMut(&Rect)) {
        let (cols, rows) = span(area, self.cols, self.rows);
        for row in rows {
            for col in cols.clone() {
                for &i in &self.buckets[row * self.cols + col] {
                    if let Some(rect) = self.rects.get(i as usize) {
                        f(rect);
                    }
                }
            }
        }
    }

    /// Whether `rect` overlaps something solid.
    pub(crate) fn hits(&self, rect: &Rect) -> bool {
        let mut hit = false;
        self.near(rect, |r| hit |= r.overlaps(rect));
        hit
    }

    /// Calls `f` with each solid rectangle `area` overlaps, some more
    /// than once.
    pub(crate) fn each_overlapping(&self, area: &Rect, mut f: impl FnMut(&Rect)) {
        self.near(area, |r| {
            if r.overlaps(area) {
                f(r);
            }
        });
    }

    /// The solid rectangles `rect` overlaps, at most `N`.
    pub(crate) fn overlapping<const N: usize>(&self, rect: &Rect) -> ([Rect; N], usize) {
        let mut found = [Rect::default(); N];
        let mut count = 0;
        self.near(rect, |r| {
            if r.overlaps(rect) && count < N && !found[..count].contains(r) {
                found[count] = *r;
                count += 1;
            }
        });
        (found, count)
    }

    /// How far `body` can move by `dx` before a side touches something
    /// in its way, and what that is. What it already overlaps is not in
    /// its way.
    pub(crate) fn sweep_x(&self, body: &Rect, dx: f32) -> (f32, Option<Rect>) {
        let area = body.union(&body.shifted(dx, 0.));
        let mut best = (dx, None);
        self.near(&area, |r| {
            if r.y >= body.bottom() || body.y >= r.bottom() {
                return;
            }
            let gap = if dx > 0. {
                r.x - body.right()
            } else {
                body.x - r.right()
            };
            if gap >= -TOUCH && gap < best.0.abs() {
                best = (gap.max(0.).copysign(dx), Some(*r));
            }
        });
        best
    }

    /// The same as [`Self::sweep_x`], up or down.
    pub(crate) fn sweep_y(&self, body: &Rect, dy: f32) -> (f32, Option<Rect>) {
        let area = body.union(&body.shifted(0., dy));
        let mut best = (dy, None);
        self.near(&area, |r| {
            // Over it by no more than `support` stands on: not in its way.
            if r.right().min(body.right()) - r.x.max(body.x) <= TOUCH {
                return;
            }
            let gap = if dy > 0. {
                r.y - body.bottom()
            } else {
                body.y - r.bottom()
            };
            if gap >= -TOUCH && gap < best.0.abs() {
                best = (gap.max(0.).copysign(dy), Some(*r));
            }
        });
        best
    }

    /// What `body` stands on: the solid top right under its feet that it
    /// covers most; `None` in the air.
    pub(crate) fn support(&self, body: &Rect) -> Option<Rect> {
        let feet = Rect::new(body.x, body.bottom() - TOUCH, body.w, 3. * TOUCH);
        let mut best: Option<(f32, Rect)> = None;
        self.near(&feet, |r| {
            let under = (r.y - body.bottom()).abs() <= 2. * TOUCH;
            let width = r.right().min(body.right()) - r.x.max(body.x);
            if under && width > TOUCH && best.is_none_or(|(w, _)| width > w) {
                best = Some((width, *r));
            }
        });
        best.map(|(_, r)| r)
    }

    /// The rectangle of this ground that `r`, of another frame's, is: the
    /// nearest of its size within `CARRY`.
    pub(crate) fn counterpart(&self, r: &Rect) -> Option<Rect> {
        let mut best: Option<(f32, Rect)> = None;
        self.each_overlapping(&r.grown(CARRY), |was| {
            if (was.h - r.h).abs() <= 1. && (was.w - r.w).abs() <= 2. {
                let far = (was.x - r.x).abs() + (was.y - r.y).abs();
                if far <= CARRY && best.is_none_or(|(f, _)| far < f) {
                    best = Some((far, *was));
                }
            }
        });
        best.map(|(_, was)| was)
    }

    /// How far `item` moves with what it stood on in `before`: nothing when
    /// it still stands on something; `None` when what it stood on is gone or
    /// moved too far.
    pub(crate) fn carried(&self, item: &Rect, before: &Ground) -> Option<(f32, f32)> {
        if self.support(item).is_some() {
            return Some((0., 0.));
        }
        let stood = before.support(item)?;
        let now = self.counterpart(&stood)?;
        Some((now.x - stood.x, now.y - stood.y))
    }
}

/// How many buckets `length` takes.
fn count(length: f32) -> usize {
    index(length.max(1.) - f32::EPSILON) + 1
}

/// The bucket at `at` along a row or column; 0 before the first.
fn index(at: f32) -> usize {
    if at <= 0. {
        return 0;
    }
    // A window is far smaller than `usize::MAX` buckets.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positive and small"
    )]
    let i = (at / BUCKET) as usize;
    i
}

/// The buckets `rect` overlaps, clamped to the grid.
fn span(rect: &Rect, cols: usize, rows: usize) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let range = |from: f32, to: f32, n: usize| {
        let last = n.saturating_sub(1);
        index(from).min(last)..index(to).min(last) + 1
    };
    (
        range(rect.x, rect.right(), cols),
        range(rect.y, rect.bottom(), rows),
    )
}

#[cfg(test)]
mod tests {
    use super::{Ground, Rect};

    fn ground() -> Ground {
        let mut ground = Ground::new(400., 300.);
        ground.rebuild(
            400.,
            300.,
            &[
                Rect::new(100., 200., 100., 10.),
                Rect::new(250., 0., 10., 80.),
            ],
        );
        ground
    }

    #[test]
    fn a_move_stops_against_what_is_in_its_way() {
        let ground = ground();
        let body = Rect::square(50., 190., 10.);
        let cases = [
            // Right, into the window's right wall.
            (Rect::square(380., 50., 10.), 50., 10.),
            // Left, into the window's left wall.
            (Rect::square(5., 50., 10.), -20., -5.),
            // Right along the block's top: nothing in the way.
            (body, 200., 200.),
            // Right, into the post.
            (Rect::square(200., 20., 10.), 100., 40.),
        ];
        for (body, dx, moved) in cases {
            let (got, _) = ground.sweep_x(&body, dx);
            assert!((got - moved).abs() < 1e-3, "{body:?} by {dx}: {got}");
        }
        // Down onto the block; beside it, through the open bottom.
        let (down, hit) = ground.sweep_y(&Rect::square(120., 100., 10.), 500.);
        assert!((down - 90.).abs() < 1e-3);
        assert_eq!(hit, Some(Rect::new(100., 200., 100., 10.)));
        let (down, hit) = ground.sweep_y(&Rect::square(20., 100., 10.), 500.);
        assert!((down - 500.).abs() < 1e-3 && hit.is_none());
    }

    #[test]
    fn it_stands_on_what_is_right_under_its_feet() {
        let ground = ground();
        let on = |x: f32, y: f32| ground.support(&Rect::square(x, y, 10.));
        assert_eq!(on(95., 190.), Some(Rect::new(100., 200., 100., 10.)));
        assert_eq!(on(120., 189.), None, "a pixel above");
        assert_eq!(on(89.9, 190.), None, "beside it");
        assert!(on(20., 290.).is_none(), "the window's bottom is open");
        assert!(ground.hits(&Rect::square(120., 195., 10.)));
        assert!(!ground.hits(&Rect::square(120., 190., 10.)));
    }
}
