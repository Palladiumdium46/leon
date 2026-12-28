//! The power-ups (GAME-1) and what they give, and what happens in a step
//! and a frame of a game.

use leon_domain::CompanionPower;

use super::rect::Rect;

/// What the power-ups picked up give, while they last.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "one flag per power")]
pub(crate) struct Powers {
    pub high: bool,
    pub double: bool,
    pub glide: bool,
    pub dash: bool,
    pub wall: bool,
    pub small: bool,
    pub jet: bool,
    pub wrap: bool,
}

/// What a step did, for the animation.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct Moves {
    pub jumped: bool,
    pub double: bool,
    /// Kicked off a wall on this side (-1 left, 1 right).
    pub kicked: Option<f32>,
    /// Landed, with how hard: 0 to 1, a full-speed fall.
    pub landed: Option<f32>,
    /// Turned round while running fast: a skid.
    pub turned: bool,
    /// Down and Jump standing: what came of it.
    pub drop: Option<Drop>,
}

/// What Down and Jump standing did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drop {
    /// Dropped down through what it stood on.
    Through,
    /// No room under it: nothing.
    Refused,
}

/// What a power-up gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Power {
    /// Jumps twice as high.
    High,
    /// A second jump in the air.
    Double,
    /// Holding the jump while falling falls slowly.
    Glide,
    /// Its own key bursts it a short way, once per jump.
    Dash,
    /// It slides down walls and kicks off them.
    Wall,
    /// It is half its size: it fits between lines.
    Small,
    /// Holding the jump in the air flies it up.
    Jet,
    /// Out of one side of the window, in at the other.
    Wrap,
}

impl Power {
    pub(crate) const ALL: [Self; 8] = [
        Self::High,
        Self::Double,
        Self::Glide,
        Self::Dash,
        Self::Wall,
        Self::Small,
        Self::Jet,
        Self::Wrap,
    ];

    /// The same power as Settings offers it to Leon alone (GAME-2).
    pub(crate) fn companion(self) -> CompanionPower {
        match self {
            Self::High => CompanionPower::HigherJump,
            Self::Double => CompanionPower::DoubleJump,
            Self::Glide => CompanionPower::Glide,
            Self::Dash => CompanionPower::Dash,
            Self::Wall => CompanionPower::WallJump,
            Self::Small => CompanionPower::Small,
            Self::Jet => CompanionPower::JetPack,
            Self::Wrap => CompanionPower::Wrap,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        self.companion().label()
    }

    pub(crate) fn index(self) -> usize {
        match self {
            Self::High => 0,
            Self::Double => 1,
            Self::Glide => 2,
            Self::Dash => 3,
            Self::Wall => 4,
            Self::Small => 5,
            Self::Jet => 6,
            Self::Wrap => 7,
        }
    }

    /// `powers` with this one too.
    pub(crate) fn add_to(self, mut powers: Powers) -> Powers {
        match self {
            Self::High => powers.high = true,
            Self::Double => powers.double = true,
            Self::Glide => powers.glide = true,
            Self::Dash => powers.dash = true,
            Self::Wall => powers.wall = true,
            Self::Small => powers.small = true,
            Self::Jet => powers.jet = true,
            Self::Wrap => powers.wrap = true,
        }
        powers
    }
}

/// A power-up lying on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pickup {
    pub power: Power,
    pub at: Rect,
}

/// Something that happened in a frame; `at` is the square's feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Event {
    /// Jumped off the ground; `high` with the higher jump.
    Jumped {
        at: (f32, f32),
        high: bool,
    },
    Doubled {
        at: (f32, f32),
    },
    /// Kicked off a wall on this side (-1 left, 1 right).
    Kicked {
        at: (f32, f32),
        side: f32,
    },
    Landed {
        at: (f32, f32),
        impact: f32,
    },
    Turned {
        at: (f32, f32),
    },
    /// Dropped down through what it stood on.
    Dropped {
        at: (f32, f32),
    },
    /// Asked to drop down where there is no room: a little bump.
    Refused,
    /// The flag's time ran out: it goes elsewhere.
    Expired {
        goal: Rect,
    },
    /// The flag's or a power-up's ground is gone: it goes elsewhere,
    /// with a puff where it was (and where it lands, for a power-up).
    Moved {
        at: Rect,
    },
    /// The score reached the point from which flags are timed.
    Timed,
    Dashed,
    Reached {
        goal: Rect,
    },
    Picked {
        power: Power,
        at: Rect,
    },
    Ended {
        power: Power,
    },
    /// Appeared at its starting point: the game began, or it fell off.
    Spawned {
        at: (f32, f32),
    },
}
