use std::path::Path;
use std::process::Command;

use super::*;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn write(dir: &Path, file: &str, text: &str) {
    let p = dir.join(file);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", msg]);
}

const LOG: &str = "| ID | Decision |\n|---|---|\n| D1 <a name=\"d1\"></a> | one |\n";

/// An origin with `main`, a clone of it, and its main checkout. Returns (temp dir, clone).
fn repo() -> (tempfile::TempDir, std::path::PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let origin = d.path().join("origin.git");
    git(
        d.path(),
        &["init", "-q", "--bare", origin.to_str().unwrap()],
    );
    let seed = d.path().join("seed");
    git(d.path(), &["init", "-q", seed.to_str().unwrap()]);
    write(&seed, "a.txt", "a\n");
    write(&seed, "b.txt", "b\n");
    write(&seed, "docs/decisions.md", LOG);
    commit(&seed, "seed");
    git(
        &seed,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(&seed, &["push", "-q", "origin", "main"]);
    let clone = d.path().join("clone");
    git(
        d.path(),
        &[
            "clone",
            "-q",
            origin.to_str().unwrap(),
            clone.to_str().unwrap(),
        ],
    );
    (d, clone)
}

fn worktree(clone: &Path, d: &Path, name: &str) -> std::path::PathBuf {
    let p = d.join(name);
    git(
        clone,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            name,
            p.to_str().unwrap(),
            "origin/main",
        ],
    );
    p
}

#[test]
fn a_quiet_repo_has_one_place_and_nothing_collides() {
    let (_d, clone) = repo();
    let r = check(&clone, &Options::default()).unwrap();
    assert_eq!(r.base, "origin/main");
    assert_eq!(r.places.len(), 1, "{:?}", r.places);
    assert_eq!(r.places[0].name, "main");
    assert!(r.collisions.is_empty());
    assert!(!r.collides());
    assert!(render(&r).contains("✓ Nothing would collide."));
}

#[test]
fn one_file_changed_in_two_worktrees_is_a_collision_committed_or_not() {
    let (d, clone) = repo();
    let one = worktree(&clone, d.path(), "one");
    let two = worktree(&clone, d.path(), "two");
    write(&one, "a.txt", "one\n");
    commit(&one, "one edits a");
    write(&two, "a.txt", "two\n"); // not committed
    write(&two, "b.txt", "two\n");
    let r = check(&clone, &Options::default()).unwrap();
    let same: Vec<_> = r
        .collisions
        .iter()
        .filter(|c| c.kind == "same-file")
        .collect();
    assert_eq!(same.len(), 1, "{:?}", r.collisions);
    assert_eq!(same[0].places, ["one", "two"]);
    assert_eq!(same[0].files, ["a.txt"]);
    assert_eq!(same[0].what, "1 file is changed in one and two.");
    assert!(r.collides());
    let two = r.places.iter().find(|p| p.name == "two").unwrap();
    assert_eq!(two.uncommitted, ["a.txt", "b.txt"]);
    assert_eq!(two.ahead, 0);
}

#[test]
fn a_base_that_moved_under_a_changed_file_is_a_warning() {
    let (d, clone) = repo();
    let one = worktree(&clone, d.path(), "one");
    write(&one, "a.txt", "one\n");
    commit(&one, "one edits a");
    // main moves on a.txt and is pushed.
    write(&clone, "a.txt", "main\n");
    commit(&clone, "main edits a");
    git(&clone, &["push", "-q", "origin", "main"]);
    let r = check(&clone, &Options::default()).unwrap();
    let moved: Vec<_> = r
        .collisions
        .iter()
        .filter(|c| c.kind == "base-moved")
        .collect();
    assert_eq!(moved.len(), 1, "{:?}", r.collisions);
    assert_eq!(moved[0].places, ["one"]);
    assert_eq!(moved[0].files, ["a.txt"]);
    assert_eq!(moved[0].level, "warning");
}

#[test]
fn one_decision_number_added_in_two_places_is_a_collision() {
    let (d, clone) = repo();
    let one = worktree(&clone, d.path(), "one");
    let two = worktree(&clone, d.path(), "two");
    write(
        &one,
        "docs/decisions.md",
        &format!("{LOG}| D2 <a name=\"d2\"></a> | from one |\n"),
    );
    commit(&one, "D2 in one");
    // two adds D2 too, and hasn't committed it.
    write(
        &two,
        "docs/decisions.md",
        &format!("{LOG}| D2 <a name=\"d2\"></a> | from two |\n"),
    );
    let r = check(&clone, &Options::default()).unwrap();
    let n: Vec<_> = r
        .collisions
        .iter()
        .filter(|c| c.kind == "same-number")
        .collect();
    assert_eq!(n.len(), 1, "{:?}", r.collisions);
    assert_eq!(n[0].id.as_deref(), Some("D2"));
    assert_eq!(n[0].places, ["one", "two"]);
    assert_eq!(n[0].files, ["docs/decisions.md"]);
}

#[test]
fn a_number_the_base_took_after_a_branch_left_is_a_collision() {
    let (d, clone) = repo();
    let one = worktree(&clone, d.path(), "one");
    write(
        &one,
        "docs/decisions.md",
        &format!("{LOG}| D2 <a name=\"d2\"></a> | from one |\n"),
    );
    commit(&one, "D2 in one");
    // Another session's D2 merged to main meanwhile.
    write(
        &clone,
        "docs/decisions.md",
        &format!("{LOG}| D2 <a name=\"d2\"></a> | merged |\n"),
    );
    commit(&clone, "D2 on main");
    git(&clone, &["push", "-q", "origin", "main"]);
    let r = check(&clone, &Options::default()).unwrap();
    let n: Vec<_> = r
        .collisions
        .iter()
        .filter(|c| c.kind == "same-number")
        .collect();
    assert_eq!(n.len(), 1, "{:?}", r.collisions);
    assert_eq!(n[0].places, ["one"]);
    assert!(
        n[0].what.contains("origin/main has taken D2"),
        "{}",
        n[0].what
    );
}

#[test]
fn a_recent_remote_branch_no_worktree_holds_is_a_place() {
    let (d, clone) = repo();
    // A cloud session's branch: pushed from elsewhere, not checked out here.
    let cloud = d.path().join("cloud");
    git(
        d.path(),
        &[
            "clone",
            "-q",
            d.path().join("origin.git").to_str().unwrap(),
            cloud.to_str().unwrap(),
        ],
    );
    git(&cloud, &["switch", "-q", "-c", "claude/cloud-work"]);
    write(&cloud, "b.txt", "cloud\n");
    commit(&cloud, "cloud edits b");
    git(&cloud, &["push", "-q", "origin", "claude/cloud-work"]);
    git(&clone, &["fetch", "-q"]);
    let one = worktree(&clone, d.path(), "one");
    write(&one, "b.txt", "one\n");
    let r = check(&clone, &Options::default()).unwrap();
    let remote = r.places.iter().find(|p| p.kind == "remote").unwrap();
    assert_eq!(remote.name, "origin/claude/cloud-work");
    assert_eq!(remote.changed, ["b.txt"]);
    assert!(remote.path.is_none() && remote.uncommitted.is_empty());
    let same = r.collisions.iter().find(|c| c.kind == "same-file").unwrap();
    assert_eq!(same.places, ["one", "origin/claude/cloud-work"]);
}

