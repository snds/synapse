//! One index over every source (Stage L item L3.2): the workspace's items and every source's, each
//! with its source, switch state and rank, stored beside the files and kept current.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use sy_index::items::{ItemQuery, ItemState, ListedItem, SourceListing, WORKSPACE};
use sy_index::sources::By;
use sy_index::{Dialects, Index};
use sy_model::sources::{
    ItemKind, ItemRef, Preference, Source, SourceKind, SourcesLock, content_hash,
};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A small layered workspace: two skills, a framework, a knowledge note and a baton.
fn workspace() -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    write(
        ws.path(),
        "03-skills/figma-use/SKILL.md",
        "---\nname: figma-use\ndescription: Use Figma through its plugin API.\n---\n# Figma\n",
    );
    write(ws.path(), "03-skills/figma-use/reference/api.md", "# API\n");
    write(
        ws.path(),
        "03-skills/qa/SKILL.md",
        "---\nname: qa\ndescription: Check work.\n---\n# QA\n",
    );
    write(ws.path(), "01-frameworks/06-qa.md", "# QA framework\n");
    write(ws.path(), "08-knowledge/tokens.md", "# Tokens\n");
    write(ws.path(), "06-context/CRITICAL_FACTS.md", "# Facts\n");
    write(ws.path(), "07-projects/app/SESSION-STATE.md", "# Baton\n");
    ws
}

fn source(id: &str, kind: SourceKind, rank: u32) -> Source {
    Source {
        id: id.to_owned(),
        kind,
        location: if kind == SourceKind::Workspace {
            ".".to_owned()
        } else {
            id.to_owned()
        },
        git_ref: None,
        enabled: true,
        muted: false,
        rank,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    }
}

fn lock_with(sources: Vec<Source>) -> SourcesLock {
    SourcesLock {
        sources,
        ..SourcesLock::default()
    }
}

fn save_lock(root: &Path, lock: &SourcesLock) {
    fs::write(root.join("sources.lock"), lock.to_text()).unwrap();
}

/// The lock most tests use: the vault first, then a muted skills repository.
fn two_sources() -> SourcesLock {
    let mut repo = source("repo", SourceKind::GitRepo, 2);
    repo.muted = true;
    lock_with(vec![source("vault", SourceKind::Workspace, 1), repo])
}

fn repo_listing() -> SourceListing {
    let mut a = ListedItem::new("skills/figma-use", ItemKind::Skill, "figma-use");
    a.hash = Some("sha256:aa".to_owned());
    a.description = Some("Figma, the repo's way.".to_owned());
    let b = ListedItem::new("skills/lint", ItemKind::Skill, "lint");
    SourceListing {
        source: "repo".to_owned(),
        format: "git".to_owned(),
        commit: Some("abc123".to_owned()),
        items: vec![a, b],
        ..SourceListing::default()
    }
}

fn open(root: &Path, db: &Path) -> Index {
    let (dialect, _) = Dialects::builtin().detect(root);
    let mut ix = Index::open(db, root, dialect).unwrap();
    ix.refresh().unwrap();
    ix
}

fn r(source: &str, path: &str) -> ItemRef {
    ItemRef {
        source: source.to_owned(),
        path: path.to_owned(),
        kind: None,
        name: None,
    }
}

fn paths(items: &[sy_index::IndexItem]) -> Vec<String> {
    items
        .iter()
        .map(|i| format!("{}:{}", i.source, i.path))
        .collect()
}

#[test]
fn the_workspace_and_every_source_are_one_index_in_one_order() {
    let ws = workspace();
    save_lock(ws.path(), &two_sources());
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    let added = ix.sync_items(None).unwrap();
    assert_eq!(added.added.len(), 4, "{added:?}");
    ix.put_listing(&repo_listing()).unwrap();

    let skills = ix.items(&ItemQuery::kind(ItemKind::Skill)).unwrap();
    assert_eq!(
        paths(&skills),
        [
            "vault:03-skills/figma-use",
            "vault:03-skills/qa",
            "repo:skills/figma-use",
            "repo:skills/lint"
        ]
    );
    let fig = &skills[0];
    assert_eq!(fig.name, "figma-use");
    assert_eq!(
        fig.description.as_deref(),
        Some("Use Figma through its plugin API.")
    );
    assert_eq!(
        fig.hash.as_deref().unwrap(),
        content_hash(&ws.path().join("03-skills/figma-use")).unwrap()
    );
    assert_eq!(
        (fig.state, fig.by, fig.live, fig.rank),
        (ItemState::On, By::Source, true, 1)
    );
    // A baton, the contract's context and a skill's own files aren't items.
    let all = paths(&ix.items(&ItemQuery::default()).unwrap());
    assert!(!all.iter().any(|p| p.contains("SESSION-STATE")));
    assert!(!all.iter().any(|p| p.contains("reference/api.md")));
    assert!(all.contains(&"vault:01-frameworks/06-qa.md".to_owned()));
    assert!(all.contains(&"vault:08-knowledge/tokens.md".to_owned()));

    // Every item has one place in the whole order.
    let orders: Vec<u32> = ix
        .items(&ItemQuery::default())
        .unwrap()
        .iter()
        .map(|i| i.order)
        .collect();
    assert_eq!(orders, (1..=orders.len() as u32).collect::<Vec<_>>());
}

