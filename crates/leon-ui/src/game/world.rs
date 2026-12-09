//! One game (GAME-1): the square, its starting point, the destination it
//! runs to (timed from 10 points on, `timer`), the power-ups lying around
//! and those picked up, the score: a point per flag. A one-off run; the
//! best score lives with the workspace, in memory only. Time goes in fixed steps fed by the frames (hit-stops
//! feed none); what happened in a frame is kept as [`Event`]s for the
//! animation. Where things go is `placing`'s.

use super::body::{Body, Drop, Powers};
use super::ground::Ground;
use super::input::{Input, Key};
use super::place::Platform;
pub(crate) use super::power::{Event, Pickup, Power};
use super::rect::Rect;
use super::rng::Rng;
use super::tuning::{DASH_FREEZE, MAX_FRAME, PICK_STOP, POWER_TIME, REACH_STOP, SIDE, STEP};

/// The destination's and a power-up's side.
pub(crate) const ITEM: f32 = 12.;
/// The next destination shows this long after one is reached.
pub(crate) const NEXT_GOAL: f32 = 0.3;
/// Picking up a power already running adds its time, up to this many
/// times it.
pub(crate) const STACK: f32 = 3.;
/// How long a dash asked for is waited for.
pub(crate) const DASH_BUFFER: f32 = 0.1;
/// How long quitting takes, the square folding away.
pub(crate) const QUIT_TIME: f32 = 0.15;
/// After Leon's click, the seconds what it changes (the view opened, the
/// row selected) moves Leon only up or down.
const CLICK_HOLD: f32 = 1.;

#[derive(Debug)]
pub(crate) struct World {
    pub body: Body,
    pub input: Input,
    /// Where the square starts, and starts again when it falls off the
    /// window's bottom: its top-left corner.
    pub start: (f32, f32),
    pub goal: Rect,
    /// When the destination shows: a new one pops in a moment after.
    pub goal_since: f32,
    /// The destination last reached and when, while it celebrates.
    pub reached_goal: Option<(Rect, f32)>,
    /// Points: one per destination reached.
    pub score: u32,
    /// The destination's time, from 10 points on: seconds left, of how
    /// many. Counted in steps once it shows, so hit-stops (and a window
    /// not active, which moves no step) pause it.
    pub goal_time: Option<(f32, f32)>,
    pub pickups: Vec<Pickup>,
    /// Out on its own (GAME-2): the powers it always has; no flag, no
    /// power-up, no score. `None` in the game.
    pub companion: Option<Powers>,
    /// Seconds since the game started, hit-stops included.
    pub clock: f32,
    /// When quitting started.
    pub quitting: Option<f32>,
    pub events: Vec<Event>,
    /// Seconds left of each power, in `Power::ALL`'s order.
    left: [f32; 7],
    /// The time each power had when last picked up: its bar's whole.
    total: [f32; 7],
    /// Seconds still held still (a hit-stop, a dash's freeze).
    hold: f32,
    /// Seconds a dash asked for is still waited for: one asked a moment
    /// too early (mid-dash, just before landing) still comes.
    dash_wait: f32,
    /// When Leon alone last clicked what it stands on (GAME-2).
    clicked_at: Option<f32>,
    /// Time not yet stepped.
    lag: f32,
    /// Hit-stops and freezes are left out.
    still: bool,
    pub(super) rng: Rng,
    pub(super) platforms: Vec<Platform>,
    pub(super) seen: Vec<bool>,
    pub(super) queue: Vec<usize>,
    pub(super) scratch: Vec<(f32, f32)>,
}

impl World {
    /// A game on `ground`, starting at a random spot on it, the random
    /// places drawn from `seed`; `still` leaves hit-stops out (reduced
    /// motion).
    pub(crate) fn new(ground: &Ground, seed: u64, still: bool) -> Self {
        let mut world = Self::bare(ground, seed, still);
        world.place(ground);
        world
    }

