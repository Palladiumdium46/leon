//! Leon out on its own (GAME-2): the game's square, physics, animation and
//! ground, minus the game: no flag, no power-up, no score, no timer; the
//! powers chosen in Settings always on. The world is the game's, with
//! `World::companion` set; this file turns one into the other, Leon kept
//! where it is.

use super::body::Powers;
use super::ground::Ground;
use super::rect::Rect;
use leon_domain::CompanionPower;

use super::world::{ITEM, Power, World};

/// Where the flag waits while there is none: off the window, never
/// touched, drawn or placed around.
const NOWHERE: f32 = -1000.;

impl World {
    /// Leon alone on `ground`, at a random start, with `powers` always on.
    pub(crate) fn alone(ground: &Ground, seed: u64, still: bool, powers: Powers) -> Self {
        let mut world = Self::bare(ground, seed, still);
        world.leave_game(powers);
        world
    }

    /// Leon alone's powers chosen again: taken at once; a dash running
    /// without the dash any more ends where it is.
    pub(crate) fn set_alone_powers(&mut self, powers: Powers) {
        if self.in_game() {
            return;
        }
        self.companion = Some(powers);
        if !powers.dash {
            self.body.end_dash();
        }
    }

    /// Whether it is the game, not Leon alone.
    pub(crate) fn in_game(&self) -> bool {
        self.companion.is_none()
    }

    /// Leon alone becomes the game where it stands: a flag and a power-up
    /// placed, the score from nothing.
    pub(crate) fn join_game(&mut self, ground: &Ground) {
        if self.in_game() {
            return;
        }
        self.companion = None;
        self.score = 0;
        self.place(ground);
        self.goal_since = self.clock;
    }

    /// The game ends into Leon alone where it stands, with `powers` always
    /// on: flag, power-ups, powers picked up and score gone.
    pub(crate) fn leave_game(&mut self, powers: Powers) {
        self.companion = Some(powers);
        self.pickups.clear();
        self.goal = Rect::square(NOWHERE, NOWHERE, ITEM);
        self.goal_time = None;
        self.reached_goal = None;
        self.score = 0;
        self.clear_powers();
        self.quitting = None;
    }
}

/// The game's powers for Leon's chosen in Settings (GAME-2).
pub(crate) fn powers_of(chosen: &[CompanionPower]) -> Powers {
    chosen.iter().fold(Powers::default(), |powers, p| {
        let power = match p {
            CompanionPower::HigherJump => Power::High,
            CompanionPower::DoubleJump => Power::Double,
            CompanionPower::Glide => Power::Glide,
            CompanionPower::Dash => Power::Dash,
            CompanionPower::WallJump => Power::Wall,
            CompanionPower::Small => Power::Small,
            CompanionPower::JetPack => Power::Jet,
        };
        power.add_to(powers)
    })
}
