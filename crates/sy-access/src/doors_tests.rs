//! Item 8's tests: the doors end to end through a real socket and a stand-in `gh`, then the
//! stand-in's parsing. Nothing here touches the real git or gh config.
use crate::daemon::*;
use crate::doors::*;
use std::path::Path;

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

/// The access process, serving this test program as a helper, with a stand-in gh that prints
/// `token` (or fails when it's empty).
fn serve(data: &Path, token: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(policy_path(data), POLICY).unwrap();
    let gh = data.join("gh");
    let body = if token.is_empty() {
        "#!/bin/sh\nexit 1\n".to_owned()
    } else {
        format!("#!/bin/sh\necho {token}\n")
    };
    std::fs::write(&gh, body).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    Registry::register(data, &std::env::current_exe().unwrap(), Role::Helper).unwrap();
    transport::start(Ctx {
        data: data.to_path_buf(),
        device: Some("personal-mbp".into()),
        hostname: String::new(),
        gh: gh.display().to_string(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    })
    .unwrap();
}

fn repo(dir: &Path, remotes: &[&str]) -> std::path::PathBuf {
    let r = dir.join("repo");
    std::fs::create_dir_all(r.join(".git")).unwrap();
    let mut cfg = String::new();
    for (i, u) in remotes.iter().enumerate() {
        cfg.push_str(&format!("[remote \"r{i}\"]\n\turl = {u}\n"));
    }
    std::fs::write(r.join(".git/config"), cfg).unwrap();
    r
}

#[test]
fn git_gets_the_personal_token_for_a_personal_repo() {
    let d = tempfile::tempdir().unwrap();
    serve(d.path(), "ghu_standin");
    let r = repo(d.path(), &["https://github.com/snds/app.git"]);
    let (out, err) = git_credential(
        "get",
        "protocol=https\nhost=github.com\npath=snds/app.git\n\n",
        &r,
        d.path(),
    );
    assert_eq!(out, "username=snds\npassword=ghu_standin\n", "{err}");
    // Without the path (useHttpPath off), the repo's own remote on that host is used.
    let (out, _) = git_credential("get", "protocol=https\nhost=github.com\n\n", &r, d.path());
    assert!(out.contains("password=ghu_standin"));
    // store and erase keep nothing and say nothing.
    assert_eq!(
        git_credential("store", "", &r, d.path()),
        (String::new(), String::new())
    );
}

#[test]
fn a_refusal_stops_git_from_trying_anything_else() {
    // S1 through the door: a personal remote added to an employer repo.
    let d = tempfile::tempdir().unwrap();
    serve(d.path(), "ghu_standin");
    let r = repo(
        d.path(),
        &[
            "https://github.com/acme-employer/app.git",
            "https://github.com/snds/leak.git",
        ],
    );
    let (out, err) = git_credential(
        "get",
        "protocol=https\nhost=github.com\npath=snds/leak.git\n",
        &r,
        d.path(),
    );
    assert_eq!(out, "quit=1\n", "git must not fall back to another helper");
    assert!(err.contains("refused"), "{err}");
    assert!(!out.contains("password"));
    // No process at all: also quit, with the fix.
    let none = tempfile::tempdir().unwrap();
    let (out, err) = git_credential(
        "get",
        "protocol=https\nhost=github.com\npath=snds/app.git\n",
        &r,
        none.path(),
    );
    assert_eq!(out, "quit=1\n");
    assert!(err.contains("sy-access serve"), "{err}");
    // Plain http is never served.
    let (out, _) = git_credential(
        "get",
        "protocol=http\nhost=github.com\npath=snds/app\n",
        &r,
        d.path(),
    );
    assert_eq!(out, "quit=1\n");
}

#[test]
fn gh_gets_a_token_for_its_repo_and_signing_in_passes_through() {
    let d = tempfile::tempdir().unwrap();
    serve(d.path(), "ghu_standin");
    let r = repo(d.path(), &["git@github.com:snds/app.git"]);
    let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let t = gh_shim(&args(&["pr", "list"]), &r, d.path())
        .unwrap()
        .unwrap();
    assert_eq!(t.expose(), "ghu_standin");
    assert!(
        gh_shim(&args(&["auth", "login"]), &r, d.path())
            .unwrap()
            .is_none(),
        "no token for gh auth"
    );
    assert!(
        gh_shim(&args(&["--version"]), &r, d.path())
            .unwrap()
            .is_none()
    );
    // -R names an employer repo from a personal folder: refused, and gh isn't run.
    let e = gh_shim(
        &args(&["pr", "list", "-R", "acme-employer/app"]),
        &r,
        d.path(),
    )
    .err()
    .unwrap();
    assert!(e.starts_with("sy: refused:"), "{e}");
    // gh signed out of the account: refused with how to sign in.
    let d2 = tempfile::tempdir().unwrap();
    serve(d2.path(), "");
    let e = gh_shim(&args(&["pr", "list"]), &r, d2.path())
        .err()
        .unwrap();
    assert!(e.contains("gh auth login"), "{e}");
}

#[test]
fn the_stand_in_reads_repos_the_ways_gh_takes_them() {
    let a = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        gh_repo(&a(&["pr", "list", "-R", "snds/app"])).as_deref(),
        Some("https://github.com/snds/app")
    );
    assert_eq!(
        gh_repo(&a(&["--repo=snds/app", "issue", "list"])).as_deref(),
        Some("https://github.com/snds/app")
    );
    assert_eq!(
        gh_repo(&a(&["-Rsnds/app"])).as_deref(),
        Some("https://github.com/snds/app")
    );
    assert_eq!(
        gh_repo(&a(&["-R", "ghe.example.com/team/app"])).as_deref(),
        Some("https://ghe.example.com/team/app")
    );
    assert_eq!(gh_repo(&a(&["pr", "view", "12"])), None);
    assert!(gh_passes_through(&a(&[])));
    assert!(gh_passes_through(&a(&["auth", "status"])));
    assert!(!gh_passes_through(&a(&["api", "user"])));
}

