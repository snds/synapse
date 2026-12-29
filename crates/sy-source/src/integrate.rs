//! Adding a repository as an integration, and changing its settings
//! ([`sy_model::sources::integration`]).
//!
//! **Adding** ([`add`]) takes what [`crate::look`] showed and makes one proposal from it:
//!
//! - The repository, and any companion its parts are in, becomes a connected source.
//! - Each picked skill, agent, command and rule goes through the adopt gate
//!   ([`crate::adopt`]) and is pinned. **One with a known licence is copied in; one without is
//!   linked** (Sean, 2026-12-27): the lock keeps its place and commit, its files stay out of the
//!   workspace, and each device fetches its own.
//! - Tools, packages, connections and docs are pinned in the integration itself. Nothing is
//!   installed or run.
//!
//! What was seen is what is added: `commit` must still be the repository's commit. A script or
//! hook inside a part needs the person's yes first, and comes back in [`Added::asks`].
//!
//! **Overlap is allowed.** A copy whose place is taken lands beside it, under its own name.

pub mod hold;
pub mod locked;
pub mod update;
pub mod wording;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};
use sy_model::layout::Layout;
use sy_model::sources::integration::{
    Every, Integration, Name, Part, PartKind, Permission, Permissions, Projects, Review, join_stack,
};
use sy_model::sources::{FILE, Mode, SourceKind, SourcesLock};
use sy_write::Proposal;

use self::wording::{PhraseSetting, Requests};
use crate::adopt::{self, Adopted, Answer, Ask, Tool};
use crate::look::{self, Look, State};
use crate::switches::{Edit, checked};
use crate::{Context, Item};

/// What to add.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Add {
    pub location: String,
    #[serde(rename = "ref", default)]
    pub git_ref: Option<String>,
    /// The commit [`look::look`] showed. Left out only for a folder that has none.
    #[serde(default)]
    pub commit: Option<String>,
    /// The parts to switch on, by id; every part but hooks and flagged ones when left out.
    #[serde(default)]
    pub parts: Option<Vec<String>>,
    /// The [`PartAsk::id`]s the person said yes to, and a [`look::Part::anyway`] for each flagged
    /// part they want all the same, or a [`look::Part::lock`] for a clear risk.
    #[serde(default)]
    pub consent: Vec<String>,
    /// The phrases the person approved. None are added without a yes.
    #[serde(default)]
    pub phrases: Vec<PhraseSetting>,
}

/// One script, hook or server inside a part, waiting for a yes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartAsk {
    /// `<part id>/<tool id>`.
    pub id: String,
    pub part: String,
    pub tool: Tool,
}

/// What [`add`] made.
#[derive(Debug, Clone)]
pub struct Added {
    /// None while something waits for a yes.
    pub proposal: Option<Proposal>,
    pub integration: Integration,
    pub asks: Vec<PartAsk>,
    /// Each adopted part, for the fence its proposal is saved with.
    pub adopted: Vec<Adopted>,
}

/// Looks inside the repository and makes the proposal that adds it. `today` is `YYYY-MM-DD`.
pub fn add(
    root: &Path,
    cx: &Context,
    lock: &SourcesLock,
    layout: Option<&Layout>,
    what: &Add,
    today: &str,
) -> Result<Added, String> {
    let cx = &cx.remembering();
    let seen = look::look(&what.location, what.git_ref.as_deref(), cx)?;
    if seen.commit != what.commit {
        return Err(format!(
            "{} changed since it was looked at. Look again.",
            seen.location
        ));
    }
    build(root, cx, lock, layout, what, &seen, today)
}

