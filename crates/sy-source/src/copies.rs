//! This device's own copies of an integration's parts, so they work offline (Sean, 2026-12-27:
//! "The integration should have a local copy to run offline anyway").
//!
//! - **A part copied into the workspace** has its copy there. A hosted connection has none: it
//!   lives online. Every other part gets one here, outside the workspace, at the version in the
//!   lock.
//! - **One folder for each workspace**, `~/.config/snds-workspace/copies/<key>` ([`key`]), so
//!   clearing the cache never loses one, and letting one workspace's copies go never touches
//!   another's.
//!
//! | Part | Folder | What it holds |
//! |---|---|---|
//! | linked skill, agent, command, rule | `items/<hash>/<name>` | the item, checked against its hash |
//! | docs, examples, a tool or hook in the repository | `parts/<source>/<part>/<commit>/` | its files at that commit |
//! | PyPI package | `pypi/<name>/<version>/` | the installed package |
//! | npm package | `npm/<integration>/` | npm's own cache, with the package and all it needs |
//!
//! - **npm packages share one cache for each integration.** Installed one by one, OpenUI's 22 take
//!   2 GB; the cache takes a tenth of that. `npm install --offline --cache <folder>` and
//!   `npx --offline --cache <folder>` work from it. A file named for each package in its `have/`
//!   says that package is whole.
//! - **Docs and examples leave out large media**: an agent reads their text.
//! - **Nothing runs while a copy is made.** npm installs with its scripts off, and pip takes only
//!   ready-built packages.
//! - **A copy is whole or absent**: it is made beside its place and renamed into it.
//! - **A locked part's copy** ([`sy_model::sources::locked`]) can't be written to, and its hash is
//!   kept beside the copies, in `locked/`. One that was changed all the same is refused ([`intact`]).
//! - **What the lock no longer names goes** ([`sync`]): a removed part, or an older version once
//!   the new one is here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use sy_model::sources::integration::{Held, Integration, Part, PartKind, held};
use sy_model::sources::locked::Locked;
use sy_model::sources::{Mode, SourcesLock, content_hash};

use crate::Context;
use crate::tree::{self, Where};

use sy_model::device::short_key;
pub use sy_model::device::{device_dir, key};

/// Where a part's copy is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// In the workspace, from its root.
    Workspace(String),
    /// On this device only, in a folder of its own.
    Device(PathBuf),
    /// On this device only, in an npm cache: the cache, and the file that says it is there.
    Npm { cache: PathBuf, have: PathBuf },
    /// It lives online.
    Online,
    /// It isn't in use, and nothing was ever taken: a part that is off.
    Unpicked,
}

/// Fetches published packages, each at one version.
pub trait Packages {
    /// Installs a PyPI package into an empty folder.
    fn pypi(&self, name: &str, version: &str, into: &Path) -> Result<(), String>;
    /// Puts an npm package and all it needs in an npm cache. `scratch` is an empty folder.
    fn npm(&self, name: &str, version: &str, cache: &Path, scratch: &Path) -> Result<(), String>;
    /// Takes an npm package out of an npm cache.
    fn npm_drop(&self, name: &str, version: &str, cache: &Path);
}

/// One workspace's copies on this device.
#[derive(Debug, Clone)]
pub struct Copies {
    dir: PathBuf,
}

impl Copies {
    pub fn at(dir: PathBuf) -> Copies {
        Copies { dir }
    }

