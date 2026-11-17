//! Claude Code run headless (`claude -p`), and the Agent SDK, which speaks the same messages.
//!
//! The flags, checked against Claude Code 2.1 (T16: a vendor's change fails this adapter's
//! fixture test, not the bridge):
//!
//! - `-p --output-format stream-json --verbose`: one JSON message per line; the prompt on stdin.
//! - `--mcp-config <file> --strict-mcp-config`: Synapse's tools, and no other MCP server.
//! - `--tools ""`: no built-in tool (no shell, no file edits). The workspace is reached only
//!   through Synapse's tools, where every write is a proposal.
//! - `--allowedTools mcp__sy --permission-mode dontAsk`: Synapse's tools run without a prompt;
//!   anything else is refused, never asked about (no one is there to answer).
//! - `--no-session-persistence`: the run leaves no session behind in the account's folder.

use serde_json::Value;

use super::{Event, Reader, SERVER};

/// The arguments after the program. Every list-taking flag is followed by another flag, so none
/// swallows the next.
pub fn args(mcp_config: &str, model: Option<&str>) -> Vec<String> {
    let allowed = format!("mcp__{SERVER}");
    let mut a: Vec<String> = [
        "-p",
        "--output-format",
        "stream-json",
        "--verbose",
        "--mcp-config",
        mcp_config,
        "--strict-mcp-config",
        "--tools",
        "",
        "--allowedTools",
        &allowed,
        "--permission-mode",
        "dontAsk",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    if let Some(m) = model {
        a.push("--model".to_owned());
        a.push(m.to_owned());
    }
    a.push("--no-session-persistence".to_owned());
    a
}

/// Reads Claude Code's (and the Agent SDK's) messages.
#[derive(Debug, Default)]
pub struct Messages {
    done: bool,
}

fn tool_name(raw: &str) -> String {
    raw.strip_prefix(&format!("mcp__{SERVER}__"))
        .unwrap_or(raw)
        .to_owned()
}

impl Reader for Messages {
    fn line(&mut self, line: &str) -> Vec<Event> {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return vec![];
        };
        match v["type"].as_str() {
            Some("system") if v["subtype"] == "init" => {
                let tools = v["tools"]
                    .as_array()
                    .map(|t| {
                        t.iter()
                            .filter_map(Value::as_str)
                            .filter(|n| n.starts_with(&format!("mcp__{SERVER}__")))
                            .map(tool_name)
                            .collect()
                    })
                    .unwrap_or_default();
                let connected = v["mcp_servers"].as_array().is_none_or(|s| {
                    s.iter()
                        .any(|s| s["name"] == SERVER && s["status"] == "connected")
                });
                let mut out = vec![Event::Started {
                    session: v["session_id"].as_str().map(str::to_owned),
                    tools,
                }];
                if !connected {
                    out.push(Event::Note {
                        text: "Synapse's tools didn't connect, so the agent can't reach the workspace."
                            .to_owned(),
                    });
                }
                out
            }
            Some("assistant") => v["message"]["content"]
                .as_array()
                .map(|c| {
                    c.iter()
                        .filter_map(|part| match part["type"].as_str() {
                            Some("text") => part["text"]
                                .as_str()
                                .filter(|t| !t.trim().is_empty())
                                .map(|t| Event::Text { text: t.to_owned() }),
                            Some("tool_use") => part["name"]
                                .as_str()
                                .map(|n| Event::Tool { name: tool_name(n) }),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            Some("result") => {
                self.done = true;
                let ok = v["subtype"] == "success" && v["is_error"] != true;
                if ok {
                    let usage = &v["usage"];
                    let tokens = ["input_tokens", "output_tokens"]
                        .iter()
                        .filter_map(|k| usage[k].as_u64())
                        .reduce(|a, b| a + b);
                    vec![Event::Done {
                        answer: v["result"].as_str().unwrap_or_default().to_owned(),
                        cost_usd: v["total_cost_usd"].as_f64(),
                        tokens,
                    }]
                } else {
                    let why = v["result"]
                        .as_str()
                        .filter(|r| !r.is_empty())
                        .or(v["subtype"].as_str())
                        .unwrap_or("the agent stopped with an error");
                    vec![Event::Failed {
                        why: why.to_owned(),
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
