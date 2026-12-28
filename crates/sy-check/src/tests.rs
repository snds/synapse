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

#[test]
fn links_that_could_be_two_files_or_miss_their_heading() {
    let ws = workspace();
    let r = ws.path();
    write(r, "08-knowledge/a/twin.md", "# A\n");
    write(r, "08-knowledge/b/twin.md", "# B\n\nA line. ^mark\n");
    write(
        r,
        "08-knowledge/note.md",
        "---\ntitle: Note\n---\n[[twin]]\n[[a/twin]] [[08-knowledge/b/twin#^mark]]\n\n[[08-knowledge/b/twin#b]] [[08-knowledge/b/twin#Gone]]\n[[08-knowledge/b/twin#^no]] [[twin]]\n",
    );
    let rep = report(r);
    let got = |check: &str| -> Vec<(Option<usize>, String)> {
        find(&rep, check, "08-knowledge/note.md")
            .into_iter()
            .map(|i| (i.line, i.summary.clone()))
            .collect()
    };
    assert_eq!(
        got("links.ambiguous"),
        [(
            Some(4),
            "[[twin]] could be 2 files: 08-knowledge/a/twin.md, 08-knowledge/b/twin.md.".to_owned()
        )]
    );
    assert_eq!(
        got("links.resolve"),
        [(
            Some(5),
            "[[a/twin]] doesn't resolve to any file, alias or skill.".to_owned()
        )]
    );
    let anchors: Vec<_> = got("links.anchor").into_iter().map(|(l, _)| l).collect();
    assert_eq!(anchors, [Some(7), Some(8)]);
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
    // It starts a process of its own that keeps the output open: a timeout must stop both.
    write(
        r,
        "09-tools/sleep.py",
        "import subprocess, sys, time\nsubprocess.Popen([sys.executable, '-c', 'import time; time.sleep(30)'])\ntime.sleep(30)\n",
    );
    write(
        r,
        "09-tools/env.py",
        "import json, os\nprint(json.dumps(sorted(os.environ)))\n",
    );
    write(
        r,
        "09-tools/env.tool.json",
        r#"{"id": "n-0000eeee", "name": "env", "language": "python", "entry": "env.py",
      "safety": "read-only", "network": false, "output": "json", "timeout_s": 20}"#,
    );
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
      "files": ["net_helper.py"], "safety": "read-only", "network": false, "output": "exit-code"}"#,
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
        minimal_env: false,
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
        "the whole process tree stops at the timeout: {slow:?}"
    );

    // A minimal environment keeps PATH and drops the rest, such as Cargo's own variables.
    let env = tools.iter().find(|t| t.manifest.name == "env").unwrap();
    let plan = env.plan(None, &Default::default()).unwrap();
    let names = |policy: Policy| -> Vec<String> {
        let r = execute(r, &plan, policy).unwrap();
        serde_json::from_value(r.json.expect("a JSON list")).unwrap()
    };
    let full = names(trusted);
    let minimal = names(Policy {
        minimal_env: true,
        ..trusted
    });
    assert!(full.iter().any(|n| n == "CARGO_MANIFEST_DIR"), "{full:?}");
    assert!(
        !minimal.iter().any(|n| n == "CARGO_MANIFEST_DIR"),
        "{minimal:?}"
    );
    assert!(
        minimal.iter().any(|n| n.eq_ignore_ascii_case("PATH")),
        "{minimal:?}"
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
        dishonest.iter().any(|i| i.summary.contains("urllib")),
        "{dishonest:?}"
    );
    // A file the manifest lists that isn't there.
    assert!(
        dishonest
            .iter()
            .any(|i| i.summary.contains("Lists net_helper.py in `files`")),
        "{dishonest:?}"
    );
}

