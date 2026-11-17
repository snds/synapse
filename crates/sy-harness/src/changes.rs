//! The change evaluator in the engine (plan 16 step 3b, D182–D190).
//!
//! A workspace's change ledger (`06-context/change-ledger.jsonl`, schema
//! `schemas/v1/change-effect.schema.json`) records each change's guess, test and window; this
//! module works out which changes are due and runs their tests, with no agent. It mirrors the
//! workspace's `09-tools/change-ledger.py`, so the two give the same verdict on the same row:
//!
//! - **Due (D185):** `window_days` passed since the change (or its latest probation), and with
//!   `fires`, `window_sessions` relevant sessions in the route log; a change that never fired is
//!   due at `window_days`, and any change at four times `window_days`.
//! - **route:** every `expect` skill loads, in order, and no `forbid` skill, through `sy-route`;
//!   with `exact`, nothing outside the expected skills' own load chains loads either.
//! - **repeat:** the rule-of-three log (`06-context/rule-of-three.jsonl`) has no row for the
//!   pattern after the change.
//! - **cost:** `session_floor` measured by the engine ([`floor`]), against the baseline. Only in a
//!   workspace without its own harness (`09-tools/workspace-harness.py`): there, the baseline was
//!   measured by that harness's formula, and comparing the two would raise false regressions.
//!   Every other metric, and any cost test where a harness exists, is probation that says so.
//! - **check:** never run here. A `check` test runs a workspace script, and the service runs only
//!   tools a person approved (D80, X2), so it's probation: "run by the workspace's own tool".
//! - **dead:** with `fires`, no routed turn in this device's route log reached those paths since
//!   the change. With no log, or one that starts after the change, the dead test is skipped and
//!   the evidence says so.
//!
//! Nothing here writes. The CLI appends verdicts when asked (`sy changes check --write`); the
//! service proposes them for review (D184: a regressed or dead change is an ask, never an undo).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde_json::{Value, json};
use sy_check::changes::CLOSING;

/// Where the ledger lives (D190).
pub const LEDGER: &str = "06-context/change-ledger.jsonl";
/// The rule-of-three log the repeat test reads.
pub const RULE3: &str = "06-context/rule-of-three.jsonl";
/// A workspace with its own evaluator: the service leaves its ledger to it.
pub const OWN_TOOL: &str = "09-tools/change-ledger.py";
/// A workspace with its own token harness: the engine doesn't measure its costs.
pub const OWN_HARNESS: &str = "09-tools/workspace-harness.py";
/// The files every session reads at start, as the engine measures them.
pub const FLOOR: [&str; 4] = [
    "AGENTS.md",
    "CLAUDE.md",
    "06-context/CRITICAL_FACTS.md",
    "04-preferences/user-preferences.md",
];
const DEFAULT_WINDOW_SESSIONS: i64 = 5;
const DEFAULT_MAX_INCREASE: i64 = 200;
const WINDOW_CAP: i64 = 4;
/// The most verdicts one proposal carries. A first import's rules all come due together (332 on
/// Sean's workspace); with the service's "no second proposal while one waits", a cap turns that
/// into reviews of this size, the ones that need the owner first.
pub const MAX_PER_PROPOSAL: usize = 25;

/// The engine's `session_floor`: a quarter of the bytes of the [`FLOOR`] files.
pub fn floor(root: &Path) -> i64 {
    FLOOR
        .iter()
        .map(|f| std::fs::metadata(root.join(f)).map_or(0, |m| m.len() as i64) / 4)
        .sum()
}

fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%SZ")
        .ok()
        .map(|n| n.and_utc())
}

/// `2026-11-05T15:12:21Z`.
pub fn stamp(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn read_jsonl(path: &Path) -> Vec<Value> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(Value::is_object)
        .collect()
}

/// This device's routed turns: `~/.config/snds-workspace/telemetry/routes/*.jsonl`.
pub fn route_log_dir(home: &Path) -> PathBuf {
    home.join(".config/snds-workspace/telemetry/routes")
}

/// Every routed turn in a route-log folder, oldest file first.
pub fn read_routes(dir: &Path) -> Vec<Value> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    files.sort();
    files
        .iter()
        .flat_map(|f| read_jsonl(f))
        .filter(|r| {
            r.get("ts")
                .and_then(Value::as_str)
                .and_then(parse_ts)
                .is_some()
        })
        .collect()
}

/// Relevant sessions for a change with `fires`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fires {
    /// False when there's no log, or it starts after the change was recorded.
    pub covered: bool,
    pub sessions: i64,
    pub log_from: Option<String>,
}

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn fire_stats(change: &Value, routes: &[Value]) -> Option<Fires> {
    let fires: BTreeSet<String> = strs(change.get("fires")).into_iter().collect();
    if fires.is_empty() {
        return None;
    }
    let since = change.get("ts").and_then(Value::as_str).and_then(parse_ts);
    let times: Vec<DateTime<Utc>> = routes
        .iter()
        .filter_map(|r| r.get("ts").and_then(Value::as_str).and_then(parse_ts))
        .collect();
    let Some(first) = times.iter().min().copied() else {
        return Some(Fires {
            covered: false,
            sessions: 0,
            log_from: None,
        });
    };
    let mut hits = BTreeSet::new();
    for r in routes {
        let t = r.get("ts").and_then(Value::as_str).and_then(parse_ts);
        let reached = strs(r.get("targets")).iter().any(|t| fires.contains(t));
        if let (Some(t), Some(s)) = (t, since)
            && t >= s
            && reached
        {
            let key = r
                .get("session")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .or_else(|| r.get("ts").and_then(Value::as_str))
                .unwrap_or_default();
            hits.insert(key.to_owned());
        }
    }
    Some(Fires {
        covered: since.is_some_and(|s| first <= s),
        sessions: hits.len() as i64,
        log_from: Some(stamp(first)),
    })
}

