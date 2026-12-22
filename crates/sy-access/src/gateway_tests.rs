//! Item 12's tests: a stand-in MCP server on a local port, then the gateway relaying to it, the
//! tool policy, and `gateway.open` through the access process with the token held in memory.
use crate::daemon::{Ctx, Role, handle_line, policy_path};
use crate::gateway::*;
use crate::policy::{McpWrites, Thresholds};
use crate::signin::Secret;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");

/// A stand-in MCP server: it answers initialize with a session id, tools/list as an event
/// stream (one read-only tool, one that writes, one to deny), tools/call with JSON, and a
/// notification with 202. It records each request's Authorization header and session id.
/// Each request's (Authorization header, Mcp-Session-Id) as the stand-in saw them.
pub(crate) type Seen = Arc<Mutex<Vec<(String, String)>>>;

pub(crate) fn stand_in() -> (String, Seen) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://127.0.0.1:{}/mcp",
        listener.local_addr().unwrap().port()
    );
    let seen: Seen = Arc::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut len, mut auth, mut sid) = (0usize, String::new(), String::new());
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
                if let Some(v) = l.strip_prefix("mcp-session-id:") {
                    sid = v.trim().to_owned();
                }
            }
            let mut b = vec![0; len];
            r.read_exact(&mut b).unwrap();
            let msg: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
            log.lock().unwrap().push((auth, sid));
            let id = msg["id"].clone();
            let mut s = s;
            let (ct, extra, body, code) = match msg["method"].as_str().unwrap_or("") {
                "initialize" => ("application/json", "Mcp-Session-Id: sess-1\r\n", json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":"2025-06-18","capabilities":{},"serverInfo":{"name":"stand-in","version":"1"}}}).to_string(), "200 OK"),
                "tools/list" => {
                    let r = json!({"jsonrpc":"2.0","id":id,"result":{"tools":[
                        {"name":"list_issues","annotations":{"readOnlyHint":true}},
                        {"name":"create_issue"},
                        {"name":"delete_issue"}]}});
                    ("text/event-stream", "", format!("event: message\ndata: {r}\n\n"), "200 OK")
                }
                "tools/call" => ("application/json", "", json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":"done"}]}}).to_string(), "200 OK"),
                _ => ("application/json", "", String::new(), "202 Accepted"),
            };
            let _ = write!(
                s,
                "HTTP/1.1 {code}\r\nContent-Type: {ct}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (url, seen)
}

fn session(url: &str, writes: Option<McpWrites>, deny: &[&str]) -> Session {
    let limits = Thresholds {
        mcp_writes: writes,
        mcp_deny: Some(deny.iter().map(|s| (*s).to_owned()).collect()),
        ..Thresholds::default()
    };
    Session::new(
        "linear",
        "linear-personal",
        url.into(),
        Secret::new(b"lin_STANDIN".to_vec()),
        &limits,
    )
}

fn req(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}).to_string()
}

#[test]
fn messages_pass_through_with_the_token_and_the_servers_session() {
    let (url, seen) = stand_in();
    let mut s = session(&url, None, &[]);
    let (out, _) = relay(&mut s, &req(1, "initialize", json!({})));
    assert!(out[0].contains("stand-in"), "{out:?}");
    let (out, _) = relay(
        &mut s,
        &json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(),
    );
    assert!(out.is_empty(), "a notification gets nothing back");
    let (out, _) = relay(&mut s, &req(2, "tools/list", json!({})));
    assert_eq!(
        serde_json::from_str::<Value>(&out[0]).unwrap()["result"]["tools"]
            .as_array()
            .unwrap()
            .len(),
        3,
        "an event stream is read"
    );
    let seen = seen.lock().unwrap();
    assert!(
        seen.iter().all(|(a, _)| a == "Bearer lin_STANDIN"),
        "{seen:?}"
    );
    assert_eq!(seen[0].1, "", "no session before initialize");
    assert_eq!(seen[1].1, "sess-1", "the server's session is kept");
}

