//! L5.6: the git commit guard's blocks, placed and taken out byte for byte.

use std::path::Path;
use std::process::Command;

use super::*;
use crate::install;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
}

fn repo() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    git(d.path(), &["init", "-q"]);
    d
}

const SY: &str = "/opt/sy/bin/sy";

#[test]
fn the_block_goes_after_the_first_line_and_comes_out_exactly() {
    let b = block("pre-commit", Path::new(SY), None);
    assert!(b.contains("sessions guard pre-commit --staged-z"), "{b}");
    assert!(
        b.contains("if [ -x /opt/sy/bin/sy ]"),
        "fails open without sy: {b}"
    );

    let mine = "#!/usr/bin/env bash\nnpm test\nexit 0\n";
    let with = with_block(mine, &b).unwrap();
    assert!(
        with.starts_with(&format!("#!/usr/bin/env bash\n{b}npm test")),
        "{with}"
    );
    assert_eq!(without_block(&with), mine);
    assert_eq!(with_block(&with, &b).unwrap(), with, "placed once");

    let made = with_block("", &b).unwrap();
    assert!(made.starts_with("#!/bin/sh\n# sy:begin guard"));
    assert!(nothing_else(&without_block(&made)));

    assert!(with_block("#!/usr/bin/env python3\nprint(1)\n", &b).is_err());
    assert!(with_block("no shebang\n", &b).is_err());
    let store = block(
        "commit-msg",
        Path::new(SY),
        Some(Path::new("/tmp/the store")),
    );
    assert!(
        store.contains("commit-msg \"$1\" --store '/tmp/the store'"),
        "{store}"
    );
}

#[test]
fn a_windows_path_reaches_the_shell_as_it_is() {
    let b = block("pre-commit", Path::new(r"C:\Users\a $b\sy.exe"), None);
    assert!(b.contains(r"if [ -x 'C:\Users\a $b\sy.exe' ]"), "{b}");
}

#[test]
fn setup_plans_both_hooks_writes_them_runnable_and_undoes_them() {
    let d = repo();
    let hooks = d.path().join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let theirs = "#!/bin/sh\necho theirs\n";
    std::fs::write(hooks.join("pre-commit"), theirs).unwrap();

    let p = plan(d.path(), Path::new(SY), None).unwrap();
    assert_eq!(p.writes.len(), 2, "{:?}", p.skipped);
    let backups = tempfile::tempdir().unwrap();
    let records = install::apply(&p, backups.path(), "2026-11-16T00:00:00Z").unwrap();
    assert!(records.iter().all(is_guard));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for h in HOOKS {
            let mode = std::fs::metadata(hooks.join(h))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111, "{h} runs");
        }
    }
    assert!(
        install::reach(&records)
            .iter()
            .all(|(_, s)| *s == "in place")
    );
    let again = plan(d.path(), Path::new(SY), None).unwrap();
    assert!(again.writes.is_empty(), "already in place");

    let r = install::uninstall(&records);
    assert_eq!(r.restored.len(), 1, "{r:?}");
    assert_eq!(r.deleted.len(), 1, "{r:?}");
    assert_eq!(
        std::fs::read_to_string(hooks.join("pre-commit")).unwrap(),
        theirs
    );
    assert!(!hooks.join("commit-msg").exists());
}

#[test]
fn a_later_edit_keeps_its_lines_and_a_managed_folder_is_left_alone() {
    let d = repo();
    let p = plan(d.path(), Path::new(SY), None).unwrap();
    let backups = tempfile::tempdir().unwrap();
    let records = install::apply(&p, backups.path(), "2026-11-16T00:00:00Z").unwrap();
    let pre = d.path().join(".git/hooks/pre-commit");
    let edited = format!(
        "{}cargo fmt --check\n",
        std::fs::read_to_string(&pre).unwrap()
    );
    std::fs::write(&pre, &edited).unwrap();
    let r = install::uninstall(&records);
    assert!(
        r.unblocked.len() == 1 && Path::new(&r.unblocked[0]).ends_with("hooks/pre-commit"),
        "{r:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&pre).unwrap(),
        "#!/bin/sh\ncargo fmt --check\n"
    );

    git(d.path(), &["config", "core.hooksPath", ".husky/_"]);
    let p = plan(d.path(), Path::new(SY), None).unwrap();
    assert!(p.writes.is_empty());
    assert!(
        p.skipped[0].why.contains("core.hooksPath") && p.skipped[0].why.contains("sessions guard"),
        "{:?}",
        p.skipped
    );
}
