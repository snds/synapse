//! Item 10's rest (D210): connect, reconnect and remove from the app, with a stand-in GitHub.
use crate::connect::*;
use crate::daemon::{Ctx, Role, Session, TokenStore, Tokens, handle_line, policy_path};
use crate::policy::{Identity, Policy, Thresholds};
use crate::signin::{Answer, Endpoints, Http, Secret};
use crate::vault::{MemoryKeys, PRESENCE_DEFAULT, Vault};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

/// A stand-in GitHub that's thread-safe: posts answered in order, `/user` with one login.
struct Stand {
    posts: Mutex<Vec<String>>,
    login: String,
}

impl Stand {
    fn new(posts: &[&str], login: &str) -> Self {
        Self {
            posts: Mutex::new(posts.iter().rev().map(|p| (*p).to_owned()).collect()),
            login: login.into(),
        }
    }
}

impl Http for Stand {
    fn post_form(&self, _url: &str, _form: &[(&str, &str)]) -> Result<Answer, String> {
        let body = self.posts.lock().unwrap().pop().ok_or("no more answers")?;
        Ok(Answer {
            status: 200,
            headers: vec![],
            body,
        })
    }
    fn get_bearer(&self, _url: &str, _token: &Secret) -> Result<Answer, String> {
        Ok(Answer {
            status: 200,
            headers: vec![],
            body: format!("{{\"login\":\"{}\"}}", self.login),
        })
    }
}

const START: &str = r#"{"device_code":"dc-1","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","expires_in":900,"interval":0}"#;
const GRANT: &str = r#"{"access_token":"ghu_connected","expires_in":28800,"refresh_token":"ghr_connected","token_type":"bearer"}"#;

fn personal(github_app: Option<&str>) -> Identity {
    let mut i = Policy::parse(POLICY)
        .unwrap()
        .identity("gh-personal")
        .unwrap()
        .clone();
    i.github_app = github_app.map(str::to_owned);
    i
}

fn store(dir: &std::path::Path) -> Tokens {
    Arc::new(TokenStore::with_vault(Vault::new(
        dir,
        Box::<MemoryKeys>::default(),
        PRESENCE_DEFAULT,
    )))
}

fn wait_done(dir: &std::path::Path, id: &str) -> Attempt {
    for _ in 0..200 {
        match state(dir, id) {
            Some(a @ (Attempt::Done { .. } | Attempt::Failed { .. })) => return a,
            _ => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
    panic!("the sign-in didn't finish")
}

#[test]
fn connecting_shows_the_code_then_keeps_a_token_for_the_right_account() {
    let d = tempfile::tempdir().unwrap();
    let tokens = store(d.path());
    let i = personal(Some("Iv1.standin"));
    let a = start(
        d.path(),
        &tokens,
        &i,
        Thresholds::default(),
        Stand::new(&[START, GRANT], "snds"),
        Endpoints::default(),
        crate::daemon::now_s(),
    );
    assert!(
        matches!(&a, Attempt::Code { code, .. } if code == "WDJB-MJHT"),
        "{a:?}"
    );
    assert_eq!(
        wait_done(d.path(), "gh-personal"),
        Attempt::Done {
            account: "snds".into()
        }
    );
    let v = view(d.path(), &tokens, &i);
    assert_eq!(v["token"], "kept", "{v}");
    assert_eq!(v["renews"], true, "{v}");
    // The view never carries the token.
    assert!(!v.to_string().contains("ghu_connected"), "{v}");
}

#[test]
fn a_sign_in_to_another_account_is_refused_and_nothing_is_kept() {
    let d = tempfile::tempdir().unwrap();
    let tokens = store(d.path());
    let i = personal(Some("Iv1.standin"));
    start(
        d.path(),
        &tokens,
        &i,
        Thresholds::default(),
        Stand::new(&[START, GRANT], "someone-else"),
        Endpoints::default(),
        crate::daemon::now_s(),
    );
    let end = wait_done(d.path(), "gh-personal");
    assert!(
        matches!(&end, Attempt::Failed { reason } if reason.starts_with("refused")),
        "{end:?}"
    );
    assert_eq!(view(d.path(), &tokens, &i)["token"], "none");
}

#[test]
fn without_a_way_in_the_app_says_how_and_starts_nothing() {
    let d = tempfile::tempdir().unwrap();
    let tokens = store(d.path());
    let i = personal(None);
    let a = start(
        d.path(),
        &tokens,
        &i,
        Thresholds::default(),
        Stand::new(&[], "snds"),
        Endpoints::default(),
        0,
    );
    assert!(
        matches!(&a, Attempt::Failed { reason } if reason.contains("github_app")),
        "{a:?}"
    );
    let v = view(d.path(), &tokens, &i);
    assert!(
        v["connect_by"].is_null() && v["cannot_connect"].as_str().unwrap().contains("github_app")
    );
}

#[test]
fn removing_forgets_the_token_and_the_ssh_key_and_only_the_app_or_admin_may() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(policy_path(d.path()), POLICY).unwrap();
    let ctx = Ctx {
        data: d.path().to_path_buf(),
        device: Some("personal-mbp".into()),
        hostname: String::new(),
        gh: "gh".into(),
        tokens: store(d.path()),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    let call = |role: Role, method: &str, params: Value| -> Value {
        let mut s = Session::new(role);
        s.greeted = true;
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        serde_json::from_str(&handle_line(&ctx, &mut s, &line.to_string()).unwrap()).unwrap()
    };
    let held = crate::daemon::Held {
        token: Secret::new(b"ghu_kept".to_vec()),
        expires_at: None,
        renewal: None,
    };
    ctx.tokens
        .keep("gh-personal", Some("personal"), held)
        .unwrap();
    let pubkey = crate::ssh::key_path(d.path(), "gh-personal");
    std::fs::create_dir_all(pubkey.parent().unwrap()).unwrap();
    std::fs::write(&pubkey, "ssh-ed25519 AAAA x\n").unwrap();
    // An agent's helper can't see or change any of it.
    for m in ["identities.state", "identity.connect", "identity.forget"] {
        let v = call(Role::Helper, m, json!({"identity": "gh-personal"}));
        assert!(v["error"].is_object(), "{m}: {v}");
    }
    let v = call(Role::Ui, "identities.state", json!({}));
    let row = v["result"]["identities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "gh-personal")
        .unwrap()
        .clone();
    assert_eq!(
        (row["token"].as_str(), row["ssh"].as_str()),
        (Some("kept"), Some("agent")),
        "{row}"
    );
    assert!(!v.to_string().contains("ghu_kept"));
    let v = call(
        Role::Ui,
        "identity.forget",
        json!({"identity": "gh-personal"}),
    );
    assert_eq!(v["result"]["token"], true, "{v}");
    assert_eq!(v["result"]["ssh_key"], true, "{v}");
    assert!(!pubkey.exists());
    let v = call(Role::Ui, "identities.state", json!({}));
    assert!(v.to_string().contains("\"token\":\"none\""), "{v}");
    // It's in the audit log, with who asked.
    let log = std::fs::read_to_string(crate::audit::log_path(d.path())).unwrap();
    assert!(log.contains("identity.forget"), "{log}");
    // An identity the policy doesn't name is refused.
    let v = call(Role::Ui, "identity.forget", json!({"identity": "nobody"}));
    assert!(v["error"].is_object(), "{v}");
}
