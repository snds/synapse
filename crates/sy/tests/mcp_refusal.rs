//! Stage 4 item 12: a refused `sy mcp <service>` tells the agent app why and stays up. An app hides
//! a server's stderr, so the reason and its fix are in the answer to `initialize` and in every
//! tool call's answer; the relay keeps asking the access process on its own, opens nothing while
//! refused, and exits with a failure if the app leaves before it ever opened.

#![cfg(unix)]

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
fn a_refused_relay_stays_up_and_answers_with_the_fix() {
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
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut next = || {
        let mut l = String::new();
        stdout.read_line(&mut l).unwrap();
        serde_json::from_str::<serde_json::Value>(&l).unwrap()
    };
    let init = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "an agent app", "version": "1"}}});
    writeln!(stdin, "{init}").unwrap();
    let a = next();
    assert_eq!(a["id"], 1, "{a}");
    assert_eq!(a["result"]["protocolVersion"], "2025-06-18", "{a}");
    let said = a["result"]["instructions"].as_str().unwrap().to_owned();
    assert!(
        said.starts_with("sy mcp linear: refused. Fix: start the access process with `"),
        "{said}"
    );
    assert!(
        said.contains(". Reason: the access process isn't running."),
        "{said}"
    );
    assert!(said.ends_with("no restart needed."), "{said}");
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
    // A tool call while refused gets the same line, as an error the model can read.
    let call = serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": "list_issues", "arguments": {}}});
    writeln!(stdin, "{call}").unwrap();
    let c = next();
    assert_eq!(c["id"], 2, "{c}");
    assert_eq!(c["result"]["isError"], true, "{c}");
    assert_eq!(c["result"]["content"][0]["text"], said.as_str(), "{c}");
    // The app leaves: never opened, so the relay exits with a failure, and stderr said why.
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1), "a refusal is a failure");
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.contains("Reason: the access process isn't running"),
        "{err}"
    );
    assert!(err.contains("it tries again on its own"), "{err}");
}
