use std::path::Path;

use crate::chain::chain;
use crate::{Catalog, Env};

fn env(home: &Path) -> Env {
    Env {
        home: home.to_path_buf(),
        var: Box::new(|_| None),
        path: Vec::new(),
        endpoints: false,
    }
}

fn cat() -> Catalog {
    serde_json::from_str(
        r#"{"surfaces": [
        {"id": "claude-code", "label": "Claude Code", "reads": [
          {"level": "user", "path": "~/.claude/CLAUDE.md", "accepts": ["rules"], "format": "markdown"},
          {"level": "user", "path": "~/.claude/skills/", "accepts": ["skills"], "format": "markdown"},
          {"level": "project", "path": "CLAUDE.md", "accepts": ["rules"], "format": "markdown"},
          {"level": "project", "path": "AGENTS.md", "accepts": ["rules"], "format": "markdown"}]},
        {"id": "codex", "label": "Codex", "reads": [
          {"level": "user", "path": "~/.codex/AGENTS.override.md", "accepts": ["rules"], "format": "markdown"},
          {"level": "user", "path": "~/.codex/AGENTS.md", "accepts": ["rules"], "format": "markdown", "limit_bytes": 10},
          {"level": "project", "path": "AGENTS.md", "accepts": ["rules"], "format": "markdown", "limit_bytes": 32, "limit_shared": true},
          {"level": "project", "path": "AGENTS.override.md", "accepts": ["rules"], "format": "markdown", "limit_bytes": 32, "limit_shared": true}]}]}"#,
    )
    .unwrap()
}

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

#[test]
fn user_files_then_each_folder_down_to_the_one_asked() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    write(&home.path().join(".claude/CLAUDE.md"), "mine");
    write(&ws.path().join("AGENTS.md"), "root rules");
    write(&ws.path().join("apps/web/AGENTS.md"), "web rules");
    let c = chain(
        &cat(),
        &env(home.path()),
        "claude-code",
        ws.path(),
        "apps/web",
    )
    .unwrap();
    let paths: Vec<&str> = c.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        ["~/.claude/CLAUDE.md", "AGENTS.md", "apps/web/AGENTS.md"]
    );
    assert_eq!(c.files[2].folder, "apps/web");
    assert_eq!(c.loaded_bytes, 4 + 10 + 9);
    assert_eq!(c.folder, "apps/web");
}

#[test]
fn an_import_is_counted_once_and_listed_under_its_file() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    write(
        &ws.path().join("CLAUDE.md"),
        "@AGENTS.md\n```\n@not-an-import.md\n```\n@missing.md\n",
    );
    write(&ws.path().join("AGENTS.md"), "the contract");
    let c = chain(&cat(), &env(home.path()), "claude-code", ws.path(), ".").unwrap();
    assert_eq!(c.files.len(), 2);
    let imports: Vec<(&str, Option<u64>)> = c.files[0]
        .imports
        .iter()
        .map(|i| (i.path.as_str(), i.bytes))
        .collect();
    assert_eq!(imports, [("AGENTS.md", Some(12)), ("missing.md", None)]);
    assert!(
        c.files[1].counted,
        "AGENTS.md came in through the import already"
    );
    assert_eq!(c.files[1].loaded_bytes, 0);
    let claude = std::fs::metadata(ws.path().join("CLAUDE.md"))
        .unwrap()
        .len();
    assert_eq!(c.loaded_bytes, claude + 12);
}

#[test]
fn an_override_replaces_its_file_and_a_limit_cuts_the_rest() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    write(
        &home.path().join(".codex/AGENTS.md"),
        "x".repeat(25).as_str(),
    );
    write(&ws.path().join("AGENTS.md"), "y".repeat(20).as_str());
    write(&ws.path().join("sub/AGENTS.md"), "plain");
    write(&ws.path().join("sub/AGENTS.override.md"), "instead");
    let c = chain(&cat(), &env(home.path()), "codex", ws.path(), "sub").unwrap();
    let user = &c.files[0];
    assert!(user.cut);
    assert_eq!((user.loaded_bytes, user.bytes), (10, 25));
    assert!(!c.files[1].cut, "the root file fits the shared limit");
    let plain = c.files.iter().find(|f| f.path == "sub/AGENTS.md").unwrap();
    assert_eq!(plain.replaced_by.as_deref(), Some("sub/AGENTS.override.md"));
    assert_eq!(plain.loaded_bytes, 0);
    let over = c
        .files
        .iter()
        .find(|f| f.path == "sub/AGENTS.override.md")
        .unwrap();
    assert_eq!((over.loaded_bytes, over.cut), (7, false));
    assert_eq!(c.cut, 1);
    assert_eq!(c.loaded_bytes, 10 + 20 + 7);
}

#[test]
fn a_shared_limit_cuts_the_deepest_folder_first() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    write(&ws.path().join("AGENTS.md"), "y".repeat(20).as_str());
    write(&ws.path().join("a/AGENTS.md"), "z".repeat(20).as_str());
    write(&ws.path().join("a/b/AGENTS.md"), "w".repeat(5).as_str());
    let c = chain(&cat(), &env(home.path()), "codex", ws.path(), "a/b").unwrap();
    let got: Vec<(u64, bool)> = c.files.iter().map(|f| (f.loaded_bytes, f.cut)).collect();
    assert_eq!(got, [(20, false), (12, true), (0, true)]);
    assert_eq!(c.cut, 2);
}

#[test]
fn a_folder_outside_the_workspace_is_refused() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    assert!(
        chain(
            &cat(),
            &env(home.path()),
            "codex",
            ws.path(),
            "../elsewhere"
        )
        .is_err()
    );
    assert!(chain(&cat(), &env(home.path()), "codex", ws.path(), "/etc").is_err());
    assert!(chain(&cat(), &env(home.path()), "nobody", ws.path(), ".").is_err());
}