    /// Where this part's copy belongs.
    pub fn place(&self, lock: &SourcesLock, i: &Integration, p: &Part) -> Place {
        if p.kind == PartKind::Connection && (p.url.is_some() || p.published.is_none()) {
            return Place::Online;
        }
        if p.kind.item().is_some() {
            let mut all = lock.entries.iter();
            let here = all.find(|e| e.item.source == p.source && e.item.path == p.path);
            return match here {
                None => Place::Unpicked,
                Some(e) if e.mode == Mode::Copy => {
                    Place::Workspace(e.path.clone().unwrap_or_default())
                }
                Some(e) => Place::Device(self.dir.join("items").join(plain(&e.hash))),
            };
        }
        match package(p) {
            Some(("npm", name, version)) => {
                let cache = self.dir.join("npm").join(plain(&i.id));
                let have = format!("{}@{}", plain(name), plain(version));
                return Place::Npm {
                    have: cache.join("have").join(have),
                    cache,
                };
            }
            Some((_, name, version)) => {
                let dir = self.dir.join("pypi").join(plain(name));
                return Place::Device(dir.join(plain(version)));
            }
            None => {}
        }
        let at = p.commit.as_deref().unwrap_or("folder");
        let dir = self.dir.join("parts").join(plain(&p.source));
        Place::Device(dir.join(plain(&p.id)).join(plain(at)))
    }

    /// The part's copy on this device, when it has one: an item's own file or folder, inside the
    /// one named by its hash, so it hashes to what the lock says.
    pub fn found(&self, lock: &SourcesLock, i: &Integration, p: &Part) -> Option<PathBuf> {
        match self.place(lock, i, p) {
            Place::Device(d) if d.is_dir() && p.kind.item().is_some() => {
                let mut all = std::fs::read_dir(&d).into_iter().flatten().flatten();
                all.next().map(|e| e.path())
            }
            Place::Device(d) if d.is_dir() => Some(d),
            Place::Npm { cache, have } if have.is_file() => Some(cache),
            _ => None,
        }
    }

    /// Makes each copy that is missing, then lets go of the ones the lock no longer names. The
    /// answer says why any couldn't be made, by integration and part. One that fails stops none of
    /// the others.
    pub fn sync(
        &self,
        lock: &SourcesLock,
        locked: &Locked,
        cx: &Context,
        packages: &dyn Packages,
    ) -> BTreeMap<String, BTreeMap<String, String>> {
        let mut failed: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut keep: BTreeSet<PathBuf> = BTreeSet::new();
        for i in &lock.integrations {
            for p in &i.parts {
                let to = match self.place(lock, i, p) {
                    Place::Device(to) | Place::Npm { have: to, .. } => to,
                    _ => continue,
                };
                let held = held(lock, p);
                if held == Some(Held::Removed) {
                    continue;
                }
                let shut = locked.is_locked(lock, &i.id, p);
                let wanted = i.on && p.on && (held.is_none() || shut);
                if wanted
                    && !to.exists()
                    && let Err(e) = self.make(lock, i, p, cx, packages)
                {
                    let why = failed.entry(i.id.clone()).or_default();
                    why.insert(p.id.clone(), e);
                    // Its last copy, if any, is still better than none.
                    keep.extend(older(&to));
                }
                if shut && to.is_dir() && !self.hash_file(&to).exists() {
                    self.shut(&to);
                }
                keep.insert(to);
            }
        }
        self.prune(&keep, packages);
        failed
    }

    /// Where the hash of a locked copy is kept.
    fn hash_file(&self, copy: &Path) -> PathBuf {
        let name = short_key(&copy.to_string_lossy());
        self.dir.join("locked").join(name)
    }

    /// Notes a new copy's hash, then takes away the right to write to it. Without a hash it is
    /// refused, so a failure here is safe.
    fn shut(&self, copy: &Path) {
        let note = self.hash_file(copy);
        let made = note.parent().map(std::fs::create_dir_all);
        if let (Some(Ok(())), Ok(h)) = (made, content_hash(copy))
            && std::fs::write(&note, h).is_ok()
        {
            tree::writable(copy, false);
        }
    }

    /// Whether a locked part's copy is still what was made. An npm package has none: npm checks
    /// its own cache.
    pub fn intact(&self, lock: &SourcesLock, i: &Integration, p: &Part) -> bool {
        match self.place(lock, i, p) {
            Place::Device(d) => {
                let was = std::fs::read_to_string(self.hash_file(&d));
                matches!((was, content_hash(&d)), (Ok(a), Ok(b)) if a == b)
            }
            Place::Npm { have, .. } => have.is_file(),
            _ => false,
        }
    }