#[test]
fn an_old_remote_branch_is_left_out() {
    let (d, clone) = repo();
    let old = d.path().join("old");
    git(
        d.path(),
        &[
            "clone",
            "-q",
            d.path().join("origin.git").to_str().unwrap(),
            old.to_str().unwrap(),
        ],
    );
    git(&old, &["switch", "-q", "-c", "stale"]);
    write(&old, "b.txt", "old\n");
    git(&old, &["add", "-A"]);
    let out = Command::new("git")
        .arg("-C")
        .arg(&old)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", "old"])
        .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z")
        .output()
        .unwrap();
    assert!(out.status.success());
    git(&old, &["push", "-q", "origin", "stale"]);
    git(&clone, &["fetch", "-q"]);
    let r = check(&clone, &Options::default()).unwrap();
    assert!(
        r.places.iter().all(|p| p.kind != "remote"),
        "{:?}",
        r.places
    );
    let r = check(
        &clone,
        &Options {
            recent_days: Some(100_000),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(r.places.iter().any(|p| p.name == "origin/stale"));
}

#[test]
fn ids_are_the_first_cell_of_added_rows() {
    let diff = "+++ b/decisions.md\n+| D148 <a name=\"d148\"></a> | x |\n+|---|---|\n+| ID | Decision |\n-| D9 | gone |\n+ | P12 | y |\n+| Done | z |\n";
    let ids: Vec<_> = ids_in(diff).into_iter().collect();
    assert_eq!(ids, ["D148", "P12"]);
}

// ------------------------------------------------------------------ W1: registry, claims, score

use crate::registry::{self, Begin, Store};
use crate::score;

fn session(store: &Store, dir: &Path, name: &str) -> String {
    registry::begin(
        store,
        &Begin {
            id: Some(name.to_owned()),
            dir: dir.to_path_buf(),
            surface: "test".to_owned(),
            agent: "t".to_owned(),
            ..Begin::default()
        },
    )
    .unwrap()
    .id
}

#[test]
fn globs_match_within_and_across_folders() {
    assert!(registry::glob("src/*.rs", "src/a.rs"));
    assert!(!registry::glob("src/*.rs", "src/x/a.rs"));
    assert!(registry::glob("src/**", "src/x/a.rs"));
    assert!(registry::glob("**/decisions.md", "docs/plan/decisions.md"));
    assert!(registry::overlaps("app/src", "app/src/x.tsx"));
    assert!(registry::overlaps("app/**/*.tsx", "app/src/x.tsx"));
    assert!(!registry::overlaps("app/src", "app/srcx/y"));
}

#[test]
fn a_claim_that_overlaps_a_live_one_is_refused_with_the_verdict() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let one = worktree(&clone, d.path(), "one");
    let two = worktree(&clone, d.path(), "two");
    let a = session(&store, &one, "a");
    let b = session(&store, &two, "b");
    let r = store.read().unwrap();
    assert_eq!(
        r.session("a").unwrap().repo,
        r.session("b").unwrap().repo,
        "one repo, two worktrees"
    );

    assert!(
        registry::claim(&store, &a, "paths", &["src/**".to_owned()])
            .unwrap()
            .claimed
    );
    let got = registry::claim(
        &store,
        &b,
        "paths",
        &["src/x.rs".to_owned(), "docs/y.md".to_owned()],
    )
    .unwrap();
    assert!(!got.claimed);
    let c = got.conflicts;
    assert_eq!(c.len(), 1);
    assert_eq!(
        (c[0].holder.as_str(), c[0].values.as_slice()),
        ("a", &["src/x.rs".to_owned()][..])
    );
    assert!(
        c[0].verdict.starts_with("a continues on first claim"),
        "{}",
        c[0].verdict
    );
    assert_eq!(
        store.read().unwrap().claims_of("b").count(),
        0,
        "nothing recorded on a conflict"
    );

    assert_eq!(registry::release(&store, &a, None).unwrap(), 1);
    assert!(
        registry::claim(&store, &b, "paths", &["src/x.rs".to_owned()])
            .unwrap()
            .claimed
    );
    // A person there wins a claim over a holder no one is with, and both hold it then.
    registry::heartbeat(&store, &a, true).unwrap();
    let got = registry::claim(&store, &a, "paths", &["src/**".to_owned()]).unwrap();
    assert!(got.claimed, "{got:?}");
    assert!(
        got.conflicts[0]
            .verdict
            .starts_with("a continues on someone is there")
    );
    assert!(registry::claim(&store, &b, "nonsense", &[]).is_err());
}

#[test]
fn a_lost_session_releases_its_claims_and_says_so() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &clone, "a");
    registry::claim(&store, &a, "main", &[]).unwrap();
    store
        .change(|r, at| {
            r.sessions[0].heartbeat = at - registry::LOST_S - 1;
            Ok(())
        })
        .unwrap();
    let r = store.read().unwrap();
    assert_eq!(r.session("a").unwrap().state(registry::now()), "lost");
    assert_eq!(r.claims.len(), 0);
    assert!(r.log.iter().any(|e| e.kind == "lost"));
    assert!(
        registry::heartbeat(&store, &a, false).is_ok(),
        "a heartbeat brings it back"
    );
}

#[test]
fn reserved_numbers_never_repeat_and_count_every_place() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let one = worktree(&clone, d.path(), "one");
    // One's D2, not committed, already counts.
    write(
        &one,
        "docs/decisions.md",
        &format!("{LOG}| D2 <a name=\"d2\"></a> | x |\n"),
    );
    let n1 = registry::reserve(&store, &clone, "docs/decisions.md", "D", None).unwrap();
    let n2 = registry::reserve(&store, &one, "docs/decisions.md", "D", None).unwrap();
    assert_eq!((n1.as_str(), n2.as_str()), ("D3", "D4"));
    // D3 lands on main: spent, and the next is still D5.
    write(
        &clone,
        "docs/decisions.md",
        &format!("{LOG}| D3 <a name=\"d3\"></a> | y |\n"),
    );
    commit(&clone, "D3");
    git(&clone, &["push", "-q", "origin", "main"]);
    let n3 = registry::reserve(&store, &clone, "docs/decisions.md", "D", None).unwrap();
    assert_eq!(n3, "D5");
    let held: Vec<_> = store
        .read()
        .unwrap()
        .reserved
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(held, ["D4", "D5"]);
    assert!(registry::reserve(&store, &clone, "docs/decisions.md", "dx", None).is_err());
}

#[test]
fn the_lower_score_pauses_on_a_shared_file_and_a_pin_swaps_it() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let one = worktree(&clone, d.path(), "one");
    let two = worktree(&clone, d.path(), "two");
    let a = session(&store, &one, "a");
    let b = session(&store, &two, "b");
    write(&one, "a.txt", "one\n");
    write(&two, "a.txt", "two\n");
    // b has a person there; a doesn't.
    registry::heartbeat(&store, &b, true).unwrap();

    let v = score::check_paths(&store, &a, &[one.join("a.txt").display().to_string()]).unwrap();
    assert_eq!(v.allowed, Vec::<String>::new());
    assert_eq!(v.paused.len(), 1, "{v:?}");
    assert_eq!(v.paused[0].holder, "b");
    assert!(
        v.paused[0]
            .why
            .starts_with("b continues on someone is there"),
        "{}",
        v.paused[0].why
    );

    // b asks about the same file: it continues, and is told a is paused.
    let v = score::check_paths(&store, &b, &["a.txt".to_owned()]).unwrap();
    assert_eq!(v.allowed, ["a.txt"]);
    assert!(
        v.notices[0].contains("a's writes there are paused"),
        "{:?}",
        v.notices
    );

    // A person puts a first: it continues.
    registry::pin(&store, &a, true).unwrap();
    let v = score::check_paths(&store, &a, &["a.txt".to_owned()]).unwrap();
    assert_eq!(v.allowed, ["a.txt"]);
    let r = store.read().unwrap();
    let kinds: Vec<_> = r.log.iter().map(|e| e.kind.as_str()).collect();
    assert!(
        kinds.contains(&"paused") && kinds.contains(&"cleared") && kinds.contains(&"pin"),
        "{kinds:?}"
    );
    assert!(r.paused.is_empty());
}

#[test]
fn a_place_out_of_reach_wins_over_an_unattended_session_but_not_an_attended_one() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    // A cloud session's branch changed b.txt; nobody here is registered for it.
    let cloud = d.path().join("cloud");
    git(
        d.path(),
        &[
            "clone",
            "-q",
            d.path().join("origin.git").to_str().unwrap(),
            cloud.to_str().unwrap(),
        ],
    );
    git(&cloud, &["switch", "-q", "-c", "claude/cloud"]);
    write(&cloud, "b.txt", "cloud\n");
    commit(&cloud, "cloud edits b");
    git(&cloud, &["push", "-q", "origin", "claude/cloud"]);
    git(&clone, &["fetch", "-q"]);
    let one = worktree(&clone, d.path(), "one");
    let a = session(&store, &one, "a");

    let v = score::check_paths(&store, &a, &["b.txt".to_owned()]).unwrap();
    assert_eq!(v.paused.len(), 1, "{v:?}");
    assert_eq!(v.paused[0].holder, "origin/claude/cloud");
    assert!(
        v.paused[0].why.contains("can't be paused"),
        "{}",
        v.paused[0].why
    );

    registry::heartbeat(&store, &a, true).unwrap();
    let v = score::check_paths(&store, &a, &["b.txt".to_owned()]).unwrap();
    assert_eq!(v.allowed, ["b.txt"]);
    assert!(v.notices[0].contains("can't be reached"), "{:?}", v.notices);
    // An untouched file is free.
    let v = score::check_paths(&store, &a, &["a.txt".to_owned()]).unwrap();
    assert!(v.paused.is_empty() && v.notices.is_empty());
    assert!(score::check_paths(&store, &a, &["/elsewhere/x".to_owned()]).is_err());
}

// ------------------------------------------------------------------ W2: the work list

use crate::work::{self, NewItem};

const LIST: &str = "# Checklist — Demo\n\n## Goal: Ship it <!-- sy:goal id=g-ship done=\"tests pass\" -->\n\n- [x] Snapshot <a name=\"i-snap\"></a> <!-- sy:item id=i-snap pr=acme/x#5 -->\n- [ ] Library <a name=\"i-lib\"></a> <!-- sy:item id=i-lib needs=i-snap ask=sean -->\n- [ ] Interview <!-- sy:item id=i-int needs=i-lib,bridge-v2 -->\n- [ ] Polish <!-- sy:item id=i-pol status=doing priority=2 -->\n\n## Goal: Later <!-- sy:goal id=g-later -->\n\n- [ ] Plugins <!-- sy:item id=i-plug -->\n- [ ] A loose line with no id\n";

