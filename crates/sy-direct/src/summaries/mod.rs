//! Tiered summaries (Stage L item L3.3; plan 18 §5.2; D235, D250): an **L0** line and an **L1**
//! overview for every workspace item, and for every folder that holds one, in one generated file
//! per folder (`summary.schema.json`).
//!
//! - **Where they live.** A folder's summaries are in [`FILE`] inside it. Each item is summarised
//!   in its parent folder's file, under its name in that folder; the folder itself is the entry `.`.
//!   A skill is a folder, so it is summarised in the folder that holds it, never inside itself
//!   (writing inside it would change its own hash).
//! - **Each summary carries its source's hash** (`source_hash`): the item's content hash from the
//!   one index (the same hash `sources.lock` pins and directions' steps carry). A folder's hash is
//!   the hash of its sorted listing of item names and hashes ([`folder_hash`]).
//! - **Regenerated only when the hash moves.** [`propose`] keeps every entry whose hash still
//!   matches, word for word, and drafts only the stale and the missing ones. A folder whose file
//!   would not change gives no change at all.
//! - **Stale is detectable.** [`survey`] reads each folder's file against the index and marks
//!   every entry fresh, stale (its hash no longer matches), missing (an item with no summary) or
//!   orphan (a summary of an item that is gone). [`Survey::fails`] is the check.
//! - **Every write is a proposal** through `sy-write`: compare and swap, exact undo.
//! - **Two ways to write the words.** [`draft`] writes them deterministically from frontmatter,
//!   headings and the first paragraph. [`agent`] asks the person's agent through the bridge for
//!   better ones, and turns its answer into the same kind of proposal.
//!
//! Reference: `docs/model/summaries.md`.

pub mod agent;
pub mod draft;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sy_index::IndexItem;
use sy_model::sources::{ItemKind, SourceKind};
use sy_write::{Change, Proposal};

/// A folder's summaries file name.
pub const FILE: &str = "_summaries.json";
/// The longest L0 line, in characters (`summary.schema.json`).
pub const L0_MAX: usize = 200;
/// The longest L1 overview, in characters.
pub const L1_MAX: usize = 1200;
/// The entry that summarises the folder itself.
pub const SELF: &str = ".";

/// One folder's summaries file (`summary.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SummaryFile {
    /// The folder, relative to the workspace root; `.` for the root.
    pub folder: String,
    pub summaries: Vec<SummaryEntry>,
}

/// One item's summaries, with the hash of the source they were written from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SummaryEntry {
    /// The item, relative to the folder; `.` for the folder itself.
    pub item: String,
    /// One line an agent reads first.
    pub l0: String,
    /// A short paragraph.
    pub l1: String,
    /// `sha256:` and 64 hex characters.
    pub source_hash: String,
    /// When it was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<String>,
}

impl SummaryEntry {
    /// Why the entry breaks the schema's rules, if it does.
    pub fn problem(&self) -> Option<String> {
        let n0 = self.l0.chars().count();
        let n1 = self.l1.chars().count();
        if self.item.is_empty() || self.item.contains('/') && self.item != SELF {
            Some(format!("{:?} isn't an item name in its folder", self.item))
        } else if self.l0.trim().is_empty() || self.l0.contains(['\n', '\r']) || n0 > L0_MAX {
            Some(format!(
                "{}: L0 must be one line of 1 to {L0_MAX} characters",
                self.item
            ))
        } else if self.l1.trim().is_empty() || n1 > L1_MAX {
            Some(format!(
                "{}: L1 must be 1 to {L1_MAX} characters",
                self.item
            ))
        } else if !is_sha256(&self.source_hash) {
            Some(format!("{}: source_hash isn't a sha256: hash", self.item))
        } else {
            None
        }
    }
}

fn is_sha256(s: &str) -> bool {
    s.strip_prefix("sha256:")
        .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// Where one summary stands against its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum SummaryState {
    /// Its hash matches its source's.
    Fresh,
    /// Its source changed since it was written.
    Stale,
    /// The item has no summary yet.
    Missing,
    /// It summarises an item that is gone.
    Orphan,
}

