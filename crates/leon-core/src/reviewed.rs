//! Files marked reviewed in a diff (GIT-8, I34): read at startup, saved as
//! the user marks them.

use std::sync::Arc;

use leon_domain::Reviewed;

use crate::app::{Core, blocking};

impl Core {
    /// Reads the marks (startup).
    pub(crate) fn load_reviewed(&mut self) {
        let storage = Arc::clone(&self.ports.storage);
        let all = Self::report(blocking(|| storage.reviewed_files())).unwrap_or_default();
        self.state.reviewed = Arc::new(all);
    }

    /// Marks `file` reviewed, in place of an older mark of it, or takes its
    /// mark away.
    pub(crate) fn set_reviewed(&mut self, file: Reviewed, reviewed: bool) {
        let storage = Arc::clone(&self.ports.storage);
        if Self::report(blocking(|| storage.set_reviewed(&file, reviewed))).is_none() {
            return;
        }
        let all = Arc::make_mut(&mut self.state.reviewed);
        all.retain(|r| (&r.folder, r.tab, &r.path) != (&file.folder, file.tab, &file.path));
        if reviewed {
            all.push(file);
        }
    }
}
