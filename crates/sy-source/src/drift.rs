//! The drift audit (Stage L item L2.5; plan 18 §4.5, T10; D234; security review LS5).
//!
//! Every adopted item is pinned in `sources.lock`: source, commit (or version), content hash and
//! licence. The audit compares what is there now with those pins and says what moved, and where:
//!
//! - **Local drift** ([`Kind::Local`]): the copy in the workspace no longer hashes to its pin, so
//!   someone edited it by hand. It is never called upstream drift. Create's permanent ID line is
//!   not an edit ([`sy_model::sources::hashes_without_ids`]).
//! - **A kept edit** ([`Kind::Kept`]): a hand edit the person chose to keep. It is recorded in
//!   `.sy/drift/` ([`KEPT`]) and judged by the change evaluator like any other change.
//! - **A missing copy** ([`Kind::Missing`]).
//! - **Upstream drift** ([`Kind::Upstream`], [`Kind::Removed`]): read from the listener's last
//!   listing (L2.3), never fetched here, so the audit runs offline. The listener has already
//!   raised the update, at most one proposal, or stopped it for the adopt gate.
//! - **A source no longer connected** ([`Kind::Disconnected`]): its entries stay, for provenance.
//! - **Licences** ([`Kind::LicenceLost`], [`Kind::LicenceChanged`]): the licence the listener last
//!   read upstream against the pinned one. A source that loses its licence drops out: the
//!   listener raises no update from it (plan 18 T10).
//!
//! **Drift isn't an error (D234).** It becomes a change-evaluator record: [`keep`] records a hand
//! edit as kept, and [`put_back`] rebuilds the pinned bytes in a scratch folder ([`rebuild`]) and
//! puts them back. Both are proposals with a `drift` record ([`drift_record`]); nothing here
//! writes the workspace.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sy_model::sources::{HashCheck, LockEntry, Mode, SourceKind, SourcesLock, State as LifeState};
use sy_write::{Change, Proposal};

use crate::catalog::licence;
use crate::listen::{self, Scratch, State, files_of, join};
use crate::tree::Where;
use crate::{Context, slug};

/// Where kept edits are recorded: `.sy/drift/<source>/<item>.json`, one small record each.
pub const KEPT: &str = ".sy/drift";

/// What moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "DriftKind")]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The copy was edited by hand: it matches neither its pin nor an edit the person kept.
    Local,
    /// The copy differs from its pin by an edit the person chose to keep.
    Kept,
    /// Nothing is where the copy should be.
    Missing,
    /// The copy can't be read: a symlink in it, or a path outside the workspace.
    Unreadable,
    /// The listener's last listing shows the item changed upstream since its pin.
    Upstream,
    /// The listener's last listing no longer lists the item.
    Removed,
    /// The entry names a source that is no longer connected. Kept for provenance.
    Disconnected,
    /// Upstream no longer grants a licence that allows use, though the pin's did.
    LicenceLost,
    /// Upstream's licence differs from the pinned one, and still allows use.
    LicenceChanged,
}

/// One thing the audit found about one adopted item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "SourceDrift")]
pub struct Drift {
    pub kind: Kind,
    pub source: String,
    /// The item's key in its source.
    pub item: String,
    /// Where the copy is in the workspace; none for a linked item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    /// The pinned hash.
    pub pinned: String,
    /// The copy's hash now, for local drift and a kept edit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub found: Option<String>,
    /// What the listener saw upstream: a content hash, or `commit:`, `tree:` or `version:`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub upstream: Option<String>,
    /// The proposal the listener raised for the upstream change, if one waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub proposal: Option<String>,
    /// The upstream change waits at the adopt gate instead of a proposal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    /// The pinned licence and the one upstream now, for a licence change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub licence: Option<(String, String)>,
    /// One plain sentence.
    pub summary: String,
}

/// A hand edit the person kept (`.sy/drift/<source>/<item>.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub source: String,
    pub item: String,
    pub path: String,
    /// The pin the edit was kept against. A new pin (an update applied) ends the record.
    pub pin: String,
    /// The copy's hash with the edit.
    pub kept: String,
    /// YYYY-MM-DD.
    pub date: String,
}