/// One change and what's known about it.
#[derive(Debug, Clone)]
pub struct State {
    pub change: Value,
    pub verdicts: Vec<Value>,
    pub closed: Option<String>,
    pub probations: usize,
    pub due_at: DateTime<Utc>,
    pub cap_at: DateTime<Utc>,
    pub fires: Option<Fires>,
}

impl State {
    pub fn id(&self) -> &str {
        self.change.get("id").and_then(Value::as_str).unwrap_or("")
    }
}

/// Every change in the ledger, in ledger order.
pub fn state(rows: &[Value], routes: &[Value]) -> Vec<State> {
    let mut order = Vec::new();
    let mut by_id: BTreeMap<String, State> = BTreeMap::new();
    for r in rows {
        let id = r
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        match r.get("kind").and_then(Value::as_str) {
            Some("change") if !by_id.contains_key(&id) => {
                order.push(id.clone());
                by_id.insert(
                    id,
                    State {
                        change: r.clone(),
                        verdicts: Vec::new(),
                        closed: None,
                        probations: 0,
                        due_at: Utc::now(),
                        cap_at: Utc::now(),
                        fires: None,
                    },
                );
            }
            Some("verdict") => {
                if let Some(s) = by_id.get_mut(&id) {
                    s.verdicts.push(r.clone());
                }
            }
            _ => {}
        }
    }
    order
        .into_iter()
        .filter_map(|id| by_id.remove(&id))
        .map(|mut s| {
            let v = |r: &Value| {
                r.get("verdict")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            s.closed = s
                .verdicts
                .iter()
                .rev()
                .map(v)
                .find(|x| CLOSING.contains(&x.as_str()));
            let probations: Vec<&Value> =
                s.verdicts.iter().filter(|r| v(r) == "probation").collect();
            s.probations = probations.len();
            let start_s = probations
                .last()
                .map(|r| r.get("ts").and_then(Value::as_str).unwrap_or(""))
                .unwrap_or_else(|| s.change.get("ts").and_then(Value::as_str).unwrap_or(""));
            let start = parse_ts(start_s).unwrap_or_else(Utc::now);
            let days = s
                .change
                .get("window_days")
                .and_then(Value::as_i64)
                .unwrap_or(14);
            s.due_at = start + Duration::days(days);
            s.cap_at = start + Duration::days(days * WINDOW_CAP);
            s.fires = fire_stats(&s.change, routes);
            s
        })
        .collect()
}

/// Whether a change is due a verdict now.
pub fn is_due(s: &State, now: DateTime<Utc>) -> bool {
    if s.closed.is_some() || s.due_at > now {
        return false;
    }
    let Some(f) = &s.fires else { return true };
    if !f.covered || f.sessions == 0 || s.cap_at <= now {
        return true;
    }
    let need = s
        .change
        .get("window_sessions")
        .and_then(Value::as_i64)
        .unwrap_or(DEFAULT_WINDOW_SESSIONS);
    f.sessions >= need
}

/// A verdict and its one line of evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub id: String,
    pub verdict: String,
    pub evidence: String,
    /// Regressed, dead, or a second probation: the owner decides (D184).
    pub needs_owner: bool,
}

fn route_test(test: &Value, root: &Path) -> (String, String) {
    let router = sy_route::Router::load(root);
    let utterance = test.get("utterance").and_then(Value::as_str).unwrap_or("");
    let load = router.load_set(utterance).load;
    let expect = strs(test.get("expect"));
    let forbid = strs(test.get("forbid"));
    let missing: Vec<&String> = expect.iter().filter(|s| !load.contains(s)).collect();
    let extra: Vec<&String> = forbid.iter().filter(|s| load.contains(s)).collect();
    if !missing.is_empty() || !extra.is_empty() {
        let mut bits = Vec::new();
        if !missing.is_empty() {
            bits.push(format!("missing {}", join(&missing)));
        }
        if !extra.is_empty() {
            bits.push(format!("loaded forbidden {}", join(&extra)));
        }
        return ("regressed".into(), bits.join("; "));
    }
    if test.get("exact").and_then(Value::as_bool) == Some(true) {
        let allowed: BTreeSet<String> = expect.iter().flat_map(|e| router.load_chain(e)).collect();
        let stray: Vec<&String> = load.iter().filter(|s| !allowed.contains(*s)).collect();
        if !stray.is_empty() {
            return (
                "regressed".into(),
                format!("also loaded {}, which it didn't ask for", join(&stray)),
            );
        }
    }
    let mut it = load.iter();
    if !expect.iter().all(|x| it.any(|y| y == x)) {
        return (
            "regressed".into(),
            format!("out of order: loaded {}", load.join(", ")),
        );
    }
    let shown = if load.is_empty() {
        "nothing".to_owned()
    } else {
        load.join(", ")
    };
    ("holds".into(), format!("loads {shown}"))
}

fn join(v: &[&String]) -> String {
    v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
}

