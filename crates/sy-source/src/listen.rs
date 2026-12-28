//! Mute and listen (Stage L item L2.3; plan 18 §4.3, §4.5; security review LS3, LS5).
//!
//! - **Muted reaches no agent.** A new source starts muted. Muting and unmuting are proposals on
//!   `sources.lock` ([`mute`]), like every other write. The workspace itself can't be muted.
//! - **The listener checks each source on a schedule** ([`every`]): the source's `listener.every`
//!   (an ISO 8601 duration such as `P1D`, or `off`), once a day when the lock says nothing, and
//!   never more often than [`FLOOR`]. Muted and listening is the default, so a muted source's
//!   changes still reach the person.
//! - **Change detection** compares a listing with the one before ([`check`]): the commit, then
//!   each item's content hash. New, changed and removed items become one inbox entry ([`Entry`]).
//!   The first check of a source only remembers what it holds, so connecting one doesn't flood
//!   the inbox.
//! - **An adopted copy never changes on its own** (LS5). When the upstream bytes of an adopted
//!   item differ from its pin, that is an inbox entry and, for a source that isn't muted, at most
//!   one proposal ([`propose_update`]): it carries the new bytes and the new pin, and a person
//!   applies it or not. A further change upstream replaces the waiting proposal rather than
//!   adding a second. **A muted source's listener only reports**: no proposal is made for it.
//! - **Updates pass the adopt gate's checks** (L2.4, [`gate_check`]): one with hidden text, or one
//!   that adds or changes a hook or an MCP server, is stopped ([`Gated::Stopped`]) and waits for the
//!   person at the adopt gate instead of arriving as a proposal.
//! - **The listener's own state** (when each source was last checked, what it held, the inbox)
//!   lives in the app's data folder, never in the workspace ([`state_path`]). Writing
//!   `listener.last_checked` into the lock would need a proposal on every check.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sy_model::sources::integration::is_part;
use sy_model::sources::{
    HashCheck, ItemKind, Listener, LockEntry, Mode, Source, SourceKind, SourcesLock,
};
use sy_write::{Change, Proposal};

use crate::switches::{Edit, checked};
use crate::{Context, Item, Listing};

/// How often a source is checked when its lock record doesn't say.
pub const DEFAULT_EVERY: &str = "P1D";

/// The shortest gap between two checks of one source, whatever the lock says.
pub const FLOOR: Duration = Duration::from_secs(5 * 60);

/// The most inbox entries kept; the oldest go first.
pub const INBOX_MAX: usize = 500;

// ---------------------------------------------------------------------------------------------
// The schedule

/// Reads `listener.every`: an ISO 8601 duration in days, hours and minutes (`P1D`, `PT6H`,
/// `P1DT12H`), or `off` (none). Shorter than [`FLOOR`] is raised to it.
pub fn parse_every(text: &str) -> Result<Option<Duration>, String> {
    if text == "off" {
        return Ok(None);
    }
    let bad = || format!("{text:?} isn't a duration like P1D, PT6H or PT30M, or off");
    let rest = text.strip_prefix('P').ok_or_else(bad)?;
    let (days, time) = match rest.split_once('T') {
        Some((d, t)) if !t.is_empty() => (d, t),
        Some(_) => return Err(bad()),
        None => (rest, ""),
    };
    let mut secs: u64 = 0;
    let mut any = false;
    let mut take = |part: &str, units: &[(char, u64)]| -> Result<(), String> {
        let mut num = String::new();
        let mut next = 0;
        for c in part.chars() {
            if c.is_ascii_digit() {
                num.push(c);
                continue;
            }
            let at = units[next..]
                .iter()
                .position(|(u, _)| *u == c)
                .ok_or_else(bad)?;
            let n: u64 = num.parse().map_err(|_| bad())?;
            secs = secs.saturating_add(n.saturating_mul(units[next + at].1));
            num.clear();
            next += at + 1;
            any = true;
        }
        if num.is_empty() { Ok(()) } else { Err(bad()) }
    };
    take(days, &[('D', 86_400)])?;
    take(time, &[('H', 3_600), ('M', 60)])?;
    if !any || secs == 0 {
        return Err(bad());
    }
    Ok(Some(Duration::from_secs(secs).max(FLOOR)))
}

/// How often this source is checked: none when its listener is off. The workspace itself, and the
/// holding area, are never listened to (the watcher and the import read them).
pub fn every(source: &Source) -> Option<Duration> {
    if matches!(source.kind, SourceKind::Workspace | SourceKind::HoldingArea) {
        return None;
    }
    let text = source
        .listener
        .as_ref()
        .map_or(DEFAULT_EVERY, |l| l.every.as_str());
    parse_every(text).unwrap_or(Some(Duration::from_secs(86_400)))
}

