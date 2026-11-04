//! The gateway (Stage 4, item 12): agents use a tracker's or GitHub's MCP server through the
//! access process, which picks the identity and holds the token. The agent app runs `sy mcp
//! <service>`, a relay that only forwards lines; the token never reaches it or the model (K6).
//!
//! - **Upstream:** MCP's streamable HTTP transport. Each message is POSTed with the identity's
//!   bearer token; the answer is JSON or an event stream, and every message in it is passed back.
//!   The server's session id (`Mcp-Session-Id`) is kept for the connection.
//! - **Tool policy, per identity** (the policy's thresholds): a tool matching `mcp_deny` is
//!   refused and left out of `tools/list`. With `mcp_writes = "deny"`, a tool the server doesn't
//!   mark read-only (`readOnlyHint`) is refused; `"ask"` is refused too, with a sentence, until the
//!   approval prompt exists, so a write never slips through unasked.
//! - **Audit:** every tool call the policy allows or refuses is recorded (item 9).
//!
//! Not yet: the MCP OAuth sign-in (discovery, dynamic registration, PKCE), the server's own
//! event stream (a GET), and local server processes. Tokens: `gh`'s for GitHub, otherwise one
//! handed to the running process (`sy-access token set`), held in memory only.

use crate::policy::McpWrites;
use crate::signin::Secret;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use zeroize::Zeroize;

/// Where each service's MCP server is, unless `services.toml` in the access folder says otherwise.
pub const BUILT_IN: [(&str, &str); 3] = [
    ("linear", "https://mcp.linear.app/mcp"),
    ("github", "https://api.githubcopilot.com/mcp/"),
    ("atlassian", "https://mcp.atlassian.com/v1/mcp"),
];

/// The service's endpoint: `services.toml` (`linear = "https://…"`), then the built-in table.
pub fn endpoint(access: &Path, service: &str) -> Option<String> {
    let own = std::fs::read_to_string(access.join("services.toml"))
        .ok()
        .and_then(|t| toml::from_str::<BTreeMap<String, String>>(&t).ok())
        .and_then(|m| m.get(service).cloned());
    own.or_else(|| {
        BUILT_IN
            .iter()
            .find(|(s, _)| *s == service)
            .map(|(_, u)| (*u).to_owned())
    })
}

/// `*` matches any run of characters; everything else is literal.
pub fn glob(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    let mut rest = name;
    for (i, p) in parts.iter().enumerate() {
        if i == 0 {
            let Some(r) = rest.strip_prefix(p) else {
                return false;
            };
            rest = r;
        } else if i == parts.len() - 1 {
            return rest.ends_with(p);
        } else {
            let Some(at) = rest.find(p) else { return false };
            rest = &rest[at + p.len()..];
        }
    }
    true
}

/// One agent app's connection through the gateway.
pub struct Session {
    pub service: String,
    pub identity: String,
    url: String,
    token: Secret,
    upstream_session: Option<String>,
    writes: Option<McpWrites>,
    deny: Vec<String>,
    /// From the server's `tools/list`: which tools it marks read-only.
    read_only: BTreeMap<String, bool>,
    /// Requests whose answer is a tool list, to filter and learn from.
    lists: BTreeSet<String>,
}

impl Session {
    pub fn new(
        service: &str,
        identity: &str,
        url: String,
        token: Secret,
        limits: &crate::policy::Thresholds,
    ) -> Self {
        Self {
            service: service.into(),
            identity: identity.into(),
            url,
            token,
            upstream_session: None,
            writes: limits.mcp_writes,
            deny: limits.mcp_deny.clone().unwrap_or_default(),
            read_only: BTreeMap::new(),
            lists: BTreeSet::new(),
        }
    }
}

/// What the policy says about one tool call: Ok(()) to pass it on, Err(why) to refuse it.
pub fn judge(s: &Session, tool: &str) -> Result<(), String> {
    if let Some(p) = s.deny.iter().find(|p| glob(p, tool)) {
        return Err(format!(
            "{tool} is denied for {} (mcp_deny: {p})",
            s.identity
        ));
    }
    let read_only = s.read_only.get(tool).copied().unwrap_or(false);
    match (s.writes, read_only) {
        (_, true) | (None | Some(McpWrites::Allow), _) => Ok(()),
        (Some(McpWrites::Deny), false) => Err(format!(
            "{tool} may change something, and {} runs read-only (mcp_writes: deny)",
            s.identity
        )),
        (Some(McpWrites::Ask), false) => Err(format!(
            "{tool} may change something, and {} asks first (mcp_writes: ask); the approval prompt isn't built yet, so it's refused rather than run unasked",
            s.identity
        )),
    }
}

fn id_key(v: &Value) -> String {
    v.to_string()
}

