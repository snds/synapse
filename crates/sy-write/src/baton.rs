//! A baton's Live handoff fields, changed in place (Stage L item L5.7; plan 18 §6.2; D57).
//!
//! A baton (`SESSION-STATE.md`) keeps its standing fields as labelled bullets in its Live handoff
//! section: `- **Next action**: …`. A handoff sets some of them for the next agent. This module
//! makes that one change, and only that change:
//!
//! - **Only the named fields.** Each field's bullet is its first line and the indented lines under
//!   it. Its label is kept as written (`TL;DR (for future agent)` stays); only the text after the
//!   label changes. Every other byte of the file stays as it was.
//! - **A missing field is added** at the end of the Live handoff's bullets.
//! - **One line each, plain text.** A value with a line break, a marker (`<!--`) or a heading
//!   can't be written: a handoff field is typed text, never a pasted block (security review LS6).
//! - **Marked regions are left alone.** A field inside, or holding, a `sy:` marker region (a view,
//!   a fact, a pinned block) is refused rather than rewritten.
//!
//! The result is a [`Change`]; a caller wraps it in a proposal, so compare-and-swap and undo apply
//! as for every other write.

use std::path::Path;

use crate::Change;

/// The longest value a field may take, in characters.
pub const MAX_VALUE: usize = 2_000;

/// A change that sets each `(label, value)` field in the baton's Live handoff, or none when they
/// already read so.
pub fn set_fields(
    root: &Path,
    rel: &str,
    fields: &[(String, String)],
) -> Result<Option<Change>, String> {
    let (bytes, text, enc) = crate::read(root, rel)?;
    let out = set_fields_text(&text, fields, enc.ending).map_err(|e| format!("{rel}: {e}"))?;
    if out == text {
        return Ok(None);
    }
    Ok(Some(Change::new(
        rel,
        bytes,
        crate::encoding::encode(&out, enc),
    )))
}

/// The same, on text: `ending` is the file's own line ending, used for an added bullet.
pub fn set_fields_text(
    text: &str,
    fields: &[(String, String)],
    ending: &str,
) -> Result<String, String> {
    for (label, value) in fields {
        check(label, value)?;
    }
    let lines = lines(text);
    let (from, to) = live_handoff(&lines).ok_or(
        "it has no Live handoff section, so there is nowhere to write the handoff (batons.template)",
    )?;
    let (regions, _) = sy_model::markers::scan(text);
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    let bullets = bullets(&lines, from, to, text.len());
    for (label, value) in fields {
        let want = key(label);
        let found = bullets
            .iter()
            .find(|b| label_of(&text[b.start..b.end]).is_some_and(|(l, _)| key(l) == want));
        match found {
            Some(b) => {
                let end = field_end(text, b);
                if regions
                    .iter()
                    .any(|r| r.whole.0 < end && b.start < r.whole.1)
                {
                    return Err(format!(
                        "the {label} field is in a marked region, which only its owner rewrites"
                    ));
                }
                let old = &text[b.start..end];
                let first = old.lines().next().unwrap_or("");
                let (_, after_label) = label_of(old).unwrap_or_default();
                let head = &first[..first.len() - after_label.len()];
                let line = if after_label.starts_with(':') {
                    format!("{head}: {value}")
                } else if head.ends_with(":**") {
                    format!("{head} {value}")
                } else {
                    format!("{head}: {value}")
                };
                let new = format!("{line}{}", ending_of(old, ending));
                if old != new {
                    edits.push((b.start, end, new));
                }
            }
            None => added.push(format!("- **{}**: {value}{ending}", label.trim())),
        }
    }
    if !added.is_empty() {
        let at = bullets.last().map_or_else(
            || lines.get(from).map_or(text.len(), |&(a, _)| a),
            |b| field_end(text, b),
        );
        // An added bullet goes on a line of its own.
        let prefix = if at > 0 && !text[..at].ends_with('\n') && !text[..at].ends_with('\r') {
            ending
        } else {
            ""
        };
        edits.push((at, at, format!("{prefix}{}", added.concat())));
    }
    crate::edits::replace_ranges(text, &edits)
}

