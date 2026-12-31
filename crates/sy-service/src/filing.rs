//! Offers the filing rules (`sy_plan::filing`) to the open workspace, as one proposal to review.
//!
//! Every way in ends here: a workspace that was connected, one written by an import, and one with
//! an older version. Each version is offered once. A person who turned it down, undid it or took
//! the files out isn't asked again on this device.

use std::path::Path;
use std::time::Duration;

use sy_plan::filing::{RECORD, State};
use sy_write::store::{Saved, State as Stands, Store};

/// How long after the service starts: opening a workspace comes first.
pub const FIRST: Duration = Duration::from_secs(20);

/// Saves the proposal, if there's one to make that wasn't offered before. One still waiting that
/// no longer fits the files gives way to a fresh one.
pub fn offer(root: &Path, store: &Store, created: &str) -> Result<Option<Saved>, String> {
    let ready = match sy_plan::filing::look(root)? {
        State::Ready { proposal } => Some(proposal),
        _ => None,
    };
    let record = ready
        .as_ref()
        .and_then(|p| p.changes.iter().find(|c| c.path == RECORD))
        .map(|c| c.after_hash.clone());
    for mut s in store.list()? {
        let Some(theirs) = s.changes.iter().find(|c| c.path == RECORD && !c.removes) else {
            continue;
        };
        let same = record.as_ref() == Some(&theirs.after_hash);
        if s.state != Stands::Proposed {
            if same && s.state != Stands::Superseded {
                return Ok(None);
            }
            continue;
        }
        let fits = same
            && ready.as_ref().is_some_and(|p| {
                p.changes.len() == s.changes.len()
                    && p.changes.iter().all(|c| {
                        s.changes
                            .iter()
                            .any(|o| o.path == c.path && o.before_hash == c.before_hash)
                    })
            });
        if fits {
            return Ok(None);
        }
        s.state = Stands::Superseded;
        store.update(&s)?;
    }
    ready.map(|p| store.save(&p, created)).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setup() -> (tempfile::TempDir, tempfile::TempDir, Store) {
        let (ws, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::write(ws.path().join("AGENTS.md"), "# Kite\n\nWrite plainly.\n").unwrap();
        let store = Store::at(data.path());
        (ws, data, store)
    }

    #[test]
    fn it_is_offered_once_and_a_no_is_kept() {
        let (ws, _data, store) = setup();
        let mut saved = offer(ws.path(), &store, "2026-12-31T10:00:00Z")
            .unwrap()
            .unwrap();
        assert!(!ws.path().join(".sy").exists(), "nothing is written");
        assert!(
            offer(ws.path(), &store, "2026-12-31T10:01:00Z")
                .unwrap()
                .is_none()
        );
        for no in [Stands::Dismissed, Stands::Undone, Stands::Applied] {
            saved.state = no;
            store.update(&saved).unwrap();
            assert!(
                offer(ws.path(), &store, "2026-12-31T10:02:00Z")
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(store.list().unwrap().len(), 1);
    }

    #[test]
    fn a_waiting_one_follows_the_workspace() {
        let (ws, _data, store) = setup();
        let first = offer(ws.path(), &store, "2026-12-31T10:00:00Z")
            .unwrap()
            .unwrap();
        fs::write(ws.path().join("AGENTS.md"), "# Kite\n\nWrite briefly.\n").unwrap();
        let second = offer(ws.path(), &store, "2026-12-31T10:01:00Z")
            .unwrap()
            .unwrap();
        assert_ne!(first.id, second.id);
        assert_eq!(store.load(&first.id).unwrap().state, Stands::Superseded);
        // A rule of the workspace's own turned up: the waiting one is withdrawn, and none is made.
        fs::write(ws.path().join("AGENTS.md"), "File every task in Trello.\n").unwrap();
        assert!(
            offer(ws.path(), &store, "2026-12-31T10:02:00Z")
                .unwrap()
                .is_none()
        );
        assert_eq!(store.load(&second.id).unwrap().state, Stands::Superseded);
    }
}
