//! Targeted updates for the live parser (Stage L L3.1): folders as one update, moves seen as moves,
//! and the full walk's rules for ignores and nested repositories.

use std::fs;
use std::path::Path;

use sy_index::{Index, MovedBy};
use sy_model::layout::Layout;

const LAYOUT: &str =
    r#"{"name": "t", "layout": [{"match": "**/*.md", "type": "note"}], "exclude": []}"#;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A workspace that is a git repository (so `.gitignore` counts), with an ignored folder.
fn workspace() -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    fs::create_dir_all(ws.path().join(".git")).unwrap();
    write(ws.path(), ".gitignore", "build/\n*.tmp\n");
    write(ws.path(), "a/one.md", "# One\n");
    write(ws.path(), "a/two.md", "---\nid: two\n---\n# Two\n");
    write(ws.path(), "a/x/.gitkeep", "");
    write(ws.path(), "a/y/.gitkeep", "");
    write(ws.path(), "notes/n.md", "# N\n");
    ws
}

fn open(root: &Path) -> Index {
    let mut ix = Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    ix
}

#[test]
fn a_folder_move_is_one_update_of_moves() {
    let ws = workspace();
    let mut ix = open(ws.path());
    fs::rename(ws.path().join("a"), ws.path().join("b")).unwrap();
    // What the watcher reports for a folder rename: the two folder paths.
    let (report, delta) = ix.update_delta(&["a", "b"]).unwrap();
    assert!(!delta.full, "a folder move doesn't walk everything");
    assert!(
        delta.added.is_empty() && delta.removed.is_empty(),
        "{delta:?}"
    );
    let mut moved: Vec<(&str, &str)> = delta
        .moved
        .iter()
        .map(|m| (m.from.as_str(), m.to.as_str()))
        .collect();
    moved.sort();
    assert_eq!(
        moved,
        [
            ("a/one.md", "b/one.md"),
            ("a/two.md", "b/two.md"),
            ("a/x/.gitkeep", "b/x/.gitkeep"),
            ("a/y/.gitkeep", "b/y/.gitkeep"),
        ]
    );
    let by = |p: &str| delta.moved.iter().find(|m| m.from == p).unwrap().by;
    assert_eq!(by("a/two.md"), MovedBy::Id);
    assert_eq!(by("a/one.md"), MovedBy::Content);
    assert_eq!(by("a/x/.gitkeep"), MovedBy::Folder);
    assert_eq!(report.moved.len(), 4);
    assert_eq!(
        ix.paths().unwrap(),
        open(ws.path()).paths().unwrap(),
        "the same files as a full walk"
    );
}

#[test]
fn a_renamed_file_without_an_id_is_a_move_and_an_edit_is_a_change() {
    let ws = workspace();
    let mut ix = open(ws.path());
    fs::rename(ws.path().join("notes/n.md"), ws.path().join("notes/m.md")).unwrap();
    write(ws.path(), "a/one.md", "# One, edited\n");
    let (_, delta) = ix
        .update_delta(&["notes/n.md", "notes/m.md", "a/one.md"])
        .unwrap();
    assert_eq!(delta.moved.len(), 1);
    assert_eq!(
        (delta.moved[0].from.as_str(), delta.moved[0].to.as_str()),
        ("notes/n.md", "notes/m.md")
    );
    assert_eq!(delta.changed, ["a/one.md"]);
    assert!(delta.added.is_empty() && delta.removed.is_empty());
}

#[test]
fn ignored_and_temporary_paths_cost_nothing() {
    let ws = workspace();
    let mut ix = open(ws.path());
    let before = ix.content_hash().unwrap();
    write(ws.path(), "build/out.md", "# built\n");
    write(ws.path(), "notes/save.tmp", "x");
    // An editor's temporary file, already gone, that the index never held.
    let (report, delta) = ix
        .update_delta(&["build", "build/out.md", "notes/save.tmp", "notes/.n.md.swp"])
        .unwrap();
    assert!(delta.is_empty() && !delta.full, "{delta:?}");
    assert_eq!(report.parsed, 0);
    assert_eq!(ix.content_hash().unwrap(), before);
}

