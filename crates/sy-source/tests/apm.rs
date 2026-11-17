//! The package-manifest adapter (plan 18 T8: its own fixture test).

mod common;

use common::*;
use sy_model::sources::{ItemKind, SourceKind, content_hash};

#[test]
fn lists_apm_dependencies_pinned_by_the_lock() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let dir = fixture("apm");
    let s = source("team", SourceKind::PackageManifest, dir.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.format, "apm");
    assert_eq!(l.version.as_deref(), Some("1.4.0"));
    assert_eq!(
        paths(&l),
        [
            "example/apm-sample-package",
            "example/awesome-prompts/prompts/code-review.prompt.md",
            "gitlab.com/example/rules/skills/security",
            "mcp/io.github.example/github-mcp-server",
            "mcp/io.github.example/search",
        ]
    );
    let pkg = item(&l, "example/apm-sample-package");
    assert_eq!(pkg.kind, ItemKind::Plugin);
    assert_eq!(pkg.version.as_deref(), Some("2.0.0"));
    assert_eq!(
        pkg.dir.as_deref(),
        Some("apm_modules/example/apm-sample-package")
    );
    assert_eq!(
        pkg.hash.as_deref().unwrap(),
        content_hash(&dir.join("apm_modules/example/apm-sample-package")).unwrap()
    );
    let r = pkg.remote.as_ref().unwrap();
    assert_eq!(r.url, "https://github.com/example/apm-sample-package.git");
    assert_eq!(
        r.commit.as_deref(),
        Some("1111111111111111111111111111111111111111")
    );
    let prompt = item(&l, "example/awesome-prompts/prompts/code-review.prompt.md");
    assert_eq!(prompt.kind, ItemKind::Command);
    assert_eq!(prompt.hash, None, "not installed here");
    let pr = prompt.remote.as_ref().unwrap();
    assert_eq!(pr.path.as_deref(), Some("prompts/code-review.prompt.md"));
    assert_eq!(
        pr.commit.as_deref(),
        Some("2222222222222222222222222222222222222222")
    );
    let sec = item(&l, "gitlab.com/example/rules/skills/security");
    assert_eq!(sec.kind, ItemKind::Skill);
    assert_eq!(
        sec.remote.as_ref().unwrap().url,
        "https://gitlab.com/example/rules.git"
    );
    assert_eq!(
        item(&l, "mcp/io.github.example/search").kind,
        ItemKind::McpServer
    );
    assert!(l.notes.iter().any(|n| n.contains("-bad")), "{:?}", l.notes);
    let dest = scratch(t.path());
    let got = sy_source::fetch(&s, pkg, &cx, &dest).unwrap();
    assert_eq!(got.path, dest.join("apm-sample-package"));
    let err =
        sy_source::fetch(&s, item(&l, "mcp/io.github.example/search"), &cx, &dest).unwrap_err();
    assert!(err.message.contains("MCP registry"), "{err}");
}

#[test]
fn an_unknown_lockfile_version_fails_this_adapter_only() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let dir = t.path().join("apm");
    copy_tree(&fixture("apm"), &dir);
    std::fs::write(
        dir.join("apm.lock.yaml"),
        "lockfile_version: \"2\"\ndependencies: []\n",
    )
    .unwrap();
    let s = source("team", SourceKind::PackageManifest, dir.to_str().unwrap());
    let err = sy_source::list(&s, &cx).unwrap_err();
    assert_eq!(err.format, "apm");
    assert!(err.message.contains("lockfile_version"), "{err}");
}

#[test]
fn reads_dependency_forms() {
    use serde_json::json;
    use sy_source::apm::dep;
    let d = dep(&json!("owner/repo#v1.2@nick")).unwrap();
    assert_eq!(
        (d.key.as_str(), d.git_ref.as_deref()),
        ("owner/repo", Some("v1.2"))
    );
    let d = dep(&json!("https://github.com/owner/repo.git")).unwrap();
    assert_eq!(d.key, "owner/repo");
    let d = dep(&json!({"git": "https://gitlab.com/g/r", "path": "a/b", "ref": "x"})).unwrap();
    assert_eq!(d.key, "gitlab.com/g/r/a/b");
    assert!(dep(&json!("owner/repo/../../etc")).is_err());
    assert!(dep(&json!("solo")).is_err());
}
