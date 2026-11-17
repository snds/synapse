//! Stage L item L4.2: a harness's diagram is derived from its files, with a layout no one draws by
//! hand (X11). Every library harness is drawn on every T2 workspace; Sean's workspace runs with
//! `SY_T1C_ROOT=<workspace> cargo test -p sy-harness --test graph -- --nocapture`, and its own
//! `harnesses/*.json` are drawn too.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use sy_harness::graph::{COLLAPSE_AT, EdgeKind, Graph, NodeKind, SELF_CHECK, Supply, WORK, graph};
use sy_harness::resolve::State;
use sy_harness::{Harness, Workspace, plan};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn open(root: &Path) -> Workspace {
    let dialect = sy_plan::dialect::detect(root).dialect;
    let layout = sy_plan::dialect::layout(&dialect).unwrap();
    Workspace::open(root, layout).unwrap()
}

fn library() -> Vec<Harness> {
    sy_harness::library::harnesses().unwrap()
}

fn none(_: &str) -> Option<String> {
    None
}

/// The ten T2 workspaces, and Sean's when it's named.
fn workspaces() -> Vec<(String, PathBuf)> {
    let t2 = repo().join("corpus/t2");
    let mut v: Vec<(String, PathBuf)> = fs::read_dir(&t2)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    v.sort();
    if let Some(t1c) = std::env::var_os("SY_T1C_ROOT") {
        v.push(("t1c".to_owned(), PathBuf::from(t1c)));
    }
    v
}

/// The library's harnesses, plus the workspace's own `harnesses/*.json`.
fn harnesses_in(root: &Path) -> Vec<Harness> {
    let mut v = library();
    if let Ok(dir) = fs::read_dir(root.join("harnesses")) {
        let mut files: Vec<PathBuf> = dir
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        for f in files {
            let h = Harness::parse(&fs::read_to_string(&f).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            v.retain(|l| l.id != h.id);
            v.push(h);
        }
    }
    v
}

/// What X11 asks of a drawn graph: every node placed, no overlaps, every edge joins real ports of
/// its kind and runs right or down, nothing floats free.
fn assert_draws(g: &Graph, at: &str) {
    let ids: BTreeSet<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids.len(), g.nodes.len(), "{at}: node ids are unique");
    for (i, a) in g.nodes.iter().enumerate() {
        let p = a.place;
        assert!(
            p.x + p.width <= g.width && p.y + p.height <= g.height,
            "{at}: {} is inside the canvas",
            a.id
        );
        for b in &g.nodes[i + 1..] {
            let q = b.place;
            let apart = p.x + p.width <= q.x
                || q.x + q.width <= p.x
                || p.y + p.height <= q.y
                || q.y + q.height <= p.y;
            assert!(apart, "{at}: {} and {} overlap", a.id, b.id);
            assert!(
                (p.column, p.row) != (q.column, q.row),
                "{at}: {} and {} share a slot",
                a.id,
                b.id
            );
        }
    }
    let mut touched = BTreeSet::new();
    for e in &g.edges {
        let from = g.node(&e.from).unwrap_or_else(|| panic!("{at}: {}", e.id));
        let to = g.node(&e.to).unwrap_or_else(|| panic!("{at}: {}", e.id));
        let out = from.outputs.iter().find(|p| p.id == e.from_port);
        let inp = to.inputs.iter().find(|p| p.id == e.to_port);
        assert_eq!(out.map(|p| p.kind), Some(e.kind), "{at}: {} out port", e.id);
        assert_eq!(inp.map(|p| p.kind), Some(e.kind), "{at}: {} in port", e.id);
        let (a, b) = (from.place, to.place);
        assert!(
            a.column < b.column || (a.column == b.column && a.y < b.y),
            "{at}: {} runs right or down",
            e.id
        );
        touched.insert(e.from.as_str());
        touched.insert(e.to.as_str());
    }
    for n in &g.nodes {
        assert!(
            touched.contains(n.id.as_str()),
            "{at}: {} has an edge",
            n.id
        );
    }
    for gr in &g.groups {
        for m in &gr.members {
            assert_eq!(
                g.node(m).and_then(|n| n.group.as_deref()),
                Some(gr.id.as_str()),
                "{at}: {m} is in {}",
                gr.id
            );
        }
    }
}

