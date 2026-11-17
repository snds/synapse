//! Route files (Stage L item L3.4): every routed item's direction, written into one generated file
//! per folder (`_directions.json`, `directions.schema.json`), so any surface can follow them with
//! no Synapse running.
//!
//! - **Where they live.** An item's direction is in the route file of the folder that holds it,
//!   beside that folder's `_summaries.json`: never inside the item, so writing it never changes the
//!   item's own hash.
//! - **Written only through proposals** ([`propose`]), compare and swap with exact undo. A
//!   direction whose steps haven't changed is kept as it is, `generated` time included, so a second
//!   run proposes nothing.
//! - **Checked by hash** ([`verify`], the `directions.stale` check, X8). Every step's hash is
//!   compared with its path's hash on disk. A step whose file moved, went or changed makes its
//!   direction stale at the next check, with no regeneration in between.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sy_write::{Change, Proposal};

use super::{Direction, Directory, Inputs, Target, hash_of};

/// A folder's route file name.
pub const FILE: &str = "_directions.json";

/// One folder's route file (`directions.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RouteFile {
    /// The folder, relative to the workspace root; `.` for the root.
    pub folder: String,
    /// One per routed item in the folder, by the item's path.
    pub directions: Vec<Direction>,
}

fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(".", |(p, _)| p)
}

/// The route file of `folder`, as a workspace path.
pub fn file_of(folder: &str) -> String {
    if folder == "." {
        FILE.to_owned()
    } else {
        format!("{folder}/{FILE}")
    }
}

/// The folder a route file belongs to, when `rel` is one.
pub fn folder_of_file(rel: &str) -> Option<&str> {
    (rel.rsplit('/').next() == Some(FILE)).then(|| parent(rel))
}

/// Reads a folder's route file: none when there isn't one.
pub fn read(root: &Path, folder: &str) -> Result<Option<RouteFile>, String> {
    let rel = file_of(folder);
    let path = sy_write::proposal::inside(root, &rel).map_err(|e| e.to_string())?;
    let bytes = match sy_model::text::read_capped(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{rel}: {e}")),
    };
    let file: RouteFile = std::str::from_utf8(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(t).map_err(|e| e.to_string()))
        .map_err(|e| format!("{rel} doesn't read: {e}"))?;
    if file.folder != folder {
        return Err(format!(
            "{rel} says it is for the folder {:?}, not {folder:?}",
            file.folder
        ));
    }
    Ok(Some(file))
}

/// The text a route file is written as: two-space JSON and a final line break.
pub fn to_text(file: &RouteFile) -> String {
    let mut s = serde_json::to_string_pretty(file).unwrap_or_default();
    s.push('\n');
    s
}

/// Every routed item's direction, grouped by the folder whose route file holds it.
pub fn wanted(inputs: Inputs, now: &str) -> BTreeMap<String, Vec<Direction>> {
    let d = Directory::new(inputs);
    let mut out: BTreeMap<String, Vec<Direction>> = BTreeMap::new();
    for t in d.routed() {
        let path = match &t {
            Target::Item(i) => i.path.clone(),
            Target::Project(p) => p.folder.clone(),
            Target::File(f) => f.clone(),
        };
        let made = d.direction(&t, now).direction;
        if made.steps.is_empty() {
            continue;
        }
        out.entry(parent(&path).to_owned()).or_default().push(made);
    }
    out
}

/// A proposal that brings the route files of `only` (every folder when none) up to date: each
/// routed item's direction made again from where its files are now, unchanged ones kept as they
/// are, and the route file of a folder with no routed item left removed. None when nothing would
/// change. `files` is the workspace's file list (`Index::paths`), where leftover route files are
/// found.
pub fn propose(
    inputs: Inputs,
    files: &[String],
    only: Option<&[String]>,
    now: &str,
) -> Result<Option<Proposal>, String> {
    let root = inputs.root.to_path_buf();
    let want = wanted(inputs, now);
    let mut names: BTreeSet<String> = want.keys().cloned().collect();
    names.extend(
        files
            .iter()
            .filter_map(|f| folder_of_file(f))
            .map(str::to_owned),
    );
    if let Some(only) = only {
        names.retain(|n| only.contains(n));
    }
    let mut changes = Vec::new();
    for n in &names {
        changes.extend(change_for(
            &root,
            n,
            want.get(n).map_or(&[][..], Vec::as_slice),
        )?);
    }
    if changes.is_empty() {
        return Ok(None);
    }
    let title = if changes.len() == 1 {
        format!(
            "Refresh the directions in {}",
            folder_of_file(&changes[0].path).unwrap_or(".")
        )
    } else {
        format!("Refresh the directions in {} folders", changes.len())
    };
    Ok(Some(Proposal {
        title,
        why: "Where an agent should read, in order, for each skill, tool and project, with each step's hash so a moved or changed file fails the check (directions.stale). Made again from the files as they are now; directions whose steps didn't change are kept as they are.".to_owned(),
        changes,
    }))
}

