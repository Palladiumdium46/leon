//! Markdown in the message box, styled as it is typed (CONV-23): a quote
//! muted and in italics, a heading and `**bold**` in bold, `` `code` `` on a
//! tint, their marks faded. The line the caret is on shows as typed, so a
//! mark is edited where it can be seen.

use std::ops::Range;

use gpui::{Context, Entity, Focusable, FontStyle, FontWeight, HighlightStyle, Window};
use gpui_component::input::{TextDecoration, TextareaState};

use crate::theme;

/// How a piece of the draft looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    /// A markdown mark: `>`, `#`, `**`, a backtick.
    Mark,
    Quote,
    Strong,
    Code,
}

/// The pieces of `text` to style, as byte ranges; none on `caret_line`, nor
/// inside a fenced code block.
fn looks(text: &str, caret_line: Option<usize>) -> Vec<(Range<usize>, Look)> {
    let mut out = Vec::new();
    let mut fenced = false;
    let mut start = 0;
    for (ix, line) in text.split('\n').enumerate() {
        let at = start;
        start += line.len() + 1;
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced || caret_line == Some(ix) {
            continue;
        }
        let body = line_marks(line, at, &mut out);
        inline_marks(line, at, body, &mut out);
    }
    out
}

/// A quote's or heading's mark at the start of `line`; returns where the
/// rest of the line starts.
fn line_marks(line: &str, at: usize, out: &mut Vec<(Range<usize>, Look)>) -> usize {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let (mark, look) = if let Some(quoted) = rest.strip_prefix('>') {
        (1 + usize::from(quoted.starts_with(' ')), Look::Quote)
    } else {
        let hashes = rest.bytes().take_while(|b| *b == b'#').count();
        if !(1..=6).contains(&hashes) || !rest[hashes..].starts_with(' ') {
            return 0;
        }
        (hashes + 1, Look::Strong)
    };
    let body = indent + mark;
    out.push((at + indent..at + body, Look::Mark));
    if body < line.len() {
        out.push((at + body..at + line.len(), look));
    }
    body
}

/// `**bold**` and `` `code` `` in `line` from `from` on.
fn inline_marks(line: &str, at: usize, from: usize, out: &mut Vec<(Range<usize>, Look)>) {
    let mut ix = from;
    while ix < line.len() {
        let rest = &line[ix..];
        let (mark, look) = if rest.starts_with("**") {
            ("**", Look::Strong)
        } else if rest.starts_with('`') {
            ("`", Look::Code)
        } else {
            ix += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let inner = ix + mark.len();
        match line[inner..].find(mark) {
            Some(len) if len > 0 => {
                let end = inner + len;
                out.push((at + ix..at + inner, Look::Mark));
                out.push((at + inner..at + end, look));
                out.push((at + end..at + end + mark.len(), Look::Mark));
                ix = end + mark.len();
            }
            _ => ix = inner,
        }
    }
}

fn style(look: Look) -> HighlightStyle {
    let color = |c: gpui::Rgba| Some(gpui::Hsla::from(c));
    match look {
        Look::Mark => HighlightStyle {
            color: color(theme::fg_faint()),
            ..HighlightStyle::default()
        },
        Look::Quote => HighlightStyle {
            color: color(theme::fg_muted()),
            font_style: Some(FontStyle::Italic),
            ..HighlightStyle::default()
        },
        Look::Strong => HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..HighlightStyle::default()
        },
        Look::Code => HighlightStyle {
            background_color: color(theme::surface_2()),
            ..HighlightStyle::default()
        },
    }
}

/// Styles the markdown of `input`'s text; the caret's line, while it has the
/// focus, shows as typed. Called whenever the input changes: the library
/// redraws only when the styles differ.
pub(crate) fn restyle<V>(input: &Entity<TextareaState>, window: &mut Window, cx: &mut Context<V>) {
    let focused = input.read(cx).focus_handle(cx).is_focused(window);
    input.update(cx, |state, cx| {
        let text = state.value();
        let caret_line =
            focused.then(|| text[..state.cursor().min(text.len())].matches('\n').count());
        let decorations = looks(&text, caret_line)
            .into_iter()
            .map(|(range, look)| TextDecoration::new(range, style(look)))
            .collect();
        state.set_decorations(decorations, cx);
    });
}

#[cfg(test)]
mod tests {
    use super::{Look, looks};

    type Case = (&'static str, Option<usize>, Vec<(&'static str, Look)>);

    /// Each styled piece as its text and look.
    fn pieces(text: &str, caret_line: Option<usize>) -> Vec<(&str, Look)> {
        looks(text, caret_line)
            .into_iter()
            .map(|(range, look)| (&text[range], look))
            .collect()
    }

    #[test]
    fn markdown_is_styled_except_on_the_caret_line() {
        use Look::{Code, Mark, Quote, Strong};
        let cases: [Case; 8] = [
            ("plain", None, vec![]),
            ("> said\nmine", None, vec![("> ", Mark), ("said", Quote)]),
            ("> said\nmine", Some(0), vec![]),
            ("> said\nmine", Some(1), vec![("> ", Mark), ("said", Quote)]),
            ("## Title", None, vec![("## ", Mark), ("Title", Strong)]),
            (
                "a **b** `c`",
                None,
                vec![
                    ("**", Mark),
                    ("b", Strong),
                    ("**", Mark),
                    ("`", Mark),
                    ("c", Code),
                    ("`", Mark),
                ],
            ),
            ("#tag, ** and `", None, vec![]),
            (
                "```\n> not\n```\n> yes",
                None,
                vec![("> ", Mark), ("yes", Quote)],
            ),
        ];
        for (text, caret_line, expected) in cases {
            assert_eq!(
                pieces(text, caret_line),
                expected,
                "{text:?} caret {caret_line:?}"
            );
        }
    }
}
