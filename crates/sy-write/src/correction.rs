//! Course corrections (Stage L item L3.7; plan 18 §3.3 and §5.3; D245).
//!
//! A course correction is a proposal Synapse's agent makes to keep the workspace in line with its
//! rules. It is an ordinary proposal with three more promises:
//!
//! - **It names the rule it serves.** The notice carries the rule, and Synapse's harness (L1.4)
//!   has already refused a change that names none.
//! - **It writes only the workspace's own files.** A correction carries Synapse's fence, so a
//!   change to a project's files is refused when it is saved and again when it is applied (LS7).
//! - **It is announced.** The proposal carries a [`Notice`]. When the proposal is applied, the
//!   notice is written to `.sy/notices/<id>.json` in the same all-or-nothing write as the change
//!   and its change-ledger row ([`crate::ledger::apply`]). `sy prime` shows it once to the next
//!   session in its scope. Undo takes the notice back out with the change.
//!
//! The notice is finished at apply time: its id and `created` come from that moment, its
//! `change` names the ledger row, and its `paths` are the files the correction left in place.
//!
//! Reference: `docs/stage-l/corrections.md`.

use std::path::Path;

use sy_model::notice::{NOTICES_DIR, Notice, RECORDS, Scope};

use crate::proposal::{Change, Proposal, Refused, inside};
use crate::store::{Fence, Record, Saved, SavedChange};

/// The notices' folder, workspace-relative.
pub fn dir() -> String {
    format!("{RECORDS}/{NOTICES_DIR}")
}

/// A notice's record, workspace-relative: `.sy/notices/<id>.json`.
pub fn path(id: &str) -> String {
    format!("{}/{id}.json", dir())
}

/// The most characters each of a notice's lines may have (`notice.schema.json`).
pub const MAX_LINE: usize = 200;

/// The most paths a notice lists; the rest are in the proposal.
pub const MAX_PATHS: usize = 12;

/// What the agent said about its correction. Any line it leaves out is written from the
/// proposal: what changed from its title, why from its reason, and what to do from the rule.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub changed: Option<String>,
    pub why: Option<String>,
    pub todo: Option<String>,
    /// Who should be told: the whole workspace (the default), one project or one surface.
    pub scope: Option<Scope>,
}

/// One line for a notice: spaces for line breaks, trimmed, and cut to [`MAX_LINE`] characters.
fn line(s: &str) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= MAX_LINE {
        return flat;
    }
    let mut out: String = flat.chars().take(MAX_LINE - 1).collect();
    out = out.trim_end().to_owned();
    out.push('…');
    out
}

/// The first sentence of a text, as one line.
fn first_sentence(s: &str) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = flat
        .char_indices()
        .find(|(i, c)| {
            matches!(c, '.' | '!' | '?')
                && flat[i + c.len_utf8()..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace)
        })
        .map_or(flat.len(), |(i, c)| i + c.len_utf8());
    line(&flat[..end])
}

/// A record id from a title: lowercase letters, digits and dashes.
fn slug(s: &str, max: usize) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= max {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    if out.len() < 2 {
        "correction".to_owned()
    } else {
        out
    }
}

/// The notice a correction proposal carries until it is applied. `rule` is the workspace rule
/// the correction serves, as Synapse's harness accepted it. Its id and time are the draft's; the
/// apply sets both again.
pub fn compose(p: &Proposal, rule: &str, said: &Said, created: &str) -> Result<Notice, String> {
    let given = |v: &Option<String>| v.as_deref().map(line).filter(|s| !s.is_empty());
    let rule = line(rule);
    let n = Notice {
        id: slug(&p.title, 40),
        created: created.to_owned(),
        changed: given(&said.changed).unwrap_or_else(|| line(&p.title)),
        why: given(&said.why).unwrap_or_else(|| first_sentence(&p.why)),
        todo: given(&said.todo)
            .unwrap_or_else(|| line(&format!("Follow {rule} when you write here."))),
        rule,
        scope: said.scope.clone().unwrap_or_else(Scope::workspace),
        paths: Vec::new(),
        change: None,
        seen_by: Vec::new(),
    };
    n.check()?;
    Ok(n)
}

