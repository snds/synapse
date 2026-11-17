//! L5.6: scoring and pausing. A lease counts as wanting its target; the score decides who yields;
//! a holder on another device can't be paused; the commit guard finds the committing session.

use super::{repo, session, worktree, write};
use crate::contend;
use crate::lease::{self, LeaseMode, LeaseTarget, Received};
use crate::registry::{self, Store};
use crate::score;

const SKILL: &str = "03-skills/figma-use/SKILL.md";

fn skill() -> LeaseTarget {
    LeaseTarget::item("skill", SKILL)
}

#[test]
fn a_refused_lease_comes_back_scored() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &worktree(&clone, d.path(), "one"), "a");
    let b = session(&store, &worktree(&clone, d.path(), "two"), "b");
    registry::heartbeat(&store, &b, true).unwrap();

    let t = contend::take(&store, &a, &skill(), LeaseMode::Exclusive, 300).unwrap();
    assert!(t.lease.is_some() && t.contests.is_empty());
    let t = contend::take(&store, &b, &skill(), LeaseMode::Exclusive, 300).unwrap();
    assert!(t.lease.is_none());
    assert_eq!(t.contests.len(), 1);
    let c = &t.contests[0];
    assert_eq!(c.holder, "a");
    assert!(c.asker_continues, "{}", c.verdict);
    assert!(
        c.verdict.starts_with("b continues on someone is there"),
        "{}",
        c.verdict
    );
    // Shared leases sit together: nothing to score.
    let s = LeaseTarget::item("rule", "rules/a.md");
    assert!(
        contend::take(&store, &a, &s, LeaseMode::Shared, 60)
            .unwrap()
            .lease
            .is_some()
    );
    assert!(
        contend::take(&store, &b, &s, LeaseMode::Shared, 60)
            .unwrap()
            .lease
            .is_some()
    );
}

#[test]
fn an_exclusive_lease_makes_its_holder_a_contender_for_writes() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &worktree(&clone, d.path(), "one"), "a");
    let b = session(&store, &worktree(&clone, d.path(), "two"), "b");
    // a hasn't touched the file; it only holds the lease. A person is with a.
    registry::heartbeat(&store, &a, true).unwrap();
    contend::take(&store, &a, &skill(), LeaseMode::Exclusive, 300).unwrap();

    let v = score::check_paths(&store, &b, &[SKILL.to_owned()]).unwrap();
    assert_eq!(v.paused.len(), 1, "{v:?}");
    assert_eq!(v.paused[0].holder, "a");
    assert!(
        v.paused[0]
            .why
            .starts_with("a continues on someone is there")
    );
    // A pattern lease covers the files it matches.
    let v = score::check_paths(&store, &b, &["03-skills/other/SKILL.md".to_owned()]).unwrap();
    assert!(v.paused.is_empty(), "not covered: {v:?}");
    contend::take(
        &store,
        &a,
        &LeaseTarget::pattern("03-skills/**"),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap();
    let v = score::check_paths(&store, &b, &["03-skills/other/SKILL.md".to_owned()]).unwrap();
    assert_eq!(v.paused.len(), 1, "{v:?}");

    // The holder's own review: it wants the skill it leased and continues there.
    let v = contend::review(&store, &a).unwrap();
    assert_eq!(v.allowed, [SKILL]);
    assert!(v.notices.is_empty(), "nobody else wants it yet: {v:?}");
    // b's review: it wants nothing yet.
    assert!(contend::review(&store, &b).unwrap().allowed.is_empty());
    // b writes the file anyway (an app that can't be paused): now its review pauses it.
    write(&worktree_of(&store, &b), SKILL, "b's edit\n");
    let v = contend::review(&store, &b).unwrap();
    assert_eq!(v.paused[0].path, SKILL, "{v:?}");
    let v = contend::review(&store, &a).unwrap();
    assert!(
        v.notices[0].contains("b's writes there are paused"),
        "{v:?}"
    );
}

