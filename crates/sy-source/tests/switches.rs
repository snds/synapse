//! Switches and the order of preference (L2.2): the migration, the connectors and the switches key
//! an item the same way; every switch change is a proposal that moves no files.

mod common;

use std::time::Duration;

use common::*;
use serde_json::json;
use sy_index::sources::By;
use sy_model::sources::migrate::{ClaudePlugins, from_claude_plugins};
use sy_model::sources::{ItemKind, ItemRef, SourceKind, SourcesLock};
use sy_source::switches::{self, Set, Target};

fn r(source: &str, path: &str) -> ItemRef {
    ItemRef {
        source: source.to_owned(),
        path: path.to_owned(),
        kind: None,
        name: None,
    }
}

/// A lock migrated from Claude Code settings that name the fixture marketplace.
fn migrated() -> SourcesLock {
    let dir = fixture("marketplace");
    let input = ClaudePlugins::from_files(
        Some(&json!({
            "enabledPlugins": {"formatter@example": true, "linter@example": false},
            "extraKnownMarketplaces": {
                "example": {"source": {"source": "directory", "path": dir.to_str().unwrap()}}
            }
        })),
        None,
    );
    let (lock, report) = from_claude_plugins(None, &input, "2026-11-16");
    assert!(report.notes.is_empty(), "{:?}", report.notes);
    lock
}

#[test]
fn the_migration_the_connector_and_the_switches_key_plugins_by_name() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let lock = migrated();
    let market = lock.source("example").unwrap();
    assert!(!market.muted, "one of its plugins is on");
    let listing = sy_source::list(market, &cx).unwrap();
    let ix = switches::index(&lock, [&listing]);
    // Every switch the migration wrote names a listed item: no note says otherwise.
    assert!(ix.notes.is_empty(), "{:?}", ix.notes);
    let state = |p: &str| {
        let e = ix.get("example", p).unwrap();
        (e.on, e.by, e.live)
    };
    assert_eq!(state("formatter"), (true, By::Item, true));
    assert_eq!(
        state("plugins/formatter/skills/style"),
        (true, By::Plugin, true)
    );
    assert_eq!(state("linter"), (false, By::Item, false));
    assert_eq!(
        state("plugins/linter/agents/lint-reviewer.md"),
        (false, By::Plugin, false)
    );
    // Claude Code never turned it on, so it stays off though its marketplace is in use.
    assert_eq!(state("elsewhere"), (false, By::NotTurnedOn, false));
}

#[test]
fn a_plugin_in_a_repository_is_switched_by_its_path_and_gates_its_parts() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let dir = fixture("plugin-repo");
    let mut s = source("plugins", SourceKind::GitRepo, dir.to_str().unwrap());
    s.muted = false;
    let listing = sy_source::list(&s, &cx).unwrap();
    let plugin = listing
        .items
        .iter()
        .find(|i| i.kind == ItemKind::Plugin)
        .expect("the fixture holds a plugin");
    let parts: Vec<&str> = listing
        .items
        .iter()
        .filter(|i| i.kind != ItemKind::Plugin && i.plugin.as_deref() == Some(&plugin.name))
        .map(|i| i.path.as_str())
        .collect();
    assert!(!parts.is_empty());
    let lock = SourcesLock {
        sources: vec![s],
        ..SourcesLock::default()
    };
    let lock = switches::switch(&lock, "plugins", Target::Item(&plugin.path), Set::Off)
        .unwrap()
        .lock;
    let ix = switches::index(&lock, [&listing]);
    assert!(ix.notes.is_empty(), "{:?}", ix.notes);
    for p in parts {
        let e = ix.get("plugins", p).unwrap();
        assert_eq!((e.on, e.by), (false, By::Plugin), "{p}");
    }
}

#[test]
fn a_switch_is_a_proposal_that_moves_no_files_and_undoes_exactly() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("ws");
    std::fs::create_dir_all(ws.join("skills/keep")).unwrap();
    std::fs::write(ws.join("skills/keep/SKILL.md"), "---\nname: keep\n---\n").unwrap();
    let lock = migrated();
    std::fs::write(ws.join("sources.lock"), lock.to_text()).unwrap();
    let before = std::fs::read(ws.join("sources.lock")).unwrap();

    let edit = switches::switch(&lock, "example", Target::Item("elsewhere"), Set::On).unwrap();
    assert_eq!(edit.title, "Switch elsewhere in example on");
    let p = sy_write::sources::propose(&ws, &edit.lock, &edit.title, &edit.why)
        .unwrap()
        .expect("a change");
    assert_eq!(p.changes.len(), 1);
    assert_eq!(p.changes[0].path, "sources.lock");
    let applied = sy_write::apply(&ws, &p, Duration::ZERO).unwrap();
    let now = sy_write::sources::read(&ws).unwrap().unwrap();
    assert!(now.source("example").unwrap().items.as_ref().unwrap()["elsewhere"]);
    assert!(ws.join("skills/keep/SKILL.md").is_file(), "no file moved");
    sy_write::undo(&ws, &applied).unwrap();
    assert_eq!(std::fs::read(ws.join("sources.lock")).unwrap(), before);

    // The same setting again proposes nothing.
    let same = switches::switch(&lock, "example", Target::Item("formatter"), Set::On).unwrap();
    assert!(
        sy_write::sources::propose(&ws, &same.lock, &same.title, &same.why)
            .unwrap()
            .is_none()
    );
}

