//! Exit test X18 (Stage L item L6.8; security review LS20): every generated workspace passes all
//! checks, including `seed.provenance`, and no bundled item lacks a licence that allows use.
//!
//! For each of the nine starter personas this builds the workspace a person would get: Create's
//! base, the persona's Synapse defaults, and its bundle's items (the base's too), read offline
//! from the committed catalog and its pins. The items' files come from fixtures that stand in for
//! each pinned source, so the test needs no network. Each workspace is written, indexed, and run
//! through every check.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sy_model::seed::{self, ORIGIN_CATALOG, ORIGIN_DEFAULT};
use sy_model::sources::{ItemKind, Mode};
use sy_plan::create::{Adopted, AdoptedFile, Spec, build};
use sy_source::catalog::bundle::{Bundle, BundleItem, bundles};
use sy_source::catalog::licence::{Class, class};
use sy_source::catalog::{Catalog, DIR};

const DATE: &str = "2026-11-16";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn slug(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    s.split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// A skill as a fixture source would hold it.
fn skill(name: &str, what: &str) -> String {
    format!(
        "---\nname: {name}\ndescription: \"A fixture standing in for the pinned {what}. Use for {}.\"\nmetadata:\n  tier: cross-cutting\n  triggers: \"{}\"\n---\n\n# {name}\n\nThe pinned item's text goes here; this fixture keeps the test offline.\n",
        name.replace('-', " "),
        name.replace('-', " ")
    )
}

/// One bundle item as Create receives it: copied from its fixture to where its kind lives, or, for
/// a connector, linked in place. Add-ons stay off and aren't placed.
fn adopted(i: &BundleItem) -> Option<Adopted> {
    if !i.on {
        return None;
    }
    let name = slug(&i.name);
    let what = format!("{} from {}", i.provenance.path, i.provenance.source);
    let (place, files) = match i.kind {
        ItemKind::McpServer => (None, Vec::new()),
        ItemKind::Skill => (
            Some(format!("03-skills/{name}")),
            vec![AdoptedFile {
                path: "SKILL.md".to_owned(),
                text: skill(&name, &what),
            }],
        ),
        ItemKind::Plugin => (
            Some(format!("03-skills/{name}")),
            vec![
                AdoptedFile {
                    path: ".claude-plugin/plugin.json".to_owned(),
                    text: format!("{{\n  \"name\": \"{name}\"\n}}\n"),
                },
                AdoptedFile {
                    path: "SKILL.md".to_owned(),
                    text: skill(&name, &what),
                },
            ],
        ),
        ItemKind::Folder => (
            Some(format!("00-bootstrap/templates/{name}")),
            vec![AdoptedFile {
                path: "note.md".to_owned(),
                text: "---\ntitle: \"\"\n---\n\n# {{title}}\n".to_owned(),
            }],
        ),
        other => panic!("{}: no place for a {other:?} yet", i.name),
    };
    let mut entry = i
        .provenance
        .lock_entry(i.kind, &i.name, DATE, place.as_deref());
    // The fixture files stand in for the pinned item, so the pin is their hash (the drift audit,
    // L2.5, compares each copy with its pin; the catalog's real hash is of the upstream bytes).
    if place.is_some() {
        let refs: Vec<(&str, &[u8])> = files
            .iter()
            .map(|f| (f.path.as_str(), f.text.as_bytes()))
            .collect();
        entry.hash = sy_model::sources::folder_hash(&refs);
    }
    Some(Adopted {
        place,
        files,
        entry,
        location: Some(i.provenance.location.clone()),
    })
}

/// The spec a person who picked this persona gets: no answers of their own, so everything in the
/// workspace comes from Create, the defaults or the catalog.
fn spec(b: &Bundle) -> Spec {
    let mut s: Spec = serde_json::from_value(serde_json::json!({
        "id": format!("x18-{}", b.id),
        "name": "Ada Lovelace",
        "handle": "ada",
    }))
    .unwrap();
    s.defaults = b.defaults.iter().map(|d| d.id.clone()).collect();
    s.adopted = b.items.iter().filter_map(adopted).collect();
    s
}

/// Writes, indexes and checks one workspace. Returns every issue, and the index's files.
fn checked(spec: &Spec, dest: &Path) -> (Vec<sy_check::Issue>, Vec<sy_index::FileRow>) {
    let plan = build(spec, DATE).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
    sy_plan::write(&plan, None, dest).unwrap();
    let mut ix =
        sy_index::Index::open_in_memory(dest, sy_plan::dialect::layout("snds-workspace").unwrap())
            .unwrap();
    ix.refresh().unwrap();
    let report = sy_check::run(&ix).unwrap();
    assert!(report.migrated);
    (report.issues, ix.files().unwrap())
}

fn catalog() -> Catalog {
    Catalog::load(&repo().join(DIR)).expect("the committed catalog reads")
}

#[test]
fn x18_every_personas_workspace_passes_every_check_including_provenance() {
    let all = bundles(&catalog());
    assert_eq!(all.len(), 9, "nine starter personas");
    let out = tempfile::tempdir().unwrap();
    for b in &all {
        // No bundled item lacks a licence that allows use: on means a bundle licence, an add-on
        // at least an add-on licence.
        for i in &b.items {
            let c = class(&i.provenance.licence);
            assert!(
                if i.on {
                    c == Class::Bundle
                } else {
                    c != Class::Never
                },
                "{}: {} is {}",
                b.id,
                i.name,
                i.provenance.licence
            );
        }

        let spec = spec(b);
        let dest = out.path().join(&b.id);
        let (issues, files) = checked(&spec, &dest);
        let shown: Vec<String> = issues
            .iter()
            .map(|i| format!("{:?} {} {:?}: {}", i.severity, i.check, i.nodes, i.summary))
            .collect();
        assert!(shown.is_empty(), "{}: {shown:#?}", b.id);

        // The record covers everything that came from somewhere: with no answers of the person's
        // own, every skill, tool, plugin, framework and knowledge file was placed by Create from
        // a default or the catalog, and says which.
        let seed =
            seed::from_manifest(&std::fs::read_to_string(dest.join("workspace.json")).unwrap())
                .unwrap()
                .expect("Create records the seed");
        let guarded: Vec<&str> = files
            .iter()
            .filter(|f| {
                matches!(
                    f.node_type.as_deref(),
                    Some("skill" | "tool" | "plugin" | "framework" | "knowledge")
                ) && !sy_check::is_template_path(&f.path)
                    // The filing rules say where they came from in a record of their own.
                    && !f.path.starts_with(sy_plan::filing::DIR)
            })
            .map(|f| f.path.as_str())
            .collect();
        assert!(!guarded.is_empty(), "{}", b.id);
        assert!(dest.join(sy_plan::filing::RECORD).is_file(), "{}", b.id);
        for path in &guarded {
            let rec = seed
                .file(path)
                .unwrap_or_else(|| panic!("{}: {path} has no recorded origin", b.id));
            assert!(
                [ORIGIN_DEFAULT, ORIGIN_CATALOG].contains(&rec.origin.as_str()),
                "{}: {path}",
                b.id
            );
        }
        // Every catalog copy is pinned in the workspace's lock with a licence that allows use;
        // every default the bundle names is recorded.
        let lock = sy_model::sources::parse(
            &std::fs::read_to_string(dest.join(sy_model::sources::FILE)).unwrap(),
        )
        .unwrap();
        assert!(
            lock.entries
                .iter()
                .all(|e| sy_model::licence::allows_use(&e.licence) && e.commit.is_some())
        );
        for rec in seed.files.iter().filter(|f| f.origin == ORIGIN_CATALOG) {
            assert!(
                lock.entries.iter().any(|e| e.mode == Mode::Copy
                    && e.path
                        .as_deref()
                        .is_some_and(|p| seed::covers(p, &rec.path))),
                "{}: {} unpinned",
                b.id,
                rec.path
            );
        }
        for d in &b.defaults {
            for f in &sy_plan::defaults::get(&d.id).unwrap().files {
                let target = f.target().unwrap();
                let rec = seed.file(target);
                assert!(
                    rec.is_some_and(|r| r.origin == ORIGIN_DEFAULT),
                    "{}: {} ({target}) isn't recorded",
                    b.id,
                    d.id
                );
            }
        }
        let on = b.items.iter().filter(|i| i.on).count();
        assert_eq!(
            lock.entries.len(),
            on,
            "{}: one pin per item that's on",
            b.id
        );
    }
}

#[test]
fn x18_the_check_catches_a_generated_item_without_an_allowed_origin() {
    // The same workspace, tampered with as a leak would look: a default's stamp gone, and a copy
    // whose pin carries a licence that doesn't allow use. seed.provenance must fail both.
    let all = bundles(&catalog());
    let b = all
        .iter()
        .find(|b| b.default)
        .expect("the everyday persona");
    let mut spec = spec(b);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("tampered");
    let (issues, _) = checked(&spec, &dest);
    assert!(issues.is_empty(), "{issues:#?}");

    let gate = dest.join("03-skills/done-gate/SKILL.md");
    let text = std::fs::read_to_string(&gate).unwrap();
    std::fs::write(&gate, text.replace("  origin: starter-default\n", "")).unwrap();
    let copy = spec
        .adopted
        .iter_mut()
        .find(|a| a.entry.mode == Mode::Copy)
        .unwrap();
    let placed = copy.entry.path.clone().unwrap();
    let mut lock = sy_model::sources::parse(
        &std::fs::read_to_string(dest.join(sy_model::sources::FILE)).unwrap(),
    )
    .unwrap();
    for e in &mut lock.entries {
        if e.path.as_deref() == Some(placed.as_str()) {
            e.licence = "CC-BY-NC-4.0".to_owned();
        }
    }
    std::fs::write(dest.join(sy_model::sources::FILE), lock.to_text()).unwrap();

    let mut ix =
        sy_index::Index::open_in_memory(&dest, sy_plan::dialect::layout("snds-workspace").unwrap())
            .unwrap();
    ix.refresh().unwrap();
    let report = sy_check::run(&ix).unwrap();
    let failing: BTreeSet<String> = report
        .issues
        .iter()
        .filter(|i| i.check == "seed.provenance" && i.severity == sy_check::Severity::High)
        .flat_map(|i| i.nodes.clone())
        .collect();
    assert!(
        failing.contains("03-skills/done-gate/SKILL.md"),
        "{failing:?}"
    );
    assert!(failing.contains(&placed), "{failing:?}");
    assert!(
        failing
            .iter()
            .any(|p| seed::covers(&placed, p) && *p != placed),
        "the copy's own files fail too: {failing:?}"
    );

    // Create itself refuses to place an item whose licence doesn't allow use.
    let mut spec = self::spec(b);
    spec.adopted[0].entry.licence = "NONE".to_owned();
    assert!(
        build(&spec, DATE)
            .unwrap_err()
            .contains("doesn't allow use")
    );
}
