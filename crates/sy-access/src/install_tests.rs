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
        includes: vec![],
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

// Commit identity and `sy ssh`, from the policy (item 8).

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

fn with_policy(d: &Path, device: &str) -> Places {
    let mut p = setup(d);
    let policy = crate::policy::Policy::parse(POLICY).unwrap();
    p.includes = crate::gitconfig::includes(&policy, device, &p.access, &p.sy, &[]);
    p
}

/// A real repo with these remotes, and what git reads for `key` in it.
fn repo_value(p: &Places, name: &str, remotes: &[&str], key: &str) -> String {
    let r = p.home.join(name);
    std::fs::create_dir_all(&r).unwrap();
    git(p, &["init", "-q", r.to_str().unwrap()]);
    for (i, u) in remotes.iter().enumerate() {
        git(
            p,
            &[
                "-C",
                r.to_str().unwrap(),
                "remote",
                "add",
                &format!("r{i}"),
                u,
            ],
        );
    }
    git(p, &["-C", r.to_str().unwrap(), "config", "--get", key])
        .trim()
        .to_owned()
}

fn git_at_least_2_36() -> bool {
    let v = std::process::Command::new("git")
        .arg("--version")
        .output()
        .unwrap();
    let v = String::from_utf8_lossy(&v.stdout).into_owned();
    let mut it = v.split_whitespace().nth(2).unwrap_or("0.0").split('.');
    let major: u32 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let minor: u32 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    (major, minor) >= (2, 36)
}

#[test]
fn each_repo_commits_as_the_identity_its_remotes_route_to() {
    if !git_at_least_2_36() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let p = with_policy(d.path(), "work-mbp");
    apply(&p, &plan(&p), "2026-11-08T12:00:00Z").unwrap();
    // Owner case doesn't matter; https and SSH both match.
    assert_eq!(
        repo_value(&p, "a", &["https://github.com/SNDS/app.git"], "user.email"),
        "personal@example.com"
    );
    assert_eq!(
        repo_value(
            &p,
            "b",
            &["git@github.com:acme-employer/x.git"],
            "user.email"
        ),
        "sean@acme-employer.example"
    );
    // Any employer remote makes it the employer identity.
    assert_eq!(
        repo_value(
            &p,
            "c",
            &[
                "https://github.com/snds/app.git",
                "git@github.com:acme-employer/x.git"
            ],
            "user.email"
        ),
        "sean@acme-employer.example"
    );
    // Elsewhere: the person's own config, and no `sy ssh`.
    assert_eq!(
        repo_value(&p, "e", &["https://gitlab.com/snds/app.git"], "user.name"),
        "Pat"
    );
    assert_eq!(
        repo_value(
            &p,
            "f",
            &["https://gitlab.com/snds/app.git"],
            "core.sshCommand"
        ),
        ""
    );
    assert!(
        repo_value(&p, "g", &["git@github.com:snds/app.git"], "core.sshCommand").ends_with("' ssh")
    );
    assert!(plan(&p).installed, "{:?}", plan(&p).changes);
}

#[test]
fn a_device_without_the_class_cant_commit_in_its_repos() {
    if !git_at_least_2_36() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let p = with_policy(d.path(), "personal-mbp");
    apply(&p, &plan(&p), "2026-11-08T12:00:00Z").unwrap();
    assert_eq!(
        repo_value(&p, "a", &["https://github.com/snds/app.git"], "user.email"),
        "personal@example.com"
    );
    assert_eq!(
        repo_value(
            &p,
            "b",
            &["https://github.com/acme-employer/x.git"],
            "user.name"
        ),
        ""
    );
    let o = std::process::Command::new("git")
        .env("HOME", &p.home)
        .env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_AUTHOR_NAME")
        .env_remove("GIT_COMMITTER_NAME")
        .args([
            "-C",
            p.home.join("b").to_str().unwrap(),
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "x",
        ])
        .output()
        .unwrap();
    assert!(!o.status.success(), "git must refuse to commit here");
}

