//! Claims on context items (Stage L item L5.5): a claim's words find a workspace item by its key,
//! by a file inside it, or by its name, and never another source's item.

use std::fs;
use std::path::Path;

use sy_index::items::{ListedItem, SourceListing};
use sy_index::{Dialects, FoundBy, Index, ItemMatch};
use sy_model::sources::{ItemKind, Source, SourceKind, SourcesLock};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn source(id: &str, kind: SourceKind, rank: u32) -> Source {
    Source {
        id: id.to_owned(),
        kind,
        location: if kind == SourceKind::Workspace {
            ".".to_owned()
        } else {
            id.to_owned()
        },
        git_ref: None,
        enabled: true,
        muted: false,
        rank,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    }
}

/// Two skills share the name `qa`; `figma-use` is also the name of a skill in another source.
fn index() -> (tempfile::TempDir, Index) {
    let ws = tempfile::tempdir().unwrap();
    let root = ws.path();
    write(
        root,
        "03-skills/figma-use/SKILL.md",
        "---\nname: figma-use\ndescription: Use Figma.\n---\n# Figma\n",
    );
    write(root, "03-skills/figma-use/reference/api.md", "# API\n");
    write(
        root,
        "03-skills/qa/SKILL.md",
        "---\nname: qa\ndescription: Check work.\n---\n",
    );
    write(
        root,
        "03-skills/qa-old/SKILL.md",
        "---\nname: QA\ndescription: The old checks.\n---\n",
    );
    write(root, "08-knowledge/tokens.md", "# Tokens\n");
    write(root, "07-projects/app/SESSION-STATE.md", "# Baton\n");
    let lock = SourcesLock {
        sources: vec![
            source("vault", SourceKind::Workspace, 1),
            source("repo", SourceKind::GitRepo, 2),
        ],
        ..SourcesLock::default()
    };
    fs::write(root.join("sources.lock"), lock.to_text()).unwrap();
    let (dialect, _) = Dialects::builtin().detect(root);
    let mut ix = Index::open_in_memory(root, dialect).unwrap();
    let (_, delta) = ix.refresh_delta().unwrap();
    ix.sync_items(Some(&delta)).unwrap();
    ix.put_listing(&SourceListing {
        source: "repo".to_owned(),
        format: "git".to_owned(),
        items: vec![
            ListedItem::new("skills/figma-use", ItemKind::Skill, "figma-use"),
            ListedItem::new("skills/lint", ItemKind::Skill, "lint"),
        ],
        ..SourceListing::default()
    })
    .unwrap();
    (ws, ix)
}

fn found(m: ItemMatch) -> (String, FoundBy) {
    match m {
        ItemMatch::Found { item, by } => {
            assert_eq!(item.source, "vault", "only workspace items are claimed");
            (item.path, by)
        }
        other => panic!("expected one item, got {other:?}"),
    }
}

#[test]
fn a_claim_finds_its_item_by_key_file_or_name() {
    let (_ws, ix) = index();
    // By key: a skill is its folder.
    assert_eq!(
        found(ix.claim_item("03-skills/figma-use", None).unwrap()),
        ("03-skills/figma-use".to_owned(), FoundBy::Key)
    );
    assert_eq!(
        found(ix.claim_item("./03-skills/figma-use/", None).unwrap()),
        ("03-skills/figma-use".to_owned(), FoundBy::Key)
    );
    // By a file inside it: the claim goes on the whole skill.
    assert_eq!(
        found(
            ix.claim_item("03-skills/figma-use/reference/api.md", None)
                .unwrap()
        ),
        ("03-skills/figma-use".to_owned(), FoundBy::File)
    );
    // By name, which another source's skill shares: the workspace's is the one claimed.
    assert_eq!(
        found(ix.claim_item("figma-use", Some(ItemKind::Skill)).unwrap()),
        ("03-skills/figma-use".to_owned(), FoundBy::Name)
    );
    // A knowledge entry is an item of its own file.
    assert_eq!(
        found(ix.claim_item("08-knowledge/tokens.md", None).unwrap()),
        ("08-knowledge/tokens.md".to_owned(), FoundBy::Key)
    );
    assert_eq!(
        found(ix.claim_item("tokens", Some(ItemKind::Knowledge)).unwrap()),
        ("08-knowledge/tokens.md".to_owned(), FoundBy::Name)
    );
}

#[test]
fn a_shared_name_another_kind_or_no_item_is_said() {
    let (_ws, ix) = index();
    // Two skills answer to `qa`, ignoring case: the claim has to use a key.
    match ix.claim_item("qa", None).unwrap() {
        ItemMatch::Many(items) => {
            let mut p: Vec<_> = items.into_iter().map(|i| i.path).collect();
            p.sort();
            assert_eq!(p, ["03-skills/qa", "03-skills/qa-old"]);
        }
        other => panic!("expected two, got {other:?}"),
    }
    // A name narrowed to another kind finds nothing.
    assert_eq!(
        ix.claim_item("figma-use", Some(ItemKind::Rule)).unwrap(),
        ItemMatch::Missing
    );
    // Another source's item is never claimed by name.
    assert_eq!(ix.claim_item("lint", None).unwrap(), ItemMatch::Missing);
    // A baton isn't an item: it is claimed by its path, outside the index.
    assert_eq!(
        ix.claim_item("07-projects/app/SESSION-STATE.md", None)
            .unwrap(),
        ItemMatch::Missing
    );
    assert_eq!(ix.claim_item("  ", None).unwrap(), ItemMatch::Missing);
}
