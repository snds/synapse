//! One index over every source (Stage L item L3.2; plan 18 §5.1): the workspace's items and every
//! connected source's items in one table, each tagged with its source, its switch state and its
//! rank, stored next to the workspace index so it survives a restart.
//!
//! - **What it holds.** One row per item ([`IndexItem`]): the source and the item's key, its kind,
//!   name and content hash, and the switch rules' answer from [`crate::sources`]: on, muted or off
//!   ([`ItemState`]), which rule decided it (`by`), its source's rank for its kind, its place in a
//!   preference list, and its place in the whole order.
//! - **Muted is not live** (security review LS3). A muted source's items are listed, so a person
//!   can see and set them, with the state `muted`. Only `on` items are live; nothing else reaches
//!   an agent. [`ItemQuery::live`] asks for exactly those.
//! - **How it stays current.**
//!   - The workspace: [`Index::sync_items`] after each watcher batch, from the files the index
//!     already holds. Only the items a change touched are hashed again. A change to
//!     `sources.lock` re-reads the switches.
//!   - Every other source: [`Index::put_listing`] whenever a connector lists it (the listener on
//!     its schedule, `sy sources index`, or a watched local folder). A source that fails to list
//!     keeps its last listing, with the error ([`Index::listing_failed`]).
//!   - Switches and order: [`Index::set_lock`], or the workspace's own `sources.lock` changing.
//! - **One order.** The switch and order rules are [`crate::sources::SourceIndex`]; this module
//!   stores their answer. A group of items (an overlap cluster, a directions step's candidates) is
//!   ranked by [`Index::rank_items`], and the one an agent gets is [`Index::first_live_item`].
//! - **The workspace as a source.** The lock's `workspace` source (location `.`) holds the
//!   workspace's items. A lock with none still gets them, under the id `workspace`, first in order.
//!
//! The rules that turn the workspace's classified files into items ([`workspace_items`],
//! [`workspace_listed`], [`item_hash`]) are shared with `sy_source`'s workspace connector, so the
//! connector and the index never disagree on what the workspace holds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::str::FromStr;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sy_model::node::NodeType;
use sy_model::sources::{self, ItemKind, ItemRef, Source, SourceKind, SourcesLock};

use crate::delta::Delta;
use crate::index::{Index, Result};
use crate::sources::{By, Listed, SourceIndex};

/// Bumped when these tables change shape; they're dropped and filled again (a cache).
const ITEMS_SCHEMA: &str = "1";

/// The id the workspace gets when `sources.lock` has no workspace source.
pub const WORKSPACE: &str = "workspace";

/// One item as a connector listed it: what the switch rules need, and what the screens show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedItem {
    /// The item's key in its source: its path, or a marketplace plugin's name.
    pub path: String,
    pub kind: ItemKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// `sha256:` and 64 hex characters, as `sources.lock` pins it. None when no copy is local.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// The plugin it ships in, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    /// The source's own category for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Where its bytes are in the source, when not at `path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

impl ListedItem {
    pub fn new(path: impl Into<String>, kind: ItemKind, name: impl Into<String>) -> ListedItem {
        ListedItem {
            path: path.into(),
            kind,
            name: name.into(),
            description: None,
            hash: None,
            plugin: None,
            category: None,
            version: None,
            dir: None,
        }
    }

    /// What the switch and order rules read.
    pub fn listed(&self) -> Listed {
        Listed {
            path: self.path.clone(),
            kind: self.kind,
            name: self.name.clone(),
            plugin: self.plugin.clone(),
            category: self.category.clone(),
        }
    }
}

/// What one source holds, as its connector listed it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceListing {
    /// The source's id in `sources.lock`.
    pub source: String,
    /// The adapter that read it, such as `git`.
    pub format: String,
    pub commit: Option<String>,
    pub version: Option<String>,
    pub items: Vec<ListedItem>,
    /// What the connector left out, and why.
    pub notes: Vec<String>,
}

/// An item's switch state, as the screens show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum ItemState {
    /// On, in a source that isn't muted: it reaches an agent (it is live).
    On,
    /// On, but its source is muted: visible, never live (LS3).
    Muted,
    /// Switched off, by its own switch or one above it.
    Off,
}

impl ItemState {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemState::On => "on",
            ItemState::Muted => "muted",
            ItemState::Off => "off",
        }
    }
}

