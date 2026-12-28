//! Index time: check out each catalog source read-only, read every copied item's licence from its
//! own files, hash it, and compare both with the manifest and the pins (security review LS20,
//! "per-item licence check at index time"). [`pin`] writes the result as `catalog.lock`.
//!
//! Sources are read through the connectors' git layer ([`crate::tree`]): a read-only checkout in
//! the cache that runs no hooks and follows no submodules. A **mirror** folder can stand in for
//! the network: `owner/repo` is then read from `<mirror>/owner/repo`. Tests use one; so can a
//! build machine with no network.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sy_model::sources::{ItemKind, ItemRef, LockEntry, Mode, Source, SourceKind, SourcesLock};

use super::licence::{self, Detected};
use super::{Catalog, CatalogSource, Offer};
use crate::Context;
use crate::tree::{self, Where};

/// How to reach the sources.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Read `owner/repo` from `<mirror>/owner/repo` instead of GitHub.
    pub mirror: Option<PathBuf>,
}

/// Which commit to read each source at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// The commit `catalog.lock` pins; a source with no pin is read at its branch.
    Pinned,
    /// The head of each source's branch, to pin it.
    Latest,
}

/// What index time found for one item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Verdict {
    /// It is there, its licence is the one declared and a bundle may carry it, and it matches its
    /// pin (or, when pinning, it can be pinned).
    Ok,
    /// Everything holds, but `catalog.lock` has no pin for it yet.
    Unpinned,
    /// The source has nothing at this path.
    Missing,
    /// Something is at the path, but not the kind the manifest says.
    WrongKind { expected: ItemKind },
    /// Its files carry another licence than the manifest (or the pin) says.
    LicenceDiffers { declared: String, found: String },
    /// Its licence is the one declared, but the way it is offered needs another.
    LicenceNotAllowed { licence: String, offer: Offer },
    /// It changed since it was pinned.
    Drift { pinned: String, now: String },
    /// Its bytes couldn't be read or hashed.
    Unreadable { message: String },
    /// The source couldn't be reached or read.
    SourceFailed { message: String },
}

/// One copied item at index time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemReport {
    pub source: String,
    pub path: String,
    pub name: String,
    pub kind: ItemKind,
    pub offer: Offer,
    /// The personas that use it.
    pub personas: Vec<String>,
    /// The licence the manifest declares.
    pub declared: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected: Option<Detected>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    pub verdict: Verdict,
}

/// Everything index time found, sorted by source then path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Index {
    pub items: Vec<ItemReport>,
}

impl Index {
    /// No item has a problem. Unpinned items count as problems only when `pinned_too`.
    pub fn ok(&self, pinned_too: bool) -> bool {
        self.items
            .iter()
            .all(|i| i.verdict == Verdict::Ok || (!pinned_too && i.verdict == Verdict::Unpinned))
    }

    pub fn problems(&self) -> impl Iterator<Item = &ItemReport> {
        self.items
            .iter()
            .filter(|i| !matches!(i.verdict, Verdict::Ok | Verdict::Unpinned))
    }
}

/// Where a catalog source is read from: its own location, or the mirror's copy of it.
pub fn location_of(source: &CatalogSource, opts: &Options) -> String {
    match &opts.mirror {
        Some(m) if tree::is_owner_repo(&source.location) => {
            m.join(&source.location).to_string_lossy().into_owned()
        }
        _ => source.location.clone(),
    }
}

/// A read-only copy of one source: its root and the commit it is at.
fn open(
    source: &CatalogSource,
    git_ref: Option<&str>,
    cx: &Context,
    opts: &Options,
) -> Result<(PathBuf, Option<String>, Option<tree::Held>), String> {
    let loc = location_of(source, opts);
    match Where::of(&loc, cx)? {
        Where::Git(url) => {
            tree::checkout(&url, git_ref, cx).map(|c| (c.root, Some(c.commit), Some(c.held)))
        }
        Where::Folder(p) => Ok((p, None, None)),
    }
}

