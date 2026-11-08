//! The rest of item 12: the MCP sign-in against a stand-in OAuth and MCP server on a local port
//! (the test plays the browser), token renewal through the access process, and "ask first".
use crate::approvals::{Approvals, Outcome, Request};
use crate::daemon::{Ctx, Role, handle_line, policy_path};
use crate::gateway::{Ask, Session, relay};
use crate::mcp_oauth::*;
use crate::policy::{McpWrites, Thresholds};
use crate::signin::Secret;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

#[derive(Default)]
struct State {
    challenge: String,
    redirect: String,
    /// Access tokens the MCP server accepts.
    good: BTreeSet<String>,
    refreshes: u32,
    workspace: String,
}

type Shared = Arc<Mutex<State>>;

/// One stand-in for the whole flow: protected-resource and authorization-server metadata,
/// registration, the token endpoint, and an MCP server with `whoami` and two tools.
fn stand_in(workspace: &str) -> (String, Shared) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let st: Shared = Arc::new(Mutex::new(State {
        workspace: workspace.into(),
        ..State::default()
    }));
    let (b, shared) = (base.clone(), st.clone());
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap_or(0);
            let (mut len, mut auth) = (0usize, String::new());
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                let l = line.to_ascii_lowercase();
                if let Some(v) = l.strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
                if l.starts_with("authorization:") {
                    auth = line
                        .trim_end()
                        .split_once(": ")
                        .map_or("", |(_, v)| v)
                        .to_owned();
                }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let body = String::from_utf8_lossy(&body).into_owned();
            let path = first.split_whitespace().nth(1).unwrap_or("").to_owned();
            let mut st = shared.lock().unwrap();
            let (code, out) = match path.as_str() {
                "/.well-known/oauth-protected-resource/mcp" => (
                    "200 OK",
                    json!({"resource": format!("{b}/mcp"), "authorization_servers": [b]}),
                ),
                "/.well-known/oauth-authorization-server" => (
                    "200 OK",
                    json!({"issuer": b, "authorization_endpoint": format!("{b}/authorize"),
                        "token_endpoint": format!("{b}/token"), "registration_endpoint": format!("{b}/register"),
                        "code_challenge_methods_supported": ["S256"]}),
                ),
                "/register" => {
                    let v: Value = serde_json::from_str(&body).unwrap();
                    assert_eq!(v["token_endpoint_auth_method"], "none");
                    st.redirect = v["redirect_uris"][0].as_str().unwrap().to_owned();
                    ("201 Created", json!({"client_id": "client-1"}))
                }
                "/token" => {
                    let grant = query(&body, "grant_type").unwrap_or_default();
                    assert_eq!(query(&body, "client_id").as_deref(), Some("client-1"));
                    assert_eq!(query(&body, "resource"), Some(format!("{b}/mcp")));
                    if grant == "authorization_code" {
                        let verifier = query(&body, "code_verifier").unwrap_or_default();
                        if query(&body, "code").as_deref() != Some("code-1")
                            || challenge(&verifier) != st.challenge
                            || query(&body, "redirect_uri").as_deref() != Some(st.redirect.as_str())
                        {
                            ("400 Bad Request", json!({"error": "invalid_grant"}))
                        } else {
                            st.good.insert("acc-1".into());
                            (
                                "200 OK",
                                json!({"access_token": "acc-1", "token_type": "Bearer", "refresh_token": "ref-1", "expires_in": 3600}),
                            )
                        }
                    } else if query(&body, "refresh_token").as_deref() == Some("ref-1") {
                        st.refreshes += 1;
                        st.good.insert("acc-2".into());
                        // No new refresh token: the old one stays.
                        (
                            "200 OK",
                            json!({"access_token": "acc-2", "token_type": "Bearer", "expires_in": 3600}),
                        )
                    } else {
                        ("400 Bad Request", json!({"error": "invalid_grant"}))
                    }
                }
                "/mcp" => {
                    let tok = auth.strip_prefix("Bearer ").unwrap_or("");
                    if !st.good.contains(tok) {
                        ("401 Unauthorized", json!({"error": "invalid_token"}))
                    } else {
                        let m: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                        let id = m["id"].clone();
                        let text = format!(
                            "{{\"workspace\":{{\"url\":\"https://linear.app/{}\"}}}}",
                            st.workspace
                        );
                        match (m["method"].as_str(), m["params"]["name"].as_str()) {
                            (Some("initialize"), _) => (
                                "200 OK",
                                json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":"2025-06-18","capabilities":{},"serverInfo":{"name":"stand-in","version":"1"}}}),
                            ),
                            (Some("tools/call"), Some("whoami")) => (
                                "200 OK",
                                json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":text}]}}),
                            ),
                            (Some("tools/call"), _) => (
                                "200 OK",
                                json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":"done"}]}}),
                            ),
                            _ => ("202 Accepted", Value::Null),
                        }
                    }
                }
                _ => ("404 Not Found", json!({})),
            };
            drop(st);
            let text = if out.is_null() {
                String::new()
            } else {
                out.to_string()
            };
            let mut s = s;
            let _ = write!(
                s,
                "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    (base, st)
}

