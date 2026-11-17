//! Stage L item L4.1: the service's `harness_catalog` reads every harness through the one index.
//! L4.2: `harness_graph` draws the copy the gate reads.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sy_index::Index;
use sy_model::layout::Layout;
use sy_service::api::{Shared, harness_catalog, harness_graph};

const LAYOUT: &str =
    r#"{"name": "t", "layout": [{"match": "**/*.md", "type": "note"}], "exclude": []}"#;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

#[test]
fn the_catalog_lists_the_library_and_the_workspaces_own_through_the_index() {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "notes/a.md", "# A\n");
    let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../harnesses/ui.screen.json");
    let mut h: Value = serde_json::from_str(&std::fs::read_to_string(lib).unwrap()).unwrap();
    h["id"] = json!("team.spec");
    h["title"] = json!("Spec review");
    write(r, "harnesses/team.spec.json", &h.to_string());
    write(r, "harnesses/broken.json", "{ nope");
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    ix.sync_items(None).unwrap();
    let shared = Shared::new(Arc::new(Mutex::new(ix)));
    let now = "2026-11-16T12:00:00Z".parse().unwrap();
    let c = harness_catalog(&shared, now).unwrap();
    let entries = c["entries"].as_array().unwrap();
    let library = sy_harness::library::harnesses().unwrap().len();
    assert_eq!(entries.len(), library + 2, "{c:#}");
    let ours = entries.iter().find(|e| e["id"] == "team.spec").unwrap();
    assert_eq!(ours["origin"]["kind"], "workspace");
    assert_eq!(ours["origin"]["path"], "harnesses/team.spec.json");
    assert_eq!(ours["used"], true);
    assert_eq!(ours["reviewed"], false);
    assert!(
        ours["surfaces"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["can_block"] == false)
    );
    let broken = entries.iter().find(|e| e["id"] == "broken").unwrap();
    assert!(broken["problem"].is_string());
    assert_eq!(c["sources"], 2);
    assert!(c["week"]["runs"].is_number());
}

#[test]
fn the_graph_draws_the_copy_the_gate_reads() {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "notes/a.md", "# A\n");
    let mut ix = Index::open_in_memory(r, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    let shared = Shared::new(Arc::new(Mutex::new(ix)));
    let g = harness_graph(&shared, "ui.screen").unwrap();
    assert_eq!(g["harness"], "ui.screen");
    let nodes = g["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["id"] == "step:self-check"));
    assert!(nodes.iter().all(|n| n["place"]["x"].is_number()));
    assert!(
        g["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "check")
    );
    assert!(harness_graph(&shared, "no.such").is_err());
}
