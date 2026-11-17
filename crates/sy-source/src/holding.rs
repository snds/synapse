//! The holding area (Stage L item L6.9; plan 18 §7.4, D242, D243): an imported workspace,
//! connected as a quarantined source.
//!
//! - **It is a read-only snapshot** (`sy import snapshot`), never the original folder, and never
//!   inside the workspace. A holding area whose location is the workspace, or a folder in it, is
//!   refused.
//! - **It lists like a workspace.** Its files are classified by its own dialect (layered, PARA,
//!   Zettelkasten or neutral), with the same rules the workspace adapter uses, so a skill folder is
//!   one item and a note is one item.
//! - **Its pin is the snapshot's.** The manifest beside the snapshot (`<snapshot>.snapshot.json`)
//!   gives the commit it was exported at; a folder without git is pinned by the day it was taken
//!   (`snapshot 2026-11-16`). That is the provenance every promoted item carries in
//!   `sources.lock`.
//! - **It is never listened to** (L2.3) and nothing is adopted from it one by one by accident:
//!   the import promotes from it in batches, each item through the adopt gate
//!   (`sy_plan::holding`).

use std::path::{Path, PathBuf};

use sy_model::sources::Source;

use crate::tree::local_path;
use crate::workspace::Workspace;
use crate::{Connector, Context, Error, Fetched, Item, Listing};

pub struct Holding;

const FORMAT: &str = "holding-area";

/// The pin a snapshot gives: its commit, or `snapshot <day taken>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Pin {
    pub commit: Option<String>,
    pub version: Option<String>,
}

/// The snapshot's manifest, `<snapshot>.snapshot.json` (written by `sy import snapshot`).
pub fn manifest_path(snapshot: &Path) -> PathBuf {
    let name = snapshot
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    snapshot.with_file_name(format!("{name}.snapshot.json"))
}

/// What the manifest beside a snapshot pins it to. With no manifest there is nothing to pin by,
/// and the adopt gate stops.
pub fn pin(snapshot: &Path) -> Pin {
    let Ok(text) = std::fs::read_to_string(manifest_path(snapshot)) else {
        return Pin::default();
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Pin::default();
    };
    let s = |k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    match s("commit") {
        Some(c) => Pin {
            commit: Some(c),
            version: None,
        },
        None => Pin {
            commit: None,
            version: s("taken").map(|t| format!("snapshot {}", &t[..t.len().min(10)])),
        },
    }
}

/// The snapshot folder a holding area reads, checked to be outside the workspace.
pub fn root(source: &Source, cx: &Context) -> Result<PathBuf, Error> {
    let r = local_path(&source.location, cx);
    if !r.is_dir() {
        return Err(Error::new(
            FORMAT,
            format!("the holding area {} isn't a folder", r.display()),
        ));
    }
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if canon(&r).starts_with(canon(&cx.workspace)) {
        return Err(Error::new(
            FORMAT,
            "a holding area is a snapshot outside the workspace; this one is inside it",
        ));
    }
    Ok(r)
}

type Listed = std::collections::HashMap<(PathBuf, Pin), Listing>;

fn cache() -> &'static std::sync::Mutex<Listed> {
    static C: std::sync::OnceLock<std::sync::Mutex<Listed>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

impl Connector for Holding {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error> {
        let r = root(source, cx)?;
        let p = pin(&r);
        // A snapshot never changes, so its listing is read once per pin: a batch's gates each
        // list the holding area, and a seasoned workspace has hundreds of items.
        let key = (r.clone(), p.clone());
        if let Some(l) = cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
            return Ok(Listing {
                source: source.id.clone(),
                ..l
            });
        }
        let mut l = Workspace
            .list(source, cx)
            .map_err(|e| Error::new(FORMAT, e.message))?;
        l.format = FORMAT;
        l.commit = p.commit;
        l.version = p.version;
        if key.1 != Pin::default()
            && let Ok(mut c) = cache().lock()
        {
            c.insert(key, l.clone());
        }
        Ok(l)
    }

    fn fetch(
        &self,
        source: &Source,
        item: &Item,
        cx: &Context,
        dest: &Path,
    ) -> Result<Fetched, Error> {
        let r = root(source, cx)?;
        let mut f = Workspace
            .fetch(source, item, cx, dest)
            .map_err(|e| Error::new(FORMAT, e.message))?;
        let p = pin(&r);
        f.commit = p.commit;
        f.version = p.version;
        Ok(f)
    }
}
