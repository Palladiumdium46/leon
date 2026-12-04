//! A rectangle in the game's world (GAME-1): logical pixels from the
//! window's top left, y going down.

/// A rectangle: its top-left corner and size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub(crate) const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub(crate) const fn square(x: f32, y: f32, side: f32) -> Self {
        Self::new(x, y, side, side)
    }

    pub(crate) fn right(&self) -> f32 {
        self.x + self.w
    }

    pub(crate) fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub(crate) fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }

    /// Whether they share some area: touching is not overlapping.
    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// Whether `other` lies inside this one, edges included.
    pub(crate) fn contains(&self, other: &Self) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    /// The part they share; `None` when they share no area.
    pub(crate) fn intersect(&self, other: &Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let w = self.right().min(other.right()) - x;
        let h = self.bottom().min(other.bottom()) - y;
        (w > 0. && h > 0.).then_some(Self::new(x, y, w, h))
    }

    /// The smallest rectangle holding both.
    pub(crate) fn union(&self, other: &Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    /// Grown by `by` on every side.
    pub(crate) fn grown(&self, by: f32) -> Self {
        Self::new(self.x - by, self.y - by, self.w + 2. * by, self.h + 2. * by)
    }

    /// Whether `other` is this rectangle, but for float rounding.
    pub(crate) fn same(&self, other: &Self) -> bool {
        (self.x - other.x).abs() < 0.01
            && (self.y - other.y).abs() < 0.01
            && (self.right() - other.right()).abs() < 0.01
            && (self.bottom() - other.bottom()).abs() < 0.01
    }

    /// Moved by `dx`, `dy`.
    pub(crate) fn shifted(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }
}

/// The distance between two points.
pub(crate) fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[cfg(test)]
mod tests {
    use super::Rect;

    #[test]
    fn touching_is_not_overlapping() {
        let a = Rect::new(0., 0., 10., 10.);
        let cases = [
            (Rect::new(10., 0., 5., 5.), false),
            (Rect::new(9.9, 0., 5., 5.), true),
            (Rect::new(0., 10., 5., 5.), false),
            (Rect::new(2., 2., 2., 2.), true),
        ];
        for (b, overlaps) in cases {
            assert_eq!(a.overlaps(&b), overlaps, "{b:?}");
            assert_eq!(a.intersect(&b).is_some(), overlaps, "{b:?}");
        }
        assert!(a.contains(&Rect::new(0., 0., 10., 10.)));
        assert!(!a.contains(&Rect::new(1., 1., 10., 1.)));
        assert_eq!(
            a.union(&Rect::new(20., -5., 1., 1.)),
            Rect::new(0., -5., 21., 15.)
        );
    }
}
