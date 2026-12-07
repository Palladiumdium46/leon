//! What a Project workspace knows, read, written and removed on disk.

use std::path::Path;

use leon_core::ports::WorkspaceFiles;
use leon_domain::{Item, ItemKind, Profile, Section, Unreadable};

use crate::WorkspaceToml;

/// A Project workspace's folder holding one file of each kind, one with
/// a header field Leon does not know, and one it cannot read.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/known-v1");

/// A copy of the fixture's folder, written to.
fn copy() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for kind in ItemKind::ALL {
        let to = dir.path().join(kind.folder());
        std::fs::create_dir_all(&to).unwrap();
        let from = Path::new(FIXTURE).join(kind.folder());
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
    std::fs::create_dir_all(dir.path().join(".leon")).unwrap();
    std::fs::copy(
        Path::new(FIXTURE).join(".leon/workspace.toml"),
        dir.path().join(".leon/workspace.toml"),
    )
    .unwrap();
    dir
}

#[test]
fn each_kind_is_read_and_a_bad_file_reported() {
    let read = WorkspaceToml.read(Path::new(FIXTURE)).unwrap().unwrap();
    let files: Vec<(&str, ItemKind)> = read
        .items
        .iter()
        .map(|i| (i.file.as_str(), i.kind))
        .collect();
    assert_eq!(
        files,
        [
            ("projects/atlas.md", ItemKind::Profile),
            (
                "lessons/2026-12-05-start-the-local-database-before-the-tests.md",
                ItemKind::Lesson
            ),
            (
                "decisions/2026-12-04-results-are-final-once-published.md",
                ItemKind::Decision
            ),
            ("features/2026-12-03-match-results.md", ItemKind::Feature),
            (
                "records/2026-12-04-retry-time-released.md",
                ItemKind::Record
            ),
        ]
    );
    assert_eq!(
        read.unreadable,
        [Unreadable {
            file: "lessons/2026-12-06-no-header.md".to_owned(),
            why: "it has no header".to_owned(),
            bytes: std::fs::read(Path::new(FIXTURE).join("lessons/2026-12-06-no-header.md")).ok(),
        }]
    );

    let lesson = &read.items[1];
    assert_eq!(lesson.about.as_deref(), Some("atlas"));
    assert_eq!(lesson.date.as_deref(), Some("2026-12-05"));
    assert_eq!(
        lesson.source.as_deref(),
        Some("user, flow \"Retry time on the alert\"")
    );
    assert_eq!(lesson.status.as_deref(), Some("kept"));
    assert_eq!(lesson.line, "Start the local database before the tests.");
    assert!(lesson.detail.starts_with("Why: the tests read its schema"));
    assert_eq!(
        read.items[3].other,
        [("reviewer".to_owned(), "hermes".to_owned())]
    );

    let atlas = read.profile("atlas").unwrap();
    let profile = Profile::of(atlas);
    assert_eq!(profile.what, "Match results API.");
    assert_eq!(
        profile.uses.as_deref(),
        Some("stats, mercury, hermes (worker/results.py).")
    );
    assert_eq!(
        profile.section(Section::Runs),
        Some("production from main, staging from staging")
    );
    assert_eq!(
        profile
            .sections
            .iter()
            .map(|(t, _)| t.as_str())
            .collect::<Vec<_>>(),
        Section::ALL.map(Section::title)
    );
}

/// Each file comes back as it was, an unknown header field included,
/// written through the port; a profile through its sections too.
#[test]
fn each_kind_round_trips() {
    let dir = copy();
    let read = WorkspaceToml.read(dir.path()).unwrap().unwrap();
    for item in &read.items {
        let text = std::fs::read_to_string(Path::new(FIXTURE).join(&item.file)).unwrap();
        assert_eq!(item.render(), text, "{}", item.file);
        let mut again = item.clone();
        if item.kind == ItemKind::Profile {
            Profile::of(item).write_into(&mut again);
        }
        WorkspaceToml.write_item(dir.path(), &again).unwrap();
    }
    let again = WorkspaceToml.read(dir.path()).unwrap().unwrap();
    assert_eq!(again.items, read.items);
}