/// One item in the one index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct IndexItem {
    /// The source's id in `sources.lock`.
    pub source: String,
    #[ts(type = "string")]
    pub source_kind: SourceKind,
    /// The item's key in its source. For a workspace item it is its workspace-relative path.
    pub path: String,
    #[ts(type = "string")]
    pub kind: ItemKind,
    pub name: String,
    pub description: Option<String>,
    pub hash: Option<String>,
    pub plugin: Option<String>,
    pub category: Option<String>,
    pub version: Option<String>,
    /// Where its bytes are in the source, when not at `path`.
    pub dir: Option<String>,
    pub state: ItemState,
    /// Which switch decided it: the whole source, its plugin, its own switch, its category, or a
    /// marketplace plugin nobody turned on, or its lifecycle state (parked, archived, deleted).
    #[ts(
        type = "\"source\" | \"plugin\" | \"item\" | \"category\" | \"not-turned-on\" | \"integration\" | \"parked\" | \"archived\" | \"deleted\" | \"quarantined\" | \"removed\""
    )]
    pub by: By,
    /// True only when `state` is `on`.
    pub live: bool,
    /// Its source's place in the order for this kind; 1 is first.
    pub rank: u32,
    /// Its place in a preference list, 1 first, when one names it.
    pub preferred: Option<u32>,
    /// Its place in the whole index, 1 first.
    pub order: u32,
}

impl IndexItem {
    /// The item as `sources.lock` names it.
    pub fn item_ref(&self) -> ItemRef {
        ItemRef {
            source: self.source.clone(),
            path: self.path.clone(),
            kind: Some(self.kind),
            name: Some(self.name.clone()),
        }
    }
}

/// Which items to list. Every field narrows; the default lists everything, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemQuery {
    pub kind: Option<ItemKind>,
    pub source: Option<String>,
    pub state: Option<ItemState>,
    /// Only items that reach an agent (the same as `state: Some(On)`).
    pub live: bool,
    /// Words that must all appear in the name, key or description, ignoring case.
    pub text: Option<String>,
}

impl ItemQuery {
    pub fn kind(kind: ItemKind) -> ItemQuery {
        ItemQuery {
            kind: Some(kind),
            ..ItemQuery::default()
        }
    }

    pub fn live() -> ItemQuery {
        ItemQuery {
            live: true,
            ..ItemQuery::default()
        }
    }

    fn admits(&self, i: &IndexItem) -> bool {
        let words = |t: &str| {
            let hay = format!(
                "{} {} {}",
                i.name,
                i.path,
                i.description.as_deref().unwrap_or_default()
            )
            .to_lowercase();
            t.split_whitespace()
                .all(|w| hay.contains(&w.to_lowercase()))
        };
        self.kind.is_none_or(|k| i.kind == k)
            && self.source.as_deref().is_none_or(|s| i.source == s)
            && self.state.is_none_or(|s| i.state == s)
            && (!self.live || i.live)
            && self.text.as_deref().is_none_or(words)
    }
}

/// One source as the index holds it: its switches, its totals and its last listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct IndexSource {
    pub id: String,
    #[ts(type = "string")]
    pub kind: SourceKind,
    pub location: String,
    pub enabled: bool,
    pub muted: bool,
    pub rank: u32,
    pub items: usize,
    pub on: usize,
    pub live: usize,
    /// The adapter that last listed it; none when it has never been listed.
    pub format: Option<String>,
    pub commit: Option<String>,
    pub version: Option<String>,
    /// When it was last listed, in seconds since 1970.
    #[ts(type = "number | null")]
    pub listed_at: Option<i64>,
    /// Why the last attempt to list it failed. Its items are the last good listing's.
    pub error: Option<String>,
    /// What its connector left out.
    pub notes: Vec<String>,
}

/// How many items of one kind the index holds (SY-30's structure by kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct KindCount {
    #[ts(type = "string")]
    pub kind: ItemKind,
    pub items: usize,
    pub on: usize,
    pub muted: usize,
    pub off: usize,
}

/// What one update changed, item by item. Order alone isn't a change: one new item shifts every
/// item after it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ItemsChange {
    pub added: Vec<ItemRef>,
    pub removed: Vec<ItemRef>,
    /// Its bytes, name, switch state or rank changed.
    pub changed: Vec<ItemRef>,
}

