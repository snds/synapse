//! The lock on Synapse's access (D289), against a pretend computer.
use crate::daemon::{Ctx, Role, Session, TokenStore, handle_line, policy_path};
use crate::lock::*;
use crate::vault::{MemoryKeys, Vault};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::Duration;

#[derive(Default)]
struct Pretend {
    locked: AtomicBool,
    slept_s: AtomicU64,
}

impl Computer for Arc<Pretend> {
    fn supported(&self) -> bool {
        true
    }
    fn screen_locked(&self) -> bool {
        self.locked.load(SeqCst)
    }
    fn slept(&self) -> Duration {
        Duration::from_secs(self.slept_s.load(SeqCst))
    }
}

impl Pretend {
    fn screen(&self, locked: bool) {
        self.locked.store(locked, SeqCst);
    }
    fn sleeps(&self, s: u64) {
        self.slept_s.fetch_add(s, SeqCst);
    }
}

fn lock(d: &std::path::Path) -> (Arc<Pretend>, Arc<Lock>) {
    let c = Arc::new(Pretend::default());
    (c.clone(), Arc::new(Lock::new(d, Box::new(c))))
}

#[test]
fn by_default_it_locks_after_a_sleep_and_opens_when_you_unlock() {
    let d = tempfile::tempdir().unwrap();
    let (c, l) = lock(d.path());
    assert_eq!(l.when(), When::Sleep);
    assert!(!l.locked());
    // The screen locks while the computer stays awake: agents keep working.
    c.screen(true);
    assert!(!l.locked());
    // It sleeps, and wakes to a locked screen.
    c.sleeps(600);
    assert!(l.locked());
    c.screen(false);
    assert!(!l.locked());
    // The next screen lock isn't held to the sleep you came back from.
    c.screen(true);
    assert!(!l.locked());
    // A computer that asks for nothing on waking has nothing to follow.
    c.screen(false);
    c.sleeps(600);
    assert!(!l.locked());
}

#[test]
fn the_other_two_choices_and_a_file_that_does_not_read() {
    let d = tempfile::tempdir().unwrap();
    let (c, l) = lock(d.path());
    l.set(When::Screen).unwrap();
    assert!(!l.locked());
    c.screen(true);
    assert!(l.locked());
    l.set(When::Never).unwrap();
    c.sleeps(600);
    assert!(!l.locked());
    // The choice survives a restart; a broken file falls back to the default, not to "never".
    assert_eq!(lock(d.path()).1.when(), When::Never);
    std::fs::write(d.path().join("lock.json"), "{").unwrap();
    assert_eq!(l.when(), When::Sleep);
    assert!(l.locked());
}

#[test]
fn a_platform_that_can_not_say_never_locks() {
    #[cfg(not(target_os = "macos"))]
    {
        let d = tempfile::tempdir().unwrap();
        let l = Lock::new(d.path(), Box::new(This));
        l.set(When::Screen).unwrap();
        assert!(!l.supported() && !l.locked());
    }
}

fn ctx(d: &std::path::Path, l: Arc<Lock>) -> Ctx {
    std::fs::write(
        policy_path(d),
        include_str!("../../../docs/stage-4/policy.example.toml"),
    )
    .unwrap();
    let tokens = TokenStore::with_vault(Vault::new(d, Box::<MemoryKeys>::default())).with_lock(l);
    for id in ["gh-personal", "linear-personal"] {
        let held = crate::daemon::Held {
            token: crate::signin::Secret::new(b"canary-token".to_vec()),
            expires_at: None,
            renewal: None,
        };
        tokens.keep(id, Some("personal"), held).unwrap();
    }
    Ctx {
        data: d.to_path_buf(),
        device: Some("personal-mbp".into()),
        hostname: String::new(),
        gh: "gh".into(),
        tokens: Arc::new(tokens),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    }
}

fn call(ctx: &Ctx, s: &mut Session, method: &str, params: Value) -> Value {
    s.greeted = true;
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    serde_json::from_str(&handle_line(ctx, s, &line).unwrap()).unwrap()
}

