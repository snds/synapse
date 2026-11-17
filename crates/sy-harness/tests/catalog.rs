//! Stage L item L4.1, the catalog: every harness from the library, the workspace and every source,
//! with where it comes from, whether it's reviewed, its gates, its last run, and whether it can
//! block in each agent app.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sy_harness::catalog::{Catalog, Entry, Found, Group, Inputs, LIBRARY, catalog};
use sy_harness::gate::{Approvals, Attempt, RunRecord};
use sy_harness::surface::{Reach, reach};
use sy_harness::{Harness, Workspace};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy(from: &Path, to: &Path) {
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            if e.file_name() == ".git" {
                continue;
            }
            fs::create_dir_all(&dest).unwrap();
            copy(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

fn bench() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    copy(&repo().join("corpus/t2/researcher"), &root);
    (dir, root)
}

fn open(root: &Path) -> Workspace {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect).unwrap();
    Workspace::open(root, layout).unwrap()
}

fn library() -> Vec<Harness> {
    sy_harness::library::harnesses().unwrap()
}

fn surfaces() -> Vec<Reach> {
    let cat: Value = serde_json::from_str(sy_surface::CATALOG).unwrap();
    reach(&cat)
}

fn now() -> DateTime<Utc> {
    "2026-11-16T12:00:00Z".parse().unwrap()
}

fn library_text(id: &str) -> String {
    fs::read_to_string(repo().join(format!("harnesses/{id}.json"))).unwrap()
}

fn found(source: &str, kind: &str, path: &str, state: &str, text: Result<String, String>) -> Found {
    Found {
        source: source.to_owned(),
        source_kind: kind.to_owned(),
        path: path.to_owned(),
        state: state.to_owned(),
        live: state == "on",
        text,
    }
}

fn run(ws: &Workspace, found: Vec<Found>, approvals: &Approvals, runs: &[RunRecord]) -> Catalog {
    let lib = library();
    let reach = surfaces();
    let none = |_: &str| None;
    catalog(Inputs {
        ws,
        found,
        library: &lib,
        approvals,
        runs,
        reach: &reach,
        now: now(),
        source_of: &none,
    })
}

fn one<'a>(c: &'a Catalog, id: &str, source: &str) -> &'a Entry {
    c.entries
        .iter()
        .find(|e| e.id == id && e.origin.source == source)
        .unwrap_or_else(|| panic!("no {id} from {source}"))
}

fn blocks(e: &Entry, surface: &str) -> bool {
    e.surfaces
        .iter()
        .find(|s| s.surface == surface)
        .unwrap_or_else(|| panic!("no surface {surface}"))
        .can_block
}

#[test]
fn the_library_alone_lists_every_built_in_harness_reviewed_and_grouped() {
    let (_d, root) = bench();
    let ws = open(&root);
    let c = run(&ws, Vec::new(), &Approvals::default(), &[]);
    assert_eq!(c.entries.len(), library().len());
    assert_eq!(c.sources, 1);
    for e in &c.entries {
        assert_eq!(e.origin.source, LIBRARY);
        assert!(
            e.used && e.reviewed && e.live,
            "{} is the gate's copy",
            e.id
        );
        assert_eq!(e.state, "on");
        assert!(e.problem.is_none());
        assert!(!e.gates.is_empty(), "{} has gates", e.id);
        assert!(
            e.gates.iter().all(|g| g.level != "should"),
            "a should never refuses done"
        );
    }
    // Synapse's own is its own group, and comes last.
    let own = one(&c, "workspace.correction", LIBRARY);
    assert_eq!(own.group, Group::Synapse);
    assert_eq!(c.entries.last().unwrap().group, Group::Synapse);
    assert_eq!(one(&c, "research.finding", LIBRARY).group, Group::Output);
    // Only an app that can block does, and only for a harness with a gate that counts.
    let research = one(&c, "research.finding", LIBRARY);
    assert!(research.gates.iter().any(|g| g.counts));
    assert!(blocks(research, "claude-code"));
    for s in surfaces().iter().filter(|s| !s.can_block) {
        assert!(!blocks(research, &s.surface), "{} can't block", s.surface);
    }
    // What it relies on names a built-in check for each measured gate the app has.
    assert!(
        research
            .supports
            .iter()
            .any(|s| s.kind == "check" && s.from == "built in")
    );
}

#[test]
fn the_workspaces_own_copy_is_used_and_needs_a_review_before_it_blocks() {
    let (_d, root) = bench();
    let mut v: Value = serde_json::from_str(&library_text("research.finding")).unwrap();
    v["version"] = json!(2);
    v["title"] = json!("Research finding, ours");
    let text = serde_json::to_string_pretty(&v).unwrap();
    fs::create_dir_all(root.join("harnesses")).unwrap();
    fs::write(root.join("harnesses/research.finding.json"), &text).unwrap();
    let ws = open(&root);
    let f = || {
        vec![found(
            "workspace",
            "workspace",
            "harnesses/research.finding.json",
            "on",
            Ok(text.clone()),
        )]
    };
    let c = run(&ws, f(), &Approvals::default(), &[]);
    assert_eq!(c.sources, 2);
    let lib = one(&c, "research.finding", LIBRARY);
    assert!(!lib.used, "the workspace's file overrides the library's");
    assert!(!blocks(lib, "claude-code"));
    let own = one(&c, "research.finding", "workspace");
    assert!(own.used);
    assert_eq!(own.version, 2);
    assert_eq!(
        own.origin.path.as_deref(),
        Some("harnesses/research.finding.json")
    );
    assert!(!own.reviewed, "no review approved this copy");
    assert!(
        !blocks(own, "claude-code"),
        "an unreviewed copy blocks nowhere"
    );

    let mut approvals = Approvals::default();
    approvals.record(
        &Harness::parse(&text).unwrap(),
        "001-harness",
        "2026-11-16T10:00:00Z",
    );
    let c = run(&ws, f(), &approvals, &[]);
    let own = one(&c, "research.finding", "workspace");
    assert!(own.reviewed);
    assert!(blocks(own, "claude-code"));
}