impl ItemsChange {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

/// Creates the one index's tables, or empties them when their shape changed. They're kept when
/// the files cache is rebuilt: other sources' listings don't depend on the workspace's dialect,
/// and the workspace's items are worked out again from the rebuilt files.
pub(crate) fn setup(conn: &Connection) -> rusqlite::Result<()> {
    let version: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key='items_schema'", [], |r| {
            r.get(0)
        })
        .optional()?;
    if version.as_deref() != Some(ITEMS_SCHEMA) {
        conn.execute_batch(
            "DROP TABLE IF EXISTS items; DROP TABLE IF EXISTS item_listings; DROP TABLE IF EXISTS item_listed;
             DELETE FROM meta WHERE key IN ('items_lock', 'items_notes');
             CREATE TABLE item_listings(
               source TEXT PRIMARY KEY, format TEXT NOT NULL, commit_id TEXT, version TEXT,
               at INTEGER, error TEXT, notes TEXT NOT NULL);
             CREATE TABLE item_listed(
               source TEXT NOT NULL, path TEXT NOT NULL, item TEXT NOT NULL, PRIMARY KEY(source, path));
             CREATE TABLE items(
               ord INTEGER PRIMARY KEY, source TEXT NOT NULL, path TEXT NOT NULL, kind TEXT NOT NULL,
               state TEXT NOT NULL, row TEXT NOT NULL, UNIQUE(source, path));
             CREATE INDEX items_kind ON items(kind, ord);",
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO meta VALUES ('items_schema', ?1)",
            [ITEMS_SCHEMA],
        )?;
    }
    Ok(())
}

fn json_err(e: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(e))
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The lock as the index applies it: the person's lock, plus a workspace source when it has none.
/// Returns the workspace's id and a note when one was added.
fn effective(lock: &SourcesLock) -> (SourcesLock, String, Option<String>) {
    if let Some(s) = workspace_source(lock) {
        return (lock.clone(), s.id.clone(), None);
    }
    let mut out = lock.clone();
    let mut id = WORKSPACE.to_owned();
    let mut n = 2;
    while out.source(&id).is_some() {
        id = format!("{WORKSPACE}-{n}");
        n += 1;
    }
    out.sources.push(Source {
        id: id.clone(),
        kind: SourceKind::Workspace,
        location: ".".to_owned(),
        git_ref: None,
        enabled: true,
        muted: false,
        rank: 0,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    });
    let note = format!(
        "sources.lock has no workspace source; the workspace is read as {id}, first in order"
    );
    (out, id, Some(note))
}

/// The lock's source for this workspace: a workspace source at `.`, else the first one.
fn workspace_source(lock: &SourcesLock) -> Option<&Source> {
    let ws = || {
        lock.sources
            .iter()
            .filter(|s| s.kind == SourceKind::Workspace)
    };
    ws().find(|s| matches!(s.location.trim(), "." | "./" | ""))
        .or_else(|| ws().next())
}

/// True when `path` is the item `key`, or inside it.
fn holds(key: &str, path: &str) -> bool {
    key == "." || path == key || path.strip_prefix(key).is_some_and(|r| r.starts_with('/'))
}

impl Index {
    /// The `sources.lock` the index applies: the last one set, or read from the workspace.
    pub fn items_lock(&self) -> Result<SourcesLock> {
        let text: Option<String> = self
            .conn
            .query_row("SELECT value FROM meta WHERE key='items_lock'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(text
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default())
    }

    /// Applies these switches and this order to every item. Listings of sources the lock no
    /// longer has are dropped.
    pub fn set_lock(&mut self, lock: &SourcesLock) -> Result<ItemsChange> {
        self.store_lock(lock)?;
        self.rebuild_items()
    }

