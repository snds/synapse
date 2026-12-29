//! Adding a clear risk as a locked copy, and unlocking it. The marks are
//! [`sy_model::sources::locked`].

use super::*;
use sy_model::sources::integration::Held;
use sy_model::sources::locked::{FILE as MARKS, Locked, Mark};

/// The marks as they are on disk, to write a new version over.
fn read(root: &Path) -> Result<(Vec<u8>, Locked), String> {
    let path = sy_write::proposal::inside(root, MARKS).map_err(|e| e.to_string())?;
    match sy_model::text::read_capped(&path) {
        Ok(b) => {
            let l = Locked::parse(&b)?;
            Ok((b, l))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(format!("{MARKS}: {e}")),
    }
}

/// The change that edits the marks; none when nothing differs.
pub(super) fn edit(
    root: &Path,
    f: impl FnOnce(&mut Vec<Mark>),
) -> Result<Option<sy_write::Change>, String> {
    let (before, old) = read(root)?;
    let mut new = old.clone();
    f(&mut new.parts);
    if new == old {
        return Ok(None);
    }
    new.parts
        .sort_by(|a, b| (&a.integration, &a.part).cmp(&(&b.integration, &b.part)));
    let mut after = serde_json::to_vec_pretty(&new).map_err(|e| e.to_string())?;
    after.push(b'\n');
    Ok(Some(sy_write::Change::new(MARKS, before, after)))
}

/// The mark for a clear risk. One that was picked is quarantined in the lock.
pub(super) fn mark_part(
    lock: &mut SourcesLock,
    integration: &str,
    part: &mut Part,
    seen: &look::Part,
    today: &str,
) -> Mark {
    if part.on {
        quarantine(lock, part);
    }
    Mark {
        integration: integration.to_owned(),
        part: part.id.clone(),
        commit: part.commit.clone(),
        called: part.version.clone(),
        reasons: serde_json::json!(seen.reasons),
        on: today.to_owned(),
        left_out: !part.on,
        unlocked: None,
    }
}

fn quarantine(lock: &mut SourcesLock, part: &mut Part) {
    let mut all = lock.entries.iter_mut();
    let mine = part
        .kind
        .item()
        .and_then(|_| all.find(|e| e.item.source == part.source && e.item.path == part.path));
    match mine {
        Some(e) => e.held = Some(Held::Quarantined),
        None => part.held = Some(Held::Quarantined),
    }
}

/// The proposal that unlocks one part: it follows its own permission from then on, on every device.
pub fn unlock(
    root: &Path,
    lock: &SourcesLock,
    id: &str,
    part: &str,
    archive: &str,
    today: &str,
) -> Result<Proposal, String> {
    let mut new = lock.clone();
    let found = lock.integrations.iter().find(|i| i.id == id);
    let mut i = found
        .cloned()
        .ok_or_else(|| format!("no integration {id}"))?;
    let name = i.name.clone();
    let p = i
        .parts
        .iter_mut()
        .find(|p| p.id == part)
        .ok_or_else(|| format!("{name} has no part {part}"))?;
    let (_, marks) = read(root)?;
    if !marks.is_locked(lock, id, p) {
        return Err(format!("{} isn't locked", p.name));
    }
    let moves = hold::mark(root, &mut new, p, None, archive, today)?;
    p.kept.get_or_insert_with(|| today.to_owned());
    let title = format!("Unlock {} in {name}", p.name);
    for old in new.integrations.iter_mut().filter(|x| x.id == id) {
        *old = i.clone();
    }
    let why = "It was added as a clear risk. Its own permission holds from now on.".to_owned();
    let mut changes = hold::changes(root, archive, vec![moves])?;
    let l = sy_write::sources::propose(root, &new, &title, &why)?;
    changes.extend(l.map(|p| p.changes).unwrap_or_default());
    changes.extend(edit(root, |all| {
        for m in all
            .iter_mut()
            .filter(|m| m.integration == id && m.part == part)
        {
            m.unlocked = Some(today.to_owned());
        }
    })?);
    Ok(Proposal {
        title,
        why,
        changes,
    })
}
