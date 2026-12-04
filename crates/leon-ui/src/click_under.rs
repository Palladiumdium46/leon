//! Leon alone's click (GAME-2): its click key clicks what it stands on,
//! as the mouse would, then puts the mouse back where it was, so nothing
//! stays hovered under Leon; for a moment the game keeps Leon where it
//! stands across what the click changes (`World::clicked`).

use gpui::{
    App, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    PlatformInput, Point, Window, point, px,
};

use crate::game::Game;

/// How far under Leon's feet its click lands: inside what it stands on.
const UNDER_FEET: f32 = 2.;

/// Clicks what Leon alone stands on (GAME-2); nothing while it is in the
/// air. After this key's handling, so the views it reaches are free to
/// update.
pub(crate) fn click_under_leon(game: &Entity<Game>, window: &mut Window, cx: &mut App) {
    let Some((x, y)) = game.read(cx).feet() else {
        return;
    };
    game.update(cx, |game, _| game.clicked());
    let position = point(px(x), px(y + UNDER_FEET));
    window.defer(cx, move |window, cx| click_at(position, window, cx));
}

/// A left click at `position` in `window`, as the mouse makes one: down,
/// then up; then the mouse back where it was.
fn click_at(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let back = window.mouse_position();
    let button = MouseButton::Left;
    let modifiers = Modifiers::default();
    let down = MouseDownEvent {
        button,
        position,
        modifiers,
        click_count: 1,
        first_mouse: false,
    };
    let up = MouseUpEvent {
        button,
        position,
        modifiers,
        click_count: 1,
    };
    let moved = MouseMoveEvent {
        position: back,
        pressed_button: None,
        modifiers,
    };
    window.dispatch_event(PlatformInput::MouseDown(down), cx);
    window.dispatch_event(PlatformInput::MouseUp(up), cx);
    window.dispatch_event(PlatformInput::MouseMove(moved), cx);
}

#[cfg(all(test, feature = "preview"))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{Context, IntoElement, Render, TestAppContext, Window, div, point, prelude::*, px};

    /// A button that counts its clicks and whether it is hovered.
    struct Button(Rc<Cell<u32>>);

    impl Render for Button {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = Rc::clone(&self.0);
            div().size_full().child(
                div()
                    .id("button")
                    .absolute()
                    .left(px(20.))
                    .top(px(20.))
                    .size(px(40.))
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
            )
        }
    }

    /// Leon's click reaches what is there as the mouse's would, and the
    /// mouse is back where it was after it.
    #[gpui::test]
    fn a_click_under_leon_clicks_what_is_there(cx: &mut TestAppContext) {
        let clicks = Rc::new(Cell::new(0));
        let shared = Rc::clone(&clicks);
        let (_, cx) = cx.add_window_view(|_, _| Button(shared));
        cx.update(|window, cx| super::click_at(point(px(100.), px(100.)), window, cx));
        assert_eq!(clicks.get(), 0, "beside the button");
        let mouse = cx.update(|window, _| window.mouse_position());
        cx.update(|window, cx| super::click_at(point(px(30.), px(30.)), window, cx));
        assert_eq!(clicks.get(), 1, "on it");
        let back = cx.update(|window, _| window.mouse_position());
        assert_eq!(back, mouse, "the mouse back where it was");
    }
}