/// One row of a folder's freshness (SY-32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SummaryRow {
    /// Its name in the folder; `.` for the folder.
    pub item: String,
    /// Its path in the workspace.
    pub path: String,
    /// Its kind; `folder` for the folder itself, none for an orphan.
    #[ts(type = "string | null")]
    pub kind: Option<ItemKind>,
    pub state: SummaryState,
    pub l0: Option<String>,
    pub l1: Option<String>,
    pub written: Option<String>,
    /// The hash the summary was written from.
    pub recorded_hash: Option<String>,
    /// The source's hash now.
    pub current_hash: Option<String>,
}

/// One folder's summaries file and its freshness (SY-32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SummaryFolder {
    pub folder: String,
    /// The file's path in the workspace.
    pub file: String,
    /// The file is there.
    pub exists: bool,
    /// What in the file doesn't read; those entries count as missing.
    pub problems: Vec<String>,
    /// The folder first, then its items by name, then orphans.
    pub rows: Vec<SummaryRow>,
    pub fresh: usize,
    pub stale: usize,
    pub missing: usize,
    pub orphan: usize,
}

impl SummaryFolder {
    /// Every summary is there and matches its source.
    pub fn is_fresh(&self) -> bool {
        self.stale + self.missing + self.orphan == 0 && self.problems.is_empty()
    }
}

/// Every folder's summaries and their freshness.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Survey {
    pub folders: Vec<SummaryFolder>,
    /// What was left out, and why.
    pub notes: Vec<String>,
}

impl Survey {
    /// The check: true when a summary no longer matches its source, or summarises an item that is
    /// gone. An item that has no summary yet is counted, not failed.
    pub fn fails(&self) -> bool {
        self.folders.iter().any(|f| f.stale + f.orphan > 0)
    }

    pub fn count(&self, state: SummaryState) -> usize {
        self.folders
            .iter()
            .map(|f| match state {
                SummaryState::Fresh => f.fresh,
                SummaryState::Stale => f.stale,
                SummaryState::Missing => f.missing,
                SummaryState::Orphan => f.orphan,
            })
            .sum()
    }
}

/// One item as its folder's file summarises it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// Its name in the folder.
    pub item: String,
    /// Its path in the workspace (its key in the one index).
    pub path: String,
    pub kind: ItemKind,
    pub name: String,
    pub description: Option<String>,
    /// Its content hash in the one index.
    pub hash: Option<String>,
}

/// The workspace's items grouped by the folder whose file summarises them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folders {
    /// Each folder's members, by name.
    pub folders: BTreeMap<String, Vec<Member>>,
    pub notes: Vec<String>,
}

fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(SELF, |(p, _)| p)
}

fn base(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(rel, |(_, b)| b)
}

/// The summaries file of `folder`, as a workspace path.
pub fn file_of(folder: &str) -> String {
    if folder == SELF {
        FILE.to_owned()
    } else {
        format!("{folder}/{FILE}")
    }
}

/// The folder a summaries file belongs to, when `rel` is one.
pub fn folder_of_file(rel: &str) -> Option<&str> {
    (base(rel) == FILE).then(|| parent(rel))
}

/// The workspace's items, from the one index's rows, grouped by folder. Other sources' items are
/// left out: their summaries would not be the workspace's files to commit.
pub fn folders(items: &[IndexItem]) -> Folders {
    let ws: Vec<&IndexItem> = items
        .iter()
        .filter(|i| i.source_kind == SourceKind::Workspace)
        .filter(|i| i.path != SELF && folder_of_file(&i.path).is_none())
        .filter(|i| crate::directions::routes::folder_of_file(&i.path).is_none())
        .collect();
    let skills: BTreeSet<&str> = ws
        .iter()
        .filter(|i| i.kind == ItemKind::Skill)
        .map(|i| i.path.as_str())
        .collect();
    let inside_skill = |folder: &str| {
        skills
            .iter()
            .find(|s| folder == **s || folder.starts_with(&format!("{s}/")))
            .copied()
    };
    let mut out = Folders::default();
    for i in ws {
        let folder = parent(&i.path);
        if let Some(s) = inside_skill(folder) {
            out.notes.push(format!(
                "{} isn't summarised: it sits inside the skill {s}, and a summaries file there would change the skill's hash",
                i.path
            ));
            continue;
        }
        out.folders
            .entry(folder.to_owned())
            .or_default()
            .push(Member {
                item: base(&i.path).to_owned(),
                path: i.path.clone(),
                kind: i.kind,
                name: i.name.clone(),
                description: i.description.clone(),
                hash: i.hash.clone(),
            });
    }
    for m in out.folders.values_mut() {
        m.sort_by(|a, b| a.item.cmp(&b.item));
    }
    out
}