fn refusal(id: &Value, why: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32003, "message": format!("refused by the access policy: {why}")}}).to_string()
}

/// The messages in an event-stream body: each event's `data:` lines joined.
pub fn sse_messages(body: &str) -> Vec<String> {
    let mut out = vec![];
    let mut data: Vec<&str> = vec![];
    for line in body.lines().chain(std::iter::once("")) {
        if line.is_empty() {
            if !data.is_empty() {
                out.push(data.join("\n"));
                data.clear();
            }
        } else if let Some(d) = line.strip_prefix("data:") {
            data.push(d.strip_prefix(' ').unwrap_or(d));
        }
    }
    out
}

/// One POST upstream: (status, session id, content type, body). The token is sent and wiped.
fn post(s: &Session, body: &str) -> Result<(u16, Option<String>, String, String), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .user_agent("sy-access")
        .build()
        .into();
    let mut auth = format!("Bearer {}", s.token.expose());
    let mut req = agent
        .post(&s.url)
        .header("Authorization", &auth)
        .header("Accept", "application/json, text/event-stream")
        .header("Content-Type", "application/json");
    if let Some(id) = &s.upstream_session {
        req = req.header("Mcp-Session-Id", id);
    }
    let r = req.send(body);
    auth.zeroize();
    let mut r = r.map_err(|e| format!("couldn't reach {} ({e})", s.service))?;
    let status = r.status().as_u16();
    let sid = r
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let ct = r
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    Ok((status, sid, ct, text))
}

/// Learns which tools are read-only from a tool list, and leaves denied ones out.
fn filter_list(s: &mut Session, msg: &mut Value) {
    let Some(tools) = msg
        .pointer_mut("/result/tools")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for t in tools.iter() {
        if let Some(name) = t["name"].as_str() {
            let ro = t
                .pointer("/annotations/readOnlyHint")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            s.read_only.insert(name.to_owned(), ro);
        }
    }
    let deny = s.deny.clone();
    tools.retain(|t| {
        t["name"]
            .as_str()
            .is_none_or(|n| !deny.iter().any(|p| glob(p, n)))
    });
}

/// What happened to one tool call, for the audit log.
pub struct ToolDecision {
    pub tool: String,
    pub allowed: bool,
    pub why: String,
}

/// Relays one line from the agent app. Returns the lines to send back, and a tool call's decision.
pub fn relay(s: &mut Session, line: &str) -> (Vec<String>, Option<ToolDecision>) {
    let Ok(msg) = serde_json::from_str::<Value>(line) else {
        return (vec![json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "not JSON"}}).to_string()], None);
    };
    let id = msg.get("id").cloned();
    let method = msg["method"].as_str().unwrap_or("");
    let mut decision = None;
    if method == "tools/call" {
        let tool = msg
            .pointer("/params/name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        match judge(s, &tool) {
            Ok(()) => {
                decision = Some(ToolDecision {
                    tool,
                    allowed: true,
                    why: "the policy allows it".into(),
                })
            }
            Err(why) => {
                let out = id
                    .as_ref()
                    .map(|i| vec![refusal(i, &why)])
                    .unwrap_or_default();
                return (
                    out,
                    Some(ToolDecision {
                        tool,
                        allowed: false,
                        why,
                    }),
                );
            }
        }
    }
    if method == "tools/list"
        && let Some(i) = &id
    {
        s.lists.insert(id_key(i));
    }
    let fail = |why: String| {
        id.as_ref()
            .map(|i| {
                vec![
                    json!({"jsonrpc": "2.0", "id": i, "error": {"code": -32000, "message": why}})
                        .to_string(),
                ]
            })
            .unwrap_or_default()
    };
    let (status, sid, ct, body) = match post(s, line) {
        Ok(a) => a,
        Err(e) => return (fail(e), decision),
    };
    if let Some(sid) = sid {
        s.upstream_session = Some(sid);
    }
    if status == 401 || status == 403 {
        return (
            fail(format!(
                "{} refused {}'s token (HTTP {status}); sign in again",
                s.service, s.identity
            )),
            decision,
        );
    }
    if status == 202 || body.trim().is_empty() {
        return (vec![], decision);
    }
    if !(200..300).contains(&status) {
        return (
            fail(format!("{} answered HTTP {status}", s.service)),
            decision,
        );
    }
    let raw = if ct.starts_with("text/event-stream") {
        sse_messages(&body)
    } else {
        vec![body]
    };
    let mut out = vec![];
    for m in raw {
        let Ok(mut v) = serde_json::from_str::<Value>(&m) else {
            continue;
        };
        if let Some(i) = v.get("id").map(id_key)
            && s.lists.remove(&i)
        {
            filter_list(s, &mut v);
        }
        out.push(v.to_string());
    }
    (out, decision)
}
