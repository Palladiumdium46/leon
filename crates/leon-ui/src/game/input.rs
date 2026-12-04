//! The game's keys held down (GAME-1): pressed and released, so holding a
//! key runs; a jump and a dash count once per press, however long the key
//! stays down or repeats.

/// A key of the game, whichever key the user set for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    Left,
    Right,
    Jump,
    /// The second key that jumps; also "up" for a dash.
    JumpAlt,
    Down,
    Dash,
}

impl Key {
    pub(crate) const ALL: [Self; 6] = [
        Self::Left,
        Self::Right,
        Self::Jump,
        Self::JumpAlt,
        Self::Down,
        Self::Dash,
    ];

    fn bit(self) -> u8 {
        match self {
            Self::Left => 1,
            Self::Right => 2,
            Self::Jump => 4,
            Self::JumpAlt => 8,
            Self::Down => 16,
            Self::Dash => 32,
        }
    }
}

/// The keys down, and the presses not yet used by a step.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Input {
    held: u8,
    jumped: bool,
    dashed: bool,
}

impl Input {
    /// `key` went down; a repeat of a key already down changes nothing.
    pub(crate) fn press(&mut self, key: Key) {
        if self.held(key) {
            return;
        }
        match key {
            Key::Jump | Key::JumpAlt => self.jumped |= !self.jumping(),
            Key::Dash => self.dashed = true,
            Key::Left | Key::Right | Key::Down => {}
        }
        self.held |= key.bit();
    }

    pub(crate) fn release(&mut self, key: Key) {
        self.held &= !key.bit();
    }

    /// Every key up: the window lost the keyboard, or the game ends.
    pub(crate) fn release_all(&mut self) {
        *self = Self::default();
    }

    fn held(self, key: Key) -> bool {
        self.held & key.bit() != 0
    }

    /// Whether any key is down.
    pub(crate) fn any(self) -> bool {
        self.held != 0
    }

    /// -1 left, 1 right, 0 both or neither.
    pub(crate) fn direction(self) -> f32 {
        let on = |key| if self.held(key) { 1. } else { 0. };
        on(Key::Right) - on(Key::Left)
    }

    /// -1 up (the second jump key), 1 down, 0 both or neither: a dash's
    /// way up or down.
    pub(crate) fn vertical(self) -> f32 {
        let on = |key| if self.held(key) { 1. } else { 0. };
        on(Key::Down) - on(Key::JumpAlt)
    }

    pub(crate) fn jumping(self) -> bool {
        self.held(Key::Jump) || self.held(Key::JumpAlt)
    }

    pub(crate) fn down(self) -> bool {
        self.held(Key::Down)
    }

    /// Whether a jump was pressed since the last call.
    pub(crate) fn take_jump(&mut self) -> bool {
        std::mem::take(&mut self.jumped)
    }

    /// Whether a dash was pressed since the last call.
    pub(crate) fn take_dash(&mut self) -> bool {
        std::mem::take(&mut self.dashed)
    }
}

#[cfg(test)]
mod tests {
    use super::{Input, Key};

    #[test]
    fn a_jump_and_a_dash_count_once_per_press() {
        let mut input = Input::default();
        input.press(Key::Jump);
        input.press(Key::Jump);
        assert!(input.take_jump());
        assert!(!input.take_jump(), "a repeat is not a new jump");
        // The other jump key while the first is down: still one jump.
        input.press(Key::JumpAlt);
        assert!(!input.take_jump());
        input.release(Key::Jump);
        assert!(input.jumping(), "the other key still holds it");
        input.release(Key::JumpAlt);
        input.press(Key::JumpAlt);
        assert!(input.take_jump());
        input.press(Key::Dash);
        input.press(Key::Dash);
        assert!(input.take_dash());
        assert!(!input.take_dash());
    }

    #[test]
    fn held_keys_steer() {
        let cases: [(&[Key], f32, f32); 6] = [
            (&[], 0., 0.),
            (&[Key::Left], -1., 0.),
            (&[Key::Right], 1., 0.),
            (&[Key::Left, Key::Right], 0., 0.),
            (&[Key::JumpAlt, Key::Right], 1., -1.),
            (&[Key::Down], 0., 1.),
        ];
        for (keys, across, up_down) in cases {
            let mut input = Input::default();
            for key in keys {
                input.press(*key);
            }
            assert!(
                (input.direction() - across).abs() < f32::EPSILON,
                "{keys:?}"
            );
            assert!(
                (input.vertical() - up_down).abs() < f32::EPSILON,
                "{keys:?}"
            );
        }
    }

    #[test]
    fn letting_go_of_everything() {
        let mut input = Input::default();
        input.press(Key::Right);
        input.press(Key::Dash);
        input.release_all();
        assert!(!input.any());
        assert!(!input.take_dash());
    }
}
