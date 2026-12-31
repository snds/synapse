//! D295: a server Synapse places in agent apps starts only in the projects that list it. Elsewhere
//! it waits with two tools, and an agent opens it mid-chat. Run as an agent app runs it: the real
//! program, its own folder, and nothing but lines in and out.

#![cfg(unix)]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

fn write(at: &Path, text: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

fn repo(at: &Path, name: &str) {
    let url = format!("[remote \"origin\"]\n\turl = git@github.com:me/{name}.git\n");
    write(&at.join(".git/config"), &url);
}

/// The answers to `asks` in turn, from `sy <args>` started in `cwd`.
fn talk(args: &[&str], cwd: &Path, cursor: Option<&Path>, asks: &[(&str, Value)]) -> Vec<Value> {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sy"));
    cmd.args(args)
        .current_dir(cwd)
        .env_remove("WORKSPACE_FOLDER_PATHS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(c) = cursor {
        cmd.env("WORKSPACE_FOLDER_PATHS", c);
    }
    let mut child = cmd.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut out = vec![];
    for (id, (method, params)) in asks.iter().enumerate() {
        let ask = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(stdin, "{ask}").unwrap();
        out.push(loop {
            let v: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
            if v["id"] == json!(id) {
                break v;
            }
        });
    }
    drop(stdin);
    child.wait().unwrap();
    out
}

fn names(v: &Value) -> Vec<&str> {
    let tools = v["result"]["tools"].as_array().unwrap();
    tools.iter().map(|t| t["name"].as_str().unwrap()).collect()
}

#[test]
fn both_servers_follow_the_workspaces_lists() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("workspace");
    let (app, other) = (d.path().join("app"), d.path().join("other"));
    let (access, db) = (d.path().join("access"), d.path().join("i.db"));
    repo(&app, "app");
    repo(&other, "other");
    write(&ws.join("AGENTS.md"), "# Rules\n");
    write(
        &access.join("workspaces.json"),
        &json!({"workspaces": [{"path": ws, "class": "personal", "conduct": "direct-commit"}]})
            .to_string(),
    );
    let health = [
        "health",
        "mcp",
        ws.to_str().unwrap(),
        "--db",
        db.to_str().unwrap(),
    ];
    let linear = ["mcp", "linear", "--access", access.to_str().unwrap()];
    let list = [("tools/list", json!({}))];
    let waiting = ["open_server", "use_tool"];

    // No lists: every chat starts with the servers, as before.
    let own = names(&talk(&health, &other, None, &list)[0]).join(" ");
    assert_eq!(own, "health_issues health_issue health_submit_fix");
    assert!(names(&talk(&linear, &other, None, &list)[0]).is_empty());

    let lists = json!({"mcp_projects": {"every": [], "servers": {},
        "repos": {"me/app": ["linear-sy", "sy-health"]}}});
    write(
        &ws.join("02-shared-references/capability-registry.md"),
        &format!("# Registry\n\n```json\n{lists}\n```\n"),
    );
    // Listed: the servers themselves, also when the app names the open folder (Cursor).
    assert_eq!(names(&talk(&health, &app, None, &list)[0]).join(" "), own);
    assert_eq!(
        names(&talk(&health, &other, Some(&app), &list)[0]).join(" "),
        own
    );
    assert!(names(&talk(&linear, &app, None, &list)[0]).is_empty());
    // Not listed: they wait.
    assert_eq!(names(&talk(&linear, &other, None, &list)[0]), waiting);

    let mid = talk(
        &health,
        &other,
        None,
        &[
            ("initialize", json!({"protocolVersion": "2025-06-18"})),
            ("tools/list", json!({})),
            ("tools/call", json!({"name": "open_server"})),
            (
                "tools/call",
                json!({"name": "use_tool", "arguments": {"name": "health_issues"}}),
            ),
        ],
    );
    assert_eq!(names(&mid[1]), waiting);
    let said = mid[2]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(said.contains("health_submit_fix"), "{said}");
    assert_eq!(mid[3]["result"]["isError"], false, "{}", mid[3]);

    // The gateway's relay opens the same way, and still says what's wrong and how to fix it.
    let refused = talk(
        &linear,
        &other,
        None,
        &[("tools/call", json!({"name": "open_server"}))],
    );
    assert_eq!(refused[0]["result"]["isError"], true);
    let said = refused[0]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(said.starts_with("sy mcp linear: refused. Fix: "), "{said}");
}
