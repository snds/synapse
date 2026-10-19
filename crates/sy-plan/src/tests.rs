use super::*;

const LAYOUT: &str = r#"{"name": "t", "layout": [{"match": "skills/*/SKILL.md", "type": "skill"}, {"match": "**/*.md", "type": "note"}], "exclude": []}"#;

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn sample(root: &Path) {
    put(
        root,
        "skills/a/SKILL.md",
        "---\nname: a\nid: n-aaaaaaa1\nhub: b\n---\n# A\n\nSee [[b]].\n",
    );
    put(
        root,
        "skills/b/SKILL.md",
        "---\nname: b\nid: n-aaaaaaa2\n---\n# B\n",
    );
    put(root, "notes/empty.md", "");
    put(root, "notes/crlf.md", "one\r\ntwo\r\n");
    put(root, "data/table.json", "{\"x\": 1}\n");
}

fn layout() -> Layout {
    Layout::from_json(LAYOUT).unwrap()
}

fn text_plan(files: &[(&str, &str)]) -> Plan {
    Plan {
        plan: FORMAT,
        workspace: Workspace {
            name: "T".into(),
            dialect: "test".into(),
        },
        origin: Origin {
            kind: "create".into(),
            from: "a profile".into(),
            commit: None,
        },
        files: files
            .iter()
            .map(|(p, t)| PlanFile {
                path: (*p).into(),
                content: Content::Text { text: (*t).into() },
                source: Source {
                    kind: "answer".into(),
                    reference: "test".into(),
                },
                purpose: None,
            })
            .collect(),
        nodes: vec![],
        edges: vec![],
        adapters: vec![],
        links: vec![],
        excluded: vec![],
    }
}

#[test]
fn a_folder_round_trips_through_its_plan_byte_for_byte() {
    let src = tempfile::tempdir().unwrap();
    sample(src.path());
    let plan = from_folder(src.path(), layout(), "T", "test").unwrap();
    assert!(validate(&plan).is_empty(), "{:?}", validate(&plan));
    assert_eq!(plan.files.len(), 5);
    assert_eq!(
        plan.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
        ["n-aaaaaaa1", "n-aaaaaaa2"]
    );
    assert!(
        plan.edges
            .iter()
            .any(|e| e.from == "skills/a/SKILL.md" && e.kind == "hub" && e.to == "b"),
        "{:?}",
        plan.edges
    );

    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("new");
    let w = write(&plan, Some(src.path()), &dest).unwrap();
    assert_eq!(w.files, 5);
    for f in folder_files(src.path()) {
        assert_eq!(
            std::fs::read(src.path().join(&f)).unwrap(),
            std::fs::read(dest.join(&f)).unwrap(),
            "{f}"
        );
    }
    assert_eq!(folder_files(src.path()), folder_files(&dest));
    assert!(
        diff(&plan, Some(src.path()), &dest)
            .unwrap()
            .iter()
            .all(|d| d.state == State::Same)
    );

    // The plan of the written folder is the same plan: the round trip is a fixed point.
    let again = from_folder(&dest, layout(), "T", "test").unwrap();
    assert_eq!(again.files, plan.files);
    assert_eq!(again.nodes, plan.nodes);
    assert_eq!(again.edges, plan.edges);
}

#[test]
fn the_same_plan_writes_the_same_bytes() {
    let plan = text_plan(&[("a.md", "# A\n"), ("deep/b.md", "b\n"), ("empty.md", "")]);
    let out = tempfile::tempdir().unwrap();
    write(&plan, None, &out.path().join("one")).unwrap();
    write(&plan, None, &out.path().join("two")).unwrap();
    for f in ["a.md", "deep/b.md", "empty.md"] {
        assert_eq!(
            std::fs::read(out.path().join("one").join(f)).unwrap(),
            std::fs::read(out.path().join("two").join(f)).unwrap()
        );
    }
    assert_eq!(std::fs::read(out.path().join("one/empty.md")).unwrap(), b"");
    let json = serde_json::to_string(&normalize(plan.clone())).unwrap();
    assert_eq!(
        json,
        serde_json::to_string(&normalize(serde_json::from_str(&json).unwrap())).unwrap(),
        "JSON round trip"
    );
}

#[test]
fn a_plan_is_written_only_into_an_empty_folder() {
    let plan = text_plan(&[("a.md", "# A\n")]);
    let out = tempfile::tempdir().unwrap();
    put(out.path(), "mine.md", "my own file\n");
    let err = write(&plan, None, out.path()).unwrap_err();
    assert!(err.contains("isn't empty"), "{err}");
    assert_eq!(
        std::fs::read_to_string(out.path().join("mine.md")).unwrap(),
        "my own file\n"
    );
    assert!(!out.path().join("a.md").exists());
    // An empty folder that already exists is fine.
    let empty = out.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    write(&plan, None, &empty).unwrap();
}