/// Where an entry's kept-edit record lives.
pub fn kept_path(entry: &LockEntry) -> String {
    let mut item = slug(&entry.item.path);
    if item.is_empty() {
        item = "root".to_owned();
    }
    format!("{KEPT}/{}/{item}.json", slug(&entry.item.source))
}

fn read_kept(root: &Path, entry: &LockEntry) -> Option<Kept> {
    let b = std::fs::read(root.join(kept_path(entry))).ok()?;
    serde_json::from_slice(&b).ok()
}

/// A licence the audit can rely on: not `NONE` and not `NOASSERTION`.
fn known(spdx: &str) -> bool {
    !matches!(spdx.trim(), "" | "NONE" | "NOASSERTION")
}

/// Whether an upstream licence change takes away the right to use the item: the pin's licence
/// allowed use, and the one upstream now is none, unreadable, or one that is never copied.
pub fn lost(pinned: &str, now: &str) -> bool {
    let usable = |s: &str| known(s) && licence::class(s) != licence::Class::Never;
    usable(pinned) && !usable(now)
}

fn short(h: &str) -> String {
    crate::adopt::short_hash(h)
}

/// Audits every adopted item in `lock` against its pin, its copy under `root`, and the
/// listener's last listing in `state`. It reads only: no network, no writes. Sorted by source,
/// item, then kind.
pub fn audit(root: &Path, lock: &SourcesLock, state: Option<&State>) -> Vec<Drift> {
    let mut out = Vec::new();
    for e in &lock.entries {
        // An archived item's files moved and a tombstone's are gone, both on purpose: neither has
        // a copy to compare.
        if e.held.is_some() || matches!(e.state, Some(LifeState::Archived | LifeState::Deleted)) {
            continue;
        }
        let base = |kind: Kind, summary: String| Drift {
            kind,
            source: e.item.source.clone(),
            item: e.item.path.clone(),
            path: e.path.clone().filter(|_| e.mode == Mode::Copy),
            pinned: e.hash.clone(),
            found: None,
            upstream: None,
            proposal: None,
            stopped: false,
            licence: None,
            summary,
        };
        let name = format!("{}/{}", e.item.source, e.item.path);

        // The copy, against its pin.
        match e.check(root) {
            Ok(HashCheck::Matches | HashCheck::NotACopy) => {}
            Ok(HashCheck::Missing) => out.push(base(
                Kind::Missing,
                format!(
                    "{name} is adopted, but nothing is at {}.",
                    e.path.as_deref().unwrap_or("its place")
                ),
            )),
            Ok(HashCheck::Differs { found }) => {
                let kept = read_kept(root, e).filter(|k| {
                    k.pin == e.hash && k.kept == found && Some(&k.path) == e.path.as_ref()
                });
                let mut d = match &kept {
                    Some(k) => base(
                        Kind::Kept,
                        format!(
                            "{} holds edits you kept on {}; the change evaluator is judging them.",
                            k.path, k.date
                        ),
                    ),
                    None => base(
                        Kind::Local,
                        format!(
                            "{} was edited by hand since it was adopted from {name}: it is {} now, pinned at {}. Upstream didn't change it.",
                            e.path.as_deref().unwrap_or("the copy"),
                            short(&found),
                            short(&e.hash)
                        ),
                    ),
                };
                d.found = Some(found);
                out.push(d);
            }
            Err(err) => out.push(base(
                Kind::Unreadable,
                format!("{name}: its copy can't be compared with its pin: {err}."),
            )),
        }

        let Some(source) = lock.source(&e.item.source) else {
            out.push(base(
                Kind::Disconnected,
                format!(
                    "{name} came from {}, which is no longer connected. Its entry stays, so you can see where it came from.",
                    e.item.source
                ),
            ));
            continue;
        };
        // A parked item keeps its copy, but nobody is following its upstream.
        if matches!(source.kind, SourceKind::Workspace | SourceKind::HoldingArea) || !e.tracked() {
            continue;
        }

        // Upstream, as the listener saw it last.
        let Some(st) = state.and_then(|s| s.sources.get(&source.id)) else {
            continue;
        };
        let raised = state.and_then(|s| s.raised.get(&format!("{}/{}", source.id, e.item.path)));
        if let Some(seen) = &st.seen {
            match seen.items.get(&e.item.path) {
                None => out.push(base(
                    Kind::Removed,
                    format!(
                        "{} no longer lists {}. Your adopted {} stays as it is.",
                        source.id,
                        e.item.path,
                        if e.mode == Mode::Copy { "copy" } else { "link" }
                    ),
                )),
                Some(s) => {
                    let moved = s.print.as_deref().filter(|p| {
                        if p.starts_with("sha256:") {
                            *p != e.hash
                        } else if let Some(c) = p.strip_prefix("commit:") {
                            e.commit.as_deref().is_some_and(|pin| pin != c)
                        } else if let Some(v) = p.strip_prefix("version:") {
                            e.version.as_deref().is_some_and(|pin| pin != v)
                        } else {
                            false
                        }
                    });
                    if let Some(p) = moved {
                        let r = raised.filter(|r| r.upstream == p);
                        let then = match r {
                            Some(r) if r.stopped => {
                                "The update waits for you at the adopt gate.".to_owned()
                            }
                            Some(r) => format!("Proposal {} brings it in.", r.proposal),
                            None if source.muted => {
                                "The source is muted, so no proposal is made.".to_owned()
                            }
                            None => "The listener will propose it.".to_owned(),
                        };
                        let mut d = base(
                            Kind::Upstream,
                            format!(
                                "{} changed {} upstream since you adopted it. {then}",
                                source.id, e.item.path
                            ),
                        );
                        d.upstream = Some(p.to_owned());
                        d.proposal = r.filter(|r| !r.stopped).map(|r| r.proposal.clone());
                        d.stopped = r.is_some_and(|r| r.stopped);
                        out.push(d);
                    }
                }
            }
        }
        if let Some(now) = st.licences.get(&e.item.path)
            && !licence::same(&e.licence, now)
        {
            let gone = lost(&e.licence, now);
            let mut d = base(
                if gone {
                    Kind::LicenceLost
                } else {
                    Kind::LicenceChanged
                },
                if gone {
                    format!(
                        "{} no longer licenses {} for use ({} now, {} when adopted). No update comes from it until it does.",
                        source.id, e.item.path, now, e.licence
                    )
                } else {
                    format!(
                        "{}'s licence for {} changed upstream: {} now, {} when adopted.",
                        source.id, e.item.path, now, e.licence
                    )
                },
            );
            d.licence = Some((e.licence.clone(), now.clone()));
            out.push(d);
        }
    }
    out.sort_by(|a, b| (&a.source, &a.item, a.kind).cmp(&(&b.source, &b.item, b.kind)));
    out
}

