//! Watch's tests, on a made-up device: every command and file is answered by hand, so each check
//! is shown finding its problem, and staying quiet when there is none.
use crate::watch::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");
/// 2026-11-04 12:00:00 UTC.
const NOW: i64 = 1_793_793_600;

#[derive(Default)]
struct Device {
    /// "program arg arg" → (code, stdout).
    commands: BTreeMap<String, (i32, String)>,
    files: BTreeMap<PathBuf, String>,
    asked: RefCell<Vec<String>>,
}

impl Device {
    fn healthy() -> Self {
        let mut d = Self::default();
        d.cmd("gh auth status --json hosts", 0, r#"{"hosts":{"github.com":[{"state":"success","active":true,"host":"github.com","login":"snds","tokenSource":"keyring","gitProtocol":"https"}]}}"#);
        d.cmd("gh api -i --hostname github.com user", 0, "HTTP/2.0 200 OK\r\nDate: Wed, 04 Nov 2026 12:00:30 GMT\r\nX-Oauth-Scopes: repo\r\n\r\n{\"login\":\"snds\"}");
        d.cmd(
            "git config --global --get-all credential.https://github.com.helper",
            0,
            "\n!/opt/homebrew/bin/gh auth git-credential\n",
        );
        d.cmd("fdesetup status", 0, "FileVault is On.\n");
        d.files
            .insert(PathBuf::from("/access/policy.toml"), POLICY.to_owned());
        d.files.insert(
            PathBuf::from("/home/.zshrc"),
            "export PATH=/opt/homebrew/bin:$PATH\n".into(),
        );
        d
    }
    fn cmd(&mut self, line: &str, code: i32, out: &str) {
        self.commands.insert(line.into(), (code, out.into()));
    }
    fn report(&self) -> Report {
        let run = |cmd: &str, args: &[&str], dir: Option<&Path>| {
            let line = std::iter::once(cmd)
                .chain(args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            let key = match dir {
                Some(d) => format!("{line} @{}", d.display()),
                None => line,
            };
            self.asked.borrow_mut().push(key.clone());
            self.commands.get(&key).map(|(code, out)| Out {
                code: *code,
                stdout: out.clone(),
                stderr: String::new(),
            })
        };
        let read = |p: &Path| self.files.get(p).cloned();
        let probe = Probe {
            run: &run,
            read: &read,
            home: Some(PathBuf::from("/home")),
            os: "macos",
            now: NOW,
            access: Some(PathBuf::from("/access")),
            repos: vec![],
            hostname: "Personal-MBP".into(),
        };
        crate::watch::run(&probe)
    }
}

fn checks(r: &Report) -> Vec<&str> {
    r.findings.iter().map(|f| f.check.as_str()).collect()
}

#[test]
fn a_healthy_device_is_quiet_but_says_what_it_looked_at() {
    let r = Device::healthy().report();
    // Only the access process (not started in this made-up device) is reported.
    assert_eq!(checks(&r), ["watch.access"], "{r:#?}");
    for c in [
        "watch.gh-token",
        "watch.token-expiry",
        "watch.clock",
        "watch.gh-account",
        "watch.git-credential",
        "watch.shell-leftovers",
        "watch.disk-encryption",
        "watch.policy",
    ] {
        assert!(r.ran.iter().any(|x| x == c), "{c} didn't run: {r:#?}");
    }
}

#[test]
fn last_nights_failure_an_expired_token_and_a_keychain_git_uses_instead_of_gh() {
    let mut d = Device::healthy();
    d.cmd("gh auth status --json hosts", 0, r#"{"hosts":{"github.com":[{"state":"error","error":"The token in keyring is invalid.","active":true,"host":"github.com","login":"snds","tokenSource":"keyring"}]}}"#);
    d.commands
        .remove("git config --global --get-all credential.https://github.com.helper");
    d.cmd("git config --get-all credential.helper", 0, "osxkeychain\n");
    let r = d.report();
    let token = r
        .findings
        .iter()
        .find(|f| f.check == "watch.gh-token")
        .unwrap();
    assert_eq!(token.level, Level::High);
    assert_eq!(
        token.summary,
        "gh can't sign in to github.com as snds: The token in keyring is invalid."
    );
    assert!(token.fix.starts_with("gh auth login"));
    // With gh signed out, the git check has nothing to compare against; once gh is back:
    let mut d2 = Device::healthy();
    d2.commands
        .remove("git config --global --get-all credential.https://github.com.helper");
    d2.cmd("git config --get-all credential.helper", 0, "osxkeychain\n");
    let r2 = d2.report();
    let git = r2
        .findings
        .iter()
        .find(|f| f.check == "watch.git-credential")
        .unwrap();
    assert!(
        git.summary.contains("from osxkeychain, not from gh"),
        "{}",
        git.summary
    );
    assert_eq!(git.fix, "gh auth setup-git");
}

#[test]
fn sp5s_leftover_blocks_are_found() {
    let mut d = Device::healthy();
    d.files.insert(PathBuf::from("/home/.zshenv"), "# >>> sy-sp5 (Synapse spike; remove with sp5.sh teardown) >>>\nexport PATH=\"/x/bin-zshenv:$PATH\"\n# <<< sy-sp5 <<<\n".into());
    let r = d.report();
    let f = r
        .findings
        .iter()
        .find(|f| f.check == "watch.shell-leftovers")
        .unwrap();
    assert_eq!(f.key, "watch.shell-leftovers/.zshenv/sy-sp5");
    assert!(
        f.summary.contains("~/.zshenv still holds a `sy-sp5` block"),
        "{}",
        f.summary
    );
}

#[test]
fn a_token_close_to_expiry_and_a_drifting_clock() {
    let mut d = Device::healthy();
    d.cmd("gh api -i --hostname github.com user", 0,
        "HTTP/2.0 200 OK\nDate: Wed, 04 Nov 2026 11:50:00 GMT\ngithub-authentication-token-expiration: 2026-11-10 12:00:00 UTC\n\n{\"login\":\"snds\"}");
    let r = d.report();
    let exp = r
        .findings
        .iter()
        .find(|f| f.check == "watch.token-expiry")
        .unwrap();
    assert_eq!(
        exp.summary,
        "snds's token on github.com expires in 6 day(s)"
    );
    assert_eq!(exp.level, Level::Medium);
    let clock = r
        .findings
        .iter()
        .find(|f| f.check == "watch.clock")
        .unwrap();
    assert_eq!(
        clock.summary,
        "This device's clock is 600 s ahead of GitHub's"
    );
}

#[test]
fn the_wrong_active_account_and_a_mismatched_token() {
    let mut d = Device::healthy();
    d.cmd("gh auth status --json hosts", 0, r#"{"hosts":{"github.com":[{"state":"success","active":true,"host":"github.com","login":"sean-acme"},{"state":"success","active":false,"host":"github.com","login":"snds"}]}}"#);
    let r = d.report();
    let acc = r
        .findings
        .iter()
        .find(|f| f.check == "watch.gh-account")
        .unwrap();
    assert!(acc.summary.contains("gh's active account is sean-acme, but personal-mbp's default identity is gh-personal (snds)"), "{}", acc.summary);
    assert_eq!(acc.fix, "gh auth switch --hostname github.com --user snds");
    // gh's /user answers for snds while gh thinks the active login is sean-acme.
    assert!(
        r.findings.iter().any(|f| f.key.ends_with("/mismatch")),
        "{r:#?}"
    );
}

#[test]
fn filevault_off_and_a_broken_policy() {
    let mut d = Device::healthy();
    d.cmd("fdesetup status", 0, "FileVault is Off.\n");
    d.files.insert(
        PathBuf::from("/access/policy.toml"),
        POLICY.replace("use = \"gh-personal\"", "use = \"nobody\""),
    );
    let r = d.report();
    assert!(checks(&r).contains(&"watch.disk-encryption"));
    let pol = r
        .findings
        .iter()
        .find(|f| f.check == "watch.policy")
        .unwrap();
    assert!(pol.summary.contains("error(s)"), "{}", pol.summary);
    // Most severe first.
    assert_eq!(r.findings[0].level, Level::High);
}

#[test]
fn a_repo_committing_as_the_wrong_identity() {
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("app");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(
        repo.join(".git/config"),
        "[remote \"origin\"]\n\turl = https://github.com/snds/app.git\n",
    )
    .unwrap();
    let mut dev = Device::healthy();
    dev.cmd(
        &format!("git config --get user.email @{}", repo.display()),
        0,
        "sean@acme-employer.example\n",
    );
    let run = |cmd: &str, args: &[&str], dir: Option<&Path>| {
        let line = std::iter::once(cmd)
            .chain(args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        let key = match dir {
            Some(d) => format!("{line} @{}", d.display()),
            None => line,
        };
        dev.commands.get(&key).map(|(code, out)| Out {
            code: *code,
            stdout: out.clone(),
            stderr: String::new(),
        })
    };
    let read = |p: &Path| dev.files.get(p).cloned();
    let probe = Probe {
        run: &run,
        read: &read,
        home: None,
        os: "macos",
        now: NOW,
        access: Some(PathBuf::from("/access")),
        repos: vec![repo.clone()],
        hostname: "personal-mbp".into(),
    };
    let r = crate::watch::run(&probe);
    let f = r
        .findings
        .iter()
        .find(|f| f.check == "watch.commit-identity")
        .unwrap();
    assert!(f.summary.contains("commits as sean@acme-employer.example, but its identity commits as personal@example.com"), "{}", f.summary);
}

#[test]
fn watch_never_asks_gh_for_a_token() {
    let d = Device::healthy();
    let _ = d.report();
    for asked in d.asked.borrow().iter() {
        assert!(
            !asked.contains("--show-token") && !asked.contains("auth token"),
            "{asked}"
        );
    }
}

#[test]
fn a_problem_is_announced_once() {
    let mut d = Device::healthy();
    d.cmd("fdesetup status", 0, "FileVault is Off.\n");
    let first = d.report();
    let again = d.report();
    let new: Vec<&str> = new_since(None, &first)
        .iter()
        .map(|f| f.check.as_str())
        .collect();
    assert!(new.contains(&"watch.disk-encryption"));
    assert!(
        new_since(Some(&first), &again).is_empty(),
        "nothing new the second time"
    );
    // Fixed, then back: announced again.
    let fixed = Device::healthy().report();
    let back = d.report();
    assert_eq!(new_since(Some(&fixed), &back).len(), 1);
}

#[test]
fn dates_read_without_a_date_library() {
    assert_eq!(parse_expiry("1970-01-01 00:00:00 UTC"), Some(0));
    assert_eq!(parse_expiry("2026-11-04 12:00:00 UTC"), Some(NOW));
    assert_eq!(parse_http_date("Wed, 04 Nov 2026 12:00:00 GMT"), Some(NOW));
    assert_eq!(parse_expiry("not a date"), None);
}

#[test]
fn the_doors_install_is_neither_a_leftover_nor_a_diverging_helper() {
    let mut d = Device::healthy();
    d.files.insert(
        PathBuf::from("/home/.zshenv"),
        "# >>> sy-doors >>>\nexport PATH=\"/x/shim:$PATH\"\n# <<< sy-doors <<<\n".into(),
    );
    d.cmd(
        "git config --global --get-all credential.https://github.com.helper",
        0,
        "\n!'/Users/x/bin/sy' git-credential\n",
    );
    let r = d.report();
    assert!(!checks(&r).contains(&"watch.shell-leftovers"), "{r:#?}");
    assert!(!checks(&r).contains(&"watch.git-credential"), "{r:#?}");
}

#[test]
fn a_broken_audit_chain_is_critical() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().to_path_buf();
    crate::audit::append(
        &dir,
        crate::audit::Decision {
            kind: "decide".into(),
            target: "x".into(),
            ..Default::default()
        },
    )
    .unwrap();
    crate::audit::append(
        &dir,
        crate::audit::Decision {
            kind: "decide".into(),
            target: "y".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let mut dev = Device::healthy();
    dev.files.insert(dir.join("policy.toml"), POLICY.to_owned());
    let report = |dev: &Device| {
        let run = |cmd: &str, args: &[&str], _: Option<&Path>| {
            let line = std::iter::once(cmd)
                .chain(args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            dev.commands.get(&line).map(|(code, out)| Out {
                code: *code,
                stdout: out.clone(),
                stderr: String::new(),
            })
        };
        let read = |p: &Path| dev.files.get(p).cloned();
        crate::watch::run(&Probe {
            run: &run,
            read: &read,
            home: None,
            os: "macos",
            now: NOW,
            access: Some(dir.clone()),
            repos: vec![],
            hostname: "personal-mbp".into(),
        })
    };
    assert!(
        !checks(&report(&dev)).contains(&"watch.audit"),
        "an intact chain is quiet"
    );
    let log = crate::audit::log_path(&dir);
    let text = std::fs::read_to_string(&log).unwrap();
    std::fs::write(&log, text.lines().next().unwrap().to_owned() + "\n").unwrap();
    let r = report(&dev);
    let f = r
        .findings
        .iter()
        .find(|f| f.check == "watch.audit")
        .unwrap();
    assert_eq!(f.level, Level::Critical);
    assert!(f.summary.contains("cut short"), "{}", f.summary);
}

#[test]
fn a_gateway_entry_gone_from_an_app_is_a_finding() {
    use crate::surfaces::{Shape, Target, apply, plan};
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("access");
    let sy = t.path().join("sy");
    std::fs::write(&sy, "").unwrap();
    let cfg = t.path().join("claude.json");
    std::fs::write(&cfg, "{\"mcpServers\": {}}\n").unwrap();
    let target = Target {
        apps: vec!["claude-code".into()],
        path: cfg.clone(),
        key: "mcpServers".into(),
        shape: Shape::Typed,
        placement: None,
    };
    let services = vec!["linear".to_owned()];
    let p = plan(&dir, std::slice::from_ref(&target), &sy, &services);
    apply(&dir, &p, &sy, "2026-11-07T10:00:00Z").unwrap();
    let mut dev = Device::healthy();
    dev.files.insert(dir.join("policy.toml"), POLICY.to_owned());
    let report = |dev: &Device| {
        let run = |cmd: &str, args: &[&str], _: Option<&Path>| {
            let line = std::iter::once(cmd)
                .chain(args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            dev.commands.get(&line).map(|(code, out)| Out {
                code: *code,
                stdout: out.clone(),
                stderr: String::new(),
            })
        };
        let read = |p: &Path| dev.files.get(p).cloned();
        crate::watch::run(&Probe {
            run: &run,
            read: &read,
            home: None,
            os: "macos",
            now: NOW,
            access: Some(dir.clone()),
            repos: vec![],
            hostname: "personal-mbp".into(),
        })
    };
    assert!(
        !report(&dev)
            .findings
            .iter()
            .any(|f| f.check == "watch.surfaces"),
        "in place: quiet"
    );
    // The app rewrote its config without the entry.
    std::fs::write(&cfg, "{\"mcpServers\": {}}\n").unwrap();
    let r = report(&dev);
    let f = r
        .findings
        .iter()
        .find(|f| f.check == "watch.surfaces")
        .unwrap();
    assert!(
        f.summary.contains("linear-sy") && f.summary.contains("is gone"),
        "{}",
        f.summary
    );
    assert!(f.fix.contains("sy access surfaces --apply"), "{}", f.fix);
    // Put back, and `sy` registered by its real path: quiet again.
    let sy = std::fs::canonicalize(&sy).unwrap();
    let p = plan(&dir, std::slice::from_ref(&target), &sy, &services);
    apply(&dir, &p, &sy, "2026-11-17T10:00:00Z").unwrap();
    crate::daemon::Registry::register(&dir, &sy, crate::daemon::Role::Helper).unwrap();
    assert!(
        !report(&dev)
            .findings
            .iter()
            .any(|f| f.check == "watch.surfaces"),
        "registered and unchanged: quiet"
    );
    // A rebuild changes `sy`, so the access process refuses it until you register it again.
    std::fs::write(&sy, "a newer build").unwrap();
    let r = report(&dev);
    let f = r
        .findings
        .iter()
        .find(|f| f.check == "watch.surfaces")
        .unwrap();
    assert!(
        f.summary.contains("linear-sy") && f.summary.contains("rebuilt since you registered it"),
        "{}",
        f.summary
    );
    assert!(
        f.fix.contains("sy-access register helper ") && f.fix.contains(&sy.display().to_string()),
        "{}",
        f.fix
    );
}

#[test]
fn hosted_surfaces_remind_once_the_checklist_is_started() {
    // Not started: quiet, so a new device isn't nagged before anyone has looked.
    let r = Device::healthy().report();
    assert!(!r.ran.iter().any(|c| c == "watch.hosted"), "{:?}", r.ran);
    let mut dev = Device::healthy();
    dev.files.insert(
        PathBuf::from("/access/hosted.toml"),
        "[[environment]]\nname = \"Default\"\nrepos = [\"github.com/snds/app\", \"github.com/acme-employer/app\"]\ngithub = [\"snds\"]\n".into(),
    );
    // claude.ai's Linear connector checked off 3 days ago; ChatGPT's never.
    dev.files.insert(
        PathBuf::from("/access/hosted-checks.json"),
        r#"{"connector:claude.ai:linear": {"date": "2026-11-01", "state": "off"}}"#.into(),
    );
    let r = dev.report();
    let hosted: Vec<(&str, Level)> = r
        .findings
        .iter()
        .filter(|f| f.check == "watch.hosted")
        .map(|f| (f.key.as_str(), f.level))
        .collect();
    assert_eq!(
        hosted,
        [
            ("watch.hosted/environment:Default", Level::Medium),
            ("watch.hosted/connector:chatgpt:linear", Level::Low),
        ],
        "{:?}",
        r.findings
    );
    let env = r
        .findings
        .iter()
        .find(|f| f.key.ends_with("Default"))
        .unwrap();
    assert!(
        env.summary.contains("reaches acme-employer"),
        "{}",
        env.summary
    );
    assert!(
        env.fix
            .contains("sy access hosted --done environment:Default")
    );
}