/// A folder's hash: the hash of its sorted listing of item names and their hashes. It moves when
/// an item is added, removed, renamed or changed, and only then.
pub fn folder_hash(members: &[Member]) -> String {
    let mut lines: Vec<(&str, &str)> = members
        .iter()
        .map(|m| (m.item.as_str(), m.hash.as_deref().unwrap_or("")))
        .collect();
    lines.sort();
    let mut h = Sha256::new();
    for (name, hash) in lines {
        h.update(name.as_bytes());
        h.update([0u8]);
        h.update(hash.as_bytes());
        h.update(b"\n");
    }
    format!(
        "sha256:{}",
        h.finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

/// Reads a folder's summaries file: none when there isn't one. Entries that break the schema's
/// rules are left out, each with a problem.
pub fn read(root: &Path, folder: &str) -> Result<Option<(SummaryFile, Vec<String>)>, String> {
    let rel = file_of(folder);
    let path = sy_write::proposal::inside(root, &rel).map_err(|e| e.to_string())?;
    let bytes = match sy_model::text::read_capped(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{rel}: {e}")),
    };
    let mut file: SummaryFile = std::str::from_utf8(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(t).map_err(|e| e.to_string()))
        .map_err(|e| format!("{rel} doesn't read: {e}"))?;
    if file.folder != folder {
        return Err(format!(
            "{rel} says it is for the folder {:?}, not {folder:?}",
            file.folder
        ));
    }
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    file.summaries.retain(|e| {
        if let Some(p) = e.problem() {
            problems.push(format!("{rel}: {p}"));
            false
        } else if !seen.insert(e.item.clone()) {
            problems.push(format!(
                "{rel}: {} is summarised twice; the first is kept",
                e.item
            ));
            false
        } else {
            true
        }
    });
    Ok(Some((file, problems)))
}

fn tally(rows: &[SummaryRow], s: SummaryState) -> usize {
    rows.iter().filter(|r| r.state == s).count()
}

/// One folder's file against its members now.
fn view(root: &Path, folder: &str, members: &[Member]) -> SummaryFolder {
    let file = file_of(folder);
    let (read, mut problems) = match read(root, folder) {
        Ok(Some((f, p))) => (Some(f), p),
        Ok(None) => (None, vec![]),
        Err(e) => (None, vec![e]),
    };
    let exists = read.is_some() || !problems.is_empty();
    let entries: BTreeMap<&str, &SummaryEntry> = read
        .as_ref()
        .map(|f| f.summaries.iter().map(|e| (e.item.as_str(), e)).collect())
        .unwrap_or_default();
    let row = |item: &str, path: String, kind: Option<ItemKind>, current: Option<String>| {
        let e = entries.get(item);
        let state = match (e, kind) {
            (_, None) => SummaryState::Orphan,
            (None, _) => SummaryState::Missing,
            (Some(e), _) if current.as_deref() == Some(e.source_hash.as_str()) => {
                SummaryState::Fresh
            }
            (Some(_), _) => SummaryState::Stale,
        };
        SummaryRow {
            item: item.to_owned(),
            path,
            kind,
            state,
            l0: e.map(|e| e.l0.clone()),
            l1: e.map(|e| e.l1.clone()),
            written: e.and_then(|e| e.written.clone()),
            recorded_hash: e.map(|e| e.source_hash.clone()),
            current_hash: current,
        }
    };
    let mut rows = Vec::new();
    if !members.is_empty() {
        rows.push(row(
            SELF,
            folder.to_owned(),
            Some(ItemKind::Folder),
            Some(folder_hash(members)),
        ));
    }
    for m in members {
        rows.push(row(&m.item, m.path.clone(), Some(m.kind), m.hash.clone()));
    }
    let known: BTreeSet<&str> = rows.iter().map(|r| r.item.as_str()).collect();
    let orphans: Vec<SummaryRow> = entries
        .keys()
        .filter(|k| !known.contains(*k))
        .map(|k| {
            let path = if *k == SELF {
                folder.to_owned()
            } else {
                join(folder, k)
            };
            row(k, path, None, None)
        })
        .collect();
    rows.extend(orphans);
    problems.sort();
    SummaryFolder {
        folder: folder.to_owned(),
        file,
        exists,
        problems,
        fresh: tally(&rows, SummaryState::Fresh),
        stale: tally(&rows, SummaryState::Stale),
        missing: tally(&rows, SummaryState::Missing),
        orphan: tally(&rows, SummaryState::Orphan),
        rows,
    }
}

fn join(folder: &str, item: &str) -> String {
    if folder == SELF {
        item.to_owned()
    } else {
        format!("{folder}/{item}")
    }
}

/// The folders with a summaries file already, from the workspace's file list.
fn filed(files: &[String]) -> BTreeSet<String> {
    files
        .iter()
        .filter_map(|f| folder_of_file(f))
        .map(str::to_owned)
        .collect()
}

/// Every folder's summaries and their freshness: each folder that holds an item, and each folder
/// whose summaries file is still there after its items left. `files` is the workspace's file list
/// (`Index::paths`), where the leftover files are found.
pub fn survey(root: &Path, items: &[IndexItem], files: &[String]) -> Survey {
    let f = folders(items);
    let mut names: BTreeSet<String> = f.folders.keys().cloned().collect();
    names.extend(filed(files));
    Survey {
        folders: names
            .iter()
            .map(|n| view(root, n, f.folders.get(n).map_or(&[][..], Vec::as_slice)))
            .collect(),
        notes: f.notes,
    }
}

/// One folder's summaries and their freshness (SY-32); none when it holds no item and has no file.
pub fn folder(root: &Path, items: &[IndexItem], name: &str) -> Option<SummaryFolder> {
    let f = folders(items);
    let members = f.folders.get(name).map_or(&[][..], Vec::as_slice);
    let v = view(root, name, members);
    (!members.is_empty() || v.exists).then_some(v)
}

/// Words written for one entry, with the hash of the source they were written from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    pub l0: String,
    pub l1: String,
    pub hash: String,
}

/// The file a folder should hold: entries whose hash still matches kept as they are, `given`
/// words used where there are some, and a fresh draft for the rest.
fn build(
    root: &Path,
    folder: &str,
    members: &[Member],
    existing: Option<&SummaryFile>,
    given: &BTreeMap<String, Words>,
    now: &str,
) -> SummaryFile {
    let old: BTreeMap<&str, &SummaryEntry> = existing
        .map(|f| f.summaries.iter().map(|e| (e.item.as_str(), e)).collect())
        .unwrap_or_default();
    let entry = |item: &str, hash: &str, drafted: &dyn Fn() -> (String, String)| {
        if let Some(w) = given.get(item) {
            return SummaryEntry {
                item: item.to_owned(),
                l0: w.l0.clone(),
                l1: w.l1.clone(),
                source_hash: w.hash.clone(),
                written: Some(now.to_owned()),
            };
        }
        if let Some(e) = old.get(item).filter(|e| e.source_hash == hash) {
            return (*e).clone();
        }
        let (l0, l1) = drafted();
        SummaryEntry {
            item: item.to_owned(),
            l0,
            l1,
            source_hash: hash.to_owned(),
            written: Some(now.to_owned()),
        }
    };
    let mut summaries = vec![entry(SELF, &folder_hash(members), &|| {
        draft::folder(root, folder, members)
    })];
    for m in members {
        // An item the index couldn't hash gets an empty hash, so it never reads as fresh.
        let hash = m.hash.clone().unwrap_or_default();
        summaries.push(entry(&m.item, &hash, &|| draft::item(root, m)));
    }
    SummaryFile {
        folder: folder.to_owned(),
        summaries,
    }
}

/// The text a summaries file is written as: two-space JSON and a final line break.
pub fn to_text(file: &SummaryFile) -> String {
    let mut s = serde_json::to_string_pretty(file).unwrap_or_default();
    s.push('\n');
    s
}

/// The change one folder needs, if any: its file brought up to date, or removed when the folder
/// holds no item now.
fn change_for(
    root: &Path,
    folder: &str,
    members: &[Member],
    given: &BTreeMap<String, Words>,
    now: &str,
) -> Result<Option<Change>, String> {
    let rel = file_of(folder);
    let path = sy_write::proposal::inside(root, &rel).map_err(|e| e.to_string())?;
    let before = match sy_model::text::read_capped(&path) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{rel}: {e}")),
    };
    if members.is_empty() {
        return Ok(before.map(|b| Change::remove(&rel, b)));
    }
    // A file that doesn't read is written again from scratch; the diff shows what goes.
    let existing = read(root, folder).ok().flatten().map(|(f, _)| f);
    let wanted = build(root, folder, members, existing.as_ref(), given, now);
    if let Some(e) = wanted.summaries.iter().find_map(SummaryEntry::problem) {
        return Err(format!("{rel}: {e}"));
    }
    let unchanged = before.as_ref().is_some_and(|b| {
        std::str::from_utf8(b)
            .ok()
            .and_then(|t| serde_json::from_str::<SummaryFile>(t).ok())
            .is_some_and(|now| now == wanted)
    });
    if unchanged {
        return Ok(None);
    }
    Ok(Some(Change::new(
        &rel,
        before.unwrap_or_default(),
        to_text(&wanted).into_bytes(),
    )))
}

