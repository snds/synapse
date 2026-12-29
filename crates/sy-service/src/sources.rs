//! The Sources place, the service's half (Stage L item L2.9; screens SY-20 to SY-25).
//!
//! The engine pieces are earlier items': connectors (L2.1), switches and the order of preference
//! (L2.2), the listener and its inbox (L2.3), the drift audit (L2.5), overlap (L2.7) and the one
//! index (L3.2). This module gives the screens one method per thing they show or do.
//!
//! **Reads** write nothing:
//!
//! - `sources_list`: every source with its totals, licences, updates waiting and drift (SY-20).
//! - `sources_source {source}`: one source's items with their switches, pins, drift and the
//!   updates waiting for it (SY-22).
//! - `sources_detect {location, ref?, kind?}`: what a pasted location is and what it holds, read
//!   before anything is connected (SY-21). This reads the network for a remote repository.
//! - `sources_items {kind}`: every source's items of one kind, in order (SY-23).
//! - `sources_inbox`: the listener's inbox, newest first (SY-25).
//! - `sources_file {source, item}`: an item's text where its source's last listing left it, for
//!   the inbox's file preview. No network, no copy.
//! - `sources_overlaps`: the overlaps the last run found, with each person's decision carried.
//!
//! **Changes to `sources.lock`** are each saved as one proposal for review, never written:
//! `sources_connect`, `sources_switch`, `sources_order`, `sources_prefer`, `sources_mute`,
//! `sources_listen`, `sources_keep_first`, `sources_drift_keep` and `sources_drift_put_back`, and
//! an adopted item's lifecycle steps (`sy_write::lifecycle`): `sources_park` (what Remove does),
//! `sources_unpark`, `sources_archive`, `sources_restore`, `sources_delete` (files go, the entry
//! stays as a tombstone) and `sources_forget` (the tombstone goes; needs the typed `name`);
//! `sources_disconnect` (nothing is deleted: copies are detached, links snapshotted or archived;
//! `sources_disconnect_ask` gives the card's facts) and `sources_refetch` (a tombstone back at its
//! pin).
//!
//! **Kept in the app's data folder**, never the workspace: `sources_inbox_read` marks inbox entries
//! read; `sources_overlaps_run` finds overlaps again and stores them (L2.7's `carry` keeps a
//! person's decisions); `sources_refresh` lists sources into the one index.
//!
//! A new source starts muted (LS3). A muted source's items are listed with their switches, and
//! none of them is live.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sy_index::sources::{Listed, SourceIndex};
use sy_index::{Index, IndexItem, IndexSource, ItemQuery, KindCount};
use sy_model::sources::{ItemKind, ItemRef, Mode, Source, SourceKind, SourcesLock};
use sy_source::drift::{self, Drift};
use sy_source::listen::{self, Entry};
use sy_source::switches::{self, Edit, Set, Target};
use sy_write::Proposal;
use sy_write::store::{Meta, Store};

/// How often a source is checked when the lock names no schedule.
const DEFAULT_EVERY: &str = "P1D";

/// The kinds overlap compares: things an agent loads by name.
const OVERLAP_KINDS: [ItemKind; 4] = [
    ItemKind::Skill,
    ItemKind::Rule,
    ItemKind::Agent,
    ItemKind::Command,
];

/// Where this module keeps what isn't the workspace's: the connectors' cache, the listener's state
/// and the overlap runs. In the app's data folder by default; tests pass their own.
#[derive(Debug, Clone)]
pub struct Paths {
    pub cache: PathBuf,
    pub state: PathBuf,
    pub overlaps: PathBuf,
    /// What the workspace's other tools read too ([`sy_sources::Engine::device`]).
    pub device: PathBuf,
}

impl Paths {
    /// The app's own folders for the workspace at `root`.
    pub fn of(root: &Path) -> Result<Paths, String> {
        let state = listen::state_path(root).ok_or("no data folder")?;
        let name = state.file_name().ok_or("no data folder")?.to_owned();
        let data = state
            .parent()
            .and_then(Path::parent)
            .ok_or("no data folder")?;
        Ok(Paths {
            cache: sy_source::Context::default_cache().ok_or("no cache folder")?,
            overlaps: data.join("overlap").join(name),
            state,
            device: sy_source::copies::device_dir().ok_or("no home folder")?,
        })
    }

    /// The standalone engine over the same folders.
    fn engine(&self, root: &Path, proposals: &Path) -> sy_sources::Engine {
        let store = Store::at(proposals);
        let mut e = sy_sources::Engine::with(root, self.cache.clone(), store, self.state.clone());
        e.device.clone_from(&self.device);
        e
    }
}

/// Brings this device's usable-parts file up to date after the lock changed.
pub fn note_usable(root: &Path) -> Result<(), String> {
    let paths = Paths::of(root)?;
    paths
        .engine(root, &paths.state.with_extension("proposals"))
        .note_usable()
}

/// The integrations' daily check, and any copy this device is missing.
pub fn daily(root: &Path, store: &Store) -> Result<(), String> {
    Paths::of(root)?.engine(root, store.dir()).daily()
}