fn change_for(root: &Path, folder: &str, made: &[Direction]) -> Result<Option<Change>, String> {
    let rel = file_of(folder);
    let path = sy_write::proposal::inside(root, &rel).map_err(|e| e.to_string())?;
    let before = match sy_model::text::read_capped(&path) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{rel}: {e}")),
    };
    if made.is_empty() {
        return Ok(before.map(|b| Change::remove(&rel, b)));
    }
    // A file that doesn't read is written again from scratch; the diff shows what goes.
    let existing = read(root, folder).ok().flatten();
    let old: BTreeMap<&str, &Direction> = existing
        .as_ref()
        .map(|f| {
            f.directions
                .iter()
                .map(|d| (d.item.path.as_str(), d))
                .collect()
        })
        .unwrap_or_default();
    let directions = made
        .iter()
        .map(|d| match old.get(d.item.path.as_str()) {
            Some(o) if o.item == d.item && o.steps == d.steps => (*o).clone(),
            _ => d.clone(),
        })
        .collect();
    let wanted = RouteFile {
        folder: folder.to_owned(),
        directions,
    };
    if existing.as_ref() == Some(&wanted) {
        return Ok(None);
    }
    Ok(Some(Change::new(
        &rel,
        before.unwrap_or_default(),
        to_text(&wanted).into_bytes(),
    )))
}

/// Why a step no longer leads where it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "StepFault")]
pub enum Fault {
    /// Nothing is at its path now: the file moved or went.
    Gone,
    /// Something is there, but its hash differs.
    Changed,
}

/// One step that fails its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StaleStep {
    pub path: String,
    pub fault: Fault,
    /// The hash the direction recorded.
    pub recorded: String,
    /// The path's hash now, when something is there.
    pub current: Option<String>,
}

/// A direction with at least one stale step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StaleDirection {
    /// The route file it is in.
    pub file: String,
    /// The item it is for.
    pub item: String,
    pub steps: Vec<StaleStep>,
}

/// Every route file checked against the workspace now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "DirectionsCheck")]
pub struct Verified {
    /// The route files read.
    pub files: Vec<String>,
    pub directions: usize,
    pub steps: usize,
    pub stale: Vec<StaleDirection>,
    /// Route files that don't read; every direction in one counts as untrusted.
    pub problems: Vec<Unread>,
}

/// A route file that doesn't read, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Unread {
    pub file: String,
    pub why: String,
}

impl Verified {
    /// The check: true when a direction would send an agent somewhere that moved or changed, or a
    /// route file doesn't read.
    pub fn fails(&self) -> bool {
        !self.stale.is_empty() || !self.problems.is_empty()
    }
}

/// Checks every route file in `files` (the workspace's file list from one parse): each step's hash
/// against its path's hash on disk. A file that moved since its direction was made fails here,
/// before any regeneration (X8).
pub fn verify(root: &Path, files: &[String]) -> Verified {
    let mut v = Verified::default();
    let mut hashes: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut folders: Vec<&str> = files.iter().filter_map(|f| folder_of_file(f)).collect();
    folders.sort_unstable();
    folders.dedup();
    for folder in folders {
        let file = match read(root, folder) {
            Ok(Some(f)) => f,
            Ok(None) => continue,
            Err(why) => {
                v.problems.push(Unread {
                    file: file_of(folder),
                    why,
                });
                continue;
            }
        };
        let rel = file_of(folder);
        v.files.push(rel.clone());
        for d in &file.directions {
            v.directions += 1;
            let mut stale = Vec::new();
            for s in &d.steps {
                v.steps += 1;
                let now = hashes
                    .entry(s.path.clone())
                    .or_insert_with(|| hash_of(root, &s.path))
                    .clone();
                match now {
                    Some(h) if h == s.hash => {}
                    Some(h) => stale.push(StaleStep {
                        path: s.path.clone(),
                        fault: Fault::Changed,
                        recorded: s.hash.clone(),
                        current: Some(h),
                    }),
                    None => stale.push(StaleStep {
                        path: s.path.clone(),
                        fault: Fault::Gone,
                        recorded: s.hash.clone(),
                        current: None,
                    }),
                }
            }
            if !stale.is_empty() {
                v.stale.push(StaleDirection {
                    file: rel.clone(),
                    item: d.item.path.clone(),
                    steps: stale,
                });
            }
        }
    }
    v
}