/// [`audit`] with the listener's saved state for this workspace, when there is one.
pub fn audit_saved(root: &Path, lock: &SourcesLock) -> (Vec<Drift>, Option<String>) {
    let (state, err) = match listen::state_path(root).map(|p| State::load(&p)) {
        Some(Ok(s)) => (Some(s), None),
        Some(Err(e)) => (None, Some(e)),
        None => (None, None),
    };
    (audit(root, lock, state.as_ref()), err)
}

// ---------------------------------------------------------------------------------------------
// Acting on drift

fn entry<'a>(lock: &'a SourcesLock, source: &str, item: &str) -> Result<&'a LockEntry, String> {
    lock.entries
        .iter()
        .find(|e| e.item.source == source && e.item.path == item)
        .ok_or_else(|| format!("{source}/{item} isn't adopted"))
}

/// Rebuilds an adopted item's pinned bytes in a scratch folder in the cache, never in the
/// workspace: the source read at its pinned commit when it is in git, else as it is now. The
/// bytes count only if they hash to the pin. Returns each file by its path in the item (a
/// one-file item is the empty path).
pub fn rebuild(
    lock: &SourcesLock,
    entry: &LockEntry,
    cx: &Context,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let source = lock.source(&entry.item.source).ok_or_else(|| {
        format!(
            "{} is no longer connected, so its pinned bytes can't be rebuilt. Connect it again first.",
            entry.item.source
        )
    })?;
    let mut tries = Vec::new();
    if let Some(c) = &entry.commit
        && matches!(
            source.kind,
            SourceKind::GitRepo | SourceKind::PluginMarketplace
        )
        && matches!(Where::of(&source.location, cx), Ok(Where::Git(_)))
    {
        let mut at = source.clone();
        at.git_ref = Some(c.clone());
        tries.push(at);
    }
    tries.push(source.clone());
    let mut last = String::new();
    for s in &tries {
        let got = crate::list(s, cx).map_err(|e| e.to_string()).and_then(|l| {
            let item = l
                .items
                .iter()
                .find(|i| i.path == entry.item.path)
                .ok_or_else(|| format!("{} doesn't list {}", s.id, entry.item.path))?;
            let scratch = Scratch::new(cx)?;
            let f = crate::fetch(s, item, cx, &scratch.0).map_err(|e| e.to_string())?;
            if f.hash != entry.hash {
                return Err(format!(
                    "{} holds {} now, not the pinned {}",
                    entry.item.path,
                    short(&f.hash),
                    short(&entry.hash)
                ));
            }
            files_of(&f.path)
        });
        match got {
            Ok(files) => return Ok(files),
            Err(e) => last = e,
        }
    }
    Err(format!(
        "The pinned bytes of {}/{} can't be rebuilt: {last}. Keep your edits, or take the upstream update instead.",
        entry.item.source, entry.item.path
    ))
}

