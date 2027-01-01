//! Connectors (Stage L item L2.1; plan 18 §4.1–§4.3, §4.6, T8; D232): list the items a connected
//! source holds, and fetch one of them into a scratch folder.
//!
//! - **One adapter per format** (plan 18 T8). Each reads one format and has its own fixture test,
//!   so a format that changes breaks one adapter, not the app. [`list_all`] lists every source on
//!   its own: one failing source never stops the rest.
//!
//!   | Source kind | Adapter | Reads |
//!   |---|---|---|
//!   | `workspace` | [`workspace`] | the workspace's files, classified by its dialect |
//!   | `git-repo` | [`git`] | a read-only checkout in the cache, then the [`scan`] |
//!   | `git-repo` at a local folder that isn't a repository | [`folder`] | the folder in place, then the [`scan`] |
//!   | `plugin-marketplace` | [`marketplace`] | `.claude-plugin/marketplace.json` |
//!   | `skill-index` | [`skills_sh`] | skills.sh's lock file |
//!   | `package-manifest` | [`apm`] | `apm.yml` and `apm.lock.yaml` |
//!   | `mcp-registry` | [`mcp_registry`] | the MCP registry's `v0/servers` list |
//!   | `holding-area` | [`holding`] | an import's read-only snapshot, classified by its dialect (L6.9) |
//!
//! - **What a listing holds:** each item's path in the source, its kind and its content hash
//!   (the same hash `sources.lock` pins, [`sy_model::sources::content_hash`]). An item whose bytes
//!   live in another repository has no hash yet; its [`Remote`] says where they are.
//! - **Connectors never write the workspace and never adopt.** [`fetch`] copies an item into a
//!   folder outside the workspace and checks it still has the hash it was listed with. Adopting
//!   it is the adopt gate's job (L2.4).
//! - **New sources start muted** (security review LS3): [`new_source`] makes the record, and the
//!   lock changes only through a proposal (`sy_write::sources::propose`).
//! - **Mute and listen** (L2.3): [`listen`] mutes and unmutes sources (as proposals), checks
//!   each on a schedule, and turns what changed into an inbox entry and, for an adopted item, at
//!   most one proposal. Each checkout in the cache is locked while it is read ([`tree::Held`]).
//! - **The adopt gate** (L2.4): [`adopt`] previews an item, scans it for hidden text and for the
//!   hooks, MCP servers and scripts it brings, and makes one proposal that copies it and pins it.
//! - **The drift audit** (L2.5): [`drift`] compares each adopted item with its pin, its copy and
//!   the listener's last listing, and turns a hand edit into a proposal to keep it or put it back.
//! - **Looking inside** (integrations): [`look`] says what a repository holds and what the checks
//!   found, before anything is connected or added. It only reads.
//! - **Integrations**: [`integrate`] adds a repository with its parts, and changes its settings.
//! - **Approved sources**: [`nightly`] scans popular repositories ahead of time, and [`approved`]
//!   keeps which exact version of each the person approved.
//! - **Offline tests.** Git works on local repositories as it does on remote ones, and the
//!   registry reads through the [`http::Http`] trait, so every test runs from fixtures.

pub mod adopt;
pub mod apm;
pub mod approved;
pub mod catalog;
pub mod copies;
pub mod disconnect;
pub mod drift;
pub mod export;
pub mod folder;
pub mod gallery;
pub mod git;
pub mod holding;
pub mod http;
pub mod indexed;
pub mod integrate;
pub mod listen;
pub mod look;
pub mod marketplace;
pub mod mcp_registry;
pub mod nightly;
pub mod reach;
pub mod readback;
pub mod scan;
pub mod skills_sh;
pub mod switches;
pub mod tree;
pub mod workspace;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sy_model::sources::{ItemKind, Source, SourceKind, SourcesLock};

pub use http::Http;

/// Writes a copy's origin into its files, keyed by their path in the item, the way adopting
/// copies them ([`sy_model::sources::origin::stamp`]): where its bytes came from (the other
/// repository, for an item whose bytes live there), their path there, the commit, and the licence.
/// Nothing is written for a local folder, whose path means nothing on another device.
pub fn stamp_origin(
    location: &str,
    path: &str,
    remote: Option<&Remote>,
    kind: ItemKind,
    commit: Option<&str>,
    licence: &str,
    files: &mut std::collections::BTreeMap<String, Vec<u8>>,
) {
    use sy_model::sources::origin::{Origin, stamp};
    let (location, path) = match remote {
        Some(r) => (r.url.as_str(), r.path.as_deref().unwrap_or("")),
        None => (location, path),
    };
    let commit = commit.or(remote.and_then(|r| r.commit.as_deref()));
    if let Some(o) = Origin::new(location, path, commit, licence) {
        stamp(kind, files, &o);
    }
}