#[test]
fn a_muted_sources_items_are_visible_but_never_live() {
    // Security review LS3: nothing from a muted source reaches an agent.
    let ws = workspace();
    save_lock(ws.path(), &two_sources());
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    ix.sync_items(None).unwrap();
    ix.put_listing(&repo_listing()).unwrap();

    let lint = ix.item("repo", "skills/lint").unwrap().expect("listed");
    assert_eq!(lint.state, ItemState::Muted);
    assert!(!lint.live);
    let live = paths(&ix.items(&ItemQuery::live()).unwrap());
    assert!(!live.iter().any(|p| p.starts_with("repo:")), "{live:?}");
    let muted = ItemQuery {
        state: Some(ItemState::Muted),
        ..ItemQuery::default()
    };
    assert_eq!(ix.items(&muted).unwrap().len(), 2);
    // The repo's figma-use comes after the vault's; with the vault's off, an agent gets none.
    let cluster = [
        r("repo", "skills/figma-use"),
        r("vault", "03-skills/figma-use"),
    ];
    let ranked = ix.rank_items(&cluster).unwrap();
    assert_eq!(ranked[0].source, "vault");
    let mut lock = two_sources();
    lock.sources[0].items = Some(BTreeMap::from([("03-skills/figma-use".to_owned(), false)]));
    ix.set_lock(&lock).unwrap();
    let off = ix.item("vault", "03-skills/figma-use").unwrap().unwrap();
    assert_eq!((off.state, off.by), (ItemState::Off, By::Item));
    assert_eq!(ix.first_live_item(&cluster).unwrap(), None);
    // Unmuting the repo makes its copy the one an agent gets.
    lock.sources[1].muted = false;
    ix.set_lock(&lock).unwrap();
    let got = ix.first_live_item(&cluster).unwrap().unwrap();
    assert_eq!((got.source.as_str(), got.state), ("repo", ItemState::On));
}

#[test]
fn the_index_survives_a_restart() {
    let ws = workspace();
    save_lock(ws.path(), &two_sources());
    let db = tempfile::tempdir().unwrap();
    let file = db.path().join("ix.sqlite");
    let before = {
        let mut ix = open(ws.path(), &file);
        ix.sync_items(None).unwrap();
        ix.put_listing(&repo_listing()).unwrap();
        ix.items(&ItemQuery::default()).unwrap()
    };
    let ix = open(ws.path(), &file);
    assert_eq!(ix.items(&ItemQuery::default()).unwrap(), before);
    let repo = ix
        .item_sources()
        .unwrap()
        .into_iter()
        .find(|s| s.id == "repo")
        .unwrap();
    assert_eq!(repo.commit.as_deref(), Some("abc123"));
    assert_eq!((repo.items, repo.on, repo.live), (2, 2, 0));
    assert!(repo.muted && repo.listed_at.is_some());
}

