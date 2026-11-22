//! Cursor's CLI run headless (`agent -p`, formerly `cursor-agent`).
//!
//! The flags, from Cursor's CLI reference (cursor.com/docs/cli/reference/parameters, checked
//! 2026-11-21; T16: a change fails this adapter's fixture test). The CLI wasn't on the machine this
//! was built on, so the fixture follows the documented output format, not a captured run:
//!
//! - `-p --output-format stream-json`: one JSON event per line. The prompt is the last argument
//!   (reading it from stdin isn't documented).
//! - `--workspace <run folder> --trust`: run in the run's own empty folder, trusted without a
//!   prompt (no one is there to answer).
//! - Synapse's tools: Cursor takes no MCP server on the command line, so the run folder gets its
//!   own `.cursor/mcp.json` naming only `sy`, and `--approve-mcps` approves it.
//! - No `--force`: in print mode, an action that isn't approved is refused, so a shell command or
//!   a file edit never runs. `--sandbox enabled` holds whatever does run.
//! - Sign-in: `agent login` (browser), `agent status`; the key variable is `CURSOR_API_KEY`.
//!   `CURSOR_CONFIG_DIR` moves the config file, but where the sign-in itself is kept isn't
//!   documented, so an account can't name a sign-in folder of its own.

use serde_json::Value;

use super::{Event, Reader, SERVER};

/// The variable `sy run` places an identity's key in.
pub const TOKEN_VAR: &str = "CURSOR_API_KEY";
/// The program's name since 2026; the older name is looked for first.
pub const PROGRAM_NOW: &str = "agent";

/// The arguments after the program; the prompt follows them.
pub fn args(cwd: &str, model: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = [
        "-p",
        "--output-format",
        "stream-json",
        "--workspace",
        cwd,
        "--trust",
        "--approve-mcps",
        "--sandbox",
        "enabled",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    if let Some(m) = model {
        a.push("--model".into());
        a.push(m.into());
    }
    a
}

/// The run folder's `.cursor/mcp.json`: Synapse's tools and nothing else.
pub fn mcp_json(command: &str, server_args: &[String]) -> String {
    let v = serde_json::json!({"mcpServers": {SERVER: {"command": command, "args": server_args}}});
    serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
}

/// A tool call's name: an MCP call names its tool, a built-in one is named by its kind
/// (`readToolCall` is `read`).
fn tool_name(call: &Value) -> String {
    let Some((key, body)) = call.as_object().and_then(|o| o.iter().next()) else {
        return "tool".to_owned();
    };
    for k in ["toolName", "name"] {
        if let Some(n) = body[k].as_str().or_else(|| body["args"][k].as_str()) {
            return n
                .strip_prefix(&format!("mcp__{SERVER}__"))
                .unwrap_or(n)
                .to_owned();
        }
    }
    key.strip_suffix("ToolCall").unwrap_or(key).to_owned()
}

/// Reads `agent -p --output-format stream-json`'s events.
#[derive(Debug, Default)]
pub struct Events {
    done: bool,
}

impl Reader for Events {
    fn line(&mut self, line: &str) -> Vec<Event> {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return vec![];
        };
        match v["type"].as_str() {
            Some("system") if v["subtype"] == "init" => vec![Event::Started {
                session: v["session_id"].as_str().map(str::to_owned),
                tools: vec![],
            }],
            Some("assistant") => v["message"]["content"]
                .as_array()
                .map(|c| {
                    c.iter()
                        .filter(|p| p["type"] == "text")
                        .filter_map(|p| p["text"].as_str())
                        .filter(|t| !t.trim().is_empty())
                        .map(|t| Event::Text { text: t.to_owned() })
                        .collect()
                })
                .unwrap_or_default(),
            Some("tool_call") if v["subtype"] == "started" => vec![Event::Tool {
                name: tool_name(&v["tool_call"]),
            }],
            Some("result") => {
                self.done = true;
                if v["subtype"] == "success" && v["is_error"] != true {
                    vec![Event::Done {
                        answer: v["result"].as_str().unwrap_or_default().to_owned(),
                        cost_usd: None,
                        tokens: None,
                    }]
                } else {
                    vec![Event::Failed {
                        why: v["result"]
                            .as_str()
                            .filter(|r| !r.is_empty())
                            .unwrap_or("Cursor stopped with an error")
                            .to_owned(),
                    }]
                }
            }
            _ => vec![],
        }
    }

    fn finished(&self) -> bool {
        self.done
    }
}
