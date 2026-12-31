//! The Library's editor (Stage 2 item 9): opening a file and saving it, by the editor spike's five
//! rules.
//!
//! 1. **Each file's own line ending.** The text goes to the editor exactly as it is, with the
//!    ending the editor should use for new lines.
//! 2. **Save the document's exact text.** What comes back is written as it is, with the file's
//!    byte-order mark put back.
//! 3. **No lossy decoding.** A file that isn't strict UTF-8 opens read-only.
//! 4. **No silent normalizing.** Nothing here touches endings, spaces or the final newline.
//! 5. **Skip saves that change nothing.**
//!
//! Saving goes through [`apply`](crate::apply): compare and swap against the hash the editor
//! opened, so a file changed on disk meanwhile is never overwritten. The editor gets the current
//! text and a [three-way merge](crate::merge) instead.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

use crate::encoding;
use crate::merge::{Merged, merge};
use crate::proposal::{Change, Proposal, Refused, apply, inside};

/// A file as the editor opens it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Opened {
    pub path: String,
    /// The text, without the byte-order mark.
    pub text: String,
    /// The line ending for new lines: the file's most common one.
    pub ending: String,
    pub bom: bool,
    /// The file's hash, for compare and swap when saving.
    pub hash: String,
}

fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn opened(rel: &str, bytes: &[u8]) -> Result<Opened, String> {
    let (text, enc) = encoding::decode(bytes).map_err(|e| format!("{rel}: {e}"))?;
    Ok(Opened {
        path: rel.to_owned(),
        text,
        ending: enc.ending.to_owned(),
        bom: enc.bom,
        hash: hash(bytes),
    })
}

/// Opens a file inside the workspace, or says why it can't be edited.
pub fn open(root: &Path, rel: &str) -> Result<Opened, String> {
    let path = inside(root, rel).map_err(|e| e.to_string())?;
    let bytes = sy_model::text::read_capped(path).map_err(|e| format!("{rel}: {e}"))?;
    opened(rel, &bytes)
}

/// What a save did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(tag = "outcome", rename_all = "lowercase")]
pub enum Saved {
    /// Written. `hash` is the file's new hash, for the next save.
    Written { hash: String },
    /// The text is what's on disk already: nothing written.
    Unchanged { hash: String },
    /// The file changed on disk since it was opened: nothing written. `current` is the file now
    /// (none when it was deleted), and `merge` the three-way merge of the edits on both sides.
    Moved {
        current: Option<Opened>,
        merge: Option<Merged>,
    },
    /// Something else changed the file a moment ago: nothing written; try again shortly.
    Busy,
}

