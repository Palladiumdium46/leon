//! A flow's open to-dos in Info (TODO-2), folded: one line each, its what
//! cut, so the whole list shows at a glance; a click unfolds one, its whole
//! what then its when, both editable in place.

use gpui::{AnyElement, Context, SharedString, div, prelude::*};
use leon_domain::{Todo, TodoId};

use crate::icons::chevron;
use crate::theme::{self, rem};
use crate::todos_view::{Part, check, remove};
use crate::workspace::Workspace;

/// Where Info shows a to-do, as a row's `place`.
const INFO: &str = "info";

impl Workspace {
    /// One open to-do in Info: its box, its what on one line (unfolded: in
    /// full, then its when), on hover its bin, and a chevron.
    pub(crate) fn info_todo(&self, todo: &Todo, cx: &mut Context<Self>) -> AnyElement {
        let id = todo.id;
        let open = self.todos.unfolded.contains(&id);
        let group = SharedString::from(format!("todo-{INFO}-{}", id.0));
        let text = if open {
            div()
                .flex()
                .flex_col()
                .gap(rem(4.))
                .child(self.todo_what(todo, INFO, cx))
                .when(!todo.when.trim().is_empty(), |d| {
                    d.child(
                        self.todo_part(
                            todo,
                            INFO,
                            Part::When,
                            div()
                                .text_size(rem(12.))
                                .text_color(theme::fg_muted())
                                .child(todo.when.clone())
                                .into_any_element(),
                            cx,
                        ),
                    )
                })
                .into_any_element()
        } else {
            // Folded: a click on it unfolds it.
            div()
                .id(SharedString::from(format!("todo-fold-{}", id.0)))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .cursor_pointer()
                .child(one_line(&todo.what))
                .on_click(cx.listener(move |this, _, _, cx| this.fold_todo(id, cx)))
                .into_any_element()
        };
        div()
            .id(group.clone())
            .group(group.clone())
            .px_3()
            .py(rem(6.))
            .rounded_md()
            .flex()
            .when(open, |d| d.items_start().bg(theme::surface()))
            .when(!open, gpui::Styled::items_center)
            .gap_3()
            .hover(|s| s.bg(theme::surface()))
            .child(check(id, false, INFO, cx))
            .child(div().flex_1().min_w_0().text_size(rem(13.)).child(text))
            .child(remove(id, group, INFO, cx))
            .child(
                div()
                    .id(SharedString::from(format!("todo-chevron-{}", id.0)))
                    .flex_none()
                    .cursor_pointer()
                    .when(open, |d| d.pt(rem(2.)))
                    .child(chevron(open, theme::fg_faint(), 13.))
                    .on_click(cx.listener(move |this, _, _, cx| this.fold_todo(id, cx))),
            )
            .into_any_element()
    }

    /// Unfolds to-do `id` in Info, or folds it back.
    fn fold_todo(&mut self, id: TodoId, cx: &mut Context<Self>) {
        if !self.todos.unfolded.remove(&id) {
            self.todos.unfolded.insert(id);
        }
        cx.notify();
    }
}

/// A what on one line, as plain text: its lines joined, its backticks gone.
fn one_line(what: &str) -> String {
    what.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('`', "")
}

#[cfg(test)]
mod tests {
    use super::one_line;

    #[test]
    fn a_folded_what_is_one_plain_line() {
        let cases = [
            ("Run `make sync`", "Run make sync"),
            (
                "Merge #412, then:\n- close it",
                "Merge #412, then: - close it",
            ),
        ];
        for (what, expected) in cases {
            assert_eq!(one_line(what), expected, "{what}");
        }
    }
}
