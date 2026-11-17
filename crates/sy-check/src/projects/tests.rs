//! The organising checks against a fixture project set: one clean project, and one of each
//! defect. Also the corpus workspaces, where they must find nothing that isn't there.

use std::fs;
use std::path::Path;

use super::*;
use sy_index::Index;
use sy_model::layout::Layout;

/// Sean's shape, trimmed: numbered project folders, a baton per project, scoped batons deeper.
const LAYOUT: &str = r#"{
  "name": "test",
  "layout": [
    {"match": "AGENTS.md", "type": "workspace", "subtype": "contract"},
    {"match": "_archive/**", "type": "archive"},
    {"match": "03-skills/*/SKILL.md", "type": "skill"},
    {"match": "06-context/**/*.md", "type": "context"},
    {"match": "07-projects/**/*.pdf", "type": "asset"},
    {"match": "07-projects/*/SESSION-STATE.md", "type": "project", "subtype": "baton"},
    {"match": "07-projects/**/SESSION-STATE.md", "type": "project", "subtype": "baton"},
    {"match": "07-projects/[0-9][0-9]-*/README.md", "type": "project"},
    {"match": "07-projects/**/*.md", "type": "note"},
    {"match": "07-projects/**/*.py", "type": "code"}
  ],
  "exclude": [{"match": "**/.DS_Store", "reason": "macOS folder metadata"}]
}"#;

const README: &str =
    "---\nid: n-4444aaaa\ntype: project\ntitle: Good\nstatus: active\n---\n# Good\n";

fn baton(next: &str) -> String {
    format!(
        "# Baton\n\n## Live handoff\n\n- **TL;DR**: a project.\n- **Last action**: started.\n{next}- **Blocked on**: nothing.\n\n## History\n"
    )
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "AGENTS.md", "# Contract\n");
    // Clean: a README, a baton with a Next action, a note, code, and a clean scoped baton.
    write(r, "07-projects/01-good/README.md", README);
    write(
        r,
        "07-projects/01-good/SESSION-STATE.md",
        &baton("- **Next action**: ship it.\n"),
    );
    write(r, "07-projects/01-good/notes/plan.md", "# Plan\n");
    write(r, "07-projects/01-good/tool.py", "print(1)\n");
    write(
        r,
        "07-projects/01-good/docs/lab/SESSION-STATE.md",
        &baton("- **Next action (Sean)**: review.\n"),
    );
    // The label's other forms: a colon inside the bold, and a value on the lines below.
    write(
        r,
        "07-projects/02-colon/README.md",
        &README.replace("n-4444aaaa", "n-4444aaab"),
    );
    write(
        r,
        "07-projects/02-colon/SESSION-STATE.md",
        &baton("- **Next action:**\n  - first, this.\n"),
    );
    // projects.baton: a README, no baton.
    write(
        r,
        "07-projects/03-no-baton/README.md",
        &README.replace("n-4444aaaa", "n-4444aaac"),
    );
    // projects.readme: a baton, no README.
    write(
        r,
        "07-projects/04-no-readme/SESSION-STATE.md",
        &baton("- **Next action**: write the README.\n"),
    );
    // projects.next-action: missing, and a placeholder.
    write(
        r,
        "07-projects/05-no-next/README.md",
        &README.replace("n-4444aaaa", "n-4444aaad"),
    );
    write(r, "07-projects/05-no-next/SESSION-STATE.md", &baton(""));
    write(
        r,
        "07-projects/06-placeholder/README.md",
        &README.replace("n-4444aaaa", "n-4444aaae"),
    );
    write(
        r,
        "07-projects/06-placeholder/SESSION-STATE.md",
        &baton("- **Next action**: _(the very next action)_\n"),
    );
    // projects.name: a folder that doesn't fit `[0-9][0-9]-*`.
    write(
        r,
        "07-projects/misnamed/SESSION-STATE.md",
        &baton("- **Next action**: rename.\n"),
    );
    write(r, "07-projects/misnamed/README.md", "# Misnamed\n");
    // projects.stray: loose in the area. Its README and index notes may sit there.
    write(r, "07-projects/Legion.pdf", "%PDF");
    write(r, "07-projects/README.md", "# Projects\n");
    write(r, "07-projects/_INDEX.md", "# Index\n");
    // projects.wrong-layer: a skill inside a project, a baton and a project note outside.
    write(
        r,
        "07-projects/01-good/notes/skill-ish.md",
        "---\ntype: skill\n---\n# Skill\n",
    );
    write(
        r,
        "06-context/SESSION-STATE.md",
        &baton("- **Next action**: x.\n"),
    );
    write(
        r,
        "06-context/old-project.md",
        "---\ntype: project\n---\n# Old\n",
    );
    // Not findings: the archive and folders that aren't projects.
    write(r, "_archive/07-projects/99-old/README.md", "# Old\n");
    write(r, "07-projects/_templates/SESSION-STATE.md", "# Template\n");
    write(r, "07-projects/.cache/x.md", "x\n");
    dir
}

