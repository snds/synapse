//! The listener on the tray service's schedule (Stage L item L2.3; plan 18 §4.3).
//!
//! Once a minute the service asks which connected sources are due a check (each at its own
//! `listener.every`, once a day by default) and lists each through its connector. What changed
//! goes to the listener's inbox (SY-25) in the app's data folder; an adopted item whose upstream
//! moved gets at most one proposal, and only when its source isn't muted (security review LS5).
//! The workspace itself is never written here. The rules are in [`sy_source::listen`].

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use sy_source::listen::{self, Pass};

/// How often the service asks which sources are due.
pub const TICK: Duration = Duration::from_secs(60);

/// One pass over the workspace at `root`, with the app's own cache and data folders.
pub fn tick(root: &Path, store: &sy_write::store::Store) -> Result<Pass, String> {
    let cache = sy_source::Context::default_cache().ok_or("no cache folder")?;
    let state = listen::state_path(root).ok_or("no data folder")?;
    let cx = sy_source::Context::new(root, cache);
    // Each update arrives with its review context and an `adopt` record (L1.5, X3).
    let layout = sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect)?;
    let meta = |p: &sy_write::Proposal| meta_for(root, &layout, p);
    let store = listen::WithMeta { store, meta: &meta };
    listen::run(root, &cx, &state, &store, chrono::Utc::now(), false)
}

/// What one of the listener's proposals is saved with (L1.5, X3): its review context and an
/// `adopt` evaluator record.
pub fn meta_for(
    root: &Path,
    layout: &sy_model::layout::Layout,
    p: &sy_write::Proposal,
) -> sy_write::store::Meta {
    sy_write::store::Meta {
        fence: None,
        review: Some(crate::reviewed::review(
            root,
            layout,
            None,
            p,
            &chrono::Utc::now().to_rfc3339(),
        )),
        record: Some(listen::adopt_record(
            p,
            crate::reviewed::SURFACE,
            &crate::reviewed::device(),
        )),
        notice: None,
        asked: None,
    }
}

/// The `listener` event a pass sends, when it found something: counts and ids only, never the
/// sources' text. None when nothing is new.
pub fn event(pass: &Pass) -> Option<Value> {
    if pass.entries.is_empty() && pass.proposals.is_empty() {
        return None;
    }
    let mut sources: Vec<&str> = pass.entries.iter().map(|e| e.source.as_str()).collect();
    sources.dedup();
    Some(json!({
        "entries": pass.entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
        "sources": sources,
        "proposals": pass.proposals,
        "adopted": pass.entries.iter().filter(|e| e.adopted()).count(),
        // Updates that wait for the adopt gate (L2.4): hidden text, or a hook or MCP server.
        "gated": pass.stopped.len(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_pass_sends_nothing() {
        assert!(event(&Pass::default()).is_none());
    }

    #[test]
    fn the_event_carries_ids_and_counts_only() {
        let pass = Pass {
            checked: vec!["up".into()],
            entries: vec![listen::Entry {
                id: "up-abc".into(),
                source: "up".into(),
                at: "2026-11-16T10:00:00Z".into(),
                muted: true,
                from: listen::Point::default(),
                to: listen::Point::default(),
                changes: vec![],
                read: false,
            }],
            proposals: vec![],
            stopped: vec![],
            failed: vec![],
        };
        let e = event(&pass).unwrap();
        assert_eq!(e["entries"], json!(["up-abc"]));
        assert_eq!(e["sources"], json!(["up"]));
        assert_eq!(e["adopted"], 0);
        // The notification names no source unless Settings allows details.
        let n = crate::notices::for_event("listener", &e, false).unwrap();
        assert!(!n.body.contains("up"), "{}", n.body);
        assert_eq!(n.link, "sy-app://sources?tab=listener");
        let d = crate::notices::for_event("listener", &e, true).unwrap();
        assert_eq!(d.body, "Changed: up.");
        assert_eq!(
            crate::notices::switch_for("listener"),
            Some(("notify.upkeep", true))
        );
    }
}
