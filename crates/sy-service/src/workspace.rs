//! The Workspace place in the service (Stage L item L3.10, SY-30 and SY-31): the one index read by
//! kind, and one item's facts. Read-only; every change the place offers goes through a proposal
//! made by another method (`summaries_propose`, `directions_propose`).
//!
//! | Method | What it does |
//! |---|---|
//! | `workspace_structure {source?}` | Each kind's count, each source's totals, and the knowledge folders (SY-30's tree) |
//! | `workspace_items {kind?, source?, folder?, text?}` | One kind's rows, each with its summary's freshness and L0 line, and how many each source holds |
//! | `workspace_item {source, path}` | One item (SY-31): the item, its file, its validity, what it contradicts, its `validity.*` issues and its summary |
//!
//! The rows come from the one index (L3.2, `sy_index::items`); the summaries from each folder's
//! `_summaries.json` (L3.3); the dates and links from the item's frontmatter (L7.4,
//! `sy_model::validity`).

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use sy_check::Issue;
use sy_direct::summaries::{self, SummaryRow, SummaryState};
use sy_index::{FileRow, Index, IndexItem, IndexSource, ItemQuery, KindCount};
use sy_model::sources::{ItemKind, SourceKind};
use sy_model::validity::{self, Validity};

/// One folder of a kind's items, as a row under its kind in SY-30's tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct KindFolder {
    pub kind: String,
    /// The folder, workspace-relative.
    pub folder: String,
    /// Its last part, as the tree shows it.
    pub label: String,
    pub items: usize,
}

/// SY-30's left column and filter: what the index holds, by kind and by source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct WorkspaceStructure {
    /// Each kind with items, in the schema's order.
    pub kinds: Vec<KindCount>,
    /// Every source, in order.
    pub sources: Vec<IndexSource>,
    /// The workspace's knowledge, by folder, when it sits in more than one.
    pub folders: Vec<KindFolder>,
}

/// One row of a kind's table (SY-30).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct WorkspaceRow {
    pub item: IndexItem,
    /// Its summary's freshness; none for another source's item, which isn't summarised.
    pub summary: Option<SummaryState>,
    /// Its one-line summary, when it has one.
    pub l0: Option<String>,
}

/// How many of a kind one source holds: the source filter's chips.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SourceCount {
    pub source: String,
    pub items: usize,
}

/// One kind's rows, narrowed as asked, and each source's share of the kind before the source filter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct WorkspaceItems {
    pub rows: Vec<WorkspaceRow>,
    pub sources: Vec<SourceCount>,
}

/// An item's validity dates, as SY-31 shows them (L7.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ItemValidity {
    /// The first day it holds, `YYYY-MM-DD`.
    pub from: Option<String>,
    /// The last day it holds, `YYYY-MM-DD`.
    pub until: Option<String>,
    /// What replaced it, when it was retired.
    pub superseded_by: Option<String>,
    /// `not-yet`, `current` or `expired` today; none when the dates don't read.
    pub status: Option<String>,
    /// Why the dates don't read, in words.
    pub problem: Option<String>,
}

/// One item an item says it contradicts (L7.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Contradiction {
    /// The target as written, without its brackets: a workspace path, or `<source>:<key>`.
    pub target: String,
    /// The item it names, when the index has it.
    pub item: Option<IndexItem>,
}

/// One item's facts (SY-31). Its directions are `directions_item`'s.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct WorkspaceItem {
    pub item: IndexItem,
    /// The file an agent reads for it (a skill's `SKILL.md`), when it is the workspace's.
    pub file: Option<String>,
    /// Its size in bytes, and so about what it costs in full (four bytes a token).
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
    pub validity: ItemValidity,
    pub contradicts: Vec<Contradiction>,
    /// The checks' `validity.*` issues about its file.
    pub issues: Vec<Issue>,
    /// Its row in its folder's summaries; none for another source's item.
    pub summary: Option<SummaryRow>,
    /// The folder whose summaries file holds it.
    pub folder: Option<String>,
    /// The day its validity was read against, `YYYY-MM-DD`.
    pub today: String,
}

fn text<'a>(params: &'a Value, name: &str) -> Option<&'a str> {
    params
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn kind_of(params: &Value) -> Result<Option<ItemKind>, String> {
    text(params, "kind")
        .map(|k| ItemKind::parse(k).ok_or_else(|| format!("no kind {k}")))
        .transpose()
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(p, _)| p)
}

fn last(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, b)| b)
}