fn snapshot(root: &Path, layout: &str) -> (Snapshot, Layout) {
    let layout = Layout::from_json(layout).unwrap();
    let mut ix = Index::open_in_memory(root, layout.clone()).unwrap();
    ix.refresh().unwrap();
    (Snapshot::read(&ix).unwrap(), layout)
}

fn found(snap: &Snapshot, layout: &Layout) -> Vec<(String, String)> {
    let mut issues = Vec::new();
    check(snap, layout, &mut issues);
    let mut got: Vec<(String, String)> = issues
        .into_iter()
        .map(|i| (i.check, i.nodes[0].clone()))
        .collect();
    got.sort();
    got
}

#[test]
fn each_defect_is_found_once_and_the_clean_projects_pass() {
    let ws = fixture();
    let (snap, layout) = snapshot(ws.path(), LAYOUT);
    let want: Vec<(String, String)> = [
        ("projects.baton", "07-projects/03-no-baton"),
        ("projects.name", "07-projects/misnamed"),
        (
            "projects.next-action",
            "07-projects/05-no-next/SESSION-STATE.md",
        ),
        (
            "projects.next-action",
            "07-projects/06-placeholder/SESSION-STATE.md",
        ),
        ("projects.readme", "07-projects/04-no-readme"),
        ("projects.stray", "07-projects/Legion.pdf"),
        ("projects.wrong-layer", "06-context/SESSION-STATE.md"),
        ("projects.wrong-layer", "06-context/old-project.md"),
        (
            "projects.wrong-layer",
            "07-projects/01-good/notes/skill-ish.md",
        ),
    ]
    .iter()
    .map(|(c, p)| ((*c).to_owned(), (*p).to_owned()))
    .collect();
    assert_eq!(found(&snap, &layout), want);
}

#[test]
fn every_finding_names_a_real_layout_rule_and_who_fixes_it() {
    let ws = fixture();
    let (snap, layout) = snapshot(ws.path(), LAYOUT);
    let shape = Shape::read(&snap, &layout);
    for f in find(&snap, &shape) {
        let glob = f.rule.strip_prefix("layout:").expect("a layout rule");
        assert!(
            layout.rules.iter().any(|r| r.pattern == glob),
            "{} names {glob}, which the layout doesn't have",
            f.issue.check
        );
        assert_eq!(f.issue.severity, Severity::Low, "never blocks a run");
        assert_ne!(f.issue.fix_kind, "mechanical", "nothing here writes a file");
        let want = if f.issue.check == "projects.stray" {
            // A PDF isn't project work; moving it out of the area touches no project.
            FindingRoute::Correction
        } else {
            FindingRoute::Ask
        };
        assert_eq!(f.route, want, "{}", f.issue.check);
    }
}

#[test]
fn the_rules_named_are_the_ones_that_place_the_file() {
    let ws = fixture();
    let (snap, layout) = snapshot(ws.path(), LAYOUT);
    let shape = Shape::read(&snap, &layout);
    let rule = |check: &str, node: &str| -> String {
        find(&snap, &shape)
            .into_iter()
            .find(|f| f.issue.check == check && f.issue.nodes[0] == node)
            .unwrap()
            .rule
    };
    assert_eq!(
        rule("projects.baton", "07-projects/03-no-baton"),
        "layout:07-projects/*/SESSION-STATE.md"
    );
    assert_eq!(
        rule("projects.readme", "07-projects/04-no-readme"),
        "layout:07-projects/[0-9][0-9]-*/README.md"
    );
    assert_eq!(
        rule("projects.name", "07-projects/misnamed"),
        "layout:07-projects/[0-9][0-9]-*/README.md"
    );
    assert_eq!(
        rule(
            "projects.next-action",
            "07-projects/05-no-next/SESSION-STATE.md"
        ),
        "layout:07-projects/*/SESSION-STATE.md"
    );
}

