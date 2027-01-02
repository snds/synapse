use std::time::Duration;

use serde_json::json;
use sy_write::store::{Fence, Fenced, Record};
use sy_write::{Change, Proposal};

use super::*;
use sy_write::store::{Meta, Store};

const NOW: &str = "2026-11-16T10:00:00Z";

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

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
    crate::reviewed::own_record(
        "correct",
        "route",
        "Agents find the skill where it belongs.",
        14,
    )
}

/// A workspace with a skill loose in `notes/` and a spoke that loads after it.
fn workspace() -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(
        r,
        "03-skills/skills.registry.json",
        r#"{"skills": {"base": {"tier": "foundation"}, "tidy": {"tier": "spoke"}}, "load_chains": {"tidy": ["base", "tidy"]}}"#,
    );
    write(
        r,
        "03-skills/base/SKILL.md",
        "---\nname: base\n---\n# Base\n",
    );
    write(
        r,
        "03-skills/tidy/SKILL.md",
        "---\nname: tidy\n---\n# Tidy\n",
    );
    ws
}

#[test]
fn scopes_read_as_agents_write_them() {
    assert_eq!(scope("").unwrap(), Scope::workspace());
    assert_eq!(scope("workspace").unwrap(), Scope::workspace());
    let p = scope("project:26-synapse").unwrap();
    assert_eq!(scope_label(&p), "project:26-synapse");
    assert_eq!(
        scope_label(&scope("surface:cursor").unwrap()),
        "surface:cursor"
    );
    assert!(scope("project:").is_err());
    assert!(scope("everyone").is_err());
}

#[test]
fn a_notice_that_would_overflow_session_start_is_refused() {
    let ws = tempfile::tempdir().unwrap();
    let records = ws.path().join(".sy");
    let long = "x".repeat(190);
    for n in 0..3 {
        write(
            &records,
            &format!("notices/old-{n}.json"),
            &json!({"id": format!("old-{n}"), "created": NOW, "changed": long, "why": long,
                "do": long, "rule": "AGENTS.md", "scope": {"level": "workspace"}})
            .to_string(),
        );
    }
    let p = Proposal {
        title: "Move a note".into(),
        why: "Notes live in notes/.".into(),
        changes: vec![],
    };
    let err = notice(&p, "AGENTS.md", &json!({}), Some(&records), NOW).unwrap_err();
    assert!(err.contains("doesn't fit session start"), "{err}");
    // With room, the agent's words win and the rest is written for it.
    let n = notice(
        &p,
        "AGENTS.md",
        &json!({"do": "Save notes in notes/.", "scope": "project:app"}),
        None,
        NOW,
    )
    .unwrap();
    assert_eq!(n.changed, "Move a note");
    assert_eq!(n.todo, "Save notes in notes/.");
    assert_eq!(scope_label(&n.scope), "project:app");
    assert!(notice(&p, "AGENTS.md", &json!("move it"), None, NOW).is_err());
}

#[test]
fn applied_a_correction_writes_its_notice_and_proposes_its_directions() {
    let ws = workspace();
    let data = tempfile::tempdir().unwrap();
    let r = ws.path();
    let store = Store::at(data.path());
    // Directions as they were before the correction.
    let set_up = sy_direct::corrections::follow_up_at(
        r,
        &[
            "03-skills/base/SKILL.md".to_owned(),
            "03-skills/tidy/SKILL.md".to_owned(),
        ],
        "set up",
        NOW,
    )
    .unwrap()
    .unwrap();
    sy_write::apply(r, &set_up, Duration::ZERO).unwrap();

    // The correction: base gets the line the routing map asks for.
    let before = std::fs::read(r.join("03-skills/base/SKILL.md")).unwrap();
    let p = Proposal {
        title: "Say when to load base".into(),
        why: "Every skill says when it loads. Base didn't.".into(),
        changes: vec![Change::new(
            "03-skills/base/SKILL.md",
            before,
            b"---\nname: base\n---\n# Base\n\nLoad first.\n".to_vec(),
        )],
    };
    let n = notice(
        &p,
        "02-shared-references/skill-frontmatter.md",
        &json!({"do": "Say when a skill loads."}),
        None,
        NOW,
    )
    .unwrap();
    let meta = Meta {
        fence: Some(fence()),
        review: None,
        record: Some(record()),
        notice: Some(n),
        asked: None,
    };
    let mut saved = store.save_with(&p, NOW, &meta).unwrap();
    let done = crate::reviewed::apply(r, &mut saved, Duration::ZERO).unwrap();
    saved.state = State::Applied;
    saved.written = done.written.iter().map(|c| c.path.clone()).collect();
    store.update(&saved).unwrap();
    let id = saved.notice.as_ref().unwrap().id.clone();
    assert!(r.join(sy_write::correction::path(&id)).exists());

    let follow = follow_up(&store, r, &saved, NOW)
        .unwrap()
        .expect("a refresh");
    assert_eq!(follow.follows.as_deref(), Some(saved.id.as_str()));
    assert_eq!(follow.written, Vec::<String>::new());
    assert!(
        follow
            .changes
            .iter()
            .all(|c| c.path.starts_with("_directions/") && c.path.ends_with(".json"))
    );

    // The log: one correction, its card as the next agent sees it, nobody has read it yet.
    let records = r.join(".sy");
    let list = store.list().unwrap();
    let mut marks = BTreeMap::new();
    let view = log(Some(&records), &list, &marks).unwrap();
    assert_eq!(view.corrections.len(), 1);
    let c = &view.corrections[0];
    assert_eq!(c.proposal.as_deref(), Some(saved.id.as_str()));
    assert_eq!(c.state, "applied");
    assert_eq!(c.rule, "02-shared-references/skill-frontmatter.md");
    assert_eq!(c.directions, Directions::Waiting);
    assert_eq!(c.follow_up.as_deref(), Some(follow.id.as_str()));
    assert!(
        c.card.contains("From now on: Say when a skill loads."),
        "{}",
        c.card
    );
    assert!(c.tokens > 0);
    assert!(c.read_by.is_empty());

    // Read by one session; then undone, it is still in the log, marked undone.
    marks.insert(
        id.clone(),
        vec![sy_session::seen::Mark {
            session: "s1".into(),
            surface: Some("claude-code".into()),
            at: "2026-11-16T11:00:00Z".into(),
        }],
    );
    assert_eq!(
        log(Some(&records), &list, &marks).unwrap().corrections[0]
            .read_by
            .len(),
        1
    );
    crate::reviewed::undo(r, &saved).unwrap();
    assert!(!r.join(sy_write::correction::path(&id)).exists());
    saved.state = State::Undone;
    store.update(&saved).unwrap();
    let view = log(Some(&records), &store.list().unwrap(), &marks).unwrap();
    assert_eq!(view.corrections.len(), 1);
    assert_eq!(view.corrections[0].state, "undone");
}

#[test]
fn only_an_applied_correction_gets_a_refresh() {
    let ws = workspace();
    let data = tempfile::tempdir().unwrap();
    let store = Store::at(data.path());
    let p = Proposal {
        title: "t".into(),
        why: "w".into(),
        changes: vec![Change::new("notes/a.md", vec![], b"# A\n".to_vec())],
    };
    let plain = store.save(&p, NOW).unwrap();
    assert!(follow_up(&store, ws.path(), &plain, NOW).unwrap().is_none());
}
