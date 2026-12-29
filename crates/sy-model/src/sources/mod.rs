//! `sources.lock` (Stage L item L0.6; plan 18 §4, §8; D232, D234): the workspace's connected
//! sources and the items adopted from them.
//!
//! - **Where:** one file, `sources.lock`, at the workspace root, beside `AGENTS.md`.
//! - **Format:** JSON, as every other model file is (`workspace.json`, the schemas, the catalogs).
//!   Two-space indent, a final newline, sources sorted by id and entries by source then path, and
//!   map keys sorted, so a diff shows only what changed.
//! - **Reading** validates against `sources-lock.schema.json`, each record against `source` or
//!   `lock-entry`, then checks that ids are unique. An error names the failing record.
//! - **Writing** goes through `sy-write` as a proposal (`sy_write::sources`). Reading then writing
//!   an unchanged lock writes nothing, so its bytes stay exactly as they were.
//! - **Pins** (security review LS3, LS5): [`content_hash`] and [`LockEntry::check`] tell whether
//!   an adopted copy still matches its pinned hash. The listener that acts on it is L2.3; the
//!   drift audit is L2.5 (`sy_source::drift`). A copy matches its pin also when the only change is
//!   the permanent ID line Create adds to markdown ([`hashes_without_ids`]). A local folder that
//!   isn't a git repository is pinned by its hash alone ([`hash_pin`]).
//! - **Migration** from Claude Code's plugin settings: [`migrate`].
//! - **Item keys:** an item is keyed by its path in its source, except a plugin in a plugin
//!   marketplace, which is keyed by its name (as Claude Code's `enabledPlugins` keys it). The same
//!   key names its switch in [`Source::items`], its [`ItemRef`] and its lock entry.
//! - **Order of preference** (L2.2): [`Source::rank_for`] per kind, and [`Preference`] lists for
//!   items that do the same job. The switch and order rules are applied by `sy_index::sources`.

pub mod integration;
pub mod locked;
pub mod migrate;
pub mod origin;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The lock's file name, at the workspace root.
pub const FILE: &str = "sources.lock";

/// The newest format version this crate reads and writes. Version 2 adds the lifecycle
/// ([`State`], `since`, `archived_to`, `detached`); a lock that uses none of it is still written as
/// version 1, so its bytes don't change and older readers keep reading it ([`SourcesLock::sorted`]).
/// Version 3 adds [`integration`]s, on the same terms.
pub const VERSION: u32 = 3;

/// The whole `sources.lock`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcesLock {
    pub version: u32,
    pub sources: Vec<Source>,
    /// The person's order for items that do the same job (L2.2). Absent from the file when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prefer: Vec<Preference>,
    /// What leads when several fit a request, top first. Each entry holds ids that load together;
    /// `workspace` is the workspace's own skills. Absent from the file when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<Vec<String>>,
    /// The repositories a person added, with where each is on and what it may do. Absent from the
    /// file when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub integrations: Vec<integration::Integration>,
    pub entries: Vec<LockEntry>,
}

impl Default for SourcesLock {
    fn default() -> Self {
        SourcesLock {
            version: 1,
            sources: Vec::new(),
            prefer: Vec::new(),
            stack: Vec::new(),
            integrations: Vec::new(),
            entries: Vec::new(),
        }
    }
}

/// One order of preference for items that do the same job, such as one overlap cluster
/// (plan 18 §4.3): the first is used, the rest are fallbacks. It reorders only the items it names,
/// among the places they hold in the order by source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preference {
    pub items: Vec<ItemRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// How the engine reads a source (plan 18 §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    Workspace,
    GitRepo,
    SkillIndex,
    PluginMarketplace,
    PackageManifest,
    McpRegistry,
    HoldingArea,
}

