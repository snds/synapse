//! L4.4: the last-run view's model. Events land on the right nodes, nothing is inferred, a run
//! that wasn't gated has nothing skipped, and the newest run is the last one.

use std::collections::BTreeMap;

use super::*;
use sy_harness::graph::Graph;
use sy_session::stream::{GateRun, StreamEvent};

fn graph() -> Graph {
    let d = tempfile::tempdir().unwrap();
    let dialect = sy_plan::dialect::detect(d.path()).dialect;
    let layout = sy_plan::dialect::layout(&dialect).unwrap();
    let ws = sy_harness::Workspace::open(d.path(), layout).unwrap();
    let h = sy_harness::library::harnesses()
        .unwrap()
        .into_iter()
        .find(|h| h.id == "research.finding")
        .unwrap();
    sy_harness::graph::graph(&h, &ws, &|_| None)
}

fn event(
    seq: u64,
    hook: &str,
    tool: &str,
    outcome: &str,
    gate: Option<&str>,
    path: Option<&str>,
) -> StreamEvent {
    let mut data = BTreeMap::new();
    data.insert("hook".to_owned(), hook.to_owned());
    data.insert("tool".to_owned(), tool.to_owned());
    data.insert("outcome".to_owned(), outcome.to_owned());
    data.insert("harness".to_owned(), "research.finding".to_owned());
    data.insert("run".to_owned(), format!("run-{seq}"));
    if let Some(g) = gate {
        data.insert("gate".to_owned(), g.to_owned());
    }
    if let Some(p) = path {
        data.insert("path".to_owned(), p.to_owned());
    }
    StreamEvent {
        device: "d".to_owned(),
        seq,
        at: 1_000 + seq,
        time: format!("2026-11-16T16:40:{seq:02}Z"),
        repo: "/r.git".to_owned(),
        kind: "gate".to_owned(),
        family: "gate".to_owned(),
        session: Some("cc-s".to_owned()),
        what: "x".to_owned(),
        data: Some(data),
    }
}

fn run(id: &str, events: Vec<StreamEvent>) -> GateRun {
    GateRun {
        harness: "research.finding".to_owned(),
        run: id.to_owned(),
        session: Some("cc-s".to_owned()),
        from: events.first().map_or(0, |e| e.at),
        to: events.last().map_or(0, |e| e.at),
        events,
    }
}

/// The ids of the harness's gates, in order.
fn gates(g: &Graph) -> Vec<String> {
    g.nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Gate)
        .map(|n| n.id.strip_prefix("gate:").unwrap().to_owned())
        .collect()
}

#[test]
fn synapses_write_pause_stops_the_work_step() {
    let g = graph();
    let r = lay(
        &g,
        &run(
            "run-a",
            vec![
                event(1, "PreToolUse", "Edit", "allow", None, Some("notes/a.md")),
                event(
                    2,
                    "PreToolUse",
                    "Edit",
                    "block",
                    Some(PAUSE_GATE),
                    Some("notes/b.md"),
                ),
            ],
        ),
    );
    assert_eq!(r.states["step:work"], NodeRun::Blocked);
    assert_eq!(r.result, RunResult::Blocked);
    assert_eq!(r.stopped_at.as_deref(), Some("step:work"));
    assert_eq!(r.steps[1].words, "Synapse paused Edit notes/b.md");
    // Nothing else ran, and nothing is called skipped before the harness gate runs.
    assert_eq!(r.states.len(), 1);
    assert!(r.skipped.is_empty());
}

#[test]
fn a_blocked_gate_shows_at_its_node_and_the_gates_it_never_decided_are_skipped() {
    let g = graph();
    let ids = gates(&g);
    assert!(ids.len() >= 3, "{ids:?}");
    let r = lay(
        &g,
        &run(
            "run-b",
            vec![
                event(1, "PreToolUse", "Edit", "allow", None, Some("finding.md")),
                event(2, "Stop", "judge", "allow", Some(&ids[0]), None),
                event(
                    3,
                    "Stop",
                    "research.quote-length",
                    "block",
                    Some(&ids[1]),
                    None,
                ),
            ],
        ),
    );
    assert_eq!(r.states["step:work"], NodeRun::Ran);
    assert_eq!(r.states["step:self-check"], NodeRun::Ran);
    assert_eq!(r.states[&format!("gate:{}", ids[0])], NodeRun::Ran);
    assert_eq!(r.states[&format!("gate:{}", ids[1])], NodeRun::Blocked);
    assert_eq!(r.stopped_at, Some(format!("gate:{}", ids[1])));
    assert_eq!(r.result, RunResult::Blocked);
    for id in &ids[2..] {
        assert_eq!(r.states[&format!("gate:{id}")], NodeRun::Skipped, "{id}");
        assert!(r.skipped.contains(&format!("gate:{id}")));
    }
    // The tools that decide the gates that ran, ran with them.
    for t in g.nodes.iter().filter(|n| n.kind == NodeKind::Tool) {
        if t.criteria.iter().any(|c| *c == ids[1]) {
            assert_eq!(r.states[&t.id], NodeRun::Ran, "{}", t.id);
        }
    }
    // Reads have no events: idle, never inferred.
    for n in g.nodes.iter().filter(|n| n.kind == NodeKind::Read) {
        assert!(!r.states.contains_key(&n.id), "{}", n.id);
    }
}

#[test]
fn a_gate_fixed_and_passed_later_is_no_longer_where_it_stopped() {
    let g = graph();
    let ids = gates(&g);
    let r = lay(
        &g,
        &run(
            "run-c",
            vec![
                event(1, "Stop", "x", "block", Some(&ids[0]), None),
                event(2, "Stop", "x", "allow", Some(&ids[0]), None),
            ],
        ),
    );
    assert_eq!(r.result, RunResult::Passed);
    assert_eq!(r.stopped_at, None);
}

#[test]
fn the_newest_run_is_the_last_run_and_any_other_can_be_picked() {
    let g = graph();
    let ids = gates(&g);
    let runs = vec![
        run(
            "run-new",
            vec![event(5, "Stop", "x", "allow", Some(&ids[0]), None)],
        ),
        run(
            "run-old",
            vec![event(1, "PreToolUse", "Edit", "allow", None, Some("a.md"))],
        ),
    ];
    let v = view(&g, &runs, None);
    assert_eq!(v.runs.len(), 2);
    assert_eq!(v.run.as_ref().unwrap().run, "run-new");
    assert_eq!(v.runs[0].result, RunResult::Passed);
    assert_eq!(v.runs[1].result, RunResult::Unfinished);
    let v = view(&g, &runs, Some("run-old"));
    assert_eq!(v.run.unwrap().run, "run-old");
    assert!(view(&g, &runs, Some("run-gone")).run.is_none());
    assert!(view(&g, &[], None).run.is_none());
}
