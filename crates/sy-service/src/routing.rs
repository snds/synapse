//! The routing suite in Health (D134, approved with a split by D276; plan 11).
//!
//! - **Health runs the full suite**: the router's families and the directions families (a full
//!   parse of the workspace), with the workspace's own cases and accepted exceptions
//!   (`02-shared-references/routing-exceptions.jsonl`). It runs on demand (`routing_test`) and
//!   once a night in the service, and `routing_last` answers with the latest run.
//! - **A workspace's CI runs the router's families only**: `sy routing test <workspace>
//!   --no-directions`. That skips the full parse, and it keeps CI on what a debug build times
//!   fairly: the efficiency family's 50 ms limit per answer is set for a release build.
//! - **Metric 21** (routing correctness, plan 05): 0 gate failures, own-trigger recall 100%, 0
//!   unreachable skills, everyday sentences loading a skill under 5%, and p95 tokens per answer
//!   within the budget (16,000). Each run carries it.
//! - **Health's issues**: each family with a gate failure after the accepted exceptions is one
//!   issue (`routing.<family>`), a decision for a person: change a trigger or a chain, or accept
//!   it as an exception. Warnings stay in the run, not in the issue list.
//! - **Part of the one Health scan**: the app's "Check again" runs it after the checks, so a person
//!   presses one button and sees every decision waiting (Sean, 2026-11-21).
//!
//! Nothing here writes the workspace. The latest run is kept in memory; the nightly run makes one
//! soon after the service starts.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::{Value, json};
use sy_check::{Issue, Severity as Level};
use sy_route::suite::{Report, Severity};

/// How long after the service starts the first nightly run waits, then the time between runs.
pub const FIRST: std::time::Duration = std::time::Duration::from_secs(10 * 60);
pub const EVERY: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// The findings a run keeps for the screen, gate failures first.
const SHOWN: usize = 50;

/// Metric 21 for one run (plan 05: routing correctness).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Metric {
    pub metric: u32,
    pub name: &'static str,
    pub passed: bool,
    /// What fell short, in words; empty when it passed.
    pub short: Vec<String>,
    pub gate_failures: usize,
    pub own_recall: f64,
    pub unreachable: usize,
    pub noise_fire_rate: f64,
    pub tokens_p95: usize,
    pub tokens_budget: usize,
}

/// Metric 21 from a report, with the workspace's exceptions already applied.
pub fn metric(r: &Report) -> Metric {
    let m = &r.metrics;
    let mut short = Vec::new();
    if r.failed() > 0 {
        short.push(format!("{} gate failures", r.failed()));
    }
    if m.own_recall < 1.0 {
        short.push(format!(
            "own triggers reach their skill {:.1}% of the time, not 100%",
            m.own_recall * 100.0
        ));
    }
    if m.reach.unreachable > 0 {
        short.push(format!("{} skills can't be reached", m.reach.unreachable));
    }
    if m.noise_fire_rate >= r.budget.noise_fire_rate {
        short.push(format!(
            "{:.1}% of everyday sentences load a skill (under {:.0}%)",
            m.noise_fire_rate * 100.0,
            r.budget.noise_fire_rate * 100.0
        ));
    }
    if m.tokens_p95 > r.budget.tokens_p95 {
        short.push(format!(
            "p95 {} tokens an answer, over {}",
            m.tokens_p95, r.budget.tokens_p95
        ));
    }
    Metric {
        metric: 21,
        name: "Routing correctness",
        passed: short.is_empty(),
        short,
        gate_failures: r.failed(),
        own_recall: m.own_recall,
        unreachable: m.reach.unreachable,
        noise_fire_rate: m.noise_fire_rate,
        tokens_p95: m.tokens_p95,
        tokens_budget: r.budget.tokens_p95,
    }
}