#[test]
fn denied_tools_are_hidden_and_refused() {
    let (url, _) = stand_in();
    let mut s = session(&url, None, &["delete_*"]);
    let (out, _) = relay(&mut s, &req(1, "tools/list", json!({})));
    let names: Vec<String> = serde_json::from_str::<Value>(&out[0]).unwrap()["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["list_issues", "create_issue"]);
    let (out, d) = relay(
        &mut s,
        &req(
            2,
            "tools/call",
            json!({"name": "delete_issue", "arguments": {}}),
        ),
    );
    assert!(
        out[0].contains("refused by the access policy") && out[0].contains("mcp_deny"),
        "{out:?}"
    );
    assert!(!d.unwrap().allowed);
}

#[test]
fn read_only_and_ask_first_refuse_writes_but_not_reads() {
    for writes in [McpWrites::Deny, McpWrites::Ask] {
        let (url, _) = stand_in();
        let mut s = session(&url, Some(writes), &[]);
        // Called before the app listed the tools: the gateway looks the tool up itself, so a
        // read isn't refused or asked about just because the app skipped the list.
        let (out, d) = relay(
            &mut s,
            &req(1, "tools/call", json!({"name": "list_issues"})),
        );
        assert!(
            out[0].contains("done"),
            "{writes:?}: looked up, then run: {out:?}"
        );
        assert!(d.unwrap().allowed);
        relay(&mut s, &req(2, "tools/list", json!({})));
        let (out, d) = relay(
            &mut s,
            &req(3, "tools/call", json!({"name": "list_issues"})),
        );
        assert!(out[0].contains("done"), "{writes:?}: a read passes");
        assert!(d.unwrap().allowed);
        let (out, d) = relay(
            &mut s,
            &req(4, "tools/call", json!({"name": "create_issue"})),
        );
        assert!(out[0].contains("refused"), "{writes:?}: {out:?}");
        assert!(!d.unwrap().allowed);
    }
    // Allow: writes pass.
    let (url, _) = stand_in();
    let mut s = session(&url, Some(McpWrites::Allow), &[]);
    let (out, _) = relay(
        &mut s,
        &req(1, "tools/call", json!({"name": "create_issue"})),
    );
    assert!(out[0].contains("done"));
}

#[test]
fn a_tool_the_server_never_lists_still_counts_as_a_write() {
    let (url, seen) = stand_in();
    let mut s = session(&url, Some(McpWrites::Deny), &[]);
    let (out, _) = relay(&mut s, &req(1, "tools/call", json!({"name": "unlisted"})));
    assert!(
        out[0].contains("refused") && out[0].contains("read-only"),
        "{out:?}"
    );
    // The list is fetched once per connection, not on every unknown call.
    relay(
        &mut s,
        &req(2, "tools/call", json!({"name": "also_unlisted"})),
    );
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "one lookup, and no call reached the server"
    );
}

#[test]
fn the_helpers() {
    assert!(glob("delete_*", "delete_issue"));
    assert!(glob("*_issue", "create_issue"));
    assert!(glob("a*c*e", "abcde"));
    assert!(!glob("delete_*", "create_issue"));
    assert!(glob("exact", "exact") && !glob("exact", "exactly"));
    assert_eq!(
        sse_messages("event: message\ndata: {\"a\":1}\n\ndata: {\"b\":\ndata: 2}\n"),
        ["{\"a\":1}", "{\"b\":\n2}"]
    );
}

