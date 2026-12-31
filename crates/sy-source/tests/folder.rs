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

#[cfg(unix)]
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

/// L4.1: a source's `harnesses/*.json` are harness items, named by their file, with their title
/// and version; the catalog reads one where the listing left it, and refuses a changed or
/// symlinked one.
#[test]
fn a_sources_harnesses_are_listed_and_read_in_place() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("src");
    copy_tree(&fixture("skills-repo"), &dir);
    std::fs::create_dir_all(dir.join("harnesses")).unwrap();
    let text = r#"{"id": "spec.review", "title": "Spec review", "version": 2}"#;
    std::fs::write(dir.join("harnesses/spec.review.json"), text).unwrap();
    let cx = context(t.path());
    let s = source("src", SourceKind::GitRepo, dir.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    let h = item(&l, "harnesses/spec.review.json");
    assert_eq!(h.kind, ItemKind::Harness);
    assert_eq!(h.name, "spec.review");
    assert_eq!(h.description.as_deref(), Some("Spec review"));
    assert_eq!(h.version.as_deref(), Some("2"));
    let read = sy_source::read_listed(&s, &h.path, h.hash.as_deref(), &cx).unwrap();
    assert_eq!(read, text);
    assert!(sy_source::read_listed(&s, "../x.json", None, &cx).is_err());
    std::fs::write(dir.join("harnesses/spec.review.json"), "{}").unwrap();
    let changed = sy_source::read_listed(&s, &h.path, h.hash.as_deref(), &cx).unwrap_err();
    assert!(changed.contains("list it again"), "{changed}");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/etc/hosts", dir.join("harnesses/hosts.json")).unwrap();
        let linked = sy_source::read_listed(&s, "harnesses/hosts.json", None, &cx).unwrap_err();
        assert!(linked.contains("symlink"), "{linked}");
    }
}

#[test]
fn a_git_source_not_yet_checked_out_is_not_read() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let s = source("far", SourceKind::GitRepo, "https://example.org/far.git");
    let e = sy_source::read_listed(&s, "harnesses/a.json", None, &cx).unwrap_err();
    assert!(e.contains("not read yet"), "{e}");
    assert!(!cx.cache.join("git").exists(), "nothing was fetched");
}
