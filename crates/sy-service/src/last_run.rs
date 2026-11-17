//! The last-run view's model (Stage L item L4.4, screen SY-42; plan 18 §5.4, D248): a harness's
//! runs as its hooks recorded them in the hub's stream, laid onto the nodes of its diagram.
//!
//! - **Only from events.** Every state comes from a gate event a hook wrote (`sy_hub::stream`,
//!   L5.8). Nothing is inferred from the design: a node no event names stays idle. n8n's users
//!   report its two views disagreeing; this one can't, because it has nothing else to go on.
//! - **Which node an event lands on.** A gate event names its gate by the criterion's id, so it
//!   lands on `gate:<id>` (ran when allowed or warned, blocked when blocked or waiting on a
//!   person), and the self-check that ran it. The tools that decide that criterion ran with it. A
//!   `PreToolUse` decision with no gate of this harness is the work itself: an allowed edit means
//!   the work step ran; Synapse's write pause (`sy.pause`) stops the work step, blocked. A `Read`
//!   lands on the read node of its file.
//! - **Skipped.** Once the harness gate has run (a `Stop` event with a gate), a gate it never
//!   decided was skipped, and so was a tool that serves only skipped gates.
//! - **Which run is "last".** The harness's runs come newest first, by their last event; the first
//!   is the last run, and the rest are the picker's.
//!
//! What an event can hold is typed in the hub: ids, a path, a duration. No prompt, tool input or
//! file content can reach this view (LS8, LS12).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sy_harness::graph::{Graph, NodeKind};
use sy_session::stream::{GateRun, StreamEvent};

/// The gate id Synapse's own write pause records (`sy sessions hook pre-tool`).
pub const PAUSE_GATE: &str = "sy.pause";

/// What happened to a node in a run: Graph Node's run states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "LastRunNodeState")]
pub enum NodeRun {
    Ran,
    Skipped,
    Blocked,
}

/// How a run ended, so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "LastRunResult")]
pub enum RunResult {
    /// The harness gate ran and nothing is blocked.
    Passed,
    /// A gate, or Synapse's pause, stopped it.
    Blocked,
    /// The harness gate hasn't run yet.
    Unfinished,
}

/// A node one event touched, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "LastRunTouch")]
pub struct Touch {
    pub node: String,
    pub state: NodeRun,
}

/// One hook event, in order: a replay step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "LastRunStep")]
pub struct Step {
    #[ts(type = "number")]
    pub seq: u64,
    #[ts(type = "number")]
    pub at: u64,
    pub time: String,
    pub hook: String,
    pub tool: String,
    /// `allow`, `block`, `ask` or `warn`.
    pub outcome: String,
    pub gate: Option<String>,
    pub path: Option<String>,
    #[ts(type = "number | null")]
    pub ms: Option<u64>,
    /// The nodes it lands on, in the order they change.
    pub nodes: Vec<Touch>,
    /// What happened, in words: a node's title, a tool and its file, or the agent stopping.
    pub words: String,
}

/// One run in the picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "LastRunChoice")]
pub struct Choice {
    pub run: String,
    pub session: Option<String>,
    #[ts(type = "number")]
    pub from: u64,
    #[ts(type = "number")]
    pub to: u64,
    pub result: RunResult,
    pub events: u32,
}

/// One run laid onto the diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "LastRun")]
pub struct Run {
    pub run: String,
    pub session: Option<String>,
    #[ts(type = "number")]
    pub from: u64,
    #[ts(type = "number")]
    pub to: u64,
    pub result: RunResult,
    pub steps: Vec<Step>,
    /// Each node's state after the last step. A node not here is idle.
    pub states: BTreeMap<String, NodeRun>,
    /// The nodes the run skipped: in `states` too, shown once the replay reaches the end.
    pub skipped: Vec<String>,
    /// The node the run stopped at, when it was blocked.
    pub stopped_at: Option<String>,
}

/// The view: the harness's runs, newest first, and the one chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "LastRunView")]
pub struct View {
    pub harness: String,
    pub runs: Vec<Choice>,
    pub run: Option<Run>,
}

/// The view of `runs` (newest first, as `sy_hub::stream::gate_runs` gives them) on `g`, with run
/// `pick` chosen, else the last run.
pub fn view(g: &Graph, runs: &[GateRun], pick: Option<&str>) -> View {
    let laid: Vec<Run> = runs.iter().map(|r| lay(g, r)).collect();
    let choices = laid
        .iter()
        .map(|r| Choice {
            run: r.run.clone(),
            session: r.session.clone(),
            from: r.from,
            to: r.to,
            result: r.result,
            events: u32::try_from(r.steps.len()).unwrap_or(u32::MAX),
        })
        .collect();
    let run = match pick {
        Some(p) => laid.into_iter().find(|r| r.run == p),
        None => laid.into_iter().next(),
    };
    View {
        harness: g.harness.clone(),
        runs: choices,
        run,
    }
}

