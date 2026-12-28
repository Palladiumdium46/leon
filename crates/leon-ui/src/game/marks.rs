//! The power-ups' colours and marks (GAME-1), and the filled shapes the
//! game paints them and the rest with.

use gpui::{PathBuilder, Pixels, Point, Rgba, Window, point, px};

use super::rect::Rect;
use super::world::Power;
use crate::theme;

/// The colour of a power: its marks, its ring, its outline.
pub(crate) fn power_colour(power: Power) -> Rgba {
    match power {
        Power::High => theme::agent_color(3),
        Power::Double => theme::agent_color(1),
        Power::Glide => theme::agent_color(2),
        Power::Dash => theme::agent_color(6),
        Power::Wall => theme::agent_color(4),
        Power::Small => theme::agent_color(7),
        Power::Jet => theme::agent_color(5),
        Power::Wrap => theme::agent_color(0),
    }
}

/// A power's mark in `at`: one chevron up for the higher jump, two for
/// the double jump, a wing (a flat bar) for the glide.
pub(crate) fn draw_mark(power: Power, at: Rect, window: &mut Window) {
    let Rect { x, y, w, h } = at;
    let colour = power_colour(power);
    let up = |top: f32, bottom: f32| {
        [
            point(px(x + w * 0.08), px(bottom)),
            point(px(x + w / 2.), px(top)),
            point(px(x + w * 0.92), px(bottom)),
        ]
    };
    match power {
        Power::High => triangle(up(y + h * 0.17, y + h * 0.83), colour, window),
        Power::Double => {
            triangle(up(y, y + h / 2.), colour, window);
            triangle(up(y + h / 2., y + h), colour, window);
        }
        Power::Glide => {
            let wing = Rect::new(x, y + h / 2. - h / 6., w, h / 3.);
            fill_rect(wing, colour, window);
        }
        // An arrow head pointing right, a dash behind it.
        Power::Dash => {
            let right = [
                point(px(x + w * 0.4), px(y + h * 0.1)),
                point(px(x + w), px(y + h / 2.)),
                point(px(x + w * 0.4), px(y + h * 0.9)),
            ];
            triangle(right, colour, window);
            fill_rect(Rect::new(x, y + h * 0.4, w * 0.35, h * 0.2), colour, window);
        }
        // A wall and a chevron going up off it.
        Power::Wall => {
            fill_rect(Rect::new(x, y, w * 0.25, h), colour, window);
            let up_right = [
                point(px(x + w * 0.4), px(y + h * 0.85)),
                point(px(x + w * 0.7), px(y + h * 0.15)),
                point(px(x + w), px(y + h * 0.85)),
            ];
            triangle(up_right, colour, window);
        }
        // A small square in the middle, the corners of the whole round it.
        Power::Small => {
            let side = w * 0.45;
            let middle = Rect::square(x + (w - side) / 2., y + (h - side) / 2., side);
            fill_rect(middle, colour, window);
            let tick = w * 0.2;
            for (cx, cy) in [
                (x, y),
                (x + w - tick, y),
                (x, y + h - tick),
                (x + w - tick, y + h - tick),
            ] {
                fill_rect(Rect::square(cx, cy, tick), colour, window);
            }
        }
        // A pack, a flame under it pointing down.
        Power::Jet => {
            fill_rect(
                Rect::new(x + w * 0.25, y, w * 0.5, h * 0.55),
                colour,
                window,
            );
            let flame = [
                point(px(x + w * 0.2), px(y + h * 0.6)),
                point(px(x + w * 0.8), px(y + h * 0.6)),
                point(px(x + w / 2.), px(y + h)),
            ];
            triangle(flame, colour, window);
        }
        // Two arrow heads pointing out at each side, a bar between them.
        Power::Wrap => {
            let left = [
                point(px(x), px(y + h / 2.)),
                point(px(x + w * 0.35), px(y + h * 0.15)),
                point(px(x + w * 0.35), px(y + h * 0.85)),
            ];
            let right = [
                point(px(x + w), px(y + h / 2.)),
                point(px(x + w * 0.65), px(y + h * 0.15)),
                point(px(x + w * 0.65), px(y + h * 0.85)),
            ];
            triangle(left, colour, window);
            triangle(right, colour, window);
            fill_rect(
                Rect::new(x + w * 0.3, y + h * 0.4, w * 0.4, h * 0.2),
                colour,
                window,
            );
        }
    }
}

pub(super) fn triangle(corners: [Point<Pixels>; 3], colour: Rgba, window: &mut Window) {
    let mut path = PathBuilder::fill();
    path.move_to(corners[0]);
    path.line_to(corners[1]);
    path.line_to(corners[2]);
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// A filled rectangle.
pub(super) fn fill_rect(r: Rect, colour: Rgba, window: &mut Window) {
    let mut path = PathBuilder::fill();
    path.move_to(pt((r.x, r.y)));
    path.line_to(pt((r.right(), r.y)));
    path.line_to(pt((r.right(), r.bottom())));
    path.line_to(pt((r.x, r.bottom())));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

pub(super) fn pt((x, y): (f32, f32)) -> Point<Pixels> {
    point(px(x), px(y))
}
