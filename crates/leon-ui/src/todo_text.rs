//! A to-do's what as it shows (TODO-1): a long command in backticks moves
//! to a block of its own under the text, which has a copy button, the text
//! keeping its start.

use crate::markdown::fence;

/// Longer than this, an inline command gets a block of its own.
const LONG: usize = 52;
/// How much of it stays in the text, before an ellipsis.
const KEPT: usize = 26;

/// `what` with each inline code span longer than [`LONG`] characters cut
/// to its start, and in full in a code block after the text, in order.
/// Code blocks already there stay as they are.
pub(crate) fn long_code_in_blocks(what: &str) -> String {
    let mut moved: Vec<&str> = Vec::new();
    let mut fenced = false;
    let lines: Vec<String> = what
        .lines()
        .map(|line| {
            if fence(line).is_some() {
                fenced = !fenced;
                return line.to_owned();
            }
            if fenced {
                return line.to_owned();
            }
            cut_spans(line, &mut moved)
        })
        .collect();
    let mut out = lines.join("\n");
    for code in moved {
        out.push_str("\n\n```\n");
        out.push_str(code);
        out.push_str("\n```");
    }
    out
}

/// `line` with its long single-backtick spans cut, each pushed to `moved`.
fn cut_spans<'a>(line: &'a str, moved: &mut Vec<&'a str>) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        let (before, after) = rest.split_at(open);
        out.push_str(before);
        let inner = &after[1..];
        // A run of backticks, or one never closed: kept as it is.
        let Some(close) = inner.find('`').filter(|_| !inner.starts_with('`')) else {
            out.push_str(after);
            return out;
        };
        let code = &inner[..close];
        if code.chars().count() > LONG {
            let start: String = code.chars().take(KEPT).collect();
            out.push('`');
            out.push_str(start.trim_end());
            out.push_str("…`");
            moved.push(code);
        } else {
            out.push('`');
            out.push_str(code);
            out.push('`');
        }
        rest = &inner[close + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::long_code_in_blocks;

    #[test]
    fn a_long_command_moves_to_a_block_of_its_own() {
        let long = "gcloud run jobs execute one-off --region europe-west1 --wait";
        let cases = [
            ("Run `make sync`", "Run `make sync`".to_owned()),
            (
                &format!("Run `{long}` then merge") as &str,
                format!("Run `gcloud run jobs execute on…` then merge\n\n```\n{long}\n```"),
            ),
            (
                &format!("```sh\n{long}\n```") as &str,
                format!("```sh\n{long}\n```"),
            ),
            ("An open ` stays", "An open ` stays".to_owned()),
            ("Two ``ticks`` stay", "Two ``ticks`` stay".to_owned()),
        ];
        for (what, expected) in cases {
            assert_eq!(long_code_in_blocks(what), expected, "{what}");
        }
    }
}
