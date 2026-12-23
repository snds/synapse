//! Harness proposals (Stage H, H2; item 12; plan 09 §4.1, D116).
//!
//! An agent never edits a harness. It proposes a change, with the evidence that it understood the
//! work: the task, what the work required, the friction (the criterion and the run that show it),
//! the exact change, and how the new rule would be checked. The engine fills in the rest itself:
//! **reach** (what else uses this harness) and **self-interest** (whether the change would turn the
//! proposer's own failed run into a pass, by replaying that run against the changed harness).
//!
//! **Guards:** a proposal missing a field is returned before it reaches anyone; one that relaxes a
//! gate its proposer just failed is flagged, and needs evidence from other runs; retiring a `must`
//! needs a reason in plain words; past the harness's per-day cap a proposal is held, not queued.
//! A proposal never waives a gate: the run it came from keeps its verdict. One that answers the
//! owner's feedback says what kind of feedback it is (D157): only a directive, the owner's word, or
//! a preference seen in a second project becomes a proposal; context, a question or a
//! disagreement doesn't.
//!
//! An accepted proposal writes the workspace's own copy of the harness (D139), one version up;
//! applying it records the new hash as reviewed ([`crate::gate::Approvals`]).

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sy_write::proposal::{Change, Proposal};

use crate::gate::{self, Approvals, Gate, Runs, WORKSPACE_HARNESSES};
use crate::model::{Criterion, Harness, Level};
use crate::resolve::Workspace;

/// What the agent files (§4.1). The engine's fields aren't here: an agent can't set them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filed {
    pub harness: String,
    /// The run whose friction this answers.
    pub run: String,
    pub task: FiledTask,
    /// The agent's own reading of what good looks like here.
    pub required: String,
    pub friction: Friction,
    pub change: Edit,
    /// How the new rule would be checked: a test case, a planted defect, or "goes to a person".
    pub proof: String,
    /// Other runs that show the same friction, when the change relaxes a gate.
    #[serde(default)]
    pub evidence_runs: Vec<String>,
    /// The owner's feedback this answers, when it came from feedback (D157): sorted before it
    /// becomes a proposal, since feedback isn't always an order to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<Feedback>,
}

/// What a piece of feedback is (D157).
pub const FEEDBACK_KINDS: [&str; 5] = [
    "directive",
    "preference",
    "context",
    "question",
    "not-a-change",
];

/// The owner's words a proposal answers, and what kind of feedback they are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feedback {
    /// One of [`FEEDBACK_KINDS`].
    pub kind: String,
    /// The owner's words, quoted.
    pub quote: String,
    /// The projects where the owner said it; a preference needs two before it changes a shared
    /// harness, unless the owner said to.
    #[serde(default)]
    pub projects: Vec<String>,
    /// The owner said to make it a rule.
    #[serde(default)]
    pub owner_word: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FiledTask {
    pub request: String,
    #[serde(default)]
    pub intent: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Friction {
    pub criterion: String,
    pub note: String,
}

/// The exact change: `add`, `change`, `retire`, `rebind` (new supply or check) or `alternative`
/// (allow another path), with the criterion as it would read after.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub kind: String,
    pub criterion: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Criterion>,
    /// Required to retire a `must`.
    #[serde(default)]
    pub reason: String,
}

/// What uses this harness, as far as this workspace can see.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reach {
    /// Library roles whose outputs pick it.
    pub roles: Vec<String>,
    /// Runs gated with it here, and how many distinct tasks they served.
    pub runs: usize,
    pub tasks: usize,
    /// Whether the workspace already keeps its own copy.
    pub own_copy: bool,
    pub note: String,
}

/// A proposal ready for review, or why it isn't.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// Saved for review with these flags.
    Queued {
        proposal: Box<Proposal>,
        reach: Reach,
        self_interest: bool,
        flags: Vec<String>,
        after: Box<Harness>,
    },
    /// Past the per-day cap: kept, not queued.
    Held { why: String },
}

fn empty(s: &str) -> bool {
    s.trim().is_empty()
}

