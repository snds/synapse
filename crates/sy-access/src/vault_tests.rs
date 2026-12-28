//! Item 6's tests: the sealed vault, its class keys, presence, and the token store on top of it.
//! The Mac's keychain and Secure Enclave run on Sean's Mac (first run there); these use
//! [`MemoryKeys`] and [`FileKeys`].
use crate::daemon::{Held, Renewal, TokenStore};
use crate::signin::Secret;
use crate::vault::*;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;

const CANARY: &str = "canary-token-7f3a9c";

fn held(token: &str) -> Held {
    Held {
        token: Secret::new(token.as_bytes().to_vec()),
        expires_at: Some(1_900_000_000),
        renewal: None,
    }
}

/// Keys that survive a "restart": one store shared by two vaults over the same folder.
#[derive(Clone, Default)]
struct Shared(Arc<MemoryKeys>);

impl KeyStore for Shared {
    fn describe(&self) -> &'static str {
        "shared memory keys (tests)"
    }
    fn class_key(&self, class: &str) -> Result<Key, String> {
        self.0.class_key(class)
    }
}

/// The Mac's store as it is after an update from before D288: every class but the personal one has
/// its key behind Touch ID until something you do moves it. Counts each time the system would ask.
#[derive(Default)]
struct BehindTouchId {
    inner: MemoryKeys,
    moved: std::sync::atomic::AtomicBool,
    asks: std::sync::atomic::AtomicUsize,
}

impl KeyStore for Arc<BehindTouchId> {
    fn describe(&self) -> &'static str {
        "behind Touch ID (tests)"
    }
    fn class_key(&self, class: &str) -> Result<Key, String> {
        if class != "personal" && !self.moved.load(SeqCst) {
            return Err(format!("the {class} sign-ins were kept behind Touch ID"));
        }
        self.inner.class_key(class)
    }
    fn class_key_for_you(&self, class: &str) -> Result<Key, String> {
        if class != "personal" && !self.moved.swap(true, SeqCst) {
            self.asks.fetch_add(1, SeqCst);
        }
        self.inner.class_key(class)
    }
}

fn every_file(dir: &std::path::Path) -> Vec<Vec<u8>> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(every_file(&p));
        } else {
            out.push(std::fs::read(p).unwrap());
        }
    }
    out
}

#[test]
fn a_kept_token_survives_a_restart_and_is_never_in_a_file_in_plain() {
    let d = tempfile::tempdir().unwrap();
    let keys = Shared::default();
    let v = Vault::new(d.path(), Box::new(keys.clone()));
    v.put("gh-personal", "personal", &held(CANARY)).unwrap();
    // The canary is in no file the access process wrote, and neither is the identity's name.
    for f in every_file(d.path()) {
        let text = String::from_utf8_lossy(&f);
        assert!(!text.contains(CANARY), "{text}");
        assert!(!text.contains("gh-personal"), "{text}");
    }
    // A new process over the same folder and keys reads it back.
    let again = Vault::new(d.path(), Box::new(keys));
    let h = again.get("gh-personal", "personal").unwrap().unwrap();
    assert_eq!(h.token.expose(), CANARY);
    assert_eq!(h.expires_at, Some(1_900_000_000));
    assert_eq!(again.classes().unwrap(), vec!["personal".to_owned()]);
}

#[test]
fn a_refresh_token_and_its_endpoint_are_kept_too() {
    let d = tempfile::tempdir().unwrap();
    let v = Vault::new(d.path(), Box::<MemoryKeys>::default());
    let h = Held {
        token: Secret::new(b"access".to_vec()),
        expires_at: None,
        renewal: Some(Renewal {
            refresh: Secret::new(b"refresh-canary".to_vec()),
            token_endpoint: "https://mcp.example/token".into(),
            client_id: "client".into(),
            resource: "https://mcp.example/".into(),
            kind: Default::default(),
        }),
    };
    v.put("linear-personal", "personal", &h).unwrap();
    let back = v.get("linear-personal", "personal").unwrap().unwrap();
    let r = back.renewal.unwrap();
    assert_eq!(r.refresh.expose(), "refresh-canary");
    assert_eq!(r.token_endpoint, "https://mcp.example/token");
}

