//! The gateway (Stage 4, item 12): agents use a tracker's or GitHub's MCP server through the
//! access process, which picks the identity and holds the token. The agent app runs `sy mcp
//! <service>`, a relay that only forwards lines; the token never reaches it or the model (K6).
//!
//! - **Upstream:** MCP's streamable HTTP transport. Each message is POSTed with the identity's
//!   bearer token; the answer is JSON or an event stream, and every message in it is passed back.
//!   The server's session id (`Mcp-Session-Id`) is kept for the connection.
//! - **Tool policy, per identity** (the policy's thresholds): a tool matching `mcp_deny` is
//!   refused and left out of `tools/list`. With `mcp_writes = "deny"`, a tool the server doesn't
//!   mark read-only (`readOnlyHint`) is refused; with `"ask"` it waits for a person's answer
//!   (a tool not seen in a list yet is looked up first, so a read never asks)
//!   ([`crate::approvals`]), and no answer is a no.
//! - **Tokens:** a token the server refuses (401) is renewed once with its refresh token, when the
//!   MCP sign-in left one ([`crate::mcp_oauth`]), and the call is sent again.
//! - **Audit:** every tool call the policy allows or refuses is recorded (item 9).
//!
//! Not yet: the server's own event stream (a GET), and local server processes. Tokens: `gh`'s for
//! GitHub, otherwise one from the MCP sign-in or `sy-access token set`. Since item 6 those are kept
//! in the vault ([`crate::vault`]) when the access process has one (on the Mac, when it runs from
//! its signed bundle), so a sign-in survives a restart of the access process, an app update and a
//! reboot; a renewed token is kept in its place. Without a vault they are held in memory only, and
//! `sy-access status` says so.

use crate::approvals::{Approvals, Outcome, Request};
use crate::policy::McpWrites;
use crate::signin::Secret;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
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
    /// Whether the gateway has fetched the server's tool list itself (see [`learn_tools`]).
    looked_up: bool,
    /// Where "ask first" waits for an answer; None refuses instead of asking.
    pub ask: Option<Ask>,
    /// Gets a fresh token when the server refuses this one; None when there's no way to.
    pub renew: Option<Box<dyn FnMut() -> Option<Secret> + Send>>,
    /// Whether access is locked now (D289): an open connection holds its token, so each message asks.
    pub locked: Option<Box<dyn Fn() -> bool + Send>>,
}

/// Shows a prompt for a waiting call (the Mac's dialog in the access process; nothing in tests).
pub type Prompt = fn(Arc<Approvals>, u64, &Request);

/// How "ask first" asks.
pub struct Ask {
    pub approvals: Arc<Approvals>,
    pub prompt: Prompt,
    pub wait: Duration,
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
            looked_up: false,
            ask: None,
            renew: None,
            locked: None,
        }
    }
}

/// What the policy says about one tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    /// A person decides (mcp_writes: ask).
    Ask,
    Refuse(String),
}

/// What the policy says about one tool call. A tool the server hasn't listed as read-only
/// (or any tool, before the list is known) counts as one that may change something.
pub fn judge(s: &Session, tool: &str) -> Verdict {
    if let Some(p) = s.deny.iter().find(|p| glob(p, tool)) {
        return Verdict::Refuse(format!(
            "{tool} is denied for {} (mcp_deny: {p})",
            s.identity
        ));
    }
    let read_only = s.read_only.get(tool).copied().unwrap_or(false);
    match (s.writes, read_only) {
        (_, true) | (None | Some(McpWrites::Allow), _) => Verdict::Allow,
        (Some(McpWrites::Deny), false) => Verdict::Refuse(format!(
            "{tool} may change something, and {} runs read-only (mcp_writes: deny)",
            s.identity
        )),
        (Some(McpWrites::Ask), false) => Verdict::Ask,
    }
}

