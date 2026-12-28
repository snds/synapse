//! The usable-parts file: which parts wait for an answer on this device, for the routers to read
//! (`02-shared-references/skill-order-spec.md` in the workspace, "The device's file").
//!
//! - `~/.config/snds-workspace/usable-parts/<key>.json`, one for each workspace.
//! - It is written whole, through a temporary file, when the lock changes or a check runs. An
//!   unchanged one isn't written again.
//! - `copy` is this device's own copy of a part whose files aren't in the workspace.

use std::path::Path;

use serde_json::{Value, json};
use sy_model::sources::SourcesLock;
use sy_source::copies::Copies;
use sy_source::integrate::update::{self, Decide};

use crate::checks::Checks;

/// Every part of every integration, with whether it may be used here.
pub fn parts(lock: &SourcesLock, seen: &Checks, copies: &Copies) -> Vec<Value> {
    let mut out = Vec::new();
    for i in &lock.integrations {
        let last = seen.get(&i.id).and_then(|l| l.found.as_ref());
        let open = last.map_or_else(Vec::new, |c| update::pending(lock, i, c));
        for p in &i.parts {
            let mut all = lock.entries.iter();
            let entry = p
                .kind
                .item()
                .and_then(|_| all.find(|e| e.item.source == p.source && e.item.path == p.path));
            if p.kind.item().is_some() && entry.is_none() {
                continue;
            }
            let mut v = match entry {
                Some(e) => {
                    json!({ "source": p.source, "item": p.path, "hash": e.hash })
                }
                None => json!({ "integration": i.id, "part": p.id }),
            };
            let (commit, version) = match entry {
                Some(e) => (e.commit.as_ref(), e.version.as_ref()),
                None => (p.commit.as_ref(), p.version.as_ref()),
            };
            match (commit, version) {
                (Some(c), _) => v["commit"] = json!(c),
                (None, Some(x)) => v["version"] = json!(x),
                (None, None) => {}
            }
            let why = open.iter().find(|c| c.part == p.id).and_then(|c| c.decide);
            v["usable"] = json!(why.is_none());
            match why {
                Some(Decide::Licence) => v["why"] = json!("licence"),
                Some(Decide::Gone) => v["why"] = json!("gone"),
                None => {}
            }
            if let Some(at) = copies.found(lock, i, p) {
                v["copy"] = json!(at);
            }
            out.push(v);
        }
    }
    out
}

/// Writes the file, unless it already says this.
pub fn write(path: &Path, parts: &[Value], now: &str) -> Result<(), String> {
    let old: Option<Value> = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let same = |v: &Value| v["version"] == 1 && v["parts"] == json!(parts);
    if old.as_ref().is_some_and(same) || (old.is_none() && parts.is_empty()) {
        return Ok(());
    }
    let io = |e: std::io::Error| format!("{}: {e}", path.display());
    let dir = path.parent().ok_or("no folder for the usable-parts file")?;
    std::fs::create_dir_all(dir).map_err(io)?;
    let v = json!({ "version": 1, "written": now, "parts": parts });
    let text = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    // Its own name for each writer, so two at once can't mix.
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, text).map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)
}
