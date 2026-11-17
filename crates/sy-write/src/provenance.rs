//! Where an adopted or combined item came from (Stage L item L2.6; plan 18 §4.5, T3).
//!
//! The answer is read from two places, and nothing new is stored:
//!
//! - **`sources.lock`**: the item's entry gives its source, commit or version, content hash,
//!   licence, the date it was adopted, where it landed, and for a combined item `combined_from`.
//!   The source's own record gives where the source lives.
//! - **The change ledger**: the entry's `change` names the row that recorded the adoption
//!   ([`crate::ledger`] stamps it when the proposal is applied). The row gives its origin and
//!   time, and a later verdict for the same id says whether it was closed (an undo appends one).
//!
//! The copy's bytes are checked against the pin as well, so the answer says whether the copy
//! still matches what was adopted.
//!
//! [`adopting`] finds the saved proposal that adopted an item, so it can be reverted
//! ([`crate::ledger::revert`]).

use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use sy_model::sources::{HashCheck, ItemKind, ItemRef, LockEntry, Mode, SourcesLock};

use crate::ledger::LEDGER;
use crate::store::{Saved, State, Store};

/// One item's provenance: the answer to "where did this come from".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Provenance {
    /// The source's id in the lock, and the item's key in that source.
    pub source: String,
    pub item: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub kind: ItemKind,
    pub mode: Mode,
    /// Where the copy is in the workspace; none for a linked item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Where the source lives (its `location`), while it is still connected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// Whether the source is still in the lock. Disconnecting keeps what was adopted.
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The pinned content hash (`sha256:…`).
    pub hash: String,
    pub licence: String,
    /// The date it was adopted, `YYYY-MM-DD`.
    pub adopted: String,
    /// For a combined item: each item it took passages from, with that item's own pin when the
    /// lock has one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub combined_from: Vec<Member>,
    /// Whether the copy still matches its pin.
    pub pin: Pin,
    /// The change-ledger row that recorded it, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Row>,
}

/// One item a combined item took passages from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Member {
    pub item: ItemRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

/// The copy against its pin ([`LockEntry::check`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum Pin {
    Matches,
    /// Drift, not an error (D234): `found` is the hash on disk.
    Differs {
        found: String,
    },
    Missing,
    /// A linked item has no copy to check.
    Linked,
    /// The copy couldn't be read.
    Unreadable {
        error: String,
    },
}

/// The change-ledger row that recorded the item, and its closing verdict if it has one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub id: String,
    /// Absent when the ledger has no row with that id (the ledger was moved or trimmed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ts: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed: Option<Closed>,
}

/// The latest verdict on a row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Closed {
    pub verdict: String,
    pub ts: String,
    pub by: String,
}

