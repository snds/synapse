//! SP4 (Stage 4): a stand-in for `sy mcp <service>`. An agent app starts it like any local MCP
//! server (JSON-RPC lines on stdin and stdout); it forwards each message to a remote MCP server
//! over streamable HTTP with the identity's bearer token, which the app never sees. The token
//! here comes from a file named by SP4_TOKEN_FILE, standing in for the access process.
//! Usage: sp4-mcp-relay <upstream url>. Throwaway code.
use std::io::{BufRead, Write};

fn main() {
    let url = std::env::args()
        .nth(1)
        .expect("usage: sp4-mcp-relay <upstream url>");
    let token = std::fs::read_to_string(std::env::var("SP4_TOKEN_FILE").expect("SP4_TOKEN_FILE"))
        .expect("token file")
        .trim()
        .to_owned();
    let agent = ureq::AgentBuilder::new().build();
    let mut session: Option<String> = None;
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let msg: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let id = msg.get("id").cloned();
        let mut req = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json, text/event-stream")
            .set("Authorization", &format!("Bearer {token}"));
        if let Some(s) = &session {
            req = req.set("Mcp-Session-Id", s);
        }
        let replies: Vec<serde_json::Value> = match req.send_string(&line) {
            Ok(resp) => {
                if let Some(s) = resp.header("Mcp-Session-Id") {
                    session = Some(s.to_owned());
                }
                let sse = resp.content_type() == "text/event-stream";
                let body = resp.into_string().unwrap_or_default();
                if sse {
                    body.lines()
                        .filter_map(|l| l.strip_prefix("data:"))
                        .filter_map(|d| serde_json::from_str(d.trim()).ok())
                        .collect()
                } else if body.trim().is_empty() {
                    vec![] // a notification's 202
                } else {
                    serde_json::from_str(&body).into_iter().collect()
                }
            }
            // The upstream refused the token: tell the app to sign in again, never why in detail.
            Err(ureq::Error::Status(code, resp)) => {
                let meta = resp.header("WWW-Authenticate").unwrap_or("").to_owned();
                id.iter()
                    .map(|id| serde_json::json!({"jsonrpc": "2.0", "id": id, "error": {
                        "code": -32001,
                        "message": format!("the upstream answered {code}; sign in again for this identity"),
                        "data": {"www_authenticate": meta.split(',').find(|p| p.contains("resource_metadata")).unwrap_or("").trim()}}}))
                    .collect()
            }
            Err(e) => id
                .iter()
                .map(|id| serde_json::json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32002, "message": format!("upstream unreachable: {e}")}}))
                .collect(),
        };
        let mut out = stdout.lock();
        for r in replies {
            let _ = writeln!(out, "{r}");
        }
        let _ = out.flush();
    }
}
