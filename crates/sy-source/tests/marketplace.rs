//! The plugin-marketplace adapter (plan 18 T8: its own fixture test).

mod common;

use common::*;
use sy_model::sources::{ItemKind, SourceKind, content_hash};

#[test]
fn lists_plugins_by_name_with_their_parts() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let dir = fixture("marketplace");
    let s = source(
        "example",
        SourceKind::PluginMarketplace,
        dir.to_str().unwrap(),
    );
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.format, "marketplace");
    assert_eq!(
        paths(&l),
        [
            "elsewhere",
            "formatter",
            "linter",
            "plugins/formatter/.mcp.json",
            "plugins/formatter/commands/format.md",
            "plugins/formatter/skills/style",
            "plugins/linter/agents/lint-reviewer.md",
        ]
    );
    let f = item(&l, "formatter");
    assert_eq!(f.kind, ItemKind::Plugin);
    assert_eq!(f.dir.as_deref(), Some("plugins/formatter"));
    assert_eq!(f.bytes_at(), "plugins/formatter");
    assert_eq!(f.category.as_deref(), Some("development"));
    assert_eq!(f.version.as_deref(), Some("1.2.0"));
    assert_eq!(
        f.hash.as_deref().unwrap(),
        content_hash(&dir.join("plugins/formatter")).unwrap()
    );
    // pluginRoot places a bare name.
    assert_eq!(item(&l, "linter").dir.as_deref(), Some("plugins/linter"));
    let style = item(&l, "plugins/formatter/skills/style");
    assert_eq!(style.kind, ItemKind::Skill);
    assert_eq!(style.plugin.as_deref(), Some("formatter"));
    assert_eq!(style.category.as_deref(), Some("development"));
    assert_eq!(
        item(&l, "plugins/formatter/.mcp.json").kind,
        ItemKind::McpServer
    );
    // A plugin kept elsewhere has no hash yet, and says where it is.
    let e = item(&l, "elsewhere");
    assert_eq!(e.hash, None);
    let r = e.remote.as_ref().unwrap();
    assert_eq!(r.url, "https://github.com/example/elsewhere.git");
    assert_eq!(
        r.commit.as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
    // Nothing is dropped silently.
    for gone in [
        "plugin from-npm: its source is npm",
        "plugin climber: its source ../outside leaves the marketplace",
        "plugin gone: no folder at plugins/gone",
        "plugin 7 has no name",
    ] {
        assert!(
            l.notes.iter().any(|n| n.contains(gone)),
            "{gone}: {:?}",
            l.notes
        );
    }
}

#[test]
fn reads_a_marketplace_in_git_with_named_skills() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("skills");
    let head = repo("skills-repo", &up);
    let cx = context(t.path());
    let s = source(
        "anthropic-skills",
        SourceKind::PluginMarketplace,
        up.to_str().unwrap(),
    );
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.commit.as_deref(), Some(head.as_str()));
    assert_eq!(l.version.as_deref(), Some("1.0.0"));
    assert_eq!(
        paths(&l),
        [
            "document-skills",
            "example-skills",
            "skills/brand",
            "skills/pdf",
            "skills/xlsx",
        ]
    );
    // Two plugins share the repository root; each is keyed by its own name.
    assert_eq!(item(&l, "document-skills").dir.as_deref(), Some("."));
    assert_eq!(
        item(&l, "skills/pdf").plugin.as_deref(),
        Some("document-skills")
    );
    assert_eq!(
        item(&l, "skills/brand").plugin.as_deref(),
        Some("example-skills")
    );
    let dest = scratch(t.path());
    let pdf = item(&l, "skills/pdf");
    let got = sy_source::fetch(&s, pdf, &cx, &dest).unwrap();
    assert_eq!(got.path, dest.join("pdf"));
    assert_eq!(got.commit.as_deref(), Some(head.as_str()));
}

#[test]
fn fetches_a_plugin_from_its_own_repository_at_its_pinned_commit() {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("superpowers");
    let pinned = repo("plugin-repo", &up);
    // A later commit upstream; the marketplace pins the earlier one.
    std::fs::write(up.join("skills/brainstorming/extra.md"), "later\n").unwrap();
    commit_all(&up, "later");
    let market = t.path().join("market");
    std::fs::create_dir_all(market.join(".claude-plugin")).unwrap();
    let json = serde_json::json!({
        "name": "m",
        "plugins": [{
            "name": "sp-skills",
            "source": {"source": "git-subdir", "url": up.to_str().unwrap(), "path": "skills", "sha": pinned},
        }]
    });
    std::fs::write(
        market.join(".claude-plugin/marketplace.json"),
        json.to_string(),
    )
    .unwrap();
    let cx = context(t.path());
    let s = source("m", SourceKind::PluginMarketplace, market.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    let p = item(&l, "sp-skills");
    assert_eq!(p.hash, None);
    let dest = scratch(t.path());
    let got = sy_source::fetch(&s, p, &cx, &dest).unwrap();
    assert_eq!(got.commit.as_deref(), Some(pinned.as_str()));
    assert_eq!(got.path, dest.join("skills"));
    assert!(got.path.join("brainstorming/SKILL.md").is_file());
    assert!(!got.path.join("brainstorming/extra.md").exists());
}

#[test]
fn a_changed_format_fails_this_adapter_only() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let market = t.path().join("market");
    std::fs::create_dir_all(market.join(".claude-plugin")).unwrap();
    std::fs::write(
        market.join(".claude-plugin/marketplace.json"),
        r#"{"name": "m", "entries": []}"#,
    )
    .unwrap();
    let s = source("m", SourceKind::PluginMarketplace, market.to_str().unwrap());
    let err = sy_source::list(&s, &cx).unwrap_err();
    assert_eq!(err.format, "marketplace");
    assert!(err.message.contains("no plugins list"), "{err}");
}