/// One source as SY-20 lists it: the one index's totals, and what the lock, the listener and the
/// drift audit say about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "SourceRow")]
pub struct Row {
    pub source: IndexSource,
    /// The git ref it is read at, when the lock names one.
    pub git_ref: Option<String>,
    /// How often the listener checks it: an ISO 8601 duration, or `off`.
    pub every: String,
    /// When the listener last checked it, RFC 3339.
    pub last_checked: Option<String>,
    /// Why the listener's last check failed.
    pub check_error: Option<String>,
    /// The licences of the items adopted from it, each once.
    pub licences: Vec<String>,
    /// How many of its items are adopted (pinned in the lock).
    pub adopted: usize,
    /// Unread inbox entries from it: changes waiting for a look.
    pub updates: usize,
    /// Drift findings that need a decision: a hand edit, a missing copy, an upstream change, a
    /// licence lost. A kept edit and a disconnected source's entries don't count.
    pub drift: usize,
    /// The day it was connected, `YYYY-MM-DD`.
    pub connected: Option<String>,
    /// Its place for each kind with an order of its own (SY-23); a kind not here follows `rank`.
    pub ranks: BTreeMap<String, u32>,
    /// How many of its items of each kind are on, muted and off.
    pub kinds: Vec<KindCount>,
}

/// SY-20's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "SourcesList")]
pub struct List {
    /// In the order of sources: rank, then id.
    pub sources: Vec<Row>,
    /// Unread inbox entries over every source.
    pub unread: usize,
    /// Overlaps still open from the last run.
    pub overlaps_open: usize,
    /// The first open overlap, for the needs-you block: its id, its name and its members' sources.
    pub first_overlap: Option<OverlapNote>,
}

/// One open overlap, as the Sources list's needs-you block says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OverlapNote {
    pub id: String,
    pub name: String,
    pub sources: Vec<String>,
}

/// One adopted item's pin, as SY-22's "locked at" and lock column shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "SourcePin")]
pub struct Pin {
    /// The item's key in its source.
    pub item: String,
    pub hash: String,
    pub licence: String,
    pub commit: Option<String>,
    pub version: Option<String>,
    /// `YYYY-MM-DD`.
    pub adopted: String,
    /// `copy` or `link`.
    pub mode: String,
    /// Where the copy is in the workspace; none for a linked item.
    pub path: Option<String>,
}

/// One source's own switches, as the lock holds them: a category's or item's own setting. A key
/// that isn't here follows what holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "SourceSwitches")]
pub struct Switches {
    pub categories: BTreeMap<String, bool>,
    pub items: BTreeMap<String, bool>,
}

/// SY-22's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "SourceDetail")]
pub struct Detail {
    pub row: Row,
    /// In the index's order. A muted source's items show `muted`, never live.
    pub items: Vec<IndexItem>,
    pub switches: Switches,
    pub pins: Vec<Pin>,
    pub drift: Vec<Drift>,
    /// Unread inbox entries from this source, newest first.
    pub inbox: Vec<Entry>,
}

/// What `sources_detect` answers for a pasted location (SY-21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "SourceDetected")]
pub struct Detected {
    #[ts(type = "string")]
    pub kind: SourceKind,
    /// The id it would be connected as; none when it is connected already.
    pub id: Option<String>,
    /// What it holds now; none when it couldn't be listed.
    pub listing: Option<sy_source::Listing>,
    /// Why it couldn't be listed, or that it is connected already.
    pub error: Option<String>,
}

/// The overlap runs, as kept in the data folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Stored {
    /// When the last run was, RFC 3339.
    at: Option<String>,
    /// The last run's report (`sy_overlap::Report`), with each cluster's decision carried.
    report: Value,
}

fn read_stored(path: &Path) -> Result<Stored, String> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Stored::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn write_stored(path: &Path, s: &Stored) -> Result<(), String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The overlap records in a stored report, in its order.
fn records(report: &Value) -> Vec<sy_overlap::Overlap> {
    report["clusters"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| serde_json::from_value(c["overlap"].clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn str_param<'a>(params: &'a Value, k: &str) -> Result<&'a str, String> {
    params
        .get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing parameter {k}"))
}

fn opt_param<'a>(params: &'a Value, k: &str) -> Option<&'a str> {
    params
        .get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
}

fn lock_of(root: &Path) -> Result<SourcesLock, String> {
    sy_write::sources::read(root)?
        .ok_or_else(|| "There's no sources.lock yet. Connect a source first.".to_owned())
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// Saves one sources proposal with its review context and an evaluator record (L1.5, X3), the
/// way `sy sources` does: a write of the sources layer, judged by its owner.
fn save(root: &Path, store: Option<&Store>, p: &Proposal, note: &str) -> Result<Value, String> {
    let store = store.ok_or("this service keeps no proposals")?;
    let layout = sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect)?;
    let at = now();
    let mut record = listen::adopt_record(p, crate::reviewed::SURFACE, &crate::reviewed::device());
    record.class = "preference".to_owned();
    record.guess = format!(
        "{}: the items agents load follow the sources' switches and order as set here.",
        p.title
    );
    record.note = Some(note.to_owned());
    let meta = Meta {
        fence: None,
        review: Some(crate::reviewed::review(root, &layout, None, p, &at)),
        record: Some(record),
        notice: None,
    };
    let saved = store.save_with(p, &at, &meta)?;
    Ok(crate::api::saved_json(&saved, true))
}

/// An edit to the lock, saved as a proposal. `null` when it changes nothing.
fn propose_edit(root: &Path, store: Option<&Store>, e: &Edit, note: &str) -> Result<Value, String> {
    match sy_write::sources::propose(root, &e.lock, &e.title, &e.why)? {
        Some(p) => Ok(json!({ "proposal": save(root, store, &p, note)? })),
        None => Ok(json!({ "proposal": null })),
    }
}

