use super::*;
use sy_model::layout::Layout;

const LAYOUT: &str = r#"{"name": "t", "layout": [
  {"match": "07-projects/*/SESSION-STATE.md", "type": "project", "subtype": "baton"},
  {"match": "notes/**/*.md", "type": "note"},
  {"match": "*.md", "type": "note"}
]}"#;

fn world(files: &[(&str, &str)]) -> (tempfile::TempDir, Index) {
    let d = tempfile::tempdir().unwrap();
    for (p, t) in files {
        let at = d.path().join(p);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, t).unwrap();
    }
    let mut ix = Index::open_in_memory(d.path(), Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    (d, ix)
}

fn issue(ix: &Index, check: &str) -> Issue {
    let r = crate::run(ix).unwrap();
    r.issues
        .iter()
        .find(|i| i.check == check)
        .unwrap_or_else(|| panic!("no {check}: {:?}", r.issues))
        .clone()
}

fn after(ix: &Index, i: &Issue, pick: &str) -> String {
    let p = decide(ix, i, pick, "_archive", "2026-12-28").unwrap();
    String::from_utf8(p.changes[0].after.clone()).unwrap()
}

fn ids(q: &Question) -> Vec<&str> {
    q.choices.iter().map(|c| c.id.as_str()).collect()
}

#[test]
fn a_broken_link_offers_close_notes_any_note_and_no_link() {
    let (_d, ix) = world(&[
        (
            "notes/a.md",
            "See [[old plan#Why|the plan]] and [[b]], then [[old plan]].\r\n",
        ),
        ("notes/b.md", "# B\n"),
        ("notes/new-plan.md", "# New plan\n\n## Why\n"),
    ]);
    let i = issue(&ix, "links.resolve");
    let q = question(&ix, &i).unwrap().unwrap();
    assert_eq!(q.question, "Which note should [[old plan]] open?");
    assert_eq!(ids(&q), ["note:notes/new-plan.md", "remove"]);
    assert!(q.any_note);
    assert_eq!(
        after(&ix, &i, "note:notes/new-plan.md"),
        "See [[new-plan#Why|the plan]] and [[b]], then [[new-plan]].\r\n"
    );
    // A note nobody suggested; the heading it doesn't have goes.
    assert_eq!(
        after(&ix, &i, "note:notes/b.md"),
        "See [[b|the plan]] and [[b]], then [[b]].\r\n"
    );
    assert_eq!(
        after(&ix, &i, "remove"),
        "See the plan and [[b]], then old plan.\r\n"
    );
    for bad in ["note:notes/none.md", "archive", "heading:Why"] {
        assert!(
            decide(&ix, &i, bad, "_archive", "2026-12-28").is_err(),
            "{bad}"
        );
    }
}

#[test]
fn a_link_with_several_notes_is_written_as_a_path_even_in_a_table() {
    let (_d, ix) = world(&[
        ("a.md", "| [[plan\\|P]] |\n"),
        ("notes/x/plan.md", "# X\n"),
        ("notes/y/plan.md", "# Y\n"),
    ]);
    let i = issue(&ix, "links.ambiguous");
    let q = question(&ix, &i).unwrap().unwrap();
    assert_eq!(
        ids(&q),
        ["note:notes/x/plan.md", "note:notes/y/plan.md", "remove"]
    );
    assert_eq!(
        after(&ix, &i, "note:notes/y/plan.md"),
        "| [[notes/y/plan\\|P]] |\n"
    );
}

#[test]
fn a_missing_heading_offers_the_ones_there_and_the_whole_note() {
    let (_d, ix) = world(&[
        ("a.md", "[[b#Next steps|go]] [[b]]\n"),
        ("b.md", "# B\n\n## The next step\n\n## Other\n"),
    ]);
    let i = issue(&ix, "links.anchor");
    let q = question(&ix, &i).unwrap().unwrap();
    assert_eq!(ids(&q), ["heading:The next step", "whole", "remove"]);
    assert_eq!(
        after(&ix, &i, "heading:The next step"),
        "[[b#The next step|go]] [[b]]\n"
    );
    assert_eq!(after(&ix, &i, "whole"), "[[b|go]] [[b]]\n");
    assert_eq!(after(&ix, &i, "remove"), "go [[b]]\n");
}

#[test]
fn a_replaced_note_is_archived_or_kept() {
    let (_d, ix) = world(&[
        ("a.md", "---\ntitle: A\nsuperseded_by: b\n---\n# A\n"),
        ("b.md", "# B\n"),
    ]);
    let i = issue(&ix, "lifecycle.superseded");
    assert_eq!(
        ids(&question(&ix, &i).unwrap().unwrap()),
        ["archive", "keep"]
    );
    assert_eq!(after(&ix, &i, "keep"), "---\ntitle: A\n---\n# A\n");
    let p = decide(&ix, &i, "archive", "_archive", "2026-12-28").unwrap();
    let paths: Vec<_> = p.changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["_archive/a.md", "a.md", "_archive/ARCHIVE-LOG.md"]);
    assert!(p.changes[1].removes);
}

#[test]
fn a_loose_file_moves_to_the_project_picked_with_its_links() {
    let (_d, ix) = world(&[
        ("07-projects/01-one/SESSION-STATE.md", "# One\n"),
        ("07-projects/02-two/SESSION-STATE.md", "# Two\n"),
        ("07-projects/02-two/idea.md", "# Taken\n"),
        ("07-projects/idea.md", "# Idea\n"),
        ("a.md", "[[07-projects/idea]]\n"),
    ]);
    let i = Issue::one(
        "projects.stray",
        crate::Severity::Low,
        "should-move",
        "07-projects/idea.md",
        "Loose.".into(),
        "Move it.",
        "move",
    );
    // The project that has a file by that name isn't offered.
    let q = question(&ix, &i).unwrap().unwrap();
    assert_eq!(ids(&q), ["project:07-projects/01-one"]);
    let p = decide(
        &ix,
        &i,
        "project:07-projects/01-one",
        "_archive",
        "2026-12-28",
    )
    .unwrap();
    assert!(
        p.changes
            .iter()
            .any(|c| c.path == "07-projects/01-one/idea.md")
    );
    assert!(
        p.changes
            .iter()
            .any(|c| c.path == "a.md" && c.after == b"[[07-projects/01-one/idea]]\n")
    );
}

#[test]
fn an_issue_settled_elsewhere_asks_nothing() {
    let (_d, ix) = world(&[("a.md", "# A\n")]);
    for (check, count) in [("coverage.should-move", 1), ("links.resolve", 3)] {
        let i = Issue {
            count,
            ..Issue::one(
                check,
                crate::Severity::Low,
                "other",
                "a.md",
                "[[x]]".into(),
                "",
                "move",
            )
        };
        assert_eq!(question(&ix, &i).unwrap(), None);
    }
}
