use std::fs;
use std::path::Path;

use sy_index::Index;
use sy_model::layout::Layout;

use crate::{CheckReport, Severity, run};

const LAYOUT: &str = r#"{
  "name": "test",
  "layout": [
    {"match": "AGENTS.md", "type": "workspace"},
    {"match": "workspace.json", "type": "workspace"},
    {"match": "00-bootstrap/templates/**", "type": "template"},
    {"match": "03-skills/*/SKILL.md", "type": "skill"},
    {"match": "03-skills/**", "type": "skill-resource"},
    {"match": "08-knowledge/**/*.md", "type": "knowledge"},
    {"match": "**/*.lock", "type": "data"}
  ],
  "exclude": []
}"#;

const DEFAULT_SKILL: &str = "---\nname: done-gate\ndescription: Checks work before it's called done.\nlicense: CC0-1.0\nmetadata:\n  origin: starter-default\n  default: done-gate\n---\n\n# Done gate\n";
const CATALOG_SKILL: &str =
    "---\nname: pdf\ndescription: Reads and writes PDF files.\n---\n\n# PDF\n";
const OWN_SKILL: &str =
    "---\nname: mine\ndescription: The person's own skill, written later.\n---\n\n# Mine\n";
const TEMPLATE: &str = "---\ntitle: \"\"\n---\n\n# A decision\n";

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn lock(licence: &str, commit: bool) -> String {
    format!(
        r#"{{
  "version": 1,
  "sources": [],
  "entries": [
    {{
      "item": {{"source": "anthropics-skills", "path": "skills/pdf", "kind": "skill", "name": "pdf"}},
      "kind": "skill",
      {}"hash": "sha256:915310c893fd983ed2a37baabadf583cd7df0eb66f0849eaa9d5af7dbbd10741",
      "licence": "{licence}",
      "adopted": "2026-11-16",
      "mode": "copy",
      "path": "03-skills/pdf"
    }}
  ]
}}
"#,
        if commit {
            r#""commit": "c007d5f0adf72a494a692739029ddd45c9d8a356", "#
        } else {
            ""
        }
    )
}

fn seed(files: &str) -> String {
    format!(
        r#"{{"model_version": "1.0", "seed": {{"by": "create", "date": "2026-11-16", "files": [{files}]}}}}"#
    )
}

const RECORD: &str = r#"
  {"path": "00-bootstrap/templates/decision.md", "origin": "starter-default", "default": "decision-log"},
  {"path": "03-skills/done-gate/SKILL.md", "origin": "starter-default", "default": "done-gate"},
  {"path": "03-skills/pdf/SKILL.md", "origin": "catalog"}"#;

/// A workspace Create made: a default skill, a catalog copy, a template, and the person's own
/// skill written afterwards.
fn seeded() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "AGENTS.md", "# Contract\n");
    write(r, "workspace.json", &seed(RECORD));
    write(r, "03-skills/done-gate/SKILL.md", DEFAULT_SKILL);
    write(r, "03-skills/pdf/SKILL.md", CATALOG_SKILL);
    write(r, "03-skills/mine/SKILL.md", OWN_SKILL);
    write(r, "00-bootstrap/templates/decision.md", TEMPLATE);
    write(r, "sources.lock", &lock("MIT", true));
    dir
}

fn report(root: &Path) -> CheckReport {
    let mut ix = Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    run(&ix).unwrap()
}

/// The `seed.provenance` issues, as (severity, path).
fn found(root: &Path) -> Vec<(Severity, String)> {
    report(root)
        .issues
        .into_iter()
        .filter(|i| i.check == "seed.provenance")
        .map(|i| (i.severity, i.nodes.join(",")))
        .collect()
}

#[test]
fn a_workspace_create_didnt_make_is_never_checked() {
    let ws = seeded();
    write(ws.path(), "workspace.json", r#"{"model_version": "1.0"}"#);
    write(ws.path(), "03-skills/done-gate/SKILL.md", OWN_SKILL);
    write(ws.path(), "sources.lock", &lock("NONE", false));
    assert_eq!(found(ws.path()), vec![]);
}

#[test]
fn a_seeded_workspace_with_recorded_origins_passes() {
    let ws = seeded();
    assert_eq!(found(ws.path()), vec![]);
}

#[test]
fn a_default_without_its_stamp_fails() {
    let ws = seeded();
    let skill = "03-skills/done-gate/SKILL.md";
    for text in [
        // No origin at all: someone's own text where the default was.
        OWN_SKILL.replace("name: mine", "name: done-gate"),
        // Another default's id.
        DEFAULT_SKILL.replace("default: done-gate", "default: para"),
        // Not CC0.
        DEFAULT_SKILL.replace("license: CC0-1.0\n", "license: MIT\n"),
    ] {
        write(ws.path(), skill, &text);
        assert_eq!(
            found(ws.path()),
            vec![(Severity::High, skill.to_owned())],
            "{text}"
        );
    }
}

#[test]
fn a_catalog_copy_needs_a_pin_with_a_commit_and_a_licence_that_allows_use() {
    let ws = seeded();
    let skill = "03-skills/pdf/SKILL.md";
    std::fs::remove_file(ws.path().join("sources.lock")).unwrap();
    assert_eq!(found(ws.path()), vec![(Severity::High, skill.to_owned())]);
    // A copy pinned without a commit: the lock itself refuses it, so the copy has no pin either.
    write(ws.path(), "sources.lock", &lock("MIT", false));
    assert_eq!(
        found(ws.path()),
        vec![
            (Severity::High, skill.to_owned()),
            (Severity::High, "sources.lock".to_owned())
        ]
    );
    // X18: a licence that doesn't allow use fails on the copy and on the lock.
    write(ws.path(), "sources.lock", &lock("CC-BY-NC-4.0", true));
    assert_eq!(
        found(ws.path()),
        vec![
            (Severity::High, "03-skills/pdf".to_owned()),
            (Severity::High, skill.to_owned())
        ]
    );
}

#[test]
fn only_the_two_allowed_origins_pass() {
    let ws = seeded();
    write(
        ws.path(),
        "workspace.json",
        &seed(&RECORD.replace(
            r#""03-skills/pdf/SKILL.md", "origin": "catalog""#,
            r#""03-skills/pdf/SKILL.md", "origin": "owner-library""#,
        )),
    );
    assert_eq!(
        found(ws.path()),
        vec![(Severity::High, "03-skills/pdf/SKILL.md".to_owned())]
    );
    write(ws.path(), "workspace.json", r#"{"seed": {"by": "create"}}"#);
    assert_eq!(
        found(ws.path()),
        vec![(Severity::High, "workspace.json".to_owned())]
    );
}

#[test]
fn a_copied_stamp_is_wrong_for_its_new_file() {
    // A note made by copying a default keeps its stamp; the record shows Create didn't place it.
    let ws = seeded();
    let note = "08-knowledge/my-decision.md";
    write(
        ws.path(),
        note,
        "---\norigin: starter-default\ndefault: decision-log\nlicense: CC0-1.0\n---\n\n# My decision\n",
    );
    assert_eq!(found(ws.path()), vec![(Severity::Medium, note.to_owned())]);
    // A template is exempt, stamped or not.
    std::fs::remove_file(ws.path().join(note)).unwrap();
    write(
        ws.path(),
        "00-bootstrap/templates/other.md",
        "---\norigin: starter-default\ndefault: para\n---\n\n# T\n",
    );
    assert_eq!(found(ws.path()), vec![]);
}
