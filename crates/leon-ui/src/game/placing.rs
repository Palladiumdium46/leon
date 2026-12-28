//! Where a game puts things (GAME-1): its starting point, anywhere on the
//! ground; its destination and power-ups, where the square can get to with
//! its powers or those lying on the way (`place`'s platforms), the
//! destination far from it.

use super::ground::Ground;
use super::keep::free;
use super::place::{self, Platform, Reach};
use super::rect::{Rect, distance};
use super::timer;
use super::tuning::SIDE;
use super::world::{ITEM, Pickup, Power, World};

/// How far from the square a destination goes.
const GOAL_RANGE: (f32, f32) = (260., 900.);
/// How far from the square and the destination a power-up goes.
const PICKUP_RANGE: (f32, f32) = (80., 600.);
/// A start this near the window's top is too cramped.
const START_TOP: f32 = 60.;
/// Most power-ups lying around at once: each new destination adds one
/// until there are this many.
pub(crate) const MOST_PICKUPS: usize = 8;
/// Most power-ups of one kind lying around at once, for a varied mix.
pub(crate) const MOST_ALIKE: usize = 2;
/// The share of destinations floating in the air.
pub(crate) const FLOATING: f32 = 0.4;
/// A floating destination's bottom this high over its platform at least…
pub(crate) const FLOAT_LOW: f32 = 24.;
/// …and this share of the highest jump at most.
const FLOAT_HIGH: f32 = 0.8;
/// Room kept free round a floating destination.
const FLOAT_ROOM: f32 = 3.;
/// A floating destination stays this far under the window's top, its
/// timer's ring whole.
const FLOAT_TOP: f32 = 24.;

impl World {
    /// A starting point at random on the ground: the top-left corner of the
    /// square standing on a platform; the window's middle when there is
    /// no ground at all.
    pub(super) fn pick_start(&mut self, ground: &Ground) -> (f32, f32) {
        place::platforms(ground, SIDE + 2., &mut self.scratch, &mut self.platforms);
        let open: Vec<Platform> = self
            .platforms
            .iter()
            .filter(|p| p.y >= START_TOP)
            .copied()
            .collect();
        match place::pick(&open, SIDE + 2., &mut self.rng) {
            Some((p, x)) => (x + 1., p.y - SIDE),
            None => (ground.width / 2., ground.height / 3.),
        }
    }

    /// Whether the square fits standing at its starting point.
    pub(super) fn stands_at_start(&self, ground: &Ground) -> bool {
        let at = Rect::square(self.start.0, self.start.1, SIDE);
        !ground.hits(&at) && ground.support(&at).is_some()
    }

    /// A new destination, popping in now; timed again when `retime`, else
    /// its time runs on.
    pub(super) fn move_goal(&mut self, ground: &Ground, retime: bool) {
        self.goal = self.goal_spot(ground);
        self.goal_since = self.clock;
        if retime {
            self.time_goal();
        }
    }

    /// The destination's time, from the score and its way from the square.
    fn time_goal(&mut self) {
        let (me, goal) = (self.body.rect().centre(), self.goal.centre());
        let way = (goal.0 - me.0).abs() + (goal.1 - me.1).abs();
        self.goal_time = timer::limit(self.score, way).map(|t| (t, t));
    }

    /// A new destination far from the square, and one power-up more
    /// while there are fewer than `MOST_PICKUPS`, all where the square can
    /// get to; those lying there stay where they are.
    pub(super) fn place(&mut self, ground: &Ground) {
        if self.pickups.len() < MOST_PICKUPS {
            let at = self.pickup_spot(ground, None);
            let open: Vec<Power> = Power::ALL
                .into_iter()
                .filter(|&kind| {
                    self.pickups.iter().filter(|p| p.power == kind).count() < MOST_ALIKE
                })
                .collect();
            if let Some(at) = at
                && !open.is_empty()
            {
                let power = open[self.rng.below(open.len())];
                self.pickups.push(Pickup { power, at });
            }
        }
        self.goal = self.goal_spot(ground);
        self.time_goal();
    }

    /// A destination's spot far from the square, where it can get to, away
    /// from the power-ups: floating in the air `FLOATING` of the time.
    fn goal_spot(&mut self, ground: &Ground) -> Rect {
        let reach = self.reachable(ground, true);
        let taken: Vec<Rect> = self.pickups.iter().map(|p| p.at).collect();
        let floating = (self.rng.between(0., 1.) < FLOATING)
            .then(|| self.floating_spot(ground, &reach, &taken))
            .flatten();
        floating.unwrap_or_else(|| self.spot(ground, &reach, GOAL_RANGE, &taken))
    }

