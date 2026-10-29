//! The intent gate (Sean, 2026-10-28): a merged change to a checker or a harness is trusted, so a
//! change must not quietly lose what the harness or its checker was first designed to catch.
//!
//! - **Harnesses.** [`diff_harness`] sorts every change between two versions by what it does to
//!   the gate: it tightens it (a criterion or trigger added, a `should` made binding), loosens it
//!   (a binding criterion retired or made a `should`, a measured check handed to a judge, a person
//!   or nobody, evidence dropped, more retries, fewer triggers), changes its meaning (a statement,
//!   a check id or threshold, `must` ↔ `must-not`, the scope), or is neutral (supply, title).
//!   [`gate_harness`] passes a change only when every loosening and change of meaning is listed in
//!   a new amendment with its reason, the version is bumped, and the amendments already there are
//!   untouched, so the history replays from the first version to this one.
//! - **Workspace tools.** A tool that decides checks carries an intent lock beside its manifest
//!   ([`lock_path`]: `intent.lock.json`, or `<name>.intent.lock.json` when tools share a folder;
//!   `intent-lock/1`, written by the workspace's `09-tools/intent-gate.py`): each case its
//!   self-test plants, with its expectation and measures. [`verify_tool`] replays the manifest's
//!   `intent` run twice and passes when both replays equal the lock, every case passes, the tool
//!   implements what the lock says, and every file the tool's hash covers is committed as it is on
//!   the default branch. [`record`] trusts each such version without asking (D143's trust, given
//!   by the merge); anything else stays with a person, with the reason.
//!
//! The workspace gate (`intent-gate.py diff`) is where a lock's own changes are explained, before
//! the merge; this side only accepts a version whose lock holds.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::gate::{Approvals, Runs, tool_file_list, tool_hash};
use crate::model::{Check, Criterion, Harness, Level};
use crate::resolve::Workspace;

/// What a change does to the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weight {
    Tightens,
    Neutral,
    Loosens,
    Meaning,
}

/// One change between two versions of a harness.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// `<criterion id>:<kind>`, or `policy:…` / `scope:…`: what an amendment lists.
    pub key: String,
    pub weight: Weight,
    /// The change in a sentence.
    pub what: String,
}

fn binding(l: Level) -> bool {
    l != Level::Should
}

fn level(l: Level) -> &'static str {
    match l {
        Level::Must => "must",
        Level::MustNot => "must-not",
        Level::Should => "should",
    }
}

fn push(out: &mut Vec<Change>, key: String, weight: Weight, what: String) {
    out.push(Change { key, weight, what });
}

