//! Conformance (Stage 2 item 5; the workspace model's "Outside edits and conformance").
//!
//! - **After files change,** the mechanical fixes for the issues in those files are drafted as one
//!   proposal, saved for review and announced. Nothing is written until it's accepted.
//! - **A file a waiting proposal already changes** isn't drafted again.
//! - **It never fights another writer** (threat T4). When a file is changed back to how it was
//!   before one of its fixes, twice within a minute (a plugin undoing it), the file is set aside:
//!   no more fixes are drafted for it, and the service asks instead.
//! - **Batons fix themselves** (D100). A baton that breaks the convention (over its size, or its
//!   long-term tier's links out of date) gets its mechanical fix written without waiting for
//!   review, once it has been still for [`SETTLE`] — an agent mid-session keeps writing it. The
//!   fix is written only when [`sy_check::batons::loses`] finds nothing lost: every word still
//!   there, and the standing fields the same. One that would lose anything is saved for review
//!   instead. Each fix applied this way is kept as an applied proposal, so it can be undone, and
//!   the fight guard above still applies.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sy_check::{CheckReport, Issue, Snapshot};
use sy_write::linter::Rules;
use sy_write::store::{State, Store};

use crate::api::{Shared, saved_json};

/// How long after a fix a change back counts as undoing it.
pub const FIGHT_WINDOW: Duration = Duration::from_secs(60);
/// How many changes back, within the window, set a file aside.
pub const FIGHT_LIMIT: usize = 2;
/// The baton checks whose fixes are written without review (D100): they only move text or add
/// links, and the loss guard checks each one before it's written.
pub const AUTO: [&str; 2] = ["batons.index", "batons.size"];
/// How long a baton must be still before its fix is written by itself.
pub const SETTLE: Duration = Duration::from_secs(120);

/// What conformance remembers between changes.
#[derive(Debug, Default)]
pub struct Conformance {
    /// Files fixes were applied to: when, and the file's hash before the fix.
    applied: BTreeMap<String, Vec<(Instant, String)>>,
    /// When each file was changed back.
    reverts: BTreeMap<String, Vec<Instant>>,
    /// Files set aside because something keeps undoing their fixes.
    pub contested: BTreeSet<String>,
    /// Batons waiting to be still for [`SETTLE`] before their fix is written; each is looked at
    /// again then.
    pub settling: BTreeSet<String>,
}

impl Conformance {
    /// Records an applied fix, so a change back can be recognized.
    pub fn applied(&mut self, path: &str, before_hash: &str, now: Instant) {
        let list = self.applied.entry(path.to_owned()).or_default();
        list.retain(|(t, _)| now.duration_since(*t) < FIGHT_WINDOW);
        list.push((now, before_hash.to_owned()));
    }

    /// A changed file and its hash now. True when this change sets the file aside.
    pub fn observe(&mut self, path: &str, hash_now: &str, now: Instant) -> bool {
        let undone = self.applied.get(path).is_some_and(|list| {
            list.iter()
                .any(|(t, before)| now.duration_since(*t) < FIGHT_WINDOW && before == hash_now)
        });
        if !undone {
            return false;
        }
        let reverts = self.reverts.entry(path.to_owned()).or_default();
        reverts.retain(|t| now.duration_since(*t) < FIGHT_WINDOW);
        reverts.push(now);
        reverts.len() >= FIGHT_LIMIT && self.contested.insert(path.to_owned())
    }

    /// Forgets a file's fixes: you undid them yourself, so the file going back isn't a fight.
    pub fn forget(&mut self, path: &str) {
        self.applied.remove(path);
    }

    /// Lets fixes be drafted for a file again.
    pub fn release(&mut self, path: &str) -> bool {
        self.reverts.remove(path);
        self.applied.remove(path);
        self.contested.remove(path)
    }

    /// The baton fixes for the changed files that are written without review (D100), as one
    /// proposal. Files set aside, and files a waiting proposal already changes, are left out.
    pub fn auto(
        &self,
        snap: &Snapshot,
        report: &CheckReport,
        changed: &BTreeSet<String>,
        waiting: &BTreeSet<String>,
        rules: &Rules,
    ) -> Option<sy_write::Proposal> {
        let issues: Vec<Issue> = report
            .issues
            .iter()
            .filter(|i| AUTO.contains(&i.check.as_str()) && i.fix_kind == "mechanical")
            .filter(|i| {
                i.nodes.iter().any(|n| {
                    changed.contains(n) && !self.contested.contains(n) && !waiting.contains(n)
                })
            })
            .cloned()
            .collect();
        if issues.is_empty() {
            return None;
        }
        let mut proposal = sy_check::fixes::fixes(snap, &issues, rules).proposal;
        proposal.why =
            "conformance: a baton broke the convention; its fix keeps every word (D100)".to_owned();
        (!proposal.changes.is_empty()).then_some(proposal)
    }