/// Fact homes, slots, a view and the impact review, end to end.
/// The facts fixture: a JSON home, a project with a baton beside it, views and slots.
fn facts_fixture() -> (tempfile::TempDir, String) {
    let ws = workspace();
    let r = ws.path();
    write(
        r,
        "brand/brand.json",
        r#"{"id": "n-22222222", "name": "Quokka", "status": "draft"}"#,
    );
    write(
        r,
        "07-projects/26-quokka/README.md",
        "---\nid: n-33333333\ntype: project\ntitle: Quokka\nstatus: active\n---\n# Quokka\n",
    );
    write(
        r,
        "07-projects/26-quokka/SESSION-STATE.md",
        "# Quokka\n\n### 🤝 Live handoff\n\n- **Next action**: ship the router.\n",
    );
    write(
        r,
        "07-projects/27-other/README.md",
        "---\nid: n-44444444\ntype: project\ntitle: Other\nstatus: active\n---\n",
    );
    write(
        r,
        "07-projects/27-other/SESSION-STATE.md",
        "### Live handoff\n- **Next action**: rest.\n",
    );
    write(
        r,
        "views.json",
        r#"{"views": [{"id": "projects-active", "source": {"type": "project", "where": {"status": "active"}}, "sort": ["title"], "template": "- **{title}:** {baton.next_action}"}]}"#,
    );
    write(
        r,
        "06-context/overview.md",
        concat!(
            "The app is <!-- sy:fact n-22222222.name -->Quokka<!-- /sy:fact -->, status <!-- sy:fact n-22222222.status -->live<!-- /sy:fact -->.\n",
            "Next: <!-- sy:fact n-33333333.next_action -->ship the router.<!-- /sy:fact -->\n",
            "Gone: <!-- sy:fact n-99999999.name -->x<!-- /sy:fact -->\n\n",
            "<!-- sy:view projects-active -->\n- **Other:** rest.\n- **Quokka:** ship the router.\n<!-- /sy:view -->\n\n",
            "<!-- sy:view projects-active -->\n- **Quokka:** edited by hand\n<!-- /sy:view -->\n\n",
            "<!-- sy:pinned -->Old: <!-- sy:fact n-22222222.status -->ancient<!-- /sy:fact --><!-- /sy:pinned -->\n",
            "<!-- sy:pinned -->Quokka was once Wallaby.<!-- /sy:pinned -->\n",
            "Plain mention: Quokka is great.\n",
            "## History\n\nQuokka began as a sketch.\n\n## Next\n\nMore later.\n",
        ),
    );
    write(
        r,
        "06-context/sessions/a.md",
        "Renamed the app to Quokka.\n",
    );
    // A work list with its asks, and the asks view the engine renders itself (no views.json entry).
    write(
        r,
        "06-context/work.md",
        concat!(
            "## Goal: ship <!-- sy:goal id=g-ship -->\n",
            "- [ ] Router <a name=\"i-router\"></a> <!-- sy:item id=i-router ask=sean -->\n",
            "<!-- sy:asks decisions=\"checkout:docs/decisions.md\" -->\n",
            "- [ ] Which host? <!-- sy:ask id=a-host kind=decide who=sean since=2026-11-01\n     options=\"one | two\" -->\n",
            "<!-- sy:view open-asks -->\n- Which host?\n<!-- /sy:view -->\n",
        ),
    );
    write(
        r,
        "06-context/broken.md",
        "<!-- sy:view nope -->\nnever closed\n",
    );
    let layout = LAYOUT.replace(
        r#"{"match": "AGENTS.md", "type": "workspace"},"#,
        r#"{"match": "AGENTS.md", "type": "workspace"}, {"match": "07-projects/*/README.md", "type": "project"}, {"match": "**/SESSION-STATE.md", "type": "project", "subtype": "baton"}, {"match": "06-context/sessions/**", "type": "session", "subtype": "fragment"}, {"match": "brand/*.json", "type": "data"}, {"match": "06-context/*.md", "type": "context"},"#,
    );
    (ws, layout)
}

fn snapshot(root: &Path, layout: &str) -> Snapshot {
    let mut ix = Index::open_in_memory(root, Layout::from_json(layout).unwrap()).unwrap();
    ix.refresh().unwrap();
    Snapshot::read(&ix).unwrap()
}

