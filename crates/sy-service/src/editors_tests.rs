use super::*;

const RULES_TEXT: &str = r#"{
  "doc": "Who owns what.",
  "rules": [
    {"tool": "Copilot plugin", "globs": ["copilot/**", ".claude/skills/copilot-*"], "fix": "Ignore the folder."}
  ],
  "heuristics": {
    "frontmatter_only": {"tool": "an editor's properties panel", "fix": "Restore it."},
    "symlink_into": [{"tool": "Copilot plugin", "globs": ["copilot/**"]}]
  },
  "grace_hours": 24
}
"#;

fn run(root: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .status()
        .unwrap();
    assert!(ok.success(), "git {args:?}");
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn workspace() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    run(r, &["init", "-q", "-b", "main"]);
    for (k, v) in [
        ("user.email", "t@example.com"),
        ("user.name", "T"),
        ("commit.gpgsign", "false"),
    ] {
        run(r, &["config", k, v]);
    }
    write(r, RULES, RULES_TEXT);
    write(r, "copilot/skills/x/SKILL.md", "x\n");
    write(r, "copilot/skills/y/SKILL.md", "y\n");
    write(r, "notes/a.md", "---\ntitle: a\n---\nbody\n");
    write(r, "notes/b.md", "one\n");
    run(r, &["add", "-A"]);
    run(r, &["commit", "-qm", "first"]);
    d
}

fn at(s: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(s).unwrap()
}

fn noon() -> DateTime<FixedOffset> {
    at("2026-12-22T12:00:00-08:00")
}

fn broken(path: &str, summary: &str) -> Issue {
    Issue {
        check: "structure.schema".into(),
        severity: Severity::High,
        category: "frontmatter".into(),
        nodes: vec![path.into()],
        count: 1,
        line: None,
        summary: summary.into(),
        fix: "Fix it.".into(),
        fix_kind: "edit".into(),
    }
}

fn allow(root: &Path, a: EditorAllow, now: DateTime<FixedOffset>) {
    let p = allowing(root, "Allow", now, |l| l.push(a)).unwrap();
    sy_write::proposal::apply(root, &p, std::time::Duration::ZERO).unwrap();
}

#[test]
fn a_plugin_that_writes_tracked_files_is_named_and_a_hand_edit_is_not() {
    let d = workspace();
    let r = d.path();
    let mut g = Editors::default();
    assert!(g.look(r, &[], noon()).is_empty(), "a clean workspace");

    write(r, "copilot/skills/x/SKILL.md", "rewritten\n");
    std::fs::remove_file(r.join("copilot/skills/y/SKILL.md")).unwrap();
    write(r, "notes/b.md", "two\n");
    let found = g.look(r, &[], noon());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].summary,
        "Copilot plugin changed 1 file and deleted 1 file"
    );
    assert_eq!(found[0].severity, Severity::High);
    assert_eq!(found[0].fix, "Ignore the folder.");
    assert!(!found[0].nodes.contains(&"notes/b.md".to_owned()));
    assert!(diff(r, &g.changes[0]).contains("+rewritten"));

    // Another branch holds work in progress: nothing is flagged there.
    run(r, &["checkout", "-q", "-b", "work"]);
    assert!(g.look(r, &[], noon()).is_empty());
}

#[test]
fn a_front_matter_edit_counts_only_when_it_broke_something_new() {
    let d = workspace();
    let r = d.path();
    let mut g = Editors::default();
    let old = broken("notes/a.md", "an old problem");
    g.look(r, std::slice::from_ref(&old), noon());

    write(r, "notes/a.md", "---\ntitle: a: b\n---\nbody\n");
    assert!(
        g.look(r, std::slice::from_ref(&old), noon()).is_empty(),
        "the file had that problem before"
    );
    let found = g.look(
        r,
        &[old.clone(), broken("notes/a.md", "title doesn't read")],
        noon(),
    );
    assert_eq!(
        found[0].summary,
        "an editor's properties panel changed 1 file; 1 breaks a rule"
    );
    assert_eq!(g.changes[0].files[0].broke, ["title doesn't read"]);
    assert_eq!(g.changes[0].files[0].checks, ["structure.schema"]);

    // With the text changed too, it's someone's edit and not the panel's.
    write(r, "notes/a.md", "---\ntitle: a: b\n---\nnew body\n");
    assert!(
        g.look(
            r,
            &[old, broken("notes/a.md", "title doesn't read")],
            noon()
        )
        .is_empty()
    );
}

