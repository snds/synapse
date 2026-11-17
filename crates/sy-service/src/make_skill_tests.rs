//! "Make this a skill" from a real hub's event stream (Stage L item L7.3): personal work only, no
//! prompt text, "Not now", and the draft beside the evidence.

use std::path::Path;
use std::process::Command;

use serde_json::json;
use sy_session::registry::{self, Begin};
use sy_session::stream::{self, Closed, Gate, GateOutcome};
use sy_write::store::{Meta, Record, Store};
use sy_write::{Change, Proposal};

use super::*;

const CANARY: &str = "PROMPT-CANARY-5e1d";

fn git_repo(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let ok = Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok);
}

fn begin(hub: &sy_session::registry::Store, dir: &Path, id: &str, surface: &str) {
    registry::begin(
        hub,
        &Begin {
            id: Some(id.to_owned()),
            dir: dir.to_path_buf(),
            surface: surface.to_owned(),
            agent: "t".to_owned(),
            ..Begin::default()
        },
    )
    .unwrap();
}

fn gate(hub: &sy_session::registry::Store, id: &str, tool: &str, path: &str, outcome: GateOutcome) {
    stream::record_gate(
        hub,
        &Gate {
            session: id.to_owned(),
            hook: "PreToolUse".to_owned(),
            tool: tool.to_owned(),
            outcome,
            gate: None,
            path: Some(path.to_owned()),
            ms: None,
        },
    )
    .unwrap();
}

const ROUTINE: [(&str, &str); 3] = [
    ("Read", "06-context/change-ledger.jsonl"),
    ("Edit", "CHANGELOG.md"),
    ("Edit", "package.json"),
];

struct World {
    _tmp: tempfile::TempDir,
    hub: sy_session::registry::Store,
    own: String,
    ws: std::path::PathBuf,
    data: std::path::PathBuf,
}

fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let ws = tmp.path().join("ws");
    let work = tmp.path().join("employer");
    git_repo(&ws);
    git_repo(&work);
    let hub = sy_session::registry::Store::at(tmp.path().join("hub"));
    for (n, surface) in ["claude-code", "codex", "cursor"].iter().enumerate() {
        let id = format!("cc-s{n}");
        begin(&hub, &ws, &id, surface);
        for (tool, path) in ROUTINE {
            gate(&hub, &id, tool, path, GateOutcome::Allow);
        }
    }
    // The same steps in an employer repository: never counted.
    for n in 0..3 {
        let id = format!("cc-e{n}");
        begin(&hub, &work, &id, "claude-code");
        for (tool, path) in ROUTINE {
            gate(
                &hub,
                &id,
                tool,
                &format!("secret/{path}"),
                GateOutcome::Allow,
            );
        }
    }
    let own = registry::locate(&ws).unwrap().0;
    let data = tmp.path().join("data");
    World {
        hub,
        own,
        ws,
        data,
        _tmp: tmp,
    }
}

fn now() -> u64 {
    registry::now() + 60
}

#[test]
fn steps_come_from_the_hub_personal_work_only_and_hold_no_prompt() {
    let w = world();
    // A gate the hub blocked is not a step done.
    gate(&w.hub, "cc-s0", "Write", "blocked.md", GateOutcome::Block);
    let counts = counts_with(Some(w.own.clone()), &Closed);
    let steps = steps(&w.hub, 0, &counts);
    assert_eq!(steps.len(), 9, "{steps:#?}");
    assert!(steps.iter().all(|s| s.repo == w.own));
    assert!(
        steps.iter().all(|s| !s.path.starts_with("secret/")),
        "employer work stays out"
    );
    assert!(steps.iter().all(|s| s.path != "blocked.md"));
    assert_eq!(steps[0].surface.as_deref(), Some("claude-code"));
    // A step holds a tool, a path, a session, an app and a repository: the hub refuses anything
    // that isn't a token, so a prompt line can't reach it (LS8).
    let bad = stream::record_gate(
        &w.hub,
        &Gate {
            session: "cc-s0".into(),
            hook: "PreToolUse".into(),
            tool: format!("Bash {CANARY}"),
            outcome: GateOutcome::Allow,
            gate: None,
            path: None,
            ms: None,
        },
    );
    assert!(bad.is_err());
    let text = format!("{:?}", super::steps(&w.hub, 0, &counts));
    assert!(!text.contains(CANARY));
    // Nothing older than `since` counts.
    assert!(super::steps(&w.hub, now() + 10, &counts).is_empty());
}

