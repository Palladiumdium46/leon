//! A Project workspace's page on GPUI's test platform, not painted: what
//! its actions send and show (PW-4, PW-8).

use gpui::{Point, TestAppContext, point, px};
use leon_core::Baseline;
use leon_domain::ProjectId;

use crate::test_data::league;
use crate::workspace_tests::workspace;

const LEAGUE: ProjectId = ProjectId(1);

/// "Tidy what is known" and a member's "Discover", far down the page,
/// scroll the baseline's card, first on it, into sight (PW-8).
#[gpui::test]
fn a_baseline_asked_for_scrolls_its_card_into_sight(cx: &mut TestAppContext) {
    let (view, _core, cx) = workspace(cx, league(&["atlas"], &[]));
    for baseline in [Baseline::Tidy, Baseline::Discover(Some("atlas".into()))] {
        let scroll = view.update(cx, |w, _| {
            w.members.scrolls.entry(LEAGUE).or_default().clone()
        });
        scroll.set_offset(point(px(0.), px(-400.)));
        view.update(cx, |w, cx| w.ask_baseline(LEAGUE, baseline.clone(), cx));
        assert_eq!(scroll.offset(), Point::default());
        let asked = view.update(cx, |w, _| w.members.baseline.clone());
        assert_eq!(asked, Some((LEAGUE, baseline)));
    }
}
