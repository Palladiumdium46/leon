//! Settings' theme cards (SETTINGS-7): each theme by its name over a small
//! window drawn in its own colours, the one in use ticked; a click saves it,
//! and the app takes its colours at once.

use gpui::{AnyElement, Context, Div, FontWeight, Rgba, div, prelude::*, rgba};
use leon_domain::{Settings, Theme};

use crate::icons::{Icon, icon};
use crate::theme::{self, Palette, rem};
use crate::workspace::Workspace;

impl Workspace {
    /// The themes side by side.
    pub(crate) fn theme_choice(settings: &Settings, cx: &mut Context<Self>) -> AnyElement {
        div()
            .grid()
            .grid_cols(3)
            .gap_3()
            .children(Theme::ALL.into_iter().enumerate().map(|(ix, choice)| {
                let chosen = settings.theme == choice;
                let next = Settings {
                    theme: choice,
                    ..settings.clone()
                };
                div()
                    .id(("settings-theme", ix))
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .rounded(rem(8.))
                    .overflow_hidden()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if chosen {
                        theme::accent()
                    } else {
                        theme::border_strong()
                    })
                    .when(!chosen, |d| d.hover(|s| s.border_color(theme::fg_faint())))
                    .bg(theme::surface())
                    .child(preview(theme::palette_of(choice)))
                    .child(name_line(choice, chosen))
                    .on_click(cx.listener(move |this, _, _, _| this.save(next.clone())))
            }))
            .into_any_element()
    }
}

/// A window in miniature: a side pane, two lines of text, the state
/// colours as dots.
fn preview(p: &Palette) -> Div {
    let bar = |colour: u32, width: f32, height: f32| {
        div()
            .w(gpui::relative(width))
            .h(rem(height))
            .rounded_full()
            .bg(rgba(colour))
    };
    let dot = |colour: u32| div().size(rem(8.)).rounded_full().bg(rgba(colour));
    let side = div()
        .w(rem(34.))
        .flex_none()
        .p(rem(6.))
        .flex()
        .flex_col()
        .gap(rem(5.))
        .bg(rgba(p.panel))
        .child(bar(p.fg_faint, 0.8, 3.))
        .child(
            div()
                .rounded(rem(2.))
                .p(rem(2.))
                .bg(rgba(p.accent_soft))
                .child(bar(p.fg, 0.9, 3.)),
        )
        .child(bar(p.fg_faint, 0.6, 3.));
    let main = div()
        .flex_1()
        .p(rem(8.))
        .flex()
        .flex_col()
        .gap(rem(6.))
        .child(bar(p.fg, 0.8, 4.))
        .child(bar(p.fg_muted, 0.55, 4.))
        .child(
            div()
                .flex()
                .gap(rem(4.))
                .children([p.accent, p.ok, p.warn, p.err, p.merged].map(dot)),
        );
    div()
        .h(rem(52.))
        .flex()
        .border_b_1()
        .border_color(rgba(p.border_strong))
        .bg(rgba(p.window))
        .child(side)
        .child(main)
}

/// The theme's name, and a tick on the one in use: the border's colour is
/// not the only sign.
fn name_line(choice: Theme, chosen: bool) -> Div {
    let colour: Rgba = if chosen {
        theme::fg()
    } else {
        theme::fg_muted()
    };
    div()
        .px(rem(10.))
        .py(rem(7.))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .text_size(rem(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(colour)
                .child(choice.display_name()),
        )
        .when(chosen, |d| {
            d.child(icon(Icon::Passed, theme::accent(), 14.))
        })
}
