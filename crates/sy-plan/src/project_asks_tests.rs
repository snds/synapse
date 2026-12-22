//! L3.9: findings routed to the owner become asks on their project, one each, dated on this
//! device, closed when the finding clears, and never written into the workspace.

use std::fs;
use std::path::Path;

use super::*;
use sy_check::projects::{ProjectFinding, report};
use sy_check::{Issue, Severity, Snapshot};
use sy_index::Index;
use sy_model::layout::Layout;

const LAYOUT: &str = r#"{
  "name": "test",
  "layout": [
    {"match": "AGENTS.md", "type": "workspace", "subtype": "contract"},
    {"match": "06-context/**/*.md", "type": "context"},
    {"match": "07-projects/*/SESSION-STATE.md", "type": "project", "subtype": "baton"},
    {"match": "07-projects/[0-9][0-9]-*/README.md", "type": "project"},
    {"match": "07-projects/**/*.md", "type": "note"}
  ]
}"#;

fn readme(id: &str) -> String {
    format!("---\nid: {id}\ntype: project\ntitle: P\nstatus: active\n---\n# P\n")
}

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
    write(r, "07-projects/01-good/README.md", &readme("n-4444aaaa"));
    write(
        r,
        "07-projects/01-good/SESSION-STATE.md",
        &baton("- **Next action**: ship it.\n"),
    );
    write(r, "07-projects/02-no-next/README.md", &readme("n-4444aaab"));
    write(r, "07-projects/02-no-next/SESSION-STATE.md", &baton(""));
    write(
        r,
        "07-projects/03-no-baton/README.md",
        &readme("n-4444aaac"),
    );
    dir
}

/// The checks' report over the folder, as the service builds it.
fn checked(root: &Path) -> Vec<ProjectCheck> {
    let layout = Layout::from_json(LAYOUT).unwrap();
    let mut ix = Index::open_in_memory(root, layout.clone()).unwrap();
    ix.refresh().unwrap();
    let snap = Snapshot::read(&ix).unwrap();
    let mut issues = Vec::new();
    sy_check::projects::check(&snap, &layout, &mut issues);
    report(&snap, &layout, &issues)
}

fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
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
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn issue(check: &str, nodes: &[&str]) -> Issue {
    Issue {
        check: check.into(),
        severity: Severity::Low,
        category: "structure".into(),
        nodes: nodes.iter().map(|n| (*n).to_owned()).collect(),
        count: nodes.len(),
        line: None,
        summary: format!("{check} on {}", nodes[0]),
        fix: "Fix it in the project.".into(),
        fix_kind: "edit".into(),
    }
}

fn finding(
    check: &str,
    nodes: &[&str],
    route: FindingRoute,
    delivery: FindingDelivery,
) -> ProjectFinding {
    ProjectFinding {
        issue: issue(check, nodes),
        rule: "layout:07-projects/*/SESSION-STATE.md".into(),
        route,
        delivery,
    }
}

fn project(folder: &str, findings: Vec<ProjectFinding>) -> ProjectCheck {
    ProjectCheck {
        folder: folder.into(),
        title: folder.into(),
        baton: Some(format!("{folder}/SESSION-STATE.md")),
        project: true,
        findings,
    }
}

#[test]
fn each_owner_finding_becomes_one_ask_on_its_project() {
    let ws = fixture();
    let asks = from_report(&checked(ws.path()));
    let got: Vec<(&str, &str, &str)> = asks
        .iter()
        .map(|a| (a.folder.as_str(), a.check.as_str(), a.kind.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("07-projects/02-no-next", "projects.next-action", "do"),
            ("07-projects/03-no-baton", "projects.baton", "do"),
        ]
    );
    let next = &asks[0];
    assert_eq!(next.id, ask_id("projects.next-action", &next.refs[0]));
    assert!(next.id.starts_with(PREFIX) && next.id.len() == PREFIX.len() + 8);
    assert_eq!(
        next.baton.as_deref(),
        Some("07-projects/02-no-next/SESSION-STATE.md")
    );
    assert_eq!(next.delivery, FindingDelivery::Live);
    assert!(
        next.rule.starts_with("layout:"),
        "names its rule: {}",
        next.rule
    );
    assert!(!next.question.is_empty() && !next.fix.is_empty());
    // The same finding is the same ask on the next run.
    assert_eq!(from_report(&checked(ws.path())), asks);
}