/// Whether a drift finding needs the person: everything but a kept edit and a gone source.
fn needs_decision(d: &Drift) -> bool {
    !matches!(d.kind, drift::Kind::Kept | drift::Kind::Disconnected)
}

fn row(
    s: IndexSource,
    kinds: Vec<KindCount>,
    lock: &SourcesLock,
    state: &listen::State,
    found: &[Drift],
) -> Row {
    let record = lock.source(&s.id);
    let every = record
        .and_then(|r| r.listener.as_ref())
        .map_or(DEFAULT_EVERY, |l| l.every.as_str());
    let every = if s.kind == SourceKind::Workspace {
        "off"
    } else {
        every
    };
    let listened = state.sources.get(&s.id);
    let entries: Vec<_> = lock
        .entries
        .iter()
        .filter(|e| e.item.source == s.id)
        .collect();
    let mut licences: Vec<String> = entries.iter().map(|e| e.licence.clone()).collect();
    licences.sort();
    licences.dedup();
    Row {
        git_ref: record.and_then(|r| r.git_ref.clone()),
        every: every.to_owned(),
        last_checked: listened
            .map(|l| l.last_checked.clone())
            .filter(|t| !t.is_empty()),
        check_error: listened.and_then(|l| l.error.clone()),
        licences,
        adopted: entries.len(),
        updates: state
            .inbox
            .iter()
            .filter(|e| e.source == s.id && !e.read)
            .count(),
        drift: found
            .iter()
            .filter(|d| d.source == s.id && needs_decision(d))
            .count(),
        connected: record.and_then(|r| r.connected.clone()),
        ranks: record
            .and_then(|r| r.rank_by_kind.clone())
            .unwrap_or_default(),
        kinds,
        source: s,
    }
}

/// What every read starts from: the lock (empty when it has none), each source as
/// the index holds it, the listener's state and the drift audit.
struct Now {
    lock: SourcesLock,
    sources: Vec<(IndexSource, Vec<KindCount>)>,
    state: listen::State,
    drift: Vec<Drift>,
}

fn now_of(ix: &Mutex<Index>, paths: &Paths) -> Result<Now, String> {
    let (root, sources) = {
        let ix = ix.lock().map_err(|e| e.to_string())?;
        let mut sources = Vec::new();
        for s in ix.item_sources().map_err(|e| e.to_string())? {
            let kinds = ix.item_kinds(Some(&s.id)).map_err(|e| e.to_string())?;
            sources.push((s, kinds));
        }
        (ix.root().to_path_buf(), sources)
    };
    let lock = sy_write::sources::read(&root)?.unwrap_or_default();
    let state = listen::State::load(&paths.state)?;
    let drift = drift::audit(&root, &lock, Some(&state));
    Ok(Now {
        lock,
        sources,
        state,
        drift,
    })
}

/// `sources_list` (SY-20).
pub fn list(ix: &Mutex<Index>, paths: &Paths) -> Result<List, String> {
    let n = now_of(ix, paths)?;
    let open: Vec<sy_overlap::Overlap> = records(&read_stored(&paths.overlaps)?.report)
        .into_iter()
        .filter(|o| o.state == sy_overlap::State::Open)
        .collect();
    let first_overlap = open.first().map(|o| OverlapNote {
        id: o.id.clone(),
        name: o.members[0]
            .item
            .name
            .clone()
            .unwrap_or_else(|| o.members[0].item.path.clone()),
        sources: o.members.iter().map(|m| m.item.source.clone()).collect(),
    });
    Ok(List {
        unread: n.state.unread(),
        overlaps_open: open.len(),
        first_overlap,
        sources: n
            .sources
            .into_iter()
            .map(|(s, k)| row(s, k, &n.lock, &n.state, &n.drift))
            .collect(),
    })
}

/// `sources_source {source}` (SY-22).
pub fn detail(ix: &Mutex<Index>, paths: &Paths, id: &str) -> Result<Detail, String> {
    let n = now_of(ix, paths)?;
    let (s, kinds) = n
        .sources
        .iter()
        .find(|(s, _)| s.id == id)
        .cloned()
        .ok_or_else(|| format!("no source {id}"))?;
    let items = {
        let ix = ix.lock().map_err(|e| e.to_string())?;
        ix.items(&ItemQuery {
            source: Some(id.to_owned()),
            ..ItemQuery::default()
        })
        .map_err(|e| e.to_string())?
    };
    let record = n.lock.source(id);
    let switches = Switches {
        categories: record
            .and_then(|r| r.categories.clone())
            .unwrap_or_default(),
        items: record.and_then(|r| r.items.clone()).unwrap_or_default(),
    };
    let pins = n
        .lock
        .entries
        .iter()
        .filter(|e| e.item.source == id)
        .map(|e| Pin {
            item: e.item.path.clone(),
            hash: e.hash.clone(),
            licence: e.licence.clone(),
            commit: e.commit.clone(),
            version: e.version.clone(),
            adopted: e.adopted.clone(),
            mode: match e.mode {
                Mode::Copy => "copy",
                Mode::Link => "link",
            }
            .to_owned(),
            path: e.path.clone(),
        })
        .collect();
    let drift: Vec<Drift> = n.drift.iter().filter(|d| d.source == id).cloned().collect();
    let inbox = n
        .state
        .inbox
        .iter()
        .rev()
        .filter(|e| e.source == id && !e.read)
        .cloned()
        .collect();
    Ok(Detail {
        row: row(s, kinds, &n.lock, &n.state, &n.drift),
        items,
        switches,
        pins,
        drift,
        inbox,
    })
}

