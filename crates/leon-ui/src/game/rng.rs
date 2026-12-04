//! A small random number generator (xorshift) for the game (GAME-1):
//! good enough to place items and scatter dust, no dependency.

#[derive(Debug, Clone)]
pub(crate) struct Rng(u64);

impl Rng {
    /// Seeded with `seed` (never 0).
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A number in `0..n`; 0 when `n` is 0.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.next() % n).unwrap_or(0)
    }

    /// A number in `lo..hi`.
    pub(crate) fn between(&mut self, lo: f32, hi: f32) -> f32 {
        let unit = f32::from(u16::try_from(self.next() >> 48).unwrap_or(0)) / 65536.;
        lo + (hi - lo) * unit
    }
}