/// A proposal that brings the summaries of `only` (every folder when none) up to date: the
/// missing and stale entries drafted again, the fresh ones kept word for word, orphans dropped,
/// and the file of a folder that holds no item removed. None when nothing would change. `now` is
/// the `written` time of every entry it writes.
pub fn propose(
    root: &Path,
    items: &[IndexItem],
    files: &[String],
    only: Option<&[String]>,
    now: &str,
) -> Result<Option<Proposal>, String> {
    let f = folders(items);
    let mut names: BTreeSet<String> = f.folders.keys().cloned().collect();
    names.extend(filed(files));
    if let Some(only) = only {
        names.retain(|n| only.contains(n));
    }
    let mut changes = Vec::new();
    for n in &names {
        let members = f.folders.get(n).map_or(&[][..], Vec::as_slice);
        changes.extend(change_for(root, n, members, &BTreeMap::new(), now)?);
    }
    Ok(proposal(
        changes,
        "drafted from each item's frontmatter, headings and first paragraph",
    ))
}

fn proposal(changes: Vec<Change>, how: &str) -> Option<Proposal> {
    if changes.is_empty() {
        return None;
    }
    let n = changes.len();
    Some(Proposal {
        title: if n == 1 {
            format!(
                "Refresh the summaries in {}",
                folder_of_file(&changes[0].path).unwrap_or(SELF)
            )
        } else {
            format!("Refresh the summaries in {n} folders")
        },
        why: format!(
            "Their sources changed since the summaries were written, or they had none (the hash check). Only those entries are written again; {how}."
        ),
        changes,
    })
}