/// One item in a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "SourceItem")]
pub struct Item {
    /// The item's key in the source, `/`-separated; `.` is the source's root. It is the key of the
    /// item's switch in `sources.lock` and of its lock entry. For most items it is also where its
    /// bytes are; when it isn't, [`Item::dir`] says where.
    pub path: String,
    #[ts(type = "string")]
    pub kind: ItemKind,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// `sha256:` plus 64 hex characters, over the bytes [`fetch`] would copy. None when the bytes
    /// are in another repository ([`Item::remote`]) or nothing holds them locally.
    pub hash: Option<String>,
    /// Where the bytes are inside the source, when not at `path`: a marketplace plugin's key is
    /// its name, and its bytes are in its folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dir: Option<String>,
    /// The source's own category for the item, where it has categories.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub category: Option<String>,
    /// The plugin the item ships in, by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plugin: Option<String>,
    /// The version the source states for the item.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// Where the bytes are when another repository holds them.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remote: Option<Remote>,
}

impl Item {
    pub fn new(path: impl Into<String>, kind: ItemKind, name: impl Into<String>) -> Item {
        Item {
            path: path.into(),
            kind,
            name: name.into(),
            description: None,
            hash: None,
            dir: None,
            category: None,
            plugin: None,
            version: None,
            remote: None,
        }
    }

    /// Where the item's bytes are inside the source.
    pub fn bytes_at(&self) -> &str {
        self.dir.as_deref().unwrap_or(&self.path)
    }
}

/// An item's bytes in another git repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "SourceRemote")]
pub struct Remote {
    /// A git address: an `https://` URL, `owner/repo` on GitHub, or a local path.
    pub url: String,
    /// The folder or file inside that repository; none for the whole repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub git_ref: Option<String>,
    /// The commit the source pins it to.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
    /// The source's own hash of the item's folder (skills.sh records git's tree hash).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tree: Option<String>,
}

/// What a source holds right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Listing {
    /// The source's id in `sources.lock`.
    pub source: String,
    #[ts(type = "string")]
    pub kind: SourceKind,
    /// The adapter that read it, such as `git` or `marketplace`.
    #[ts(type = "string")]
    pub format: &'static str,
    /// The commit the listing was read at, for a source in git.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
    /// The version the source states, for one with versions instead of commits.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// Sorted by path; every path appears once.
    pub items: Vec<Item>,
    /// What the adapter left out, and why. Nothing is dropped silently.
    pub notes: Vec<String>,
}

/// An item copied into a scratch folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fetched {
    /// The copy: a folder or a file inside the folder [`fetch`] was given.
    pub path: PathBuf,
    /// The copy's content hash. It equals the listed hash, when there was one.
    pub hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Why a connector couldn't list or fetch. It names the adapter, so a format that changed shows
/// up as one adapter's error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub format: &'static str,
    pub message: String,
}

impl Error {
    pub fn new(format: &'static str, message: impl Into<String>) -> Error {
        Error {
            format,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.format, self.message)
    }
}

impl std::error::Error for Error {}

/// What every connector needs.
#[derive(Clone)]
pub struct Context {
    /// The workspace root. Local locations are read relative to it, and nothing is fetched into it.
    pub workspace: PathBuf,
    /// The connectors' own folder: read-only checkouts live here, never in the workspace.
    pub cache: PathBuf,
    /// How the registry adapter reaches the network.
    pub http: Arc<dyn Http>,
    /// What this piece of work has read already ([`Context::remembering`]).
    kept: Option<Arc<Kept>>,
}

/// What was read at a whole commit, whose files never change.
#[derive(Default)]
struct Kept {
    listed: Mutex<Vec<(Source, Listing)>>,
    /// The checkout folders already put right.
    clean: Mutex<BTreeSet<PathBuf>>,
}

