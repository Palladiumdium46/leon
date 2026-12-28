//! The game's square and how it moves (GAME-1): running, jumping with a
//! little grace (coyote time, a buffered jump, a variable height, a hang
//! at the top), and what the powers add: a higher jump, a double jump, a
//! glide, the dash, the wall slide and jump. How a move meets the ground
//! is `collide`'s. One step is `STEP`; the numbers are in `tuning`. The
//! small and jet pack powers, and the fall, are `powered`'s; the wrap,
//! `wrap`'s.

mod powered;
mod wrap;

use super::collide::{self, Through, Upright};
use super::ground::Ground;
use super::input::Input;
use super::lift::{self, Lift};
pub(crate) use super::power::{Drop, Moves, Powers};
use super::rect::Rect;
use super::tuning::{
    AIR_CONTROL, BUFFER, COYOTE, DASH_END, DASH_SPEED, DASH_TIME, DOUBLE_SPEED, GLIDE_RUN,
    HIGH_SPEED, JET_ROOM, JUMP_BOOST, JUMP_SPEED, MAX_FALL, RUN, RUN_ACCEL, RUN_REDUCE, SIDE, STEP,
    WALL_FORCE, WALL_KICK, WALL_REACH, approach, rise,
};

/// A drop through the ground starts at this speed down.
const DROP_SPEED: f32 = 60.;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Dash {
    /// Its way, of length 1.
    way: (f32, f32),
    left: f32,
}

/// The square: its top-left corner and speed.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one moment: on the ground, a dash ready, skidding…"
)]
pub(crate) struct Body {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// Where it was before the last step: frames draw it in between.
    pub prev: (f32, f32),
    /// -1 or 1: the way it last ran.
    pub facing: f32,
    /// Its side: `SIDE`, smaller with the small power.
    side: f32,
    /// Flying on the jet pack: the jump held in the air with the power.
    jetting: bool,
    grounded: bool,
    support: Option<Rect>,
    coyote: f32,
    buffer: f32,
    /// Down was held at the last step: a press while standing drops.
    down_held: bool,
    /// Down held since a drop: it goes on through every line it can.
    chain: bool,
    /// The last jump's rise, its height from how long it is held.
    lift: Lift,
    air_jumps: u8,
    dash: Option<Dash>,
    dash_ready: bool,
    skidding: bool,
    gliding: bool,
    /// Going through a line or a box, up or down: its top's y once past it.
    through: Option<Through>,
    /// How long it has slid down a wall.
    sliding: Option<f32>,
    /// After a wall jump: the way the keys are held for it, and how long.
    forced: Option<(f32, f32)>,
}

