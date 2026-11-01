//! The intent gate for workspace tools: a merged version whose lock replays is trusted without
//! asking; an unmerged edit, a weakened case or a stale lock stays with a person, with the reason.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;
use sy_harness::Workspace;
use sy_harness::gate::{self, Approvals, Runs};
use sy_harness::intent;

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

fn git(root: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.email=t@t", "-c", "user.name=t"])
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

/// Prints its cases; `weak` makes the planted case pass, as a weakened detector would.
const TOOL: &str = r#"import json, pathlib, sys
weak = pathlib.Path(__file__).with_name("weak").exists()
cases = [
  {"id": "clean", "expect": "passes", "observed": "pass", "ok": True},
  {"id": "planted", "expect": "cue fails", "observed": "pass" if weak else "fail", "ok": True},
]
print(json.dumps({"format": "intent-cases/1", "cases": cases}))
"#;

fn lock() -> String {
    serde_json::to_string_pretty(&json!({
        "format": "intent-lock/1", "tool": "checker", "implements": ["vqa.literal-diff"],
        "origin": {"at": "2026-10-28", "cases_sha256": "x"},
        "cases": {
            "clean": {"expect": "passes", "observed": "pass", "ok": true},
            "planted": {"expect": "cue fails", "observed": "fail", "ok": true}
        },
        "amendments": [{"n": 1, "at": "2026-10-28", "why": "origin", "changes": []}]
    }))
    .unwrap()
}

/// A git workspace on `main` with a committed tool and its lock.
fn bench() -> (tempfile::TempDir, PathBuf, Runs) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    copy(&repo().join("corpus/t2/design-system-designer"), &root);
    let tools = root.join("tools");
    fs::create_dir_all(&tools).unwrap();
    fs::write(tools.join("checker.py"), TOOL).unwrap();
    fs::write(
        tools.join("checker.tool.json"),
        serde_json::to_string_pretty(&json!({
            "id": "n-0abc1def", "name": "checker", "language": "python", "entry": "checker.py",
            "safety": "read-only", "network": false, "implements": ["vqa.literal-diff"],
            "run": {"intent": ["cases"]}, "output": "exit-code"
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(tools.join("intent.lock.json"), lock()).unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "base"]);
    let runs = Runs::at(&dir.path().join("runs"));
    (dir, root, runs)
}

fn status(root: &Path, runs: &Runs) -> intent::ToolIntent {
    let ws = open(root);
    intent::record(&ws, runs, false)
        .unwrap()
        .into_iter()
        .find(|t| t.tool == "checker")
        .unwrap()
}

#[test]
fn a_merged_tool_whose_lock_holds_is_trusted_without_asking() {
    let (_dir, root, runs) = bench();
    assert_eq!(status(&root, &runs).status, "holds");
    let ws = open(&root);
    let found = intent::record(&ws, &runs, true).unwrap();
    let mine = found.iter().find(|t| t.tool == "checker").unwrap();
    let approvals = Approvals::load(&runs.dir);
    assert!(approvals.trusts("checker", &mine.hash));
    assert!(approvals.tools.is_empty(), "no person's trust was written");
    assert!(
        gate::workspace_checks(&ws, &approvals)
            .iter()
            .any(|(n, _, _, t)| n == "checker" && *t)
    );
}

#[test]
fn an_edit_that_isnt_merged_stays_with_a_person() {
    let (_dir, root, runs) = bench();
    fs::write(root.join("tools/notes.txt"), "an agent's edit").unwrap();
    let s = status(&root, &runs);
    assert_eq!(s.status, "not-merged", "{s:?}");
    fs::remove_file(root.join("tools/notes.txt")).unwrap();
    fs::write(root.join("tools/checker.py"), format!("{TOOL}\n# tuned\n")).unwrap();
    assert_eq!(status(&root, &runs).status, "not-merged");
}

#[test]
fn a_merged_change_that_weakens_a_case_is_not_trusted() {
    let (_dir, root, runs) = bench();
    fs::write(root.join("tools/weak"), "").unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "weaken"]);
    let s = status(&root, &runs);
    assert_eq!(s.status, "differs", "{s:?}");
    assert!(s.notes.iter().any(|n| n.contains("planted")), "{s:?}");
    intent::record(&open(&root), &runs, true).unwrap();
    assert!(!Approvals::load(&runs.dir).trusts("checker", &s.hash));
}

