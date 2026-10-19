//! Import B (Stage 3 item 3): every file of a source typed by its dialect's layout map, or
//! excluded with a reason, or named as unknown. Coverage (metric 1) comes from here: the share
//! accounted for (typed or excluded) and the share mapped (typed).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use sy_index::{Coverage, Index};

use crate::dialect::{self, Detected};

#[derive(Debug, Clone, Serialize)]
pub struct Inventory {
    pub dialect: Detected,
    pub coverage: Coverage,
    /// Typed files by node type.
    pub by_type: BTreeMap<String, usize>,
    /// Files no layout rule matched: each one needs a rule or an exclusion.
    pub unknown: Vec<String>,
    /// Links in the folder, which the plan keeps or excludes (they aren't files the index reads).
    pub links: usize,
    /// Typed or excluded, of all files (the gate: 100%).
    pub accounted: f64,
    /// Typed, of all files (the gate for Sean's workspace: at least 99%).
    pub mapped: f64,
}

/// The inventory of `root` in the named dialect, or the one it's detected to be.
pub fn inventory(root: &Path, dialect_name: Option<&str>) -> Result<Inventory, String> {
    let detected = match dialect_name {
        Some(d) => Detected {
            dialect: d.to_owned(),
            evidence: vec!["named".to_owned()],
        },
        None => dialect::detect(root),
    };
    let layout = dialect::layout(&detected.dialect)?;
    let mut ix = Index::open_in_memory(root, layout).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    let coverage = ix.coverage().map_err(|e| e.to_string())?;
    let mut by_type = BTreeMap::new();
    let mut unknown = Vec::new();
    for f in ix.files().map_err(|e| e.to_string())? {
        match f.class.as_str() {
            "typed" => *by_type.entry(f.node_type.unwrap_or_default()).or_insert(0) += 1,
            "unknown" => unknown.push(f.path),
            _ => {}
        }
    }
    let links = crate::folder_files(root)
        .iter()
        .filter(|rel| {
            std::fs::symlink_metadata(root.join(rel)).is_ok_and(|m| m.file_type().is_symlink())
        })
        .count();
    let share = |n: usize| {
        if coverage.files == 0 {
            1.0
        } else {
            n as f64 / coverage.files as f64
        }
    };
    Ok(Inventory {
        accounted: share(coverage.typed + coverage.excluded),
        mapped: share(coverage.typed),
        dialect: detected,
        coverage,
        by_type,
        unknown,
        links,
    })
}