#[test]
fn a_checklist_reads_into_goals_items_and_what_is_next() {
    let w = work::parse(LIST, "p/checklist.md");
    assert_eq!(
        w.goals.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(),
        ["g-ship", "g-later"]
    );
    assert_eq!(w.goals[0].done.as_deref(), Some("tests pass"));
    let ids: Vec<_> = w
        .items
        .iter()
        .map(|i| i.id.clone().unwrap_or_default())
        .collect();
    assert_eq!(ids, ["i-snap", "i-lib", "i-int", "i-pol", "i-plug", ""]);
    let get = |id: &str| {
        w.items
            .iter()
            .find(|i| i.id.as_deref() == Some(id))
            .unwrap()
    };
    assert_eq!(get("i-snap").status, "done");
    assert_eq!(
        get("i-snap").title,
        "Snapshot",
        "the anchor isn't part of the title"
    );
    assert_eq!(get("i-lib").ask.as_deref(), Some("sean"));
    assert!(get("i-lib").next, "its need is done");
    assert_eq!(
        get("i-int").blocked_by,
        ["i-lib", "bridge-v2"],
        "open needs and outside work"
    );
    assert!(!get("i-int").next);
    assert_eq!(get("i-pol").status, "doing");
    assert_eq!(
        get("i-plug").goal.as_deref(),
        Some("g-later"),
        "the heading above it"
    );
    assert_eq!(get("i-lib").dependents, 1, "i-int waits on it");
    let next: Vec<_> = w.next().map(|i| i.title.as_str()).collect();
    assert_eq!(
        next,
        ["Library", "Polish", "Plugins", "A loose line with no id"]
    );
    assert!(
        w.problems
            .iter()
            .any(|p| p.level == "note" && p.what.contains("no id"))
    );
}

#[test]
fn loops_repeats_and_backwards_order_are_problems() {
    let text = "- [ ] A <!-- sy:item id=a needs=b -->\n- [ ] B <!-- sy:item id=b needs=a -->\n- [ ] C <!-- sy:item id=a -->\n";
    let w = work::parse(text, "c.md");
    let levels: Vec<_> = w
        .problems
        .iter()
        .map(|p| (p.level.as_str(), p.what.as_str()))
        .collect();
    assert!(
        levels
            .iter()
            .any(|(l, w)| *l == "error" && w.contains("loop")),
        "{levels:?}"
    );
    assert!(
        levels
            .iter()
            .any(|(l, w)| *l == "error" && w.contains("more than one")),
        "{levels:?}"
    );
    assert!(
        levels
            .iter()
            .any(|(l, w)| *l == "warning" && w.contains("listed before")),
        "{levels:?}"
    );
    assert!(
        work::add(
            text,
            "x",
            &NewItem {
                title: "D".into(),
                ..NewItem::default()
            }
        )
        .is_err(),
        "errors first"
    );
}

#[test]
fn a_new_item_goes_after_what_it_needs_then_by_goal_and_priority() {
    let ids = |t: &str| {
        work::parse(t, "c.md")
            .items
            .iter()
            .map(|i| i.id.clone().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    // Needs i-int: after it, still in the first goal's section, before Polish (priority 2)? No:
    // it has no priority, so it sorts after Polish within the goal.
    let (t, id) = work::add(
        LIST,
        "Demo",
        &NewItem {
            title: "Wire it".into(),
            needs: vec!["i-int".into()],
            ..NewItem::default()
        },
    )
    .unwrap();
    assert_eq!(id, "i-wire-it");
    assert_eq!(
        ids(&t),
        [
            "i-snap",
            "i-lib",
            "i-int",
            "i-pol",
            "i-wire-it",
            "i-plug",
            ""
        ]
    );
    assert!(t.contains("- [ ] Wire it <a name=\"i-wire-it\"></a> <!-- sy:item id=i-wire-it goal=g-ship needs=i-int -->"));
    // Priority 1 comes before Polish's 2, but never before what it needs.
    let (t, _) = work::add(
        LIST,
        "Demo",
        &NewItem {
            title: "Urgent".into(),
            priority: Some(1),
            ..NewItem::default()
        },
    )
    .unwrap();
    assert_eq!(
        ids(&t),
        [
            "i-snap", "i-urgent", "i-lib", "i-int", "i-pol", "i-plug", ""
        ]
    );
    let (t, _) = work::add(
        LIST,
        "Demo",
        &NewItem {
            title: "Urgent".into(),
            priority: Some(1),
            needs: vec!["i-lib".into()],
            ..NewItem::default()
        },
    )
    .unwrap();
    assert_eq!(
        ids(&t),
        [
            "i-snap", "i-lib", "i-urgent", "i-int", "i-pol", "i-plug", ""
        ]
    );
    // A later goal's item goes in its section, after the items already there (ties keep age).
    let (t, _) = work::add(
        LIST,
        "Demo",
        &NewItem {
            title: "Docs".into(),
            goal: Some("g-later".into()),
            ..NewItem::default()
        },
    )
    .unwrap();
    assert_eq!(
        ids(&t),
        ["i-snap", "i-lib", "i-int", "i-pol", "i-plug", "", "i-docs"]
    );
    // An item something already needs goes before it; one that would have to go both ways is refused.
    let pre = format!("{LIST}- [ ] Z <!-- sy:item id=z needs=i-new goal=g-ship -->\n");
    let (t, _) = work::add(
        &pre,
        "Demo",
        &NewItem {
            title: "New".into(),
            id: Some("i-new".into()),
            ..NewItem::default()
        },
    )
    .unwrap();
    let order = ids(&t);
    assert!(order.iter().position(|x| x == "i-new") < order.iter().position(|x| x == "z"));
    assert!(
        work::add(
            &pre,
            "Demo",
            &NewItem {
                title: "New".into(),
                id: Some("i-new".into()),
                needs: vec!["z".into()],
                ..NewItem::default()
            }
        )
        .is_err()
    );
    // Taken ids, odd ids, unknown goals and multi-line titles are refused.
    assert!(
        work::add(
            LIST,
            "Demo",
            &NewItem {
                title: "X".into(),
                id: Some("i-lib".into()),
                ..NewItem::default()
            }
        )
        .is_err()
    );
    assert!(
        work::add(
            LIST,
            "Demo",
            &NewItem {
                title: "X".into(),
                id: Some("a b".into()),
                ..NewItem::default()
            }
        )
        .is_err()
    );
    assert!(
        work::add(
            LIST,
            "Demo",
            &NewItem {
                title: "X".into(),
                goal: Some("g-none".into()),
                ..NewItem::default()
            }
        )
        .is_err()
    );
    assert!(
        work::add(
            LIST,
            "Demo",
            &NewItem {
                title: "X\nY".into(),
                ..NewItem::default()
            }
        )
        .is_err()
    );
    // A second item with the same title gets its own id.
    let (t, _) = work::add(
        LIST,
        "Demo",
        &NewItem {
            title: "Library".into(),
            ..NewItem::default()
        },
    )
    .unwrap();
    assert!(ids(&t).contains(&"i-library".to_owned()));
}

#[test]
fn the_first_item_starts_a_checklist_and_proposals_go_through_the_writer() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    write(
        root,
        "07-projects/demo/SESSION-STATE.md",
        "# Demo\n\n- **Next action**:\n<!-- sy:view next-items -->\n<!-- /sy:view -->\n",
    );
    let baton = "07-projects/demo/SESSION-STATE.md";
    let (p, id) = work::propose_add(
        root,
        baton,
        "Demo",
        &NewItem {
            title: "First thing".into(),
            ..NewItem::default()
        },
    )
    .unwrap();
    assert_eq!(id, "i-first-thing");
    assert_eq!(p.changes[0].path, "07-projects/demo/checklist.md");
    assert!(p.changes[0].before.is_empty(), "a new file");
    sy_write::apply(root, &p, std::time::Duration::ZERO).unwrap();
    let text = std::fs::read_to_string(root.join("07-projects/demo/checklist.md")).unwrap();
    assert!(
        text.starts_with("# Checklist — Demo\n\n- [ ] First thing"),
        "{text}"
    );

    let list = work::parse(&text, "07-projects/demo/checklist.md");
    let v = work::propose_view(root, baton, &list)
        .unwrap()
        .expect("the view changes");
    sy_write::apply(root, &v, std::time::Duration::ZERO).unwrap();
    let b = std::fs::read_to_string(root.join(baton)).unwrap();
    assert!(b.contains("<!-- sy:view next-items -->\n- [First thing](checklist.md#i-first-thing)\n<!-- /sy:view -->"), "{b}");
    assert!(
        work::propose_view(root, baton, &list).unwrap().is_none(),
        "up to date: nothing to propose"
    );

    write(root, "07-projects/other/SESSION-STATE.md", "# Other\n");
    let e = work::propose_view(root, "07-projects/other/SESSION-STATE.md", &list).unwrap_err();
    assert!(
        e.contains("<!-- sy:view next-items -->"),
        "says how to add the markers: {e}"
    );
}

#[test]
fn github_issues_become_the_work_list_with_their_blockers_and_prs() {
    let issues = r#"{"data":{"repository":{"issues":{"nodes":[
      {"number":3,"title":"Base work","url":"https://github.com/a/b/issues/3","body":"","labels":{"nodes":[]},"milestone":{"title":"v1"},"blockedBy":{"nodes":[]}},
      {"number":5,"title":"Built on it","url":"https://github.com/a/b/issues/5","body":"Context.\n- Blocked by #3\nDepends on #99","labels":{"nodes":[]},"milestone":{"title":"v1"},"blockedBy":{"nodes":[{"number":1,"state":"CLOSED"}]}},
      {"number":7,"title":"Native link","url":"https://github.com/a/b/issues/7","body":"","labels":{"nodes":[{"name":"blocked"}]},"milestone":null,"blockedBy":{"nodes":[{"number":5,"state":"OPEN"}]}}
    ]}}}}"#;
    let prs = r#"[{"number":9,"url":"https://github.com/a/b/pull/9","closingIssuesReferences":[{"number":3}]}]"#;
    let w = work::from_github("a/b", issues, prs).unwrap();
    assert_eq!(w.source, "github");
    let get = |id: &str| {
        w.items
            .iter()
            .find(|i| i.id.as_deref() == Some(id))
            .unwrap()
    };
    assert_eq!(
        get("#3").pr.as_deref(),
        Some("https://github.com/a/b/pull/9")
    );
    assert_eq!(get("#3").status, "doing", "a pull request closes it");
    assert_eq!(
        get("#5").needs,
        ["#3"],
        "closed and unknown issues are already met"
    );
    assert_eq!(get("#7").needs, ["#5"]);
    assert_eq!(get("#7").status, "waiting", "labelled blocked");
    assert_eq!(get("#3").dependents, 2);
    let next: Vec<_> = w.next().map(|i| i.id.clone().unwrap()).collect();
    assert_eq!(next, ["#3"]);
    assert_eq!(w.goals[0].title, "v1");
    let lines = work::next_lines(&w, |i| i.url.clone());
    assert_eq!(lines, "- [Base work](https://github.com/a/b/issues/3)");
    let err = work::from_github(
        "a/b",
        r#"{"errors":[{"message":"Could not resolve"}]}"#,
        "[]",
    )
    .unwrap_err();
    assert!(err.contains("Could not resolve"));
    assert!(work::github("not a repo").is_err());
}