#[test]
fn a_muted_sources_harness_is_listed_never_live_and_never_blocks() {
    let (_d, root) = bench();
    let ws = open(&root);
    let mut v: Value = serde_json::from_str(&library_text("ui.screen")).unwrap();
    v["id"] = json!("ui.release-notes");
    v["title"] = json!("Release notes");
    v["scope"]["kind"] = json!("role");
    let c = run(
        &ws,
        vec![found(
            "plugins",
            "git-repo",
            "harnesses/ui.release-notes.json",
            "muted",
            Ok(v.to_string()),
        )],
        &Approvals::default(),
        &[],
    );
    let e = one(&c, "ui.release-notes", "plugins");
    assert_eq!(e.state, "muted");
    assert!(!e.live && !e.used);
    assert_eq!(e.group, Group::Role, "scope.kind groups it");
    assert!(e.surfaces.iter().all(|s| !s.can_block));
    assert_eq!(e.origin.kind, "git-repo");
}

#[test]
fn a_source_cant_pass_its_harness_off_as_synapses_own() {
    let (_d, root) = bench();
    let ws = open(&root);
    let c = run(
        &ws,
        vec![found(
            "plugins",
            "git-repo",
            "harnesses/workspace.correction.json",
            "on",
            Ok(library_text("workspace.correction")),
        )],
        &Approvals::default(),
        &[],
    );
    assert_eq!(
        one(&c, "workspace.correction", LIBRARY).group,
        Group::Synapse
    );
    let theirs = one(&c, "workspace.correction", "plugins");
    assert_eq!(theirs.group, Group::Output);
    assert!(!theirs.used, "the gate never reads a source's copy");
}

#[test]
fn a_harness_that_cant_be_read_is_listed_with_why() {
    let (_d, root) = bench();
    let ws = open(&root);
    let c = run(
        &ws,
        vec![
            found(
                "plugins",
                "git-repo",
                "harnesses/broken.json",
                "on",
                Ok("{ not json".to_owned()),
            ),
            found(
                "far",
                "git-repo",
                "harnesses/far.json",
                "on",
                Err("far: not read yet; list the source".to_owned()),
            ),
        ],
        &Approvals::default(),
        &[],
    );
    let broken = one(&c, "broken", "plugins");
    assert!(broken.problem.is_some());
    assert!(!broken.used && !broken.reviewed);
    assert!(broken.surfaces.iter().all(|s| !s.can_block));
    assert_eq!(
        one(&c, "far", "far").problem.as_deref(),
        Some("far: not read yet; list the source")
    );
}

fn record(run: &str, harness: &str, result: &str, blocked: Option<&str>, at: &str) -> RunRecord {
    let mut verdict = json!({"result": result, "at": at});
    if let Some(r) = blocked {
        verdict["blocked"] = json!({"reason": r});
    }
    RunRecord {
        run: run.to_owned(),
        harness: harness.to_owned(),
        harness_hash: String::new(),
        task: String::new(),
        project: None,
        item: None,
        attempts: vec![Attempt {
            attempt: 1,
            key: String::new(),
            verdict,
        }],
        decisions: Default::default(),
        proposals: Vec::new(),
        evidence: None,
    }
}

#[test]
fn the_last_run_and_the_weeks_runs_come_from_the_run_records() {
    let (_d, root) = bench();
    let ws = open(&root);
    let runs = vec![
        record(
            "run-a1",
            "research.finding",
            "pass",
            None,
            "2026-11-14T09:00:00Z",
        ),
        record(
            "run-a2",
            "research.finding",
            "blocked",
            Some("needs-person"),
            "2026-11-16T10:02:00Z",
        ),
        record("run-a3", "ui.screen", "fail", None, "2026-11-15T09:00:00Z"),
        // Older than a week: a last run, but not this week's.
        record(
            "run-a4",
            "visual-qa.literal",
            "pass",
            None,
            "2026-10-01T09:00:00Z",
        ),
    ];
    let c = run(&ws, Vec::new(), &Approvals::default(), &runs);
    let last = one(&c, "research.finding", LIBRARY)
        .last_run
        .clone()
        .unwrap();
    assert_eq!(last.run, "run-a2");
    assert_eq!(last.result, "blocked");
    assert_eq!(last.blocked.as_deref(), Some("needs-person"));
    assert_eq!(
        one(&c, "visual-qa.literal", LIBRARY)
            .last_run
            .as_ref()
            .unwrap()
            .run,
        "run-a4"
    );
    assert!(
        one(&c, "design-system.component-spec", LIBRARY)
            .last_run
            .is_none()
    );
    assert_eq!(c.week.runs, 3);
    assert_eq!((c.week.passed, c.week.failed, c.week.blocked), (1, 1, 1));
}
