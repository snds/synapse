//! The live index: a watcher batch applied to the index, and what changed.
//!
//! A batch of files is read with a targeted update, which follows the full walk's rules. The
//! index walks everything instead when the batch is too big to be worth listing, when the system
//! dropped events, or when a path is a folder or something the index doesn't know (a folder
//! moved or deleted reports only its own path).
//!
//! The service now applies batches through the live parser ([`crate::parser`], Stage L L3.1),
//! which reads folders and moves without walking everything. This stays for callers that want
//! the older rule.

use sy_index::{Index, Report};

/// Above this many paths, a batch walks everything: a refresh that finds nothing new is cheap.
pub const STORM: usize = 500;

/// What one batch did to the index, for the app to refresh what changed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Change {
    /// The paths the batch named.
    pub paths: Vec<String>,
    /// The whole workspace was walked.
    pub full: bool,
    pub report: Report,
}

/// Applies one batch.
pub fn apply(ix: &mut Index, batch: &crate::watch::Batch) -> Result<Change, String> {
    let root = ix.root().to_path_buf();
    let unknown = |rel: &str| {
        let path = root.join(rel);
        match std::fs::metadata(&path) {
            Ok(m) => m.is_dir(),
            Err(_) => !ix.contains(rel).unwrap_or(false),
        }
    };
    let full =
        batch.overflow || batch.paths.len() > STORM || batch.paths.iter().any(|p| unknown(p));
    let report = if full {
        ix.refresh()
    } else {
        let rels: Vec<&str> = batch.paths.iter().map(String::as_str).collect();
        ix.update_paths(&rels)
    }
    .map_err(|e| e.to_string())?;
    Ok(Change {
        paths: batch.paths.iter().cloned().collect(),
        full,
        report,
    })
}