fn repeat_test(test: &Value, change: &Value, root: &Path) -> (String, String) {
    let pattern = test.get("pattern").and_then(Value::as_str).unwrap_or("");
    let since = change.get("ts").and_then(Value::as_str).and_then(parse_ts);
    let hits: Vec<String> = read_jsonl(&root.join(RULE3))
        .iter()
        .filter(|r| r.get("pattern").and_then(Value::as_str) == Some(pattern))
        .filter(|r| {
            let t = r.get("ts").and_then(Value::as_str).and_then(parse_ts);
            matches!((t, since), (Some(t), Some(s)) if t > s)
        })
        .map(|r| {
            r.get("instance_ref")
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_owned()
        })
        .collect();
    if hits.is_empty() {
        return (
            "holds".into(),
            format!("pattern {pattern} has not come back"),
        );
    }
    let shown: Vec<&str> = hits.iter().take(3).map(String::as_str).collect();
    (
        "regressed".into(),
        format!(
            "pattern {pattern} came back {} time(s): {}",
            hits.len(),
            shown.join(", ")
        ),
    )
}

fn cost_test(test: &Value, change: &Value, root: &Path) -> (String, String) {
    let metric = test.get("metric").and_then(Value::as_str).unwrap_or("");
    if root.join(OWN_HARNESS).is_file() {
        return (
            "probation".into(),
            format!("{metric} is measured by the workspace's own harness; run its ledger tool"),
        );
    }
    if metric != "session_floor" {
        return (
            "probation".into(),
            format!("the engine measures only session_floor, not {metric}"),
        );
    }
    let Some(base) = change.get("baseline").and_then(Value::as_i64) else {
        return ("probation".into(), "the cost test has no baseline".into());
    };
    let now = floor(root);
    let allowed = test
        .get("max_increase")
        .and_then(Value::as_i64)
        .unwrap_or(DEFAULT_MAX_INCREASE);
    if now - base > allowed {
        return (
            "regressed".into(),
            format!(
                "session_floor grew {} tokens ({base} → {now}), more than {allowed}",
                now - base
            ),
        );
    }
    ("holds".into(), format!("session_floor {base} → {now}"))
}

fn apply_fires(s: &State, v: String, ev: String) -> (String, String) {
    let Some(f) = &s.fires else { return (v, ev) };
    if !f.covered {
        let why = match &f.log_from {
            None => "no route log on this device".to_owned(),
            Some(from) => format!("route log starts {}", &from[..10.min(from.len())]),
        };
        return (v, format!("{ev}; dead test skipped ({why})"));
    }
    let fires = strs(s.change.get("fires")).join(", ");
    let since = s.change.get("ts").and_then(Value::as_str).unwrap_or("");
    if f.sessions == 0 {
        return (
            "dead".into(),
            format!(
                "no routed turn on this device reached {fires} since {}",
                &since[..10.min(since.len())]
            ),
        );
    }
    let need = s
        .change
        .get("window_sessions")
        .and_then(Value::as_i64)
        .unwrap_or(DEFAULT_WINDOW_SESSIONS);
    if f.sessions < need && v == "holds" {
        return (
            "probation".into(),
            format!(
                "{ev}; only {} of {need} relevant sessions by the window's cap",
                f.sessions
            ),
        );
    }
    (
        v,
        format!("{ev}; {} relevant session(s) on this device", f.sessions),
    )
}

/// Runs one change's test, then the dead test and the session window.
pub fn evaluate(s: &State, root: &Path) -> Outcome {
    let test = s.change.get("test").cloned().unwrap_or(Value::Null);
    let (v, ev) = match test.get("type").and_then(Value::as_str) {
        Some("route") => route_test(&test, root),
        Some("repeat") => repeat_test(&test, &s.change, root),
        Some("cost") => cost_test(&test, &s.change, root),
        Some("check") => (
            "probation".into(),
            "a check test is run by the workspace's own tool, never unattended".into(),
        ),
        _ => (
            "probation".into(),
            "no test can prove this guess; the owner closes it".into(),
        ),
    };
    let (verdict, evidence) = apply_fires(s, v, ev);
    let needs_owner = verdict == "regressed"
        || verdict == "dead"
        || (verdict == "probation" && s.probations >= 1);
    let evidence: String = evidence.chars().take(200).collect();
    Outcome {
        id: s.id().to_owned(),
        verdict,
        evidence,
        needs_owner,
    }
}

/// The ledger's rows, read from a workspace.
pub fn load(root: &Path) -> Vec<Value> {
    read_jsonl(&root.join(LEDGER))
}

/// A verdict row for the ledger, by the engine's check (D186).
pub fn verdict_row(o: &Outcome, now: DateTime<Utc>, device: &str) -> Value {
    json!({
        "kind": "verdict", "id": o.id, "ts": stamp(now), "verdict": o.verdict,
        "evidence": o.evidence, "by": "check", "surface": "sy", "family": "sy", "device": device,
    })
}

/// The ledger's text with these verdicts appended, one line each.
pub fn appended(before: &str, rows: &[Value]) -> String {
    let mut out = before.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    for r in rows {
        out.push_str(&r.to_string());
        out.push('\n');
    }
    out
}