/// One connected source (`source.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub kind: SourceKind,
    pub location: String,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    pub enabled: bool,
    pub muted: bool,
    pub rank: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank_by_kind: Option<BTreeMap<String, u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<BTreeMap<String, bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<BTreeMap<String, bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listener: Option<Listener>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Source {
    /// The source's place in the order for items of this kind: its `rank_by_kind` entry for the
    /// kind, else its `rank`. 1 is used first.
    pub fn rank_for(&self, kind: ItemKind) -> u32 {
        self.rank_by_kind
            .as_ref()
            .and_then(|m| m.get(kind.as_str()))
            .copied()
            .unwrap_or(self.rank)
    }
}

/// How often the listener checks a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listener {
    /// An ISO 8601 duration such as `P1D`, or `off`.
    pub every: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checked: Option<String>,
}

/// What an item is (`common.schema.json` `itemKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ItemKind {
    Skill,
    Rule,
    Harness,
    Tool,
    Knowledge,
    Framework,
    Reference,
    Plugin,
    McpServer,
    Hook,
    Command,
    Agent,
    Baton,
    PlanItem,
    Project,
    Folder,
}

impl ItemKind {
    /// Every kind, in the schema's order.
    pub const ALL: [ItemKind; 16] = [
        ItemKind::Skill,
        ItemKind::Rule,
        ItemKind::Harness,
        ItemKind::Tool,
        ItemKind::Knowledge,
        ItemKind::Framework,
        ItemKind::Reference,
        ItemKind::Plugin,
        ItemKind::McpServer,
        ItemKind::Hook,
        ItemKind::Command,
        ItemKind::Agent,
        ItemKind::Baton,
        ItemKind::PlanItem,
        ItemKind::Project,
        ItemKind::Folder,
    ];

    /// The kind as the schema writes it, such as `mcp-server`.
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::Skill => "skill",
            ItemKind::Rule => "rule",
            ItemKind::Harness => "harness",
            ItemKind::Tool => "tool",
            ItemKind::Knowledge => "knowledge",
            ItemKind::Framework => "framework",
            ItemKind::Reference => "reference",
            ItemKind::Plugin => "plugin",
            ItemKind::McpServer => "mcp-server",
            ItemKind::Hook => "hook",
            ItemKind::Command => "command",
            ItemKind::Agent => "agent",
            ItemKind::Baton => "baton",
            ItemKind::PlanItem => "plan-item",
            ItemKind::Project => "project",
            ItemKind::Folder => "folder",
        }
    }

    /// The kind written as the schema writes it.
    pub fn parse(s: &str) -> Option<ItemKind> {
        ItemKind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// One item in one source: the source's id and the item's key inside it (its path, or a
/// marketplace plugin's name).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemRef {
    pub source: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ItemKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Copy the item into the workspace, or read it in place (D246).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Copy,
    Link,
}

/// Where an adopted item is in its lifecycle (skill sources design, 2026-12-21). An entry with no
/// state is active: agents can load it when its switch is on, and the listener offers its updates.
/// Each step back is one proposal, and nothing is deleted without a tombstone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Off, with no update checks. Its files stay where they are. Remove parks.
    Parked,
    /// Its copy moved to the archive (`archived_to`) with an `ARCHIVE-LOG.md` line. Restorable.
    Archived,
    /// Its files are gone; the entry is a tombstone that keeps the pin, so it can be fetched
    /// again. Only forget removes it.
    Deleted,
}

impl State {
    /// The state as the lock writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            State::Parked => "parked",
            State::Archived => "archived",
            State::Deleted => "deleted",
        }
    }
}

/// One adopted item, pinned (`lock-entry.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockEntry {
    pub item: ItemRef,
    pub kind: ItemKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub hash: String,
    pub licence: String,
    pub adopted: String,
    pub mode: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combined_from: Option<Vec<ItemRef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    /// Its lifecycle state; none is active (version 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<State>,
    /// The day it entered its state, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// For an archived copy: where its files are now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived_to: Option<String>,
    /// The day its source was disconnected (or the person left the app). It keeps its state and
    /// origin; only update checks stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detached: Option<String>,
    /// Out of use, by the person's choice (version 3). It isn't also parked, archived or deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<integration::Held>,
    /// The content hash of an integration's copy as it was written: `hash` is the source's own
    /// bytes, and a copy gains origin fields. A reader without this crate compares it with the
    /// folder to see that nobody changed the copy since (version 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_hash: Option<String>,
}

