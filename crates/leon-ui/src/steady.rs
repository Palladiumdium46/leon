//! A conversation holds still under the mouse's button. Its list follows
//! the end while the agent works: new output moved the text under a
//! pointer held still, and a selection being dragged grew over it.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    DispatchPhase, FollowMode, HitboxBehavior, IntoElement, ListState, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Rems, canvas, prelude::*,
};

/// The left button, pressed in a transcript whose list was following its
/// end, and that list.
#[derive(Default)]
pub(crate) enum Hold {
    /// Up, or pressed elsewhere.
    #[default]
    Free,
    /// Pressed, not moved: maybe a click.
    Pressed(ListState),
    /// Pressed and moved: a drag, likely a selection.
    Dragged(ListState),
}

/// The window's [`Hold`], kept across frames.
pub(crate) type Grip = Rc<RefCell<Hold>>;

/// An empty element over the transcript of `state`, whose listeners stop
/// its list from following the end while the button is down in it.
/// `padding` is the list's top and bottom padding together.
pub(crate) fn watch(state: &ListState, grip: &Grip, padding: Rems) -> impl IntoElement {
    let (state, grip) = (state.clone(), Rc::clone(grip));
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let down = Rc::clone(&grip);
            let list = state.clone();
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Capture
                    && e.button == MouseButton::Left
                    && hitbox.is_hovered(window)
                    && list.is_following_tail()
                {
                    stop_following(&list, padding.to_pixels(window.rem_size()));
                    *down.borrow_mut() = Hold::Pressed(list.clone());
                }
            });
            let moved = Rc::clone(&grip);
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, _| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let pressed = match &*moved.borrow() {
                    Hold::Free => return,
                    Hold::Pressed(list) => Some(list.clone()),
                    Hold::Dragged(_) => None,
                };
                match (pressed, e.pressed_button) {
                    (Some(list), Some(MouseButton::Left)) => {
                        *moved.borrow_mut() = Hold::Dragged(list);
                    }
                    // The button came up where the window did not hear it.
                    (_, None) => release(&moved),
                    _ => {}
                }
            });
            let up = Rc::clone(&grip);
            window.on_mouse_event(move |e: &MouseUpEvent, phase, _, _| {
                if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                    release(&up);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// Pins a list following its end where its last layout drew it.
fn stop_following(state: &ListState, padding: Pixels) {
    // Following, the list shows its end, but may still hold the top it was
    // last drawn from (brought back near its end, not yet drawn anew):
    // anchored on its end, scrolling back by the height it shows, its
    // padding aside, pins it on the same top.
    state.scroll_to_end();
    state.set_follow_mode(FollowMode::Normal);
    state.scroll_by(padding - state.viewport_bounds().size.height);
}

/// The button is up: after a click the list follows its end again; after a
/// drag, at once if nothing came meanwhile, else once the user is back at
/// the end, as after a scroll up, so a selection stays in view.
fn release(grip: &Grip) {
    match grip.take() {
        Hold::Free => {}
        Hold::Pressed(list) => list.set_follow_mode(FollowMode::Tail),
        Hold::Dragged(list) => {
            let top = list.logical_scroll_top();
            list.set_follow_mode(FollowMode::Tail);
            list.scroll_to(top);
        }
    }
}