#[test]
fn corrections_never_become_asks() {
    let r = vec![project(
        "07-projects/01-a",
        vec![
            finding(
                "projects.stray",
                &["07-projects/x.pdf"],
                FindingRoute::Correction,
                FindingDelivery::Digest,
            ),
            finding(
                "projects.baton",
                &["07-projects/01-a"],
                FindingRoute::Ask,
                FindingDelivery::Live,
            ),
        ],
    )];
    let asks = from_report(&r);
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].check, "projects.baton");
}

#[test]
fn what_the_workspace_settles_itself_is_no_ask() {
    let mut pending = finding(
        "identity.present",
        &["07-projects/01-a/SESSION-STATE.md", "AGENTS.md"],
        FindingRoute::Ask,
        FindingDelivery::Digest,
    );
    pending.issue.summary = "Migration pending: 2 nodes have no permanent ID yet.".into();
    pending.issue.fix_kind = "mechanical".into();
    let mut size = finding(
        "batons.size",
        &["07-projects/01-a/SESSION-STATE.md"],
        FindingRoute::Ask,
        FindingDelivery::Digest,
    );
    size.issue.fix_kind = "mechanical".into();
    let mut by_hand = finding(
        "batons.size",
        &["07-projects/01-b/SESSION-STATE.md"],
        FindingRoute::Ask,
        FindingDelivery::Digest,
    );
    by_hand.issue.fix_kind = "edit".into();
    let r = vec![project("07-projects/01-a", vec![pending, size, by_hand])];
    let asks = from_report(&r);
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert_eq!(asks[0].refs, ["07-projects/01-b/SESSION-STATE.md"]);
}

#[test]
fn the_same_finding_twice_is_one_ask() {
    let r = vec![project(
        "07-projects/01-a",
        vec![
            finding(
                "links.resolve",
                &["07-projects/01-a/a.md", "07-projects/01-a/b.md"],
                FindingRoute::Ask,
                FindingDelivery::Digest,
            ),
            finding(
                "links.resolve",
                &["07-projects/01-a/a.md", "07-projects/01-a/c.md"],
                FindingRoute::Ask,
                FindingDelivery::Live,
            ),
            finding(
                "links.resolve",
                &["07-projects/01-a/d.md"],
                FindingRoute::Ask,
                FindingDelivery::Digest,
            ),
        ],
    )];
    let asks = from_report(&r);
    assert_eq!(asks.len(), 2, "two files, two asks");
    assert_eq!(
        asks[0].refs,
        [
            "07-projects/01-a/a.md",
            "07-projects/01-a/b.md",
            "07-projects/01-a/c.md"
        ]
    );
    assert_eq!(asks[0].delivery, FindingDelivery::Live, "live wins");
}

#[test]
fn a_conflicting_fact_is_a_decision() {
    let r = vec![project(
        "07-projects/01-a",
        vec![finding(
            "facts.conflict",
            &["07-projects/01-a/SESSION-STATE.md"],
            FindingRoute::Ask,
            FindingDelivery::Live,
        )],
    )];
    assert_eq!(from_report(&r)[0].kind, "decide");
}

