//! Workspace tools as checks (item 8's workspace half, D143): a check id with no built-in binds to
//! a workspace tool whose manifest implements it, but only once a person trusted that tool at its
//! current hash; an edit to the tool is a different tool.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sy_harness::Workspace;
use sy_harness::gate::{self, Approvals, Gate, Runs};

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

const SCRIPT: &str = "import sys, pathlib\nv = pathlib.Path(sys.argv[2], 'verdict.txt').read_text().strip()\nprint('region 3 is off by 4 px' if v != 'pass' else 'all cues match')\nsys.exit(0 if v == 'pass' else 1)\n";

/// A copy of the design-system workspace with a tool that implements `vqa.literal-diff`.
fn bench() -> (tempfile::TempDir, PathBuf, PathBuf, Runs) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    copy(&repo().join("corpus/t2/design-system-designer"), &root);
    let tools = root.join("tools");
    fs::create_dir_all(&tools).unwrap();
    fs::write(tools.join("diff.py"), SCRIPT).unwrap();
    fs::write(
        tools.join("diff.tool.json"),
        serde_json::to_string_pretty(&json!({
            "id": "n-0abc1def", "name": "literal-diff", "language": "python", "entry": "diff.py",
            "safety": "read-only", "network": false, "implements": ["vqa.literal-diff"],
            "params": {"evidence": {"description": "the evidence folder", "required": true}},
            "run": {"vqa.literal-diff": ["check", "{evidence}", "{evidence}/verdict.txt"]},
            "output": "exit-code"
        }))
        .unwrap(),
    )
    .unwrap();
    let evidence = dir.path().join("evidence");
    fs::create_dir_all(&evidence).unwrap();
    let runs = Runs::at(&dir.path().join("runs"));
    (dir, root, evidence, runs)
}

fn c2(root: &Path, evidence: &Path, runs: &Runs) -> Value {
    let ws = open(root);
    let (h, _) = gate::harness_for(root, "visual-qa.literal").unwrap();
    let approvals = Approvals::load(&runs.dir);
    let o = gate::gate(
        &Gate {
            harness: &h,
            ws: &ws,
            task: "check the settings screen",
            intent: None,
            evidence,
            mode: "ship",
            run: None,
            escape: None,
            project: None,
            approvals: &approvals,
            now: "2026-10-23T10:00:00Z",
            dry: false,
        },
        runs,
    )
    .unwrap();
    o.verdict["criteria"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "c2")
        .unwrap()
        .clone()
}

#[test]
fn an_untrusted_tool_goes_to_a_person_a_trusted_one_decides_and_an_edit_needs_trust_again() {
    let (_dir, root, evidence, runs) = bench();
    let ws = open(&root);
    let listed = gate::workspace_checks(&ws, &Approvals::load(&runs.dir));
    assert!(
        listed
            .iter()
            .any(|(n, i, _, t)| n == "literal-diff" && i == &["vqa.literal-diff"] && !t),
        "{listed:?}"
    );

    let untrusted = c2(&root, &evidence, &runs);
    assert_eq!(untrusted["result"], "not-run");
    assert_eq!(untrusted["counted"], false);
    assert!(
        untrusted["note"].as_str().unwrap().contains("trust-tool"),
        "{untrusted}"
    );

    let hash = gate::trust_tool(&ws, &runs, "literal-diff").unwrap();
    // A file the run names isn't there: missing evidence, not a fail.
    let missing = c2(&root, &evidence, &runs);
    assert_eq!(missing["result"], "not-run", "{missing}");
    assert!(
        missing["note"]
            .as_str()
            .unwrap()
            .contains("missing evidence: verdict.txt")
    );

    fs::write(evidence.join("verdict.txt"), "pass").unwrap();
    let pass = c2(&root, &evidence, &runs);
    assert_eq!(
        (pass["result"].as_str(), pass["counted"].as_bool()),
        (Some("pass"), Some(true)),
        "{pass}"
    );
    assert_eq!(
        pass["check"]["hash"],
        hash.as_str(),
        "the verdict names the tool's hash"
    );

    fs::write(evidence.join("verdict.txt"), "fail").unwrap();
    let fail = c2(&root, &evidence, &runs);
    assert_eq!(fail["result"], "fail");
    assert!(
        fail["note"].as_str().unwrap().contains("off by 4 px"),
        "{fail}"
    );

    // An edit to the script is a different tool: back to a person until trusted again.
    fs::write(
        root.join("tools/diff.py"),
        SCRIPT.replace("sys.exit(0 if v == 'pass' else 1)", "sys.exit(0)"),
    )
    .unwrap();
    let edited = c2(&root, &evidence, &runs);
    assert_eq!(edited["result"], "not-run", "{edited}");
    assert!(
        edited["note"]
            .as_str()
            .unwrap()
            .contains("no one trusted it")
    );

    // Revoking sends its checks back to a person, even at a hash once trusted.
    fs::write(root.join("tools/diff.py"), SCRIPT).unwrap();
    let ws = open(&root);
    gate::trust_tool(&ws, &runs, "literal-diff").unwrap();
    assert_eq!(c2(&root, &evidence, &runs)["result"], "fail");
    assert_eq!(gate::revoke_tool(&runs, "literal-diff").unwrap(), 1);
    assert_eq!(c2(&root, &evidence, &runs)["result"], "not-run");
    assert_eq!(gate::revoke_tool(&runs, "literal-diff").unwrap(), 0);

    // Every file the tool can run is in its hash, not just the entry: a helper module beside it
    // untrusts it; a Markdown note doesn't.
    let ws = open(&root);
    gate::trust_tool(&ws, &runs, "literal-diff").unwrap();
    assert_eq!(c2(&root, &evidence, &runs)["result"], "fail");
    fs::write(root.join("tools/README.md"), "notes\n").unwrap();
    assert_eq!(
        c2(&root, &evidence, &runs)["result"],
        "fail",
        "a note leaves it trusted"
    );
    fs::create_dir_all(root.join("tools/scripts")).unwrap();
    fs::write(root.join("tools/scripts/helper.py"), "X = 1\n").unwrap();
    let helper = c2(&root, &evidence, &runs);
    assert_eq!(
        helper["result"], "not-run",
        "a new helper module untrusts it: {helper}"
    );
}
