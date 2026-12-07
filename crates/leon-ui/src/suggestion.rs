//! The agent's suggested next message (CONV-10): while the message box is
//! empty it shows as the box's placeholder, followed by "⇥ Tab"; Tab, or a
//! click on "⇥ Tab" (the mouse's, or Leon's, GAME-2), writes it in.

use gpui::{
    AnyElement, Bounds, Context, DispatchPhase, Entity, Focusable, MouseButton, MouseDownEvent,
    SharedString, TextAlign, TextRun, Window, canvas, deferred, div, point, prelude::*, px, size,
};
use gpui_component::input::TextareaState;

use crate::message_input::write_in;
use crate::theme;
use crate::workspace::{Workspace, text_of};

/// The message box's placeholder without a suggestion.
pub(crate) const PLACEHOLDER: &str = "Message the agent";
/// After the suggestion, before "⇥ Tab".
const GAP: &str = "    ";
const TAB: &str = "⇥ Tab";

impl Workspace {
    /// The suggestion as the message box's placeholder, or the usual one.
    pub(crate) fn show_suggestion(
        &mut self,
        suggestion: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder =
            SharedString::from(suggestion.map_or(PLACEHOLDER.to_owned(), str::to_owned));
        // Set only when it changes: setting it redraws the box.
        if self.composer_placeholder != placeholder {
            self.composer_placeholder = placeholder.clone();
            self.composer.update(cx, |state, cx| {
                state.set_placeholder(placeholder, window, cx);
            });
        }
    }

    /// Tab in an empty message box: writes the suggestion in; otherwise Tab
    /// does what it does in a text box.
    pub(crate) fn accept_suggestion(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !text_of(&self.composer, cx).is_empty() {
            return;
        }
        cx.stop_propagation();
        write_in(&self.composer, text.to_owned(), window, cx);
    }

    /// "⇥ Tab" after the suggestion in the empty message `input`, drawn
    /// where the placeholder ends, wrapped as the box wraps it; a click on
    /// it writes the suggestion in and puts the caret after it.
    pub(crate) fn suggestion_tab(
        input: &Entity<TextareaState>,
        suggestion: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let text = suggestion?.to_owned();
        if !text_of(input, cx).is_empty() {
            return None;
        }
        let workspace = cx.entity().downgrade();
        let input = input.downgrade();
        // Deferred: drawn after the box has placed its caret this frame.
        let tab = canvas(
            |_, _, _| (),
            move |_, (), window, cx| {
                let Some(caret) = input
                    .upgrade()
                    .and_then(|input| input.read(cx).prepaint_caret_geometry())
                else {
                    return;
                };
                let style = window.text_style();
                let size_px = style.font_size.to_pixels(window.rem_size());
                let line_height = caret.line_height();
                let bounds = caret.cursor_bounds();
                let inset = (line_height - bounds.size.height) / 2.;
                let start = point(
                    bounds.left(),
                    bounds.origin.y + caret.scroll_offset().y - inset,
                );
                // Where the placeholder and the gap after it end, wrapped.
                let before = format!("{text}{GAP}");
                let run = |len, color: gpui::Rgba| TextRun {
                    color: color.into(),
                    ..style.to_run(len)
                };
                let wrap = caret.input_bounds().size.width;
                let Ok(shaped) = window.text_system().shape_text(
                    before.clone().into(),
                    size_px,
                    &[run(before.len(), theme::fg_muted())],
                    Some(wrap),
                    None,
                ) else {
                    return;
                };
                let Some(end) = shaped
                    .last()
                    .and_then(|line| line.position_for_index(before.len(), line_height))
                else {
                    return;
                };
                let lines = shaped.len().saturating_sub(1);
                #[expect(clippy::cast_precision_loss, reason = "a few lines")]
                let down = line_height * lines as f32;
                let at = point(start.x + end.x, start.y + end.y + down);
                let line = window.text_system().shape_line(
                    TAB.into(),
                    size_px,
                    &[run(TAB.len(), theme::fg_muted())],
                    None,
                );
                let chip = Bounds::new(at, size(line.width, line_height)).dilate(px(2.));
                let mask = gpui::ContentMask {
                    bounds: caret.input_bounds(),
                };
                window.with_content_mask(Some(mask), |window| {
                    if let Err(error) =
                        line.paint(at, line_height, TextAlign::Left, None, window, cx)
                    {
                        tracing::debug!(%error, "could not draw the suggestion's Tab");
                    }
                });
                let workspace = workspace.clone();
                let text = text.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble
                        || e.button != MouseButton::Left
                        || !chip.contains(&e.position)
                    {
                        return;
                    }
                    cx.stop_propagation();
                    workspace
                        .update(cx, |this, cx| this.take_suggestion(&text, window, cx))
                        .ok();
                });
            },
        );
        // The box's text size, out of the box's layout.
        Some(deferred(div().absolute().text_sm().child(tab.size_0())).into_any_element())
    }

    /// The suggestion written in the empty message box, its caret after
    /// it, the box focused: "⇥ Tab" clicked.
    fn take_suggestion(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !text_of(&self.composer, cx).is_empty() {
            return;
        }
        write_in(&self.composer, text.to_owned(), window, cx);
        self.composer.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }
}