#[test]
fn facts_slots_views_and_impact() {
    let (ws, layout) = facts_fixture();
    let snap = snapshot(ws.path(), &layout);

    let got = crate::facts::resolve(&snap, "n-33333333", "next_action").unwrap();
    assert_eq!(
        (got.home, got.value.as_str()),
        ("baton", "ship the router."),
        "README's own folder baton"
    );
    assert_eq!(
        crate::facts::resolve(&snap, "n-22222222", "name")
            .unwrap()
            .home,
        "json"
    );

    let report = run_on(&snap, &Schemas::load().unwrap());
    let on = |check: &str| -> Vec<&Issue> {
        report
            .issues
            .iter()
            .filter(|i| i.check == check && i.nodes[0] == "06-context/overview.md")
            .collect()
    };
    let drift = on("facts.drift");
    assert_eq!(
        drift.len(),
        2,
        "status drifted, and n-99999999 doesn't exist: {drift:?}"
    );
    assert!(
        drift
            .iter()
            .any(|i| i.summary.contains("\"live\"") && i.summary.contains("\"draft\""))
    );
    assert!(
        drift
            .iter()
            .any(|i| i.summary.contains("no node has the ID n-99999999"))
    );
    let views = on("facts.view-current");
    assert_eq!(
        views.len(),
        1,
        "the generated view matches; the hand-edited one doesn't: {views:?}"
    );
    assert!(
        views[0].summary.starts_with("Line 10"),
        "{}",
        views[0].summary
    );
    assert!(
        find(&report, "facts.markers", "06-context/work.md").is_empty()
            && find(&report, "facts.view-current", "06-context/work.md").is_empty(),
        "a work list, its asks and the view the engine renders are not issues"
    );
    let broken = find(&report, "facts.markers", "06-context/broken.md");
    assert!(
        broken[0].summary.contains("never closed"),
        "{}",
        broken[0].summary
    );

    let imp = crate::facts::impact(&snap, "n-22222222", "name").unwrap();
    assert_eq!(imp.slots.len(), 1);
    // The README's title and heading and the baton's heading mention it too; in the overview, only
    // the plain sentence counts, not the slot's own text.
    assert_eq!(
        imp.mentions,
        [
            ("07-projects/26-quokka/README.md".to_owned(), 2),
            ("06-context/overview.md".to_owned(), 1),
            ("07-projects/26-quokka/SESSION-STATE.md".to_owned(), 1)
        ]
    );
    // History is left alone (model §7.3): a session log, a `## History` section, a pinned region.
    assert_eq!(
        imp.history,
        [
            ("06-context/overview.md".to_owned(), 2),
            ("06-context/sessions/a.md".to_owned(), 1)
        ]
    );
    let imp = crate::facts::impact(&snap, "n-33333333", "baton.next_action").unwrap();
    assert_eq!(
        imp.views.len(),
        2,
        "both views read baton.next_action from projects"
    );
}

