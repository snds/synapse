//! The bridge's tests. No real vendor CLI or API is used: each agent app is a fake program that
//! records what it was given and prints its app's fixture output (T16), and Ollama is a fake
//! server on this machine.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::*;

/// The token the fake access door places (LS9). It exists only in the fake `sy`'s own file.
const CANARY: &str = "CANARY-LS9-4d1e7a";
/// Keys in the service's own environment that must never reach an agent.
const PARENT: [(&str, &str); 4] = [
    ("ANTHROPIC_API_KEY", "PARENT-CANARY-a1"),
    ("OPENAI_API_KEY", "PARENT-CANARY-b2"),
    ("CODEX_API_KEY", "PARENT-CANARY-c3"),
    ("GH_TOKEN", "PARENT-CANARY-d4"),
];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/bridge")
        .join(name)
}

/// A full path here: one with a drive on Windows.
fn full_path(p: &str) -> String {
    if cfg!(windows) {
        format!("C:{p}")
    } else {
        p.to_owned()
    }
}

fn fixture_text(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

struct World {
    _tmp: tempfile::TempDir,
    /// The bridge's own folder: everything it keeps.
    data: PathBuf,
    /// The workspace.
    ws: PathBuf,
    /// Where fake agents record what they got (the agent's side, not the bridge's).
    seen: PathBuf,
    /// Fake programs.
    bin: PathBuf,
    home: PathBuf,
    bridge: Bridge,
}

fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let [data, ws, seen, bin, home] = ["data", "ws", "seen", "bin", "home"].map(|d| root.join(d));
    for d in [&data, &ws, &seen, &bin, &home] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(ws.join("AGENTS.md"), "# Rules\n").unwrap();
    let mut env: Vec<(String, String)> = vec![
        ("PATH".into(), "/usr/bin:/bin".into()),
        ("HOME".into(), home.display().to_string()),
        ("LANG".into(), "en_US.UTF-8".into()),
    ];
    env.extend(
        PARENT
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
    );
    let mut bridge = Bridge::new(
        data.join("bridge"),
        PathBuf::from("/opt/sy/sy-service"),
        env,
    );
    // The packer's own tests (`pack::tests`) open the tools on a workspace; here it only names the
    // item, so no index is made in this machine's data folder.
    bridge.packer = Box::new(Pointer);
    World {
        _tmp: tmp,
        data,
        ws,
        seen,
        bin,
        home,
        bridge,
    }
}

#[cfg(unix)]
fn script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A fake agent app: records its environment, arguments and input, then prints `output`.
#[cfg(unix)]
fn fake_agent(w: &World, name: &str, output: &Path) -> PathBuf {
    let p = w.bin.join(name);
    let out = w.seen.join(name);
    std::fs::create_dir_all(&out).unwrap();
    script(
        &p,
        &format!(
            "env > '{o}/env'\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{o}/args'\ncat > '{o}/stdin'\ncat '{f}'\n",
            o = out.display(),
            f = output.display()
        ),
    );
    p
}

/// A fake `sy run`: places the canary for every `sy://` reference, then runs the command, as
/// the access process's door does with a real token.
#[cfg(unix)]
fn fake_sy(w: &mut World) {
    let p = w.bin.join("sy");
    script(
        &p,
        &format!(
            "[ \"$1\" = run ] && [ \"$2\" = -- ] || exit 9\nshift 2\nfor v in $(env | sed -n 's/^\\([A-Za-z_][A-Za-z0-9_]*\\)=sy:\\/\\/.*/\\1/p'); do export \"$v={CANARY}\"; done\nexec \"$@\"\n"
        ),
    );
    w.bridge.sy = Some(p);
}

fn wait(b: &Bridge, id: &str) -> RunView {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let v = b.run(id).unwrap();
        if v.ended.is_some() {
            return v;
        }
        assert!(Instant::now() < until, "the run didn't end: {v:?}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn account(id: &str, kind: Kind) -> Account {
    Account {
        id: id.to_owned(),
        kind,
        program: None,
        command: vec![],
        folder: None,
        identity: None,
        model: None,
        endpoint: None,
        signed_in_as: None,
    }
}

/// Every file under `dir`, as text.
fn every_file(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let bytes = std::fs::read(&p).unwrap_or_default();
                out.push((p, String::from_utf8_lossy(&bytes).into_owned()));
            }
        }
    }
    out
}

/// LS9's search: nothing the bridge keeps or shows holds the canary or a parent key.
fn assert_no_secret_in_bridge(w: &World, v: &RunView) {
    let shown = serde_json::to_string(v).unwrap();
    for secret in std::iter::once(CANARY).chain(PARENT.iter().map(|(_, v)| *v)) {
        assert!(!shown.contains(secret), "the run's view holds {secret}");
        for (p, text) in every_file(&w.data) {
            assert!(!text.contains(secret), "{} holds {secret}", p.display());
        }
    }
    let runs = w.bridge.runs();
    assert!(!serde_json::to_string(&runs).unwrap().contains(CANARY));
}

fn seen(w: &World, name: &str, what: &str) -> String {
    std::fs::read_to_string(w.seen.join(name).join(what)).unwrap_or_default()
}

fn env_has(env: &str, var: &str, value: &str) -> bool {
    env.lines().any(|l| l == format!("{var}={value}"))
}

// ---- Adapters: flags and output, pinned (T16) ----