#[test]
fn a_changed_policy_and_uninstall_still_put_every_byte_back() {
    if !git_at_least_2_36() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let p = with_policy(d.path(), "personal-mbp");
    let before = std::fs::read(p.home.join(".gitconfig")).unwrap();
    apply(&p, &plan(&p), "2026-11-08T12:00:00Z").unwrap();
    // The policy moves on (another device's classes): the second install keeps the first backup.
    let policy = crate::policy::Policy::parse(POLICY).unwrap();
    let mut p2 = places(d.path());
    p2.includes = crate::gitconfig::includes(&policy, "work-mbp", &p2.access, &p2.sy, &[]);
    let pl = plan(&p2);
    assert!(!pl.installed);
    apply(&p2, &pl, "2026-11-08T13:00:00Z").unwrap();
    assert!(plan(&p2).installed, "{:?}", plan(&p2).changes);
    uninstall(&p2);
    assert_eq!(std::fs::read(p.home.join(".gitconfig")).unwrap(), before);
    assert!(!crate::gitconfig::dir(&p.access).exists());
}

#[test]
fn a_repo_with_no_remote_commits_as_its_workspaces_class() {
    use crate::workspaces::{DIRECT, REVIEW, load, set};
    if !git_at_least_2_36() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let mut p = setup(d.path());
    let policy = crate::policy::Policy::parse(POLICY).unwrap();
    let at = |n: &str| {
        let f = p.home.join(n);
        std::fs::create_dir_all(&f).unwrap();
        f
    };
    let (work, mine, inner) = (at("work [1]"), at("mine"), at("work [1]/hobby"));
    set(&p.access, &work, "employer", REVIEW).unwrap();
    set(&p.access, &mine, "personal", DIRECT).unwrap();
    set(&p.access, &inner, "personal", DIRECT).unwrap();
    p.includes = crate::gitconfig::includes(
        &policy,
        "work-mbp",
        &p.access,
        &p.sy,
        &load(&p.access).unwrap(),
    );
    apply(&p, &plan(&p), "2026-12-28T12:00:00Z").unwrap();
    let email = |name: &str, remotes: &[&str]| repo_value(&p, name, remotes, "user.email");
    let (job, me) = ("sean@acme-employer.example", "personal@example.com");
    assert_eq!(email("work [1]/a", &[]), job);
    assert_eq!(email("mine/a", &[]), me);
    // The nearest workspace wins, and outside any the person's own config stands.
    assert_eq!(email("work [1]/hobby/a", &[]), me);
    assert_eq!(repo_value(&p, "loose", &[], "user.name"), "Pat");
    // Between a remote and its workspace, the stricter class holds, both ways round.
    assert_eq!(
        email("mine/b", &["git@github.com:acme-employer/x.git"]),
        job
    );
    assert_eq!(email("work [1]/b", &["git@github.com:snds/x.git"]), job);

    // Another class: the doors' own files change, the person's config doesn't.
    let config = std::fs::read(p.home.join(".gitconfig")).unwrap();
    set(&p.access, &mine, "employer", REVIEW).unwrap();
    assert!(refresh_workspaces(&p.access, &policy, "work-mbp").unwrap() > 0);
    assert_eq!(
        refresh_workspaces(&p.access, &policy, "work-mbp").unwrap(),
        0
    );
    assert_eq!(email("mine/a", &[]), job);
    assert_eq!(std::fs::read(p.home.join(".gitconfig")).unwrap(), config);
    // And uninstalling still takes every file out.
    let r = uninstall(&p);
    assert!(r.kept.is_empty(), "{r:?}");
    assert!(!crate::gitconfig::dir(&p.access).exists());
}

#[test]
fn a_workspace_of_a_class_this_device_lacks_cant_be_committed_to() {
    if !git_at_least_2_36() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let mut p = setup(d.path());
    let policy = crate::policy::Policy::parse(POLICY).unwrap();
    let work = p.home.join("work");
    std::fs::create_dir_all(&work).unwrap();
    crate::workspaces::set(&p.access, &work, "employer", crate::workspaces::REVIEW).unwrap();
    let all = crate::workspaces::load(&p.access).unwrap();
    p.includes = crate::gitconfig::includes(&policy, "personal-mbp", &p.access, &p.sy, &all);
    apply(&p, &plan(&p), "2026-12-28T12:00:00Z").unwrap();
    assert_eq!(repo_value(&p, "work/a", &[], "user.name"), "");
}
