//! A diff's files marked reviewed (GIT-8): a box on each file's header in
//! the drawer; reviewed, a file folds and goes below those not reviewed,
//! above the auto-folded ones, until a new edit changes its diff.

use std::path::PathBuf;

use gpui::{AnyElement, ElementId, WeakEntity, div, prelude::*};
use leon_domain::{DiffTab, FileDiff, FlowId, Reviewed, is_reviewed};

use crate::diff_view::DiffSource;
use crate::icons::{Icon, icon};
use crate::theme;
use crate::workspace::Workspace;

/// Where a diff's files are marked: its folder and tab.
pub(crate) type Place = (PathBuf, DiffTab);

impl Workspace {
    /// Where the files of flow `id`'s diff `source` are marked; `None` for a
    /// pull request's, read-only, or without a folder yet.
    pub(crate) fn review_place(&self, id: FlowId, source: DiffSource) -> Option<Place> {
        let tab = match source {
            DiffSource::Changes => DiffTab::Changes,
            DiffSource::Branch => DiffTab::Branch,
            DiffSource::PullRequest => return None,
        };
        Some((self.folder(id)?, tab))
    }

    /// Whether `file` is marked reviewed at `place`, its diff unchanged
    /// since.
    pub(crate) fn is_reviewed(&self, place: Option<&Place>, file: &FileDiff) -> bool {
        place.is_some_and(|(folder, tab)| is_reviewed(&self.snapshot.reviewed, folder, *tab, file))
    }
}

/// The "Reviewed" box of `file`'s header: ticked, the file is marked and
/// folds; unticked, the mark goes and it opens.
pub(crate) fn reviewed_box(
    (id, source, place): (FlowId, DiffSource, &Place),
    file: &FileDiff,
    reviewed: bool,
    f: usize,
    view: &WeakEntity<Workspace>,
) -> AnyElement {
    let (glyph, color) = if reviewed {
        (Icon::Passed, theme::ok())
    } else {
        (Icon::Pending, theme::fg_muted())
    };
    let mark = Reviewed::of(&place.0, place.1, file);
    let view = view.clone();
    div()
        .id(ElementId::NamedInteger("diff-reviewed".into(), f as u64))
        .flex_none()
        .flex()
        .items_center()
        .gap_1()
        .text_color(theme::fg_muted())
        .cursor_pointer()
        .hover(|s| s.text_color(theme::fg()))
        .child(icon(glyph, color, 14.))
        .child("Reviewed")
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            let (mark, path) = (mark.clone(), mark.path.clone());
            view.update(cx, |this, cx| {
                // Its fold follows the mark: folded once reviewed, open again.
                this.right.open.remove(&(id, source, path));
                this.core
                    .send(leon_core::Intent::SetReviewed(mark, !reviewed));
                cx.notify();
            })
            .ok();
        })
        .into_any_element()
}