#[test]
fn nothing_is_released_while_locked_and_no_sign_in_is_asked_for() {
    let d = tempfile::tempdir().unwrap();
    let (c, l) = lock(d.path());
    l.set(When::Screen).unwrap();
    let ctx = ctx(d.path(), l);
    let repo = "https://github.com/snds/app.git";
    let credential =
        json!({"target": {"kind": "repo", "value": repo}, "remotes": [repo], "surface": "git"});
    let gateway = json!({"service": "linear", "remotes": [repo], "surface": "claude-code"});
    let ask = |method: &str, params: &Value| {
        call(
            &ctx,
            &mut Session::new(Role::Helper),
            method,
            params.clone(),
        )
    };
    let v = ask("credential", &credential);
    assert_eq!(v["result"]["password"], "canary-token", "{v}");

    c.screen(true);
    for (method, params) in [
        ("credential", &credential),
        ("gateway.open", &gateway),
        ("ssh.session", &json!({"ask": credential})),
    ] {
        let v = ask(method, params);
        assert_eq!(v["result"]["outcome"]["outcome"], "refuse", "{method}: {v}");
        assert!(
            v["result"]["outcome"]["reason"]
                .as_str()
                .unwrap()
                .contains("locked until you unlock"),
            "{method}: {v}"
        );
        assert!(!v.to_string().contains("canary-token"));
    }
    // Locked isn't signed out: the app isn't told to offer Reconnect.
    assert!(ctx.approvals.signins().is_empty());

    c.screen(false);
    let v = ask("credential", &credential);
    assert_eq!(v["result"]["password"], "canary-token", "{v}");
}

#[test]
fn an_open_gateway_connection_stops_while_locked() {
    let d = tempfile::tempdir().unwrap();
    let (c, l) = lock(d.path());
    l.set(When::Screen).unwrap();
    let mut s = crate::gateway::Session::new(
        "linear",
        "linear-personal",
        // Nothing answers here: a message that was sent would come back as a failed request.
        "http://127.0.0.1:1/mcp".into(),
        crate::signin::Secret::new(b"canary-token".to_vec()),
        &Default::default(),
    );
    s.locked = Some(Box::new(move || l.locked()));
    let line = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/list"}).to_string();
    let open = crate::gateway::relay(&mut s, &line).0.join("");
    assert!(!open.contains("locked until you unlock"), "{open}");
    c.screen(true);
    let shut = crate::gateway::relay(&mut s, &line).0.join("");
    assert!(shut.contains("locked until you unlock"), "{shut}");
    assert_eq!(serde_json::from_str::<Value>(&shut).unwrap()["id"], 9);
    // A notification has no answer to give, and still isn't sent on.
    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string();
    assert!(crate::gateway::relay(&mut s, &note).0.is_empty());
}

#[test]
fn only_you_choose_when_it_locks() {
    let d = tempfile::tempdir().unwrap();
    let (_c, l) = lock(d.path());
    let ctx = ctx(d.path(), l.clone());
    for method in ["lock.get", "lock.set"] {
        let v = call(
            &ctx,
            &mut Session::new(Role::Helper),
            method,
            json!({"when": "never"}),
        );
        assert_eq!(v["error"]["code"], -32003, "{v}");
    }
    assert_eq!(l.when(), When::Sleep);
    let ui = || Session::new(Role::Ui);
    let v = call(&ctx, &mut ui(), "lock.get", json!({}));
    assert_eq!(v["result"], json!({"supported": true, "when": "sleep"}));
    let v = call(&ctx, &mut ui(), "lock.set", json!({"when": "screen"}));
    assert_eq!(v["result"], json!({"supported": true, "when": "screen"}));
    assert_eq!(l.when(), When::Screen);
    let v = call(&ctx, &mut ui(), "lock.set", json!({"when": "sometimes"}));
    assert_eq!(v["error"]["code"], -32602, "{v}");
    // The change is in the activity log.
    let log = std::fs::read_to_string(d.path().join("audit.jsonl")).unwrap();
    assert!(log.contains("lock.set") && log.contains("screen"), "{log}");
}