#[test]
fn a_new_folder_reads_like_the_full_walk() {
    let ws = workspace();
    let mut ix = open(ws.path());
    write(ws.path(), "new/deep/d.md", "# D\n");
    write(ws.path(), "new/skip.tmp", "x");
    write(ws.path(), "new/.gitignore", "private.md\n");
    write(ws.path(), "new/private.md", "# P\n");
    let (_, delta) = ix.update_delta(&["new"]).unwrap();
    let mut added: Vec<&str> = delta.added.iter().map(|f| f.path.as_str()).collect();
    added.sort();
    assert_eq!(added, ["new/.gitignore", "new/deep/d.md"]);
    assert_eq!(ix.paths().unwrap(), open(ws.path()).paths().unwrap());
}

#[test]
fn a_workspace_without_git_keeps_its_own_ignore_rules() {
    // Create's `--no-git`: the walled personal file stays out, on a full walk and on an update.
    let ws = workspace();
    fs::remove_dir(ws.path().join(".git")).unwrap();
    write(
        ws.path(),
        ".gitignore",
        "build/\n*.tmp\n/06-context/personal.md\n",
    );
    write(ws.path(), "06-context/personal.md", "# Personal\n");
    write(ws.path(), "06-context/profile.md", "# Profile\n");
    write(ws.path(), "a/.ignore", "!keep.tmp\n");
    let mut ix = open(ws.path());
    let held = ix.paths().unwrap();
    assert!(held.iter().any(|p| p == "06-context/profile.md"));
    assert!(!held.iter().any(|p| p == "06-context/personal.md"));
    assert!(!ix.walkable("06-context/personal.md"));

    // A changed file, and a folder read as one update, follow the rules from the folders above.
    write(ws.path(), "06-context/personal.md", "# Personal, again\n");
    write(ws.path(), "a/new/deep/d.md", "# D\n");
    write(ws.path(), "a/new/skip.tmp", "x");
    write(ws.path(), "a/new/keep.tmp", "x");
    write(ws.path(), "a/new/build/out.md", "# built\n");
    let (_, delta) = ix
        .update_delta(&["06-context/personal.md", "a/new"])
        .unwrap();
    let mut added: Vec<&str> = delta.added.iter().map(|f| f.path.as_str()).collect();
    added.sort();
    assert_eq!(added, ["a/new/deep/d.md", "a/new/keep.tmp"]);
    assert_eq!(ix.paths().unwrap(), open(ws.path()).paths().unwrap());
}

#[test]
fn a_deleted_folder_removes_what_it_held() {
    let ws = workspace();
    let mut ix = open(ws.path());
    fs::remove_dir_all(ws.path().join("a")).unwrap();
    let (report, delta) = ix.update_delta(&["a"]).unwrap();
    assert_eq!(report.removed, 4);
    assert_eq!(delta.removed.len(), 4);
    assert!(!delta.full);
    assert_eq!(ix.paths().unwrap(), open(ws.path()).paths().unwrap());
}

#[test]
fn a_nested_repository_appearing_or_going_walks_everything() {
    let ws = workspace();
    let mut ix = open(ws.path());
    fs::create_dir_all(ws.path().join("notes/.git")).unwrap();
    let (_, delta) = ix.update_delta(&["notes"]).unwrap();
    assert!(delta.full);
    assert_eq!(ix.nested_repos().unwrap(), ["notes"]);
    assert!(!ix.contains("notes/n.md").unwrap());

    // Changes inside it are someone else's.
    write(ws.path(), "notes/other.md", "# O\n");
    let (_, delta) = ix.update_delta(&["notes/other.md"]).unwrap();
    assert!(delta.is_empty() && !delta.full);

    fs::remove_dir_all(ws.path().join("notes/.git")).unwrap();
    let (_, delta) = ix.update_delta(&["notes"]).unwrap();
    assert!(delta.full);
    assert!(ix.nested_repos().unwrap().is_empty());
    assert!(ix.contains("notes/other.md").unwrap());
}
