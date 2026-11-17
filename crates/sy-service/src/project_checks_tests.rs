//! L3.9 through the service: `project_checks` returns each project's findings with its asks beside
//! them, `project_work` carries the same asks in working order, an ask closes once its finding
//! clears, the owner's own asks file stands in for one, and nothing writes the workspace.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sy_index::Index;

use crate::api::{Session, Shared, handle_line};

const LAYOUT: &str = r#"{
  "name": "test",
  "layout": [
    {"match": "AGENTS.md", "type": "workspace", "subtype": "contract"},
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

const NO_NEXT: &str = "07-projects/02-no-next/SESSION-STATE.md";

/// One clean project, one whose baton has no Next action, one with no baton. The service keeps
/// its proposals (and so the asks' record) in `data`, outside the workspace.
fn setup() -> (tempfile::TempDir, tempfile::TempDir, Shared, Session) {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "AGENTS.md", "# Contract\n");
    write(r, "07-projects/01-good/README.md", &readme("n-4444aaaa"));
    write(
        r,
        "07-projects/01-good/SESSION-STATE.md",
        &baton("- **Next action**: ship it.\n"),
    );
    write(r, "07-projects/02-no-next/README.md", &readme("n-4444aaab"));
    write(r, NO_NEXT, &baton(""));
    write(
        r,
        "07-projects/03-no-baton/README.md",
        &readme("n-4444aaac"),
    );
    let layout = sy_model::layout::Layout::from_json(LAYOUT).unwrap();
    let mut ix = Index::open_in_memory(r, layout).unwrap();
    ix.refresh().unwrap();
    let data = tempfile::tempdir().unwrap();
    let shared = Shared::with_store(
        Arc::new(Mutex::new(ix)),
        sy_write::store::Store::at(&data.path().join("x.proposals")),
    );
    let mut s = Session::default();
    call(&shared, &mut s, "hello", json!({"api": 1}));
    (ws, data, shared, s)
}

fn call(shared: &Shared, s: &mut Session, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let out: Value = serde_json::from_str(&handle_line(shared, s, &line).unwrap()).unwrap();
    assert!(out.get("error").is_none(), "{method}: {out}");
    out["result"].clone()
}

fn project<'a>(r: &'a Value, folder: &str) -> &'a Value {
    r["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["project"]["folder"] == folder)
        .unwrap_or_else(|| panic!("no {folder} in {r}"))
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

#[test]
fn project_checks_puts_each_projects_asks_beside_its_findings() {
    let (_ws, data, shared, mut s) = setup();
    let r = call(&shared, &mut s, "project_checks", json!({}));
    assert_eq!(r["closed"], json!([]));

    let good = project(&r, "07-projects/01-good");
    // Its only finding is the workspace's pending migration (D88), which no owner settles.
    assert!(
        good["project"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["issue"]["summary"]
                .as_str()
                .unwrap()
                .starts_with("Migration pending:"))
    );
    assert_eq!(good["asks"], json!([]));

    let no_next = project(&r, "07-projects/02-no-next");
    let asks = no_next["asks"].as_array().unwrap();
    assert_eq!(asks.len(), 1);
    let a = &asks[0];
    assert_eq!(a["check"], "projects.next-action");
    assert_eq!(a["kind"], "do");
    assert_eq!(a["delivery"], "live");
    assert_eq!(a["baton"], NO_NEXT);
    assert!(a["id"].as_str().unwrap().starts_with("chk-"));
    assert_eq!(a["age_days"], 0);
    assert!(a["rule"].as_str().unwrap().starts_with("layout:"));
    // Every finding the owner has to settle has its ask, and only those.
    let owner: Vec<&Value> = no_next["project"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            f["route"] == "ask"
                && !f["issue"]["summary"]
                    .as_str()
                    .unwrap()
                    .starts_with("Migration pending:")
        })
        .collect();
    assert_eq!(owner.len(), asks.len());

    let no_baton = project(&r, "07-projects/03-no-baton");
    assert_eq!(no_baton["asks"][0]["check"], "projects.baton");

    // The record of first-seen dates lives beside the proposals, on this device.
    assert!(data.path().join("x.project-asks.json").exists());
}

