//! Copying a catalog item at its pin (L6.7). Every test runs offline, on local git repositories.

mod common;

use std::path::Path;

use common::{commit_all, context, repo};
use sy_model::sources::ItemKind;
use sy_source::catalog::bundle::Provenance;
use sy_source::catalog::fetch::files;
use sy_source::tree;

fn pin(location: &Path, commit: &str, path: &str) -> Provenance {
    Provenance {
        origin: "catalog",
        source: "fixture-skills".to_owned(),
        // As a git address, so it reads like a remote that can go away.
        location: format!("file://{}", location.display()),
        commit: commit.to_owned(),
        path: path.to_owned(),
        hash: tree::hash(location, path).unwrap(),
        licence: "Apache-2.0".to_owned(),
    }
}

#[test]
fn an_item_is_read_at_its_pin_and_then_from_the_cache_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    let first = repo("skills-repo", &src);
    let p = pin(&src, &first, "skills/pdf");
    let cx = context(tmp.path());

    // A later commit changes the item; the pin still reads the pinned bytes.
    std::fs::write(src.join("skills/pdf/SKILL.md"), "changed\n").unwrap();
    commit_all(&src, "second");
    let got = files(&p, ItemKind::Skill, "pdf", &cx).unwrap();
    let paths: Vec<&str> = got.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, vec!["SKILL.md", "reference.md"]);
    assert_ne!(got[0].text, "changed\n");

    // The source goes away (no network): the cache's checkout of the commit is enough.
    std::fs::remove_dir_all(&src).unwrap();
    let again = files(&p, ItemKind::Skill, "pdf", &cx).unwrap();
    assert_eq!(again, got);
}

#[test]
fn a_changed_hash_a_missing_commit_and_a_binary_file_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    let first = repo("skills-repo", &src);
    let cx = context(tmp.path());

    let mut stale = pin(&src, &first, "skills/pdf");
    stale.hash = format!("sha256:{}", "0".repeat(64));
    let e = files(&stale, ItemKind::Skill, "pdf", &cx).unwrap_err();
    assert!(e.contains("changed since it was pinned"), "{e}");

    let gone = pin(&src, &"1".repeat(40), "skills/pdf");
    assert!(files(&gone, ItemKind::Skill, "pdf", &cx).is_err());

    std::fs::write(
        src.join("skills/brand/logo.png"),
        [0x89, b'P', b'N', b'G', 0xff, 0xfe],
    )
    .unwrap();
    let second = commit_all(&src, "a picture");
    let pic = pin(&src, &second, "skills/brand");
    let e = files(&pic, ItemKind::Skill, "brand", &cx).unwrap_err();
    assert!(e.contains("logo.png isn't text"), "{e}");
}

#[test]
fn a_full_commit_is_told_from_a_branch() {
    assert!(tree::is_commit(&"a".repeat(40)));
    assert!(tree::is_commit(&"0".repeat(64)));
    assert!(!tree::is_commit("main"));
    assert!(!tree::is_commit(&"A".repeat(40)));
}