#[test]
fn x11_every_harness_draws_on_every_workspace_with_no_hand_layout() {
    for (name, root) in workspaces() {
        let ws = open(&root);
        let hs = harnesses_in(&root);
        let mut drawn = 0;
        for h in &hs {
            let at = format!("{name}/{}", h.id);
            let g = graph(h, &ws, &none);
            assert_draws(&g, &at);
            // The same files give the same graph, byte for byte.
            let again = graph(h, &ws, &none);
            assert_eq!(
                serde_json::to_string(&g).unwrap(),
                serde_json::to_string(&again).unwrap(),
                "{at}: deterministic"
            );
            // Its nodes are the harness's: every gate, every file it loads or reads, every gap.
            let p = plan(h, &ws, "");
            let gates: Vec<String> = sy_harness::catalog::gates(h)
                .into_iter()
                .map(|l| format!("gate:{}", l.id))
                .collect();
            let drawn_gates: Vec<String> = g
                .nodes
                .iter()
                .filter(|n| n.kind == NodeKind::Gate)
                .map(|n| n.id.clone())
                .collect();
            assert_eq!(drawn_gates, gates, "{at}: gates in the harness's order");
            let mut files: BTreeSet<String> = p.load_set.iter().cloned().collect();
            let mut gaps = 0;
            for c in &p.resolution.criteria {
                for b in &c.supply {
                    match b.state {
                        State::Resolved => files.extend(b.paths.iter().cloned()),
                        _ => gaps += 1,
                    }
                }
            }
            let drawn_files: BTreeSet<String> = g
                .nodes
                .iter()
                .filter(|n| n.kind == NodeKind::Read)
                .filter_map(|n| n.path.clone())
                .collect();
            assert_eq!(drawn_files, files, "{at}: reads");
            let needs = g
                .nodes
                .iter()
                .filter(|n| n.kind == NodeKind::Read && n.supply != Supply::Ready)
                .count();
            assert!(needs <= gaps, "{at}: needs come from bindings");
            assert!(gaps == 0 || needs > 0, "{at}: gaps are drawn");
            // The load set reads in its own order, foundations first.
            let loaded: Vec<String> = g
                .nodes
                .iter()
                .filter(|n| n.loaded)
                .filter_map(|n| n.path.clone())
                .collect();
            assert_eq!(loaded, p.load_set, "{at}: load order");
            let count = |k: NodeKind| g.nodes.iter().filter(|n| n.kind == k).count();
            println!(
                "  {at}: {} reads, {} gates, {} tools, {} edges, {}x{}",
                count(NodeKind::Read),
                count(NodeKind::Gate),
                count(NodeKind::Tool),
                g.edges.len(),
                g.width,
                g.height
            );
            drawn += 1;
        }
        println!("{name}: {drawn} harnesses drawn");
        assert_eq!(drawn, hs.len());
    }
}

