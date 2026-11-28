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
//! - **Dated facts** (landscape review pick 7, Graphiti's idea without its database): a record
//!   that states `valid_until` (or `valid_from`) and `superseded_by` uses the model's own validity
//!   dates ([`sy_model::validity`]). One that's out of date, not yet true, or replaced never loads,
//!   standing or not, and the view says why, so an old decision can't pass for a current one.
//!
//! Read-only. Marking a record standing is a frontmatter edit, made like any other file edit.

use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use sy_index::parse::{Frontmatter, frontmatter_of};
use sy_model::validity::{Status, Validity};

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
    /// Whether it holds today: `current`, `not-yet`, `expired` or `superseded`. Only a current
    /// record loads. A record whose dates can't be read counts as current, and `sy check` says why.
    pub holds: String,
    /// The last day it holds, as its frontmatter says.
    pub valid_until: Option<String>,
    /// What replaced it.
    pub superseded_by: Option<String>,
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

/// Where a record stands on `today` (`YYYY-MM-DD`), with the dates it states.
fn holds(fm: &Value, today: &str) -> (String, Option<String>, Option<String>) {
    let Ok(v) = Validity::of(fm) else {
        return ("current".to_owned(), None, None);
    };
    let holds = if v.superseded_by.is_some() {
        "superseded"
    } else {
        match v.status(today) {
            Status::Expired => "expired",
            Status::NotYet => "not-yet",
            Status::Current => "current",
        }
    };
    (holds.to_owned(), v.until, v.superseded_by)
}

fn record(root: &Path, path: &Path, today: &str) -> Option<MemoryRecord> {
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
        holds: String::new(),
        valid_until: None,
        superseded_by: None,
    };
    (r.holds, r.valid_until, r.superseded_by) = holds(&fm, today);
    r.tokens = est_tokens(line(&r).len() + 1);
    Some(r)
}

/// The workspace's memory as records, and what a load with `budget` tokens holds, today.
pub fn view(root: &Path, budget: usize) -> MemoryView {
    view_on(root, budget, &chrono::Utc::now().date_naive().to_string())
}

/// [`view`] on a given day (`YYYY-MM-DD`).
pub fn view_on(root: &Path, budget: usize, today: &str) -> MemoryView {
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
        .filter_map(|p| record(root, &p, today))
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
        r.loads = r.holds == "current" && (r.standing || used + r.tokens <= budget);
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
    fn a_record_out_of_date_or_replaced_never_loads_even_standing() {
        let ws = tempfile::tempdir().unwrap();
        let r = ws.path();
        write(
            r,
            "06-context/memory/old.md",
            "---\nname: old\ndescription: Tokens ship weekly\nstanding: true\nvalid_until: 2026-10-31\n---\n",
        );
        write(
            r,
            "06-context/memory/replaced.md",
            "---\nname: replaced\ndescription: Use rem\nsuperseded_by: \"[[units]]\"\n---\n",
        );
        write(
            r,
            "06-context/memory/soon.md",
            "---\nname: soon\ndescription: Freeze starts\nmetadata:\n  valid_from: 2026-12-15\n---\n",
        );
        write(
            r,
            "06-context/memory/now.md",
            "---\nname: now\ndescription: Ships daily\nvalid_until: 2026-12-31\n---\n",
        );
        let v = view_on(r, DEFAULT_BUDGET, "2026-11-28");
        let get = |n: &str| v.records.iter().find(|x| x.name == n).unwrap();
        assert_eq!(
            (get("old").holds.as_str(), get("old").loads),
            ("expired", false)
        );
        assert_eq!(get("old").valid_until.as_deref(), Some("2026-10-31"));
        assert_eq!(
            (get("replaced").holds.as_str(), get("replaced").loads),
            ("superseded", false)
        );
        assert_eq!(get("replaced").superseded_by.as_deref(), Some("[[units]]"));
        assert_eq!(
            (get("soon").holds.as_str(), get("soon").loads),
            ("not-yet", false)
        );
        assert_eq!(
            (get("now").holds.as_str(), get("now").loads),
            ("current", true)
        );
        assert_eq!(v.preview, "- now: Ships daily");
        // A month on, the current one is out of date, and the one that hadn't started has.
        let later = view_on(r, DEFAULT_BUDGET, "2027-01-01");
        assert_eq!(later.preview, "- soon: Freeze starts");
    }

    #[test]
    fn no_memory_folder_is_an_empty_view() {
        let ws = tempfile::tempdir().unwrap();
        let v = view(ws.path(), DEFAULT_BUDGET);
        assert_eq!((v.dir, v.records.len(), v.used), (None, 0, 0));
    }
}
