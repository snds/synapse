//! `sy mcp <service>`'s first step (item 12), and what the agent app is told when it fails.
//!
//! An agent app starts `sy mcp <service>` as a local MCP server and hides its stderr. So a
//! refusal that only went to stderr reached nobody: the app showed a closed connection and no
//! reason. Here the relay keeps the reason and its fix together ([`Refusal`]) and answers the
//! app's `initialize` request with them as a JSON-RPC error ([`answer`]), which the app shows as
//! why the server failed. Nothing about who is trusted changes: the access process still decides,
//! and a refused relay still opens nothing.

#[cfg(unix)]
use crate::client::Client;
use crate::client::fix_for;
use serde_json::{Value, json};
use std::io::Write;
#[cfg(unix)]
use std::path::Path;

/// JSON-RPC's code for a server's own error: the relay refused, whatever the request was.
pub const REFUSED: i64 = -32000;

/// Why the relay didn't open, and what a person does about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub reason: String,
    pub fix: String,
}

impl Refusal {
    /// A refusal the access process never got to explain itself (it isn't running, its socket is
    /// blocked, it turned this program away, it stopped answering): the fix comes from the reason.
    pub fn of(reason: String) -> Self {
        Self {
            fix: fix_for(&reason),
            reason,
        }
    }

    /// One line for a person: `sy mcp linear: refused. Fix: <fix>. Reason: <reason>.` The same
    /// line goes to stderr and into the answer to `initialize`. The fix comes first because an
    /// app may show only the start of an error (Claude Code gives its model about 200
    /// characters), and the command to paste is the part that must survive.
    pub fn line(&self, service: &str) -> String {
        let reason = self.reason.trim().trim_end_matches('.');
        let fix = self.fix.trim().trim_end_matches('.');
        if fix.is_empty() {
            format!("sy mcp {service}: refused. Reason: {reason}.")
        } else {
            format!("sy mcp {service}: refused. Fix: {fix}. Reason: {reason}.")
        }
    }
}

/// Asks the access process to open `service` for the repo with these remotes. `Ok` is a
/// connection that now only relays lines; `Err` is every way it can be refused, each with a fix.
#[cfg(unix)]
pub fn open(
    data: &Path,
    service: &str,
    remotes: &[String],
    surface: &str,
) -> Result<Client, Refusal> {
    let mut client = Client::connect(data, "sy mcp").map_err(Refusal::of)?;
    let opened = client
        .call(
            "gateway.open",
            json!({"service": service, "remotes": remotes, "surface": surface}),
        )
        .map_err(Refusal::of)?;
    if opened["relay"] == true {
        return Ok(client);
    }
    // The access process decided, and says why and what to do itself.
    let o = &opened["outcome"];
    Err(Refusal {
        reason: o["reason"].as_str().unwrap_or("refused").to_owned(),
        fix: o["fix"].as_str().unwrap_or_default().to_owned(),
    })
}

/// The answer to one of the app's requests once the relay is refused: a JSON-RPC error whose
/// message is the whole line ([`Refusal::line`]). It carries no `data`: Codex prints that after
/// the message, which would say everything twice.
pub fn reply(id: &Value, service: &str, r: &Refusal) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": REFUSED, "message": r.line(service)},
    })
}

/// Reads the app's lines until its `initialize` request and answers it with the refusal, so the
/// app has a reason to show. Any request that comes before it gets the same answer; a
/// notification, an answer or a line that isn't JSON gets none. Returns whether `initialize` was
/// answered: `false` means the app closed its side, or stopped sending, first.
pub fn answer(
    lines: impl Iterator<Item = String>,
    mut out: impl Write,
    service: &str,
    r: &Refusal,
) -> bool {
    for line in lines {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let (Some(method), Some(id)) = (msg["method"].as_str(), msg.get("id")) else {
            continue;
        };
        if id.is_null() {
            continue;
        }
        if writeln!(out, "{}", reply(id, service, r))
            .and_then(|()| out.flush())
            .is_err()
        {
            return false;
        }
        if method == "initialize" {
            return true;
        }
    }
    false
}
