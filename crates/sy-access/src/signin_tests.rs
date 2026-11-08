//! Item 7's tests: the device flow, refresh, identity pinning (S11) and limits, against a stand-in
//! GitHub; then one real round trip over a local socket, so the HTTP client itself is exercised.
use crate::policy::{Identity, Thresholds};
use crate::signin::*;
use std::cell::{Cell, RefCell};

const NOW: i64 = 1_793_793_600; // 2026-11-04 12:00:00 UTC

/// A stand-in GitHub: posts are answered in order; `/user` answers one way.
struct Stand {
    posts: RefCell<Vec<(u16, String)>>,
    user: (u16, String, Vec<(String, String)>),
    seen_forms: RefCell<Vec<String>>,
    seen_tokens: RefCell<Vec<String>>,
}

impl Stand {
    fn new(posts: &[&str], login: &str) -> Self {
        Self {
            posts: RefCell::new(posts.iter().rev().map(|b| (200, (*b).to_owned())).collect()),
            user: (200, format!("{{\"login\":\"{login}\"}}"), vec![]),
            seen_forms: RefCell::default(),
            seen_tokens: RefCell::default(),
        }
    }
    fn with_headers(mut self, h: &[(&str, &str)]) -> Self {
        self.user.2 = h
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        self
    }
}

impl Http for Stand {
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, String> {
        self.seen_forms.borrow_mut().push(format!("{url} {form:?}"));
        let (status, body) = self.posts.borrow_mut().pop().ok_or("no more answers")?;
        Ok(Answer {
            status,
            headers: vec![],
            body,
        })
    }
    fn get_bearer(&self, _url: &str, token: &Secret) -> Result<Answer, String> {
        self.seen_tokens
            .borrow_mut()
            .push(token.expose().to_owned());
        Ok(Answer {
            status: self.user.0,
            headers: self.user.2.clone(),
            body: self.user.1.clone(),
        })
    }
}

fn identity(account: &str) -> Identity {
    Identity {
        id: "gh-personal".into(),
        provider: "github".into(),
        class: "personal".into(),
        account: Some(account.into()),
        workspace: None,
        site: None,
        sign_in: vec!["github-app".into()],
        github_app: None,
        commit: None,
    }
}

fn limits() -> Thresholds {
    Thresholds {
        max_token_lifetime_days: Some(90),
        refuse_scopes: Some(vec!["delete_repo".into(), "admin:org".into()]),
        ..Thresholds::default()
    }
}

fn tokens(access: &str, expires_at: Option<i64>) -> Tokens {
    Tokens {
        access: Secret::new(access.as_bytes().to_vec()),
        expires_at,
        refresh: None,
        refresh_expires_at: None,
    }
}

const START: &str = r#"{"device_code":"dc-123","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#;
const GRANT: &str = r#"{"access_token":"ghu_standin","expires_in":28800,"refresh_token":"ghr_standin","refresh_token_expires_in":15897600,"token_type":"bearer"}"#;

#[test]
fn the_device_flow_waits_slows_down_when_told_and_returns_expiring_tokens() {
    let gh = Stand::new(
        &[
            START,
            r#"{"error":"authorization_pending"}"#,
            r#"{"error":"slow_down","interval":10}"#,
            GRANT,
        ],
        "snds",
    );
    let ep = Endpoints::default();
    let dc = start_device(&gh, &ep, "Iv1.standin", NOW).unwrap();
    assert_eq!((dc.user_code.as_str(), dc.interval), ("WDJB-MJHT", 5));
    let waits = RefCell::new(vec![]);
    let t = poll_device(&gh, &ep, "Iv1.standin", &dc, &|| NOW, &|s| {
        waits.borrow_mut().push(s)
    })
    .unwrap();
    assert_eq!(
        *waits.borrow(),
        [5, 5, 10],
        "it waits, and waits longer after slow_down"
    );
    assert_eq!(t.expires_at, Some(NOW + 28_800));
    assert!(t.refresh.is_some());
    assert!(gh.seen_forms.borrow()[1].contains("urn:ietf:params:oauth:grant-type:device_code"));
}