    /// Lets go of one part's copy, so the next [`Copies::sync`] makes a clean one.
    pub fn forget(&self, lock: &SourcesLock, i: &Integration, p: &Part) {
        if let Place::Device(d) = self.place(lock, i, p) {
            let _ = std::fs::remove_file(self.hash_file(&d));
            tree::remove(&d);
        }
    }

    /// Notes that copies were made for this lock, so they aren't tried again until it changes or
    /// the day is over.
    pub fn mark(&self, lock: &SourcesLock) {
        if self.dir.is_dir() || std::fs::create_dir_all(&self.dir).is_ok() {
            let _ = std::fs::write(self.dir.join("made"), short_key(&lock.to_text()));
        }
    }

    /// Whether copies were made for this lock.
    pub fn marked(&self, lock: &SourcesLock) -> bool {
        let made = std::fs::read_to_string(self.dir.join("made"));
        made.is_ok_and(|m| m == short_key(&lock.to_text()))
    }

    fn make(
        &self,
        lock: &SourcesLock,
        i: &Integration,
        p: &Part,
        cx: &Context,
        packages: &dyn Packages,
    ) -> Result<(), String> {
        let place = self.place(lock, i, p);
        let (Place::Device(to) | Place::Npm { have: to, .. }) = &place else {
            return Ok(());
        };
        let io = |e: std::io::Error| format!("{}: {e}", to.display());
        let parent = to.parent().ok_or("no folder for the copy")?;
        std::fs::create_dir_all(parent).map_err(io)?;
        let tmp = tempfile::Builder::new()
            .prefix(NEW)
            .tempdir_in(parent)
            .map_err(io)?;
        let into = tmp.path().join("copy");
        std::fs::create_dir(&into).map_err(io)?;
        match (&place, package(p)) {
            (Place::Npm { cache, .. }, Some((_, name, version))) => {
                packages.npm(name, version, cache, &into)?;
                return std::fs::write(to, format!("{name} {version}")).map_err(io);
            }
            (_, Some((_, name, version))) => packages.pypi(name, version, &into)?,
            _ => files(lock, i, p, &into, cx)?,
        }
        std::fs::rename(&into, to).map_err(io)
    }

    /// Removes every copy that isn't in `keep`. Only what is at the depth copies are made at is
    /// looked at.
    fn prune(&self, keep: &BTreeSet<PathBuf>, packages: &dyn Packages) {
        for (top, depth) in [("items", 1), ("pypi", 2), ("parts", 3)] {
            let mut at = vec![self.dir.join(top)];
            for _ in 0..depth {
                at = at.iter().flat_map(|d| children(d)).collect();
            }
            for d in at.iter().filter(|d| !keep.contains(*d) && !is_new(d)) {
                let _ = std::fs::remove_file(self.hash_file(d));
                tree::remove(d);
            }
        }
        for cache in children(&self.dir.join("npm")) {
            let have = cache.join("have");
            if !keep.iter().any(|k| k.starts_with(&have)) {
                tree::remove(&cache);
                continue;
            }
            let all = std::fs::read_dir(&have).into_iter().flatten().flatten();
            for f in all.map(|e| e.path()) {
                if keep.contains(&f) || is_new(&f) {
                    continue;
                }
                let said = std::fs::read_to_string(&f).unwrap_or_default();
                if let Some((name, version)) = said.split_once(' ') {
                    packages.npm_drop(name, version, &cache);
                }
                tree::remove(&f);
            }
        }
    }
}

/// How the folder a copy is being made in starts.
const NEW: &str = ".new-";

fn is_new(at: &Path) -> bool {
    at.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with(NEW))
}