/// Why a lock was refused: one line per problem, each naming its record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockError {
    pub problems: Vec<String>,
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{FILE} isn't valid:")?;
        for p in &self.problems {
            write!(f, "\n- {p}")?;
        }
        Ok(())
    }
}

impl std::error::Error for LockError {}

fn refuse(problems: Vec<String>) -> LockError {
    LockError { problems }
}

/// A short label for a record, so an error says which one failed.
fn label(what: &str, i: usize, v: &Value) -> String {
    let named = match what {
        "source" => v.get("id").and_then(Value::as_str).map(str::to_owned),
        _ => {
            let item = v.get("item");
            let s = item.and_then(|i| i.get("source")).and_then(Value::as_str);
            let p = item.and_then(|i| i.get("path")).and_then(Value::as_str);
            match (s, p) {
                (Some(s), Some(p)) => Some(format!("{s}/{p}")),
                _ => None,
            }
        }
    };
    match named {
        Some(n) => format!("{what} {} ({n})", i + 1),
        None => format!("{what} {}", i + 1),
    }
}

/// Reads and validates a lock.
pub fn parse(text: &str) -> Result<SourcesLock, LockError> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| refuse(vec![format!("not JSON: {e}")]))?;
    let schemas = crate::schema::Schemas::load().map_err(|e| refuse(vec![e]))?;
    let mut problems = Vec::new();
    // Each record on its own first, so every error names the record it belongs to.
    let mut top = value.clone();
    for (field, schema, what) in [
        ("sources", "source", "source"),
        ("entries", "lock-entry", "entry"),
    ] {
        if let Some(list) = value.get(field).and_then(Value::as_array) {
            for (i, rec) in list.iter().enumerate() {
                if let Err(errs) = schemas.validate(schema, rec) {
                    let at = label(what, i, rec);
                    problems.extend(errs.into_iter().map(|e| format!("{at}: {e}")));
                }
            }
            top[field] = Value::Array(Vec::new());
        }
    }
    if let Err(errs) = schemas.validate("sources-lock", &top) {
        problems.extend(errs.into_iter().map(|e| format!("the file: {e}")));
    }
    if !problems.is_empty() {
        return Err(refuse(problems));
    }
    let lock: SourcesLock =
        serde_json::from_value(value).map_err(|e| refuse(vec![format!("the file: {e}")]))?;
    let mut seen = BTreeSet::new();
    for (i, s) in lock.sources.iter().enumerate() {
        if !seen.insert(s.id.as_str()) {
            problems.push(format!(
                "source {} ({}): another source already has this id",
                i + 1,
                s.id
            ));
        }
    }
    let mut seen = BTreeSet::new();
    for (i, p) in lock.prefer.iter().enumerate() {
        for r in &p.items {
            if !seen.insert((r.source.as_str(), r.path.as_str())) {
                problems.push(format!(
                    "preference {} ({}/{}): this item is already in an order of preference",
                    i + 1,
                    r.source,
                    r.path
                ));
            }
        }
    }
    let mut seen = BTreeSet::new();
    for (i, e) in lock.entries.iter().enumerate() {
        if !seen.insert((e.item.source.as_str(), e.item.path.as_str())) {
            problems.push(format!(
                "entry {} ({}/{}): this item is already adopted in an earlier entry",
                i + 1,
                e.item.source,
                e.item.path
            ));
        }
        // A pin by hash alone names the same hash the entry pins (L2.5).
        if let Some(v) = e.version.as_deref().filter(|v| v.starts_with(HASH_PIN))
            && v != hash_pin(&e.hash)
        {
            problems.push(format!(
                "entry {} ({}/{}): its version {v} pins a different hash from its hash",
                i + 1,
                e.item.source,
                e.item.path
            ));
        }
    }
    for (i, e) in lock.entries.iter().enumerate() {
        if e.held.is_some() && e.state.is_some() {
            problems.push(format!(
                "entry {} ({}/{}): a held item can't also be parked, archived or deleted",
                i + 1,
                e.item.source,
                e.item.path
            ));
        }
    }
    problems.extend(integration::problems(&lock));
    if problems.is_empty() {
        Ok(lock)
    } else {
        Err(refuse(problems))
    }
}