#[test]
fn an_item_is_written_only_in_its_kinds_folder() {
    let dir = tempfile::tempdir().unwrap();
    let item = |file: &str| Item {
        file: file.into(),
        ..Item::parse("lessons/a.md", "---\nkind: lesson\n---\nA line.\n").unwrap()
    };
    for bad in [
        "projects/a.md",
        "lessons/../a.md",
        "lessons/sub/a.md",
        "lessons/",
    ] {
        assert!(
            WorkspaceToml.write_item(dir.path(), &item(bad)).is_err(),
            "{bad}"
        );
    }
    WorkspaceToml
        .write_item(dir.path(), &item("lessons/a.md"))
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.path().join("lessons/a.md")).unwrap(),
        "---\nkind: lesson\n---\nA line.\n"
    );
}

/// An item is removed, a skill read and written, only inside what the
/// Project workspace keeps (PW-14).
#[test]
fn an_item_is_removed_and_a_skill_written_only_in_their_place() {
    let dir = tempfile::tempdir().unwrap();
    let lesson = Item::parse("lessons/a.md", "---\nkind: lesson\n---\nA line.\n").unwrap();
    WorkspaceToml.write_item(dir.path(), &lesson).unwrap();
    for bad in ["AGENTS.md", "lessons/../AGENTS.md", ".leon/workspace.toml"] {
        assert!(WorkspaceToml.remove_item(dir.path(), bad).is_err(), "{bad}");
    }
    WorkspaceToml
        .remove_item(dir.path(), "lessons/a.md")
        .unwrap();
    assert!(!dir.path().join("lessons/a.md").exists());
    // Gone already: nothing to do.
    WorkspaceToml
        .remove_item(dir.path(), "lessons/a.md")
        .unwrap();

    let skill = ".agents/skills/release/SKILL.md";
    std::fs::create_dir_all(dir.path().join(".agents/skills/release")).unwrap();
    std::fs::write(dir.path().join(skill), "Tag it.\r\n").unwrap();
    WorkspaceToml
        .write_text(dir.path(), skill, "Tag it.\r\nOnce.\r\n")
        .unwrap();
    assert_eq!(
        WorkspaceToml.read_text(dir.path(), skill).unwrap(),
        "Tag it.\r\nOnce.\r\n"
    );
    std::fs::create_dir_all(dir.path().join("projects")).unwrap();
    std::fs::write(dir.path().join("projects/atlas.md"), "x").unwrap();
    assert_eq!(
        WorkspaceToml
            .read_text(dir.path(), "projects/atlas.md")
            .unwrap(),
        "x"
    );
    for bad in [
        "AGENTS.md",
        ".agents/skills/../../AGENTS.md",
        ".agents/skills/a.txt",
        "notes/a.md",
        "projects/../AGENTS.md",
    ] {
        assert!(
            WorkspaceToml.write_text(dir.path(), bad, "x").is_err(),
            "{bad}"
        );
        assert!(WorkspaceToml.read_text(dir.path(), bad).is_err(), "{bad}");
    }
}

/// A profile is renamed in `projects/`, never over one that exists, and
/// nothing else is renamed (PW-3).
#[test]
fn a_profile_is_renamed_only_to_a_free_name() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("projects")).unwrap();
    std::fs::write(dir.path().join("projects/atlas.md"), "atlas\r\n").unwrap();
    std::fs::write(dir.path().join("projects/stats.md"), "stats").unwrap();
    let refused = WorkspaceToml
        .rename_profile(dir.path(), "projects/atlas.md", "projects/stats.md")
        .unwrap_err();
    assert!(refused.to_string().contains("exists already"), "{refused}");
    for (from, to) in [
        ("projects/atlas.md", "lessons/atlas.md"),
        ("projects/atlas.md", "projects/../atlas.md"),
    ] {
        assert!(
            WorkspaceToml.rename_profile(dir.path(), from, to).is_err(),
            "{to}"
        );
    }
    WorkspaceToml
        .rename_profile(dir.path(), "projects/atlas.md", "projects/results.md")
        .unwrap();
    assert!(!dir.path().join("projects/atlas.md").exists());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("projects/results.md")).unwrap(),
        "atlas\r\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("projects/stats.md")).unwrap(),
        "stats"
    );
}