/// The browser: follows the sign-in page's redirect back to the loopback listener.
fn browse(url: &str, st: &Shared, code: &str, state_override: Option<&str>) {
    let q = url.split_once('?').unwrap().1;
    st.lock().unwrap().challenge = query(q, "code_challenge").unwrap();
    assert_eq!(query(q, "code_challenge_method").as_deref(), Some("S256"));
    let redirect = query(q, "redirect_uri").unwrap();
    let state = state_override.map_or_else(|| query(q, "state").unwrap(), str::to_owned);
    let back = format!("{redirect}?{code}&state={}", enc(&state));
    let addr = back
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap()
        .to_owned();
    let path = &back[back.find("/callback").unwrap()..];
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut answer = String::new();
    let _ = s.read_to_string(&mut answer);
}

fn identity(workspace: Option<&str>) -> crate::policy::Identity {
    let p = crate::policy::Policy::parse(POLICY).unwrap();
    let mut i = p.identity("linear-personal").unwrap().clone();
    i.workspace = workspace.map(str::to_owned);
    i
}

#[test]
fn the_sign_in_runs_end_to_end_and_checks_the_workspace() {
    let (base, st) = stand_in("snds");
    let server = discover(&format!("{base}/mcp")).unwrap();
    assert_eq!(server.token, format!("{base}/token"));
    let pending = begin(&server).unwrap();
    let url = pending.url.clone();
    let s2 = st.clone();
    let browser = std::thread::spawn(move || {
        // A forged answer first: ignored, and the sign-in keeps waiting for the real one.
        browse(&url, &s2, "code=stolen", Some("forged"));
        browse(&url, &s2, "code=code-1", None);
    });
    let grant = finish(pending, Duration::from_secs(10), 1000).unwrap();
    browser.join().unwrap();
    assert_eq!(grant.access.expose(), "acc-1");
    assert_eq!(grant.refresh.as_ref().unwrap().expose(), "ref-1");
    assert_eq!(grant.expires_at, Some(4600));
    assert!(
        !format!("{grant:?}").contains("acc-1"),
        "a grant never prints its tokens"
    );
    // S11: the token must be for the identity's own workspace.
    let url = format!("{base}/mcp");
    assert_eq!(
        check_owner(&url, &identity(Some("snds")), &grant.access).unwrap(),
        Some("workspace snds".into())
    );
    let wrong = check_owner(&url, &identity(Some("other")), &grant.access).unwrap_err();
    assert!(wrong.contains("\"snds\", not \"other\""), "{wrong}");
    assert_eq!(
        check_owner(&url, &identity(None), &grant.access).unwrap(),
        None
    );
    // The refresh keeps the old refresh token when no new one comes back.
    let g = refresh(
        &server.token,
        "client-1",
        &url,
        grant.refresh.as_ref().unwrap(),
        2000,
    )
    .unwrap();
    assert_eq!(g.access.expose(), "acc-2");
    assert_eq!(g.refresh.unwrap().expose(), "ref-1");
}