impl SourcesLock {
    /// The same lock in its written order: sources by id, entries by source then path.
    pub fn sorted(&self) -> SourcesLock {
        let mut out = self.clone();
        out.version = self.needed_version();
        out.sources.sort_by(|a, b| a.id.cmp(&b.id));
        out.entries
            .sort_by(|a, b| (&a.item.source, &a.item.path).cmp(&(&b.item.source, &b.item.path)));
        out.integrations.sort_by(|a, b| a.id.cmp(&b.id));
        for i in &mut out.integrations {
            i.parts
                .sort_by(|a, b| (a.kind, &a.id).cmp(&(b.kind, &b.id)));
        }
        // A preference keeps its own order; the lists are sorted by their first item.
        out.prefer.sort_by(|a, b| {
            let key = |p: &Preference| p.items.first().map(|r| (r.source.clone(), r.path.clone()));
            key(a).cmp(&key(b))
        });
        out
    }

    /// The format version this lock needs: 3 when it has an integration or a held item, 2 when any entry has a
    /// lifecycle state or is detached, else the version it already has.
    pub fn needed_version(&self) -> u32 {
        let newest = |e: &LockEntry| e.held.is_some() || e.copy_hash.is_some();
        if !self.integrations.is_empty()
            || !self.stack.is_empty()
            || self.entries.iter().any(newest)
        {
            VERSION
        } else if self.entries.iter().any(LockEntry::uses_lifecycle) {
            self.version.max(2)
        } else {
            self.version
        }
    }

    /// The file's text: sorted, two-space JSON with a final newline.
    pub fn to_text(&self) -> String {
        let mut s = serde_json::to_string_pretty(&self.sorted()).expect("the lock serializes");
        s.push('\n');
        s
    }

    /// The source with this id.
    pub fn source(&self, id: &str) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }
}

/// Files a file manager leaves in any folder it shows. They aren't part of an item, so they never
/// change its hash.
const LEFT_BY_VIEWERS: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];

fn left_by_viewer(rel: &str) -> bool {
    LEFT_BY_VIEWERS.contains(&rel.rsplit('/').next().unwrap_or(rel))
}

/// The content hash of an adopted item (`sha256:` plus 64 hex characters).
///
/// - A file: SHA-256 of its bytes, the same as `shasum -a 256`.
/// - A folder: every file under it counts, in byte order of its `/`-separated path relative to the
///   folder. For each file the hash takes the path, a zero byte, the length as 8 big-endian bytes,
///   then the bytes. A file manager's own files don't count ([`LEFT_BY_VIEWERS`]). A symlink is
///   refused, since it could point anywhere.
pub fn content_hash(path: &Path) -> std::io::Result<String> {
    let meta = std::fs::symlink_metadata(path)?;
    let digest = if meta.file_type().is_symlink() {
        return Err(symlink(path));
    } else if meta.is_file() {
        Sha256::digest(crate::text::read_capped(path)?)
    } else {
        let mut files = Vec::new();
        walk(path, "", &mut files)?;
        files.retain(|f| !left_by_viewer(f));
        files.sort();
        let mut h = Sha256::new();
        for rel in files {
            let bytes = crate::text::read_capped(path.join(&rel))?;
            h.update(rel.as_bytes());
            h.update([0u8]);
            h.update((bytes.len() as u64).to_be_bytes());
            h.update(&bytes);
        }
        h.finalize()
    };
    Ok(format!(
        "sha256:{}",
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    ))
}

/// [`content_hash`] of a file's bytes before they are written: the hash it will have on disk.
pub fn bytes_hash(bytes: &[u8]) -> String {
    hex_hash(&Sha256::digest(bytes))
}