fn worktree_of(store: &Store, id: &str) -> std::path::PathBuf {
    store
        .read()
        .unwrap()
        .session(id)
        .unwrap()
        .worktree
        .clone()
        .into()
}

#[test]
fn a_lease_on_another_device_cant_be_paused_and_contested_pairs_are_scored() {
    let (d, clone) = repo();
    let two = worktree(&clone, d.path(), "two");
    let (ra, rb) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a_hub, b_hub) = (Store::at(ra.path()), Store::at(rb.path()));
    let a = session(&a_hub, &clone, "a");
    let b = session(&b_hub, &two, "b");
    let (key, public) = lease::device_key(&a_hub).unwrap();
    lease::trust(&b_hub, &a_hub.device().unwrap(), &key, &public).unwrap();
    let repo = b_hub.read().unwrap().session(&b).unwrap().repo.clone();

    let theirs = lease::grant(&a_hub, &a, &skill(), LeaseMode::Exclusive, 300)
        .unwrap()
        .lease
        .unwrap()
        .lease;
    assert!(matches!(
        lease::receive(&b_hub, &theirs, &repo).unwrap(),
        Received::Accepted { .. }
    ));
    // Nobody is with b: the session out of reach continues.
    let v = score::check_paths(&b_hub, &b, &[SKILL.to_owned()]).unwrap();
    assert_eq!(v.paused.len(), 1, "{v:?}");
    assert_eq!(v.paused[0].holder, "a");
    assert!(
        v.paused[0].why.contains("can't be paused"),
        "{}",
        v.paused[0].why
    );
    // A person is with b: b continues, and is told a may still change it.
    registry::heartbeat(&b_hub, &b, true).unwrap();
    let v = score::check_paths(&b_hub, &b, &[SKILL.to_owned()]).unwrap();
    assert!(v.paused.is_empty(), "{v:?}");
    assert!(v.notices[0].contains("on another device"), "{v:?}");

    // b's hub had granted b the same skill before hearing of a's: contested, and scored.
    let c = tempfile::tempdir().unwrap();
    let c_hub = Store::at(c.path());
    let cs = session(&c_hub, &two, "c");
    registry::heartbeat(&c_hub, &cs, true).unwrap();
    lease::trust(&c_hub, &a_hub.device().unwrap(), &key, &public).unwrap();
    lease::grant(&c_hub, &cs, &skill(), LeaseMode::Exclusive, 300).unwrap();
    let crepo = c_hub.read().unwrap().session(&cs).unwrap().repo.clone();
    lease::receive(&c_hub, &theirs, &crepo).unwrap();
    let pairs = contend::contested(&c_hub).unwrap();
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    assert_eq!(pairs[0].continues, "c", "{}", pairs[0].verdict);
    assert!(
        pairs[0].verdict.contains("someone is there"),
        "{}",
        pairs[0].verdict
    );
}

#[test]
fn the_guard_checks_the_committing_session_and_only_warns_without_one() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let one = worktree(&clone, d.path(), "one");
    let two = worktree(&clone, d.path(), "two");
    let a = session(&store, &one, "a");
    registry::heartbeat(&store, &a, true).unwrap();
    contend::take(&store, &a, &skill(), LeaseMode::Exclusive, 300).unwrap();
    let staged = [SKILL.to_owned()];

    // Nobody registered in two: the commit goes on, with a notice.
    let g = contend::guard(&store, &two, &staged).unwrap();
    assert!(g.session.is_none() && !g.blocks());
    assert!(g.notices[0].contains("a holds a lease on it"), "{g:?}");

    // b is registered in two and scores lower: its commit stops.
    let b = session(&store, &two, "b");
    let g = contend::guard(&store, &two, &staged).unwrap();
    assert_eq!(g.session.as_deref(), Some(b.as_str()));
    assert!(g.blocks(), "{g:?}");
    // a's own commit goes through.
    assert!(!contend::guard(&store, &one, &staged).unwrap().blocks());
    // Nothing staged: nothing to check.
    assert!(!contend::guard(&store, &two, &[]).unwrap().blocks());
}