/// `sources_detect {location, ref?, kind?}` (SY-21): the kind, then a first listing, read into
/// the cache. Nothing is connected and the workspace isn't written.
pub fn detect(root: &Path, cx: &sy_source::Context, params: &Value) -> Result<Detected, String> {
    let location = str_param(params, "location")?.trim();
    let git_ref = opt_param(params, "ref");
    let kind = match opt_param(params, "kind") {
        Some(k) => serde_json::from_value(Value::String(k.to_owned()))
            .map_err(|_| format!("{k} isn't a kind of source"))?,
        None => sy_source::detect(location, cx).map_err(|e| e.to_string())?,
    };
    let lock = sy_write::sources::read(root)?.unwrap_or_default();
    let s = match sy_source::new_source(&lock, kind, location, git_ref, &today()) {
        Ok(s) => s,
        Err(e) => {
            return Ok(Detected {
                kind,
                id: None,
                listing: None,
                error: Some(e),
            });
        }
    };
    let (listing, error) = match sy_source::list(&s, cx) {
        Ok(l) => (Some(l), None),
        Err(e) => (None, Some(e.to_string())),
    };
    Ok(Detected {
        kind,
        id: Some(s.id),
        listing,
        error,
    })
}

/// `sources_connect {location, kind?, ref?}`: a proposal that adds the source, muted.
pub fn connect(
    root: &Path,
    cx: &sy_source::Context,
    store: Option<&Store>,
    params: &Value,
) -> Result<Value, String> {
    let location = str_param(params, "location")?.trim();
    let kind = match opt_param(params, "kind") {
        Some(k) => serde_json::from_value(Value::String(k.to_owned()))
            .map_err(|_| format!("{k} isn't a kind of source"))?,
        None => sy_source::detect(location, cx).map_err(|e| e.to_string())?,
    };
    let lock = sy_write::sources::read(root)?.unwrap_or_default();
    let (new, source) =
        sy_source::connect(&lock, kind, location, opt_param(params, "ref"), &today())?;
    let e = Edit {
        lock: new,
        title: format!("Connect {}, muted", source.id),
        why: "A new source starts muted: nothing from it reaches an agent until you adopt it."
            .to_owned(),
    };
    let mut v = propose_edit(root, store, &e, "Connect a source (L2.1, SY-21).")?;
    v["source"] = json!(source.id);
    Ok(v)
}

/// `sources_switch {source, set, category?, item?}`: one switch, as a proposal.
pub fn switch(root: &Path, store: Option<&Store>, params: &Value) -> Result<Value, String> {
    let lock = lock_of(root)?;
    let source = str_param(params, "source")?;
    let set = Set::parse(str_param(params, "set")?).ok_or("set is on, off or follow")?;
    let target = match (opt_param(params, "category"), opt_param(params, "item")) {
        (Some(_), Some(_)) => return Err("name a category or an item, not both".to_owned()),
        (Some(c), None) => Target::Category(c),
        (None, Some(i)) => Target::Item(i),
        (None, None) => Target::Source,
    };
    let e = switches::switch(&lock, source, target, set)?;
    propose_edit(root, store, &e, "A sources switch (L2.2, SY-22).")
}

/// `sources_park | sources_unpark | sources_archive | sources_restore | sources_delete |
/// sources_forget {source, item, name?}`: one lifecycle step for an adopted item, as a proposal.
/// Remove in the app is park; forget needs `name`, the item's name as the person typed it.
pub fn lifecycle(
    root: &Path,
    store: Option<&Store>,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    use sy_write::lifecycle as life;
    let lock = lock_of(root)?;
    let item = life::Item {
        source: str_param(params, "source")?,
        path: str_param(params, "item")?,
    };
    let day = today();
    let p = match method {
        "sources_park" => life::park(root, &lock, item, &day)?,
        "sources_unpark" => life::unpark(root, &lock, item)?,
        "sources_archive" => {
            let layout = sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect)?;
            let archive = sy_harness::steward::archive_dir(&layout, root);
            life::archive(root, &lock, item, &archive, &day)?
        }
        "sources_restore" => life::restore(root, &lock, item)?,
        "sources_delete" => life::purge(root, &lock, item, &day)?,
        "sources_forget" => life::forget(root, &lock, item, str_param(params, "name")?)?,
        other => return Err(format!("no method {other}")),
    };
    Ok(json!({ "proposal": save(root, store, &p, "An item's lifecycle step (skill sources).")? }))
}

/// `sources_disconnect_ask {source}`: the consent card's facts (which items are copies, which
/// are links). Writes nothing.
pub fn disconnect_ask(root: &Path, params: &Value) -> Result<Value, String> {
    let lock = lock_of(root)?;
    v(sy_source::disconnect::ask(
        &lock,
        str_param(params, "source")?,
    ))
}