#[test]
fn fixes_and_fact_updates_are_proposals() {
    use crate::fixes::{FIXABLE, fact_update, fixes};
    use std::time::Duration;
    let (ws, layout) = facts_fixture();
    let r = ws.path();
    write(
        r,
        "06-context/flags.md",
        "---\ndraft: yes\nversion: 1.10\n---\nBody\n",
    );
    let rules = sy_write::linter::Rules::default();
    let overview = "06-context/overview.md";
    let mechanical = |snap: &Snapshot| -> Vec<Issue> {
        run_on(snap, &Schemas::load().unwrap())
            .issues
            .into_iter()
            .filter(|i| FIXABLE.contains(&i.check.as_str()) && i.fix_kind == "mechanical")
            .collect()
    };

    // --fix: the drifted slot, the hand-edited view and the retyped values, each file once.
    let snap = snapshot(r, &layout);
    let report = run_on(&snap, &Schemas::load().unwrap());
    let f = fixes(&snap, &report.issues, &rules);
    for (check, path) in [
        ("facts.drift", overview),
        ("facts.view-current", overview),
        ("frontmatter.portable", "06-context/flags.md"),
    ] {
        assert!(
            f.fixed.contains(&(check.to_owned(), path.to_owned())),
            "{check} {path}: {:?}",
            f.fixed
        );
    }
    assert_eq!(f.proposal.changes.len(), 2, "each file changes once");
    let diff = f.proposal.diff();
    assert!(diff.contains("+draft: \"yes\"") && diff.contains("+version: \"1.10\""));
    assert!(diff.contains("-- **Quokka:** edited by hand"), "{diff}");
    sy_write::apply(r, &f.proposal, Duration::ZERO).unwrap();
    let snap = snapshot(r, &layout);
    assert_eq!(mechanical(&snap), vec![], "nothing mechanical is left");
    let text = fs::read_to_string(r.join(overview)).unwrap();
    assert!(text.contains("ancient"), "the pinned slot stays");
    assert!(
        text.contains("n-99999999.name -->x<"),
        "a dangling slot is left"
    );

    // A baton home: the bullet, the slot and both views.
    let (imp, p) = fact_update(
        &snap,
        "n-33333333",
        "next_action",
        "merge the fixer.",
        &rules,
    )
    .unwrap();
    assert_eq!((imp.slots.len(), imp.views.len()), (1, 2));
    let paths: Vec<&str> = p.changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, [overview, "07-projects/26-quokka/SESSION-STATE.md"]);
    sy_write::apply(r, &p, Duration::ZERO).unwrap();
    let snap = snapshot(r, &layout);
    assert_eq!(
        crate::facts::resolve(&snap, "n-33333333", "next_action")
            .unwrap()
            .value,
        "merge the fixer."
    );
    assert_eq!(
        mechanical(&snap),
        vec![],
        "slots and views agree with the new value"
    );

    // A JSON home changes only the value's bytes.
    let (_, p) = fact_update(&snap, "n-22222222", "name", "Wombat", &rules).unwrap();
    sy_write::apply(r, &p, Duration::ZERO).unwrap();
    assert_eq!(
        fs::read_to_string(r.join("brand/brand.json")).unwrap(),
        r#"{"id": "n-22222222", "name": "Wombat", "status": "draft"}"#
    );
    assert!(
        fs::read_to_string(r.join(overview))
            .unwrap()
            .contains("-->Wombat<")
    );

    // A frontmatter field that a view selects by: the paused project leaves the view.
    let snap = snapshot(r, &layout);
    let (imp, p) = fact_update(&snap, "n-44444444", "status", "paused", &rules).unwrap();
    assert_eq!(imp.views.len(), 2, "the views select by status");
    sy_write::apply(r, &p, Duration::ZERO).unwrap();
    let snap = snapshot(r, &layout);
    assert_eq!(mechanical(&snap), vec![]);
    let text = fs::read_to_string(r.join(overview)).unwrap();
    assert!(!text.contains("**Other:**"), "{text}");
    assert!(
        fs::read_to_string(r.join("07-projects/27-other/README.md"))
            .unwrap()
            .contains("\nstatus: paused\n")
    );

    assert!(fact_update(&snap, "n-22222222", "name", "two\nlines", &rules).is_err());
    assert!(fact_update(&snap, "n-22222222", "missing", "x", &rules).is_err());
}

#[test]
fn files_over_the_read_limit_are_indexed_but_not_read() {
    let ws = workspace();
    let r = ws.path();
    let line = "word word word [[link-from-a-huge-file]]\n";
    let big = format!(
        "---\nid: n-77777777\ntype: decision\n---\n{}",
        line.repeat(sy_model::text::READ_MAX as usize / line.len() + 1)
    );
    write(r, "06-context/memory/huge.md", &big);
    let rep = report(r);
    let big_issue = find(&rep, "coverage.too-large", "06-context/memory/huge.md");
    assert_eq!(big_issue.len(), 1, "{:?}", rep.issues);
    assert!(
        find(&rep, "links.resolve", "06-context/memory/huge.md").is_empty(),
        "its links aren't read"
    );
}