fn build(
    root: &Path,
    cx: &Context,
    lock: &SourcesLock,
    layout: Option<&Layout>,
    what: &Add,
    seen: &Look,
    today: &str,
) -> Result<Added, String> {
    if !seen.can_add {
        let why: Vec<&str> = seen
            .checks
            .iter()
            .filter(|c| c.state == State::Stop)
            .flat_map(|c| c.seen.iter().map(String::as_str))
            .collect();
        return Err(format!("{} can't be added. {}", seen.name, why.join("; ")));
    }
    let picked = picks(seen, what.parts.as_deref(), &what.consent)?;
    let mut new = lock.clone();
    let main = source(&mut new, &seen.location, what.git_ref.as_deref(), today)?;
    if new.integrations.iter().any(|i| i.id == main) {
        return Err(format!("{} is already added.", seen.name));
    }

    let mut parts = Vec::new();
    let mut adopted: Vec<Adopted> = Vec::new();
    let mut asks = Vec::new();
    let mut marks = Vec::new();
    for p in &seen.parts {
        let (from, commit) = place_of(&mut new, &main, seen, p, today)?;
        let on = picked.contains(p.id.as_str());
        let mut part = part_of(p, from, commit, on);
        // One left off is only named, so it can be switched on later without copying it now.
        if on && p.kind.item().is_some() {
            take(
                root,
                cx,
                &mut new,
                layout,
                &what.consent,
                &part,
                today,
                &mut adopted,
                &mut asks,
            )?;
        }
        if p.flag.as_ref().is_some_and(|f| !f.can) {
            marks.push(locked::mark_part(&mut new, &main, &mut part, p, today));
        }
        parts.push(part);
    }

    let mut integration = Integration {
        id: main,
        name: seen.name.clone(),
        description: seen.description.as_deref().map(|d| capped(d, 1000)),
        added: today.to_owned(),
        on: true,
        projects: Projects::Every(Every::All),
        chats: true,
        lead_when_fits: true,
        names: Vec::new(),
        name_is_everyday_word: wording::everyday(&seen.name),
        phrases: Vec::new(),
        not_for: Vec::new(),
        covers: Vec::new(),
        review: Review::default(),
        permissions: Permissions::default(),
        parts,
    };
    integration.names = wording::names(&integration);
    let requests = Requests::read(root);
    integration.phrases = wording::phrases(&integration, &what.phrases, &requests)?;
    unmute(&mut new, &integration);
    new.integrations.push(integration.clone());
    join_stack(&mut new, &integration.id);
    let mut out = Added {
        proposal: None,
        integration,
        asks,
        adopted,
    };
    if out.asks.is_empty() {
        let id = out.integration.id.clone();
        let marked = locked::edit(root, |all| {
            all.retain(|m| m.integration != id);
            all.extend(marks);
        })?;
        out.proposal = proposal(root, &new, &out, "Add", marked.into_iter().collect())?;
    }
    Ok(out)
}

/// The integration's parts reach agents through its own switches, not its sources' mute.
fn unmute(lock: &mut SourcesLock, i: &Integration) {
    let of = i.sources();
    for s in lock
        .sources
        .iter_mut()
        .filter(|s| of.contains(s.id.as_str()))
    {
        s.muted = false;
    }
}

/// The source a part is in, connected when it isn't yet, and the commit it was read at.
fn place_of(
    lock: &mut SourcesLock,
    main: &str,
    seen: &Look,
    p: &look::Part,
    today: &str,
) -> Result<(String, Option<String>), String> {
    let Some(c) = &p.from else {
        return Ok((main.to_owned(), seen.commit.clone()));
    };
    let read = seen.companions.iter().find(|x| x.location == *c);
    let commit = read.and_then(|x| x.commit.clone());
    Ok((source(lock, c, None, today)?, commit))
}

fn part_of(p: &look::Part, source: String, commit: Option<String>, on: bool) -> Part {
    Part {
        id: p.id.clone(),
        kind: p.kind,
        name: p.name.clone(),
        on,
        source,
        path: p.path.clone(),
        published: p.published.clone(),
        url: p.url.clone(),
        version: p.version.clone(),
        commit,
        licence: p.licence.clone(),
        permission: None,
        kept: None,
        held: None,
    }
}

/// The parts to switch on.
fn picks<'a>(
    seen: &'a Look,
    want: Option<&'a [String]>,
    consent: &[String],
) -> Result<BTreeSet<&'a str>, String> {
    let Some(want) = want else {
        // A hook runs by itself, so it is only ever on when it was picked.
        let all = seen.parts.iter();
        let all = all.filter(|p| p.kind != PartKind::Hook && p.flag.is_none());
        return Ok(all.map(|p| p.id.as_str()).collect());
    };
    for id in want {
        let Some(p) = seen.parts.iter().find(|p| p.id == *id) else {
            return Err(format!("{} has no part {id}", seen.name));
        };
        if let Some(f) = &p.flag
            && !(f.can && consent.contains(&look::Part::anyway(id)))
            && !(f.lock && consent.contains(&look::Part::lock(id)))
        {
            return Err(format!("{} is left out. {}", p.name, f.seen.join("; ")));
        }
    }
    if want.is_empty() {
        return Err("Pick at least one part.".to_owned());
    }
    Ok(want.iter().map(String::as_str).collect())
}