/// `sources_disconnect {source, linked?}`: one proposal that disconnects the source. Copies are
/// detached; linked items are snapshotted at their pins (`linked: "snapshot"`, the default) or
/// archived (`"archive"`). The answer lists what happens to each.
pub fn disconnect(
    root: &Path,
    cx: &sy_source::Context,
    store: Option<&Store>,
    params: &Value,
) -> Result<Value, String> {
    use sy_source::disconnect::{self as d, Linked};
    let lock = lock_of(root)?;
    let linked = match opt_param(params, "linked") {
        None => Linked::Snapshot,
        Some(s) => Linked::parse(s).ok_or("linked is snapshot or archive")?,
    };
    let layout = sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect).ok();
    let plan = d::disconnect(
        root,
        &lock,
        str_param(params, "source")?,
        linked,
        layout.as_ref(),
        &today(),
        cx,
    )?;
    let saved = save(
        root,
        store,
        &plan.proposal,
        "Disconnecting a source (skill sources).",
    )?;
    Ok(json!({
        "proposal": saved,
        "detached": plan.detached,
        "snapshotted": plan.snapshotted,
        "archived": plan.archived,
        "kept": plan.kept,
        "exported": plan.export,
    }))
}

/// Claude Code's plugin settings on this device, or none when it has neither file.
fn claude_plugins() -> Option<sy_model::sources::migrate::ClaudePlugins> {
    let home = directories::UserDirs::new()?.home_dir().join(".claude");
    let read = |p: std::path::PathBuf| {
        sy_model::text::read_to_string_capped(p)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    };
    let settings = read(home.join("settings.json"));
    let known = read(home.join("plugins").join("known_marketplaces.json"));
    (settings.is_some() || known.is_some()).then(|| {
        sy_model::sources::migrate::ClaudePlugins::from_files(settings.as_ref(), known.as_ref())
    })
}

/// `sources_scan {claude?}`: one proposal that records where the workspace's items came from:
/// items that name their origin become pinned copies, their repositories connected (muted), and
/// Claude Code's plugin settings on this device are carried in (`claude: false` leaves them out).
/// `unknown` lists items with no origin, treated as the person's own; `hints` names other tools'
/// records that could be connected as sources. `proposal` is null when there is nothing new.
pub fn scan(
    root: &Path,
    cx: &sy_source::Context,
    store: Option<&Store>,
    params: &Value,
) -> Result<Value, String> {
    let lock = sy_write::sources::read(root)?.unwrap_or_default();
    let claude = match params.get("claude").and_then(Value::as_bool) {
        Some(false) => None,
        _ => claude_plugins(),
    };
    let plan = sy_source::readback::scan(root, &lock, claude.as_ref(), &today(), cx)?;
    let saved = match &plan.proposal {
        Some(p) => Some(save(
            root,
            store,
            p,
            "Reading origin back (skill sources).",
        )?),
        None => None,
    };
    Ok(json!({
        "proposal": saved,
        "found": plan.found,
        "connected": plan.connected,
        "unknown": plan.unknown,
        "no_commit": plan.no_commit,
        "hints": plan.hints,
        "notes": plan.notes,
    }))
}

/// `sources_export {formats?}`: one proposal that lists adopted items in `skills-lock.json`, the
/// Claude marketplace and `apm.yml` (or the formats named: `skills-lock`, `marketplace`, `apm`),
/// adding to files that exist and never changing what they already list. `proposal` is null when
/// every file already lists everything; `left_out` names each item left out and why.
pub fn export(root: &Path, store: Option<&Store>, params: &Value) -> Result<Value, String> {
    use sy_source::export::{self as x, Format};
    let lock = lock_of(root)?;
    let formats = match params.get("formats").and_then(Value::as_array) {
        None => Format::ALL.to_vec(),
        Some(a) => a
            .iter()
            .map(|f| {
                f.as_str()
                    .and_then(Format::parse)
                    .ok_or_else(|| format!("{f} isn't skills-lock, marketplace or apm"))
            })
            .collect::<Result<_, _>>()?,
    };
    let plan = x::export(root, &lock, &formats)?;
    let saved = match &plan.proposal {
        Some(p) => Some(save(root, store, p, "Exporting sources (skill sources).")?),
        None => None,
    };
    Ok(json!({
        "proposal": saved,
        "added": plan.report.added,
        "left_out": plan.report.left_out,
    }))
}

/// `sources_refetch {source, item}`: a deleted item fetched again at its pin, as a proposal.
pub fn refetch(
    root: &Path,
    cx: &sy_source::Context,
    store: Option<&Store>,
    params: &Value,
) -> Result<Value, String> {
    let lock = lock_of(root)?;
    let p = sy_source::disconnect::refetch(
        root,
        &lock,
        str_param(params, "source")?,
        str_param(params, "item")?,
        cx,
    )?;
    Ok(
        json!({ "proposal": save(root, store, &p, "Fetching a deleted item again (skill sources).")? }),
    )
}

/// `sources_order {ids, kind?, clear?}`: the order of sources, for one kind or every kind.
pub fn order(root: &Path, store: Option<&Store>, params: &Value) -> Result<Value, String> {
    let lock = lock_of(root)?;
    let kind = match opt_param(params, "kind") {
        Some(k) => Some(ItemKind::parse(k).ok_or_else(|| format!("{k} isn't a kind of item"))?),
        None => None,
    };
    let clear = params
        .get("clear")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ids: Vec<&str> = params
        .get("ids")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let e = match (kind, clear) {
        (Some(k), true) => switches::clear_order_kind(&lock, k)?,
        (None, true) => return Err("clear clears one kind's order".to_owned()),
        (Some(k), false) => switches::order_kind(&lock, k, &ids)?,
        (None, false) => switches::order(&lock, &ids)?,
    };
    propose_edit(root, store, &e, "The order of preference (L2.2, SY-23).")
}

