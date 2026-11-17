//! The dialect layer (Stage L, L0.3): each built-in dialect on a small made-up workspace,
//! detection and its tie rule, the fallback that never leaves a file unknown, and the layered
//! dialect against Sean's layout map on its committed sample paths.

use std::fs;

use sy_index::{Dialect, Dialects, Index};
use sy_model::layout::{Class, Layout};

fn repo(rel: &str) -> String {
    format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"))
}

/// A workspace with these files (each with a little Markdown, or the given text).
fn ws(files: &[&str]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for f in files {
        let p = d.path().join(f);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, format!("# {f}\n")).unwrap();
    }
    d
}

fn typed(d: &dyn Dialect, path: &str) -> (String, Option<String>) {
    match d.classify(path) {
        Class::Typed { node_type, subtype } => {
            (node_type.as_str().to_owned(), subtype.map(str::to_owned))
        }
        other => panic!("{path}: {other:?}"),
    }
}

fn t(ty: &str, sub: Option<&str>) -> (String, Option<String>) {
    (ty.to_owned(), sub.map(str::to_owned))
}

const PARA: &[&str] = &[
    "1 Projects/Website relaunch/README.md",
    "1 Projects/Website relaunch/brief.md",
    "1 Projects/Website relaunch/hero.png",
    "2 Areas/Health/sleep.md",
    "3 Resources/Typography/kerning.md",
    "4 Archive/Old job/notes.md",
    ".obsidian/app.json",
    "Inbox.md",
];

const ZETTEL: &[&str] = &[
    "202311161230 Writing is thinking.md",
    "202311171015 Notes link to notes.md",
    "literature/Ahrens 2017.md",
    "inbox/idea.md",
    "index.md",
    "Writing MOC.md",
    "templates/zettel.md",
    "attachments/diagram.svg",
];

const UNKNOWN: &[&str] = &[
    "notes.md",
    "todo.txt",
    "Makefile",
    "LICENSE",
    "src/main.rs",
    "build/output.bin",
    "weird.xyz",
    "skills/research/SKILL.md",
];

const LAYERED: &[&str] = &[
    "AGENTS.md",
    "03-skills/research/SKILL.md",
    "06-context/CRITICAL_FACTS.md",
    "07-projects/01-site/README.md",
    "08-knowledge/typography/kerning.md",
];

fn detect(files: &[&str]) -> sy_index::Detected {
    let d = ws(files);
    Dialects::builtin().detect(d.path()).1
}

#[test]
fn the_built_ins_are_listed_in_order_with_the_fallback_last() {
    let d = Dialects::builtin();
    assert_eq!(d.ids(), ["layered", "para", "zettelkasten", "neutral"]);
    assert_eq!(d.fallback().id(), "neutral");
}

/// Every built-in dialect file passes dialect.schema.json.
#[test]
fn every_built_in_dialect_passes_its_schema() {
    let schemas = sy_model::schema::Schemas::load().unwrap();
    for (id, json) in sy_index::dialect::BUILTIN {
        let v: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(v["id"], id);
        schemas
            .validate("dialect", &v)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
    }
}

#[test]
fn each_fixture_picks_its_dialect_and_says_why() {
    let layered = detect(LAYERED);
    assert_eq!(layered.dialect, "layered");
    assert_eq!(
        layered.evidence,
        [
            "03-skills/** (03-skills/research/SKILL.md)",
            "06-context/** (06-context/CRITICAL_FACTS.md)",
            "07-projects/** (07-projects/01-site/README.md)",
            "08-knowledge/** (08-knowledge/typography/kerning.md)",
        ]
    );
    assert_eq!(layered.score, 4);

    let para = detect(PARA);
    assert_eq!(para.dialect, "para");
    assert_eq!(para.score, 4, "{:?}", para.evidence);

    let zettel = detect(ZETTEL);
    assert_eq!(zettel.dialect, "zettelkasten");
    assert!(zettel.also.is_empty());

    let neutral = detect(UNKNOWN);
    assert_eq!(neutral.dialect, "neutral");
    assert_eq!((neutral.score, neutral.evidence.len()), (0, 0));

    let empty = tempfile::tempdir().unwrap();
    assert_eq!(
        Dialects::builtin().detect(empty.path()).1.dialect,
        "neutral",
        "an empty folder still gets a dialect"
    );
}

#[test]
fn ambiguous_shapes_resolve_predictably() {
    // PARA folders holding a few timestamped notes: both fit, PARA has more signs.
    let mut mixed = PARA.to_vec();
    mixed.push("3 Resources/202311161230 An idea.md");
    let d = detect(&mixed);
    assert_eq!(d.dialect, "para");
    assert_eq!(d.also, [("zettelkasten".to_owned(), 1)]);

    // An exact tie (three signs each) goes to the dialect listed first.
    let tie = detect(&[
        "Projects/a.md",
        "Areas/b.md",
        "Resources/c.md",
        "202311161230 x.md",
        "zettelkasten/y.md",
        "slipbox/z.md",
    ]);
    assert_eq!((tie.dialect.as_str(), tie.score), ("para", 3));
    assert_eq!(tie.also, [("zettelkasten".to_owned(), 3)]);

    // Half a shape is no shape: projects and areas without resources fall back.
    assert_eq!(detect(&["Projects/a.md", "Areas/b.md"]).dialect, "neutral");
    // Numbered folders without skills aren't the layered shape.
    assert_eq!(
        detect(&["06-context/a.md", "08-knowledge/b.md"]).dialect,
        "neutral"
    );
    // The same files always give the same answer.
    assert_eq!(detect(&mixed), detect(&mixed));
}