/// Asks a person about one call and waits. Ok(why it may run) or Err(why it's refused).
fn ask_person(s: &Session, tool: &str, args: &Value) -> Result<String, String> {
    let Some(a) = &s.ask else {
        return Err(format!(
            "{tool} may change something, and {} asks first (mcp_writes: ask), but nothing here can ask you",
            s.identity
        ));
    };
    let req = Request::new(&s.service, &s.identity, tool, args);
    let n = a.approvals.add(req.clone(), a.wait);
    (a.prompt)(a.approvals.clone(), n, &req);
    let (outcome, by) = a.approvals.wait_for(n);
    let by = if by.is_empty() {
        String::new()
    } else {
        format!(" {by}")
    };
    match outcome {
        Outcome::Allowed => Ok(format!("you allowed it when asked{by} (request {n})")),
        Outcome::Denied => Err(format!("you denied {tool} when asked{by} (request {n})")),
        Outcome::TimedOut => Err(format!(
            "{tool} asks first, and no one answered within {} s (request {n})",
            a.wait.as_secs()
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

/// Fetches the server's tool list on the gateway's own account, once per connection, when a call
/// names a tool it hasn't seen listed. Only then can it tell a read from a write: an agent that
/// calls before listing would otherwise get every read refused (`deny`) or asked about (`ask`).
/// A list that can't be fetched leaves the tool unknown, which still counts as a write.
fn learn_tools(s: &mut Session) {
    if s.looked_up {
        return;
    }
    s.looked_up = true;
    let mut cursor: Option<String> = None;
    // A server may page its list; ten pages is far more than any tracker has.
    for page in 0..10 {
        let params = cursor.as_ref().map_or(json!({}), |c| json!({"cursor": c}));
        let req = json!({"jsonrpc": "2.0", "id": format!("sy-tools-{page}"), "method": "tools/list", "params": params}).to_string();
        let Ok((200..=299, sid, ct, body)) = post(s, &req) else {
            return;
        };
        if let Some(sid) = sid {
            s.upstream_session = Some(sid);
        }
        let raw = if ct.starts_with("text/event-stream") {
            sse_messages(&body)
        } else {
            vec![body]
        };
        let Some(mut v) = raw
            .iter()
            .filter_map(|m| serde_json::from_str::<Value>(m).ok())
            .find(|v| v.get("result").is_some())
        else {
            return;
        };
        filter_list(s, &mut v);
        match v.pointer("/result/nextCursor").and_then(Value::as_str) {
            Some(c) if !c.is_empty() => cursor = Some(c.to_owned()),
            _ => return,
        }
    }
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
    if s.locked.as_ref().is_some_and(|l| l()) {
        let (why, fix) = crate::lock::refusal();
        let said = id.map(|id| {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32001, "message": format!("{why} ({fix})")}})
                .to_string()
        });
        return (said.into_iter().collect(), None);
    }
    if method == "tools/call" {
        let tool = msg
            .pointer("/params/name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let args = msg
            .pointer("/params/arguments")
            .cloned()
            .unwrap_or(Value::Null);
        // A tool not seen in a list yet: look it up before treating it as a write.
        if !s.read_only.contains_key(&tool)
            && matches!(s.writes, Some(McpWrites::Deny | McpWrites::Ask))
        {
            learn_tools(s);
        }
        let verdict = match judge(s, &tool) {
            Verdict::Allow => Ok("the policy allows it".to_owned()),
            Verdict::Ask => ask_person(s, &tool, &args),
            Verdict::Refuse(why) => Err(why),
        };
        match verdict {
            Ok(why) => {
                decision = Some(ToolDecision {
                    tool,
                    allowed: true,
                    why,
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
    let (mut status, mut sid, mut ct, mut body) = match post(s, line) {
        Ok(a) => a,
        Err(e) => return (fail(e), decision),
    };
    // A refused token is renewed once, if it can be, and the message sent again.
    if status == 401
        && let Some(fresh) = s.renew.as_mut().and_then(|r| r())
    {
        s.token = fresh;
        (status, sid, ct, body) = match post(s, line) {
            Ok(a) => a,
            Err(e) => return (fail(e), decision),
        };
    }
    if let Some(sid) = sid {
        s.upstream_session = Some(sid);
    }
    if status == 401 || status == 403 {
        return (
            fail(format!(
                "{} refused {}'s token (HTTP {status}); sign in again: sy-access signin {} --mcp",
                s.service, s.identity, s.identity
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
