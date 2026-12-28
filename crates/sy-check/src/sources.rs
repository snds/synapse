//! The drift audit as checks (Stage L item L2.5; plan 18 §4.5, T10; D234; security review LS5).
//!
//! Each item adopted from a source is pinned in `sources.lock`. These checks compare each one with
//! its pin (`sy_source::drift::audit`): the copy in the workspace, and what the sources' listener
//! saw upstream at its last check. They read only, and never reach the network.
//!
//! | Check | Severity | When |
//! |---|---|---|
//! | `sources.lock` | high | `sources.lock` doesn't read |
//! | `sources.local-drift` | medium | a copy was edited by hand (local drift, not upstream) |
//! | `sources.local-drift` | info | a hand edit the person kept; the change evaluator judges it |
//! | `sources.missing` | medium | nothing is where an adopted copy should be, or it can't be read |
//! | `sources.licence` | high | upstream no longer licenses the item for use (plan 18 T10) |
//! | `sources.licence` | low | upstream's licence changed and still allows use |
//! | `sources.upstream-drift` | low | the listener saw the item change or go upstream |
//! | `sources.disconnected` | info | the entry's source is no longer connected (kept for provenance) |
//!
//! Drift isn't an error (D234): a hand edit is a medium issue whose fix is a choice, kept or put
//! back, each a proposal with a `drift` record for the change evaluator. A workspace without
//! `sources.lock` has nothing to check.

use sy_source::drift::{self, Kind};

use crate::{Issue, Severity, Snapshot};

/// Adds the drift audit's issues.
pub fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let text = match std::fs::read_to_string(snap.root.join(sy_model::sources::FILE)) {
        Ok(t) => t,
        Err(_) => return,
    };
    let lock = match sy_model::sources::parse(&text) {
        Ok(l) => l,
        Err(e) => {
            issues.push(Issue::one(
                "sources.lock",
                Severity::High,
                "other",
                sy_model::sources::FILE,
                e.problems.join(" "),
                "Fix the records the message names; until then no adopted item can be checked.",
                "edit",
            ));
            return;
        }
    };
    let (found, state_error) = drift::audit_saved(&snap.root, &lock);
    issues.extend(found.iter().map(issue));
    if let Some(e) = state_error {
        issues.push(Issue::one(
            "sources.upstream-drift",
            Severity::Low,
            "stale",
            sy_model::sources::FILE,
            format!(
                "The sources' listener state can't be read, so upstream changes aren't shown: {e}"
            ),
            "Run a listener pass (sy sources check) to write it again.",
            "edit",
        ));
    }
}

