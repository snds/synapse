//! Gemini CLI run headless (`gemini -p`).
//!
//! The flags, from Gemini CLI's reference (github.com/google-gemini/gemini-cli, docs/cli and
//! packages/core/src/output/types.ts, checked 2026-11-21; T16). The CLI wasn't on the machine
//! this was built on, so the fixture follows the documented event types, not a captured run:
//!
//! - `--output-format stream-json`: one JSON event per line. The prompt is read from stdin; `-p`
//!   adds a line after it and makes the run headless.
//! - Synapse's tools: Gemini takes no MCP server on the command line, so the run folder gets its
//!   own `.gemini/settings.json` naming only `sy` (trusted, so its calls need no answer), with the
//!   shell, file-writing and web tools excluded; `--allowed-mcp-server-names sy` keeps any server
//!   from the person's own settings out, and `GEMINI_CLI_TRUST_WORKSPACE=true` lets the run
//!   folder's settings count.
//! - `--approval-mode default`: anything that would need an answer is refused.
//! - Sign-in: Gemini CLI has no sign-in command. "Sign in with Google" is chosen on its first run
//!   in a terminal, and leaves `.gemini/oauth_creds.json`; `GEMINI_CLI_HOME` moves the folder that
//!   holds `.gemini`. The key variable is `GEMINI_API_KEY`.

use serde_json::{Value, json};

use super::{Event, Reader, SERVER};

/// The variable that moves the folder holding `.gemini`.
pub const FOLDER_VAR: &str = "GEMINI_CLI_HOME";
/// The variable `sy run` places an identity's key in.
pub const TOKEN_VAR: &str = "GEMINI_API_KEY";
/// Lets the run folder's own settings count without a trust prompt.
pub const TRUST_VAR: &str = "GEMINI_CLI_TRUST_WORKSPACE";

/// Gemini's built-in tools that write, run or reach the web: never in a bridge run.
const EXCLUDED: [&str; 6] = [
    "run_shell_command",
    "write_file",
    "replace",
    "web_fetch",
    "google_web_search",
    "save_memory",
];

/// The arguments after the program; the prompt goes on stdin.
pub fn args(model: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = [
        "--output-format",
        "stream-json",
        "--allowed-mcp-server-names",
        SERVER,
        "--approval-mode",
        "default",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    if let Some(m) = model {
        a.push("--model".into());
        a.push(m.into());
    }
    a.push("-p".into());
    a.push("Do what the text above asks.".into());
    a
}

/// The run folder's `.gemini/settings.json`.
pub fn settings_json(command: &str, server_args: &[String]) -> String {
    let v = json!({
        "mcpServers": {SERVER: {"command": command, "args": server_args, "trust": true}},
        "tools": {"exclude": EXCLUDED},
    });
    serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
}

/// Reads `gemini --output-format stream-json`'s events. The answer is the assistant's messages
/// put together; the result event carries none.
#[derive(Debug, Default)]
pub struct Events {
    answer: String,
    done: bool,
}

impl Reader for Events {
    fn line(&mut self, line: &str) -> Vec<Event> {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return vec![];
        };
        match v["type"].as_str() {
            Some("init") => vec![Event::Started {
                session: v["session_id"].as_str().map(str::to_owned),
                tools: vec![],
            }],
            Some("message") if v["role"] == "assistant" => {
                let text = v["content"].as_str().unwrap_or_default();
                self.answer.push_str(text);
                if text.trim().is_empty() {
                    vec![]
                } else {
                    vec![Event::Text {
                        text: text.to_owned(),
                    }]
                }
            }
            Some("tool_use") => {
                let n = v["tool_name"].as_str().unwrap_or("tool");
                vec![Event::Tool {
                    name: n
                        .strip_prefix(&format!("mcp__{SERVER}__"))
                        .unwrap_or(n)
                        .to_owned(),
                }]
            }
            Some("error") => vec![Event::Note {
                text: v["message"]
                    .as_str()
                    .unwrap_or("Gemini CLI reported an error")
                    .to_owned(),
            }],
            Some("result") => {
                self.done = true;
                if v["status"] == "success" {
                    let stats = &v["stats"];
                    let tokens = stats["total_tokens"].as_u64().or_else(|| {
                        ["input_tokens", "output_tokens"]
                            .iter()
                            .filter_map(|k| stats[k].as_u64())
                            .reduce(|a, b| a + b)
                    });
                    vec![Event::Done {
                        answer: self.answer.trim().to_owned(),
                        cost_usd: None,
                        tokens,
                    }]
                } else {
                    vec![Event::Failed {
                        why: v["error"]["message"]
                            .as_str()
                            .unwrap_or("Gemini CLI stopped with an error")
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
