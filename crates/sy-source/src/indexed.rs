//! Connector listings into the one index (Stage L item L3.2; plan 18 §5.1).
//!
//! The index (`sy_index::items`) holds every source's items. The workspace's are kept current by
//! the watcher; every other source's by its listings. This module is the second half: it lists
//! sources through their connectors and stores each listing in the index.
//!
//! - [`refresh`] applies the lock, then lists the sources asked for. A source that fails keeps its
//!   last listing in the index, with the error. The workspace is the watcher's, so it is never
//!   listed here; the index works it out from its own files.
//! - [`local_folders`] names the sources read in place on this machine (a local folder that isn't
//!   a repository, or a local skills.sh lock or `apm.yml`), so a watcher can re-list them when they
//!   change. Sources read through a checkout in the cache, or over the network, change only when
//!   listed again, which is the listener's schedule (L2.3).

use std::path::PathBuf;

use sy_index::Index;
use sy_index::items::{ItemsChange, ListedItem, SourceListing};
use sy_model::sources::{SourceKind, SourcesLock};

use crate::tree::{self, Where};
use crate::{Context, Item, Listing};

/// A connector's item as the index stores it.
pub fn to_listed(i: &Item) -> ListedItem {
    ListedItem {
        path: i.path.clone(),
        kind: i.kind,
        name: i.name.clone(),
        description: i.description.clone(),
        hash: i.hash.clone(),
        plugin: i.plugin.clone(),
        category: i.category.clone(),
        version: i.version.clone(),
        dir: i.dir.clone(),
    }
}

/// A connector's listing as the index stores it.
pub fn to_index(l: &Listing) -> SourceListing {
    SourceListing {
        source: l.source.clone(),
        format: l.format.to_owned(),
        commit: l.commit.clone(),
        version: l.version.clone(),
        items: l.items.iter().map(to_listed).collect(),
        notes: l.notes.clone(),
    }
}

/// What listing one source into the index did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refreshed {
    pub source: String,
    /// The items it changed, or why the source couldn't be listed (its last listing stays).
    pub result: Result<ItemsChange, String>,
}

/// Applies `lock` to the index, then lists each source it names (every source but the workspace
/// when `only` is none) and stores each listing. One source's failure never stops another's.
pub fn refresh(
    ix: &mut Index,
    lock: &SourcesLock,
    cx: &Context,
    only: Option<&[&str]>,
) -> Result<Vec<Refreshed>, String> {
    ix.set_lock(lock).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for s in lock.sorted().sources {
        if s.kind == SourceKind::Workspace || only.is_some_and(|o| !o.contains(&s.id.as_str())) {
            continue;
        }
        let result = match crate::list(&s, cx) {
            Ok(l) => ix.put_listing(&to_index(&l)).map_err(|e| e.to_string()),
            Err(e) => {
                let msg = e.to_string();
                ix.listing_failed(&s.id, &msg).map_err(|e| e.to_string())?;
                Err(msg)
            }
        };
        out.push(Refreshed {
            source: s.id.clone(),
            result,
        });
    }
    Ok(out)
}

/// The enabled sources read in place on this machine, each with the folder to watch: a local
/// folder that isn't a repository, or the folder holding a local skills.sh lock or `apm.yml`.
/// The workspace is left out; it has its own watcher.
pub fn local_folders(lock: &SourcesLock, cx: &Context) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for s in lock.sorted().sources.iter().filter(|s| s.enabled) {
        let folder = match s.kind {
            SourceKind::GitRepo | SourceKind::PluginMarketplace => {
                match Where::of(&s.location, cx) {
                    Ok(Where::Folder(p)) => Some(p),
                    _ => None,
                }
            }
            SourceKind::SkillIndex | SourceKind::PackageManifest => {
                let p = tree::local_path(&s.location, cx);
                if s.location.starts_with("https://") {
                    None
                } else if p.is_file() {
                    p.parent().map(PathBuf::from)
                } else if p.is_dir() {
                    Some(p)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(f) = folder {
            out.push((s.id.clone(), f));
        }
    }
    out
}