/// Whether the source is due a check at `now`.
pub fn due(source: &Source, state: &State, now: DateTime<Utc>) -> bool {
    let Some(gap) = every(source) else {
        return false;
    };
    let last = state
        .sources
        .get(&source.id)
        .and_then(|s| DateTime::parse_from_rfc3339(&s.last_checked).ok());
    match last {
        None => true,
        Some(t) => now
            .signed_duration_since(t.with_timezone(&Utc))
            .to_std()
            .is_ok_and(|d| d >= gap),
    }
}

// ---------------------------------------------------------------------------------------------
// Mute, unmute and the schedule, as edits to the lock

/// Mutes or unmutes a source. A muted source is still listened to, but nothing in it reaches an
/// agent (LS3). Pass the edit to `sy_write::sources::propose`.
pub fn mute(lock: &SourcesLock, id: &str, muted: bool) -> Result<Edit, String> {
    let mut out = lock.clone();
    let s = out
        .sources
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("no source {id} in sources.lock"))?;
    if s.kind == SourceKind::Workspace {
        return Err(format!(
            "{id} is your own workspace; it can't be muted. Switch items off instead"
        ));
    }
    s.muted = muted;
    let listening = every(s).is_some();
    let (title, why) = if muted {
        (
            format!("Mute {id}"),
            if listening {
                "Nothing from this source reaches an agent. The listener keeps checking it and \
                 tells you what changes."
                    .to_owned()
            } else {
                "Nothing from this source reaches an agent. Its listener is off, so you won't \
                 hear when it changes; turning it on is recommended."
                    .to_owned()
            },
        )
    } else {
        (
            format!("Unmute {id}"),
            "The items switched on in this source reach agents once this is applied. Changes to \
             what you adopted from it still come as proposals, never on their own."
                .to_owned(),
        )
    };
    checked(out, title, &why)
}

/// Sets how often the listener checks a source: an ISO 8601 duration such as `P1D`, or `off`.
pub fn listen_every(lock: &SourcesLock, id: &str, text: &str) -> Result<Edit, String> {
    let gap = parse_every(text)?;
    let mut out = lock.clone();
    let s = out
        .sources
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("no source {id} in sources.lock"))?;
    if matches!(s.kind, SourceKind::Workspace | SourceKind::HoldingArea) {
        return Err(format!(
            "{id} isn't listened to; only connected sources are"
        ));
    }
    let last_checked = s.listener.as_ref().and_then(|l| l.last_checked.clone());
    s.listener = Some(Listener {
        every: text.to_owned(),
        last_checked,
    });
    let why = match (gap, s.muted) {
        (None, true) => "The listener stops. This source is muted, so you won't hear when it \
                         changes."
            .to_owned(),
        (None, false) => "The listener stops. Changes to what you adopted from this source \
                          won't be noticed until you turn it on again."
            .to_owned(),
        (Some(_), _) => format!("The listener checks this source every {}.", plain(text)),
    };
    let title = if gap.is_none() {
        format!("Stop listening to {id}")
    } else {
        format!("Listen to {id} every {}", plain(text))
    };
    checked(out, title, &why)
}

/// `P1D` as "1 day", `PT6H` as "6 hours".
fn plain(text: &str) -> String {
    let mut out = Vec::new();
    let mut num = String::new();
    for c in text.chars().skip(1) {
        match c {
            '0'..='9' => num.push(c),
            'T' => {}
            u => {
                let word = match u {
                    'D' => "day",
                    'H' => "hour",
                    _ => "minute",
                };
                let s = if num == "1" { "" } else { "s" };
                out.push(format!("{num} {word}{s}"));
                num.clear();
            }
        }
    }
    out.join(" ")
}

// ---------------------------------------------------------------------------------------------
// The listener's state and its inbox

/// What one item looked like at the last check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub kind: ItemKind,
    pub name: String,
    /// Its content hash, or the commit or tree another repository pins it at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print: Option<String>,
}

/// What a source held at its last check.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub items: BTreeMap<String, Seen>,
}

impl Snapshot {
    pub fn of(l: &Listing) -> Snapshot {
        Snapshot {
            commit: l.commit.clone(),
            version: l.version.clone(),
            items: l
                .items
                .iter()
                .map(|i| {
                    (
                        i.path.clone(),
                        Seen {
                            kind: i.kind,
                            name: i.name.clone(),
                            print: print(i),
                        },
                    )
                })
                .collect(),
        }
    }
}

