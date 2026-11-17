//! The growth loop against fixture ledgers and windows (Stage L item L7.1).

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use sy_write::ledger::{self, LEDGER};
use sy_write::store::{Meta, Record, Store};
use sy_write::{Change, Proposal};

use super::*;

const TODAY: &str = "2026-12-01";

fn who() -> Who {
    Who {
        surface: "synapse".into(),
        family: "synapse".into(),
        device: "mbp".into(),
    }
}

fn change_row(id: &str, reference: &str, class: &str) -> Value {
    json!({"kind": "change", "id": id, "ts": "2026-11-16T10:00:00Z", "ref": reference,
        "class": class, "guess": "The next cold agent follows the new rule.",
        "test": {"type": "repeat", "pattern": "merge-day"}, "window_days": 14,
        "surface": "synapse", "family": "claude", "device": "mbp", "origin": "correct"})
}

fn verdict_row(id: &str, verdict: &str, evidence: &str) -> Value {
    json!({"kind": "verdict", "id": id, "ts": "2026-11-30T10:00:00Z", "verdict": verdict,
        "evidence": evidence, "by": "check", "surface": "sy", "family": "sy", "device": "mbp"})
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn append(root: &Path, rows: &[Value]) {
    let before = std::fs::read_to_string(root.join(LEDGER)).unwrap_or_default();
    write(root, LEDGER, &ledger::appended(&before, rows));
}

fn ledger_text(root: &Path) -> String {
    std::fs::read_to_string(root.join(LEDGER)).unwrap_or_default()
}

fn record() -> Record {
    Record {
        origin: "correct".into(),
        class: "rule".into(),
        guess: "The next cold agent follows the new rule.".into(),
        test: json!({"type": "none"}),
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

struct World {
    ws: tempfile::TempDir,
    data: tempfile::TempDir,
}

impl World {
    fn new() -> World {
        World {
            ws: tempfile::tempdir().unwrap(),
            data: tempfile::tempdir().unwrap(),
        }
    }
    fn root(&self) -> &Path {
        self.ws.path()
    }
    fn store(&self) -> Store {
        Store::at(self.data.path())
    }
    fn l(&self) -> Loop<'_> {
        Loop {
            root: self.root(),
            archive: "_archive",
            today: TODAY,
            who: Box::leak(Box::new(who())),
            fence: None,
        }
    }
    fn ups(&self) -> Vec<FollowUp> {
        follow_ups(
            &self.l(),
            &ledger_text(self.root()),
            &self.store().list().unwrap(),
        )
    }
    /// Saves and applies a proposal with a record, as the service does; returns its ledger id.
    fn apply_new(&self, p: &Proposal, rec: Record) -> String {
        let store = self.store();
        let mut saved = store
            .save_with(
                p,
                "2026-11-16T10:00:00Z",
                &Meta {
                    record: Some(rec),
                    ..Meta::default()
                },
            )
            .unwrap();
        let done = ledger::apply(
            self.root(),
            &mut saved,
            Duration::ZERO,
            "2026-11-16T10:00:00Z",
        )
        .unwrap();
        saved.state = State::Applied;
        saved.written = done.written.iter().map(|c| c.path.clone()).collect();
        store.update(&saved).unwrap();
        saved.record.unwrap().ledger_id.unwrap()
    }
    /// Saves every follow-up and applies the one at `i`, as a person would.
    fn propose_and_apply(&self, i: usize) -> Vec<(FollowUp, Option<Saved>)> {
        let store = self.store();
        let made = propose(
            &store,
            &self.l(),
            &store.list().unwrap(),
            "2026-12-01T09:00:00Z",
        )
        .unwrap();
        let mut saved = made[i].1.clone().expect("a proposal");
        let done = ledger::apply(
            self.root(),
            &mut saved,
            Duration::ZERO,
            "2026-12-01T09:05:00Z",
        )
        .unwrap();
        saved.state = State::Applied;
        saved.written = done.written.iter().map(|c| c.path.clone()).collect();
        store.update(&saved).unwrap();
        made
    }
}

const OLD: &str = "---\ntitle: Merge on Fridays\n---\nMerge on Fridays.\n";
const NEW: &str = "---\ntitle: Merge any day\nrelations:\n  refutes: \"[[rules/merge-fridays]]\"\n---\nMerge any day.\n";

#[test]
fn notes_name_the_change_and_step() {
    let n = note("sy-001-x", Step::Archive);
    assert_eq!(n, "follow-up of sy-001-x: archive");
    assert_eq!(follows(&n), Some(("sy-001-x".into(), Step::Archive)));
    assert_eq!(follows("a person's note"), None);
}

#[test]
fn a_change_that_holds_archives_what_it_refutes_with_provenance() {
    let w = World::new();
    let r = w.root();
    write(r, "rules/merge-fridays.md", OLD);
    write(r, "rules/merge-any-day.md", NEW);
    append(r, &[change_row("c1", "rules/merge-any-day.md", "rule")]);
    assert!(w.ups().is_empty(), "the window is still open: nothing yet");
    append(r, &[verdict_row("c1", "probation", "too few sessions")]);
    assert!(w.ups().is_empty(), "probation keeps it open");
    append(
        r,
        &[verdict_row("c1", "holds", "the pattern didn't come back")],
    );

    let ups = w.ups();
    assert_eq!(ups.len(), 1);
    assert_eq!(ups[0].step, Step::Archive);
    let (p, meta) = ups[0].proposal.as_ref().unwrap();
    let rec = meta.record.as_ref().unwrap();
    assert_eq!(rec.origin, "grow");
    assert_eq!(rec.class, "rule");
    assert_eq!(rec.test, json!({"type": "repeat", "pattern": "merge-day"}));
    assert_eq!(rec.note.as_deref(), Some("follow-up of c1: archive"));
    assert!(meta.review.as_ref().unwrap().needed);
    assert!(p.title.contains("rules/merge-fridays.md"), "{}", p.title);

    let made = w.propose_and_apply(0);
    let saved = &w.store().load(&made[0].1.as_ref().unwrap().id).unwrap();
    assert!(
        crate::proposals::missing(saved).is_empty(),
        "review context and a record"
    );
    // Nothing deleted: the older rule is in the archive, dated and pointing at its replacement.
    assert!(!r.join("rules/merge-fridays.md").exists());
    let moved = std::fs::read_to_string(r.join("_archive/rules/merge-fridays.md")).unwrap();
    assert!(moved.contains("valid_until: 2026-12-01\n"), "{moved}");
    assert!(
        moved.contains("superseded_by: \"[[rules/merge-any-day]]\"\n"),
        "{moved}"
    );
    assert!(moved.ends_with("Merge on Fridays.\n"));
    let log = std::fs::read_to_string(r.join("_archive/ARCHIVE-LOG.md")).unwrap();
    assert!(
        log.contains(
            "| `_archive/rules/merge-fridays.md` | `rules/merge-fridays.md` | 2026-12-01 |"
        ),
        "{log}"
    );
    // One grow row, valid by the schema, and the loop doesn't propose it again.
    let schemas = sy_model::schema::Schemas::load().unwrap();
    let row = crate::proposals::ledger_row(saved, &ledger_text(r), &schemas).unwrap();
    assert_eq!(row["origin"], "grow");
    assert!(crate::changes::problems(&ledger_text(r), &schemas).is_empty());
    assert!(w.ups().is_empty(), "followed up once");
}

#[test]
fn a_waiting_or_turned_down_follow_up_is_not_proposed_again() {
    let w = World::new();
    let r = w.root();
    write(r, "rules/merge-fridays.md", OLD);
    write(r, "rules/merge-any-day.md", NEW);
    append(
        r,
        &[
            change_row("c1", "rules/merge-any-day.md", "rule"),
            verdict_row("c1", "holds", "ok"),
        ],
    );
    let store = w.store();
    let made = propose(&store, &w.l(), &[], "2026-12-01T09:00:00Z").unwrap();
    assert_eq!(made.len(), 1);
    assert!(w.ups().is_empty(), "one is waiting");
    let mut s = made[0].1.clone().unwrap();
    s.state = State::Dismissed;
    store.update(&s).unwrap();
    assert!(w.ups().is_empty(), "turned down: not offered again");
}

#[test]
fn a_change_that_holds_and_replaced_nothing_is_kept_with_no_write() {
    let w = World::new();
    let r = w.root();
    write(r, "rules/new.md", "---\ntitle: New\n---\nBody.\n");
    append(
        r,
        &[
            change_row("c1", "rules/new.md", "rule"),
            change_row("c2", "abc1234", "route"),
            verdict_row("c1", "holds", "ok"),
            verdict_row("c2", "holds", "ok"),
        ],
    );
    let ups = w.ups();
    assert_eq!(
        ups.iter()
            .map(|u| (u.step, u.proposal.is_none()))
            .collect::<Vec<_>>(),
        [(Step::Keep, true), (Step::Keep, true)]
    );
    let made = propose(&w.store(), &w.l(), &[], "now").unwrap();
    assert!(made.iter().all(|(_, s)| s.is_none()));
    assert!(
        w.store().list().unwrap().is_empty(),
        "keeping writes nothing"
    );
}

#[test]
fn a_regressed_change_is_reverted_by_proposal_and_its_new_file_archived() {
    let w = World::new();
    let r = w.root();
    write(r, "rules/a.md", "one\n");
    let p = Proposal {
        title: "Tighten a".into(),
        why: "w".into(),
        changes: vec![
            Change::new("rules/a.md", b"one\n".to_vec(), b"two\n".to_vec()),
            Change::new("rules/b.md", vec![], b"new rule\n".to_vec()),
        ],
    };
    let id = w.apply_new(&p, record());
    append(
        r,
        &[verdict_row(&id, "regressed", "the pattern came back twice")],
    );

    let ups = w.ups();
    assert_eq!(ups.len(), 1);
    assert_eq!(ups[0].step, Step::Revert);
    assert!(ups[0].blocked.is_none(), "{:?}", ups[0].blocked);
    let made = w.propose_and_apply(0);
    assert!(
        made[0]
            .1
            .as_ref()
            .unwrap()
            .title
            .starts_with("Revert Tighten a")
    );
    assert_eq!(
        std::fs::read_to_string(r.join("rules/a.md")).unwrap(),
        "one\n"
    );
    assert!(!r.join("rules/b.md").exists());
    assert_eq!(
        std::fs::read_to_string(r.join("_archive/rules/b.md")).unwrap(),
        "---\nvalid_until: 2026-12-01\n---\nnew rule\n",
        "a created file is archived, never deleted"
    );
    let rows: Vec<Value> = rows(&ledger_text(r));
    let grow = rows.iter().find(|v| v["origin"] == "grow").unwrap();
    assert_eq!(grow["note"], format!("follow-up of {id}: revert"));
    assert_eq!(grow["test"]["type"], "none");
    assert!(w.ups().is_empty());
}

#[test]
fn a_change_the_owner_undid_needs_no_revert() {
    let w = World::new();
    let r = w.root();
    write(r, "rules/a.md", "one\n");
    let p = Proposal {
        title: "Tighten a".into(),
        why: "w".into(),
        changes: vec![Change::new(
            "rules/a.md",
            b"one\n".to_vec(),
            b"two\n".to_vec(),
        )],
    };
    w.apply_new(&p, record());
    let mut s = w.store().list().unwrap().remove(0);
    ledger::undo(r, &s, "2026-11-17T10:00:00Z").unwrap();
    s.state = State::Undone;
    w.store().update(&s).unwrap();
    assert!(w.ups().is_empty());
}

#[test]
fn a_revert_is_blocked_when_the_file_moved_or_the_proposal_is_elsewhere() {
    let w = World::new();
    let r = w.root();
    write(r, "rules/a.md", "one\n");
    let p = Proposal {
        title: "Tighten a".into(),
        why: "w".into(),
        changes: vec![Change::new(
            "rules/a.md",
            b"one\n".to_vec(),
            b"two\n".to_vec(),
        )],
    };
    let id = w.apply_new(&p, record());
    write(r, "rules/a.md", "two, then a hand edit\n");
    append(
        r,
        &[
            verdict_row(&id, "regressed", "worse"),
            change_row("other-device", "rules/c.md", "rule"),
            verdict_row("other-device", "regressed", "worse"),
        ],
    );
    let ups = w.ups();
    assert_eq!(ups.len(), 2);
    assert!(ups.iter().all(|u| u.proposal.is_none()));
    assert!(
        ups[0]
            .blocked
            .as_deref()
            .unwrap()
            .contains("rules/a.md changed")
    );
    assert!(ups[1].blocked.as_deref().unwrap().contains("by hand"));
    let made = propose(&w.store(), &w.l(), &w.store().list().unwrap(), "now").unwrap();
    assert!(
        made.iter().all(|(_, s)| s.is_none()),
        "blocked proposes nothing"
    );
}

#[test]
fn a_dead_skill_retires_with_its_folder() {
    let w = World::new();
    let r = w.root();
    write(
        r,
        "skills/tidy/SKILL.md",
        "---\nname: tidy\ndescription: Tidies.\n---\n# Tidy\n",
    );
    write(r, "skills/tidy/notes.md", "extra\n");
    let mut c = change_row("c1", "skills/tidy/SKILL.md", "spoke");
    c["fires"] = json!(["skills/tidy/SKILL.md", "skills/tidy/notes.md"]);
    append(
        r,
        &[c, verdict_row("c1", "dead", "never routed in 14 days")],
    );
    let ups = w.ups();
    assert_eq!(ups[0].step, Step::Retire);
    let (p, meta) = ups[0].proposal.as_ref().unwrap();
    assert_eq!(meta.record.as_ref().unwrap().class, "spoke");
    assert_eq!(p.changes.iter().filter(|c| c.removes).count(), 2);
    w.propose_and_apply(0);
    assert!(!r.join("skills/tidy").join("SKILL.md").exists());
    let skill = std::fs::read_to_string(r.join("_archive/skills/tidy/SKILL.md")).unwrap();
    assert!(
        skill.contains("metadata:\n  valid_until: 2026-12-01\n"),
        "{skill}"
    );
    assert!(r.join("_archive/skills/tidy/notes.md").exists());
}

#[test]
fn a_dead_change_with_nothing_live_is_blocked() {
    let w = World::new();
    append(
        w.root(),
        &[
            change_row("c1", "abc1234", "route"),
            verdict_row("c1", "dead", "never"),
        ],
    );
    let ups = w.ups();
    assert!(
        ups[0]
            .blocked
            .as_deref()
            .unwrap()
            .contains("no live workspace file")
    );
}

#[test]
fn an_earlier_last_day_is_kept() {
    let w = World::new();
    let r = w.root();
    write(
        r,
        "rules/old.md",
        "---\nvalid_until: 2026-11-20\n---\nOld.\n",
    );
    write(
        r,
        "rules/new.md",
        "---\nrelations:\n  refutes:\n    - \"[[rules/old]]\"\n---\nNew.\n",
    );
    append(
        r,
        &[
            change_row("c1", "rules/new.md", "rule"),
            verdict_row("c1", "holds", "ok"),
        ],
    );
    w.propose_and_apply(0);
    let moved = std::fs::read_to_string(r.join("_archive/rules/old.md")).unwrap();
    assert!(moved.contains("valid_until: 2026-11-20\n"), "{moved}");
    assert!(!moved.contains("2026-12-01"));
}

#[test]
fn stages_place_each_proposal_in_the_loop() {
    let w = World::new();
    let r = w.root();
    write(r, "rules/a.md", "one\n");
    write(r, "rules/b.md", "one\n");
    let edit = |path: &str, title: &str| Proposal {
        title: title.into(),
        why: "w".into(),
        changes: vec![Change::new(path, b"one\n".to_vec(), b"two\n".to_vec())],
    };
    let on_trial = w.apply_new(&edit("rules/a.md", "On trial"), record());
    let closed = w.apply_new(&edit("rules/b.md", "Closed"), record());
    append(r, &[verdict_row(&closed, "holds", "ok")]);
    let store = w.store();
    store
        .save_with(&edit("rules/a.md", "Waiting"), "now", &Meta::default())
        .unwrap();
    let items = stages(&store.list().unwrap(), &ledger_text(r), "2026-11-24");
    let view: Vec<(&str, Stage, Option<u32>, Option<&str>)> = items
        .iter()
        .map(|i| (i.title.as_str(), i.stage, i.day, i.outcome.as_deref()))
        .collect();
    assert_eq!(
        view,
        [
            ("Waiting", Stage::Review, None, None),
            ("On trial", Stage::Trial, Some(9), None),
            ("Closed", Stage::Archived, None, Some("holds")),
        ]
    );
    let trial = &items[1];
    assert_eq!(
        (trial.of, trial.ends.as_deref()),
        (Some(14), Some("2026-11-30"))
    );
    assert!(!on_trial.is_empty());
}
