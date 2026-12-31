//! The writer (Stage 1 item 8): the only path that changes workspace files. Every change is a
//! proposal with a diff, applied or rejected as a whole.
//!
//! - **Byte safety** (editor round-trip spike): strict UTF-8, the BOM and each file's own line
//!   ending kept, nothing normalized; edits replace exact ranges, so no other byte moves.
//! - **Frontmatter** (D79): only the lines of the keys that change, in D74 form.
//! - **Applying** (watch-guard spike): compare and swap, a quiet period, atomic writes, unchanged
//!   files skipped, all or nothing, and undo.
//! - **File names** (`names`): new ones in lowercase, and never two that differ only by case.
//! - **Generated text is Linter-clean:** a fixed point of the workspace's enabled Linter rules.
//! - **JSON fields** change in place (`json`), and **saved proposals** wait for review in the
//!   app's data folder (`store`).
//! - **Every proposal from Synapse's agent** carries its review context and an evaluator record,
//!   which becomes a change-ledger row when it is applied (`ledger`, Stage L L1.5).
//! - **A baton's Live handoff fields** change in place, one line each (`baton`, Stage L L5.7).
//! - **A course correction** carries a notice, written beside its change when it is applied
//!   (`correction`, Stage L L3.7).
//! - **Retiring an item** moves it to the archive with its provenance (`archive`, Stage L L7.1).
//! - **Where an adopted item came from** (`provenance`, Stage L L2.6): its lock entry and its
//!   change-ledger row, and the proposal that adopted it, which `ledger::revert` takes back.
//! - **The Library's editor** opens and saves files by the same rules (`editor`), with a
//!   three-way merge when a file changed meanwhile (`merge`).
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, item 8 (E6).

pub mod archive;
pub mod baton;
pub mod baton_fix;
pub mod correction;
pub mod editor;
pub mod edits;
pub mod encoding;
pub mod frontmatter;
pub mod json;
pub mod keys;
pub mod ledger;
pub mod lifecycle;
pub mod linter;
pub mod merge;
pub mod names;
pub mod proposal;
pub mod provenance;
pub mod sealed;
pub mod sources;
pub mod store;

use std::path::Path;

pub use proposal::{Applied, Change, Proposal, Refused, apply, undo};

/// Reads a file the writer may change: inside the workspace and strict UTF-8, or an error naming
/// why it's read-only.
fn read(root: &Path, rel: &str) -> Result<(Vec<u8>, String, encoding::Encoding), String> {
    let path = proposal::inside(root, rel).map_err(|e| e.to_string())?;
    let bytes = sy_model::text::read_capped(path).map_err(|e| format!("{rel}: {e}"))?;
    let (text, enc) = encoding::decode(&bytes).map_err(|e| format!("{rel}: {e}"))?;
    Ok((bytes, text, enc))
}

/// A change that sets one frontmatter key (D79).
pub fn set_frontmatter(
    root: &Path,
    rel: &str,
    key: &str,
    value: &frontmatter::FmValue,
) -> Result<Change, String> {
    let (bytes, text, enc) = read(root, rel)?;
    let out = frontmatter::set(&text, key, value, enc.ending).map_err(|e| format!("{rel}: {e}"))?;
    Ok(Change::new(rel, bytes, encoding::encode(&out, enc)))
}

/// A change that sets `key` under the mapping `parent` (`relations.contradicts`), D79. A file
/// with no frontmatter gets a new block at the top holding only that key, so the review shows
/// exactly what is added.
pub fn set_frontmatter_in(
    root: &Path,
    rel: &str,
    parent: &str,
    key: &str,
    value: &frontmatter::FmValue,
) -> Result<Change, String> {
    let (bytes, text, enc) = read(root, rel)?;
    let e = enc.ending;
    let text = if frontmatter::has_block(&text) {
        text
    } else {
        format!("---{e}---{e}{text}")
    };
    let out = frontmatter::set_value_in(&text, parent, key, value, e)
        .map_err(|x| format!("{rel}: {x}"))?;
    Ok(Change::new(rel, bytes, encoding::encode(&out, enc)))
}