/// The fields a proposal is missing or gets wrong; empty when it's complete.
pub fn missing(f: &Filed, h: &Harness) -> Vec<String> {
    let mut out = Vec::new();
    for (name, v) in [
        ("task.request", &f.task.request),
        ("required", &f.required),
        ("friction.criterion", &f.friction.criterion),
        ("friction.note", &f.friction.note),
        ("change.kind", &f.change.kind),
        ("change.criterion", &f.change.criterion),
        ("proof", &f.proof),
        ("run", &f.run),
    ] {
        if empty(v) {
            out.push(format!("{name} is empty"));
        }
    }
    let kinds = ["add", "change", "retire", "rebind", "alternative"];
    if !empty(&f.change.kind) && !kinds.contains(&f.change.kind.as_str()) {
        out.push(format!("change.kind is one of {}", kinds.join(", ")));
    }
    let existing = h.criteria.iter().find(|c| c.id == f.change.criterion);
    match f.change.kind.as_str() {
        "add" if existing.is_some() => out.push(format!(
            "change.criterion {} exists; adding needs a new id",
            f.change.criterion
        )),
        "change" | "retire" | "rebind" | "alternative" if existing.is_none() => {
            out.push(format!("{} has no criterion {}", h.id, f.change.criterion));
        }
        _ => {}
    }
    if f.change.kind != "retire" && f.change.after.is_none() && !empty(&f.change.kind) {
        out.push("change.after, the criterion as it would read, is missing".to_owned());
    }
    if let Some(a) = &f.change.after
        && a.id != f.change.criterion
    {
        out.push(format!(
            "change.after is {}, not {}",
            a.id, f.change.criterion
        ));
    }
    if f.change.kind == "retire"
        && existing.is_some_and(|c| c.level != Level::Should)
        && empty(&f.change.reason)
    {
        out.push("retiring a must or must-not needs change.reason in plain words".to_owned());
    }
    if let Some(fb) = &f.feedback {
        out.extend(feedback_problems(fb));
    }
    if !empty(&f.friction.criterion) && h.criteria.iter().all(|c| c.id != f.friction.criterion) {
        out.push(format!(
            "{} has no criterion {}",
            h.id, f.friction.criterion
        ));
    }
    out
}

/// Why a piece of feedback can't become a harness proposal yet (D157); empty when it can.
pub fn feedback_problems(fb: &Feedback) -> Vec<String> {
    let mut out = Vec::new();
    if empty(&fb.quote) {
        out.push("feedback.quote, the owner's words, is empty".to_owned());
    }
    match fb.kind.as_str() {
        "directive" => {}
        "preference" => {
            let mut projects = fb.projects.clone();
            projects.sort();
            projects.dedup();
            if projects.len() < 2 && !fb.owner_word {
                out.push(
                    "a preference changes a shared harness only once it shows up in a second project, or the owner says so; keep it in this project for now"
                        .to_owned(),
                );
            }
        }
        "context" => out.push(
            "context sets the stage and severity for this project; it isn't a change to propose"
                .to_owned(),
        ),
        "question" => out.push(
            "a question gets an answer first; propose only if the answer shows a gap".to_owned(),
        ),
        "not-a-change" => out.push(
            "a disagreement with no rule behind it is recorded, not proposed; one is noise, a pattern is a proposal"
                .to_owned(),
        ),
        k => out.push(format!(
            "feedback.kind {k} isn't one of {}",
            FEEDBACK_KINDS.join(", ")
        )),
    }
    out
}

/// The harness after the change, one version up; checked against the schema.
pub fn changed(h: &Harness, e: &Edit) -> Result<Harness, String> {
    let mut n = h.clone();
    n.version = h.version + 1;
    match e.kind.as_str() {
        "add" => n
            .criteria
            .push(e.after.clone().ok_or("no criterion to add")?),
        "retire" => n.criteria.retain(|c| c.id != e.criterion),
        _ => {
            let after = e.after.clone().ok_or("no criterion after")?;
            for c in &mut n.criteria {
                if c.id == e.criterion {
                    *c = after.clone();
                }
            }
        }
    }
    if n.criteria.is_empty() {
        return Err("a harness keeps at least one criterion".to_owned());
    }
    Harness::parse(&serde_json::to_string(&n).expect("serializes"))
}

/// What uses `h` here.
pub fn reach(h: &Harness, root: &Path, runs: &Runs) -> Reach {
    let roles = crate::library::roles()
        .unwrap_or_default()
        .into_iter()
        .filter(|r| {
            r.produces
                .iter()
                .any(|p| p.harness.as_deref() == Some(&h.id))
        })
        .map(|r| r.id)
        .collect();
    let mine: Vec<_> = runs
        .list()
        .into_iter()
        .filter(|r| r.harness == h.id)
        .collect();
    let mut tasks: Vec<&str> = mine.iter().map(|r| r.task.as_str()).collect();
    tasks.sort();
    tasks.dedup();
    Reach {
        roles,
        runs: mine.len(),
        tasks: tasks.len(),
        own_copy: root
            .join(WORKSPACE_HARNESSES)
            .join(format!("{}.json", h.id))
            .is_file(),
        note: "other workspaces keep their own copies (D123) and aren't visible from here"
            .to_owned(),
    }
}

