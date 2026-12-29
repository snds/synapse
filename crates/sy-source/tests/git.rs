//! The git adapter, on local repositories only (plan 18 T8: its own fixture test).

mod common;

use common::*;
use sy_model::sources::{ItemKind, SourceKind, content_hash};

#[test]
fn lists_a_plugin_repo_at_its_commit() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("superpowers");
    let head = repo("plugin-repo", &up);
    let cx = context(t.path());
    let s = source("superpowers", SourceKind::GitRepo, up.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.format, "git");
    assert_eq!(l.commit.as_deref(), Some(head.as_str()));
    assert_eq!(
        paths(&l),
        [
            ".",
            "agents/code-reviewer.md",
            "commands/brainstorm.md",
            "hooks/hooks.json",
            "skills/brainstorming",
            "skills/test-driven-development",
        ]
    );
    let root = item(&l, ".");
    assert_eq!(root.kind, ItemKind::Plugin);
    assert_eq!(root.name, "superpowers");
    assert_eq!(root.version.as_deref(), Some("4.0.0"));
    let skill = item(&l, "skills/brainstorming");
    assert_eq!(skill.kind, ItemKind::Skill);
    assert_eq!(
        skill.description.as_deref(),
        Some("Turn a rough idea into a design before writing code.")
    );
    assert_eq!(skill.plugin.as_deref(), Some("superpowers"));
    // The listed hash is the one sources.lock would pin for the same bytes.
    assert_eq!(
        skill.hash.as_deref().unwrap(),
        content_hash(&up.join("skills/brainstorming")).unwrap()
    );
    assert_eq!(item(&l, "agents/code-reviewer.md").kind, ItemKind::Agent);
    assert_eq!(item(&l, "commands/brainstorm.md").kind, ItemKind::Command);
    assert_eq!(item(&l, "hooks/hooks.json").kind, ItemKind::Hook);
    // The checkout lives in the cache, never in the workspace.
    assert!(std::fs::read_dir(&cx.workspace).unwrap().next().is_none());
    assert!(cx.cache.join("git").is_dir());
}

#[test]
fn a_new_commit_shows_as_a_new_commit_and_a_new_hash() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("up");
    let first = repo("plugin-repo", &up);
    let cx = context(t.path());
    let s = source("up", SourceKind::GitRepo, up.to_str().unwrap());
    let before = sy_source::list(&s, &cx).unwrap();
    std::fs::write(
        up.join("skills/brainstorming/SKILL.md"),
        "---\nname: brainstorming\ndescription: Now with a gate.\n---\n\n# Brainstorming\n",
    )
    .unwrap();
    let second = commit_all(&up, "add a gate");
    assert_ne!(first, second);
    let after = sy_source::list(&s, &cx).unwrap();
    assert_eq!(after.commit.as_deref(), Some(second.as_str()));
    let (b, a) = (
        item(&before, "skills/brainstorming"),
        item(&after, "skills/brainstorming"),
    );
    assert_ne!(b.hash, a.hash);
    assert_eq!(
        item(&before, "skills/test-driven-development").hash,
        item(&after, "skills/test-driven-development").hash
    );
    // An item listed before the change no longer fetches: its bytes moved on.
    let dest = scratch(t.path());
    let err = sy_source::fetch(&s, b, &cx, &dest).unwrap_err();
    assert!(err.message.contains("changed since it was listed"), "{err}");
    assert!(
        std::fs::read_dir(&dest).unwrap().next().is_none(),
        "the stale copy was removed"
    );
}

#[test]
fn fetches_a_skill_and_the_whole_plugin_with_their_listed_hashes() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("up");
    let head = repo("plugin-repo", &up);
    let cx = context(t.path());
    let s = source("up", SourceKind::GitRepo, up.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    let dest = scratch(t.path());
    let skill = item(&l, "skills/test-driven-development");
    let got = sy_source::fetch(&s, skill, &cx, &dest).unwrap();
    assert_eq!(got.path, dest.join("test-driven-development"));
    assert_eq!(Some(got.hash.as_str()), skill.hash.as_deref());
    assert_eq!(got.commit.as_deref(), Some(head.as_str()));
    assert!(got.path.join("SKILL.md").is_file());
    // The root item leaves out the repository's .git, in the hash and in the copy.
    let root = item(&l, ".");
    let got = sy_source::fetch(&s, root, &cx, &dest).unwrap();
    assert_eq!(got.path, dest.join("up"));
    assert!(!got.path.join(".git").exists());
    assert!(got.path.join(".claude-plugin/plugin.json").is_file());
    assert_eq!(Some(got.hash.as_str()), root.hash.as_deref());
    assert_eq!(content_hash(&got.path).unwrap(), got.hash);
    // A second fetch of the same item never writes over the first.
    let err = sy_source::fetch(&s, skill, &cx, &dest).unwrap_err();
    assert!(err.message.contains("already exists"), "{err}");
}

