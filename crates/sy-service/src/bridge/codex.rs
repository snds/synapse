//! Codex CLI run headless (`codex exec`).
//!
//! The flags, checked against Codex CLI 0.154 (T16: a change fails this adapter's fixture test):
//!
//! - `exec --json`: one JSON event per line; `-` reads the prompt from stdin.
//! - `--ignore-user-config`: no MCP server or setting from the account's `config.toml`, only the
//!   ones given here. Sign-in still comes from the account's `CODEX_HOME`.
//! - `-c mcp_servers.sy.command=… -c mcp_servers.sy.args=[…]`: Synapse's tools (values are TOML).
//! - `--sandbox read-only`: a shell command the model runs can't write anything.
//! - `--ephemeral --skip-git-repo-check -C <run folder>`: no session left behind, run from the
//!   run's own empty folder.

use serde_json::Value;

use super::{Event, Reader, SERVER};

/// A TOML basic string. JSON's string escapes are all valid TOML.
fn toml_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_owned())
}

/// The arguments after the program: Synapse's server is `command` with `server_args`.
pub fn args(command: &str, server_args: &[String], cwd: &str, model: Option<&str>) -> Vec<String> {
    let list = server_args
        .iter()
        .map(|a| toml_str(a))
        .collect::<Vec<_>>()
        .join(", ");
    let mut a: Vec<String> = vec![
        "exec".into(),
        "--json".into(),
        "--ignore-user-config".into(),
        "--ephemeral".into(),
        "--skip-git-repo-check".into(),
        "--sandbox".into(),
        "read-only".into(),
        "-C".into(),
        cwd.into(),
        "-c".into(),
        format!("mcp_servers.{SERVER}.command={}", toml_str(command)),
        "-c".into(),
        format!("mcp_servers.{SERVER}.args=[{list}]"),
    ];
    if let Some(m) = model {
        a.push("--model".into());
        a.push(m.into());
    }
    a.push("-".into());
    a
}

/// Reads `codex exec --json`'s events.
#[derive(Debug, Default)]
pub struct Events {
    last_message: Option<String>,
    done: bool,
}

impl Reader for Events {
    fn line(&mut self, line: &str) -> Vec<Event> {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return vec![];
        };
        let item = &v["item"];
        match v["type"].as_str() {
            Some("thread.started") => vec![Event::Started {
                session: v["thread_id"].as_str().map(str::to_owned),
                tools: vec![],
            }],
            Some("item.started") if item["type"] == "mcp_tool_call" => vec![Event::Tool {
                name: item["tool"].as_str().unwrap_or("tool").to_owned(),
            }],
            Some("item.started") if item["type"] == "command_execution" => vec![Event::Tool {
                name: "shell".to_owned(),
            }],
            Some("item.completed") if item["type"] == "agent_message" => {
                let text = item["text"].as_str().unwrap_or_default().to_owned();
                self.last_message = Some(text.clone());
                vec![Event::Text { text }]
            }
            Some("turn.completed") => {
                self.done = true;
                let usage = &v["usage"];
                let tokens = ["input_tokens", "output_tokens"]
                    .iter()
                    .filter_map(|k| usage[k].as_u64())
                    .reduce(|a, b| a + b);
                vec![Event::Done {
                    answer: self.last_message.clone().unwrap_or_default(),
                    cost_usd: None,
                    tokens,
                }]
            }
            Some("turn.failed") => {
                self.done = true;
                vec![Event::Failed {
                    why: v["error"]["message"]
                        .as_str()
                        .unwrap_or("the turn failed")
                        .to_owned(),
                }]
            }
            // Codex also reports passing trouble (a retry) this way; a turn that fails says so.
            Some("error") => vec![Event::Note {
                text: v["message"]
                    .as_str()
                    .unwrap_or("Codex reported an error")
                    .to_owned(),
            }],
            _ => vec![],
        }
    }

    fn finished(&self) -> bool {
        self.done
    }
}
