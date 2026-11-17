//! The starter-persona catalog (L6.4; security review LS20; groundwork for X18). Every test runs
//! offline: the committed catalog is checked as data, and index time reads local git repositories
//! through a mirror folder.

mod common;

use std::path::{Path, PathBuf};

use serde_json::json;
use sy_source::Context;
use sy_source::catalog::bundle::{bundle, bundles};
use sy_source::catalog::index::{self, At, Options, Verdict};
use sy_source::catalog::licence::{self, Class};
use sy_source::catalog::{Catalog, Offer, public_location};

const APACHE: &str = "                                 Apache License\n                           Version 2.0, January 2004\n";
const MIT: &str = "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\nof this software.\n";
const SA: &str = "Attribution-ShareAlike 4.0 International\n";
const NC: &str = "Attribution-NonCommercial-ShareAlike 4.0 International\n";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed() -> Catalog {
    Catalog::load(&repo_root().join(sy_source::catalog::DIR)).expect("the committed catalog reads")
}

// ---------------------------------------------------------------- the committed catalog

#[test]
fn the_committed_catalog_meets_its_rules() {
    let c = committed();
    assert_eq!(c.check(), Vec::<String>::new());
    let ids: Vec<(u32, &str)> = c.starters().map(|p| (p.number, p.id.as_str())).collect();
    assert_eq!(
        ids,
        vec![
            (1, "everyday"),
            (2, "developer"),
            (3, "designer"),
            (4, "writer"),
            (5, "researcher"),
            (6, "product-manager"),
            (7, "data"),
            (8, "founder"),
            (9, "small-business"),
        ],
        "nine personas (D261), in 18a §3's order"
    );
    assert!(c.base().is_some());
    assert_eq!(
        c.starters()
            .filter(|p| p.default)
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>(),
        vec!["everyday"],
        "the everyday persona is the default (18a §3)"
    );
}

/// LS20: the bundles are built only from public, licensed sources; never from Sean's library.
#[test]
fn every_source_is_public_and_none_is_seans() {
    let c = committed();
    for s in &c.sources {
        public_location(&s.location).unwrap_or_else(|e| panic!("{}: {e}", s.id));
        assert!(!s.location.to_ascii_lowercase().starts_with("snds/"));
    }
}

/// X18 groundwork: no bundled item lacks a licence that allows use, and every one carries its
/// provenance (source, commit, path, hash, licence).
#[test]
fn every_bundled_item_is_pinned_licensed_and_has_provenance() {
    let c = committed();
    let all = bundles(&c);
    assert_eq!(all.len(), 9);
    for b in &all {
        assert!(b.counts.skills > 0, "{} bundles no skills", b.id);
        for i in &b.items {
            let p = &i.provenance;
            let class = licence::class(&p.licence);
            if i.on {
                assert_eq!(
                    class,
                    Class::Bundle,
                    "{}: {} is on with {}",
                    b.id,
                    i.name,
                    p.licence
                );
            } else {
                assert_ne!(
                    class,
                    Class::Never,
                    "{}: {} offered with {}",
                    b.id,
                    i.name,
                    p.licence
                );
            }
            assert_eq!(p.origin, "catalog");
            assert_eq!(p.commit.len(), 40, "{}: {} has no commit", b.id, i.name);
            assert!(p.hash.starts_with("sha256:") && p.hash.len() == 71);
            public_location(&p.location).unwrap();
        }
        for d in &b.defaults {
            assert_eq!(d.origin, "synapse-default");
        }
    }
}

/// The plan's rule that an item with no licence file is a link only: doc-coauthoring.
#[test]
fn an_unlicensed_skill_is_only_a_link() {
    let c = committed();
    let b = bundle(&c, "writer").unwrap();
    assert!(b.items.iter().all(|i| i.name != "doc-coauthoring"));
    assert!(b.links.iter().any(|l| l.name == "doc-coauthoring"));
}

#[test]
fn a_bundle_item_becomes_a_lock_entry() {
    let c = committed();
    let b = bundle(&c, "data").unwrap();
    let i = &b.items[0];
    let e = i
        .provenance
        .lock_entry(i.kind, &i.name, "2026-11-16", Some("skills/x"));
    let mut lock = sy_model::sources::SourcesLock::default();
    lock.entries.push(e);
    sy_model::sources::parse(&lock.to_text()).expect("a valid sources.lock entry");
}