/// A change's verdict now, and whether the ledger already records it. A closing verdict in the
/// ledger (by the check or the owner) wins. Otherwise the evaluator runs now, and its verdict is
/// for the caller to record beside what it decides (session rules, L3.8). A workspace with its own
/// evaluator is never run here: only what its ledger records counts, and none when it records
/// nothing.
pub fn judge(s: &State, root: &Path) -> Option<(Outcome, bool)> {
    let recorded = |v: &Value| Outcome {
        id: s.id().to_owned(),
        verdict: v
            .get("verdict")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        evidence: v
            .get("evidence")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        needs_owner: false,
    };
    if let Some(closed) = &s.closed {
        let v = s
            .verdicts
            .iter()
            .rev()
            .find(|v| v.get("verdict").and_then(Value::as_str) == Some(closed))?;
        return Some((recorded(v), true));
    }
    if root.join(OWN_TOOL).is_file() {
        return s.verdicts.last().map(|v| (recorded(v), true));
    }
    Some((evaluate(s, root), false))
}

/// The ledger's change for a proposal that appends `rows`, or none when there are none.
pub fn ledger_change(root: &Path, rows: &[Value]) -> Option<sy_write::Change> {
    if rows.is_empty() {
        return None;
    }
    let before = std::fs::read(root.join(LEDGER)).unwrap_or_default();
    let after = appended(&String::from_utf8_lossy(&before), rows);
    Some(sy_write::Change::new(LEDGER, before, after.into_bytes()))
}

/// The service's proposal for the due changes: their verdicts appended to the ledger, for the
/// owner to accept. None when nothing is due, or the workspace evaluates its own ledger.
pub fn propose(
    root: &Path,
    routes: &[Value],
    now: DateTime<Utc>,
    device: &str,
) -> Option<(sy_write::Proposal, Vec<Outcome>)> {
    if root.join(OWN_TOOL).is_file() {
        return None;
    }
    let rows = load(root);
    let due: Vec<State> = state(&rows, routes)
        .into_iter()
        .filter(|s| is_due(s, now))
        .collect();
    if due.is_empty() {
        return None;
    }
    let mut outcomes: Vec<Outcome> = due.iter().map(|s| evaluate(s, root)).collect();
    let total = outcomes.len();
    // The owner's decisions first, then ledger order; the rest wait for the next proposal.
    outcomes.sort_by_key(|o| !o.needs_owner);
    outcomes.truncate(MAX_PER_PROPOSAL);
    let later = total - outcomes.len();
    let before = std::fs::read(root.join(LEDGER)).unwrap_or_default();
    let vrows: Vec<Value> = outcomes
        .iter()
        .map(|o| verdict_row(o, now, device))
        .collect();
    let after = appended(&String::from_utf8_lossy(&before), &vrows);
    let owner: Vec<&str> = outcomes
        .iter()
        .filter(|o| o.needs_owner)
        .map(|o| o.id.as_str())
        .collect();
    let mut why = if owner.is_empty() {
        format!(
            "{} change(s) reached the end of their window (plan 16)",
            outcomes.len()
        )
    } else {
        format!(
            "{} change(s) reached the end of their window (plan 16); {} need your decision: {}",
            outcomes.len(),
            owner.len(),
            owner.join(", ")
        )
    };
    if later > 0 {
        why.push_str(&format!(
            "; {later} more are due and follow in later proposals, {MAX_PER_PROPOSAL} at a time"
        ));
    }
    Some((
        sy_write::Proposal {
            title: format!("Record {} change verdict(s) in {LEDGER}", outcomes.len()),
            why,
            changes: vec![sy_write::Change::new(LEDGER, before, after.into_bytes())],
        },
        outcomes,
    ))
}

/// The oldest commit that added each path, from one pass over the source's history:
/// `path -> (sha, commit time)`. Empty when the source isn't a git repository.
pub fn added_commits(source: &Path) -> BTreeMap<String, (String, String)> {
    let mut out = BTreeMap::new();
    let Ok(o) = std::process::Command::new("git")
        .arg("-C")
        .arg(source)
        .args([
            "log",
            "--diff-filter=A",
            "--no-renames",
            "--format=>%H %cI",
            "--name-only",
        ])
        .output()
    else {
        return out;
    };
    if !o.status.success() {
        return out;
    }
    let mut cur: Option<(String, String)> = None;
    // Newest first, so a later line (an older commit) overwrites: the oldest add wins.
    for line in String::from_utf8_lossy(&o.stdout).lines() {
        if let Some(rest) = line.strip_prefix('>') {
            let mut it = rest.splitn(2, ' ');
            cur = Some((
                it.next().unwrap_or("").to_owned(),
                it.next().unwrap_or("").to_owned(),
            ));
        } else if !line.is_empty()
            && let Some(c) = &cur
        {
            out.insert(line.to_owned(), c.clone());
        }
    }
    out
}

fn slug(prefix: &str, name: &str) -> String {
    let mut s = String::from(prefix);
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            s.push(ch);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    let s: String = s.trim_end_matches('-').chars().take(64).collect();
    s.trim_end_matches('-').to_owned()
}

