//! Directions (Stage L item L3.4): an item's ordered read path with a hash per step, read at L1
//! from summaries where it can; route files written through proposals; a moved file fails the
//! check at the next parse (X8).

use std::fs;
use std::path::Path;
use std::time::Duration;

use sy_direct::directions::routes::{self, FILE, Fault, RouteFile};
use sy_direct::directions::{self, Depth, Inputs};
use sy_direct::summaries;
use sy_index::{Dialects, FileRow, Index, IndexItem, ItemQuery};

const NOW: &str = "2026-11-16T10:00:00Z";
const LATER: &str = "2026-11-17T09:00:00Z";

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A layered workspace: a foundation, a hub and a spoke with a registry's load chains, a tool, a
/// project with a baton and a README, and a note.
fn workspace() -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(r, "AGENTS.md", "# Rules\n\nEvery write is a proposal.\n");
    write(
        r,
        "03-skills/skills.registry.json",
        r#"{"skills": {"base": {"tier": "foundation", "triggers": ["basics"]}, "design": {"tier": "hub", "triggers": ["design work"]}, "color": {"tier": "spoke", "triggers": ["dark-mode palette"]}}, "load_chains": {"design": ["base", "design"], "color": ["base", "design", "color"]}}"#,
    );
    let long = "Read every part of this before you start. ".repeat(60);
    write(
        r,
        "03-skills/base/SKILL.md",
        &format!(
            "---\nname: base\ndescription: The basics every skill builds on.\n---\n# Base\n\nStart here.\n\n{long}\n"
        ),
    );
    write(
        r,
        "03-skills/design/SKILL.md",
        &format!(
            "---\nname: design\ndescription: Design foundations: type, space, color.\n---\n# Design\n\nType, space and color.\n\n{long}\n"
        ),
    );
    write(
        r,
        "03-skills/color/SKILL.md",
        "---\nname: color\ndescription: Color for interfaces.\n---\n# Color\n\nContrast first.\n",
    );
    write(r, "03-skills/color/reference/ramps.md", "# Ramps\n");
    write(r, "06-context/CRITICAL_FACTS.md", "# Facts\n");
    write(
        r,
        "07-projects/01-app/SESSION-STATE.md",
        "# Baton\n\n## Live handoff\n\n- Next action: ship it.\n",
    );
    write(r, "07-projects/01-app/README.md", "# App\n\nThe app.\n");
    write(
        r,
        "08-knowledge/tokens.md",
        "# Tokens\n\nDesign tokens are named values.\n",
    );
    ws
}

struct Read {
    items: Vec<IndexItem>,
    files: Vec<FileRow>,
    paths: Vec<String>,
    router: sy_route::Router,
}

/// One parse: the index read and its items synced, as the live parser keeps them.
fn parse(root: &Path) -> Read {
    let (dialect, _) = Dialects::builtin().detect(root);
    let mut ix = Index::open_in_memory(root, dialect).unwrap();
    ix.refresh().unwrap();
    ix.sync_items(None).unwrap();
    Read {
        items: ix.items(&ItemQuery::default()).unwrap(),
        files: ix.files().unwrap(),
        paths: ix.paths().unwrap(),
        router: sy_route::Router::load(root),
    }
}

impl Read {
    fn inputs<'a>(&'a self, root: &'a Path) -> Inputs<'a> {
        Inputs {
            root,
            items: &self.items,
            files: &self.files,
            router: &self.router,
        }
    }
}

fn apply(root: &Path, p: &sy_write::Proposal) -> sy_write::Applied {
    sy_write::apply(root, p, Duration::ZERO).unwrap()
}

fn summarise(root: &Path) {
    let r = parse(root);
    let p = summaries::propose(root, &r.items, &r.paths, None, NOW)
        .unwrap()
        .unwrap();
    apply(root, &p);
}

fn route(root: &Path) {
    let r = parse(root);
    let p = routes::propose(r.inputs(root), &r.paths, None, NOW)
        .unwrap()
        .unwrap();
    apply(root, &p);
}

fn hash(root: &Path, rel: &str) -> String {
    sy_model::sources::content_hash(&root.join(rel)).unwrap()
}

