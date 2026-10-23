//! Stage H's H3 surface tests: one run gated from the CLI's path, Claude Code's stop hook, the
//! MCP server and CI gives the same verdict (HE10); the stop hook blocks only a failed ship run;
//! the MCP server speaks JSON-RPC; each app's row says whether it can block (HT8).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sy_harness::Workspace;
use sy_harness::gate::Runs;
use sy_harness::surface::{self, CiRun, Mcp};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy(from: &Path, to: &Path) {
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            if e.file_name() == ".git" {
                continue;
            }
            fs::create_dir_all(&dest).unwrap();
            copy(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

struct Bench {
    _dir: tempfile::TempDir,
    root: PathBuf,
    runs: Runs,
    store: sy_write::store::Store,
    evidence: PathBuf,
}

/// A copy of the researcher workspace, with a research evidence folder inside it (for CI).
fn bench(failing: bool) -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    copy(&repo().join("corpus/t2/researcher"), &root);
    let evidence = root.join("evidence/skeletons");
    fs::create_dir_all(&evidence).unwrap();
    let mut finding = "# Finding\n\nConfidence: medium\n\nSkeleton screens cut perceived wait in two lab studies [1][2].\n\n- As of 2026-09, most surveyed teams use them on lists [2].\n".to_owned();
    if failing {
        finding.push_str("\nShe said “one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen” [2].\n");
    }
    fs::write(evidence.join("finding.md"), finding).unwrap();
    fs::write(
        evidence.join("sources.json"),
        json!({"sources": [
            {"id": "1", "title": "A lab study", "url": "https://example.org/a", "date": "2024-03"},
            {"id": "2", "title": "A survey", "url": "https://example.org/b", "date": "2026-09-14"}
        ]})
        .to_string(),
    )
    .unwrap();
    Bench {
        runs: Runs::at(&dir.path().join("runs")),
        store: sy_write::store::Store::at(&dir.path().join("proposals")),
        _dir: dir,
        root,
        evidence,
    }
}

fn open(root: &Path) -> Workspace {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect).unwrap();
    Workspace::open(root, layout).unwrap()
}

const TASK: &str = "summarize skeleton screen research";
const NOW: &str = "2026-10-23T10:00:00Z";

fn now() -> String {
    NOW.to_owned()
}

/// What two verdicts must share: everything but the run id, the time and the attempt.
fn decision(v: &Value) -> Value {
    json!({
        "result": v["result"], "blocked": v["blocked"], "harness": v["harness"],
        "workspace": v["workspace"], "criteria": v["criteria"], "task": v["task"],
    })
}

#[test]
fn he10_the_cli_the_stop_hook_mcp_and_ci_give_the_same_verdict() {
    for failing in [false, true] {
        let b = bench(failing);
        let ws = open(&b.root);
        // The CLI's path.
        let cli = surface::gate_run(
            &b.root,
            &ws,
            &b.runs,
            "research.finding",
            None,
            TASK,
            &b.evidence,
            "ship",
            None,
            NOW,
        )
        .unwrap()
        .verdict;
        // The stop hook, on a run the session started.
        let h = sy_harness::gate::harness_for(&b.root, "research.finding")
            .unwrap()
            .0;
        surface::start(&h, &ws, &b.runs, "s1", TASK, &b.evidence, "ship", NOW).unwrap();
        let hook = surface::stop_hook(&json!({"session_id": "s1"}), &b.root, &ws, &b.runs, NOW)
            .unwrap()
            .unwrap();
        let hook_run = b
            .runs
            .list()
            .into_iter()
            .find(|r| r.attempts.len() == 1 && r.run != cli["run"])
            .unwrap();
        let hook_v = &hook_run.attempts[0].verdict;
        // The MCP server.
        let mcp = Mcp {
            root: &b.root,
            ws: &ws,
            runs: &b.runs,
            store: &b.store,
            now,
        };
        let reply = mcp
            .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "harness_gate",
                "arguments": {"id": "research.finding", "evidence": b.evidence.display().to_string(), "task": TASK}}}))
            .unwrap();
        let text = reply["result"]["content"][0]["text"].as_str().unwrap();
        let mcp_v: Value = serde_json::from_str(text.rsplit("\n\n").next().unwrap()).unwrap();
        // CI, with a fresh store.
        let fresh = Runs::at(&b._dir.path().join("ci-runs"));
        let ci = surface::ci(
            &b.root,
            &ws,
            &fresh,
            &[CiRun {
                harness: "research.finding".to_owned(),
                task: TASK.to_owned(),
                evidence: "evidence/skeletons".to_owned(),
            }],
            NOW,
        );
        let ci_v = ci[0].1.as_ref().unwrap().verdict.clone();

        let want = decision(&cli);
        assert_eq!(decision(hook_v), want, "the stop hook");
        assert_eq!(decision(&mcp_v), want, "the MCP server");
        assert_eq!(decision(&ci_v), want, "CI");
        assert_eq!(cli["result"], if failing { "fail" } else { "pass" });

        // The stop hook's own answer: a fail keeps the agent working; a pass ends the run.
        if failing {
            assert_eq!(hook["decision"], "block");
            assert!(hook["reason"].as_str().unwrap().contains("c4"));
            assert!(surface::active(&b.runs, "s1").is_some(), "still active");
        } else {
            assert!(hook.get("decision").is_none());
            assert!(
                surface::active(&b.runs, "s1").is_none(),
                "a pass ends the run"
            );
        }
    }
}