    /// A spot in the air over a platform marked in `allowed`, as high as a
    /// jump goes with the powers running and those lying around, with
    /// room round it and nothing between it and the platform; its
    /// distance to the square in `GOAL_RANGE` if one is found, away from
    /// `taken`. `None` when there is no such spot.
    pub(super) fn floating_spot(
        &mut self,
        ground: &Ground,
        allowed: &[bool],
        taken: &[Rect],
    ) -> Option<Rect> {
        let powers = self
            .pickups
            .iter()
            .fold(self.powers(), |powers, p| p.power.add_to(powers));
        let high = Reach::of(powers).height * FLOAT_HIGH;
        if high <= FLOAT_LOW {
            return None;
        }
        let me = self.body.rect().centre();
        let open: Vec<Platform> = self
            .platforms
            .iter()
            .zip(allowed)
            .filter_map(|(p, ok)| ok.then_some(*p))
            .collect();
        let mut best: Option<(f32, Rect)> = None;
        for _ in 0..160 {
            let Some((p, x)) = place::pick(&open, ITEM, &mut self.rng) else {
                break;
            };
            let at = Rect::square(x, p.y - self.rng.between(FLOAT_LOW, high) - ITEM, ITEM);
            let way_up = Rect::new(at.x, at.y, ITEM, p.y - at.y - 0.5);
            if at.y < FLOAT_TOP
                || taken.iter().any(|t| at.overlaps(&t.grown(ITEM)))
                || !free(ground, &at.grown(FLOAT_ROOM))
                || ground.hits(&way_up)
            {
                continue;
            }
            let d = distance(at.centre(), me);
            let miss = (GOAL_RANGE.0 - d).max(0.) + (d - GOAL_RANGE.1).max(0.);
            if miss == 0. {
                return Some(at);
            }
            if best.is_none_or(|(m, _)| miss < m) {
                best = Some((miss, at));
            }
        }
        best.map(|(_, at)| at)
    }

    /// A spot for a power-up where the square can get to now, away from
    /// the square, the destination and the other power-ups (all but
    /// `except`); `None` when there is no free one.
    pub(super) fn pickup_spot(&mut self, ground: &Ground, except: Option<usize>) -> Option<Rect> {
        let now = self.reachable(ground, false);
        let mut taken: Vec<Rect> = self
            .pickups
            .iter()
            .enumerate()
            .filter(|&(i, _)| Some(i) != except)
            .map(|(_, p)| p.at)
            .collect();
        taken.extend([self.body.rect(), self.goal]);
        let at = self.spot(ground, &now, PICKUP_RANGE, &taken);
        let free = !ground.hits(&at) && !taken.iter().any(|t| at.overlaps(&t.grown(ITEM)));
        free.then_some(at)
    }

    /// Which platforms of `ground` the square can get to, from where it is
    /// (from its start while it is over nothing; all when both are), with
    /// its powers, and with those lying where it can get to when `nearby`.
    fn reachable(&mut self, ground: &Ground, nearby: bool) -> Vec<bool> {
        place::platforms(ground, ITEM, &mut self.scratch, &mut self.platforms);
        let mut seen = std::mem::take(&mut self.seen);
        seen.clear();
        seen.resize(self.platforms.len(), false);
        let reach = Reach::of(self.powers());
        let start = Rect::square(self.start.0, self.start.1, SIDE);
        let from = place::under(&self.platforms, &self.body.rect())
            .or_else(|| place::under(&self.platforms, &start));
        match from {
            Some(from) => {
                place::reach_from(&self.platforms, from, reach, &mut seen, &mut self.queue);
            }
            // Over nothing, its start scrolled away too: it comes back
            // somewhere, so anywhere will do.
            None => seen.fill(true),
        }
        let mut all = seen.clone();
        if nearby {
            for p in &self.pickups {
                let Some(on) = place::under(&self.platforms, &p.at) else {
                    continue;
                };
                if seen.get(on) == Some(&true) {
                    let reach = Reach::of(p.power.add_to(self.powers()));
                    place::reach_from(&self.platforms, on, reach, &mut all, &mut self.queue);
                }
            }
        }
        self.seen = seen;
        all
    }

    /// A spot on a platform marked in `allowed`, its distance to the
    /// square in `range` if one is found, away from `taken`; on the square's
    /// starting point when there is none.
    fn spot(
        &mut self,
        ground: &Ground,
        allowed: &[bool],
        range: (f32, f32),
        taken: &[Rect],
    ) -> Rect {
        let me = self.body.rect().centre();
        let open: Vec<Platform> = self
            .platforms
            .iter()
            .zip(allowed)
            .filter_map(|(p, ok)| ok.then_some(*p))
            .collect();
        let mut best: Option<(f32, Rect)> = None;
        for _ in 0..96 {
            let Some((p, x)) = place::pick(&open, ITEM, &mut self.rng) else {
                break;
            };
            let at = Rect::square(x, p.y - ITEM, ITEM);
            if taken.iter().any(|t| at.overlaps(&t.grown(ITEM))) || !ground.shown(&at) {
                continue;
            }
            let d = distance(at.centre(), me);
            let miss = (range.0 - d).max(0.) + (d - range.1).max(0.);
            if miss == 0. {
                return at;
            }
            if best.is_none_or(|(m, _)| miss < m) {
                best = Some((miss, at));
            }
        }
        best.map_or_else(
            || Rect::square(self.start.0, self.start.1 + SIDE - ITEM, ITEM),
            |(_, at)| at,
        )
    }
}