    /// Stores what a connector just listed for one source, in place of its last listing, and
    /// orders every item again.
    pub fn put_listing(&mut self, listing: &SourceListing) -> Result<ItemsChange> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM item_listed WHERE source=?1", [&listing.source])?;
        tx.execute(
            "INSERT OR REPLACE INTO item_listings VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
            params![
                listing.source,
                listing.format,
                listing.commit,
                listing.version,
                now(),
                serde_json::to_string(&listing.notes).map_err(json_err)?
            ],
        )?;
        {
            let mut st = tx.prepare("INSERT OR REPLACE INTO item_listed VALUES (?1, ?2, ?3)")?;
            for i in &listing.items {
                st.execute(params![
                    listing.source,
                    i.path,
                    serde_json::to_string(i).map_err(json_err)?
                ])?;
            }
        }
        tx.commit()?;
        self.rebuild_items()
    }

    /// Records that a source couldn't be listed. Its last listing's items stay, so one broken
    /// source never empties the index.
    pub fn listing_failed(&mut self, source: &str, error: &str) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE item_listings SET error=?2, at=?3 WHERE source=?1",
            params![source, error, now()],
        )?;
        if n == 0 {
            self.conn.execute(
                "INSERT INTO item_listings VALUES (?1, '', NULL, NULL, ?3, ?2, '[]')",
                params![source, error, now()],
            )?;
        }
        Ok(())
    }

    /// Brings the workspace's items up to date after a watcher batch (`Some(delta)`), or from
    /// scratch (`None`). The items come from the files the index holds, so nothing is walked;
    /// only the items a change touched are hashed again. When `sources.lock` changed, or when
    /// syncing from scratch, the switches are read again from the workspace's `sources.lock`. A
    /// lock that doesn't read keeps the last good one, with a note.
    pub fn sync_items(&mut self, delta: Option<&Delta>) -> Result<ItemsChange> {
        let mut lock_note = None;
        let lock_touched = delta.is_none_or(|d| d.paths().iter().any(|p| p == sources::FILE));
        if lock_touched {
            match std::fs::read_to_string(self.root.join(sources::FILE)) {
                Ok(t) => match sources::parse(&t) {
                    Ok(lock) => self.store_lock(&lock)?,
                    Err(e) => {
                        lock_note = Some(format!(
                            "{} doesn't read ({e}); the last good switches still apply",
                            sources::FILE
                        ));
                    }
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    self.store_lock(&SourcesLock::default())?
                }
                Err(e) => lock_note = Some(format!("can't read {}: {e}", sources::FILE)),
            }
        }
        let (_, ws_id, _) = effective(&self.items_lock()?);
        let synced: bool = self
            .conn
            .query_row(
                "SELECT count(*) FROM item_listings WHERE source=?1 AND format='workspace'",
                [&ws_id],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)?;
        let touched: Option<Vec<String>> = match delta {
            Some(d) if synced => Some(d.paths()),
            _ => None,
        };
        let mut listing = self.workspace_listing(&ws_id, touched.as_deref())?;
        listing.notes.extend(lock_note);
        self.put_listing(&listing)
    }

    fn store_lock(&mut self, lock: &SourcesLock) -> Result<()> {
        // The workspace's items move with it when its id changes (a lock gains a workspace
        // source, or renames it), so they needn't be read again.
        let (_, was, _) = effective(&self.items_lock()?);
        let (_, now, _) = effective(lock);
        if was != now {
            for table in ["item_listings", "item_listed"] {
                self.conn
                    .execute(&format!("DELETE FROM {table} WHERE source=?1"), [&now])?;
                self.conn.execute(
                    &format!("UPDATE {table} SET source=?2 WHERE source=?1"),
                    [&was, &now],
                )?;
            }
        }
        let text = serde_json::to_string(lock).map_err(json_err)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO meta VALUES ('items_lock', ?1)",
            [&text],
        )?;
        let (eff, _, _) = effective(lock);
        let keep: BTreeSet<String> = eff.sources.iter().map(|s| s.id.clone()).collect();
        let held: Vec<String> = {
            let mut st = self.conn.prepare("SELECT source FROM item_listings")?;
            st.query_map([], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        for s in held.iter().filter(|s| !keep.contains(*s)) {
            self.conn
                .execute("DELETE FROM item_listings WHERE source=?1", [s])?;
            self.conn
                .execute("DELETE FROM item_listed WHERE source=?1", [s])?;
        }
        Ok(())
    }

    /// The workspace's items from the files the index holds. Items no touched path is in keep
    /// their stored hash and words; `touched: None` reads every item again.
    fn workspace_listing(&self, id: &str, touched: Option<&[String]>) -> Result<SourceListing> {
        let rows: Vec<(String, Option<String>, Option<String>)> = {
            let mut st = self
                .conn
                .prepare("SELECT path, node_type, frontmatter FROM files ORDER BY path")?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<std::result::Result<_, _>>()?
        };
        let files: Vec<(&str, Option<NodeType>)> = rows
            .iter()
            .map(|(p, t, _)| (p.as_str(), t.as_deref().and_then(|t| t.parse().ok())))
            .collect();
        let fm: BTreeMap<&str, Option<&str>> = rows
            .iter()
            .map(|(p, _, f)| (p.as_str(), f.as_deref()))
            .collect();
        let old = self.listed_of(id)?;
        let mut notes = vec![format!("read as the {} dialect", self.dialect().id())];
        let mut items = Vec::new();
        for w in workspace_items(&files) {
            let fresh = touched.is_none_or(|t| t.iter().any(|p| holds(&w.path, p)));
            if !fresh && let Some(o) = old.get(&w.path).filter(|o| o.kind == w.kind) {
                items.push(o.clone());
                continue;
            }
            let v: Option<Value> = fm
                .get(w.file.as_str())
                .copied()
                .flatten()
                .and_then(|t| serde_json::from_str(t).ok());
            match workspace_listed(&self.root, &w, v.as_ref()) {
                Ok(i) => items.push(i),
                Err(e) => notes.push(format!("left out: {}: {e}", w.path)),
            }
        }
        Ok(SourceListing {
            source: id.to_owned(),
            format: "workspace".to_owned(),
            commit: None,
            version: None,
            items,
            notes,
        })
    }

    fn listed_of(&self, source: &str) -> Result<BTreeMap<String, ListedItem>> {
        let mut st = self
            .conn
            .prepare("SELECT item FROM item_listed WHERE source=?1")?;
        let rows = st.query_map([source], |r| r.get::<_, String>(0))?;
        let mut out = BTreeMap::new();
        for t in rows {
            if let Ok(i) = serde_json::from_str::<ListedItem>(&t?) {
                out.insert(i.path.clone(), i);
            }
        }
        Ok(out)
    }

    /// Orders every stored listing by the lock's rules and writes the items table.
    fn rebuild_items(&mut self) -> Result<ItemsChange> {
        let (lock, _, lock_note) = effective(&self.items_lock()?);
        let mut listed: BTreeMap<String, BTreeMap<String, ListedItem>> = BTreeMap::new();
        {
            let mut st = self
                .conn
                .prepare("SELECT source, item FROM item_listed ORDER BY source, path")?;
            let rows =
                st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            for row in rows {
                let (s, t) = row?;
                if let Ok(i) = serde_json::from_str::<ListedItem>(&t) {
                    listed.entry(s).or_default().insert(i.path.clone(), i);
                }
            }
        }
        let ix = SourceIndex::build(
            &lock,
            listed
                .iter()
                .map(|(s, m)| (s.clone(), m.values().map(ListedItem::listed).collect())),
        );
        let new: Vec<IndexItem> = ix
            .entries()
            .iter()
            .map(|e| {
                let l = &listed[&e.source][&e.path];
                IndexItem {
                    source: e.source.clone(),
                    source_kind: e.source_kind,
                    path: e.path.clone(),
                    kind: e.kind,
                    name: e.name.clone(),
                    description: l.description.clone(),
                    hash: l.hash.clone(),
                    plugin: e.plugin.clone(),
                    category: e.category.clone(),
                    version: l.version.clone(),
                    dir: l.dir.clone(),
                    state: match (e.on, e.muted) {
                        (false, _) => ItemState::Off,
                        (true, true) => ItemState::Muted,
                        (true, false) => ItemState::On,
                    },
                    by: e.by,
                    live: e.live,
                    rank: e.rank,
                    preferred: e.preferred,
                    order: e.order,
                }
            })
            .collect();
        let old: BTreeMap<(String, String), IndexItem> = self
            .items(&ItemQuery::default())?
            .into_iter()
            .map(|i| ((i.source.clone(), i.path.clone()), i))
            .collect();
        let mut change = ItemsChange::default();
        let mut seen = BTreeSet::new();
        for i in &new {
            let k = (i.source.clone(), i.path.clone());
            match old.get(&k) {
                None => change.added.push(i.item_ref()),
                Some(o)
                    if (IndexItem {
                        order: i.order,
                        ..o.clone()
                    }) != *i =>
                {
                    change.changed.push(i.item_ref())
                }
                Some(_) => {}
            }
            seen.insert(k);
        }
        change.removed = old
            .iter()
            .filter(|(k, _)| !seen.contains(*k))
            .map(|(_, i)| i.item_ref())
            .collect();
        let notes: Vec<String> = lock_note.into_iter().chain(ix.notes).collect();
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM items", [])?;
        {
            let mut st = tx.prepare("INSERT INTO items VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
            for i in &new {
                st.execute(params![
                    i.order,
                    i.source,
                    i.path,
                    i.kind.as_str(),
                    i.state.as_str(),
                    serde_json::to_string(i).map_err(json_err)?
                ])?;
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO meta VALUES ('items_notes', ?1)",
            [serde_json::to_string(&notes).map_err(json_err)?],
        )?;
        tx.commit()?;
        Ok(change)
    }

    /// Items in the index's order, narrowed by the query.
    pub fn items(&self, q: &ItemQuery) -> Result<Vec<IndexItem>> {
        let mut st = self.conn.prepare(
            "SELECT row FROM items WHERE (?1 IS NULL OR kind=?1) AND (?2 IS NULL OR source=?2) ORDER BY ord",
        )?;
        let rows = st.query_map(
            params![q.kind.map(ItemKind::as_str), q.source.as_deref()],
            |r| r.get::<_, String>(0),
        )?;
        let mut out = Vec::new();
        for t in rows {
            let i: IndexItem = serde_json::from_str(&t?).map_err(json_err)?;
            if q.admits(&i) {
                out.push(i);
            }
        }
        Ok(out)
    }

    /// One item by its source and key.
    pub fn item(&self, source: &str, path: &str) -> Result<Option<IndexItem>> {
        let t: Option<String> = self
            .conn
            .query_row(
                "SELECT row FROM items WHERE source=?1 AND path=?2",
                [source, path],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match t {
            Some(t) => Some(serde_json::from_str(&t).map_err(json_err)?),
            None => None,
        })
    }

    /// The workspace item that holds a workspace file: the file itself, or the skill folder it is
    /// in. None when the file is no item's (a baton, a note, a project file).
    pub fn item_for_file(&self, rel: &str) -> Result<Option<IndexItem>> {
        let (_, ws, _) = effective(&self.items_lock()?);
        let mut key = rel;
        loop {
            if let Some(i) = self.item(&ws, key)? {
                return Ok(Some(i));
            }
            match key.rsplit_once('/') {
                Some((up, _)) => key = up,
                None => return self.item(&ws, "."),
            }
        }
    }

    /// A group of items, such as an overlap cluster, in order: the first is the one to use.
    /// Items the index doesn't hold are left out.
    pub fn rank_items(&self, refs: &[ItemRef]) -> Result<Vec<IndexItem>> {
        let mut out = Vec::new();
        for r in refs {
            if let Some(i) = self.item(&r.source, &r.path)?
                && !out.iter().any(|o: &IndexItem| o.order == i.order)
            {
                out.push(i);
            }
        }
        out.sort_by_key(|i| i.order);
        Ok(out)
    }

    /// The first live item of a group: the one an agent gets. None when none is live.
    pub fn first_live_item(&self, refs: &[ItemRef]) -> Result<Option<IndexItem>> {
        Ok(self.rank_items(refs)?.into_iter().find(|i| i.live))
    }

    /// Every source the index applies, in the order of sources, with its totals and last listing
    /// (SY-30's filter by source; SY-20's rows).
    pub fn item_sources(&self) -> Result<Vec<IndexSource>> {
        let (lock, _, _) = effective(&self.items_lock()?);
        let mut counts: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
        {
            let mut st = self
                .conn
                .prepare("SELECT source, state, count(*) FROM items GROUP BY source, state")?;
            let rows = st.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)? as usize,
                ))
            })?;
            for row in rows {
                let (s, state, n) = row?;
                let c = counts.entry(s).or_default();
                c.0 += n;
                if state != "off" {
                    c.1 += n;
                }
                if state == "on" {
                    c.2 += n;
                }
            }
        }
        let mut sources = lock.sources.clone();
        sources.sort_by(|a, b| (a.rank, &a.id).cmp(&(b.rank, &b.id)));
        let mut out = Vec::new();
        for s in sources {
            type Row = (
                String,
                Option<String>,
                Option<String>,
                Option<i64>,
                Option<String>,
                String,
            );
            let l: Option<Row> = self
                .conn
                .query_row(
                    "SELECT format, commit_id, version, at, error, notes FROM item_listings WHERE source=?1",
                    [&s.id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
                )
                .optional()?;
            let (items, on, live) = counts.get(&s.id).copied().unwrap_or_default();
            let (format, commit, version, at, error, notes) = match l {
                Some((f, c, v, at, e, n)) => (
                    (!f.is_empty()).then_some(f),
                    c,
                    v,
                    at,
                    e,
                    serde_json::from_str(&n).unwrap_or_default(),
                ),
                None => (None, None, None, None, None, Vec::new()),
            };
            out.push(IndexSource {
                id: s.id,
                kind: s.kind,
                location: s.location,
                enabled: s.enabled,
                muted: s.muted,
                rank: s.rank,
                items,
                on,
                live,
                format,
                commit,
                version,
                listed_at: at,
                error,
                notes,
            });
        }
        Ok(out)
    }

    /// How many items of each kind there are, in the schema's order of kinds; of one source, or of
    /// every source. Kinds with no items are left out.
    pub fn item_kinds(&self, source: Option<&str>) -> Result<Vec<KindCount>> {
        let mut st = self.conn.prepare(
            "SELECT kind, state, count(*) FROM items WHERE (?1 IS NULL OR source=?1) GROUP BY kind, state",
        )?;
        let rows = st.query_map([source], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)? as usize,
            ))
        })?;
        let mut by: BTreeMap<ItemKind, KindCount> = BTreeMap::new();
        for row in rows {
            let (k, state, n) = row?;
            let Some(kind) = ItemKind::parse(&k) else {
                continue;
            };
            let c = by.entry(kind).or_insert(KindCount {
                kind,
                items: 0,
                on: 0,
                muted: 0,
                off: 0,
            });
            c.items += n;
            match state.as_str() {
                "on" => c.on += n,
                "muted" => c.muted += n,
                _ => c.off += n,
            }
        }
        Ok(by.into_values().collect())
    }

    /// What didn't line up when the items were last ordered: a switch or a preference that names
    /// no listed item, or a lock with no workspace source.
    pub fn item_notes(&self) -> Result<Vec<String>> {
        let t: Option<String> = self
            .conn
            .query_row("SELECT value FROM meta WHERE key='items_notes'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(t.and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default())
    }
}

