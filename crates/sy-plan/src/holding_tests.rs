use super::*;

#[test]
fn a_link_resolves_from_its_own_folder_with_or_without_md() {
    let k = link_keys("08-knowledge/a/note.md", "../b/other.md#part");
    assert!(k.contains(&"08-knowledge/b/other.md".to_owned()), "{k:?}");
    let k = link_keys("x.md", "[[figma-use|the skill]]");
    assert!(k.contains(&"figma-use".to_owned()), "{k:?}");
    assert!(k.contains(&"figma-use.md".to_owned()), "{k:?}");
    assert!(link_keys("x.md", "https://example.com/a").is_empty());
}

#[test]
fn a_target_belongs_to_the_item_holding_it() {
    assert!(under("03-skills/a/SKILL.md", "03-skills/a"));
    assert!(under("03-skills/a", "03-skills/a"));
    assert!(!under("03-skills/ab/SKILL.md", "03-skills/a"));
}

#[test]
fn timestamps_read_in_every_shape_the_logs_use() {
    for s in [
        "2026-11-07T23:12:36Z",
        "2026-11-07T23:12:36+00:00",
        "2026-11-07",
    ] {
        assert_eq!(parse_ts(s).map(day).as_deref(), Some("2026-11-07"), "{s}");
    }
}

#[test]
fn a_kind_keeps_its_own_path_when_the_workspace_types_it_the_same() {
    let (layered, _) =
        Dialects::builtin().detect_files(&["03-skills/x/SKILL.md", "06-context/a.md"]);
    let item = |path: &str, kind| Sorted {
        path: path.to_owned(),
        kind,
        name: "x".to_owned(),
        hash: String::new(),
        verdict: Verdict::Live,
        headline: String::new(),
        evidence: Evidence::default(),
    };
    assert_eq!(
        place_for(&item("03-skills/x", ItemKind::Skill), layered.as_ref()),
        "03-skills/x"
    );
    // A PARA vault's skill, imported into a layered workspace, lands in its skills folder.
    assert_eq!(
        place_for(&item("Areas/skills/x", ItemKind::Skill), layered.as_ref()),
        "03-skills/x"
    );
}
