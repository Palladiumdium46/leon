//! The window's content under gpui-component's root: the workspace drawn
//! as a cached view, and the game over it while one is open (GAME-1). A
//! game frame then redraws the game's overlay alone, the workspace's last
//! drawing reused as long as it did not change. It keeps the window's
//! buttons Leon draws true to the system (PLAT-1, `window_bar`).

use gpui::{
    AnyView, Context, Entity, IntoElement, Render, StyleRefinement, Window, deferred, div,
    prelude::*,
};
use gpui_component::Root;

use crate::workspace::Workspace;

/// The workspace, and the game beside it.
/// The game's overlay draws over every deferred layer.
const GAME_LAYER: usize = 10;

pub(crate) struct Shell {
    workspace: Entity<Workspace>,
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let workspace = self.workspace.read(cx);
        // The app's text size (SETTINGS-2): text sizes are in rems. Set on
        // every frame, here, before anything is laid out: gpui-component's
        // root sets its own at each frame's start, and the workspace, cached,
        // does not draw every frame; set there, the game's overlay got one
        // size on frames the workspace drew and another on the others, and
        // blinked between them at any zoom but 100 % (GAME-1).
        window.set_rem_size(gpui::px(16. * workspace.snapshot.settings.zoom.factor()));
        let theme = workspace.snapshot.settings.theme;
        let game = workspace.game.clone();
        // The window's buttons (PLAT-1), for the same reason: the system
        // changes them (its decorations, its button layout) without the
        // workspace drawing again.
        let buttons = crate::window_bar::buttons(window, cx);
        let buttons_changed = buttons != workspace.window_buttons;
        // The colours (SETTINGS-7), here for the same reason: before
        // anything is drawn. The widget library takes them too, and every
        // view draws again in them.
        if crate::theme::set(theme) {
            crate::theme::install(cx);
            window.refresh();
        }
        if buttons_changed {
            self.workspace.update(cx, |workspace, cx| {
                workspace.window_buttons = buttons;
                cx.notify();
            });
        }
        let mut whole = StyleRefinement::default();
        whole.size.width = Some(gpui::relative(1.).into());
        whole.size.height = Some(gpui::relative(1.).into());
        div()
            .relative()
            .size_full()
            .child(AnyView::from(self.workspace.clone()).cached(whole))
            // Over everything, menus and pickers included (drawn deferred,
            // priorities 1 and 2): the square stands on what they show.
            .children(game.map(|game| deferred(game).with_priority(GAME_LAYER)))
    }
}

/// The window's root: gpui-component's, over the shell of `workspace`.
pub(crate) fn root(
    workspace: Entity<Workspace>,
    window: &mut Window,
    cx: &mut Context<Root>,
) -> Root {
    let shell = cx.new(|_| Shell { workspace });
    Root::new(shell, window, cx)
}