// ---------------------------------------------------------------- rules, offline

/// A small catalog in a temp folder: sources.json, the base and one persona.
struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new(
        sources: serde_json::Value,
        base_items: serde_json::Value,
        items: serde_json::Value,
    ) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("starter");
        std::fs::create_dir_all(root.join("personas")).unwrap();
        std::fs::write(
            root.join("sources.json"),
            serde_json::to_string_pretty(&json!({"version": 1, "sources": sources})).unwrap(),
        )
        .unwrap();
        let persona = |id: &str, n: u32, default: bool, items: &serde_json::Value| {
            json!({"version": 1, "id": id, "number": n, "name": id, "summary": "s", "default": default,
                   "method": "m", "filing": "f", "gate": "g", "items": items, "defaults": [], "links": []})
        };
        std::fs::write(
            root.join("personas/0-base.json"),
            persona("base", 0, false, &base_items).to_string(),
        )
        .unwrap();
        std::fs::write(
            root.join("personas/1-one.json"),
            persona("one", 1, true, &items).to_string(),
        )
        .unwrap();
        Fixture { _dir: dir, root }
    }

    fn load(&self) -> Catalog {
        Catalog::load(&self.root).expect("loads")
    }
}

fn item(source: &str, path: &str, kind: &str, offer: &str, licence: &str) -> serde_json::Value {
    let part = if kind == "mcp-server" {
        "connector"
    } else {
        "skill"
    };
    json!({"source": source, "path": path, "kind": kind, "name": path, "part": part,
           "offer": offer, "licence": licence})
}

#[test]
fn a_local_folder_or_seans_library_is_refused() {
    assert!(public_location("anthropics/skills").is_ok());
    assert!(public_location("https://gitlab.com/x/y.git").is_ok());
    for bad in [
        "/Users/someone/Projects/Workspace",
        "./library",
        "~/Projects/Workspace",
        "file:///tmp/x",
        "snds/workspace",
        "SNDS/anything",
        "https://github.com/snds/workspace",
    ] {
        assert!(public_location(bad).is_err(), "{bad} should be refused");
    }
    // The schema refuses a local path before the rules run.
    let f = Fixture::new(
        json!([{"id": "mine", "location": "/Users/x/lib"}]),
        json!([]),
        json!([]),
    );
    assert!(Catalog::load(&f.root).is_err());
    // owner/repo passes the schema, but the rule refuses Sean's own.
    let f = Fixture::new(
        json!([{"id": "mine", "location": "snds/workspace"}]),
        json!([]),
        json!([]),
    );
    let problems = f.load().check();
    assert!(problems.iter().any(|p| p.contains("D252")), "{problems:?}");
}

#[test]
fn licences_must_fit_the_offer() {
    let f = Fixture::new(
        json!([{"id": "a", "location": "acme/a"}]),
        json!([]),
        json!([
            item("a", "ok", "skill", "bundle", "MIT"),
            item("a", "sa-on", "skill", "bundle", "CC-BY-SA-4.0"),
            item("a", "sa-offered", "skill", "add-on", "CC-BY-SA-4.0"),
            item("a", "nc-offered", "skill", "add-on", "CC-BY-NC-SA-4.0"),
            item("a", "none-offered", "skill", "add-on", "NONE"),
            item("a", "none-link", "skill", "link", "NONE"),
        ]),
    );
    let problems = f.load().check();
    let hit = |p: &str| problems.iter().any(|x| x.contains(&format!("a/{p}:")));
    assert!(!hit("ok"));
    assert!(hit("sa-on"), "share-alike can't be on (18a §1.2)");
    assert!(!hit("sa-offered"), "share-alike is fine as an add-on");
    assert!(
        hit("nc-offered"),
        "non-commercial is never copied (18a §1.3)"
    );
    assert!(hit("none-offered"), "no licence is never copied");
    assert!(!hit("none-link"), "anything may be a link");
}