#[test]
fn an_ask_keeps_its_first_date_and_closes_when_the_finding_clears() {
    let ws = fixture();
    let mut seen = Seen::default();
    let mut first = from_report(&checked(ws.path()));
    assert!(reconcile(&mut seen, &mut first, "2026-11-10").is_empty());
    assert!(first.iter().all(|a| a.since == "2026-11-10"));

    // A later run: still there, still dated from when it was first seen.
    let mut again = from_report(&checked(ws.path()));
    assert!(reconcile(&mut seen, &mut again, "2026-11-16").is_empty());
    assert!(again.iter().all(|a| a.since == "2026-11-10"));

    // The owner writes the Next action: that ask closes on its own, the other stays.
    write(
        ws.path(),
        "07-projects/02-no-next/SESSION-STATE.md",
        &baton("- **Next action**: do the thing.\n"),
    );
    let mut after = from_report(&checked(ws.path()));
    let closed = reconcile(&mut seen, &mut after, "2026-11-17");
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].folder, "07-projects/02-no-next");
    assert_eq!(
        (closed[0].since.as_str(), closed[0].closed.as_str()),
        ("2026-11-10", "2026-11-17")
    );
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].folder, "07-projects/03-no-baton");
    assert_eq!(seen.open.len(), 1);

    // If it comes back, it's a new ask from that day.
    write(
        ws.path(),
        "07-projects/02-no-next/SESSION-STATE.md",
        &baton(""),
    );
    let mut back = from_report(&checked(ws.path()));
    reconcile(&mut seen, &mut back, "2026-11-20");
    let b = back
        .iter()
        .find(|a| a.folder == "07-projects/02-no-next")
        .unwrap();
    assert_eq!(b.since, "2026-11-20");
}

#[test]
fn the_record_round_trips_on_this_device() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deep/x.asks.json");
    assert_eq!(Seen::load(&path), Seen::default(), "missing is empty");
    let mut seen = Seen::default();
    let mut asks = from_report(&checked(fixture().path()));
    reconcile(&mut seen, &mut asks, "2026-11-16");
    seen.save(&path).unwrap();
    assert_eq!(Seen::load(&path), seen);
    fs::write(&path, "not json").unwrap();
    assert_eq!(Seen::load(&path), Seen::default(), "unreadable is empty");
}

#[test]
fn the_owners_own_file_stands_in_for_the_ask() {
    let ws = fixture();
    let asks = from_report(&checked(ws.path()));
    let (a, b) = (asks[0].id.clone(), asks[1].id.clone());
    // Open in asks.md: the same ask, shown once (from the file).
    assert_eq!(without_filed(asks.clone(), [(a.as_str(), "open")]).len(), 1);
    // Dropped: the owner set it aside.
    assert_eq!(
        without_filed(asks.clone(), [(a.as_str(), "dropped")]).len(),
        1
    );
    // Marked done while the check still finds it: it shows again.
    assert_eq!(
        without_filed(
            asks.clone(),
            [(a.as_str(), "done"), (b.as_str(), "answered")]
        )
        .len(),
        2
    );
    // Another id changes nothing.
    assert_eq!(without_filed(asks.clone(), [("a-other", "open")]).len(), 2);
}

/// Plan 18 T2: Synapse never acts on project content. Working out, dating and closing asks
/// leaves every workspace byte as it was.
#[test]
fn t2_asks_never_write_the_workspace() {
    let ws = fixture();
    let before = tree(ws.path());
    let device = tempfile::tempdir().unwrap();
    let record = device.path().join("x.asks.json");
    let mut seen = Seen::load(&record);
    let mut asks = from_report(&checked(ws.path()));
    reconcile(&mut seen, &mut asks, "2026-11-16");
    let _ = without_filed(asks, [("chk-00000000", "open")]);
    seen.save(&record).unwrap();
    assert_eq!(tree(ws.path()), before);
    assert!(
        record.exists(),
        "the record lives on the device, outside the workspace"
    );
}

#[test]
fn for_folder_picks_one_projects_asks() {
    let ws = fixture();
    let asks = from_report(&checked(ws.path()));
    let mine: Vec<_> = for_folder(&asks, "07-projects/03-no-baton").collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].check, "projects.baton");
}
