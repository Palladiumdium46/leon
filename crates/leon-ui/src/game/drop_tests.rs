//! Down and Jump through a line of text (GAME-1): the drop goes through in
//! one go while the line is drawn again frame after frame, a line growing
//! over the square below it never pushes it back up through, and a drop
//! with no room is refused once while the keys stay held.

use super::ground::Ground;
use super::input::Key;
use super::rect::Rect;
use super::test_support::{ground, standing};
use super::tuning::{SIDE, STEP};
use super::world::{Event, World};

const LINE: Rect = Rect::new(100., 300., 300., 12.);

fn world_on(g: &Ground, y: f32) -> World {
    let mut w = World::new(g, 1, true);
    w.pickups.clear();
    w.goal = Rect::square(5., 5., 12.);
    w.body = standing(200., y, g);
    w
}

#[test]
fn a_drop_goes_through_while_the_line_is_drawn_again() {
    let g = ground(&[LINE]);
    let mut w = world_on(&g, LINE.y - SIDE);
    w.press(Key::Down);
    w.press(Key::Jump);
    let mut lowest = w.body.y;
    for frame in 0..60 {
        // The line drawn again each frame, as streamed text is.
        let again = ground(&[LINE]);
        w.ground_changed(&g, &again);
        w.frame(1. / 60., &again);
        assert!(
            w.body.y >= lowest - 0.01,
            "pushed back up at frame {frame}: {} after {lowest}",
            w.body.y
        );
        lowest = w.body.y;
    }
    assert!(w.body.y > LINE.bottom(), "through: {}", w.body.y);
}

#[test]
fn a_line_growing_over_the_square_under_it_does_not_push_it_up_through() {
    // Standing on a divider right under the line, its top against the
    // line's bottom; the line's text changes, a little taller and wider.
    let divider = Rect::new(0., LINE.bottom() + SIDE, 800., 2.);
    let g = ground(&[LINE, divider]);
    let mut w = world_on(&g, LINE.bottom());
    let grown = ground(&[Rect::new(100., 300., 340., 15.), divider]);
    w.ground_changed(&g, &grown);
    assert!(w.body.y >= LINE.y + 6., "kept under the line: {}", w.body.y);
}

#[test]
fn a_drop_with_no_room_is_refused_once_while_the_keys_stay_held() {
    // A line right on the floor: no room under it.
    let g = ground(&[Rect::new(100., 390., 300., 10.)]);
    let mut w = world_on(&g, 390. - SIDE);
    w.press(Key::Down);
    w.press(Key::Jump);
    let mut refused = 0;
    for _ in 0..120 {
        w.frame(STEP * 2., &g);
        refused += w
            .events
            .iter()
            .filter(|e| matches!(e, Event::Refused))
            .count();
    }
    assert_eq!(refused, 1, "one squash, not a flicker");
}