/// A workspace item, before its words and hash are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceItem {
    /// Its key: a skill's folder, or the file.
    pub path: String,
    pub kind: ItemKind,
    /// The file whose frontmatter names it: a skill's `SKILL.md`, or the file itself.
    pub file: String,
}

/// The item kind a workspace file of this type is, when it is a source item at all. Projects,
/// batons, sessions, navigation and data aren't.
pub fn item_kind(t: NodeType) -> Option<ItemKind> {
    Some(match t {
        NodeType::Skill => ItemKind::Skill,
        NodeType::Framework => ItemKind::Framework,
        NodeType::Knowledge | NodeType::Memory => ItemKind::Knowledge,
        NodeType::Reference => ItemKind::Reference,
        NodeType::Tool => ItemKind::Tool,
        NodeType::Plugin => ItemKind::Plugin,
        _ => return None,
    })
}

fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(".", |(p, _)| p)
}

fn is_skill_file(rel: &str) -> bool {
    rel == "SKILL.md" || rel.ends_with("/SKILL.md")
}

/// The folder at the workspace's root that holds its own harnesses, one `<id>.json` each (the
/// gate reads them from there, model-v1 `harness`).
pub const HARNESS_DIR: &str = "harnesses";

/// A workspace's own harness file: `harnesses/<id>.json`, directly in the root's harness folder.
/// Its type doesn't matter: the gate reads it by where it sits (L4.1).
pub fn is_harness_file(rel: &str) -> bool {
    rel.strip_prefix(HARNESS_DIR)
        .and_then(|r| r.strip_prefix('/'))
        .is_some_and(|n| n.ends_with(".json") && !n.contains('/') && n.len() > ".json".len())
}

