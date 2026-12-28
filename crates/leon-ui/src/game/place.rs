//! Where a destination or a power-up may go (GAME-1): on top of the ground,
//! where the square can get to. The tops of the ground are platforms; one
//! leads to another by walking (level, side by side), by a jump (up to
//! 0.9 of the jump's height, as far across as its time in the air allows)
//! or by a fall. Walls and ceilings on the way are not looked at.

use super::body::Powers;
use super::ground::{Ground, TOUCH};
use super::rect::Rect;
use super::rng::Rng;
use super::tuning::{CORNER, FALL_FACTOR, GLIDE_FALL, GRAVITY, JUMP_HEIGHT, RUN, SIDE};

/// Room kept free over a platform: the square, and a little more.
const CLEAR: f32 = SIDE + 3.;
/// The share of the run's top speed a jump across is counted at.
const ACROSS: f32 = 0.8;
/// How high a double jump adds.
pub(crate) const DOUBLE_HEIGHT: f32 = 70.;

/// The free top of something solid: its height and its span across.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Platform {
    pub y: f32,
    pub x0: f32,
    pub x1: f32,
}

/// What the square can do to get somewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Reach {
    /// The highest jump, double jump included.
    pub height: f32,
    pub glide: bool,
}

impl Reach {
    /// How high and how far `powers` take the square.
    pub(crate) fn of(powers: Powers) -> Self {
        let jump = if powers.high { 210. } else { JUMP_HEIGHT };
        let double = if powers.double { DOUBLE_HEIGHT } else { 0. };
        Self {
            height: jump + double,
            glide: powers.glide,
        }
    }
}

/// The platforms of `ground` at least `width` wide, into `out` (cleared
/// first); `scratch` is kept between calls.
pub(crate) fn platforms(
    ground: &Ground,
    width: f32,
    scratch: &mut Vec<(f32, f32)>,
    out: &mut Vec<Platform>,
) {
    out.clear();
    for top in ground.solids() {
        let band = Rect::new(top.x, top.y - CLEAR, top.w, CLEAR);
        scratch.clear();
        ground.each_overlapping(&band, |r| scratch.push((r.x, r.right())));
        scratch.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut from = top.x;
        for &(x0, x1) in scratch.iter().chain([&(top.right(), top.right())]) {
            if x0 - from >= width {
                out.push(Platform {
                    y: top.y,
                    x0: from,
                    x1: x0.min(top.right()),
                });
            }
            from = from.max(x1);
        }
    }
}

/// Columns tried for a spot before taking any platform.
const COLUMNS: usize = 32;

/// A spot at random on `platforms` for something `width` wide: its
/// platform and its left x. A column of the window first, every column as
/// likely, then one of the platforms there, so a pane of many short rows
/// gets no more than its width's share; any platform when no column
/// tried has one. `None` without platforms.
pub(crate) fn pick(platforms: &[Platform], width: f32, rng: &mut Rng) -> Option<(Platform, f32)> {
    let from = platforms.iter().map(|p| p.x0).reduce(f32::min)?;
    let to = platforms.iter().map(|p| p.x1).fold(from, f32::max);
    let mut there: Vec<&Platform> = Vec::new();
    for _ in 0..COLUMNS {
        let x = rng.between(from, (to - width).max(from));
        there.clear();
        there.extend(platforms.iter().filter(|p| p.x0 <= x && x + width <= p.x1));
        if !there.is_empty() {
            return Some((*there[rng.below(there.len())], x));
        }
    }
    let p = platforms[rng.below(platforms.len())];
    Some((p, p.x0 + rng.between(0., (p.x1 - p.x0 - width).max(0.))))
}

/// Whether the square can get from `a` onto `b`.
pub(crate) fn connects(a: &Platform, b: &Platform, reach: Reach) -> bool {
    let gap = (a.x0.max(b.x0) - a.x1.min(b.x1)).max(0.);
    let rise = a.y - b.y;
    if rise.abs() <= CORNER && gap <= 1. {
        return true;
    }
    if rise > 0.9 * reach.height {
        return false;
    }
    let up = (2. * reach.height / GRAVITY).sqrt();
    let drop = reach.height - rise;
    let down = if reach.glide {
        drop / GLIDE_FALL
    } else {
        (2. * drop / (GRAVITY * FALL_FACTOR)).sqrt()
    };
    gap <= RUN * ACROSS * (up + down)
}

/// Marks in `seen` the platforms reachable from `from` (the one given
/// included); `seen` holds one flag per platform, set ones already
/// reached.
pub(crate) fn reach_from(
    platforms: &[Platform],
    from: usize,
    reach: Reach,
    seen: &mut [bool],
    queue: &mut Vec<usize>,
) {
    queue.clear();
    if let Some(flag) = seen.get_mut(from) {
        *flag = true;
        queue.push(from);
    }
    while let Some(i) = queue.pop() {
        for (j, b) in platforms.iter().enumerate() {
            if !seen[j] && connects(&platforms[i], b, reach) {
                seen[j] = true;
                queue.push(j);
            }
        }
    }
}

