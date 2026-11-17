//! The change ledger's row for each applied proposal (Stage L item L1.5; plan 16, D182–D190).
//!
//! Every write Synapse's agent makes arrives as a proposal with an evaluator record
//! ([`Record`]): the guess, the test and the window. The record becomes a row of the workspace's
//! change ledger (`06-context/change-ledger.jsonl`) **when the proposal is applied**, not when it
//! is made:
//!
//! - **One write.** The row is appended in the same all-or-nothing apply as the proposal's own
//!   files ([`apply`]), so a change is never in the workspace without its row, nor a row without
//!   its change.
//! - **Built at apply time.** The row is appended to the ledger as it is then, so applying one
//!   proposal never makes another one's ledger line stale. Compare-and-swap still guards it.
//! - **Append-only.** Undo never edits the ledger. It puts the proposal's files back and appends
//!   a closing verdict for the row ([`undo`]): the owner undid it, so it can't hold.
//! - **Provenance stamps** (Stage L L2.6). A proposal that adds or changes a `sources.lock` entry
//!   has the entry name its row (`change`) in the same write, so an adopted or combined item can
//!   always say which row recorded it ([`crate::provenance`]).
//! - **Revert** ([`revert`]) is undo for one adoption after the lock moved on: only the lock
//!   parts the adoption touched go back, if they're still as it left them.
//!
//! The record is checked against the `change-effect` schema when the proposal is saved
//! ([`check_record`]), so a row the ledger would refuse never waits for review.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use sy_model::sources::{FILE as LOCK, SourcesLock};

use crate::proposal::{Applied, Change, Refused, inside};
use crate::store::{ORIGINS, Record, Saved};

/// Where the ledger lives in every workspace (D190).
pub const LEDGER: &str = "06-context/change-ledger.jsonl";

/// What an undo's closing verdict says. Its `by` is the owner: a person pressed Undo.
pub const UNDO_EVIDENCE: &str =
    "The owner undid this proposal in review; the change is no longer in the workspace.";

/// The model's schemas, compiled once per process.
fn schemas() -> Result<&'static sy_model::schema::Schemas, String> {
    static LOADED: std::sync::OnceLock<Result<sy_model::schema::Schemas, String>> =
        std::sync::OnceLock::new();
    LOADED
        .get_or_init(sy_model::schema::Schemas::load)
        .as_ref()
        .map_err(Clone::clone)
}

/// The change row a record becomes: `id`, `ts` (`YYYY-MM-DDTHH:MM:SSZ`) and `ref` (a commit or a
/// workspace path) are given; the rest is the record's.
pub fn row(r: &Record, id: &str, ts: &str, reference: &str) -> Value {
    let mut v = json!({
        "kind": "change", "id": id, "ts": ts, "ref": reference, "class": r.class,
        "guess": r.guess, "test": r.test, "window_days": r.window_days,
        "surface": r.surface, "family": r.family, "device": r.device, "origin": r.origin,
    });
    if let Some(f) = &r.fires {
        v["fires"] = json!(f);
    }
    if let Some(w) = r.window_sessions {
        v["window_sessions"] = json!(w);
    }
    if let Some(b) = r.baseline {
        v["baseline"] = json!(b);
    }
    if let Some(n) = &r.note {
        v["note"] = json!(n);
    }
    v
}

/// The closing verdict an undo appends for a row: `regressed`, by the owner.
pub fn undo_verdict(r: &Record, id: &str, ts: &str) -> Value {
    json!({
        "kind": "verdict", "id": id, "ts": ts, "verdict": "regressed",
        "evidence": UNDO_EVIDENCE, "by": "owner",
        "surface": r.surface, "family": r.family, "device": r.device,
    })
}

/// Why the change ledger would refuse a record, or nothing. Checked against the `change-effect`
/// schema with a stand-in id, time and ref, so only the record's own fields can fail.
pub fn check_record(r: &Record) -> Result<(), String> {
    if !ORIGINS.contains(&r.origin.as_str()) {
        return Err(format!(
            "the change record's origin {:?} isn't one of {}",
            r.origin,
            ORIGINS.join(", ")
        ));
    }
    let probe = row(r, "sy-record-check", "2026-01-01T00:00:00Z", ".");
    schemas()?
        .validate("change-effect", &probe)
        .map_err(|errs| {
            format!(
                "the change ledger would refuse this record: {}",
                errs.into_iter().next().unwrap_or_default()
            )
        })
}

/// The change ids already in a ledger's text.
fn ids(text: &str) -> std::collections::BTreeSet<String> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["kind"] == "change")
        .filter_map(|v| v["id"].as_str().map(str::to_owned))
        .collect()
}