#[test]
fn a_watcher_batch_rehashes_only_the_items_it_touched() {
    let ws = workspace();
    save_lock(ws.path(), &two_sources());
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    ix.sync_items(None).unwrap();
    let qa_before = ix.item("vault", "03-skills/qa").unwrap().unwrap();

    // A file inside a skill's folder changes the skill. The qa skill changed on disk too, but no
    // batch named it, so its stored hash stands until one does.
    write(
        ws.path(),
        "03-skills/figma-use/reference/api.md",
        "# API, v2\n",
    );
    write(
        ws.path(),
        "03-skills/qa/SKILL.md",
        "---\nname: qa\n---\n# QA, edited\n",
    );
    let (_, delta) = ix
        .update_delta(&["03-skills/figma-use/reference/api.md"])
        .unwrap();
    let change = ix.sync_items(Some(&delta)).unwrap();
    assert_eq!(change.changed.len(), 1, "{change:?}");
    assert_eq!(change.changed[0].path, "03-skills/figma-use");
    assert!(change.added.is_empty() && change.removed.is_empty());
    let fig = ix.item("vault", "03-skills/figma-use").unwrap().unwrap();
    assert_eq!(
        fig.hash.unwrap(),
        content_hash(&ws.path().join("03-skills/figma-use")).unwrap()
    );
    assert_eq!(
        ix.item("vault", "03-skills/qa").unwrap().unwrap(),
        qa_before
    );

    // A new skill folder and a removed note.
    write(ws.path(), "03-skills/new/SKILL.md", "# New\n");
    fs::remove_file(ws.path().join("08-knowledge/tokens.md")).unwrap();
    let (_, delta) = ix
        .update_delta(&["03-skills/new", "08-knowledge/tokens.md"])
        .unwrap();
    let change = ix.sync_items(Some(&delta)).unwrap();
    assert_eq!(change.added[0].path, "03-skills/new");
    assert_eq!(change.removed[0].path, "08-knowledge/tokens.md");
    assert_eq!(
        ix.item("vault", "03-skills/new").unwrap().unwrap().name,
        "new"
    );
}

#[test]
fn a_change_to_sources_lock_switches_items_on_the_next_batch() {
    let ws = workspace();
    save_lock(ws.path(), &two_sources());
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    ix.sync_items(None).unwrap();
    let mut lock = two_sources();
    lock.sources[0].items = Some(BTreeMap::from([(
        "08-knowledge/tokens.md".to_owned(),
        false,
    )]));
    lock.sources.sort_by(|a, b| a.id.cmp(&b.id));
    save_lock(ws.path(), &lock);
    let (_, delta) = ix.update_delta(&["sources.lock"]).unwrap();
    let change = ix.sync_items(Some(&delta)).unwrap();
    assert_eq!(change.changed.len(), 1, "{change:?}");
    let t = ix.item("vault", "08-knowledge/tokens.md").unwrap().unwrap();
    assert_eq!((t.state, t.by), (ItemState::Off, By::Item));

    // A lock that doesn't read keeps the last good switches, with a note.
    write(ws.path(), "sources.lock", "{ not json");
    let (_, delta) = ix.update_delta(&["sources.lock"]).unwrap();
    ix.sync_items(Some(&delta)).unwrap();
    let t = ix.item("vault", "08-knowledge/tokens.md").unwrap().unwrap();
    assert_eq!(t.state, ItemState::Off);
    let vault = ix
        .item_sources()
        .unwrap()
        .into_iter()
        .find(|s| s.id == "vault")
        .unwrap();
    assert!(
        vault.notes.iter().any(|n| n.contains("doesn't read")),
        "{:?}",
        vault.notes
    );
}

#[test]
fn a_source_that_fails_to_list_keeps_its_last_listing() {
    let ws = workspace();
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    ix.set_lock(&two_sources()).unwrap();
    ix.put_listing(&repo_listing()).unwrap();
    ix.listing_failed("repo", "git: the network is down")
        .unwrap();
    assert_eq!(
        ix.items(&ItemQuery {
            source: Some("repo".into()),
            ..ItemQuery::default()
        })
        .unwrap()
        .len(),
        2
    );
    let repo = ix
        .item_sources()
        .unwrap()
        .into_iter()
        .find(|s| s.id == "repo")
        .unwrap();
    assert_eq!(repo.error.as_deref(), Some("git: the network is down"));
    // A good listing clears the error.
    ix.put_listing(&repo_listing()).unwrap();
    let repo = ix
        .item_sources()
        .unwrap()
        .into_iter()
        .find(|s| s.id == "repo");
    assert_eq!(repo.unwrap().error, None);
}

#[test]
fn disconnecting_a_source_drops_its_items() {
    let ws = workspace();
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    ix.set_lock(&two_sources()).unwrap();
    ix.put_listing(&repo_listing()).unwrap();
    let change = ix
        .set_lock(&lock_with(vec![source("vault", SourceKind::Workspace, 1)]))
        .unwrap();
    assert_eq!(change.removed.len(), 2);
    assert!(ix.item("repo", "skills/lint").unwrap().is_none());
}

#[test]
fn a_lock_with_no_workspace_source_still_indexes_the_workspace_first() {
    let ws = workspace();
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    let mut repo = source("repo", SourceKind::GitRepo, 1);
    repo.muted = false;
    save_lock(ws.path(), &lock_with(vec![repo]));
    ix.sync_items(None).unwrap();
    ix.put_listing(&repo_listing()).unwrap();
    let first = &ix.items(&ItemQuery::default()).unwrap()[0];
    assert_eq!(first.source, WORKSPACE);
    assert!(
        ix.item_notes()
            .unwrap()
            .iter()
            .any(|n| n.contains("no workspace source"))
    );
}