#[test]
fn a_cancelled_or_expired_code_stops_the_flow() {
    let ep = Endpoints::default();
    let gh = Stand::new(&[START, r#"{"error":"access_denied"}"#], "snds");
    let dc = start_device(&gh, &ep, "c", NOW).unwrap();
    assert_eq!(
        poll_device(&gh, &ep, "c", &dc, &|| NOW, &|_| {}).unwrap_err(),
        "the sign-in was cancelled in the browser"
    );
    // The clock runs past the code's 15 minutes before anyone enters it.
    let gh = Stand::new(&[START], "snds");
    let dc = start_device(&gh, &ep, "c", NOW).unwrap();
    let late = Cell::new(NOW);
    let e = poll_device(&gh, &ep, "c", &dc, &|| late.get(), &|s| {
        late.set(late.get() + 1000 * i64::try_from(s).unwrap())
    })
    .unwrap_err();
    assert!(e.contains("expired"), "{e}");
}

#[test]
fn refresh_swaps_the_refresh_token_and_knows_when_its_due() {
    let gh = Stand::new(&[GRANT], "snds");
    let old = Secret::new(b"ghr_old".to_vec());
    let t = refresh(&gh, &Endpoints::default(), "c", &old, NOW).unwrap();
    assert_eq!(t.expires_at, Some(NOW + 28_800));
    assert!(gh.seen_forms.borrow()[0].contains("refresh_token"));
    assert!(!refresh_due(Some(NOW + 3600), NOW));
    assert!(refresh_due(Some(NOW + 600), NOW), "under 15 minutes left");
    assert!(
        !refresh_due(None, NOW),
        "a token that never expires is never refreshed"
    );
    let gh = Stand::new(&[r#"{"error":"bad_refresh_token"}"#], "snds");
    assert!(
        refresh(&gh, &Endpoints::default(), "c", &old, NOW)
            .unwrap_err()
            .contains("sign in again")
    );
}

#[test]
fn a_sign_in_to_another_account_is_refused() {
    // S11: the browser was signed in to the employer account.
    let gh = Stand::new(&[], "sean-acme");
    let e = verify(
        &gh,
        &Endpoints::default(),
        &identity("snds"),
        &limits(),
        &tokens("ghu_x", Some(NOW + 28_800)),
        NOW,
    )
    .unwrap_err();
    assert_eq!(
        e,
        "this token belongs to sean-acme, but gh-personal is snds; sign in as snds"
    );
    // The right account (any case) passes.
    let gh = Stand::new(&[], "SNDS");
    let v = verify(
        &gh,
        &Endpoints::default(),
        &identity("snds"),
        &limits(),
        &tokens("ghu_x", Some(NOW + 28_800)),
        NOW,
    )
    .unwrap();
    assert_eq!(v.login, "SNDS");
}

#[test]
fn tokens_broader_or_longer_lived_than_the_limits_are_refused() {
    let ep = Endpoints::default();
    let id = identity("snds");
    let broad =
        Stand::new(&[], "snds").with_headers(&[("x-oauth-scopes", "repo, delete_repo, gist")]);
    assert_eq!(
        verify(
            &broad,
            &ep,
            &id,
            &limits(),
            &tokens("ghp_x", Some(NOW + 86_400)),
            NOW
        )
        .unwrap_err(),
        "this token can delete_repo, which gh-personal's limits refuse; make one without it"
    );
    let forever = Stand::new(&[], "snds").with_headers(&[("x-oauth-scopes", "repo")]);
    assert!(
        verify(&forever, &ep, &id, &limits(), &tokens("ghp_x", None), NOW)
            .unwrap_err()
            .contains("never expires")
    );
    let long = Stand::new(&[], "snds").with_headers(&[(
        "github-authentication-token-expiration",
        "2027-11-04 12:00:00 UTC",
    )]);
    assert_eq!(
        verify(
            &long,
            &ep,
            &id,
            &limits(),
            &tokens("github_pat_x", None),
            NOW
        )
        .unwrap_err(),
        "this token lives 365 days, longer than gh-personal's limit of 90"
    );
    // Within the limits, with the expiry read from GitHub's header.
    let ok = Stand::new(&[], "snds").with_headers(&[(
        "github-authentication-token-expiration",
        "2026-12-01 12:00:00 UTC",
    )]);
    assert!(
        verify(&ok, &ep, &id, &limits(), &tokens("github_pat_x", None), NOW)
            .unwrap()
            .expires_at
            .is_some()
    );
}

#[test]
fn a_rejected_token_and_an_identity_with_no_account() {
    let mut gh = Stand::new(&[], "snds");
    gh.user.0 = 401;
    assert!(
        verify(
            &gh,
            &Endpoints::default(),
            &identity("snds"),
            &limits(),
            &tokens("x", None),
            NOW
        )
        .unwrap_err()
        .contains("doesn't accept")
    );
    let mut no_account = identity("snds");
    no_account.account = None;
    assert!(
        verify(
            &Stand::new(&[], "snds"),
            &Endpoints::default(),
            &no_account,
            &limits(),
            &tokens("x", None),
            NOW
        )
        .unwrap_err()
        .contains("names no account")
    );
}

#[test]
fn a_token_never_prints() {
    let t = tokens("ghu_SHOULD_NOT_APPEAR", Some(NOW));
    let shown = format!("{t:?} {:?}", t.access);
    assert!(!shown.contains("SHOULD_NOT_APPEAR"), "{shown}");
    // And no refusal carries it.
    let gh = Stand::new(&[], "someone-else");
    let e = verify(
        &gh,
        &Endpoints::default(),
        &identity("snds"),
        &limits(),
        &t,
        NOW,
    )
    .unwrap_err();
    assert!(!e.contains("SHOULD_NOT_APPEAR"));
}

#[test]
fn the_real_client_sends_the_form_and_the_bearer_header() {
    // A one-shot stand-in server on a local port, speaking just enough HTTP/1.1.
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let mut seen = vec![];
        for body in [GRANT.to_owned(), "{\"login\":\"snds\"}".to_owned()] {
            let (mut s, _) = listener.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut head = String::new();
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
                head.push_str(&line);
            }
            let mut b = vec![0; len];
            r.read_exact(&mut b).unwrap();
            seen.push(format!("{head}{}", String::from_utf8(b).unwrap()));
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-OAuth-Scopes: repo\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
        seen
    });
    let ep = Endpoints {
        web: format!("http://127.0.0.1:{port}"),
        api: format!("http://127.0.0.1:{port}"),
    };
    let t = refresh(
        &Https,
        &ep,
        "Iv1.standin",
        &Secret::new(b"ghr_old".to_vec()),
        NOW,
    )
    .unwrap();
    let v = verify(&Https, &ep, &identity("snds"), &limits(), &t, NOW).unwrap();
    assert_eq!(v.scopes, ["repo"]);
    let seen = server.join().unwrap();
    assert!(
        seen[0].starts_with("POST /login/oauth/access_token"),
        "{}",
        seen[0]
    );
    assert!(seen[0].contains("grant_type=refresh_token"));
    assert!(seen[1].starts_with("GET /user"));
    assert!(
        seen[1]
            .to_ascii_lowercase()
            .contains("authorization: bearer ghu_standin")
    );
}
