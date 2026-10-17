//! Conformance (Stage 2 item 5; the workspace model's "Outside edits and conformance").
//!
//! - **After files change,** the mechanical fixes for the issues in those files are drafted as one
//!   proposal, saved for review and announced. Nothing is written until it's accepted.
//! - **A file a waiting proposal already changes** isn't drafted again.
//! - **It never fights another writer** (threat T4). When a file is changed back to how it was
//!   before one of its fixes, twice within a minute (a plugin undoing it), the file is set aside:
//!   no more fixes are drafted for it, and the service asks instead.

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

/// What conformance remembers between changes.
#[derive(Debug, Default)]
pub struct Conformance {
    /// Files fixes were applied to: when, and the file's hash before the fix.
    applied: BTreeMap<String, Vec<(Instant, String)>>,
    /// When each file was changed back.
    reverts: BTreeMap<String, Vec<Instant>>,
    /// Files set aside because something keeps undoing their fixes.
    pub contested: BTreeSet<String>,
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

/// After a check run that followed changes: notes the changed files that undo a recent fix, then
/// drafts the fixes for the rest and saves them for review. Returns the events to announce:
/// `contested` for each file set aside, and `proposal` for a new proposal.
pub fn after_check(
    shared: &Shared,
    report: &CheckReport,
    changed: &BTreeSet<String>,
    created: &str,
) -> Vec<(&'static str, Value)> {
    let mut events = Vec::new();
    let Ok(ix) = shared.index.lock() else {
        return events;
    };
    let root = ix.root().to_path_buf();
    let Ok(mut conformance) = shared.conformance.lock() else {
        return events;
    };
    let now = Instant::now();
    for path in changed {
        if let Ok(bytes) = sy_model::text::read_capped(root.join(path)) {
            let hash = blake3::hash(&bytes).to_hex().to_string();
            if conformance.observe(path, &hash, now) {
                events.push(("contested", json!({"path": path})));
            }
        }
    }
    let Some(store) = &shared.store else {
        return events;
    };
    let Ok(snap) = Snapshot::read(&ix) else {
        return events;
    };
    let rules = Rules::load(&root);
    let waiting = waiting_files(store);
    if let Some(proposal) = conformance.draft(&snap, report, changed, &waiting, &rules)
        && let Ok(saved) = store.save(&proposal, created)
    {
        events.push(("proposal", saved_json(&saved, false)));
    }
    events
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
