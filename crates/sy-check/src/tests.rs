use std::fs;
use std::path::Path;

use super::*;
use sy_model::layout::Layout;

const LAYOUT: &str = r#"{
  "name": "test",
  "layout": [
    {"match": "AGENTS.md", "type": "workspace"},
    {"match": "workspace.json", "type": "workspace"},
    {"match": "03-skills/*/SKILL.md", "type": "skill"},
    {"match": "06-context/memory/*.md", "type": "memory"},
    {"match": "00-bootstrap/templates/*.md", "type": "template"}
  ],
  "exclude": [{"match": "**/.DS_Store", "reason": "macOS folder metadata"}]
}"#;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// One example of every defect the checks look for, in today's (v2) forms.
fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "AGENTS.md", "# Contract\n");
    write(
        r,
        "03-skills/good/SKILL.md",
        "---\nname: good\ndescription: Does one thing well.\nmetadata:\n  id: n-0000aaaa\n  tier: foundation\n---\n# Good\n",
    );
    write(
        r,
        "03-skills/old-style/SKILL.md",
        "---\nname: old-style\ndescription: Today's form.\ntier: hub\nprerequisites: [good]\naliases:\n  - old\n---\n",
    );
    write(
        r,
        "03-skills/BadName/SKILL.md",
        "---\nname: BadName\ndescription: Shouty.\n---\n",
    );
    write(
        r,
        "03-skills/long/SKILL.md",
        &format!("---\nname: long\ndescription: {}\n---\n", "x".repeat(1100)),
    );
    write(
        r,
        "03-skills/a/SKILL.md",
        "---\nname: a\ndescription: A.\nmetadata:\n  prerequisites: b\n---\n",
    );
    write(
        r,
        "03-skills/b/SKILL.md",
        "---\nname: b\ndescription: B.\nmetadata:\n  hub: a\n---\n",
    );
    write(r, "03-skills/bare/SKILL.md", "# No frontmatter\n");
    write(
        r,
        "06-context/memory/m1.md",
        "---\nid: n-11111111\ntype: decision\n---\nOne.\n",
    );
    write(
        r,
        "06-context/memory/m2.md",
        "---\nid: n-11111111\ntype: decision\n---\nTwo.\n",
    );
    write(
        r,
        "06-context/memory/no-id.md",
        "---\ntype: decision\n---\nThree.\n",
    );
    write(
        r,
        "06-context/memory/bad.md",
        "---\ndescription: @starts with an at sign\n---\n",
    );
    write(
        r,
        "00-bootstrap/templates/skill.md",
        "---\nname: {{name}}\ndescription: \"{{x}}\" extra\n---\n",
    );
    write(r, "notes/loose.txt", "loose");
    dir
}

fn report(root: &Path) -> CheckReport {
    let mut ix = Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    run(&ix).unwrap()
}

fn find<'a>(r: &'a CheckReport, check: &str, path: &str) -> Vec<&'a Issue> {
    r.issues
        .iter()
        .filter(|i| i.check == check && i.nodes.iter().any(|n| n == path))
        .collect()
}

#[test]
fn real_defects_have_full_severity_before_migration() {
    let ws = workspace();
    let r = report(ws.path());
    assert!(!r.migrated);

    let loose = find(&r, "coverage.accounted", "notes/loose.txt");
    assert_eq!(loose.len(), 1);
    assert_eq!(loose[0].severity, Severity::High);

    let bad = find(&r, "structure.schema", "06-context/memory/bad.md");
    assert_eq!(bad[0].severity, Severity::High);
    let template = find(&r, "structure.schema", "00-bootstrap/templates/skill.md");
    assert_eq!(
        template[0].severity,
        Severity::Info,
        "a template's placeholders are expected"
    );

    let dup: Vec<&Issue> = r
        .issues
        .iter()
        .filter(|i| i.check == "identity.unique")
        .collect();
    assert_eq!(dup.len(), 1);
    assert_eq!(
        dup[0].nodes,
        ["06-context/memory/m1.md", "06-context/memory/m2.md"]
    );

    let shouty = find(&r, "skills.spec", "03-skills/BadName/SKILL.md");
    assert_eq!(shouty.len(), 1);
    assert!(
        shouty[0].summary.contains("must be lowercase"),
        "{}",
        shouty[0].summary
    );
    assert!(
        !shouty[0].summary.contains("Directory name"),
        "BadName matches its folder"
    );

    let bare = find(&r, "skills.spec", "03-skills/bare/SKILL.md");
    assert!(bare[0].summary.contains("must start with YAML frontmatter"));

    let long = find(&r, "skills.description-length", "03-skills/long/SKILL.md");
    assert!(
        long[0].summary.contains("1100 characters"),
        "{}",
        long[0].summary
    );

    let cycles: Vec<&Issue> = r
        .issues
        .iter()
        .filter(|i| i.check == "chain.acyclic")
        .collect();
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].summary, "Dependency cycle: a → b → a.");
    assert_eq!(
        cycles[0].nodes,
        ["03-skills/a/SKILL.md", "03-skills/b/SKILL.md"]
    );

    assert!(
        find(&r, "skills.spec", "03-skills/good/SKILL.md").is_empty(),
        "a v3 skill passes"
    );
}

