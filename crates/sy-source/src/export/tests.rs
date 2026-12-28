//! Exports from a lock, offline: fresh files, existing files kept, and the skills CLI's hash.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sy_model::sources::origin::{Origin, stamp};
use sy_model::sources::{
    ItemKind, ItemRef, LockEntry, Mode, Source, SourceKind, SourcesLock, State, content_hash,
};

use super::*;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const TDD: &str = "---\nname: tdd\ndescription: Test first.\n---\nTest first.\n";

fn write(at: &Path, rel: &str, text: &str) {
    let p = at.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn source(id: &str, kind: SourceKind, location: &str) -> Source {
    Source {
        id: id.to_owned(),
        kind,
        location: location.to_owned(),
        git_ref: Some("main".to_owned()),
        enabled: true,
        muted: false,
        rank: 1,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    }
}

fn entry(source: &str, path: &str, kind: ItemKind, mode: Mode, copy: Option<&str>) -> LockEntry {
    LockEntry {
        item: ItemRef {
            source: source.to_owned(),
            path: path.to_owned(),
            kind: Some(kind),
            name: None,
        },
        kind,
        commit: Some(SHA.to_owned()),
        version: None,
        hash: String::new(),
        licence: "MIT".to_owned(),
        adopted: "2026-12-01".to_owned(),
        mode,
        path: copy.map(str::to_owned),
        combined_from: None,
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    }
}

/// A workspace with: a copied skill from a GitHub repository, stamped with its origin; a linked
/// plugin from the same repository; a parked skill; and a copied rule from a local folder, whose
/// origin is unknown.
fn ws() -> (tempfile::TempDir, PathBuf, SourcesLock) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("my-ws");
    let mut files = BTreeMap::from([("SKILL.md".to_owned(), TDD.as_bytes().to_vec())]);
    let upstream = files.clone();
    let o = Origin::new(
        "https://github.com/acme/skills",
        "skills/tdd",
        Some(SHA),
        "MIT",
    )
    .unwrap();
    stamp(ItemKind::Skill, &mut files, &o);
    for (k, v) in &files {
        write(
            &root,
            &format!("skills/tdd/{k}"),
            std::str::from_utf8(v).unwrap(),
        );
    }
    write(&root, "rules/mine.md", "Mine.\n");

    let mut tdd = entry(
        "acme",
        "skills/tdd",
        ItemKind::Skill,
        Mode::Copy,
        Some("skills/tdd"),
    );
    let dir = tempfile::tempdir().unwrap();
    for (k, v) in &upstream {
        write(dir.path(), k, std::str::from_utf8(v).unwrap());
    }
    tdd.hash = content_hash(dir.path()).unwrap();
    let fmt = entry("acme", "plugins/fmt", ItemKind::Plugin, Mode::Link, None);
    let mut parked = entry("acme", "skills/old", ItemKind::Skill, Mode::Link, None);
    parked.state = Some(State::Parked);
    parked.since = Some("2026-12-20".to_owned());
    let mut mine = entry(
        "local",
        "rules/mine.md",
        ItemKind::Rule,
        Mode::Copy,
        Some("rules/mine.md"),
    );
    mine.commit = None;

    let lock = SourcesLock {
        sources: vec![
            source(
                "acme",
                SourceKind::GitRepo,
                "https://github.com/acme/skills",
            ),
            source("local", SourceKind::GitRepo, "/Users/me/rules"),
        ],
        entries: vec![tdd, fmt, parked, mine],
        ..SourcesLock::default()
    };
    (d, root, lock)
}

fn after(changes: &[Change], file: &str) -> String {
    let c = changes.iter().find(|c| c.path == file).expect(file);
    String::from_utf8(c.after.clone()).unwrap()
}

