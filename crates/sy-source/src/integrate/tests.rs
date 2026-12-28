//! Adding a repository offline: what is copied, what is only linked, what waits for a yes, and
//! what its switches do to the items agents get.

use std::sync::Arc;

use sy_index::sources::{Listed, SourceIndex};
use sy_model::sources::Mode;
use sy_model::sources::integration::Group;

use super::*;

struct NoNet;

impl crate::Http for NoNet {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        Err(format!("{url} answered 404"))
    }
}

struct Ws {
    d: tempfile::TempDir,
    cx: Context,
}

const TDD: &str = "---\nname: tdd\ndescription: Test first.\n---\nTest first.\n";
const MIT: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy";
const BARE: &str = "---\nname: bare\ndescription: Has no licence.\n---\nHello.\n";
const CLI: &str = r#"{"name":"@o/cli","version":"1.0.0","license":"MIT","bin":{"o":"x.js"}}"#;

fn ws(files: &[(&str, &str)]) -> Ws {
    let d = tempfile::tempdir().unwrap();
    for (rel, text) in files {
        write(&d.path().join("up"), rel, text);
    }
    std::fs::create_dir_all(d.path().join("ws/skills")).unwrap();
    let cx = Context::new(d.path().join("ws"), d.path().join("cache")).with_http(Arc::new(NoNet));
    Ws { d, cx }
}

fn write(at: &Path, rel: &str, text: &str) {
    let p = at.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

impl Ws {
    fn root(&self) -> std::path::PathBuf {
        self.d.path().join("ws")
    }

    fn what(&self) -> Add {
        Add {
            location: self.d.path().join("up").to_string_lossy().into_owned(),
            ..Add::default()
        }
    }

    fn add(&self, lock: &SourcesLock, what: &Add) -> Result<Added, String> {
        add(&self.root(), &self.cx, lock, None, what, "2026-12-27")
    }
}

/// The lock the proposal writes.
fn lock_of(a: &Added) -> SourcesLock {
    let p = a.proposal.as_ref().expect("a proposal");
    let c = p.changes.iter().find(|c| c.path == FILE).unwrap();
    sy_model::sources::parse(std::str::from_utf8(&c.after).unwrap()).unwrap()
}

fn files(a: &Added) -> Vec<&str> {
    let p = a.proposal.as_ref().expect("a proposal");
    p.changes.iter().map(|c| c.path.as_str()).collect()
}

/// Whether an agent would get each skill, by the source index.
fn live(lock: &SourcesLock, paths: &[&str]) -> Vec<bool> {
    let id = lock.integrations[0].id.clone();
    let listed = |p: &&str| Listed {
        path: (*p).to_owned(),
        kind: sy_model::sources::ItemKind::Skill,
        name: (*p).to_owned(),
        plugin: None,
        category: None,
    };
    let ix = SourceIndex::build(lock, [(id.clone(), paths.iter().map(listed).collect())]);
    paths.iter().map(|p| ix.get(&id, p).unwrap().live).collect()
}

#[test]
fn a_licensed_skill_is_copied_an_unlicensed_one_linked_and_a_tool_only_pinned() {
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/tdd/LICENSE", MIT),
        ("skills/bare/SKILL.md", BARE),
        ("cli/package.json", CLI),
    ]);
    let a = w.add(&SourcesLock::default(), &w.what()).unwrap();
    assert_eq!(
        files(&a),
        ["skills/tdd/LICENSE", "skills/tdd/SKILL.md", FILE]
    );
    let lock = lock_of(&a);
    assert_eq!(lock.version, 3);
    let modes: Vec<_> = lock
        .entries
        .iter()
        .map(|e| (e.item.path.as_str(), e.mode))
        .collect();
    assert_eq!(
        modes,
        [("skills/bare", Mode::Link), ("skills/tdd", Mode::Copy)]
    );
    let i = &lock.integrations[0];
    let tool = i.parts.iter().find(|p| p.kind == PartKind::Tool).unwrap();
    assert_eq!(tool.published.as_deref(), Some("npm:@o/cli"));
    assert_eq!(i.permission(tool), Permission::AskFirst);
    assert_eq!(live(&lock, &["skills/bare", "skills/tdd"]), [true, true]);

    let again = w.add(&lock, &w.what()).unwrap_err();
    assert!(again.contains("already added"), "{again}");
}

