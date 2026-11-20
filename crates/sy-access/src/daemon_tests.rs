//! Item 4's tests: the protocol and its roles (no socket), then the real socket with the caller
//! check, failing closed when the process is gone (S12), and a fuzz pass over the protocol.
use crate::client;
use crate::daemon::*;
use crate::engine::Outcome;
use serde_json::{Value, json};
use std::path::Path;

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

fn ctx_with_policy(policy: Option<&str>) -> (tempfile::TempDir, Ctx) {
    let d = tempfile::tempdir().unwrap();
    if let Some(p) = policy {
        std::fs::write(policy_path(d.path()), p).unwrap();
    }
    let ctx = Ctx {
        data: d.path().to_path_buf(),
        device: None,
        hostname: "personal-mbp.local".into(),
        gh: "gh".into(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    (d, ctx)
}

fn call(ctx: &Ctx, s: &mut Session, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}).to_string();
    serde_json::from_str(&handle_line(ctx, s, &line).unwrap()).unwrap()
}

fn greeted(role: Role) -> Session {
    let mut s = Session::new(role);
    s.greeted = true;
    s
}

fn personal_ask() -> Value {
    json!({"target": {"kind": "repo", "value": "https://github.com/snds/app.git"}, "remotes": ["https://github.com/snds/app.git"], "surface": "claude-code"})
}

// ---- the protocol ----

#[test]
fn hello_comes_first_and_names_the_role_the_registry_gave() {
    let (_d, ctx) = ctx_with_policy(Some(POLICY));
    let mut s = Session::new(Role::Helper);
    assert_eq!(
        call(&ctx, &mut s, "status", json!({}))["error"]["code"],
        -32002
    );
    let h = call(&ctx, &mut s, "hello", json!({"api": 1, "client": "git"}));
    assert_eq!(h["result"]["role"], "helper");
    assert_eq!(
        call(
            &ctx,
            &mut Session::new(Role::Ui),
            "hello",
            json!({"api": 2, "client": "app"})
        )["error"]["code"],
        -32600
    );
    // A caller can't claim a role: an unknown field is refused.
    let e = call(
        &ctx,
        &mut Session::new(Role::Helper),
        "hello",
        json!({"api": 1, "client": "git", "role": "admin"}),
    );
    assert_eq!(e["error"]["code"], -32602);
}

#[test]
fn each_role_reaches_only_its_methods() {
    let (_d, ctx) = ctx_with_policy(Some(POLICY));
    let denied =
        |role, m: &str, p: Value| call(&ctx, &mut greeted(role), m, p)["error"]["code"] == -32003;
    assert!(
        denied(Role::Ui, "decide", personal_ask()),
        "the UI asks for no credential"
    );
    assert!(denied(Role::Helper, "explain", personal_ask()));
    assert!(denied(Role::Helper, "policy.check", json!({})));
    let mut over = personal_ask();
    over["as"] = json!("gh-personal");
    assert!(
        denied(Role::Helper, "decide", over.clone()),
        "only the admin CLI overrides"
    );
    assert!(!denied(Role::Admin, "decide", over));
    assert!(!denied(Role::Ui, "explain", personal_ask()));
    assert!(!denied(Role::Ui, "policy.check", json!({})));
}

#[test]
fn a_helper_gets_the_personal_identity_and_d110_holds_back_the_employer_one() {
    let (_d, mut ctx) = ctx_with_policy(Some(POLICY));
    let r = call(&ctx, &mut greeted(Role::Helper), "decide", personal_ask());
    assert_eq!(r["result"]["outcome"]["outcome"], "release");
    assert_eq!(r["result"]["outcome"]["identity"], "gh-personal");
    // On the Work MBP the policy would release gh-employer; until signed builds, D110 refuses it.
    ctx.hostname = "work-mbp.local".into();
    let ask = json!({"target": {"kind": "repo", "value": "https://github.com/acme-employer/app.git"},
        "remotes": ["https://github.com/acme-employer/app.git"], "surface": "claude-code"});
    let r = call(&ctx, &mut greeted(Role::Helper), "decide", ask);
    assert_eq!(r["result"]["outcome"]["outcome"], "refuse");
    assert!(
        r["result"]["outcome"]["reason"]
            .as_str()
            .unwrap()
            .contains("D110"),
        "{r}"
    );
}