/// The ledger's lines that read as JSON.
fn ledger(root: &Path) -> Vec<Value> {
    let Ok(path) = crate::proposal::inside(root, LEDGER) else {
        return Vec::new();
    };
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn row(lines: &[Value], id: &str) -> Row {
    let s = |v: &Value, k: &str| v[k].as_str().map(str::to_owned);
    let change = lines
        .iter()
        .find(|v| v["kind"] == "change" && v["id"] == id);
    let closed = lines
        .iter()
        .rev()
        .find(|v| v["kind"] == "verdict" && v["id"] == id)
        .map(|v| Closed {
            verdict: s(v, "verdict").unwrap_or_default(),
            ts: s(v, "ts").unwrap_or_default(),
            by: s(v, "by").unwrap_or_default(),
        });
    Row {
        id: id.to_owned(),
        ts: change.and_then(|v| s(v, "ts")),
        origin: change.and_then(|v| s(v, "origin")),
        closed,
    }
}

fn pin(root: &Path, e: &LockEntry) -> Pin {
    match e.check(root) {
        Ok(HashCheck::Matches) => Pin::Matches,
        Ok(HashCheck::Differs { found }) => Pin::Differs { found },
        Ok(HashCheck::Missing) => Pin::Missing,
        Ok(HashCheck::NotACopy) => Pin::Linked,
        Err(e) => Pin::Unreadable {
            error: e.to_string(),
        },
    }
}

fn of_entry(root: &Path, lock: &SourcesLock, lines: &[Value], e: &LockEntry) -> Provenance {
    let source = lock.source(&e.item.source);
    let combined_from = e
        .combined_from
        .iter()
        .flatten()
        .map(|m| {
            let own = lock
                .entries
                .iter()
                .find(|x| x.item.source == m.source && x.item.path == m.path);
            Member {
                item: m.clone(),
                commit: own.and_then(|x| x.commit.clone()),
                hash: own.map(|x| x.hash.clone()),
            }
        })
        .collect();
    Provenance {
        source: e.item.source.clone(),
        item: e.item.path.clone(),
        name: e.item.name.clone(),
        kind: e.kind,
        mode: e.mode,
        path: e.path.clone(),
        location: source.map(|s| s.location.clone()),
        connected: source.is_some(),
        commit: e.commit.clone(),
        version: e.version.clone(),
        hash: e.hash.clone(),
        licence: e.licence.clone(),
        adopted: e.adopted.clone(),
        combined_from,
        pin: pin(root, e),
        change: e.change.as_deref().map(|id| row(lines, id)),
    }
}

/// Every adopted or combined item's provenance, in the lock's order. Empty without a lock.
pub fn all(root: &Path) -> Result<Vec<Provenance>, String> {
    let Some(lock) = crate::sources::read(root)? else {
        return Ok(Vec::new());
    };
    let lines = ledger(root);
    Ok(lock
        .entries
        .iter()
        .map(|e| of_entry(root, &lock, &lines, e))
        .collect())
}

/// One item's provenance, by its source and key, or none when the lock has no entry for it.
pub fn of(root: &Path, source: &str, item: &str) -> Result<Option<Provenance>, String> {
    Ok(all(root)?
        .into_iter()
        .find(|p| p.source == source && p.item == item))
}

/// The provenance of the adopted item a workspace file belongs to: the entry whose copy is at
/// `path` or holds it. None for a file that is the workspace's own.
pub fn of_path(root: &Path, path: &str) -> Result<Option<Provenance>, String> {
    let path = path.trim_end_matches('/');
    Ok(all(root)?.into_iter().find(|p| {
        p.path.as_deref().is_some_and(|at| {
            path == at
                || path
                    .strip_prefix(at)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    }))
}

/// The applied proposal that adopted (or combined, or updated) the item `source`/`item`, which
/// [`crate::ledger::revert`] takes back. Found by the ledger row its lock entry names; for an
/// entry with no row (adopted before L2.6, or applied without a record), the latest applied
/// proposal whose lock change wrote exactly this entry. A sealed proposal is matched by its row
/// only.
pub fn adopting(root: &Path, store: &Store, source: &str, item: &str) -> Result<Saved, String> {
    let lock = crate::sources::read(root)?.ok_or("There's no sources.lock.")?;
    let entry = lock
        .entries
        .iter()
        .find(|e| e.item.source == source && e.item.path == item)
        .ok_or_else(|| {
            format!("{source}/{item} isn't adopted: sources.lock has no entry for it")
        })?;
    let applied: Vec<Saved> = store
        .list()?
        .into_iter()
        .filter(|s| s.state == State::Applied)
        .collect();
    if let Some(id) = &entry.change
        && let Some(s) = applied.iter().find(|s| {
            s.record
                .as_ref()
                .and_then(|r| r.ledger_id.as_ref())
                .is_some_and(|l| l == id)
        })
    {
        return Ok(s.clone());
    }
    applied
        .iter()
        .rev()
        .find(|s| {
            s.sealed.is_none()
                && s.changes.iter().any(|c| {
                    c.path == sy_model::sources::FILE
                        && sy_model::sources::parse(&c.after).is_ok_and(|l| {
                            l.entries.iter().any(|e| {
                                e.item.source == source
                                    && e.item.path == item
                                    && e.hash == entry.hash
                                    && e.mode == entry.mode
                            })
                        })
                })
        })
        .cloned()
        .ok_or_else(|| {
            format!(
                "No applied proposal adopted {source}/{item} as it is now, so there's nothing to revert. \
                 It may have been adopted by hand, or its proposal undone already."
            )
        })
}

#[cfg(test)]
mod tests;
