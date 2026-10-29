//! Review context for harness changes (plan 12 §3, D136): what changes, where it relaxes the gate,
//! and which recent runs it would change.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use sy_harness::gate::{self, Approvals, Gate, Runs};
use sy_harness::model::{Check, Level};
use sy_harness::{Harness, Workspace};
use sy_route::review::{Edit, ReviewContext};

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

fn open(root: &Path) -> Workspace {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect).unwrap();
    Workspace::open(root, layout).unwrap()
}

fn research() -> Harness {
    sy_harness::library::harnesses()
        .unwrap()
        .into_iter()
        .find(|h| h.id == "research.finding")
        .unwrap()
}

/// A workspace, a run store, and one failing run whose finding quotes 16 words.
fn bench() -> (tempfile::TempDir, PathBuf, Runs) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    copy(&repo().join("corpus/t2/researcher"), &root);
    let evidence = dir.path().join("evidence");
    fs::create_dir_all(&evidence).unwrap();
    fs::write(
        evidence.join("finding.md"),
        "# Finding\n\nConfidence: medium\n\nSkeleton screens cut perceived wait [1].\n\nShe said “one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen” [1].\n",
    )
    .unwrap();
    fs::write(
        evidence.join("sources.json"),
        json!({"sources": [{"id": "1", "title": "A study", "url": "https://example.org/a", "date": "2024-03"}]}).to_string(),
    )
    .unwrap();
    let runs = Runs::at(&dir.path().join("runs"));
    let ws = open(&root);
    let o = gate::gate(
        &Gate {
            harness: &research(),
            ws: &ws,
            task: "summarize skeleton screen research",
            intent: None,
            evidence: &evidence,
            mode: "ship",
            run: None,
            escape: None,
            project: None,
            approvals: &Approvals::default(),
            now: "2026-10-23T10:00:00Z",
            dry: false,
        },
        &runs,
    )
    .unwrap();
    assert_eq!(o.verdict["result"], "fail");
    (dir, root, runs)
}

fn context_for(ws: &Workspace, runs: &Runs, after: &Harness) -> ReviewContext {
    let bytes = serde_json::to_string_pretty(after).unwrap();
    let edits = [Edit {
        path: "harnesses/research.finding.json",
        before: b"",
        after: bytes.as_bytes(),
    }];
    assert!(sy_harness::review::touches_harness(&edits));
    let base = sy_route::review::context(Path::new("/nonexistent"), &edits);
    sy_harness::review::merge(
        base,
        sy_harness::review::context(ws, runs, &edits, "2026-10-23T11:00:00Z"),
    )
}

fn items(c: &ReviewContext, title_part: &str) -> Vec<String> {
    c.parts
        .iter()
        .filter(|p| p.title.contains(title_part))
        .flat_map(|p| p.items.clone())
        .collect()
}

#[test]
fn a_looser_threshold_shows_the_change_and_the_run_it_turns_to_a_pass() {
    let (_dir, root, runs) = bench();
    let ws = open(&root);
    let mut after = research();
    after.version = 2;
    for c in &mut after.criteria {
        if let Check::Measured { check, threshold } = &mut c.check
            && check == "research.quote-length"
        {
            *threshold = Some(json!(20));
        }
    }
    let ctx = context_for(&ws, &runs, &after);
    assert!(ctx.needed, "a harness change always needs context");
    let what = items(&ctx, "what changes");
    assert!(what.iter().any(|w| w.contains("v1 → v2")), "{what:?}");
    assert!(
        what.iter()
            .any(|w| w.contains("c4") && w.contains("at 15") && w.contains("at 20")),
        "{what:?}"
    );
    let flips = items(&ctx, "runs it would change");
    assert!(flips.iter().any(|f| f.contains("fail → pass")), "{flips:?}");
    // A threshold is listed, not judged: no "relaxes" part for it alone.
    assert!(items(&ctx, "relaxes").is_empty());
}

#[test]
fn a_must_made_should_and_a_retired_must_are_flagged_as_relaxing() {
    let (_dir, root, runs) = bench();
    let ws = open(&root);
    let mut after = research();
    after.version = 2;
    for c in &mut after.criteria {
        if c.id == "c4" {
            c.level = Level::Should;
        }
    }
    after.criteria.retain(|c| c.id != "c2");
    let ctx = context_for(&ws, &runs, &after);
    let relax = items(&ctx, "relaxes");
    assert!(
        relax
            .iter()
            .any(|r| r.contains("c4") && r.contains("should")),
        "{relax:?}"
    );
    assert!(relax.iter().any(|r| r.contains("c2")), "{relax:?}");
    assert!(ctx.reason.contains("relaxes the gate"), "{}", ctx.reason);
}

#[test]
fn a_proposal_with_no_harness_file_gets_nothing_extra() {
    let edits = [Edit {
        path: "03-skills/x/SKILL.md",
        before: b"a\n",
        after: b"b\n",
    }];
    assert!(!sy_harness::review::touches_harness(&edits));
}