#[test]
fn the_real_gh_is_found_past_the_stand_in() {
    let d = tempfile::tempdir().unwrap();
    let (shim, real) = (d.path().join("shim"), d.path().join("real"));
    for dir in [&shim, &real] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("gh"), "").unwrap();
    }
    let path = std::env::join_paths([&shim, &real]).unwrap();
    assert_eq!(real_gh(&path, Some(&shim)), Some(real.join("gh")));
    assert_eq!(real_gh(&path, None), Some(shim.join("gh")));
}

#[test]
fn every_door_decision_is_logged_and_no_token_is() {
    let d = tempfile::tempdir().unwrap();
    serve(d.path(), "ghu_CANARY_not_a_real_token");
    let r = repo(d.path(), &["https://github.com/snds/app.git"]);
    let (out, _) = git_credential(
        "get",
        "protocol=https\nhost=github.com\npath=snds/app.git\n",
        &r,
        d.path(),
    );
    assert!(out.contains("CANARY"), "the token was handed to git");
    let leak = repo(
        &d.path().join("other"),
        &[
            "https://github.com/acme-employer/a.git",
            "https://github.com/snds/leak.git",
        ],
    );
    let _ = git_credential(
        "get",
        "protocol=https\nhost=github.com\npath=snds/leak.git\n",
        &leak,
        d.path(),
    );
    // Both decisions are in the chain, the refusal with its wall; the token is nowhere in it.
    assert_eq!(crate::audit::verify(d.path()), Ok(2));
    let log = std::fs::read_to_string(crate::audit::log_path(d.path())).unwrap();
    assert!(
        !log.contains("CANARY"),
        "a token was written to the audit log"
    );
    let entries = crate::audit::recent(d.path(), 10);
    assert_eq!(entries[0].outcome, "refused");
    assert_eq!(entries[0].wall.as_deref(), Some("cross-class"));
    assert_eq!(entries[1].identity.as_deref(), Some("gh-personal"));
    assert!(
        entries[1].caller.ends_with(
            std::env::current_exe()
                .unwrap()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
        )
    );
}