/// The files of a workspace: git's tracked files, or a walk when it isn't a repository.
fn files(root: &Path) -> Vec<String> {
    if let Some(t) = sy_check::git_tracked(root) {
        return t;
    }
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

/// What importing a workspace's existing rules adds to its ledger (plan 16 §6, D188).
#[derive(Debug, Clone, Default)]
pub struct Imported {
    /// Change rows, one per routable skill and per check tool, not already in the ledger.
    pub changes: Vec<Value>,
    /// Probation verdicts for skills this device's route log covers and never reached.
    pub probation: Vec<Value>,
    /// How many rows the source's git history dated.
    pub dated: usize,
}

/// Rows for the rules an imported workspace already has. Every rule starts unproven: the test is
/// `none`, the guess says none was recorded, and the window starts now, at the import, so no
/// retire proposal comes before a full window of the owner's own use. The commit that added the
/// rule, from `source`'s history, is its `ref`. A skill that the route log covers and never
/// reached is put on probation at once, never dead (a first import can't tell "never needed"
/// from "needed rarely").
pub fn import_rows(
    source: &Path,
    dest: &Path,
    existing: &[Value],
    routes: &[Value],
    now: DateTime<Utc>,
) -> Imported {
    let known: BTreeSet<String> = existing
        .iter()
        .filter(|r| r.get("kind").and_then(Value::as_str) == Some("change"))
        .filter_map(|r| r.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    let added = added_commits(source);
    let ts = stamp(now);
    let first_route = routes
        .iter()
        .filter_map(|r| r.get("ts").and_then(Value::as_str).and_then(parse_ts))
        .min();
    let reached: BTreeSet<String> = routes.iter().flat_map(|r| strs(r.get("targets"))).collect();
    let mut out = Imported::default();
    let mut seen = known;
    let mut push = |id: String, path: &str, class: &str, fires: bool, out: &mut Imported| {
        if !seen.insert(id.clone()) {
            return;
        }
        let (refr, note) = match added.get(path) {
            Some((sha, when)) => {
                out.dated += 1;
                (
                    sha.clone(),
                    format!(
                        "imported; added in {} on {}; no guess was recorded",
                        &sha[..7.min(sha.len())],
                        &when[..10.min(when.len())]
                    ),
                )
            }
            None => (
                path.to_owned(),
                "imported; no git history; no guess was recorded".to_owned(),
            ),
        };
        let mut row = json!({
            "kind": "change", "id": id, "ts": ts, "ref": refr, "class": class,
            "guess": "No guess was recorded: this rule was in place before the ledger, so it starts unproven.",
            "test": {"type": "none"}, "window_days": 14,
            "surface": "sy", "family": "sy", "device": "import", "note": note,
        });
        if fires {
            row["fires"] = json!([path]);
            if first_route.is_some_and(|f| f <= now) && !reached.contains(path) {
                let from = first_route.map(stamp).unwrap_or_default();
                out.probation.push(json!({
                    "kind": "verdict", "id": row["id"], "ts": ts, "verdict": "probation",
                    "evidence": format!("never reached in this device's route log (from {}) before the import; on probation, never retired in the first window", &from[..10.min(from.len())]),
                    "by": "check", "surface": "sy", "family": "sy", "device": "import",
                }));
            }
        }
        out.changes.push(row);
    };
    let router = sy_route::Router::load(dest);
    for s in router.skill_views() {
        if s.triggers.is_empty() {
            continue;
        }
        let class = match s.tier.as_deref() {
            Some("hub") | Some("foundation") => "hub",
            Some("spoke") => "spoke",
            _ => "route",
        };
        push(slug("imported-", &s.name), &s.path, class, true, &mut out);
    }
    for f in files(dest) {
        let manifest = f.ends_with(".tool.json") || f == "tool.json" || f.ends_with("/tool.json");
        if !manifest {
            continue;
        }
        let stem = f
            .trim_end_matches(".json")
            .trim_end_matches(".tool")
            .trim_end_matches("/tool");
        let name = stem.rsplit('/').next().unwrap_or(stem);
        push(
            slug("imported-tool-", name),
            &f,
            "detector",
            false,
            &mut out,
        );
    }
    out
}

/// Plan 05 metrics 22 and 23 (D189), from a ledger. Tracked, not gated, until a baseline exists.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Stats {
    /// Changes in the ledger.
    pub changes: usize,
    /// Changes with a closing verdict (holds, regressed or dead).
    pub closed: usize,
    pub holds: usize,
    pub regressed: usize,
    pub dead: usize,
    /// Changes whose latest verdict is probation.
    pub probation: usize,
    /// Metric 22, change yield: holds ÷ closed. None until something has closed.
    pub change_yield: Option<f64>,
    /// Metric 23, dead-rule share: (dead + imported rules put on probation as never fired) ÷
    /// changes. None for an empty ledger.
    pub dead_share: Option<f64>,
}

/// Counts the ledger's latest verdicts into metrics 22 and 23.
pub fn stats(rows: &[Value]) -> Stats {
    let states = state(rows, &[]);
    let latest = |s: &State| {
        s.verdicts
            .last()
            .and_then(|v| v.get("verdict"))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let count = |v: &str| {
        states
            .iter()
            .filter(|s| s.closed.as_deref() == Some(v))
            .count()
    };
    let (holds, regressed, dead) = (count("holds"), count("regressed"), count("dead"));
    let closed = holds + regressed + dead;
    let probation = states
        .iter()
        .filter(|s| latest(s).as_deref() == Some("probation"))
        .count();
    let never_fired = states
        .iter()
        .filter(|s| s.closed.is_none())
        .filter(|s| {
            s.verdicts.iter().any(|v| {
                v.get("verdict").and_then(Value::as_str) == Some("probation")
                    && v.get("evidence")
                        .and_then(Value::as_str)
                        .is_some_and(|e| e.starts_with("never reached"))
            })
        })
        .count();
    let n = states.len();
    Stats {
        changes: n,
        closed,
        holds,
        regressed,
        dead,
        probation,
        change_yield: (closed > 0).then(|| holds as f64 / closed as f64),
        dead_share: (n > 0).then(|| (dead + never_fired) as f64 / n as f64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("06-context")).unwrap();
        d
    }

    fn change(id: &str, test: Value, extra: Value) -> Value {
        let mut c = json!({"kind":"change","id":id,"ts":"2026-10-01T00:00:00Z","ref":"x","class":"route",
            "guess":"If I add this, the next agent does y.","test":test,"window_days":14,
            "surface":"s","family":"f","device":"d"});
        if let (Some(o), Some(e)) = (c.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                o.insert(k.clone(), v.clone());
            }
        }
        c
    }

    fn at(s: &str) -> DateTime<Utc> {
        parse_ts(s).unwrap()
    }

    #[test]
    fn due_after_the_window_and_not_before() {
        let rows = vec![change("a", json!({"type":"none"}), json!({}))];
        let s = &state(&rows, &[])[0];
        assert!(!is_due(s, at("2026-10-10T00:00:00Z")));
        assert!(is_due(s, at("2026-10-16T00:00:00Z")));
    }

    #[test]
    fn a_closing_verdict_ends_it_and_probation_extends_it() {
        let mut rows = vec![change("a", json!({"type":"none"}), json!({}))];
        rows.push(
            json!({"kind":"verdict","id":"a","ts":"2026-10-16T00:00:00Z","verdict":"probation"}),
        );
        let s = &state(&rows, &[])[0];
        assert!(!is_due(s, at("2026-10-20T00:00:00Z")));
        assert!(is_due(s, at("2026-10-31T00:00:00Z")));
        rows.push(json!({"kind":"verdict","id":"a","ts":"2026-10-31T00:00:00Z","verdict":"holds"}));
        assert!(!is_due(&state(&rows, &[])[0], at("2026-12-31T00:00:00Z")));
    }

    #[test]
    fn check_tests_never_run_and_a_second_probation_needs_the_owner() {
        let d = ws();
        let mut rows = vec![change(
            "a",
            json!({"type":"check","tool":"09-tools/x.py"}),
            json!({}),
        )];
        let o = evaluate(&state(&rows, &[])[0], d.path());
        assert_eq!((o.verdict.as_str(), o.needs_owner), ("probation", false));
        rows.push(
            json!({"kind":"verdict","id":"a","ts":"2026-10-16T00:00:00Z","verdict":"probation"}),
        );
        assert!(evaluate(&state(&rows, &[])[0], d.path()).needs_owner);
    }

    #[test]
    fn repeat_regresses_when_the_pattern_comes_back() {
        let d = ws();
        let rows = vec![change(
            "a",
            json!({"type":"repeat","pattern":"gap"}),
            json!({}),
        )];
        assert_eq!(evaluate(&state(&rows, &[])[0], d.path()).verdict, "holds");
        std::fs::write(
            d.path().join(RULE3),
            "{\"ts\":\"2026-10-03T00:00:00Z\",\"pattern\":\"gap\",\"instance_ref\":\"a.md\"}\n",
        )
        .unwrap();
        let o = evaluate(&state(&rows, &[])[0], d.path());
        assert_eq!(o.verdict, "regressed");
        assert!(o.needs_owner);
    }

    #[test]
    fn cost_uses_the_engine_floor_unless_the_workspace_has_a_harness() {
        let d = ws();
        std::fs::write(d.path().join("AGENTS.md"), "x".repeat(4000)).unwrap();
        let t = json!({"type":"cost","metric":"session_floor","max_increase":100});
        let rows = vec![change("a", t.clone(), json!({"baseline": 1000}))];
        assert_eq!(evaluate(&state(&rows, &[])[0], d.path()).verdict, "holds");
        let rows = vec![change("a", t, json!({"baseline": 800}))];
        assert_eq!(
            evaluate(&state(&rows, &[])[0], d.path()).verdict,
            "regressed"
        );
        std::fs::create_dir_all(d.path().join("09-tools")).unwrap();
        std::fs::write(d.path().join(OWN_HARNESS), "").unwrap();
        assert_eq!(
            evaluate(&state(&rows, &[])[0], d.path()).verdict,
            "probation"
        );
    }

    #[test]
    fn dead_when_nothing_reached_the_change_and_skipped_without_a_log() {
        let d = ws();
        let rows = vec![change(
            "a",
            json!({"type":"none"}),
            json!({"fires":["03-skills/x/SKILL.md"]}),
        )];
        let old =
            json!({"ts":"2026-09-01T00:00:00Z","session":"s0","targets":["03-skills/y/SKILL.md"]});
        let o = evaluate(&state(&rows, std::slice::from_ref(&old))[0], d.path());
        assert_eq!((o.verdict.as_str(), o.needs_owner), ("dead", true));
        let o = evaluate(&state(&rows, &[])[0], d.path());
        assert!(o.evidence.contains("dead test skipped"));
        let hit = |t: &str, s: &str| json!({"ts":t,"session":s,"targets":["03-skills/x/SKILL.md"]});
        let routes = vec![old, hit("2026-10-02T00:00:00Z", "s1")];
        let s = &state(&rows, &routes)[0];
        assert!(
            !is_due(s, at("2026-10-20T00:00:00Z")),
            "one of five sessions waits"
        );
        assert!(is_due(s, at("2026-11-27T00:00:00Z")), "due at the cap");
    }

    #[test]
    fn the_service_proposes_verdicts_and_leaves_a_workspace_with_its_own_tool_alone() {
        let d = ws();
        let line = change(
            "gap-fix",
            json!({"type":"repeat","pattern":"gap"}),
            json!({}),
        )
        .to_string();
        std::fs::write(d.path().join(LEDGER), format!("{line}\n")).unwrap();
        let now = at("2026-10-20T00:00:00Z");
        let (p, outs) = propose(d.path(), &[], now, "mbp").expect("one change is due");
        assert_eq!(outs.len(), 1);
        let after = String::from_utf8(p.changes[0].after.clone()).unwrap();
        let last: Value = serde_json::from_str(after.lines().last().unwrap()).unwrap();
        assert_eq!(last["by"], "check");
        assert_eq!(last["verdict"], "holds");
        let schemas = sy_model::schema::Schemas::load().unwrap();
        assert!(
            sy_check::changes::problems(&after, &schemas).is_empty(),
            "the verdict fits the schema: {:?}",
            sy_check::changes::problems(&after, &schemas)
        );
        std::fs::create_dir_all(d.path().join("09-tools")).unwrap();
        std::fs::write(d.path().join(OWN_TOOL), "").unwrap();
        assert!(propose(d.path(), &[], now, "mbp").is_none());
    }

    fn git(dir: &Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    fn imported_ws() -> tempfile::TempDir {
        let d = ws();
        let r = d.path();
        std::fs::create_dir_all(r.join("03-skills/palette")).unwrap();
        std::fs::create_dir_all(r.join("03-skills/quiet")).unwrap();
        std::fs::create_dir_all(r.join("09-tools")).unwrap();
        std::fs::write(
            r.join("03-skills/palette/SKILL.md"),
            "---\nname: palette\n---\n",
        )
        .unwrap();
        std::fs::write(
            r.join("03-skills/quiet/SKILL.md"),
            "---\nname: quiet\n---\n",
        )
        .unwrap();
        std::fs::write(r.join("09-tools/lint.tool.json"), "{}").unwrap();
        std::fs::write(
            r.join("03-skills/skills.registry.json"),
            r#"{"skills":{"palette":{"path":"03-skills/palette/SKILL.md","triggers":["dark-mode palette"],"tier":"spoke"},
                "quiet":{"path":"03-skills/quiet/SKILL.md","triggers":["quiet thing"],"tier":"hub"},
                "untriggered":{"path":"03-skills/untriggered/SKILL.md"}}}"#,
        )
        .unwrap();
        git(r, &["init", "-q"]);
        git(r, &["add", "-A"]);
        git(r, &["commit", "-q", "-m", "first"]);
        d
    }

    #[test]
    fn import_records_each_rule_unproven_dated_by_git() {
        let d = imported_ws();
        let now = at("2026-11-06T00:00:00Z");
        let out = import_rows(d.path(), d.path(), &[], &[], now);
        let ids: Vec<&str> = out
            .changes
            .iter()
            .map(|r| r["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            ["imported-palette", "imported-quiet", "imported-tool-lint"]
        );
        assert_eq!(out.dated, 3);
        let palette = &out.changes[0];
        assert_eq!(palette["test"]["type"], "none");
        assert_eq!(
            palette["ts"], "2026-11-06T00:00:00Z",
            "the window starts at the import"
        );
        assert_eq!(
            palette["ref"].as_str().unwrap().len(),
            40,
            "the commit that added it"
        );
        assert_eq!(palette["fires"], json!(["03-skills/palette/SKILL.md"]));
        assert_eq!(out.changes[1]["class"], "hub");
        assert_eq!(out.changes[2]["class"], "detector");
        assert!(out.changes[2].get("fires").is_none());
        assert!(out.probation.is_empty(), "no route log, no claim");
        let schemas = sy_model::schema::Schemas::load().unwrap();
        let text = appended("", &out.changes);
        assert!(
            sy_check::changes::problems(&text, &schemas).is_empty(),
            "{:?}",
            sy_check::changes::problems(&text, &schemas)
        );
    }

    #[test]
    fn import_is_idempotent_and_never_fired_rules_go_on_probation() {
        let d = imported_ws();
        let now = at("2026-11-06T00:00:00Z");
        let routes = vec![json!({"ts":"2026-10-01T00:00:00Z","session":"s1",
            "targets":["03-skills/palette/SKILL.md"]})];
        let first = import_rows(d.path(), d.path(), &[], &routes, now);
        let ids: Vec<&str> = first
            .probation
            .iter()
            .map(|r| r["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            ["imported-quiet"],
            "only the skill the log never reached"
        );
        let mut ledger = first.changes.clone();
        ledger.extend(first.probation.clone());
        let schemas = sy_model::schema::Schemas::load().unwrap();
        assert!(sy_check::changes::problems(&appended("", &ledger), &schemas).is_empty());
        let again = import_rows(d.path(), d.path(), &ledger, &routes, now);
        assert!(
            again.changes.is_empty() && again.probation.is_empty(),
            "a second import adds nothing"
        );
        let s = state(&ledger, &routes);
        let quiet = s.iter().find(|s| s.id() == "imported-quiet").unwrap();
        assert!(
            !is_due(quiet, at("2026-11-10T00:00:00Z")),
            "no verdict inside the first window"
        );
        assert_eq!(
            evaluate(quiet, d.path()).verdict,
            "dead",
            "dead only once its own window ends"
        );
    }

    #[test]
    fn import_without_git_uses_the_path() {
        let d = ws();
        std::fs::create_dir_all(d.path().join("09-tools")).unwrap();
        std::fs::write(d.path().join("09-tools/tool.json"), "{}").unwrap();
        let out = import_rows(d.path(), d.path(), &[], &[], at("2026-11-06T00:00:00Z"));
        assert_eq!(out.dated, 0);
        assert_eq!(out.changes[0]["ref"], "09-tools/tool.json");
        assert_eq!(out.changes[0]["id"], "imported-tool-09-tools");
    }

    #[test]
    fn exact_catches_a_skill_it_didnt_ask_for() {
        let d = ws();
        std::fs::create_dir_all(d.path().join("03-skills")).unwrap();
        std::fs::write(
            d.path().join("03-skills/skills.registry.json"),
            r#"{"skills":{"palette":{"triggers":["palette"]},"thief":{"triggers":["dark-mode palette"]},
                "base":{"triggers":["zzz"]}},"load_chains":{"palette":["base","palette"]}}"#,
        )
        .unwrap();
        let t = |exact: bool| json!({"type":"route","utterance":"dark-mode palette","expect":["palette"],"exact":exact});
        let rows = vec![change("route-palette", t(false), json!({}))];
        assert_eq!(evaluate(&state(&rows, &[])[0], d.path()).verdict, "holds");
        let rows = vec![change("route-palette", t(true), json!({}))];
        let o = evaluate(&state(&rows, &[])[0], d.path());
        assert_eq!(o.verdict, "regressed", "{}", o.evidence);
        assert!(
            o.evidence.contains("thief") && !o.evidence.contains("base"),
            "{}",
            o.evidence
        );
    }

    #[test]
    fn stats_count_yield_and_dead_share() {
        let v = |id: &str, verdict: &str, ev: &str| json!({"kind":"verdict","id":id,"ts":"2026-10-20T00:00:00Z","verdict":verdict,"evidence":ev});
        let mut rows: Vec<Value> = ["aa", "bb", "cc", "dd", "ee"]
            .iter()
            .map(|id| change(id, json!({"type":"none"}), json!({})))
            .collect();
        rows.push(v("aa", "holds", "x"));
        rows.push(v("bb", "holds", "x"));
        rows.push(v("cc", "dead", "x"));
        rows.push(v(
            "dd",
            "probation",
            "never reached in this device's route log",
        ));
        let s = stats(&rows);
        assert_eq!(
            (s.changes, s.closed, s.holds, s.dead, s.probation),
            (5, 3, 2, 1, 1)
        );
        assert_eq!(s.change_yield, Some(2.0 / 3.0));
        assert_eq!(s.dead_share, Some(2.0 / 5.0));
        assert_eq!(stats(&[]).change_yield, None);
    }

    #[test]
    fn a_big_batch_is_capped_with_the_owners_decisions_first() {
        let d = ws();
        let mut lines = String::new();
        for n in 0..30 {
            // Every fifth change's pattern comes back, so it regresses and needs the owner.
            let pattern = if n % 5 == 4 { "gap" } else { "other" };
            lines.push_str(
                &change(
                    &format!("c-{n:02}"),
                    json!({"type":"repeat","pattern":pattern}),
                    json!({}),
                )
                .to_string(),
            );
            lines.push('\n');
        }
        std::fs::write(d.path().join(LEDGER), lines).unwrap();
        std::fs::write(
            d.path().join(RULE3),
            "{\"ts\":\"2026-10-03T00:00:00Z\",\"pattern\":\"gap\",\"instance_ref\":\"a.md\"}\n",
        )
        .unwrap();
        let (p, outs) = propose(d.path(), &[], at("2026-10-20T00:00:00Z"), "mbp").unwrap();
        assert_eq!(outs.len(), MAX_PER_PROPOSAL);
        assert!(
            outs[..6].iter().all(|o| o.needs_owner),
            "the six regressions come first"
        );
        assert!(p.why.contains("5 more are due"), "{}", p.why);
        let after = String::from_utf8(p.changes[0].after.clone()).unwrap();
        assert_eq!(after.lines().count(), 30 + MAX_PER_PROPOSAL);
    }

    #[test]
    fn judge_prefers_the_recorded_verdict_and_runs_the_test_otherwise() {
        let d = ws();
        let mut rows = vec![change(
            "a",
            json!({"type":"repeat","pattern":"gap"}),
            json!({}),
        )];
        let (o, recorded) = judge(&state(&rows, &[])[0], d.path()).unwrap();
        assert_eq!((o.verdict.as_str(), recorded), ("holds", false));
        rows.push(
            json!({"kind":"verdict","id":"a","ts":"2026-10-16T00:00:00Z","verdict":"dead",
            "evidence":"never fired","by":"owner"}),
        );
        let (o, recorded) = judge(&state(&rows, &[])[0], d.path()).unwrap();
        assert_eq!(
            (o.verdict.as_str(), o.evidence.as_str(), recorded),
            ("dead", "never fired", true)
        );
        // A workspace with its own evaluator: only what its ledger records.
        std::fs::create_dir_all(d.path().join("09-tools")).unwrap();
        std::fs::write(d.path().join(OWN_TOOL), "").unwrap();
        assert!(judge(&state(&rows[..1], &[])[0], d.path()).is_none());
    }

    #[test]
    fn ledger_change_appends_and_keeps_what_was_there() {
        let d = ws();
        assert!(ledger_change(d.path(), &[]).is_none());
        std::fs::write(d.path().join(LEDGER), "{\"kind\":\"change\"}").unwrap();
        let c = ledger_change(d.path(), &[json!({"kind":"verdict"})]).unwrap();
        assert_eq!(
            String::from_utf8(c.after).unwrap(),
            "{\"kind\":\"change\"}\n{\"kind\":\"verdict\"}\n"
        );
    }
}