/// The workspace's knowledge by folder, when it sits in more than one.
fn knowledge_folders(items: &[IndexItem]) -> Vec<KindFolder> {
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for i in items
        .iter()
        .filter(|i| i.kind == ItemKind::Knowledge && i.source_kind == SourceKind::Workspace)
    {
        *by.entry(parent(&i.path)).or_default() += 1;
    }
    if by.len() < 2 {
        return Vec::new();
    }
    by.into_iter()
        .map(|(folder, items)| KindFolder {
            kind: ItemKind::Knowledge.as_str().to_owned(),
            folder: folder.to_owned(),
            label: last(folder).to_owned(),
            items,
        })
        .collect()
}

/// Every workspace item's summary row, by its path.
fn summary_rows(
    root: &std::path::Path,
    items: &[IndexItem],
    files: &[String],
) -> BTreeMap<String, SummaryRow> {
    summaries::survey(root, items, files)
        .folders
        .into_iter()
        .flat_map(|f| f.rows)
        .filter(|r| r.item != ".")
        .map(|r| (r.path.clone(), r))
        .collect()
}

/// SY-30's structure: kinds, sources and knowledge folders.
pub fn structure(ix: &Index, source: Option<&str>) -> Result<WorkspaceStructure, String> {
    let e = |e: sy_index::index::Error| e.to_string();
    let items = ix.items(&ItemQuery::default()).map_err(e)?;
    Ok(WorkspaceStructure {
        kinds: ix.item_kinds(source).map_err(e)?,
        sources: ix.item_sources().map_err(e)?,
        folders: knowledge_folders(&items),
    })
}

/// SY-30's table: one kind's rows with their summaries, and each source's share.
pub fn items(ix: &Index, params: &Value) -> Result<WorkspaceItems, String> {
    let e = |e: sy_index::index::Error| e.to_string();
    let kind = kind_of(params)?;
    let all = ix.items(&ItemQuery::default()).map_err(e)?;
    let folder = text(params, "folder");
    let words = text(params, "text").map(str::to_lowercase);
    let of_kind: Vec<&IndexItem> = all
        .iter()
        .filter(|i| kind.is_none_or(|k| i.kind == k))
        .filter(|i| folder.is_none_or(|f| parent(&i.path) == f))
        .filter(|i| {
            words.as_deref().is_none_or(|w| {
                i.name.to_lowercase().contains(w)
                    || i.description
                        .as_deref()
                        .is_some_and(|d| d.to_lowercase().contains(w))
            })
        })
        .collect();
    let mut counts: Vec<SourceCount> = Vec::new();
    for i in &of_kind {
        match counts.iter_mut().find(|c| c.source == i.source) {
            Some(c) => c.items += 1,
            None => counts.push(SourceCount {
                source: i.source.clone(),
                items: 1,
            }),
        }
    }
    let source = text(params, "source");
    let shown: Vec<&IndexItem> = of_kind
        .into_iter()
        .filter(|i| source.is_none_or(|s| i.source == s))
        .collect();
    // Summaries are read only when a workspace item is on show.
    let rows = if shown.iter().any(|i| i.source_kind == SourceKind::Workspace) {
        summary_rows(ix.root(), &all, &ix.paths().map_err(e)?)
    } else {
        BTreeMap::new()
    };
    Ok(WorkspaceItems {
        rows: shown
            .into_iter()
            .map(|i| {
                let s = rows.get(&i.path);
                WorkspaceRow {
                    summary: if i.source_kind == SourceKind::Workspace {
                        Some(s.map_or(SummaryState::Missing, |r| r.state))
                    } else {
                        None
                    },
                    l0: s.and_then(|r| r.l0.clone()),
                    item: i.clone(),
                }
            })
            .collect(),
        sources: counts,
    })
}

/// The file an agent reads for a workspace item: a skill's `SKILL.md`, a folder's README, or the item.
fn file_for<'a>(item: &IndexItem, files: &'a [FileRow]) -> Option<&'a FileRow> {
    let by = |p: &str| files.iter().find(|f| f.path == p);
    by(&item.path)
        .or_else(|| by(&format!("{}/SKILL.md", item.path)))
        .or_else(|| by(&format!("{}/README.md", item.path)))
}

/// The item a `contradicts` target names: `<source>:<key>`, or a workspace wikilink.
fn resolve(ix: &Index, files: &[FileRow], target: &str) -> Option<IndexItem> {
    if let Some((source, key)) = target.split_once(':')
        && let Ok(Some(i)) = ix.item(source, key)
    {
        return Some(i);
    }
    let file = [format!("{target}.md"), target.to_owned()]
        .into_iter()
        .find(|p| files.iter().any(|f| &f.path == p))?;
    ix.item_for_file(&file).ok().flatten()
}