#[test]
fn preferences_and_kinds_and_files_answer_from_the_index() {
    let ws = workspace();
    let mut lock = two_sources();
    lock.sources[1].muted = false;
    lock.prefer = vec![Preference {
        items: vec![
            r("repo", "skills/figma-use"),
            r("vault", "03-skills/figma-use"),
        ],
        note: None,
    }];
    save_lock(ws.path(), &lock);
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    ix.sync_items(None).unwrap();
    ix.put_listing(&repo_listing()).unwrap();
    let cluster = [
        r("vault", "03-skills/figma-use"),
        r("repo", "skills/figma-use"),
    ];
    let ranked = ix.rank_items(&cluster).unwrap();
    assert_eq!(
        (ranked[0].source.as_str(), ranked[0].preferred),
        ("repo", Some(1))
    );

    // SY-30: structure by kind, filtered by source.
    let kinds = ix.item_kinds(None).unwrap();
    let skill = kinds.iter().find(|k| k.kind == ItemKind::Skill).unwrap();
    assert_eq!((skill.items, skill.on), (4, 4));
    let vault_kinds: Vec<ItemKind> = ix
        .item_kinds(Some("vault"))
        .unwrap()
        .iter()
        .map(|k| k.kind)
        .collect();
    assert_eq!(
        vault_kinds,
        [ItemKind::Skill, ItemKind::Knowledge, ItemKind::Framework]
    );
    let found = ix
        .items(&ItemQuery {
            text: Some("plugin api".into()),
            ..ItemQuery::default()
        })
        .unwrap();
    assert_eq!(paths(&found), ["vault:03-skills/figma-use"]);

    // A file maps to the item that holds it.
    let held = ix
        .item_for_file("03-skills/figma-use/reference/api.md")
        .unwrap()
        .unwrap();
    assert_eq!(held.path, "03-skills/figma-use");
    assert!(
        ix.item_for_file("07-projects/app/SESSION-STATE.md")
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_new_dialect_rebuilds_the_files_and_keeps_every_other_source() {
    let ws = workspace();
    save_lock(ws.path(), &two_sources());
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    ix.sync_items(None).unwrap();
    ix.put_listing(&repo_listing()).unwrap();
    ix.record_run("2026-11-16T00:00:00Z", [0, 0, 1, 0, 0])
        .unwrap();
    let neutral = Dialects::builtin().fallback();
    let (_, delta) = ix.reopen_as(neutral).unwrap();
    assert_eq!(ix.dialect().id(), "neutral");
    assert!(delta.full);
    ix.sync_items(Some(&delta)).unwrap();
    // The neutral dialect knows skills but not the layered folders' kinds; the repo's items stay.
    assert!(ix.item("vault", "03-skills/qa").unwrap().is_some());
    assert!(
        ix.item("vault", "08-knowledge/tokens.md")
            .unwrap()
            .is_none()
    );
    assert!(ix.item("repo", "skills/lint").unwrap().is_some());
    assert_eq!(ix.runs(5).unwrap().len(), 1);
}

/// L4.1: a workspace's own harness file is a harness item, named by its id, with its title and
/// version, whatever its dialect calls it; only files directly in the root's `harnesses/` count.
#[test]
fn a_workspaces_own_harness_files_are_harness_items() {
    let ws = workspace();
    write(
        ws.path(),
        "harnesses/research.finding.json",
        r#"{"id": "research.finding", "title": "Research finding", "version": 3}"#,
    );
    write(ws.path(), "harnesses/notes/old.json", "{}");
    write(ws.path(), "07-projects/app/harnesses/x.json", "{}");
    save_lock(ws.path(), &two_sources());
    let db = tempfile::tempdir().unwrap();
    let mut ix = open(ws.path(), &db.path().join("ix.sqlite"));
    ix.sync_items(None).unwrap();
    let found = ix.items(&ItemQuery::kind(ItemKind::Harness)).unwrap();
    assert_eq!(paths(&found), ["vault:harnesses/research.finding.json"]);
    let h = &found[0];
    assert_eq!(h.name, "research.finding");
    assert_eq!(h.description.as_deref(), Some("Research finding"));
    assert_eq!(h.version.as_deref(), Some("3"));
    assert!(h.hash.is_some() && h.live);
    assert!(sy_index::items::is_harness_file("harnesses/a.json"));
    assert!(!sy_index::items::is_harness_file("harnesses/.json"));
    assert!(!sy_index::items::is_harness_file("x/harnesses/a.json"));
}
