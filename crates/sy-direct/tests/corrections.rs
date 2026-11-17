//! Directions after a course correction (Stage L item L3.7): a correction that moves a skill is
//! followed by one proposal for the route files it touched, and once that is applied no direction
//! is stale.

use std::fs;
use std::path::Path;
use std::time::Duration;

use sy_direct::corrections;
use sy_direct::directions::routes;
use sy_index::{Dialects, Index};

const NOW: &str = "2026-11-16T10:00:00Z";

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn paths(root: &Path) -> Vec<String> {
    let (dialect, _) = Dialects::builtin().detect(root);
    let mut ix = Index::open_in_memory(root, dialect).unwrap();
    ix.refresh().unwrap();
    ix.paths().unwrap()
}

#[test]
fn a_move_is_followed_by_its_directions_and_nothing_else() {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(
        r,
        "03-skills/skills.registry.json",
        r#"{"skills": {"base": {"tier": "foundation"}, "tidy": {"tier": "spoke"}}, "load_chains": {"tidy": ["base", "tidy"]}}"#,
    );
    write(
        r,
        "03-skills/base/SKILL.md",
        "---\nname: base\n---\n# Base\n",
    );
    write(
        r,
        "03-skills/tidy/SKILL.md",
        "---\nname: tidy\n---\n# Tidy\n",
    );
    write(
        r,
        "09-tools/sweep/SKILL.md",
        "---\nname: sweep\n---\n# Sweep\n",
    );
    // The directions as they are before the correction.
    let p = corrections::follow_up_at(r, &paths(r), "set up", NOW)
        .unwrap()
        .unwrap();
    sy_write::apply(r, &p, Duration::ZERO).unwrap();
    assert!(r.join("_directions/09-tools/sweep.json").exists());
    assert!(!routes::verify(r, &paths(r)).fails());

    // The correction changes base, which tidy's direction steps on.
    let moved = "---\nname: base\n---\n# Base\n\nRead this first.\n";
    write(r, "03-skills/base/SKILL.md", moved);
    let v = routes::verify(r, &paths(r));
    assert!(v.fails(), "the change makes tidy's direction stale (X8)");

    let touched = vec!["03-skills/base/SKILL.md".to_owned()];
    let follow = corrections::follow_up_at(r, &touched, "Add a first line to base", NOW)
        .unwrap()
        .expect("a follow-up");
    assert_eq!(
        follow.title,
        "Update the directions after: Add a first line to base"
    );
    let files: Vec<&str> = follow.changes.iter().map(|c| c.path.as_str()).collect();
    assert!(!files.is_empty());
    assert!(
        files
            .iter()
            .all(|f| f.starts_with("_directions/03-skills/")),
        "only the items in the folder it touched: {files:?}"
    );
    assert!(files.contains(&"_directions/03-skills/tidy.json"));
    sy_write::apply(r, &follow, Duration::ZERO).unwrap();
    assert!(!routes::verify(r, &paths(r)).fails());
    assert!(
        corrections::follow_up_at(r, &touched, "again", NOW)
            .unwrap()
            .is_none(),
        "a second run proposes nothing"
    );

    // A move: the tool's skill goes to 03-skills. Its old route file goes, the new folder's grows.
    let text = fs::read_to_string(r.join("09-tools/sweep/SKILL.md")).unwrap();
    fs::remove_dir_all(r.join("09-tools/sweep")).unwrap();
    write(r, "03-skills/sweep/SKILL.md", &text);
    assert!(
        routes::verify(r, &paths(r)).fails(),
        "the old direction is stale (X8)"
    );
    let touched = vec![
        "03-skills/sweep/SKILL.md".to_owned(),
        "09-tools/sweep/SKILL.md".to_owned(),
    ];
    let follow = corrections::follow_up_at(r, &touched, "Move sweep to 03-skills", NOW)
        .unwrap()
        .expect("a follow-up");
    let files: Vec<(&str, bool)> = follow
        .changes
        .iter()
        .map(|c| (c.path.as_str(), c.removes))
        .collect();
    assert!(files.contains(&("_directions/03-skills/sweep.json", false)));
    assert!(files.contains(&("_directions/09-tools/sweep.json", true)));
    assert!(
        files
            .iter()
            .all(|(f, _)| f.starts_with("_directions/03-skills/")
                || f.starts_with("_directions/09-tools/")),
        "only the folders the move touched: {files:?}"
    );
    sy_write::apply(r, &follow, Duration::ZERO).unwrap();
    assert!(!routes::verify(r, &paths(r)).fails());
}
