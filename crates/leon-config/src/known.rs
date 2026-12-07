//! What a Project workspace knows (PW-5): its item files read from the
//! folders of their kinds, one written whole or removed, and its skills'
//! files read and written for what agents noted (PW-14).
//!
//! Must not: stop at a file it cannot read (it is reported, the others
//! read), or write outside the Project workspace's folder.

use std::path::{Path, PathBuf};

use leon_core::files::write_atomic;
use leon_core::ports::PortError;
use leon_domain::{Item, ItemKind, Unreadable, is_machine_path};

/// Where a Project workspace's own skills are (EXT-5).
const SKILLS: &str = ".agents/skills/";

/// The items of the Project workspace in `folder`, each kind's in its
/// folder's file order, and the files that cannot be read, with their
/// bytes. A missing folder holds nothing; a file other than Markdown is
/// not an item.
pub(crate) fn read_items(folder: &Path) -> (Vec<Item>, Vec<Unreadable>) {
    let (mut items, mut unreadable) = (Vec::new(), Vec::new());
    for kind in ItemKind::ALL {
        let Ok(entries) = std::fs::read_dir(folder.join(kind.folder())) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && is_markdown(&e.path()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        for name in names {
            let file = format!("{}/{name}", kind.folder());
            let bytes = std::fs::read(folder.join(kind.folder()).join(&name));
            let read = bytes.as_ref().map_err(ToString::to_string).and_then(|b| {
                let text = std::str::from_utf8(b).map_err(|e| e.to_string())?;
                Item::parse(&file, text)
            });
            match read {
                Ok(item) => items.push(item),
                Err(why) => unreadable.push(Unreadable {
                    file,
                    why,
                    bytes: bytes.ok(),
                }),
            }
        }
    }
    (items, unreadable)
}

/// Writes `item` whole at its file in `folder`, in place of what was there.
pub(crate) fn write_item(folder: &Path, item: &Item) -> Result<(), PortError> {
    let fail = |e: &dyn std::fmt::Display| {
        PortError::new(
            "writing what a Project workspace knows",
            format!("{}: {e}", item.file),
        )
    };
    if !in_folder(&item.file, item.kind.folder()) {
        return Err(fail(&format!("not a file of {}/", item.kind.folder())));
    }
    write_atomic(&path(folder, &item.file), item.render().as_bytes()).map_err(|e| fail(&e))
}

/// Removes item `file` from `folder`; nothing when it is gone already.
/// Its kind's folder is resolved through its links, refused when it is
/// outside `folder`; the file itself is removed, a link and not what it
/// points to (PW-14, PW-20).
pub(crate) fn remove_item(folder: &Path, file: &str) -> Result<(), PortError> {
    let fail = |e: &dyn std::fmt::Display| {
        PortError::new(
            "removing what a Project workspace knows",
            format!("{file}: {e}"),
        )
    };
    let at = path(folder, file);
    let (Some(kind_folder), Some(name)) = (at.parent(), at.file_name()) else {
        return Err(fail(&"not a file of what it knows"));
    };
    if !ItemKind::ALL.iter().any(|k| in_folder(file, k.folder())) {
        return Err(fail(&"not a file of what it knows"));
    }
    let gone = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
    let kind_folder = match kind_folder.canonicalize() {
        Ok(real) => real,
        Err(e) if gone(&e) => return Ok(()),
        Err(e) => return Err(fail(&e)),
    };
    let root = folder.canonicalize().map_err(|e| fail(&e))?;
    if !kind_folder.starts_with(&root) {
        return Err(fail(
            &"it resolves outside the Project workspace's folder; Leon removes only in it",
        ));
    }
    match std::fs::remove_file(kind_folder.join(name)) {
        Err(e) if !gone(&e) => Err(fail(&e)),
        _ => Ok(()),
    }
}

/// The file on disk of `file` of `folder` whose text Leon edits a line of:
/// an item (`projects/<name>.md`, `lessons/….md`…) or a Markdown file
/// under `.agents/skills/`. Links are followed, so a linked file is
/// written through, never replaced; one that resolves outside the folder
/// is refused (PW-14, PW-3).
pub(crate) fn text_path(folder: &Path, file: &str) -> Result<PathBuf, PortError> {
    let fail = |why: String| PortError::new("a Project workspace's file", format!("{file}: {why}"));
    let skill = file
        .strip_prefix(SKILLS)
        .is_some_and(|rest| is_markdown(Path::new(rest)) && !is_machine_path(rest));
    if !skill && !ItemKind::ALL.iter().any(|k| in_folder(file, k.folder())) {
        return Err(fail(format!("not a file of what it knows nor of {SKILLS}")));
    }
    let root = folder.canonicalize().map_err(|e| fail(e.to_string()))?;
    let real = path(folder, file)
        .canonicalize()
        .map_err(|e| fail(e.to_string()))?;
    if real.starts_with(&root) {
        Ok(real)
    } else {
        Err(fail(
            "it resolves outside the Project workspace's folder; Leon writes only in it".to_owned(),
        ))
    }
}

/// Renames profile `from` of `folder` to `to`, both `projects/<name>.md`;
/// refused when `to` exists. A link is renamed itself, still pointing
/// where it did (PW-3).
pub(crate) fn rename_profile(folder: &Path, from: &str, to: &str) -> Result<(), PortError> {
    let fail = |why: &dyn std::fmt::Display| {
        PortError::new("renaming a profile", format!("{from} to {to}: {why}"))
    };
    let profiles = ItemKind::Profile.folder();
    if !in_folder(to, profiles) || !in_folder(from, profiles) {
        return Err(fail(&format!("not a file of {profiles}/")));
    }
    text_path(folder, from)?;
    let target = path(folder, to);
    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(fail(&format!("{to} exists already")));
    }
    std::fs::rename(path(folder, from), target).map_err(|e| fail(&e))
}

/// Whether `file` is a Markdown file right in `kind_folder`.
fn in_folder(file: &str, kind_folder: &str) -> bool {
    file.strip_prefix(kind_folder)
        .and_then(|name| name.strip_prefix('/'))
        .is_some_and(|name| {
            is_markdown(Path::new(name)) && !name.contains(['/', '\\']) && !is_machine_path(name)
        })
}

/// `file`, `/`-separated, in `folder`.
fn path(folder: &Path, file: &str) -> PathBuf {
    file.split('/')
        .fold(folder.to_owned(), |p, part| p.join(part))
}

fn is_markdown(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "md")
}

#[cfg(test)]
mod tests;
