//! Item 6's tests: the sealed vault, its class keys, presence, and the token store on top of it.
//! The Mac's keychain and Secure Enclave run on Sean's Mac (first run there); these use
//! [`MemoryKeys`] and [`FileKeys`].
use crate::daemon::{Held, Renewal, TokenStore};
use crate::signin::Secret;
use crate::vault::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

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
    fn class_key(&self, class: &str, reason: &str) -> Result<Key, String> {
        self.0.class_key(class, reason)
    }
}

/// Counts how often a class key is asked for: each ask is a Touch ID prompt on the Mac.
#[derive(Default)]
struct Counting {
    inner: MemoryKeys,
    asks: std::sync::Mutex<Vec<String>>,
}

impl KeyStore for Arc<Counting> {
    fn describe(&self) -> &'static str {
        "counting (tests)"
    }
    fn class_key(&self, class: &str, reason: &str) -> Result<Key, String> {
        self.asks.lock().unwrap().push(class.to_owned());
        self.inner.class_key(class, reason)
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
    let now = Instant::now();
    let v = Vault::new(d.path(), Box::new(keys.clone()), PRESENCE_DEFAULT);
    v.put("gh-personal", "personal", &held(CANARY), now)
        .unwrap();
    // The canary is in no file the access process wrote, and neither is the identity's name.
    for f in every_file(d.path()) {
        let text = String::from_utf8_lossy(&f);
        assert!(!text.contains(CANARY), "{text}");
        assert!(!text.contains("gh-personal"), "{text}");
    }
    // A new process over the same folder and keys reads it back.
    let again = Vault::new(d.path(), Box::new(keys), PRESENCE_DEFAULT);
    let h = again.get("gh-personal", "personal", now).unwrap().unwrap();
    assert_eq!(h.token.expose(), CANARY);
    assert_eq!(h.expires_at, Some(1_900_000_000));
    assert_eq!(again.classes().unwrap(), vec!["personal".to_owned()]);
}

#[test]
fn a_refresh_token_and_its_endpoint_are_kept_too() {
    let d = tempfile::tempdir().unwrap();
    let v = Vault::new(d.path(), Box::<MemoryKeys>::default(), PRESENCE_DEFAULT);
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
    v.put("linear-personal", "personal", &h, Instant::now())
        .unwrap();
    let back = v
        .get("linear-personal", "personal", Instant::now())
        .unwrap()
        .unwrap();
    let r = back.renewal.unwrap();
    assert_eq!(r.refresh.expose(), "refresh-canary");
    assert_eq!(r.token_endpoint, "https://mcp.example/token");
}

#[test]
fn another_device_or_another_class_can_not_open_the_file() {
    let d = tempfile::tempdir().unwrap();
    let now = Instant::now();
    let v = Vault::new(d.path(), Box::<MemoryKeys>::default(), PRESENCE_DEFAULT);
    v.put("gh-personal", "personal", &held(CANARY), now)
        .unwrap();
    // Other keys (another device, or a reset keychain): refused, never read as empty.
    let other = Vault::new(d.path(), Box::<MemoryKeys>::default(), PRESENCE_DEFAULT);
    let e = other.get("gh-personal", "personal", now).err().unwrap();
    assert!(e.contains("doesn't open"), "{e}");
    // The personal file put in the employer file's place won't open as the employer class.
    // (A vault with other keys refuses to write over a file it can't open, too.)
    assert!(other.put("x", "personal", &held("y"), now).is_err());
    let d = tempfile::tempdir().unwrap();
    let keys = Shared::default();
    let v = Vault::new(d.path(), Box::new(keys.clone()), PRESENCE_DEFAULT);
    v.put("gh-personal", "personal", &held(CANARY), now)
        .unwrap();
    v.put("gh-work", "employer", &held("work"), now).unwrap();
    std::fs::copy(
        d.path().join("vault/personal.sealed"),
        d.path().join("vault/employer.sealed"),
    )
    .unwrap();
    let fresh = Vault::new(d.path(), Box::new(keys), PRESENCE_DEFAULT);
    assert!(fresh.get("gh-personal", "employer", now).is_err());
    // A changed byte is refused too.
    let p = d.path().join("vault/personal.sealed");
    let mut t = std::fs::read_to_string(&p).unwrap();
    let i = t.find("\"data\": \"").unwrap() + 10;
    let c = if &t[i..=i] == "0" { "1" } else { "0" };
    t.replace_range(i..=i, c);
    std::fs::write(&p, t).unwrap();
    assert!(fresh.get("gh-personal", "personal", now).is_err());
}