#[test]
fn para_types_its_folders() {
    let d = Dialects::builtin().get("para").unwrap();
    let d = d.as_ref();
    assert_eq!(
        typed(d, "1 Projects/Website relaunch/README.md"),
        t("project", None)
    );
    assert_eq!(
        typed(d, "Projects/Website relaunch/brief.md"),
        t("note", Some("project-note"))
    );
    assert_eq!(
        typed(d, "2 Areas/Health/sleep.md"),
        t("context", Some("area"))
    );
    assert_eq!(
        typed(d, "03-Resources/Typography/kerning.md"),
        t("knowledge", Some("resource"))
    );
    assert_eq!(typed(d, "4 Archive/Old job/notes.md"), t("archive", None));
    assert_eq!(
        typed(d, "1 Projects/Website relaunch/hero.png"),
        t("asset", None),
        "other files fall through to the vault's rules"
    );
    assert_eq!(
        typed(d, ".obsidian/app.json"),
        t("app-config", Some("obsidian"))
    );
    assert_eq!(typed(d, "Inbox.md"), t("note", None));
}

#[test]
fn zettelkasten_types_its_notes() {
    let d = Dialects::builtin().get("zettelkasten").unwrap();
    let d = d.as_ref();
    let permanent = t("knowledge", Some("permanent"));
    assert_eq!(typed(d, "202311161230 Writing is thinking.md"), permanent);
    assert_eq!(typed(d, "slipbox/notes link.md"), permanent);
    assert_eq!(typed(d, "Zettelkasten/2023/x.md"), permanent);
    assert_eq!(
        typed(d, "literature/Ahrens 2017.md"),
        t("knowledge", Some("literature"))
    );
    assert_eq!(typed(d, "inbox/idea.md"), t("note", Some("fleeting")));
    assert_eq!(typed(d, "index.md"), t("nav", Some("structure")));
    assert_eq!(typed(d, "Writing MOC.md"), t("nav", Some("structure")));
    assert_eq!(
        typed(d, "Democracy.md"),
        t("note", None),
        "moc in a word isn't a MOC"
    );
    assert_eq!(typed(d, "templates/zettel.md"), t("template", None));
    assert_eq!(typed(d, "attachments/diagram.svg"), t("asset", None));
    assert_eq!(
        typed(d, "2023-11-16.md"),
        t("note", None),
        "a date isn't a zettel id"
    );
}

#[test]
fn the_fallback_never_leaves_a_file_unknown() {
    let d = ws(UNKNOWN);
    fs::write(d.path().join(".DS_Store"), [0u8, 1, 2]).unwrap();
    let dialects = Dialects::builtin();
    let (dialect, detected) = dialects.detect(d.path());
    assert_eq!(detected.dialect, "neutral");
    let mut ix = Index::open_in_memory(d.path(), dialect).unwrap();
    ix.refresh().unwrap();
    let c = ix.coverage().unwrap();
    assert_eq!(c.files, UNKNOWN.len() + 1, "nothing dropped");
    assert_eq!(c.unknown, 0);
    assert_eq!((c.typed, c.excluded), (UNKNOWN.len(), 1));
    let node = |p: &str| ix.node(p).unwrap().unwrap().node_type;
    assert_eq!(node("weird.xyz").as_deref(), Some("data"));
    assert_eq!(node("build/output.bin").as_deref(), Some("data"));
    assert_eq!(node("skills/research/SKILL.md").as_deref(), Some("skill"));
    assert_eq!(node("Makefile").as_deref(), Some("code"));
    assert_eq!(node("LICENSE").as_deref(), Some("reference"));
    let unclassified: Vec<String> = ix
        .files()
        .unwrap()
        .into_iter()
        .filter(|f| f.subtype.as_deref() == Some("unclassified"))
        .map(|f| f.path)
        .collect();
    assert_eq!(unclassified, ["build/output.bin", "weird.xyz"]);
}

#[test]
fn an_index_opened_with_a_dialect_reads_through_it() {
    let d = ws(PARA);
    let (dialect, _) = Dialects::builtin().detect(d.path());
    let mut ix = Index::open_in_memory(d.path(), dialect).unwrap();
    ix.refresh().unwrap();
    assert_eq!(ix.dialect().id(), "para");
    assert_eq!(
        ix.layout().name,
        "PARA (projects, areas, resources, archive)"
    );
    let info = ix.node("2 Areas/Health/sleep.md").unwrap().unwrap();
    assert_eq!(info.node_type.as_deref(), Some("context"));
    assert_eq!(ix.coverage().unwrap().unknown, 0);
}