/// The registry, name and version of a part that is a published package.
fn package(p: &Part) -> Option<(&str, &str, &str)> {
    let (registry, name) = p.published.as_deref()?.split_once(':')?;
    let version = p.version.as_deref()?;
    matches!(registry, "npm" | "pypi").then_some((registry, name, version))
}

/// Copies a part's files at its pinned commit. An adopted item has to match its hash.
fn files(
    lock: &SourcesLock,
    i: &Integration,
    p: &Part,
    into: &Path,
    cx: &Context,
) -> Result<(), String> {
    let s = lock
        .source(&p.source)
        .ok_or_else(|| format!("{} isn't connected", p.source))?;
    let entry = p.kind.item().and_then(|_| {
        let mut all = lock.entries.iter();
        all.find(|e| e.item.source == p.source && e.item.path == p.path)
    });
    let commit = match entry {
        Some(e) => e.commit.as_deref(),
        None => p.commit.as_deref(),
    };
    let (root, _held) = match Where::of(&s.location, cx)? {
        Where::Folder(d) => (d, None),
        Where::Git(url) => {
            let c = tree::checkout(&url, commit, cx)?;
            (c.root, Some(c.held))
        }
    };
    let Some(e) = entry else {
        return loose(&root, &p.path, into);
    };
    let (at, hash) = tree::copy_item(&root, &p.path, into, &p.name)?;
    if hash != e.hash {
        tree::remove(&at);
        return Err(format!("{} in {} changed.", p.name, i.name));
    }
    Ok(())
}

/// The largest picture or other file that isn't text a copy of docs or examples holds. OpenUI's
/// docs are 190 MB with their videos, and 35 MB without.
const MEDIA_MAX: usize = 256 * 1024;

/// Copies docs or a tool's folder. A symlink, large media, or a file too large to read is left
/// out.
fn loose(root: &Path, rel: &str, into: &Path) -> Result<(), String> {
    let r = tree::safe_rel(rel).ok_or_else(|| format!("{rel}: not a plain path"))?;
    let from = root.join(r);
    let meta = std::fs::symlink_metadata(&from).map_err(|e| format!("{rel}: {e}"))?;
    let leaf = from.file_name().map(PathBuf::from).unwrap_or_default();
    if meta.is_file() {
        return copy_one(&from, &into.join(leaf));
    }
    if !meta.is_dir() {
        return Err(format!("{rel} is a symlink"));
    }
    let mut todo = vec![(from, into.to_path_buf())];
    while let Some((from, to)) = todo.pop() {
        std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        for e in std::fs::read_dir(&from).map_err(|e| format!("{}: {e}", from.display()))? {
            let e = e.map_err(|x| x.to_string())?;
            let kind = e.file_type().map_err(|x| x.to_string())?;
            let next = to.join(e.file_name());
            if kind.is_dir() && e.file_name() != ".git" {
                todo.push((e.path(), next));
            } else if kind.is_file() {
                let _ = copy_one(&e.path(), &next);
            }
        }
    }
    Ok(())
}

fn copy_one(from: &Path, to: &Path) -> Result<(), String> {
    let bytes =
        sy_model::text::read_capped(from).map_err(|e| format!("{}: {e}", from.display()))?;
    if bytes.len() > MEDIA_MAX && std::str::from_utf8(&bytes).is_err() {
        return Ok(());
    }
    std::fs::write(to, bytes).map_err(|e| format!("{}: {e}", to.display()))
}

