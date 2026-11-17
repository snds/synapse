//! Writing `sources.lock` (Stage L item L0.6): as a proposal a person applies, like every other
//! workspace write, so it has a diff, compare-and-swap and exact undo.
//!
//! - A lock equal to the one on disk gives no proposal, so an unchanged lock keeps its bytes.
//! - The text written is checked by the reader first; the writer never writes a lock it would
//!   refuse to read.
//! - The migration from Claude Code's plugin settings is a proposal too. A lock on disk that
//!   doesn't read is never overwritten by it.

use std::path::Path;

use sy_model::sources::migrate::{ClaudePlugins, Report, from_claude_plugins};
use sy_model::sources::{FILE, SourcesLock, parse};

use crate::{Change, Proposal};

/// The lock's bytes on disk, or none when there is no lock yet.
fn bytes(root: &Path) -> Result<Option<Vec<u8>>, String> {
    let path = crate::proposal::inside(root, FILE).map_err(|e| e.to_string())?;
    match sy_model::text::read_capped(&path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{FILE}: {e}")),
    }
}

fn read_bytes(b: &[u8]) -> Result<SourcesLock, String> {
    let text = std::str::from_utf8(b).map_err(|e| format!("{FILE}: not UTF-8: {e}"))?;
    parse(text).map_err(|e| e.to_string())
}

/// Reads the workspace's lock: none when there isn't one, an error when it doesn't validate.
pub fn read(root: &Path) -> Result<Option<SourcesLock>, String> {
    bytes(root)?.map(|b| read_bytes(&b)).transpose()
}

/// A proposal that makes the workspace's lock equal to `lock`, or none when it already is.
pub fn propose(
    root: &Path,
    lock: &SourcesLock,
    title: &str,
    why: &str,
) -> Result<Option<Proposal>, String> {
    let before = bytes(root)?;
    let wanted = lock.sorted();
    if let Some(b) = &before
        && read_bytes(b).is_ok_and(|now| now.sorted() == wanted)
    {
        return Ok(None);
    }
    let after = wanted.to_text();
    parse(&after).map_err(|e| format!("the new lock wouldn't read back: {e}"))?;
    Ok(Some(Proposal {
        title: title.to_owned(),
        why: why.to_owned(),
        changes: vec![Change::new(
            FILE,
            before.unwrap_or_default(),
            after.into_bytes(),
        )],
    }))
}

/// The migration from Claude Code's plugin settings, as a proposal (none when it would change
/// nothing), with its report. `today` is `YYYY-MM-DD`.
pub fn propose_migration(
    root: &Path,
    input: &ClaudePlugins,
    today: &str,
) -> Result<(Option<Proposal>, Report), String> {
    let now = read(root)?;
    let (lock, report) = from_claude_plugins(now.as_ref(), input, today);
    let mut why = String::from(
        "Claude Code's plugin settings, carried into sources.lock. A source is muted unless one \
         of its plugins is on.",
    );
    for n in &report.notes {
        why.push_str("\n- ");
        why.push_str(n);
    }
    let p = propose(root, &lock, "Bring plugin sources into sources.lock", &why)?;
    Ok((p, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{apply, undo};
    use serde_json::json;
    use std::time::Duration;

    fn input() -> ClaudePlugins {
        ClaudePlugins::from_files(
            Some(&json!({
                "enabledPlugins": {"build123d@vibecad": true, "claude-mem@thedotmack": false},
                "extraKnownMarketplaces": {
                    "vibecad": {"source": {"source": "git", "url": "https://github.com/rawwerks/VibeCAD.git"}}
                }
            })),
            Some(&json!({
                "thedotmack": {"source": {"source": "github", "repo": "thedotmack/claude-mem"}}
            })),
        )
    }

    #[test]
    fn migrate_apply_then_undo_restores_exact_bytes() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        // An existing lock written by hand: CRLF, its own order, extra spaces.
        let original = "{ \"version\": 1,\r\n  \"entries\": [],\r\n  \"sources\": [ {\"id\": \"vault\", \"kind\": \"workspace\", \"location\": \".\", \"enabled\": true, \"muted\": false, \"rank\": 1} ] }\r\n";
        std::fs::write(r.join(FILE), original).unwrap();

        let (p, report) = propose_migration(r, &input(), "2026-11-16").unwrap();
        let p = p.expect("a proposal");
        assert_eq!(report.added, ["vibecad", "thedotmack"]);
        assert!(
            p.diff().contains("+      \"id\": \"vibecad\""),
            "{}",
            p.diff()
        );
        let applied = apply(r, &p, Duration::ZERO).unwrap();
        let after = std::fs::read(r.join(FILE)).unwrap();
        let lock = read(r).unwrap().unwrap();
        assert_eq!(lock.to_text().as_bytes(), after.as_slice());
        assert!(lock.source("thedotmack").unwrap().muted);
        assert!(!lock.source("vibecad").unwrap().muted);
        assert_eq!(lock.source("vault").unwrap().rank, 1);

        // Running it again changes nothing.
        assert!(
            propose_migration(r, &input(), "2026-12-01")
                .unwrap()
                .0
                .is_none()
        );

        undo(r, &applied).unwrap();
        assert_eq!(std::fs::read(r.join(FILE)).unwrap(), original.as_bytes());
    }

    #[test]
    fn a_new_lock_is_created_and_undo_removes_it() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        let (p, _) = propose_migration(r, &input(), "2026-11-16").unwrap();
        let applied = apply(r, &p.unwrap(), Duration::ZERO).unwrap();
        assert!(read(r).unwrap().is_some());
        undo(r, &applied).unwrap();
        assert!(!r.join(FILE).exists());
    }

    #[test]
    fn an_unchanged_lock_keeps_its_bytes() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        // Valid but not in the written form: reading then writing it must not touch it.
        let odd = "{\"sources\":[],\"entries\":[],\"version\":1}";
        std::fs::write(r.join(FILE), odd).unwrap();
        let lock = read(r).unwrap().unwrap();
        assert!(propose(r, &lock, "t", "w").unwrap().is_none());
        assert_eq!(std::fs::read_to_string(r.join(FILE)).unwrap(), odd);
    }

    #[test]
    fn a_broken_lock_is_never_migrated_over() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::write(
            r.join(FILE),
            "{\"version\": 1, \"sources\": [{\"id\": \"x\"}], \"entries\": []}",
        )
        .unwrap();
        let err = propose_migration(r, &input(), "2026-11-16").unwrap_err();
        assert!(err.contains("source 1 (x)"), "{err}");
    }

    #[test]
    fn the_writer_refuses_a_lock_it_could_not_read_back() {
        let d = tempfile::tempdir().unwrap();
        let mut lock = SourcesLock::default();
        let (l, _) = from_claude_plugins(None, &input(), "2026-11-16");
        lock.sources = l.sources;
        lock.sources[0].id = "Not A Slug".into();
        let err = propose(d.path(), &lock, "t", "w").unwrap_err();
        assert!(err.contains("wouldn't read back"), "{err}");
    }

    #[test]
    fn a_moved_lock_refuses_the_proposal() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        let (p, _) = propose_migration(r, &input(), "2026-11-16").unwrap();
        std::fs::write(r.join(FILE), "{}").unwrap();
        assert!(matches!(
            apply(r, &p.unwrap(), Duration::ZERO),
            Err(crate::Refused::Moved(_))
        ));
    }
}