#[test]
fn the_stop_hook_lets_an_agent_stop_without_a_run_and_when_a_person_must_decide() {
    let b = bench(true);
    let ws = open(&b.root);
    assert_eq!(
        surface::stop_hook(&json!({"session_id": "none"}), &b.root, &ws, &b.runs, NOW).unwrap(),
        None
    );
    // Four failed stops reach the retry cap: the run is blocked, and the agent may stop.
    let h = sy_harness::gate::harness_for(&b.root, "research.finding")
        .unwrap()
        .0;
    surface::start(&h, &ws, &b.runs, "s2", TASK, &b.evidence, "ship", NOW).unwrap();
    let mut last = Value::Null;
    for i in 0..4 {
        let mut f = fs::read_to_string(b.evidence.join("finding.md")).unwrap();
        f.push_str(&format!("\nAttempt {i} [1].\n"));
        fs::write(b.evidence.join("finding.md"), f).unwrap();
        last = surface::stop_hook(&json!({"session_id": "s2"}), &b.root, &ws, &b.runs, NOW)
            .unwrap()
            .unwrap();
    }
    assert!(last.get("decision").is_none(), "{last}");
    assert!(
        last["systemMessage"]
            .as_str()
            .unwrap()
            .contains("retry-cap")
    );
    // Explore mode never blocks a stop.
    let b2 = bench(true);
    let ws2 = open(&b2.root);
    surface::start(&h, &ws2, &b2.runs, "s3", TASK, &b2.evidence, "explore", NOW).unwrap();
    let v = surface::stop_hook(&json!({"session_id": "s3"}), &b2.root, &ws2, &b2.runs, NOW)
        .unwrap()
        .unwrap();
    assert!(v.get("decision").is_none());
}

#[test]
fn the_mcp_server_speaks_json_rpc_and_offers_the_six_calls() {
    let b = bench(false);
    let ws = open(&b.root);
    let mcp = Mcp {
        root: &b.root,
        ws: &ws,
        runs: &b.runs,
        store: &b.store,
        now,
    };
    let input = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "harness_find", "arguments": {"task": "a literature review of skeleton screens"}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "harness_brief", "arguments": {"id": "research.finding", "task": TASK}}}),
        json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "harness_open", "arguments": {"id": "research.finding", "criterion": "c5"}}}),
        json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "harness_propose", "arguments": {"proposal": {"harness": "research.finding", "run": "run-none0000", "task": {"request": ""}, "required": "", "friction": {"criterion": "c4", "note": ""}, "change": {"kind": "change", "criterion": "c4"}, "proof": ""}}}}),
        json!({"jsonrpc": "2.0", "id": 7, "method": "nope"}),
    ]
    .iter()
    .map(|m| m.to_string())
    .collect::<Vec<_>>()
    .join("\n");
    let mut out = Vec::new();
    mcp.serve(input.as_bytes(), &mut out).unwrap();
    let replies: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 7, "the notification gets no reply");
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "sy-harness");
    let names: Vec<&str> = replies[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "harness_find",
            "harness_brief",
            "harness_open",
            "harness_gate",
            "harness_escalate",
            "harness_propose"
        ]
    );
    assert!(
        replies[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("research.finding")
    );
    assert!(
        replies[3]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("c1")
    );
    assert!(
        replies[4]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("judge's question")
    );
    assert_eq!(
        replies[5]["result"]["isError"], true,
        "an incomplete proposal is returned"
    );
    assert!(
        replies[5]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Returned")
    );
    assert_eq!(replies[6]["error"]["code"], -32601);
}

#[test]
fn every_app_says_whether_it_can_block() {
    let catalog: Value = serde_json::from_str(sy_surface::CATALOG).unwrap();
    let r = surface::reach(&catalog);
    assert!(!r.is_empty());
    for x in &r {
        assert_eq!(x.can_block, x.mechanism == "stop-hook", "{x:?}");
        if !x.can_block {
            assert!(
                x.note.contains("CI"),
                "{x:?}: a surface that can't block names the floor"
            );
        }
    }
    assert!(r.iter().any(|x| x.surface == "claude-code" && x.can_block));
    let setup = surface::setup(
        r.iter().find(|x| x.surface == "claude-code").unwrap(),
        Path::new("/ws"),
        "sy",
    );
    assert!(setup.contains("harness hook stop") && setup.contains("\"mcp\""));
}