/// The workspace's items from every file in it, each with the type its dialect gives it (none
/// for a file that isn't typed). A folder holding `SKILL.md` is one skill, and the files inside
/// it belong to it; any other typed file of an item kind is an item of its own. A harness file
/// (`harnesses/<id>.json`) is a harness item whatever its type. In path order.
pub fn workspace_items(files: &[(&str, Option<NodeType>)]) -> Vec<WorkspaceItem> {
    let skill_dirs: BTreeSet<&str> = files
        .iter()
        .filter(|(f, _)| is_skill_file(f))
        .map(|(f, _)| parent(f))
        .collect();
    let inside_skill = |f: &str| {
        let mut p = parent(f);
        loop {
            if skill_dirs.contains(p) {
                return true;
            }
            if p == "." {
                return false;
            }
            p = parent(p);
        }
    };
    let mut out: Vec<WorkspaceItem> = files
        .iter()
        .filter_map(|(f, t)| {
            if is_harness_file(f) {
                return Some(WorkspaceItem {
                    path: (*f).to_owned(),
                    kind: ItemKind::Harness,
                    file: (*f).to_owned(),
                });
            }
            let kind = item_kind((*t)?)?;
            if is_skill_file(f) {
                Some(WorkspaceItem {
                    path: parent(f).to_owned(),
                    kind: ItemKind::Skill,
                    file: (*f).to_owned(),
                })
            } else if inside_skill(f) {
                None
            } else {
                Some(WorkspaceItem {
                    path: (*f).to_owned(),
                    kind,
                    file: (*f).to_owned(),
                })
            }
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// One workspace item as a listing holds it: its name and words from its file's frontmatter
/// (Markdown only), else its file or folder name, and its content hash. A harness is named by its
/// file (its id), with its title as its words and its version.
pub fn workspace_listed(
    root: &Path,
    w: &WorkspaceItem,
    frontmatter: Option<&Value>,
) -> std::result::Result<ListedItem, String> {
    let hash = item_hash(root, &w.path).map_err(|e| e.to_string())?;
    let field = |k: &str| {
        frontmatter
            .filter(|_| w.file.ends_with(".md"))
            .and_then(|v| v.get(k))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let stem = Path::new(if w.kind == ItemKind::Skill && is_skill_file(&w.file) {
        &w.path
    } else {
        &w.file
    })
    .file_stem()
    .map(|s| s.to_string_lossy().into_owned())
    .unwrap_or_else(|| w.path.clone());
    let mut item = ListedItem::new(w.path.clone(), w.kind, field("name").unwrap_or(stem));
    item.description = field("description");
    item.version = field("version");
    if w.kind == ItemKind::Harness {
        let (title, version) = harness_words(&root.join(&w.file));
        item.description = title;
        item.version = version;
    }
    item.hash = Some(hash);
    Ok(item)
}

/// A harness file's title and version, when it reads as JSON. A file that doesn't is still an
/// item; the catalog says why it can't be used.
pub fn harness_words(path: &Path) -> (Option<String>, Option<String>) {
    let v: Option<Value> = sy_model::text::read_to_string_capped(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let title = v
        .as_ref()
        .and_then(|v| v.get("title"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let version = v
        .as_ref()
        .and_then(|v| v.get("version"))
        .and_then(Value::as_u64)
        .map(|n| n.to_string());
    (title, version)
}

/// An item's content hash inside a tree, as `sources.lock` pins it
/// ([`sy_model::sources::content_hash`]). `.` is the whole tree, without its top `.git`.
pub fn item_hash(root: &Path, rel: &str) -> std::io::Result<String> {
    if rel != "." {
        return sources::content_hash(&root.join(rel));
    }
    let mut files = Vec::new();
    walk(root, "", true, &mut files)?;
    files.sort();
    let mut h = Sha256::new();
    for rel in files {
        let bytes = sy_model::text::read_capped(root.join(&rel))?;
        h.update(rel.as_bytes());
        h.update([0u8]);
        h.update((bytes.len() as u64).to_be_bytes());
        h.update(&bytes);
    }
    Ok(format!(
        "sha256:{}",
        h.finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    ))
}

fn walk(dir: &Path, prefix: &str, top: bool, out: &mut Vec<String>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        if top && name == ".git" {
            continue;
        }
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let t = e.file_type()?;
        if t.is_symlink() {
            return Err(std::io::Error::other(format!(
                "{} is a symlink; an item can't contain one",
                e.path().display()
            )));
        } else if t.is_dir() {
            walk(&e.path(), &rel, false, out)?;
        } else {
            out.push(rel);
        }
    }
    Ok(())
}

impl FromStr for ItemState {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, String> {
        match s {
            "on" => Ok(ItemState::On),
            "muted" => Ok(ItemState::Muted),
            "off" => Ok(ItemState::Off),
            _ => Err(format!("{s} isn't on, muted or off")),
        }
    }
}