#[test]
fn one_whole_method_and_at_most_three_connectors() {
    let f = Fixture::new(
        json!([{"id": "m1", "location": "acme/m1", "whole_method": true},
               {"id": "m2", "location": "acme/m2", "whole_method": true},
               {"id": "c", "location": "acme/c"}]),
        json!([item("c", "base-connector", "mcp-server", "bundle", "MIT")]),
        json!([
            item("m1", ".", "plugin", "bundle", "MIT"),
            item("m2", ".", "plugin", "bundle", "MIT"),
            item("c", "c1", "mcp-server", "bundle", "MIT"),
            item("c", "c2", "mcp-server", "bundle", "MIT"),
            item("c", "c3", "mcp-server", "bundle", "MIT"),
            item("c", "c4", "mcp-server", "bundle", "MIT"),
        ]),
    );
    let problems = f.load().check();
    assert!(
        problems.iter().any(|p| p.contains("2 whole methods")),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|p| p.contains("4 connectors")),
        "{problems:?}"
    );
    // The second method as an add-on is fine.
    let f = Fixture::new(
        json!([{"id": "m1", "location": "acme/m1", "whole_method": true},
               {"id": "m2", "location": "acme/m2", "whole_method": true}]),
        json!([]),
        json!([
            item("m1", ".", "plugin", "bundle", "MIT"),
            item("m2", ".", "plugin", "add-on", "MIT")
        ]),
    );
    assert_eq!(f.load().check(), Vec::<String>::new());
}

#[test]
fn an_item_named_twice_needs_one_licence() {
    let f = Fixture::new(
        json!([{"id": "a", "location": "acme/a"}]),
        json!([item("a", "x", "skill", "bundle", "MIT")]),
        json!([item("a", "x", "skill", "bundle", "Apache-2.0")]),
    );
    assert!(
        f.load()
            .check()
            .iter()
            .any(|p| p.contains("another manifest says"))
    );
}

// ---------------------------------------------------------------- index time, from a mirror

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn skill(root: &Path, rel: &str) {
    write(
        root,
        &format!("{rel}/SKILL.md"),
        &format!("---\nname: {rel}\ndescription: d\n---\nBody.\n"),
    );
}

/// A mirror with two upstream repositories, as git repositories with one commit each.
struct Mirror {
    _dir: tempfile::TempDir,
    mirror: PathBuf,
    cache: PathBuf,
}

impl Mirror {
    fn new() -> Mirror {
        let dir = tempfile::tempdir().unwrap();
        let mirror = dir.path().join("mirror");
        // acme/skills: no licence at the root; each skill carries its own, or none.
        let a = mirror.join("acme/skills");
        skill(&a, "skills/apache");
        write(&a, "skills/apache/LICENSE.txt", APACHE);
        skill(&a, "skills/unlicensed");
        skill(&a, "skills/share-alike");
        write(&a, "skills/share-alike/LICENSE", SA);
        common::git(&a, &["init", "--quiet"]);
        common::commit_all(&a, "first");
        // acme/tools: MIT at the root, a connector manifest and a folder.
        let t = mirror.join("acme/tools");
        write(&t, "LICENSE", MIT);
        write(&t, "server.json", "{\"name\": \"tools\"}\n");
        write(&t, "Templates/note.md", "# A note\n");
        common::git(&t, &["init", "--quiet"]);
        common::commit_all(&t, "first");
        let cache = dir.path().join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        Mirror {
            _dir: dir,
            mirror,
            cache,
        }
    }

    fn cx(&self, catalog: &Catalog) -> Context {
        Context::new(&catalog.dir, &self.cache)
    }

    fn opts(&self) -> Options {
        Options {
            mirror: Some(self.mirror.clone()),
        }
    }
}

fn mirror_catalog() -> Fixture {
    Fixture::new(
        json!([{"id": "acme-skills", "location": "acme/skills"},
               {"id": "acme-tools", "location": "acme/tools"}]),
        json!([item(
            "acme-tools",
            "server.json",
            "mcp-server",
            "bundle",
            "MIT"
        )]),
        json!([
            item(
                "acme-skills",
                "skills/apache",
                "skill",
                "bundle",
                "Apache-2.0"
            ),
            item(
                "acme-skills",
                "skills/share-alike",
                "skill",
                "add-on",
                "CC-BY-SA-4.0"
            ),
            item("acme-tools", "Templates", "folder", "bundle", "MIT"),
        ]),
    )
}

fn verdict<'a>(ix: &'a index::Index, path: &str) -> &'a Verdict {
    &ix.items
        .iter()
        .find(|i| i.path == path)
        .unwrap_or_else(|| panic!("{path}"))
        .verdict
}