/// Health's issues from a report: one for each family with gate failures.
pub fn issues(r: &Report) -> Vec<Issue> {
    let mut by: BTreeMap<&str, Vec<&sy_route::suite::Finding>> = BTreeMap::new();
    for f in r.findings.iter().filter(|f| f.severity == Severity::Fail) {
        by.entry(f.family.as_str()).or_default().push(f);
    }
    by.into_iter()
        .map(|(family, found)| {
            let mut skills: Vec<&str> = found.iter().filter_map(|f| f.skill.as_deref()).collect();
            skills.sort_unstable();
            skills.dedup();
            let named = match skills.len() {
                0 => String::new(),
                1..=3 => format!(" ({})", skills.join(", ")),
                n => format!(" ({} and {} more)", skills[..3].join(", "), n - 3),
            };
            Issue {
                check: format!("routing.{family}"),
                severity: Level::High,
                category: "routing".to_owned(),
                // A finding names a skill, not a file, so no file is listed: nothing for the
                // agent fixer to take.
                nodes: Vec::new(),
                count: found.len(),
                line: None,
                summary: format!(
                    "The routing suite's {family} family has {} gate {}{named}: {}",
                    found.len(),
                    if found.len() == 1 {
                        "failure"
                    } else {
                        "failures"
                    },
                    found[0].message
                ),
                fix: "Decide for each one: change the skill's triggers or its chain so the request reaches the skill that owns it, or, if it's meant, accept it in 02-shared-references/routing-exceptions.jsonl with a reason. `sy routing test <workspace>` lists them all.".to_owned(),
                // A person's call (D276): which skill owns a request is the workspace's decision.
                fix_kind: "decide".to_owned(),
            }
        })
        .collect()
}

/// One run, as Health shows it.
#[derive(Debug, Clone, Serialize)]
pub struct Run {
    /// When it ran (RFC 3339).
    pub when: String,
    /// `demand` or `nightly`.
    pub by: String,
    /// The directions families ran too (Health's run always has them).
    pub full: bool,
    pub millis: u64,
    /// `pass`, `warn` or `fail`.
    pub status: String,
    pub failed: usize,
    pub warned: usize,
    /// Findings the workspace's exceptions accepted, and how many exceptions it keeps.
    pub accepted: usize,
    pub exceptions: usize,
    pub metric: Metric,
    pub families: Value,
    pub metrics: Value,
    /// The first findings, gate failures first.
    pub findings: Value,
    pub issues: Vec<Issue>,
}

/// The full suite on the workspace at `root`. Read-only.
pub fn run(root: &Path, by: &str, now: &str) -> Result<Run, String> {
    let started = std::time::Instant::now();
    let options = sy_direct::suite::Options {
        directions: true,
        ..Default::default()
    };
    let w = sy_direct::suite::workspace(root, &options, now)?;
    let r = &w.report;
    let mut shown: Vec<&sy_route::suite::Finding> = r.findings.iter().collect();
    shown.sort_by_key(|f| std::cmp::Reverse(f.severity));
    shown.truncate(SHOWN);
    Ok(Run {
        when: now.to_owned(),
        by: by.to_owned(),
        full: w.directions.is_some(),
        millis: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        status: r.status.clone(),
        failed: r.failed(),
        warned: r.warned(),
        accepted: r.accepted.len(),
        exceptions: w.exceptions,
        metric: metric(r),
        families: serde_json::to_value(&r.families).unwrap_or_default(),
        metrics: serde_json::to_value(&r.metrics).unwrap_or_default(),
        findings: serde_json::to_value(&shown).unwrap_or_default(),
        issues: issues(r),
    })
}

/// The latest run, kept for `routing_last` and Health's issues.
#[derive(Debug, Default)]
pub struct Routing {
    last: Mutex<Option<Run>>,
    /// One run at a time.
    busy: Mutex<()>,
}

impl Routing {
    /// Runs the full suite now and keeps it.
    pub fn test(&self, root: &Path, by: &str) -> Result<Run, String> {
        let _one = self.busy.lock().map_err(|e| e.to_string())?;
        let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        let r = run(root, by, &now)?;
        if let Ok(mut last) = self.last.lock() {
            *last = Some(r.clone());
        }
        Ok(r)
    }