// ------------------------------------------------------------------ the score from the work list

#[test]
fn an_items_rank_counts_what_waits_on_it_and_its_goal() {
    let w = work::parse(LIST, "c.md");
    let at = registry::now();
    let lib = registry::rank_of(&w, "i-lib", at);
    assert_eq!(
        (lib.critical, lib.goal_index, lib.goals_open),
        (1, Some(0), 2)
    );
    assert_eq!(lib.goal_title.as_deref(), Some("Ship it"));
    let plug = registry::rank_of(&w, "i-plug", at);
    assert_eq!(
        (plug.critical, plug.goal_index),
        (0, Some(1)),
        "a later goal"
    );
    assert_eq!(
        registry::rank_of(&w, "i-snap", at).critical,
        0,
        "done: nothing waits any more"
    );
    assert_eq!(registry::rank_of(&w, "nope", at).status, "missing");
}

#[test]
fn the_score_decides_on_critical_path_then_goal_order_and_follows_the_checklist() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let list = d.path().join("checklist.md");
    std::fs::write(&list, LIST).unwrap();
    let work = format!("checklist:{}", list.display());
    let one = worktree(&clone, d.path(), "one");
    let two = worktree(&clone, d.path(), "two");
    let a = session(&store, &one, "a");
    let b = session(&store, &two, "b");
    write(&one, "a.txt", "one\n");
    write(&two, "a.txt", "two\n");

    // a's item has one item waiting on it; b's has none: a continues on critical path.
    registry::set_item(&store, &a, "i-lib", &work).unwrap();
    registry::set_item(&store, &b, "i-pol", &work).unwrap();
    let v = score::check_paths(&store, &b, &["a.txt".to_owned()]).unwrap();
    assert_eq!(v.paused.len(), 1, "{v:?}");
    assert!(v.paused[0].why.starts_with("a continues on critical path (a: 1 open item waits on i-lib; b: nothing waits on i-pol)"), "{}", v.paused[0].why);

    // Close what waited on i-lib, in the file: the score follows without re-registering. Now both
    // have nothing waiting, and a's item in the current goal beats b's in a later one.
    registry::set_item(&store, &b, "i-plug", &work).unwrap();
    std::fs::write(&list, LIST.replace("- [ ] Interview", "- [x] Interview")).unwrap();
    let v = score::check_paths(&store, &b, &["a.txt".to_owned()]).unwrap();
    assert_eq!(v.paused.len(), 1, "{v:?}");
    assert!(v.paused[0].why.starts_with("a continues on goal order (a: i-lib is in the current goal, Ship it; b: i-plug is in a later goal, Later (2 of 2))"), "{}", v.paused[0].why);

    // A session with no item ranks below one that has one.
    let c = session(&store, &one, "c");
    let r = store.read().unwrap();
    let at = registry::now();
    let (sa, sc) = (
        score::of_session(r.session("a").unwrap(), &r, at, &[]),
        score::of_session(r.session(&c).unwrap(), &r, at, &[]),
    );
    assert_eq!(score::compare(&sa, &sc).0, std::cmp::Ordering::Greater);

    assert!(
        registry::set_item(&store, &a, "i-none", &work).is_err(),
        "not in the list"
    );
    assert!(
        registry::set_item(&store, &a, "i-lib", "elsewhere").is_err(),
        "not a work list"
    );
}

#[test]
fn a_registry_from_before_items_had_ranks_still_loads() {
    let reg = tempfile::tempdir().unwrap();
    std::fs::write(
        reg.path().join("registry.json"),
        r#"{"sessions":[{"id":"old","repo":"/r/.git","worktree":"/r","branch":"main","surface":"cli","agent":"t","model":null,"item":null,"pr":null,"started":1,"heartbeat":1,"attended":null,"pinned":false,"ended":null}],"claims":[],"reserved":[],"paused":[],"log":[]}"#,
    )
    .unwrap();
    let r = Store::at(reg.path()).read().unwrap();
    let s = r.session("old").unwrap();
    assert!(s.work.is_none() && s.rank.is_none());
}

// ------------------------------------------------------------------ A0: the asks file (plan 14)

const ASKS_FILE: &str = r#"# Asks — Synapse

- [ ] Where are updates published? <a name="a-updates"></a>
  <!-- sy:ask id=a-updates kind=decide who=sean since=2026-10-18 blocks=i-updater
       options="public releases repo | Cloudflare bucket | Pages site" rec="public releases repo" -->
- [ ] Rotate the API key a memory note names <a name="a-rotate"></a> <!-- sy:ask id=a-rotate kind=do who=sean since=2026-10-27 -->
- [x] Confirm D101–D105 <a name="a-d101"></a>
  <!-- sy:ask id=a-d101 kind=answer who=sean since=2026-10-18 answered=2026-10-20
       answer="Keep all five as recommended." by=sean via=app -->

Notes that aren't asks stay as they are.
- [ ] A plain task line, not an ask
"#;

#[test]
fn the_asks_file_reads_its_kinds_fields_and_ages() {
    let a = asks::parse(ASKS_FILE, "07-projects/26-synapse/asks.md", "2026-10-28");
    assert_eq!(a.asks.len(), 3, "the plain task line isn't an ask");
    let u = a.get("a-updates").unwrap();
    assert_eq!(u.kind, "decide");
    assert_eq!(u.status, "open");
    assert_eq!(
        u.options,
        ["public releases repo", "Cloudflare bucket", "Pages site"]
    );
    assert_eq!(u.rec.as_deref(), Some("public releases repo"));
    assert_eq!(u.blocks, ["i-updater"]);
    assert_eq!(u.age_days, Some(10));
    assert_eq!((u.line, u.lines), (3, 3));
    let r = a.get("a-rotate").unwrap();
    assert_eq!(
        (r.kind.as_str(), r.status.as_str(), r.lines),
        ("do", "open", 1)
    );
    let d = a.get("a-d101").unwrap();
    assert_eq!(d.status, "answered");
    assert_eq!(d.answer.as_deref(), Some("Keep all five as recommended."));
    assert!(a.problems.is_empty(), "{:?}", a.problems);
}