#[test]
fn switches_set_and_follow() {
    let lock = migrated();
    let off = switches::switch(&lock, "example", Target::Source, Set::Off).unwrap();
    assert!(!off.lock.source("example").unwrap().enabled);
    assert!(switches::switch(&lock, "example", Target::Source, Set::Follow).is_err());
    let cat = switches::switch(&lock, "example", Target::Category("design"), Set::On).unwrap();
    assert_eq!(
        cat.lock.source("example").unwrap().categories,
        Some([("design".to_owned(), true)].into())
    );
    let back = switches::switch(
        &cat.lock,
        "example",
        Target::Category("design"),
        Set::Follow,
    )
    .unwrap();
    assert_eq!(back.lock.source("example").unwrap().categories, None);
    let follow = switches::switch(&lock, "example", Target::Item("linter"), Set::Follow).unwrap();
    assert_eq!(
        follow.lock.source("example").unwrap().items,
        Some([("formatter".to_owned(), true)].into())
    );
    assert!(switches::switch(&lock, "nope", Target::Source, Set::On).is_err());
    assert!(switches::switch(&lock, "example", Target::Item("/abs"), Set::On).is_err());
    // Turning on an item in a muted source says it still reaches no agent.
    let (lock, s) = sy_source::connect(
        &lock,
        SourceKind::GitRepo,
        "obra/superpowers",
        None,
        "2026-11-16",
    )
    .unwrap();
    let e = switches::switch(&lock, &s.id, Target::Item("skills/x"), Set::On).unwrap();
    assert!(e.why.contains("muted"), "{}", e.why);
}

#[test]
fn the_order_of_sources_and_per_kind() {
    let lock = migrated(); // workspace 1, example 2
    assert!(
        switches::order(&lock, &["example"]).is_err(),
        "names every source"
    );
    assert!(switches::order(&lock, &["example", "example", "workspace"]).is_err());
    let e = switches::order(&lock, &["example", "workspace"]).unwrap();
    assert_eq!(e.lock.source("example").unwrap().rank, 1);
    assert_eq!(e.lock.source("workspace").unwrap().rank, 2);

    let k = switches::order_kind(&lock, ItemKind::Skill, &["example", "workspace"]).unwrap();
    let ex = k.lock.source("example").unwrap();
    assert_eq!(ex.rank, 2);
    assert_eq!(ex.rank_for(ItemKind::Skill), 1);
    assert_eq!(ex.rank_for(ItemKind::Rule), 2);
    // The same order as the sources' own leaves no separate entry.
    let same = switches::order_kind(&k.lock, ItemKind::Skill, &["workspace", "example"]).unwrap();
    assert!(same.lock.sources.iter().all(|s| s.rank_by_kind.is_none()));
    let cleared = switches::clear_order_kind(&k.lock, ItemKind::Skill).unwrap();
    assert_eq!(cleared.lock, lock.sorted());
}

#[test]
fn a_preference_is_one_list_per_item() {
    let lock = migrated();
    assert!(switches::prefer(&lock, &[r("example", "formatter")], None).is_err());
    assert!(
        switches::prefer(
            &lock,
            &[r("example", "formatter"), r("example", "formatter")],
            None
        )
        .is_err()
    );
    assert!(switches::prefer(&lock, &[r("ghost", "a"), r("example", "formatter")], None).is_err());
    let a = switches::prefer(
        &lock,
        &[
            r("example", "plugins/formatter/skills/style"),
            r("workspace", "skills/style"),
            r("example", "linter"),
        ],
        Some("style guides"),
    )
    .unwrap();
    assert_eq!(a.lock.prefer.len(), 1);
    // A new list takes its items out of the old one; a list left with one item goes.
    let b = switches::prefer(
        &a.lock,
        &[r("example", "linter"), r("workspace", "skills/style")],
        None,
    )
    .unwrap();
    assert_eq!(b.lock.prefer.len(), 1);
    assert_eq!(b.lock.prefer[0].items[0].path, "linter");
    // The lock reads back.
    sy_model::sources::parse(&b.lock.to_text()).unwrap();
    let c = switches::unprefer(&b.lock, &r("workspace", "skills/style")).unwrap();
    assert!(c.lock.prefer.is_empty());
    assert!(switches::unprefer(&c.lock, &r("workspace", "skills/style")).is_err());
}