/// One finding as an issue. Its node is the copy when there is one, else the lock.
pub fn issue(d: &drift::Drift) -> Issue {
    let node = d
        .path
        .clone()
        .unwrap_or_else(|| sy_model::sources::FILE.to_owned());
    let at = format!("{} {}", d.source, d.item);
    let (check, severity, category, fix, fix_kind) = match d.kind {
        Kind::Local => (
            "sources.local-drift",
            Severity::Medium,
            "other",
            format!(
                "Keep the edits (sy sources drift <workspace> {at} keep), or put the pinned bytes back (… put-back). Either is a proposal the change evaluator judges."
            ),
            "decide",
        ),
        Kind::Kept => (
            "sources.local-drift",
            Severity::Info,
            "other",
            "Nothing to do: the change evaluator closes it, or put the pinned bytes back."
                .to_owned(),
            "decide",
        ),
        Kind::Missing | Kind::Unreadable => (
            "sources.missing",
            Severity::Medium,
            "other",
            format!(
                "Put the pinned bytes back (sy sources drift <workspace> {at} put-back), or adopt it again."
            ),
            "decide",
        ),
        Kind::LicenceLost => (
            "sources.licence",
            Severity::High,
            "other",
            "Check whether you may still use the copy you have; replace or retire it if not."
                .to_owned(),
            "decide",
        ),
        Kind::LicenceChanged => (
            "sources.licence",
            Severity::Low,
            "other",
            "Check the new licence before taking the next update.".to_owned(),
            "decide",
        ),
        Kind::Upstream | Kind::Removed => (
            "sources.upstream-drift",
            Severity::Low,
            "stale",
            "Review the listener's update in the inbox, or leave the adopted item as it is."
                .to_owned(),
            "decide",
        ),
        Kind::Disconnected => (
            "sources.disconnected",
            Severity::Info,
            "other",
            "Nothing to do. Connect the source again to hear about its changes.".to_owned(),
            "decide",
        ),
    };
    Issue::one(
        check,
        severity,
        category,
        &node,
        d.summary.clone(),
        &fix,
        fix_kind,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sy_model::sources::{ItemKind, ItemRef, LockEntry, Mode, SourcesLock, content_hash};

    fn snap(root: &std::path::Path) -> Snapshot {
        Snapshot {
            files: Vec::new(),
            edges: Vec::new(),
            nested_repos: Vec::new(),
            root: root.to_path_buf(),
            migrated: true,
            tracked: None,
        }
    }

    fn run(root: &std::path::Path) -> Vec<Issue> {
        let mut out = Vec::new();
        check(&snap(root), &mut out);
        out
    }

    /// A workspace with one adopted skill whose source is no longer connected.
    fn workspace(text: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let skill = d.path().join("03-skills/tdd/SKILL.md");
        std::fs::create_dir_all(skill.parent().unwrap()).unwrap();
        std::fs::write(&skill, text).unwrap();
        let lock = SourcesLock {
            entries: vec![LockEntry {
                item: ItemRef {
                    source: "gone".into(),
                    path: "skills/tdd".into(),
                    kind: Some(ItemKind::Skill),
                    name: Some("tdd".into()),
                },
                kind: ItemKind::Skill,
                commit: Some("c007d5f0adf72a494a692739029ddd45c9d8a356".into()),
                version: None,
                hash: content_hash(skill.parent().unwrap()).unwrap(),
                licence: "MIT".into(),
                adopted: "2026-11-17".into(),
                mode: Mode::Copy,
                path: Some("03-skills/tdd".into()),
                combined_from: None,
                change: None,
                state: None,
                since: None,
                archived_to: None,
                detached: None,
                held: None,
                copy_hash: None,
            }],
            ..SourcesLock::default()
        };
        std::fs::write(d.path().join(sy_model::sources::FILE), lock.to_text()).unwrap();
        d
    }

    const SKILL: &str = "---\nname: tdd\nmetadata:\n  tier: spoke\n---\n# TDD\n";

    #[test]
    fn no_lock_means_nothing_to_check() {
        let d = tempfile::tempdir().unwrap();
        assert!(run(d.path()).is_empty());
    }

    #[test]
    fn a_lock_that_doesnt_read_is_high() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("sources.lock"), "{ nope").unwrap();
        let found = run(d.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].check, "sources.lock");
        assert_eq!(found[0].severity, Severity::High);
    }

    #[test]
    fn a_hand_edit_is_medium_local_drift_and_a_disconnected_source_is_info() {
        let d = workspace(SKILL);
        let found = run(d.path());
        let ids: Vec<(&str, Severity)> = found
            .iter()
            .map(|i| (i.check.as_str(), i.severity))
            .collect();
        assert_eq!(ids, [("sources.disconnected", Severity::Info)]);

        // Create's permanent ID line is not an edit (L6.8).
        std::fs::write(
            d.path().join("03-skills/tdd/SKILL.md"),
            sy_model::id::with_id(SKILL, "n-7f3k9q2m"),
        )
        .unwrap();
        assert_eq!(run(d.path()).len(), 1);

        std::fs::write(d.path().join("03-skills/tdd/SKILL.md"), "# Mine now\n").unwrap();
        let found = run(d.path());
        let local = found
            .iter()
            .find(|i| i.check == "sources.local-drift")
            .expect("local drift");
        assert_eq!(local.severity, Severity::Medium);
        assert_eq!(local.nodes, ["03-skills/tdd"]);
        assert_eq!(local.fix_kind, "decide");
        assert!(crate::change::plain(&local.check).is_some());

        std::fs::remove_dir_all(d.path().join("03-skills/tdd")).unwrap();
        assert!(run(d.path()).iter().any(|i| i.check == "sources.missing"));
    }
}
