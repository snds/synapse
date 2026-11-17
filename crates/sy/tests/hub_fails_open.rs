//! Security review LS11 (Stage L item L5.1): a broken hub never stops work. The Claude Code hook
//! lets a write through when the hub's state can't be read, and says nothing.

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn a_broken_hub_lets_the_write_through() {
    let store = tempfile::tempdir().unwrap();
    std::fs::write(
        store.path().join("hub.sqlite"),
        "not a database at all, just text",
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_sy"))
        .args(["sessions", "hook", "pre-tool", "--store"])
        .arg(store.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let input = serde_json::json!({
        "session_id": "ls11",
        "cwd": store.path(),
        "tool_input": { "file_path": store.path().join("a.txt") },
    });
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "allowed");
    assert!(out.stdout.is_empty());
}