#[test]
fn a_caller_refused_at_the_door_is_logged() {
    let d = tempfile::tempdir().unwrap();
    serve(d.path(), "ghu_x");
    std::fs::remove_file(helpers_path(d.path())).unwrap(); // nobody is registered now
    let _ = crate::client::Client::connect(d.path(), "test");
    let e = &crate::audit::recent(d.path(), 1)[0];
    assert_eq!(
        (e.kind.as_str(), e.outcome.as_str()),
        ("connect", "refused")
    );
    assert!(e.why.contains("isn't a registered helper"), "{}", e.why);
}

// `sy ssh`: reading what git passes, and the key the access process picks.

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn sy_ssh_takes_only_what_git_passes() {
    use crate::ssh::parse;
    let g = parse(&strings(&[
        "-o",
        "SendEnv=GIT_PROTOCOL",
        "-p",
        "443",
        "git@ssh.github.com",
        "git-upload-pack 'snds/app.git'",
    ]))
    .unwrap();
    assert_eq!(g.port.as_deref(), Some("443"));
    assert_eq!(
        g.target().unwrap(),
        "ssh://git@ssh.github.com:443/snds/app.git"
    );
    // git's probe: no command.
    let probe = parse(&strings(&["-G", "github.com"])).unwrap();
    assert_eq!(probe.command, None);
    assert!(probe.target().is_err());
    // Anything else is refused: other options, no command, a shell command.
    for bad in [
        &["-i", "key", "github.com", "git-upload-pack 'a/b'"][..],
        &[
            "-o",
            "ProxyCommand=sh",
            "github.com",
            "git-upload-pack 'a/b'",
        ],
        &["github.com"],
        &["-G", "github.com", "ls"],
        &["-p", "x", "github.com", "git-upload-pack 'a/b'"],
    ] {
        assert!(parse(&strings(bad)).is_err(), "{bad:?}");
    }
    let shell = parse(&strings(&["github.com", "rm -rf /"])).unwrap();
    assert!(shell.target().is_err());
    // git's quoting is undone; a quote that isn't git's is refused.
    let q = parse(&strings(&[
        "github.com",
        r"git-receive-pack '/snds/it'\''s.git'",
    ]))
    .unwrap();
    assert_eq!(q.target().unwrap(), "ssh://github.com/snds/it's.git");
    let odd = parse(&strings(&["github.com", "git-receive-pack 'a'b'"])).unwrap();
    assert!(odd.target().is_err());
}

#[test]
fn sy_ssh_carries_how_to_reach_the_host_never_a_key() {
    use crate::ssh::{carried, command, parse};
    let g_out = "hostname ssh.github.com\nport 443\nidentityfile ~/.ssh/id_work\nidentityagent /Users/s/Library/Group Containers/agent.sock\nproxycommand none\nuser git\n";
    let c = carried(g_out, false);
    assert_eq!(
        c,
        strings(&[
            "-o",
            "Hostname=ssh.github.com",
            "-o",
            "Port=443",
            "-o",
            "IdentityAgent=\"/Users/s/Library/Group Containers/agent.sock\"",
        ])
    );
    // A port git gave wins over the config's.
    assert!(!carried(g_out, true).iter().any(|o| o.starts_with("Port=")));
    let g = parse(&strings(&[
        "git@github.com",
        "git-upload-pack 'snds/app.git'",
    ]))
    .unwrap();
    let a = command(&g, std::path::Path::new("/a/ssh/gh-personal.pub"), &c);
    assert_eq!(
        a[..6],
        strings(&[
            "-F",
            "none",
            "-o",
            "IdentitiesOnly=yes",
            "-o",
            "IdentityFile=\"/a/ssh/gh-personal.pub\""
        ])[..]
    );
    assert!(!a.iter().any(|x| x.contains("id_work")));
    assert_eq!(
        a[a.len() - 2..],
        strings(&["git@github.com", "git-upload-pack 'snds/app.git'"])[..]
    );
}

