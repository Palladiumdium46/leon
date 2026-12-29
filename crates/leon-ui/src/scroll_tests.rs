//! Scrolling a transcript with the wheel, as the user does, over answers the
//! text library parses off the UI thread (over 4 KB).

use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, point, px};

use crate::selection_tests::{Setup, draw};

/// How far one wheel step scrolls.
const STEP: f32 = 40.;

#[gpui::test]
fn a_scroll_up_into_a_long_answer_moves_by_the_scroll(cx: &mut TestAppContext) {
    let long = "Some words in a long answer, enough of them.\n\n".repeat(90);
    assert!(long.len() > 4 * 1024, "parsed off the UI thread");
    let last = "A line.\n\n".repeat(40);
    let (view, cx) = Setup {
        answers: &[&long, "Can you write the command?", &last],
        guard: false,
        following: true,
        todos: &[],
    }
    .open(cx);
    cx.run_until_parked();
    // The short message between the two answers, where the wheel brings it.
    let mut was: Option<f32> = None;
    while was.is_none_or(|y| y + STEP < 600.) {
        view.update(cx, |v, cx| {
            v.areas.iter().for_each(|area| area.set(None));
            cx.notify();
        });
        cx.simulate_event(ScrollEvent {
            position: point(px(500.), px(300.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(STEP))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: gpui::ScrollSource::default(),
        });
        draw(cx);
        // The library's parse lands.
        cx.run_until_parked();
        let now = view.read_with(cx, |v, _| v.areas[1].get().map(|b| f32::from(b.origin.y)));
        if let Some(y) = was {
            assert_eq!(now, Some(y + STEP), "the message moved by the scroll");
        }
        was = now;
    }
}

/// A hand on a trackpad: several scrolls come before the text library has
/// parsed the answer scrolled into, which must not bring the end back.
#[gpui::test]
fn scrolling_up_faster_than_a_long_answer_is_parsed_goes_on_up(cx: &mut TestAppContext) {
    let long = "Some words in a long answer, enough of them.\n\n".repeat(90);
    let last = "A line.\n\n".repeat(40);
    let (view, cx) = Setup {
        answers: &["The first message.", &long, "A question?", &last],
        guard: false,
        following: true,
        todos: &[],
    }
    .open(cx);
    cx.run_until_parked();
    let top = |cx: &mut gpui::VisualTestContext| {
        let top = view.read_with(cx, |v, _| v.state.logical_scroll_top());
        (top.item_ix, f32::from(top.offset_in_item))
    };
    let mut was = top(cx);
    for step in 0..400 {
        // Not `simulate_event`, which waits for the parse to land.
        cx.update(|window, cx| {
            let scroll = ScrollEvent {
                position: point(px(500.), px(300.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(STEP))),
                ..ScrollEvent::default()
            };
            window.dispatch_event(gpui::PlatformInput::Scroll(scroll), cx);
            window.draw(cx).clear(cx);
        });
        // The parse lands every fifth frame.
        if step % 5 == 0 {
            cx.run_until_parked();
        }
        let now = top(cx);
        assert!(now <= was, "scrolled up from {was:?}, now at {now:?}");
        was = now;
        if now == (0, 0.) {
            return;
        }
    }
    panic!("never reached the top: stopped at {was:?}");
}