#[test]
fn a_fresh_export_lists_active_items_with_their_pins_in_each_format() {
    let (_d, root, lock) = ws();
    let plan = export(&root, &lock, &Format::ALL).unwrap();
    let p = plan.proposal.expect("something to write");
    assert_eq!(p.changes.len(), 3);

    // skills-lock.json: the copied skill, hashed over its upstream bytes as the CLI hashes them.
    let v: Value = serde_json::from_str(&after(&p.changes, SKILLS_LOCK)).unwrap();
    assert_eq!(v["version"], 2);
    let tdd = &v["skills"]["tdd"];
    assert_eq!(tdd["source"], "acme/skills");
    assert_eq!(tdd["sourceType"], "github");
    assert_eq!(tdd["skillPath"], "skills/tdd/SKILL.md");
    assert_eq!(tdd["commit"], SHA);
    assert_eq!(tdd["ref"], "main");
    assert!(tdd.get("sourceUrl").is_none());
    let upstream = BTreeMap::from([("SKILL.md".to_owned(), TDD.as_bytes().to_vec())]);
    assert_eq!(tdd["computedHash"], skills_cli_hash(&upstream).as_str());
    assert!(
        v["skills"].get("old").is_none(),
        "a parked skill is left out"
    );
    assert!(after(&p.changes, SKILLS_LOCK).ends_with("}\n"));

    // marketplace.json: the plugin, as a git-subdir pinned to its commit.
    let m: Value = serde_json::from_str(&after(&p.changes, MARKETPLACE)).unwrap();
    assert_eq!(m["name"], "my-ws");
    assert_eq!(m["owner"]["name"], "my-ws");
    let fmt = &m["plugins"][0];
    assert_eq!(fmt["name"], "fmt");
    assert_eq!(fmt["source"]["source"], "git-subdir");
    assert_eq!(fmt["source"]["url"], "acme/skills");
    assert_eq!(fmt["source"]["path"], "plugins/fmt");
    assert_eq!(fmt["source"]["sha"], SHA);

    // apm.yml: both, readable by the APM adapter at their commits.
    let a = after(&p.changes, APM);
    let y: Value = serde_saphyr::from_str(&a).unwrap();
    let deps: Vec<crate::apm::Dep> = y["dependencies"]["apm"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| crate::apm::dep(s).unwrap())
        .collect();
    let keys: Vec<&str> = deps.iter().map(|d| d.key.as_str()).collect();
    assert_eq!(keys, ["acme/skills/skills/tdd", "acme/skills/plugins/fmt"]);
    assert!(deps.iter().all(|d| d.git_ref.as_deref() == Some(SHA)));

    // The local rule has no repository to name.
    assert!(
        plan.report
            .left_out
            .iter()
            .any(|l| l.item == "rules/mine.md" && l.why == "origin unknown")
    );
}

#[test]
fn existing_files_keep_what_they_have_and_only_gain_lines() {
    let (_d, root, lock) = ws();
    let skills = "{\n  \"skills\": {\n    \"tdd\": {\n      \"source\": \"someone/else\",\n      \"sourceType\": \"github\",\n      \"computedHash\": \"\"\n    }\n  },\n  \"version\": 2\n}\n";
    write(&root, SKILLS_LOCK, skills);
    let market = "{\n    \"name\": \"team\",\n    \"owner\": {\"name\": \"Team\"},\n    \"plugins\": [\n        {\"name\": \"ours\", \"source\": \"./plugins/ours\"}\n    ]\n}\n";
    write(&root, MARKETPLACE, market);
    let apm = "name: team\nversion: 2.0.0\n# what we use\ndependencies:\n  apm:\n    - acme/skills/skills/tdd#v1  # pinned by hand\n  mcp:\n    - io.github.x/y\nscripts:\n  go: run\n";
    write(&root, APM, apm);

    let plan = export(&root, &lock, &Format::ALL).unwrap();
    let p = plan.proposal.expect("the plugin is new to two files");

    // skills-lock.json already lists tdd: left as it is, so the file doesn't change.
    assert!(p.changes.iter().all(|c| c.path != SKILLS_LOCK));
    assert!(
        plan.report
            .left_out
            .iter()
            .any(|l| l.file == SKILLS_LOCK && l.why.contains("already lists tdd"))
    );

    // The marketplace keeps its own order, spacing and entry, and gains fmt at the end.
    let m = after(&p.changes, MARKETPLACE);
    assert!(m.starts_with("{\n    \"name\": \"team\",\n    \"owner\": {\"name\": \"Team\"},\n    \"plugins\": [\n        {\"name\": \"ours\", \"source\": \"./plugins/ours\"},\n        {\n"));
    let v: Value = serde_json::from_str(&m).unwrap();
    assert_eq!(v["plugins"][1]["name"], "fmt");
    assert_eq!(v["plugins"].as_array().unwrap().len(), 2);

    // apm.yml keeps its comments, its hand pin and its other lists, and gains the plugin.
    let a = after(&p.changes, APM);
    assert!(a.contains("# what we use\n"));
    assert!(a.contains("    - acme/skills/skills/tdd#v1  # pinned by hand\n"));
    assert!(a.contains("  mcp:\n    - io.github.x/y\nscripts:\n  go: run\n"));
    let y: Value = serde_saphyr::from_str(&a).unwrap();
    let keys: Vec<String> = y["dependencies"]["apm"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| crate::apm::dep(s).unwrap().key)
        .collect();
    assert_eq!(keys, ["acme/skills/skills/tdd", "acme/skills/plugins/fmt"]);
}

