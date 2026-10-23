//! Review context for harness changes (plan 12 §3, items 3–4; D136): what a reviewer needs beside
//! the diff of a `harnesses/<id>.json`, which the router's review context can't read.
//!
//! - **What changes:** criteria added, retired or changed (level, statement, check, threshold,
//!   supply), and the version.
//! - **Whether it relaxes the gate:** a `must` or `must-not` retired or made a `should`, a measured
//!   check handed to a judge, a person or nobody. Thresholds are listed, not judged: whether a
//!   higher number is looser depends on the check.
//! - **Runs it would change:** each recent run of this harness whose evidence is still there,
//!   replayed against the changed harness without saving anything, and the ones whose verdict
//!   would differ.
//!
//! [`merge`] adds these parts to the router's context, so every proposal flow shows them.

use std::path::Path;

use sy_route::review::{Edit, Part, ReviewContext};

use crate::gate::{self, Approvals, Gate, Runs, WORKSPACE_HARNESSES};
use crate::model::{Check, Criterion, Harness, Level};
use crate::resolve::Workspace;

/// Runs replayed per change.
const REPLAY: usize = 20;
/// Items per part.
const CAP: usize = 8;

fn level(l: Level) -> &'static str {
    match l {
        Level::Must => "must",
        Level::MustNot => "must-not",
        Level::Should => "should",
    }
}

fn check_words(c: &Check) -> String {
    match c {
        Check::Measured { check, threshold } => match threshold {
            Some(t) => format!("measured `{check}` at {t}"),
            None => format!("measured `{check}`"),
        },
        Check::Judged { calibration, .. } => {
            format!("a judge ({:?})", calibration.status).to_lowercase()
        }
        Check::Person { who } => format!("the {who}"),
        Check::Unbound { .. } => "unbound".to_owned(),
    }
}

fn binding(l: Level) -> bool {
    l != Level::Should
}

/// What one criterion's change does, and whether it relaxes the gate.
fn criterion_change(b: &Criterion, a: &Criterion) -> (Vec<String>, Vec<String>) {
    let mut what = Vec::new();
    let mut relax = Vec::new();
    if b.level != a.level {
        what.push(format!("{}: {} → {}", a.id, level(b.level), level(a.level)));
        if binding(b.level) && !binding(a.level) {
            relax.push(format!(
                "{} no longer fails the run: {} → should",
                a.id,
                level(b.level)
            ));
        }
    }
    if b.statement != a.statement {
        what.push(format!(
            "{}: the statement now reads “{}”",
            a.id, a.statement
        ));
    }
    if b.check != a.check {
        what.push(format!(
            "{}: {} → {}",
            a.id,
            check_words(&b.check),
            check_words(&a.check)
        ));
        let measured = |c: &Check| matches!(c, Check::Measured { .. });
        if measured(&b.check) && !measured(&a.check) && binding(a.level) {
            relax.push(format!(
                "{} is no longer measured: {} decides it now",
                a.id,
                check_words(&a.check)
            ));
        }
    }
    if b.supply != a.supply {
        what.push(format!(
            "{}: its supply changes ({} selectors → {})",
            a.id,
            b.supply.len(),
            a.supply.len()
        ));
    }
    if b.evidence != a.evidence {
        what.push(format!(
            "{}: its evidence changes ({} → {})",
            a.id,
            b.evidence.join(", "),
            a.evidence.join(", ")
        ));
    }
    (what, relax)
}

/// The harness a change starts from: the file's own before, else the library's.
fn before_of(id: &str, before: &[u8]) -> Option<Harness> {
    if before.is_empty() {
        crate::library::harnesses()
            .ok()?
            .into_iter()
            .find(|h| h.id == id)
    } else {
        Harness::parse(&String::from_utf8_lossy(before)).ok()
    }
}

