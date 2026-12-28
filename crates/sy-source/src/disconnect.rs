//! Disconnecting a source, and fetching a deleted item again (skill sources design, 2026-12-21).
//!
//! **Disconnecting never deletes anything.** [`disconnect`] is one proposal:
//!
//! - The source leaves `sources.lock`, and so does every preference that named its items.
//! - **Copied items** stay where they are, in whatever state they were, marked `detached` with the
//!   day. Their origin stays in the entry, so the lock still says where each came from.
//! - **Linked items** have no files of their own, so the person makes one choice for all of them
//!   ([`Linked`]): **snapshot** (the default) copies each one's pinned bytes into the workspace,
//!   checked against its pin, so it keeps working exactly as it did and only update linking
//!   stops; **archive** marks each one archived.
//! - **A snapshot that can't be made** (the pinned bytes can't be read, the kind has no home
//!   folder, or the place is taken) leaves that item linked and detached, and [`Plan::kept`] says
//!   why, so the consent card can name it. Nothing is lost: connecting the source again brings
//!   it back.
//!
//! - **The exports** ([`crate::export`]) are written in the same proposal, so the items keep a
//!   record in `skills-lock.json`, the marketplace and `apm.yml`, outside Synapse.
//!
//! **Fetching again** ([`refetch`]) takes a tombstone back to active: a copy's bytes are rebuilt
//! at the pin ([`crate::drift::rebuild`]) and placed where they were. The source must be
//! connected.

use std::path::Path;

use serde::Serialize;
use sy_model::layout::Layout;
use sy_model::sources::{LockEntry, Mode, SourceKind, SourcesLock, State};
use sy_write::{Change, Proposal};

use crate::listen::join;
use crate::{Context, Item};

/// What happens to a disconnected source's linked items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linked {
    /// Copy each one into the workspace at its pin (the default).
    Snapshot,
    /// Mark each one archived.
    Archive,
}

impl Linked {
    pub fn parse(s: &str) -> Option<Linked> {
        match s {
            "snapshot" => Some(Linked::Snapshot),
            "archive" => Some(Linked::Archive),
            _ => None,
        }
    }
}

/// One linked item that stays linked, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Kept {
    pub item: String,
    pub why: String,
}

/// A disconnect, ready to propose.
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub proposal: Proposal,
    /// Copied items that are now detached, by key.
    pub detached: Vec<String>,
    /// Linked items copied in, by key, with where each landed.
    pub snapshotted: Vec<(String, String)>,
    /// Linked items marked archived, by key.
    pub archived: Vec<String>,
    /// Linked items left linked.
    pub kept: Vec<Kept>,
    /// What the export into `skills-lock.json`, the marketplace and `apm.yml` adds, so the
    /// items keep a record outside Synapse ([`crate::export`]).
    pub export: crate::export::Report,
}

/// What a disconnect would do to a source's linked items, before the person chooses: how many
/// there are. Copied items are listed too, since they become detached either way.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Ask {
    pub copied: Vec<String>,
    pub linked: Vec<String>,
}

/// The consent card's facts for disconnecting `source`.
pub fn ask(lock: &SourcesLock, source: &str) -> Result<Ask, String> {
    lock.source(source)
        .ok_or_else(|| format!("{source} isn't connected"))?;
    let mut a = Ask::default();
    for e in lock.entries.iter().filter(|e| e.item.source == source) {
        match e.mode {
            Mode::Copy => a.copied.push(e.item.path.clone()),
            Mode::Link => a.linked.push(e.item.path.clone()),
        }
    }
    Ok(a)
}

/// The changes that write an item's rebuilt files at `place`, or why they can't.
fn place_files(
    root: &Path,
    lock: &SourcesLock,
    e: &LockEntry,
    place: &str,
    cx: &Context,
) -> Result<Vec<Change>, String> {
    if sy_write::lifecycle::occupied(root, place)? {
        return Err(format!("{place} is already there"));
    }
    let mut files = crate::drift::rebuild(lock, e, cx)?;
    if let Some(s) = lock.source(&e.item.source) {
        crate::stamp_origin(
            &s.location,
            &e.item.path,
            None,
            e.kind,
            e.commit.as_deref(),
            &e.licence,
            &mut files,
        );
    }
    Ok(files
        .iter()
        .map(|(f, bytes)| Change::new(&join(place, f), Vec::new(), bytes.clone()))
        .collect())
}

fn name_of(e: &LockEntry) -> String {
    sy_write::lifecycle::name_of(e)
}

