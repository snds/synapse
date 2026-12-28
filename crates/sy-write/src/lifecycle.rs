//! An adopted item's lifecycle (skill sources design, 2026-12-21): the steps back from active,
//! each one proposal with exact undo.
//!
//! | Step | From | To | Files |
//! |---|---|---|---|
//! | [`park`] (what Remove does) | active | parked | stay |
//! | [`unpark`] | parked | active | stay |
//! | [`archive`] | active or parked | archived | a copy moves to `<archive>/<path>`, with one `ARCHIVE-LOG.md` row per file naming its origin |
//! | [`restore`] | archived | active | the copy moves back |
//! | [`purge`] | active, parked or archived | deleted | removed; the entry stays as a tombstone with its pin |
//! | [`forget`] | deleted | gone | none; the tombstone goes, only when its name is typed |
//!
//! - **Nothing goes without a trace.** Purge keeps the source, item, commit or version, hash,
//!   licence and date in the lock, so the item can be fetched again at its pin. Only forget
//!   removes that, for a licence or a leaked secret, and only when the person types the item's
//!   name, the same guard as deleting a Warpcore project.
//! - **A linked item** has no files of its own in the workspace: every step changes only its lock
//!   entry.
//! - **Files move byte for byte**, any kind of file, so a skill's scripts and pictures move too.
//!   A symlink in an item refuses the step, as it refuses adopting.
//! - **Held** ([`hold`]) is an integration's own step back: quarantined, or removed.
//! - **The lock** moves to version 2 the first time an entry has a state
//!   ([`sy_model::sources::SourcesLock::needed_version`]).

use std::path::Path;

use sy_model::sources::integration::Held;
use sy_model::sources::{LockEntry, Mode, SourcesLock, State};

use crate::archive::{archived, cell, log_rows};
use crate::proposal::inside;
use crate::{Change, Proposal};

/// One item in the lock: its source's id and its key there, as [`LockEntry::item`] names it.
#[derive(Debug, Clone, Copy)]
pub struct Item<'a> {
    pub source: &'a str,
    pub path: &'a str,
}

impl Item<'_> {
    fn label(&self) -> String {
        format!("{}/{}", self.source, self.path)
    }
}

fn find<'l>(lock: &'l mut SourcesLock, item: Item) -> Result<&'l mut LockEntry, String> {
    lock.entries
        .iter_mut()
        .find(|e| e.item.source == item.source && e.item.path == item.path)
        .ok_or_else(|| format!("{} isn't adopted", item.label()))
}

/// What people call the item: its name, or the last part of its key.
pub fn name_of(e: &LockEntry) -> String {
    e.item.name.clone().unwrap_or_else(|| {
        e.item
            .path
            .rsplit('/')
            .find(|s| !s.is_empty())
            .unwrap_or(&e.item.path)
            .to_owned()
    })
}

fn state_word(s: Option<State>) -> &'static str {
    s.map_or("active", State::as_str)
}

fn refuse_unless(
    e: &LockEntry,
    item: Item,
    ok: &[Option<State>],
    step: &str,
) -> Result<(), String> {
    if e.held.is_some() {
        Err(format!(
            "{} was taken out of use in its integration. Restore it there first.",
            item.label()
        ))
    } else if ok.contains(&e.state) {
        Ok(())
    } else {
        Err(format!(
            "{} is {}, so it can't be {step}",
            item.label(),
            state_word(e.state)
        ))
    }
}