/// [`content_hash`] of a folder's files before they are written: each file is its path relative
/// to the folder and its bytes, in any order.
pub fn folder_hash(files: &[(&str, &[u8])]) -> String {
    let mut files = files.to_vec();
    files.retain(|(f, _)| !left_by_viewer(f));
    files.sort_by(|a, b| a.0.cmp(b.0));
    let mut h = Sha256::new();
    for (rel, bytes) in files {
        h.update(rel.as_bytes());
        h.update([0u8]);
        h.update((bytes.len() as u64).to_be_bytes());
        h.update(bytes);
    }
    hex_hash(&h.finalize())
}

fn hex_hash(digest: &[u8]) -> String {
    format!(
        "sha256:{}",
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

fn symlink(path: &Path) -> std::io::Error {
    std::io::Error::other(format!(
        "{} is a symlink; an adopted item can't contain one",
        path.display()
    ))
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let t = e.file_type()?;
        if t.is_symlink() {
            return Err(symlink(&e.path()));
        } else if t.is_dir() {
            walk(&e.path(), &rel, out)?;
        } else {
            out.push(rel);
        }
    }
    Ok(())
}

/// Whether an adopted copy still matches its pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashCheck {
    /// The bytes on disk hash to the pinned hash.
    Matches,
    /// They don't: a hand edit, or something else wrote there. Drift, not an error (D234).
    Differs { found: String },
    /// Nothing is at the entry's path.
    Missing,
    /// A linked item has no copy in the workspace to check.
    NotACopy,
}

impl LockEntry {
    /// True when the item is active: no lifecycle state, and not held. A detached item can still
    /// be active.
    pub fn active(&self) -> bool {
        self.state.is_none() && self.held.is_none()
    }

    /// True when the listener should check it for updates: active and not detached.
    pub fn tracked(&self) -> bool {
        self.active() && self.detached.is_none()
    }

    /// True when the entry uses a field that needs version 2.
    pub fn uses_lifecycle(&self) -> bool {
        self.state.is_some()
            || self.since.is_some()
            || self.archived_to.is_some()
            || self.detached.is_some()
    }

    /// Compares the copy at this entry's path, under the workspace `root`, with the pinned hash.
    pub fn check(&self, root: &Path) -> std::io::Result<HashCheck> {
        let Some(rel) = self.path.as_deref().filter(|_| self.mode == Mode::Copy) else {
            return Ok(HashCheck::NotACopy);
        };
        if !Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return Err(std::io::Error::other(format!(
                "{rel}: not a plain path inside the workspace"
            )));
        }
        let at = root.join(rel);
        if std::fs::symlink_metadata(&at).is_err() {
            return Ok(HashCheck::Missing);
        }
        let found = content_hash(&at)?;
        Ok(
            if found == self.hash
                || hashes_without_ids(&at)?.contains(&self.hash)
                || self.matches_without_origin(&at)?
            {
                HashCheck::Matches
            } else {
                HashCheck::Differs { found }
            },
        )
    }

    /// True when the copy at `at` is its pinned bytes plus the origin fields adopting wrote into
    /// it ([`origin::stamp`]), and maybe the permanent ID Create adds to markdown.
    fn matches_without_origin(&self, at: &Path) -> std::io::Result<bool> {
        Ok(self.pinned_files_at(at)?.is_some())
    }

    /// A copy's files as its pin has them: the copy itself, or the copy with the origin fields
    /// and the permanent ID line taken back off, whichever hashes to the pin. None when the copy
    /// isn't there, isn't a copy, or was changed since. The exporters hash these upstream bytes
    /// the way other tools do.
    pub fn pinned_files(
        &self,
        root: &Path,
    ) -> std::io::Result<Option<std::collections::BTreeMap<String, Vec<u8>>>> {
        let Some(rel) = self.path.as_deref().filter(|_| self.mode == Mode::Copy) else {
            return Ok(None);
        };
        if !Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return Ok(None);
        }
        let at = root.join(rel);
        if std::fs::symlink_metadata(&at).is_err() {
            return Ok(None);
        }
        self.pinned_files_at(&at)
    }

    fn pinned_files_at(
        &self,
        at: &Path,
    ) -> std::io::Result<Option<std::collections::BTreeMap<String, Vec<u8>>>> {
        let files = origin::files_at(at)?;
        for v in origin::unstamped(&files, &self.licence) {
            if origin::hash_of(&v) == self.hash {
                return Ok(Some(v));
            }
            // What Create added too, on each markdown file that has it.
            for undo in UNDO {
                if let Some(before) = undone(&v, undo)
                    && origin::hash_of(&before) == self.hash
                {
                    return Ok(Some(before));
                }
            }
        }
        Ok(None)
    }

    /// True when the entry is pinned by its hash alone: a local folder that isn't a git
    /// repository has no commit or version, so its `version` is [`hash_pin`] of the hash (L2.5).
    pub fn pinned_by_hash(&self) -> bool {
        self.commit.is_none() && self.version.as_deref() == Some(hash_pin(&self.hash).as_str())
    }
}