#[test]
fn migration_rules_are_grouped_before_migration() {
    let ws = workspace();
    let r = report(ws.path());
    let pending: Vec<&Issue> = r
        .issues
        .iter()
        .filter(|i| {
            i.severity == Severity::Info
                && i.category == "frontmatter"
                && i.fix_kind == "mechanical"
        })
        .collect();
    let summaries: Vec<&str> = pending.iter().map(|i| i.summary.as_str()).collect();

    let ids = pending
        .iter()
        .find(|i| i.check == "identity.present")
        .expect("missing IDs grouped");
    // AGENTS.md, the six skills without `metadata.id`, and no-id.md. Not bad.md: its frontmatter
    // is unreadable, which structure.schema already reports.
    assert_eq!(ids.count, 8, "{:?}", ids.nodes);
    assert_eq!(ids.nodes.len(), 5, "a grouped issue lists five examples");
    assert!(
        !ids.nodes.iter().any(|n| n.contains("templates")),
        "templates carry no ID"
    );

    let fields = pending
        .iter()
        .find(|i| i.summary.contains("custom fields at the top level"))
        .expect("{summaries:?}");
    assert_eq!(
        fields.nodes,
        ["03-skills/old-style/SKILL.md"],
        "aliases alone is allowed (D52)"
    );
    let inline = pending
        .iter()
        .find(|i| i.summary.contains("inline lists"))
        .expect("{summaries:?}");
    assert_eq!(inline.nodes, ["03-skills/old-style/SKILL.md"]);

    assert!(
        pending.iter().any(|i| i.check == "structure.schema"),
        "{summaries:?}"
    );
    assert!(
        r.issues
            .iter()
            .all(|i| i.check != "identity.present" || i.severity == Severity::Info)
    );
}