/// Whether the bytes at `rel` have the shape of `kind`, for the kinds a shape tells apart.
fn kind_fits(root: &Path, rel: &str, kind: ItemKind) -> bool {
    let p = root.join(rel);
    match kind {
        ItemKind::Skill => p.join("SKILL.md").is_file(),
        ItemKind::Plugin => p.join(".claude-plugin").join("plugin.json").is_file(),
        ItemKind::Folder => p.is_dir(),
        _ => true,
    }
}

/// Reads every copied item (each once, whichever personas use it) and checks it. Sources are read
/// one at a time; one that fails marks its own items and never stops the rest.
pub fn index(catalog: &Catalog, cx: &Context, opts: &Options, at: At) -> Index {
    let copied = catalog.copied_items();
    let mut by_source: BTreeMap<&str, Vec<(&super::PersonaItem, &Vec<String>)>> = BTreeMap::new();
    for (i, personas) in copied.values() {
        by_source.entry(&i.source).or_default().push((i, personas));
    }
    let mut items = Vec::new();
    for (sid, list) in by_source {
        let report =
            |i: &super::PersonaItem, personas: &Vec<String>, verdict: Verdict| ItemReport {
                source: i.source.clone(),
                path: i.path.clone(),
                name: i.name.clone(),
                kind: i.kind,
                offer: i.offer,
                personas: personas.clone(),
                declared: i.licence.clone(),
                detected: None,
                commit: None,
                hash: None,
                verdict,
            };
        let Some(source) = catalog.source(sid) else {
            for (i, p) in list {
                let message = format!("no source {sid} in sources.json");
                items.push(report(i, p, Verdict::SourceFailed { message }));
            }
            continue;
        };
        let pinned = catalog
            .lock
            .entries
            .iter()
            .find(|e| e.item.source == sid)
            .and_then(|e| e.commit.clone());
        let want = match (at, &pinned) {
            (At::Pinned, Some(c)) => Some(c.as_str()),
            _ => source.git_ref.as_deref(),
        };
        let (root, commit, _held) = match open(source, want, cx, opts) {
            Ok(x) => x,
            Err(message) => {
                for (i, p) in list {
                    let message = format!("{}: {message}", source.location);
                    items.push(report(i, p, Verdict::SourceFailed { message }));
                }
                continue;
            }
        };
        for (i, personas) in list {
            let mut r = report(i, personas, Verdict::Ok);
            r.commit.clone_from(&commit);
            r.verdict = check_item(catalog, i, &root, at, commit.as_deref(), &mut r);
            items.push(r);
        }
    }
    items.sort_by(|a, b| (&a.source, &a.path).cmp(&(&b.source, &b.path)));
    Index { items }
}

fn check_item(
    catalog: &Catalog,
    i: &super::PersonaItem,
    root: &Path,
    at: At,
    commit: Option<&str>,
    r: &mut ItemReport,
) -> Verdict {
    let Some(rel) = tree::safe_rel(&i.path) else {
        return Verdict::Missing;
    };
    if std::fs::symlink_metadata(root.join(&rel)).is_err() {
        return Verdict::Missing;
    }
    if !kind_fits(root, &i.path, i.kind) {
        return Verdict::WrongKind { expected: i.kind };
    }
    match tree::hash(root, &i.path) {
        Ok(h) => r.hash = Some(h),
        Err(e) => {
            return Verdict::Unreadable {
                message: e.to_string(),
            };
        }
    }
    let found = licence::detect(root, &i.path);
    let spdx = found.spdx.clone();
    r.detected = Some(found);
    if !licence::same(&i.licence, &spdx) {
        return Verdict::LicenceDiffers {
            declared: i.licence.clone(),
            found: spdx,
        };
    }
    let allowed = match i.offer {
        Offer::Bundle => licence::class(&spdx) == licence::Class::Bundle,
        Offer::AddOn => licence::class(&spdx) != licence::Class::Never,
        Offer::Link => true,
    };
    if !allowed {
        return Verdict::LicenceNotAllowed {
            licence: spdx,
            offer: i.offer,
        };
    }
    if at == At::Latest {
        return if commit.is_some() {
            Verdict::Ok
        } else {
            Verdict::SourceFailed {
                message: "not a git repository, so it can't be pinned to a commit".to_owned(),
            }
        };
    }
    let Some(pin) = catalog.pin(&i.source, &i.path) else {
        return Verdict::Unpinned;
    };
    let now = r.hash.clone().unwrap_or_default();
    if pin.hash != now {
        return Verdict::Drift {
            pinned: pin.hash.clone(),
            now,
        };
    }
    if !licence::same(&pin.licence, &spdx) {
        return Verdict::LicenceDiffers {
            declared: pin.licence.clone(),
            found: spdx,
        };
    }
    Verdict::Ok
}