#[test]
fn a_refused_sign_in_and_a_silent_browser_both_end_in_an_error() {
    let (base, st) = stand_in("snds");
    let server = discover(&format!("{base}/mcp")).unwrap();
    let pending = begin(&server).unwrap();
    let url = pending.url.clone();
    let s2 = st.clone();
    let b = std::thread::spawn(move || browse(&url, &s2, "error=access_denied", None));
    let e = finish(pending, Duration::from_secs(10), 0).unwrap_err();
    b.join().unwrap();
    assert!(e.contains("access_denied"), "{e}");
    let pending = begin(&server).unwrap();
    let e = finish(pending, Duration::from_millis(300), 0).unwrap_err();
    assert!(e.contains("didn't come back"), "{e}");
}

#[test]
fn the_helpers() {
    // RFC 7636's own example.
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    assert_eq!(b64url(b"ab"), "YWI");
    assert_eq!(enc("a b/c"), "a%20b%2Fc");
    assert_eq!(
        query("x=1&state=a%2Fb+c", "state").as_deref(),
        Some("a/b c")
    );
    assert!(safe_url("https://mcp.linear.app/mcp"));
    assert!(safe_url("http://127.0.0.1:9/x") && safe_url("http://localhost/x"));
    assert!(!safe_url("http://mcp.linear.app/mcp") && !safe_url("http://127.0.0.1.evil.com/"));
    assert!(
        discover("http://example.com/mcp")
            .unwrap_err()
            .contains("https")
    );
}