#[test]
fn another_device_or_another_class_can_not_open_the_file() {
    let d = tempfile::tempdir().unwrap();
    let v = Vault::new(d.path(), Box::<MemoryKeys>::default());
    v.put("gh-personal", "personal", &held(CANARY)).unwrap();
    // Other keys (another device, or a reset keychain): refused, never read as empty.
    let other = Vault::new(d.path(), Box::<MemoryKeys>::default());
    let e = other.get("gh-personal", "personal").err().unwrap();
    assert!(e.contains("doesn't open"), "{e}");
    // The personal file put in the employer file's place won't open as the employer class.
    // (A vault with other keys refuses to write over a file it can't open, too.)
    assert!(other.put("x", "personal", &held("y")).is_err());
    let d = tempfile::tempdir().unwrap();
    let keys = Shared::default();
    let v = Vault::new(d.path(), Box::new(keys.clone()));
    v.put("gh-personal", "personal", &held(CANARY)).unwrap();
    v.put("gh-work", "employer", &held("work")).unwrap();
    std::fs::copy(
        d.path().join("vault/personal.sealed"),
        d.path().join("vault/employer.sealed"),
    )
    .unwrap();
    let fresh = Vault::new(d.path(), Box::new(keys));
    assert!(fresh.get("gh-personal", "employer").is_err());
    // A changed byte is refused too.
    let p = d.path().join("vault/personal.sealed");
    let mut t = std::fs::read_to_string(&p).unwrap();
    let i = t.find("\"data\": \"").unwrap() + 10;
    let c = if &t[i..=i] == "0" { "1" } else { "0" };
    t.replace_range(i..=i, c);
    std::fs::write(&p, t).unwrap();
    assert!(fresh.get("gh-personal", "personal").is_err());
}

#[test]
fn reading_a_token_never_asks_and_an_old_key_moves_once_when_you_sign_in() {
    let d = tempfile::tempdir().unwrap();
    let old = Arc::new(BehindTouchId::default());
    // What an earlier version left: a token sealed under a key that is still behind Touch ID.
    Vault::new(d.path(), Box::new(old.clone()))
        .put("linear-app", "app", &held(CANARY))
        .unwrap();
    old.moved.store(false, SeqCst);
    old.asks.store(0, SeqCst);
    let store = TokenStore::with_vault(Vault::new(d.path(), Box::new(old.clone())));
    // The hourly check, and anything else in the background: refused with why, never a prompt.
    for _ in 0..24 {
        let e = store.load("linear-app", "app").unwrap_err();
        assert!(e.contains("behind Touch ID"), "{e}");
    }
    assert_eq!(old.asks.load(SeqCst), 0);
    // Signing in again is something you did: it asks once, then never again.
    assert_eq!(store.keep("linear-app", Some("app"), held("new")), Ok(true));
    let after = TokenStore::with_vault(Vault::new(d.path(), Box::new(old.clone())));
    for _ in 0..24 {
        after.load("linear-app", "app").unwrap();
    }
    assert_eq!(after.lock().unwrap()["linear-app"].token.expose(), "new");
    assert_eq!(old.asks.load(SeqCst), 1);
}

#[test]
fn linux_keeps_the_personal_class_only() {
    let d = tempfile::tempdir().unwrap();
    let keys = FileKeys {
        dir: d.path().join("keys"),
    };
    let a = keys.class_key("personal").unwrap();
    let b = keys.class_key("personal").unwrap();
    assert_eq!(a.bytes(), b.bytes(), "made once, then read");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::metadata(d.path().join("keys/personal.key")).unwrap();
        assert_eq!(m.permissions().mode() & 0o777, 0o600);
    }
    let e = keys.class_key("employer").err().unwrap();
    assert!(e.contains("doesn't keep"), "{e}");
    assert!(keys.class_key("../x").is_err(), "a class is a plain name");
    assert!(format!("{a:?}") == "Key(…)", "a key never prints");
}