#[test]
fn an_export_that_adds_nothing_proposes_nothing() {
    let (_d, root, lock) = ws();
    let first = export(&root, &lock, &Format::ALL)
        .unwrap()
        .proposal
        .unwrap();
    for c in &first.changes {
        std::fs::create_dir_all(root.join(&c.path).parent().unwrap()).unwrap();
        std::fs::write(root.join(&c.path), &c.after).unwrap();
    }
    let again = export(&root, &lock, &Format::ALL).unwrap();
    assert!(again.proposal.is_none());
}

#[test]
fn a_gone_source_still_gives_its_items_an_origin() {
    let (_d, root, mut lock) = ws();
    let gone = lock.sources.remove(0);
    let (changes, _) = changes(&root, &lock, &[gone], &[Format::Marketplace]).unwrap();
    let v: Value = serde_json::from_str(&after(&changes, MARKETPLACE)).unwrap();
    assert_eq!(v["plugins"][0]["name"], "fmt");
}

#[test]
fn a_skills_lock_of_another_version_is_left_as_it_is() {
    let (_d, root, lock) = ws();
    write(&root, SKILLS_LOCK, "{\"version\": 3, \"skills\": {}}\n");
    let plan = export(&root, &lock, &[Format::SkillsLock]).unwrap();
    assert!(plan.proposal.is_none());
    assert!(plan.report.left_out[0].why.contains("version 3"));
}

/// The value the skills CLI 1.12.1's own `computeSkillFolderHash` gives for this folder: a CRLF
/// SKILL.md, a nested file, and a `metadata.json` and `.git` folder it leaves out.
#[test]
fn the_skills_cli_hash_matches_the_cli() {
    let files = BTreeMap::from([
        (
            "SKILL.md".to_owned(),
            b"---\r\nname: tdd\r\n---\r\nTest first.\r\n".to_vec(),
        ),
        ("sub/b.md".to_owned(), b"b\n".to_vec()),
        ("metadata.json".to_owned(), b"x".to_vec()),
        (".git/HEAD".to_owned(), b"g".to_vec()),
    ]);
    assert_eq!(
        skills_cli_hash(&files),
        "5ab302aebc5caa0a661dfa474e09e74f2cc7bd06ed66f7d2b00be7f75060d73d"
    );
}

#[test]
fn apm_lines_go_into_each_shape_of_manifest() {
    let specs = ["acme/x#abc".to_owned()];
    assert_eq!(
        insert_apm("name: a\n", &specs).unwrap(),
        "name: a\ndependencies:\n  apm:\n    - \"acme/x#abc\"\n"
    );
    assert_eq!(
        insert_apm("dependencies:\n  mcp:\n    - y\n", &specs).unwrap(),
        "dependencies:\n  apm:\n    - \"acme/x#abc\"\n  mcp:\n    - y\n"
    );
    assert_eq!(
        insert_apm("dependencies:\n  apm:\n  - a/b\nname: z\n", &specs).unwrap(),
        "dependencies:\n  apm:\n  - a/b\n  - \"acme/x#abc\"\nname: z\n"
    );
    assert!(insert_apm("dependencies:\n  apm: [a/b]\n", &specs).is_none());
}
