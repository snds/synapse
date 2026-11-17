//! "Make this a skill" against fixture event streams, route logs and ledgers (Stage L item L7.3).

use std::time::Duration;

use serde_json::{Value, json};
use sy_write::ledger;
use sy_write::store::{Meta, Record, State, Store};
use sy_write::{Change, Proposal};

use super::*;

/// 2026-11-16T12:00:00Z.
const NOW: u64 = 1_794_844_800;
const DAY: u64 = 86_400;

/// The release-notes routine: read the ledger, edit the changelog, write a dated note, add the tag.
const ROUTINE: [(&str, &str); 4] = [
    ("Read", "06-context/change-ledger.jsonl"),
    ("Edit", "CHANGELOG.md"),
    ("Write", "docs/releases/2026-11-03.md"),
    ("Edit", "package.json"),
];

fn session(
    id: &str,
    days_ago: u64,
    surface: &str,
    repo: &str,
    extra: &[(&str, &str)],
) -> Vec<Step> {
    let at = NOW - days_ago * DAY;
    ROUTINE
        .iter()
        .chain(extra)
        .enumerate()
        .map(|(n, (tool, path))| Step {
            session: id.into(),
            at: at + n as u64 * 60,
            surface: Some(surface.into()),
            repo: repo.into(),
            tool: (*tool).into(),
            // Each session's dated note has its own date: the shape is the same.
            path: path.replace("2026-11-03", &format!("2026-11-{:02}", 16 - days_ago)),
        })
        .collect()
}

fn month() -> Vec<Step> {
    [
        session(
            "cc-a",
            13,
            "claude-code",
            "/p/26-synapse/.git",
            &[("Edit", "src/a.rs")],
        ),
        session(
            "cx-b",
            9,
            "codex",
            "/p/32-warpcore/.git",
            &[("Read", "notes/x.md")],
        ),
        session("cc-c", 5, "claude-code", "/p/29-unicron/.git", &[]),
        session(
            "cu-d",
            2,
            "cursor",
            "/p/28-lockdown/.git",
            &[("Edit", "README.md")],
        ),
    ]
    .concat()
}

fn record(key: &str) -> Record {
    Record {
        origin: "grow".into(),
        class: "spoke".into(),
        guess: "Asking for release notes loads one skill.".into(),
        test: json!({"type": "route", "utterance": "release notes", "expect": ["release-notes"]}),
        window_days: 14,
        surface: "synapse".into(),
        family: "synapse".into(),
        device: "mbp".into(),
        fires: None,
        window_sessions: None,
        baseline: None,
        note: Some(note(key)),
        ledger_id: None,
        ledger_ts: None,
    }
}

fn skill_proposal() -> Proposal {
    Proposal {
        title: "Add release-notes (skill)".into(),
        why: "drafted".into(),
        changes: vec![Change::new(
            "03-skills/release-notes/SKILL.md",
            Vec::new(),
            b"---\nname: release-notes\n---\n# Release notes\n".to_vec(),
        )],
    }
}

#[test]
fn shapes_make_numbers_one_and_refuse_paths_outside() {
    assert_eq!(
        shape("docs/releases/2026-11-03.md").unwrap(),
        "docs/releases/#-#-#.md"
    );
    assert_eq!(shape("./CHANGELOG.md").unwrap(), "CHANGELOG.md");
    for bad in [
        "/Users/x/a.md",
        "../a.md",
        "a/.git/config",
        "~/a",
        "",
        "a\nb",
    ] {
        assert_eq!(shape(bad), None, "{bad}");
    }
    assert_eq!(project_name("/p/26-synapse/.git"), "26-synapse");
    assert_eq!(project_name("/srv/ledger.git"), "ledger");
    assert_eq!(app_name(Some("claude-code")), "Claude Code");
}

#[test]
fn the_same_steps_in_three_sessions_are_offered_once_with_their_evidence() {
    let found = candidates(&month(), &[], "", &[], NOW);
    assert_eq!(found.len(), 1, "{found:#?}");
    let c = &found[0];
    assert_eq!(c.steps.len(), 4, "only the shared steps: {:?}", c.steps);
    assert!(c.steps.contains(&"Write docs/releases/#-#-#.md".to_owned()));
    assert_eq!(c.seen.len(), 4);
    assert_eq!(c.seen[0].date, "2026-11-03");
    assert_eq!(c.seen[0].app, "Claude Code");
    assert_eq!(c.seen[1].app, "Codex");
    assert_eq!(c.seen[1].project, "32-warpcore");
    assert_eq!(c.state, CandidateState::New);
    assert!(c.key.starts_with("ms-"));
    assert!(
        c.topic.contains("releases") || c.topic.contains("changelog"),
        "{}",
        c.topic
    );
    assert_eq!(c.title, format!("Make {} a skill", c.topic));
    assert_eq!(c.summary(), "Same 4 steps in 4 sessions this month.");
    // The same evidence gives the same key.
    assert_eq!(candidates(&month(), &[], "", &[], NOW)[0].key, c.key);
    let t = evidence_text(c);
    assert!(t.contains("- Edit CHANGELOG.md") && t.contains("2026-11-07 · Codex · 32-warpcore"));
}