fn open<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Context {
    /// A context that reaches the network over HTTPS.
    pub fn new(workspace: impl Into<PathBuf>, cache: impl Into<PathBuf>) -> Context {
        Context {
            workspace: workspace.into(),
            cache: cache.into(),
            http: Arc::new(http::Https),
            kept: None,
        }
    }

    /// The same context for one piece of work, which reads each source at a commit once. A
    /// repository of hundreds of parts is otherwise read again in full for each part.
    pub fn remembering(&self) -> Context {
        Context {
            kept: Some(Arc::default()),
            ..self.clone()
        }
    }

    pub fn with_http(mut self, http: Arc<dyn Http>) -> Context {
        self.http = http;
        self
    }

    /// The connectors' default cache: `sources/` in the app's own cache folder.
    pub fn default_cache() -> Option<PathBuf> {
        directories::ProjectDirs::from("design", "snds", "sy")
            .map(|d| d.cache_dir().join("sources"))
    }
}

/// One format's reader.
pub trait Connector {
    /// The adapter's name, such as `git`.
    fn format(&self) -> &'static str;
    /// The source's items, as they are now.
    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error>;
    /// Copies one listed item into `dest`, a folder outside the workspace. Callers use [`fetch`],
    /// which checks the folder and the hash.
    fn fetch(
        &self,
        source: &Source,
        item: &Item,
        cx: &Context,
        dest: &Path,
    ) -> Result<Fetched, Error>;
}

/// The adapter that reads this source.
pub fn connector(source: &Source, cx: &Context) -> Result<Box<dyn Connector>, Error> {
    Ok(match source.kind {
        SourceKind::Workspace => Box::new(workspace::Workspace),
        SourceKind::GitRepo => match tree::Where::of(&source.location, cx) {
            Ok(tree::Where::Folder(_)) => Box::new(folder::Folder),
            _ => Box::new(git::Git),
        },
        SourceKind::PluginMarketplace => Box::new(marketplace::Marketplace),
        SourceKind::SkillIndex => Box::new(skills_sh::SkillsSh),
        SourceKind::PackageManifest => Box::new(apm::Apm),
        SourceKind::McpRegistry => Box::new(mcp_registry::McpRegistry),
        // A read-only snapshot outside the workspace; the import (L6.9) promotes from it.
        SourceKind::HoldingArea => Box::new(holding::Holding),
    })
}

/// Lists one source. Items come back sorted by path, each path once.
pub fn list(source: &Source, cx: &Context) -> Result<Listing, Error> {
    let pinned = source.git_ref.as_deref().is_some_and(tree::is_commit);
    let Some(kept) = cx.kept.as_ref().filter(|_| pinned) else {
        return list_now(source, cx);
    };
    let mut listed = open(&kept.listed);
    if let Some((_, l)) = listed.iter().find(|(s, _)| s == source) {
        return Ok(l.clone());
    }
    let l = list_now(source, cx)?;
    listed.push((source.clone(), l.clone()));
    Ok(l)
}

fn list_now(source: &Source, cx: &Context) -> Result<Listing, Error> {
    let c = connector(source, cx)?;
    let mut listing = c.list(source, cx)?;
    listing.items.sort_by(|a, b| a.path.cmp(&b.path));
    let mut seen = BTreeSet::new();
    let mut dupes = Vec::new();
    listing.items.retain(|i| {
        let fresh = seen.insert(i.path.clone());
        if !fresh {
            dupes.push(i.path.clone());
        }
        fresh
    });
    for d in dupes {
        listing.notes.push(format!(
            "left out: a second item at {d}; the first one is kept"
        ));
    }
    Ok(listing)
}

/// Lists every source in the lock, each on its own: one source's error never stops another's.
pub fn list_all(lock: &SourcesLock, cx: &Context) -> Vec<(String, Result<Listing, Error>)> {
    lock.sorted()
        .sources
        .iter()
        .map(|s| (s.id.clone(), list(s, cx)))
        .collect()
}

/// Copies one listed item into `dest`, which must be an existing folder outside the workspace.
/// When the item was listed with a hash, the copy must still have it; if not, the copy is removed
/// and the error says to list the source again.
pub fn fetch(source: &Source, item: &Item, cx: &Context, dest: &Path) -> Result<Fetched, Error> {
    let c = connector(source, cx)?;
    let format = c.format();
    outside_workspace(dest, &cx.workspace).map_err(|m| Error::new(format, m))?;
    let got = c.fetch(source, item, cx, dest)?;
    if let Some(want) = &item.hash
        && *want != got.hash
    {
        tree::remove(&got.path);
        return Err(Error::new(
            format,
            format!(
                "{} changed since it was listed ({want}, now {}); list the source again",
                item.path, got.hash
            ),
        ));
    }
    Ok(got)
}

