//! Exit test X12 (Stage L item L4.4, plan 18 §5.4, D248): a planted PreToolUse block shows at the
//! right gate in the last-run view.
//!
//! End to end through the real entry points: a harness run opened with `sy harness start`, Claude
//! Code's hooks run as `sy sessions hook …` with their JSON on stdin, the hub's stream as the hooks
//! left it, and the view's model (`sy_service::last_run`) laid onto the harness's design graph.
//! The block is planted the way it happens: another session holds the file and goes first, so
//! Synapse's PreToolUse hook pauses the write.
//!
//! A second test does the same for the harness gate's own Stop hook: a failed criterion shows
//! blocked at its gate, and the gates it never decided show as skipped.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sy_service::last_run::{self, NodeRun, RunResult};
use sy_session::registry::Store;

const HARNESS: &str = "research.finding";
const FILE: &str = "notes/finding.md";
const CANARY: &str = "CANARY-x12-never-in-an-event";
/// Shell variables that mark an agent's shell.
const AGENT_SIGNS: [&str; 7] = [
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_PROJECT_DIR",
    "CLAUDE_PLUGIN_ROOT",
    "CURSOR_AGENT",
    "CODEX_SANDBOX",
    "CODEX_SANDBOX_NETWORK_DISABLED",
];

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// `sy` with `args` and `stdin`, outside any agent's shell.
fn sy(args: &[&str], stdin: &str) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sy"));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for k in AGENT_SIGNS {
        cmd.env_remove(k);
    }
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

struct World {
    _d: tempfile::TempDir,
    ws: PathBuf,
    hub: PathBuf,
    runs: PathBuf,
    evidence: PathBuf,
}

/// A workspace in git, a hub and a harness run store, and a run of the research harness open for
/// Claude Code's session `x12`.
fn world() -> World {
    let d = tempfile::tempdir().unwrap();
    let root = common::real(d.path());
    let ws = root.join("ws");
    std::fs::create_dir_all(ws.join("notes")).unwrap();
    std::fs::write(ws.join(FILE), "# Finding\n").unwrap();
    git(&ws, &["init", "-q"]);
    git(&ws, &["add", "-A"]);
    git(&ws, &["commit", "-q", "-m", "seed"]);
    let w = World {
        hub: root.join("hub"),
        runs: root.join("runs"),
        evidence: root.join("evidence"),
        ws,
        _d: d,
    };
    std::fs::create_dir_all(&w.evidence).unwrap();
    let o = sy(
        &[
            "harness",
            "start",
            w.ws.to_str().unwrap(),
            HARNESS,
            "--task",
            "write up the finding",
            "--evidence",
            w.evidence.to_str().unwrap(),
            "--session",
            "x12",
            "--runs",
            w.runs.to_str().unwrap(),
        ],
        "",
    );
    assert!(o.status.success(), "{}", text(&o));
    w
}

impl World {
    /// One of Claude Code's hooks, as Claude Code runs it.
    fn hook(&self, event: &str, input: serde_json::Value) -> Output {
        sy(
            &[
                "sessions",
                "hook",
                event,
                "--store",
                self.hub.to_str().unwrap(),
                "--runs",
                self.runs.to_str().unwrap(),
            ],
            &input.to_string(),
        )
    }

    fn store(&self) -> Store {
        Store::at(&self.hub)
    }

    /// The last-run view of the harness, from what the hooks left in the hub.
    fn view(&self) -> last_run::View {
        let runs = sy_session::stream::gate_runs(&self.store(), HARNESS).unwrap();
        let dialect = sy_plan::dialect::detect(&self.ws).dialect;
        let layout = sy_plan::dialect::layout(&dialect).unwrap();
        let ws = sy_harness::Workspace::open(&self.ws, layout).unwrap();
        let h = sy_harness::library::harnesses()
            .unwrap()
            .into_iter()
            .find(|h| h.id == HARNESS)
            .unwrap();
        let g = sy_harness::graph::graph(&h, &ws, &|_| None);
        last_run::view(&g, &runs, None)
    }
}

fn everything(dir: &Path) -> String {
    let mut s = String::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return s;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            s.push_str(&everything(&p));
        } else if let Ok(b) = std::fs::read(&p) {
            s.push_str(&String::from_utf8_lossy(&b));
        }
    }
    s
}

