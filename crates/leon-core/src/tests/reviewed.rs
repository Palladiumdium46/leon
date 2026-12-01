//! Files marked reviewed in a diff (GIT-8).

use leon_domain::{DiffTab, Reviewed};

use super::*;

/// The marks saved before show from the start; the user marks a file and
/// takes a mark away, each saved at once.
#[tokio::test(flavor = "multi_thread")]
async fn marks_are_read_at_startup_and_saved_as_made() {
    let mark = |path: &str, fingerprint| Reviewed {
        folder: PathBuf::from("/code/api"),
        tab: DiffTab::Branch,
        path: path.into(),
        fingerprint,
    };
    let storage = Arc::new(FakeStorage::default());
    storage.set_reviewed(&mark("old.rs", 1), true).unwrap();
    let core = start(
        &tokio::runtime::Handle::current(),
        ports(
            Arc::clone(&storage) as Arc<dyn Storage>,
            Arc::new(FakeBackends::default()) as Arc<dyn Backends>,
        ),
        Settings::default(),
    );
    let s = until(&core, "loaded", |s| s.loaded).await;
    assert_eq!(*s.reviewed, [mark("old.rs", 1)]);
    core.send(Intent::SetReviewed(mark("new.rs", 2), true));
    // Marked again after an edit: one mark, the new fingerprint.
    core.send(Intent::SetReviewed(mark("old.rs", 3), true));
    core.send(Intent::SetReviewed(mark("new.rs", 0), false));
    let s = until(&core, "marked", |s| {
        s.reviewed.len() == 1 && s.reviewed[0].fingerprint == 3
    })
    .await;
    assert_eq!(*s.reviewed, [mark("old.rs", 3)]);
    assert_eq!(storage.reviewed_files().unwrap(), [mark("old.rs", 3)]);
}