/// Reads one listed file item's text where its source's last listing left it, with no network
/// and no copy: a local folder in place, a git source from the cache's checkout (L4.1, the
/// harness catalog reads source harnesses this way). When the listing pinned a hash, the bytes
/// must still have it; if not, the error says to list the source again. Never writes anything.
pub fn read_listed(
    source: &Source,
    rel: &str,
    hash: Option<&str>,
    cx: &Context,
) -> Result<String, String> {
    let safe = tree::safe_rel(rel).ok_or_else(|| format!("{rel}: not a path inside the source"))?;
    let root = match tree::Where::of(&source.location, cx)? {
        tree::Where::Folder(p) => p,
        tree::Where::Git(url) => {
            let dir = tree::checkout_dir(&url, source.git_ref.as_deref(), cx);
            if !dir.join(".git").is_dir() {
                return Err(format!("{}: not read yet; list the source", source.id));
            }
            dir
        }
    };
    let path = root.join(&safe);
    if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("{rel} is a symlink; it isn't read"));
    }
    if !path.is_file() {
        return Err(format!(
            "{rel}: not in {}'s last listing on disk",
            source.id
        ));
    }
    if let Some(want) = hash {
        let got = tree::hash(&root, rel).map_err(|e| format!("{rel}: {e}"))?;
        if got != want {
            return Err(format!(
                "{rel} changed since {} was listed; list it again",
                source.id
            ));
        }
    }
    sy_model::text::read_to_string_capped(&path).map_err(|e| format!("{rel}: {e}"))
}

/// Refuses a fetch folder that is missing or inside the workspace.
fn outside_workspace(dest: &Path, workspace: &Path) -> Result<(), String> {
    let d = dest
        .canonicalize()
        .map_err(|e| format!("can't fetch into {}: {e}", dest.display()))?;
    if !d.is_dir() {
        return Err(format!("can't fetch into {}: not a folder", dest.display()));
    }
    if let Ok(w) = workspace.canonicalize()
        && d.starts_with(&w)
    {
        return Err(format!(
            "refused: {} is inside the workspace; a connector never writes the workspace, so \
             fetch into a scratch folder",
            dest.display()
        ));
    }
    Ok(())
}

/// The kind of source a pasted location most likely is, for a "paste a URL" step (SY-21):
///
/// - an `https://` address with no path: an MCP registry;
/// - a local `apm.yml`, or a folder holding one: a package manifest;
/// - a local skills.sh lock, or a folder holding one: a skill index;
/// - a git repository or folder holding `.claude-plugin/marketplace.json`: a plugin marketplace
///   (a remote repository is checked out into the cache to look);
/// - any other repository or folder: a git repo.
///
/// The person confirms the guess; nothing is connected here.
pub fn detect(location: &str, cx: &Context) -> Result<SourceKind, Error> {
    const FORMAT: &str = "detect";
    let l = location.trim();
    if let Some(rest) = l.strip_prefix("https://")
        && !rest.trim_end_matches('/').contains('/')
    {
        return Ok(SourceKind::McpRegistry);
    }
    let local = tree::local_path(l, cx);
    let file_kind = |name: &str| {
        if name == apm::FILE {
            Some(SourceKind::PackageManifest)
        } else if skills_sh::FILES.contains(&name) {
            Some(SourceKind::SkillIndex)
        } else {
            None
        }
    };
    if local.is_file() {
        let name = local
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return file_kind(&name)
            .ok_or_else(|| Error::new(FORMAT, format!("{l}: not a file any connector reads")));
    }
    let mut _held = None;
    let root = match tree::Where::of(l, cx).map_err(|e| Error::new(FORMAT, e))? {
        tree::Where::Folder(p) => {
            if let Some(k) = std::iter::once(apm::FILE)
                .chain(skills_sh::FILES)
                .find(|f| p.join(f).is_file())
                .and_then(file_kind)
            {
                return Ok(k);
            }
            p
        }
        tree::Where::Git(url) => {
            let co = tree::checkout(&url, None, cx).map_err(|e| Error::new(FORMAT, e))?;
            _held = Some(co.held);
            co.root
        }
    };
    Ok(if root.join(marketplace::FILE).is_file() {
        SourceKind::PluginMarketplace
    } else {
        SourceKind::GitRepo
    })
}