#[test]
fn the_asks_checks_catch_what_a_paragraph_hides() {
    let bad = r#"- [ ] No id <!-- sy:ask kind=decide who=sean since=2026-10-01 -->
- [ ] Twice <!-- sy:ask id=a-x kind=maybe since=yesterday -->
- [ ] Twice again <!-- sy:ask id=a-x kind=answer who=sean since=2026-09-01 -->
- [x] Answered with no words <!-- sy:ask id=a-y kind=answer who=sean since=2026-10-27 -->
- [ ] Dropped quietly <!-- sy:ask id=a-z kind=do who=sean since=2026-10-27 status=dropped -->
- [x] Long done <!-- sy:ask id=a-old kind=do who=sean since=2026-08-01 answered=2026-09-01 answer="done" by=sean -->
"#;
    let a = asks::parse(bad, "asks.md", "2026-10-28");
    let says = |level: &str, words: &str| {
        a.problems
            .iter()
            .any(|p| p.level == level && p.what.contains(words))
    };
    assert!(says("error", "line 1: the ask has no id"));
    assert!(says("error", "a-x is used by more than one ask"));
    assert!(says("error", "kind \"maybe\" isn't one of"));
    assert!(says("warning", "a-x: no one is named"));
    assert!(says("warning", "since=yesterday isn't a YYYY-MM-DD date"));
    assert!(
        says("warning", "open for 57 days"),
        "stale: {:?}",
        a.problems
    );
    assert!(says("error", "a-y: checked as answered, but no answer"));
    assert!(says("error", "a-z: dropped with no reason"));
    assert!(says(
        "note",
        "a-old: closed 57 days ago; ready to move to history"
    ));
    assert!(says("note", "a decision with no options"));

    let work = work::parse(
        "- [ ] Updater <a name=\"i-updater\"></a> <!-- sy:item id=i-updater -->\n",
        "checklist.md",
    );
    let good = asks::parse(ASKS_FILE, "asks.md", "2026-10-28");
    assert!(asks::check_blocks(&good, &work).is_empty());
    let none = work::parse("", "checklist.md");
    let p = asks::check_blocks(&good, &none);
    assert_eq!(p.len(), 1);
    assert!(p[0].what.contains("blocks i-updater, which isn't an item"));
}

#[test]
fn adding_an_ask_starts_the_file_and_round_trips() {
    let new = asks::NewAsk {
        question: "Which installers may run on their own?".into(),
        kind: "decide".into(),
        who: "sean".into(),
        from: Some("session:cc-123".into()),
        options: vec!["none".into(), "backed-up ones".into()],
        rec: Some("backed-up ones, after one is previewed".into()),
        ..Default::default()
    };
    let (text, id) = asks::add("", "Synapse", &new, "2026-10-28").unwrap();
    assert_eq!(id, "a-which-installers-may-run");
    assert!(text.starts_with("# Asks — Synapse\n\n- [ ] Which installers"));
    let a = asks::parse(&text, "asks.md", "2026-10-28");
    let got = a.get(&id).unwrap();
    assert_eq!(got.options, ["none", "backed-up ones"]);
    assert_eq!(got.from.as_deref(), Some("session:cc-123"));
    assert_eq!(got.since.as_deref(), Some("2026-10-28"));
    assert!(a.problems.is_empty(), "{:?}", a.problems);

    // A second one goes at the end, and the same question gets its own id.
    let (two, id2) = asks::add(&text, "Synapse", &new, "2026-10-28").unwrap();
    assert_eq!(id2, "a-which-installers-may-run-2");
    assert!(two.starts_with(&text));

    let bad = |n: asks::NewAsk| asks::add("", "S", &n, "2026-10-28").unwrap_err();
    assert!(
        bad(asks::NewAsk {
            kind: "maybe".into(),
            ..new.clone()
        })
        .contains("isn't one of")
    );
    assert!(
        bad(asks::NewAsk {
            who: "".into(),
            ..new.clone()
        })
        .contains("who answers")
    );
    assert!(
        bad(asks::NewAsk {
            question: "two\nlines".into(),
            ..new.clone()
        })
        .contains("one plain line")
    );
}

#[test]
fn an_answer_is_quoted_word_for_word_and_only_its_who_may_give_it() {
    let words = r#"Use the "public releases" repo -- not a bucket <for now> & revisit."#;
    let by = |b: &str| asks::Answer {
        words: words.into(),
        by: b.into(),
        via: "session:cc-123".into(),
    };
    let err = asks::answer(ASKS_FILE, "a-updates", &by("claude"), "2026-10-28").unwrap_err();
    assert!(err.contains("sean's to answer, not claude's"), "{err}");

    let after = asks::answer(ASKS_FILE, "a-updates", &by("sean"), "2026-10-28").unwrap();
    let a = asks::parse(&after, "asks.md", "2026-10-28");
    let u = a.get("a-updates").unwrap();
    assert_eq!(u.status, "answered");
    assert_eq!(
        u.answer.as_deref(),
        Some(words),
        "every word and mark survives"
    );
    assert_eq!(u.via.as_deref(), Some("session:cc-123"));
    assert_eq!(u.answered.as_deref(), Some("2026-10-28"));
    assert_eq!(u.options.len(), 3, "the other fields stay");
    assert!(a.problems.is_empty(), "{:?}", a.problems);
    // Only that ask changed; the rest of the file is as it was.
    assert!(after.contains("Notes that aren't asks stay as they are."));
    assert_eq!(a.get("a-rotate").unwrap().status, "open");
    assert!(
        asks::answer(&after, "a-updates", &by("sean"), "2026-10-28")
            .unwrap_err()
            .contains("already answered")
    );
    assert!(
        asks::answer(ASKS_FILE, "a-none", &by("sean"), "2026-10-28")
            .unwrap_err()
            .contains("isn't an ask")
    );

    // A do ask closes as done.
    let done = asks::answer(
        ASKS_FILE,
        "a-rotate",
        &asks::Answer {
            words: "Rotated.".into(),
            by: "sean".into(),
            via: "app".into(),
        },
        "2026-10-28",
    )
    .unwrap();
    assert_eq!(
        asks::parse(&done, "asks.md", "2026-10-28")
            .get("a-rotate")
            .unwrap()
            .status,
        "done"
    );
}

#[test]
fn a_drop_needs_a_reason_and_keeps_the_ask() {
    assert!(asks::drop_ask(ASKS_FILE, "a-rotate", " ", "sean", "2026-10-28").is_err());
    let after = asks::drop_ask(
        ASKS_FILE,
        "a-rotate",
        "the key was already rotated",
        "sean",
        "2026-10-28",
    )
    .unwrap();
    let a = asks::parse(&after, "asks.md", "2026-10-28");
    let r = a.get("a-rotate").unwrap();
    assert_eq!(r.status, "dropped");
    assert_eq!(r.reason.as_deref(), Some("the key was already rotated"));
    assert_eq!(r.question, "Rotate the API key a memory note names");
    assert!(a.problems.is_empty(), "{:?}", a.problems);
}

#[test]
fn ask_changes_are_proposals_beside_the_baton() {
    let ws = tempfile::tempdir().unwrap();
    let dir = ws.path().join("07-projects/26-synapse");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SESSION-STATE.md"), "# SESSION-STATE — Synapse\n").unwrap();
    let baton = "07-projects/26-synapse/SESSION-STATE.md";
    assert_eq!(asks::asks_path(baton), "07-projects/26-synapse/asks.md");
    let new = asks::NewAsk {
        question: "Public name?".into(),
        kind: "decide".into(),
        who: "sean".into(),
        ..Default::default()
    };
    let (p, id) = asks::propose_add(ws.path(), baton, "Synapse", &new, "2026-10-28").unwrap();
    assert_eq!(id, "a-public-name");
    assert_eq!(
        p.title,
        "Add a-public-name to 07-projects/26-synapse/asks.md"
    );
    assert!(p.changes[0].before.is_empty(), "a new file");
    assert!(
        !dir.join("asks.md").exists(),
        "nothing is written until it's applied"
    );

    std::fs::write(dir.join("asks.md"), &p.changes[0].after).unwrap();
    let ans = asks::Answer {
        words: "Later.".into(),
        by: "sean".into(),
        via: "cli".into(),
    };
    let on_disk = std::fs::read(dir.join("asks.md")).unwrap();
    let p = asks::propose_answer(ws.path(), baton, &id, &ans, "2026-10-28").unwrap();
    assert_eq!(
        std::fs::read(dir.join("asks.md")).unwrap(),
        on_disk,
        "answering from the checklist writes nothing without review (plan 14 §12.6)"
    );
    assert!(p.why.contains("answered by sean via cli"));
    assert!(String::from_utf8_lossy(&p.changes[0].after).contains("answer=\"Later.\""));
    assert!(asks::propose_drop(ws.path(), baton, &id, "no", "claude", "2026-10-28").is_err());
}

// ------------------------------------------------------------------ A1: the baton's open-asks view