#[test]
fn after_migration_each_file_is_an_error() {
    let ws = workspace();
    write(ws.path(), "workspace.json", r#"{"model_version": "1.0"}"#);
    let r = report(ws.path());
    assert!(r.migrated);
    let no_id = find(&r, "identity.present", "06-context/memory/no-id.md");
    assert_eq!(no_id[0].severity, Severity::High);
    let old = find(&r, "skills.spec", "03-skills/old-style/SKILL.md");
    assert_eq!(old.len(), 2, "custom fields and inline lists: {old:?}");
    assert!(
        r.issues
            .iter()
            .all(|i| i.severity != Severity::Info || i.check == "structure.schema")
    );
}

#[test]
fn issues_sort_most_severe_first() {
    let ws = workspace();
    let r = report(ws.path());
    assert!(r.issues.windows(2).all(|w| w[0].severity <= w[1].severity));
}

#[test]
fn flow_style_is_found_outside_block_scalars() {
    use crate::skills::uses_flow_style;
    assert!(uses_flow_style("name: x\naliases: [a, b]\n"));
    assert!(uses_flow_style("related:\n  - [[note]]\n"));
    assert!(uses_flow_style("map: {a: 1}\n"));
    assert!(uses_flow_style("list:\n  - key: [a]\n"));
    assert!(!uses_flow_style("name: x\naliases:\n  - a\n"));
    assert!(!uses_flow_style("related:\n  - \"[[note]]\"\n"));
    assert!(!uses_flow_style(
        "description: >\n  [not a list] inside folded text\nname: x\n"
    ));
    assert!(!uses_flow_style("description: |-\n  {not a map}\n"));
    assert!(!uses_flow_style("title: a [bracket] later\n"));
}

#[test]
fn links_and_integrity_without_git() {
    let ws = workspace();
    let r = ws.path();
    write(
        r,
        "08-knowledge/topic/note.md",
        "---\ntitle: Note\n---\nSee [[other]] and [[gone]].\n```\n[[fenced]]\n```\n",
    );
    write(
        r,
        "08-knowledge/topic/other.md",
        "---\nsuperseded_by: \"[[nowhere]]\"\n---\nOld.\n",
    );
    write(r, "02-shared-references/ref.md", "# Ref\n\nTODO\n");
    let report = report(r);
    assert!(snapshot_has_no_git(r));
    let dangling = find(&report, "links.resolve", "08-knowledge/topic/note.md");
    assert_eq!(dangling.len(), 1, "{dangling:?}");
    assert!(dangling[0].summary.contains("[[gone]]"));
    let superseded = find(
        &report,
        "lifecycle.superseded",
        "08-knowledge/topic/other.md",
    );
    assert_eq!(
        superseded.len(),
        2,
        "live, and the target is missing: {superseded:?}"
    );
    assert_eq!(
        find(
            &report,
            "quality.stub-marker",
            "02-shared-references/ref.md"
        )
        .len(),
        1
    );
}

fn snapshot_has_no_git(root: &Path) -> bool {
    !root.join(".git").exists()
}

/// A real run: a Python script beside its manifest, a timeout, JSON output, and the checks.
#[test]
fn tools_run_with_their_manifests() {
    use crate::tools::{Policy, check_run, discover, execute};
    let ws = workspace();
    let r = ws.path();
    write(
        r,
        "09-tools/echo.py",
        "import json, sys\nprint(json.dumps({'args': sys.argv[1:]}))\nsys.exit(1 if '--fail' in sys.argv else 0)\n",
    );
    write(
        r,
        "09-tools/echo.tool.json",
        r#"{
      "id": "n-0000bbbb", "name": "echo", "language": "python", "entry": "echo.py",
      "safety": "read-only", "network": false, "output": "json", "timeout_s": 20,
      "implements": ["links.resolve"],
      "run": {"default": ["{word}"], "check": ["--fail"], "slow": {"args": ["-c"], "timeout_s": 1}},
      "params": {"word": {"description": "A word", "default": "hi"}}
    }"#,
    );
    write(r, "09-tools/sleep.py", "import time\ntime.sleep(30)\n");
    write(
        r,
        "09-tools/sleep.tool.json",
        r#"{"id": "n-0000cccc", "name": "sleep", "language": "python", "entry": "sleep.py",
      "safety": "read-only", "network": false, "output": "exit-code", "timeout_s": 1}"#,
    );
    write(r, "09-tools/orphan.py", "print('no manifest')\n");
    write(r, "09-tools/net.py", "import urllib.request\n");
    write(
        r,
        "09-tools/net.tool.json",
        r#"{"id": "n-0000dddd", "name": "net", "language": "python", "entry": "net.py",
      "safety": "read-only", "network": false, "output": "exit-code"}"#,
    );
    let layout = LAYOUT.replace(
        r#"{"match": "AGENTS.md", "type": "workspace"},"#,
        r#"{"match": "AGENTS.md", "type": "workspace"}, {"match": "09-tools/*.py", "type": "tool"}, {"match": "09-tools/*.tool.json", "type": "tool", "subtype": "manifest"},"#,
    );
    let mut ix = Index::open_in_memory(r, Layout::from_json(&layout).unwrap()).unwrap();
    ix.refresh().unwrap();
    let snap = Snapshot::read(&ix).unwrap();
    let schemas = Schemas::load().unwrap();
    let (tools, broken) = discover(&snap, &schemas);
    assert!(broken.is_empty(), "{broken:?}");
    let echo = tools.iter().find(|t| t.manifest.name == "echo").unwrap();
    let trusted = Policy {
        allow_write: false,
        trusted: true,
    };

    let ok = execute(r, &echo.plan(None, &Default::default()).unwrap(), trusted).unwrap();
    assert!(ok.passed, "{ok:?}");
    assert_eq!(ok.json.as_ref().unwrap()["args"], serde_json::json!(["hi"]));

    let failing = check_run(echo).unwrap();
    assert_eq!(failing.run, "check");
    let failed = execute(r, &failing, trusted).unwrap();
    assert_eq!(failed.exit_code, Some(1));
    let found = crate::tools::issues_from(echo, &failed);
    assert_eq!(found[0].check, "links.resolve");
    assert!(found[0].summary.contains("exit 1"), "{}", found[0].summary);

    let sleep = tools.iter().find(|t| t.manifest.name == "sleep").unwrap();
    let slow = execute(r, &sleep.plan(None, &Default::default()).unwrap(), trusted).unwrap();
    assert!(
        slow.timed_out && !slow.passed && slow.millis < 10_000,
        "{slow:?}"
    );

    let report = run_on(&snap, &schemas);
    let coverage = report
        .issues
        .iter()
        .find(|i| i.check == "tools.manifest")
        .expect("grouped before migration");
    assert_eq!(coverage.nodes, ["09-tools/orphan.py"]);
    let dishonest = find(&report, "tools.manifest-honesty", "09-tools/net.tool.json");
    assert!(
        dishonest[0].summary.contains("urllib"),
        "{}",
        dishonest[0].summary
    );
}