fn check(label: &str, value: &str) -> Result<(), String> {
    let l = label.trim();
    if l.is_empty() || l.contains(['\n', '\r', '*']) || l.len() > 80 {
        return Err(format!("{label:?} isn't a field label"));
    }
    if value.trim().is_empty() {
        return Err(format!("the {l} field needs a value"));
    }
    if value.contains(['\n', '\r']) {
        return Err(format!("the {l} field is one line"));
    }
    if value.contains("<!--") {
        return Err(format!("the {l} field can't hold a marker"));
    }
    if value.chars().count() > MAX_VALUE {
        return Err(format!("the {l} field is over {MAX_VALUE} characters"));
    }
    Ok(())
}

/// A label compared loosely: case, a trailing colon and a parenthesised note don't count.
fn key(label: &str) -> String {
    let l = label.trim().trim_end_matches(':');
    let l = l.split(" (").next().unwrap_or(l);
    l.trim().to_lowercase()
}

/// A bullet's label and the rest of its first line after the closing `**`.
fn label_of(bullet: &str) -> Option<(&str, &str)> {
    let first = bullet.lines().next().unwrap_or("");
    let (label, rest) = first.strip_prefix("- **")?.split_once("**")?;
    Some((label, rest))
}

/// The line ending a replaced field keeps: the one its first line ended with, else the file's.
fn ending_of<'a>(old: &'a str, ending: &'a str) -> &'a str {
    let first = old.split_inclusive('\n').next().unwrap_or("");
    if first.ends_with("\r\n") {
        "\r\n"
    } else if first.ends_with('\n') {
        "\n"
    } else if first.is_empty() {
        ending
    } else {
        ""
    }
}

/// Where a field's text ends: its first line, and the indented lines right under it.
fn field_end(text: &str, b: &Run) -> usize {
    let run = &text[b.start..b.end];
    let mut at = b.start;
    for (k, line) in run.split_inclusive('\n').enumerate() {
        let bare = line.trim_end_matches(['\n', '\r']);
        let more = bare.starts_with(' ') || bare.starts_with('\t');
        if k > 0 && (!more || bare.trim().is_empty()) {
            break;
        }
        at += line.len();
    }
    at
}

/// Each line with its byte offset; each keeps its ending.
fn lines(text: &str) -> Vec<(usize, &str)> {
    let mut at = 0;
    text.split_inclusive('\n')
        .map(|l| {
            let s = at;
            at += l.len();
            (s, l)
        })
        .collect()
}

fn heading_level(line: &str) -> usize {
    let n = line.chars().take_while(|&c| c == '#').count();
    if n > 0 && line[n..].starts_with(' ') {
        n
    } else {
        0
    }
}

/// The Live handoff's lines: after its heading, to the next heading at its level or above.
fn live_handoff(ls: &[(usize, &str)]) -> Option<(usize, usize)> {
    let start = ls
        .iter()
        .position(|(_, l)| heading_level(l) > 0 && l.to_lowercase().contains("live handoff"))?;
    let level = heading_level(ls[start].1);
    let end = ls
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, (_, l))| {
            let h = heading_level(l);
            h > 0 && h <= level
        })
        .map_or(ls.len(), |(k, _)| k);
    Some((start + 1, end))
}

struct Run {
    start: usize,
    end: usize,
}