/// A ledger id for a proposal: `sy-<its id>`, cut to the schema's 64 characters, with a number
/// after it when the ledger already has that id (another device's store counts from 001 too).
pub fn row_id(proposal_id: &str, ledger: &str) -> String {
    let mut base: String = format!("sy-{}", proposal_id.to_ascii_lowercase())
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    base.truncate(58);
    let base = base.trim_end_matches('-').to_owned();
    let taken = ids(ledger);
    if !taken.contains(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !taken.contains(id))
        .expect("a free id")
}

/// Text with rows appended, one JSON object per line, after a final newline.
pub fn appended(before: &str, rows: &[Value]) -> String {
    let mut out = before.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    for r in rows {
        out.push_str(&r.to_string());
        out.push('\n');
    }
    out
}

/// The ledger's bytes now, or none.
fn current(root: &Path) -> Result<Vec<u8>, Refused> {
    let path = inside(root, LEDGER)?;
    match std::fs::read(&path) {
        Ok(b) => Ok(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(Refused::Io(format!("{LEDGER}: {e}"))),
    }
}

/// Applies a saved proposal, all or nothing, with its change-ledger row when it carries a record
/// (Stage L L1.5). The row is appended to the ledger as it is now; a proposal that already
/// changes the ledger (a session rule's own row, L3.8) gets the row after its own. On success
/// the record names its row (`ledger_id`); the caller saves the proposal's new state.
/// A course correction (L3.7) writes its notice in the same write, and keeps it among its changes.
///
/// `ts` is the time in the ledger's form, `YYYY-MM-DDTHH:MM:SSZ`.
pub fn apply(
    root: &Path,
    saved: &mut Saved,
    quiet: Duration,
    ts: &str,
) -> Result<Applied, Refused> {
    let mut proposal = saved.proposal().map_err(Refused::Io)?;
    let mut new_row = None;
    if let Some(record) = saved.record.clone().filter(|r| r.ledger_id.is_none()) {
        check_record(&record).map_err(Refused::Io)?;
        let reference = proposal
            .effective()
            .map(|c| c.path.clone())
            .find(|p| p != LEDGER)
            .unwrap_or_else(|| LEDGER.to_owned());
        match proposal.changes.iter().position(|c| c.path == LEDGER) {
            Some(i) => {
                let own = &proposal.changes[i];
                let text = String::from_utf8_lossy(&own.after).into_owned();
                let id = row_id(&saved.id, &text);
                let after = appended(&text, &[row(&record, &id, ts, &reference)]);
                proposal.changes[i] = Change::new(LEDGER, own.before.clone(), after.into_bytes());
                stamp_lock(&mut proposal.changes, &id);
                new_row = Some(id);
            }
            None => {
                let before = current(root)?;
                let text = String::from_utf8(before.clone())
                    .map_err(|_| Refused::Io(format!("{LEDGER} isn't UTF-8 text")))?;
                let id = row_id(&saved.id, &text);
                let after = appended(&text, &[row(&record, &id, ts, &reference)]);
                proposal
                    .changes
                    .push(Change::new(LEDGER, before, after.into_bytes()));
                stamp_lock(&mut proposal.changes, &id);
                new_row = Some(id);
            }
        }
    }
    // A course correction's notice, in the same write (Stage L L3.7).
    let ledger_id = new_row
        .clone()
        .or_else(|| saved.record.as_ref().and_then(|r| r.ledger_id.clone()));
    let notice = crate::correction::written(root, saved, &proposal, ts, ledger_id.as_deref())?;
    if let Some((_, c)) = &notice {
        proposal.changes.push(c.clone());
    }
    let done = crate::apply(root, &proposal, quiet)?;
    if let Some(id) = new_row {
        let r = saved.record.as_mut().expect("a record");
        r.ledger_id = Some(id);
        r.ledger_ts = Some(ts.to_owned());
    }
    if let Some((n, c)) = notice {
        crate::correction::keep(saved, n, &c);
    }
    Ok(done)
}

/// The lock change among `changes`, if any, with its new and changed entries naming the ledger
/// row `id` (L2.6). The stamp is fixed by the row id, so undo can work it out again.
fn stamp_lock(changes: &mut [Change], id: &str) {
    if let Some(c) = changes.iter_mut().find(|c| c.path == LOCK && !c.removes)
        && let Some(after) = crate::sources::stamp(&c.before, &c.after, id)
    {
        *c = Change::new(LOCK, std::mem::take(&mut c.before), after);
    }
}

/// Undoes an applied proposal. With a ledger row, the ledger is never edited: the proposal's own
/// files go back (compare and swap, exactly as [`crate::undo`]) and a closing verdict is appended
/// to the ledger in the same write. Without one, it is [`crate::undo`].
pub fn undo(root: &Path, saved: &Saved, ts: &str) -> Result<(), Refused> {
    undo_inner(root, saved, ts, false)
}

/// Reverts an applied adoption or combine (L2.6): [`undo`], except that `sources.lock` may have
/// moved on since (another item adopted, say). Then only the entries, sources and preference
/// lists this proposal changed go back, and only when each is still as it left it; the rest of the
/// lock stays. Every other file is put back exactly, and folders the proposal made go when empty.
pub fn revert(root: &Path, saved: &Saved, ts: &str) -> Result<(), Refused> {
    undo_inner(root, saved, ts, true)
}

fn undo_inner(root: &Path, saved: &Saved, ts: &str, take_back: bool) -> Result<(), Refused> {
    let mut applied = saved.applied().map_err(Refused::Io)?;
    let row = saved
        .record
        .as_ref()
        .and_then(|r| r.ledger_id.as_ref().map(|id| (r, id)));
    if let Some((_, id)) = row {
        // What applying wrote to the lock carried the stamp; the saved text doesn't.
        stamp_lock(&mut applied.written, id);
    }
    if take_back {
        take_back_lock(root, &mut applied)?;
    }
    let Some((record, id)) = row else {
        return crate::undo(root, &applied);
    };
    applied.written.retain(|c| c.path != LEDGER);
    let before = current(root)?;
    let text = String::from_utf8(before.clone())
        .map_err(|_| Refused::Io(format!("{LEDGER} isn't UTF-8 text")))?;
    let after = appended(&text, &[undo_verdict(record, id, ts)]);
    crate::proposal::undo_with(
        root,
        &applied,
        vec![Change::new(LEDGER, before, after.into_bytes())],
    )
}

/// When the lock moved since `applied` wrote it, its change becomes "from the lock now to the lock
/// now with this proposal's parts taken back" ([`crate::sources::take_back`]).
fn take_back_lock(root: &Path, applied: &mut Applied) -> Result<(), Refused> {
    let Some(c) = applied
        .written
        .iter_mut()
        .find(|c| c.path == LOCK && !c.removes)
    else {
        return Ok(());
    };
    let path = inside(root, LOCK)?;
    let now = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(Refused::Moved(LOCK.to_owned()));
        }
        Err(e) => return Err(Refused::Io(format!("{LOCK}: {e}"))),
    };
    if now == c.after {
        return Ok(());
    }
    let read = |b: &[u8]| -> Result<SourcesLock, Refused> {
        if b.is_empty() {
            return Ok(SourcesLock::default());
        }
        std::str::from_utf8(b)
            .ok()
            .and_then(|t| sy_model::sources::parse(t).ok())
            .ok_or_else(|| Refused::Moved(LOCK.to_owned()))
    };
    let target = crate::sources::take_back(&read(&now)?, &read(&c.before)?, &read(&c.after)?)
        .map_err(Refused::Moved)?;
    *c = Change::new(LOCK, target.to_text().into_bytes(), now);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Proposal;
    use crate::store::{Meta, Store};

    fn record() -> Record {
        Record {
            origin: "correct".into(),
            class: "other".into(),
            guess: "The plan says the day Sean asked for.".into(),
            test: json!({"type": "repeat", "pattern": "plan-day"}),
            window_days: 14,
            surface: "synapse".into(),
            family: "claude".into(),
            device: "mbp".into(),
            fires: None,
            window_sessions: None,
            baseline: None,
            note: None,
            ledger_id: None,
            ledger_ts: None,
        }
    }

    fn saved_proposal(store: &Store, r: &Path, rec: Option<Record>) -> Saved {
        std::fs::write(r.join("a.md"), "one\n").unwrap();
        let p = Proposal {
            title: "Set a".into(),
            why: "w".into(),
            changes: vec![Change::new("a.md", b"one\n".to_vec(), b"two\n".to_vec())],
        };
        store
            .save_with(
                &p,
                "2026-11-16T10:00:00Z",
                &Meta {
                    record: rec,
                    ..Meta::default()
                },
            )
            .unwrap()
    }

    #[test]
    fn applying_writes_the_row_and_undo_closes_it() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let r = ws.path();
        let store = Store::at(data.path());
        let mut saved = saved_proposal(&store, r, Some(record()));
        let done = apply(r, &mut saved, Duration::ZERO, "2026-11-16T10:05:00Z").unwrap();
        assert_eq!(std::fs::read_to_string(r.join("a.md")).unwrap(), "two\n");
        let written: Vec<&str> = done.written.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(written, ["a.md", LEDGER]);
        let id = saved.record.as_ref().unwrap().ledger_id.clone().unwrap();
        assert_eq!(id, "sy-001-set-a");
        let ledger = std::fs::read_to_string(r.join(LEDGER)).unwrap();
        let row: Value = serde_json::from_str(ledger.lines().next().unwrap()).unwrap();
        assert_eq!(row["origin"], "correct");
        assert_eq!(row["ref"], "a.md");
        schemas().unwrap().validate("change-effect", &row).unwrap();

        saved.state = crate::store::State::Applied;
        saved.written = done.written.iter().map(|c| c.path.clone()).collect();
        // Another proposal appends to the ledger meanwhile: undo still works, and edits nothing.
        std::fs::write(r.join(LEDGER), format!("{ledger}{{\"later\":1}}\n")).unwrap();
        undo(r, &saved, "2026-11-16T11:00:00Z").unwrap();
        assert_eq!(std::fs::read_to_string(r.join("a.md")).unwrap(), "one\n");
        let after = std::fs::read_to_string(r.join(LEDGER)).unwrap();
        assert!(after.starts_with(&ledger), "append-only: {after}");
        let last: Value = serde_json::from_str(after.lines().last().unwrap()).unwrap();
        assert_eq!(
            (
                last["kind"].as_str(),
                last["id"].as_str(),
                last["by"].as_str()
            ),
            (Some("verdict"), Some(id.as_str()), Some("owner"))
        );
        schemas().unwrap().validate("change-effect", &last).unwrap();
    }

    #[test]
    fn a_proposal_without_a_record_writes_no_row() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(data.path());
        let mut saved = saved_proposal(&store, ws.path(), None);
        apply(
            ws.path(),
            &mut saved,
            Duration::ZERO,
            "2026-11-16T10:05:00Z",
        )
        .unwrap();
        assert!(!ws.path().join(LEDGER).exists());
    }

    #[test]
    fn a_moved_file_writes_neither_the_change_nor_the_row() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let r = ws.path();
        let store = Store::at(data.path());
        let mut saved = saved_proposal(&store, r, Some(record()));
        std::fs::write(r.join("a.md"), "edited\n").unwrap();
        assert!(matches!(
            apply(r, &mut saved, Duration::ZERO, "2026-11-16T10:05:00Z"),
            Err(Refused::Moved(_))
        ));
        assert!(!r.join(LEDGER).exists());
        assert!(saved.record.unwrap().ledger_id.is_none());
    }

    #[test]
    fn a_record_the_ledger_refuses_is_refused_at_save() {
        let data = tempfile::tempdir().unwrap();
        let store = Store::at(data.path());
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![Change::new("a.md", vec![], b"x\n".to_vec())],
        };
        for bad in [
            Record {
                origin: "whim".into(),
                ..record()
            },
            Record {
                guess: "short".into(),
                ..record()
            },
            Record {
                window_days: 0,
                ..record()
            },
            Record {
                test: json!({"type": "vibes"}),
                ..record()
            },
        ] {
            let meta = Meta {
                record: Some(bad),
                ..Meta::default()
            };
            assert!(store.save_with(&p, "now", &meta).is_err());
        }
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn ids_are_unique_in_the_ledger() {
        let ledger = r#"{"kind":"change","id":"sy-001-set-a"}"#;
        assert_eq!(row_id("001-set-a", ""), "sy-001-set-a");
        assert_eq!(row_id("001-set-a", ledger), "sy-001-set-a-2");
        assert!(row_id(&"x".repeat(100), "").len() <= 64);
    }

    #[test]
    fn a_proposal_that_writes_its_own_row_gets_the_record_after_it() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let r = ws.path();
        let store = Store::at(data.path());
        let own = "{\"kind\":\"change\",\"id\":\"rule-x\"}\n";
        let p = Proposal {
            title: "Add rule".into(),
            why: "w".into(),
            changes: vec![Change::new(LEDGER, vec![], own.as_bytes().to_vec())],
        };
        let mut saved = store
            .save_with(
                &p,
                "now",
                &Meta {
                    record: Some(record()),
                    ..Meta::default()
                },
            )
            .unwrap();
        apply(r, &mut saved, Duration::ZERO, "2026-11-16T10:05:00Z").unwrap();
        let text = std::fs::read_to_string(r.join(LEDGER)).unwrap();
        assert!(text.starts_with(own));
        assert_eq!(text.lines().count(), 2);
    }
}