/// An item's fingerprint: its content hash, else the commit, tree or version that pins its bytes
/// in another repository.
pub fn print(i: &Item) -> Option<String> {
    i.hash.clone().or_else(|| {
        let r = i.remote.as_ref()?;
        r.commit
            .as_ref()
            .map(|c| format!("commit:{c}"))
            .or_else(|| r.tree.as_ref().map(|t| format!("tree:{t}")))
            .or_else(|| i.version.as_ref().map(|v| format!("version:{v}")))
    })
}

/// One source's listener state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceState {
    /// When it was last checked, RFC 3339.
    pub last_checked: String,
    /// What it held then; none until a listing succeeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<Snapshot>,
    /// Why the last check failed, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Each adopted item's licence as last read upstream, by item key (L2.5): the drift audit
    /// compares it with the pinned one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub licences: BTreeMap<String, String>,
}

/// A proposal raised for one adopted item, and the upstream state it carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raised {
    pub upstream: String,
    /// The saved proposal's id; empty when the update was stopped for the adopt gate.
    pub proposal: String,
    /// The update waits for the adopt gate (L2.4) rather than a proposal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
}

/// How an item changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "InboxHow")]
#[serde(rename_all = "kebab-case")]
pub enum How {
    Added,
    Changed,
    Removed,
}

/// One changed item in an inbox entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "InboxChange")]
pub struct ItemChange {
    /// The item's key in its source.
    pub path: String,
    #[ts(type = "string")]
    pub kind: ItemKind,
    pub name: String,
    pub how: How,
    /// The person adopted this item: its pin no longer matches upstream.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub adopted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after: Option<String>,
    /// The proposal raised for an adopted item, by its saved id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub proposal: Option<String>,
    /// The update was stopped for the adopt gate (L2.4) instead of proposed: why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gate: Option<Stopped>,
}

/// A commit or version a source was read at.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "InboxPoint")]
pub struct Point {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
}

/// One inbox entry: what changed in one source between two checks (SY-25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "InboxEntry")]
pub struct Entry {
    pub id: String,
    pub source: String,
    /// When the listener saw it, RFC 3339.
    pub at: String,
    /// Whether the source was muted then: the inbox's "from muted sources" filter.
    pub muted: bool,
    pub from: Point,
    pub to: Point,
    pub changes: Vec<ItemChange>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read: bool,
}

impl Entry {
    /// Whether it touches anything the person adopted: the inbox's "adopted items" filter.
    pub fn adopted(&self) -> bool {
        self.changes.iter().any(|c| c.adopted)
    }
}

/// The listener's state for one workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub sources: BTreeMap<String, SourceState>,
    /// Newest last.
    #[serde(default)]
    pub inbox: Vec<Entry>,
    /// Keyed `<source>/<item key>`.
    #[serde(default)]
    pub raised: BTreeMap<String, Raised>,
}

/// Where the listener keeps its state for this workspace: the app's data folder, never the
/// workspace.
pub fn state_path(workspace: &Path) -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("design", "snds", "sy")?;
    let w = workspace
        .canonicalize()
        .unwrap_or_else(|_| workspace.to_path_buf());
    let key: String = Sha256::digest(w.to_string_lossy().as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    Some(dirs.data_dir().join("listener").join(format!("{key}.json")))
}

impl State {
    /// Reads the state; an empty one when there is none yet.
    pub fn load(path: &Path) -> Result<State, String> {
        match std::fs::read(path) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Writes the state whole, through a temporary file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let dir = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let tmp = path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Reads, changes and writes the state while holding its lock, so the service and the command
    /// line never write over each other.
    pub fn with<T>(path: &Path, f: impl FnOnce(&mut State) -> T) -> Result<T, String> {
        let _held = crate::tree::Held::take(path)?;
        let mut s = State::load(path)?;
        let out = f(&mut s);
        s.save(path)?;
        Ok(out)
    }

    /// Marks inbox entries read. Returns how many it found.
    pub fn mark_read(&mut self, ids: &[&str]) -> usize {
        let mut n = 0;
        for e in &mut self.inbox {
            if ids.contains(&e.id.as_str()) {
                e.read = true;
                n += 1;
            }
        }
        n
    }

    /// Entries not yet read.
    pub fn unread(&self) -> usize {
        self.inbox.iter().filter(|e| !e.read).count()
    }
}

// ---------------------------------------------------------------------------------------------
// Change detection

/// An adopted item whose upstream bytes no longer match its pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub entry: LockEntry,
    /// The item as listed now.
    pub item: Item,
    pub upstream: String,
    pub commit: Option<String>,
    pub version: Option<String>,
}

/// What one check found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// The new inbox entry, already added to the state; none when nothing changed.
    pub entry: Option<String>,
    /// Adopted items that need a proposal. Always empty for a muted source: its listener only
    /// reports.
    pub updates: Vec<Update>,
}