/// The proposal that puts an adopted copy back to its pinned bytes, rebuilt in a scratch folder
/// ([`rebuild`]). A markdown file that carries a permanent ID keeps it. A kept-edit record for
/// the item goes too.
pub fn put_back(
    root: &Path,
    lock: &SourcesLock,
    source: &str,
    item: &str,
    cx: &Context,
) -> Result<Proposal, String> {
    let e = entry(lock, source, item)?;
    let Some(rel) = e.path.as_deref().filter(|_| e.mode == Mode::Copy) else {
        return Err(format!(
            "{source}/{item} is linked, not copied; there is nothing to put back"
        ));
    };
    if e.check(root).map_err(|err| err.to_string())? == HashCheck::Matches {
        return Err(format!(
            "{rel} already matches its pin; there is nothing to put back"
        ));
    }
    let pinned = rebuild(lock, e, cx)?;
    let at = sy_write::proposal::inside(root, rel).map_err(|err| err.to_string())?;
    let now = files_of(&at)?;
    let mut changes = Vec::new();
    for (f, bytes) in &pinned {
        let before = now.get(f).cloned().unwrap_or_default();
        let after = keep_id(f, rel, bytes, &before);
        if before != after || !now.contains_key(f) {
            changes.push(Change::new(&join(rel, f), before, after));
        }
    }
    for (f, before) in &now {
        if !pinned.contains_key(f) {
            changes.push(Change::remove(&join(rel, f), before.clone()));
        }
    }
    let kept = kept_path(e);
    if let Ok(b) = std::fs::read(root.join(&kept)) {
        changes.push(Change::remove(&kept, b));
    }
    Ok(Proposal {
        title: format!("Put back {rel} as adopted from {source}"),
        why: format!(
            "{rel} was edited by hand since it was adopted. This puts back the bytes pinned at {}, rebuilt from {source}; the diff shows the edits it removes.",
            short(&e.hash)
        ),
        changes,
    })
}

/// The pinned bytes of one file, with the permanent ID the copy carries now, if it carries one.
fn keep_id(f: &str, rel: &str, pinned: &[u8], now: &[u8]) -> Vec<u8> {
    let name = if f.is_empty() { rel } else { f };
    if !name.ends_with(".md") {
        return pinned.to_vec();
    }
    let (Ok(p), Ok(n)) = (std::str::from_utf8(pinned), std::str::from_utf8(now)) else {
        return pinned.to_vec();
    };
    let id = sy_model::id::without_id(n)
        .map(|(_, id)| id)
        .or_else(|| id_in(n));
    match id {
        Some(id) if sy_model::id::undo_with_id(p).is_empty() => {
            // Where the copy has it: first in the frontmatter, or as Create puts it in a skill.
            if n.starts_with("---\nid: ") {
                sy_model::id::with_id(p, &id).into_bytes()
            } else {
                sy_model::id::with_id_for_copy(p, &id).into_bytes()
            }
        }
        _ => pinned.to_vec(),
    }
}