/// The id of the source for this repository, connecting it when it isn't.
fn source(
    lock: &mut SourcesLock,
    location: &str,
    git_ref: Option<&str>,
    today: &str,
) -> Result<String, String> {
    let same = |other: &str| {
        other == location
            || matches!(
                (look::owner_repo(other), look::owner_repo(location)),
                (Some(a), Some(b)) if a.eq_ignore_ascii_case(&b)
            )
    };
    // Always read as a repository: its parts are keyed by their path in it.
    let found = lock.sources.iter().find(|s| {
        s.kind == SourceKind::GitRepo && s.git_ref.as_deref() == git_ref && same(&s.location)
    });
    if let Some(s) = found {
        return Ok(s.id.clone());
    }
    let (new, s) = crate::connect(lock, SourceKind::GitRepo, location, git_ref, today)?;
    *lock = new;
    Ok(s.id)
}

/// Adopts one part through the gate: copied when its licence is known, else linked. One that is
/// adopted already is updated in place, unless it is the same.
#[allow(clippy::too_many_arguments)]
fn take(
    root: &Path,
    cx: &Context,
    lock: &mut SourcesLock,
    layout: Option<&Layout>,
    consent: &[String],
    part: &Part,
    today: &str,
    adopted: &mut Vec<Adopted>,
    asks: &mut Vec<PartAsk>,
) -> Result<(), String> {
    let Some(kind) = part.kind.item() else {
        return Ok(());
    };
    let here =
        |e: &sy_model::sources::LockEntry| e.item.source == part.source && e.item.path == part.path;
    let held = lock.entries.iter().find(|e| here(e) && e.active());
    let held = held.map(|e| (e.mode == Mode::Link, e.hash.clone()));
    if let Some((_, hash)) = &held {
        let s = lock
            .source(&part.source)
            .ok_or("its source isn't connected")?;
        let l = crate::list(s, cx).map_err(|e| e.to_string())?;
        let item = l.items.iter().find(|x| x.path == part.path);
        if item.is_some_and(|x| x.hash.as_ref() == Some(hash)) {
            // Only its licence moved: its pin says so too.
            for e in lock.entries.iter_mut().filter(|e| here(e)) {
                e.licence.clone_from(&part.licence);
            }
            return Ok(());
        }
    }
    // Locked, it stays on this device, out of the workspace's own files. Its scripts need no yes
    // of their own, because the lock keeps them from running.
    let lock_it = consent.contains(&look::Part::lock(&part.id));
    let mut ask = Ask {
        source: part.source.clone(),
        item: part.path.clone(),
        link: lock_it
            || held.as_ref().map_or_else(
                || matches!(part.licence.as_str(), "NONE" | "NOASSERTION"),
                |(link, _)| *link,
            ),
        place: None,
        hidden_seen: lock_it || consent.contains(&look::Part::anyway(&part.id)),
    };
    if !ask.link && held.is_none() {
        let item = Item::new(part.path.clone(), kind, part.name.clone());
        let place = adopt::default_place(root, layout, &item)?;
        let landed = |p: &str| {
            adopted
                .iter()
                .any(|a| a.gate.place.as_deref().is_some_and(|x| x == p))
        };
        ask.place = Some(
            if sy_write::lifecycle::occupied(root, &place)? || landed(&place) {
                beside(&place, &part.source)
            } else {
                place
            },
        );
    }
    let at = pinned(lock, part);
    let mut gate = adopt::preview(root, cx, &at, layout, &ask)?;
    if !ask.link && held.is_none() && gate.files.iter().any(|f| f.binary) {
        // A copy holds only text, so one with a picture or a font is read in place.
        ask.link = true;
        ask.place = None;
        gate = adopt::preview(root, cx, &at, layout, &ask)?;
    }
    if gate.commit != part.commit {
        return Err(format!(
            "{} changed since it was looked at. Look again.",
            part.name
        ));
    }
    let id = |t: &Tool| format!("{}/{}", part.id, t.id);
    let (yes, no): (Vec<&Tool>, Vec<&Tool>) = gate
        .tools
        .iter()
        .partition(|t| lock_it || consent.contains(&id(t)));
    if !no.is_empty() {
        asks.extend(no.into_iter().map(|t| PartAsk {
            id: id(t),
            part: part.id.clone(),
            tool: t.clone(),
        }));
        return Ok(());
    }
    let answer = Answer {
        hash: gate.hash.clone(),
        consent: yes.into_iter().map(|t| t.id.clone()).collect(),
    };
    let mut a = adopt::propose_files(root, cx, &at, layout, &ask, &answer, today)?;
    a.entry.copy_hash = copy_hash(&a);
    lock.entries.retain(|e| !here(e));
    lock.entries.push(a.entry.clone());
    adopted.push(a);
    Ok(())
}