fn item_refs(params: &Value) -> Result<Vec<ItemRef>, String> {
    let a = params
        .get("items")
        .and_then(Value::as_array)
        .ok_or("missing parameter items")?;
    a.iter()
        .map(|v| {
            Ok(ItemRef {
                source: str_param(v, "source")?.to_owned(),
                path: str_param(v, "path")?.to_owned(),
                kind: None,
                name: None,
            })
        })
        .collect()
}

/// `sources_prefer {items: [{source, path}], note?}`: a preference list, as a proposal.
pub fn prefer(root: &Path, store: Option<&Store>, params: &Value) -> Result<Value, String> {
    let lock = lock_of(root)?;
    let e = switches::prefer(&lock, &item_refs(params)?, opt_param(params, "note"))?;
    propose_edit(root, store, &e, "A preference list (L2.2, SY-24).")
}

/// `sources_mute {source, muted}` and `sources_listen {source, every}`.
pub fn listener(
    root: &Path,
    store: Option<&Store>,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    let lock = lock_of(root)?;
    let source = str_param(params, "source")?;
    let e = if method == "sources_mute" {
        let muted = params
            .get("muted")
            .and_then(Value::as_bool)
            .ok_or("missing parameter muted")?;
        listen::mute(&lock, source, muted)?
    } else {
        listen::listen_every(&lock, source, str_param(params, "every")?)?
    };
    propose_edit(root, store, &e, "Mute or the listener's schedule (L2.3).")
}

/// `sources_drift_keep` and `sources_drift_put_back {source, item}` (L2.5): each a proposal with a
/// `drift` record, judged by its owner.
pub fn drift_act(
    root: &Path,
    cx: &sy_source::Context,
    store: Option<&Store>,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    let store = store.ok_or("this service keeps no proposals")?;
    let lock = lock_of(root)?;
    let (source, item) = (str_param(params, "source")?, str_param(params, "item")?);
    let p = if method == "sources_drift_keep" {
        drift::keep(root, &lock, source, item, &today())?
    } else {
        drift::put_back(root, &lock, source, item, cx)?
    };
    let layout = sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect)?;
    let at = now();
    let meta = Meta {
        fence: None,
        review: Some(crate::reviewed::review(root, &layout, None, &p, &at)),
        record: Some(drift::drift_record(
            &p,
            crate::reviewed::SURFACE,
            &crate::reviewed::device(),
        )),
        notice: None,
    };
    let saved = store.save_with(&p, &at, &meta)?;
    Ok(json!({ "proposal": crate::api::saved_json(&saved, true) }))
}

/// `sources_inbox`: newest first.
pub fn inbox(paths: &Paths) -> Result<Value, String> {
    let st = listen::State::load(&paths.state)?;
    let entries: Vec<&Entry> = st.inbox.iter().rev().collect();
    Ok(json!({ "entries": entries, "unread": st.unread() }))
}

/// `sources_inbox_read {ids}`: marks entries read. Kept in the listener's state, not the workspace.
pub fn inbox_read(paths: &Paths, params: &Value) -> Result<Value, String> {
    let ids: Vec<&str> = params
        .get("ids")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if ids.is_empty() {
        return Err("missing parameter ids".to_owned());
    }
    let n = listen::State::with(&paths.state, |s| s.mark_read(&ids))?;
    Ok(json!({ "marked": n }))
}

/// The source record an item is read through: the lock's, or the workspace itself when the lock
/// has no workspace source (the one index names it `workspace`).
fn source_for(lock: &SourcesLock, id: &str, kind: SourceKind) -> Option<Source> {
    lock.source(id).cloned().or_else(|| {
        (kind == SourceKind::Workspace).then(|| Source {
            id: id.to_owned(),
            kind,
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
        })
    })
}

fn as_listed(i: &IndexItem) -> sy_source::Item {
    sy_source::Item {
        path: i.path.clone(),
        kind: i.kind,
        name: i.name.clone(),
        description: i.description.clone(),
        hash: i.hash.clone(),
        dir: i.dir.clone(),
        category: i.category.clone(),
        plugin: i.plugin.clone(),
        version: i.version.clone(),
        remote: None,
    }
}

/// `sources_items {kind}`: every source's items of one kind, in the index's order (SY-23 works out
/// which copy each name comes from before and after a new order).
pub fn items_of(ix: &Mutex<Index>, params: &Value) -> Result<Vec<IndexItem>, String> {
    let k = str_param(params, "kind")?;
    let kind = ItemKind::parse(k).ok_or_else(|| format!("{k} isn't a kind of item"))?;
    let ix = ix.lock().map_err(|e| e.to_string())?;
    ix.items(&ItemQuery::kind(kind)).map_err(|e| e.to_string())
}

/// `sources_file {source, item}`: an item's text, read where its source's last listing left it.
pub fn file(ix: &Mutex<Index>, cx: &sy_source::Context, params: &Value) -> Result<Value, String> {
    let (source, key) = (str_param(params, "source")?, str_param(params, "item")?);
    let (lock, item) = {
        let ix = ix.lock().map_err(|e| e.to_string())?;
        (
            ix.items_lock().map_err(|e| e.to_string())?,
            ix.item(source, key)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("{source} lists no item {key}; list it again"))?,
        )
    };
    let s =
        source_for(&lock, source, item.source_kind).ok_or_else(|| format!("no source {source}"))?;
    let listed = as_listed(&item);
    let rel =
        sy_overlap::load::text_file(&listed).ok_or_else(|| format!("{key} has no text to show"))?;
    let text = sy_source::read_listed(&s, &rel, None, cx)?;
    Ok(json!({ "path": rel, "text": text }))
}