fn children(dir: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

/// The other versions of the same part, beside the place for this one.
fn older(to: &Path) -> Vec<PathBuf> {
    let Some(dir) = to.parent() else {
        return Vec::new();
    };
    match dir.file_name().and_then(|n| n.to_str()) {
        // Named by its hash, so nothing says which is an older one.
        Some("items") => Vec::new(),
        Some("have") => {
            let name = |p: &Path| {
                let n = p.file_name().map(|n| n.to_string_lossy().into_owned());
                n.and_then(|n| n.rsplit_once('@').map(|(name, _)| name.to_owned()))
            };
            let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
            all.map(|e| e.path())
                .filter(|f| name(f) == name(to))
                .collect()
        }
        _ => children(dir),
    }
}

/// A name as one folder name: `@scope/pkg` as `@scope+pkg`. Nothing in it can leave the folder.
fn plain(name: &str) -> String {
    let name = name.strip_prefix("sha256:").unwrap_or(name);
    let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@');
    let out: String = name.chars().map(|c| if ok(c) { c } else { '+' }).collect();
    if out.chars().all(|c| c == '.') {
        return "+".to_owned();
    }
    out
}

/// [`Packages`] with this device's own npm and pip. npm's scripts are off, and pip takes only
/// ready-built packages, so nothing in a package runs.
pub struct Installed;

impl Packages for Installed {
    fn pypi(&self, name: &str, version: &str, into: &Path) -> Result<(), String> {
        named(name, version)?;
        let py = program(&["python3", "python"]).ok_or("Python isn't on this computer.")?;
        let mut c = Command::new(py);
        c.args(["-m", "pip", "install", "--no-input", "--quiet"])
            .args(["--disable-pip-version-check", "--only-binary=:all:"])
            .arg("--target")
            .arg(into)
            .arg(format!("{name}=={version}"));
        ran("pip", c.current_dir(into))
    }

    fn npm(&self, name: &str, version: &str, cache: &Path, scratch: &Path) -> Result<(), String> {
        named(name, version)?;
        let mut c = npm(cache)?;
        c.args(["install", "--ignore-scripts", "--no-audit", "--no-fund"])
            .args(["--prefer-offline", "--fetch-retries=1", "--prefix"])
            .arg(scratch)
            .arg(format!("{name}@{version}"));
        ran("npm", c.current_dir(scratch))
    }

    fn npm_drop(&self, name: &str, version: &str, cache: &Path) {
        let leaf = name.rsplit('/').next().unwrap_or(name);
        let key = format!(
            "make-fetch-happen:request-cache:https://registry.npmjs.org/{name}/-/{leaf}-{version}.tgz"
        );
        for args in [vec!["cache", "clean", &key], vec!["cache", "verify"]] {
            // What it leaves behind is only disk space: the part itself is off in the lock.
            let _ = npm(cache).and_then(|mut c| ran("npm", c.args(args)));
        }
    }
}

fn npm(cache: &Path) -> Result<Command, String> {
    let mut c = Command::new(program(&["npm"]).ok_or("npm isn't on this computer.")?);
    c.args(["--loglevel=error", "--logs-max=0", "--no-update-notifier"])
        .arg("--cache")
        .arg(cache);
    Ok(c)
}

/// Refuses a name or version that isn't one: both go on a command line.
fn named(name: &str, version: &str) -> Result<(), String> {
    let ok = |s: &str| {
        !s.is_empty()
            && !s.starts_with('-')
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.@/+!".contains(c))
    };
    if ok(name) && ok(version) {
        return Ok(());
    }
    Err(format!("{name} {version} isn't a package and version"))
}

fn ran(tool: &str, c: &mut Command) -> Result<(), String> {
    let out = c
        .output()
        .map_err(|e| format!("{tool} didn't start: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let said = |l: &&str| !l.trim().is_empty() && !l.contains("A complete log of this run");
    let last = err.lines().rev().find(said);
    Err(format!("{tool}: {}", last.unwrap_or("it failed").trim()))
}

/// A program on the PATH, or where Homebrew and the installers put it: an app opened from the
/// Dock has a short PATH.
fn program(names: &[&str]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    let ends: &[&str] = if cfg!(windows) {
        &[".cmd", ".exe"]
    } else {
        &[""]
    };
    for d in &dirs {
        for n in names {
            for e in ends {
                let at = d.join(format!("{n}{e}"));
                if at.is_file() {
                    return Some(at);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests;
