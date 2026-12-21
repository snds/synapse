//! Retiring an item to the archive with provenance (Stage L item L7.1; plan 18 §5.5, D237).
//!
//! Nothing is deleted. Retiring an item is one set of changes for a proposal:
//!
//! - **The item moves** to the layout's archive folder, under its own path
//!   (`_archive/<path>`, or `4 Archive/<path>` in a PARA workspace; L1.4 settled which). A skill
//!   moves with its whole folder, so nothing it ships is left behind.
//! - **Its frontmatter says why.** A Markdown item gets `valid_until` (its last valid day) and,
//!   when a newer item replaced it, `superseded_by` naming that item ([`sy_model::validity`]).
//!   A skill keeps `valid_until` under `metadata`, as the Agent Skills spec asks. A file with no
//!   frontmatter gets a block holding only those keys. Other files move byte for byte.
//! - **A provenance line** goes in the archive's log (`ARCHIVE-LOG.md`): where each file came
//!   from, the day, why, and what replaced it. The log is created when the archive has none.
//!
//! The writer applies these like any proposal: compare and swap, all or nothing, exact undo.

use std::path::Path;

use crate::Change;
use crate::frontmatter::{self, FmValue};
use crate::proposal::inside;

/// The archive's provenance log, inside the archive folder.
pub const LOG: &str = "ARCHIVE-LOG.md";

/// The header a new log starts with.
pub const LOG_HEADER: &str = "# Archive log\n\nWhere each archived file came from. Nothing here is deleted.\n\n| Archived file | Original path | Date | Reason | Superseded by |\n|---|---|---|---|---|\n";

/// What to retire, and the provenance it keeps.
#[derive(Debug, Clone)]
pub struct Retire<'a> {
    /// The item, workspace-relative. A `SKILL.md` retires its whole folder.
    pub path: &'a str,
    /// The archive folder, workspace-relative (`sy_harness::steward::archive_dir`).
    pub archive: &'a str,
    /// The day it is archived, `YYYY-MM-DD`: the log's date.
    pub today: &'a str,
    /// The `valid_until` to write, or none to leave the item's own date as it is.
    pub valid_until: Option<&'a str>,
    /// The item that replaced it, as a wikilink (`[[rules/new]]`), or none.
    pub superseded_by: Option<&'a str>,
    /// Why, in one line, for the log.
    pub reason: &'a str,
}

/// True when `path` is inside the archive folder.
pub fn archived(path: &str, archive: &str) -> bool {
    path == archive || path.starts_with(&format!("{archive}/"))
}