#[test]
fn x12_a_planted_pretooluse_block_shows_where_the_run_stopped() {
    let w = world();
    // Claude Code's session starts and makes one edit, allowed.
    let o = w.hook(
        "session-start",
        serde_json::json!({ "session_id": "x12", "cwd": w.ws }),
    );
    assert!(o.status.success(), "{}", text(&o));
    let o = w.hook(
        "pre-tool",
        serde_json::json!({
            "session_id": "x12",
            "cwd": w.ws,
            "hook_event_name": "PreToolUse",
            "tool_name": "Write",
            "tool_input": { "file_path": w.ws.join("notes/outline.md"), "content": CANARY },
        }),
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));

    // The plant: another session holds the finding and a person put it first.
    let o = sy(
        &[
            "sessions",
            "hook",
            "session-start",
            "--surface",
            "codex",
            "--store",
            w.hub.to_str().unwrap(),
        ],
        &serde_json::json!({ "session_id": "other", "cwd": w.ws }).to_string(),
    );
    assert!(o.status.success(), "{}", text(&o));
    let o = sy(
        &[
            "sessions",
            "lease",
            "take",
            "cx-other",
            "pattern",
            FILE,
            "--store",
            w.hub.to_str().unwrap(),
        ],
        "",
    );
    assert!(o.status.success(), "{}", text(&o));
    sy_session::registry::pin(&w.store(), "cx-other", true).unwrap();

    // Claude Code's PreToolUse hook for an edit of the finding: paused, with exit 2.
    let o = w.hook(
        "pre-tool",
        serde_json::json!({
            "session_id": "x12",
            "cwd": w.ws,
            "hook_event_name": "PreToolUse",
            "tool_name": "Edit",
            "prompt": CANARY,
            "tool_input": {
                "file_path": w.ws.join(FILE),
                "old_string": CANARY,
                "new_string": CANARY,
            },
        }),
    );
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(
        text(&o).contains(&format!("Synapse paused writes to {FILE}")),
        "{}",
        text(&o)
    );

    // Through the hub's stream: both decisions, typed, in the harness's run.
    let runs = sy_session::stream::gate_runs(&w.store(), HARNESS).unwrap();
    assert_eq!(runs.len(), 1);
    let ev = &runs[0].events;
    assert_eq!(ev.len(), 2, "{ev:?}");
    let d = ev[1].data.as_ref().unwrap();
    assert_eq!(d["hook"], "PreToolUse");
    assert_eq!(d["tool"], "Edit");
    assert_eq!(d["outcome"], "block");
    assert_eq!(d["gate"], last_run::PAUSE_GATE);
    assert_eq!(d["path"], FILE, "relative to the worktree");
    assert!(d.contains_key("ms"));

    // To the view: the last run is this one, stopped at the step the pause stopped.
    let v = w.view();
    let run = v.run.expect("a last run");
    assert_eq!(run.run, runs[0].run);
    assert_eq!(run.result, RunResult::Blocked);
    assert_eq!(run.stopped_at.as_deref(), Some("step:work"));
    assert_eq!(run.states["step:work"], NodeRun::Blocked);
    assert_eq!(run.steps[1].words, format!("Synapse paused Edit {FILE}"));
    // Nothing the hooks didn't see is drawn as having happened.
    assert_eq!(run.states.len(), 1, "{:?}", run.states);

    // LS8, LS12: nothing the tool was given reaches the hub or its ledger.
    assert!(!everything(&w.hub).contains(CANARY));
}

#[test]
fn a_gate_that_fails_at_stop_shows_blocked_at_its_gate() {
    let w = world();
    let o = w.hook(
        "session-start",
        serde_json::json!({ "session_id": "x12", "cwd": w.ws }),
    );
    assert!(o.status.success(), "{}", text(&o));
    // The evidence quotes far more than 15 words: c4 (must not) fails.
    std::fs::write(
        w.evidence.join("finding.md"),
        "# Finding\n\nShe said “one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen” [1].\n",
    )
    .unwrap();
    let stop = serde_json::json!({ "session_id": "x12", "cwd": w.ws, "hook_event_name": "Stop" });
    let o = sy(
        &[
            "harness",
            "hook",
            "stop",
            w.ws.to_str().unwrap(),
            "--runs",
            w.runs.to_str().unwrap(),
            "--store",
            w.hub.to_str().unwrap(),
        ],
        &stop.to_string(),
    );
    assert!(o.status.success(), "{}", text(&o));
    let o = w.hook("stop", stop);
    assert!(o.status.success(), "{}", text(&o));

    let run = w.view().run.expect("a last run");
    assert_eq!(run.result, RunResult::Blocked, "{:?}", run.steps);
    assert_eq!(run.states["gate:c4"], NodeRun::Blocked);
    assert_eq!(run.stopped_at.as_deref(), Some("gate:c4"));
    assert_eq!(run.states["step:self-check"], NodeRun::Ran);
    assert_eq!(run.states["tool:research.quote-length"], NodeRun::Ran);
    // The judged and unbound gates were never decided: skipped.
    assert_eq!(run.states["gate:c5"], NodeRun::Skipped);
    assert_eq!(run.steps.last().unwrap().words, "The agent stopped");
}
