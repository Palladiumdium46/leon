//! The game's card (GAME-1): a small window floating over Leon while a
//! game runs, dragged by its title bar anywhere in the window, folded to
//! its title bar, closed to quit. Where it was dropped is kept for the next
//! game, in memory only; it stays inside the window. Its looks are
//! `card_view`'s; here, where it goes.

/// Its width, before the zoom.
pub(crate) const WIDTH: f32 = 230.;
/// Its height unfolded with no power running, before the zoom: where it
/// is before it was first measured.
pub(crate) const HEIGHT: f32 = 92.;
/// Its gap to the window's right edge where it starts.
const RIGHT: f32 = 16.;

/// Where the card is and what it does.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct Card {
    /// Its top-left corner where it was dropped; `None` where it starts.
    pub at: Option<(f32, f32)>,
    /// Folded to its title bar.
    pub folded: bool,
    /// Held by its title bar: the pointer's offset from its corner.
    grab: Option<(f32, f32)>,
}

/// The card's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Button {
    /// Folds it to its title bar, or opens it again.
    Fold,
    /// Quits the game, as its quit key does.
    Close,
}

impl Card {
    /// A card where the last one was dropped, if any.
    pub(crate) fn new(at: Option<(f32, f32)>) -> Self {
        Self {
            at,
            ..Self::default()
        }
    }

    /// Its corner in a window of `room`, the card `size` big: where it was
    /// dropped, else at the top right, `top` down; inside the window.
    pub(crate) fn corner(&self, room: (f32, f32), size: (f32, f32), top: f32) -> (f32, f32) {
        let at = self.at.unwrap_or((room.0 - RIGHT - size.0, top));
        inside(at, room, size)
    }

    /// Taken by its title bar at `pointer`, its corner at `corner`.
    pub(crate) fn grab(&mut self, pointer: (f32, f32), corner: (f32, f32)) {
        self.grab = Some((pointer.0 - corner.0, pointer.1 - corner.1));
    }

    pub(crate) fn dragging(&self) -> bool {
        self.grab.is_some()
    }

    /// The pointer moved to `pointer` while it is held: it follows,
    /// inside the window. Whether it moved.
    pub(crate) fn drag(&mut self, pointer: (f32, f32), room: (f32, f32), size: (f32, f32)) -> bool {
        let Some((dx, dy)) = self.grab else {
            return false;
        };
        let at = inside((pointer.0 - dx, pointer.1 - dy), room, size);
        let moved = self.at != Some(at);
        self.at = Some(at);
        moved
    }

    /// Let go: where it is now is kept. Whether it was held.
    pub(crate) fn drop(&mut self) -> bool {
        self.grab.take().is_some()
    }

    /// One of its buttons was clicked; whether the game quits.
    pub(crate) fn press(&mut self, button: Button) -> bool {
        match button {
            Button::Fold => {
                self.folded = !self.folded;
                false
            }
            Button::Close => true,
        }
    }
}

/// `at` moved so a card `size` big lies inside a window of `room`, its
/// top-left corner first when the window is too small.
fn inside(at: (f32, f32), room: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    (
        at.0.min(room.0 - size.0).max(0.),
        at.1.min(room.1 - size.1).max(0.),
    )
}

#[cfg(test)]
mod tests {
    use super::{Button, Card, inside};

    const ROOM: (f32, f32) = (1200., 800.);
    const SIZE: (f32, f32) = (230., 92.);

    #[test]
    fn it_starts_at_the_top_right_and_stays_inside_the_window() {
        let card = Card::default();
        assert_eq!(card.corner(ROOM, SIZE, 60.), (954., 60.));
        // (corner asked, window, where it goes)
        let cases = [
            ((100., 100.), ROOM, (100., 100.)),
            ((-40., 30.), ROOM, (0., 30.)),
            ((1100., 790.), ROOM, (970., 708.)),
            // The window shrank under it.
            ((900., 600.), (1000., 500.), (770., 408.)),
            // Smaller than the card: its corner stays in.
            ((50., 50.), (200., 80.), (0., 0.)),
        ];
        for (at, room, expected) in cases {
            assert_eq!(inside(at, room, SIZE), expected, "{at:?} in {room:?}");
            assert_eq!(Card::new(Some(at)).corner(room, SIZE, 60.), expected);
        }
    }

    #[test]
    fn its_title_bar_drags_it_and_where_it_is_dropped_is_kept() {
        let mut card = Card::default();
        let corner = card.corner(ROOM, SIZE, 60.);
        assert!(!card.drag((10., 10.), ROOM, SIZE), "not held: stays");
        // Taken 20 right of its corner, 8 down.
        card.grab((corner.0 + 20., corner.1 + 8.), corner);
        assert!(card.dragging());
        assert!(card.drag((420., 308.), ROOM, SIZE));
        assert_eq!(card.at, Some((400., 300.)));
        // Dragged out of the window: kept inside.
        card.drag((5000., -50.), ROOM, SIZE);
        assert_eq!(card.at, Some((970., 0.)));
        card.drag((420., 308.), ROOM, SIZE);
        assert!(card.drop());
        assert!(!card.dragging() && !card.drop());
        // The next game's card starts where this one was dropped.
        let next = Card::new(card.at);
        assert_eq!(next.corner(ROOM, SIZE, 60.), (400., 300.));
    }

    #[test]
    fn its_buttons_fold_it_and_quit() {
        let mut card = Card::default();
        assert!(!card.press(Button::Fold));
        assert!(card.folded, "folded to its title bar");
        assert!(!card.press(Button::Fold));
        assert!(!card.folded, "open again");
        assert!(card.press(Button::Close), "closing quits the game");
    }
}
