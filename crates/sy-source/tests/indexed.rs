//! Connector listings into the one index (Stage L item L3.2).

mod common;

use common::*;
use sy_index::items::{ItemQuery, ItemState};
use sy_index::{Dialects, Index};
use sy_model::sources::{SourceKind, SourcesLock};

fn write(root: &std::path::Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn layered(root: &std::path::Path) {
    write(
        root,
        "03-skills/figma-use/SKILL.md",
        "---\nname: figma-use\ndescription: Use Figma.\nversion: \"2.0\"\n---\n# Figma\n",
    );
    write(root, "03-skills/figma-use/reference/api.md", "# API\n");
    write(
        root,
        "03-skills/loose.md",
        "# A skill file outside a folder\n",
    );
    write(root, "01-frameworks/06-qa.md", "---\nname: QA\n---\n# QA\n");
    write(root, "08-knowledge/tokens.md", "# Tokens\n");
    write(root, "06-context/CRITICAL_FACTS.md", "# Facts\n");
    write(root, "07-projects/app/SESSION-STATE.md", "# Baton\n");
}

fn open(root: &std::path::Path) -> Index {
    let (dialect, _) = Dialects::builtin().detect(root);
    let mut ix = Index::open_in_memory(root, dialect).unwrap();
    ix.refresh().unwrap();
    ix
}

#[test]
fn the_index_and_the_workspace_connector_agree() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    layered(&cx.workspace);
    let s = source("vault", SourceKind::Workspace, ".");
    let listing = sy_source::list(&s, &cx).unwrap();
    let mut ix = open(&cx.workspace);
    let mut lock = SourcesLock::default();
    lock.sources.push(s);
    ix.set_lock(&lock).unwrap();
    ix.sync_items(None).unwrap();
    let from_index: Vec<_> = ix
        .items(&ItemQuery::default())
        .unwrap()
        .into_iter()
        .map(|i| (i.path, i.kind, i.name, i.description, i.version, i.hash))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let from_connector: Vec<_> = listing
        .items
        .into_iter()
        .map(|i| (i.path, i.kind, i.name, i.description, i.version, i.hash))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(from_index, from_connector);
    assert_eq!(from_index.len(), 3, "{from_index:?}");
    assert!(from_index.iter().any(|i| i.4.as_deref() == Some("2.0")));
}

#[test]
fn refresh_lists_every_source_into_the_index_and_keeps_a_failed_ones_last_listing() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    layered(&cx.workspace);
    let dir = t.path().join("my-skills");
    copy_tree(&fixture("skills-repo"), &dir);
    let mut vault = source("vault", SourceKind::Workspace, ".");
    (vault.muted, vault.rank) = (false, 1);
    let folder = source("my-skills", SourceKind::GitRepo, dir.to_str().unwrap());
    let lock = SourcesLock {
        sources: vec![folder, vault],
        ..SourcesLock::default()
    };
    let mut ix = open(&cx.workspace);
    ix.sync_items(None).unwrap();
    let done = sy_source::indexed::refresh(&mut ix, &lock, &cx, None).unwrap();
    assert_eq!(done.len(), 1, "the workspace is the watcher's");
    assert!(done[0].result.is_ok(), "{done:?}");
    let brand = ix.item("my-skills", "skills/brand").unwrap().unwrap();
    assert_eq!(brand.state, ItemState::Muted, "a new source starts muted");
    assert!(!brand.live);
    assert!(
        ix.item("vault", "03-skills/figma-use")
            .unwrap()
            .unwrap()
            .live
    );

    // The folder is read in place, so it is one to watch.
    let watched = sy_source::indexed::local_folders(&lock, &cx);
    assert_eq!(watched, [("my-skills".to_owned(), dir.clone())]);

    // The folder goes: its listing fails, and the index keeps what it last saw.
    std::fs::rename(&dir, t.path().join("gone")).unwrap();
    let done = sy_source::indexed::refresh(&mut ix, &lock, &cx, Some(&["my-skills"])).unwrap();
    assert!(done[0].result.is_err());
    assert!(ix.item("my-skills", "skills/brand").unwrap().is_some());
    let src = ix
        .item_sources()
        .unwrap()
        .into_iter()
        .find(|s| s.id == "my-skills")
        .unwrap();
    assert!(src.error.is_some());
}
