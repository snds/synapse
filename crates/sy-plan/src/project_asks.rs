//! Owner-only decisions go to asks (Stage L item L3.9, plan 18 §3.3 and §5.3, threat T2).
//!
//! The organising checks on projects (L3.6, [`sy_check::projects`]) say who fixes each finding.
//! A finding routed [`FindingRoute::Ask`] needs the project's owner, or an agent working for them:
//! the fix is inside project files, or it is a choice only the owner can make. Synapse never acts
//! on project content, so it turns each one into an ask on that project instead.
//!
//! - **Read, never written.** A finding's ask is worked out from the checks each time, the way a
//!   harness run waiting on a person is (plan 14 §12.3). It is never copied into the project's
//!   `asks.md`, and nothing here writes a workspace file.
//! - **One ask per finding.** Its id comes from the check and the file it is about
//!   (`chk-<8 hex>`), so the same finding is the same ask on every run, and two issues about the
//!   same thing make one ask.
//! - **Closed when the finding clears.** Nothing has to be answered: once the check stops finding
//!   it, the ask is gone. A small record on this device ([`Seen`]) keeps the date each ask was
//!   first seen, so its age holds across runs, and reports the ones that closed.
//! - **The owner's own file wins.** An ask in the project's `asks.md` with the same id stands in
//!   for it: while that one is open it is the same ask, and once it is dropped the owner has set
//!   the finding aside. A filed ask marked done while the finding is still there doesn't hide it.
//! - **Corrections are not asks.** A finding routed [`FindingRoute::Correction`] is Synapse's to
//!   fix, with a notice (L3.7), and never shows here. Nor is what the workspace settles by itself:
//!   a pending migration (D88), or a fix the fix pass makes mechanically ([`owners`]).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sy_check::projects::{FindingDelivery, FindingRoute, ProjectCheck, ProjectFinding};

/// How a finding's ask id starts.
pub const PREFIX: &str = "chk-";

/// A finding the project's owner has to settle, as an ask on that project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FindingAsk {
    /// `chk-` and 8 hex digits, from the check and the file it is about.
    pub id: String,
    /// The project's folder, workspace-relative. For a file loose in the projects area, the area.
    pub folder: String,
    /// The project's baton, when it has one.
    pub baton: Option<String>,
    /// False when the finding belongs to no one project (a file loose in the projects area): it
    /// waits in the Workspace entry (plan 14 §12.3).
    pub project: bool,
    /// `decide` when it's a choice between two things (conflicting facts), else `do`.
    pub kind: String,
    /// What's wrong, in a sentence: the check's own summary.
    pub question: String,
    /// What would settle it.
    pub fix: String,
    /// The check that found it, such as `projects.next-action`.
    pub check: String,
    /// The workspace rule it serves (L3.6).
    pub rule: String,
    /// `live` or `digest` (D267).
    pub delivery: FindingDelivery,
    /// The files it is about, each once.
    pub refs: Vec<String>,
    /// The date it was first seen on this device, `YYYY-MM-DD`.
    pub since: String,
    /// Days since then, when the caller dates it.
    #[ts(type = "number | null")]
    pub age_days: Option<i64>,
}

/// An ask that closed because its finding cleared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ClosedAsk {
    pub id: String,
    pub folder: String,
    pub question: String,
    pub since: String,
    /// The day the check stopped finding it.
    pub closed: String,
}

/// What this device remembers about finding asks: when each open one was first seen. Kept beside
/// the index, never in the workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    #[serde(default)]
    pub open: BTreeMap<String, SeenAsk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenAsk {
    pub folder: String,
    pub question: String,
    pub since: String,
}

