//! What changed in an integration's repository, taking it, and removing the integration.
//!
//! - **Checking** ([`check`]) looks inside again and compares each part with the lock. It writes
//!   nothing.
//! - **Most changes just update.** Two need the person ([`Decide`]): a licence that changed from
//!   one known licence to another, or away from one, and a part that is gone. A licence added
//!   where there was none takes nothing away, so it doesn't ask.
//! - **The answers** ([`Choice`]): take the new version, keep this one as a local fork,
//!   quarantine it, or remove it ([`super::hold`]). A change that needs an answer and has none is
//!   left as it is.
//! - **A part taken out of use** isn't checked. Taking it adopts it again, as it is now.
//! - **A fork** is a part marked [`Part::kept`]. It stays at its pin and no update is offered; to
//!   take one later is to go back to live.
//! - **A part copied in never becomes an unlicensed copy.** When the new version has no licence,
//!   taking it isn't one of the choices.

use super::*;
use sy_model::sources::integration::{Held, held, leave_stack};
use sy_model::sources::{HashCheck, LockEntry, Mode};
use sy_write::Change as FileChange;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum What {
    Changed,
    New,
    Gone,
}

/// Why a change needs the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Decide {
    Licence,
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Choice {
    Take,
    Keep,
    Quarantine,
    Remove,
    /// Leaves a new part off.
    Off,
}

/// A part at one point in time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    pub licence: String,
}

/// One part that differs from the lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartChange {
    /// The part's id in the integration; for a new one, the id it would get.
    pub part: String,
    pub name: String,
    pub kind: PartKind,
    pub what: What,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<Point>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Point>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decide: Option<Decide>,
    pub can: Vec<Choice>,
}

/// What one check found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checked {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub changes: Vec<PartChange>,
}

/// Which changes to take, and how.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Update {
    pub id: String,
    /// The commit [`check`] found.
    #[serde(default)]
    pub commit: Option<String>,
    /// By part id. A change left out updates, unless it needs an answer; a new part stays off.
    #[serde(default)]
    pub choices: BTreeMap<String, Choice>,
    #[serde(default)]
    pub consent: Vec<String>,
}

fn unlicensed(l: &str) -> bool {
    matches!(l, "NONE" | "NOASSERTION")
}

fn find<'a>(lock: &'a SourcesLock, id: &str) -> Result<&'a Integration, String> {
    let mut all = lock.integrations.iter();
    all.find(|i| i.id == id)
        .ok_or_else(|| format!("no integration {id}"))
}

fn entry<'a>(lock: &'a SourcesLock, p: &Part) -> Option<&'a LockEntry> {
    p.kind.item()?;
    let mut all = lock.entries.iter();
    all.find(|e| e.item.source == p.source && e.item.path == p.path && e.active())
}

/// Whether two records are the same part: a file part by its place, any other by its name.
fn same(a: &Part, b: &Part) -> bool {
    a.kind == b.kind
        && a.source == b.source
        && if a.kind.item().is_some() {
            a.path == b.path
        } else {
            a.name == b.name
        }
}

/// The repository now: its commit, each part with its content hash, and the lock with any
/// companion that is new.
struct Upstream {
    commit: Option<String>,
    parts: Vec<(Part, Option<String>)>,
    /// The ids of the parts that have something wrong now. Their new version isn't offered: what
    /// was added stays as it is until its maker puts it right.
    flagged: BTreeSet<String>,
    lock: SourcesLock,
}

fn upstream(
    lock: &SourcesLock,
    i: &Integration,
    cx: &Context,
    today: &str,
) -> Result<Upstream, String> {
    let own = lock
        .source(&i.id)
        .ok_or_else(|| format!("{} isn't connected", i.id))?;
    let seen = look::look(&own.location, own.git_ref.as_deref(), cx)?;
    if !seen.can_add {
        let bad = seen.checks.iter().filter(|c| c.state == State::Stop);
        let why: Vec<&str> = bad
            .flat_map(|c| c.seen.iter().map(String::as_str))
            .collect();
        return Err(format!("{} can't be updated. {}", i.name, why.join("; ")));
    }
    let flagged = seen.parts.iter().filter(|p| p.flag.is_some());
    let flagged = flagged.map(|p| p.id.clone()).collect();
    let mut new = lock.clone();
    let mut hashes: BTreeMap<String, BTreeMap<String, Option<String>>> = BTreeMap::new();
    let mut parts = Vec::new();
    for p in &seen.parts {
        let (source, commit) = place_of(&mut new, &i.id, &seen, p, today)?;
        let hash = if p.kind.item().is_some() {
            if !hashes.contains_key(&source) {
                let s = new.source(&source).ok_or("a source went missing")?;
                let l = crate::list(s, cx).map_err(|e| e.to_string())?;
                let all = l.items.into_iter().map(|x| (x.path, x.hash)).collect();
                hashes.insert(source.clone(), all);
            }
            hashes[&source].get(&p.path).cloned().flatten()
        } else {
            None
        };
        parts.push((part_of(p, source, commit, false), hash));
    }
    Ok(Upstream {
        commit: seen.commit,
        parts,
        flagged,
        lock: new,
    })
}