#[test]
fn sy_ssh_offers_the_key_of_the_identity_the_rules_give() {
    use crate::ssh::{key_for, key_path, parse};
    let d = tempfile::tempdir().unwrap();
    serve(d.path(), "ghu_standin");
    let r = repo(d.path(), &["git@github.com:snds/app.git"]);
    let g = parse(&strings(&[
        "git@github.com",
        "git-upload-pack 'snds/app.git'",
    ]))
    .unwrap();
    // No public key yet: refused, saying where it goes.
    let e = key_for(&g, &r, d.path(), None).unwrap_err();
    assert!(
        e.contains("has no SSH key") && e.contains("gh-personal.pub"),
        "{e}"
    );
    let key = key_path(d.path(), "gh-personal");
    std::fs::create_dir_all(key.parent().unwrap()).unwrap();
    std::fs::write(&key, "ssh-ed25519 AAAA personal\n").unwrap();
    assert_eq!(
        key_for(&g, &r, d.path(), None).unwrap(),
        ("gh-personal".to_owned(), key)
    );
    // An employer repo on this device: refused, whatever keys are there.
    let g = parse(&strings(&[
        "git@github.com",
        "git-receive-pack 'acme-employer/app.git'",
    ]))
    .unwrap();
    assert!(key_for(&g, &r, d.path(), None).is_err());
    // No process: refused.
    let none = tempfile::tempdir().unwrap();
    let g = parse(&strings(&[
        "git@github.com",
        "git-upload-pack 'snds/app.git'",
    ]))
    .unwrap();
    let e = key_for(&g, &r, none.path(), None).unwrap_err();
    assert!(e.contains("isn't running"), "{e}");
}

// `sy run`: references, and the rules deciding.

#[test]
fn sy_run_reads_references_and_nothing_else() {
    use crate::run::references;
    let vars = |v: &[(&str, &str)]| {
        v.iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect::<Vec<_>>()
    };
    let r = references(&vars(&[
        ("PATH", "/usr/bin"),
        ("GH_TOKEN", "sy://gh-personal/token"),
    ]))
    .unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(
        (r[0].var.as_str(), r[0].identity.as_str()),
        ("GH_TOKEN", "gh-personal")
    );
    for bad in [
        "sy://gh-personal",
        "sy://gh-personal/username",
        "sy://../token",
    ] {
        assert!(references(&vars(&[("X", bad)])).is_err(), "{bad}");
    }
}

