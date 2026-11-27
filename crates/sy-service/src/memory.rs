//! Memory as records, with a budgeted load (pi-desktop teardown "project memory as short entries",
//! and the harness research's memory model: typed records, standing ones load every session, the
//! rest fill a token budget).
//!
//! - **A record** is one file in the memory folder (`06-context/memory/`, or `context/memory/` in
//!   the flat layout), one fact per file. Its frontmatter gives `name`, `description`, its kind
//!   (`type`, or `metadata.type`) and `standing: true` when it must load every session.
//! - **The load** is short entries, one line each: `- [kind] name: description`. Standing
//!   records come first and always load; then the others, newest first, while they fit.
//! - **The preview** is that text exactly, so a person sees what the agent receives.
//!
//! Read-only. Marking a record standing is a frontmatter edit, made like any other file edit.

use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use sy_index::parse::{Frontmatter, frontmatter_of};

use crate::views::est_tokens;

/// What a session start can spend on memory unless asked otherwise.
pub const DEFAULT_BUDGET: usize = 4000;
const DIRS: [&str; 2] = ["06-context/memory", "context/memory"];
/// Index and guide files that live beside the records but are not records.
const NOT_RECORDS: [&str; 2] = ["MEMORY.md", "README.md"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct MemoryRecord {
    /// From the workspace root.
    pub path: String,
    pub name: String,
    pub description: String,
    /// `fact`, `decision`, `feedback`… as the file says; empty when it doesn't.
    pub kind: String,
    /// Loads every session, whatever the budget.
    pub standing: bool,
    /// What its one line costs.
    pub tokens: usize,
    /// In this load.
    pub loads: bool,
    #[ts(type = "number")]
    pub modified: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct MemoryView {
    /// The memory folder, or None when the workspace has none.
    pub dir: Option<String>,
    pub records: Vec<MemoryRecord>,
    pub budget: usize,
    /// What the load costs.
    pub used: usize,
    /// The load, exactly as the agent gets it.
    pub preview: String,
}

fn text(fm: &Value, key: &str) -> Option<String> {
    fm.get(key)
        .or_else(|| fm.get("metadata").and_then(|m| m.get(key)))
        .and_then(Value::as_str)
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty())
}

/// A record's one line in the load.
pub fn line(r: &MemoryRecord) -> String {
    let kind = if r.kind.is_empty() {
        String::new()
    } else {
        format!("[{}] ", r.kind)
    };
    if r.description.is_empty() {
        format!("- {kind}{}", r.name)
    } else {
        format!("- {kind}{}: {}", r.name, r.description)
    }
}

fn record(root: &Path, path: &Path) -> Option<MemoryRecord> {
    let raw = std::fs::read_to_string(path).ok()?;
    let fm = match frontmatter_of(&raw) {
        Frontmatter::Ok(v) => v,
        _ => Value::Null,
    };
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let mut r = MemoryRecord {
        path: path
            .strip_prefix(root)
            .ok()?
            .to_string_lossy()
            .replace('\\', "/"),
        name: text(&fm, "name").unwrap_or(stem),
        description: text(&fm, "description").unwrap_or_default(),
        kind: text(&fm, "type").unwrap_or_default(),
        standing: fm.get("standing").and_then(Value::as_bool) == Some(true),
        tokens: 0,
        loads: false,
        modified: std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs()),
    };
    r.tokens = est_tokens(line(&r).len() + 1);
    Some(r)
}

/// The workspace's memory as records, and what a load with `budget` tokens holds.
pub fn view(root: &Path, budget: usize) -> MemoryView {
    let Some(dir) = DIRS.iter().find(|d| root.join(d).is_dir()) else {
        return MemoryView {
            dir: None,
            records: Vec::new(),
            budget,
            used: 0,
            preview: String::new(),
        };
    };
    let mut records: Vec<MemoryRecord> = std::fs::read_dir(root.join(dir))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .filter(|p| {
            !p.file_name()
                .is_some_and(|n| NOT_RECORDS.contains(&n.to_string_lossy().as_ref()))
        })
        .filter_map(|p| record(root, &p))
        .collect();
    // Standing first, then newest, then by path so the order never wobbles.
    records.sort_by(|a, b| {
        b.standing
            .cmp(&a.standing)
            .then(b.modified.cmp(&a.modified))
            .then(a.path.cmp(&b.path))
    });
    let mut used = 0;
    for r in &mut records {
        r.loads = r.standing || used + r.tokens <= budget;
        if r.loads {
            used += r.tokens;
        }
    }
    let preview = records
        .iter()
        .filter(|r| r.loads)
        .map(line)
        .collect::<Vec<_>>()
        .join("\n");
    MemoryView {
        dir: Some((*dir).to_owned()),
        records,
        budget,
        used,
        preview,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn records_read_their_frontmatter_and_skip_the_index() {
        let ws = tempfile::tempdir().unwrap();
        let r = ws.path();
        write(r, "06-context/memory/MEMORY.md", "# index\n");
        write(
            r,
            "06-context/memory/units.md",
            "---\nname: units\ndescription: Sizes are in px,\n  never rem\nmetadata:\n  type: fact\n---\nbody\n",
        );
        write(r, "06-context/memory/plain.md", "no frontmatter\n");
        let v = view(r, DEFAULT_BUDGET);
        assert_eq!(v.dir.as_deref(), Some("06-context/memory"));
        let lines: Vec<String> = v.records.iter().map(line).collect();
        assert!(
            lines.contains(&"- [fact] units: Sizes are in px, never rem".to_owned()),
            "{lines:?}"
        );
        assert!(lines.contains(&"- plain".to_owned()));
        assert_eq!(v.records.len(), 2);
    }

    #[test]
    fn standing_records_always_load_and_the_rest_fill_the_budget() {
        let ws = tempfile::tempdir().unwrap();
        let r = ws.path();
        let long = "x".repeat(200);
        write(
            r,
            "06-context/memory/a.md",
            &format!("---\nname: a\ndescription: {long}\nstanding: true\n---\n"),
        );
        write(
            r,
            "06-context/memory/b.md",
            &format!("---\nname: b\ndescription: {long}\n---\n"),
        );
        write(
            r,
            "06-context/memory/c.md",
            "---\nname: c\ndescription: short\n---\n",
        );
        let v = view(r, 10);
        let a = v.records.iter().find(|x| x.name == "a").unwrap();
        assert!(a.standing && a.loads, "standing loads past the budget");
        assert_eq!(v.records[0].name, "a", "standing comes first");
        assert!(!v.records.iter().find(|x| x.name == "b").unwrap().loads);
        assert!(v.preview.starts_with("- a: "));
        assert!(!v.preview.contains("- b: "));
        assert_eq!(
            v.used,
            v.records
                .iter()
                .filter(|x| x.loads)
                .map(|x| x.tokens)
                .sum::<usize>()
        );
    }

    #[test]
    fn no_memory_folder_is_an_empty_view() {
        let ws = tempfile::tempdir().unwrap();
        let v = view(ws.path(), DEFAULT_BUDGET);
        assert_eq!((v.dir, v.records.len(), v.used), (None, 0, 0));
    }
}