/// The proposal that disconnects `source`: see the module notes. `layout` places snapshots as
/// adopting would ([`crate::adopt::default_place`]). `today` is `YYYY-MM-DD`.
pub fn disconnect(
    root: &Path,
    lock: &SourcesLock,
    source: &str,
    linked: Linked,
    layout: Option<&Layout>,
    today: &str,
    cx: &Context,
) -> Result<Plan, String> {
    let s = lock
        .source(source)
        .ok_or_else(|| format!("{source} isn't connected"))?;
    if s.kind == SourceKind::Workspace {
        return Err(format!(
            "{source} is this workspace itself; it can't be disconnected"
        ));
    }
    let mut new = lock.clone();
    new.sources.retain(|x| x.id != source);
    for p in &mut new.prefer {
        p.items.retain(|r| r.source != source);
    }
    new.prefer.retain(|p| p.items.len() >= 2);
    // An integration goes with the source it was added from, and loses any part another one gave.
    new.integrations.retain(|i| i.id != source);
    for i in &mut new.integrations {
        i.parts.retain(|p| p.source != source);
    }
    new.integrations.retain(|i| !i.parts.is_empty());

    let mut changes = Vec::new();
    let mut plan = Plan {
        proposal: Proposal {
            title: String::new(),
            why: String::new(),
            changes: Vec::new(),
        },
        detached: Vec::new(),
        snapshotted: Vec::new(),
        archived: Vec::new(),
        kept: Vec::new(),
        export: crate::export::Report::default(),
    };
    for e in new.entries.iter_mut().filter(|e| e.item.source == source) {
        if e.detached.is_none() {
            e.detached = Some(today.to_owned());
        }
        let key = e.item.path.clone();
        // Only an active or parked link needs a choice; an archived or deleted one is settled.
        let open = matches!(e.state, None | Some(State::Parked));
        match (e.mode, linked) {
            (Mode::Copy, _) => plan.detached.push(key),
            (Mode::Link, _) if !open => plan.detached.push(key),
            (Mode::Link, Linked::Archive) => {
                e.state = Some(State::Archived);
                e.since = Some(today.to_owned());
                plan.archived.push(key);
            }
            (Mode::Link, Linked::Snapshot) => {
                let item = Item::new(key.clone(), e.kind, name_of(e));
                let got = crate::adopt::default_place(root, layout, &item)
                    .and_then(|place| Ok((place.clone(), place_files(root, lock, e, &place, cx)?)));
                match got {
                    Ok((place, files)) => {
                        changes.extend(files);
                        e.mode = Mode::Copy;
                        e.path = Some(place.clone());
                        plan.snapshotted.push((key, place));
                    }
                    Err(why) => plan.kept.push(Kept { item: key, why }),
                }
            }
        }
    }

    let mut why = format!(
        "{source} is disconnected. Nothing is deleted, and every item it gave keeps its origin in sources.lock; only update checks stop."
    );
    if !plan.snapshotted.is_empty() {
        why.push_str(&format!(
            "\n- Copied in at their pins: {}.",
            plan.snapshotted
                .iter()
                .map(|(k, p)| format!("{k} to {p}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !plan.archived.is_empty() {
        why.push_str(&format!("\n- Archived: {}.", plan.archived.join(", ")));
    }
    for k in &plan.kept {
        why.push_str(&format!(
            "\n- {} stays linked: {}. Connect {source} again to use it.",
            k.item, k.why
        ));
    }
    let (exported, report) = crate::export::changes(
        root,
        &new,
        std::slice::from_ref(s),
        &crate::export::Format::ALL,
    )?;
    if !report.added.is_empty() {
        why.push_str(&format!(
            "\n- Listed in {}, so other tools can keep updating them.",
            report
                .added
                .iter()
                .map(|(f, _)| *f)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    changes.extend(exported);
    plan.export = report;
    let title = format!("Disconnect {source}");
    let lockp = sy_write::sources::propose(root, &new, &title, &why)?
        .ok_or_else(|| "nothing would change".to_owned())?;
    changes.extend(lockp.changes);
    plan.proposal = Proposal {
        title,
        why,
        changes,
    };
    Ok(plan)
}

/// The proposal that fetches a deleted item again and makes it active: a copy's pinned bytes are
/// rebuilt and placed where it was; a link only needs its source connected.
pub fn refetch(
    root: &Path,
    lock: &SourcesLock,
    source: &str,
    item: &str,
    cx: &Context,
) -> Result<Proposal, String> {
    let label = format!("{source}/{item}");
    let mut new = lock.clone();
    let e = new
        .entries
        .iter_mut()
        .find(|e| e.item.source == source && e.item.path == item)
        .ok_or_else(|| format!("{label} isn't adopted"))?;
    if e.state != Some(State::Deleted) {
        return Err(format!(
            "{label} isn't deleted, so there is nothing to fetch again"
        ));
    }
    if lock.source(source).is_none() {
        return Err(format!(
            "{source} is no longer connected. Connect it again, then fetch {} again.",
            name_of(e)
        ));
    }
    let original = e.clone();
    let mut changes = Vec::new();
    if e.mode == Mode::Copy {
        let place = e
            .path
            .clone()
            .ok_or_else(|| format!("{label} has no copy path"))?;
        changes = place_files(root, lock, &original, &place, cx)?;
    }
    e.state = None;
    e.since = None;
    e.detached = None;
    let title = format!("Fetch {} again", name_of(e));
    let why = format!(
        "{label} comes back at its pin ({}), checked against its pinned hash.",
        original
            .commit
            .as_deref()
            .or(original.version.as_deref())
            .unwrap_or("its hash")
    );
    let lockp = sy_write::sources::propose(root, &new, &title, &why)?
        .ok_or_else(|| "nothing would change".to_owned())?;
    changes.extend(lockp.changes);
    Ok(Proposal {
        title,
        why,
        changes,
    })
}

#[cfg(test)]
mod tests;