#[test]
fn the_device_comes_from_the_machine_never_the_caller() {
    let (_d, mut ctx) = ctx_with_policy(Some(POLICY));
    let mut ask = personal_ask();
    ask["device"] = json!("work-mbp");
    assert_eq!(
        call(&ctx, &mut greeted(Role::Helper), "decide", ask)["error"]["code"],
        -32602
    );
    ctx.hostname = "someone-elses-laptop".into();
    let r = call(&ctx, &mut greeted(Role::Helper), "decide", personal_ask());
    assert_eq!(r["result"]["outcome"]["outcome"], "refuse");
    // `.local` or not, the same device.
    ctx.hostname = "Personal-MBP".into();
    let r = call(&ctx, &mut greeted(Role::Helper), "decide", personal_ask());
    assert_eq!(r["result"]["outcome"]["identity"], "gh-personal", "{r}");
}

#[test]
fn a_missing_or_broken_policy_refuses() {
    let (_d, ctx) = ctx_with_policy(None);
    let r = call(&ctx, &mut greeted(Role::Helper), "decide", personal_ask());
    assert_eq!(r["result"]["outcome"]["outcome"], "refuse");
    let broken = POLICY.replace("use = \"gh-personal\"", "use = \"nobody\"");
    let (_d2, ctx2) = ctx_with_policy(Some(&broken));
    let r = call(&ctx2, &mut greeted(Role::Helper), "decide", personal_ask());
    assert!(
        r["result"]["outcome"]["reason"]
            .as_str()
            .unwrap()
            .contains("error"),
        "{r}"
    );
    let r = call(&ctx2, &mut greeted(Role::Ui), "policy.check", json!({}));
    assert!(
        r["result"]["problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["severity"] == "error")
    );
}

#[test]
fn malformed_messages_get_errors_not_answers() {
    let (_d, ctx) = ctx_with_policy(Some(POLICY));
    let mut s = greeted(Role::Admin);
    let code = |s: &mut Session, line: &str| -> Value {
        handle_line(&ctx, s, line)
            .map(|a| serde_json::from_str::<Value>(&a).unwrap()["error"]["code"].clone())
            .unwrap_or(Value::Null)
    };
    assert_eq!(code(&mut s, "not json"), -32700);
    assert_eq!(
        code(&mut s, r#"{"jsonrpc":"1.0","id":1,"method":"status"}"#),
        -32600
    );
    assert_eq!(
        code(
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"status","extra":1}"#
        ),
        -32600
    );
    assert_eq!(
        code(&mut s, r#"{"jsonrpc":"2.0","id":1,"method":"steal"}"#),
        -32601
    );
    assert_eq!(
        code(
            &mut s,
            r#"{"jsonrpc":"2.0","id":{"x":1},"method":"status"}"#
        ),
        -32600
    );
    assert_eq!(
        code(&mut s, r#"{"jsonrpc":"2.0","method":"status"}"#),
        Value::Null,
        "a notification gets no answer"
    );
}

#[test]
fn lines_are_limited() {
    let long = format!("{}\nnext\n", "x".repeat(MAX_LINE + 1));
    let mut r = std::io::BufReader::new(long.as_bytes());
    assert!(read_line_limited(&mut r, MAX_LINE).is_err());
    let ok = format!("{}\r\nnext\n", "y".repeat(MAX_LINE));
    let mut r = std::io::BufReader::with_capacity(17, ok.as_bytes());
    assert_eq!(
        read_line_limited(&mut r, MAX_LINE).unwrap().unwrap().len(),
        MAX_LINE
    );
    assert_eq!(
        read_line_limited(&mut r, MAX_LINE).unwrap().unwrap(),
        "next"
    );
    assert_eq!(read_line_limited(&mut r, MAX_LINE).unwrap(), None);
}

#[test]
fn an_interrupted_read_is_read_again() {
    // A reader whose first read is interrupted by a signal, as when a child process exits.
    struct Flaky(bool, &'static [u8]);
    impl std::io::Read for Flaky {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if !self.0 {
                self.0 = true;
                return Err(std::io::Error::from(std::io::ErrorKind::Interrupted));
            }
            let n = self.1.len().min(buf.len());
            buf[..n].copy_from_slice(&self.1[..n]);
            self.1 = &self.1[n..];
            Ok(n)
        }
    }
    let mut r = std::io::BufReader::new(Flaky(false, b"hello\n"));
    assert_eq!(
        read_line_limited(&mut r, MAX_LINE).unwrap().as_deref(),
        Some("hello")
    );
}

#[test]
fn fuzz_no_line_panics_or_gets_an_answer_it_shouldnt() {
    // Random bytes, and random mutations of real messages, through every role.
    let (_d, ctx) = ctx_with_policy(Some(POLICY));
    let seeds = [
        r#"{"jsonrpc":"2.0","id":1,"method":"hello","params":{"api":1,"client":"x"}}"#.to_owned(),
        json!({"jsonrpc": "2.0", "id": 2, "method": "decide", "params": personal_ask()})
            .to_string(),
        r#"{"jsonrpc":"2.0","id":3,"method":"policy.check"}"#.to_owned(),
    ];
    let mut x: u64 = 0x5eed_0004;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for i in 0..20_000 {
        let mut bytes = seeds[(next() % 3) as usize].clone().into_bytes();
        for _ in 0..(next() % 6) {
            let at = (next() as usize) % (bytes.len() + 1);
            match next() % 3 {
                0 if at < bytes.len() => bytes[at] = (next() % 128) as u8,
                1 => bytes.insert(at, b"{}[]\":,0a\\"[(next() % 10) as usize]),
                _ if at < bytes.len() => {
                    bytes.remove(at);
                }
                _ => {}
            }
        }
        let line = String::from_utf8_lossy(&bytes).into_owned();
        let role = [Role::Helper, Role::Ui, Role::Admin][i % 3];
        let mut s = Session::new(role);
        for _ in 0..2 {
            if let Some(a) = handle_line(&ctx, &mut s, &line) {
                let v: Value = serde_json::from_str(&a)
                    .unwrap_or_else(|_| panic!("unreadable answer to {line:?}"));
                assert_eq!(v["jsonrpc"], "2.0");
                // Whatever came back, a UI never got a decision for a credential.
                if role == Role::Ui && v["result"]["outcome"].is_object() {
                    assert!(line.contains("explain"), "{line:?} → {a}");
                }
            }
        }
    }
}

// ---- the socket ----

fn this_test_program() -> std::path::PathBuf {
    std::env::current_exe().unwrap().canonicalize().unwrap()
}

fn start(data: &Path, policy: Option<&str>) {
    if let Some(p) = policy {
        std::fs::write(policy_path(data), p).unwrap();
    }
    let ctx = Ctx {
        data: data.to_path_buf(),
        device: Some("personal-mbp".into()),
        hostname: String::new(),
        gh: "gh".into(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    transport::start(ctx).unwrap();
}

#[test]
fn an_unregistered_program_is_refused_before_anything_is_read() {
    let d = tempfile::tempdir().unwrap();
    start(d.path(), Some(POLICY));
    let e = client::Client::connect(d.path(), "test").err().unwrap();
    assert!(e.contains("isn't a registered helper"), "{e}");
    let dec = client::decide(d.path(), "test", personal_ask());
    assert!(matches!(dec.outcome, Outcome::Refuse { .. }));
}

#[test]
fn a_registered_helper_is_served_and_a_changed_one_is_refused() {
    let d = tempfile::tempdir().unwrap();
    // The test program stands in for git's helper: registered by path and SHA-256.
    Registry::register(d.path(), &this_test_program(), Role::Helper).unwrap();
    start(d.path(), Some(POLICY));
    let mut c = client::Client::connect(d.path(), "test").unwrap();
    assert_eq!(c.role, "helper");
    let dec = client::decide(d.path(), "test", personal_ask());
    assert_eq!(dec.released(), Some("gh-personal"), "{dec:?}");
    assert_eq!(
        c.call("policy.check", json!({})).err().unwrap(),
        "policy.check isn't for the helper role"
    );
    // The registry records a different hash, as if the program had been replaced.
    let mut reg = Registry::load(d.path()).unwrap();
    reg.helpers[0].sha256 = "0".repeat(64);
    std::fs::write(helpers_path(d.path()), serde_json::to_string(&reg).unwrap()).unwrap();
    let e = client::Client::connect(d.path(), "test").err().unwrap();
    assert!(e.contains("has changed since it was registered"), "{e}");
}

#[test]
fn a_relay_may_stay_quiet_past_the_answer_limit() {
    // A normal request gets its answer within client::WAIT. A relay can sit quiet much longer
    // (an idle agent app, or you deciding on an "ask first" call), so the limit is lifted.
    let d = tempfile::tempdir().unwrap();
    Registry::register(d.path(), &this_test_program(), Role::Helper).unwrap();
    start(d.path(), Some(POLICY));
    let c = client::Client::connect(d.path(), "test").unwrap();
    let (read, _write) = c.into_relay();
    assert_eq!(read.get_ref().read_timeout().unwrap(), None);
}

#[test]
fn the_socket_and_its_folder_are_yours_alone() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    start(d.path(), Some(POLICY));
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let sock = socket_path(d.path());
    assert_eq!(mode(&sock), 0o600);
    assert_eq!(mode(sock.parent().unwrap()), 0o700);
    assert_eq!(mode(d.path()), 0o700);
    // A second copy doesn't take over the socket.
    let again = transport::start(Ctx {
        data: d.path().to_path_buf(),
        device: None,
        hostname: String::new(),
        gh: "gh".into(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    });
    assert!(again.err().unwrap().contains("already running"));
}

#[test]
fn an_oversized_line_closes_the_connection() {
    use std::io::{BufRead, Write};
    let d = tempfile::tempdir().unwrap();
    Registry::register(d.path(), &this_test_program(), Role::Helper).unwrap();
    start(d.path(), Some(POLICY));
    let mut s = std::os::unix::net::UnixStream::connect(socket_path(d.path())).unwrap();
    let _ = s.write_all(&vec![b'a'; MAX_LINE + 10]);
    let _ = s.write_all(b"\n");
    let mut r = std::io::BufReader::new(s.try_clone().unwrap());
    let mut first = String::new();
    r.read_line(&mut first).unwrap();
    assert!(
        first.contains(&format!("a line over {MAX_LINE} bytes")),
        "{first}"
    );
    let mut rest = String::new();
    assert_eq!(r.read_line(&mut rest).unwrap_or(0), 0, "closed after");
}

#[test]
fn when_the_process_is_gone_every_tool_is_refused_with_a_fix() {
    // S12: nothing is listening (never started, crashed, or stopped).
    let d = tempfile::tempdir().unwrap();
    let dec = client::decide(d.path(), "git", personal_ask());
    match dec.outcome {
        Outcome::Refuse { reason, fix, .. } => {
            assert_eq!(reason, "the access process isn't running");
            assert!(fix.contains("sy-access serve"), "{fix}");
        }
        Outcome::Release { .. } => panic!("released with no process"),
    }
}

#[test]
fn a_blocked_socket_isnt_reported_as_a_stopped_process() {
    // Claude Code's sandbox denies its tools the socket with "Operation not permitted": the
    // process is running, so "start it" would send the person the wrong way.
    use std::io::{Error, ErrorKind};
    let path = std::path::Path::new("/x/access/run/access.sock");
    for kind in [ErrorKind::NotFound, ErrorKind::ConnectionRefused] {
        let why = client::connect_error(path, &Error::from(kind));
        assert_eq!(why, client::NOT_RUNNING);
        assert!(client::fix_for(&why).contains("sy-access serve"));
    }
    let why = client::connect_error(path, &Error::from_raw_os_error(1));
    assert!(why.starts_with(client::BLOCKED), "{why}");
    assert!(why.contains("/x/access/run/access.sock"), "{why}");
    let fix = client::fix_for(&why);
    assert!(
        fix.contains("sandbox") && !fix.contains("sy-access serve"),
        "{fix}"
    );
    // A caller turned away is never told to start a process that's already running.
    for why in [
        "the caller's program can't be found",
        "/x/sy isn't a registered helper",
        "/x/sy has changed since it was registered",
        "only your own user may connect",
    ] {
        assert!(!client::fix_for(why).contains("sy-access serve"), "{why}");
    }
    assert!(client::fix_for("the caller's program can't be found").contains("full path"));
    assert!(client::fix_for("/x/sy isn't a registered helper").contains("register"));
}

#[test]
fn a_remembered_hash_is_forgotten_when_the_file_changes() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("helper");
    std::fs::write(&f, b"one").unwrap();
    let first = cached_sha256(&f).unwrap();
    assert_eq!(first, sha256_file(&f).unwrap());
    assert_eq!(cached_sha256(&f).unwrap(), first, "remembered");
    // Same size, rewritten in place: the change time moves, so it is hashed again.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&f, b"two").unwrap();
    assert_ne!(cached_sha256(&f).unwrap(), first);
    // Replaced by another file under the same name.
    let g = d.path().join("other");
    std::fs::write(&g, b"three").unwrap();
    std::fs::rename(&g, &f).unwrap();
    assert_eq!(cached_sha256(&f).unwrap(), sha256_file(&f).unwrap());
}

// ---- credentials (item 8) ----

/// A stand-in `gh` that records each call and prints `token` (or fails when it's empty).
fn stand_in_gh(dir: &Path, token: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join("gh");
    let body = if token.is_empty() {
        format!(
            "#!/bin/sh\necho \"$@\" >> {}/gh-calls\nexit 1\n",
            dir.display()
        )
    } else {
        format!(
            "#!/bin/sh\necho \"$@\" >> {}/gh-calls\necho {token}\n",
            dir.display()
        )
    };
    std::fs::write(&p, body).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p.display().to_string()
}

#[test]
fn a_helper_gets_the_personal_identitys_token_from_its_own_account() {
    let (d, mut ctx) = ctx_with_policy(Some(POLICY));
    ctx.gh = stand_in_gh(d.path(), "ghu_standin");
    let r = call(
        &ctx,
        &mut greeted(Role::Helper),
        "credential",
        personal_ask(),
    );
    assert_eq!(r["result"]["outcome"]["identity"], "gh-personal", "{r}");
    assert_eq!(r["result"]["username"], "snds");
    assert_eq!(r["result"]["password"], "ghu_standin");
    let calls = std::fs::read_to_string(d.path().join("gh-calls")).unwrap();
    assert_eq!(
        calls.trim(),
        "auth token --hostname github.com --user snds",
        "asked for that account only"
    );
}

#[test]
fn only_helpers_get_a_credential_and_never_by_override() {
    let (d, mut ctx) = ctx_with_policy(Some(POLICY));
    ctx.gh = stand_in_gh(d.path(), "ghu_standin");
    for role in [Role::Ui, Role::Admin] {
        assert_eq!(
            call(&ctx, &mut greeted(role), "credential", personal_ask())["error"]["code"],
            -32003
        );
    }
    let mut over = personal_ask();
    over["as"] = json!("gh-personal");
    assert_eq!(
        call(&ctx, &mut greeted(Role::Helper), "credential", over)["error"]["code"],
        -32003
    );
    assert!(!d.path().join("gh-calls").exists(), "gh was never asked");
}

#[test]
fn a_refusal_asks_gh_for_nothing_and_a_missing_token_says_how_to_sign_in() {
    let (d, mut ctx) = ctx_with_policy(Some(POLICY));
    ctx.gh = stand_in_gh(d.path(), "ghu_standin");
    ctx.hostname = "work-mbp.local".into();
    let employer = json!({"target": {"kind": "repo", "value": "https://github.com/acme-employer/app.git"},
        "remotes": ["https://github.com/acme-employer/app.git"], "surface": "claude-code"});
    let r = call(&ctx, &mut greeted(Role::Helper), "credential", employer);
    assert_eq!(r["result"]["outcome"]["outcome"], "refuse");
    assert!(r["result"].get("password").is_none());
    assert!(
        !d.path().join("gh-calls").exists(),
        "D110 refused before any token was read"
    );
    // gh signed out of the personal account.
    let (d2, mut ctx2) = ctx_with_policy(Some(POLICY));
    ctx2.gh = stand_in_gh(d2.path(), "");
    let r = call(
        &ctx2,
        &mut greeted(Role::Helper),
        "credential",
        personal_ask(),
    );
    assert!(
        r["result"]["outcome"]["fix"]
            .as_str()
            .unwrap()
            .contains("gh auth login"),
        "{r}"
    );
    assert!(r["result"].get("password").is_none());
}

// ---- the next build's hash (D202) ----

fn program(dir: &Path, name: &str, body: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    std::fs::canonicalize(p).unwrap()
}

#[test]
fn the_rebuild_never_registers_a_program_itself() {
    let d = tempfile::tempdir().unwrap();
    let installed = program(d.path(), "app", "build 1");
    let staged = program(d.path(), "staged", "build 2, longer");
    let r = Registry::carry_forward(d.path(), &installed, &staged, Role::Ui).unwrap();
    assert!(matches!(r, CarriedForward::NotRegistered(_)), "{r:?}");
    assert!(!helpers_path(d.path()).exists(), "nothing written");
    // Registered as a helper isn't registered as the UI: the role is carried, never chosen.
    Registry::register(d.path(), &installed, Role::Helper).unwrap();
    let r = Registry::carry_forward(d.path(), &installed, &staged, Role::Ui).unwrap();
    assert!(matches!(r, CarriedForward::NotRegistered(_)), "{r:?}");
    let reg = Registry::load(d.path()).unwrap();
    assert_eq!(reg.helpers[0].next_sha256, None);
    assert!(reg.role_of(&installed).is_ok());
}

#[test]
fn a_registered_app_keeps_working_across_an_update() {
    let d = tempfile::tempdir().unwrap();
    let installed = program(d.path(), "app", "build 1");
    let staged = program(d.path(), "staged", "build 2, longer");
    Registry::register(d.path(), &installed, Role::Ui).unwrap();
    let r = Registry::carry_forward(d.path(), &installed, &staged, Role::Ui).unwrap();
    let CarriedForward::Recorded(e) = r else {
        panic!("{r:?}")
    };
    assert_eq!(e.next_sha256, Some(sha256_file(&staged).unwrap()));
    // The running build still answers before the restart...
    let reg = Registry::load(d.path()).unwrap();
    assert_eq!(reg.role_of(&installed), Ok(Role::Ui));
    // ...and so does the update, once it's installed at the same path.
    std::fs::write(&installed, "build 2, longer").unwrap();
    let reg = Registry::load(d.path()).unwrap();
    assert_eq!(reg.role_of(&installed), Ok(Role::Ui));
    // The staged copy itself isn't accepted at its own path: only the registered path counts.
    assert!(reg.role_of(&staged).is_err());
    // Anything else at that path is refused, as before.
    std::fs::write(&installed, "something else entirely").unwrap();
    let e = Registry::load(d.path())
        .unwrap()
        .role_of(&installed)
        .unwrap_err();
    assert!(e.contains("has changed since it was registered"), "{e}");
}

#[test]
fn a_registered_helper_keeps_working_across_an_install() {
    // D272: the `sy` inside the installed app, which the agent apps' entries run.
    let d = tempfile::tempdir().unwrap();
    let installed = program(d.path(), "sy", "build 1");
    let staged = program(d.path(), "staged-sy", "build 2, longer");
    // Never registered by a person: the rebuild changes nothing, and the new build is refused.
    let r = Registry::carry_forward(d.path(), &installed, &staged, Role::Helper).unwrap();
    assert!(matches!(r, CarriedForward::NotRegistered(_)), "{r:?}");
    assert!(!helpers_path(d.path()).exists(), "nothing written");
    // Registered once, by hand: from then on each install is carried forward.
    Registry::register(d.path(), &installed, Role::Helper).unwrap();
    let r = Registry::carry_forward(d.path(), &installed, &staged, Role::Helper).unwrap();
    assert!(matches!(r, CarriedForward::Recorded(_)), "{r:?}");
    std::fs::write(&installed, "build 2, longer").unwrap();
    let reg = Registry::load(d.path()).unwrap();
    assert_eq!(reg.role_of(&installed), Ok(Role::Helper));
    assert!(!reg.changed(&installed), "Watch has nothing to report");
    // A build that wasn't carried forward (a plain rebuild in place, or anything else put there)
    // is still refused, and Watch still says so.
    std::fs::write(&installed, "some other build").unwrap();
    let reg = Registry::load(d.path()).unwrap();
    assert!(reg.role_of(&installed).is_err());
    assert!(reg.changed(&installed));
}

#[test]
fn the_next_update_moves_the_accepted_pair_forward() {
    let d = tempfile::tempdir().unwrap();
    let installed = program(d.path(), "app", "build 1");
    let two = program(d.path(), "two", "build 2, longer");
    let three = program(d.path(), "three", "build 3, longer still");
    Registry::register(d.path(), &installed, Role::Ui).unwrap();
    let v1 = sha256_file(&installed).unwrap();
    Registry::carry_forward(d.path(), &installed, &two, Role::Ui).unwrap();
    // Build 2 is installed; the rebuild stages build 3.
    std::fs::write(&installed, "build 2, longer").unwrap();
    Registry::carry_forward(d.path(), &installed, &three, Role::Ui).unwrap();
    let reg = Registry::load(d.path()).unwrap();
    let h = &reg.helpers[0];
    assert_eq!(h.sha256, sha256_file(&two).unwrap());
    assert_eq!(h.next_sha256, Some(sha256_file(&three).unwrap()));
    assert!(h.sha256 != v1 && h.next_sha256.as_deref() != Some(v1.as_str()));
    // A second merge before you restart replaces the pending build; the installed one stays.
    let four = program(d.path(), "four", "build 4, the longest of them");
    Registry::carry_forward(d.path(), &installed, &four, Role::Ui).unwrap();
    let h = Registry::load(d.path()).unwrap().helpers[0].clone();
    assert_eq!(h.sha256, sha256_file(&two).unwrap());
    assert_eq!(h.next_sha256, Some(sha256_file(&four).unwrap()));
}

#[test]
fn a_changed_installed_program_is_never_blessed_by_the_rebuild() {
    let d = tempfile::tempdir().unwrap();
    let installed = program(d.path(), "app", "build 1");
    let staged = program(d.path(), "staged", "build 2, longer");
    Registry::register(d.path(), &installed, Role::Ui).unwrap();
    let v1 = sha256_file(&installed).unwrap();
    // Something replaced the installed program; the rebuild then runs.
    std::fs::write(&installed, "not one of your builds").unwrap();
    Registry::carry_forward(d.path(), &installed, &staged, Role::Ui).unwrap();
    let reg = Registry::load(d.path()).unwrap();
    assert_eq!(reg.helpers[0].sha256, v1, "the recorded hash stays");
    assert!(reg.role_of(&installed).is_err());
}

#[test]
fn a_registry_from_before_the_next_hash_still_loads() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        helpers_path(d.path()),
        r#"{"helpers": [{"path": "/x/sy", "sha256": "ab", "role": "helper"}]}"#,
    )
    .unwrap();
    let reg = Registry::load(d.path()).unwrap();
    assert_eq!(reg.helpers[0].next_sha256, None);
    // And with no next hash, nothing new is written.
    let text = serde_json::to_string(&reg).unwrap();
    assert!(!text.contains("next_sha256"), "{text}");
}

// ---- `sy as` (D211): credential.as ----

/// A key store that counts the presence checks and can refuse them.
struct Presence {
    asked: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    refuse: bool,
}

impl crate::vault::KeyStore for Presence {
    fn describe(&self) -> &'static str {
        "test presence"
    }
    fn class_key(&self, _class: &str, _reason: &str) -> Result<crate::vault::Key, String> {
        crate::vault::Key::random()
    }
    fn confirm_presence(&self, _reason: &str) -> Result<(), String> {
        self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self.refuse {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    }
}

#[cfg(unix)]
fn as_ctx(
    refuse: bool,
) -> (
    tempfile::TempDir,
    Ctx,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    use std::os::unix::fs::PermissionsExt;
    let (d, mut ctx) = ctx_with_policy(Some(POLICY));
    let gh = d.path().join("gh");
    std::fs::write(&gh, "#!/bin/sh\necho ghu_override\n").unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    ctx.gh = gh.display().to_string();
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    ctx.tokens = std::sync::Arc::new(TokenStore::with_vault(crate::vault::Vault::new(
        d.path(),
        Box::new(Presence {
            asked: asked.clone(),
            refuse,
        }),
        crate::vault::PRESENCE_DEFAULT,
    )));
    (d, ctx, asked)
}

fn as_params(identity: &str, repo: &str) -> Value {
    json!({"target": {"kind": "repo", "value": repo}, "remotes": [repo], "surface": "terminal", "as": identity})
}

#[cfg(unix)]
#[test]
fn only_the_admin_cli_uses_an_identity_with_as() {
    let (_d, ctx, asked) = as_ctx(false);
    let p = as_params("gh-personal", "https://github.com/snds/app.git");
    for role in [Role::Helper, Role::Ui] {
        let v = call(&ctx, &mut greeted(role), "credential.as", p.clone());
        assert_eq!(v["error"]["code"], -32003, "{role:?}: {v}");
    }
    // credential itself still refuses `as`, from any role.
    let v = call(&ctx, &mut greeted(Role::Helper), "credential", p.clone());
    assert!(v["error"].is_object(), "{v}");
    // credential.as without `as` names nothing to use.
    let v = call(
        &ctx,
        &mut greeted(Role::Admin),
        "credential.as",
        personal_ask(),
    );
    assert_eq!(v["error"]["code"], -32602, "{v}");
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[cfg(unix)]
#[test]
fn an_override_asks_for_presence_every_time_then_logs_then_releases() {
    let (d, ctx, asked) = as_ctx(false);
    let p = as_params("gh-personal", "https://github.com/snds/app.git");
    for n in 1..=2 {
        let v = call(&ctx, &mut greeted(Role::Admin), "credential.as", p.clone());
        assert_eq!(v["result"]["outcome"]["outcome"], "release", "{v}");
        assert_eq!(v["result"]["outcome"]["identity"], "gh-personal");
        assert_eq!(v["result"]["password"], "ghu_override");
        assert_eq!(
            asked.load(std::sync::atomic::Ordering::SeqCst),
            n,
            "never from an open class"
        );
    }
    let log = crate::audit::recent(d.path(), 10);
    let last = log.last().unwrap();
    assert_eq!(last.kind, "credential.as");
    assert!(last.outcome == "granted" && last.overridden, "{last:?}");
    assert_eq!(last.identity.as_deref(), Some("gh-personal"));
}

#[cfg(unix)]
#[test]
fn an_override_never_crosses_a_wall_and_doesnt_ask_when_refused() {
    let (d, ctx, asked) = as_ctx(false);
    // The employer identity in a personal repo: a walled identity serves only its class's repos
    // (D178), so it's refused before anyone is asked to confirm.
    let v = call(
        &ctx,
        &mut greeted(Role::Admin),
        "credential.as",
        as_params("gh-employer", "https://github.com/snds/app.git"),
    );
    assert_eq!(v["result"]["outcome"]["outcome"], "refuse", "{v}");
    assert!(v["result"].get("password").is_none(), "{v}");
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0);
    let last = crate::audit::recent(d.path(), 10);
    let last = last.last().unwrap();
    assert_eq!(last.kind, "credential.as");
    assert_eq!(last.outcome, "refused");
}

#[cfg(unix)]
#[test]
fn an_override_you_dont_confirm_hands_out_nothing() {
    let (d, ctx, asked) = as_ctx(true);
    let v = call(
        &ctx,
        &mut greeted(Role::Admin),
        "credential.as",
        as_params("gh-personal", "https://github.com/snds/app.git"),
    );
    assert_eq!(v["result"]["outcome"]["outcome"], "refuse", "{v}");
    assert!(
        v["result"]["outcome"]["reason"]
            .as_str()
            .unwrap()
            .contains("didn't confirm"),
        "{v}"
    );
    assert!(v["result"].get("password").is_none(), "{v}");
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(
        crate::audit::recent(d.path(), 10).is_empty(),
        "nothing released, nothing logged as granted"
    );

    // Without secure storage there's nothing to ask with: refused.
    let (_d2, mut bare, _) = as_ctx(false);
    bare.tokens = Default::default();
    let v = call(
        &bare,
        &mut greeted(Role::Admin),
        "credential.as",
        as_params("gh-personal", "https://github.com/snds/app.git"),
    );
    assert_eq!(v["result"]["outcome"]["outcome"], "refuse", "{v}");
    assert!(v["result"].get("password").is_none(), "{v}");
}
