//! Taking a part out of use, and bringing it back (Sean, 2026-12-27).
//!
//! - **Quarantine** keeps the part's copy, and nothing can load or run it. A copy in the workspace
//!   moves aside.
//! - **Remove** deletes the copy. The part's record stays, so it never comes back as a new part.
//! - **Restore** brings a quarantined part back as it was, and keeps that version: the person
//!   chose the copy they have. A removed copy is fetched again, which is an update
//!   ([`super::update`]).
//!
//! A clear risk added as a locked copy is quarantined too, and only unlocking it
//! ([`super::locked`]) brings it back.
//!
//! None of this needs the network, so it works when the repository itself is gone.

use super::*;
use sy_model::sources::integration::Held;
use sy_write::lifecycle::Moves;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    pub id: String,
    /// By part id. `null` restores.
    pub parts: BTreeMap<String, Option<Held>>,
}

/// Marks one part, and returns what happens to its files.
pub(super) fn mark(
    root: &Path,
    lock: &mut SourcesLock,
    p: &mut Part,
    to: Option<Held>,
    archive: &str,
    today: &str,
) -> Result<Moves, String> {
    let mut all = lock.entries.iter_mut();
    let mine = p
        .kind
        .item()
        .and_then(|_| all.find(|e| e.item.source == p.source && e.item.path == p.path));
    match mine {
        Some(e) => sy_write::lifecycle::hold(root, e, to, archive, today),
        None => {
            p.held = to;
            Ok(Moves::default())
        }
    }
}

/// The file changes of several marks, with the archive's log written once.
pub(super) fn changes(
    root: &Path,
    archive: &str,
    moves: Vec<Moves>,
) -> Result<Vec<sy_write::Change>, String> {
    let rows: String = moves.iter().map(|m| m.rows.as_str()).collect();
    let mut out: Vec<_> = moves.into_iter().flat_map(|m| m.changes).collect();
    if !rows.is_empty() {
        out.push(sy_write::archive::log_rows(root, archive, &rows)?);
    }
    Ok(out)
}

/// The proposal that marks these parts. None when they are all so already. `archive` is the
/// workspace's archive folder.
pub fn hold(
    root: &Path,
    lock: &SourcesLock,
    what: &Hold,
    archive: &str,
    today: &str,
) -> Result<Option<Proposal>, String> {
    let mut new = lock.clone();
    let mut i = lock
        .integrations
        .iter()
        .find(|i| i.id == what.id)
        .cloned()
        .ok_or_else(|| format!("no integration {}", what.id))?;
    let marks = sy_model::sources::locked::Locked::read(root);
    let mut moves = Vec::new();
    let mut did: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (id, to) in &what.parts {
        let name = i.name.clone();
        let p = i
            .parts
            .iter_mut()
            .find(|p| p.id == *id)
            .ok_or_else(|| format!("{name} has no part {id}"))?;
        if to.is_none() && marks.is_locked(lock, &what.id, p) {
            return Err(format!("{} is locked. Unlock it first.", p.name));
        }
        moves.push(mark(root, &mut new, p, *to, archive, today)?);
        if to.is_none() {
            p.on = true;
            p.kept.get_or_insert_with(|| today.to_owned());
        }
        let verb = match to {
            Some(Held::Quarantined) => "Quarantined",
            Some(Held::Removed) => "Removed",
            None => "Restored",
        };
        did.entry(verb).or_default().push(p.name.clone());
    }
    let title = format!("Change {}", i.name);
    let why: Vec<String> = did
        .iter()
        .map(|(verb, names)| format!("{verb}: {}.", names.join(", ")))
        .collect();
    let why = why.join("\n");
    for old in new.integrations.iter_mut().filter(|x| x.id == i.id) {
        *old = i.clone();
    }
    let mut changes = changes(root, archive, moves)?;
    let l = sy_write::sources::propose(root, &new, &title, &why)?;
    changes.extend(l.map(|p| p.changes).unwrap_or_default());
    Ok((!changes.is_empty()).then_some(Proposal {
        title,
        why,
        changes,
    }))
}