/// Top-level bullets between `from` and `to`, each with its indented continuation lines.
fn bullets(ls: &[(usize, &str)], from: usize, to: usize, end: usize) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut open: Option<usize> = None;
    for &(at, line) in ls.iter().take(to).skip(from) {
        let bare = line.trim_end_matches(['\n', '\r']);
        let indented = bare.starts_with(' ') || bare.starts_with('\t');
        if bare.starts_with("- ") {
            if let Some(s) = open.take() {
                out.push(Run { start: s, end: at });
            }
            open = Some(at);
        } else if !indented
            && !bare.trim().is_empty()
            && let Some(s) = open.take()
        {
            out.push(Run { start: s, end: at });
        }
    }
    if let Some(s) = open {
        let stop = ls.get(to).map_or(end, |&(at, _)| at);
        out.push(Run {
            start: s,
            end: stop,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BATON: &str = "# SESSION-STATE\n\n## Current state\n\n### Live handoff (the baton)\n\n- **TL;DR (for future agent)**: a tray app\n- **Next action**: build L5.6\n  - with the guard\n- **Open decisions**: see asks\n- [An ask](asks.md#a) — answer\n- **Blocked on**: nothing\n\n### Environment\n- **Context profile**: `personal-solo`\n- **Next action**: not this one\n";

    fn f(l: &str, v: &str) -> Vec<(String, String)> {
        vec![(l.to_owned(), v.to_owned())]
    }

    #[test]
    fn only_the_named_field_changes() {
        let out =
            set_fields_text(BATON, &f("Next action", "accept the handoff h-1"), "\n").unwrap();
        assert_eq!(
            out,
            BATON.replace(
                "- **Next action**: build L5.6\n  - with the guard\n",
                "- **Next action**: accept the handoff h-1\n"
            )
        );
        assert!(
            out.contains("- **Next action**: not this one"),
            "outside the Live handoff stays"
        );
    }

    #[test]
    fn labels_are_kept_as_written_and_matched_loosely() {
        let out = set_fields_text(BATON, &f("TL;DR", "a coordination hub"), "\n").unwrap();
        assert!(out.contains("- **TL;DR (for future agent)**: a coordination hub\n"));
        let out = set_fields_text(BATON, &f("blocked on", "Sean"), "\n").unwrap();
        assert!(out.contains("- **Blocked on**: Sean\n\n### Environment"));
    }

    #[test]
    fn a_missing_field_is_added_after_the_last_bullet() {
        let out = set_fields_text(BATON, &f("Last action", "handed to Codex"), "\n").unwrap();
        assert!(
            out.contains(
                "- **Blocked on**: nothing\n- **Last action**: handed to Codex\n\n### Environment"
            ),
            "{out}"
        );
    }

    #[test]
    fn crlf_files_keep_crlf() {
        let crlf = BATON.replace('\n', "\r\n");
        let out = set_fields_text(&crlf, &f("Last action", "x"), "\r\n").unwrap();
        assert!(out.contains("- **Last action**: x\r\n"));
        let out = set_fields_text(&crlf, &f("Next action", "y"), "\r\n").unwrap();
        assert!(out.contains("- **Next action**: y\r\n- **Open decisions**"));
        assert!(!out.replace("\r\n", "").contains('\n'), "no bare LF added");
    }

    #[test]
    fn values_are_one_plain_line() {
        for bad in ["two\nlines", "<!-- sy:view x -->", "", "   "] {
            assert!(
                set_fields_text(BATON, &f("Next action", bad), "\n").is_err(),
                "{bad:?}"
            );
        }
        let long = "x".repeat(MAX_VALUE + 1);
        assert!(set_fields_text(BATON, &f("Next action", &long), "\n").is_err());
    }

    #[test]
    fn a_baton_without_a_live_handoff_is_refused() {
        let e = set_fields_text(
            "# Notes\n\n- **Next action**: x\n",
            &f("Next action", "y"),
            "\n",
        )
        .unwrap_err();
        assert!(e.contains("Live handoff"), "{e}");
    }

    #[test]
    fn a_field_in_a_marked_region_is_refused() {
        let t = "### Live handoff\n\n- **Open decisions**: asks\n<!-- sy:view asks -->\n- [a](asks.md)\n<!-- /sy:view -->\n- **Next action**: x\n";
        assert!(set_fields_text(t, &f("Next action", "y"), "\n").is_ok());
        let t2 = "### Live handoff\n\n- **Next action**: x\n  <!-- sy:view asks -->\n  - a\n  <!-- /sy:view -->\n";
        let e = set_fields_text(t2, &f("Next action", "y"), "\n").unwrap_err();
        assert!(e.contains("marked region"), "{e}");
    }

    #[test]
    fn writes_through_a_proposal_and_undoes() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("p")).unwrap();
        std::fs::write(d.path().join("p/SESSION-STATE.md"), BATON).unwrap();
        let c = set_fields(d.path(), "p/SESSION-STATE.md", &f("Next action", "z"))
            .unwrap()
            .unwrap();
        let p = crate::Proposal {
            title: "handoff".into(),
            why: "test".into(),
            changes: vec![c],
        };
        let done = crate::apply(d.path(), &p, std::time::Duration::ZERO).unwrap();
        assert!(
            std::fs::read_to_string(d.path().join("p/SESSION-STATE.md"))
                .unwrap()
                .contains("- **Next action**: z\n")
        );
        crate::undo(d.path(), &done).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.path().join("p/SESSION-STATE.md")).unwrap(),
            BATON
        );
        assert!(
            set_fields(d.path(), "p/SESSION-STATE.md", &f("Blocked on", "nothing"))
                .unwrap()
                .is_none(),
            "no change when it already reads so"
        );
    }
}