#[test]
fn a_tool_without_an_intent_run_or_lock_says_why() {
    let (_dir, root, runs) = bench();
    fs::remove_file(root.join("tools/intent.lock.json")).unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "no lock"]);
    assert_eq!(status(&root, &runs).status, "no-lock");
}

#[test]
fn revoking_withdraws_a_merge_given_trust_too() {
    let (_dir, root, runs) = bench();
    intent::record(&open(&root), &runs, true).unwrap();
    assert!(gate::revoke_tool(&runs, "checker").unwrap() > 0);
    let ws = open(&root);
    assert!(
        gate::workspace_checks(&ws, &Approvals::load(&runs.dir))
            .iter()
            .any(|(n, _, _, t)| n == "checker" && !*t)
    );
}

#[test]
fn checkers_sharing_a_folder_lock_apart_and_hash_only_their_listed_files() {
    let (_dir, root, runs) = bench();
    let tools = root.join("tools");
    // A second checker in the same folder, listing its own files, as 09-tools' checkers do.
    fs::write(tools.join("other.py"), TOOL).unwrap();
    fs::write(tools.join("other-cases.txt"), "its cases").unwrap();
    fs::write(
        tools.join("other.tool.json"),
        serde_json::to_string_pretty(&json!({
            "id": "n-0abc1dee", "name": "other", "language": "python", "entry": "other.py",
            "safety": "read-only", "network": false, "implements": ["vqa.planted-defect"],
            "files": ["other-cases.txt", "other.intent.lock.json"],
            "run": {"intent": ["cases"]}, "output": "exit-code"
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        tools.join("other.intent.lock.json"),
        lock()
            .replace("checker", "other")
            .replace("vqa.literal-diff", "vqa.planted-defect"),
    )
    .unwrap();
    // The first checker's lock moves to its own name once the folder is shared.
    fs::rename(
        tools.join("intent.lock.json"),
        tools.join("checker.intent.lock.json"),
    )
    .unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "two checkers"]);

    let ws = open(&root);
    let other = ws
        .tools()
        .iter()
        .find(|t| t.manifest.name == "other")
        .unwrap();
    let checker = ws
        .tools()
        .iter()
        .find(|t| t.manifest.name == "checker")
        .unwrap();
    assert_eq!(
        intent::lock_path(&root, other),
        Path::new("tools/other.intent.lock.json")
    );
    assert_eq!(
        intent::lock_path(&root, checker),
        Path::new("tools/checker.intent.lock.json")
    );
    assert_eq!(
        gate::tool_file_list(&root, other),
        vec![
            "tools/other-cases.txt",
            "tools/other.intent.lock.json",
            "tools/other.py",
            "tools/other.tool.json"
        ]
    );
    let before = gate::tool_hash(&root, other);
    for name in ["checker", "other"] {
        let s = intent::record(&ws, &runs, false)
            .unwrap()
            .into_iter()
            .find(|t| t.tool == name)
            .unwrap();
        assert_eq!(s.status, "holds", "{s:?}");
    }

    // An uncommitted file beside them blocks only the checker that hashes its whole folder.
    fs::write(tools.join("scratch.py"), "print('local')").unwrap();
    let ws = open(&root);
    let other = ws
        .tools()
        .iter()
        .find(|t| t.manifest.name == "other")
        .unwrap();
    assert_eq!(gate::tool_hash(&root, other), before);
    let found = intent::record(&ws, &runs, false).unwrap();
    let by = |n: &str| found.iter().find(|t| t.tool == n).unwrap().status.clone();
    assert_eq!(by("other"), "holds");
    assert_eq!(by("checker"), "not-merged");
}

#[test]
fn a_manifest_that_doesnt_load_is_named_with_why_not_dropped() {
    let (_dir, root, _runs) = bench();
    let mf = root.join("tools/checker.tool.json");
    let mut m: serde_json::Value = serde_json::from_str(&fs::read_to_string(&mf).unwrap()).unwrap();
    m["a_field_this_sy_doesnt_know"] = json!(true);
    fs::write(&mf, m.to_string()).unwrap();
    let ws = open(&root);
    assert!(ws.tools().iter().all(|t| t.manifest.name != "checker"));
    let problems = ws.tool_problems();
    assert!(
        problems
            .iter()
            .any(|(p, why)| p == "tools/checker.tool.json"
                && why.contains("a_field_this_sy_doesnt_know")),
        "{problems:?}"
    );
}
