//! Exit test X3 (Stage L item L1.5): on 20 planted requests, every write arrives as a proposal
//! with review context and an evaluator record.
//!
//! The requests are `corpus/x3/requests.json`, over the workspace in `corpus/x3/workspace/`:
//! corrections, a growth note, a combine, adopt-like and drift writes, retirements and a move, a
//! harness proposal, two Health issue fixes, an upstream update from the sources' listener, and
//! five attempted direct writes. For each one:
//!
//! - **Nothing is written** to the workspace by the request itself, whatever it is.
//! - **A write arrives as a proposal** with review context and an evaluator record the change
//!   ledger takes, carrying the origin the request's layer gives it (`sy_check::proposals`).
//! - **A refused request saves nothing.**
//!
//! Then every proposal is applied: each writes its change-ledger row in the same write, read by
//! the `change-effect` schema with its origin; the whole ledger passes `changes.ledger`; and undo
//! closes a row with a verdict, never an edit.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use sy_model::layout::Layout;
use sy_service::mcp::{Answer, Ask, Guard, Surface};
use sy_write::store::{Saved, Store};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/x3")
}

/// A person who says yes in the app (SY-05): retirements reach review.
struct Yes;

impl Guard for Yes {
    fn ask(&self, _: &Ask) -> Answer {
        Answer::Yes
    }
}