#[test]
fn the_access_process_opens_a_gateway_with_a_token_it_holds_in_memory() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(policy_path(d.path()), POLICY).unwrap();
    let (url, seen) = stand_in();
    std::fs::write(
        d.path().join("services.toml"),
        format!("linear = \"{url}\"\n"),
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
    let open = json!({"service": "linear", "remotes": ["https://github.com/snds/app.git"], "surface": "claude-code"});
    // No token held yet: refused, with how to hand one over.
    let mut helper = crate::daemon::Session::new(Role::Helper);
    helper.greeted = true;
    let r = call(&mut helper, "gateway.open", open.clone());
    assert!(
        r["result"]["outcome"]["fix"]
            .as_str()
            .unwrap()
            .contains("sy-access token set linear-personal"),
        "{r}"
    );
    // Only the admin hands one over, and never sees it again.
    let mut admin = crate::daemon::Session::new(Role::Admin);
    admin.greeted = true;
    assert_eq!(
        call(
            &mut helper,
            "token.set",
            json!({"identity":"linear-personal","token":"x"})
        )["error"]["code"],
        -32003
    );
    let r = call(
        &mut admin,
        "token.set",
        json!({"identity": "linear-personal", "token": "lin_HELD"}),
    );
    assert_eq!(r["result"]["held"], "linear-personal");
    assert!(!r.to_string().contains("lin_HELD"));
    // Now the gateway opens, and the connection relays.
    let r = call(&mut helper, "gateway.open", open);
    assert_eq!(r["result"]["relay"], true, "{r}");
    let g = helper.gateway.as_deref_mut().unwrap();
    let (out, _) = relay(g, &req(1, "initialize", json!({})));
    assert!(out[0].contains("stand-in"));
    assert_eq!(seen.lock().unwrap()[0].0, "Bearer lin_HELD");
    // In an employer repo, Linear has no route: refused.
    let mut other = crate::daemon::Session::new(Role::Helper);
    other.greeted = true;
    let r = call(
        &mut other,
        "gateway.open",
        json!({"service":"linear","remotes":["https://github.com/acme-employer/app.git"]}),
    );
    assert_eq!(r["result"]["outcome"]["outcome"], "refuse");
    assert!(other.gateway.is_none());
    // The opens are in the audit log, the token isn't.
    let log = std::fs::read_to_string(crate::audit::log_path(d.path())).unwrap();
    assert!(log.contains("\"kind\":\"gateway\""));
    assert!(!log.contains("lin_HELD"));
}

#[test]
fn a_gateway_that_needs_a_sign_in_puts_reconnect_in_front_of_the_app() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(policy_path(d.path()), POLICY).unwrap();
    std::fs::write(
        d.path().join("services.toml"),
        "linear = \"https://mcp.linear.example/mcp\"\n",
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
    let session = |role| {
        let mut s = crate::daemon::Session::new(role);
        s.greeted = true;
        s
    };
    let (mut helper, mut app, mut admin) = (
        session(Role::Helper),
        session(Role::Ui),
        session(Role::Admin),
    );
    let open = json!({"service": "linear", "remotes": ["https://github.com/snds/app.git"]});
    let r = call(&mut helper, "gateway.open", open.clone());
    let fix = r["result"]["outcome"]["fix"].as_str().unwrap();
    assert!(fix.starts_with("press Reconnect in the app"), "{fix}");
    // The app's watch hears of it, once, however often the relay asks again.
    let list = call(&mut app, "approvals.list", json!({}));
    let v1 = list["result"]["version"].as_u64().unwrap();
    let needs = list["result"]["signins"].as_array().unwrap().clone();
    assert_eq!(needs.len(), 1, "{list}");
    assert_eq!(needs[0]["identity"], "linear-personal");
    assert_eq!(needs[0]["service"], "linear");
    call(&mut helper, "gateway.open", open);
    let list = call(&mut app, "approvals.list", json!({}));
    assert_eq!(
        list["result"]["version"].as_u64().unwrap(),
        v1,
        "no second alert"
    );
    // A sign-in takes it off the list.
    call(
        &mut admin,
        "token.set",
        json!({"identity": "linear-personal", "token": "lin_NEW"}),
    );
    let list = call(&mut app, "approvals.list", json!({}));
    assert_eq!(list["result"]["signins"], json!([]), "{list}");
    assert!(list["result"]["version"].as_u64().unwrap() > v1);
}