#[test]
fn the_open_asks_view_shows_seven_blocking_first_then_oldest() {
    let mut text = String::from("# Asks — S\n\n");
    for n in 1..=9 {
        text.push_str(&format!(
            "- [ ] Question {n} <a name=\"a-q{n}\"></a> <!-- sy:ask id=a-q{n} kind=answer who=sean since=2026-10-{:02} -->\n",
            10 + n
        ));
    }
    text.push_str("- [ ] Blocks work <a name=\"a-b\"></a> <!-- sy:ask id=a-b kind=decide who=sean since=2026-10-27 blocks=i-x options=\"a | b\" -->\n");
    text.push_str("- [ ] Apple replies <a name=\"a-w\"></a> <!-- sy:ask id=a-w kind=wait who=apple since=2026-10-01 -->\n");
    text.push_str("- [x] Done <a name=\"a-d\"></a> <!-- sy:ask id=a-d kind=answer who=sean since=2026-10-01 answer=\"yes\" by=sean -->\n");
    let a = asks::parse(&text, "asks.md", "2026-10-28");
    let order: Vec<&str> = asks::needing(&a)
        .iter()
        .filter_map(|x| x.id.as_deref())
        .collect();
    assert_eq!(order[0], "a-b", "blocking work comes first");
    assert_eq!(&order[1..3], ["a-q1", "a-q2"], "then the oldest");
    assert!(!order.contains(&"a-w") && !order.contains(&"a-d"));

    let v = asks::open_lines(&a, "asks.md");
    let lines: Vec<&str> = v.lines().collect();
    assert_eq!(lines.len(), 9, "{v}");
    assert_eq!(
        lines[0],
        "- [Blocks work](asks.md#a-b) — decide · for sean · 1 day · blocks i-x"
    );
    assert_eq!(
        lines[1],
        "- [Question 1](asks.md#a-q1) — answer · for sean · 17 days"
    );
    assert_eq!(lines[7], "- …and 3 more in [asks.md](asks.md)");
    assert_eq!(
        lines[8],
        "- 1 waiting on someone outside, in [asks.md](asks.md)"
    );

    let empty = asks::parse("", "asks.md", "2026-10-28");
    assert_eq!(
        asks::open_lines(&empty, "asks.md"),
        "- Nothing is waiting on an answer."
    );
}

#[test]
fn the_open_asks_view_needs_its_markers_and_a_sound_file() {
    let ws = tempfile::tempdir().unwrap();
    let dir = ws.path().join("p");
    std::fs::create_dir_all(&dir).unwrap();
    let baton = "p/SESSION-STATE.md";
    std::fs::write(
        dir.join("SESSION-STATE.md"),
        "# S\n\n- **Open decisions**: lots\n",
    )
    .unwrap();
    let err = asks::propose_view(ws.path(), baton, "2026-10-28").unwrap_err();
    assert!(err.contains("<!-- sy:view open-asks -->"), "{err}");

    std::fs::write(
        dir.join("SESSION-STATE.md"),
        "# S\n\n- **Open decisions**:\n<!-- sy:view open-asks -->\n<!-- /sy:view -->\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("asks.md"),
        "- [ ] Public name? <a name=\"a-name\"></a> <!-- sy:ask id=a-name kind=decide who=sean since=2026-10-20 options=\"x | y\" -->\n",
    )
    .unwrap();
    let p = asks::propose_view(ws.path(), baton, "2026-10-28")
        .unwrap()
        .unwrap();
    let after = String::from_utf8(p.changes[0].after.clone()).unwrap();
    assert!(
        after.contains("- [Public name?](asks.md#a-name) — decide · for sean · 8 days"),
        "{after}"
    );

    std::fs::write(
        dir.join("asks.md"),
        "- [ ] No id <!-- sy:ask kind=do who=sean since=2026-10-20 -->\n",
    )
    .unwrap();
    assert!(
        asks::propose_view(ws.path(), baton, "2026-10-28")
            .unwrap_err()
            .contains("fix p/asks.md first")
    );
}

#[test]
fn an_asks_references_are_its_links_and_refs_each_once() {
    let text = "# Asks\n\n- [ ] Is [the claims rule](docs/plan/13-session-handler.md#6-claims-and-collisions) right? See [the site](https://example.com). <a name=\"a-claims\"></a>\n  <!-- sy:ask id=a-claims kind=decide who=sean since=2026-10-28\n       refs=\"decisions.md#d144 | docs/plan/13-session-handler.md#6-claims-and-collisions\" -->\n";
    let a = asks::parse(text, "07-projects/26-synapse/asks.md", "2026-10-28");
    let x = a.get("a-claims").unwrap();
    assert_eq!(
        x.refs,
        [
            "docs/plan/13-session-handler.md#6-claims-and-collisions",
            "https://example.com",
            "decisions.md#d144"
        ]
    );
    assert!(asks::is_web(&x.refs[1]));
    assert_eq!(asks::split_ref(&x.refs[2]), ("decisions.md", Some("d144")));
    assert_eq!(asks::split_ref("#a-x"), ("", Some("a-x")));

    // Adding one writes refs= and reads it back.
    let new = asks::NewAsk {
        question: "Which log?".into(),
        kind: "answer".into(),
        who: "sean".into(),
        refs: vec!["decisions.md#d144".into(), "docs/a.md".into()],
        ..Default::default()
    };
    let (t, id) = asks::add("", "S", &new, "2026-10-28").unwrap();
    assert!(t.contains("refs=\"decisions.md#d144 | docs/a.md\""), "{t}");
    assert_eq!(
        asks::parse(&t, "asks.md", "2026-10-28")
            .get(&id)
            .unwrap()
            .refs,
        ["decisions.md#d144", "docs/a.md"]
    );
}

#[test]
fn anchors_are_headings_names_and_ids() {
    let doc = "# Plan\n\n## 6. Claims and collisions\n\n| D144 <a name=\"d144\"></a> | x |\n<div id=\"note\"></div>\n```\n# not a heading\n```\n";
    assert!(asks::has_anchor(doc, "6-claims-and-collisions"));
    assert!(asks::has_anchor(doc, "d144"));
    assert!(asks::has_anchor(doc, "D144"));
    assert!(asks::has_anchor(doc, "note"));
    assert!(!asks::has_anchor(doc, "not-a-heading"), "inside a fence");
    assert!(!asks::has_anchor(doc, "7-other"));
    assert_eq!(
        asks::heading_anchor("12.4 One checklist, in working order"),
        "124-one-checklist-in-working-order"
    );
}

#[test]
fn the_check_reports_a_dead_reference_and_a_missing_anchor() {
    let ws = tempfile::tempdir().unwrap();
    let dir = ws.path().join("07-projects/26-synapse");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SESSION-STATE.md"), "# SESSION-STATE — Synapse\n").unwrap();
    std::fs::write(
        dir.join("decisions.md"),
        "# Decisions\n\n| D144 <a name=\"d144\"></a> |\n",
    )
    .unwrap();
    std::fs::create_dir_all(ws.path().join("02-shared-references")).unwrap();
    std::fs::write(
        ws.path().join("02-shared-references/rules.md"),
        "# Rules\n\n## Plain words\n",
    )
    .unwrap();
    let text = "- [ ] One? <a name=\"a-one\"></a>\n  <!-- sy:ask id=a-one kind=answer who=sean since=2026-10-28\n       refs=\"decisions.md#d144 | 02-shared-references/rules.md#plain-words | decisions.md#d999 | gone.md | ../../etc/passwd | #a-one | #a-two\" -->\n- [x] Closed [dead](gone-too.md) <a name=\"a-closed\"></a>\n  <!-- sy:ask id=a-closed kind=answer who=sean since=2026-10-20 answered=2026-10-21 answer=\"yes\" by=sean via=app -->\n";
    std::fs::write(dir.join("asks.md"), text).unwrap();
    let baton = "07-projects/26-synapse/SESSION-STATE.md";
    let a = asks::parse(text, &asks::asks_path(baton), "2026-10-28");
    let p: Vec<String> = asks::check_all(&a, ws.path(), baton)
        .into_iter()
        .map(|p| p.what)
        .collect();
    assert_eq!(
        p,
        [
            "a-one: decisions.md has no anchor #d999",
            "a-one: refers to gone.md, which isn't there",
            "a-one: refers to ../../etc/passwd, which isn't there",
            "a-one: asks.md has no anchor #a-two",
        ],
        "beside the asks file, then the workspace root; a closed ask isn't checked"
    );
}

const ORDER_LIST: &str = r#"# Checklist — Synapse

## Goal: Ship the updater <!-- sy:goal id=g-updater -->
- [x] Build the bundle <!-- sy:item id=i-bundle -->
- [ ] Sign it <!-- sy:item id=i-sign needs=i-bundle -->
- [ ] Publish updates <!-- sy:item id=i-updater needs=i-sign paths="crates/sy-service/src/updater.rs" -->
- [ ] Release notes <!-- sy:item id=i-notes needs=i-updater -->

