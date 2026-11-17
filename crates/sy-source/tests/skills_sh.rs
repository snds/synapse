//! The skills.sh adapter (plan 18 T8: its own fixture test).

mod common;

use common::*;
use sy_model::sources::{ItemKind, SourceKind, content_hash};

#[test]
fn lists_the_locks_skills_with_their_copies_and_repositories() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let dir = fixture("skills-sh");
    let s = source("skills-sh", SourceKind::SkillIndex, dir.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.format, "skills-sh");
    assert_eq!(l.version.as_deref(), Some("3"));
    assert_eq!(paths(&l), ["skills/defuddle", "skills/json-canvas"]);
    let d = item(&l, "skills/defuddle");
    assert_eq!(d.kind, ItemKind::Skill);
    assert_eq!(
        d.description.as_deref(),
        Some("Strip clutter from a web page.")
    );
    assert_eq!(
        d.hash.as_deref().unwrap(),
        content_hash(&dir.join("skills/defuddle")).unwrap()
    );
    let r = d.remote.as_ref().unwrap();
    assert_eq!(r.url, "https://github.com/example/obsidian-skills.git");
    assert_eq!(r.path.as_deref(), Some("skills/defuddle"));
    assert_eq!(
        r.tree.as_deref(),
        Some("db0b775af7e7d603f59fa2b67bdef615baf1a48f")
    );
    // Not installed here: no hash, but the repository is known from owner/repo.
    let j = item(&l, "skills/json-canvas");
    assert_eq!(j.hash, None);
    assert_eq!(
        j.remote.as_ref().unwrap().url,
        "https://github.com/example/obsidian-skills.git"
    );
    assert!(
        l.notes.iter().any(|n| n.contains("../escape")),
        "{:?}",
        l.notes
    );
    assert!(
        l.notes.iter().any(|n| n.contains("orphan")),
        "{:?}",
        l.notes
    );
    let dest = scratch(t.path());
    let got = sy_source::fetch(&s, d, &cx, &dest).unwrap();
    assert_eq!(got.path, dest.join("defuddle"));
}

#[test]
fn the_lock_file_itself_is_a_location_too() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let file = fixture("skills-sh").join("skills-lock.json");
    let s = source("s", SourceKind::SkillIndex, file.to_str().unwrap());
    assert_eq!(sy_source::list(&s, &cx).unwrap().items.len(), 2);
}

#[test]
fn fetches_a_skill_that_isnt_installed_from_its_repository() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("obsidian-skills");
    let head = repo("skills-repo", &up);
    let lockdir = t.path().join("lock");
    std::fs::create_dir_all(&lockdir).unwrap();
    let lock = serde_json::json!({
        "version": 1,
        "skills": {"xlsx": {"source": up.to_str().unwrap(), "sourceType": "local", "sourceUrl": up.to_str().unwrap(), "skillPath": "skills/xlsx/SKILL.md"}}
    });
    std::fs::write(lockdir.join("skills-lock.json"), lock.to_string()).unwrap();
    let cx = context(t.path());
    let s = source("s", SourceKind::SkillIndex, lockdir.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    let x = item(&l, "skills/xlsx");
    assert_eq!(x.hash, None);
    let got = sy_source::fetch(&s, x, &cx, &scratch(t.path())).unwrap();
    assert_eq!(got.commit.as_deref(), Some(head.as_str()));
    assert_eq!(got.hash, content_hash(&up.join("skills/xlsx")).unwrap());
}

#[test]
fn an_unknown_lock_version_fails_this_adapter_only() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let s = source(
        "s",
        SourceKind::SkillIndex,
        fixture("skills-sh-v9").to_str().unwrap(),
    );
    let err = sy_source::list(&s, &cx).unwrap_err();
    assert_eq!(err.format, "skills-sh");
    assert!(err.message.contains("lock version 9"), "{err}");
}
