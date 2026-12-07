//! Leon alone as the mouse (GAME-2): its click key clicks what it stands
//! on, its scroll keys scroll the view it is in, as the mouse would, each
//! press eased over a few frames (`scroll_slice`); then the mouse goes
//! back where it was, so nothing stays hovered under Leon.
//! For a moment after a click the game keeps Leon where it stands across
//! what the click changes (`World::clicked`).

use gpui::{
    App, Bounds, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, Window, point, px,
};

use crate::game::Game;

/// How far under Leon's feet its click lands: inside what it stands on.
const UNDER_FEET: f32 = 2.;
/// How far one press of a scroll key scrolls, in pixels; held, the key
/// repeats.
const SCROLL_STEP: f32 = 80.;
/// A press's scroll eases out: what is left shrinks by this time
/// constant, in seconds (95 % of it done in three).
const SCROLL_EASE: f32 = 0.05;

/// Scrolls the view Leon alone is in, up (`up`) or down (GAME-2): the
/// game drains it frame by frame (`Game::scroll`).
pub(crate) fn scroll_under_leon(game: &Entity<Game>, up: bool, cx: &mut App) {
    let step = if up { SCROLL_STEP } else { -SCROLL_STEP };
    game.update(cx, |game, cx| {
        game.scroll(step);
        cx.notify();
    });
}

/// What of `left` pixels still to scroll goes in a frame `dt` seconds
/// after the last: an ease-out, the last half pixel at once.
pub(crate) fn scroll_slice(left: f32, dt: f32) -> f32 {
    let slice = left * (1. - (-dt / SCROLL_EASE).exp());
    if (left - slice).abs() < 0.5 {
        left
    } else {
        slice
    }
}

/// Where Leon alone at `middle` scrolls: anywhere in the `main` pane (on
/// its tabs, in its message box too), that pane's view, at its middle
/// height; elsewhere, what is under Leon.
pub(crate) fn scroll_target(middle: (f32, f32), main: Option<Bounds<Pixels>>) -> Point<Pixels> {
    let at = point(px(middle.0), px(middle.1));
    match main {
        Some(main) if main.contains(&at) => point(at.x, main.center().y),
        _ => at,
    }
}

/// `pixels` of the mouse wheel at `position` in `window`, up when
/// positive.
pub(crate) fn scroll_by(position: Point<Pixels>, pixels: f32, window: &mut Window, cx: &mut App) {
    let scroll = ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(pixels))),
        ..ScrollEvent::default()
    };
    as_the_mouse(&[PlatformInput::Scroll(scroll)], window, cx);
}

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
/// then up.
fn click_at(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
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
    let events = [PlatformInput::MouseDown(down), PlatformInput::MouseUp(up)];
    as_the_mouse(&events, window, cx);
}

/// `events` sent to `window` as the mouse's, then the mouse back where it
/// was.
fn as_the_mouse(events: &[PlatformInput], window: &mut Window, cx: &mut App) {
    let back = window.mouse_position();
    for event in events {
        window.dispatch_event(event.clone(), cx);
    }
    let moved = MouseMoveEvent {
        position: back,
        pressed_button: None,
        modifiers: Modifiers::default(),
    };
    window.dispatch_event(PlatformInput::MouseMove(moved), cx);
}

#[cfg(test)]
mod easing {
    use gpui::{Bounds, point, px, size};

    use super::{SCROLL_STEP, scroll_slice, scroll_target};

    /// In the main pane, on its tabs or its message box, Leon scrolls its
    /// view; in a side pane, what is under it.
    #[test]
    fn leon_scrolls_the_main_view_from_anywhere_in_it() {
        let main = Bounds::new(point(px(300.), px(0.)), size(px(800.), px(900.)));
        let cases = [
            // On the tabs, in the message box, in the transcript.
            ((500., 40.), (500., 450.)),
            ((500., 860.), (500., 450.)),
            ((900., 300.), (900., 450.)),
            // In the left pane: under Leon.
            ((100., 40.), (100., 40.)),
        ];
        for (middle, (x, y)) in cases {
            assert_eq!(
                scroll_target(middle, Some(main)),
                point(px(x), px(y)),
                "{middle:?}"
            );
        }
        assert_eq!(scroll_target((500., 40.), None), point(px(500.), px(40.)));
    }

    /// A press scrolls its whole step, never past it, in a few frames,
    /// whatever the frame rate.
    #[test]
    fn a_press_eases_out_its_whole_step() {
        for fps in [30., 60., 120.] {
            let dt = 1. / fps;
            let mut left = SCROLL_STEP;
            let (mut done, mut frames) = (0., 0);
            while left != 0. {
                let slice = scroll_slice(left, dt);
                assert!(slice.abs() <= left.abs(), "{fps} fps: past the step");
                left -= slice;
                done += slice;
                frames += 1;
            }
            assert!((done - SCROLL_STEP).abs() < 1e-3, "{fps} fps: {done}");
            #[expect(clippy::cast_precision_loss)]
            let took = frames as f32 * dt;
            assert!(took <= 0.35, "{fps} fps: {took} s");
        }
        // The first slice is the biggest: it starts at once.
        assert!(scroll_slice(80., 1. / 60.) > scroll_slice(40., 1. / 60.));
    }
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

    /// A view that scrolls: a tall column in a 200 high box.
    struct Scroller(gpui::ScrollHandle);

    impl Render for Scroller {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                div()
                    .id("scroller")
                    .h(px(200.))
                    .w(px(200.))
                    .overflow_y_scroll()
                    .track_scroll(&self.0)
                    .child(div().h(px(2000.)).w(px(200.))),
            )
        }
    }

    /// Leon's scroll keys scroll the view under it, down then up.
    #[gpui::test]
    fn leon_s_scroll_scrolls_the_view_it_is_in(cx: &mut TestAppContext) {
        let handle = gpui::ScrollHandle::new();
        let shared = handle.clone();
        let (_, cx) = cx.add_window_view(|_, _| Scroller(shared));
        let at = point(px(100.), px(100.));
        cx.update(|window, cx| super::scroll_by(at, -80., window, cx));
        cx.run_until_parked();
        let down = handle.offset().y;
        assert!(down < px(0.), "scrolled down: {down:?}");
        cx.update(|window, cx| super::scroll_by(at, 80., window, cx));
        cx.run_until_parked();
        assert!(handle.offset().y > down, "back up: {:?}", handle.offset().y);
    }
}
