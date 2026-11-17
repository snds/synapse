//! Who has seen a notice (Stage L item L5.2; plan 18 §3.3, D240): the marks behind "a notice clears
//! once an agent on that project has seen it".
//!
//! - **Not a workspace write.** Marking happens at every session start, so it would be one
//!   proposal per session. The marks are this machine's live state instead, a table in
//!   `hub.sqlite` (`docs/model/session-rules.md`, "Notices: who has seen one").
//! - **Recorded by session start.** `sy prime` shows the notice block, then marks the notices it
//!   showed ([`mark`]). The next session's block reads the marks ([`marks`]) and leaves them out.
//! - **Advisory, like the rest of the hub** (D239, LS11). A hub that can't be read gives no marks,
//!   so a notice shows again; one that can't be written loses the mark, with the same result.
//!   Neither stops a session.
//! - **This machine only,** until the event stream and transport carry the marks (L5.8, L5.9).

use std::collections::BTreeMap;

use rusqlite::params;
use serde::Serialize;

use crate::registry::Store;
use crate::store::err;

/// One session that saw a notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mark {
    pub session: String,
    pub surface: Option<String>,
    /// When, as an ISO 8601 time.
    pub at: String,
}

/// Records that `session` (through `surface`) was shown each notice in `ids`. A notice it already
/// saw keeps its first mark.
pub fn mark(
    store: &Store,
    ids: &[String],
    session: &str,
    surface: Option<&str>,
    at: &str,
) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    for id in ids {
        tx.execute(
            "INSERT OR IGNORE INTO notices_seen (notice, session, surface, at) VALUES (?1, ?2, ?3, ?4)",
            params![id, session, surface, at],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}

/// Every mark, by notice id, oldest first. With nothing stored yet, none, and nothing is made on
/// disk.
pub fn marks(store: &Store) -> Result<BTreeMap<String, Vec<Mark>>, String> {
    let mut out: BTreeMap<String, Vec<Mark>> = BTreeMap::new();
    if !store.db().exists() {
        return Ok(out);
    }
    let conn = store.open()?;
    let mut stmt = conn
        .prepare("SELECT notice, session, surface, at FROM notices_seen ORDER BY at, session")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Mark {
                    session: r.get(1)?,
                    surface: r.get(2)?,
                    at: r.get(3)?,
                },
            ))
        })
        .map_err(err)?;
    for row in rows {
        let (id, m) = row.map_err(err)?;
        out.entry(id).or_default().push(m);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_kept_once_per_session_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("hub"));
        assert!(marks(&store).unwrap().is_empty());
        assert!(!store.db().exists(), "reading makes nothing");
        let ids = vec!["n-moved".to_owned(), "n-split".to_owned()];
        mark(
            &store,
            &ids,
            "cc-1",
            Some("claude-code"),
            "2026-11-16T10:00:00Z",
        )
        .unwrap();
        mark(
            &store,
            &ids[..1],
            "cc-1",
            Some("claude-code"),
            "2026-11-16T11:00:00Z",
        )
        .unwrap();
        mark(
            &store,
            &ids[..1],
            "cx-2",
            Some("codex"),
            "2026-11-16T12:00:00Z",
        )
        .unwrap();
        mark(&store, &[], "cx-3", None, "2026-11-16T12:00:00Z").unwrap();
        let m = marks(&store).unwrap();
        assert_eq!(m["n-moved"].len(), 2);
        assert_eq!(
            m["n-moved"][0].at, "2026-11-16T10:00:00Z",
            "the first mark stays"
        );
        assert_eq!(m["n-split"][0].surface.as_deref(), Some("claude-code"));
        // The registry beside it is untouched.
        assert!(store.read().unwrap().sessions.is_empty());
    }

    #[test]
    fn a_broken_hub_gives_an_error_never_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let hub = dir.path().join("hub");
        std::fs::create_dir_all(&hub).unwrap();
        std::fs::write(hub.join(crate::store::DB), "not a database").unwrap();
        let store = Store::at(&hub);
        assert!(marks(&store).is_err());
        assert!(mark(&store, &["n".to_owned()], "s", None, "2026-11-16T10:00:00Z").is_err());
    }
}