#[test]
fn the_graph_reads_left_to_right_as_the_design_draws_it() {
    let root = repo().join("corpus/t2/design-system-designer");
    let ws = open(&root);
    let h = library()
        .into_iter()
        .find(|h| h.id == "design-system.component-spec")
        .unwrap();
    let g = graph(&h, &ws, &none);
    let work = g.node(WORK).unwrap();
    let check = g.node(SELF_CHECK).unwrap();
    assert_eq!(work.title, "Make the component spec");
    assert_eq!((work.place.column, check.place.column), (1, 1));
    assert!(
        work.place.y < check.place.y,
        "the work sits above the self-check"
    );
    for n in &g.nodes {
        let col = match n.kind {
            NodeKind::Read => 0,
            NodeKind::Step => 1,
            NodeKind::Gate | NodeKind::Tool => 2,
        };
        assert_eq!(n.place.column, col, "{}", n.id);
        assert_eq!((n.place.width, n.place.height), (208, 62));
    }
    let last_gate = g
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Gate)
        .map(|n| n.place.y)
        .max()
        .unwrap();
    assert!(
        g.nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Tool)
            .all(|n| n.place.y > last_gate),
        "tools sit under the gates"
    );
    // Typed edges: context into steps, check into gates, tool out of gates.
    for e in &g.edges {
        let (from, to) = (g.node(&e.from).unwrap(), g.node(&e.to).unwrap());
        let want = match (from.kind, to.kind) {
            (NodeKind::Read | NodeKind::Step, NodeKind::Step) => EdgeKind::Context,
            (NodeKind::Step, NodeKind::Gate) => EdgeKind::Check,
            (NodeKind::Gate, NodeKind::Tool) => EdgeKind::Tool,
            other => panic!("no such edge: {other:?}"),
        };
        assert_eq!(e.kind, want, "{}", e.id);
    }
    assert!(g.edges.iter().any(|e| e.from == WORK && e.to == SELF_CHECK));
    // A must-not is a gate; a should isn't.
    let should = h
        .criteria
        .iter()
        .find(|c| c.level == sy_harness::Level::Should)
        .unwrap();
    assert!(g.node(&format!("gate:{}", should.id)).is_none());
    assert!(g.node(SELF_CHECK).unwrap().criteria.contains(&should.id));
    // A measured check this app has is a built-in tool; one it lacks is drawn missing.
    let tools: Vec<_> = g
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Tool)
        .collect();
    assert!(
        tools
            .iter()
            .any(|t| t.role == "built-in" && t.supply == Supply::Ready)
    );
    assert!(
        tools
            .iter()
            .any(|t| t.role == "none" && t.supply == Supply::Missing)
    );
}

#[test]
fn an_unrelated_file_moves_nothing() {
    let src = repo().join("corpus/t2/researcher");
    let tmp = tempfile::tempdir().unwrap();
    copy(&src, tmp.path());
    let before: Vec<Graph> = library()
        .iter()
        .map(|h| graph(h, &open(tmp.path()), &none))
        .collect();
    fs::write(
        tmp.path().join("scratch-note.md"),
        "# Scratch\n\nNothing here.\n",
    )
    .unwrap();
    let ws = open(tmp.path());
    for (h, b) in library().iter().zip(&before) {
        assert_eq!(&graph(h, &ws, &none), b, "{}", h.id);
    }
}

#[test]
fn a_large_harness_collapses_into_groups() {
    let root = repo().join("corpus/t2/design-system-designer");
    let ws = open(&root);
    let base = library().into_iter().find(|h| h.id == "ui.screen").unwrap();
    let mut v = serde_json::to_value(&base).unwrap();
    let first = v["criteria"][0].clone();
    let crit = v["criteria"].as_array_mut().unwrap();
    for i in 0..COLLAPSE_AT {
        let mut c = first.clone();
        c["id"] = json!(format!("c{}", 50 + i));
        crit.push(c);
    }
    let h: Harness = Harness::parse(&v.to_string()).unwrap();
    let g = graph(&h, &ws, &none);
    assert_draws(&g, "large");
    let gates = g.nodes.iter().filter(|n| n.kind == NodeKind::Gate).count();
    assert!(gates > COLLAPSE_AT);
    let measured = g
        .groups
        .iter()
        .find(|gr| gr.id == "group:gate:measured")
        .unwrap();
    assert!(measured.collapsed && measured.members.len() > 1);
    // Small harnesses start open.
    let small = graph(&base, &ws, &none);
    assert!(
        small
            .groups
            .iter()
            .filter(|gr| gr.kind == NodeKind::Gate)
            .all(|gr| !gr.collapsed)
    );
}

#[test]
fn reads_carry_where_they_come_from() {
    let root = repo().join("corpus/t2/design-system-designer");
    let ws = open(&root);
    let h = library().into_iter().find(|h| h.id == "ui.screen").unwrap();
    let g = graph(&h, &ws, &|p: &str| {
        p.contains("skill").then(|| "team-skills".to_owned())
    });
    for n in g
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Read && n.path.is_some())
    {
        let want = if n.path.as_ref().unwrap().contains("skill") {
            "team-skills"
        } else {
            "workspace"
        };
        assert_eq!(n.from.as_deref(), Some(want), "{}", n.id);
    }
}

fn copy(from: &Path, to: &Path) {
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}