/// `sources_overlaps`: the last run's clusters.
pub fn overlaps(paths: &Paths) -> Result<Value, String> {
    let s = read_stored(&paths.overlaps)?;
    let report = if s.report.is_null() {
        json!({"clusters": [], "notes": []})
    } else {
        s.report
    };
    Ok(json!({ "at": s.at, "report": report }))
}

/// `sources_overlaps_run`: overlap over every item the one index holds of the kinds agents load
/// by name, read where each source's last listing left it (no network). The last run's decisions
/// are carried (L2.7's `carry`), so a cluster a person moved on stays where they left it.
pub fn overlaps_run(
    ix: &Mutex<Index>,
    cx: &sy_source::Context,
    paths: &Paths,
) -> Result<Value, String> {
    let (lock, items) = {
        let ix = ix.lock().map_err(|e| e.to_string())?;
        (
            ix.items_lock().map_err(|e| e.to_string())?,
            ix.items(&ItemQuery::default()).map_err(|e| e.to_string())?,
        )
    };
    let mut listings: BTreeMap<String, Vec<Listed>> = BTreeMap::new();
    let mut candidates = Vec::new();
    let mut notes = Vec::new();
    for i in &items {
        let listed = as_listed(i);
        listings
            .entry(i.source.clone())
            .or_default()
            .push(switches::listed(&listed));
        if !OVERLAP_KINDS.contains(&i.kind) {
            continue;
        }
        let text = match (
            source_for(&lock, &i.source, i.source_kind),
            sy_overlap::load::text_file(&listed),
        ) {
            (Some(s), Some(rel)) => match sy_source::read_listed(&s, &rel, None, cx) {
                Ok(t) => Some(t),
                Err(e) => {
                    notes.push(format!("{}/{}: {e}", i.source, i.path));
                    None
                }
            },
            _ => None,
        };
        candidates.push(sy_overlap::load::candidate(
            &i.source,
            &listed,
            text.as_deref(),
        ));
    }
    // A lock with no workspace source still has the workspace's items, first in order, as the
    // one index has them (L3.2).
    let mut lock = lock;
    if !lock.sources.iter().any(|s| s.kind == SourceKind::Workspace)
        && let Some(mut w) = source_for(&lock, "workspace", SourceKind::Workspace)
    {
        w.rank = 0;
        lock.sources.insert(0, w);
    }
    let index = SourceIndex::build(&lock, listings);
    let at = now();
    let mut report = sy_overlap::detect(
        &candidates,
        &index,
        &sy_overlap::EvidenceMap::new(),
        &sy_overlap::Options::new(at.clone()),
    );
    let previous = records(&read_stored(&paths.overlaps)?.report);
    sy_overlap::carry(&previous, &mut report);
    report.notes.extend(notes);
    let report = serde_json::to_value(&report).map_err(|e| e.to_string())?;
    write_stored(
        &paths.overlaps,
        &Stored {
            at: Some(at.clone()),
            report: report.clone(),
        },
    )?;
    Ok(json!({ "at": at, "report": report }))
}

/// Puts one overlap record back in the stored run, by id: a cluster a person moved on (combined,
/// kept first) keeps that state on the next run. Nothing happens when no run holds it.
pub fn remember(paths: &Paths, overlap: &Value) -> Result<bool, String> {
    let id = overlap
        .get("id")
        .and_then(Value::as_str)
        .ok_or("an overlap record has an id")?;
    let mut s = read_stored(&paths.overlaps)?;
    let Some(clusters) = s.report.get_mut("clusters").and_then(Value::as_array_mut) else {
        return Ok(false);
    };
    let Some(c) = clusters.iter_mut().find(|c| c["overlap"]["id"] == id) else {
        return Ok(false);
    };
    c["overlap"] = overlap.clone();
    write_stored(&paths.overlaps, &s)?;
    Ok(true)
}

/// `sources_keep_first {id}` (SY-24): one proposal that puts the cluster's members in a preference
/// list in their ranked order and switches every member but the first off. The cluster is then
/// `proposed`, naming the proposal.
pub fn keep_first(
    root: &Path,
    store: Option<&Store>,
    paths: &Paths,
    params: &Value,
) -> Result<Value, String> {
    let id = str_param(params, "id")?;
    let mut o = records(&read_stored(&paths.overlaps)?.report)
        .into_iter()
        .find(|o| o.id == id)
        .ok_or_else(|| format!("no overlap {id}; find overlaps again"))?;
    let refs: Vec<ItemRef> = o.members.iter().map(|m| m.item.clone()).collect();
    let [first, rest @ ..] = refs.as_slice() else {
        return Err(format!("{id} has no members"));
    };
    let lock = lock_of(root)?;
    let mut e = switches::prefer(&lock, &refs, Some(&format!("Overlap {id}")))?;
    for m in rest {
        e = switches::switch(&e.lock, &m.source, Target::Item(&m.path), Set::Off)?;
    }
    let name = first.name.clone().unwrap_or_else(|| first.path.clone());
    let e = Edit {
        title: format!("Keep {}'s copy of {name} first", first.source),
        why: format!(
            "Agents load {}/{} first. The other {} switched off.",
            first.source,
            first.path,
            if rest.len() == 1 {
                "copy is".to_owned()
            } else {
                format!("{} copies are", rest.len())
            }
        ),
        lock: e.lock,
    };
    let v = propose_edit(
        root,
        store,
        &e,
        "Keep the first of an overlap (L2.7, SY-24).",
    )?;
    if let Some(pid) = v["proposal"]["id"].as_str() {
        sy_overlap::combine::mark(&mut o, pid);
        remember(paths, &serde_json::to_value(&o).map_err(|e| e.to_string())?)?;
    }
    Ok(v)
}