#[test]
fn a_skill_follows_its_load_chain_foundations_first_each_step_hashed() {
    let ws = workspace();
    let root = ws.path();
    let r = parse(root);
    let d = directions::for_item(r.inputs(root), "color", NOW).unwrap();
    let dir = &d.direction;
    assert_eq!(dir.item.path, "03-skills/color");
    assert_eq!(dir.item.name.as_deref(), Some("color"));
    let paths: Vec<&str> = dir.steps.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "03-skills/base/SKILL.md",
            "03-skills/design/SKILL.md",
            "03-skills/color/SKILL.md"
        ],
        "with no summaries yet, every step is a whole file"
    );
    for s in &dir.steps {
        assert_eq!(s.hash, hash(root, &s.path));
        assert_eq!(s.depth, Depth::Full);
    }
    assert_eq!(dir.steps[0].why.as_deref(), Some("loads before it"));
    // The same answer by path, by SKILL.md, or with a trailing slash.
    for name in [
        "03-skills/color",
        "03-skills/color/SKILL.md",
        "03-skills/color/",
    ] {
        let again = directions::for_item(r.inputs(root), name, NOW).unwrap();
        assert_eq!(again.direction, *dir, "{name}");
    }
    assert!(directions::for_item(r.inputs(root), "nowhere.md", NOW).is_err());
}

#[test]
fn with_fresh_summaries_what_loads_before_is_read_at_l1_and_costs_fewer_tokens() {
    let ws = workspace();
    let root = ws.path();
    let r = parse(root);
    let full = directions::for_item(r.inputs(root), "color", NOW).unwrap();

    summarise(root);
    let r = parse(root);
    let d = directions::for_item(r.inputs(root), "color", NOW).unwrap();
    let steps = &d.direction.steps;
    assert_eq!(steps[0].path, "03-skills/base");
    assert_eq!(steps[0].depth, Depth::L1);
    assert_eq!(
        steps[0].hash,
        hash(root, "03-skills/base"),
        "an L1 step carries its item's hash, the summary's source_hash"
    );
    assert_eq!(steps[1].path, "03-skills/design");
    assert_eq!(steps[2].path, "03-skills/color/SKILL.md");
    assert_eq!(
        steps[2].depth,
        Depth::Full,
        "the skill itself is read whole"
    );
    assert!(
        d.summaries["03-skills/base"].contains("The basics every skill builds on."),
        "{:?}",
        d.summaries
    );
    assert!(
        d.direction.tokens() * 3 < full.direction.tokens(),
        "{} vs {}",
        d.direction.tokens(),
        full.direction.tokens()
    );

    // A stale summary isn't read: the step falls back to the whole file.
    write(root, "03-skills/base/SKILL.md", "# Base\n\nChanged.\n");
    let r = parse(root);
    let d = directions::for_item(r.inputs(root), "color", NOW).unwrap();
    assert_eq!(d.direction.steps[0].path, "03-skills/base/SKILL.md");
    assert_eq!(d.direction.steps[0].depth, Depth::Full);
}

#[test]
fn a_request_a_project_and_a_plain_file_each_get_a_path() {
    let ws = workspace();
    let root = ws.path();
    summarise(root);
    let r = parse(root);

    let q = directions::for_request(r.inputs(root), "a dark-mode palette please", NOW).unwrap();
    let got: Vec<(&str, Depth)> = q
        .direction
        .steps
        .iter()
        .map(|s| (s.path.as_str(), s.depth))
        .collect();
    assert_eq!(
        got,
        [
            ("03-skills/base", Depth::L1),
            ("03-skills/design", Depth::L1),
            ("03-skills/color/SKILL.md", Depth::Full)
        ]
    );
    assert!(directions::for_request(r.inputs(root), "zqxvplomb", NOW).is_err());

    let p = directions::for_item(r.inputs(root), "07-projects/01-app", NOW).unwrap();
    let paths: Vec<&str> = p.direction.steps.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "07-projects/01-app/SESSION-STATE.md",
            "07-projects/01-app/README.md"
        ],
        "the baton first"
    );
    assert_eq!(
        p.direction.item.kind,
        Some(sy_model::sources::ItemKind::Project)
    );

    let note = directions::for_item(r.inputs(root), "08-knowledge/tokens.md", NOW).unwrap();
    assert_eq!(note.direction.steps.len(), 1);
    let plain = directions::for_item(r.inputs(root), "AGENTS.md", NOW).unwrap();
    assert_eq!(plain.direction.steps[0].path, "AGENTS.md");
}