/// The lock with the part's source at the commit it was looked at. A commit never changes, so each
/// part is read from the one checkout, not fetched again.
fn pinned(lock: &SourcesLock, part: &Part) -> SourcesLock {
    let mut at = lock.clone();
    if let Some(s) = at.sources.iter_mut().find(|s| s.id == part.source)
        && part.commit.is_some()
    {
        s.git_ref.clone_from(&part.commit);
    }
    at
}

/// The content hash of the copy a proposal writes, as it will be on disk.
fn copy_hash(a: &Adopted) -> Option<String> {
    let place = a.entry.path.as_deref()?;
    let folder = format!("{place}/");
    let written = a.proposal.changes.iter().filter(|c| !c.removes);
    let mut files: Vec<(&str, &[u8])> = Vec::new();
    for c in written {
        if c.path == place {
            return Some(sy_model::sources::bytes_hash(&c.after));
        }
        if let Some(rel) = c.path.strip_prefix(&folder) {
            files.push((rel, &c.after));
        }
    }
    (!files.is_empty()).then(|| sy_model::sources::folder_hash(&files))
}

/// The same place under a name of its own: `skills/tdd` as `skills/tdd-owner-repo`.
fn beside(place: &str, source: &str) -> String {
    match place.rsplit_once('.') {
        Some((stem, ext)) if !ext.contains('/') => format!("{stem}-{source}.{ext}"),
        _ => format!("{place}-{source}"),
    }
}

fn capped(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// The one proposal: every adopted part's files, and the lock once.
fn proposal(
    root: &Path,
    new: &SourcesLock,
    a: &Added,
    verb: &str,
    moved: Vec<sy_write::Change>,
) -> Result<Option<Proposal>, String> {
    let i = &a.integration;
    let title = format!("{verb} {}", i.name);
    let count = |on: bool| i.parts.iter().filter(|p| p.on == on).count();
    let mut why = vec![format!("{} parts on, {} off.", count(true), count(false))];
    let named = |copied: bool| -> Vec<String> {
        let some = a
            .adopted
            .iter()
            .filter(|x| x.gate.place.is_some() == copied);
        some.map(|x| match &x.gate.place {
            Some(p) => format!("{} to {p} ({})", x.gate.name, x.entry.licence),
            None => format!("{} ({})", x.gate.name, x.entry.licence),
        })
        .collect()
    };
    for (what, list) in [("Copied in", named(true)), ("Linked", named(false))] {
        if !list.is_empty() {
            why.push(format!("{what}: {}.", list.join(", ")));
        }
    }
    let why = why.join("\n");
    let mut changes: Vec<sy_write::Change> = a
        .adopted
        .iter()
        .flat_map(|x| x.proposal.changes.iter())
        .filter(|c| c.path != FILE)
        .cloned()
        .collect();
    // Two parts of one repository carry the same notice once.
    let mut seen = BTreeSet::new();
    changes.retain(|c| seen.insert(c.path.clone()));
    changes.extend(moved);
    let lock = sy_write::sources::propose(root, new, &title, &why)?;
    changes.extend(lock.map(|p| p.changes).unwrap_or_default());
    Ok((!changes.is_empty()).then_some(Proposal {
        title,
        why,
        changes,
    }))
}

/// A change to an integration's settings: what is left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    pub on: Option<bool>,
    pub projects: Option<Projects>,
    pub chats: Option<bool>,
    pub review: Option<Review>,
    pub permissions: Option<GroupSettings>,
    pub lead_when_fits: Option<bool>,
    /// Each of these lists replaces the one there.
    pub names: Option<Vec<Name>>,
    pub name_is_everyday_word: Option<bool>,
    pub phrases: Option<Vec<PhraseSetting>>,
    pub not_for: Option<Vec<String>>,
    pub covers: Option<Vec<String>>,
    /// By part id.
    pub parts: BTreeMap<String, PartSettings>,
}

