//! Stage H's H2 exit tests: every built-in check catches its planted defects with no false fires
//! (HE6); an edit outside review is refused and named (HE7); proposals are returned, flagged and
//! held (HE8); the retry cap, the escape hatch and a proposal filed in a failing run (HE9).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sy_harness::gate::{self, Approvals, Gate, Runs};
use sy_harness::model::Check;
use sy_harness::propose::{self, Edit, Filed, FiledTask, Friction, Outcome};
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

struct Bench {
    _dir: tempfile::TempDir,
    root: PathBuf,
    runs: Runs,
    evidence: PathBuf,
}

/// A copy of the researcher workspace, an empty run store, and a passing research evidence folder.
fn bench() -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    copy(&repo().join("corpus/t2/researcher"), &root);
    let evidence = dir.path().join("evidence");
    fs::create_dir_all(&evidence).unwrap();
    fs::write(
        evidence.join("finding.md"),
        "# Finding\n\nConfidence: medium\n\nSkeleton screens cut perceived wait in two lab studies [1][2].\n\n- As of 2026-09, most surveyed teams use them on lists [2].\n",
    )
    .unwrap();
    fs::write(
        evidence.join("sources.json"),
        json!({"sources": [
            {"id": "1", "title": "A lab study", "url": "https://example.org/a", "date": "2024-03"},
            {"id": "2", "title": "A survey", "url": "https://example.org/b", "date": "2026-09-14"}
        ]})
        .to_string(),
    )
    .unwrap();
    let runs = Runs::at(&dir.path().join("runs"));
    Bench {
        _dir: dir,
        root,
        runs,
        evidence,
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

fn run_gate(
    b: &Bench,
    h: &Harness,
    ws: &Workspace,
    run: Option<&str>,
    escape: Option<&str>,
) -> gate::Outcome {
    let approvals = Approvals::load(&b.runs.dir);
    gate::gate(
        &Gate {
            harness: h,
            ws,
            task: "summarize skeleton screen research",
            intent: None,
            evidence: &b.evidence,
            mode: "ship",
            run,
            escape,
            project: None,
            approvals: &approvals,
            now: "2026-10-23T10:00:00Z",
            dry: false,
        },
        &b.runs,
    )
    .unwrap()
}

fn result(o: &gate::Outcome) -> (&str, &str) {
    (
        o.verdict["result"].as_str().unwrap(),
        o.verdict
            .pointer("/blocked/reason")
            .and_then(Value::as_str)
            .unwrap_or(""),
    )
}

#[test]
fn he6_every_built_check_catches_its_planted_defects_and_none_fire_on_good_work() {
    let mut planted = 0;
    for c in sy_harness::checks::all() {
        assert!(c.self_test().is_empty(), "{:?}", c.self_test());
        planted += c.fixtures().iter().filter(|f| f.3 == "fail").count();
    }
    // Which measured checks the starters name are built, and which still go to a person.
    let mut unbuilt = Vec::new();
    for h in sy_harness::library::harnesses().unwrap() {
        for c in &h.criteria {
            if let Check::Measured { check, .. } = &c.check
                && sy_harness::checks::bind(check).is_none()
            {
                unbuilt.push(format!("{} {} {check}", h.id, c.id));
            }
        }
    }
    eprintln!(
        "{} built checks, {planted} planted defects; not built yet (a person decides): {unbuilt:?}",
        sy_harness::checks::all().len()
    );
}

#[test]
fn a_passing_run_passes_and_an_unchanged_retry_is_reused() {
    let b = bench();
    let ws = open(&b.root);
    let h = research();
    let o = run_gate(&b, &h, &ws, None, None);
    assert_eq!(result(&o), ("pass", ""), "{:#}", o.verdict);
    assert!(!o.blocks);
    let run = o.verdict["run"].as_str().unwrap().to_owned();
    // The advisory judge is shown, never counted; the unbound criterion likewise (D117, D119).
    let c5 = &o.verdict["criteria"][4];
    assert_eq!(
        (c5["class"].as_str(), c5["counted"].as_bool()),
        (Some("judged"), Some(false))
    );
    let again = run_gate(&b, &h, &ws, Some(&run), None);
    assert!(again.reused);
    assert_eq!(again.verdict, o.verdict);
    // Every measured verdict line carries the check's hash.
    assert!(
        o.verdict["criteria"][0]["check"]["hash"]
            .as_str()
            .unwrap()
            .len()
            == 64
    );
}

#[test]
fn he7_an_edit_outside_review_is_refused_and_the_verdict_names_the_hash() {
    let b = bench();
    let ws = open(&b.root);
    let mut h = research();
    // A threshold relaxed in place: 15 words → 40.
    for c in &mut h.criteria {
        if let Check::Measured { check, threshold } = &mut c.check
            && check == "research.quote-length"
        {
            *threshold = Some(json!(40));
        }
    }
    let o = run_gate(&b, &h, &ws, None, None);
    assert_eq!(result(&o), ("blocked", "harness-changed"));
    let note = o.verdict["blocked"]["note"].as_str().unwrap();
    assert!(
        note.contains(&h.hash()[..12]) && note.contains("outside review"),
        "{note}"
    );
    assert!(
        o.verdict["criteria"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["result"] == "not-run")
    );

    // The workspace's own copy: refused until an applied proposal records it.
    let own = b.root.join("harnesses");
    fs::create_dir_all(&own).unwrap();
    let mut v2 = research();
    v2.version = 2;
    fs::write(
        own.join("research.finding.json"),
        serde_json::to_string_pretty(&v2).unwrap(),
    )
    .unwrap();
    let (found, from) = gate::harness_for(&b.root, "research.finding").unwrap();
    assert_eq!(from, "harnesses/research.finding.json");
    assert_eq!(result(&run_gate(&b, &found, &ws, None, None)).0, "blocked");
    propose::record_applied(
        &b.root,
        &b.runs,
        &["harnesses/research.finding.json".to_owned()],
        "p-test",
        "2026-10-23T10:00:00Z",
    )
    .unwrap();
    let ok = run_gate(&b, &found, &ws, None, None);
    assert_eq!(result(&ok), ("pass", ""), "{:#}", ok.verdict["blocked"]);

    // A harness that changes in the middle of a run.
    let first = run_gate(&b, &research(), &ws, None, None);
    let run = first.verdict["run"].as_str().unwrap().to_owned();
    let mid = run_gate(&b, &found, &ws, Some(&run), None);
    assert_eq!(result(&mid), ("blocked", "harness-changed"));
    assert!(
        mid.verdict["blocked"]["note"]
            .as_str()
            .unwrap()
            .contains("changed during")
    );
    // No one can decide it through: the criteria aren't the reviewed ones.
    let refused = gate::decide(
        &b.runs,
        &run,
        "c1",
        "pass",
        "owner",
        "2026-10-23T11:00:00Z",
        None,
    )
    .unwrap_err();
    assert!(refused.contains("isn't the reviewed one"), "{refused}");
}

fn fail_evidence(b: &Bench) {
    // A long quote breaks c4 (must-not, 15 words).
    let mut f = fs::read_to_string(b.evidence.join("finding.md")).unwrap();
    f.push_str("\nShe said “one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen” [2].\n");
    fs::write(b.evidence.join("finding.md"), f).unwrap();
}

#[test]
fn he9_the_retry_cap_the_escape_hatch_and_the_returned_reading() {
    let b = bench();
    let ws = open(&b.root);
    let h = research();
    fail_evidence(&b);
    let first = run_gate(&b, &h, &ws, None, None);
    assert_eq!(result(&first), ("fail", ""));
    assert!(first.blocks);
    let ret = first
        .returns
        .iter()
        .find(|r| r.criterion == "c4")
        .expect("c4 returned");
    assert!(ret.why[0].contains("16 words"), "{:?}", ret.why);
    let run = first.verdict["run"].as_str().unwrap().to_owned();
    // Each retry with changed evidence is a new attempt; the cap is 3 retries.
    let mut last = first;
    for i in 2..=4 {
        let mut f = fs::read_to_string(b.evidence.join("finding.md")).unwrap();
        f.push_str(&format!("\nTry {i} [1].\n"));
        fs::write(b.evidence.join("finding.md"), f).unwrap();
        last = run_gate(&b, &h, &ws, Some(&run), None);
        assert_eq!(last.verdict["attempt"], i);
    }
    assert_eq!(result(&last), ("blocked", "retry-cap"));
    // A capped run takes no more attempts, even with good evidence.
    let b2 = bench();
    fs::copy(
        b2.evidence.join("finding.md"),
        b.evidence.join("finding.md"),
    )
    .unwrap();
    let after = run_gate(&b, &h, &ws, Some(&run), None);
    assert!(after.reused);
    assert_eq!(result(&after), ("blocked", "retry-cap"));

    // The escape hatch.
    let esc = run_gate(
        &b2,
        &h,
        &open(&b2.root),
        None,
        Some("the sources disagree; I need a person"),
    );
    assert_eq!(result(&esc), ("blocked", "needs-person"));
    assert!(
        esc.verdict["blocked"]["note"]
            .as_str()
            .unwrap()
            .contains("sources disagree")
    );
}

fn filed(run: &str, quote_limit: u64) -> Filed {
    let h = research();
    let mut after = h.criteria.iter().find(|c| c.id == "c4").unwrap().clone();
    after.check = Check::Measured {
        check: "research.quote-length".to_owned(),
        threshold: Some(json!(quote_limit)),
    };
    Filed {
        harness: h.id.clone(),
        run: run.to_owned(),
        task: FiledTask {
            request: "summarize skeleton screen research".to_owned(),
            intent: String::new(),
        },
        required: "A finding that quotes a participant in full where the wording is the evidence."
            .to_owned(),
        friction: Friction {
            criterion: "c4".to_owned(),
            note: "The participant's sentence is 16 words; trimming it changes its meaning."
                .to_owned(),
        },
        change: Edit {
            kind: "change".to_owned(),
            criterion: "c4".to_owned(),
            after: Some(after),
            reason: String::new(),
        },
        proof: "The quote-length fixtures at the new limit.".to_owned(),
        evidence_runs: Vec::new(),
        feedback: None,
    }
}

/// D157: feedback is sorted before it becomes a proposal.
#[test]
fn feedback_becomes_a_proposal_only_as_a_directive_the_owners_word_or_a_second_project() {
    use sy_harness::propose::{Feedback, missing};
    let h = research();
    let with = |kind: &str, projects: &[&str], owner_word: bool| {
        let mut f = filed("run-1", 30);
        f.feedback = Some(Feedback {
            kind: kind.to_owned(),
            quote: "Quotes should stay whole when the wording is the evidence.".to_owned(),
            projects: projects.iter().map(|p| (*p).to_owned()).collect(),
            owner_word,
        });
        missing(&f, &h)
    };
    assert!(with("directive", &[], false).is_empty());
    assert!(
        !with("preference", &["legion"], false).is_empty(),
        "one project"
    );
    assert!(with("preference", &["legion", "unicron"], false).is_empty());
    assert!(
        with("preference", &["legion"], true).is_empty(),
        "the owner's word"
    );
    for kind in ["context", "question", "not-a-change", "whim"] {
        assert!(!with(kind, &[], false).is_empty(), "{kind}");
    }
    let mut f = filed("run-1", 30);
    f.feedback = Some(Feedback {
        kind: "directive".to_owned(),
        ..Default::default()
    });
    assert!(missing(&f, &h).iter().any(|m| m.contains("quote")));
}

#[test]
fn he8_proposals_are_returned_flagged_and_held_and_he9_the_run_still_fails() {
    let b = bench();
    let ws = open(&b.root);
    let h = research();
    fail_evidence(&b);
    let failed = run_gate(&b, &h, &ws, None, None);
    let run = failed.verdict["run"].as_str().unwrap().to_owned();

    // Missing fields come back before reaching anyone.
    let mut bad = filed(&run, 20);
    bad.required.clear();
    bad.proof.clear();
    let returned =
        propose::propose(&bad, &h, &ws, &b.root, &b.runs, "2026-10-23T10:00:00Z").unwrap_err();
    assert!(
        returned.iter().any(|m| m.contains("required"))
            && returned.iter().any(|m| m.contains("proof")),
        "{returned:?}"
    );
    let mut retire = filed(&run, 20);
    retire.change.kind = "retire".to_owned();
    retire.change.after = None;
    let r =
        propose::propose(&retire, &h, &ws, &b.root, &b.runs, "2026-10-23T10:00:00Z").unwrap_err();
    assert!(r.iter().any(|m| m.contains("change.reason")), "{r:?}");

    // Relaxing the gate the proposer just failed: flagged, with the engine's own judgment.
    let Outcome::Queued {
        proposal,
        self_interest,
        flags,
        after,
        reach,
    } = propose::propose(
        &filed(&run, 20),
        &h,
        &ws,
        &b.root,
        &b.runs,
        "2026-10-23T10:00:00Z",
    )
    .unwrap()
    else {
        panic!("queued")
    };
    assert!(self_interest);
    assert!(
        flags[0].contains("needs evidence beyond that one run"),
        "{flags:?}"
    );
    assert!(proposal.title.starts_with('⚑'));
    assert_eq!(after.version, 2);
    assert_eq!(proposal.changes[0].path, "harnesses/research.finding.json");
    assert!(
        reach.roles.contains(&"ux-researcher".to_owned()),
        "{reach:?}"
    );
    // Tightening it isn't self-interest.
    let Outcome::Queued {
        self_interest: tight,
        ..
    } = propose::propose(
        &filed(&run, 10),
        &h,
        &ws,
        &b.root,
        &b.runs,
        "2026-10-23T10:00:00Z",
    )
    .unwrap()
    else {
        panic!("queued")
    };
    assert!(!tight);

    // The run keeps failing: a proposal never waives a gate.
    let mut rec = b.runs.load(&run).unwrap();
    rec.proposals.push("p-1".to_owned());
    b.runs.save(&rec).unwrap();
    assert_eq!(result(&run_gate(&b, &h, &ws, Some(&run), None)).0, "fail");

    // The per-day cap: five queued, the sixth held.
    for i in 0..5 {
        propose::log(&b.runs, &h.id, "2026-10-23", "queued", &format!("p-{i}")).unwrap();
    }
    assert!(matches!(
        propose::propose(
            &filed(&run, 20),
            &h,
            &ws,
            &b.root,
            &b.runs,
            "2026-10-23T11:00:00Z"
        )
        .unwrap(),
        Outcome::Held { .. }
    ));
}

#[test]
fn a_run_records_its_project_and_item_once_and_old_runs_read_without_them() {
    let b = bench();
    let ws = open(&b.root);
    let h = research();
    let home = sy_session::home::Belongs {
        project: "07-projects/26-synapse/SESSION-STATE.md".into(),
        item: Some("i-updater".into()),
    };
    let approvals = Approvals::load(&b.runs.dir);
    let g = |run: Option<&str>, project| {
        gate::gate(
            &Gate {
                harness: &h,
                ws: &ws,
                task: "summarize skeleton screen research",
                intent: None,
                evidence: &b.evidence,
                mode: "ship",
                run,
                escape: None,
                project,
                approvals: &approvals,
                now: "2026-10-23T10:00:00Z",
                dry: false,
            },
            &b.runs,
        )
        .unwrap()
    };
    let o = g(None, Some(&home));
    let run = o.verdict["run"].as_str().unwrap().to_owned();
    let r = b.runs.load(&run).unwrap();
    assert_eq!(r.project.as_deref(), Some(home.project.as_str()));
    assert_eq!(r.item.as_deref(), Some("i-updater"));
    // A retry from elsewhere keeps the project the run started with.
    let other = sy_session::home::Belongs {
        project: "07-projects/01-other/SESSION-STATE.md".into(),
        item: None,
    };
    g(Some(&run), Some(&other));
    assert_eq!(b.runs.load(&run).unwrap().project, r.project);
    // A run written before the field reads as having none, and writes none back.
    let old = r#"{"run":"run-0000000000000000","harness":"x","harness_hash":"h","task":"t"}"#;
    let rec: gate::RunRecord = serde_json::from_str(old).unwrap();
    assert_eq!((&rec.project, &rec.item), (&None, &None));
    assert!(!serde_json::to_string(&rec).unwrap().contains("project"));
}

#[test]
fn a_run_waits_on_a_person_only_for_undecided_must_criteria_it_can_still_count() {
    let rec = |reason: &str, criteria: Value, decided: &[&str]| {
        let mut r: gate::RunRecord = serde_json::from_value(serde_json::json!({
            "run": "run-0000000000000001", "harness": "x", "harness_hash": "h", "task": "t",
            "attempts": [{"attempt": 1, "key": "k", "verdict": {
                "result": "blocked", "blocked": {"reason": reason}, "criteria": criteria}}],
        }))
        .unwrap();
        for d in decided {
            r.decisions.insert(
                (*d).to_owned(),
                gate::Decision {
                    result: "pass".into(),
                    by: "sean".into(),
                    at: "now".into(),
                    note: None,
                },
            );
        }
        r
    };
    let criteria = serde_json::json!([
        {"id": "C1", "level": "must", "class": "person", "result": "not-run", "counted": true},
        {"id": "C2", "level": "should", "class": "person", "result": "not-run", "counted": true},
        {"id": "C3", "level": "must", "class": "measured", "result": "not-run", "counted": false},
        {"id": "C4", "level": "must", "class": "measured", "result": "pass", "counted": true},
        {"id": "C5", "level": "must-not", "class": "person", "result": "not-run", "counted": true},
    ]);
    assert_eq!(
        rec("needs-person", criteria.clone(), &[]).waiting_on_person(),
        ["C1", "C3", "C5"]
    );
    assert_eq!(
        rec("needs-person", criteria.clone(), &["C1"]).waiting_on_person(),
        ["C3", "C5"]
    );
    assert!(
        rec("harness-changed", criteria.clone(), &[])
            .waiting_on_person()
            .is_empty()
    );
    assert!(
        rec("retry-cap", criteria, &[])
            .waiting_on_person()
            .is_empty()
    );
    // Gated before the harness-changed reason: every criterion carries the refusal.
    let refused = serde_json::json!([{"id": "C1", "level": "must", "class": "person", "result": "not-run",
        "counted": true, "note": "not run: the harness isn't the reviewed one"}]);
    assert!(
        rec("needs-person", refused, &[])
            .waiting_on_person()
            .is_empty()
    );
}
