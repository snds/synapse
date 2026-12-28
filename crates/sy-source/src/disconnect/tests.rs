//! Disconnect and fetch-again, from a local folder source, offline.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sy_model::sources::{
    FILE, ItemKind, ItemRef, LockEntry, Mode, Preference, Source, SourceKind, SourcesLock, State,
    content_hash, hash_pin, parse,
};

use super::*;

struct Ws {
    _d: tempfile::TempDir,
    root: PathBuf,
    cx: Context,
}

fn write(at: &Path, rel: &str, text: &str) {
    let p = at.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn entry(path: &str, kind: ItemKind, mode: Mode, hash: String, copy: Option<&str>) -> LockEntry {
    LockEntry {
        item: ItemRef {
            source: "up".to_owned(),
            path: path.to_owned(),
            kind: Some(kind),
            name: None,
        },
        kind,
        commit: None,
        version: Some(hash_pin(&hash)),
        hash,
        licence: "MIT".to_owned(),
        adopted: "2026-12-01".to_owned(),
        mode,
        path: copy.map(str::to_owned),
        combined_from: None,
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    }
}

/// A workspace with one copied skill from `up` (a local folder), one linked skill, and one
/// linked rule; plus a preference naming an item of `up` and one of the workspace.
fn ws() -> Ws {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    let up = d.path().join("up");
    write(
        &up,
        "skills/tdd/SKILL.md",
        "---\nname: tdd\ndescription: Test first.\n---\nTest first.\n",
    );
    write(
        &up,
        "skills/plan/SKILL.md",
        "---\nname: plan\ndescription: Plan it.\n---\nPlan it.\n",
    );
    write(&up, "skills/plan/notes.md", "More.\n");
    write(
        &root,
        "skills/tdd/SKILL.md",
        "---\nname: tdd\ndescription: Test first.\n---\nTest first.\n",
    );
    write(&root, "skills/mine/SKILL.md", "Mine.\n");
    let source = |id: &str, kind, location: &str, rank| Source {
        id: id.to_owned(),
        kind,
        location: location.to_owned(),
        git_ref: None,
        enabled: true,
        muted: false,
        rank,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    };
    let lock = SourcesLock {
        sources: vec![
            source("me", SourceKind::Workspace, ".", 1),
            source("up", SourceKind::GitRepo, &up.to_string_lossy(), 2),
        ],
        prefer: vec![Preference {
            items: vec![
                ItemRef {
                    source: "up".into(),
                    path: "skills/plan".into(),
                    kind: None,
                    name: None,
                },
                ItemRef {
                    source: "me".into(),
                    path: "skills/mine".into(),
                    kind: None,
                    name: None,
                },
            ],
            note: None,
        }],
        entries: vec![
            entry(
                "skills/tdd",
                ItemKind::Skill,
                Mode::Copy,
                content_hash(&root.join("skills/tdd")).unwrap(),
                Some("skills/tdd"),
            ),
            entry(
                "skills/plan",
                ItemKind::Skill,
                Mode::Link,
                content_hash(&up.join("skills/plan")).unwrap(),
                None,
            ),
        ],
        ..SourcesLock::default()
    };
    std::fs::write(root.join(FILE), lock.to_text()).unwrap();
    let cx = Context::new(&root, d.path().join("cache"));
    Ws { _d: d, root, cx }
}

fn lock(root: &Path) -> SourcesLock {
    parse(&std::fs::read_to_string(root.join(FILE)).unwrap()).unwrap()
}

fn get(l: &SourcesLock, path: &str) -> LockEntry {
    l.entries
        .iter()
        .find(|e| e.item.path == path)
        .unwrap()
        .clone()
}

#[test]
fn ask_counts_copies_and_links() {
    let w = ws();
    let a = ask(&lock(&w.root), "up").unwrap();
    assert_eq!(a.copied, ["skills/tdd"]);
    assert_eq!(a.linked, ["skills/plan"]);
    assert!(ask(&lock(&w.root), "gone").is_err());
}

#[test]
fn snapshot_copies_links_in_at_their_pins_and_detaches_everything() {
    let w = ws();
    let plan = disconnect(
        &w.root,
        &lock(&w.root),
        "up",
        Linked::Snapshot,
        None,
        "2026-12-21",
        &w.cx,
    )
    .unwrap();
    assert_eq!(plan.detached, ["skills/tdd"]);
    assert_eq!(
        plan.snapshotted,
        [("skills/plan".to_owned(), "skills/plan".to_owned())]
    );
    assert!(plan.kept.is_empty());
    sy_write::apply(&w.root, &plan.proposal, Duration::ZERO).unwrap();

    assert_eq!(
        std::fs::read_to_string(w.root.join("skills/plan/notes.md")).unwrap(),
        "More.\n"
    );
    let l = lock(&w.root);
    assert!(l.source("up").is_none());
    assert!(l.prefer.is_empty(), "a preference left with one item goes");
    let plan_e = get(&l, "skills/plan");
    assert_eq!(
        (plan_e.mode, plan_e.path.as_deref()),
        (Mode::Copy, Some("skills/plan"))
    );
    assert_eq!(plan_e.detached.as_deref(), Some("2026-12-21"));
    // The snapshot matches its pin, so the drift audit has nothing to say about its bytes.
    assert_eq!(
        plan_e.check(&w.root).unwrap(),
        sy_model::sources::HashCheck::Matches
    );
    let tdd = get(&l, "skills/tdd");
    assert_eq!(
        (tdd.mode, tdd.detached.as_deref()),
        (Mode::Copy, Some("2026-12-21"))
    );
    assert!(
        w.root.join("skills/tdd/SKILL.md").exists(),
        "a copy never moves"
    );
}

#[test]
fn archive_marks_links_archived_and_keeps_their_pins() {
    let w = ws();
    let plan = disconnect(
        &w.root,
        &lock(&w.root),
        "up",
        Linked::Archive,
        None,
        "2026-12-21",
        &w.cx,
    )
    .unwrap();
    assert_eq!(plan.archived, ["skills/plan"]);
    sy_write::apply(&w.root, &plan.proposal, Duration::ZERO).unwrap();
    let e = get(&lock(&w.root), "skills/plan");
    assert_eq!((e.mode, e.state), (Mode::Link, Some(State::Archived)));
    assert!(!w.root.join("skills/plan").exists());
}

#[test]
fn a_snapshot_that_cant_be_made_stays_linked_and_says_why() {
    let w = ws();
    // Upstream changed since the pin, and a folder isn't git, so the pinned bytes are gone.
    let up = PathBuf::from(&lock(&w.root).source("up").unwrap().location);
    std::fs::write(up.join("skills/plan/notes.md"), "Changed.\n").unwrap();
    let plan = disconnect(
        &w.root,
        &lock(&w.root),
        "up",
        Linked::Snapshot,
        None,
        "2026-12-21",
        &w.cx,
    )
    .unwrap();
    assert!(plan.snapshotted.is_empty());
    assert_eq!(plan.kept.len(), 1);
    assert!(
        plan.kept[0].why.contains("not the pinned"),
        "{}",
        plan.kept[0].why
    );
    assert!(plan.proposal.why.contains("skills/plan stays linked"));
    sy_write::apply(&w.root, &plan.proposal, Duration::ZERO).unwrap();
    let e = get(&lock(&w.root), "skills/plan");
    assert_eq!(
        (e.mode, e.detached.as_deref()),
        (Mode::Link, Some("2026-12-21"))
    );
}

#[test]
fn the_workspace_itself_cant_be_disconnected() {
    let w = ws();
    let err = disconnect(
        &w.root,
        &lock(&w.root),
        "me",
        Linked::Snapshot,
        None,
        "2026-12-21",
        &w.cx,
    )
    .unwrap_err();
    assert!(err.contains("this workspace itself"));
}

#[test]
fn a_tombstone_is_fetched_again_at_its_pin() {
    let w = ws();
    let item = sy_write::lifecycle::Item {
        source: "up",
        path: "skills/tdd",
    };
    let p = sy_write::lifecycle::purge(&w.root, &lock(&w.root), item, "2026-12-21").unwrap();
    sy_write::apply(&w.root, &p, Duration::ZERO).unwrap();
    assert!(!w.root.join("skills/tdd/SKILL.md").exists());
    // The copy in the workspace was the pin, and upstream still holds the same bytes.
    let p = refetch(&w.root, &lock(&w.root), "up", "skills/tdd", &w.cx).unwrap();
    assert_eq!(p.title, "Fetch tdd again");
    sy_write::apply(&w.root, &p, Duration::ZERO).unwrap();
    let e = get(&lock(&w.root), "skills/tdd");
    assert_eq!((e.state, e.since.as_deref()), (None, None));
    assert_eq!(
        e.check(&w.root).unwrap(),
        sy_model::sources::HashCheck::Matches
    );

    // Only a tombstone is fetched again.
    let again = refetch(&w.root, &lock(&w.root), "up", "skills/tdd", &w.cx).unwrap_err();
    assert!(again.contains("isn't deleted"));
}

#[test]
fn a_tombstone_whose_source_is_gone_asks_to_connect_it_first() {
    let w = ws();
    let item = sy_write::lifecycle::Item {
        source: "up",
        path: "skills/tdd",
    };
    let p = sy_write::lifecycle::purge(&w.root, &lock(&w.root), item, "2026-12-21").unwrap();
    sy_write::apply(&w.root, &p, Duration::ZERO).unwrap();
    let plan = disconnect(
        &w.root,
        &lock(&w.root),
        "up",
        Linked::Archive,
        None,
        "2026-12-22",
        &w.cx,
    )
    .unwrap();
    sy_write::apply(&w.root, &plan.proposal, Duration::ZERO).unwrap();
    let err = refetch(&w.root, &lock(&w.root), "up", "skills/tdd", &w.cx).unwrap_err();
    assert!(err.contains("Connect it again"), "{err}");
}
