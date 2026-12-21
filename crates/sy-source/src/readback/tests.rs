//! Reading origin back from a workspace, offline.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sy_model::sources::origin::{Origin, stamp};
use sy_model::sources::{FILE, HashCheck, ItemKind, SourcesLock, content_hash, parse};

use super::*;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const TDD: &str = "---\nname: tdd\ndescription: Test first.\n---\nTest first.\n";

fn write(at: &Path, rel: &str, text: &str) {
    let p = at.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A workspace with a skill stamped with its origin, one of the person's own, one that names a
/// repository but no commit, a skills CLI lock, and a submodule.
fn ws() -> (tempfile::TempDir, PathBuf, Context) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    let mut files = BTreeMap::from([("SKILL.md".to_owned(), TDD.as_bytes().to_vec())]);
    let o = Origin::new(
        "https://github.com/acme/skills",
        "skills/tdd",
        Some(SHA),
        "MIT",
    )
    .unwrap();
    stamp(ItemKind::Skill, &mut files, &o);
    write(
        &root,
        "skills/tdd/SKILL.md",
        std::str::from_utf8(&files["SKILL.md"]).unwrap(),
    );
    write(
        &root,
        "skills/mine/SKILL.md",
        "---\nname: mine\ndescription: Mine.\n---\nMine.\n",
    );
    write(
        &root,
        "skills/loose/SKILL.md",
        "---\nname: loose\ndescription: Loose.\nmetadata:\n  source-repository: \"https://github.com/acme/other\"\n---\nLoose.\n",
    );
    write(
        &root,
        "skills-lock.json",
        "{\"version\": 2, \"skills\": {}}\n",
    );
    write(
        &root,
        ".gitmodules",
        "[submodule \"vendor/kit\"]\n\tpath = vendor/kit\n\turl = https://github.com/acme/kit.git\n",
    );
    let cx = Context::new(&root, d.path().join("cache"));
    (d, root, cx)
}

fn lock_after(p: &Proposal) -> SourcesLock {
    let c = p.changes.iter().find(|c| c.path == FILE).unwrap();
    parse(std::str::from_utf8(&c.after).unwrap()).unwrap()
}

#[test]
fn an_item_naming_its_origin_becomes_a_pinned_copy_and_the_rest_is_named() {
    let (_d, root, cx) = ws();
    let plan = scan(&root, &SourcesLock::default(), None, "2026-12-21", &cx).unwrap();
    assert_eq!(plan.found.len(), 1, "{plan:?}");
    let f = &plan.found[0];
    assert_eq!(f.item, "skills/tdd");
    assert_eq!(f.path, "skills/tdd");
    assert_eq!(f.commit, SHA);
    assert_eq!(plan.connected, std::slice::from_ref(&f.source));
    assert!(plan.unknown.contains(&"skills/mine".to_owned()));
    assert_eq!(plan.no_commit, ["skills/loose"]);

    let lock = lock_after(plan.proposal.as_ref().unwrap());
    let s = lock.source(&f.source).unwrap();
    assert_eq!(s.kind, SourceKind::GitRepo);
    assert!(s.muted, "a new source starts muted");
    let e = lock
        .entries
        .iter()
        .find(|e| e.item.source == f.source)
        .unwrap();
    assert_eq!(e.licence, "MIT");
    // The pin is the upstream bytes, so the stamped copy matches it.
    let up = tempfile::tempdir().unwrap();
    write(up.path(), "SKILL.md", TDD);
    assert_eq!(e.hash, content_hash(up.path()).unwrap());
    assert_eq!(e.check(&root).unwrap(), HashCheck::Matches);

    // Other tools' records are named, not read in.
    let kinds: Vec<(SourceKind, &str)> = plan
        .hints
        .iter()
        .map(|h| (h.kind, h.location.as_str()))
        .collect();
    assert!(kinds.contains(&(SourceKind::SkillIndex, "skills-lock.json")));
    assert!(kinds.contains(&(SourceKind::GitRepo, "https://github.com/acme/kit.git")));
}

#[test]
fn scanning_again_finds_nothing_new() {
    let (_d, root, cx) = ws();
    let first = scan(&root, &SourcesLock::default(), None, "2026-12-21", &cx).unwrap();
    let p = first.proposal.as_ref().unwrap();
    let lock = lock_after(p);
    std::fs::write(root.join(FILE), &p.changes[0].after).unwrap();
    let again = scan(&root, &lock, None, "2026-12-22", &cx).unwrap();
    assert!(again.found.is_empty());
    assert!(again.connected.is_empty());
    assert!(again.proposal.is_none(), "{:?}", again.proposal);
}

#[test]
fn an_item_from_a_connected_repository_joins_that_source() {
    let (_d, root, cx) = ws();
    let (lock, s) = crate::connect(
        &SourcesLock::default(),
        SourceKind::GitRepo,
        "https://github.com/acme/skills.git",
        None,
        "2026-12-01",
    )
    .unwrap();
    let plan = scan(&root, &lock, None, "2026-12-21", &cx).unwrap();
    assert!(plan.connected.is_empty());
    assert_eq!(plan.found[0].source, s.id);
}
