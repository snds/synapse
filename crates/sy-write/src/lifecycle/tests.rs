//! The lifecycle steps: each one proposal, applied and undone exactly, with the lock moving to
//! version 2 only once a state is used.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sy_model::sources::{FILE, SourcesLock, parse};

use super::*;
use crate::{apply, undo};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const HASH: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

struct Ws {
    _d: tempfile::TempDir,
    root: PathBuf,
}

/// A workspace with one copied skill (a folder with a script) and one linked rule.
fn ws() -> Ws {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().to_path_buf();
    std::fs::create_dir_all(root.join("skills/tdd/scripts")).unwrap();
    std::fs::write(
        root.join("skills/tdd/SKILL.md"),
        "---\nname: tdd\n---\nTest first.\n",
    )
    .unwrap();
    std::fs::write(root.join("skills/tdd/scripts/run.sh"), [0xff, 0x00, 0x7f]).unwrap();
    let lock = format!(
        r#"{{"version": 1, "sources": [{{"id": "up", "kind": "git-repo", "location": "https://example.com/up.git", "enabled": true, "muted": false, "rank": 1}}],
 "entries": [
  {{"item": {{"source": "up", "path": "skills/tdd", "name": "tdd"}}, "kind": "skill", "commit": "{COMMIT}", "hash": "{HASH}", "licence": "MIT", "adopted": "2026-12-01", "mode": "copy", "path": "skills/tdd"}},
  {{"item": {{"source": "up", "path": "rules/plain.md"}}, "kind": "rule", "commit": "{COMMIT}", "hash": "{HASH}", "licence": "MIT", "adopted": "2026-12-01", "mode": "link"}}
 ]}}
"#
    );
    std::fs::write(root.join(FILE), lock).unwrap();
    Ws { _d: d, root }
}

fn lock(root: &Path) -> SourcesLock {
    parse(&std::fs::read_to_string(root.join(FILE)).unwrap()).unwrap()
}

fn entry(root: &Path, path: &str) -> LockEntry {
    lock(root)
        .entries
        .into_iter()
        .find(|e| e.item.path == path)
        .unwrap()
}

const TDD: Item = Item {
    source: "up",
    path: "skills/tdd",
};
const RULE: Item = Item {
    source: "up",
    path: "rules/plain.md",
};

fn run(root: &Path, p: &Proposal) -> crate::Applied {
    apply(root, p, Duration::ZERO).unwrap()
}

#[test]
fn park_and_unpark_keep_the_files_and_move_the_lock_to_version_2_and_back() {
    let w = ws();
    let before = std::fs::read(w.root.join(FILE)).unwrap();
    let p = park(&w.root, &lock(&w.root), TDD, "2026-12-21").unwrap();
    assert_eq!(p.title, "Park tdd");
    assert_eq!(p.changes.len(), 1, "only the lock changes");
    run(&w.root, &p);
    let e = entry(&w.root, "skills/tdd");
    assert_eq!(e.state, Some(State::Parked));
    assert_eq!(e.since.as_deref(), Some("2026-12-21"));
    assert!(!e.tracked());
    assert_eq!(lock(&w.root).version, 2);
    assert!(w.root.join("skills/tdd/SKILL.md").exists());

    // Parked twice is refused, with the state named.
    let again = park(&w.root, &lock(&w.root), TDD, "2026-12-21").unwrap_err();
    assert!(again.contains("is parked"), "{again}");

    run(&w.root, &unpark(&w.root, &lock(&w.root), TDD).unwrap());
    let l = lock(&w.root);
    assert_eq!(
        l.entries
            .iter()
            .find(|e| e.item.path == "skills/tdd")
            .unwrap()
            .state,
        None
    );
    // Nothing uses a state now, but the file stays at 2 once it got there.
    assert_eq!(l.version, 2);
    assert_ne!(std::fs::read(w.root.join(FILE)).unwrap(), before);
}

#[test]
fn an_unchanged_version_1_lock_stays_version_1() {
    let w = ws();
    let l = lock(&w.root);
    assert_eq!(l.needed_version(), 1);
    assert!(l.to_text().starts_with("{\n  \"version\": 1,"));
}