#[test]
fn claude_code_fields_are_allowed_at_a_skills_top_level_and_unknown_keys_are_not() {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "workspace.json", r#"{"model_version": "1.0"}"#);
    write(
        r,
        "03-skills/draft/SKILL.md",
        "---\nname: draft\ndescription: Draft blog posts and newsletters. Use when asked to draft content.\nargument-hint: \"<topic>\"\nuser-invocable: true\ndisable-model-invocation: false\nversion: 1.2.0\nmodel: inherit\nallowed-tools:\n  - Read\n  - Write\nmetadata:\n  id: n-0000bbbb\n  tier: cross-cutting\n---\n# Draft\n",
    );
    write(
        r,
        "03-skills/typo/SKILL.md",
        "---\nname: typo\ndescription: A skill with a misspelt field. Use when testing.\nargument-hints: \"<topic>\"\nmetadata:\n  id: n-0000cccc\n  tier: cross-cutting\n---\n# Typo\n",
    );
    write(
        r,
        "03-skills/wrong-type/SKILL.md",
        "---\nname: wrong-type\ndescription: A Claude Code field of the wrong type. Use when testing.\nuser-invocable: sometimes\nmetadata:\n  id: n-0000dddd\n  tier: cross-cutting\n---\n# Wrong\n",
    );
    let rep = report(r);
    assert!(rep.migrated);
    let draft = "03-skills/draft/SKILL.md";
    assert!(find(&rep, "skills.spec", draft).is_empty(), "{rep:?}");
    assert!(find(&rep, "structure.schema", draft).is_empty(), "{rep:?}");
    let typo = find(&rep, "skills.spec", "03-skills/typo/SKILL.md");
    assert!(typo[0].summary.contains("argument-hints"), "{typo:?}");
    assert!(!find(&rep, "structure.schema", "03-skills/typo/SKILL.md").is_empty());
    // The schema types them: a text where a flag goes is refused.
    let wrong = find(&rep, "structure.schema", "03-skills/wrong-type/SKILL.md");
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert!(find(&rep, "skills.spec", "03-skills/wrong-type/SKILL.md").is_empty());
}

#[test]
fn skills_spec_allows_exactly_the_schemas_top_level_fields() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../schemas/v1/skill.schema.json")).unwrap();
    let mut from_schema: Vec<&str> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .filter(|k| *k != "aliases")
        .collect();
    from_schema.sort_unstable();
    let mut allowed: Vec<&str> = crate::skills::ALLOWED
        .iter()
        .chain(crate::skills::CLAUDE_CODE.iter())
        .copied()
        .collect();
    allowed.sort_unstable();
    assert_eq!(allowed, from_schema);
}

#[test]
fn a_broken_link_in_an_adopted_copy_is_info_naming_its_source() {
    use sy_model::sources::{ItemKind, ItemRef, LockEntry, Mode, SourcesLock};
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "workspace.json", r#"{"model_version": "1.0"}"#);
    write(
        r,
        "03-skills/second-brain/SKILL.md",
        "---\nname: second-brain\ndescription: Keep a second brain of notes. Use when filing a note.\nmetadata:\n  id: n-0000eeee\n  tier: cross-cutting\n---\nSee [[Microplastics Detox]].\n",
    );
    write(r, "08-knowledge/mine.md", "My note: [[Nowhere]].\n");
    let entry = |path: &str, mode: Mode, place: Option<&str>| LockEntry {
        item: ItemRef {
            source: "skills-repo".to_owned(),
            path: path.to_owned(),
            kind: Some(ItemKind::Skill),
            name: Some("second-brain".to_owned()),
        },
        kind: ItemKind::Skill,
        commit: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
        version: None,
        hash: format!("sha256:{}", "0".repeat(64)),
        licence: "MIT".to_owned(),
        adopted: "2026-11-17".to_owned(),
        mode,
        path: place.map(str::to_owned),
        combined_from: None,
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    };
    let lock = SourcesLock {
        entries: vec![
            entry(
                "skills/second-brain",
                Mode::Copy,
                Some("03-skills/second-brain"),
            ),
            entry("skills/other", Mode::Link, None),
        ],
        ..Default::default()
    };
    write(r, "sources.lock", &lock.sorted().to_text());
    let rep = report(r);
    let copied = find(&rep, "links.resolve", "03-skills/second-brain/SKILL.md");
    assert_eq!(copied.len(), 1, "{copied:?}");
    assert_eq!(copied[0].severity, Severity::Info);
    assert!(copied[0].summary.contains("[[Microplastics Detox]]"));
    assert!(
        copied[0]
            .summary
            .contains("skills-repo skills/second-brain@0123456789ab"),
        "{}",
        copied[0].summary
    );
    // The person's own file: still an error.
    let mine = find(&rep, "links.resolve", "08-knowledge/mine.md");
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert_eq!(mine[0].severity, Severity::High);
}