/// Whether this part's version upstream has something wrong.
fn flagged(up: &Upstream, p: &Part) -> bool {
    let now = up.parts.iter().find(|(n, _)| same(n, p));
    now.is_some_and(|(n, _)| up.flagged.contains(&n.id))
}

fn unsafe_now(p: &Part) -> String {
    format!(
        "The new version of {} has hidden text or a known security problem.",
        p.name
    )
}

fn point(p: &Part, hash: Option<String>) -> Point {
    Point {
        version: p.version.clone(),
        hash,
        licence: p.licence.clone(),
    }
}

/// One part's change, if it has one.
fn compare(lock: &SourcesLock, p: &Part, up: &Upstream) -> Option<PartChange> {
    let held = entry(lock, p);
    let now = point(p, held.map(|e| e.hash.clone()));
    let mut c = PartChange {
        part: p.id.clone(),
        name: p.name.clone(),
        kind: p.kind,
        what: What::Gone,
        now: Some(now.clone()),
        to: None,
        decide: Some(Decide::Gone),
        can: vec![Choice::Keep, Choice::Quarantine, Choice::Remove],
    };
    let Some((next, hash)) = up.parts.iter().find(|(n, _)| same(n, p)) else {
        return Some(c);
    };
    let moved = match (&now.hash, hash) {
        (Some(a), Some(b)) => a != b,
        // A connection that answers somewhere else is a change, whatever its version says.
        _ => p.kind.item().is_none() && (next.version != p.version || next.url != p.url),
    };
    if !moved && next.licence == p.licence {
        return None;
    }
    let relicensed = next.licence != p.licence && !unlicensed(&p.licence);
    let flagged = up.flagged.contains(&next.id);
    if flagged && !relicensed {
        return None;
    }
    c.what = What::Changed;
    c.to = Some(point(next, hash.clone()));
    c.decide = relicensed.then_some(Decide::Licence);
    let copied = held.is_some_and(|e| e.mode == Mode::Copy);
    if !flagged && !(copied && unlicensed(&next.licence)) {
        c.can.insert(0, Choice::Take);
    }
    Some(c)
}

/// What changed upstream in one integration. Parts that are off or forked aren't asked about.
/// `today` is `YYYY-MM-DD`.
pub fn check(lock: &SourcesLock, id: &str, cx: &Context, today: &str) -> Result<Checked, String> {
    let i = find(lock, id)?;
    let up = upstream(lock, i, cx, today)?;
    let live = i
        .parts
        .iter()
        .filter(|p| p.on && p.kept.is_none() && held(lock, p).is_none());
    let mut changes: Vec<PartChange> = live.filter_map(|p| compare(lock, p, &up)).collect();
    for (n, hash) in &up.parts {
        if !up.flagged.contains(&n.id) && !i.parts.iter().any(|p| same(n, p)) {
            changes.push(PartChange {
                part: free_id(i, &n.id),
                name: n.name.clone(),
                kind: n.kind,
                what: What::New,
                now: None,
                to: Some(point(n, hash.clone())),
                decide: None,
                can: vec![Choice::Take, Choice::Off],
            });
        }
    }
    Ok(Checked {
        commit: up.commit,
        changes,
    })
}

/// The changes of an earlier check that the lock hasn't answered since, so a stored check stays
/// true after a person updates.
pub fn pending(lock: &SourcesLock, i: &Integration, c: &Checked) -> Vec<PartChange> {
    let open = |x: &&PartChange| {
        let part = i.parts.iter().find(|p| p.id == x.part);
        match (x.what, part) {
            (What::New, part) => part.is_none(),
            (_, None) => false,
            (_, Some(p)) => {
                let now = point(p, entry(lock, p).map(|e| e.hash.clone()));
                p.on && p.kept.is_none() && held(lock, p).is_none() && x.now.as_ref() == Some(&now)
            }
        }
    };
    c.changes.iter().filter(open).cloned().collect()
}