    pub fn last(&self) -> Option<Run> {
        self.last.lock().ok().and_then(|l| l.clone())
    }

    /// The latest run's issues, for Health's list.
    pub fn issues(&self) -> Vec<Issue> {
        self.last().map(|r| r.issues).unwrap_or_default()
    }
}

/// The `routing_*` methods: `routing_test` runs the full suite now; `routing_last` is the latest
/// run, or null before the first.
pub fn api(method: &str, root: &Path, routing: &Routing) -> Result<Value, String> {
    match method {
        "routing_test" => {
            serde_json::to_value(routing.test(root, "demand")?).map_err(|e| e.to_string())
        }
        "routing_last" => Ok(routing.last().map_or(Value::Null, |r| json!(r))),
        _ => Err(format!("unknown method {method}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// Two skills; `b` can't be reached by its own trigger, since `a` owns the same words.
    fn ws() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "AGENTS.md", "# Contract\n");
        write(
            r,
            "03-skills/a/SKILL.md",
            "---\nname: a\ndescription: Writes the release notes.\ntriggers: [release notes]\n---\n# A\n",
        );
        write(
            r,
            "03-skills/b/SKILL.md",
            "---\nname: b\ndescription: Plans the sprint.\ntriggers: [sprint plan]\n---\n# B\n",
        );
        t
    }

    #[test]
    fn health_runs_the_full_suite_with_metric_21() {
        let w = ws();
        let routing = Routing::default();
        assert!(routing.last().is_none());
        let r = routing.test(w.path(), "demand").unwrap();
        assert!(r.full, "Health's run has the directions families");
        assert_eq!(r.metric.metric, 21);
        assert_eq!(r.metric.passed, r.metric.short.is_empty());
        assert!(r.families.get("directions").is_some(), "{}", r.families);
        assert_eq!(routing.last().unwrap().when, r.when);
        let last = api("routing_last", w.path(), &routing).unwrap();
        assert_eq!(last["metric"]["metric"], 21);
    }

    #[test]
    fn gate_failures_become_one_issue_a_family_and_exceptions_clear_them() {
        let w = ws();
        let r = w.path();
        // A trigger that two skills share: an own-trigger case fails for one of them.
        write(
            r,
            "03-skills/b/SKILL.md",
            "---\nname: b\ndescription: Plans the sprint.\ntriggers: [release notes]\n---\n# B\n",
        );
        let run = run(r, "demand", "2026-11-20T10:00:00Z").unwrap();
        let failing: Vec<&str> = run.issues.iter().map(|i| i.check.as_str()).collect();
        assert!(run.failed > 0, "{}", run.findings);
        assert!(!run.metric.passed);
        assert_eq!(
            failing.len(),
            run.issues
                .iter()
                .map(|i| &i.check)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            "one issue a family"
        );
        assert!(failing.iter().all(|c| c.starts_with("routing.")));
        assert!(
            run.issues
                .iter()
                .all(|i| i.fix_kind == "decide" && i.nodes.is_empty()),
            "a person decides; nothing for the agent fixer"
        );
        // Accepting every failure, as a workspace does with a reason, clears the issues.
        let lines: Vec<String> = run
            .findings
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["severity"] == "fail")
            .enumerate()
            .map(|(n, f)| {
                json!({
                    "id": format!("x{n}"),
                    "family": f["family"],
                    "skill": f["skill"],
                    "contains": f["message"],
                    "reason": "two skills share it on purpose",
                    "accepted_by": "test",
                    "date": "2026-11-20",
                })
                .to_string()
            })
            .collect();
        write(
            r,
            "02-shared-references/routing-exceptions.jsonl",
            &(lines.join("\n") + "\n"),
        );
        let again = run_again(r);
        assert_eq!(again.failed, 0, "{}", again.findings);
        assert!(again.issues.is_empty());
        assert!(again.accepted > 0);
        assert_eq!(again.exceptions, lines.len());
    }

    fn run_again(r: &Path) -> Run {
        run(r, "nightly", "2026-11-21T03:00:00Z").unwrap()
    }
}