fn criterion(out: &mut Vec<Change>, b: &Criterion, a: &Criterion) {
    let id = &a.id;
    if b.level != a.level {
        let w = match (binding(b.level), binding(a.level)) {
            (true, false) => Weight::Loosens,
            (false, true) => Weight::Tightens,
            _ => Weight::Meaning,
        };
        push(
            out,
            format!("{id}:level"),
            w,
            format!("{id}: {} → {}", level(b.level), level(a.level)),
        );
    }
    if b.statement != a.statement {
        push(
            out,
            format!("{id}:statement"),
            Weight::Meaning,
            format!("{id} now reads “{}” (was “{}”)", a.statement, b.statement),
        );
    }
    if b.check != a.check {
        use Check::*;
        let (w, kind) = match (&b.check, &a.check) {
            (Measured { check: x, .. }, Measured { check: y, .. }) if x == y => {
                (Weight::Meaning, "threshold")
            }
            (Measured { .. }, Measured { .. }) => (Weight::Meaning, "check"),
            (_, Unbound { .. }) => (Weight::Loosens, "check"),
            (Measured { .. }, _) | (Person { .. }, Judged { .. }) => (Weight::Loosens, "check"),
            (_, Measured { .. }) | (Unbound { .. }, _) | (Judged { .. }, Person { .. }) => {
                (Weight::Tightens, "check")
            }
            _ => (Weight::Meaning, "check"),
        };
        // A `should` that loosens only changes what's reported, not what fails.
        let w = if w == Weight::Loosens && !binding(a.level) {
            Weight::Neutral
        } else {
            w
        };
        push(
            out,
            format!("{id}:{kind}"),
            w,
            format!(
                "{id}: {} → {}",
                check_words(&b.check),
                check_words(&a.check)
            ),
        );
    }
    let dropped: Vec<&String> = b
        .evidence
        .iter()
        .filter(|e| !a.evidence.contains(e))
        .collect();
    if !dropped.is_empty() {
        push(
            out,
            format!("{id}:evidence"),
            Weight::Loosens,
            format!(
                "{id} no longer asks for {}",
                dropped
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    } else if a.evidence.len() > b.evidence.len() {
        push(
            out,
            format!("{id}:evidence"),
            Weight::Tightens,
            format!("{id} asks for more evidence"),
        );
    }
    if b.supply != a.supply {
        push(
            out,
            format!("{id}:supply"),
            Weight::Neutral,
            format!("{id}: its guidance changes"),
        );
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

/// Every change from `b` to `a`, in criterion order, then the policy and scope.
pub fn diff_harness(b: &Harness, a: &Harness) -> Vec<Change> {
    let mut out = Vec::new();
    for ac in &a.criteria {
        match b.criteria.iter().find(|x| x.id == ac.id) {
            Some(bc) => criterion(&mut out, bc, ac),
            None => push(
                &mut out,
                format!("{}:added", ac.id),
                if binding(ac.level) {
                    Weight::Tightens
                } else {
                    Weight::Neutral
                },
                format!("{} added ({}): {}", ac.id, level(ac.level), ac.statement),
            ),
        }
    }
    for bc in b
        .criteria
        .iter()
        .filter(|x| a.criteria.iter().all(|y| y.id != x.id))
    {
        push(
            &mut out,
            format!("{}:retired", bc.id),
            if binding(bc.level) {
                Weight::Loosens
            } else {
                Weight::Neutral
            },
            format!("{} ({}) retired: {}", bc.id, level(bc.level), bc.statement),
        );
    }
    let (bp, ap) = (&b.policy, &a.policy);
    if bp.retry_cap != ap.retry_cap {
        push(
            &mut out,
            "policy:retries".to_owned(),
            if ap.retry_cap > bp.retry_cap {
                Weight::Loosens
            } else {
                Weight::Tightens
            },
            format!(
                "retries before a person is asked: {} → {}",
                bp.retry_cap, ap.retry_cap
            ),
        );
    }
    if bp.modes != ap.modes || bp.escape != ap.escape {
        push(
            &mut out,
            "policy:modes".to_owned(),
            Weight::Meaning,
            "what explore and ship mode do, or the escape, changes".to_owned(),
        );
    }
    let (bs, as_) = (&b.scope, &a.scope);
    let lost: Vec<&String> = bs
        .triggers
        .iter()
        .filter(|t| !as_.triggers.contains(t))
        .collect();
    if !lost.is_empty() {
        push(
            &mut out,
            "scope:triggers".to_owned(),
            Weight::Loosens,
            format!(
                "it no longer applies to requests like {}",
                lost.iter()
                    .map(|t| format!("“{t}”"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    } else if as_.triggers.len() > bs.triggers.len() {
        push(
            &mut out,
            "scope:triggers".to_owned(),
            Weight::Tightens,
            "it applies to more requests".to_owned(),
        );
    }
    if (&bs.domain, &bs.area, &bs.output) != (&as_.domain, &as_.area, &as_.output) {
        push(
            &mut out,
            "scope:area".to_owned(),
            Weight::Meaning,
            format!(
                "it now covers {} / {} / {} (was {} / {} / {})",
                as_.domain, as_.area, as_.output, bs.domain, bs.area, bs.output
            ),
        );
    }
    out
}

/// A harness change's verdict: every change, and what keeps it from passing.
#[derive(Debug, Clone, Serialize)]
pub struct HarnessIntent {
    pub id: String,
    pub from: u32,
    pub to: u32,
    pub changes: Vec<Change>,
    pub problems: Vec<String>,
}

/// Passes a change from `b` to `a` when its loosenings and changes of meaning are each in a new
/// amendment with a reason, the version moved up, and the earlier amendments are as they were.
pub fn gate_harness(b: &Harness, a: &Harness) -> HarnessIntent {
    let changes = diff_harness(b, a);
    let mut problems = Vec::new();
    if a.id != b.id {
        problems.push(format!("a different harness: {} → {}", b.id, a.id));
    }
    let counted = changes.iter().any(|c| c.weight != Weight::Neutral);
    if counted && a.version <= b.version {
        problems.push(format!(
            "the gate changes but the version doesn't move up (v{} → v{})",
            b.version, a.version
        ));
    }
    let n = b.amendments.len();
    if a.amendments.len() < n || a.amendments[..n] != b.amendments[..] {
        problems.push(
            "an earlier amendment was edited or removed: the history must replay as written"
                .to_owned(),
        );
    }
    let new = a.amendments.get(n..).unwrap_or_default();
    for am in new {
        if am.why.trim().is_empty() {
            problems.push(format!("amendment for v{} gives no reason", am.version));
        }
        if am.version != a.version {
            problems.push(format!(
                "amendment for v{} isn't this version (v{})",
                am.version, a.version
            ));
        }
    }
    let listed: Vec<&String> = new.iter().flat_map(|am| am.changes.iter()).collect();
    for c in &changes {
        if matches!(c.weight, Weight::Loosens | Weight::Meaning) && !listed.contains(&&c.key) {
            problems.push(format!(
                "{} ({}) isn't in an amendment: say why in `amendments`, listing “{}”",
                c.what,
                if c.weight == Weight::Loosens {
                    "loosens the gate"
                } else {
                    "changes what it means"
                },
                c.key
            ));
        }
    }
    HarnessIntent {
        id: a.id.clone(),
        from: b.version,
        to: a.version,
        changes,
        problems,
    }
}

/// A workspace tool's standing under the intent gate.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolIntent {
    pub tool: String,
    pub hash: String,
    /// `holds`, `no-intent-run`, `no-lock`, `not-merged`, `differs`, `failed`.
    pub status: String,
    /// Why, in sentences a person can act on.
    pub notes: Vec<String>,
    /// Trusted before this check: by a person, or by an earlier merge.
    pub trusted: bool,
}

/// The default branch to compare against: the remote's, else the local `main`.
fn default_ref(root: &Path) -> Option<String> {
    ["origin/HEAD", "origin/main", "main"]
        .into_iter()
        .find(|r| {
            Command::new("git")
                .args(["-C"])
                .arg(root)
                .args(["rev-parse", "--verify", "--quiet", r])
                .output()
                .is_ok_and(|o| o.status.success())
        })
        .map(str::to_owned)
}

/// Whether every file in `files` is tracked, unmodified, and as it is on the default branch.
fn merged(root: &Path, files: &[String]) -> Result<(), String> {
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .arg("--")
            .args(files)
            .output()
            .map_err(|e| format!("git: {e}"))
    };
    let Some(base) = default_ref(root) else {
        return Err("the workspace has no default branch to compare with".to_owned());
    };
    let tracked = git(&["ls-files", "--error-unmatch"])?;
    if !tracked.status.success() {
        return Err("a file the tool runs isn't committed".to_owned());
    }
    let status = git(&["status", "--porcelain", "--untracked-files=all"])?;
    if !String::from_utf8_lossy(&status.stdout).trim().is_empty() {
        return Err("a file the tool runs has changes that aren't committed".to_owned());
    }
    let diff = git(&["diff", "--quiet", &base])?;
    if !diff.status.success() {
        return Err(format!(
            "a file the tool runs differs from {base}, so the change isn't merged"
        ));
    }
    Ok(())
}

/// Cases by id from `intent-cases/1` output or an `intent-lock/1` lock.
fn cases(v: &Value) -> BTreeMap<String, Value> {
    match &v["cases"] {
        Value::Array(a) => a
            .iter()
            .filter_map(|c| {
                let id = c["id"].as_str()?.to_owned();
                let mut c = c.clone();
                c.as_object_mut()?.remove("id");
                Some((id, c))
            })
            .collect(),
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        _ => BTreeMap::new(),
    }
}

/// The cases that differ between a lock and a replay; a case an optional dependency decides is
/// compared only where both ran it.
fn differing(lock: &BTreeMap<String, Value>, got: &BTreeMap<String, Value>) -> Vec<String> {
    let env = |c: Option<&Value>| c.is_some_and(|c| c["env"] == Value::Bool(true));
    let mut out = Vec::new();
    for id in lock
        .keys()
        .chain(got.keys().filter(|k| !lock.contains_key(*k)))
    {
        let (l, g) = (lock.get(id), got.get(id));
        match (l, g) {
            (Some(l), Some(g)) => {
                let strip = |v: &Value| {
                    let mut v = v.clone();
                    if let Some(o) = v.as_object_mut() {
                        o.retain(|k, x| !x.is_null() && k != "env");
                    }
                    v
                };
                if strip(l) != strip(g) {
                    out.push(format!("{id} replays differently"));
                }
            }
            (Some(_), None) if !env(l) => out.push(format!("{id} is gone")),
            (None, Some(_)) if !env(g) => out.push(format!("{id} is new")),
            _ => {}
        }
    }
    out
}

fn replay(ws: &Workspace, t: &sy_check::tools::Tool) -> Result<Value, String> {
    let plan = t.plan(Some("intent"), &BTreeMap::new())?;
    let policy = sy_check::tools::Policy {
        allow_write: false,
        trusted: true,
        minimal_env: true,
    };
    let r = sy_check::tools::execute(&ws.root, &plan, policy)?;
    if r.timed_out {
        return Err("its intent run timed out".to_owned());
    }
    serde_json::from_str(&r.stdout)
        .map_err(|e| format!("its intent run printed no intent-cases/1 JSON: {e}"))
}

/// A tool's intent lock, relative to the workspace: `<manifest name>.intent.lock.json` beside the
/// manifest, or `intent.lock.json` when the manifest has its folder to itself (the workspace's
/// `intent-gate.py` decides the same way, so several checkers in one folder lock apart).
pub fn lock_path(root: &Path, t: &sy_check::tools::Tool) -> PathBuf {
    let mf = Path::new(&t.manifest_path);
    let dir = mf.parent().unwrap_or(Path::new(""));
    let name = mf
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let own = dir.join(format!(
        "{}.intent.lock.json",
        name.strip_suffix(".tool.json").unwrap_or(&name)
    ));
    let siblings = std::fs::read_dir(root.join(dir)).map_or(0, |d| {
        d.flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tool.json"))
            .count()
    });
    if root.join(&own).is_file() || siblings > 1 {
        own
    } else {
        dir.join("intent.lock.json")
    }
}

/// Checks one workspace tool against its lock (module docs).
pub fn verify_tool(ws: &Workspace, approvals: &Approvals, t: &sy_check::tools::Tool) -> ToolIntent {
    let hash = tool_hash(&ws.root, t);
    let name = t.manifest.name.clone();
    let trusted = approvals.trusts(&name, &hash);
    let out = |status: &str, notes: Vec<String>| ToolIntent {
        tool: name.clone(),
        hash: hash.clone(),
        status: status.to_owned(),
        notes,
        trusted,
    };
    if !t.manifest.run.contains_key("intent") {
        return out(
            "no-intent-run",
            vec![format!(
                "{name} has no intent run, so a change to it can't be checked against what it was meant to catch; a person trusts each version"
            )],
        );
    }
    let lock_rel = lock_path(&ws.root, t);
    let Some(lock) = std::fs::read_to_string(ws.root.join(&lock_rel))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
    else {
        return out(
            "no-lock",
            vec![format!(
                "{name} has no intent lock ({}), so there's nothing to hold its changes to",
                lock_rel.display()
            )],
        );
    };
    if let Err(e) = merged(&ws.root, &tool_file_list(&ws.root, t)) {
        return out("not-merged", vec![e]);
    }
    let mut implements = t.manifest.implements.clone();
    implements.sort();
    let mut locked: Vec<String> = lock["implements"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    locked.sort();
    if implements != locked {
        return out(
            "differs",
            vec![format!(
                "it implements {} but its lock says {}",
                implements.join(", "),
                locked.join(", ")
            )],
        );
    }
    let (one, two) = match (replay(ws, t), replay(ws, t)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return out("failed", vec![e]),
    };
    let (one, two) = (cases(&one), cases(&two));
    if one != two {
        return out(
            "differs",
            vec!["two replays differ, so its verdicts can't be pinned".to_owned()],
        );
    }
    let failing: Vec<&String> = one
        .iter()
        .filter(|(_, c)| c["ok"] != Value::Bool(true))
        .map(|(id, _)| id)
        .collect();
    if !failing.is_empty() {
        return out(
            "failed",
            vec![format!(
                "{} of its cases fail: {}",
                failing.len(),
                failing
                    .iter()
                    .take(5)
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )],
        );
    }
    let diff = differing(&cases(&lock), &one);
    if !diff.is_empty() {
        let mut notes = vec![format!(
            "{} case(s) don't replay as locked; the lock's own amendments must say why",
            diff.len()
        )];
        notes.extend(diff.into_iter().take(8));
        return out("differs", notes);
    }
    let amendments = lock["amendments"].as_array().map_or(0, Vec::len);
    out(
        "holds",
        vec![format!(
            "{} cases replay as locked, twice; {} amendment(s) since its origin",
            one.len(),
            amendments
        )],
    )
}

/// Why a workspace tool is or isn't trusted, without replaying it: cheap enough for every screen
/// read. `trusted_by` is `you` or `merge`; `why` says what a person would need to know.
pub fn standing(
    ws: &Workspace,
    approvals: &Approvals,
    t: &sy_check::tools::Tool,
) -> (Option<&'static str>, String) {
    let hash = tool_hash(&ws.root, t);
    let name = &t.manifest.name;
    if approvals.tools.get(name).is_some_and(|l| l.contains(&hash)) {
        return (Some("you"), "You approved this version.".to_owned());
    }
    if approvals
        .merged
        .get(name)
        .is_some_and(|l| l.contains(&hash))
    {
        return (
            Some("merge"),
            "Trusted by its merge: its self-test replays the cases it was approved with."
                .to_owned(),
        );
    }
    let lock = lock_path(&ws.root, t);
    let why = if !t.manifest.run.contains_key("intent") {
        "It has no replay cases, so a change to it can't be checked against what it was meant to catch. Each new version needs you."
    } else if !ws.root.join(&lock).is_file() {
        "It has no intent lock yet, so there's nothing to hold its changes to. Each new version needs you."
    } else if merged(&ws.root, &tool_file_list(&ws.root, t)).is_err() {
        "Its files changed and the change isn't merged, so it waits for you or for the merge."
    } else {
        "Merged, but not checked yet: checking replays its self-test twice against its lock."
    };
    (None, why.to_owned())
}

/// Checks every workspace tool that decides checks; with `save`, trusts each merged version whose
/// lock holds (D143's trust, given by the merge) and returns what it found.
pub fn record(ws: &Workspace, runs: &Runs, save: bool) -> Result<Vec<ToolIntent>, String> {
    let mut approvals = Approvals::load(&runs.dir);
    let found: Vec<ToolIntent> = ws
        .tools
        .iter()
        .filter(|t| !t.manifest.implements.is_empty())
        .map(|t| verify_tool(ws, &approvals, t))
        .collect();
    if save {
        let mut changed = false;
        for f in found.iter().filter(|f| f.status == "holds" && !f.trusted) {
            let list = approvals.merged.entry(f.tool.clone()).or_default();
            if !list.contains(&f.hash) {
                list.push(f.hash.clone());
                changed = true;
            }
        }
        if changed {
            approvals.save(&runs.dir)?;
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Amendment;

    fn h() -> Harness {
        crate::library::harnesses()
            .unwrap()
            .into_iter()
            .find(|h| h.id == "visual-qa.review")
            .unwrap()
    }

    fn keys(cs: &[Change], w: Weight) -> Vec<String> {
        cs.iter()
            .filter(|c| c.weight == w)
            .map(|c| c.key.clone())
            .collect()
    }

    #[test]
    fn the_same_harness_has_no_changes_and_passes() {
        let r = gate_harness(&h(), &h());
        assert!(r.changes.is_empty() && r.problems.is_empty(), "{r:?}");
    }

    #[test]
    fn each_loosening_is_caught_and_needs_an_amendment() {
        let b = h();
        let mut a = h();
        a.version += 1;
        a.criteria[0].level = Level::Should;
        let retired = a.criteria.remove(1);
        a.criteria[1].evidence.clear();
        a.policy.retry_cap += 2;
        a.scope.triggers.pop();
        let r = gate_harness(&b, &a);
        let loosens = keys(&r.changes, Weight::Loosens);
        assert!(
            loosens.contains(&format!("{}:level", b.criteria[0].id)),
            "{loosens:?}"
        );
        assert!(
            loosens.contains(&format!("{}:retired", retired.id)),
            "{loosens:?}"
        );
        assert!(
            loosens.iter().any(|k| k.ends_with(":evidence")),
            "{loosens:?}"
        );
        assert!(loosens.contains(&"policy:retries".to_owned()));
        assert!(loosens.contains(&"scope:triggers".to_owned()));
        assert_eq!(r.problems.len(), loosens.len(), "{:?}", r.problems);

        a.amendments.push(Amendment {
            version: a.version,
            why: "the owner relaxed the review for exploration work".to_owned(),
            changes: loosens.clone(),
        });
        let r = gate_harness(&b, &a);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
    }

    #[test]
    fn a_measured_check_handed_to_a_judge_or_nobody_loosens_it() {
        let b = h();
        let i = b
            .criteria
            .iter()
            .position(|c| matches!(c.check, Check::Measured { .. }) && binding(c.level))
            .unwrap();
        let mut a = h();
        a.version += 1;
        a.criteria[i].check = Check::Unbound {
            note: "later".to_owned(),
        };
        let r = gate_harness(&b, &a);
        assert_eq!(
            keys(&r.changes, Weight::Loosens),
            vec![format!("{}:check", a.criteria[i].id)]
        );
    }

    #[test]
    fn a_statement_or_threshold_change_needs_its_reason() {
        let b = h();
        let mut a = h();
        a.version += 1;
        a.criteria[0].statement.push_str(" Mostly.");
        let r = gate_harness(&b, &a);
        assert_eq!(
            keys(&r.changes, Weight::Meaning),
            vec![format!("{}:statement", a.criteria[0].id)]
        );
        assert_eq!(r.problems.len(), 1);
    }

    #[test]
    fn a_tightening_passes_without_an_amendment_but_needs_a_new_version() {
        let b = h();
        let mut a = h();
        let mut c = a.criteria[0].clone();
        c.id = "c99".to_owned();
        c.level = Level::Must;
        a.criteria.push(c);
        let r = gate_harness(&b, &a);
        assert_eq!(
            keys(&r.changes, Weight::Tightens),
            vec!["c99:added".to_owned()]
        );
        assert_eq!(r.problems.len(), 1, "same version: {:?}", r.problems);
        a.version += 1;
        assert!(gate_harness(&b, &a).problems.is_empty());
    }

    #[test]
    fn an_edited_history_fails_even_when_the_rest_is_explained() {
        let mut b = h();
        b.amendments.push(Amendment {
            version: b.version,
            why: "first".to_owned(),
            changes: vec![],
        });
        let mut a = b.clone();
        a.amendments[0].why = "rewritten".to_owned();
        let r = gate_harness(&b, &a);
        assert!(
            r.problems.iter().any(|p| p.contains("history")),
            "{:?}",
            r.problems
        );
    }

    #[test]
    fn a_lock_and_a_replay_compare_case_by_case() {
        let lock = serde_json::json!({"cases": {
            "a": {"expect": "x fails", "observed": "fail", "ok": true},
            "ocr": {"expect": "reads", "observed": "read", "ok": true, "env": true}}});
        let same = serde_json::json!({"cases": [
            {"id": "a", "expect": "x fails", "observed": "fail", "ok": true}]});
        assert!(
            differing(&cases(&lock), &cases(&same)).is_empty(),
            "an env case run on one side only"
        );
        let weaker = serde_json::json!({"cases": [
            {"id": "a", "expect": "x fails", "observed": "pass", "ok": true}]});
        assert_eq!(
            differing(&cases(&lock), &cases(&weaker)),
            vec!["a replays differently"]
        );
        let gone = serde_json::json!({"cases": []});
        assert_eq!(differing(&cases(&lock), &cases(&gone)), vec!["a is gone"]);
    }
}