#[test]
fn sy_run_places_a_token_only_where_the_rules_give_that_identity() {
    use crate::engine::Target;
    use crate::policy::Policy;
    use crate::run::{Reference, resolve, target_for};
    let policy = Policy::parse(POLICY).unwrap();
    let personal = ["https://github.com/snds/app.git".to_owned()];
    assert_eq!(
        target_for(&policy, "personal-mbp", "gh-personal", &personal).unwrap(),
        Target::Repo(personal[0].clone())
    );
    // Linear inside a personal repo is the service route's.
    assert_eq!(
        target_for(&policy, "personal-mbp", "linear-personal", &personal).unwrap(),
        Target::Service("linear".into())
    );
    // A reference can't pick an identity the rules wouldn't.
    let e = target_for(&policy, "personal-mbp", "gh-employer", &personal).unwrap_err();
    assert!(
        e.contains("gives gh-personal") || e.contains("don't give"),
        "{e}"
    );

    let d = tempfile::tempdir().unwrap();
    serve(d.path(), "ghu_standin");
    let r = repo(
        d.path(),
        &personal.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let refer = |var: &str, id: &str| Reference {
        var: var.into(),
        identity: id.into(),
    };
    let got = resolve(
        d.path(),
        "personal-mbp.local",
        &r,
        &[refer("GH_TOKEN", "gh-personal")],
    )
    .unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(
        (got[0].0.as_str(), got[0].1.expose()),
        ("GH_TOKEN", "ghu_standin")
    );
    // One refused: nothing at all.
    let e = resolve(
        d.path(),
        "personal-mbp.local",
        &r,
        &[
            refer("GH_TOKEN", "gh-personal"),
            refer("JIRA", "jira-employer"),
        ],
    )
    .err()
    .unwrap();
    assert!(e.starts_with("JIRA:"), "{e}");
    // A machine the policy doesn't name: refused.
    assert!(
        resolve(
            d.path(),
            "elsewhere",
            &r,
            &[refer("GH_TOKEN", "gh-personal")]
        )
        .is_err()
    );
}

// SSH keys on the new storage (item 7, D209).

fn have_ssh() -> bool {
    ["ssh-keygen", "ssh-agent", "ssh-add"].iter().all(|t| {
        std::process::Command::new(t)
            .arg("-?")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok()
    })
}

#[test]
fn ssh_key_text_is_checked() {
    use crate::ssh::{agent_of, github_login, public_ok};
    let key = format!("ssh-ed25519 {} gh-personal", "A".repeat(68));
    assert!(public_ok(&key));
    assert!(!public_ok("ssh-ed25519 short"));
    assert!(!public_ok(&format!("ssh-dss {}", "A".repeat(68))));
    assert!(!public_ok(&format!(
        "{key}\nssh-ed25519 {}",
        "B".repeat(68)
    )));
    assert!(!public_ok(&format!(
        "ssh-ed25519 {}$(rm) x",
        "A".repeat(68)
    )));
    assert_eq!(
        github_login(
            "Hi snds! You've successfully authenticated, but GitHub does not provide shell access."
        ),
        Some("snds".into())
    );
    assert_eq!(
        github_login("git@github.com: Permission denied (publickey)."),
        None
    );
    assert_eq!(
        github_login("Hi a b! You've successfully authenticated"),
        None
    );
    assert_eq!(
        agent_of("user git\nidentityagent /x/agent.sock\n", Some("/env.sock")),
        Some("/x/agent.sock".into())
    );
    assert_eq!(
        agent_of("identityagent SSH_AUTH_SOCK\n", Some("/env.sock")),
        Some("/env.sock".into())
    );
    assert_eq!(agent_of("", None), None);
}

#[test]
fn a_generated_key_leaves_nothing_on_disk_and_a_passphrase_key_is_refused() {
    if !have_ssh() {
        eprintln!("skipped: no OpenSSH tools here");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let scratch = d.path().join("keygen");
    let (private, public) = crate::ssh::generate(&scratch, "gh-personal").unwrap();
    assert!(private.expose().contains("OPENSSH PRIVATE KEY"));
    assert!(crate::ssh::public_ok(&public) && public.ends_with("gh-personal (sy-access)"));
    assert!(!scratch.exists(), "the scratch folder is gone");
    // A key with a passphrase can't be loaded unattended: refused, pointing at --public.
    let locked = d.path().join("locked");
    let ok = std::process::Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "a passphrase", "-f"])
        .arg(&locked)
        .status()
        .unwrap();
    assert!(ok.success());
    let e = crate::ssh::read_private(&locked).err().unwrap();
    assert!(e.contains("--public"), "{e}");
}

/// A throwaway ssh-agent on a socket in `dir`; killed when dropped.
struct Agent {
    sock: std::path::PathBuf,
    pid: String,
}

impl Agent {
    fn start(dir: &Path) -> Self {
        let sock = dir.join("agent.sock");
        let out = std::process::Command::new("ssh-agent")
            .args(["-s", "-a"])
            .arg(&sock)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let pid = text
            .split(';')
            .find_map(|p| p.trim().strip_prefix("SSH_AGENT_PID="))
            .unwrap()
            .to_owned();
        Self { sock, pid }
    }
    fn keys(&self) -> String {
        let o = std::process::Command::new("ssh-add")
            .arg("-l")
            .env("SSH_AUTH_SOCK", &self.sock)
            .output()
            .unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = std::process::Command::new("kill").arg(&self.pid).status();
    }
}

