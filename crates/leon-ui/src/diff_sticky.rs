//! The file a diff is scrolled into keeps its header at the top of the
//! drawer (GIT-2): which file is being read, and its Reviewed box (GIT-8),
//! stay in sight down a long file.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{ListOffset, ListState, WeakEntity, px};

use crate::diff_rows::Row;
use crate::workspace::Workspace;

/// A diff's rows, shared with its list's scroll handler.
pub(crate) type SharedRows = Rc<RefCell<Arc<Vec<Row>>>>;

/// The file row `ix` belongs to.
fn file_at(rows: &[Row], ix: usize) -> Option<usize> {
    rows.get(..=ix)?.iter().rev().find_map(|row| match row {
        Row::File(f) | Row::Hunk(f, _) | Row::Line(f, _, _) | Row::Pair(f, _, _, _) => Some(*f),
        Row::Comment(_) | Row::Draft => None,
    })
}

/// The file whose rows start the view, once its own header has scrolled up
/// out of it; `None` while that header shows whole.
pub(crate) fn sticky_file(rows: &[Row], top: ListOffset) -> Option<usize> {
    let header_whole =
        matches!(rows.get(top.item_ix), Some(Row::File(_))) && top.offset_in_item <= px(0.);
    if header_whole {
        return None;
    }
    file_at(rows, top.item_ix)
}

/// Redraws the drawer when what starts the view moves to another file, or
/// on or off a file's header, and only then: scrolling within a file draws
/// nothing more. (The list holds its state while it calls this, so the
/// first row shown stands for the top.)
pub(crate) fn follow(state: &ListState, rows: &SharedRows, view: WeakEntity<Workspace>) {
    let rows = Rc::clone(rows);
    let shown = Cell::new(None);
    state.set_scroll_handler(move |event, _, cx| {
        let top = event.visible_range.start;
        let now = {
            let rows = rows.borrow();
            (
                file_at(&rows, top),
                matches!(rows.get(top), Some(Row::File(_))),
            )
        };
        if shown.replace(Some(now)) != Some(now) {
            let _ = view.update(cx, |_, cx| cx.notify());
        }
    });
}

#[cfg(test)]
mod tests {
    use gpui::{ListOffset, px};

    use super::sticky_file;
    use crate::diff_rows::Row;

    #[test]
    fn the_file_scrolled_into_keeps_its_header() {
        let rows = [
            Row::File(0),
            Row::Hunk(0, 0),
            Row::Line(0, 0, 0),
            Row::Comment(0),
            Row::File(1),
            Row::Line(1, 0, 0),
        ];
        let at = |item_ix, offset: f32| ListOffset {
            item_ix,
            offset_in_item: px(offset),
        };
        let cases = [
            // A header showing whole needs no copy.
            (at(0, 0.), None),
            (at(4, 0.), None),
            // Its top cut off, or scrolled past.
            (at(0, 6.), Some(0)),
            (at(2, 0.), Some(0)),
            (at(3, 0.), Some(0)),
            (at(5, 3.), Some(1)),
            (at(9, 0.), None),
        ];
        for (top, expected) in cases {
            assert_eq!(sticky_file(&rows, top), expected, "{top:?}");
        }
    }
}