#[test]
fn twice_is_not_a_pattern_and_old_sessions_do_not_count() {
    let two: Vec<Step> = month()
        .into_iter()
        .filter(|s| s.session == "cc-a" || s.session == "cx-b")
        .collect();
    assert!(
        candidates(&two, &[], "", &[], NOW).is_empty(),
        "the rule of three"
    );
    // Forty days on, every session is outside the window.
    assert!(candidates(&month(), &[], "", &[], NOW + 40 * DAY).is_empty());
    // Two shared steps aren't the same work.
    let thin: Vec<Step> = month()
        .into_iter()
        .filter(|s| s.tool == "Read" || s.path == "CHANGELOG.md")
        .collect();
    assert!(candidates(&thin, &[], "", &[], NOW).is_empty());
}

#[test]
fn work_one_skill_led_every_time_is_not_done_by_hand() {
    let routes: Vec<Value> = ["a", "cx-b", "cc-c", "cu-d"]
        .iter()
        .map(|s| json!({"ts": "2026-11-10T00:00:00Z", "session": s, "targets": ["03-skills/release/SKILL.md"]}))
        .collect();
    assert!(
        candidates(&month(), &routes, "", &[], NOW).is_empty(),
        "a hub cc-a is a route log a"
    );
    // One session without the skill: done by hand at least once, so it counts.
    let some = &routes[..3];
    assert_eq!(candidates(&month(), some, "", &[], NOW).len(), 1);
}

#[test]
fn a_drafted_turned_down_or_applied_candidate_is_not_offered_again() {
    let data = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let store = Store::at(data.path());
    let key = candidates(&month(), &[], "", &[], NOW)[0].key.clone();
    let mut saved = store
        .save_with(
            &skill_proposal(),
            "2026-11-16T12:00:00Z",
            &Meta {
                record: Some(record(&key)),
                ..Meta::default()
            },
        )
        .unwrap();
    // Waiting: still listed, as drafted, with its proposal.
    let c = candidates(&month(), &[], "", &store.list().unwrap(), NOW);
    assert_eq!(c[0].state, CandidateState::Drafted);
    assert_eq!(c[0].proposal.as_deref(), Some(saved.id.as_str()));
    // Turned down: never again.
    saved.state = State::Dismissed;
    store.update(&saved).unwrap();
    assert!(candidates(&month(), &[], "", &store.list().unwrap(), NOW).is_empty());
    // Applied on another device: the ledger's note stops it too.
    let mut other = store
        .save_with(
            &skill_proposal(),
            "2026-11-16T12:00:00Z",
            &Meta {
                record: Some(record(&key)),
                ..Meta::default()
            },
        )
        .unwrap();
    ledger::apply(
        ws.path(),
        &mut other,
        Duration::ZERO,
        "2026-11-16T12:00:00Z",
    )
    .unwrap();
    let text = std::fs::read_to_string(ws.path().join(ledger::LEDGER)).unwrap();
    assert!(text.contains(&note(&key)));
    assert!(candidates(&month(), &[], &text, &[], NOW).is_empty());
}

#[test]
fn a_make_skill_proposal_that_holds_meets_x19() {
    let data = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let store = Store::at(data.path());
    let mut saved = store
        .save_with(
            &skill_proposal(),
            "2026-11-16T12:00:00Z",
            &Meta {
                record: Some(record("ms-1")),
                ..Meta::default()
            },
        )
        .unwrap();
    ledger::apply(
        ws.path(),
        &mut saved,
        Duration::ZERO,
        "2026-11-16T12:00:00Z",
    )
    .unwrap();
    saved.state = State::Applied;
    store.update(&saved).unwrap();
    let id = saved.record.as_ref().unwrap().ledger_id.clone().unwrap();
    let mut text = std::fs::read_to_string(ws.path().join(ledger::LEDGER)).unwrap();
    assert!(
        held(&store.list().unwrap(), &text).is_empty(),
        "on trial: not yet"
    );
    let verdict = json!({"kind": "verdict", "id": id, "ts": "2026-11-30T10:00:00Z", "verdict": "holds",
        "evidence": "route ok", "by": "check", "surface": "sy", "family": "sy", "device": "mbp"});
    text = ledger::appended(&text, &[verdict]);
    assert_eq!(held(&store.list().unwrap(), &text), vec![saved.id.clone()]);
}

#[test]
fn notes_round_trip_and_topics_skip_generic_words() {
    assert_eq!(key_of(&note("ms-abc")), Some("ms-abc"));
    assert_eq!(key_of("follow-up of x: keep"), None);
    let t = topic_of(&[
        "Edit docs/release-notes/index.md".into(),
        "Edit release-notes.md".into(),
    ]);
    assert_eq!(t, "release notes");
    assert_eq!(topic_of(&["Edit src/mod.rs".into()]), "repeated steps");
}

#[test]
fn overlapping_routines_give_one_candidate_and_at_most_three_show() {
    // Ten sessions, each the routine plus one shared extra in pairs: many overlapping cores.
    let mut steps = month();
    for n in 0..6 {
        steps.extend(session(
            &format!("cc-x{n}"),
            1 + n,
            "claude-code",
            "/p/26-synapse/.git",
            &[("Edit", "docs/extra.md")],
        ));
    }
    let found = candidates(&steps, &[], "", &[], NOW);
    assert_eq!(
        found.len(),
        1,
        "{:#?}",
        found.iter().map(|c| &c.steps).collect::<Vec<_>>()
    );
    assert!(found.len() <= MAX_CANDIDATES);
}