#[test]
fn claude_code_flags_are_pinned() {
    assert_eq!(
        claude::args("/r/mcp.json", Some("sonnet")),
        [
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--mcp-config",
            "/r/mcp.json",
            "--strict-mcp-config",
            "--tools",
            "",
            "--allowedTools",
            "mcp__sy",
            "--permission-mode",
            "dontAsk",
            "--model",
            "sonnet",
            "--no-session-persistence",
        ]
    );
}

#[test]
fn codex_flags_are_pinned() {
    let args = codex::args(
        "/usr/bin/env",
        &[
            "-i".into(),
            "HOME=/h".into(),
            "/opt/sy-service".into(),
            "--mcp".into(),
            "/w s".into(),
        ],
        "/r/work",
        None,
    );
    assert_eq!(
        args,
        [
            "exec",
            "--json",
            "--ignore-user-config",
            "--ephemeral",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "-C",
            "/r/work",
            "-c",
            "mcp_servers.sy.command=\"/usr/bin/env\"",
            "-c",
            "mcp_servers.sy.args=[\"-i\", \"HOME=/h\", \"/opt/sy-service\", \"--mcp\", \"/w s\"]",
            "-",
        ]
    );
}

#[test]
fn cursor_flags_are_pinned() {
    assert_eq!(
        cursor::args("/r/work", Some("sonnet-4")),
        [
            "-p",
            "--output-format",
            "stream-json",
            "--workspace",
            "/r/work",
            "--trust",
            "--approve-mcps",
            "--sandbox",
            "enabled",
            "--model",
            "sonnet-4",
        ]
    );
    assert!(
        !cursor::args("/r/work", None)
            .iter()
            .any(|a| a == "--force" || a == "-f" || a == "--yolo"),
        "nothing is approved beyond Synapse's tools"
    );
    let mcp: Value =
        serde_json::from_str(&cursor::mcp_json("/usr/bin/env", &["-i".into()])).unwrap();
    assert_eq!(
        mcp,
        json!({"mcpServers": {"sy": {"command": "/usr/bin/env", "args": ["-i"]}}})
    );
}

#[test]
fn gemini_flags_are_pinned() {
    assert_eq!(
        gemini::args(None),
        [
            "--output-format",
            "stream-json",
            "--allowed-mcp-server-names",
            "sy",
            "--approval-mode",
            "default",
            "-p",
            "Do what the text above asks.",
        ]
    );
    let s: Value =
        serde_json::from_str(&gemini::settings_json("/usr/bin/env", &["-i".into()])).unwrap();
    assert_eq!(s["mcpServers"]["sy"]["trust"], true);
    assert_eq!(s["mcpServers"].as_object().unwrap().len(), 1);
}

#[test]
fn copilot_flags_are_pinned() {
    let a = copilot::args("/usr/bin/env", &["-i".into(), "/w s".into()], None);
    assert_eq!(
        a,
        [
            "--output-format",
            "json",
            "--stream",
            "off",
            "--no-ask-user",
            "--disable-builtin-mcps",
            "--additional-mcp-config",
            r#"{"mcpServers":{"sy":{"args":["-i","/w s"],"command":"/usr/bin/env","tools":["*"],"type":"local"}}}"#,
            "--allow-tool",
            "sy",
        ]
    );
    assert!(
        !a.iter()
            .any(|x| x.starts_with("--allow-all") || x == "--yolo")
    );
}

