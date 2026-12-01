//! Files marked reviewed in a diff, on SQLite (I34, GIT-8).

use std::path::PathBuf;

use leon_core::ports::PortError;
use leon_domain::{DiffTab, Reviewed};
use rusqlite::{Connection, params};

fn err(context: &'static str) -> impl Fn(rusqlite::Error) -> PortError {
    move |e| PortError::new(context, e)
}

/// Every file marked; a row of a tab this build does not know, or with a
/// fingerprint it cannot read, is left out.
pub(crate) fn all(conn: &Connection) -> Result<Vec<Reviewed>, PortError> {
    const C: &str = "reading the reviewed files";
    let rows: Vec<(String, String, String, String)> = conn
        .prepare_cached("SELECT folder, tab, path, fingerprint FROM reviewed_files")
        .map_err(err(C))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(err(C))?
        .collect::<Result<_, _>>()
        .map_err(err(C))?;
    Ok(rows
        .into_iter()
        .filter_map(|(folder, tab, path, fingerprint)| {
            Some(Reviewed {
                folder: PathBuf::from(folder),
                tab: DiffTab::from_key(&tab)?,
                path,
                fingerprint: u64::from_str_radix(&fingerprint, 16).ok()?,
            })
        })
        .collect())
}

/// Marks `file` reviewed, in place of an older mark, or takes its mark away.
pub(crate) fn set(conn: &Connection, file: &Reviewed, reviewed: bool) -> Result<(), PortError> {
    let folder = file.folder.to_string_lossy();
    if reviewed {
        conn.execute(
            "INSERT OR REPLACE INTO reviewed_files (folder, tab, path, fingerprint)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                folder,
                file.tab.key(),
                file.path,
                format!("{:016x}", file.fingerprint)
            ],
        )
        .map_err(err("marking a file reviewed"))?;
    } else {
        conn.execute(
            "DELETE FROM reviewed_files WHERE folder = ?1 AND tab = ?2 AND path = ?3",
            params![folder, file.tab.key(), file.path],
        )
        .map_err(err("taking a file's reviewed mark away"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use leon_core::ports::Storage;
    use leon_domain::{DiffTab, Reviewed};

    use crate::Store;

    #[test]
    fn a_mark_is_kept_replaced_and_taken_away() {
        let store = Store::open_in_memory().unwrap();
        let mark = |tab, fingerprint| Reviewed {
            folder: PathBuf::from("/code/api"),
            tab,
            path: "src/a.rs".into(),
            fingerprint,
        };
        store
            .set_reviewed(&mark(DiffTab::Changes, 1), true)
            .unwrap();
        store.set_reviewed(&mark(DiffTab::Branch, 2), true).unwrap();
        // Marked again after an edit: the new fingerprint replaces the old.
        store
            .set_reviewed(&mark(DiffTab::Changes, u64::MAX), true)
            .unwrap();
        let mut all = store.reviewed_files().unwrap();
        all.sort_by_key(|r| r.tab.key());
        assert_eq!(
            all,
            [mark(DiffTab::Branch, 2), mark(DiffTab::Changes, u64::MAX)]
        );
        store
            .set_reviewed(&mark(DiffTab::Branch, 0), false)
            .unwrap();
        assert_eq!(
            store.reviewed_files().unwrap(),
            [mark(DiffTab::Changes, u64::MAX)]
        );
    }
}