/// `id`, or with a number when the integration already has a part called that.
fn free_id(i: &Integration, id: &str) -> String {
    let taken = |x: &str| i.parts.iter().any(|p| p.id == x);
    let mut out = id.to_owned();
    let mut n = 2;
    while taken(&out) {
        let tail = format!("-{n}");
        out = format!("{}{tail}", &id[..id.len().min(64 - tail.len())]);
        n += 1;
    }
    out
}

/// The proposal that updates an integration. `archive` is the workspace's archive folder, and `today` is `YYYY-MM-DD`.
pub fn update(
    root: &Path,
    cx: &Context,
    lock: &SourcesLock,
    layout: Option<&Layout>,
    what: &Update,
    archive: &str,
    today: &str,
) -> Result<Added, String> {
    let before = find(lock, &what.id)?;
    let cx = &cx.remembering();
    let mut up = upstream(lock, before, cx, today)?;
    if up.commit != what.commit {
        return Err(format!(
            "{} changed since it was checked. Check again.",
            before.name
        ));
    }
    let mut new = std::mem::take(&mut up.lock);
    let mut i = before.clone();
    let mut adopted = Vec::new();
    let mut asks = Vec::new();
    let mut moves = Vec::new();
    let mut known: BTreeSet<String> = i.parts.iter().map(|p| p.id.clone()).collect();
    let mut gate = |new: &mut SourcesLock, p: &Part| {
        take(
            root,
            cx,
            new,
            layout,
            &what.consent,
            p,
            today,
            &mut adopted,
            &mut asks,
        )
    };
    for p in &mut i.parts {
        let asked = what.choices.get(&p.id).copied();
        let change = compare(lock, p, &up);
        let choice = match (&change, asked) {
            (Some(c), Some(a)) if !c.can.contains(&a) => {
                return Err(match c.what {
                    _ if a == Choice::Off => {
                        format!("{} can be kept, quarantined or removed.", p.name)
                    }
                    What::Gone => format!("{} is gone from its repository.", p.name),
                    _ if flagged(&up, p) => unsafe_now(p),
                    _ => format!("{} has no licence now, so it can't be copied.", p.name),
                });
            }
            (None, Some(Choice::Take)) if flagged(&up, p) => return Err(unsafe_now(p)),
            (_, Some(a)) => a,
            // A fork, or a part that's off, changes only when it is asked for.
            (_, None) if !p.on || p.kept.is_some() || held(lock, p).is_some() => continue,
            (Some(c), None) if c.decide.is_some() => continue,
            (_, None) if flagged(&up, p) => continue,
            _ => Choice::Take,
        };
        match choice {
            Choice::Keep => p.kept = Some(today.to_owned()),
            Choice::Off => p.on = false,
            Choice::Quarantine | Choice::Remove => {
                let to = if choice == Choice::Remove {
                    Held::Removed
                } else {
                    Held::Quarantined
                };
                moves.push(hold::mark(root, &mut new, p, Some(to), archive, today)?);
            }
            Choice::Take => {
                let Some((next, _)) = up.parts.iter().find(|(n, _)| same(n, p)) else {
                    continue;
                };
                if held(&new, p).is_some() {
                    // Its old copy goes, then it is adopted like any part that isn't here.
                    if held(&new, p) == Some(Held::Quarantined) {
                        let gone = Some(Held::Removed);
                        moves.push(hold::mark(root, &mut new, p, gone, archive, today)?);
                    }
                    let here = |e: &LockEntry| e.item.source == p.source && e.item.path == p.path;
                    new.entries.retain(|e| !(e.held.is_some() && here(e)));
                }
                let next = Part {
                    id: p.id.clone(),
                    on: true,
                    // A changed part loses an "always" of its own and follows its group; a "never"
                    // stays.
                    permission: p
                        .permission
                        .filter(|x| change.is_none() || *x != Permission::Always),
                    ..next.clone()
                };
                if change.is_some() || entry(&new, p).is_none() {
                    gate(&mut new, &next)?;
                }
                *p = next;
            }
        }
    }
    let mut fresh = Vec::new();
    for (n, _) in &up.parts {
        if i.parts.iter().any(|p| same(n, p)) {
            continue;
        }
        let mut p = n.clone();
        p.id = free_id(&i, &n.id);
        p.on = what.choices.get(&p.id) == Some(&Choice::Take);
        if p.on && up.flagged.contains(&n.id) {
            return Err(unsafe_now(&p));
        }
        known.insert(p.id.clone());
        if p.on {
            gate(&mut new, &p)?;
        }
        fresh.push(p);
    }
    i.parts.extend(fresh);
    if let Some(ghost) = what.choices.keys().find(|k| !known.contains(*k)) {
        return Err(format!("{} has no part {ghost}", i.name));
    }
    unmute(&mut new, &i);
    super::wording::tidy(&mut i);
    new.integrations.retain(|x| x.id != i.id);
    new.integrations.push(i.clone());
    let mut out = Added {
        proposal: None,
        integration: i,
        asks,
        adopted,
    };
    if out.asks.is_empty() {
        let moved = hold::changes(root, archive, moves)?;
        out.proposal = proposal(root, &new, &out, "Update", moved)?;
    }
    Ok(out)
}