/// A permanent ID in a text's frontmatter, on its own `id:` line, top level or under `metadata`.
fn id_in(text: &str) -> Option<String> {
    let fm = text.strip_prefix("---\n")?;
    let fm = &fm[..fm.find("\n---")?];
    fm.lines()
        .filter_map(|l| l.trim_start().strip_prefix("id: "))
        .map(str::trim)
        .find(|id| sy_model::id::is_valid(id))
        .map(str::to_owned)
}

/// The proposal that keeps a hand edit to an adopted copy: it records the edit in
/// `.sy/drift/` ([`KEPT`]), so the audit reports it as kept and the change evaluator judges it.
/// The pin is untouched, so upstream changes are still found.
pub fn keep(
    root: &Path,
    lock: &SourcesLock,
    source: &str,
    item: &str,
    today: &str,
) -> Result<Proposal, String> {
    if !sy_model::notice::is_date(today) {
        return Err(format!("{today} isn't YYYY-MM-DD"));
    }
    let e = entry(lock, source, item)?;
    let Some(rel) = e.path.as_deref().filter(|_| e.mode == Mode::Copy) else {
        return Err(format!(
            "{source}/{item} is linked, not copied; it has no edits to keep"
        ));
    };
    let found = match e.check(root).map_err(|err| err.to_string())? {
        HashCheck::Differs { found } => found,
        HashCheck::Missing => return Err(format!("nothing is at {rel}")),
        _ => return Err(format!("{rel} matches its pin; there are no edits to keep")),
    };
    let record = Kept {
        source: source.to_owned(),
        item: item.to_owned(),
        path: rel.to_owned(),
        pin: e.hash.clone(),
        kept: found.clone(),
        date: today.to_owned(),
    };
    let path = kept_path(e);
    let before = std::fs::read(root.join(&path)).unwrap_or_default();
    let mut after = serde_json::to_string_pretty(&record).map_err(|err| err.to_string())?;
    after.push('\n');
    let mut changes = vec![Change::new(&path, before, after.into_bytes())];
    if e.copy_hash.is_some() {
        // The edited copy is the approved one now.
        let mut new = lock.clone();
        for x in new.entries.iter_mut().filter(|x| x.item == e.item) {
            x.copy_hash = Some(found.clone());
        }
        let l = sy_write::sources::propose(root, &new, "", "")?;
        changes.extend(l.map(|p| p.changes).unwrap_or_default());
    }
    Ok(Proposal {
        title: format!("Keep your edits to {rel}"),
        why: format!(
            "{rel} was edited by hand since it was adopted from {source} ({} now, pinned at {}). This keeps the edits; the pin stays, so changes upstream still show.",
            short(&found),
            short(&e.hash)
        ),
        changes,
    })
}

/// The evaluator record for acting on drift (plan 16; origin `drift`). No test can prove a hand
/// edit helps, or that putting it back does, so its test is `none` and only the owner closes it.
pub fn drift_record(p: &Proposal, family: &str, device: &str) -> sy_write::store::Record {
    sy_write::store::Record {
        origin: "drift".to_owned(),
        class: "other".to_owned(),
        guess: format!(
            "{}: the adopted item serves its job at least as well as before.",
            p.title
        ),
        test: serde_json::json!({"type": "none"}),
        window_days: 14,
        surface: "synapse".to_owned(),
        family: family.to_owned(),
        device: device.to_owned(),
        fires: None,
        window_sessions: None,
        baseline: None,
        note: Some("A hand edit to an adopted item, found by the drift audit (L2.5).".to_owned()),
        ledger_id: None,
        ledger_ts: None,
    }
}
