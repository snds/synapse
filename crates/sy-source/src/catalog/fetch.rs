//! Copying one catalog item at its pinned commit (Stage L item L6.7; plan 18 §7.2 steps 5–6;
//! security review LS20).
//!
//! The preview and the write need each copied item's files exactly as `catalog.lock` pins them.
//! [`files`] gets them through the git connector, the same way an adopt does:
//!
//! - **At the pinned commit.** The source is read as a `git-repo` at the commit itself, so the
//!   checkout lives in the cache under its own folder. A commit never changes, so once that folder
//!   holds it, later reads need no network ([`crate::tree::checkout`] skips the fetch).
//! - **Checked against the pin.** The copy's content hash must equal the pinned hash, and the
//!   checkout's commit the pinned commit. Anything else is refused, with the reason.
//! - **Text only.** Every file must be UTF-8 text, since Create writes text. An item with a binary
//!   file is refused; the caller links it instead.
//!
//! Nothing here writes the workspace: the copy goes into a scratch folder that is removed after
//! its files are read.

use std::path::Path;

use sy_model::sources::{ItemKind, Source, SourceKind};

use super::bundle::Provenance;
use crate::{Context, Item};

/// One file of a copied item, by its path inside the item (`/`-separated; empty for an item that
/// is a single file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedFile {
    pub path: String,
    pub text: String,
}

/// The item's files at its pinned commit, read through the git connector into the cache.
pub fn files(
    p: &Provenance,
    kind: ItemKind,
    name: &str,
    cx: &Context,
) -> Result<Vec<CopiedFile>, String> {
    let source = Source {
        id: p.source.clone(),
        kind: SourceKind::GitRepo,
        location: p.location.clone(),
        git_ref: Some(p.commit.clone()),
        enabled: true,
        muted: true,
        rank: 1,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    };
    let mut item = Item::new(p.path.clone(), kind, name);
    item.hash = Some(p.hash.clone());
    let scratch = tempfile::tempdir().map_err(|e| format!("can't make a scratch folder: {e}"))?;
    let got = crate::fetch(&source, &item, cx, scratch.path()).map_err(|e| {
        // The hash check's own words say to list the source again; for a pin, the pin is stale.
        if e.message.contains("changed since it was listed") {
            format!("{} changed since it was pinned", p.path)
        } else {
            e.message
        }
    })?;
    if got.commit.as_deref() != Some(p.commit.as_str()) {
        return Err(format!(
            "read at {}, not the pinned commit {}",
            got.commit.as_deref().unwrap_or("no commit"),
            p.commit
        ));
    }
    let mut out = Vec::new();
    if got.path.is_file() {
        out.push(CopiedFile {
            path: String::new(),
            text: text_of(&got.path, &p.path)?,
        });
    } else {
        walk(&got.path, "", &mut out)?;
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    if out.is_empty() {
        return Err(format!("{} holds no files", p.path));
    }
    Ok(out)
}

fn text_of(file: &Path, shown: &str) -> Result<String, String> {
    let bytes = sy_model::text::read_capped(file).map_err(|e| format!("{shown}: {e}"))?;
    String::from_utf8(bytes).map_err(|_| format!("{shown} isn't text"))
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<CopiedFile>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for e in entries {
        let e = e.map_err(|e| e.to_string())?;
        let name = e.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let t = e.file_type().map_err(|e| e.to_string())?;
        if t.is_dir() {
            walk(&e.path(), &rel, out)?;
        } else {
            out.push(CopiedFile {
                text: text_of(&e.path(), &rel)?,
                path: rel,
            });
        }
    }
    Ok(())
}
