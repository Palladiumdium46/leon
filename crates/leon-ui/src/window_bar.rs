//! Leon's top row as the window's title bar where the system draws none
//! (GNOME under Wayland: GPUI's `Decorations::Client`, PLAT-1). The panes'
//! top rows, 48 high, move the window: dragged it moves, double-clicked it
//! maximises, right-clicked it opens the system's window menu; the window's
//! buttons sit at the row's right end, as the system lays them out. A press
//! a control in those rows takes (`claim`, a text box) is left to it.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Decorations, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Window, WindowButton,
    WindowButtonLayout, WindowControls, div, prelude::*,
};

use crate::icons::{Icon, icon};
use crate::theme::{self, rem};

/// A window button's side.
const BUTTON: f32 = 28.;
/// Between two window buttons, and before the first.
const GAP: f32 = 4.;
/// The buttons where the system says none (GPUI's own Linux default).
const DEFAULT: [WindowButton; 3] = [
    WindowButton::Minimize,
    WindowButton::Maximize,
    WindowButton::Close,
];

/// Whether Leon moves the window and draws its buttons: the system draws no
/// title bar.
fn draws_own(window: &Window) -> bool {
    matches!(window.window_decorations(), Decorations::Client { .. })
}

/// The window buttons Leon draws, in the system's order; none where the
/// system draws its own title bar.
pub(crate) fn buttons(window: &Window, cx: &App) -> Vec<WindowButton> {
    if draws_own(window) {
        shown(cx.button_layout(), window.window_controls())
    } else {
        Vec::new()
    }
}

/// The buttons of `layout` (both its sides, left first) the window manager
/// can honour; GPUI's default without a layout.
fn shown(layout: Option<WindowButtonLayout>, controls: WindowControls) -> Vec<WindowButton> {
    let all: Vec<WindowButton> = match layout {
        Some(layout) => layout
            .left
            .into_iter()
            .chain(layout.right)
            .flatten()
            .collect(),
        None => DEFAULT.to_vec(),
    };
    all.into_iter()
        .filter(|button| match button {
            WindowButton::Minimize => controls.minimize,
            WindowButton::Maximize => controls.maximize,
            WindowButton::Close => true,
        })
        .collect()
}

/// The room `buttons` take at the top row's right end, at 100 % (`rem`).
pub(crate) fn room(buttons: &[WindowButton]) -> f32 {
    buttons.iter().map(|_| BUTTON + GAP).sum()
}

/// Where the window is being moved from: set on a press in the top rows,
/// spent on the first drag past a click's slop.
pub(crate) type Press = Rc<Cell<bool>>;

/// The top rows' layer that moves the window: drawn first, under the panes,
/// as wide as the window and as high as a top row. Presses the controls
/// over it took (`claim`, a text box, a pane's edge) are theirs.
pub(crate) fn drag_zone(press: &Press) -> Div {
    let down = Rc::clone(press);
    let up = Rc::clone(press);
    let moved = Rc::clone(press);
    div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(rem(crate::widgets::HEADER_HEIGHT))
        .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, window, _| {
            down.set(false);
            if !draws_own(window) || window.default_prevented() {
                return;
            }
            if e.click_count == 2 {
                window.zoom_window();
            } else {
                down.set(true);
            }
        })
        .on_mouse_down(MouseButton::Right, |e: &MouseDownEvent, window, _| {
            if draws_own(window) && !window.default_prevented() {
                window.show_window_menu(e.position);
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, _| up.set(false))
        // The first move to reach here is past the slop (`click_slop`): a
        // click that moved a pixel stays a click.
        .on_mouse_move(move |e: &MouseMoveEvent, window, cx| {
            if e.pressed_button != Some(MouseButton::Left) {
                moved.set(false);
            } else if moved.replace(false) {
                gpui_base::TextSelection::end(window, cx);
                cx.stop_active_drag(window);
                window.start_window_move();
            }
        })
}

/// `control`, in a top row, keeps its presses where Leon moves the window:
/// pressing it never moves or maximises the window. Elsewhere (macOS, X11,
/// KDE) its presses go on as before.
pub(crate) fn claim<E: InteractiveElement>(control: E) -> E {
    control.on_mouse_down(MouseButton::Left, |_, window, _| {
        if draws_own(window) {
            window.prevent_default();
        }
    })
}

/// The window's buttons, `buttons` in their order, for the top row's right
/// end; nothing without any.
pub(crate) fn window_buttons(buttons: &[WindowButton], window: &Window) -> Option<Div> {
    if buttons.is_empty() {
        return None;
    }
    let maximized = window.is_maximized();
    Some(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(rem(GAP))
            .pl(rem(GAP))
            .children(
                buttons
                    .iter()
                    .map(|&button| window_button(button, maximized)),
            ),
    )
}

/// One window button: minimise, maximise (restore once maximised) or close.
fn window_button(button: WindowButton, maximized: bool) -> impl IntoElement {
    let (id, mark) = match button {
        WindowButton::Minimize => ("window-minimize", Icon::Minimize),
        WindowButton::Maximize if maximized => ("window-maximize", Icon::Restore),
        WindowButton::Maximize => ("window-maximize", Icon::Maximize),
        WindowButton::Close => ("window-close", Icon::Close),
    };
    div()
        .id(id)
        .flex_none()
        .size(rem(BUTTON))
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(theme::surface_2()))
        .child(icon(mark, theme::fg_muted(), 15.))
        // Neither the window's move nor the workspace's focus.
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_, window, _| match button {
            WindowButton::Minimize => window.minimize_window(),
            WindowButton::Maximize => window.zoom_window(),
            WindowButton::Close => window.remove_window(),
        })
}

#[cfg(test)]
mod tests {
    use gpui::{WindowButton, WindowButtonLayout, WindowControls};

    use super::{BUTTON, GAP, room, shown};

    const ALL: WindowControls = WindowControls {
        fullscreen: true,
        maximize: true,
        minimize: true,
        window_menu: true,
    };

    #[test]
    fn the_buttons_follow_the_system() {
        use WindowButton::{Close, Maximize, Minimize};
        let gnome = WindowButtonLayout {
            left: [None; 3],
            right: [Some(Close), None, None],
        };
        let left_and_right = WindowButtonLayout {
            left: [Some(Close), None, None],
            right: [Some(Minimize), Some(Maximize), None],
        };
        let no_minimise = WindowControls {
            minimize: false,
            ..ALL
        };
        let cases = [
            (Some(gnome), ALL, vec![Close]),
            (Some(left_and_right), ALL, vec![Close, Minimize, Maximize]),
            (None, ALL, vec![Minimize, Maximize, Close]),
            (None, no_minimise, vec![Maximize, Close]),
        ];
        for (layout, controls, want) in cases {
            assert_eq!(shown(layout, controls), want, "{layout:?}");
        }
    }

    #[test]
    fn the_buttons_room_grows_with_them() {
        assert!(room(&[]).abs() < f32::EPSILON);
        let three = room(&[
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ]);
        assert!((three - 3. * (BUTTON + GAP)).abs() < f32::EPSILON);
    }
}
