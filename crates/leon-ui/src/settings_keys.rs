//! Settings' Shortcuts (QUAL-6, I35): each action and its key; a click on
//! the key waits for the new one, "Reset" puts the default back. Each
//! change is saved at once.

use gpui::{AnyElement, Context, SharedString, div, prelude::*};
use leon_domain::{Settings, Shortcut};

use crate::theme;
use crate::workspace::Workspace;

impl Workspace {
    /// One cell per action, in three columns: what it does, "Reset" when
    /// changed, its key.
    pub(crate) fn shortcut_list(&self, settings: &Settings, cx: &mut Context<Self>) -> AnyElement {
        let os = cx.platform_info().os;
        let rows = Shortcut::ALL.map(|action| {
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
}