## Goal: Asks in projects <!-- sy:goal id=g-asks -->
- [ ] The doc sheet <!-- sy:item id=i-sheet paths="app/src/components/**" -->
- [ ] The Workspace entry <!-- sy:item id=i-ws needs=i-sheet -->
"#;

fn pend(id: &str, blocks: &[&str], age: Option<i64>) -> order::Pending {
    order::Pending {
        kind: "ask".into(),
        id: id.into(),
        blocks: blocks.iter().map(|b| (*b).to_owned()).collect(),
        goal: None,
        age_days: age,
    }
}

fn ids(v: &[order::OrderEntry]) -> Vec<&str> {
    v.iter().map(|e| e.id.as_str()).collect()
}

#[test]
fn every_ask_sits_above_the_first_open_item_it_blocks() {
    let w = work::parse(ORDER_LIST, "checklist.md");
    let asks = [
        // Blocks two items: it goes above the earlier one, in the list's order.
        pend("a-host", &["i-notes", "i-updater"], Some(3)),
        // Blocks a done item and an open one: the open one. It holds up as much as the next two,
        // and is newer, so it comes after them.
        pend("a-key", &["i-bundle", "i-sign"], Some(1)),
        // Above the same item: the one holding up more goes first, then the older.
        pend("a-older", &["i-sign"], Some(9)),
        pend("a-newer", &["i-sign"], Some(2)),
        // Blocks nothing open: the end of its item's goal.
        pend("a-done-only", &["i-bundle"], Some(5)),
        // Blocks nothing at all, but names a goal.
        pend("a-goal", &[], Some(1)),
        // Blocks nothing and names nothing: the end of the list.
        pend("a-loose", &[], None),
    ];
    let mut asks = asks.to_vec();
    asks[5].goal = Some("g-asks".into());
    let o = order::working_order(&w, &asks, &[]);
    assert_eq!(
        ids(&o),
        [
            "i-bundle",
            "a-older",
            "a-newer",
            "a-key",
            "i-sign",
            "a-host",
            "i-updater",
            "i-notes",
            "a-done-only",
            "i-sheet",
            "i-ws",
            "a-goal",
            "a-loose",
        ]
    );
    // The exit test, stated plainly: each ask comes right before, or in the run of asks right
    // before, the first open item it blocks.
    for (n, e) in o.iter().enumerate().filter(|(_, e)| e.kind == "ask") {
        let Some(above) = &e.above else { continue };
        let next_item = o[n..].iter().find(|x| x.kind == "item").unwrap();
        assert_eq!(&next_item.id, above, "{} sits above {above}", e.id);
        let first_open = w
            .items
            .iter()
            .find(|i| {
                i.open()
                    && asks
                        .iter()
                        .find(|a| a.id == e.id)
                        .unwrap()
                        .blocks
                        .contains(i.id.as_ref().unwrap())
            })
            .unwrap();
        assert_eq!(first_open.id.as_deref(), Some(above.as_str()));
    }
    assert_eq!(o[1].goal.as_deref(), Some("g-updater"));
    assert_eq!(o[12].goal, None);
}

#[test]
fn an_ask_whose_item_collides_with_a_live_claim_is_marked_and_moved_up() {
    let w = work::parse(ORDER_LIST, "checklist.md");
    let asks = [
        pend("a-key", &["i-sign"], Some(1)),
        pend("a-host", &["i-updater"], Some(3)),
        pend("a-sheet", &["i-ws"], Some(1)),
    ];
    let claim = |kind: &str, v: &str| registry::Claim {
        session: "s1".into(),
        kind: kind.into(),
        values: vec![v.into()],
        at: 1,
    };
    let live = [
        order::Live {
            session: "s1".into(),
            label: "claude/updater".into(),
            item: None,
            claims: vec![claim("paths", "crates/sy-service/src/**")],
        },
        order::Live {
            session: "s2".into(),
            label: "claude/ws".into(),
            item: Some("i-ws".into()),
            claims: Vec::new(),
        },
    ];
    let o = order::working_order(&w, &asks, &live);
    assert_eq!(
        ids(&o),
        [
            "a-host",
            "i-bundle",
            "a-key",
            "i-sign",
            "i-updater",
            "i-notes",
            "a-sheet",
            "i-sheet",
            "i-ws"
        ]
    );
    let b = o[0].before.as_ref().unwrap();
    assert_eq!(
        (b.label.as_str(), b.item.as_str(), b.why.as_str()),
        (
            "claude/updater",
            "i-updater",
            "claimed crates/sy-service/src/**"
        )
    );
    assert_eq!(o[6].before.as_ref().unwrap().why, "is on it");
    assert!(o[2].before.is_none(), "no claim reaches i-sign");
    // No live session, no marks: the same asks go back above their items.
    let calm = order::working_order(&w, &asks, &[]);
    assert!(calm.iter().all(|e| e.before.is_none()));
    assert_eq!(ids(&calm)[3], "a-host");

    // More held up beats older.
    let more = order::working_order(
        &w,
        &[
            pend("a-old", &["i-notes"], Some(30)),
            pend("a-wide", &["i-notes", "i-updater"], Some(1)),
            pend("a-x", &["i-updater"], Some(30)),
        ],
        &[],
    );
    assert_eq!(ids(&more)[2..6], ["a-wide", "a-x", "i-updater", "a-old"]);
}

// ------------------------------------------------------------------ copies (plan 14 §6, A3)

use crate::copies::{self, Record};

const COPIED: &str = "# Asks\n<!-- sy:asks copies=\"github:snds/synapse\" logins=\"sean=snds\" -->\n\n\
- [ ] Where are updates published? <a name=\"a-up\"></a>\n  \
<!-- sy:ask id=a-up kind=decide who=sean since=2026-10-18 options=\"releases repo | bucket\" -->\n\
- [ ] Send the fix-backs <a name=\"a-fix\"></a>\n  <!-- sy:ask id=a-fix kind=do who=sean since=2026-10-20 -->\n\
- [ ] Apple support replies <a name=\"a-apple\"></a>\n  <!-- sy:ask id=a-apple kind=wait who=apple since=2026-10-28 -->\n";

type Calls = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

