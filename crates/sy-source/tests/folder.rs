//! The local-folder adapter (plan 18 T8: its own fixture test).

mod common;

use common::*;
use sy_model::sources::{ItemKind, SourceKind, content_hash};

#[test]
fn reads_a_folder_in_place_without_writing_to_it() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("my-skills");
    copy_tree(&fixture("skills-repo"), &dir);
    let before = content_hash(&dir).unwrap();
    let cx = context(t.path());
    let s = source("my-skills", SourceKind::GitRepo, dir.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.format, "folder");
    assert_eq!(l.commit, None);
    assert_eq!(paths(&l), ["skills/brand", "skills/pdf", "skills/xlsx"]);
    let brand = item(&l, "skills/brand");
    assert_eq!(brand.kind, ItemKind::Skill);
    assert_eq!(brand.name, "brand-guidelines");
    let dest = scratch(t.path());
    let got = sy_source::fetch(&s, item(&l, "skills/pdf"), &cx, &dest).unwrap();
    assert!(got.path.join("reference.md").is_file());
    assert_eq!(
        content_hash(&dir).unwrap(),
        before,
        "the source is untouched"
    );
    assert!(!cx.cache.join("git").exists(), "nothing was cloned");
}

#[test]
fn a_relative_location_is_read_from_the_workspace() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    copy_tree(&fixture("skills-repo"), &cx.workspace.join("vendor/skills"));
    let s = source("vendored", SourceKind::GitRepo, "vendor/skills");
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.items.len(), 3);
}

#[test]
fn an_item_holding_a_symlink_is_left_out_and_named() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("src");
    copy_tree(&fixture("skills-repo"), &dir);
    std::os::unix::fs::symlink("/etc/hosts", dir.join("skills/xlsx/hosts.md")).unwrap();
    let cx = context(t.path());
    let s = source("src", SourceKind::GitRepo, dir.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(paths(&l), ["skills/brand", "skills/pdf"]);
    assert!(
        l.notes
            .iter()
            .any(|n| n.starts_with("left out: skills/xlsx") && n.contains("symlink")),
        "{:?}",
        l.notes
    );
}
