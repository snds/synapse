//! The growth loop in the service (Stage L item L7.1; plan 18 §5.5): propose → apply → archive.
//!
//! When a change's window closes with a verdict, [`sy_check::growth`] works out the follow-up:
//! keep it and archive what it replaced (holds), revert it (regressed), or retire what it added
//! (dead). The service saves each one as a proposal with Synapse's fence (LS7), review context
//! and a `grow` record ([`tick`]). Nothing is written until a person applies it.
//!
//! [`view`] gives SY-52 its three lists (to review, on trial, archived) and the follow-ups that
//! are blocked, each with why.

use std::path::Path;

use serde_json::{Value, json};
use sy_write::store::{Saved, Store};

/// The loop's inputs for a workspace: its archive folder and Synapse's fence.
fn context(root: &Path, now: &str) -> Result<(String, sy_write::store::Fence), String> {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect)?;
    let archive = sy_harness::steward::archive_dir(&layout, root);
    let fence = sy_harness::steward::Steward::open(root, layout, None, &[], now)?.fence();
    Ok((archive, fence))
}

/// The store's proposals, opened with the device's key where it can be: a sealed one that stays
/// sealed can't give its exact revert, and the loop says so.
pub(crate) fn opened(store: &Store, key: Option<&age::x25519::Identity>) -> Vec<Saved> {
    store
        .list()
        .unwrap_or_default()
        .into_iter()
        .map(|s| match key {
            Some(k) if s.sealed.is_some() => s.open(k).unwrap_or(s),
            _ => s,
        })
        .collect()
}

fn who() -> sy_check::growth::Who {
    let w = crate::reviewed::who(None);
    sy_check::growth::Who {
        surface: w.surface,
        family: w.family,
        device: w.device,
    }
}

/// Proposes the follow-up for every change whose window closed and has none yet. Returns the
/// proposals saved.
pub fn tick(
    root: &Path,
    store: &Store,
    key: Option<&age::x25519::Identity>,
) -> Result<Vec<Saved>, String> {
    let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    let (archive, fence) = context(root, &now)?;
    let who = who();
    let today = chrono::Local::now().date_naive().to_string();
    let l = sy_check::growth::Loop {
        root,
        archive: &archive,
        today: &today,
        who: &who,
        fence: Some(&fence),
    };
    let made = sy_check::growth::propose(store, &l, &opened(store, key), &now)?;
    Ok(made.into_iter().filter_map(|(_, s)| s).collect())
}

/// SY-52's view: every proposal placed in the loop, and the follow-ups that are blocked.
pub fn view(
    root: &Path,
    store: &Store,
    key: Option<&age::x25519::Identity>,
) -> Result<Value, String> {
    let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    let today = chrono::Local::now().date_naive().to_string();
    let ledger = std::fs::read_to_string(root.join(sy_write::ledger::LEDGER)).unwrap_or_default();
    let saved = opened(store, key);
    let items = sy_check::growth::stages(&saved, &ledger, &today);
    let (archive, fence) = context(root, &now)?;
    let who = who();
    let l = sy_check::growth::Loop {
        root,
        archive: &archive,
        today: &today,
        who: &who,
        fence: Some(&fence),
    };
    let pending: Vec<Value> = sy_check::growth::follow_ups(&l, &ledger, &saved)
        .into_iter()
        .map(|u| {
            json!({"change": u.change, "verdict": u.verdict, "step": u.step,
                "title": u.proposal.as_ref().map(|(p, _)| p.title.clone()),
                "blocked": u.blocked})
        })
        .collect();
    Ok(json!({"items": items, "pending": pending}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sy_write::ledger::{LEDGER, appended};

    #[test]
    fn the_tick_saves_a_grow_proposal_with_the_fence_and_records_nothing_twice() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let r = ws.path();
        std::fs::create_dir_all(r.join("06-context")).unwrap();
        std::fs::write(r.join("old.md"), "---\ntitle: Old\n---\nOld.\n").unwrap();
        std::fs::write(
            r.join("new.md"),
            "---\ntitle: New\nrelations:\n  refutes: \"[[old]]\"\n---\nNew.\n",
        )
        .unwrap();
        let rows = [
            json!({"kind": "change", "id": "c1", "ts": "2026-11-01T10:00:00Z", "ref": "new.md",
                "class": "rule", "guess": "Sessions follow the new rule only.",
                "test": {"type": "none"}, "window_days": 14, "surface": "synapse",
                "family": "claude", "device": "mbp", "origin": "correct"}),
            json!({"kind": "verdict", "id": "c1", "ts": "2026-11-15T10:00:00Z",
                "verdict": "holds", "evidence": "the owner closed it", "by": "owner",
                "surface": "synapse", "family": "synapse", "device": "mbp"}),
        ];
        std::fs::write(r.join(LEDGER), appended("", &rows)).unwrap();
        let store = Store::at(data.path());
        let made = tick(r, &store, None).unwrap();
        assert_eq!(made.len(), 1);
        let s = &made[0];
        assert!(s.fence.is_some(), "Synapse's fence");
        assert!(sy_check::proposals::missing(s).is_empty());
        assert_eq!(s.record.as_ref().unwrap().origin, "grow");
        assert!(s.changes.iter().any(|c| c.path == "_archive/old.md"));
        assert!(r.join("old.md").exists(), "nothing written before review");
        assert!(tick(r, &store, None).unwrap().is_empty(), "once");
        let v = view(r, &store, None).unwrap();
        assert_eq!(v["items"][0]["stage"], "review");
        assert_eq!(v["items"][0]["step"], "archive");
        assert_eq!(v["pending"], json!([]));
    }
}