    /// The fixes for the issues in the changed files, as one proposal. Files set aside, and files
    /// a waiting proposal already changes, are left out.
    pub fn draft(
        &self,
        snap: &Snapshot,
        report: &CheckReport,
        changed: &BTreeSet<String>,
        waiting: &BTreeSet<String>,
        rules: &Rules,
    ) -> Option<sy_write::Proposal> {
        let wanted =
            |n: &String| changed.contains(n) && !self.contested.contains(n) && !waiting.contains(n);
        let issues: Vec<Issue> = report
            .issues
            .iter()
            .filter(|i| i.nodes.iter().any(wanted))
            .cloned()
            .collect();
        if issues.is_empty() {
            return None;
        }
        let mut proposal = sy_check::fixes::fixes(snap, &issues, rules).proposal;
        proposal.why = "conformance: a file changed and has a mechanical fix".to_owned();
        (!proposal.changes.is_empty()).then_some(proposal)
    }
}

/// Waiting proposals that changed files have moved past: a file isn't what the fix was drafted
/// from any more, so applying would be refused. Each is marked superseded and announced, and its
/// files come back for a fresh draft. Without this, a fix that went stale (you were typing when it
/// was applied) kept waiting and stopped any new fix for that file.
pub fn supersede(
    store: &Store,
    root: &std::path::Path,
    changed: &BTreeSet<String>,
) -> (Vec<Value>, BTreeSet<String>) {
    let (mut events, mut files) = (Vec::new(), BTreeSet::new());
    for mut saved in store.list().unwrap_or_default() {
        if saved.state != State::Proposed
            || !saved.changes.iter().any(|c| changed.contains(&c.path))
        {
            continue;
        }
        let moved = saved.changes.iter().any(|c| {
            let now = sy_model::text::read_capped(root.join(&c.path))
                .map(|b| blake3::hash(&b).to_hex().to_string())
                .ok();
            now.as_deref() != Some(c.before_hash.as_str())
        });
        if !moved {
            continue;
        }
        saved.state = State::Superseded;
        if store.update(&saved).is_ok() {
            files.extend(saved.changes.iter().map(|c| c.path.clone()));
            events.push(saved_json(&saved, false));
        }
    }
    (events, files)
}

/// The files that proposals still waiting for review change.
pub fn waiting_files(store: &Store) -> BTreeSet<String> {
    store
        .list()
        .unwrap_or_default()
        .iter()
        .filter(|s| s.state == State::Proposed)
        .flat_map(|s| s.changes.iter().map(|c| c.path.clone()))
        .collect()
}

/// Drafts the automatic fixes on request (Sean's UI review round 2, F22), not only after a change:
/// every mechanical issue in `report`, or only those of `checks`, whose file no waiting proposal
/// already changes, as one proposal saved for review. Nothing is written until it's accepted.
/// The answer: the saved proposal (or `null` when there was nothing to draft), how many issues it
/// fixes, and those left with the reason each has no automatic fix.
pub fn draft(
    shared: &Shared,
    report: &CheckReport,
    checks: Option<&[String]>,
    created: &str,
) -> Result<Value, String> {
    let store = shared.store.as_ref().ok_or("no proposal store")?;
    let ix = shared.index.lock().map_err(|e| e.to_string())?;
    let root = ix.root().to_path_buf();
    let snap = Snapshot::read(&ix).map_err(|e| e.to_string())?;
    let rules = Rules::load(&root);
    let waiting = waiting_files(store);
    let wanted: Vec<Issue> = report
        .issues
        .iter()
        .filter(|i| i.fix_kind == "mechanical")
        .filter(|i| checks.is_none_or(|c| c.iter().any(|k| k == &i.check)))
        .filter(|i| i.nodes.first().is_none_or(|n| !waiting.contains(n)))
        .cloned()
        .collect();
    let fixes = sy_check::fixes::fixes(&snap, &wanted, &rules);
    let left: Vec<Value> = fixes
        .left
        .iter()
        .map(|l| json!({"check": l.check, "path": l.path, "count": l.count, "why": l.why}))
        .collect();
    if fixes.proposal.effective().next().is_none() {
        return Ok(json!({"proposal": null, "fixed": 0, "left": left}));
    }
    let mut proposal = fixes.proposal;
    proposal.why = format!(
        "drafted on request: {} automatic {}",
        fixes.fixed.len(),
        if fixes.fixed.len() == 1 {
            "fix"
        } else {
            "fixes"
        }
    );
    let saved = store.save(&proposal, created).map_err(|e| e.to_string())?;
    Ok(json!({"proposal": saved_json(&saved, false), "fixed": fixes.fixed.len(), "left": left}))
}

