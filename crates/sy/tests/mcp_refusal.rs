//! Stage 4 item 12: a refused `sy mcp <service>` tells the agent app why. An app hides a server's
//! stderr, so the reason and its fix are also the answer to the app's `initialize` request; the
//! relay still exits with a failure and opens nothing.

#![cfg(unix)]

use std::io::Write;
use std::process::{Command, Stdio};

fn refused_relay(input: &str, stays_open: bool) -> std::process::Output {
    // An empty folder for the access process: nothing listens there, so the relay is refused.
    let access = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_sy"))
        .args(["mcp", "linear", "--access"])
        .arg(access.path())
        .current_dir(access.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    stdin.flush().unwrap();
    // A real app keeps its side open after asking, while it waits for the answer.
    let held = stays_open.then_some(stdin);
    let out = child.wait_with_output().unwrap();
    drop(held);
    out
}

#[test]
fn the_reason_and_the_fix_answer_initialize_and_still_go_to_stderr() {
    let ask = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "an agent app", "version": "1"}}});
    let out = refused_relay(&format!("{ask}\n"), true);
    assert_eq!(out.status.code(), Some(1), "a refusal is a failure");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    let answer: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(answer["id"], 1, "{answer}");
    assert_eq!(answer["error"]["code"], -32000, "{answer}");
    let said = answer["error"]["message"].as_str().unwrap();
    assert!(
        said.starts_with("sy mcp linear: refused. Fix: start the access process with `"),
        "{said}"
    );
    assert!(
        said.ends_with(". Reason: the access process isn't running."),
        "{said}"
    );
    // `sy-access` is named by its full path: the build puts it beside `sy`, off PATH.
    let beside = std::path::Path::new(env!("CARGO_BIN_EXE_sy")).with_file_name("sy-access");
    if beside.is_file() {
        assert!(
            said.contains(&format!("{} serve`", beside.display())),
            "{said}"
        );
    } else {
        assert!(said.contains("`sy-access serve`"), "{said}");
    }
    assert_eq!(String::from_utf8(out.stderr).unwrap().trim(), said);
}

#[test]
fn an_app_that_closes_without_asking_gets_stderr_alone() {
    let out = refused_relay("", false);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("Reason: the access process isn't running")
    );
}