#[test]
fn only_picked_parts_reach_an_agent_and_a_new_one_upstream_does_not() {
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/tdd/LICENSE", MIT),
        ("skills/bare/SKILL.md", BARE),
    ]);
    let what = Add {
        parts: Some(vec!["skill-bare".into()]),
        ..w.what()
    };
    let lock = lock_of(&w.add(&SourcesLock::default(), &what).unwrap());
    let paths = ["skills/bare", "skills/tdd", "skills/new"];
    assert_eq!(live(&lock, &paths), [true, false, false]);

    let id = lock.integrations[0].id.clone();
    let off = Settings {
        on: Some(false),
        ..Settings::default()
    };
    let off = set(&lock, &id, &off).unwrap().lock;
    assert_eq!(live(&off, &paths), [false; 3]);

    // Its files were never taken, so it goes through the gate first.
    let on: Settings = serde_json::from_value(serde_json::json!({
        "parts": {"skill-tdd": {"on": true}}
    }))
    .unwrap();
    assert!(set(&lock, &id, &on).unwrap_err().starts_with(NEEDS_FILES));
}

#[test]
fn a_taken_place_gets_a_copy_beside_it() {
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    write(&w.root(), "skills/tdd/SKILL.md", "Mine.\n");
    let a = w.add(&SourcesLock::default(), &w.what()).unwrap();
    assert_eq!(
        files(&a),
        ["skills/tdd-up/LICENSE", "skills/tdd-up/SKILL.md", FILE]
    );
}

#[test]
fn a_script_waits_for_a_yes_and_nothing_is_proposed_until_then() {
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/tdd/LICENSE", MIT),
        ("skills/tdd/run.sh", "#!/bin/sh\necho hi\n"),
    ]);
    let a = w.add(&SourcesLock::default(), &w.what()).unwrap();
    assert!(a.proposal.is_none());
    assert_eq!(a.asks[0].part, "skill-tdd");
    let what = Add {
        consent: a.asks.iter().map(|x| x.id.clone()).collect(),
        ..w.what()
    };
    let a = w.add(&SourcesLock::default(), &what).unwrap();
    assert!(files(&a).contains(&"skills/tdd/run.sh"));
}

#[test]
fn something_else_than_what_was_seen_is_refused() {
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    let what = Add {
        commit: Some("0".repeat(40)),
        ..w.what()
    };
    let e = w.add(&SourcesLock::default(), &what).unwrap_err();
    assert!(e.contains("Look again"), "{e}");
    let what = Add {
        parts: Some(vec!["skill-ghost".into()]),
        ..w.what()
    };
    let e = w.add(&SourcesLock::default(), &what).unwrap_err();
    assert!(e.contains("no part skill-ghost"), "{e}");
}

#[test]
fn a_group_permission_covers_its_parts_and_null_follows_the_group_again() {
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/tdd/LICENSE", MIT),
        ("cli/package.json", CLI),
    ]);
    let lock = lock_of(&w.add(&SourcesLock::default(), &w.what()).unwrap());
    let id = lock.integrations[0].id.clone();
    let change = |lock: &SourcesLock, v: serde_json::Value| {
        set(lock, &id, &serde_json::from_value(v).unwrap())
            .unwrap()
            .lock
    };
    let tool = |lock: &SourcesLock| {
        let i = &lock.integrations[0];
        let p = i.parts.iter().find(|p| p.kind.group() == Group::Runs);
        (p.unwrap().permission, i.permission(p.unwrap()))
    };
    let part = lock.integrations[0]
        .parts
        .iter()
        .find(|p| p.kind == PartKind::Tool)
        .unwrap()
        .id
        .clone();
    let own =
        |v: serde_json::Value| serde_json::json!({"parts": {part.clone(): {"permission": v}}});
    let one = change(&lock, own("never".into()));
    assert_eq!(tool(&one), (Some(Permission::Never), Permission::Never));
    let back = change(&one, own(serde_json::Value::Null));
    assert_eq!(tool(&back), (None, Permission::AskFirst));
    let all = change(&one, serde_json::json!({"permissions": {"runs": "always"}}));
    assert_eq!(tool(&all), (None, Permission::Always));

    let where_ = serde_json::json!({"projects": ["p_1"], "chats": false, "review": "off"});
    let i = change(&lock, where_).integrations[0].clone();
    assert_eq!(i.projects, Projects::Picked(vec!["p_1".into()]));
    assert_eq!((i.chats, i.review), (false, Review::Off));
    // A project's title isn't an id: the lock can be public.
    let titled = serde_json::from_value(serde_json::json!({"projects": ["Secret plan"]})).unwrap();
    assert!(set(&lock, &id, &titled).is_err());
}