/// The platform under `body`: the nearest top below its feet that it is
/// over; `None` when it is over nothing.
pub(crate) fn under(platforms: &[Platform], body: &Rect) -> Option<usize> {
    let over = |p: &Platform| p.x0 < body.right() && body.x < p.x1;
    platforms
        .iter()
        .enumerate()
        .filter(|(_, p)| over(p) && p.y >= body.bottom() - 2. * TOUCH - CORNER)
        .min_by(|(_, a), (_, b)| a.y.total_cmp(&b.y))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::{Platform, Reach, connects, pick, platforms, reach_from};
    use crate::game::ground::Ground;
    use crate::game::rect::Rect;
    use crate::game::rng::Rng;
    use crate::game::tuning::JUMP_HEIGHT;

    const BASE: Reach = Reach {
        height: JUMP_HEIGHT,
        glide: false,
    };

    #[test]
    fn a_platform_is_the_free_part_of_a_top() {
        let mut ground = Ground::new(400., 300.);
        // A shelf, with a box on its middle.
        ground.rebuild(
            400.,
            300.,
            &[
                Rect::new(0., 200., 200., 10.),
                Rect::new(80., 180., 20., 20.),
            ],
        );
        let mut out = Vec::new();
        platforms(&ground, 12., &mut Vec::new(), &mut out);
        let shelf: Vec<_> = out.iter().filter(|p| (p.y - 200.).abs() < 0.1).collect();
        assert_eq!(shelf.len(), 2, "{out:?}");
        assert!((shelf[0].x1 - 80.).abs() < 0.1 && (shelf[1].x0 - 100.).abs() < 0.1);
        assert!(
            out.iter().any(|p| (p.y - 180.).abs() < 0.1),
            "the box's top"
        );
        assert!(
            out.iter().all(|p| p.y < 300.),
            "no floor: the bottom is open"
        );
    }

    /// A spot is as likely in any column of the window: a pane of many
    /// short rows gets no more than its width's share.
    #[test]
    fn spots_spread_across_the_window_not_by_platform() {
        // 20 rows 100 wide on the left, one floor 900 wide on the right.
        let mut all: Vec<Platform> = (0..20_u8)
            .map(|i| Platform {
                y: 100. + 30. * f32::from(i),
                x0: 0.,
                x1: 100.,
            })
            .collect();
        all.push(Platform {
            y: 500.,
            x0: 100.,
            x1: 1000.,
        });
        let mut rng = Rng::new(7);
        let picks = 2000_u16;
        let left = (0..picks)
            .filter(|_| {
                let (p, x) = pick(&all, 10., &mut rng).unwrap();
                assert!(p.x0 <= x && x + 10. <= p.x1, "{p:?} {x}");
                p.x1 <= 100.
            })
            .count();
        let share = f32::from(u16::try_from(left).unwrap()) / f32::from(picks);
        assert!((0.05..0.2).contains(&share), "left share {share}");
        assert!(pick(&[], 10., &mut rng).is_none());
    }

    #[test]
    fn jumps_reach_so_high_and_so_far() {
        let at = |y: f32, x0: f32| Platform {
            y,
            x0,
            x1: x0 + 50.,
        };
        let low = at(300., 0.);
        let cases = [
            // Level, side by side: a walk.
            (at(300., 50.), BASE, true),
            // 80 up (0.8 of the jump), close: yes; 95 up: no.
            (at(220., 60.), BASE, true),
            (at(205., 60.), BASE, false),
            // 95 up with a double jump: yes.
            (
                at(205., 60.),
                Reach {
                    height: JUMP_HEIGHT + super::DOUBLE_HEIGHT,
                    glide: false,
                },
                true,
            ),
            // Level but 400 across: too far, unless gliding.
            (at(300., 450.), BASE, false),
            (
                at(300., 450.),
                Reach {
                    height: JUMP_HEIGHT,
                    glide: true,
                },
                true,
            ),
            // 200 down, 150 across: a fall.
            (at(500., 200.), BASE, true),
        ];
        for (b, reach, expected) in cases {
            assert_eq!(connects(&low, &b, reach), expected, "{b:?} {reach:?}");
        }
        let chain = [at(300., 0.), at(220., 60.), at(140., 120.), at(0., 0.)];
        let mut seen = vec![false; chain.len()];
        reach_from(&chain, 0, BASE, &mut seen, &mut Vec::new());
        assert_eq!(seen, [true, true, true, false]);
    }
}