#[test]
fn the_access_process_renews_a_refused_token_and_keeps_the_new_one() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(policy_path(d.path()), POLICY).unwrap();
    let (base, st) = stand_in("snds");
    std::fs::write(
        d.path().join("services.toml"),
        format!("linear = \"{base}/mcp\"\n"),
    )
    .unwrap();
    let ctx = Ctx {
        data: d.path().to_path_buf(),
        device: Some("personal-mbp".into()),
        hostname: String::new(),
        gh: "gh".into(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    let call = |s: &mut crate::daemon::Session, m: &str, p: Value| -> Value {
        serde_json::from_str(
            &handle_line(
                &ctx,
                s,
                &json!({"jsonrpc":"2.0","id":9,"method":m,"params":p}).to_string(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    let mut admin = crate::daemon::Session::new(Role::Admin);
    admin.greeted = true;
    // A refresh token without where to use it is refused.
    let r = call(
        &mut admin,
        "token.set",
        json!({"identity":"linear-personal","token":"acc-1","refresh":"ref-1"}),
    );
    assert_eq!(r["error"]["code"], -32602, "{r}");
    let r = call(
        &mut admin,
        "token.set",
        json!({"identity":"linear-personal","token":"acc-1","refresh":"ref-1",
        "token_endpoint": format!("{base}/token"), "client_id":"client-1", "resource": format!("{base}/mcp"), "expires_at": i64::MAX}),
    );
    assert_eq!(r["result"]["renews"], true, "{r}");
    assert!(!r.to_string().contains("ref-1"));
    // The server no longer takes acc-1 (it expired early, or was revoked).
    let mut helper = crate::daemon::Session::new(Role::Helper);
    helper.greeted = true;
    let r = call(
        &mut helper,
        "gateway.open",
        json!({"service":"linear","remotes":["https://github.com/snds/app.git"]}),
    );
    assert_eq!(r["result"]["relay"], true, "{r}");
    let g = helper.gateway.as_deref_mut().unwrap();
    let (out, _) = relay(
        g,
        &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}).to_string(),
    );
    assert!(
        out[0].contains("stand-in"),
        "renewed and sent again: {out:?}"
    );
    assert_eq!(st.lock().unwrap().refreshes, 1);
    // The renewed token is the one now held, for the next connection.
    let held = ctx.tokens.lock().unwrap();
    assert_eq!(held["linear-personal"].token.expose(), "acc-2");
}

fn asking(url: &str, approvals: &Arc<Approvals>, wait: Duration) -> Session {
    let limits = Thresholds {
        mcp_writes: Some(McpWrites::Ask),
        ..Thresholds::default()
    };
    let mut s = Session::new(
        "linear",
        "linear-personal",
        url.into(),
        Secret::new(b"acc-1".to_vec()),
        &limits,
    );
    s.ask = Some(Ask {
        approvals: approvals.clone(),
        prompt: crate::daemon::no_prompt,
        wait,
    });
    s
}

fn call_tool(s: &mut Session, name: &str) -> (Vec<String>, Option<crate::gateway::ToolDecision>) {
    relay(s, &json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":name,"arguments":{"title":"Ship it"}}}).to_string())
}

/// Answers the first call that shows up on the list.
fn answer_when_asked(a: &Arc<Approvals>, allow: bool) -> std::thread::JoinHandle<Request> {
    let a = a.clone();
    std::thread::spawn(move || {
        loop {
            if let Some(w) = a.list().first().cloned() {
                assert!(a.answer(w.n, allow, "in a test"));
                assert!(!a.answer(w.n, allow, "in a test"), "an answer counts once");
                return w.request;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    })
}

#[test]
fn ask_first_waits_for_a_person_and_no_answer_is_a_no() {
    let (base, st) = stand_in("snds");
    st.lock().unwrap().good.insert("acc-1".into());
    let url = format!("{base}/mcp");
    let a = Arc::new(Approvals::default());
    // Allowed once: the call runs, and the log says who decided.
    let mut s = asking(&url, &a, Duration::from_secs(10));
    let h = answer_when_asked(&a, true);
    let (out, d) = call_tool(&mut s, "create_issue");
    let asked = h.join().unwrap();
    assert!(out[0].contains("done"), "{out:?}");
    let d = d.unwrap();
    assert!(d.allowed && d.why.contains("you allowed it"), "{}", d.why);
    assert_eq!(asked.tool, "create_issue");
    assert!(asked.arguments.contains("Ship it"));
    assert!(
        asked
            .question()
            .contains("as the agent wrote them (not checked)")
    );
    // Denied: refused, and the server never sees it.
    let h = answer_when_asked(&a, false);
    let (out, d) = call_tool(&mut s, "create_issue");
    h.join().unwrap();
    assert!(
        out[0].contains("refused by the access policy") && out[0].contains("denied"),
        "{out:?}"
    );
    assert!(!d.unwrap().allowed);
    // Nobody answers: refused when the wait runs out, and nothing is left waiting.
    let mut s = asking(&url, &a, Duration::from_millis(200));
    let (out, d) = call_tool(&mut s, "create_issue");
    assert!(out[0].contains("no one answered"), "{out:?}");
    assert!(!d.unwrap().allowed);
    assert!(a.list().is_empty());
    // With nothing able to ask, "ask first" refuses.
    let mut s = asking(&url, &a, Duration::from_secs(1));
    s.ask = None;
    let (out, _) = call_tool(&mut s, "create_issue");
    assert!(out[0].contains("nothing here can ask you"), "{out:?}");
}

#[test]
fn the_approvals_list_is_for_people_not_helpers() {
    let d = tempfile::tempdir().unwrap();
    let ctx = Ctx {
        data: d.path().to_path_buf(),
        device: None,
        hostname: String::new(),
        gh: "gh".into(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    let n = ctx.approvals.add(
        Request::new(
            "linear",
            "linear-personal",
            "create_issue",
            &json!({"title": "x".repeat(500)}),
        ),
        Duration::from_secs(5),
    );
    let call = |role: Role, m: &str, p: Value| -> Value {
        let mut s = crate::daemon::Session::new(role);
        s.greeted = true;
        serde_json::from_str(
            &handle_line(
                &ctx,
                &mut s,
                &json!({"jsonrpc":"2.0","id":1,"method":m,"params":p}).to_string(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    assert_eq!(
        call(Role::Helper, "approvals.list", json!({}))["error"]["code"],
        -32003
    );
    assert_eq!(
        call(
            Role::Helper,
            "approvals.answer",
            json!({"n": n, "allow": true})
        )["error"]["code"],
        -32003
    );
    let listed = call(Role::Ui, "approvals.list", json!({}));
    let w = &listed["result"]["waiting"][0];
    assert_eq!(w["tool"], "create_issue");
    assert!(
        w["arguments"].as_str().unwrap().chars().count() <= crate::approvals::PREVIEW + 1,
        "long arguments are cut"
    );
    assert_eq!(
        call(
            Role::Admin,
            "approvals.answer",
            json!({"n": n, "allow": false})
        )["result"]["answered"],
        true
    );
    assert_eq!(ctx.approvals.wait(n), Outcome::Denied);
}
