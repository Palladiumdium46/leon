//! The game's card as it looks (GAME-1): on the `overlay` colour, a strong
//! edge, rounded, a shadow; a title bar (a grip, the accent mark, "Game",
//! fold and close buttons) that drags it; under a line, the score big
//! with the best beside it and, at the right, a timed flag's seconds in a
//! ring draining from `ok` to `warn` to `err`; under them, a chip per power
//! running, its bar draining, blinking its last 3 s. Never ground: it is
//! one solid block for the square, its area kept out of what the frame
//! shows.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Rgba, Window,
    canvas, div, prelude::*, px,
};

use super::Game;
use super::card::Button;
use super::hud::time_colour;
use super::paint::{draw_mark, power_colour, timer_ring};
use super::rect::Rect;
use super::world::Power;
use crate::icons::{Icon, icon};
use crate::theme::{self, rem};
use crate::widgets::mark;

/// A power's last seconds blink, this many times a second.
const BLINK: (f32, f32) = (3., 4.);

/// What the card shows.
pub(super) struct Shown {
    pub now: f32,
    pub score: u32,
    pub best: u32,
    /// A timed flag's seconds left, of how many.
    pub time: Option<(f32, f32)>,
    /// Each power running: seconds left, of its bar's whole.
    pub powers: Vec<(Power, f32, f32)>,
}

/// The card, its corner at `corner`, folded or not; where it is drawn
/// goes to `drawn`, read with the next frame.
pub(super) fn card(
    (corner, folded): ((f32, f32), bool),
    shown: &Shown,
    drawn: &Rc<Cell<Option<Rect>>>,
    cx: &mut Context<Game>,
) -> AnyElement {
    let measure = {
        let drawn = Rc::clone(drawn);
        canvas(
            move |bounds, _, _| drawn.set(Some(super::rect_of(bounds))),
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    };
    div()
        .id("game-card")
        .absolute()
        .left(px(corner.0))
        .top(px(corner.1))
        .w(rem(super::card::WIDTH))
        .flex()
        .flex_col()
        .bg(theme::overlay())
        .border_1()
        .border_color(theme::border_strong())
        .rounded(rem(10.))
        .shadow_lg()
        .occlude()
        .child(title_bar(cx))
        .when(!folded, |card| {
            card.child(div().h(px(1.)).mx(rem(10.)).bg(theme::border()))
                .child(scoreboard(shown))
                .when(!shown.powers.is_empty(), |card| {
                    card.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(rem(5.))
                            .px(rem(10.))
                            .pb(rem(10.))
                            .children(shown.powers.iter().map(|&(power, left, total)| {
                                power_chip(shown.now, power, (left, total))
                            })),
                    )
                })
        })
        .child(measure)
        .into_any_element()
}