/// The parts for every harness file among `edits`, and the one-line reason; `None` when no edit
/// is a harness.
pub fn context(
    ws: &Workspace,
    runs: &Runs,
    edits: &[Edit],
    now: &str,
) -> Option<(String, Vec<Part>)> {
    let mut parts = Vec::new();
    let mut reasons = Vec::new();
    for e in edits {
        let Some(id) = e
            .path
            .strip_prefix(&format!("{WORKSPACE_HARNESSES}/"))
            .and_then(|n| n.strip_suffix(".json"))
            .filter(|n| !n.contains('/'))
        else {
            continue;
        };
        let after = match Harness::parse(&String::from_utf8_lossy(e.after)) {
            Ok(h) => h,
            Err(err) => {
                parts.push(Part {
                    title: format!("Harness {id}"),
                    items: vec![format!("the new file isn't a valid harness: {err}")],
                });
                reasons.push(format!("{id} wouldn't parse"));
                continue;
            }
        };
        let before = before_of(id, e.before);
        let mut what = Vec::new();
        let mut relax = Vec::new();
        match &before {
            None => what.push(format!("a new harness, v{}", after.version)),
            Some(b) => {
                what.push(format!(
                    "v{} → v{}{}",
                    b.version,
                    after.version,
                    if e.before.is_empty() {
                        " (the workspace's own copy, seeded from the library)"
                    } else {
                        ""
                    }
                ));
                for a in &after.criteria {
                    match b.criteria.iter().find(|x| x.id == a.id) {
                        None => what.push(format!(
                            "{} added: {} {}",
                            a.id,
                            level(a.level),
                            a.statement
                        )),
                        Some(bc) => {
                            let (w, r) = criterion_change(bc, a);
                            what.extend(w);
                            relax.extend(r);
                        }
                    }
                }
                for bc in b
                    .criteria
                    .iter()
                    .filter(|x| after.criteria.iter().all(|a| a.id != x.id))
                {
                    what.push(format!("{} retired: {}", bc.id, bc.statement));
                    if binding(bc.level) {
                        relax.push(format!("{} ({}) no longer applies", bc.id, level(bc.level)));
                    }
                }
                if b.policy != after.policy {
                    what.push(format!(
                        "the policy changes: retry cap {} → {}",
                        b.policy.retry_cap, after.policy.retry_cap
                    ));
                    if after.policy.retry_cap > b.policy.retry_cap {
                        relax.push(format!(
                            "more retries before a person is asked: {} → {}",
                            b.policy.retry_cap, after.policy.retry_cap
                        ));
                    }
                }
            }
        }
        what.truncate(CAP);
        parts.push(Part {
            title: format!("Harness {id}: what changes"),
            items: what,
        });
        if !relax.is_empty() {
            relax.truncate(CAP);
            parts.push(Part {
                title: format!("Harness {id}: where it relaxes the gate"),
                items: relax.clone(),
            });
        }

        // Replay recent runs whose evidence is still here, without saving anything.
        let mut recent: Vec<_> = runs
            .list()
            .into_iter()
            .filter(|r| r.harness == id && !r.attempts.is_empty())
            .filter(|r| r.evidence.as_deref().is_some_and(|d| Path::new(d).is_dir()))
            .collect();
        recent.sort_by(|a, b| {
            let at = |r: &gate::RunRecord| {
                r.attempts
                    .last()
                    .map(|x| x.verdict["at"].to_string())
                    .unwrap_or_default()
            };
            at(b).cmp(&at(a))
        });
        recent.truncate(REPLAY);
        let mut flips = Vec::new();
        for r in &recent {
            let was = r
                .attempts
                .last()
                .map(|a| a.verdict["result"].as_str().unwrap_or("").to_owned())
                .unwrap_or_default();
            let o = gate::gate(
                &Gate {
                    harness: &after,
                    ws,
                    task: &r.task,
                    intent: None,
                    evidence: Path::new(r.evidence.as_deref().unwrap_or("")),
                    mode: "ship",
                    run: None,
                    escape: None,
                    approvals: &Approvals::load(&runs.dir),
                    now,
                    dry: true,
                },
                runs,
            );
            if let Ok(o) = o {
                let now_result = o.verdict["result"].as_str().unwrap_or("").to_owned();
                if now_result != was {
                    flips.push(format!(
                        "{} ({}): {was} → {now_result}",
                        r.run,
                        if r.task.is_empty() {
                            "no task"
                        } else {
                            &r.task
                        }
                    ));
                }
            }
        }
        if !recent.is_empty() {
            parts.push(Part {
                title: format!("Harness {id}: runs it would change"),
                items: if flips.is_empty() {
                    vec![format!(
                        "none of the {} recent runs replayed would get a different verdict",
                        recent.len()
                    )]
                } else {
                    flips.truncate(CAP);
                    flips
                },
            });
        }
        reasons.push(if relax.is_empty() {
            format!("{id} changes what the gate decides")
        } else {
            format!("{id} relaxes the gate")
        });
    }
    if parts.is_empty() {
        None
    } else {
        Some((reasons.join("; "), parts))
    }
}

/// Whether any edit is a workspace harness file, so callers open the workspace only then.
pub fn touches_harness(edits: &[Edit]) -> bool {
    edits.iter().any(|e| {
        e.path
            .strip_prefix(&format!("{WORKSPACE_HARNESSES}/"))
            .is_some_and(|n| n.ends_with(".json") && !n.contains('/'))
    })
}

/// Adds the harness parts to the router's review context: a harness change always needs it.
pub fn merge(base: ReviewContext, harness: Option<(String, Vec<Part>)>) -> ReviewContext {
    let Some((reason, parts)) = harness else {
        return base;
    };
    let mut all = parts;
    if base.needed {
        all.extend(base.parts);
    }
    ReviewContext {
        needed: true,
        reason: if base.needed {
            format!("{reason}; {}", base.reason)
        } else {
            reason
        },
        parts: all,
    }
}
