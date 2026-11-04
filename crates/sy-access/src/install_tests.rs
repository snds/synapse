//! Item 11's tests, in a made-up home folder with the real git: install, nothing to do the second
//! time, uninstall byte for byte, your later edits kept, and an agent refused.
use crate::install::*;
use std::path::Path;

fn places(d: &Path) -> Places {
    Places {
        home: d.join("home"),
        access: d.join("access"),
        sy: d.join("bin/sy"),
        git: "git".into(),
    }
}

fn git(p: &Places, args: &[&str]) -> String {
    let o = std::process::Command::new("git")
        .env("HOME", &p.home)
        .env_remove("GIT_CONFIG_GLOBAL")
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn setup(d: &Path) -> Places {
    let p = places(d);
    std::fs::create_dir_all(&p.home).unwrap();
    std::fs::write(p.home.join(".zshrc"), "export EDITOR=vim\n").unwrap();
    std::fs::write(p.home.join(".gitconfig"), "[user]\n\tname = Pat\n[credential \"https://github.com\"]\n\thelper = \n\thelper = !/opt/homebrew/bin/gh auth git-credential\n").unwrap();
    p
}

#[test]
fn install_writes_the_plan_and_a_second_run_has_nothing_to_do() {
    let d = tempfile::tempdir().unwrap();
    let p = setup(d.path());
    let pl = plan(&p);
    let modes: Vec<&str> = pl.changes.iter().map(|c| c.mode.as_str()).collect();
    assert_eq!(
        modes,
        [
            "generated-file",
            "marked-block",
            "marked-block",
            "git-config"
        ]
    );
    assert!(
        pl.changes[3]
            .what
            .contains("replacing !/opt/homebrew/bin/gh auth git-credential"),
        "{}",
        pl.changes[3].what
    );
    // The plan wrote nothing.
    assert!(!p.shim_dir().join("gh").exists());
    apply(&p, &pl, "2026-11-04T12:00:00Z").unwrap();
    let shim = std::fs::read_to_string(p.shim_dir().join("gh")).unwrap();
    assert!(shim.contains("gh --shim-dir"));
    for f in [".zshenv", ".zshrc"] {
        let t = std::fs::read_to_string(p.home.join(f)).unwrap();
        assert!(
            t.contains(BEGIN) && t.contains(&p.shim_dir().display().to_string()),
            "{f}: {t}"
        );
    }
    assert!(
        std::fs::read_to_string(p.home.join(".zshrc"))
            .unwrap()
            .starts_with("export EDITOR=vim\n")
    );
    let helpers = git(
        &p,
        &[
            "config",
            "--global",
            "--get-all",
            "credential.https://github.com.helper",
        ],
    );
    assert_eq!(helpers, format!("\n!'{}' git-credential\n", p.sy.display()));
    assert_eq!(
        git(
            &p,
            &[
                "config",
                "--global",
                "--get",
                "credential.https://github.com.useHttpPath"
            ]
        )
        .trim(),
        "true"
    );
    assert!(
        plan(&p).installed,
        "nothing left to do: {:?}",
        plan(&p).changes
    );
}

#[test]
fn uninstall_puts_every_byte_back() {
    let d = tempfile::tempdir().unwrap();
    let p = setup(d.path());
    let before_rc = std::fs::read(p.home.join(".zshrc")).unwrap();
    let before_git = std::fs::read(p.home.join(".gitconfig")).unwrap();
    apply(&p, &plan(&p), "2026-11-04T12:00:00Z").unwrap();
    let r = uninstall(&p);
    assert_eq!(std::fs::read(p.home.join(".zshrc")).unwrap(), before_rc);
    assert_eq!(
        std::fs::read(p.home.join(".gitconfig")).unwrap(),
        before_git
    );
    assert!(
        !p.home.join(".zshenv").exists(),
        "the install made it, so it's gone"
    );
    assert!(!p.shim_dir().exists());
    assert_eq!(r.restored.len(), 2, "{r:?}");
    assert_eq!(r.deleted.len(), 2, "{r:?}");
    assert!(r.kept.is_empty(), "{r:?}");
    assert!(load_records(&p.access).is_empty());
}

#[test]
fn edits_made_after_the_install_survive_the_uninstall() {
    let d = tempfile::tempdir().unwrap();
    let p = setup(d.path());
    apply(&p, &plan(&p), "2026-11-04T12:00:00Z").unwrap();
    // You add a line to .zshrc, and set something in git config, after installing.
    let rc = p.home.join(".zshrc");
    let t = std::fs::read_to_string(&rc).unwrap();
    std::fs::write(&rc, format!("{t}alias ll='ls -l'\n")).unwrap();
    git(&p, &["config", "--global", "pull.rebase", "true"]);
    let r = uninstall(&p);
    let rc_after = std::fs::read_to_string(&rc).unwrap();
    assert!(!rc_after.contains(BEGIN), "{rc_after}");
    assert!(
        rc_after.contains("export EDITOR=vim") && rc_after.contains("alias ll"),
        "{rc_after}"
    );
    // git: the helper is back to gh's, your new setting stays.
    assert_eq!(
        git(
            &p,
            &[
                "config",
                "--global",
                "--get-all",
                "credential.https://github.com.helper"
            ]
        ),
        "\n!/opt/homebrew/bin/gh auth git-credential\n"
    );
    assert_eq!(
        git(&p, &["config", "--global", "--get", "pull.rebase"]).trim(),
        "true"
    );
    assert!(r.unblocked.len() >= 2, "{r:?}");
}

#[test]
fn a_file_changed_after_the_plan_stops_the_install() {
    let d = tempfile::tempdir().unwrap();
    let p = setup(d.path());
    let pl = plan(&p);
    std::fs::write(p.home.join(".zshrc"), "something else\n").unwrap();
    let e = apply(&p, &pl, "2026-11-04T12:00:00Z").unwrap_err();
    assert!(e.contains(".zshrc changed since the plan was made"), "{e}");
    // What was written before the stop is recorded, so uninstall still cleans it up.
    uninstall(&p);
    assert!(!p.shim_dir().join("gh").exists());
    assert!(!p.home.join(".zshenv").exists());
}

#[test]
fn an_agents_environment_is_recognised() {
    let none = |_: &str| None;
    assert_eq!(agent_sign(&none), None);
    let claude = |k: &str| (k == "CLAUDECODE").then(|| "1".to_owned());
    assert_eq!(agent_sign(&claude), Some("CLAUDECODE"));
    let empty = |k: &str| (k == "CURSOR_AGENT").then(String::new);
    assert_eq!(agent_sign(&empty), None, "an empty value isn't a sign");
}