#[test]
fn the_report_sorts_every_issue_by_project_with_its_rule_and_delivery() {
    let ws = fixture();
    let r = ws.path();
    // A dead link inside the clean project: another check's issue, filed under the project.
    write(
        r,
        "07-projects/01-good/notes/links.md",
        "See [[nowhere-at-all]].\n",
    );
    let (snap, layout) = snapshot(r, LAYOUT);
    let mut issues = crate::run_on(&snap, &sy_model::schema::Schemas::load().unwrap()).issues;
    check(&snap, &layout, &mut issues);
    let report = report(&snap, &layout, &issues);

    let good = report
        .iter()
        .find(|p| p.folder == "07-projects/01-good")
        .unwrap();
    assert!(good.project);
    assert_eq!(good.title, "Good");
    assert_eq!(
        good.baton.as_deref(),
        Some("07-projects/01-good/SESSION-STATE.md")
    );
    let checks: Vec<&str> = good
        .findings
        .iter()
        .map(|f| f.issue.check.as_str())
        .collect();
    assert!(checks.contains(&"projects.wrong-layer"), "{checks:?}");
    assert!(checks.contains(&"links.resolve"), "{checks:?}");
    for f in &good.findings {
        assert_eq!(
            f.route,
            FindingRoute::Ask,
            "inside a project: always an ask"
        );
        assert!(f.rule.starts_with("layout:"), "{}", f.rule);
    }
    let dead = good
        .findings
        .iter()
        .find(|f| f.issue.check == "links.resolve")
        .unwrap();
    assert_eq!(dead.delivery, FindingDelivery::Live, "a dead link misleads");
    assert_eq!(dead.rule, "layout:07-projects/**/*.md");

    // The scoped baton is part of its project, not a project of its own.
    assert!(!report.iter().any(|p| p.folder.ends_with("docs/lab")));
    // Each project folder is listed, with or without findings.
    for folder in [
        "07-projects/02-colon",
        "07-projects/03-no-baton",
        "07-projects/04-no-readme",
    ] {
        assert!(report.iter().any(|p| p.folder == folder), "{folder}");
    }
    let no_baton = report
        .iter()
        .find(|p| p.folder == "07-projects/03-no-baton")
        .unwrap();
    assert_eq!(no_baton.findings[0].delivery, FindingDelivery::Live);
    assert!(no_baton.baton.is_none());
    // The misnamed folder holds a typed baton, so it's a project folder, with its name to fix.
    let misnamed = report
        .iter()
        .find(|p| p.folder == "07-projects/misnamed")
        .unwrap();
    assert_eq!(misnamed.findings[0].issue.check, "projects.name");
    assert_eq!(misnamed.findings[0].delivery, FindingDelivery::Digest);
    // A stray in the area is filed under the area, which isn't a project.
    let area = report.iter().find(|p| p.folder == "07-projects").unwrap();
    assert!(!area.project);
    assert_eq!(area.findings[0].route, FindingRoute::Correction);
}

#[test]
fn the_checks_never_write() {
    let ws = fixture();
    let before = tree(ws.path());
    let (snap, layout) = snapshot(ws.path(), LAYOUT);
    let mut issues = Vec::new();
    check(&snap, &layout, &mut issues);
    let _ = report(&snap, &layout, &issues);
    assert_eq!(tree(ws.path()), before);
}

fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                out.push((rel, fs::read(&p).unwrap()));
            }
        }
    }
    walk(root, root, &mut out);
    out.sort();
    out
}