/// Every file of an item at `rel` in the workspace, workspace-relative and sorted: the file, or
/// every file under the folder. A symlink refuses.
pub fn files_under(root: &Path, rel: &str) -> Result<Vec<String>, String> {
    let at = inside(root, rel).map_err(|e| e.to_string())?;
    let meta = std::fs::symlink_metadata(&at).map_err(|e| format!("{rel}: {e}"))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{rel} is a symlink; move it by hand"));
    }
    if meta.is_file() {
        return Ok(vec![rel.to_owned()]);
    }
    let mut out = Vec::new();
    let mut todo = vec![rel.trim_end_matches('/').to_owned()];
    while let Some(dir) = todo.pop() {
        let full = inside(root, &dir).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(&full).map_err(|e| format!("{dir}: {e}"))? {
            let e = e.map_err(|x| format!("{dir}: {x}"))?;
            let child = format!("{dir}/{}", e.file_name().to_string_lossy());
            let kind = e.file_type().map_err(|x| format!("{child}: {x}"))?;
            if kind.is_symlink() {
                return Err(format!("{child} is a symlink; move it by hand"));
            } else if kind.is_dir() {
                todo.push(child);
            } else {
                out.push(child);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn read(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    let at = inside(root, rel).map_err(|e| e.to_string())?;
    sy_model::text::read_capped(&at).map_err(|e| format!("{rel}: {e}"))
}

/// True when a file is at `rel`, or any file under it. The writer leaves a folder behind empty
/// when it removes the files in it, and an empty folder holds nothing to lose.
pub fn occupied(root: &Path, rel: &str) -> Result<bool, String> {
    let at = inside(root, rel).map_err(|e| e.to_string())?;
    if std::fs::symlink_metadata(at).is_err() {
        return Ok(false);
    }
    Ok(!files_under(root, rel)?.is_empty())
}

/// A move: the file changes, and each file's old and new path.
type Moved = (Vec<Change>, Vec<(String, String)>);

/// The changes that move every file under `from` to the same place under `to`.
fn move_files(root: &Path, from: &str, to: &str) -> Result<Moved, String> {
    if occupied(root, to)? {
        return Err(format!("{to} is already there"));
    }
    let mut changes = Vec::new();
    let mut moved = Vec::new();
    for f in files_under(root, from)? {
        let rest = &f[from.trim_end_matches('/').len()..];
        let dest = format!("{}{rest}", to.trim_end_matches('/'));
        let bytes = read(root, &f)?;
        changes.push(Change::new(&dest, Vec::new(), bytes.clone()));
        changes.push(Change::remove(&f, bytes));
        moved.push((f, dest));
    }
    Ok((changes, moved))
}

/// The proposal: the file changes, then the lock made equal to `lock`.
fn finish(
    root: &Path,
    lock: &SourcesLock,
    mut changes: Vec<Change>,
    title: String,
    why: String,
) -> Result<Proposal, String> {
    let p = crate::sources::propose(root, lock, &title, &why)?
        .ok_or_else(|| "nothing would change".to_owned())?;
    changes.extend(p.changes);
    Ok(Proposal {
        title,
        why,
        changes,
    })
}

/// Parks an active item: off, with no update checks; its files stay. What Remove does.
pub fn park(root: &Path, lock: &SourcesLock, item: Item, today: &str) -> Result<Proposal, String> {
    let mut new = lock.clone();
    let e = find(&mut new, item)?;
    refuse_unless(e, item, &[None], "parked")?;
    e.state = Some(State::Parked);
    e.since = Some(today.to_owned());
    let name = name_of(e);
    finish(
        root,
        &new,
        Vec::new(),
        format!("Park {name}"),
        format!(
            "{} is parked: no agent loads it and no updates are offered. Its files stay where they are, so unparking brings it straight back.",
            item.label()
        ),
    )
}

/// Brings a parked item back to active.
pub fn unpark(root: &Path, lock: &SourcesLock, item: Item) -> Result<Proposal, String> {
    let mut new = lock.clone();
    let e = find(&mut new, item)?;
    refuse_unless(e, item, &[Some(State::Parked)], "unparked")?;
    e.state = None;
    e.since = None;
    let name = name_of(e);
    finish(
        root,
        &new,
        Vec::new(),
        format!("Unpark {name}"),
        format!(
            "{} is active again: agents can load it, and updates are offered.",
            item.label()
        ),
    )
}

/// Archives an active or parked item. A copy moves to `<archive>/<its path>`, and the archive's
/// log gets one row per file naming where it came from. `archive` is the workspace's archive
/// folder (`_archive`, or the layout's own).
pub fn archive(
    root: &Path,
    lock: &SourcesLock,
    item: Item,
    archive: &str,
    today: &str,
) -> Result<Proposal, String> {
    let archive = archive.trim_end_matches('/');
    if archive.is_empty() {
        return Err("the workspace names no archive folder".to_owned());
    }
    let mut new = lock.clone();
    let e = find(&mut new, item)?;
    refuse_unless(e, item, &[None, Some(State::Parked)], "archived")?;
    let mut changes = Vec::new();
    let mut to = None;
    if e.mode == Mode::Copy {
        let path = e
            .path
            .clone()
            .ok_or_else(|| format!("{} has no copy path", item.label()))?;
        if archived(&path, archive) {
            return Err(format!("{path} is already in the archive"));
        }
        let dest = format!("{archive}/{path}");
        let (moves, moved) = move_files(root, &path, &dest)?;
        let pin = e
            .commit
            .as_deref()
            .or(e.version.as_deref())
            .unwrap_or("its pin");
        let reason = cell(&format!(
            "archived from {} at {pin} ({})",
            item.label(),
            e.licence
        ));
        let mut rows = String::new();
        for (from, dest) in &moved {
            rows.push_str(&format!(
                "| `{dest}` | `{from}` | {} | {reason} | none |\n",
                cell(today)
            ));
        }
        changes = moves;
        changes.push(log_rows(root, archive, &rows)?);
        to = Some(dest);
    }
    e.state = Some(State::Archived);
    e.since = Some(today.to_owned());
    e.archived_to.clone_from(&to);
    let name = name_of(e);
    let why = match &to {
        Some(d) => format!(
            "{} moves to {d}, and the archive's log says where it came from. Restore brings it back.",
            item.label()
        ),
        None => format!(
            "{} is linked, so no files move: its entry is marked archived. Restore brings it back.",
            item.label()
        ),
    };
    finish(root, &new, changes, format!("Archive {name}"), why)
}

/// Restores an archived item to active: a copy moves back from the archive to where it was.
pub fn restore(root: &Path, lock: &SourcesLock, item: Item) -> Result<Proposal, String> {
    let mut new = lock.clone();
    let e = find(&mut new, item)?;
    refuse_unless(e, item, &[Some(State::Archived)], "restored")?;
    let mut changes = Vec::new();
    if let (Mode::Copy, Some(from), Some(back)) = (e.mode, e.archived_to.clone(), e.path.clone()) {
        changes = move_files(root, &from, &back)?.0;
    }
    e.state = None;
    e.since = None;
    e.archived_to = None;
    let name = name_of(e);
    finish(
        root,
        &new,
        changes,
        format!("Restore {name}"),
        format!(
            "{} comes back from the archive and is active again.",
            item.label()
        ),
    )
}

/// Purges an item: its files are removed, and its entry stays as a tombstone (source, item,
/// pin, hash, licence, date) so it can be fetched again.
pub fn purge(root: &Path, lock: &SourcesLock, item: Item, today: &str) -> Result<Proposal, String> {
    let mut new = lock.clone();
    let e = find(&mut new, item)?;
    refuse_unless(
        e,
        item,
        &[None, Some(State::Parked), Some(State::Archived)],
        "deleted",
    )?;
    let at = match (e.mode, e.state) {
        (Mode::Link, _) => None,
        (Mode::Copy, Some(State::Archived)) => e.archived_to.clone(),
        (Mode::Copy, _) => e.path.clone(),
    };
    let mut changes = Vec::new();
    if let Some(at) = at.filter(|a| occupied(root, a).unwrap_or(false)) {
        for f in files_under(root, &at)? {
            let bytes = read(root, &f)?;
            changes.push(Change::remove(&f, bytes));
        }
    }
    e.state = Some(State::Deleted);
    e.since = Some(today.to_owned());
    e.archived_to = None;
    let name = name_of(e);
    finish(
        root,
        &new,
        changes,
        format!("Delete {name}"),
        format!(
            "{}'s files are removed. Its entry stays as a tombstone with its pin, so it can be fetched again; only Forget removes that.",
            item.label()
        ),
    )
}

/// Forgets a tombstone: the entry leaves the lock. Only for a deleted item, and only when
/// `typed` is the item's name (case and surrounding spaces ignored).
pub fn forget(
    root: &Path,
    lock: &SourcesLock,
    item: Item,
    typed: &str,
) -> Result<Proposal, String> {
    let mut new = lock.clone();
    let e = find(&mut new, item)?;
    refuse_unless(e, item, &[Some(State::Deleted)], "forgotten")?;
    let name = name_of(e);
    if !typed.trim().eq_ignore_ascii_case(&name) {
        return Err(format!("type {name} to forget it"));
    }
    new.entries
        .retain(|e| !(e.item.source == item.source && e.item.path == item.path));
    finish(
        root,
        &new,
        Vec::new(),
        format!("Forget {name}"),
        format!(
            "{}'s tombstone leaves sources.lock. Nothing will say where it came from or how to fetch it again.",
            item.label()
        ),
    )
}

/// Where a quarantined copy goes: `<archive>/quarantined/<path>`. No agent looks for skills in the
/// archive, so moving it there is what stops one from loading it.
fn quarantine_place(archive: &str, path: &str) -> String {
    format!("{}/quarantined/{path}", archive.trim_end_matches('/'))
}

/// What [`hold`] did to the files.
#[derive(Debug, Default)]
pub struct Moves {
    pub changes: Vec<Change>,
    /// Rows for the archive's log. The caller writes them once for the whole proposal
    /// ([`log_rows`]).
    pub rows: String,
}

fn remove_files(root: &Path, at: &str) -> Result<Vec<Change>, String> {
    if !occupied(root, at)? {
        return Ok(Vec::new());
    }
    files_under(root, at)?
        .into_iter()
        .map(|f| read(root, &f).map(|bytes| Change::remove(&f, bytes)))
        .collect()
}

/// Takes an adopted item out of use, or brings it back (`to` is None). A linked item has no files
/// here, so only its mark changes. A removed copy can't come back this way: its files are gone, so
/// it is adopted again.
pub fn hold(
    root: &Path,
    e: &mut LockEntry,
    to: Option<Held>,
    archive: &str,
    today: &str,
) -> Result<Moves, String> {
    let name = name_of(e);
    if e.state.is_some() {
        return Err(format!("{name} is {}.", state_word(e.state)));
    }
    let mut out = Moves::default();
    if e.held == to {
        return Ok(out);
    }
    if let Some(path) = e.path.clone().filter(|_| e.mode == Mode::Copy) {
        let aside = quarantine_place(archive, &path);
        match (e.held, to) {
            (Some(Held::Removed), _) => return Err(format!("{name} has no copy here to use.")),
            (None, Some(Held::Quarantined)) => {
                let (changes, moved) = move_files(root, &path, &aside)?;
                for (from, dest) in moved {
                    out.rows.push_str(&format!(
                        "| `{dest}` | `{from}` | {} | quarantined | none |\n",
                        cell(today)
                    ));
                }
                out.changes = changes;
            }
            (Some(Held::Quarantined), None) => out.changes = move_files(root, &aside, &path)?.0,
            (held, _) => {
                let at = if held.is_some() { &aside } else { &path };
                out.changes = remove_files(root, at)?;
            }
        }
    }
    e.held = to;
    Ok(out)
}

#[cfg(test)]
mod tests;