/// `sources_refresh {source?}`: lists sources through their connectors into the one index (a
/// remote one through the cache's checkout), then applies the lock. One source's failure never
/// stops the others; its last listing stays.
pub fn refresh(
    ix: &Mutex<Index>,
    cx: &sy_source::Context,
    params: &Value,
) -> Result<Value, String> {
    let root = ix.lock().map_err(|e| e.to_string())?.root().to_path_buf();
    let lock = sy_write::sources::read(&root)?.unwrap_or_default();
    let only = opt_param(params, "source");
    // List outside the index's lock: a checkout can take a while.
    let listed: Vec<(String, Result<sy_source::Listing, String>)> = lock
        .sorted()
        .sources
        .iter()
        .filter(|s| s.kind != SourceKind::Workspace && only.is_none_or(|o| o == s.id))
        .map(|s| {
            (
                s.id.clone(),
                sy_source::list(s, cx).map_err(|e| e.to_string()),
            )
        })
        .collect();
    let mut ix = ix.lock().map_err(|e| e.to_string())?;
    ix.set_lock(&lock).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for (id, r) in listed {
        match r {
            Ok(l) => {
                ix.put_listing(&sy_source::indexed::to_index(&l))
                    .map_err(|e| e.to_string())?;
                out.push(json!({"source": id, "items": l.items.len()}));
            }
            Err(e) => {
                ix.listing_failed(&id, &e).map_err(|e| e.to_string())?;
                out.push(json!({"source": id, "error": e}));
            }
        }
    }
    Ok(json!({ "refreshed": out }))
}

/// The `sources_*` methods, with the app's own folders.
pub fn api(
    ix: &Mutex<Index>,
    store: Option<&Store>,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    let root = ix.lock().map_err(|e| e.to_string())?.root().to_path_buf();
    call(ix, store, &Paths::of(&root)?, method, params)
}

/// A typed answer as JSON.
fn v<T: Serialize>(r: Result<T, String>) -> Result<Value, String> {
    r.and_then(|x| serde_json::to_value(x).map_err(|e| e.to_string()))
}

/// The `sources_*` methods, with these folders.
pub fn call(
    ix: &Mutex<Index>,
    store: Option<&Store>,
    paths: &Paths,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    let root = ix.lock().map_err(|e| e.to_string())?.root().to_path_buf();
    let cx = sy_source::Context::new(&root, &paths.cache);
    match method {
        "sources_list" => v(list(ix, paths)),
        "sources_source" => v(detail(ix, paths, str_param(params, "source")?)),
        "sources_detect" => v(detect(&root, &cx, params)),
        "sources_items" => v(items_of(ix, params)),
        "sources_inbox" => inbox(paths),
        "sources_inbox_read" => inbox_read(paths, params),
        "sources_file" => file(ix, &cx, params),
        "sources_overlaps" => overlaps(paths),
        "sources_overlaps_run" => overlaps_run(ix, &cx, paths),
        "sources_refresh" => refresh(ix, &cx, params),
        "sources_connect" => connect(&root, &cx, store, params),
        "sources_switch" => switch(&root, store, params),
        "sources_order" => order(&root, store, params),
        "sources_prefer" => prefer(&root, store, params),
        "sources_mute" | "sources_listen" => listener(&root, store, method, params),
        "sources_keep_first" => keep_first(&root, store, paths, params),
        "sources_park" | "sources_unpark" | "sources_archive" | "sources_restore"
        | "sources_delete" | "sources_forget" => lifecycle(&root, store, method, params),
        "sources_disconnect_ask" => disconnect_ask(&root, params),
        "sources_disconnect" => disconnect(&root, &cx, store, params),
        "sources_refetch" => refetch(&root, &cx, store, params),
        "sources_export" => export(&root, store, params),
        // The read-only methods the standalone engine answers too, by the same names and in the
        // same shape, so Warpcore asks either one the same way.
        "sources_lock" | "sources_offered" | "sources_look" | "sources_reach" | "sources_drift" => {
            let unused = store.map_or_else(
                || paths.state.with_extension("proposals"),
                |s| s.dir().to_path_buf(),
            );
            paths.engine(&root, &unused).call(method, params)
        }
        // Adding and changing an integration are the standalone engine's too, saved as proposals
        // in this service's own store.
        "integrations_gallery"
        | "integrations_approvals"
        | "integrations_scan"
        | "integrations_approve"
        | "integrations_list"
        | "integrations_add"
        | "integrations_set"
        | "integrations_order"
        | "integrations_check"
        | "integrations_update"
        | "integrations_hold"
        | "integrations_unlock"
        | "integrations_copies"
        | "integrations_fit"
        | "integrations_part"
        | "integrations_answer"
        | "integrations_remove" => {
            let store = store.ok_or("this service keeps no proposals")?;
            let mut answer = paths.engine(&root, store.dir()).call(method, params)?;
            if let Some(id) = answer["proposal"]["id"].as_str() {
                answer["proposal"] = crate::api::saved_json(&store.load(id)?, true);
            }
            Ok(answer)
        }
        "sources_scan" => scan(&root, &cx, store, params),
        "sources_drift_keep" | "sources_drift_put_back" => {
            drift_act(&root, &cx, store, method, params)
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests;