/// A link to a file, made where the system lets this run make one:
/// `false` when it does not (Windows without the right).
fn link(target: &Path, at: &Path) -> bool {
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, at);
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(target, at);
    made.is_ok()
}

/// A skill linked from outside the folder is refused, the file outside
/// left as it was; one linked from inside is written through its link,
/// which stays a link (PW-14).
#[test]
fn a_linked_skill_is_written_through_and_only_inside() {
    let dir = tempfile::tempdir().unwrap();
    let (folder, outside) = (dir.path().join("league"), dir.path().join("shared.md"));
    std::fs::create_dir_all(folder.join(".agents/skills/release")).unwrap();
    std::fs::create_dir_all(folder.join("notes")).unwrap();
    std::fs::write(&outside, "Shared.\n").unwrap();
    let inside = folder.join("notes/release.md");
    std::fs::write(&inside, "Tag it.\n").unwrap();
    let (out_link, in_link) = (
        ".agents/skills/release/SKILL.md",
        ".agents/skills/release/more.md",
    );
    if !link(&outside, &folder.join(out_link)) || !link(&inside, &folder.join(in_link)) {
        // This system does not let the test make a link.
        return;
    }
    let refused = WorkspaceToml
        .write_text(&folder, out_link, "x")
        .unwrap_err();
    assert!(refused.to_string().contains("outside"), "{refused}");
    assert!(WorkspaceToml.read_text(&folder, out_link).is_err());
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "Shared.\n");

    WorkspaceToml
        .write_text(&folder, in_link, "Tag it.\nOnce.\n")
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&inside).unwrap(),
        "Tag it.\nOnce.\n"
    );
    let kept = std::fs::symlink_metadata(folder.join(in_link)).unwrap();
    assert!(kept.file_type().is_symlink());
}

/// A link to a folder: a symbolic one, or on Windows a junction, which
/// needs no right; `false` when the system does not let this run make it.
fn link_folder(target: &Path, at: &Path) -> bool {
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, at).is_ok();
    #[cfg(windows)]
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(at)
        .arg(target)
        .output()
        .is_ok_and(|o| o.status.success());
    made
}

/// Through a kind's folder linked from outside, nothing is removed; an
/// item that is a link is removed itself, what it points to kept (PW-20).
#[test]
fn an_item_is_removed_only_inside_never_through_a_link() {
    let dir = tempfile::tempdir().unwrap();
    let (folder, elsewhere) = (dir.path().join("league"), dir.path().join("elsewhere"));
    std::fs::create_dir_all(elsewhere.join("lessons")).unwrap();
    std::fs::create_dir_all(folder.join("records")).unwrap();
    std::fs::write(elsewhere.join("lessons/a.md"), "Theirs.\n").unwrap();
    assert!(
        link_folder(&elsewhere.join("lessons"), &folder.join("lessons")),
        "a folder link (a junction on Windows) could not be made"
    );
    let refused = WorkspaceToml
        .remove_item(&folder, "lessons/a.md")
        .unwrap_err();
    assert!(refused.to_string().contains("outside"), "{refused}");
    assert_eq!(
        std::fs::read_to_string(elsewhere.join("lessons/a.md")).unwrap(),
        "Theirs.\n"
    );

    let target = elsewhere.join("b.md");
    std::fs::write(&target, "Kept.\n").unwrap();
    if !link(&target, &folder.join("records/b.md")) {
        // This system does not let the test make a file link.
        return;
    }
    WorkspaceToml.remove_item(&folder, "records/b.md").unwrap();
    assert!(std::fs::symlink_metadata(folder.join("records/b.md")).is_err());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "Kept.\n");
}
