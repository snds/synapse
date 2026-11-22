//! GitHub Copilot CLI run headless (`copilot -p`).
//!
//! The flags, from GitHub's CLI command reference (docs.github.com, Copilot CLI, checked
//! 2026-11-21; T16). GitHub doesn't document the JSON events: the fixture follows the shapes in
//! Copilot CLI's changelog (1.0.108 to 1.0.114) and published parsers of its output, not a
//! captured run, so a real run should be captured and the fixture pinned to it.
//!
//! - `-p <prompt> --output-format json --stream off`: the prompt is an argument (stdin is ignored
//!   when `-p` is given); one JSON event per line, and a final `result` record.
//! - `--additional-mcp-config <json>`: Synapse's tools for this run only; `--disable-builtin-mcps`
//!   drops GitHub's own server.
//! - `--allow-tool sy --no-ask-user`: Synapse's tools run without a prompt; every other tool is
//!   refused, never asked about.
//! - Sign-in: `copilot login --device-code` prints a one-time code for github.com/login/device.
//!   There is no status command: the sign-in has finished when that command exits 0. The token
//!   is kept in the system keychain; `COPILOT_HOME` moves the rest of its folder. The key variable
//!   is `COPILOT_GITHUB_TOKEN`.

use serde_json::{Value, json};

use super::{Event, Reader, SERVER};

/// The variable that moves Copilot CLI's folder.
pub const FOLDER_VAR: &str = "COPILOT_HOME";
/// The variable `sy run` places an identity's token in (it wins over `GH_TOKEN`).
pub const TOKEN_VAR: &str = "COPILOT_GITHUB_TOKEN";

/// The arguments after the program; `-p` and the prompt follow them.
pub fn args(command: &str, server_args: &[String], model: Option<&str>) -> Vec<String> {
    let config = json!({"mcpServers": {SERVER: {"type": "local", "command": command,
                                                 "args": server_args, "tools": ["*"]}}});
    let mut a: Vec<String> = vec![
        "--output-format".into(),
        "json".into(),
        "--stream".into(),
        "off".into(),
        "--no-ask-user".into(),
        "--disable-builtin-mcps".into(),
        "--additional-mcp-config".into(),
        config.to_string(),
        "--allow-tool".into(),
        SERVER.into(),
    ];
    if let Some(m) = model {
        a.push("--model".into());
        a.push(m.into());
    }
    a
}

/// Reads `copilot -p --output-format json`'s events.
#[derive(Debug, Default)]
pub struct Events {
    last_message: Option<String>,
    error: Option<String>,
    done: bool,
}

impl Reader for Events {
    fn line(&mut self, line: &str) -> Vec<Event> {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return vec![];
        };
        let data = &v["data"];
        match v["type"].as_str() {
            Some("session.start") => vec![Event::Started {
                session: data["sessionId"].as_str().map(str::to_owned),
                tools: vec![],
            }],
            Some("assistant.message") => {
                let text = data["content"].as_str().unwrap_or_default();
                if text.trim().is_empty() {
                    return vec![];
                }
                self.last_message = Some(text.to_owned());
                vec![Event::Text {
                    text: text.to_owned(),
                }]
            }
            Some("tool.execution_start") => {
                let n = data["toolName"].as_str().unwrap_or("tool");
                let n = n
                    .strip_prefix(&format!("{SERVER}-"))
                    .or_else(|| n.strip_prefix(&format!("mcp__{SERVER}__")))
                    .unwrap_or(n);
                vec![Event::Tool { name: n.to_owned() }]
            }
            Some("session.error") => {
                let m = data["message"]
                    .as_str()
                    .unwrap_or("Copilot CLI reported an error")
                    .to_owned();
                self.error = Some(m.clone());
                vec![Event::Note { text: m }]
            }
            Some("result") => {
                self.done = true;
                if v["exitCode"].as_i64() == Some(0) && self.last_message.is_some() {
                    vec![Event::Done {
                        answer: self.last_message.clone().unwrap_or_default(),
                        cost_usd: None,
                        tokens: None,
                    }]
                } else {
                    vec![Event::Failed {
                        why: self
                            .error
                            .clone()
                            .or_else(|| v["error"].as_str().map(str::to_owned))
                            .unwrap_or_else(|| "Copilot CLI gave no answer".to_owned()),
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