fn validity_of(fm: Option<&Value>, today: &str) -> ItemValidity {
    let empty = Value::Null;
    match Validity::of(fm.unwrap_or(&empty)) {
        Ok(v) => ItemValidity {
            status: Some(
                match v.status(today) {
                    validity::Status::NotYet => "not-yet",
                    validity::Status::Current => "current",
                    validity::Status::Expired => "expired",
                }
                .to_owned(),
            ),
            from: v.from,
            until: v.until,
            superseded_by: v.superseded_by,
            problem: None,
        },
        Err(p) => ItemValidity {
            from: None,
            until: None,
            superseded_by: None,
            status: None,
            problem: Some(p.to_string()),
        },
    }
}

/// SY-31's facts about one item. `issues` is the checks' latest run.
pub fn item(
    ix: &Index,
    source: &str,
    path: &str,
    issues: &[Issue],
    today: &str,
) -> Result<WorkspaceItem, String> {
    let e = |e: sy_index::index::Error| e.to_string();
    let found = ix
        .item(source, path)
        .map_err(e)?
        .ok_or_else(|| format!("no item {path} in {source}"))?;
    let ours = found.source_kind == SourceKind::Workspace;
    let files = if ours {
        ix.files().map_err(e)?
    } else {
        Vec::new()
    };
    let file = if ours { file_for(&found, &files) } else { None };
    let fm = file.and_then(|f| f.frontmatter.as_ref());
    let contradicts = fm
        .map(validity::contradicts)
        .unwrap_or_default()
        .into_iter()
        .map(|target| Contradiction {
            item: resolve(ix, &files, &target),
            target,
        })
        .collect();
    let mine: Vec<Issue> = file
        .map(|f| {
            issues
                .iter()
                .filter(|i| i.check.starts_with("validity.") && i.nodes.contains(&f.path))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let (summary, folder) = if ours {
        let folder = parent(&found.path).to_owned();
        let all = ix.items(&ItemQuery::default()).map_err(e)?;
        let row = summaries::folder(ix.root(), &all, &folder)
            .and_then(|f| f.rows.into_iter().find(|r| r.path == found.path));
        (row, Some(folder))
    } else {
        (None, None)
    };
    Ok(WorkspaceItem {
        file: file.map(|f| f.path.clone()),
        bytes: file.map(|f| f.size),
        validity: validity_of(fm, today),
        contradicts,
        issues: mine,
        summary,
        folder,
        today: today.to_owned(),
        item: found,
    })
}

fn json<T: Serialize>(v: Result<T, String>) -> Result<Value, String> {
    v.and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
}

/// The Workspace place's local-API methods (`workspace_*`). `issues` gives the checks' latest run,
/// asked only by `workspace_item`.
pub fn api(
    ix: &Mutex<Index>,
    issues: impl FnOnce() -> Result<Vec<Issue>, String>,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    match method {
        "workspace_structure" => {
            let ix = ix.lock().map_err(|e| e.to_string())?;
            json(structure(&ix, text(params, "source")))
        }
        "workspace_items" => {
            let ix = ix.lock().map_err(|e| e.to_string())?;
            json(items(&ix, params))
        }
        "workspace_item" => {
            let source = text(params, "source").ok_or("missing parameter source")?;
            let path = text(params, "path").ok_or("missing parameter path")?;
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            let issues = issues()?;
            let ix = ix.lock().map_err(|e| e.to_string())?;
            json(item(&ix, source, path, &issues, &today))
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn workspace() -> (tempfile::TempDir, Mutex<Index>) {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().join("ws");
        write(&ws, "AGENTS.md", "# Agents\n");
        write(
            &ws,
            "03-skills/tidy/SKILL.md",
            "---\nname: tidy\ndescription: Keeps folders tidy.\nmetadata:\n  valid_from: \"2026-10-02\"\n---\n# Tidy\n",
        );
        write(
            &ws,
            "03-skills/sweep/SKILL.md",
            "---\nname: sweep\ndescription: Sweeps old files.\n---\n# Sweep\n",
        );
        write(
            &ws,
            "08-knowledge/design/type.md",
            "---\ntype: knowledge\ntitle: Type\nvalid_until: \"2020-01-01\"\nrelations:\n  contradicts: \"[[08-knowledge/eng/fast]]\"\n---\n# Type\n",
        );
        write(
            &ws,
            "08-knowledge/eng/fast.md",
            "---\ntype: knowledge\ntitle: Fast\n---\n# Fast\n",
        );
        let (dialect, _) = sy_index::Dialects::builtin().detect(&ws);
        let mut ix = Index::open_in_memory(&ws, dialect).unwrap();
        ix.refresh().unwrap();
        ix.sync_items(None).unwrap();
        (tmp, Mutex::new(ix))
    }

    fn call(ix: &Mutex<Index>, method: &str, params: Value) -> Value {
        api(ix, || Ok(Vec::new()), method, &params).unwrap()
    }

    #[test]
    fn sy_30_reads_the_index_by_kind_with_each_rows_summary() {
        let (_tmp, ix) = workspace();
        let s = call(&ix, "workspace_structure", json!({}));
        let kinds: Vec<&str> = s["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["kind"].as_str().unwrap())
            .collect();
        assert!(kinds.contains(&"skill"), "{s}");
        assert!(!s["sources"].as_array().unwrap().is_empty());

        let rows = call(&ix, "workspace_items", json!({"kind": "skill"}));
        let names: Vec<&str> = rows["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["item"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(names.len(), 2, "{rows}");
        assert!(names.contains(&"tidy") && names.contains(&"sweep"));
        // No summaries file yet: each workspace row says so.
        assert!(
            rows["rows"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["summary"] == "missing")
        );
        assert_eq!(rows["sources"][0]["items"], 2);

        // Words narrow it.
        let one = call(
            &ix,
            "workspace_items",
            json!({"kind": "skill", "text": "sweeps"}),
        );
        assert_eq!(one["rows"].as_array().unwrap().len(), 1);
        // An unknown kind is refused.
        assert!(
            api(
                &ix,
                || Ok(Vec::new()),
                "workspace_items",
                &json!({"kind": "nope"})
            )
            .is_err()
        );
    }

    #[test]
    fn knowledge_in_two_folders_shows_both_folders_in_the_tree() {
        let (_tmp, ix) = workspace();
        let s = call(&ix, "workspace_structure", json!({}));
        let folders = s["folders"].as_array().unwrap();
        let labels: Vec<&str> = folders
            .iter()
            .map(|f| f["label"].as_str().unwrap())
            .collect();
        assert_eq!(labels, ["design", "eng"]);
        let rows = call(
            &ix,
            "workspace_items",
            json!({"kind": "knowledge", "folder": "08-knowledge/design"}),
        );
        assert_eq!(rows["rows"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn sy_31_gives_an_items_file_validity_contradicts_and_summary() {
        let (_tmp, ix) = workspace();
        let rows = call(
            &ix,
            "workspace_items",
            json!({"kind": "skill", "text": "tidy"}),
        );
        let source = rows["rows"][0]["item"]["source"]
            .as_str()
            .unwrap()
            .to_owned();
        let d = call(
            &ix,
            "workspace_item",
            json!({"source": source, "path": "03-skills/tidy"}),
        );
        assert_eq!(d["file"], "03-skills/tidy/SKILL.md");
        assert_eq!(d["validity"]["from"], "2026-10-02");
        assert_eq!(d["folder"], "03-skills");
        assert_eq!(d["summary"]["state"], "missing");
        assert!(d["bytes"].as_u64().unwrap() > 0);

        // A note past its last day, contradicting another note.
        let issue = Issue {
            check: "validity.expired".into(),
            severity: sy_check::Severity::Medium,
            category: "stale".into(),
            nodes: vec!["08-knowledge/design/type.md".into()],
            count: 1,
            line: None,
            summary: "past its last day".into(),
            fix: "move valid_until later or retire it".into(),
            fix_kind: "edit".into(),
        };
        let all = call(&ix, "workspace_items", json!({}));
        let note = all["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["item"]["path"] == "08-knowledge/design/type.md")
            .expect("the note is an item");
        let v = api(
            &ix,
            || Ok(vec![issue.clone()]),
            "workspace_item",
            &json!({"source": note["item"]["source"], "path": "08-knowledge/design/type.md"}),
        )
        .unwrap();
        assert_eq!(v["validity"]["until"], "2020-01-01");
        assert_eq!(v["validity"]["status"], "expired");
        assert_eq!(v["issues"].as_array().unwrap().len(), 1);
        assert_eq!(v["contradicts"][0]["target"], "08-knowledge/eng/fast");
        assert_eq!(
            v["contradicts"][0]["item"]["path"],
            "08-knowledge/eng/fast.md"
        );

        // An item the index doesn't hold is an error, not an empty page.
        assert!(
            api(
                &ix,
                || Ok(Vec::new()),
                "workspace_item",
                &json!({"source": source, "path": "nope"})
            )
            .is_err()
        );
    }

    #[test]
    fn dates_that_dont_read_are_a_problem_in_words() {
        let v = validity_of(Some(&json!({"valid_from": "soon"})), "2026-11-16");
        assert!(v.status.is_none());
        assert!(v.problem.unwrap().contains("soon"));
        let v = validity_of(None, "2026-11-16");
        assert_eq!(v.status.as_deref(), Some("current"));
    }
}