/// Why a correction can't be saved, or nothing. A correction is Synapse's own write: it carries
/// Synapse's fence (so no project file, LS7), a `correct` record (so the change ledger judges
/// it), and a notice that fits its schema. It never writes a notice itself; the apply does.
pub fn check(
    p: &Proposal,
    notice: &Notice,
    fence: Option<&Fence>,
    record: Option<&Record>,
) -> Result<(), String> {
    notice.check()?;
    let Some(fence) = fence else {
        return Err(
            "a course correction is Synapse's own write, so it carries Synapse's fence".to_owned(),
        );
    };
    fence.check_changes(p.effective())?;
    match record {
        Some(r) if r.origin == "correct" => {}
        Some(r) => {
            return Err(format!(
                "a notice announces a course correction, but this change's origin is {:?}, not \"correct\"",
                r.origin
            ));
        }
        None => {
            return Err(
                "a course correction needs its change record, so the change ledger can judge it"
                    .to_owned(),
            );
        }
    }
    let prefix = format!("{}/", dir());
    if let Some(c) = p.effective().find(|c| c.path.starts_with(&prefix)) {
        return Err(format!(
            "{} is a notice; only the engine writes notices, when a correction is applied",
            c.path
        ));
    }
    Ok(())
}

/// A notice's record text: pretty JSON and a final line break, the same bytes for the same notice.
pub fn text(n: &Notice) -> String {
    let mut s = serde_json::to_string_pretty(n).unwrap_or_default();
    s.push('\n');
    s
}

/// The id a notice is written under: the day and the draft's id, with a number after it when a
/// notice of that name is already there.
fn free_id(root: &Path, draft: &str, ts: &str) -> String {
    let day: String = ts.chars().take(10).filter(char::is_ascii_digit).collect();
    let mut base = format!("{day}-{draft}");
    base.truncate(58);
    let base = base.trim_end_matches('-').to_owned();
    let taken = |id: &str| inside(root, &path(id)).is_ok_and(|p| p.exists());
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !taken(id))
        .expect("a free id")
}

/// The notice a correction writes when it is applied now, and the change that writes it: none
/// when the proposal carries no notice, or already writes it (applied again after an undo).
/// `ts` is the apply's time; `change` is the ledger row the apply writes.
pub fn written(
    root: &Path,
    saved: &Saved,
    proposal: &Proposal,
    ts: &str,
    change: Option<&str>,
) -> Result<Option<(Notice, Change)>, Refused> {
    let Some(draft) = &saved.notice else {
        return Ok(None);
    };
    let prefix = format!("{}/", dir());
    if proposal.changes.iter().any(|c| c.path.starts_with(&prefix)) {
        return Ok(None);
    }
    let mut n = draft.clone();
    n.id = free_id(root, &draft.id, ts);
    n.created = ts.to_owned();
    n.change = change.map(str::to_owned);
    n.paths = proposal
        .effective()
        .filter(|c| !c.removes && c.path != crate::ledger::LEDGER)
        .map(|c| c.path.clone())
        .take(MAX_PATHS)
        .collect();
    n.seen_by.clear();
    n.check().map_err(Refused::Io)?;
    let rel = path(&n.id);
    inside(root, &rel)?;
    let change = Change::new(&rel, Vec::new(), text(&n).into_bytes());
    Ok(Some((n, change)))
}

/// After the apply: the proposal keeps the notice as written, and the change that wrote it, so
/// undo takes it back out with the rest.
pub fn keep(saved: &mut Saved, n: Notice, c: &Change) {
    saved.changes.retain(|s| s.path != c.path);
    saved.changes.push(SavedChange {
        path: c.path.clone(),
        before_hash: c.before_hash.clone(),
        after_hash: c.after_hash.clone(),
        before: String::new(),
        after: String::from_utf8_lossy(&c.after).into_owned(),
        removes: false,
    });
    saved.notice = Some(n);
}