/// LS20: the licence is read from each item's own files at index time, pinned with its commit and
/// hash, and only pinned items are bundled.
#[test]
fn pin_reads_each_items_licence_and_bundles_only_what_passes() {
    let m = Mirror::new();
    let f = mirror_catalog();
    let c = f.load();
    assert_eq!(c.check(), Vec::<String>::new());

    // Before pinning nothing is bundled: every item is a link that says so.
    let b = bundle(&c, "one").unwrap();
    assert!(b.items.is_empty());
    assert!(b.links.iter().all(|l| l.why.contains("sy catalog pin")));

    let pinned = index::pin(&c, &m.cx(&c), &m.opts(), "2026-11-16").unwrap();
    assert!(pinned.index.ok(false), "{:?}", pinned.index);
    assert_eq!(pinned.lock.entries.len(), 4);
    let apache = pinned
        .index
        .items
        .iter()
        .find(|i| i.path == "skills/apache")
        .unwrap();
    let detected = apache.detected.as_ref().unwrap();
    assert_eq!(detected.spdx, "Apache-2.0");
    assert_eq!(detected.file.as_deref(), Some("skills/apache/LICENSE.txt"));
    let tools = pinned
        .index
        .items
        .iter()
        .find(|i| i.path == "server.json")
        .unwrap();
    assert_eq!(
        tools.detected.as_ref().unwrap().file.as_deref(),
        Some("LICENSE")
    );
    // The lock keeps the real location, never the mirror's.
    assert!(
        pinned
            .lock
            .sources
            .iter()
            .all(|s| s.location.starts_with("acme/") && s.muted)
    );
    index::write_lock(&f.root, &pinned.lock).unwrap();

    let c = f.load();
    assert_eq!(c.check(), Vec::<String>::new());
    let b = bundle(&c, "one").unwrap();
    let names: Vec<(&str, bool)> = b
        .items
        .iter()
        .map(|i| (i.provenance.path.as_str(), i.on))
        .collect();
    assert_eq!(
        names,
        vec![
            ("server.json", true),
            ("skills/apache", true),
            ("skills/share-alike", false),
            ("Templates", true)
        ]
    );
    for i in &b.items {
        assert_eq!(i.provenance.commit.len(), 40);
    }
    // Index time at the pins: everything holds.
    let ix = index::index(&c, &m.cx(&c), &m.opts(), At::Pinned);
    assert!(ix.ok(true), "{ix:?}");
}

#[test]
fn a_declared_licence_the_files_dont_carry_is_never_pinned() {
    let m = Mirror::new();
    let f = Fixture::new(
        json!([{"id": "acme-skills", "location": "acme/skills"}]),
        json!([]),
        json!([
            // Declared MIT, but the skill has no licence file anywhere (18a §1.1).
            item("acme-skills", "skills/unlicensed", "skill", "bundle", "MIT"),
            // Declared right, but a share-alike licence can't be on.
            item(
                "acme-skills",
                "skills/apache",
                "skill",
                "bundle",
                "Apache-2.0"
            ),
            item("acme-skills", "skills/missing", "skill", "bundle", "MIT"),
            item("acme-skills", "skills", "plugin", "add-on", "MIT"),
        ]),
    );
    let c = f.load();
    let pinned = index::pin(&c, &m.cx(&c), &m.opts(), "2026-11-16").unwrap();
    assert_eq!(
        verdict(&pinned.index, "skills/unlicensed"),
        &Verdict::LicenceDiffers {
            declared: "MIT".into(),
            found: "NONE".into()
        }
    );
    assert_eq!(verdict(&pinned.index, "skills/apache"), &Verdict::Ok);
    assert_eq!(verdict(&pinned.index, "skills/missing"), &Verdict::Missing);
    assert_eq!(
        verdict(&pinned.index, "skills"),
        &Verdict::WrongKind {
            expected: sy_model::sources::ItemKind::Plugin
        }
    );
    assert_eq!(pinned.lock.entries.len(), 1);
}