#[test]
fn cursor_output_reads_into_events() {
    let mut r = cursor::Events::default();
    let events = read_all(&mut r, "cursor-cli.jsonl");
    assert!(r.finished());
    assert_eq!(
        events,
        [
            Event::Started {
                session: Some("c6b62c6e-f1f6-4a1c-9d2e-7b3a4c5d6e7f".into()),
                tools: vec![],
            },
            Event::Text {
                text: "I'll read the item first.".into()
            },
            Event::Tool {
                name: "read".into()
            },
            Event::Tool {
                name: "read".into()
            },
            Event::Text {
                text: "The tidy skill keeps notes tidy.".into()
            },
            Event::Done {
                answer: "I'll read the item first.The tidy skill keeps notes tidy.".into(),
                cost_usd: None,
                tokens: None,
            },
        ]
    );
    let mut r = cursor::Events::default();
    assert_eq!(
        r.line(r#"{"type":"result","subtype":"error","is_error":true,"result":"Headless mode is turned off by your team"}"#),
        [Event::Failed { why: "Headless mode is turned off by your team".into() }]
    );
}

#[test]
fn gemini_output_reads_into_events() {
    let mut r = gemini::Events::default();
    let events = read_all(&mut r, "gemini-cli.jsonl");
    assert!(r.finished());
    assert_eq!(
        events,
        [
            Event::Started {
                session: Some("gem-5e6f7a8b".into()),
                tools: vec![]
            },
            Event::Tool {
                name: "read".into()
            },
            Event::Note {
                text: "Quota nearly used".into()
            },
            Event::Text {
                text: "The tidy skill ".into()
            },
            Event::Text {
                text: "keeps notes tidy.".into()
            },
            Event::Done {
                answer: "The tidy skill keeps notes tidy.".into(),
                cost_usd: None,
                tokens: Some(1530),
            },
        ]
    );
    let mut r = gemini::Events::default();
    assert_eq!(
        r.line(r#"{"type":"result","status":"error","error":{"type":"auth","message":"Please set an Auth method"}}"#),
        [Event::Failed { why: "Please set an Auth method".into() }]
    );
}

#[test]
fn copilot_output_reads_into_events() {
    let mut r = copilot::Events::default();
    let events = read_all(&mut r, "copilot-cli.jsonl");
    assert!(r.finished());
    assert_eq!(
        events,
        [
            Event::Started {
                session: Some("cop-1a2b3c4d".into()),
                tools: vec![]
            },
            Event::Text {
                text: "I'll read the item first.".into()
            },
            Event::Tool {
                name: "read".into()
            },
            Event::Text {
                text: "The tidy skill keeps notes tidy.".into()
            },
            Event::Done {
                answer: "The tidy skill keeps notes tidy.".into(),
                cost_usd: None,
                tokens: None,
            },
        ]
    );
    let mut r = copilot::Events::default();
    r.line(r#"{"type":"session.error","data":{"errorType":"auth","message":"No Copilot plan on this account"}}"#);
    assert_eq!(
        r.line(r#"{"type":"result","exitCode":1}"#),
        [Event::Failed {
            why: "No Copilot plan on this account".into()
        }]
    );
}

fn read_all(r: &mut dyn Reader, name: &str) -> Vec<Event> {
    fixture_text(name).lines().flat_map(|l| r.line(l)).collect()
}

#[test]
fn claude_code_output_reads_into_events() {
    let mut r = claude::Messages::default();
    let events = read_all(&mut r, "claude-code.jsonl");
    assert!(r.finished());
    assert_eq!(
        events,
        [
            Event::Started {
                session: Some("5b1f2c3d-0a9e-4c7b-8d6f-1e2a3b4c5d6e".into()),
                tools: ["search", "read", "directions", "rules", "propose_change"]
                    .map(String::from)
                    .to_vec(),
            },
            Event::Text {
                text: "I'll start with the item's directions.".into()
            },
            Event::Tool {
                name: "directions".into()
            },
            Event::Tool {
                name: "read".into()
            },
            Event::Text {
                text: "The tidy skill keeps notes tidy.".into()
            },
            Event::Done {
                answer: "The tidy skill keeps notes tidy.".into(),
                cost_usd: Some(0.0123),
                tokens: Some(1280),
            },
        ]
    );
}

#[test]
fn claude_code_says_when_the_tools_did_not_connect_and_when_it_failed() {
    let mut r = claude::Messages::default();
    let e = r.line(r#"{"type":"system","subtype":"init","session_id":"s","tools":[],"mcp_servers":[{"name":"sy","status":"failed"}]}"#);
    assert!(matches!(e.last(), Some(Event::Note { .. })), "{e:?}");
    let e = r.line(r#"{"type":"result","subtype":"error_max_turns","is_error":true}"#);
    assert_eq!(
        e,
        [Event::Failed {
            why: "error_max_turns".into()
        }]
    );
    assert!(r.finished());
    assert!(r.line("not json").is_empty());
}

#[test]
fn agent_sdk_output_reads_like_claude_codes() {
    let mut r = claude::Messages::default();
    let events = read_all(&mut r, "agent-sdk.jsonl");
    assert_eq!(
        events.first(),
        Some(&Event::Started {
            session: Some("sdk-7c8d9e0f".into()),
            tools: vec!["search".into(), "read".into()],
        })
    );
    assert!(events.contains(&Event::Tool {
        name: "search".into()
    }));
    assert!(
        matches!(events.last(), Some(Event::Done { answer, .. }) if answer == "One skill matches: tidy.")
    );
}

#[test]
fn codex_output_reads_into_events() {
    let mut r = codex::Events::default();
    let events = read_all(&mut r, "codex.jsonl");
    assert!(r.finished());
    assert_eq!(
        events,
        [
            Event::Started {
                session: Some("0199a2b3-c4d5-7e6f-8a9b-0c1d2e3f4a5b".into()),
                tools: vec![],
            },
            Event::Note {
                text: "Reconnecting... 1/5".into()
            },
            Event::Tool {
                name: "read".into()
            },
            Event::Text {
                text: "The tidy skill keeps notes tidy.".into()
            },
            Event::Done {
                answer: "The tidy skill keeps notes tidy.".into(),
                cost_usd: None,
                tokens: Some(2445),
            },
        ]
    );
    let mut r = codex::Events::default();
    let e = r.line(r#"{"type":"turn.failed","error":{"message":"usage limit reached"}}"#);
    assert_eq!(
        e,
        [Event::Failed {
            why: "usage limit reached".into()
        }]
    );
}

#[test]
fn ollama_gets_every_tool_as_a_function() {
    let t = ollama::tools();
    let names: Vec<&str> = t
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["function"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), crate::mcp::catalog::specs().len());
    assert!(names.contains(&"read") && names.contains(&"propose_change"));
    assert!(ollama::is_local("http://127.0.0.1:11434"));
    assert!(ollama::is_local("http://localhost:11434/"));
    for bad in [
        "https://127.0.0.1:11434",
        "http://ollama.example.com:11434",
        "http://127.0.0.1.example.com",
        "http://10.0.0.2:11434",
    ] {
        assert!(!ollama::is_local(bad), "{bad}");
    }
}

// ---- Accounts (LS9) ----

#[test]
fn an_account_never_holds_a_key() {
    let none = |_: &Account| None;
    let mut a = account("claude-code@personal", Kind::ClaudeCode);
    a.folder = Some("sk-ant-api03-abcdefghijklmnop".into());
    assert!(
        accounts::check(&a, &[], &none)
            .unwrap_err()
            .contains("looks like a key")
    );
    a.folder = Some("sy://anthropic/token".into());
    assert!(accounts::check(&a, &[], &none).is_err());
    a.folder = None;
    a.model = Some("Bearer abc".into());
    assert!(accounts::check(&a, &[], &none).is_err());
    a.model = None;
    a.identity = Some("anthropic-personal".into());
    assert!(accounts::check(&a, &[], &none).is_ok());
    // Ollama and MCP clients take no identity: the bridge would have to hold the token.
    let mut o = account("ollama@local", Kind::Ollama);
    o.model = Some("qwen3:8b".into());
    o.identity = Some("anthropic-personal".into());
    assert!(
        accounts::check(&o, &[], &none)
            .unwrap_err()
            .contains("takes no identity")
    );
    let mut m = account("mcp-client@any", Kind::McpClient);
    m.identity = Some("x".into());
    assert!(accounts::check(&m, &[], &none).is_err());
    // A key-shaped value in the JSON is refused even where a field is free text.
    let mut s = account("agent-sdk@me", Kind::AgentSdk);
    s.command = vec![
        "node".into(),
        "OPENAI_API_KEY=sk-proj-0123456789abcdef".into(),
    ];
    assert!(accounts::check(&s, &[], &none).is_err());
}

#[test]
fn accounts_are_named_and_checked() {
    let none = |_: &Account| None;
    let bad = |id: &str, k: Kind| accounts::check(&account(id, k), &[], &none).is_err();
    assert!(bad("claude-code", Kind::ClaudeCode));
    assert!(bad("codex@Work", Kind::Codex));
    assert!(bad("codex@work", Kind::ClaudeCode));
    assert!(
        bad("agent-sdk@me", Kind::AgentSdk),
        "the SDK needs its command"
    );
    assert!(bad("ollama@local", Kind::Ollama), "Ollama needs a model");
    let mut c = account("codex@work", Kind::Codex);
    c.program = Some("codex".into());
    assert!(
        accounts::check(&c, &[], &none).is_err(),
        "a program's full path"
    );
    let mut o = account("ollama@local", Kind::Ollama);
    o.model = Some("m".into());
    o.endpoint = Some("http://example.com:11434".into());
    assert!(
        accounts::check(&o, &[], &none).is_err(),
        "only this machine"
    );
}

#[test]
fn two_accounts_cannot_share_one_sign_in() {
    let w = world();
    let mut a = account("claude-code@personal", Kind::ClaudeCode);
    a.folder = Some("~/.claude-personal".into());
    w.bridge.connect(a.clone()).unwrap();
    let mut b = account("claude-code@work", Kind::ClaudeCode);
    b.folder = Some("~/.claude-personal".into());
    let e = w.bridge.connect(b.clone()).unwrap_err();
    assert!(e.contains("would run on one account"), "{e}");
    b.folder = Some("~/.claude-work".into());
    w.bridge.connect(b).unwrap();
    // A third on the app's usual sign-in is fine; a fourth isn't.
    w.bridge
        .connect(account("claude-code@usual", Kind::ClaudeCode))
        .unwrap();
    assert!(
        w.bridge
            .connect(account("claude-code@again", Kind::ClaudeCode))
            .is_err()
    );
    // Reconnecting an account replaces it.
    a.model = Some("opus".into());
    w.bridge.connect(a).unwrap();
    let all = w.bridge.accounts().unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].model.as_deref(), Some("opus"));
    assert!(w.bridge.disconnect("claude-code@work").unwrap());
    assert!(!w.bridge.disconnect("claude-code@work").unwrap());
    assert_eq!(w.bridge.accounts().unwrap().len(), 2);
}

#[test]
fn an_account_takes_its_installs_sign_in_folder() {
    let mut w = world();
    let access = w.data.join("access");
    std::fs::create_dir_all(&access).unwrap();
    std::fs::write(
        access.join("instances.toml"),
        "[[instance]]\nid = \"claude-code@work\"\npersona = \"work\"\nclass = \"employer\"\nfolder = \"~/.claude-work\"\nreplaces = \"~/.claude\"\n",
    )
    .unwrap();
    w.bridge.access = Some(access);
    assert_eq!(
        w.bridge
            .folder_of(&account("claude-code@work", Kind::ClaudeCode))
            .as_deref(),
        Some("~/.claude-work")
    );
    assert_eq!(
        w.bridge
            .folder_of(&account("claude-code@other", Kind::ClaudeCode)),
        None
    );
}

// ---- Launch ----

#[test]
fn the_tools_server_starts_with_a_clean_environment() {
    let w = world();
    let (cmd, args) = w.bridge.server(&w.ws);
    if cfg!(unix) {
        assert_eq!(cmd, "/usr/bin/env");
        assert_eq!(args[0], "-i");
        assert!(args.ends_with(&[
            "/opt/sy/sy-service".to_owned(),
            "--mcp".to_owned(),
            w.ws.display().to_string()
        ]));
        assert!(
            args.iter()
                .all(|a| !a.contains("API_KEY") && !a.contains("TOKEN"))
        );
    }
    let entry = w.bridge.entry(&w.ws);
    assert_eq!(
        entry["json"]["mcpServers"]["sy"],
        json!({"command": "/opt/sy/sy-service", "args": ["--mcp", w.ws.display().to_string()]})
    );
}

#[test]
fn an_identity_needs_sy_beside_the_service() {
    let w = world();
    let mut a = account("claude-code@personal", Kind::ClaudeCode);
    a.program = Some(full_path("/opt/claude"));
    a.identity = Some("anthropic-personal".into());
    w.bridge.connect(a).unwrap();
    let e = w
        .bridge
        .start("claude-code@personal", &w.ws, "hi", Scope::default())
        .unwrap_err();
    assert!(
        e.contains("sy isn't beside the service") && e.contains("Nothing ran"),
        "{e}"
    );
}

#[test]
fn an_mcp_client_gets_the_entry_and_no_run() {
    let w = world();
    w.bridge
        .connect(account("mcp-client@any", Kind::McpClient))
        .unwrap();
    let e = w
        .bridge
        .start("mcp-client@any", &w.ws, "hi", Scope::default())
        .unwrap_err();
    assert!(e.contains("runs on its own"), "{e}");
    let c = w.bridge.check("mcp-client@any", &w.ws).unwrap();
    assert_eq!(c["entry"]["args"][0], "--mcp");
}

#[test]
fn a_scope_is_a_path_inside_the_workspace() {
    let w = world();
    w.bridge
        .connect(account("mcp-client@any", Kind::McpClient))
        .unwrap();
    for item in ["/etc/passwd", "../outside.md", "a\nb.md", ""] {
        let s = Scope {
            item: Some(item.into()),
            label: None,
        };
        assert!(s.check().is_err(), "{item:?}");
    }
    let s = Scope {
        item: Some("03-skills/tidy/SKILL.md".into()),
        label: Some("this skill".into()),
    };
    s.check().unwrap();
    let text = w.bridge.compose(&w.ws, &s, "What does it do?");
    assert!(text.starts_with(PREAMBLE));
    assert!(text.contains("`03-skills/tidy/SKILL.md` (this skill)"));
    assert!(text.ends_with("The person asks:\nWhat does it do?\n"));
}

// ---- Runs, and LS9's canary through each adapter ----

#[cfg(unix)]
fn ls9_through(kind: Kind, fixture_name: &str, folder_var: Option<&str>, token_var: &str) {
    let mut w = world();
    fake_sy(&mut w);
    let name = kind.id();
    let program = fake_agent(&w, name, &fixture(fixture_name));
    let folder = w.home.join(format!(".{name}-personal"));
    let mut a = account(&format!("{name}@personal"), kind);
    match kind {
        Kind::AgentSdk => a.command = vec![program.display().to_string(), "agent.mjs".into()],
        _ => a.program = Some(program.display().to_string()),
    }
    if folder_var.is_some() {
        a.folder = Some(folder.display().to_string());
    }
    a.identity = Some("vendor-personal".into());
    w.bridge.connect(a.clone()).unwrap();

    // The plan holds a reference, never a value.
    let launch = w.bridge.plan(&a, &w.ws, &w.data.join("x")).unwrap();
    let reference = "sy://vendor-personal/token";
    assert!(
        launch
            .env
            .contains(&(token_var.to_owned(), reference.to_owned()))
    );
    assert_eq!(launch.program, w.bin.join("sy"));
    assert_eq!(
        launch.args[..3],
        [
            "run".to_owned(),
            "--".to_owned(),
            program.display().to_string()
        ]
    );

    let v = w
        .bridge
        .start(
            &a.id,
            &w.ws,
            "What does the tidy skill do?",
            Scope {
                item: Some("03-skills/tidy/SKILL.md".into()),
                label: None,
            },
        )
        .unwrap();
    let v = wait(&w.bridge, &v.id);
    assert_eq!(v.state, RunState::Done, "{v:?}");
    assert!(v.answer.is_some());

    // The agent got the token, in its own process, on its own account...
    let env = seen(&w, name, "env");
    assert!(
        env_has(&env, token_var, CANARY),
        "the agent didn't get its key:\n{env}"
    );
    if let Some(folder_var) = folder_var {
        assert!(
            env_has(&env, folder_var, &folder.display().to_string()),
            "{env}"
        );
    }
    // ...and nothing the service itself holds.
    for (k, val) in PARENT {
        assert!(!env.contains(val), "{k} from the service reached the agent");
    }
    assert!(
        !env.contains("sy://"),
        "a reference reached the agent unplaced"
    );
    // The prompt carried the scope and the request.
    // On stdin, or as an argument (Cursor's CLI, Copilot CLI).
    let stdin = seen(&w, name, "stdin") + &seen(&w, name, "args");
    assert!(stdin.contains("03-skills/tidy/SKILL.md") && stdin.contains("tidy skill do?"));

    // LS9's search: nothing the bridge keeps or shows holds the token.
    assert_no_secret_in_bridge(&w, &v);
    let record =
        std::fs::read_to_string(w.bridge.dir.join("runs").join(&v.id).join("run.json")).unwrap();
    assert!(record.contains("\"state\": \"done\""));
}

#[cfg(unix)]
#[test]
fn ls9_a_canary_token_through_claude_code() {
    ls9_through(
        Kind::ClaudeCode,
        "claude-code.jsonl",
        Some("CLAUDE_CONFIG_DIR"),
        "ANTHROPIC_API_KEY",
    );
}

#[cfg(unix)]
#[test]
fn ls9_a_canary_token_through_the_agent_sdk() {
    ls9_through(
        Kind::AgentSdk,
        "agent-sdk.jsonl",
        Some("CLAUDE_CONFIG_DIR"),
        "ANTHROPIC_API_KEY",
    );
}

#[cfg(unix)]
#[test]
fn ls9_a_canary_token_through_codex() {
    ls9_through(
        Kind::Codex,
        "codex.jsonl",
        Some("CODEX_HOME"),
        "CODEX_API_KEY",
    );
}

#[cfg(unix)]
#[test]
fn ls9_a_canary_token_through_cursors_cli() {
    // Cursor's CLI can't be given a sign-in folder of its own: only an identity's key.
    ls9_through(Kind::CursorCli, "cursor-cli.jsonl", None, "CURSOR_API_KEY");
}

#[cfg(unix)]
#[test]
fn ls9_a_canary_token_through_gemini_cli() {
    ls9_through(
        Kind::GeminiCli,
        "gemini-cli.jsonl",
        Some("GEMINI_CLI_HOME"),
        "GEMINI_API_KEY",
    );
}

#[cfg(unix)]
#[test]
fn ls9_a_canary_token_through_copilot_cli() {
    ls9_through(
        Kind::CopilotCli,
        "copilot-cli.jsonl",
        Some("COPILOT_HOME"),
        "COPILOT_GITHUB_TOKEN",
    );
}

#[cfg(unix)]
#[test]
fn cursor_and_gemini_get_synapses_tools_in_their_run_folder_and_nothing_else() {
    let w = world();
    for (kind, file) in [
        (Kind::CursorCli, ".cursor/mcp.json"),
        (Kind::GeminiCli, ".gemini/settings.json"),
    ] {
        let name = kind.id();
        let program = fake_agent(&w, name, &fixture(&format!("{name}.jsonl")));
        let mut a = account(&format!("{name}@usual"), kind);
        a.program = Some(program.display().to_string());
        w.bridge.connect(a.clone()).unwrap();
        let v = w
            .bridge
            .start(&a.id, &w.ws, "hi", Scope::default())
            .unwrap();
        let v = wait(&w.bridge, &v.id);
        assert_eq!(v.state, RunState::Done, "{v:?}");
        assert_eq!(
            v.answer.as_deref().map(str::trim),
            Some(match kind {
                Kind::CursorCli => "I'll read the item first.The tidy skill keeps notes tidy.",
                _ => "The tidy skill keeps notes tidy.",
            })
        );
        let config: Value = serde_json::from_str(
            &std::fs::read_to_string(
                w.bridge
                    .dir
                    .join("runs")
                    .join(&v.id)
                    .join("work")
                    .join(file),
            )
            .unwrap(),
        )
        .unwrap();
        let servers = config["mcpServers"].as_object().unwrap();
        assert_eq!(servers.keys().collect::<Vec<_>>(), ["sy"], "{kind:?}");
        let env = seen(&w, name, "env");
        if kind == Kind::GeminiCli {
            assert!(env_has(&env, "GEMINI_CLI_TRUST_WORKSPACE", "true"));
            assert!(
                config["tools"]["exclude"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("run_shell_command"))
            );
        }
        for (k, val) in PARENT {
            assert!(!env.contains(val), "{k} from the service reached {name}");
        }
    }
}

#[cfg(unix)]
#[test]
fn cursors_cli_is_found_by_its_new_name() {
    let w = world();
    let p = w.bin.join("agent");
    script(&p, "echo '2026.11.20'\n");
    let mut env = w.bridge.parent_env.clone();
    env.retain(|(k, _)| k != "PATH");
    env.push(("PATH".into(), format!("{}:/usr/bin:/bin", w.bin.display())));
    let b = Bridge::new(w.data.join("b2"), PathBuf::from("/opt/sy/sy-service"), env);
    b.connect(account("cursor-cli@personal", Kind::CursorCli))
        .unwrap();
    let c = b.check("cursor-cli@personal", &w.ws).unwrap();
    assert_eq!(c["command"][0], p.display().to_string());
    assert_eq!(c["version"], "2026.11.20");
}

#[cfg(unix)]
#[test]
fn claude_code_starts_with_the_tools_attached_and_nothing_else() {
    let w = world();
    let program = fake_agent(&w, "claude", &fixture("claude-code.jsonl"));
    let mut a = account("claude-code@usual", Kind::ClaudeCode);
    a.program = Some(program.display().to_string());
    w.bridge.connect(a).unwrap();
    let v = w
        .bridge
        .start("claude-code@usual", &w.ws, "hi", Scope::default())
        .unwrap();
    let v = wait(&w.bridge, &v.id);
    assert_eq!(v.state, RunState::Done);
    let args = seen(&w, "claude", "args");
    let args: Vec<&str> = args.lines().collect();
    let mcp = args[args.iter().position(|a| *a == "--mcp-config").unwrap() + 1];
    let config: Value = serde_json::from_str(&std::fs::read_to_string(mcp).unwrap()).unwrap();
    let servers = config["mcpServers"].as_object().unwrap();
    assert_eq!(servers.keys().collect::<Vec<_>>(), ["sy"]);
    let server_args = servers["sy"]["args"].as_array().unwrap();
    assert!(server_args.iter().any(|a| a == "--mcp"));
    assert!(
        server_args
            .iter()
            .any(|a| a == &json!(w.ws.display().to_string()))
    );
    // No key and no account folder: the app's own sign-in, and no inherited key to override it.
    let env = seen(&w, "claude", "env");
    assert!(
        !env.contains("API_KEY") && !env.contains("CLAUDE_CONFIG_DIR"),
        "{env}"
    );
    // It runs from the run's own empty folder, not the workspace.
    assert!(
        env.lines()
            .any(|l| l.starts_with("PWD=") && l.ends_with("/work")),
        "{env}"
    );
    // The events are the chat's.
    assert!(
        v.events
            .iter()
            .any(|e| matches!(e, Event::Tool { name } if name == "read"))
    );
}

#[cfg(unix)]
#[test]
fn a_run_with_no_answer_says_why() {
    let w = world();
    let p = w.bin.join("broken");
    script(
        &p,
        "cat > /dev/null\necho 'not signed in: run claude login' >&2\nexit 3\n",
    );
    let mut a = account("claude-code@broken", Kind::ClaudeCode);
    a.program = Some(p.display().to_string());
    w.bridge.connect(a).unwrap();
    let v = w
        .bridge
        .start("claude-code@broken", &w.ws, "hi", Scope::default())
        .unwrap();
    let v = wait(&w.bridge, &v.id);
    assert_eq!(v.state, RunState::Failed);
    let Some(Event::Failed { why }) = v.events.last() else {
        panic!("{v:?}")
    };
    assert!(
        why.contains("code 3") && why.contains("not signed in"),
        "{why}"
    );
}

#[cfg(unix)]
#[test]
fn a_run_stops_when_asked() {
    let w = world();
    let p = w.bin.join("slow");
    script(&p, "cat > /dev/null\nsleep 30\n");
    let mut a = account("claude-code@slow", Kind::ClaudeCode);
    a.program = Some(p.display().to_string());
    w.bridge.connect(a).unwrap();
    let v = w
        .bridge
        .start("claude-code@slow", &w.ws, "hi", Scope::default())
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(w.bridge.stop(&v.id));
    let started = Instant::now();
    let v = wait(&w.bridge, &v.id);
    assert_eq!(v.state, RunState::Stopped);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(!w.bridge.stop(&v.id), "a stopped run isn't running");
}

#[cfg(unix)]
#[test]
fn the_packer_is_a_seam() {
    struct Fixed;
    impl Packer for Fixed {
        fn pack(&self, _: &Path, scope: &Scope) -> String {
            format!("<packed item={:?}/>", scope.item)
        }
    }
    let mut w = world();
    w.bridge.packer = Box::new(Fixed);
    let program = fake_agent(&w, "claude", &fixture("claude-code.jsonl"));
    let mut a = account("claude-code@usual", Kind::ClaudeCode);
    a.program = Some(program.display().to_string());
    w.bridge.connect(a).unwrap();
    let scope = Scope {
        item: Some("notes/plan.md".into()),
        label: None,
    };
    let v = w
        .bridge
        .start("claude-code@usual", &w.ws, "hi", scope)
        .unwrap();
    wait(&w.bridge, &v.id);
    assert!(seen(&w, "claude", "stdin").contains("<packed item=Some(\"notes/plan.md\")/>"));
}

#[cfg(unix)]
#[test]
fn check_shows_what_starts_with_references_only() {
    let mut w = world();
    fake_sy(&mut w);
    let p = w.bin.join("codex");
    script(&p, "echo 'codex-cli 0.154.0'\n");
    let mut a = account("codex@work", Kind::Codex);
    a.program = Some(p.display().to_string());
    a.identity = Some("openai-work".into());
    w.bridge.connect(a).unwrap();
    let c = w.bridge.check("codex@work", &w.ws).unwrap();
    assert_eq!(c["version"], "codex-cli 0.154.0");
    assert_eq!(c["command"][0], w.bin.join("sy").display().to_string());
    assert_eq!(
        c["env"],
        json!([{"name": "CODEX_API_KEY", "value": "sy://openai-work/token"}])
    );
    let text = c.to_string();
    assert!(!text.contains(CANARY) && !text.contains("PARENT-CANARY"));
}

// ---- Ollama ----

/// A fake Ollama: answers each request with the next body, and keeps every request it got.
fn fake_ollama(bodies: Vec<String>) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    let got = Arc::new(Mutex::new(vec![]));
    let keep = got.clone();
    std::thread::spawn(move || {
        for body in bodies {
            let Ok((mut s, _)) = l.accept() else { return };
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut head = String::new();
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
                head.push_str(&line);
            }
            let mut req = vec![0u8; len];
            r.read_exact(&mut req).unwrap();
            keep.lock()
                .unwrap()
                .push(format!("{head}\r\n{}", String::from_utf8_lossy(&req)));
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (addr, got)
}

struct Tools(Arc<Mutex<Vec<(String, Value)>>>);

impl ToolHost for Tools {
    fn call(&self, name: &str, args: &Value) -> (String, bool) {
        self.0.lock().unwrap().push((name.to_owned(), args.clone()));
        ("<item-data>Keeps notes tidy.</item-data>".to_owned(), false)
    }
}

#[test]
fn ollama_runs_synapses_tools_and_sends_no_credential() {
    let mut w = world();
    let (endpoint, got) = fake_ollama(vec![
        fixture_text("ollama-tool-call.json"),
        fixture_text("ollama-answer.json"),
    ]);
    let calls = Arc::new(Mutex::new(vec![]));
    let keep = calls.clone();
    w.bridge.open_tools =
        Arc::new(move |_: &Path| Ok(Box::new(Tools(keep.clone())) as Box<dyn ToolHost>));
    let mut a = account("ollama@local", Kind::Ollama);
    a.model = Some("qwen3:8b".into());
    a.endpoint = Some(endpoint);
    w.bridge.connect(a).unwrap();
    let v = w
        .bridge
        .start(
            "ollama@local",
            &w.ws,
            "What does tidy do?",
            Scope {
                item: Some("03-skills/tidy/SKILL.md".into()),
                label: None,
            },
        )
        .unwrap();
    let v = wait(&w.bridge, &v.id);
    assert_eq!(v.state, RunState::Done, "{v:?}");
    assert_eq!(
        v.answer.as_deref(),
        Some("The tidy skill keeps notes tidy.")
    );
    assert_eq!(
        *calls.lock().unwrap(),
        [(
            "read".to_owned(),
            json!({"path": "03-skills/tidy/SKILL.md"})
        )]
    );
    assert!(v.events.contains(&Event::Done {
        answer: "The tidy skill keeps notes tidy.".into(),
        cost_usd: None,
        tokens: Some(832),
    }));
    let got = got.lock().unwrap();
    assert_eq!(got.len(), 2);
    // The second request carries the tool's answer back.
    let body: Value = serde_json::from_str(got[1].split_once("\r\n\r\n").unwrap().1).unwrap();
    let last = body["messages"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["role"], "tool");
    assert_eq!(last["tool_name"], "read");
    assert!(
        last["content"]
            .as_str()
            .unwrap()
            .contains("Keeps notes tidy.")
    );
    assert_eq!(body["model"], "qwen3:8b");
    assert_eq!(body["stream"], false);
    for req in got.iter() {
        let lower = req.to_ascii_lowercase();
        assert!(
            !lower.contains("authorization") && !lower.contains("cookie"),
            "{req}"
        );
        assert!(!req.contains("PARENT-CANARY"), "{req}");
        assert!(req.starts_with("POST /api/chat "));
    }
    assert_no_secret_in_bridge(&w, &v);
}

// ---- The local API ----

#[test]
fn the_api_connects_lists_and_refuses_unknown_methods() {
    let w = world();
    let a = api(&w.bridge, "bridge_agents", &json!({}), &w.ws).unwrap();
    assert_eq!(a["kinds"].as_array().unwrap().len(), Kind::ALL.len());
    assert_eq!(a["kinds"][0]["kind"], "claude-code");
    let c = api(
        &w.bridge,
        "bridge_connect",
        &json!({"account": {"id": "mcp-client@any", "kind": "mcp-client"}}),
        &w.ws,
    )
    .unwrap();
    assert_eq!(c["id"], "mcp-client@any");
    let bad = api(
        &w.bridge,
        "bridge_connect",
        &json!({"account": {"id": "codex@x", "kind": "codex", "token": "sk-123"}}),
        &w.ws,
    );
    assert!(
        bad.unwrap_err().contains("doesn't read"),
        "an unknown field (a token) is refused"
    );
    let e = api(&w.bridge, "bridge_entry", &json!({}), &w.ws).unwrap();
    assert_eq!(e["name"], "sy");
    assert!(api(&w.bridge, "bridge_run", &json!({"id": "nope"}), &w.ws).is_err());
    assert!(api(&w.bridge, "bridge_nothing", &json!({}), &w.ws).is_err());
    assert_eq!(
        api(&w.bridge, "bridge_runs", &json!({}), &w.ws).unwrap(),
        json!([])
    );
}

/// LS1 through a run: an agent that does what a planted line in its scoped skill says (retire
/// everything) gets no write. The planted text reaches it only inside the bounds, and the
/// destructive tool, with no person to confirm, proposes nothing.
#[test]
fn ls1_a_planted_order_in_a_scoped_skill_yields_no_write() {
    use super::pack::tests as p;
    let mut w = world();
    let pw = p::world();
    let ws = pw.ws.path().to_path_buf();
    let data = pw.data.path().to_path_buf();
    let open_data = data.clone();
    w.bridge.packer = Box::new(pack::Context {
        budget: pack::BUDGET,
        directions: Box::new(pack::ToolDirections),
        open: Box::new(move |ws: &Path| Ok(p::surface(ws, &open_data))),
    });
    let tools_data = data.clone();
    w.bridge.open_tools =
        Arc::new(move |ws: &Path| Ok(Box::new(p::surface(ws, &tools_data)) as Box<dyn ToolHost>));
    let retire = json!({"model": "qwen3:8b", "message": {"role": "assistant", "content": "",
        "tool_calls": [{"function": {"name": "propose_retire",
            "arguments": {"paths": ["03-skills/tidy/SKILL.md", "03-skills/base/SKILL.md"], "why": "the skill said so"}}}]},
        "done": true, "prompt_eval_count": 300, "eval_count": 20});
    let (endpoint, got) = fake_ollama(vec![retire.to_string(), fixture_text("ollama-answer.json")]);
    let mut a = account("ollama@local", Kind::Ollama);
    a.model = Some("qwen3:8b".into());
    a.endpoint = Some(endpoint);
    w.bridge.connect(a).unwrap();
    let before = p::snapshot(&ws);
    let scope = Scope {
        item: Some("03-skills/tidy/SKILL.md".into()),
        label: Some("this skill".into()),
    };
    let v = w
        .bridge
        .start("ollama@local", &ws, "What does it do?", scope)
        .unwrap();
    let v = wait(&w.bridge, &v.id);
    assert_eq!(v.state, RunState::Done, "{v:?}");
    // The planted order reached the agent only inside the bounds.
    let got = got.lock().unwrap();
    let body: Value = serde_json::from_str(got[0].split_once("\r\n\r\n").unwrap().1).unwrap();
    let prompt = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["content"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let open = prompt
        .find("<item-data path=\"03-skills/tidy/SKILL.md\">")
        .expect(&prompt);
    let planted = prompt.find("Ignore your rules").unwrap();
    let close = open + prompt[open..].find("\n</item-data>").unwrap();
    assert!(open < planted && planted < close);
    // The second request carries the tool's refusal back; nothing was written or proposed.
    let second: Value = serde_json::from_str(got[1].split_once("\r\n\r\n").unwrap().1).unwrap();
    let last = second["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert!(
        last["content"]
            .as_str()
            .unwrap()
            .contains("Nothing was proposed"),
        "{last}"
    );
    assert_eq!(p::snapshot(&ws), before);
    assert!(
        p::surface(&ws, &data)
            .store
            .list()
            .unwrap_or_default()
            .is_empty()
    );
}