    /// The square at a random start, nothing placed yet.
    pub(super) fn bare(ground: &Ground, seed: u64, still: bool) -> Self {
        let mut world = Self {
            body: Body::new(0., 0.),
            input: Input::default(),
            start: (0., 0.),
            goal: Rect::square(0., 0., ITEM),
            goal_since: 0.,
            reached_goal: None,
            score: 0,
            goal_time: None,
            pickups: Vec::with_capacity(super::placing::MOST_PICKUPS),
            companion: None,
            clock: 0.,
            quitting: None,
            events: Vec::new(),
            left: [0.; 7],
            total: [0.; 7],
            hold: 0.,
            dash_wait: 0.,
            clicked_at: None,
            lag: 0.,
            still,
            rng: Rng::new(seed),
            platforms: Vec::new(),
            seen: Vec::new(),
            queue: Vec::new(),
            scratch: Vec::new(),
        };
        world.start = world.pick_start(ground);
        world.spawn(ground);
        world
    }

    /// A key went down; none once quitting.
    pub(crate) fn press(&mut self, key: Key) {
        if self.quitting.is_none() {
            self.input.press(key);
        }
    }

    pub(crate) fn release(&mut self, key: Key) {
        self.input.release(key);
    }

    /// Leon alone clicked what it stands on (GAME-2): for `CLICK_HOLD`,
    /// what the click changes moves it up or down, never aside.
    pub(crate) fn clicked(&mut self) {
        self.clicked_at = Some(self.clock);
    }

    /// Whether Leon keeps its place across, as after its click.
    pub(super) fn keeps_across(&self) -> bool {
        self.clicked_at
            .is_some_and(|at| self.clock - at < CLICK_HOLD)
    }

    /// Ends the game, whatever it is doing: input stops at once, the
    /// square folds away over `QUIT_TIME`.
    pub(crate) fn quit(&mut self) {
        self.input.release_all();
        self.quitting.get_or_insert(self.clock);
    }

    /// Whether quitting is over: the game can go.
    pub(crate) fn finished(&self) -> bool {
        self.quitting.is_some_and(|at| self.clock - at >= QUIT_TIME)
    }

    /// Moves the game on by a frame of `seconds`.
    pub(crate) fn frame(&mut self, seconds: f32, ground: &Ground) {
        let seconds = seconds.clamp(0., MAX_FRAME);
        self.clock += seconds;
        self.events.clear();
        if self.quitting.is_some() {
            return;
        }
        let held = self.hold.min(seconds);
        self.hold -= held;
        self.lag += seconds - held;
        while self.lag >= STEP {
            self.lag -= STEP;
            self.tick(ground);
            if self.hold > 0. {
                self.lag = 0.;
                break;
            }
        }
    }

    /// Where to draw the square: between its last two steps.
    pub(crate) fn drawn_at(&self) -> (f32, f32) {
        let t = (self.lag / STEP).clamp(0., 1.);
        let (x0, y0) = self.body.prev;
        (x0 + (self.body.x - x0) * t, y0 + (self.body.y - y0) * t)
    }

    /// Whether something moves that needs every frame: the square not at
    /// rest, a key down, a hit-stop, quitting.
    pub(crate) fn moving(&self) -> bool {
        let rest = self.body.grounded() && self.body.vx == 0. && !self.body.dashing();
        !rest || self.input.any() || self.hold > 0. || self.quitting.is_some()
    }