/// One run's events laid onto the graph's nodes.
pub fn lay(g: &Graph, r: &GateRun) -> Run {
    let steps: Vec<Step> = r.events.iter().filter_map(|e| step(g, e)).collect();
    let mut states: BTreeMap<String, NodeRun> = BTreeMap::new();
    let mut stopped_at = None;
    for s in &steps {
        for t in &s.nodes {
            states.insert(t.node.clone(), t.state);
            if t.state == NodeRun::Blocked {
                stopped_at = Some(t.node.clone());
            }
        }
    }
    // A node blocked once and passed later (fixed, then gated again) isn't where it stopped.
    if stopped_at
        .as_ref()
        .is_some_and(|n| states.get(n) != Some(&NodeRun::Blocked))
    {
        stopped_at = states
            .iter()
            .find(|(_, s)| **s == NodeRun::Blocked)
            .map(|(n, _)| n.clone());
    }
    let gated = steps.iter().any(|s| s.hook == "Stop" && s.gate.is_some());
    let mut skipped = Vec::new();
    if gated {
        let gates: Vec<&str> = g
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Gate && !states.contains_key(&n.id))
            .map(|n| n.id.as_str())
            .collect();
        let missed: BTreeSet<&str> = gates
            .iter()
            .filter_map(|id| id.strip_prefix("gate:"))
            .collect();
        skipped.extend(gates.iter().map(|s| (*s).to_owned()));
        for n in &g.nodes {
            if n.kind == NodeKind::Tool
                && !states.contains_key(&n.id)
                && !n.criteria.is_empty()
                && n.criteria.iter().all(|c| missed.contains(c.as_str()))
            {
                skipped.push(n.id.clone());
            }
        }
        for s in &skipped {
            states.insert(s.clone(), NodeRun::Skipped);
        }
    }
    let result = if states.values().any(|s| *s == NodeRun::Blocked) {
        RunResult::Blocked
    } else if gated {
        RunResult::Passed
    } else {
        RunResult::Unfinished
    };
    Run {
        run: r.run.clone(),
        session: r.session.clone(),
        from: r.from,
        to: r.to,
        result,
        steps,
        states,
        skipped,
        stopped_at: if result == RunResult::Blocked {
            stopped_at
        } else {
            None
        },
    }
}

fn step(g: &Graph, e: &StreamEvent) -> Option<Step> {
    let d = e.data.as_ref()?;
    let hook = d.get("hook")?.clone();
    let tool = d.get("tool").cloned().unwrap_or_default();
    let outcome = d.get("outcome").cloned().unwrap_or_default();
    let gate = d.get("gate").cloned();
    let path = d.get("path").cloned();
    let state = match outcome.as_str() {
        "block" | "ask" => NodeRun::Blocked,
        _ => NodeRun::Ran,
    };
    let mut nodes = Vec::new();
    let mut words = String::new();
    let gate_node = gate
        .as_ref()
        .map(|id| format!("gate:{id}"))
        .and_then(|id| g.node(&id));
    if let Some(n) = gate_node {
        let id = n.id.strip_prefix("gate:").unwrap_or(&n.id);
        if hook == "Stop" && g.node("step:self-check").is_some() {
            nodes.push(Touch {
                node: "step:self-check".to_owned(),
                state: NodeRun::Ran,
            });
        }
        // The tools that decide it ran with it; a gate waiting on a person ran no tool.
        if outcome != "ask" {
            for t in g
                .nodes
                .iter()
                .filter(|t| t.kind == NodeKind::Tool && t.criteria.iter().any(|c| c == id))
            {
                nodes.push(Touch {
                    node: t.id.clone(),
                    state: NodeRun::Ran,
                });
            }
        }
        nodes.push(Touch {
            node: n.id.clone(),
            state,
        });
        words = n.title.clone();
    } else if hook == "PreToolUse" {
        let read = (tool == "Read")
            .then(|| {
                path.as_ref().and_then(|p| {
                    g.nodes
                        .iter()
                        .find(|n| n.kind == NodeKind::Read && n.path.as_deref() == Some(p.as_str()))
                })
            })
            .flatten();
        let on = path.as_deref().map(|p| format!(" {p}")).unwrap_or_default();
        if let Some(n) = read {
            nodes.push(Touch {
                node: n.id.clone(),
                state,
            });
            words = format!("Read{on}");
        } else if g.node("step:work").is_some() {
            nodes.push(Touch {
                node: "step:work".to_owned(),
                state,
            });
            words = if gate.as_deref() == Some(PAUSE_GATE) {
                format!("Synapse paused {tool}{on}")
            } else {
                format!("{tool}{on}")
            };
        }
    } else if hook == "Stop" && gate.is_none() {
        words = "The agent stopped".to_owned();
    }
    if words.is_empty() {
        words = match &gate {
            Some(x) => format!("{hook} {tool}: gate {x}"),
            None => format!("{hook} {tool}"),
        };
    }
    Some(Step {
        seq: e.seq,
        at: e.at,
        time: e.time.clone(),
        hook,
        tool,
        outcome,
        gate,
        path,
        ms: d.get("ms").and_then(|m| m.parse().ok()),
        nodes,
        words,
    })
}

#[cfg(test)]
#[path = "last_run_tests.rs"]
mod tests;
