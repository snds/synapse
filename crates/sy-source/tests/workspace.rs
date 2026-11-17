//! The workspace adapter: the person's own workspace, classified by its dialect.

mod common;

use common::*;
use sy_model::sources::{ItemKind, SourceKind, content_hash};

fn write(root: &std::path::Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A small layered workspace (plan 18's own shape).
fn layered(root: &std::path::Path) {
    write(
        root,
        "03-skills/figma-use/SKILL.md",
        "---\nname: figma-use\ndescription: Use Figma through its plugin API.\n---\n\n# Figma\n",
    );
    write(root, "03-skills/figma-use/reference/api.md", "# API\n");
    write(
        root,
        "01-frameworks/06-qa.md",
        "---\ntitle: QA\n---\n\n# QA\n",
    );
    write(root, "08-knowledge/tokens.md", "# Tokens\n");
    write(root, "06-context/CRITICAL_FACTS.md", "# Facts\n");
    write(root, "07-projects/app/SESSION-STATE.md", "# Baton\n");
    write(root, "AGENTS.md", "# Contract\n");
}

#[test]
fn lists_the_workspaces_own_items_by_its_dialect() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    layered(&cx.workspace);
    git(&cx.workspace, &["init", "--quiet"]);
    let head = commit_all(&cx.workspace, "start");
    let s = source("workspace", SourceKind::Workspace, ".");
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.format, "workspace");
    assert_eq!(l.commit.as_deref(), Some(head.as_str()));
    assert_eq!(l.notes[0], "read as the layered dialect");
    let skill = item(&l, "03-skills/figma-use");
    assert_eq!(skill.kind, ItemKind::Skill);
    assert_eq!(skill.name, "figma-use");
    assert_eq!(
        skill.hash.as_deref().unwrap(),
        content_hash(&cx.workspace.join("03-skills/figma-use")).unwrap()
    );
    // A skill's own files belong to it; batons, context and the contract aren't source items.
    assert!(
        !paths(&l)
            .iter()
            .any(|p| p.starts_with("03-skills/figma-use/"))
    );
    assert!(!paths(&l).contains(&"07-projects/app/SESSION-STATE.md"));
    assert!(!paths(&l).contains(&"AGENTS.md"));
    assert_eq!(item(&l, "01-frameworks/06-qa.md").kind, ItemKind::Framework);
    assert_eq!(item(&l, "08-knowledge/tokens.md").kind, ItemKind::Knowledge);
}

#[test]
fn fetching_from_the_workspace_copies_out_and_never_in() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    layered(&cx.workspace);
    let s = source("workspace", SourceKind::Workspace, ".");
    let l = sy_source::list(&s, &cx).unwrap();
    let skill = item(&l, "03-skills/figma-use");
    let got = sy_source::fetch(&s, skill, &cx, &scratch(t.path())).unwrap();
    assert!(got.path.join("reference/api.md").is_file());
    let inside = cx.workspace.join("tmp");
    std::fs::create_dir_all(&inside).unwrap();
    let err = sy_source::fetch(&s, skill, &cx, &inside).unwrap_err();
    assert!(err.message.contains("inside the workspace"), "{err}");
}
