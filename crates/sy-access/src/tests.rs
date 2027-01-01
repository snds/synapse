use super::*;
use std::fs;

/// A workspace with two identities (personal `me`, employer `acme-me`), the owners that route to
/// them, and a stand-in resolver that answers the way the workspace's does.
fn workspace() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    fs::create_dir_all(r.join("02-shared-references/delivery-playbooks")).unwrap();
    fs::create_dir_all(r.join("09-tools")).unwrap();
    fs::write(
        r.join(DEVICES),
        serde_json::json!({
            "devices": [{"id": "laptop", "label": "Laptop", "default_identity": "me"}],
            "identities": [
                {"id": "me", "name": "Pat", "email": "pat@me.example", "class": "personal", "accounts": ["pat"],
                 "push": {"transport": "https", "credential": "gh-route"}},
                {"id": "acme-me", "name": "Pat", "email": "pat@acme.example", "class": "employer", "accounts": ["pat-acme"],
                 "push": {"transport": "https", "credential": "gh-route"}}
            ],
            "personal_markers": {"emails": [], "email_domains": ["me.example"]},
            "employer_allowlist": {"identity_ids": ["acme-me"], "email_domains": ["acme.example"]},
            "identity_rules": [{"id": "R1", "family": "*", "device": "laptop", "identity": "me", "mismatch": "flag"}],
            "invariants": [{"id": "I1", "text": "A personal identity never commits to an employer repo."}]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        r.join(OWNERS),
        serde_json::json!({
            "unknown_owner": {"conduct": "strict"},
            "owners": [
                {"host": "github.com", "owner": "pat", "class": "personal", "profile": "solo"},
                {"host": "github.com", "owner": "acme", "class": "employer", "profile": "reviewed"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        r.join(RESOLVER),
        r#"import json, sys
a = sys.argv[1:]
if a[0] == "device":
    print(json.dumps({"device": {"id": "laptop", "label": "Laptop"}, "hostname_known": True, "notice": None})); sys.exit(0)
repo = a[a.index("--repo") + 1] if "--repo" in a else a[1]
owner = repo.split("/")[0]
if a[0] == "repo":
    host = "bitbucket.org" if owner == "bb" else None
    print(json.dumps({"profile": {"pat": "solo", "acme": "reviewed"}.get(owner, "strict"), "remotes": [{"host": host, "owner": owner}]})); sys.exit(0)
if repo == "acme/wall":
    print(json.dumps({"expected": "acme-me", "allowed": ["acme-me"], "repo_class": "employer", "rule": "R1", "device": "laptop", "invariants_hit": ["I1"]})); sys.exit(1)
if repo == "broken/x":
    print("not json"); sys.exit(2)
cls = {"pat": "personal", "acme": "employer", "bb": "employer"}.get(owner, "unknown")
exp = {"personal": "me", "employer": "acme-me"}.get(cls, "me")
print(json.dumps({"expected": exp, "allowed": [exp] if cls != "unknown" else ["me", "acme-me"], "repo_class": cls, "rule": "R1", "device": "laptop", "invariants_hit": [], "notice": None}))
"#,
    )
    .unwrap();
    d
}

/// A home whose gh names `hosts` and whose git config is `gitconfig`.
fn home(hosts: Option<&str>, gitconfig: &str) -> (tempfile::TempDir, Env) {
    let h = tempfile::tempdir().unwrap();
    let cfg = h.path().join("cfg");
    if let Some(hosts) = hosts {
        fs::create_dir_all(cfg.join("gh")).unwrap();
        fs::write(cfg.join("gh/hosts.yml"), hosts).unwrap();
    }
    fs::write(h.path().join(".gitconfig"), gitconfig).unwrap();
    let env = Env {
        home: Some(h.path().to_path_buf()),
        xdg_config_home: Some(cfg),
        appdata: Some(h.path().join("appdata")),
        gh_config_dir: None,
        python: if cfg!(windows) { "python" } else { "python3" }.into(),
        git: "git".into(),
    };
    (h, env)
}

const ONE_LOGIN: &str =
    "github.com:\n    git_protocol: https\n    users:\n        pat:\n    user: pat\n";

#[test]
fn gh_config_is_found_where_gh_looks() {
    use std::path::PathBuf;
    let env = |xdg: Option<&str>| Env {
        home: Some(PathBuf::from("h")),
        xdg_config_home: xdg.map(PathBuf::from),
        appdata: Some(PathBuf::from("a")),
        gh_config_dir: None,
        python: String::new(),
        git: String::new(),
    };
    // XDG_CONFIG_HOME wins on every system, Windows included.
    assert_eq!(
        gh::default_dir(&env(Some("x"))),
        Some(PathBuf::from("x").join("gh"))
    );
    let plain = if cfg!(windows) {
        PathBuf::from("a").join("GitHub CLI")
    } else {
        PathBuf::from("h").join(".config").join("gh")
    };
    assert_eq!(gh::default_dir(&env(None)), Some(plain));
}

#[test]
fn gh_hosts_name_logins_and_never_keep_a_token() {
    let hosts = parse(
        "github.com:\n    users:\n        pat:\n        pat-acme:\n            oauth_token: gho_SECRET\n    user: pat\n    git_protocol: ssh\nghe.example:\n    oauth_token: gho_OLD\n    user: old\n",
    );
    assert_eq!(hosts.len(), 2);
    assert_eq!(hosts[0].active.as_deref(), Some("pat"));
    assert_eq!(
        hosts[0]
            .users
            .iter()
            .map(|u| (u.login.as_str(), u.plain_token))
            .collect::<Vec<_>>(),
        [("pat", false), ("pat-acme", true)]
    );
    assert_eq!(hosts[1].users.len(), 1);
    assert!(
        hosts[1].users[0].plain_token,
        "the older host-level token belongs to the active login"
    );
    assert!(!format!("{hosts:?}").contains("SECRET") && !format!("{hosts:?}").contains("OLD"));
}

fn parse(t: &str) -> Vec<gh::Host> {
    gh::parse(t)
}

#[test]
fn helpers_follow_gits_reset_rule() {
    let h = helpers(
        "credential.helper osxkeychain\ncredential.https://github.com.helper \ncredential.https://github.com.helper !gh auth git-credential\n",
    );
    let pairs: Vec<_> = h
        .iter()
        .map(|h| (h.scope.as_str(), h.command.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("all", "osxkeychain"),
            ("https://github.com", "!gh auth git-credential")
        ]
    );
}

#[test]
fn the_overview_joins_the_tables_to_what_the_device_holds() {
    let ws = workspace();
    let (_h, env) = home(
        Some(ONE_LOGIN),
        "[user]\n\tname = Pat\n\temail = pat@me.example\n[credential \"https://github.com\"]\n\thelper = \n\thelper = !gh auth git-credential\n",
    );
    let o = overview(ws.path(), &env);
    assert!(o.declared);
    assert_eq!(
        o.device
            .as_ref()
            .and_then(|d| d.default_identity.as_deref()),
        Some("me")
    );
    let me = &o.identities[0];
    assert!(me.accounts[0].signed_in && me.accounts[0].active);
    assert_eq!(me.accounts[0].token, "keychain");
    assert!(!o.identities[1].accounts[0].signed_in);
    assert_eq!(o.owners[1].identities, ["acme-me"]);
    assert_eq!(o.git.email_class.as_deref(), Some("personal"));
    assert_eq!(o.unknown_owner.as_deref(), Some("strict"));
    let ids: Vec<_> = o.findings.iter().map(|f| f.id.as_str()).collect();
    assert!(ids.contains(&"not-signed-in:pat-acme"), "{ids:?}");
    assert!(ids.contains(&"helper-not-routed"), "{ids:?}");
    let fix = o
        .findings
        .iter()
        .find(|f| f.id == "not-signed-in:pat-acme")
        .unwrap()
        .fix
        .clone()
        .unwrap();
    assert!(
        fix.ends_with("gh auth switch --hostname github.com --user pat"),
        "{fix}"
    );
}

#[test]
fn a_routed_helper_and_full_logins_leave_no_findings() {
    let ws = workspace();
    let both = "github.com:\n    users:\n        pat:\n        pat-acme:\n    user: pat\n";
    let (_h, env) = home(
        Some(both),
        "[user]\n\temail = pat@me.example\n[credential \"https://github.com\"]\n\thelper = /x/bin/git-credential-ws\n",
    );
    let o = overview(ws.path(), &env);
    assert!(o.findings.is_empty(), "{:?}", o.findings);
}

#[test]
fn a_workspace_without_tables_declares_nothing() {
    let d = tempfile::tempdir().unwrap();
    let (_h, env) = home(None, "");
    let o = overview(d.path(), &env);
    assert!(!o.declared && o.problem.is_none() && o.identities.is_empty());
    let r = resolve(d.path(), "pat/x", "claude", &env);
    assert_eq!(r.verdict, "undetermined");
}

#[test]
fn resolve_names_the_identity_and_never_a_token() {
    let ws = workspace();
    let (_h, env) = home(Some(ONE_LOGIN), "");
    let r = resolve(ws.path(), "pat/site", "cursor", &env);
    assert_eq!(
        (r.verdict, r.identity.as_deref(), r.account.as_deref()),
        ("ready", Some("me"), Some("pat"))
    );
    assert_eq!(r.profile.as_deref(), Some("solo"));
    assert_eq!(r.credential.as_deref(), Some("https · gh-route"));
    assert_eq!(r.grant, "none");
    assert_eq!(r.exit_code(), 0);
}

#[test]
fn resolve_fails_closed() {
    let ws = workspace();
    let (_h, env) = home(Some(ONE_LOGIN), "");
    let employer = resolve(ws.path(), "acme/app", "codex", &env);
    assert_eq!(
        (employer.verdict, employer.exit_code()),
        ("not-signed-in", 3)
    );
    assert_eq!(employer.identity.as_deref(), Some("acme-me"));
    let wall = resolve(ws.path(), "acme/wall", "claude", &env);
    assert_eq!((wall.verdict, wall.exit_code()), ("refused", 1));
    assert!(wall.account.is_none(), "a wall names no account");
    let stranger = resolve(ws.path(), "stranger/x", "claude", &env);
    assert_eq!(
        (stranger.verdict, stranger.identity.as_deref()),
        ("undetermined", None)
    );
    assert_eq!(
        resolve(ws.path(), "broken/x", "claude", &env).verdict,
        "undetermined"
    );
    let other_host = resolve(ws.path(), "bb/x", "claude", &env);
    assert_eq!(
        (other_host.verdict, other_host.host.as_deref()),
        ("undetermined", Some("bitbucket.org"))
    );
    assert!(
        other_host.account.is_none(),
        "a GitHub login isn't offered for another host"
    );
    assert_eq!(
        resolve(ws.path(), "--help", "claude", &env).verdict,
        "undetermined"
    );
    assert_eq!(
        resolve(ws.path(), "pat/x", "vim", &env).verdict,
        "undetermined"
    );
}

#[test]
fn installer_names_come_from_the_workspaces_own_tuple() {
    let src = "X = 1\nNAMES = (\"pin\", \"shims\", \"git-hooks\",\n         \"mcp\")\nACTIONS = (\"install\",)\n";
    assert_eq!(setup::names(src), ["pin", "shims", "git-hooks", "mcp"]);
    assert!(setup::names("nothing here").is_empty());
    assert!(setup::valid_arg("claude") && setup::valid_arg("host.example:8080"));
    assert!(!setup::valid_arg("a b") && !setup::valid_arg("x;rm") && !setup::valid_arg(""));
}

/// A workspace whose installers follow D147's contract in miniature: `plugin` (backed-up) and
/// `pin` (walls) each write one file, `--plan` previews it, `--approval` checks and spends the
/// approval before writing.
fn installer_workspace() -> (tempfile::TempDir, tempfile::TempDir, Env) {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    fs::create_dir_all(r.join("00-bootstrap/doctor")).unwrap();
    fs::write(r.join(setup::DOCTOR), "#!/bin/sh\n").unwrap();
    fs::write(r.join("00-bootstrap/doctor/approval.py"), "# stand-in\n").unwrap();
    fs::write(r.join("00-bootstrap/doctor/pin_lib.py"), "# stand-in\n").unwrap();
    fs::write(
        r.join(setup::INSTALLERS),
        r#"import hashlib, json, os, sys
NAMES = ("pin", "plugin")
# --approval FILE: the app's approval (D147)
action, spec, rest = sys.argv[1], sys.argv[2], sys.argv[3:]
name = spec.split("=")[0]
label = f"--{action}-{spec}"
target = os.path.join(os.path.dirname(os.path.abspath(__file__)), name + ".out")
changes = not os.path.exists(target)
text = f"+++ {target}\n" if changes else ""
sha = hashlib.sha256(f"{label}\n{text}".encode()).hexdigest()
if rest == ["--plan"]:
    print(json.dumps({"schema_version": 1, "label": label, "action": action, "changes": changes,
                      "risk": "backed-up" if name == "plugin" else "walls",
                      "plan_sha": sha if changes else None, "text": text}))
    sys.exit(0 if changes else 3)
if rest[:1] == ["--approval"]:
    rec = json.load(open(rest[1]))
    os.remove(rest[1])
    # Windows has no mode bits (Python reports 0o777), so the folder check is POSIX only.
    shared = os.name == "posix" and os.stat(os.path.dirname(rest[1])).st_mode & 0o077
    if shared or rec["label"] != label or rec["plan_sha"] != sha:
        print("installer refused: the changes differ from the approved plan", file=sys.stderr)
        sys.exit(4)
    open(target, "w").write(rec["by"])
    print(f"installed: {target}")
    sys.exit(0)
sys.exit(2)
"#,
    )
    .unwrap();
    let (h, mut env) = home(None, "");
    env.home = Some(h.path().to_path_buf());
    (ws, h, env)
}

#[test]
fn an_agent_can_only_file_a_request() {
    let (ws, _h, _env) = installer_workspace();
    let dir = tempfile::tempdir().unwrap();
    assert!(
        setup::request(
            ws.path(),
            dir.path(),
            "rm",
            None,
            "install",
            "why",
            "claude"
        )
        .unwrap_err()
        .contains("not one of")
    );
    assert!(
        setup::request(
            ws.path(),
            dir.path(),
            "plugin",
            Some("a b"),
            "install",
            "why",
            "claude"
        )
        .unwrap_err()
        .contains("plain")
    );
    assert!(
        setup::request(
            ws.path(),
            dir.path(),
            "plugin",
            None,
            "install",
            " ",
            "claude"
        )
        .unwrap_err()
        .contains("say why")
    );
    let r = setup::request(
        ws.path(),
        dir.path(),
        "plugin",
        None,
        "install",
        "hooks drifted",
        "codex",
    )
    .unwrap();
    assert_eq!((r.state.as_str(), r.from.as_str()), ("waiting", "codex"));
    assert_eq!(setup::requests(dir.path()).len(), 1);
    assert!(
        !ws.path().join("00-bootstrap/doctor/plugin.out").exists(),
        "a request runs nothing"
    );
}

#[test]
fn a_person_applies_exactly_the_previewed_plan() {
    let (ws, h, env) = installer_workspace();
    let dir = tempfile::tempdir().unwrap();
    let plan = setup::plan(ws.path(), &env, "plugin", None, "install").unwrap();
    assert!(plan.changes && plan.risk == "backed-up");
    let sha = plan.plan_sha.unwrap();
    let run = setup::apply(
        ws.path(),
        dir.path(),
        &env,
        "plugin",
        None,
        "install",
        setup::Approve {
            plan_sha: &sha,
            by: "person",
            request: None,
        },
    )
    .unwrap();
    assert!(run.ok, "{}", run.output);
    assert_eq!(
        fs::read_to_string(ws.path().join("00-bootstrap/doctor/plugin.out")).unwrap(),
        "person"
    );
    let approvals = h.path().join(".config/snds-workspace/control/approvals");
    assert_eq!(
        fs::read_dir(&approvals).unwrap().count(),
        0,
        "no approval left behind"
    );
    let stale = setup::apply(
        ws.path(),
        dir.path(),
        &env,
        "plugin",
        None,
        "install",
        setup::Approve {
            plan_sha: &sha,
            by: "person",
            request: None,
        },
    )
    .unwrap();
    assert!(
        !stale.ok && stale.exit_code == 4,
        "the plan changed: {}",
        stale.output
    );
    assert_eq!(setup::runs(dir.path(), 10).len(), 2);
    assert!(
        !setup::plan(ws.path(), &env, "plugin", None, "install")
            .unwrap()
            .changes
    );
    assert!(
        setup::apply(
            ws.path(),
            dir.path(),
            &env,
            "plugin",
            None,
            "install",
            setup::Approve {
                plan_sha: "zz",
                by: "person",
                request: None,
            },
        )
        .is_err()
    );
}

#[test]
fn standing_permissions_run_backed_up_requests_while_the_scripts_match() {
    let (ws, _h, env) = installer_workspace();
    let dir = tempfile::tempdir().unwrap();
    assert!(
        setup::permit(ws.path(), dir.path(), &env, "pin", true)
            .unwrap_err()
            .contains("asks every time")
    );
    setup::permit(ws.path(), dir.path(), &env, "plugin", true).unwrap();
    let pin = setup::request(
        ws.path(),
        dir.path(),
        "pin",
        None,
        "install",
        "rules moved",
        "claude",
    )
    .unwrap();
    let plugin = setup::request(
        ws.path(),
        dir.path(),
        "plugin",
        None,
        "install",
        "hooks drifted",
        "claude",
    )
    .unwrap();
    // The scripts change: the permission pauses.
    let src = ws.path().join(setup::INSTALLERS);
    let original = fs::read_to_string(&src).unwrap();
    fs::write(&src, format!("{original}\n# edited\n")).unwrap();
    assert!(setup::tick(ws.path(), dir.path(), &env).is_empty());
    fs::write(&src, original).unwrap();
    let made = setup::tick(ws.path(), dir.path(), &env);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].by, "standing");
    let state = |id: &str| {
        setup::requests(dir.path())
            .into_iter()
            .find(|r| r.id == id)
            .unwrap()
            .state
    };
    assert_eq!(state(&plugin.id), "applied");
    assert_eq!(state(&pin.id), "waiting", "walls wait for the person");
    setup::permit(ws.path(), dir.path(), &env, "plugin", false).unwrap();
    assert!(setup::permissions(dir.path()).is_empty());
}

#[test]
fn setup_status_compares_the_pin_with_the_checkout_and_main() {
    let (ws, h, mut env) = installer_workspace();
    let r = ws.path();
    let git = |a: &[&str]| {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(r)
            .args(a)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(
            ok.status.success(),
            "{a:?}: {}",
            String::from_utf8_lossy(&ok.stderr)
        );
        String::from_utf8_lossy(&ok.stdout).trim().to_owned()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@e",
        "commit",
        "-qm",
        "one",
        "--no-verify",
    ]);
    let first = git(&["rev-parse", "HEAD"]);
    git(&["update-ref", "refs/remotes/origin/main", &first]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@e",
        "commit",
        "-qm",
        "two",
        "--allow-empty",
        "--no-verify",
    ]);
    let lib = h.path().join(".config/snds-workspace/lib");
    fs::create_dir_all(lib.join(&first)).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(lib.join(&first), lib.join("current")).unwrap();
    fs::create_dir_all(h.path().join(".config/snds-workspace/telemetry")).unwrap();
    fs::write(
        h.path()
            .join(".config/snds-workspace/telemetry/install-state.json"),
        r#"{"generated_at": "2026-10-25T22:11:06Z"}"#,
    )
    .unwrap();
    env.home = Some(h.path().to_path_buf());
    let s = setup::status(r, &env, None);
    assert!(s.declared && s.approvals);
    assert_eq!(s.installers, ["pin", "plugin"]);
    assert_eq!(s.last_scheduled.as_deref(), Some("2026-10-25T22:11:06Z"));
    assert!(s.fingerprint.is_some());
    #[cfg(unix)]
    {
        assert_eq!(s.pin.pinned.as_deref(), Some(first.as_str()));
        assert_eq!(s.pin.pinned_on_main, Some(true));
        assert_ne!(
            s.pin.checkout, s.pin.pinned,
            "the checkout moved past the pin"
        );
    }
    assert_eq!(s.pin.branch.as_deref(), Some("main"));
}