/// One permission for a whole group. The group's parts lose their own, as "Always allow all" says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct GroupSettings {
    pub reads: Option<Permission>,
    pub changes: Option<Permission>,
    pub runs: Option<Permission>,
    pub sends: Option<Permission>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PartSettings {
    pub on: Option<bool>,
    /// `null` follows its group again.
    #[serde(deserialize_with = "present")]
    pub permission: Option<Option<Permission>>,
}

/// Tells `null` from left out.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<Permission>>, D::Error> {
    Option::deserialize(d).map(Some)
}

/// The lock with these settings changed. A part whose files were never taken can't be switched on
/// here; [`NEEDS_FILES`] starts the reason.
pub fn set(
    lock: &SourcesLock,
    id: &str,
    to: &Settings,
    requests: &Requests,
) -> Result<Edit, String> {
    let mut out = lock.clone();
    let i = out
        .integrations
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| format!("no integration {id}"))?;
    if let Some(v) = to.on {
        i.on = v;
    }
    if let Some(v) = &to.projects {
        i.projects = v.clone();
    }
    if let Some(v) = to.chats {
        i.chats = v;
    }
    if let Some(v) = to.review {
        i.review = v;
    }
    if let Some(v) = to.lead_when_fits {
        i.lead_when_fits = v;
    }
    if let Some(v) = to.name_is_everyday_word {
        i.name_is_everyday_word = v;
    }
    for (slot, v) in [(&mut i.not_for, &to.not_for), (&mut i.covers, &to.covers)] {
        if let Some(v) = v {
            slot.clone_from(v);
        }
    }
    if let Some(v) = &to.names {
        i.names.clone_from(v);
    }
    if let Some(v) = &to.phrases {
        i.phrases = wording::phrases(i, v, requests)?;
    }
    if let Some(g) = &to.permissions {
        use sy_model::sources::integration::Group;
        for (group, slot, v) in [
            (Group::Reads, &mut i.permissions.reads, g.reads),
            (Group::Changes, &mut i.permissions.changes, g.changes),
            (Group::Runs, &mut i.permissions.runs, g.runs),
            (Group::Sends, &mut i.permissions.sends, g.sends),
        ] {
            let Some(v) = v else { continue };
            *slot = v;
            for p in i.parts.iter_mut().filter(|p| p.kind.group() == group) {
                p.permission = None;
            }
        }
    }
    for (pid, s) in &to.parts {
        let p = i
            .parts
            .iter_mut()
            .find(|p| p.id == *pid)
            .ok_or_else(|| format!("{} has no part {pid}", i.name))?;
        if let Some(v) = s.permission {
            p.permission = v;
        }
        if let Some(on) = s.on {
            if on && sy_model::sources::integration::held(lock, p).is_some() {
                return Err(format!("{} is out of use. Restore it first.", p.name));
            }
            let taken = lock
                .entries
                .iter()
                .any(|e| e.item.source == p.source && e.item.path == p.path && e.active());
            if on && p.kind.item().is_some() && !taken {
                return Err(format!("{NEEDS_FILES} {}.", p.name));
            }
            p.on = on;
        }
    }
    let title = format!("Change {}", i.name);
    checked(out, title, "Its settings.")
}

/// How [`set`]'s reason starts for a part that has to go through the gate first.
pub const NEEDS_FILES: &str = "Its files aren't here yet:";

#[cfg(test)]
mod tests;