/// The folders whose summaries a batch may have changed: the parent folder of every item it
/// added, removed or changed (`Update::items` from the live parser).
pub fn touched(change: &sy_index::ItemsChange) -> BTreeSet<String> {
    change
        .added
        .iter()
        .chain(&change.removed)
        .chain(&change.changed)
        .map(|r| parent(&r.path).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(item: &str, hash: &str) -> Member {
        Member {
            item: item.to_owned(),
            path: item.to_owned(),
            kind: ItemKind::Knowledge,
            name: item.to_owned(),
            description: None,
            hash: Some(hash.to_owned()),
        }
    }

    #[test]
    fn a_folders_hash_is_its_sorted_listing() {
        let a = folder_hash(&[m("a.md", "sha256:1"), m("b.md", "sha256:2")]);
        assert_eq!(
            a,
            folder_hash(&[m("b.md", "sha256:2"), m("a.md", "sha256:1")])
        );
        assert_ne!(
            a,
            folder_hash(&[m("a.md", "sha256:1"), m("b.md", "sha256:3")])
        );
        assert_ne!(
            a,
            folder_hash(&[m("a.md", "sha256:1"), m("c.md", "sha256:2")])
        );
        assert!(is_sha256(&a));
    }

    #[test]
    fn an_entry_breaking_the_schema_says_why() {
        let ok = SummaryEntry {
            item: "a.md".into(),
            l0: "One line.".into(),
            l1: "A paragraph.".into(),
            source_hash: format!("sha256:{}", "0".repeat(64)),
            written: None,
        };
        assert_eq!(ok.problem(), None);
        let two_lines = SummaryEntry {
            l0: "One\nTwo".into(),
            ..ok.clone()
        };
        assert!(two_lines.problem().unwrap().contains("one line"));
        let long = SummaryEntry {
            l0: "x".repeat(201),
            ..ok.clone()
        };
        assert!(long.problem().is_some());
        let bad_hash = SummaryEntry {
            source_hash: "sha256:XYZ".into(),
            ..ok
        };
        assert!(bad_hash.problem().is_some());
    }
}