/// A new source record for this kind and location. It starts muted, so nothing from it reaches an
/// agent until a person adopts it (security review LS3), and it ranks after every source the lock
/// has. Its id comes from the location, made unique. `today` is `YYYY-MM-DD`.
pub fn new_source(
    lock: &SourcesLock,
    kind: SourceKind,
    location: &str,
    git_ref: Option<&str>,
    today: &str,
) -> Result<Source, String> {
    let location = location.trim();
    if location.is_empty() {
        return Err("a source needs a location".to_owned());
    }
    if location.starts_with('-') {
        return Err(format!("{location}: a location can't start with '-'"));
    }
    if let Some(same) = lock
        .sources
        .iter()
        .find(|s| s.kind == kind && s.location == location && s.git_ref.as_deref() == git_ref)
    {
        return Err(format!("{location} is already connected, as {}", same.id));
    }
    if !sy_model::notice::is_date(today) {
        return Err(format!("{today} isn't YYYY-MM-DD"));
    }
    let base = slug(&id_hint(location));
    let base = if base.is_empty() {
        "source".to_owned()
    } else {
        base
    };
    let mut id = base.clone();
    let mut n = 2;
    // "workspace" stands for the workspace itself in the lock.
    while id == "workspace" || lock.source(&id).is_some() {
        let tail = format!("-{n}");
        let keep = base.len().min(64 - tail.len());
        id = format!("{}{tail}", base[..keep].trim_end_matches('-'));
        n += 1;
    }
    Ok(Source {
        id,
        kind,
        location: location.to_owned(),
        git_ref: git_ref.map(str::to_owned),
        enabled: true,
        muted: true,
        rank: lock.sources.iter().map(|s| s.rank).max().unwrap_or(0) + 1,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: Some(today.to_owned()),
        note: None,
    })
}

/// The lock with a new, muted source added ([`new_source`]), checked by the lock's own reader.
/// Writing it is a proposal: pass it to `sy_write::sources::propose`.
pub fn connect(
    lock: &SourcesLock,
    kind: SourceKind,
    location: &str,
    git_ref: Option<&str>,
    today: &str,
) -> Result<(SourcesLock, Source), String> {
    let source = new_source(lock, kind, location, git_ref, today)?;
    let mut out = lock.clone();
    out.sources.push(source.clone());
    sy_model::sources::parse(&out.to_text()).map_err(|e| e.to_string())?;
    Ok((out, source))
}

/// The part of a location an id is made from: a local folder's own name, or the last two parts
/// of an address (`owner/repo`).
fn id_hint(location: &str) -> String {
    let l = ["https://", "ssh://", "file://", "git@"]
        .iter()
        .fold(location, |l, p| l.strip_prefix(p).unwrap_or(l))
        .trim_end_matches(['/', '\\'])
        .trim_end_matches(".git");
    // A Windows folder: `C:\skills`, `C:/skills`, or a share (`\\server\skills`).
    let windows = l.starts_with('\\')
        || matches!(l.as_bytes(), [d, b':', b'\\' | b'/', ..] if d.is_ascii_alphabetic());
    let local = windows || l.starts_with(['/', '.', '~']);
    let parts: Vec<&str> = l
        .split(|c| matches!(c, '/' | ':') || (local && c == '\\'))
        .filter(|p| !p.is_empty())
        .collect();
    let keep = if local { 1 } else { 2 };
    parts[parts.len().saturating_sub(keep)..].join("-")
}

/// A slug for an id: lowercase letters and digits joined by single hyphens, at most 64 long.
pub fn slug(text: &str) -> String {
    let text = text
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("github.com/")
        .trim_end_matches(".git");
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let mut out = out.trim_end_matches('-').to_owned();
    if out.len() > 64 {
        out.truncate(64);
        out = out.trim_end_matches('-').to_owned();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::id_hint;

    #[test]
    fn a_local_folder_goes_by_its_own_name() {
        for (location, hint) in [
            ("/home/me/skills", "skills"),
            ("~/work/skills/", "skills"),
            (r"C:\Users\me\skills", "skills"),
            (r"C:\repo\../fixtures\skills", "skills"),
            ("D:/work/skills", "skills"),
            (r"\\server\share\skills", "skills"),
            (
                "https://github.com/obra/superpowers.git",
                "obra-superpowers",
            ),
            ("git@github.com:obra/superpowers", "obra-superpowers"),
            ("obra/superpowers", "obra-superpowers"),
        ] {
            assert_eq!(id_hint(location), hint, "{location}");
        }
    }
}
