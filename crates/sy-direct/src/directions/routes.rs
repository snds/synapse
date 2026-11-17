//! Route files (Stage L item L3.4): every routed item's direction, written into one small
//! generated file per item (`directions.schema.json`), so any surface can follow it with no
//! Synapse running.
//!
//! - **Where they live.** An item's route file is `_directions/<item path>.json` at the workspace
//!   root: the skill `03-skills/color` has `_directions/03-skills/color.json`. It is never inside
//!   the item (or any item), so writing it never changes an item's hash, nested skills included.
//! - **Cheap to read for one item.** A route file holds one direction and the L0/L1 text its
//!   summary steps read, so an agent reads one small file and then the files it names in full: no
//!   folder-wide file, no `_summaries.json`. In a folder of 300 skills that is what keeps it
//!   cheaper than today's registry (`docs/model/routing-directions.md`).
//! - **Written only through proposals** ([`propose`]), compare and swap with exact undo. A
//!   direction whose steps and summaries haven't changed is kept as it is, `generated` time
//!   included, so a second run proposes nothing.
//! - **Checked by hash** ([`verify`], the `directions.stale` check, X8). Every step's hash is
//!   compared with its path's hash on disk. A step whose file moved, went or changed makes its
//!   direction stale at the next check, with no regeneration in between.
//! - **The first shape,** one `_directions.json` per folder holding every direction in it, is
//!   still checked by [`verify`] and removed by the next [`propose`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sy_write::{Change, Proposal};

use super::{Direction, Directory, Inputs, hash_of, target_path};

/// The folder at the workspace root that holds the route files.
pub const DIR: &str = "_directions";

/// The first shape's file name: one per folder (L3.4 before the per-item files). Only read, to
/// check it and to remove it.
pub const FOLDER_FILE: &str = "_directions.json";

/// One item's route file (`directions.schema.json`): its direction and the summaries its L0 and
/// L1 steps read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RouteFile {
    pub direction: Direction,
    /// The text each L0 or L1 step reads, by its path, so the agent needs no summaries file.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub summaries: BTreeMap<String, String>,
}

/// The first shape: one folder's directions in one file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderFile {
    folder: String,
    directions: Vec<Direction>,
}

fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(".", |(p, _)| p)
}

/// The route file of the item at `item` (a workspace path), as a workspace path.
pub fn file_of(item: &str) -> String {
    format!("{DIR}/{item}.json")
}

/// The item a route file is for, when `rel` is one.
pub fn item_of_file(rel: &str) -> Option<&str> {
    rel.strip_prefix(DIR)?
        .strip_prefix('/')?
        .strip_suffix(".json")
        .filter(|i| !i.is_empty())
}

/// The folder a first-shape route file (`<folder>/_directions.json`) belongs to, when `rel` is
/// one.
pub fn folder_of_file(rel: &str) -> Option<&str> {
    (rel.rsplit('/').next() == Some(FOLDER_FILE)).then(|| parent(rel))
}

fn read_bytes(root: &Path, rel: &str) -> Result<Option<Vec<u8>>, String> {
    let path = sy_write::proposal::inside(root, rel).map_err(|e| e.to_string())?;
    match sy_model::text::read_capped(&path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{rel}: {e}")),
    }
}

fn parse<T: serde::de::DeserializeOwned>(rel: &str, bytes: &[u8]) -> Result<T, String> {
    std::str::from_utf8(bytes)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(t).map_err(|e| e.to_string()))
        .map_err(|e| format!("{rel} doesn't read: {e}"))
}

/// Reads an item's route file: none when there isn't one.
pub fn read(root: &Path, item: &str) -> Result<Option<RouteFile>, String> {
    let rel = file_of(item);
    let Some(bytes) = read_bytes(root, &rel)? else {
        return Ok(None);
    };
    let file: RouteFile = parse(&rel, &bytes)?;
    if file.direction.item.path != item {
        return Err(format!(
            "{rel} says it is for {:?}, not {item:?}",
            file.direction.item.path
        ));
    }
    Ok(Some(file))
}

/// Reads a first-shape route file's directions: none when there isn't one.
fn read_folder(root: &Path, folder: &str) -> Result<Option<Vec<Direction>>, String> {
    let rel = if folder == "." {
        FOLDER_FILE.to_owned()
    } else {
        format!("{folder}/{FOLDER_FILE}")
    };
    let Some(bytes) = read_bytes(root, &rel)? else {
        return Ok(None);
    };
    let file: FolderFile = parse(&rel, &bytes)?;
    if file.folder != folder {
        return Err(format!(
            "{rel} says it is for the folder {:?}, not {folder:?}",
            file.folder
        ));
    }
    Ok(Some(file.directions))
}

/// The text a route file is written as: compact JSON on one line and a final line break, since
/// it is read by agents, whose cost is its size.
pub fn to_text(file: &RouteFile) -> String {
    let mut s = serde_json::to_string(file).unwrap_or_default();
    s.push('\n');
    s
}