/// The files an item is made of: a skill's whole folder (every file under it, in order), or the
/// one file. A symlink inside refuses the retire.
pub fn files_of(root: &Path, rel: &str) -> Result<Vec<String>, String> {
    let Some(folder) = rel.strip_suffix("/SKILL.md") else {
        return Ok(vec![rel.to_owned()]);
    };
    let mut out = Vec::new();
    let mut todo = vec![folder.to_owned()];
    while let Some(dir) = todo.pop() {
        let full = inside(root, &dir).map_err(|e| e.to_string())?;
        let mut entries: Vec<_> = std::fs::read_dir(&full)
            .map_err(|e| format!("{dir}: {e}"))?
            .flatten()
            .collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            let child = format!("{dir}/{name}");
            let kind = e.file_type().map_err(|x| format!("{child}: {x}"))?;
            if kind.is_symlink() {
                return Err(format!("{child} is a symlink; retire it by hand"));
            } else if kind.is_dir() {
                todo.push(child);
            } else {
                out.push(child);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// A table cell: one line, with no `|` to break the row.
pub fn cell(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
        .replace('|', "/")
        .trim()
        .to_owned()
}

/// The item's text with its provenance keys set: `valid_until` and `superseded_by`.
fn with_provenance(rel: &str, text: &str, r: &Retire, ending: &str) -> Result<String, String> {
    if r.valid_until.is_none() && r.superseded_by.is_none() {
        return Ok(text.to_owned());
    }
    let mut out = if frontmatter::has_block(text) {
        text.to_owned()
    } else {
        format!("---{ending}---{ending}{text}")
    };
    if let Some(day) = r.valid_until {
        let v = FmValue::Text(day.to_owned());
        out = if rel.ends_with("/SKILL.md") || rel == "SKILL.md" {
            frontmatter::set_value_in(&out, "metadata", sy_model::validity::UNTIL, &v, ending)
        } else {
            frontmatter::set(&out, sy_model::validity::UNTIL, &v, ending)
        }
        .map_err(|e| format!("{rel}: {e}"))?;
    }
    if let Some(by) = r.superseded_by {
        out = frontmatter::set(&out, "superseded_by", &FmValue::Text(by.to_owned()), ending)
            .map_err(|e| format!("{rel}: {e}"))?;
    }
    Ok(out)
}

/// The changes that retire an item with provenance: each file created in the archive and
/// removed from where it was, and one log line per file. Refused when the item is already in the
/// archive, when an archive copy is already there, or when a file isn't UTF-8 text.
pub fn retire(root: &Path, r: &Retire) -> Result<Vec<Change>, String> {
    retire_all(root, std::slice::from_ref(r))
}

/// [`retire`] for several items in one proposal: the log is written once, with a line per file.
/// Every item names the same archive folder.
pub fn retire_all(root: &Path, items: &[Retire]) -> Result<Vec<Change>, String> {
    let Some(first) = items.first() else {
        return Ok(Vec::new());
    };
    let archive = first.archive.trim_end_matches('/');
    if archive.is_empty() {
        return Err("the workspace names no archive folder".to_owned());
    }
    let mut changes = Vec::new();
    let mut rows = String::new();
    let mut dests = std::collections::BTreeSet::new();
    for r in items {
        if r.archive.trim_end_matches('/') != archive {
            return Err("every item retires to the same archive folder".to_owned());
        }
        if archived(r.path, archive) {
            return Err(format!("{} is already in the archive", r.path));
        }
        let by = r.superseded_by.map_or_else(|| "none".to_owned(), cell);
        for f in files_of(root, r.path)? {
            let dest = format!("{archive}/{f}");
            if !dests.insert(dest.clone())
                || inside(root, &dest).map_err(|e| e.to_string())?.exists()
            {
                return Err(format!("{dest} is already there"));
            }
            let (bytes, text, enc) = crate::read(root, &f)?;
            let markdown = f.ends_with(".md") || f.ends_with(".mdc");
            let after = if f == r.path && markdown {
                crate::encoding::encode(&with_provenance(&f, &text, r, enc.ending)?, enc)
            } else {
                bytes.clone()
            };
            changes.push(Change::new(&dest, Vec::new(), after));
            changes.push(Change::remove(&f, bytes));
            rows.push_str(&format!(
                "| `{dest}` | `{f}` | {} | {} | {by} |\n",
                cell(r.today),
                cell(r.reason)
            ));
        }
    }
    changes.push(log_rows(root, archive, &rows)?);
    Ok(changes)
}

/// The change that adds `rows` (whole table rows, each ending in a newline) to the archive's
/// log, starting the log when the archive has none.
pub fn log_rows(root: &Path, archive: &str, rows: &str) -> Result<Change, String> {
    let log = format!("{archive}/{LOG}");
    let path = inside(root, &log).map_err(|e| e.to_string())?;
    let before = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("{log}: {e}")),
    };
    let mut text = String::from_utf8(before.clone()).map_err(|_| format!("{log} isn't UTF-8"))?;
    if text.trim().is_empty() {
        text = LOG_HEADER.to_owned();
    } else if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(rows);
    Ok(Change::new(&log, before, text.into_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Proposal, apply, undo};
    use std::time::Duration;

    fn retire_of<'a>(path: &'a str, by: Option<&'a str>) -> Retire<'a> {
        Retire {
            path,
            archive: "_archive",
            today: "2026-11-16",
            valid_until: Some("2026-11-16"),
            superseded_by: by,
            reason: "replaced by a newer rule | kept",
        }
    }

    fn run(root: &Path, changes: Vec<Change>) -> crate::Applied {
        let p = Proposal {
            title: "Retire".into(),
            why: "w".into(),
            changes,
        };
        apply(root, &p, Duration::ZERO).unwrap()
    }

    #[test]
    fn a_rule_moves_with_its_provenance_and_undo_puts_it_back() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::create_dir_all(r.join("rules")).unwrap();
        let old = "---\r\ntitle: Old\r\n---\r\nMerge on Fridays.\r\n";
        std::fs::write(r.join("rules/old.md"), old).unwrap();
        let changes = retire(r, &retire_of("rules/old.md", Some("[[rules/new]]"))).unwrap();
        let done = run(r, changes);
        assert!(!r.join("rules/old.md").exists(), "moved, not copied");
        let moved = std::fs::read_to_string(r.join("_archive/rules/old.md")).unwrap();
        assert_eq!(
            moved,
            "---\r\ntitle: Old\r\nvalid_until: 2026-11-16\r\nsuperseded_by: \"[[rules/new]]\"\r\n---\r\nMerge on Fridays.\r\n"
        );
        let log = std::fs::read_to_string(r.join("_archive/ARCHIVE-LOG.md")).unwrap();
        assert!(log.starts_with(LOG_HEADER));
        assert!(
            log.ends_with("| `_archive/rules/old.md` | `rules/old.md` | 2026-11-16 | replaced by a newer rule / kept | [[rules/new]] |\n"),
            "{log}"
        );
        undo(r, &done).unwrap();
        assert_eq!(
            std::fs::read_to_string(r.join("rules/old.md")).unwrap(),
            old
        );
        assert!(!r.join("_archive/rules/old.md").exists());
        assert!(!r.join("_archive/ARCHIVE-LOG.md").exists());
    }

    #[test]
    fn a_skill_moves_with_its_folder_and_keeps_its_date_in_metadata() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::create_dir_all(r.join("skills/tidy/scripts")).unwrap();
        std::fs::write(
            r.join("skills/tidy/SKILL.md"),
            "---\nname: tidy\ndescription: Tidies.\n---\n# Tidy\n",
        )
        .unwrap();
        std::fs::write(r.join("skills/tidy/scripts/run.py"), "print(1)\n").unwrap();
        std::fs::create_dir_all(r.join("_archive")).unwrap();
        std::fs::write(r.join("_archive/ARCHIVE-LOG.md"), "# Log\n| a | b |").unwrap();
        let mut ret = retire_of("skills/tidy/SKILL.md", None);
        ret.reason = "never used";
        run(r, retire(r, &ret).unwrap());
        let skill = std::fs::read_to_string(r.join("_archive/skills/tidy/SKILL.md")).unwrap();
        assert!(
            skill.contains("metadata:\n  valid_until: 2026-11-16\n"),
            "{skill}"
        );
        assert!(!skill.contains("superseded_by"));
        assert_eq!(
            std::fs::read_to_string(r.join("_archive/skills/tidy/scripts/run.py")).unwrap(),
            "print(1)\n"
        );
        assert!(!r.join("skills/tidy/scripts/run.py").exists());
        let log = std::fs::read_to_string(r.join("_archive/ARCHIVE-LOG.md")).unwrap();
        assert!(log.starts_with("# Log\n| a | b |\n| `_archive/skills/tidy/SKILL.md`"));
        assert_eq!(log.lines().count(), 4, "{log}");
    }

    #[test]
    fn a_note_with_no_frontmatter_gets_a_block_and_other_files_move_as_they_are() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::write(r.join("n.md"), "Just text.\n").unwrap();
        std::fs::write(r.join("t.py"), "x = 1\n").unwrap();
        run(r, retire(r, &retire_of("n.md", None)).unwrap());
        assert_eq!(
            std::fs::read_to_string(r.join("_archive/n.md")).unwrap(),
            "---\nvalid_until: 2026-11-16\n---\nJust text.\n"
        );
        run(r, retire(r, &retire_of("t.py", None)).unwrap());
        assert_eq!(
            std::fs::read_to_string(r.join("_archive/t.py")).unwrap(),
            "x = 1\n"
        );
    }

    #[test]
    fn several_items_write_the_log_once() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::write(r.join("a.md"), "a\n").unwrap();
        std::fs::write(r.join("b.md"), "b\n").unwrap();
        let c = retire_all(r, &[retire_of("a.md", None), retire_of("b.md", None)]).unwrap();
        assert_eq!(c.iter().filter(|c| c.path.ends_with(LOG)).count(), 1);
        run(r, c);
        let log = std::fs::read_to_string(r.join("_archive/ARCHIVE-LOG.md")).unwrap();
        assert!(log.contains("`a.md`") && log.contains("`b.md`"), "{log}");
        assert!(
            retire_all(r, &[retire_of("c.md", None), retire_of("c.md", None)]).is_err(),
            "a file named twice"
        );
    }

    #[test]
    fn refusals() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::create_dir_all(r.join("_archive")).unwrap();
        std::fs::write(r.join("a.md"), "a\n").unwrap();
        std::fs::write(r.join("_archive/a.md"), "older a\n").unwrap();
        assert!(
            retire(r, &retire_of("a.md", None))
                .unwrap_err()
                .contains("already there")
        );
        assert!(
            retire(r, &retire_of("_archive/a.md", None))
                .unwrap_err()
                .contains("already in the archive")
        );
        std::fs::write(r.join("b.md"), b"\xFF\n").unwrap();
        assert!(retire(r, &retire_of("b.md", None)).is_err());
    }
}