#[test]
fn a_revert_puts_the_files_back_and_can_be_undone() {
    let d = workspace();
    let r = d.path();
    let mut g = Editors::default();
    write(r, "copilot/skills/x/SKILL.md", "rewritten\n");
    std::fs::remove_file(r.join("copilot/skills/y/SKILL.md")).unwrap();
    g.look(r, &[], noon());
    let plan = revert(r, &g.changes[0]).unwrap();
    assert!(plan.by_git.is_empty());
    let done = sy_write::proposal::apply(r, &plan.proposal, std::time::Duration::ZERO).unwrap();
    assert_eq!(read(r, "copilot/skills/x/SKILL.md"), "x\n");
    assert_eq!(read(r, "copilot/skills/y/SKILL.md"), "y\n");
    assert!(g.look(r, &[], noon()).is_empty());
    sy_write::proposal::undo(r, &done).unwrap();
    assert_eq!(read(r, "copilot/skills/x/SKILL.md"), "rewritten\n");
    assert!(!r.join("copilot/skills/y/SKILL.md").exists());
}

#[cfg(unix)]
#[test]
fn a_deleted_link_into_the_plugins_folder_is_the_plugins_and_git_puts_it_back() {
    let d = workspace();
    let r = d.path();
    std::fs::create_dir_all(r.join(".claude/skills")).unwrap();
    std::os::unix::fs::symlink("../../copilot/skills/x", r.join(".claude/skills/x")).unwrap();
    run(r, &["add", "-A"]);
    run(r, &["commit", "-qm", "link"]);
    std::fs::remove_file(r.join(".claude/skills/x")).unwrap();
    let mut g = Editors::default();
    assert_eq!(g.look(r, &[], noon())[0].nodes, [".claude/skills/x"]);
    let plan = revert(r, &g.changes[0]).unwrap();
    assert!(plan.proposal.changes.is_empty());
    restore(r, &plan.by_git).unwrap();
    assert!(
        r.join(".claude/skills/x")
            .symlink_metadata()
            .unwrap()
            .is_symlink()
    );
}

#[test]
fn an_allow_is_kept_in_the_rules_file_and_the_rest_of_it_stays() {
    let d = workspace();
    let r = d.path();
    write(r, "copilot/skills/x/SKILL.md", "rewritten\n");
    let mut g = Editors::default();
    g.look(r, &[], noon());
    let c = g.changes[0].clone();
    assert_eq!(reach(&c, Scope::Folder), ["copilot/skills/x/**"]);
    assert_eq!(reach(&c, Scope::Workspace), ["**"]);
    allow(
        r,
        EditorAllow {
            editor: c.editor.clone(),
            paths: reach(&c, Scope::Folder),
            until: None,
            reason: "mine".into(),
        },
        noon(),
    );
    let text = read(r, RULES);
    assert!(
        text.starts_with(RULES_TEXT.trim_end().strip_suffix("\n}").unwrap()),
        "{text}"
    );
    assert!(g.look(r, &[], noon()).is_empty(), "allowed here");

    // Another folder of the same editor's still asks.
    write(r, "copilot/skills/y/SKILL.md", "rewritten\n");
    assert_eq!(
        g.look(r, &[], noon())[0].nodes,
        ["copilot/skills/y/SKILL.md"]
    );

    // Taking it back leaves an empty list and the file as valid as before.
    let p = allowing(r, "Stop", noon(), Vec::clear).unwrap();
    sy_write::proposal::apply(r, &p, std::time::Duration::ZERO).unwrap();
    assert!(Rules::load(r).unwrap().allow.is_empty());
    assert_eq!(g.look(r, &[], noon())[0].count, 2);
}