#[test]
fn clearing_removes_the_token_everywhere() {
    let d = tempfile::tempdir().unwrap();
    let v = Vault::new(d.path(), Box::<MemoryKeys>::default());
    v.put("a", "personal", &held("one")).unwrap();
    v.put("b", "personal", &held("two")).unwrap();
    assert!(v.remove("a").unwrap());
    assert!(v.get("a", "personal").unwrap().is_none());
    assert!(v.get("b", "personal").unwrap().is_some());
    assert!(v.remove("b").unwrap());
    assert!(
        !d.path().join("vault/personal.sealed").exists(),
        "an empty class leaves no file"
    );
    assert!(!v.remove("b").unwrap());
}

#[test]
fn the_token_store_keeps_loads_and_forgets_through_the_vault() {
    let d = tempfile::tempdir().unwrap();
    let keys = Shared::default();
    let store = TokenStore::with_vault(Vault::new(d.path(), Box::new(keys.clone())));
    assert_eq!(
        store.keep("gh-personal", Some("personal"), held(CANARY)),
        Ok(true)
    );
    // Not named by the policy: held, not kept.
    assert_eq!(store.keep("stray", None, held("x")), Ok(false));
    // After a restart: nothing in memory until it's asked for, then it's back.
    let after = TokenStore::with_vault(Vault::new(d.path(), Box::new(keys)));
    assert!(after.lock().unwrap().is_empty());
    after.load("gh-personal", "personal").unwrap();
    assert_eq!(after.lock().unwrap()["gh-personal"].token.expose(), CANARY);
    after.load("stray", "personal").unwrap();
    assert!(!after.lock().unwrap().contains_key("stray"));
    assert_eq!(after.forget("gh-personal"), Ok(true));
    after.load("gh-personal", "personal").unwrap();
    assert!(after.lock().unwrap().is_empty());
    // With no vault, nothing is kept, as before item 6.
    let none = TokenStore::default();
    assert_eq!(none.keep("a", Some("personal"), held("x")), Ok(false));
}

#[test]
fn token_set_keeps_a_token_the_policy_names_and_status_says_where() {
    use crate::daemon::{Ctx, Role, Session, handle_line, policy_path};
    use serde_json::{Value, json};
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        policy_path(d.path()),
        include_str!("../../../docs/stage-4/policy.example.toml"),
    )
    .unwrap();
    let keys = Shared::default();
    let ctx = |keys: &Shared| Ctx {
        data: d.path().to_path_buf(),
        device: None,
        hostname: "personal-mbp.local".into(),
        gh: "gh".into(),
        tokens: Arc::new(TokenStore::with_vault(Vault::new(
            d.path(),
            Box::new(keys.clone()),
        ))),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    let call = |ctx: &Ctx, method: &str, params: Value| -> Value {
        let mut s = Session::new(Role::Admin);
        s.greeted = true;
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        serde_json::from_str(&handle_line(ctx, &mut s, &line.to_string()).unwrap()).unwrap()
    };
    let first = ctx(&keys);
    let v = call(
        &first,
        "token.set",
        json!({"identity": "gh-personal", "token": CANARY}),
    );
    assert_eq!(v["result"]["until"], "you clear it", "{v}");
    let v = call(
        &first,
        "token.set",
        json!({"identity": "nobody", "token": "x"}),
    );
    assert_eq!(v["result"]["until"], "this process stops", "{v}");
    assert!(
        v["result"]["not_kept"].as_str().unwrap().contains("policy"),
        "{v}"
    );
    // A restarted process: the kept class shows, and the token comes back when it's needed.
    let second = ctx(&keys);
    let v = call(&second, "status", json!({}));
    assert_eq!(v["result"]["kept_classes"], json!(["personal"]), "{v}");
    assert!(
        v["result"]["storage"]
            .as_str()
            .unwrap()
            .contains("shared memory keys")
    );
    let p = crate::daemon::load_policy(d.path()).unwrap();
    let id = p.identity("gh-personal").unwrap();
    assert_eq!(
        crate::daemon::token_for(&second, id).unwrap().expose(),
        CANARY
    );
    let v = call(&second, "token.clear", json!({"identity": "gh-personal"}));
    assert_eq!(v["result"]["cleared"], "gh-personal", "{v}");
    let v = call(&ctx(&keys), "status", json!({}));
    assert_eq!(v["result"]["kept_classes"], json!([]), "{v}");
}

