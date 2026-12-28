//! Directions (Stage L item L3.4): an item's ordered read path with a hash per step, read at L1
//! from summaries where it can; route files written through proposals; a moved file fails the
//! check at the next parse (X8).

use std::fs;
use std::path::Path;
use std::time::Duration;

use sy_direct::directions::routes::{self, Fault, RouteFile};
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

/// Every file under `root` with its bytes, for an exact before and after.
fn snapshot(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                out.insert(rel, fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[test]
fn route_files_are_one_per_item_written_by_proposal_and_stable() {
    let ws = workspace();
    let root = ws.path();
    summarise(root);
    let before = snapshot(root);
    let r = parse(root);
    let p = routes::propose(r.inputs(root), &r.paths, None, NOW)
        .unwrap()
        .unwrap();
    let mut paths: Vec<&str> = p.changes.iter().map(|c| c.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "_directions/03-skills/base.json",
            "_directions/03-skills/color.json",
            "_directions/03-skills/design.json",
            "_directions/07-projects/01-app.json"
        ],
        "skills and projects, one file each; never inside an item"
    );
    assert_eq!(routes::file_of("03-skills/color"), paths[1]);
    assert_eq!(routes::item_of_file(paths[1]), Some("03-skills/color"));
    assert!(
        !root.join("_directions").exists(),
        "a proposal writes nothing"
    );
    let applied = apply(root, &p);

    let file: RouteFile = serde_json::from_str(
        &fs::read_to_string(root.join("_directions/03-skills/color.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(file.direction.item.path, "03-skills/color");
    // The summaries its L1 steps read travel with it, so no summaries file is read.
    let l1: Vec<&str> = file
        .direction
        .steps
        .iter()
        .filter(|s| s.depth == Depth::L1)
        .map(|s| s.path.as_str())
        .collect();
    assert_eq!(l1, ["03-skills/base", "03-skills/design"]);
    assert_eq!(
        file.summaries
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        l1
    );
    assert!(file.summaries["03-skills/base"].contains("The basics every skill builds on."));
    // The shape `directions.schema.json` asks for: every step has a path and a sha256 hash.
    let raw: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.join("_directions/07-projects/01-app.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(raw["direction"]["generated"], NOW);
    assert!(
        raw.get("summaries").is_none(),
        "none when no step reads one"
    );
    for s in raw["direction"]["steps"].as_array().unwrap() {
        assert!(s["hash"].as_str().unwrap().starts_with("sha256:"));
        assert!(["l0", "l1", "full"].contains(&s["depth"].as_str().unwrap()));
    }

    // Route files don't make summaries stale or count as items.
    let r = parse(root);
    let s = summaries::survey(root, &r.items, &r.paths);
    assert!(!s.fails());
    assert_eq!(s.count(summaries::SummaryState::Missing), 0);
    let v = routes::verify(root, &r.paths);
    assert!(!v.fails(), "{v:?}");
    assert_eq!((v.files.len(), v.directions), (4, 4));

    // A second run, later, proposes nothing: unchanged directions keep their time.
    assert!(
        routes::propose(r.inputs(root), &r.paths, None, LATER)
            .unwrap()
            .is_none()
    );
    // Asking for one folder touches only its items.
    write(root, "07-projects/01-app/README.md", "# App\n\nRenamed.\n");
    let r = parse(root);
    assert!(
        routes::propose(
            r.inputs(root),
            &r.paths,
            Some(&["03-skills".to_owned()]),
            LATER
        )
        .unwrap()
        .is_none()
    );
    let one = routes::propose(
        r.inputs(root),
        &r.paths,
        Some(&["07-projects".to_owned()]),
        LATER,
    )
    .unwrap()
    .unwrap();
    assert_eq!(one.changes.len(), 1);
    assert_eq!(one.changes[0].path, "_directions/07-projects/01-app.json");
    write(root, "07-projects/01-app/README.md", "# App\n\nThe app.\n");

    // Undo puts every file back exactly.
    sy_write::undo(root, &applied).unwrap();
    assert_eq!(snapshot(root), before);
}

#[test]
fn a_step_reads_whichever_is_cheaper_its_summary_or_its_file() {
    // A foundation shorter than its own summary is read whole, even with a fresh summary; a long
    // one is read at L1.
    let ws = workspace();
    let root = ws.path();
    write(
        root,
        "03-skills/base/SKILL.md",
        "---\nname: base\ndescription: The basics every skill builds on, and everything that rests on them.\n---\n# Base\n",
    );
    summarise(root);
    let r = parse(root);
    let d = directions::for_item(r.inputs(root), "color", NOW).unwrap();
    let base = &d.direction.steps[0];
    assert_eq!(
        (base.path.as_str(), base.depth),
        ("03-skills/base/SKILL.md", Depth::Full)
    );
    let summary = summaries::read(root, "03-skills").unwrap().unwrap().0;
    let entry = summary.summaries.iter().find(|e| e.item == "base").unwrap();
    let l1_tokens = (format!("L0: {}\nL1: {}", entry.l0, entry.l1).len() as u64).div_ceil(4)
        + ("03-skills/base".len() as u64).div_ceil(4);
    assert!(
        base.tokens.unwrap() <= l1_tokens,
        "{:?} vs {l1_tokens}",
        base.tokens
    );
    assert!(!d.summaries.contains_key("03-skills/base"));
    let design = &d.direction.steps[1];
    assert_eq!(
        (design.path.as_str(), design.depth),
        ("03-skills/design", Depth::L1)
    );

    // The same for a request.
    let q = directions::for_request(r.inputs(root), "a dark-mode palette please", NOW).unwrap();
    assert_eq!(q.direction.steps[0].path, "03-skills/base/SKILL.md");
    assert_eq!(q.direction.steps[1].depth, Depth::L1);
}

#[test]
fn a_nested_skills_route_file_never_changes_the_skill_that_holds_it() {
    let ws = workspace();
    let root = ws.path();
    write(
        root,
        "03-skills/design/skills/grid/SKILL.md",
        "---\nname: grid\ndescription: Layout grids.\n---\n# Grid\n",
    );
    let r = parse(root);
    let nested: Vec<&str> = r
        .items
        .iter()
        .filter(|i| i.path.starts_with("03-skills/design/"))
        .map(|i| i.path.as_str())
        .collect();
    assert_eq!(nested, ["03-skills/design/skills/grid"]);
    let design = hash(root, "03-skills/design");
    route(root);
    assert_eq!(hash(root, "03-skills/design"), design);
    for i in nested {
        assert!(root.join(routes::file_of(i)).is_file(), "{i}");
    }
    assert!(!routes::verify(root, &parse(root).paths).fails());
}

#[test]
fn the_first_one_per_folder_shape_is_still_checked_and_the_next_proposal_removes_it() {
    let ws = workspace();
    let root = ws.path();
    let h = hash(root, "03-skills/color/SKILL.md");
    let old = serde_json::json!({"folder": "03-skills", "directions": [{
        "item": {"source": "workspace", "path": "03-skills/color"},
        "steps": [{"path": "03-skills/color/SKILL.md", "hash": h, "depth": "full"}],
        "generated": NOW
    }]});
    write(root, "03-skills/_directions.json", &old.to_string());
    let v = routes::verify(root, &parse(root).paths);
    assert!(!v.fails(), "{v:?}");
    assert_eq!(
        (v.files.as_slice(), v.directions),
        (&["03-skills/_directions.json".to_owned()][..], 1)
    );
    write(root, "03-skills/color/SKILL.md", "# Color\n\nChanged.\n");
    let v = routes::verify(root, &parse(root).paths);
    assert_eq!(v.stale[0].file, "03-skills/_directions.json");

    let r = parse(root);
    let p = routes::propose(r.inputs(root), &r.paths, None, NOW)
        .unwrap()
        .unwrap();
    assert!(
        p.changes
            .iter()
            .any(|c| c.path == "03-skills/_directions.json" && c.removes)
    );
    apply(root, &p);
    assert!(!root.join("03-skills/_directions.json").exists());
    assert!(!routes::verify(root, &parse(root).paths).fails());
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
    assert_eq!(base.file, "_directions/03-skills/color.json");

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
    write(root, "_directions/03-skills/base.json", "{not json");
    let v = routes::verify(root, &parse(root).paths);
    assert!(v.fails());
    assert!(
        v.problems[0].why.contains("doesn't read"),
        "{:?}",
        v.problems
    );
    assert_eq!(v.problems[0].file, "_directions/03-skills/base.json");
    // Proposing writes it again from scratch.
    let r = parse(root);
    let p = routes::propose(r.inputs(root), &r.paths, None, NOW)
        .unwrap()
        .unwrap();
    apply(root, &p);
    assert!(!routes::verify(root, &parse(root).paths).fails());
}

/// D291: a note on a skill is read right after it, by name or by request, and only when it exists.
#[test]
fn a_persons_note_on_a_skill_is_read_right_after_it() {
    let ws = workspace();
    let root = ws.path();
    let steps = |by: &dyn Fn(Inputs) -> Result<directions::ItemDirections, String>| -> Vec<String> {
        let r = parse(root);
        let d = by(r.inputs(root)).unwrap();
        d.direction.steps.into_iter().map(|s| s.path).collect()
    };
    let named = |i: Inputs| directions::for_item(i, "color", NOW);
    let asked = |i: Inputs| directions::for_request(i, "a dark-mode palette please", NOW);
    let before = steps(&named);
    assert_eq!(before.last().unwrap(), "03-skills/color/SKILL.md");
    write(
        root,
        "04-preferences/skills/color.md",
        "# How I use color\n",
    );
    // A note on a skill that only loads before this one stays out of a request for this one.
    write(root, "04-preferences/skills/base.md", "# How I use base\n");
    let mut want = before;
    want.push("04-preferences/skills/color.md".to_owned());
    assert_eq!(steps(&named), want);
    assert_eq!(steps(&asked), want);
}