#[test]
fn an_ask_closes_when_its_finding_clears() {
    let (ws, _data, shared, mut s) = setup();
    let first = call(&shared, &mut s, "project_checks", json!({}));
    let id = project(&first, "07-projects/02-no-next")["asks"][0]["id"].clone();

    // The owner (or their agent) writes the Next action; Synapse didn't.
    write(
        ws.path(),
        NO_NEXT,
        &baton("- **Next action**: do the thing.\n"),
    );
    shared.index.lock().unwrap().refresh().unwrap();
    let after = call(&shared, &mut s, "project_checks", json!({}));
    assert_eq!(project(&after, "07-projects/02-no-next")["asks"], json!([]));
    let closed = after["closed"].as_array().unwrap();
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0]["id"], id);
    assert_eq!(closed[0]["folder"], "07-projects/02-no-next");
    // The other project's ask is untouched.
    assert_eq!(
        project(&after, "07-projects/03-no-baton")["asks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // Closed once: the next look reports nothing new.
    let again = call(&shared, &mut s, "project_checks", json!({}));
    assert_eq!(again["closed"], json!([]));
}

#[test]
fn the_owners_asks_file_stands_in_for_the_ask() {
    let (ws, _data, shared, mut s) = setup();
    let first = call(&shared, &mut s, "project_checks", json!({}));
    let id = project(&first, "07-projects/02-no-next")["asks"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    // The owner dropped it in their own file: it's set aside.
    write(
        ws.path(),
        "07-projects/02-no-next/asks.md",
        &format!(
            "# Asks\n\n- [ ] Write the Next action <a name=\"{id}\"></a>\n  <!-- sy:ask id={id} kind=do who=sean since=2026-11-01 status=dropped answered=2026-11-02 reason=\"Parked project.\" by=sean -->\n"
        ),
    );
    let after = call(&shared, &mut s, "project_checks", json!({}));
    let p = project(&after, "07-projects/02-no-next");
    assert_eq!(p["asks"], json!([]));
    assert_eq!(p["filed"]["asks"][0]["id"], id.as_str());
    // Still a finding: the checks report it as they always do.
    assert!(
        p["project"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["issue"]["check"] == "projects.next-action")
    );
}

#[test]
fn project_work_lists_its_finding_asks_in_working_order() {
    let (_ws, _data, shared, mut s) = setup();
    let w = call(&shared, &mut s, "project_work", json!({"path": NO_NEXT}));
    let checks = w["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0]["check"], "projects.next-action");
    // Only this project's: the project with no baton isn't here.
    assert!(
        checks
            .iter()
            .all(|c| c["folder"] == "07-projects/02-no-next")
    );
    // The checklist's order holds it as a `check` row, at the end (it blocks nothing).
    assert_eq!(w["tracker"]["kind"], "checklist");
    let order = w["order"].as_array().expect("the checklist's order");
    let last = order.last().unwrap();
    assert_eq!(last["kind"], "check");
    assert_eq!(last["id"], checks[0]["id"]);
    assert_eq!(last["above"], Value::Null);
}

/// Plan 18 T2: Synapse never acts on project content. Looking at checks and asks, closing one,
/// and reading a project's work leave every workspace byte as it was.
#[test]
fn t2_project_asks_never_write_the_workspace() {
    let (ws, _data, shared, mut s) = setup();
    let before = tree(ws.path());
    call(&shared, &mut s, "project_checks", json!({}));
    call(&shared, &mut s, "project_work", json!({"path": NO_NEXT}));
    call(&shared, &mut s, "project_checks", json!({}));
    assert_eq!(tree(ws.path()), before);
}