/// A bare layout map is a dialect whose fingerprint is the layout itself, as the index's cache
/// key was before dialects: an index built before L0.3 isn't rebuilt.
#[test]
fn a_layout_map_keeps_its_old_cache_key() {
    let layout = Layout::from_json(
        &fs::read_to_string(repo("docs/model/dialects/plain.layout.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(Dialect::fingerprint(&layout), format!("{layout:?}"));
    assert_eq!(layout.fit(&["a.md"]), None, "a layout map has no signs");
    let layered = Dialects::builtin().get("layered").unwrap();
    assert_ne!(layered.fingerprint(), Dialect::fingerprint(&layout));
}

/// Changing dialects rebuilds the cache, so an unchanged file never keeps a stale class.
#[test]
fn a_different_dialect_rebuilds_the_cache() {
    let d = ws(PARA);
    let db = tempfile::tempdir().unwrap();
    let path = db.path().join("ix.sqlite");
    let dialects = Dialects::builtin();
    let mut ix = Index::open(&path, d.path(), dialects.get("para").unwrap()).unwrap();
    ix.refresh().unwrap();
    drop(ix);
    let mut ix = Index::open(&path, d.path(), dialects.get("neutral").unwrap()).unwrap();
    let r = ix.refresh().unwrap();
    assert_eq!(r.parsed, PARA.len(), "every file read again");
    let info = ix.node("2 Areas/Health/sleep.md").unwrap().unwrap();
    assert_eq!(info.node_type.as_deref(), Some("note"));
}

#[test]
fn a_workspace_can_add_its_own_dialect() {
    let mut d = Dialects::builtin();
    d.add(
        r#"{"id": "garden", "name": "A digital garden", "model_version": "1.0",
            "detect": {"all": ["garden/**"]}, "extends": "para",
            "layout": [{"match": "garden/**/*.md", "type": "knowledge", "subtype": "evergreen"}]}"#,
    )
    .unwrap();
    assert_eq!(
        d.ids(),
        ["layered", "para", "zettelkasten", "garden", "neutral"]
    );
    let g = d.get("garden").unwrap();
    assert_eq!(
        typed(g.as_ref(), "garden/trees.md"),
        t("knowledge", Some("evergreen"))
    );
    assert_eq!(
        typed(g.as_ref(), "2 Areas/x.md"),
        t("context", Some("area")),
        "it extends PARA"
    );
    let err = |json: &str| Dialects::builtin().add(json).unwrap_err();
    assert!(
        err(r#"{"id": "x", "name": "X", "model_version": "1.0", "layout": [{"match": "**", "type": "note"}]}"#)
            .contains("detect"),
        "the schema asks for signs"
    );
    assert!(err(r#"{"id": "y", "name": "Y", "model_version": "1.0", "fallback": true, "layout": [{"match": "**", "type": "note"}]}"#)
        .contains("already a fallback"));
    assert!(err(r#"{"id": "para", "name": "P", "model_version": "1.0", "detect": {"any": ["a/**"]}, "layout": [{"match": "**", "type": "note"}]}"#)
        .contains("already listed"));
    assert!(err(r#"{"id": "z", "name": "Z", "model_version": "1.0", "detect": {"any": ["a/**"]}, "extends": "nowhere", "layout": [{"match": "**", "type": "note"}]}"#)
        .contains("nowhere"));
}

/// The layered dialect classifies every committed sample of Sean's paths exactly as his layout
/// map does: the rules it adds (the files wsx writes) never touch his workspace.
#[test]
fn layered_classifies_seans_samples_as_his_layout_does() {
    let snds = Layout::from_json(
        &fs::read_to_string(repo("docs/model/dialects/snds-workspace.layout.json")).unwrap(),
    )
    .unwrap();
    let layered = Dialects::builtin().get("layered").unwrap();
    let mut n = 0;
    for line in fs::read_to_string(repo("corpus/layout/snds-samples.jsonl"))
        .unwrap()
        .lines()
    {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let path = v["path"].as_str().unwrap();
        assert_eq!(layered.classify(path), snds.classify(path), "{path}");
        n += 1;
    }
    assert!(n > 300);
    assert_eq!(
        layered.layout().default_persona.as_deref(),
        Some("personal")
    );
    assert_eq!(layered.layout().exclude.len(), snds.exclude.len());
}

#[test]
fn detection_reads_the_files_the_index_reads() {
    // A nested repository's files are never walked, so they can't make a shape: here PARA
    // would fit only through the projects inside one.
    let d = ws(&["Projects/a.md", "Areas/b.md", "Resources/c.md"]);
    assert_eq!(Dialects::builtin().detect(d.path()).1.dialect, "para");
    fs::create_dir_all(d.path().join("Projects/.git")).unwrap();
    assert_eq!(Dialects::builtin().detect(d.path()).1.dialect, "neutral");
}