#[test]
fn when_the_time_is_up_changes_stay_and_what_they_broke_is_one_issue() {
    let d = workspace();
    let r = d.path();
    let file = d.path().join(".git/guard.json");
    let mut g = Editors::at(file.clone());
    g.look(r, &[], noon());
    let until = end_of_day(noon());
    assert_eq!(until, "2026-12-22T23:59:59-08:00");
    allow(
        r,
        EditorAllow {
            editor: "an editor's properties panel".into(),
            paths: vec!["**".into()],
            until: Some(until),
            reason: String::new(),
        },
        noon(),
    );
    write(r, "notes/a.md", "---\ntitle: a: b\n---\nbody\n");
    let bad = [broken("notes/a.md", "title doesn't read")];
    assert!(g.look(r, &bad, noon()).is_empty(), "allowed for now");
    assert!(!g.due(r, noon()));

    // It's committed meanwhile, and the service restarts: what it broke is still remembered.
    run(r, &["commit", "-qam", "notes"]);
    let mut g = Editors::at(file);
    assert!(g.look(r, &bad, noon()).is_empty());
    let next = at("2026-12-23T00:01:00-08:00");
    assert!(g.due(r, next));
    let found = g.look(r, &bad, next);
    assert_eq!(found.len(), 1);
    assert!(g.changes[0].handed_back);
    assert!(!g.changes[0].revertible, "it's committed");
    assert!(read(r, "notes/a.md").contains("a: b"), "the change stays");
    assert!(!g.due(r, next), "judged once");
    // Still open at the next look, and gone once the file reads again.
    assert_eq!(g.look(r, &bad, next).len(), 1);
    assert!(g.look(r, &[], next).is_empty());
    assert!(
        g.look(r, &bad, next).is_empty(),
        "a later problem isn't that window's"
    );
}

#[test]
fn a_file_committed_in_the_window_and_broken_before_it_isnt_blamed() {
    let d = workspace();
    let r = d.path();
    let mut g = Editors::default();
    let old = [broken("copilot/skills/x/SKILL.md", "an old problem")];
    g.look(r, &old, noon());
    allow(
        r,
        EditorAllow {
            editor: "Copilot plugin".into(),
            paths: vec!["**".into()],
            until: Some(end_of_day(noon())),
            reason: String::new(),
        },
        noon(),
    );
    write(r, "copilot/skills/x/SKILL.md", "new\n");
    g.look(r, &old, noon());
    run(r, &["commit", "-qam", "sync"]);
    assert!(g.look(r, &old, at("2026-12-23T08:00:00-08:00")).is_empty());
}

#[test]
fn an_end_time_that_doesnt_read_is_never_always() {
    let a = EditorAllow {
        editor: "e".into(),
        paths: vec!["**".into()],
        until: Some("soon".into()),
        reason: String::new(),
    };
    assert!(!a.holds(noon()));
}

#[test]
fn a_committed_change_asks_for_another_look() {
    let d = workspace();
    let r = d.path();
    write(r, "copilot/skills/x/SKILL.md", "rewritten\n");
    let mut g = Editors::default();
    g.look(r, &[], noon());
    assert!(!g.due(r, noon()));
    run(r, &["commit", "-qam", "meant"]);
    assert!(g.due(r, noon()));
    assert!(g.look(r, &[], noon()).is_empty());
}

#[test]
fn folders_name_the_outermost_only() {
    let f = |p: &str| EditorFile {
        path: p.into(),
        deleted: false,
        broke: vec![],
        checks: vec![],
    };
    assert_eq!(
        folders(&[f("a/x.md"), f("a/b/y.md"), f("ab/z.md"), f("top.md")]),
        ["a", "ab"]
    );
}

#[test]
fn a_workspace_without_the_rules_file_has_no_guard() {
    let d = workspace();
    let r = d.path();
    std::fs::remove_file(r.join(RULES)).unwrap();
    write(r, "copilot/skills/x/SKILL.md", "rewritten\n");
    assert!(Editors::default().look(r, &[], noon()).is_empty());
}