/// A stand-in for GitHub's token endpoint: answers every POST with fresh tokens; counts them.
fn github_stand_in() -> (String, Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = hits.clone();
    std::thread::spawn(move || {
        for mut s in listener.incoming().flatten() {
            // Read the whole request: the client may send the headers and the body in separate
            // writes, so one read can stop before the form body (a flaky "bad_refresh_token").
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&raw);
                if let Some(end) = text.find("\r\n\r\n") {
                    let length = text[..end]
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    if raw.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let req = String::from_utf8_lossy(&raw).into_owned();
            let ok = req.starts_with("POST /login/oauth/access_token")
                && req.contains("grant_type=refresh_token")
                && req.contains("refresh_token=ghr_old");
            let n = seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let body = if ok {
                format!(
                    r#"{{"access_token":"ghu_new{n}","expires_in":28800,"refresh_token":"ghr_old","refresh_token_expires_in":15897600}}"#
                )
            } else {
                r#"{"error":"bad_refresh_token"}"#.to_owned()
            };
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (url, hits)
}

#[test]
fn a_github_app_token_renews_itself_in_its_last_15_minutes_and_stays_kept() {
    use crate::daemon::{GITHUB_TOKEN_PATH, RenewKind, renew_held};
    let (web, hits) = github_stand_in();
    let d = tempfile::tempdir().unwrap();
    let keys = Shared::default();
    let tokens = Arc::new(TokenStore::with_vault(Vault::new(
        d.path(),
        Box::new(keys.clone()),
    )));
    let endpoint = format!("{web}{GITHUB_TOKEN_PATH}");
    let soon = crate::daemon::now_s() + 10 * 60;
    let t = crate::signin::Tokens {
        access: Secret::new(b"ghu_old".to_vec()),
        expires_at: Some(soon),
        refresh: Some(Secret::new(b"ghr_old".to_vec())),
        refresh_expires_at: None,
    };
    let h = Held::from_github(t, &endpoint, "Iv1.client");
    assert_eq!(h.renewal.as_ref().unwrap().kind, RenewKind::GitHubApp);
    tokens.keep("gh-personal", Some("personal"), h).unwrap();
    // The kind survives the vault: a restarted process renews it the GitHub way.
    let after = Arc::new(TokenStore::with_vault(Vault::new(
        d.path(),
        Box::new(keys.clone()),
    )));
    after.load("gh-personal", "personal").unwrap();
    assert_eq!(
        after.lock().unwrap()["gh-personal"]
            .renewal
            .as_ref()
            .unwrap()
            .kind,
        RenewKind::GitHubApp
    );
    let fresh = renew_held(&after, "gh-personal").unwrap();
    assert_eq!(fresh.expose(), "ghu_new1");
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
    // The renewed token is the one kept now, with its new expiry.
    let again = Vault::new(d.path(), Box::new(keys))
        .get("gh-personal", "personal")
        .unwrap()
        .unwrap();
    assert_eq!(again.token.expose(), "ghu_new1");
    assert!(again.expires_at.unwrap() > crate::daemon::now_s() + 7 * 3600);
    // 10 minutes left is inside GitHub's window (15), outside an MCP token's (1).
    assert!(RenewKind::GitHubApp.ahead_s() > 10 * 60 && RenewKind::McpOAuth.ahead_s() < 10 * 60);
}

#[test]
fn only_a_program_inside_an_app_bundle_counts_as_bundled() {
    use crate::vault::in_bundle;
    use std::path::Path;
    assert!(in_bundle(Path::new(
        "/Users/me/Applications/Example Access.app/Contents/MacOS/sy-access"
    )));
    for bare in [
        "/Users/me/Projects/app/target/release/sy-access",
        "/Applications/Contents/MacOS/sy-access",
        "/x/Thing.app/Contents/Resources/sy-access",
        "sy-access",
    ] {
        assert!(!in_bundle(Path::new(bare)), "{bare}");
    }
}
