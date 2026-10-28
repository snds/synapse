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