/// How a pin with no commit or version is written: `version` is `hash:` and the content hash
/// (`hash:sha256:…`). A local folder that isn't a git repository is pinned this way (L2.5).
pub fn hash_pin(hash: &str) -> String {
    format!("{HASH_PIN}{hash}")
}

/// The prefix of a [`hash_pin`] version.
pub const HASH_PIN: &str = "hash:";

/// How to take back what Create added to a markdown file: the ID line alone, or everything a
/// copied skill gains. A text can look like either, so each is tried.
type Undo = fn(&str) -> Option<String>;
const UNDO: [Undo; 2] = [
    |t| crate::id::without_id(t).map(|(before, _)| before),
    |t| crate::id::without_copy_fields(t).or_else(|| crate::id::without_id(t).map(|(b, _)| b)),
];

/// `files` with `undo` done on each markdown file it fits (a single file's name is empty). None
/// when it fits none.
fn undone(
    files: &std::collections::BTreeMap<String, Vec<u8>>,
    undo: Undo,
) -> Option<std::collections::BTreeMap<String, Vec<u8>>> {
    let mut out = files.clone();
    let mut any = false;
    for (k, b) in files {
        if (k.is_empty() || k.ends_with(".md"))
            && let Ok(t) = std::str::from_utf8(b)
            && let Some(before) = undo(t)
        {
            out.insert(k.clone(), before.into_bytes());
            any = true;
        }
    }
    any.then_some(out)
}

/// The content hashes an item at `path` would have had before Create gave its markdown files a
/// permanent ID ([`crate::id::with_id`], or [`crate::id::with_id_for_copy`] for a copied skill).
/// Create adds that to every markdown file it writes, adopted copies too, while the pin is the hash of the source's bytes (L2.5, L6.8). Empty when no
/// markdown file in it has such a line.
pub fn hashes_without_ids(path: &Path) -> std::io::Result<Vec<String>> {
    let md = |p: &str| p.ends_with(".md");
    let meta = std::fs::symlink_metadata(path)?;
    if meta.is_file() {
        if !md(&path.to_string_lossy()) {
            return Ok(Vec::new());
        }
        let bytes = crate::text::read_capped(path)?;
        let Ok(text) = std::str::from_utf8(&bytes) else {
            return Ok(Vec::new());
        };
        return Ok(crate::id::undo_with_id(text)
            .into_iter()
            .map(|(before, _)| before)
            .chain(crate::id::without_copy_fields(text))
            .map(|before| bytes_hash(before.as_bytes()))
            .collect());
    }
    if !meta.is_dir() {
        return Ok(Vec::new());
    }
    let mut rels = Vec::new();
    walk(path, "", &mut rels)?;
    let mut files = std::collections::BTreeMap::new();
    for rel in rels {
        let bytes = crate::text::read_capped(path.join(&rel))?;
        files.insert(rel, bytes);
    }
    Ok(UNDO
        .into_iter()
        .filter_map(|undo| undone(&files, undo))
        .map(|files| {
            let refs: Vec<(&str, &[u8])> = files
                .iter()
                .map(|(r, b)| (r.as_str(), b.as_slice()))
                .collect();
            folder_hash(&refs)
        })
        .collect())
}

#[cfg(test)]
mod tests;