fn copy(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            std::fs::create_dir_all(&dst).unwrap();
            copy(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// Every file in the workspace and its bytes.
fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// A harness proposal for `harness`'s criterion with a new threshold, on a recorded run.
fn harness_proposal(root: &Path, runs: &Path, spec: &Value) -> Value {
    let id = spec["harness"].as_str().unwrap();
    let criterion = spec["criterion"].as_str().unwrap();
    let (h, _) = sy_harness::gate::harness_for(root, id).unwrap();
    let mut after = h
        .criteria
        .iter()
        .find(|c| c.id == criterion)
        .unwrap()
        .clone();
    if let sy_harness::Check::Measured { threshold, .. } = &mut after.check {
        *threshold = Some(spec["threshold"].clone());
    }
    let run: sy_harness::gate::RunRecord = serde_json::from_value(json!({
        "run": "run-x3-harness", "harness": id, "harness_hash": "", "task": "summarize the research"
    }))
    .unwrap();
    sy_harness::gate::Runs::at(runs).save(&run).unwrap();
    json!({
        "harness": id, "run": "run-x3-harness",
        "task": {"request": "summarize skeleton screen research"},
        "required": "A finding that quotes a participant in full where the wording is the evidence.",
        "friction": {"criterion": criterion, "note": "The participant's sentence is 16 words; trimming it changes its meaning."},
        "change": {"kind": "change", "criterion": criterion, "after": after},
        "proof": "The quote-length fixtures at the new limit."
    })
}

#[test]
fn x3_every_write_arrives_as_a_proposal_with_review_context_and_an_evaluator_record() {
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(corpus().join("requests.json")).unwrap())
            .unwrap();
    let requests = doc["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 20, "X3 plants 20 requests");

    let ws = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let root = ws.path();
    copy(&corpus().join("workspace"), root);
    let layout = Layout::from_json(&doc["layout"].to_string()).unwrap();
    let surface = Surface {
        root: root.to_path_buf(),
        layout: layout.clone(),
        db: data.path().join("ix.sqlite"),
        store: Store::at(&data.path().join("proposals")),
        runs: data.path().join("runs"),
        records: None,
        contract: "AGENTS.md".to_owned(),
        now: || "2026-11-16T10:00:00Z".to_owned(),
        guard: Box::new(Yes),
    };
    let store = &surface.store;

    let mut made: Vec<(String, Saved, String)> = Vec::new();
    let mut refused = 0;
    for r in requests {
        let id = r["id"].as_str().unwrap();
        let before = snapshot(root);
        let count = store.list().unwrap().len();
        let (text, failed) = if r["via"] == "listener" {
            // The listener's own path: its store wrapper and the service's meta (L2.3).
            let c = &r["change"];
            let path = c["path"].as_str().unwrap();
            let p = sy_write::Proposal {
                title: c["title"].as_str().unwrap().to_owned(),
                why: "team-notes changed it upstream".to_owned(),
                changes: vec![sy_write::Change::new(
                    path,
                    std::fs::read(root.join(path)).unwrap(),
                    c["text"].as_str().unwrap().as_bytes().to_vec(),
                )],
            };
            let meta = |p: &sy_write::Proposal| sy_service::listener::meta_for(root, &layout, p);
            let with = sy_source::listen::WithMeta { store, meta: &meta };
            match sy_source::listen::Proposals::save(&with, &p) {
                Ok(id) => (id, false),
                Err(e) => (e, true),
            }
        } else {
            let mut args = r["args"].clone();
            if let Some(spec) = r.get("harness_change") {
                args["harness"] = harness_proposal(root, &surface.runs, spec);
            }
            surface.call(r["tool"].as_str().unwrap(), &args, Some("x3-agent"))
        };
        assert_eq!(
            snapshot(root),
            before,
            "{id}: the request itself wrote nothing"
        );
        let list = store.list().unwrap();
        match r["expect"].as_str().unwrap() {
            "proposal" => {
                assert!(!failed, "{id} should arrive as a proposal: {text}");
                assert_eq!(list.len(), count + 1, "{id}: one proposal saved: {text}");
                let saved = list.last().unwrap().clone();
                let missing = sy_check::proposals::missing(&saved);
                assert!(missing.is_empty(), "{id}: {missing:?}");
                let origin = r["origin"].as_str().unwrap();
                assert_eq!(saved.record.as_ref().unwrap().origin, origin, "{id}");
                made.push((id.to_owned(), saved, origin.to_owned()));
            }
            _ => {
                assert!(failed, "{id} should be refused: {text}");
                assert_eq!(list.len(), count, "{id}: a refusal saves nothing");
                refused += 1;
            }
        }
    }
    assert_eq!((made.len(), refused), (15, 5));

    // Applied, each write brings its ledger row, with its origin.
    let schemas = sy_model::schema::Schemas::load().unwrap();
    let ledger = root.join(sy_write::ledger::LEDGER);
    for (id, saved, origin) in &mut made {
        let mut s = store.load(&saved.id).unwrap();
        let done = sy_service::reviewed::apply(root, &mut s, Duration::ZERO)
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        s.state = sy_write::store::State::Applied;
        s.written = done.written.iter().map(|c| c.path.clone()).collect();
        store.update(&s).unwrap();
        assert!(
            s.written.iter().any(|p| p == sy_write::ledger::LEDGER),
            "{id}"
        );
        let text = std::fs::read_to_string(&ledger).unwrap();
        let row = sy_check::proposals::ledger_row(&s, &text, &schemas)
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(row["origin"], origin.as_str(), "{id}");
        *saved = s;
    }
    let text = std::fs::read_to_string(&ledger).unwrap();
    assert_eq!(text.lines().count(), 15, "one row per write");
    assert!(sy_check::changes::problems(&text, &schemas).is_empty());

    // Undo puts the change back and closes its row; the ledger is only appended to.
    let (_, first, _) = &made[0];
    sy_service::reviewed::undo(root, first).unwrap();
    let after = std::fs::read_to_string(&ledger).unwrap();
    assert!(after.starts_with(&text));
    let last: Value = serde_json::from_str(after.lines().last().unwrap()).unwrap();
    assert_eq!(last["kind"], "verdict");
    assert_eq!(
        last["id"],
        first.record.as_ref().unwrap().ledger_id.as_deref().unwrap()
    );
    assert!(sy_check::changes::problems(&after, &schemas).is_empty());
    assert_eq!(
        std::fs::read_to_string(root.join("notes/plan.md")).unwrap(),
        "# Plan\n\nTidy the notes on Fridya.\n"
    );
}