impl Seen {
    /// The record at `path`; an empty one when it's missing or unreadable.
    pub fn load(path: &std::path::Path) -> Seen {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Saves it whole: to a temporary file beside it, then renamed over it.
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

/// The ask id for a check and the file it's about.
pub fn ask_id(check: &str, about: &str) -> String {
    let h = blake3::hash(format!("{check}\0{about}").as_bytes()).to_hex();
    format!("{PREFIX}{}", &h[..8])
}

/// `decide` for a choice between two things, which only the owner can make; `do` for the rest.
fn kind(check: &str) -> &'static str {
    if check.starts_with("facts.") {
        "decide"
    } else {
        "do"
    }
}

/// Whether a finding is the owner's to settle: routed to an ask, and not something the
/// workspace settles by itself. A pending migration group (D88) is the migration's, across the
/// whole workspace. A fix the fix pass makes mechanically ([`sy_check::fixes::FIXABLE`]) is no
/// decision; it arrives as a proposal like any other.
pub fn owners(f: &ProjectFinding) -> bool {
    f.route == FindingRoute::Ask
        && !f.issue.is_pending()
        && !(f.issue.fix_kind == "mechanical"
            && sy_check::fixes::FIXABLE.contains(&f.issue.check.as_str()))
}

/// Every finding routed to an ask, one ask each, in the report's order. Two issues from the same
/// check about the same file make one ask, with both files listed. `since` is left empty for
/// [`reconcile`] to fill.
pub fn from_report(report: &[ProjectCheck]) -> Vec<FindingAsk> {
    let mut out: Vec<FindingAsk> = Vec::new();
    let mut at: BTreeMap<String, usize> = BTreeMap::new();
    for p in report {
        for f in p.findings.iter().filter(|f| owners(f)) {
            let about = f
                .issue
                .nodes
                .first()
                .map_or(p.folder.as_str(), String::as_str);
            let id = ask_id(&f.issue.check, about);
            if let Some(&n) = at.get(&id) {
                let a = &mut out[n];
                for node in &f.issue.nodes {
                    if !a.refs.contains(node) {
                        a.refs.push(node.clone());
                    }
                }
                // Live wins: if either copy blocks agents, the ask does.
                if f.delivery == FindingDelivery::Live {
                    a.delivery = FindingDelivery::Live;
                }
                continue;
            }
            let mut refs: Vec<String> = Vec::new();
            for node in &f.issue.nodes {
                if !refs.contains(node) {
                    refs.push(node.clone());
                }
            }
            at.insert(id.clone(), out.len());
            out.push(FindingAsk {
                id,
                folder: p.folder.clone(),
                baton: p.baton.clone(),
                project: p.project,
                kind: kind(&f.issue.check).to_owned(),
                question: f.issue.summary.clone(),
                fix: f.issue.fix.clone(),
                check: f.issue.check.clone(),
                rule: f.rule.clone(),
                delivery: f.delivery,
                refs,
                since: String::new(),
                age_days: None,
            });
        }
    }
    out
}

/// Dates each ask from the record, records the new ones as first seen `today`, and closes the
/// ones whose finding has cleared: they leave the record and are returned. `asks` must be every
/// finding ask in the workspace, so an ask missing from it has really cleared.
pub fn reconcile(seen: &mut Seen, asks: &mut [FindingAsk], today: &str) -> Vec<ClosedAsk> {
    let now: BTreeSet<&str> = asks.iter().map(|a| a.id.as_str()).collect();
    let gone: Vec<String> = seen
        .open
        .keys()
        .filter(|id| !now.contains(id.as_str()))
        .cloned()
        .collect();
    let closed = gone
        .into_iter()
        .filter_map(|id| {
            let s = seen.open.remove(&id)?;
            Some(ClosedAsk {
                id,
                folder: s.folder,
                question: s.question,
                since: s.since,
                closed: today.to_owned(),
            })
        })
        .collect();
    for a in asks.iter_mut() {
        let s = seen.open.entry(a.id.clone()).or_insert_with(|| SeenAsk {
            folder: a.folder.clone(),
            question: a.question.clone(),
            since: today.to_owned(),
        });
        // The words can change while the finding stays (a count, say); the date doesn't.
        s.question.clone_from(&a.question);
        a.since.clone_from(&s.since);
    }
    closed
}

/// Leaves out the asks the owner's own file stands in for: an ask there with the same id that is
/// still open (the same ask) or dropped (set aside). `filed` is each filed ask's id and status.
pub fn without_filed<'a>(
    asks: Vec<FindingAsk>,
    filed: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<FindingAsk> {
    let standing: BTreeSet<&str> = filed
        .into_iter()
        .filter(|(_, status)| matches!(*status, "open" | "dropped"))
        .map(|(id, _)| id)
        .collect();
    asks.into_iter()
        .filter(|a| !standing.contains(a.id.as_str()))
        .collect()
}

/// The asks for one project folder.
pub fn for_folder<'a>(
    asks: &'a [FindingAsk],
    folder: &'a str,
) -> impl Iterator<Item = &'a FindingAsk> {
    asks.iter().filter(move |a| a.folder == folder)
}

#[cfg(test)]
#[path = "project_asks_tests.rs"]
mod tests;