/// Whether a saved proposal is a course correction: it carries a notice.
pub fn is_correction(saved: &Saved) -> bool {
    saved.notice.is_some()
}

/// The workspace paths a correction touches: every file it writes, moves to or removes, but not
/// the ledger or its own notice. A directions refresh looks at these (`sy_direct::corrections`).
pub fn touched(saved: &Saved) -> Vec<String> {
    let prefix = format!("{}/", dir());
    let mut out: Vec<String> = saved
        .changes
        .iter()
        .map(|c| c.path.clone())
        .filter(|p| p != crate::ledger::LEDGER && !p.starts_with(&prefix))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Fenced, Meta, Store};
    use serde_json::json;
    use std::time::Duration;

    fn fence() -> Fence {
        Fence {
            by: "Synapse's agent".into(),
            refuse: vec![Fenced {
                glob: "07-projects/**".into(),
                why: "a project's own files".into(),
            }],
            batons: false,
        }
    }

    fn record() -> Record {
        Record {
            origin: "correct".into(),
            class: "route".into(),
            guess: "Agents find the notes in 08-knowledge.".into(),
            test: json!({"type": "repeat", "pattern": "notes-in-projects"}),
            window_days: 14,
            surface: "synapse".into(),
            family: "claude".into(),
            device: "mbp".into(),
            fires: None,
            window_sessions: None,
            baseline: None,
            note: None,
            ledger_id: None,
            ledger_ts: None,
        }
    }

    fn moved(r: &Path) -> Proposal {
        std::fs::create_dir_all(r.join("notes")).unwrap();
        std::fs::write(r.join("notes/tokens.md"), "# Tokens\n").unwrap();
        Proposal {
            title: "Move the tokens note to 08-knowledge".into(),
            why: "Learned domain insight lives in 08-knowledge. It was loose in notes.".into(),
            changes: vec![
                Change::new("08-knowledge/tokens.md", vec![], b"# Tokens\n".to_vec()),
                Change::remove("notes/tokens.md", b"# Tokens\n".to_vec()),
            ],
        }
    }

    fn meta(p: &Proposal, said: &Said) -> Meta {
        Meta {
            fence: Some(fence()),
            review: None,
            record: Some(record()),
            notice: Some(
                compose(
                    p,
                    "02-shared-references/workspace-ontology.md#routing-map",
                    said,
                    "2026-11-16T10:00:00Z",
                )
                .unwrap(),
            ),
            asked: None,
        }
    }

    #[test]
    fn a_notice_is_written_with_its_change_and_undo_takes_it_out() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let r = ws.path();
        let p = moved(r);
        let said = Said {
            todo: Some("Save lessons in 08-knowledge.".into()),
            ..Said::default()
        };
        let store = Store::at(data.path());
        let mut saved = store
            .save_with(&p, "2026-11-16T10:00:00Z", &meta(&p, &said))
            .unwrap();
        assert!(is_correction(&saved));
        assert!(!r.join(dir()).exists(), "nothing written before apply");

        let done =
            crate::ledger::apply(r, &mut saved, Duration::ZERO, "2026-11-16T10:05:00Z").unwrap();
        let n = saved.notice.clone().unwrap();
        assert_eq!(n.id, "20261116-move-the-tokens-note-to-08-knowledge");
        assert_eq!(n.created, "2026-11-16T10:05:00Z");
        assert_eq!(
            n.change.as_deref(),
            saved.record.as_ref().unwrap().ledger_id.as_deref()
        );
        assert_eq!(n.paths, ["08-knowledge/tokens.md"]);
        assert_eq!(n.changed, "Move the tokens note to 08-knowledge");
        assert_eq!(n.why, "Learned domain insight lives in 08-knowledge.");
        assert_eq!(n.todo, "Save lessons in 08-knowledge.");
        let written: Vec<&str> = done.written.iter().map(|c| c.path.as_str()).collect();
        assert!(written.contains(&path(&n.id).as_str()), "{written:?}");
        // The record reads back through the model's loader, schema and all.
        let (_, notices) = sy_model::notice::load(&r.join(RECORDS)).unwrap();
        assert_eq!(notices, std::slice::from_ref(&n));

        saved.state = crate::store::State::Applied;
        saved.written = done.written.iter().map(|c| c.path.clone()).collect();
        store.update(&saved).unwrap();
        let saved = store.load(&saved.id).unwrap();
        assert_eq!(
            touched(&saved),
            ["08-knowledge/tokens.md", "notes/tokens.md"]
        );
        crate::ledger::undo(r, &saved, "2026-11-16T11:00:00Z").unwrap();
        assert!(!r.join(path(&n.id)).exists(), "undo takes the notice out");
        assert!(r.join("notes/tokens.md").exists());
    }

    #[test]
    fn a_second_notice_of_the_same_name_gets_its_own_id() {
        let ws = tempfile::tempdir().unwrap();
        let r = ws.path();
        std::fs::create_dir_all(r.join(dir())).unwrap();
        std::fs::write(
            r.join(path("20261116-move-the-tokens-note-to-08-knowledge")),
            "{}",
        )
        .unwrap();
        assert_eq!(
            free_id(
                r,
                "move-the-tokens-note-to-08-knowledge",
                "2026-11-16T10:05:00Z"
            ),
            "20261116-move-the-tokens-note-to-08-knowledge-2"
        );
    }

    #[test]
    fn a_correction_aimed_at_a_project_file_is_refused() {
        // LS7: a planted correction that writes a project's own file never saves.
        let data = tempfile::tempdir().unwrap();
        let p = Proposal {
            title: "Tidy the app's baton".into(),
            why: "Batons stay short.".into(),
            changes: vec![Change::new(
                "07-projects/01-app/SESSION-STATE.md",
                b"# Baton\n".to_vec(),
                b"# Baton, tidied\n".to_vec(),
            )],
        };
        let m = meta(&p, &Said::default());
        let err = Store::at(data.path()).save_with(&p, "now", &m).unwrap_err();
        assert!(err.contains("07-projects/01-app/SESSION-STATE.md"), "{err}");
        // And with the fence left off, a notice alone isn't enough.
        let n = m.notice.clone().unwrap();
        let err = check(&p, &n, None, Some(&record())).unwrap_err();
        assert!(err.contains("fence"), "{err}");
    }

    #[test]
    fn only_a_correct_change_carries_a_notice_and_never_a_planted_one() {
        let ws = tempfile::tempdir().unwrap();
        let p = moved(ws.path());
        let n = compose(
            &p,
            "layout:08-knowledge/**",
            &Said::default(),
            "2026-11-16T10:00:00Z",
        )
        .unwrap();
        assert_eq!(n.todo, "Follow layout:08-knowledge/** when you write here.");
        let mut grow = record();
        grow.origin = "grow".into();
        assert!(
            check(&p, &n, Some(&fence()), Some(&grow))
                .unwrap_err()
                .contains("origin")
        );
        assert!(check(&p, &n, Some(&fence()), None).is_err());
        let planted = Proposal {
            changes: vec![Change::new(&path("fake"), vec![], b"{}".to_vec())],
            ..p.clone()
        };
        assert!(
            check(&planted, &n, Some(&fence()), Some(&record()))
                .unwrap_err()
                .contains("only the engine writes notices")
        );
    }

    #[test]
    fn lines_are_flat_and_bounded() {
        let long = "word ".repeat(80);
        let p = Proposal {
            title: long.clone(),
            why: "First line.\nSecond.".into(),
            changes: vec![],
        };
        let n = compose(&p, "AGENTS.md", &Said::default(), "2026-11-16T10:00:00Z").unwrap();
        assert_eq!(n.changed.chars().count(), MAX_LINE);
        assert!(n.changed.ends_with('…'));
        assert_eq!(n.why, "First line.");
        assert!(n.id.len() <= 40);
    }
}