/// Every routed item's route file as it would be made now, by the item's path.
pub fn wanted(inputs: Inputs, now: &str) -> BTreeMap<String, RouteFile> {
    let d = Directory::new(inputs);
    let mut out = BTreeMap::new();
    for t in d.routed() {
        if target_path(&t).starts_with(&format!("{DIR}/")) {
            continue; // never a route file's own route
        }
        let made = d.direction(&t, now);
        if made.direction.steps.is_empty() {
            continue;
        }
        out.insert(
            target_path(&t).to_owned(),
            RouteFile {
                direction: made.direction,
                summaries: made.summaries,
            },
        );
    }
    out
}

/// A proposal that brings the route files of the items in `only` (folders; every folder when
/// none) up to date: each routed item's direction made again from where its files are now,
/// unchanged ones kept as they are, the route file of an item no longer routed removed, and any
/// first-shape `_directions.json` removed. None when nothing would change. `files` is the
/// workspace's file list (`Index::paths`), where leftover route files are found.
pub fn propose(
    inputs: Inputs,
    files: &[String],
    only: Option<&[String]>,
    now: &str,
) -> Result<Option<Proposal>, String> {
    let root = inputs.root.to_path_buf();
    let want = wanted(inputs, now);
    let mut items: BTreeSet<String> = want.keys().cloned().collect();
    items.extend(
        files
            .iter()
            .filter_map(|f| item_of_file(f))
            .map(str::to_owned),
    );
    let mut old: BTreeSet<&str> = files.iter().filter_map(|f| folder_of_file(f)).collect();
    if let Some(only) = only {
        items.retain(|i| only.iter().any(|o| o == parent(i)));
        old.retain(|f| only.iter().any(|o| o == f));
    }
    let mut changes = Vec::new();
    for i in &items {
        changes.extend(change_for(&root, i, want.get(i))?);
    }
    for f in old {
        let rel = if f == "." {
            FOLDER_FILE.to_owned()
        } else {
            format!("{f}/{FOLDER_FILE}")
        };
        if let Some(b) = read_bytes(&root, &rel)? {
            changes.push(Change::remove(&rel, b));
        }
    }
    if changes.is_empty() {
        return Ok(None);
    }
    let title = if changes.len() == 1 {
        let c = &changes[0].path;
        format!(
            "Refresh the directions for {}",
            item_of_file(c).or_else(|| folder_of_file(c)).unwrap_or(c)
        )
    } else {
        format!("Refresh the directions for {} items", changes.len())
    };
    Ok(Some(Proposal {
        title,
        why: "Where an agent should read, in order, for each skill, tool and project, with each step's hash so a moved or changed file fails the check (directions.stale). One small route file per item, made again from the files as they are now; directions whose steps didn't change are kept as they are.".to_owned(),
        changes,
    }))
}

fn change_for(root: &Path, item: &str, made: Option<&RouteFile>) -> Result<Option<Change>, String> {
    let rel = file_of(item);
    let before = read_bytes(root, &rel)?;
    let Some(made) = made else {
        return Ok(before.map(|b| Change::remove(&rel, b)));
    };
    // A file that doesn't read is written again from scratch; the diff shows what goes.
    let existing = read(root, item).ok().flatten();
    let wanted = match &existing {
        Some(o)
            if o.direction.item == made.direction.item
                && o.direction.steps == made.direction.steps
                && o.summaries == made.summaries =>
        {
            o.clone()
        }
        _ => made.clone(),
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

/// Every route file in `files` (one parse's file list) that reads, by its path: the per-item
/// ones and any first-shape ones. Those that don't read are in the second list.
pub fn read_all(root: &Path, files: &[String]) -> (Vec<(String, Vec<Direction>)>, Vec<Unread>) {
    let mut read_ok = Vec::new();
    let mut problems = Vec::new();
    let mut rels: Vec<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|f| item_of_file(f).is_some() || folder_of_file(f).is_some())
        .collect();
    rels.sort_unstable();
    rels.dedup();
    for rel in rels {
        let got = if let Some(item) = item_of_file(rel) {
            read(root, item).map(|f| f.map(|f| vec![f.direction]))
        } else {
            read_folder(root, folder_of_file(rel).unwrap_or("."))
        };
        match got {
            Ok(Some(ds)) => read_ok.push((rel.to_owned(), ds)),
            Ok(None) => {}
            Err(why) => problems.push(Unread {
                file: rel.to_owned(),
                why,
            }),
        }
    }
    (read_ok, problems)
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
    let (read_ok, problems) = read_all(root, files);
    let mut v = Verified {
        problems,
        ..Verified::default()
    };
    let mut hashes: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (rel, directions) in read_ok {
        for d in &directions {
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
        v.files.push(rel);
    }
    v
}