#[test]
fn a_kept_key_goes_to_the_agent_only_for_its_own_repo_and_never_to_disk() {
    use crate::ssh::{key_for, key_path, parse};
    use crate::vault::{MemoryKeys, PRESENCE_DEFAULT, Vault};
    use serde_json::{Value, json};
    if !have_ssh() {
        eprintln!("skipped: no OpenSSH tools here");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    std::fs::write(policy_path(d.path()), POLICY).unwrap();
    Registry::register(d.path(), &std::env::current_exe().unwrap(), Role::Helper).unwrap();
    let tokens: Tokens = std::sync::Arc::new(TokenStore::with_vault(Vault::new(
        d.path(),
        Box::<MemoryKeys>::default(),
        PRESENCE_DEFAULT,
    )));
    let ctx = Ctx {
        data: d.path().to_path_buf(),
        device: Some("personal-mbp".into()),
        hostname: String::new(),
        gh: "gh".into(),
        tokens,
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    let call = |ctx: &Ctx, role: Role, method: &str, params: Value| -> Value {
        let mut s = Session::new(role);
        s.greeted = true;
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        serde_json::from_str(&handle_line(ctx, &mut s, &line.to_string()).unwrap()).unwrap()
    };
    let (private, public) = crate::ssh::generate(&d.path().join("kg"), "gh-personal").unwrap();
    let marker: String = private
        .expose()
        .lines()
        .nth(1)
        .unwrap()
        .chars()
        .take(40)
        .collect();
    // Only the admin CLI keeps keys.
    let v = call(
        &ctx,
        Role::Helper,
        "ssh.keep",
        json!({"identity": "gh-personal", "public_key": public, "private_key": private.expose()}),
    );
    assert!(v["error"].is_object(), "{v}");
    let v = call(
        &ctx,
        Role::Admin,
        "ssh.keep",
        json!({"identity": "gh-personal", "public_key": public, "private_key": private.expose()}),
    );
    assert_eq!(v["result"]["private_kept"], true, "{v}");
    assert!(key_path(d.path(), "gh-personal").is_file());
    let mut stack = vec![d.path().to_path_buf()];
    while let Some(p) = stack.pop() {
        for e in std::fs::read_dir(&p).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(bytes) = std::fs::read(&path) {
                assert!(
                    !String::from_utf8_lossy(&bytes).contains(&marker),
                    "the private key is in {} in plain",
                    path.display()
                );
            }
        }
    }
    // A helper can't name the identity; it names the request and the rules decide.
    let v = call(
        &ctx,
        Role::Helper,
        "ssh.load",
        json!({"identity": "gh-personal", "agent": "/nowhere"}),
    );
    assert_eq!(v["result"]["outcome"]["outcome"], "refuse", "{v}");
    // Through the real socket: the personal repo's key is added to the agent, for minutes.
    transport::start(ctx).unwrap();
    let agent = Agent::start(d.path());
    let r = repo(d.path(), &["git@github.com:snds/app.git"]);
    let g = parse(&strings(&[
        "git@github.com",
        "git-upload-pack 'snds/app.git'",
    ]))
    .unwrap();
    let e = key_for(&g, &r, d.path(), None).unwrap_err();
    assert!(e.contains("socket"), "no agent named: {e}");
    assert!(agent.keys().is_empty() || !agent.keys().contains("gh-personal"));
    let sock = agent.sock.display().to_string();
    let (id, key) = key_for(&g, &r, d.path(), Some(&sock)).unwrap();
    assert_eq!(
        (id.as_str(), key),
        ("gh-personal", key_path(d.path(), "gh-personal"))
    );
    assert!(
        agent.keys().contains("gh-personal (sy-access)"),
        "{}",
        agent.keys()
    );
    // An employer repo gets nothing loaded, whatever the agent.
    let g = parse(&strings(&[
        "git@github.com",
        "git-receive-pack 'acme-employer/app.git'",
    ]))
    .unwrap();
    assert!(key_for(&g, &r, d.path(), Some(&sock)).is_err());
}