/// Proposals logged for a harness on a day.
fn today(runs: &Runs, harness: &str, date: &str) -> usize {
    std::fs::read_to_string(runs.dir.join("proposals.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["harness"] == harness && v["date"] == date && v["state"] == "queued")
        .count()
}

/// Logs a proposal, queued or held.
pub fn log(runs: &Runs, harness: &str, date: &str, state: &str, id: &str) -> Result<(), String> {
    use std::io::Write;
    std::fs::create_dir_all(&runs.dir).map_err(|e| e.to_string())?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(runs.dir.join("proposals.jsonl"))
        .map_err(|e| e.to_string())?;
    let line = serde_json::json!({"harness": harness, "date": date, "state": state, "id": id});
    writeln!(f, "{line}").map_err(|e| e.to_string())
}

/// Builds the proposal for review. Err with the missing fields returns it to the agent.
pub fn propose(
    f: &Filed,
    h: &Harness,
    ws: &Workspace,
    root: &Path,
    runs: &Runs,
    now: &str,
) -> Result<Outcome, Vec<String>> {
    let mut problems = missing(f, h);
    let run = runs.load(&f.run);
    if run.is_none() && !empty(&f.run) {
        problems.push(format!("no run {} here", f.run));
    }
    if let Some(r) = &run
        && r.harness != h.id
    {
        problems.push(format!("{} is a run of {}, not {}", f.run, r.harness, h.id));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let run = run.expect("checked");
    let after = changed(h, &f.change).map_err(|e| vec![format!("the change: {e}")])?;
    let date = &now[..10.min(now.len())];
    let cap = h.policy.proposals_per_day.unwrap_or(5) as usize;
    if today(runs, &h.id, date) >= cap {
        return Ok(Outcome::Held {
            why: format!(
                "{} already has {cap} proposals today, its cap; held for tomorrow's review",
                h.id
            ),
        });
    }

    // Self-interest: replay the proposer's latest attempt against the changed harness.
    let before = run.attempts.last().map(|a| a.verdict.clone());
    let failed_before = before.as_ref().is_some_and(|v| v["result"] != "pass");
    let replay = run.evidence.as_deref().and_then(|dir| {
        gate::gate(
            &Gate {
                harness: &after,
                ws,
                task: &run.task,
                intent: None,
                evidence: Path::new(dir),
                mode: "ship",
                run: None,
                escape: None,
                project: None,
                approvals: &Approvals::default(),
                now,
                dry: true,
            },
            runs,
        )
        .ok()
    });
    let crit_result = |v: &Value| {
        v["criteria"]
            .as_array()
            .and_then(|c| c.iter().find(|x| x["id"] == f.friction.criterion))
            .and_then(|x| x["result"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "gone".to_owned())
    };
    let self_interest = failed_before
        && replay.as_ref().is_some_and(|o| {
            o.verdict["result"] == "pass"
                || (before.as_ref().map(crit_result).as_deref() == Some("fail")
                    && crit_result(&o.verdict) != "fail")
        });
    let mut flags = Vec::new();
    if self_interest {
        flags.push(format!(
            "relaxes a gate its proposer just failed ({}){}",
            f.run,
            if f.evidence_runs.iter().any(|r| r != &f.run) {
                format!("; other runs offered: {}", f.evidence_runs.join(", "))
            } else {
                "; needs evidence beyond that one run".to_owned()
            }
        ));
    }
    if f.change.kind == "retire" {
        flags.push(format!(
            "retires {}: {}",
            f.change.criterion, f.change.reason
        ));
    }
    let reach = reach(h, root, runs);

    let rel = format!("{WORKSPACE_HARNESSES}/{}.json", h.id);
    let before_bytes = std::fs::read(root.join(&rel)).unwrap_or_default();
    let after_bytes =
        (serde_json::to_string_pretty(&after).expect("serializes") + "\n").into_bytes();
    let why = format!(
        "Harness proposal (plan 09 §4.1), {} v{} → v{}.\n\
         Task: {}{}\n\
         What the work required: {}\n\
         Friction: {} in {}: {}\n\
         Change: {} {}{}\n\
         Proof: {}\n\
         Reach (engine): roles {}; {} runs here over {} tasks; {}; {}.\n\
         Self-interest (engine): {}.{}",
        h.id,
        h.version,
        after.version,
        f.task.request,
        if empty(&f.task.intent) {
            String::new()
        } else {
            format!(" (intent: {})", f.task.intent)
        },
        f.required,
        f.friction.criterion,
        f.run,
        f.friction.note,
        f.change.kind,
        f.change.criterion,
        if empty(&f.change.reason) {
            String::new()
        } else {
            format!(" because {}", f.change.reason)
        },
        f.proof,
        if reach.roles.is_empty() {
            "none".to_owned()
        } else {
            reach.roles.join(", ")
        },
        reach.runs,
        reach.tasks,
        if reach.own_copy {
            "the workspace's own copy changes"
        } else {
            "the workspace gets its own copy, seeded from the library"
        },
        reach.note,
        if self_interest {
            "yes: the change turns the proposer's own failed run into a pass"
        } else {
            "no"
        },
        if flags.is_empty() {
            String::new()
        } else {
            format!("\nFlags: {}.", flags.join("; "))
        }
    );
    let title = format!(
        "{}Harness {} v{}: {} {}",
        if self_interest { "⚑ " } else { "" },
        h.id,
        after.version,
        f.change.kind,
        f.change.criterion
    );
    Ok(Outcome::Queued {
        proposal: Box::new(Proposal {
            title,
            why,
            changes: vec![Change::new(&rel, before_bytes, after_bytes)],
        }),
        reach,
        self_interest,
        flags,
        after: Box::new(after),
    })
}

/// After a proposal is applied: every harness file it wrote is recorded as reviewed.
pub fn record_applied(
    root: &Path,
    runs: &Runs,
    written: &[String],
    proposal: &str,
    now: &str,
) -> Result<usize, String> {
    let mut approvals = Approvals::load(&runs.dir);
    let mut n = 0;
    for p in written {
        let Some(name) = p.strip_prefix(&format!("{WORKSPACE_HARNESSES}/")) else {
            continue;
        };
        if !name.ends_with(".json") || name.contains('/') {
            continue;
        }
        let text = std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"))?;
        let h = Harness::parse(&text).map_err(|e| format!("{p}: {e}"))?;
        approvals.record(&h, proposal, now);
        n += 1;
    }
    if n > 0 {
        approvals.save(&runs.dir)?;
    }
    Ok(n)
}

/// What filing a proposal came to.
#[derive(Debug, Clone, Serialize)]
pub enum Filing {
    /// Missing or wrong fields: back to the agent, nothing saved.
    Returned(Vec<String>),
    /// Past the day's cap.
    Held(String),
    Saved {
        id: String,
        title: String,
        why: String,
        flags: Vec<String>,
        self_interest: bool,
        reach: Reach,
        version: u32,
        diff: String,
    },
}

/// Files a proposal the way every surface does: checked, then held or saved to the workspace's
/// proposal store, logged against the day's cap, and listed on its run. The run keeps its verdict.
pub fn file(
    f: &Filed,
    h: &Harness,
    ws: &Workspace,
    root: &Path,
    runs: &Runs,
    store: &sy_write::store::Store,
    now: &str,
) -> Result<Filing, String> {
    file_with(f, h, ws, root, runs, store, now, &|_| {
        Ok(sy_write::store::Meta::default())
    })
}

/// [`file`], with a last say before the proposal is saved (Stage L L1.5): `before_save` sees the
/// exact proposal and either refuses it (nothing is saved or logged) or gives what it is saved
/// with: Synapse's agent gates it with its own harness and adds the review context and the
/// evaluator record.
#[allow(clippy::too_many_arguments)]
pub fn file_with(
    f: &Filed,
    h: &Harness,
    ws: &Workspace,
    root: &Path,
    runs: &Runs,
    store: &sy_write::store::Store,
    now: &str,
    before_save: &dyn Fn(&sy_write::Proposal) -> Result<sy_write::store::Meta, String>,
) -> Result<Filing, String> {
    let date = &now[..10.min(now.len())];
    match propose(f, h, ws, root, runs, now) {
        Err(missing) => Ok(Filing::Returned(missing)),
        Ok(Outcome::Held { why }) => {
            log(runs, &h.id, date, "held", "")?;
            Ok(Filing::Held(why))
        }
        Ok(Outcome::Queued {
            proposal,
            reach,
            self_interest,
            flags,
            after,
        }) => {
            let meta = before_save(&proposal)?;
            let saved = store.save_with(&proposal, now, &meta)?;
            log(runs, &h.id, date, "queued", &saved.id)?;
            if let Some(mut r) = runs.load(&f.run) {
                r.proposals.push(saved.id.clone());
                runs.save(&r)?;
            }
            Ok(Filing::Saved {
                id: saved.id,
                title: proposal.title.clone(),
                why: proposal.why.clone(),
                flags,
                self_interest,
                reach,
                version: after.version,
                diff: proposal.diff(),
            })
        }
    }
}

/// Whether a saved proposal is a harness change, by its title: reviewed under Harnesses, never
/// among Checks' fixes. A leading flag marks one that turns the proposer's own failed run into a pass.
pub fn is_harness_change(title: &str) -> bool {
    title.trim_start_matches("⚑ ").starts_with("Harness ")
}