/// What a pin run did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pinned {
    /// The new `catalog.lock`.
    #[serde(skip)]
    pub lock: SourcesLock,
    /// What index time found at each source's branch head.
    pub index: Index,
    /// Items that kept their old pin because their source couldn't be read this time.
    pub kept: Vec<String>,
    /// Items that lost their pin: their licence or bytes no longer pass. They drop out of the
    /// bundles and become discovery links.
    pub dropped: Vec<String>,
}

/// Reads every source at its branch head and pins each item that passes: its commit, content hash
/// and the licence read from its files. `today` is `YYYY-MM-DD` and becomes each entry's date.
///
/// An item that fails loses its pin, so it drops out of the bundles (18a §3, "keeping this list
/// current"). An item whose source can't be reached keeps its old pin, so a network failure never
/// empties the catalog.
pub fn pin(catalog: &Catalog, cx: &Context, opts: &Options, today: &str) -> Result<Pinned, String> {
    if !sy_model::notice::is_date(today) {
        return Err(format!("{today} isn't YYYY-MM-DD"));
    }
    let index = index(catalog, cx, opts, At::Latest);
    let mut lock = SourcesLock::default();
    for (n, s) in catalog.sources.iter().enumerate() {
        lock.sources.push(Source {
            id: s.id.clone(),
            kind: SourceKind::GitRepo,
            location: s.location.clone(),
            git_ref: s.git_ref.clone(),
            enabled: true,
            // A starter source reaches no agent until the persona's own items are switched on
            // (D242; security review LS3).
            muted: true,
            rank: u32::try_from(n + 1).unwrap_or(u32::MAX),
            rank_by_kind: None,
            categories: None,
            items: None,
            listener: None,
            connected: None,
            note: None,
        });
    }
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    for r in &index.items {
        let key = format!("{}/{}", r.source, r.path);
        match &r.verdict {
            Verdict::Ok => lock.entries.push(LockEntry {
                item: ItemRef {
                    source: r.source.clone(),
                    path: r.path.clone(),
                    kind: Some(r.kind),
                    name: Some(r.name.clone()),
                },
                kind: r.kind,
                commit: r.commit.clone(),
                version: None,
                hash: r.hash.clone().unwrap_or_default(),
                licence: r
                    .detected
                    .as_ref()
                    .map_or_else(|| r.declared.clone(), |d| d.spdx.clone()),
                adopted: today.to_owned(),
                mode: Mode::Link,
                path: None,
                combined_from: None,
                change: None,
                state: None,
                since: None,
                archived_to: None,
                detached: None,
                held: None,
                copy_hash: None,
            }),
            Verdict::SourceFailed { .. } => {
                if let Some(old) = catalog.pin(&r.source, &r.path) {
                    lock.entries.push(old.clone());
                    kept.push(key);
                }
            }
            _ => {
                if catalog.pin(&r.source, &r.path).is_some() {
                    dropped.push(key);
                }
            }
        }
    }
    let lock = lock.sorted();
    sy_model::sources::parse(&lock.to_text()).map_err(|e| e.to_string())?;
    Ok(Pinned {
        lock,
        index,
        kept,
        dropped,
    })
}

/// Writes `catalog.lock` into the catalog's folder. The catalog is repository data, not a
/// workspace, so this is a plain file write; a workspace gets its pins only through a proposal.
pub fn write_lock(dir: &Path, lock: &SourcesLock) -> Result<PathBuf, String> {
    let path = dir.join(super::LOCK);
    let text = lock.sorted().to_text();
    sy_model::sources::parse(&text).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}