/// Saves `text` over the file the editor opened at `base_hash`. `base_text`, when given, is the
/// text it opened, so a file that moved comes back with a merge.
pub fn save(
    root: &Path,
    rel: &str,
    base_hash: &str,
    base_text: Option<&str>,
    text: &str,
    quiet: Duration,
) -> Result<Saved, String> {
    let path = inside(root, rel).map_err(|e| e.to_string())?;
    let moved = |bytes: Option<Vec<u8>>| -> Result<Saved, String> {
        let current = bytes.map(|b| opened(rel, &b)).transpose()?;
        let merge = match (&current, base_text) {
            (Some(c), Some(base)) => Some(merge(base, text, &c.text)),
            _ => None,
        };
        Ok(Saved::Moved { current, merge })
    };
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return moved(None),
        Err(e) => return Err(format!("{rel}: {e}")),
    };
    if hash(&bytes) != base_hash {
        return moved(Some(bytes));
    }
    let (_, enc) = encoding::decode(&bytes).map_err(|e| format!("{rel}: {e}"))?;
    let after = encoding::encode(text, enc);
    if after == bytes {
        return Ok(Saved::Unchanged { hash: hash(&bytes) });
    }
    let new_hash = hash(&after);
    let proposal = Proposal {
        title: format!("Edit {rel}"),
        why: "edited in the Library".to_owned(),
        changes: vec![Change::new(rel, bytes, after)],
    };
    match apply(root, &proposal, quiet) {
        Ok(_) => Ok(Saved::Written { hash: new_hash }),
        Err(Refused::Moved(_)) => moved(std::fs::read(&path).ok()),
        Err(Refused::Busy(_)) => Ok(Saved::Busy),
        Err(Refused::Io(e) | Refused::Sealed(e)) => Err(e),
        Err(e @ Refused::Clash(..)) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE_CASES: [&[u8]; 9] = [
        b"plain\n",
        b"crlf\r\nlines\r\n",
        b"lone\rcr\r",
        b"mixed\r\n\nendings\r\n",
        b"\xEF\xBB\xBFwith a BOM\r\n",
        b"no final newline",
        b"trailing spaces   \n\ttabs\t\n",
        b"",
        b"\xE2\x80\x8Bzero-width, \xC3\xA9 composed, e\xCC\x81 decomposed\n",
    ];

    #[test]
    fn opening_and_saving_unchanged_changes_no_byte() {
        let ws = tempfile::tempdir().unwrap();
        for (i, bytes) in EDGE_CASES.iter().enumerate() {
            let rel = format!("{i}.md");
            std::fs::write(ws.path().join(&rel), bytes).unwrap();
            let o = open(ws.path(), &rel).unwrap();
            let saved = save(ws.path(), &rel, &o.hash, None, &o.text, Duration::ZERO).unwrap();
            assert_eq!(saved, Saved::Unchanged { hash: o.hash }, "{rel}");
            assert_eq!(&std::fs::read(ws.path().join(&rel)).unwrap(), bytes);
        }
    }

    #[test]
    fn an_edit_keeps_the_bom_and_the_rest_of_the_bytes() {
        let ws = tempfile::tempdir().unwrap();
        let p = ws.path().join("a.md");
        std::fs::write(&p, b"\xEF\xBB\xBFone\r\ntwo\r\n").unwrap();
        let o = open(ws.path(), "a.md").unwrap();
        assert_eq!((o.ending.as_str(), o.bom), ("\r\n", true));
        let text = o.text.replace("two", "TWO");
        let Saved::Written { hash } =
            save(ws.path(), "a.md", &o.hash, None, &text, Duration::ZERO).unwrap()
        else {
            panic!("not written")
        };
        assert_eq!(std::fs::read(&p).unwrap(), b"\xEF\xBB\xBFone\r\nTWO\r\n");
        assert_eq!(open(ws.path(), "a.md").unwrap().hash, hash);
    }

    #[test]
    fn a_file_changed_meanwhile_is_merged_not_overwritten() {
        let ws = tempfile::tempdir().unwrap();
        let p = ws.path().join("a.md");
        std::fs::write(&p, "one\ntwo\nthree\n").unwrap();
        let o = open(ws.path(), "a.md").unwrap();
        std::fs::write(&p, "one\ntwo\nthree\nfour\n").unwrap();
        let mine = "ONE\ntwo\nthree\n";
        let saved = save(
            ws.path(),
            "a.md",
            &o.hash,
            Some(&o.text),
            mine,
            Duration::ZERO,
        )
        .unwrap();
        let Saved::Moved {
            current: Some(current),
            merge: Some(merged),
        } = saved
        else {
            panic!("not moved: {saved:?}")
        };
        assert_eq!(current.text, "one\ntwo\nthree\nfour\n");
        assert_eq!(merged.clean().as_deref(), Some("ONE\ntwo\nthree\nfour\n"));
        assert_eq!(std::fs::read(&p).unwrap(), b"one\ntwo\nthree\nfour\n");
        // Saving the merge over the current hash goes through.
        let merged = merged.clean().unwrap();
        let saved = save(
            ws.path(),
            "a.md",
            &current.hash,
            None,
            &merged,
            Duration::ZERO,
        )
        .unwrap();
        assert!(matches!(saved, Saved::Written { .. }));
    }

    #[test]
    fn invalid_utf8_and_paths_outside_are_refused() {
        let ws = tempfile::tempdir().unwrap();
        std::fs::write(ws.path().join("bad.md"), b"ok \xFF no").unwrap();
        assert!(open(ws.path(), "bad.md").unwrap_err().contains("UTF-8"));
        assert!(open(ws.path(), "../x.md").is_err());
        assert!(save(ws.path(), "/etc/hosts", "h", None, "x", Duration::ZERO).is_err());
    }

    #[test]
    fn a_recent_outside_change_is_busy() {
        let ws = tempfile::tempdir().unwrap();
        std::fs::write(ws.path().join("a.md"), "one\n").unwrap();
        let o = open(ws.path(), "a.md").unwrap();
        let saved = save(
            ws.path(),
            "a.md",
            &o.hash,
            None,
            "two\n",
            Duration::from_secs(60),
        );
        assert_eq!(saved.unwrap(), Saved::Busy);
    }
}