/// What a check run that followed changes leads to.
#[derive(Debug, Default)]
pub struct After {
    /// To announce: `contested` for each file set aside, `applied` for a baton fix written by
    /// itself, and `proposal` for a new proposal.
    pub events: Vec<(&'static str, Value)>,
    /// Batons still being written: look at them again after [`SETTLE`].
    pub settle: Vec<String>,
}

/// After a check run that followed changes: notes the changed files that undo a recent fix,
/// writes the baton fixes that lose nothing (D100), then drafts the fixes for the rest and saves
/// them for review.
pub fn after_check(
    shared: &Shared,
    report: &CheckReport,
    changed: &BTreeSet<String>,
    created: &str,
) -> After {
    let mut out = After::default();
    let Ok(ix) = shared.index.lock() else {
        return out;
    };
    let root = ix.root().to_path_buf();
    let Ok(mut conformance) = shared.conformance.lock() else {
        return out;
    };
    let now = Instant::now();
    for path in changed {
        if let Ok(bytes) = sy_model::text::read_capped(root.join(path)) {
            let hash = blake3::hash(&bytes).to_hex().to_string();
            if conformance.observe(path, &hash, now) {
                out.events.push(("contested", json!({"path": path})));
            }
        }
    }
    let Some(store) = &shared.store else {
        return out;
    };
    let Ok(snap) = Snapshot::read(&ix) else {
        return out;
    };
    let rules = Rules::load(&root);
    // Fixes the changes made stale give way to fresh ones, for every file they covered.
    let (stale, refresh) = supersede(store, &root, changed);
    for data in stale {
        out.events.push(("superseded", data));
    }
    let widened: BTreeSet<String> = changed.union(&refresh).cloned().collect();
    let changed = &widened;
    let mut waiting = waiting_files(store);
    if let Some(proposal) = conformance.auto(&snap, report, changed, &waiting, &rules) {
        let files: BTreeSet<String> = proposal.changes.iter().map(|c| c.path.clone()).collect();
        let batons: Vec<String> = files
            .iter()
            .filter(|p| sy_check::batons::is_baton(p))
            .cloned()
            .collect();
        match sy_check::batons::loses(&proposal.changes) {
            Some(why) => {
                // It would lose something: a person decides.
                let mut p = proposal;
                p.why = format!("conformance: this baton fix waits for review, because {why}");
                if let Ok(saved) = store.save(&p, created) {
                    out.events.push(("proposal", saved_json(&saved, false)));
                }
            }
            None => match sy_write::apply(&root, &proposal, SETTLE) {
                Ok(done) => {
                    // Kept as an applied proposal, so it can be undone; with no record, it's put back.
                    let kept = store.save(&proposal, created).and_then(|mut saved| {
                        saved.state = State::Applied;
                        saved.written = done.written.iter().map(|c| c.path.clone()).collect();
                        saved.created_dirs = done.created_dirs.clone();
                        store.update(&saved).map(|()| saved)
                    });
                    match kept {
                        Ok(saved) => {
                            out.events.push(("applied", saved_json(&saved, false)));
                            let now = Instant::now();
                            for w in &done.written {
                                conformance.applied(&w.path, &w.before_hash, now);
                            }
                        }
                        Err(_) => {
                            let _ = sy_write::undo(&root, &done);
                        }
                    }
                }
                Err(sy_write::Refused::Busy(_)) => {
                    for b in batons {
                        if conformance.settling.insert(b.clone()) {
                            out.settle.push(b);
                        }
                    }
                }
                // It moved since the check read it: the change that moved it brings it back here.
                Err(_) => {}
            },
        }
        waiting.extend(files);
    }
    if let Some(proposal) = conformance.draft(&snap, report, changed, &waiting, &rules)
        && let Ok(saved) = store.save(&proposal, created)
    {
        out.events.push(("proposal", saved_json(&saved, false)));
    }
    out
}

/// A baton's wait is over: it can be looked at again.
pub fn settled(shared: &Shared, path: &str) {
    if let Ok(mut c) = shared.conformance.lock() {
        c.settling.remove(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fix_undone_twice_sets_the_file_aside() {
        let mut c = Conformance::default();
        let t0 = Instant::now();
        c.applied("a.md", "before", t0);
        assert!(!c.observe("a.md", "something else", t0 + Duration::from_secs(1)));
        assert!(
            !c.observe("a.md", "before", t0 + Duration::from_secs(2)),
            "once may be chance"
        );
        c.applied("a.md", "before", t0 + Duration::from_secs(3));
        assert!(
            c.observe("a.md", "before", t0 + Duration::from_secs(4)),
            "twice is a fight"
        );
        assert!(c.contested.contains("a.md"));
        assert!(
            !c.observe("a.md", "before", t0 + Duration::from_secs(5)),
            "said once"
        );
        assert!(c.release("a.md"));
        assert!(c.contested.is_empty());
        // Outside the window, a change back is just an edit.
        c.applied("b.md", "before", t0);
        let late = t0 + FIGHT_WINDOW + Duration::from_secs(1);
        assert!(!c.observe("b.md", "before", late));
    }
}