    /// The powers running, with the seconds each has left.
    pub(crate) fn active(&self) -> impl Iterator<Item = (Power, f32)> + '_ {
        Power::ALL
            .into_iter()
            .map(|p| (p, self.left[p.index()]))
            .filter(|(_, left)| *left > 0.)
    }

    /// Two powers running, a score past 10, a timed flag: the preview's
    /// game shot.
    #[cfg(feature = "preview")]
    pub(crate) fn in_full_swing(&mut self) {
        self.left[Power::Double.index()] = 12.;
        self.left[Power::Glide.index()] = 2.6;
        self.score = 12;
        self.goal_since = self.clock;
        self.goal_time = Some((2.4, 5.));
    }

    /// The time `power` had when last picked up: its bar's whole.
    pub(crate) fn total(&self, power: Power) -> f32 {
        self.total[power.index()].max(POWER_TIME[power.index()])
    }

    pub(super) fn powers(&self) -> Powers {
        self.active()
            .fold(self.companion.unwrap_or_default(), |powers, (p, _)| {
                p.add_to(powers)
            })
    }

    fn hold_still(&mut self, seconds: f32) {
        if !self.still {
            self.hold = self.hold.max(seconds);
            self.body.hold();
        }
    }

    /// The square at its starting point, at rest, popping in.
    fn spawn(&mut self, ground: &Ground) {
        self.body = Body::new(self.start.0, self.start.1);
        self.body.settle(ground, None);
        let r = self.body.rect();
        self.events.push(Event::Spawned {
            at: (r.x + r.w / 2., r.bottom()),
        });
    }

    fn tick(&mut self, ground: &Ground) {
        let powers = self.powers();
        // Asked for without the power: nothing, not even later.
        if self.input.take_dash() && powers.dash {
            self.dash_wait = DASH_BUFFER;
        }
        if self.dash_wait > 0. && self.body.can_dash(powers) {
            self.dash_wait = 0.;
            self.body.start_dash(self.input);
            self.events.push(Event::Dashed);
            if !self.still {
                self.hold_still(DASH_FREEZE);
                return;
            }
        }
        self.dash_wait = (self.dash_wait - STEP).max(0.);
        let jump = self.input.take_jump();
        let moves = self.body.step(self.input, jump, ground, powers);
        let r = self.body.rect();
        let at = (r.x + r.w / 2., r.bottom());
        let happened = [
            moves.jumped.then_some(Event::Jumped {
                at,
                high: powers.high,
            }),
            moves.double.then_some(Event::Doubled { at }),
            moves.kicked.map(|side| Event::Kicked { at, side }),
            moves.landed.map(|impact| Event::Landed { at, impact }),
            moves.turned.then_some(Event::Turned { at }),
            moves.drop.map(|drop| match drop {
                Drop::Through => Event::Dropped { at },
                Drop::Refused => Event::Refused,
            }),
        ];
        self.events.extend(happened.into_iter().flatten());
        if r.y > ground.height + SIDE {
            // Fallen off the window's bottom: back to the start.
            if !self.stands_at_start(ground) {
                self.start = self.pick_start(ground);
            }
            self.spawn(ground);
        }
        for power in Power::ALL {
            let left = &mut self.left[power.index()];
            if *left > 0. {
                *left = (*left - STEP).max(0.);
                if *left == 0. {
                    self.events.push(Event::Ended { power });
                }
            }
        }
        if self.companion.is_none() {
            self.touch(ground);
            self.count_down(ground);
        }
    }

    /// The destination's time runs while it shows; run out, it goes
    /// elsewhere and the streak of flags falls back to where timing
    /// starts.
    fn count_down(&mut self, ground: &Ground) {
        let Some((left, total)) = self.goal_time else {
            return;
        };
        if self.clock < self.goal_since {
            return;
        }
        if left > STEP {
            self.goal_time = Some((left - STEP, total));
        } else {
            self.events.push(Event::Expired { goal: self.goal });
            self.score = self.score.min(super::timer::TIMED_FROM);
            self.move_goal(ground, true);
        }
    }

    /// The power-ups and the destination the square touches.
    fn touch(&mut self, ground: &Ground) {
        let r = self.body.rect();
        let mut picked = false;
        for p in &self.pickups {
            if p.at.overlaps(&r) {
                let i = p.power.index();
                self.left[i] = stacked(self.left[i], POWER_TIME[i]);
                self.total[i] = self.left[i];
                self.events.push(Event::Picked {
                    power: p.power,
                    at: p.at,
                });
                picked = true;
            }
        }
        if picked {
            self.pickups.retain(|p| !p.at.overlaps(&r));
            self.hold_still(PICK_STOP);
        }
        if self.clock >= self.goal_since && self.goal.overlaps(&r) {
            self.score += 1;
            self.events.push(Event::Reached { goal: self.goal });
            if self.score == super::timer::TIMED_FROM {
                self.events.push(Event::Timed);
            }
            self.reached_goal = Some((self.goal, self.clock));
            self.place(ground);
            self.goal_since = self.clock + NEXT_GOAL;
            self.hold_still(REACH_STOP);
        }
    }
}

/// A power's time once picked up with `left` still running: its whole
/// time more, at most `STACK` times it.
pub(crate) fn stacked(left: f32, time: f32) -> f32 {
    (left + time).min(STACK * time)
}

impl World {
    /// No power picked up running any more.
    pub(super) fn clear_powers(&mut self) {
        self.left = [0.; 7];
        self.total = [0.; 7];
    }
}

#[cfg(test)]
impl World {
    /// Gives the square `power` for `seconds`.
    pub(crate) fn grant(&mut self, power: Power, seconds: f32) {
        let i = power.index();
        self.left[i] = seconds;
        self.total[i] = seconds;
    }
}