/// A change that removes one frontmatter key (D79).
pub fn remove_frontmatter(root: &Path, rel: &str, key: &str) -> Result<Change, String> {
    let (bytes, text, enc) = read(root, rel)?;
    Ok(Change::new(
        rel,
        bytes,
        encoding::encode(&frontmatter::remove(&text, key), enc),
    ))
}

/// Changes that set every slot of `<node>.<field>` to `value` in the given files (model §7.1).
/// Files without such a slot give no change.
pub fn set_slots(
    root: &Path,
    files: &[String],
    node: &str,
    field: &str,
    value: &str,
) -> Result<Vec<Change>, String> {
    let mut out = Vec::new();
    for rel in files {
        let Ok((bytes, text, enc)) = read(root, rel) else {
            continue;
        };
        if !text.contains("sy:fact") {
            continue;
        }
        let (new, n) =
            edits::set_slots(&text, node, field, value).map_err(|e| format!("{rel}: {e}"))?;
        if n > 0 {
            out.push(Change::new(rel, bytes, encoding::encode(&new, enc)));
        }
    }
    Ok(out)
}

/// A change that regenerates every `<id>` view in one file. The lines must already be
/// Linter-clean, so Obsidian's Linter has nothing to change when the file is next saved.
pub fn set_view(
    root: &Path,
    rel: &str,
    id: &str,
    lines: &str,
    rules: &linter::Rules,
) -> Result<Option<Change>, String> {
    if !rules.is_clean(lines) {
        return Err(format!(
            "the view {id} isn't Linter-clean: the workspace's rules would change it to {:?}",
            rules.apply(lines)
        ));
    }
    let (bytes, text, enc) = read(root, rel)?;
    let (new, n) =
        edits::set_view(&text, id, lines, enc.ending).map_err(|e| format!("{rel}: {e}"))?;
    Ok((n > 0).then(|| Change::new(rel, bytes, encoding::encode(&new, enc))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use frontmatter::FmValue;

    #[test]
    fn a_frontmatter_proposal_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        let original = b"\xEF\xBB\xBF---\r\ntitle: Note\r\n---\r\nBody\r\n";
        std::fs::write(r.join("n.md"), original).unwrap();
        let c = set_frontmatter(r, "n.md", "status", &FmValue::Text("active".into())).unwrap();
        assert_eq!(
            c.after,
            b"\xEF\xBB\xBF---\r\ntitle: Note\r\nstatus: active\r\n---\r\nBody\r\n"
        );
        let p = Proposal {
            title: "Set status".into(),
            why: "test".into(),
            changes: vec![c],
        };
        let done = apply(r, &p, std::time::Duration::ZERO).unwrap();
        undo(r, &done).unwrap();
        assert_eq!(std::fs::read(r.join("n.md")).unwrap(), original);
    }

    #[test]
    fn invalid_utf8_is_read_only() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("bad.md"), b"---\ntitle: \xFF\n---\n").unwrap();
        let err =
            set_frontmatter(dir.path(), "bad.md", "a", &FmValue::Text("b".into())).unwrap_err();
        assert!(err.contains("UTF-8"), "{err}");
    }

    #[test]
    fn views_must_be_linter_clean() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("v.md"),
            "<!-- sy:view p -->\n<!-- /sy:view -->\n",
        )
        .unwrap();
        let rules = linter::Rules {
            enabled: vec!["trailing-spaces"],
            unknown: vec![],
        };
        assert!(
            set_view(dir.path(), "v.md", "p", "- a  ", &rules)
                .unwrap_err()
                .contains("Linter-clean")
        );
        let c = set_view(dir.path(), "v.md", "p", "- a", &rules)
            .unwrap()
            .unwrap();
        assert_eq!(c.after, b"<!-- sy:view p -->\n- a\n<!-- /sy:view -->\n");
    }
}
