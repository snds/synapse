//! L5.5: claims on context items. A lease on an item covers its folder and every file in it, so a
//! write to any of those files counts against the item's lease.

use super::{repo, session, worktree, write};
use crate::contend;
use crate::lease::{self, LeaseMode, LeaseTarget};
use crate::registry::{self, Store};
use crate::score;

const SKILL: &str = "03-skills/figma-use";

fn skill() -> LeaseTarget {
    LeaseTarget::item("skill", SKILL)
}

#[test]
fn an_item_covers_its_folder_and_files() {
    let s = skill();
    assert!(s.covers("03-skills/figma-use"));
    assert!(s.covers("03-skills/figma-use/SKILL.md"));
    assert!(s.covers("03-skills/figma-use/reference/api.md"));
    assert!(s.covers("03-skills/figma-use/"));
    assert!(!s.covers("03-skills/figma-use-two/SKILL.md"), "a sibling");
    // A path naming a folder that holds the item reaches into it too (a review wants a folder).
    assert!(s.covers("03-skills"));
    assert!(!s.covers("03-skill"));
    // An item that is one file covers only that file.
    let note = LeaseTarget::item("knowledge", "08-knowledge/tokens.md");
    assert!(note.covers("08-knowledge/tokens.md"));
    assert!(!note.covers("08-knowledge/tokens.md.bak"));
    // A source that is one skill is the whole tree.
    assert!(LeaseTarget::item("skill", ".").covers("anything/at/all.md"));
    // A branch covers no file.
    assert!(!LeaseTarget::branch("main").covers("03-skills/figma-use/SKILL.md"));

    // Item against item: either inside the other.
    assert!(s.overlaps(&LeaseTarget::item("skill", "03-skills/figma-use/SKILL.md")));
    assert!(LeaseTarget::item("rule", "03-skills/figma-use/SKILL.md").overlaps(&s));
    assert!(!s.overlaps(&LeaseTarget::item("skill", "03-skills/qa")));
    // Item against pattern: a pattern that reaches a file inside the folder.
    assert!(s.overlaps(&LeaseTarget::pattern("03-skills/**/SKILL.md")));
    assert!(LeaseTarget::pattern("03-skills/*/reference/*.md").overlaps(&s));
    assert!(LeaseTarget::pattern("**/*.md").overlaps(&s));
    assert!(!s.overlaps(&LeaseTarget::pattern("08-knowledge/**")));
    assert!(!s.overlaps(&LeaseTarget::pattern("03-skills/qa/**")));
    assert!(!s.overlaps(&LeaseTarget::pattern("03-skills/*.md")));
}

#[test]
fn a_lease_on_an_item_clashes_with_one_on_a_file_inside_it() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &worktree(&clone, d.path(), "one"), "a");
    let b = session(&store, &worktree(&clone, d.path(), "two"), "b");

    assert!(
        lease::grant(&store, &a, &skill(), LeaseMode::Exclusive, 300)
            .unwrap()
            .lease
            .is_some()
    );
    let inside = LeaseTarget::item("reference", "03-skills/figma-use/reference/api.md");
    let g = lease::grant(&store, &b, &inside, LeaseMode::Exclusive, 300).unwrap();
    assert!(g.lease.is_none());
    assert_eq!(g.conflicts.len(), 1);
    assert_eq!(g.conflicts[0].lease.holder.session, "a");
    // A sibling skill is free.
    let other = LeaseTarget::item("skill", "03-skills/figma-use-two");
    assert!(
        lease::grant(&store, &b, &other, LeaseMode::Exclusive, 300)
            .unwrap()
            .lease
            .is_some()
    );
    // Shared leases on the item and a file inside sit together.
    let note = LeaseTarget::item("knowledge", "08-knowledge/x");
    let inner = LeaseTarget::item("knowledge", "08-knowledge/x/y.md");
    assert!(
        lease::grant(&store, &a, &note, LeaseMode::Shared, 60)
            .unwrap()
            .lease
            .is_some()
    );
    assert!(
        lease::grant(&store, &b, &inner, LeaseMode::Shared, 60)
            .unwrap()
            .lease
            .is_some()
    );
}

#[test]
fn a_write_to_any_file_in_a_claimed_item_counts_against_its_lease() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &worktree(&clone, d.path(), "one"), "a");
    let b = session(&store, &worktree(&clone, d.path(), "two"), "b");
    // A person is with a, which holds the skill; b is alone.
    registry::heartbeat(&store, &a, true).unwrap();
    contend::take(&store, &a, &skill(), LeaseMode::Exclusive, 300).unwrap();

    for file in [
        "03-skills/figma-use/SKILL.md",
        "03-skills/figma-use/reference/api.md",
        "03-skills/figma-use/scripts/new.py",
    ] {
        let v = score::check_paths(&store, &b, &[file.to_owned()]).unwrap();
        assert_eq!(v.paused.len(), 1, "{file}: {v:?}");
        assert_eq!(v.paused[0].holder, "a");
        assert_eq!(v.paused[0].path, file);
    }
    let v =
        score::check_paths(&store, &b, &["03-skills/figma-use-two/SKILL.md".to_owned()]).unwrap();
    assert!(v.paused.is_empty(), "a sibling isn't covered: {v:?}");

    // The holder's review wants the item's folder and continues there.
    let v = contend::review(&store, &a).unwrap();
    assert_eq!(v.allowed, [SKILL]);
    assert!(v.notices.is_empty(), "{v:?}");
    // b edits a file inside the skill anyway (an app that can't be paused). Its review pauses it,
    // and a's review of the whole item now sees b there.
    let two = store.read().unwrap().session(&b).unwrap().worktree.clone();
    write(
        std::path::Path::new(&two),
        "03-skills/figma-use/reference/api.md",
        "b's edit\n",
    );
    let v = contend::review(&store, &b).unwrap();
    assert_eq!(v.paused.len(), 1, "{v:?}");
    assert_eq!(v.paused[0].path, "03-skills/figma-use/reference/api.md");
    let v = contend::review(&store, &a).unwrap();
    assert_eq!(v.allowed, [SKILL]);
    assert!(
        v.notices
            .iter()
            .any(|n| n.contains("b's writes there are paused")),
        "{v:?}"
    );

    // With no session in the worktree, the commit guard says the item's lease on a staged file.
    let g = contend::guard(
        &store,
        &clone,
        &["03-skills/figma-use/reference/api.md".to_owned()],
    )
    .unwrap();
    assert!(g.session.is_none() && !g.blocks(), "{g:?}");
    assert!(g.notices[0].contains("skill 03-skills/figma-use"), "{g:?}");
}