impl Body {
    pub(crate) fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            vx: 0.,
            vy: 0.,
            prev: (x, y),
            facing: 1.,
            side: SIDE,
            jetting: false,
            grounded: false,
            support: None,
            coyote: 0.,
            buffer: 0.,
            down_held: false,
            chain: false,
            lift: Lift::default(),
            air_jumps: 0,
            dash: None,
            dash_ready: true,
            skidding: false,
            gliding: false,
            through: None,
            sliding: None,
            forced: None,
        }
    }

    pub(crate) fn rect(&self) -> Rect {
        Rect::square(self.x, self.y, self.side)
    }

    /// Its side now: smaller while the small power lasts.
    pub(crate) fn side(&self) -> f32 {
        self.side
    }

    /// Whether it flies on the jet pack.
    pub(crate) fn jetting(&self) -> bool {
        self.jetting
    }

    pub(crate) fn grounded(&self) -> bool {
        self.grounded
    }

    /// What it stands on, as the ground was at the last step.
    pub(crate) fn support(&self) -> Option<Rect> {
        self.support
    }

    pub(crate) fn dashing(&self) -> bool {
        self.dash.is_some()
    }

    pub(crate) fn gliding(&self) -> bool {
        self.gliding
    }

    /// Whether it slides down a wall.
    pub(crate) fn sliding(&self) -> bool {
        self.sliding.is_some()
    }

    /// Whether a dash may start: with the power, once per time in the air.
    pub(crate) fn can_dash(&self, powers: Powers) -> bool {
        powers.dash && self.dash_ready && self.dash.is_none()
    }

    /// Starts a dash the way the keys point (8 ways), else the way it
    /// faces.
    pub(crate) fn start_dash(&mut self, input: Input) {
        let (mut dx, dy) = (input.direction(), input.vertical());
        if dx == 0. && dy == 0. {
            dx = self.facing;
        }
        let length = dx.hypot(dy);
        let way = (dx / length, dy / length);
        self.dash = Some(Dash {
            way,
            left: DASH_TIME,
        });
        self.dash_ready = false;
        (self.vx, self.vy) = (way.0 * DASH_SPEED, way.1 * DASH_SPEED);
        self.lift.stop();
    }

    /// Whether it is going through something, up or down: it overlaps it
    /// meanwhile, and nothing pushes it out.
    pub(crate) fn through_pending(&self) -> bool {
        self.through.is_some()
    }

    /// Stops a dash running, at its end speed: the dash power is gone.
    pub(crate) fn end_dash(&mut self) {
        if let Some(dash) = self.dash.take() {
            self.vx = dash.way.0 * DASH_END;
            self.vy = dash.way.1 * DASH_END;
        }
    }

    /// Moves it and where it was by `dx`, `dy`: carried by the ground.
    pub(crate) fn shift(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
        self.prev = (self.prev.0 + dx, self.prev.1 + dy);
    }

    /// Stops drawing it between two places: it holds still a while.
    pub(crate) fn hold(&mut self) {
        self.prev = (self.x, self.y);
    }

    /// One step; `jump` is a jump pressed since the last.
    pub(crate) fn step(
        &mut self,
        input: Input,
        jump: bool,
        ground: &Ground,
        powers: Powers,
    ) -> Moves {
        let mut moves = Moves::default();
        self.prev = (self.x, self.y);
        self.resize(powers, ground);
        // Just kicked off a wall: no control a moment, the kick's speed
        // kept, facing away.
        let kicked = match &mut self.forced {
            Some((left, way)) if *left > 0. => {
                *left -= STEP;
                Some(*way)
            }
            _ => None,
        };
        let dir = kicked.map_or_else(|| input.direction(), |_| 0.);
        if let Some(way) = kicked {
            self.facing = way;
        }
        if dir != 0. {
            self.facing = dir;
        }
        self.buffer = if jump {
            BUFFER
        } else {
            (self.buffer - STEP).max(0.)
        };
        if !self.grounded {
            self.coyote = (self.coyote - STEP).max(0.);
        }
        if let Some(dash) = &mut self.dash {
            dash.left -= STEP;
            let speed = if dash.left <= 0. {
                DASH_END
            } else {
                DASH_SPEED
            };
            (self.vx, self.vy) = (dash.way.0 * speed, dash.way.1 * speed);
            if dash.left <= 0. {
                self.dash = None;
            }
        } else if kicked.is_none() {
            self.run(dir, powers, input, &mut moves);
        }
        let wall = (powers.wall && !self.grounded)
            .then(|| collide::wall(ground, self.rect(), WALL_REACH))
            .flatten();
        // Down pressed now, not held from the air onto what it lands on.
        let fresh_down = input.down() && !self.down_held;
        self.down_held = input.down();
        self.chain &= input.down();
        self.jump(dir, (input, fresh_down), (powers, wall, ground), &mut moves);
        let slide = wall.filter(|side| side * dir > 0. && self.vy > 0. && self.dash.is_none());
        self.sliding = slide.map(|_| self.sliding.unwrap_or(0.) + STEP);
        if self.dash.is_none() {
            self.fall(input, powers);
        } else {
            self.jetting = false;
        }
        if powers.wrap {
            self.wrap(ground);
        }
        let speed = self.vy;
        self.travel(input, ground, powers.high);
        let was = self.grounded;
        self.support = ground
            .support(&self.rect())
            .filter(|_| self.through.is_none());
        self.grounded = self.support.is_some() && self.vy >= 0.;
        if self.grounded {
            if !was {
                moves.landed = Some((speed / MAX_FALL).clamp(0., 1.));
            }
            self.coyote = COYOTE;
            self.air_jumps = 0;
            self.dash_ready |= self.dash.is_none();
            (self.sliding, self.forced) = (None, None);
        }
        moves
    }

    fn run(&mut self, dir: f32, powers: Powers, input: Input, moves: &mut Moves) {
        self.gliding = powers.glide && input.jumping() && self.vy > 0. && !self.grounded;
        let top = if self.gliding { RUN * GLIDE_RUN } else { RUN };
        let control = if self.grounded { 1. } else { AIR_CONTROL };
        let rate = if self.vx.abs() > top && self.vx * dir > 0. {
            RUN_REDUCE
        } else {
            RUN_ACCEL
        };
        self.vx = approach(self.vx, top * dir, rate * control * STEP);
        let against = dir != 0. && self.vx * dir < 0.;
        if self.grounded && against && self.vx.abs() > 120. && !self.skidding {
            moves.turned = true;
        }
        self.skidding = against;
    }

    fn jump(
        &mut self,
        dir: f32,
        (input, down_drop): (Input, bool),
        (powers, wall, ground): (Powers, Option<f32>, &Ground),
        moves: &mut Moves,
    ) {
        let speed = if powers.high { HIGH_SPEED } else { JUMP_SPEED };
        // Down pressed standing, or held with a jump: dropped through what
        // it stands on, when there is room under it; with a jump and no
        // room, a little bump; Down alone and no room, nothing. Held on, it
        // goes on through every line it can (`travel`).
        let with_jump = self.buffer > 0. && input.down();
        if self.grounded && (down_drop || with_jump) {
            let room = lift::height(speed);
            let under = self
                .support
                .and_then(|s| collide::drop_through(ground, self.rect(), s, room));
            if let Some(top) = under {
                self.buffer = 0.;
                self.through = Some(Through::Down(top));
                (self.vy, self.grounded, self.coyote) = (DROP_SPEED, false, 0.);
                moves.drop = Some(Drop::Through);
                self.chain = input.down();
                return self.variable_height(input);
            }
            if with_jump {
                self.buffer = 0.;
                moves.drop = Some(Drop::Refused);
                return self.variable_height(input);
            }
        }
        if self.buffer > 0. {
            if self.grounded || self.coyote > 0. {
                self.vy = -speed;
                self.vx += JUMP_BOOST * dir;
                // A jump out of a dash keeps its speed, as its end would.
                if self.dash.take().is_some() {
                    self.vx = self.vx.clamp(-DASH_END, DASH_END);
                }
                (self.grounded, self.coyote) = (false, 0.);
                moves.jumped = true;
            } else if let Some(side) = wall.filter(|_| self.dash.is_none()) {
                // Kicked off the wall, the keys held away from it a moment.
                (self.vx, self.vy) = (-side * WALL_KICK, -speed);
                self.forced = Some((WALL_FORCE, -side));
                self.facing = -side;
                self.sliding = None;
                moves.kicked = Some(side);
            } else if powers.double && self.air_jumps == 0 && self.dash.is_none() {
                self.vy = -DOUBLE_SPEED;
                self.air_jumps = 1;
                moves.double = true;
            } else {
                return self.variable_height(input);
            }
            self.buffer = 0.;
            self.lift.start();
        }
        self.variable_height(input);
    }

    fn variable_height(&mut self, input: Input) {
        self.vy = self.lift.let_go(self.vy, input.jumping());
    }

    /// How much higher it can still rise.
    fn room(&self, input: Input) -> f32 {
        if let Some(dash) = self.dash {
            return dash.left.max(0.) * DASH_SPEED * -dash.way.1.min(0.)
                + rise(DASH_END, 1., false);
        }
        let room = self.lift.room(self.vy, input.jumping());
        // On the jet pack, a line over its head is gone through.
        if self.jetting {
            room.max(JET_ROOM)
        } else {
            room
        }
    }

    /// Moves it by its speed for a step, against the ground.
    /// With the higher jump (`high`) or dashing, up through a paragraph's
    /// lines together.
    fn travel(&mut self, input: Input, ground: &Ground, high: bool) {
        let (moved, blocked) = collide::across(ground, self.rect(), self.vx * STEP);
        (self.x, self.y) = (moved.x, moved.y);
        if blocked {
            self.vx = 0.;
        }
        let dy = self.vy * STEP;
        if let Some(through) = self.through {
            let (y, past) = collide::pass(through, self.y + dy, self.vy);
            self.y = y;
            if past {
                self.through = None;
                self.settle(ground, None);
            }
            return;
        }
        let stack = high || self.dash.is_some();
        let (moved, met) = collide::upright(ground, self.rect(), dy, (self.room(input), stack));
        (self.x, self.y) = (moved.x, moved.y);
        match met {
            Upright::Moved => {}
            // Down held on since a drop: on through what it meets, at the
            // same speed, when there is room under it; else it lands.
            Upright::Landed => {
                let under = self
                    .chain
                    .then(|| ground.support(&self.rect()))
                    .flatten()
                    .and_then(|s| {
                        collide::drop_through(ground, self.rect(), s, lift::height(JUMP_SPEED))
                    });
                match under {
                    Some(top) => self.through = Some(Through::Down(top)),
                    None => self.vy = 0.,
                }
            }
            Upright::Through(top) => self.through = Some(Through::Up(top)),
            // A head bump ends the jump.
            Upright::Bumped => {
                self.vy = 0.;
                self.lift.stop();
            }
        }
    }

    /// Out of what came over it (`collide::push_out`, `before` the ground
    /// of the frame before when it changed); whether it was overlapping.
    pub(crate) fn settle(&mut self, ground: &Ground, before: Option<&Ground>) -> bool {
        let Some((dx, dy)) = collide::push_out(ground, before, self.rect(), |_| true) else {
            return false;
        };
        self.pushed_by(dx, dy);
        true
    }

    /// Moved by `dx`, `dy` out of something: pushed up, it falls no more.
    pub(crate) fn pushed_by(&mut self, dx: f32, dy: f32) {
        self.shift(dx, dy);
        if dy < 0. {
            self.vy = self.vy.min(0.);
        }
    }
}

#[cfg(test)]
impl Body {
    /// Puts it where `x`, `y` is, at rest on what is under it.
    pub(crate) fn place(&mut self, ground: &Ground) {
        self.support = ground.support(&self.rect());
        self.grounded = self.support.is_some();
        if self.grounded {
            self.coyote = COYOTE;
        }
    }
}