#[test]
fn para_projects_need_a_readme_and_no_baton() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "1 Projects/Garden/README.md", "# Garden\n");
    write(r, "1 Projects/Garden/plan.md", "# Plan\n");
    write(r, "1 Projects/Kitchen/notes.md", "# Notes\n");
    write(r, "1 Projects/Loose.md", "# Loose\n");
    write(r, "2 Areas/Health.md", "# Health\n");
    let para = r#"{"name": "para", "layout": [
      {"match": "*Projects/*/README.md", "type": "project"},
      {"match": "*Projects/**/*.md", "type": "note", "subtype": "project-note"},
      {"match": "*Areas/**/*.md", "type": "context"}
    ], "exclude": []}"#;
    let (snap, layout) = snapshot(r, para);
    assert_eq!(
        found(&snap, &layout),
        vec![
            (
                "projects.readme".to_owned(),
                "1 Projects/Kitchen".to_owned()
            ),
            // PARA lets a project be one note, but the layout types notes loose in the area as
            // project work, so it's an ask.
            (
                "projects.stray".to_owned(),
                "1 Projects/Loose.md".to_owned()
            ),
        ]
    );
    let shape = Shape::read(&snap, &layout);
    let stray = find(&snap, &shape)
        .into_iter()
        .find(|f| f.issue.check == "projects.stray")
        .unwrap();
    assert_eq!(stray.route, FindingRoute::Ask);
}

#[test]
fn a_layout_with_no_project_rules_finds_nothing() {
    let ws = fixture();
    let plain =
        r#"{"name": "plain", "layout": [{"match": "**/*", "type": "note"}], "exclude": []}"#;
    let (snap, layout) = snapshot(ws.path(), plain);
    assert!(found(&snap, &layout).is_empty());
}

/// A project's own file is any one the layout names for its folder: Sean's README or wsx's
/// PROJECT.md. One of them is enough, and a folder with neither gets one finding, naming the
/// layout's first.
#[test]
fn a_readme_or_a_project_md_is_the_projects_own_file() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "07-projects/01-readme/README.md", README);
    write(r, "07-projects/02-wsx/PROJECT.md", "# Wsx\n");
    write(r, "07-projects/03-neither/notes.md", "# Notes\n");
    let layout = LAYOUT.replace(
        r#"{"match": "07-projects/**/*.md", "type": "note"},"#,
        r#"{"match": "07-projects/*/PROJECT.md", "type": "project"},
    {"match": "07-projects/**/*.md", "type": "note"},"#,
    );
    let (snap, layout) = snapshot(r, &layout);
    let mut issues = Vec::new();
    check(&snap, &layout, &mut issues);
    let readme: Vec<(&str, &str)> = issues
        .iter()
        .map(|i| (i.check.as_str(), i.nodes[0].as_str()))
        .collect();
    assert_eq!(
        readme,
        [("projects.readme", "07-projects/03-neither")],
        "{issues:#?}"
    );
    assert!(
        issues[0].summary.contains("README.md"),
        "{}",
        issues[0].summary
    );
}

/// The corpus workspaces: the T3 seeded workspace's project is clean, and no T2 or T4 workspace
/// gets a project finding. T2's projects are wsx's (`07-projects/<slug>/PROJECT.md`), which the
/// layout types as projects, so the checks see them and find them clean.
#[test]
fn corpus_workspaces_raise_no_false_alarms() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sean =
        fs::read_to_string(repo.join("docs/model/dialects/snds-workspace.layout.json")).unwrap();
    let mut roots = vec![(repo.join("corpus/t3/seeded"), sean.clone())];
    for e in fs::read_dir(repo.join("corpus/t2")).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            roots.push((p, sean.clone()));
        }
    }
    let para =
        fs::read_to_string(repo.join("docs/model/dialects/obsidian-vault.layout.json")).unwrap();
    roots.push((repo.join("corpus/t4/obsidian-vault"), para));
    for (root, layout) in roots {
        let (snap, layout) = snapshot(&root, &layout);
        assert_eq!(found(&snap, &layout), vec![], "{}", root.display());
        // Every project a T2 profile asked for is a project to the engine.
        let name = root.file_name().unwrap().to_string_lossy().into_owned();
        let expected = repo.join(format!("corpus/t2/{name}.expected.json"));
        if let Ok(text) = fs::read_to_string(&expected) {
            let want: serde_json::Value = serde_json::from_str(&text).unwrap();
            let shape = Shape::read(&snap, &layout);
            for p in want["projects"].as_array().unwrap() {
                let folder = format!("07-projects/{}", p.as_str().unwrap());
                assert!(shape.folders.contains(&folder), "{name}: {folder}");
            }
        }
    }
}