fn inputs<'a>(w: &'a World, saved: &'a [Saved], steps: &'a [Step]) -> Inputs<'a> {
    Inputs {
        root: &w.ws,
        saved,
        steps,
        routes: &[],
        data: &w.data,
        now: now(),
    }
}

#[test]
fn not_now_waits_for_three_more_sessions() {
    let w = world();
    let counts = counts_with(Some(w.own.clone()), &Closed);
    let steps = steps(&w.hub, 0, &counts);
    let i = inputs(&w, &[], &steps);
    let c = candidates(&i);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].seen.len(), 3);
    let key = c[0].key.clone();
    api("make_skill_later", &json!({"key": key}), &i, None).unwrap();
    assert!(candidates(&i).is_empty(), "put off");
    assert!(w.data.join(LATER).exists(), "kept in the service's folder");
    assert!(!w.ws.join(LATER).exists(), "never in the workspace");
    // Three more sessions bring it back.
    for n in 3..6 {
        let id = format!("cc-s{n}");
        begin(&w.hub, &w.ws, &id, "claude-code");
        for (tool, path) in ROUTINE {
            gate(&w.hub, &id, tool, path, GateOutcome::Allow);
        }
    }
    let more = super::steps(&w.hub, 0, &counts);
    let i = inputs(&w, &[], &more);
    assert_eq!(candidates(&i).len(), 1);
}

#[test]
fn a_drafted_candidate_shows_its_draft_and_change_record() {
    let w = world();
    let counts = counts_with(Some(w.own.clone()), &Closed);
    let steps = steps(&w.hub, 0, &counts);
    let key = candidates(&inputs(&w, &[], &steps))[0].key.clone();
    let store = Store::at(&w.data.join("proposals"));
    let text = "---\nname: changelog\n---\n# Changelog\n";
    store
        .save_with(
            &Proposal {
                title: "Add changelog (skill)".into(),
                why: "Same 3 steps.".into(),
                changes: vec![Change::new(
                    "03-skills/changelog/SKILL.md",
                    Vec::new(),
                    text.as_bytes().to_vec(),
                )],
            },
            "2026-11-16T10:00:00Z",
            &Meta {
                record: Some(Record {
                    origin: "grow".into(),
                    class: "spoke".into(),
                    guess: "Asking for changelog loads one skill instead of 3 steps done by hand."
                        .into(),
                    test: json!({"type": "route", "utterance": "changelog", "expect": ["changelog"]}),
                    window_days: 14,
                    surface: "synapse".into(),
                    family: "synapse".into(),
                    device: "mbp".into(),
                    fires: None,
                    window_sessions: None,
                    baseline: None,
                    note: Some(make_skill::note(&key)),
                    ledger_id: None,
                    ledger_ts: None,
                }),
                ..Meta::default()
            },
        )
        .unwrap();
    let saved = store.list().unwrap();
    let i = inputs(&w, &saved, &steps);
    let v = api("make_skill", &json!({}), &i, None).unwrap();
    let o = &v["offers"][0];
    assert_eq!(o["state"], "drafted");
    assert_eq!(o["summary"], "Same 3 steps in 3 sessions this month.");
    assert_eq!(o["draft"]["path"], "03-skills/changelog/SKILL.md");
    assert_eq!(o["draft"]["text"], text);
    assert_eq!(o["draft"]["test"], "\"changelog\" loads changelog");
    assert_eq!(o["draft"]["window_days"], 14);
    assert_eq!(o["seen"][1]["app"], "Codex");
    // Drafted already: no second draft.
    assert!(
        api("make_skill_later", &json!({}), &i, None).is_err(),
        "needs a key"
    );
}