/// The grip, the accent mark, "Game", the fold and close buttons; held,
/// it drags the card.
fn title_bar(cx: &mut Context<Game>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(rem(7.))
        .pl(rem(10.))
        .pr(rem(8.))
        .py(rem(6.))
        .cursor_grab()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|game, e: &MouseDownEvent, _, cx| {
                game.grab_card((f32::from(e.position.x), f32::from(e.position.y)));
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .child(
            div()
                .text_size(rem(10.))
                .text_color(theme::fg_faint())
                .child("⋮⋮"),
        )
        .child(mark(theme::accent(), 8.).rounded(rem(2.)))
        .child(
            div()
                .text_size(rem(12.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::fg())
                .child("Game"),
        )
        .child(div().flex_1())
        .child(button(Button::Fold, cx))
        .child(button(Button::Close, cx))
}

/// A title bar button: fold ("–") or close (×).
fn button(which: Button, cx: &mut Context<Game>) -> impl IntoElement {
    let id = match which {
        Button::Fold => "game-card-fold",
        Button::Close => "game-card-close",
    };
    let face = match which {
        Button::Fold => div().text_size(rem(12.)).child("–").into_any_element(),
        Button::Close => icon(Icon::Close, theme::fg_muted(), 11.).into_any_element(),
    };
    div()
        .id(id)
        .size(rem(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(rem(5.))
        .text_color(theme::fg_muted())
        .cursor_pointer()
        .hover(|s| s.bg(theme::surface_2()).text_color(theme::fg()))
        // Not a drag of the card.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |game, _, _, cx| game.press_card(which, cx)))
        .child(face)
}

/// "Score" and the score big, the best beside it, a timed flag's ring at
/// the right.
fn scoreboard(shown: &Shown) -> impl IntoElement {
    let ring = shown.time.map(|(left, total)| {
        let colour = time_colour(left);
        div()
            .size(rem(34.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(rem(11.))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(colour)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        let at = super::rect_of(bounds);
                        let radius = at.w / 2. - 2.;
                        timer_ring(at.centre(), radius, left / total, colour, window);
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(format!("{:.0}", left.ceil()))
    });
    div()
        .flex()
        .items_center()
        .gap(rem(12.))
        .px(rem(10.))
        .py(rem(8.))
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(rem(10.5))
                        .text_color(theme::fg_faint())
                        .child("SCORE"),
                )
                .child(
                    div()
                        .text_size(rem(22.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::fg())
                        .line_height(rem(26.))
                        .child(shown.score.to_string()),
                ),
        )
        .child(
            div()
                .mt(rem(12.))
                .text_size(rem(12.))
                .text_color(theme::fg_muted())
                .child(format!("best {}", shown.best.max(shown.score))),
        )
        .child(div().flex_1())
        .children(ring.map(gpui::Styled::relative))
}

/// A power running: its mark, its name and seconds left, a bar draining
/// along its bottom; blinking in its last seconds.
fn power_chip(now: f32, power: Power, (left, total): (f32, f32)) -> AnyElement {
    let colour = power_colour(power);
    let share = (left / total.max(0.01)).clamp(0., 1.);
    let dim = left <= BLINK.0 && (now * BLINK.1).fract() >= 0.5;
    let icon = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| draw_mark(power, super::rect_of(bounds), window),
    )
    .size(px(10.));
    div()
        .relative()
        .flex()
        .items_center()
        .gap(rem(5.))
        .h(rem(20.))
        .px(rem(7.))
        .rounded(rem(4.))
        .overflow_hidden()
        .bg(tint(colour, 0.18))
        .text_size(rem(11.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(colour)
        .whitespace_nowrap()
        .child(icon)
        .child(format!("{} {:.0}s", power.label(), left.ceil()))
        .child(
            div()
                .absolute()
                .left_0()
                .bottom_0()
                .h(rem(2.))
                .w(gpui::relative(share))
                .bg(tint(colour, 0.9)),
        )
        .opacity(if dim { 0.35 } else { 1. })
        .into_any_element()
}

/// `colour` at `share` of its opacity.
fn tint(colour: Rgba, share: f32) -> Rgba {
    Rgba {
        a: colour.a * share,
        ..colour
    }
}

impl Game {
    /// The card's title bar taken at `pointer`.
    fn grab_card(&mut self, pointer: (f32, f32)) {
        if let Some(at) = self.drawn.get() {
            self.card.grab(pointer, (at.x, at.y));
        }
    }

    /// The pointer moved to `pointer` while the card is held.
    fn drag_card(&mut self, pointer: (f32, f32), window: &Window, cx: &mut Context<Self>) {
        let Some(at) = self.drawn.get() else {
            return;
        };
        let room = window.viewport_size();
        let room = (f32::from(room.width), f32::from(room.height));
        if self.card.drag(pointer, room, (at.w, at.h)) {
            cx.notify();
        }
    }

    /// The card let go: where it is is kept for the next game.
    fn drop_card(&mut self, cx: &mut Context<Self>) {
        if self.card.drop() {
            self.kept.card_at.set(self.card.at);
            cx.notify();
        }
    }

    /// One of the card's buttons clicked.
    fn press_card(&mut self, button: Button, cx: &mut Context<Self>) {
        if self.card.press(button) {
            self.quit(cx);
        }
        cx.notify();
    }

    /// While the card is held, the pointer's moves anywhere in the window
    /// drag it, and letting go drops it.
    pub(super) fn drag_listener(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if !self.card.dragging() {
            return None;
        }
        let game = cx.entity().downgrade();
        Some(
            canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    let moved = game.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, _, window, cx| {
                        let pointer = (f32::from(e.position.x), f32::from(e.position.y));
                        // Let go outside the window: dropped where it is.
                        let held = e.pressed_button == Some(MouseButton::Left);
                        moved
                            .update(cx, |game, cx| {
                                if held {
                                    game.drag_card(pointer, window, cx);
                                } else {
                                    game.drop_card(cx);
                                }
                            })
                            .ok();
                    });
                    let up = game.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                        up.update(cx, Game::drop_card).ok();
                    });
                },
            )
            .absolute()
            .size_full(),
        )
    }

    /// The card where it goes this frame, showing the game as it is.
    pub(super) fn card_view(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let room = window.viewport_size();
        let room = (f32::from(room.width), f32::from(room.height));
        let zoom = f32::from(window.rem_size()) / 16.;
        let size = self.drawn.get().map_or(
            (super::card::WIDTH * zoom, super::card::HEIGHT * zoom),
            |at| (at.w, at.h),
        );
        let corner = self.card.corner(room, size, card_top(window));
        let shown = self.play.try_borrow().ok().map(|play| {
            let world = &play.world;
            Shown {
                now: world.clock,
                score: world.score,
                best: self.kept.best.get(),
                time: world.goal_time,
                powers: world
                    .active()
                    .map(|(power, left)| (power, left, world.total(power)))
                    .collect(),
            }
        });
        let Some(shown) = shown else {
            return div().into_any_element();
        };
        card((corner, self.card.folded), &shown, &self.drawn, cx)
    }
}

/// Room kept for the flash at the window's top right, under the header,
/// before the game's card starts.
const FLASH_ROOM: f32 = 52.;

/// How far down the game's card starts: under the header and the flash.
pub(super) fn card_top(window: &Window) -> f32 {
    let top = crate::theme::rem(crate::widgets::HEADER_HEIGHT + 12. + FLASH_ROOM);
    f32::from(top.to_pixels(window.rem_size()))
}