#[test]
fn a_class_that_needs_presence_asks_once_per_interval_then_closes() {
    let d = tempfile::tempdir().unwrap();
    let keys = Arc::new(Counting::default());
    let hour = Duration::from_secs(3600);
    let v = Vault::new(d.path(), Box::new(keys.clone()), hour);
    let t0 = Instant::now();
    v.put("gh-work", "employer", &held("work"), t0).unwrap();
    v.get("gh-work", "employer", t0 + Duration::from_secs(60))
        .unwrap();
    assert_eq!(keys.asks.lock().unwrap().as_slice(), ["employer"]);
    assert!(v.is_open("employer", t0 + Duration::from_secs(60)));
    // Past the interval: closed, and the next read asks again.
    assert_eq!(v.close_expired(t0 + hour), vec!["employer".to_owned()]);
    assert!(!v.is_open("employer", t0 + hour));
    v.get("gh-work", "employer", t0 + hour).unwrap();
    assert_eq!(keys.asks.lock().unwrap().len(), 2);
    // The personal class asks the store each time and never needs presence.
    assert!(!needs_presence("personal") && needs_presence("employer"));
}

#[test]
fn linux_keeps_the_personal_class_only() {
    let d = tempfile::tempdir().unwrap();
    let keys = FileKeys {
        dir: d.path().join("keys"),
    };
    let a = keys.class_key("personal", "").unwrap();
    let b = keys.class_key("personal", "").unwrap();
    assert_eq!(a.bytes(), b.bytes(), "made once, then read");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::metadata(d.path().join("keys/personal.key")).unwrap();
        assert_eq!(m.permissions().mode() & 0o777, 0o600);
    }
    let e = keys.class_key("employer", "").err().unwrap();
    assert!(e.contains("needs presence"), "{e}");
    assert!(
        keys.class_key("../x", "").is_err(),
        "a class is a plain name"
    );
    assert!(format!("{a:?}") == "Key(…)", "a key never prints");
}

#[test]
fn clearing_removes_the_token_everywhere() {
    let d = tempfile::tempdir().unwrap();
    let now = Instant::now();
    let v = Vault::new(d.path(), Box::<MemoryKeys>::default(), PRESENCE_DEFAULT);
    v.put("a", "personal", &held("one"), now).unwrap();
    v.put("b", "personal", &held("two"), now).unwrap();
    assert!(v.remove("a", now).unwrap());
    assert!(v.get("a", "personal", now).unwrap().is_none());
    assert!(v.get("b", "personal", now).unwrap().is_some());
    assert!(v.remove("b", now).unwrap());
    assert!(
        !d.path().join("vault/personal.sealed").exists(),
        "an empty class leaves no file"
    );
    assert!(!v.remove("b", now).unwrap());
}

#[test]
fn the_token_store_keeps_loads_and_forgets_through_the_vault() {
    let d = tempfile::tempdir().unwrap();
    let keys = Shared::default();
    let store = TokenStore::with_vault(Vault::new(
        d.path(),
        Box::new(keys.clone()),
        PRESENCE_DEFAULT,
    ));
    assert_eq!(
        store.keep("gh-personal", Some("personal"), held(CANARY)),
        Ok(true)
    );
    // Not named by the policy: held, not kept.
    assert_eq!(store.keep("stray", None, held("x")), Ok(false));
    // After a restart: nothing in memory until it's asked for, then it's back.
    let after = TokenStore::with_vault(Vault::new(d.path(), Box::new(keys), PRESENCE_DEFAULT));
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
            PRESENCE_DEFAULT,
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
        PRESENCE_DEFAULT,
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
        PRESENCE_DEFAULT,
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
    let again = Vault::new(d.path(), Box::new(keys), PRESENCE_DEFAULT)
        .get("gh-personal", "personal", Instant::now())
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