#[test]
fn archive_moves_every_file_byte_for_byte_logs_its_origin_and_restores() {
    let w = ws();
    let p = archive(&w.root, &lock(&w.root), TDD, "_archive", "2026-12-21").unwrap();
    let applied = run(&w.root, &p);
    assert!(!w.root.join("skills/tdd").join("SKILL.md").exists());
    assert_eq!(
        std::fs::read(w.root.join("_archive/skills/tdd/scripts/run.sh")).unwrap(),
        [0xff, 0x00, 0x7f]
    );
    let log = std::fs::read_to_string(w.root.join("_archive/ARCHIVE-LOG.md")).unwrap();
    assert!(log.contains("| `_archive/skills/tdd/SKILL.md` | `skills/tdd/SKILL.md` | 2026-12-21 | archived from up/skills/tdd at 0123456789abcdef0123456789abcdef01234567 (MIT) | none |"), "{log}");
    let e = entry(&w.root, "skills/tdd");
    assert_eq!(e.state, Some(State::Archived));
    assert_eq!(e.archived_to.as_deref(), Some("_archive/skills/tdd"));

    // Undo puts everything back exactly.
    undo(&w.root, &applied).unwrap();
    assert!(w.root.join("skills/tdd/SKILL.md").exists());
    assert!(!w.root.join("_archive/skills/tdd/SKILL.md").exists());
    assert_eq!(entry(&w.root, "skills/tdd").state, None);

    // Archive again, then restore.
    run(
        &w.root,
        &archive(&w.root, &lock(&w.root), TDD, "_archive", "2026-12-21").unwrap(),
    );
    run(&w.root, &restore(&w.root, &lock(&w.root), TDD).unwrap());
    assert_eq!(
        std::fs::read(w.root.join("skills/tdd/scripts/run.sh")).unwrap(),
        [0xff, 0x00, 0x7f]
    );
    let e = entry(&w.root, "skills/tdd");
    assert_eq!((e.state, e.archived_to), (None, None));
}

#[test]
fn a_linked_item_changes_only_its_entry() {
    let w = ws();
    let p = archive(&w.root, &lock(&w.root), RULE, "_archive", "2026-12-21").unwrap();
    assert_eq!(p.changes.len(), 1);
    run(&w.root, &p);
    let e = entry(&w.root, "rules/plain.md");
    assert_eq!((e.state, e.archived_to), (Some(State::Archived), None));
    run(
        &w.root,
        &purge(&w.root, &lock(&w.root), RULE, "2026-12-22").unwrap(),
    );
    assert_eq!(entry(&w.root, "rules/plain.md").state, Some(State::Deleted));
}

#[test]
fn purge_leaves_a_tombstone_and_forget_needs_the_name() {
    let w = ws();
    run(
        &w.root,
        &archive(&w.root, &lock(&w.root), TDD, "_archive", "2026-12-21").unwrap(),
    );
    run(
        &w.root,
        &purge(&w.root, &lock(&w.root), TDD, "2026-12-22").unwrap(),
    );
    assert!(
        !w.root.join("_archive/skills/tdd/SKILL.md").exists(),
        "an archived copy goes too"
    );
    assert!(!w.root.join("_archive/skills/tdd/scripts/run.sh").exists());
    assert!(!w.root.join("skills/tdd/SKILL.md").exists());
    let e = entry(&w.root, "skills/tdd");
    assert_eq!(e.state, Some(State::Deleted));
    assert_eq!(e.since.as_deref(), Some("2026-12-22"));
    assert_eq!(e.archived_to, None);
    // The tombstone keeps the pin.
    assert_eq!(
        (e.commit.as_deref(), e.hash.as_str(), e.licence.as_str()),
        (Some(COMMIT), HASH, "MIT")
    );

    // Only a tombstone can be forgotten, and only by its name.
    let early = forget(&w.root, &lock(&w.root), RULE, "plain.md").unwrap_err();
    assert!(early.contains("is active"), "{early}");
    let wrong = forget(&w.root, &lock(&w.root), TDD, "tdd2").unwrap_err();
    assert_eq!(wrong, "type tdd to forget it");
    run(
        &w.root,
        &forget(&w.root, &lock(&w.root), TDD, " TDD ").unwrap(),
    );
    assert!(
        lock(&w.root)
            .entries
            .iter()
            .all(|e| e.item.path != "skills/tdd")
    );
}

#[test]
fn steps_from_the_wrong_state_are_refused() {
    let w = ws();
    let l = lock(&w.root);
    assert!(unpark(&w.root, &l, TDD).unwrap_err().contains("is active"));
    assert!(restore(&w.root, &l, TDD).unwrap_err().contains("is active"));
    let missing = Item {
        source: "up",
        path: "nope",
    };
    assert_eq!(
        park(&w.root, &l, missing, "2026-12-21").unwrap_err(),
        "up/nope isn't adopted"
    );
}

#[test]
fn archive_refuses_when_the_place_is_taken() {
    let w = ws();
    std::fs::create_dir_all(w.root.join("_archive/skills/tdd")).unwrap();
    std::fs::write(w.root.join("_archive/skills/tdd/SKILL.md"), "older\n").unwrap();
    let err = archive(&w.root, &lock(&w.root), TDD, "_archive", "2026-12-21").unwrap_err();
    assert_eq!(err, "_archive/skills/tdd is already there");
}