#[test]
fn a_copy_that_changed_stops_the_write_before_it_starts() {
    let src = tempfile::tempdir().unwrap();
    sample(src.path());
    let plan = from_folder(src.path(), layout(), "T", "test").unwrap();
    put(src.path(), "notes/crlf.md", "changed since\n");
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("new");
    let err = write(&plan, Some(src.path()), &dest).unwrap_err();
    assert!(err.contains("changed since the plan was made"), "{err}");
    assert!(!dest.exists(), "nothing written");
    // A copy without its source folder is refused the same way.
    assert!(
        write(&plan, None, &dest)
            .unwrap_err()
            .contains("needs the source folder")
    );
}

#[test]
fn path_tricks_and_case_twins_are_refused() {
    for bad in [
        "../out.md",
        "/etc/x",
        "a/../b.md",
        "a\\b.md",
        "./a.md",
        "a//b.md",
        "a/",
        "",
    ] {
        let problems = validate(&text_plan(&[(bad, "x")]));
        assert!(
            problems.iter().any(|p| p.contains("plain relative path")),
            "{bad:?}: {problems:?}"
        );
    }
    let twins = validate(&text_plan(&[("Notes/A.md", "x"), ("notes/a.md", "y")]));
    assert!(
        twins.iter().any(|p| p.contains("listed twice")),
        "{twins:?}"
    );
    let mut plan = text_plan(&[("a.md", "x")]);
    plan.nodes.push(PlanNode {
        id: "n-x".into(),
        kind: "note".into(),
        path: "missing.md".into(),
    });
    plan.edges.push(PlanEdge {
        from: "gone.md".into(),
        kind: "link".into(),
        to: "a".into(),
    });
    plan.adapters.push(Adapter {
        app: "cursor".into(),
        files: vec![".cursor/rules/x.mdc".into()],
    });
    let p = validate(&plan);
    assert_eq!(p.len(), 3, "{p:?}");
    let out = tempfile::tempdir().unwrap();
    assert!(
        write(&plan, None, &out.path().join("x"))
            .unwrap_err()
            .contains("isn't valid")
    );
}

#[test]
fn the_diff_names_each_file_added_changed_same_or_extra() {
    let plan = text_plan(&[
        ("same.md", "s\n"),
        ("changed.md", "new\n"),
        ("added.md", "a\n"),
    ]);
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "same.md", "s\n");
    put(d.path(), "changed.md", "old\n");
    put(d.path(), "extra.md", "e\n");
    let out = diff(&plan, None, d.path()).unwrap();
    let state = |p: &str| out.iter().find(|f| f.path == p).map(|f| f.state.clone());
    assert_eq!(state("same.md"), Some(State::Same));
    assert_eq!(state("changed.md"), Some(State::Changed));
    assert_eq!(state("added.md"), Some(State::Added));
    assert_eq!(state("extra.md"), Some(State::Extra));
    let shown = out
        .iter()
        .find(|f| f.path == "changed.md")
        .and_then(|f| f.diff.clone())
        .unwrap();
    assert!(shown.contains("-old") && shown.contains("+new"), "{shown}");
}

#[cfg(unix)]
#[test]
fn links_inside_are_kept_and_links_out_are_excluded() {
    let src = tempfile::tempdir().unwrap();
    sample(src.path());
    std::os::unix::fs::symlink("../skills/a", src.path().join("notes/to-a")).unwrap();
    std::os::unix::fs::symlink("../../../etc", src.path().join("notes/out")).unwrap();
    let plan = from_folder(src.path(), layout(), "T", "test").unwrap();
    assert_eq!(
        plan.links,
        vec![PlanLink {
            path: "notes/to-a".into(),
            target: "../skills/a".into()
        }]
    );
    assert_eq!(plan.excluded.len(), 1);
    assert!(plan.excluded[0].reason.contains("outside the workspace"));
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("new");
    write(&plan, Some(src.path()), &dest).unwrap();
    assert_eq!(
        std::fs::read_link(dest.join("notes/to-a"))
            .unwrap()
            .to_string_lossy(),
        "../skills/a"
    );
    assert!(
        !dest.join("notes/out").exists()
            && std::fs::symlink_metadata(dest.join("notes/out")).is_err()
    );
    assert!(
        link_inside("a/b/l", "../c") && link_inside("a/l", "../x") && !link_inside("l", "../x")
    );
    assert!(!link_inside("a/l", "/etc") && !link_inside("a/l", "C:/x"));
}