/// A source that loses its licence drops out of the next build's bundles (18a §3), and a change
/// upstream shows as drift until it is pinned again.
#[test]
fn a_licence_change_upstream_drops_the_item_from_the_bundles() {
    let m = Mirror::new();
    let f = mirror_catalog();
    let c = f.load();
    let pinned = index::pin(&c, &m.cx(&c), &m.opts(), "2026-11-16").unwrap();
    index::write_lock(&f.root, &pinned.lock).unwrap();

    // Upstream relicenses the skill as non-commercial.
    let a = m.mirror.join("acme/skills");
    write(&a, "skills/apache/LICENSE.txt", NC);
    common::commit_all(&a, "relicense");

    // Index at the pins still reads the pinned commit: nothing changed there.
    let c = f.load();
    let ix = index::index(&c, &m.cx(&c), &m.opts(), At::Pinned);
    assert!(ix.ok(true), "{ix:?}");

    // The next pin reads the head: the item loses its pin and becomes a link.
    let again = index::pin(&c, &m.cx(&c), &m.opts(), "2026-11-17").unwrap();
    assert_eq!(again.dropped, vec!["acme-skills/skills/apache".to_owned()]);
    assert!(matches!(
        verdict(&again.index, "skills/apache"),
        Verdict::LicenceDiffers { found, .. } if found == "CC-BY-NC-SA-4.0"
    ));
    index::write_lock(&f.root, &again.lock).unwrap();
    let c = f.load();
    let b = bundle(&c, "one").unwrap();
    assert!(b.items.iter().all(|i| i.provenance.path != "skills/apache"));
    assert!(b.links.iter().any(|l| l.name == "skills/apache"));
}

#[test]
fn a_changed_pin_shows_as_drift() {
    let m = Mirror::new();
    let f = mirror_catalog();
    let c = f.load();
    let mut pinned = index::pin(&c, &m.cx(&c), &m.opts(), "2026-11-16").unwrap();
    let e = pinned
        .lock
        .entries
        .iter_mut()
        .find(|e| e.item.path == "Templates")
        .unwrap();
    e.hash = format!("sha256:{}", "0".repeat(64));
    index::write_lock(&f.root, &pinned.lock).unwrap();
    let c = f.load();
    let ix = index::index(&c, &m.cx(&c), &m.opts(), At::Pinned);
    assert!(matches!(verdict(&ix, "Templates"), Verdict::Drift { .. }));
    assert!(!ix.ok(false));
}

/// One unreachable source never stops the rest, and keeps its old pins.
#[test]
fn an_unreachable_source_keeps_its_pins_and_stops_nothing_else() {
    let m = Mirror::new();
    let f = mirror_catalog();
    let c = f.load();
    let pinned = index::pin(&c, &m.cx(&c), &m.opts(), "2026-11-16").unwrap();
    index::write_lock(&f.root, &pinned.lock).unwrap();

    std::fs::remove_dir_all(m.mirror.join("acme/tools")).unwrap();
    let fresh_cache = tempfile::tempdir().unwrap();
    let c = f.load();
    let cx = Context::new(&c.dir, fresh_cache.path());
    let again = index::pin(&c, &cx, &m.opts(), "2026-11-17").unwrap();
    assert!(matches!(
        verdict(&again.index, "server.json"),
        Verdict::SourceFailed { .. }
    ));
    assert_eq!(verdict(&again.index, "skills/apache"), &Verdict::Ok);
    assert_eq!(again.kept.len(), 2);
    assert_eq!(again.lock.entries.len(), 4);
}

#[test]
fn offers_serialise_as_the_schema_spells_them() {
    assert_eq!(serde_json::to_value(Offer::AddOn).unwrap(), json!("add-on"));
}

// ---------------------------------------------------------------- the build's own copy (L6.6)

#[test]
fn the_builtin_catalog_is_the_committed_one_file_for_file() {
    // The app reads the catalog it was built with; it must be every file in the folder, unchanged.
    let dir = repo_root().join(sy_source::catalog::DIR);
    let mut on_disk: Vec<String> = std::fs::read_dir(dir.join(sy_source::catalog::PERSONAS))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".json"))
        .collect();
    on_disk.sort();
    let built: Vec<String> = sy_source::catalog::BUILTIN_PERSONAS
        .iter()
        .map(|(n, _)| (*n).to_owned())
        .collect();
    assert_eq!(
        built, on_disk,
        "add the new persona file to BUILTIN_PERSONAS"
    );
    let b = Catalog::builtin().expect("the builtin catalog reads");
    let c = committed();
    assert_eq!(b.personas, c.personas);
    assert_eq!(b.sources, c.sources);
    assert_eq!(b.lock, c.lock);
    assert_eq!(b.check(), Vec::<String>::new());
}