fn key(source: &str, path: &str) -> String {
    format!("{source}/{path}")
}

/// Whether an adopted item's upstream differs from its pin, with the upstream's fingerprint.
fn moved(entry: &LockEntry, item: &Item) -> Option<String> {
    match (
        &item.hash,
        item.remote.as_ref().and_then(|r| r.commit.as_ref()),
    ) {
        (Some(h), _) => (*h != entry.hash).then(|| h.clone()),
        (None, Some(c)) => entry
            .commit
            .as_ref()
            .is_some_and(|pin| pin != c)
            .then(|| format!("commit:{c}")),
        _ => None,
    }
}

/// Compares a source's listing with what the listener saw last, and its adopted items with their
/// pins. A change becomes one inbox entry in `state`; an adopted item whose upstream moved
/// becomes an [`Update`], unless the source is muted or a proposal for the same upstream was
/// already raised. `now` is RFC 3339.
pub fn check(
    lock: &SourcesLock,
    source: &Source,
    listing: &Listing,
    state: &mut State,
    now: &str,
) -> Found {
    let adopted: BTreeMap<&str, &LockEntry> = lock
        .entries
        .iter()
        // A parked, archived, deleted or detached item gets no update offers.
        .filter(|e| e.item.source == source.id && e.tracked())
        // An integration's part is updated with the rest of it (`integrate::update`).
        .filter(|e| !is_part(lock, &e.item.source, &e.item.path))
        .map(|e| (e.item.path.as_str(), e))
        .collect();
    let after = Snapshot::of(listing);
    let st = state.sources.entry(source.id.clone()).or_default();
    let before = st.seen.take();
    st.last_checked = now.to_owned();
    st.error = None;
    st.seen = Some(after.clone());

    let mut changes: Vec<ItemChange> = Vec::new();
    let mut updates = Vec::new();
    let change =
        |path: &str, s: &Seen, how, before: Option<String>, after: Option<String>| ItemChange {
            path: path.to_owned(),
            kind: s.kind,
            name: s.name.clone(),
            how,
            adopted: false,
            before,
            after,
            proposal: None,
            gate: None,
        };
    if let Some(b) = &before {
        for (path, s) in &after.items {
            match b.items.get(path) {
                None => changes.push(change(path, s, How::Added, None, s.print.clone())),
                Some(old) if old.print != s.print => changes.push(change(
                    path,
                    s,
                    How::Changed,
                    old.print.clone(),
                    s.print.clone(),
                )),
                Some(_) => {}
            }
        }
        for (path, s) in &b.items {
            if !after.items.contains_key(path) {
                changes.push(change(path, s, How::Removed, s.print.clone(), None));
            }
        }
    }
    // Adopted items: compared with their pins on every check, the first one too.
    for item in &listing.items {
        let Some(entry) = adopted.get(item.path.as_str()) else {
            continue;
        };
        let Some(upstream) = moved(entry, item) else {
            continue;
        };
        let k = key(&source.id, &item.path);
        let already = state.raised.get(&k).is_some_and(|r| r.upstream == upstream);
        match changes.iter_mut().find(|c| c.path == item.path) {
            Some(c) => c.adopted = true,
            None if !already && (before.is_none() || !source.muted) => {
                let s = &after.items[&item.path];
                let mut c = change(
                    &item.path,
                    s,
                    How::Changed,
                    Some(entry.hash.clone()),
                    Some(upstream.clone()),
                );
                c.adopted = true;
                changes.push(c);
            }
            None => {}
        }
        if !source.muted && !already {
            updates.push(Update {
                entry: (*entry).clone(),
                item: item.clone(),
                upstream,
                commit: listing.commit.clone(),
                version: listing.version.clone(),
            });
        }
    }
    for c in &mut changes {
        if adopted.contains_key(c.path.as_str()) && c.how == How::Removed {
            c.adopted = true;
        }
    }
    if changes.is_empty() {
        return Found {
            entry: None,
            updates,
        };
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    let from = before.as_ref().map_or_else(
        || Point {
            commit: listing.commit.clone(),
            version: listing.version.clone(),
        },
        |b| Point {
            commit: b.commit.clone(),
            version: b.version.clone(),
        },
    );
    let to = Point {
        commit: listing.commit.clone(),
        version: listing.version.clone(),
    };
    let id = {
        let mut h = Sha256::new();
        h.update(source.id.as_bytes());
        h.update([0]);
        h.update(now.as_bytes());
        for c in &changes {
            h.update([0]);
            h.update(c.path.as_bytes());
            h.update(c.after.as_deref().unwrap_or("").as_bytes());
        }
        let d: String = h
            .finalize()
            .iter()
            .take(6)
            .map(|b| format!("{b:02x}"))
            .collect();
        format!("{}-{d}", source.id)
    };
    state.inbox.push(Entry {
        id: id.clone(),
        source: source.id.clone(),
        at: now.to_owned(),
        muted: source.muted,
        from,
        to,
        changes,
        read: false,
    });
    if state.inbox.len() > INBOX_MAX {
        let extra = state.inbox.len() - INBOX_MAX;
        state.inbox.drain(..extra);
    }
    Found {
        entry: Some(id),
        updates,
    }
}

// ---------------------------------------------------------------------------------------------
// The one proposal for an adopted item

/// The files in an item, `/`-separated and relative to it, with their bytes. A single file is
/// the empty path. Symlinks are refused.
pub(crate) fn files_of(at: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    fn walk(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<u8>>) -> Result<(), String> {
        for e in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let e = e.map_err(|e| e.to_string())?;
            let name = e.file_name().to_string_lossy().into_owned();
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let t = e.file_type().map_err(|e| e.to_string())?;
            if t.is_symlink() {
                return Err(format!("{} is a symlink", e.path().display()));
            } else if t.is_dir() {
                walk(&e.path(), &rel, out)?;
            } else {
                let b = sy_model::text::read_capped(e.path())
                    .map_err(|err| format!("{}: {err}", e.path().display()))?;
                out.insert(rel, b);
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    let meta = match std::fs::symlink_metadata(at) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(format!("{}: {e}", at.display())),
    };
    if meta.file_type().is_symlink() {
        return Err(format!("{} is a symlink", at.display()));
    }
    if meta.is_file() {
        let b = sy_model::text::read_capped(at).map_err(|e| format!("{}: {e}", at.display()))?;
        out.insert(String::new(), b);
    } else {
        walk(at, "", &mut out)?;
    }
    Ok(out)
}

pub(crate) fn join(base: &str, rel: &str) -> String {
    if rel.is_empty() {
        base.to_owned()
    } else {
        format!("{base}/{rel}")
    }
}

/// A scratch folder in the cache, removed when dropped.
pub(crate) struct Scratch(pub(crate) PathBuf);

impl Scratch {
    pub(crate) fn new(cx: &Context) -> Result<Scratch, String> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let p = cx
            .cache
            .join("listen")
            .join(format!("{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        Ok(Scratch(p))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Why an update waits for the adopt gate instead of arriving as a proposal (L2.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "GateStopped")]
pub struct Stopped {
    /// Hidden text in the new bytes (security review LS4), as `file line N (what)`. The gate
    /// stays shut for these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// Hooks and MCP servers the update adds or changes, as `hook hooks/hooks.json`. Each needs
    /// the person's yes at the gate (LS3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    /// The source no longer licenses the item for use (L2.5, plan 18 T10): the licence upstream
    /// now. No update comes from it until it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub licence: Option<String>,
}

/// What an update for an adopted item came to.
#[derive(Debug, Clone)]
pub enum Gated {
    /// Nothing in it needs the gate: the one proposal, for a person to apply.
    Ready(Proposal),
    /// It has hidden text or brings a hook or MCP server: no proposal. The person opens the adopt
    /// gate for it (`adopt::preview` on the adopted item), which shows why and asks.
    Stopped(Stopped),
}

/// The gate's checks on an update's new files (L2.4): hidden text anywhere, and hooks or MCP
/// servers in files that are new or changed. `old` is empty for a linked item, so every tool in it
/// counts.
pub fn gate_check(
    new: &BTreeMap<String, Vec<u8>>,
    old: &BTreeMap<String, Vec<u8>>,
    leaf: &str,
) -> Stopped {
    let mut out = Stopped {
        hidden: Vec::new(),
        tools: Vec::new(),
        licence: None,
    };
    for (f, bytes) in new {
        let shown = if f.is_empty() { leaf } else { f.as_str() };
        if let Ok(t) = std::str::from_utf8(bytes) {
            for h in crate::adopt::hidden::scan(shown, t) {
                let line = format!("{} line {} ({})", h.file, h.line, h.name);
                if !out.hidden.contains(&line) {
                    out.hidden.push(line);
                }
            }
        }
        if old.get(f) == Some(bytes) {
            continue;
        }
        for t in crate::adopt::tools::tools_in(shown, bytes) {
            if t.kind != crate::adopt::ToolKind::Script {
                out.tools.push(format!("{} {}", t.kind.word(), t.file));
            }
        }
    }
    out.tools.dedup();
    out
}

/// The one proposal for an adopted item whose upstream moved: the new bytes over the adopted copy
/// (a copied item) and the new pin in `sources.lock`. Nothing is written here; a person applies
/// it, with compare-and-swap and exact undo. The new bytes are fetched into a scratch folder in
/// the cache and must still have the hash they were listed with.
///
/// The update passes the adopt gate's checks first ([`gate_check`]). One with hidden text, or one
/// that adds or changes a hook or an MCP server, is [`Gated::Stopped`]: no proposal is made, and
/// the person takes it through the gate.
pub fn propose_update(
    root: &Path,
    lock: &SourcesLock,
    source: &Source,
    up: &Update,
    cx: &Context,
) -> Result<Gated, String> {
    let scratch = Scratch::new(cx)?;
    let got = crate::fetch(source, &up.item, cx, &scratch.0).map_err(|e| e.to_string())?;
    let path = &up.entry.item.path;
    let mut new_files = files_of(&got.path)?;
    if up.entry.mode == Mode::Copy {
        crate::stamp_origin(
            &source.location,
            up.item.bytes_at(),
            up.item.remote.as_ref(),
            up.entry.kind,
            got.commit.as_deref().or(up.commit.as_deref()),
            &up.entry.licence,
            &mut new_files,
        );
    }
    let old_files = match (up.entry.mode, up.entry.path.as_deref()) {
        (Mode::Copy, Some(rel)) => {
            files_of(&sy_write::proposal::inside(root, rel).map_err(|e| e.to_string())?)?
        }
        _ => BTreeMap::new(),
    };
    let leaf = path.rsplit('/').next().unwrap_or(path);
    let stop = gate_check(&new_files, &old_files, leaf);
    if !stop.hidden.is_empty() || !stop.tools.is_empty() {
        return Ok(Gated::Stopped(stop));
    }

    let mut new_lock = lock.clone();
    let e = new_lock
        .entries
        .iter_mut()
        .find(|e| e.item.source == source.id && e.item.path == *path)
        .ok_or_else(|| format!("{}/{path} isn't adopted", source.id))?;
    let by_hash = e.pinned_by_hash();
    e.hash.clone_from(&got.hash);
    e.commit = got.commit.clone().or_else(|| up.commit.clone());
    e.version = got.version.clone().or_else(|| up.version.clone());
    // A local folder's item stays pinned by its hash alone (L2.5).
    if by_hash && e.commit.is_none() && e.version.is_none() {
        e.version = Some(sy_model::sources::hash_pin(&got.hash));
    }

    let title = format!("Update {path} from {}", source.id);
    let mut why = vec![format!(
        "{} changed {path} upstream{}. Your adopted copy stays as it is until you apply this.",
        source.id,
        match (&up.entry.commit, &got.commit) {
            (Some(a), Some(b)) if a != b => format!(" (commit {} to {})", short(a), short(b)),
            _ => String::new(),
        }
    )];
    let mut changes: Vec<Change> = Vec::new();
    if up.entry.mode == Mode::Copy
        && let Some(rel) = up.entry.path.as_deref()
    {
        if let Ok(HashCheck::Differs { .. }) = up.entry.check(root) {
            why.push(
                "Your copy was edited after you adopted it. Applying this replaces those edits; \
                 the diff shows them."
                    .to_owned(),
            );
        }
        for (f, after) in &new_files {
            let before = old_files.get(f).cloned().unwrap_or_default();
            changes.push(Change::new(&join(rel, f), before, after.clone()));
        }
        for (f, before) in &old_files {
            if !new_files.contains_key(f) {
                changes.push(Change::remove(&join(rel, f), before.clone()));
            }
        }
    } else {
        why.push("It is linked, not copied, so only its pin moves.".to_owned());
    }
    let lock_p = sy_write::sources::propose(root, &new_lock, &title, "")?;
    changes.extend(lock_p.map(|p| p.changes).unwrap_or_default());
    Ok(Gated::Ready(Proposal {
        title,
        why: why.join("\n"),
        changes,
    }))
}

fn short(c: &str) -> &str {
    &c[..c.len().min(7)]
}

// ---------------------------------------------------------------------------------------------
// One pass of the listener

/// Where the listener saves its proposals: the workspace's proposal store.
pub trait Proposals {
    /// Saves a new proposal; returns its id.
    fn save(&self, p: &Proposal) -> Result<String, String>;
    /// Replaces a waiting proposal's content, keeping its id.
    fn resave(&self, id: &str, p: &Proposal) -> Result<(), String>;
    /// Whether this proposal still waits for review.
    fn waiting(&self, id: &str) -> bool;
}

impl Proposals for sy_write::store::Store {
    fn save(&self, p: &Proposal) -> Result<String, String> {
        let created = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        sy_write::store::Store::save(self, p, &created).map(|s| s.id)
    }

    fn resave(&self, id: &str, p: &Proposal) -> Result<(), String> {
        let saved = self.load(id)?;
        sy_write::store::Store::resave(self, &saved, p).map(|_| ())
    }

    fn waiting(&self, id: &str) -> bool {
        self.load(id)
            .is_ok_and(|s| s.state == sy_write::store::State::Proposed)
    }
}

/// A proposal store that saves each of the listener's proposals with what `meta` gives it: its
/// review context and its evaluator record (Stage L L1.5, X3). The service and `sy sources check`
/// pass one, so an upstream update arrives like every other write Synapse makes.
pub struct WithMeta<'a> {
    pub store: &'a sy_write::store::Store,
    pub meta: &'a dyn Fn(&Proposal) -> sy_write::store::Meta,
}

impl Proposals for WithMeta<'_> {
    fn save(&self, p: &Proposal) -> Result<String, String> {
        let created = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        self.store
            .save_with(p, &created, &(self.meta)(p))
            .map(|s| s.id)
    }

    fn resave(&self, id: &str, p: &Proposal) -> Result<(), String> {
        let saved = self.store.load(id)?;
        self.store
            .resave_with(&saved, p, &(self.meta)(p))
            .map(|_| ())
    }

    fn waiting(&self, id: &str) -> bool {
        Proposals::waiting(self.store, id)
    }
}

/// The evaluator record for an upstream update (plan 16; origin `adopt`, plan 18 §8). No test
/// can prove an upstream's change from here, so its test is `none` and only the owner closes it.
pub fn adopt_record(p: &Proposal, family: &str, device: &str) -> sy_write::store::Record {
    sy_write::store::Record {
        origin: "adopt".to_owned(),
        class: "other".to_owned(),
        guess: format!(
            "{}: the updated item still serves what the adopted copy did, with nothing lost.",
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
        note: Some("An upstream update the listener found (L2.3).".to_owned()),
        ledger_id: None,
        ledger_ts: None,
    }
}

/// What one pass did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Pass {
    /// The sources checked, by id.
    pub checked: Vec<String>,
    /// The new inbox entries.
    pub entries: Vec<Entry>,
    /// Proposals saved or replaced, by id.
    pub proposals: Vec<String>,
    /// Updates stopped for the adopt gate instead of proposed, keyed `<source>/<item key>`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stopped: Vec<(String, Stopped)>,
    /// Sources that couldn't be listed or whose proposal couldn't be made, with why.
    pub failed: Vec<(String, String)>,
}

/// Whether everything taken from this source is an integration's, so the integration's own check
/// covers it.
fn only_integrated(lock: &SourcesLock, s: &Source) -> bool {
    let mut mine = lock.entries.iter().filter(|e| e.item.source == s.id);
    lock.integrations
        .iter()
        .any(|i| i.sources().contains(s.id.as_str()))
        && mine.all(|e| is_part(lock, &e.item.source, &e.item.path))
}

/// One pass of the listener over the workspace at `root`: each source that is due (every listened
/// source when `all`) is listed through its connector and checked. New changes go to the inbox in
/// the state at `state_at`; adopted items in sources that aren't muted get at most one proposal
/// each, saved to `store`. Nothing in the workspace is written.
pub fn run(
    root: &Path,
    cx: &Context,
    state_at: &Path,
    store: &dyn Proposals,
    now: DateTime<Utc>,
    all: bool,
) -> Result<Pass, String> {
    let Some(lock) = sy_write::sources::read(root)? else {
        return Ok(Pass::default());
    };
    let stamp = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut pass = Pass::default();
    // Which sources to read is decided under the state's lock; the reading happens outside it,
    // so a slow source never holds up the inbox.
    let todo: Vec<&Source> = {
        let state = {
            let _held = crate::tree::Held::take(state_at)?;
            State::load(state_at)?
        };
        lock.sources
            .iter()
            .filter(|s| every(s).is_some() && (all || due(s, &state, now)))
            .filter(|s| !only_integrated(&lock, s))
            .collect()
    };
    let mut lists = Vec::new();
    for s in todo {
        let got = crate::list(s, cx);
        // Each adopted item's licence upstream, for the drift audit and the licence rule (L2.5).
        let mut licences = BTreeMap::new();
        if let Ok(l) = &got {
            for e in lock.entries.iter().filter(|e| e.item.source == s.id) {
                if let Some(i) = l.items.iter().find(|i| i.path == e.item.path) {
                    licences.insert(
                        e.item.path.clone(),
                        crate::adopt::licence_of(s, i, cx).0.spdx,
                    );
                }
            }
        }
        lists.push((s, got, licences));
    }
    let mut work: Vec<(&Source, Update)> = Vec::new();
    State::with(state_at, |state| {
        for (s, got, licences) in &lists {
            pass.checked.push(s.id.clone());
            match got {
                Ok(l) => {
                    let found = check(&lock, s, l, state, &stamp);
                    if let Some(st) = state.sources.get_mut(&s.id) {
                        st.licences.clone_from(licences);
                    }
                    if let Some(id) = found.entry {
                        pass.entries.push(
                            state
                                .inbox
                                .iter()
                                .find(|e| e.id == id)
                                .cloned()
                                .expect("just added"),
                        );
                    }
                    work.extend(found.updates.into_iter().map(|u| (*s, u)));
                }
                Err(e) => {
                    let st = state.sources.entry(s.id.clone()).or_default();
                    st.last_checked.clone_from(&stamp);
                    st.error = Some(e.to_string());
                    pass.failed.push((s.id.clone(), e.to_string()));
                }
            }
        }
    })?;
    // The proposals: made outside the state's lock (a fetch can be slow), then recorded.
    let mut made: Vec<(String, Raised)> = Vec::new();
    let mut gated: Vec<(String, Raised, Stopped)> = Vec::new();
    for (s, up) in &work {
        let k = key(&s.id, &up.entry.item.path);
        // A source that no longer licenses the item for use drops out (plan 18 T10).
        let now = lists
            .iter()
            .find(|(x, _, _)| x.id == s.id)
            .and_then(|(_, _, l)| l.get(&up.entry.item.path));
        let gone = now.filter(|n| crate::drift::lost(&up.entry.licence, n));
        let p = match gone {
            Some(n) => Ok(Gated::Stopped(Stopped {
                hidden: Vec::new(),
                tools: Vec::new(),
                licence: Some(n.clone()),
            })),
            None => propose_update(root, &lock, s, up, cx),
        };
        let p = match p {
            Ok(Gated::Ready(p)) => p,
            Ok(Gated::Stopped(why)) => {
                pass.stopped.push((k.clone(), why.clone()));
                gated.push((
                    k,
                    Raised {
                        upstream: up.upstream.clone(),
                        proposal: String::new(),
                        stopped: true,
                    },
                    why,
                ));
                continue;
            }
            Err(e) => {
                pass.failed.push((s.id.clone(), format!("{k}: {e}")));
                continue;
            }
        };
        let before = State::load(state_at)?.raised.get(&k).cloned();
        let id = match before.filter(|r| !r.stopped && store.waiting(&r.proposal)) {
            Some(r) => store.resave(&r.proposal, &p).map(|()| r.proposal),
            None => store.save(&p),
        };
        match id {
            Ok(id) => {
                pass.proposals.push(id.clone());
                made.push((
                    k,
                    Raised {
                        upstream: up.upstream.clone(),
                        proposal: id,
                        stopped: false,
                    },
                ));
            }
            Err(e) => pass.failed.push((s.id.clone(), format!("{k}: {e}"))),
        }
    }
    if !gated.is_empty() {
        State::with(state_at, |state| {
            for (k, r, why) in gated {
                let (src, path) = k.split_once('/').unwrap_or((&k, ""));
                for e in state.inbox.iter_mut().rev().filter(|e| e.source == src) {
                    if let Some(c) = e.changes.iter_mut().find(|c| c.path == path && c.adopted) {
                        c.gate = Some(why.clone());
                        break;
                    }
                }
                for e in pass.entries.iter_mut().filter(|e| e.source == src) {
                    if let Some(c) = e.changes.iter_mut().find(|c| c.path == path && c.adopted) {
                        c.gate = Some(why.clone());
                    }
                }
                state.raised.insert(k, r);
            }
        })?;
    }
    if !made.is_empty() {
        State::with(state_at, |state| {
            for (k, r) in made {
                let (src, path) = k.split_once('/').unwrap_or((&k, ""));
                for e in state.inbox.iter_mut().rev().filter(|e| e.source == src) {
                    if let Some(c) = e.changes.iter_mut().find(|c| c.path == path && c.adopted) {
                        c.proposal = Some(r.proposal.clone());
                        break;
                    }
                }
                for e in pass.entries.iter_mut().filter(|e| e.source == src) {
                    if let Some(c) = e.changes.iter_mut().find(|c| c.path == path && c.adopted) {
                        c.proposal = Some(r.proposal.clone());
                    }
                }
                state.raised.insert(k, r);
            }
        })?;
    }
    Ok(pass)
}

/// The sources a lock listens to, by id, for a status line.
pub fn listened(lock: &SourcesLock) -> BTreeSet<String> {
    lock.sources
        .iter()
        .filter(|s| every(s).is_some())
        .map(|s| s.id.clone())
        .collect()
}