#[test]
fn follows_the_sources_ref() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("up");
    let main = repo("plugin-repo", &up);
    git(&up, &["checkout", "--quiet", "-b", "next"]);
    std::fs::remove_dir_all(up.join("skills/brainstorming")).unwrap();
    let next = commit_all(&up, "drop a skill on next");
    git(&up, &["checkout", "--quiet", "main"]);
    let cx = context(t.path());
    let mut s = source("up", SourceKind::GitRepo, up.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.commit.as_deref(), Some(main.as_str()));
    assert!(paths(&l).contains(&"skills/brainstorming"));
    s.git_ref = Some("next".to_owned());
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.commit.as_deref(), Some(next.as_str()));
    assert!(!paths(&l).contains(&"skills/brainstorming"));
}

// Making a link needs admin rights on Windows, so this runs on macOS and Linux.
#[cfg(unix)]
#[test]
fn a_symlink_in_a_repository_arrives_as_a_plain_file() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("up");
    repo("plugin-repo", &up);
    std::fs::write(t.path().join("secret.txt"), "private").unwrap();
    std::os::unix::fs::symlink(
        t.path().join("secret.txt"),
        up.join("skills/brainstorming/notes.md"),
    )
    .unwrap();
    commit_all(&up, "a symlink");
    let cx = context(t.path());
    let s = source("up", SourceKind::GitRepo, up.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    let dest = scratch(t.path());
    let got = sy_source::fetch(&s, item(&l, "skills/brainstorming"), &cx, &dest).unwrap();
    let copied = got.path.join("notes.md");
    let meta = std::fs::symlink_metadata(&copied).unwrap();
    assert!(meta.is_file(), "written as a file, not a link");
    let text = std::fs::read_to_string(copied).unwrap();
    assert!(
        !text.contains("private"),
        "the link's target was never read"
    );
}

#[test]
fn refuses_a_location_that_could_pass_as_an_option() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let s = source("x", SourceKind::GitRepo, "--upload-pack=touch /tmp/pwned");
    let err = sy_source::list(&s, &cx).unwrap_err();
    assert!(err.message.contains("can't start with '-'"), "{err}");
    let s = source("x", SourceKind::GitRepo, "http://example.com/repo.git");
    assert!(sy_source::list(&s, &cx).is_err());
}

#[test]
fn reads_owner_repo_as_github() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    assert_eq!(
        sy_source::tree::Where::of("obra/superpowers", &cx).unwrap(),
        sy_source::tree::Where::Git("https://github.com/obra/superpowers.git".to_owned())
    );
    assert_eq!(
        sy_source::tree::Where::of("anthropics/skills", &cx).unwrap(),
        sy_source::tree::Where::Git("https://github.com/anthropics/skills.git".to_owned())
    );
}

#[test]
fn one_piece_of_work_reads_a_commit_once_and_a_branch_each_time() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("up");
    let head = repo("plugin-repo", &up);
    let cx = context(t.path());
    let work = cx.remembering();
    let mut s = source("up", SourceKind::GitRepo, up.to_str().unwrap());
    s.git_ref = Some(head.clone());
    let first = sy_source::list(&s, &work).unwrap();
    // With its cache gone, only what was kept can still answer.
    std::fs::remove_dir_all(cx.cache.join("git")).unwrap();
    std::fs::rename(&up, t.path().join("moved")).unwrap();
    assert_eq!(sy_source::list(&s, &work).unwrap(), first);
    assert!(sy_source::list(&s, &cx).is_err());
    assert!(sy_source::list(&s, &cx.remembering()).is_err());
    s.git_ref = None;
    assert!(sy_source::list(&s, &work).is_err());
}
