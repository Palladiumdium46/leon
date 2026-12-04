//! The game's floating words (GAME-1), laid out as elements painted by
//! the game's canvas, their areas kept out of the ground: "+1", a power's
//! name, "Timed flags from now on!", floating up from where they happened.
//! The score, the timer and the powers are on the game's card
//! (`card_view`).

use gpui::{AnyElement, App, AvailableSpace, Rgba, Window, div, point, prelude::*, px, size};

use super::fx::Word;
use super::paint::power_colour;
use super::play::Play;
use super::rect::Rect;
use super::timer::{DANGER, WARN};
use crate::theme;

/// The colour of a flag's seconds left: `ok`, then `warn`, then `err`.
pub(super) fn time_colour(left: f32) -> Rgba {
    if left <= DANGER {
        theme::err()
    } else if left <= WARN {
        theme::warn()
    } else {
        theme::ok()
    }
}

/// The words to paint this frame, laid out and placed; their areas go
/// to `play.words`.
pub(super) fn words(play: &mut Play, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let mut areas = std::mem::take(&mut play.words);
    areas.clear();
    let mut texts = Vec::with_capacity(4);
    for (at, alpha, word) in play.fx.words(play.world.clock) {
        let (label, colour) = match word {
            Word::PlusOne => ("+1", theme::ok()),
            Word::Power(power) => (power.label(), power_colour(power)),
            Word::Timed => ("Timed flags from now on!", theme::warn()),
        };
        let mut text = div()
            .text_size(px(13.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .text_color(faded(colour, alpha))
            .child(label)
            .into_any_element();
        let space = size(AvailableSpace::MinContent, AvailableSpace::MinContent);
        let measured = text.layout_as_root(space, window, cx);
        let (w, h) = (f32::from(measured.width), f32::from(measured.height));
        // The middle of its bottom at `at`.
        let (left, top) = (at.0 - w / 2., at.1 - h);
        text.prepaint_at(point(px(left), px(top)), window, cx);
        areas.push(Rect::new(left, top, w, h).grown(1.));
        texts.push(text);
    }
    play.words = areas;
    texts
}

fn faded(colour: Rgba, alpha: f32) -> Rgba {
    Rgba {
        a: colour.a * alpha,
        ..colour
    }
}
