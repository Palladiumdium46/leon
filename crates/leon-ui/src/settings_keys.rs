//! Settings' Shortcuts (QUAL-6, I35): each action and its key; a click on
//! the key waits for the new one, "Reset" puts the default back. Leon's
//! keys are apart, by where they work (alone and in the game, alone only,
//! in the game only), with the power-ups Leon always has out on its own
//! (GAME-2), a box each, in its alone group. Each change is saved at once.

use gpui::{AnyElement, Context, SharedString, div, prelude::*};
use leon_domain::{CompanionPower, LeonScope, Settings, Shortcut};

use crate::icons::{Icon, icon};
use crate::theme;
use crate::workspace::Workspace;

impl Workspace {
    /// Leon's keys (GAME-1, GAME-2), a group per scope under its name,
    /// its alone group ending with the power-ups Leon always has.
    pub(crate) fn leon_shortcuts(&self, settings: &Settings, cx: &mut Context<Self>) -> AnyElement {
        let groups = LeonScope::ALL.into_iter().map(|scope| {
            let name = match scope {
                LeonScope::Both => "Leon alone and in the game",
                LeonScope::Alone => "Leon alone only",
                LeonScope::Game => "In the game only",
            };
            let list = self.shortcut_list(settings, Some(scope), cx);
            let list = if scope == LeonScope::Alone {
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(list)
                    .child(Self::companion_powers(settings, cx))
                    .into_any_element()
            } else {
                list
            };
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(theme::rem(13.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::fg())
                        .child(name),
                )
                .child(list)
        });
        div()
            .flex()
            .flex_col()
            .gap_6()
            .children(groups)
            .into_any_element()
    }

    /// One cell per action, Leon's of `scope` or the app's (`None`), in
    /// three columns: what it does, "Reset" when changed, its key.
    pub(crate) fn shortcut_list(
        &self,
        settings: &Settings,
        scope: Option<LeonScope>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let os = cx.platform_info().os;
        let actions = Shortcut::ALL
            .into_iter()
            .filter(|a| a.leon_scope() == scope);
        let rows = actions.map(|action| {
            let waiting = self.recording == Some(action);
            let key = settings.shortcut(action);
            let shown = if waiting {
                "Press…".to_owned()
            } else {
                crate::keys::label(key, os).unwrap_or_else(|| key.to_owned())
            };
            let reset = Settings {
                shortcuts: settings
                    .shortcuts
                    .iter()
                    .filter(|(a, _)| **a != action)
                    .map(|(a, k)| (*a, k.clone()))
                    .collect(),
                ..settings.clone()
            };
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(theme::rem(13.))
                        .text_color(theme::fg_muted())
                        .child(action.label()),
                )
                .when(settings.shortcuts.contains_key(&action), |d| {
                    d.child(crate::widgets::text_action(
                        SharedString::from(format!("shortcut-reset-{}", action.id())),
                        "Reset",
                        cx.listener(move |this, _, _, _| this.save(reset.clone())),
                    ))
                })
                .child(
                    div()
                        .id(SharedString::from(format!("shortcut-{}", action.id())))
                        .flex_none()
                        .px(theme::rem(7.))
                        .py(theme::rem(1.))
                        .rounded(theme::rem(4.))
                        .border_1()
                        .border_color(if waiting {
                            theme::accent()
                        } else {
                            theme::surface_2()
                        })
                        .bg(theme::surface_2())
                        .font_family(theme::MONO)
                        .text_size(theme::rem(12.))
                        .cursor_pointer()
                        .hover(|s| s.border_color(theme::border_strong()))
                        .child(shown)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // A second click gives up.
                            this.recording = (!waiting).then_some(action);
                            cx.notify();
                        })),
                )
        });
        // Three columns filling the section's width.
        div()
            .grid()
            .grid_cols(3)
            .gap_x(theme::rem(32.))
            .gap_y(theme::rem(8.))
            .children(rows)
            .into_any_element()
    }

    /// The power-ups Leon always has out on its own (GAME-2): a box each,
    /// ticked or not, saved at once.
    pub(crate) fn companion_powers(settings: &Settings, cx: &mut Context<Self>) -> AnyElement {
        let boxes = CompanionPower::ALL.into_iter().map(|power| {
            let on = settings.companion_powers.contains(&power);
            let next = Settings {
                companion_powers: CompanionPower::ALL
                    .into_iter()
                    .filter(|p| (*p == power) != settings.companion_powers.contains(p))
                    .collect(),
                ..settings.clone()
            };
            tick_box(
                SharedString::from(format!("companion-{}", power.id())),
                power.label(),
                (on, next),
                cx,
            )
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme::rem(16.))
            .child(
                div()
                    .text_size(theme::rem(13.))
                    .text_color(theme::fg())
                    .child("Leon alone always has"),
            )
            .children(boxes)
            .into_any_element()
    }
}

/// A setting's box (the to-do box: ticked `Passed` in `ok`, else
/// `Pending`), its label beside it; a click saves `next`, the settings
/// with it switched.
pub(crate) fn tick_box(
    id: SharedString,
    label: &'static str,
    (on, next): (bool, Settings),
    cx: &mut Context<Workspace>,
) -> gpui::Stateful<gpui::Div> {
    let (glyph, color) = if on {
        (Icon::Passed, theme::ok())
    } else {
        (Icon::Pending, theme::fg_muted())
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(theme::rem(6.))
        .cursor_pointer()
        .hover(|s| s.opacity(0.7))
        .child(icon(glyph, color, 16.))
        .child(
            div()
                .text_size(theme::rem(13.))
                .text_color(theme::fg_muted())
                .child(label),
        )
        .on_click(cx.listener(move |this, _, _, _| this.save(next.clone())))
}