#[test]
fn route_files_are_one_per_folder_written_by_proposal_and_stable() {
    let ws = workspace();
    let root = ws.path();
    summarise(root);
    let r = parse(root);
    let p = routes::propose(r.inputs(root), &r.paths, None, NOW)
        .unwrap()
        .unwrap();
    let mut paths: Vec<&str> = p.changes.iter().map(|c| c.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        ["03-skills/_directions.json", "07-projects/_directions.json"],
        "skills and projects; never inside an item"
    );
    assert!(
        !root.join("03-skills").join(FILE).exists(),
        "a proposal writes nothing"
    );
    let applied = apply(root, &p);

    let file: RouteFile =
        serde_json::from_str(&fs::read_to_string(root.join("03-skills").join(FILE)).unwrap())
            .unwrap();
    assert_eq!(file.folder, "03-skills");
    let items: Vec<&str> = file
        .directions
        .iter()
        .map(|d| d.item.path.as_str())
        .collect();
    assert_eq!(
        items,
        ["03-skills/base", "03-skills/color", "03-skills/design"]
    );
    // The shape `direction.schema.json` asks for: every step has a path and a sha256 hash.
    let raw: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("03-skills").join(FILE)).unwrap())
            .unwrap();
    for d in raw["directions"].as_array().unwrap() {
        assert_eq!(d["generated"], NOW);
        for s in d["steps"].as_array().unwrap() {
            assert!(s["hash"].as_str().unwrap().starts_with("sha256:"));
            assert!(["l0", "l1", "full"].contains(&s["depth"].as_str().unwrap()));
        }
    }

    // Route files don't make summaries stale or count as items.
    let r = parse(root);
    let s = summaries::survey(root, &r.items, &r.paths);
    assert!(!s.fails());
    assert_eq!(s.count(summaries::SummaryState::Missing), 0);
    assert!(routes::verify(root, &r.paths).stale.is_empty());

    // A second run, later, proposes nothing: unchanged directions keep their time.
    assert!(
        routes::propose(r.inputs(root), &r.paths, None, LATER)
            .unwrap()
            .is_none()
    );

    // Undo puts the workspace back exactly.
    sy_write::undo(root, &applied).unwrap();
    assert!(!root.join("03-skills").join(FILE).exists());
}

#[test]
fn x8_after_a_file_moves_every_stale_direction_fails_its_check_within_one_parse() {
    let ws = workspace();
    let root = ws.path();
    summarise(root);
    route(root);
    let r = parse(root);
    let ok = routes::verify(root, &r.paths);
    assert!(!ok.fails(), "{ok:?}");
    assert_eq!(ok.directions, 4, "three skills and a project");

    // Move the foundation's skill file. Every direction through it is stale at the next parse,
    // with no regeneration in between.
    fs::create_dir_all(root.join("03-skills/basics")).unwrap();
    fs::rename(
        root.join("03-skills/base/SKILL.md"),
        root.join("03-skills/basics/SKILL.md"),
    )
    .unwrap();
    let r = parse(root);
    let v = routes::verify(root, &r.paths);
    assert!(v.fails());
    let mut stale: Vec<&str> = v.stale.iter().map(|d| d.item.as_str()).collect();
    stale.sort();
    assert_eq!(
        stale,
        ["03-skills/base", "03-skills/color", "03-skills/design"],
        "the moved skill and each one that loads it"
    );
    let base = v
        .stale
        .iter()
        .find(|d| d.item == "03-skills/color")
        .unwrap();
    assert_eq!(base.steps[0].path, "03-skills/base");
    assert_eq!(base.file, "03-skills/_directions.json");

    // A project file that changes makes only the project's direction stale.
    write(root, "07-projects/01-app/README.md", "# App\n\nRenamed.\n");
    let v = routes::verify(root, &parse(root).paths);
    let p = v
        .stale
        .iter()
        .find(|d| d.item == "07-projects/01-app")
        .unwrap();
    assert_eq!(p.steps[0].fault, Fault::Changed);

    // A gone file is named as gone.
    fs::remove_file(root.join("07-projects/01-app/SESSION-STATE.md")).unwrap();
    let v = routes::verify(root, &parse(root).paths);
    let p = v
        .stale
        .iter()
        .find(|d| d.item == "07-projects/01-app")
        .unwrap();
    assert!(p.steps.iter().any(|s| s.fault == Fault::Gone));

    // Proposing again (after the summaries) clears the check.
    summarise(root);
    let r = parse(root);
    if let Some(p) = routes::propose(r.inputs(root), &r.paths, None, LATER).unwrap() {
        apply(root, &p);
    }
    let v = routes::verify(root, &parse(root).paths);
    assert!(!v.fails(), "{v:?}");
}

#[test]
fn a_route_file_that_doesnt_read_fails_the_check() {
    let ws = workspace();
    let root = ws.path();
    write(root, "03-skills/_directions.json", "{not json");
    let v = routes::verify(root, &parse(root).paths);
    assert!(v.fails());
    assert!(
        v.problems[0].why.contains("doesn't read"),
        "{:?}",
        v.problems
    );
    assert_eq!(v.problems[0].file, "03-skills/_directions.json");
    // Proposing writes it again from scratch.
    let r = parse(root);
    let p = routes::propose(r.inputs(root), &r.paths, None, NOW)
        .unwrap()
        .unwrap();
    apply(root, &p);
    assert!(!routes::verify(root, &parse(root).paths).fails());
}