/// The proposal that removes an integration: its record, the sources only it used, its links, and
/// every copy that is still exactly as it came. A copy someone edited stays, and no longer
/// follows anything. `archive` is the workspace's archive folder, and `today` is `YYYY-MM-DD`.
pub fn remove(
    root: &Path,
    lock: &SourcesLock,
    id: &str,
    archive: &str,
    today: &str,
) -> Result<(Proposal, Vec<String>), String> {
    let i = find(lock, id)?.clone();
    let mut new = lock.clone();
    new.integrations.retain(|x| x.id != id);
    leave_stack(&mut new, id);
    let shared = |source: &str, path: &str| {
        new.integrations.iter().any(|o| {
            let mut parts = o.parts.iter();
            parts.any(|p| p.kind.item().is_some() && p.source == source && p.path == path)
        })
    };
    let mut changes = Vec::new();
    let mut stays = Vec::new();
    let mut gone: Vec<(String, String)> = Vec::new();
    for e in &lock.entries {
        let (source, path) = (&e.item.source, &e.item.path);
        let mine = i
            .parts
            .iter()
            .any(|p| p.kind.item().is_some() && p.source == *source && p.path == *path);
        if !mine || shared(source, path) {
            continue;
        }
        if e.held.is_some() {
            // Out of use already: what is left of it goes too.
            let gone_now = Some(Held::Removed);
            let mut e = e.clone();
            changes
                .extend(sy_write::lifecycle::hold(root, &mut e, gone_now, archive, today)?.changes);
            gone.push((source.clone(), path.clone()));
            continue;
        }
        if !e.active() {
            continue;
        }
        if let (Mode::Copy, Some(at)) = (e.mode, &e.path) {
            match e.check(root).map_err(|x| x.to_string())? {
                HashCheck::Differs { .. } => {
                    stays.push(at.clone());
                    continue;
                }
                HashCheck::Missing | HashCheck::NotACopy => {}
                HashCheck::Matches => {
                    let dir = sy_write::proposal::inside(root, at).map_err(|x| x.to_string())?;
                    for (rel, bytes) in crate::listen::files_of(&dir)? {
                        changes.push(FileChange::remove(&crate::listen::join(at, &rel), bytes));
                    }
                }
            }
        }
        gone.push((source.clone(), path.clone()));
    }
    let is_gone = |s: &str, p: &str| gone.iter().any(|(a, b)| a == s && b == p);
    new.entries
        .retain(|e| !is_gone(&e.item.source, &e.item.path));
    for e in &mut new.entries {
        if e.path.as_ref().is_some_and(|p| stays.contains(p)) && e.detached.is_none() {
            e.detached = Some(today.to_owned());
        }
    }
    for p in &mut new.prefer {
        p.items.retain(|r| !is_gone(&r.source, &r.path));
    }
    // A source something else still uses stays.
    let used = |id: &str| {
        new.integrations.iter().any(|o| o.sources().contains(id))
            || new
                .entries
                .iter()
                .any(|e| e.item.source == id && e.tracked())
    };
    let drop: BTreeSet<&str> = i.sources().into_iter().filter(|s| !used(s)).collect();
    new.sources.retain(|s| !drop.contains(s.id.as_str()));
    for p in &mut new.prefer {
        p.items.retain(|r| !drop.contains(r.source.as_str()));
    }
    new.prefer.retain(|p| p.items.len() >= 2);

    let title = format!("Remove {}", i.name);
    let why = if stays.is_empty() {
        "Its settings and files go.".to_owned()
    } else {
        format!(
            "Its settings and files go. Edited since, so kept: {}.",
            stays.join(", ")
        )
    };
    let l = sy_write::sources::propose(root, &new, &title, &why)?;
    changes.extend(l.map(|p| p.changes).unwrap_or_default());
    changes.extend(super::locked::edit(root, |all| {
        all.retain(|m| m.integration != id);
    })?);
    let p = Proposal {
        title,
        why,
        changes,
    };
    Ok((p, stays))
}