/// A stand-in for gh: answers each call from the first matching (needle, reply) and records it.
fn fake_gh(
    replies: Vec<(&'static str, String)>,
) -> (impl FnMut(&[String]) -> Result<String, String>, Calls) {
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = calls.clone();
    let f = move |args: &[String]| {
        let line = args.join(" ");
        seen.borrow_mut().push(line.clone());
        replies
            .iter()
            .find(|(needle, _)| line.contains(needle))
            .map(|(_, r)| Ok(r.clone()))
            .unwrap_or_else(|| Err(format!("unexpected gh call: {line}")))
    };
    (f, calls)
}

const SETUP_ON: &str = r#"{"data":{"repository":{"id":"R1","hasDiscussionsEnabled":true,"discussionCategories":{"nodes":[{"id":"C0","name":"General","isAnswerable":false},{"id":"C9","name":"Q&A","isAnswerable":true}]}}}}"#;

#[test]
fn copies_are_off_until_the_header_names_a_repo() {
    let text = COPIED.replace(" copies=\"github:snds/synapse\"", "");
    let mut gh = |_: &[String]| -> Result<String, String> { panic!("no call when copies are off") };
    let err = copies::make(
        &text,
        "asks.md",
        "2026-10-29",
        &mut Record::default(),
        &mut gh,
    )
    .unwrap_err();
    assert!(err.contains("copies are off"), "{err}");
    let asks = asks::parse(COPIED, "asks.md", "2026-10-29");
    assert_eq!(
        copies::repo_of(&asks).unwrap(),
        ("snds".to_owned(), "synapse".to_owned())
    );
    assert_eq!(copies::login_of(&asks, "sean"), "snds");
}

#[test]
fn a_decide_ask_gets_a_qa_discussion_and_a_do_ask_an_issue() {
    let (mut gh, calls) = fake_gh(vec![
        ("hasDiscussionsEnabled", SETUP_ON.to_owned()),
        ("createDiscussion", r#"{"data":{"createDiscussion":{"discussion":{"url":"https://github.com/snds/synapse/discussions/7"}}}}"#.to_owned()),
        ("issue create", "https://github.com/snds/synapse/issues/41\n".to_owned()),
    ]);
    let mut record = Record::default();
    let (after, rep) =
        copies::make(COPIED, "p/asks.md", "2026-10-29", &mut record, &mut gh).unwrap();
    let kinds: Vec<(&str, &str)> = rep
        .made
        .iter()
        .map(|m| (m.id.as_str(), m.kind.as_str()))
        .collect();
    assert_eq!(kinds, [("a-up", "discussion"), ("a-fix", "issue")]);
    assert!(
        calls.borrow().iter().any(|c| c.contains("cat=C9")),
        "the Q&A category, not General"
    );
    assert!(
        rep.notes.iter().any(|n| n.contains("wait ask")),
        "{:?}",
        rep.notes
    );
    let parsed = asks::parse(&after, "p/asks.md", "2026-10-29");
    assert_eq!(
        parsed.get("a-up").unwrap().copy.as_deref(),
        Some("https://github.com/snds/synapse/discussions/7")
    );
    assert_eq!(
        parsed.get("a-fix").unwrap().copy.as_deref(),
        Some("https://github.com/snds/synapse/issues/41")
    );
    assert!(parsed.get("a-apple").unwrap().copy.is_none());
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    assert_eq!(record.copies.len(), 2);
    // The body points back at the file and names whose answer counts.
    let body = copies::body(&parsed, parsed.get("a-up").unwrap());
    assert!(
        body.contains("`p/asks.md` as `a-up`") && body.contains("Only @snds's answer"),
        "{body}"
    );
}

#[test]
fn a_copy_in_the_record_is_linked_not_made_again() {
    let mut record = Record::default();
    record.copies.insert(
        "asks.md#a-up".to_owned(),
        "https://github.com/snds/synapse/discussions/7".to_owned(),
    );
    record.copies.insert(
        "asks.md#a-fix".to_owned(),
        "https://github.com/snds/synapse/issues/41".to_owned(),
    );
    let mut gh = |a: &[String]| -> Result<String, String> {
        Err(format!("no call expected: {}", a.join(" ")))
    };
    let (after, rep) = copies::make(COPIED, "asks.md", "2026-10-29", &mut record, &mut gh).unwrap();
    assert!(
        rep.made.iter().all(|m| m.recorded) && rep.made.len() == 2,
        "{rep:?}"
    );
    assert!(after.contains("copy=https://github.com/snds/synapse/discussions/7"));
}

#[test]
fn no_discussions_means_no_copy_never_an_issue() {
    let (mut gh, calls) = fake_gh(vec![
        ("hasDiscussionsEnabled", r#"{"data":{"repository":{"id":"R1","hasDiscussionsEnabled":false,"discussionCategories":{"nodes":[]}}}}"#.to_owned()),
        ("issue create", "https://github.com/snds/synapse/issues/41\n".to_owned()),
    ]);
    let (after, rep) = copies::make(
        COPIED,
        "asks.md",
        "2026-10-29",
        &mut Record::default(),
        &mut gh,
    )
    .unwrap();
    assert_eq!(
        rep.made.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["a-fix"]
    );
    assert!(
        rep.notes
            .iter()
            .any(|n| n.contains("Discussions isn't turned on")),
        "{:?}",
        rep.notes
    );
    assert_eq!(
        calls
            .borrow()
            .iter()
            .filter(|c| c.contains("issue create"))
            .count(),
        1,
        "only the do ask"
    );
    assert!(
        asks::parse(&after, "asks.md", "2026-10-29")
            .get("a-up")
            .unwrap()
            .copy
            .is_none()
    );
}

fn linked() -> String {
    COPIED
        .replace("options=\"releases repo | bucket\" -->", "copy=https://github.com/snds/synapse/discussions/7\n       options=\"releases repo | bucket\" -->")
        .replace("since=2026-10-20 -->", "since=2026-10-20 copy=https://github.com/snds/synapse/issues/41 -->")
}

fn discussion_answer(login: &str, body: &str) -> String {
    format!(
        r#"{{"data":{{"repository":{{"discussion":{{"url":"https://github.com/snds/synapse/discussions/7","answer":{{"body":{},"url":"https://github.com/snds/synapse/discussions/7#discussioncomment-9","author":{{"login":"{login}"}}}}}}}}}}}}"#,
        serde_json::json!(body)
    )
}

fn closed_issue(closer: &str, comment_by: &str) -> String {
    format!(
        r#"{{"data":{{"repository":{{"issue":{{"url":"https://github.com/snds/synapse/issues/41","state":"CLOSED","comments":{{"nodes":[{{"body":"Sent both.","url":"https://github.com/snds/synapse/issues/41#issuecomment-3","author":{{"login":"{comment_by}"}}}}]}},"timelineItems":{{"nodes":[{{"actor":{{"login":"{closer}"}}}}]}}}}}}}}}}"#
    )
}

#[test]
fn answers_by_who_come_back_word_for_word() {
    let text = linked();
    assert!(
        asks::parse(&text, "asks.md", "2026-10-29")
            .problems
            .is_empty()
    );
    let (mut gh, _) = fake_gh(vec![
        (
            "discussion(number",
            discussion_answer(
                "snds",
                "The releases repo.\n\nPublic, so the updater can read it.",
            ),
        ),
        ("issue(number", closed_issue("snds", "snds")),
    ]);
    let rep = copies::sync(&text, "asks.md", "2026-10-29", &mut gh).unwrap();
    let got: Vec<(&str, &str, &str)> = rep
        .found
        .iter()
        .map(|f| (f.id.as_str(), f.words.as_str(), f.by.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                "a-up",
                "The releases repo. Public, so the updater can read it.",
                "sean"
            ),
            ("a-fix", "Sent both.", "sean")
        ]
    );
    let after = copies::apply(&text, &rep.found, "2026-10-29").unwrap();
    let parsed = asks::parse(&after, "asks.md", "2026-10-29");
    let up = parsed.get("a-up").unwrap();
    assert_eq!(
        (up.status.as_str(), up.via.as_deref(), up.by.as_deref()),
        ("answered", Some("github"), Some("sean"))
    );
    assert_eq!(parsed.get("a-fix").unwrap().status, "done");
}

#[test]
fn someone_elses_answer_or_close_is_reported_not_taken() {
    let text = linked();
    let (mut gh, _) = fake_gh(vec![
        (
            "discussion(number",
            discussion_answer("helpful-bot", "Use a bucket."),
        ),
        ("issue(number", closed_issue("someone", "snds")),
    ]);
    let rep = copies::sync(&text, "asks.md", "2026-10-29", &mut gh).unwrap();
    assert!(rep.found.is_empty(), "{:?}", rep.found);
    assert!(
        rep.notes
            .iter()
            .any(|n| n.contains("@helpful-bot's, not @snds's")),
        "{:?}",
        rep.notes
    );
    assert!(
        rep.notes.iter().any(|n| n.contains("closed by @someone")),
        "{:?}",
        rep.notes
    );
    // Sean closing without a comment records nothing either.
    let (mut gh, _) = fake_gh(vec![
        (
            "discussion(number",
            r#"{"data":{"repository":{"discussion":{"url":"x","answer":null}}}}"#.to_owned(),
        ),
        ("issue(number", closed_issue("snds", "someone")),
    ]);
    let rep = copies::sync(&text, "asks.md", "2026-10-29", &mut gh).unwrap();
    assert!(
        rep.found.is_empty() && rep.notes.iter().any(|n| n.contains("without a comment")),
        "{rep:?}"
    );
}

#[test]
fn a_file_and_copy_that_disagree_are_both_shown() {
    let answered = asks::answer(
        &linked(),
        "a-up",
        &asks::Answer {
            words: "The bucket.".to_owned(),
            by: "sean".to_owned(),
            via: "app".to_owned(),
        },
        "2026-10-29",
    )
    .unwrap();
    let (mut gh, _) = fake_gh(vec![
        ("discussion(number", discussion_answer("snds", "The releases repo.")),
        ("issue(number", r#"{"data":{"repository":{"issue":{"url":"x","state":"OPEN","comments":{"nodes":[]},"timelineItems":{"nodes":[]}}}}}"#.to_owned()),
    ]);
    let rep = copies::sync(&answered, "asks.md", "2026-10-29", &mut gh).unwrap();
    assert!(rep.found.is_empty());
    assert!(
        rep.notes.iter().any(|n| n.contains("disagree")
            && n.contains("The bucket.")
            && n.contains("The releases repo.")),
        "{:?}",
        rep.notes
    );
}

#[test]
fn a_copy_link_is_written_once_and_kept_through_an_answer() {
    let once = asks::set_copy(
        COPIED,
        "a-up",
        "https://github.com/snds/synapse/discussions/7",
        "2026-10-29",
    )
    .unwrap();
    assert!(
        asks::set_copy(
            &once,
            "a-up",
            "https://github.com/snds/synapse/discussions/8",
            "2026-10-29"
        )
        .is_err()
    );
    assert!(
        asks::set_copy(COPIED, "a-up", "docs/x.md", "2026-10-29").is_err(),
        "only a web link"
    );
    let answered = asks::answer(
        &once,
        "a-up",
        &asks::Answer {
            words: "Yes.".into(),
            by: "sean".into(),
            via: "app".into(),
        },
        "2026-10-29",
    )
    .unwrap();
    assert_eq!(
        asks::parse(&answered, "asks.md", "2026-10-29")
            .get("a-up")
            .unwrap()
            .copy
            .as_deref(),
        Some("https://github.com/snds/synapse/discussions/7")
    );
}

mod claim;
mod contend;
mod handoff;
mod hub;
mod kit;
mod lease;
mod pair;
mod phone;
mod removal;
mod signin;
mod stream;
mod transport;
