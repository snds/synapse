use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::*;
use crate::create::{Spec, build, specs};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A persona manifest's id, number, and the defaults it names (id and part).
type PersonaDefaults = (String, u64, Vec<(String, String)>);

/// Each persona manifest, base (number 0) first.
fn personas() -> Vec<PersonaDefaults> {
    let dir = repo().join("catalog/starter/personas");
    let mut out = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "json") {
            let v: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
            let ds = v["defaults"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| {
                    (
                        d["id"].as_str().unwrap().to_owned(),
                        d["part"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            out.push((
                v["id"].as_str().unwrap().to_owned(),
                v["number"].as_u64().unwrap(),
                ds,
            ));
        }
    }
    out.sort_by_key(|(_, n, _)| *n);
    out
}

fn person() -> Spec {
    let text = std::fs::read_to_string(repo().join("corpus/t2/profiles.json")).unwrap();
    specs(&text).unwrap().remove(0)
}

#[test]
fn the_manifest_matches_the_template_files() {
    let m = manifest();
    assert_eq!(m.version, 1);
    assert_eq!(m.licence, LICENCE);
    let root = repo().join("templates/defaults");
    // Every file on disk is compiled in, byte for byte, and the other way round.
    let mut on_disk = BTreeSet::new();
    let mut stack = vec![root.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if !matches!(rel.as_str(), "defaults.json" | "README.md" | "LICENSE") {
                    on_disk.insert(rel);
                }
            }
        }
    }
    let compiled: BTreeSet<String> = TEMPLATES.iter().map(|(p, _)| (*p).to_owned()).collect();
    assert_eq!(on_disk, compiled, "templates/defaults and TEMPLATES differ");
    for (p, t) in TEMPLATES {
        assert_eq!(std::fs::read_to_string(root.join(p)).unwrap(), *t, "{p}");
    }
    // Ids are unique; every file has one shape; every template is used once.
    let mut ids = BTreeSet::new();
    let mut used = BTreeSet::new();
    for d in &m.defaults {
        assert!(ids.insert(d.id.as_str()), "{} twice", d.id);
        assert!(!d.files.is_empty(), "{}: no files", d.id);
        for f in &d.files {
            let shape = (
                f.template.is_some(),
                f.place.is_some(),
                f.into.is_some(),
                f.create.is_some(),
            );
            assert!(
                matches!(
                    shape,
                    (true, true, false, false)
                        | (true, false, true, false)
                        | (false, false, false, true)
                ),
                "{}: {f:?}",
                d.id
            );
            if let Some(t) = &f.template {
                assert!(template(t).is_some(), "{}: {t}", d.id);
                assert!(used.insert(t.clone()), "{t} used twice");
            }
        }
    }
    assert_eq!(used, compiled, "a template no default uses");
}

#[test]
fn the_manifest_matches_its_schema() {
    let schemas = sy_model::schema::Schemas::load().unwrap();
    let v: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(schemas.validate("starter-defaults", &v), Ok(()));
}

#[test]
fn every_default_a_persona_names_is_written_and_nothing_else() {
    let mut named: BTreeMap<String, String> = BTreeMap::new();
    for (persona, _, ds) in personas() {
        for (id, part) in ds {
            if let Some(p) = named.insert(id.clone(), part.clone()) {
                assert_eq!(p, part, "{persona}: {id}'s part");
            }
        }
    }
    let ours: BTreeMap<String, String> = manifest()
        .defaults
        .iter()
        .map(|d| (d.id.clone(), d.part.clone()))
        .collect();
    assert_eq!(named, ours);
    // The two with no row in 18a §4 are written, and say so.
    for id in ["adr-folder", "analysis-log"] {
        assert!(get(id).unwrap().gap.contains("no row"), "{id}");
    }
}

#[test]
fn the_templates_hold_nobodys_library_or_the_apps_name() {
    // D252: written fresh. No owner's name, handle or numbered project, and the app's name
    // only through the stamp (its one home is brand/brand.json).
    let app = app_name().to_lowercase();
    for (p, t) in TEMPLATES {
        let low = t.to_lowercase();
        for bad in ["sean", "snds", "07-projects/2", app.as_str()] {
            assert!(!low.contains(bad), "{p} contains {bad:?}");
        }
    }
}

#[test]
fn a_stamp_says_where_a_file_came_from() {
    let skill = template("done-gate/SKILL.md").unwrap();
    let s = stamp("03-skills/done-gate/SKILL.md", skill, "done-gate");
    assert!(s.starts_with("---\nname: done-gate\n"), "{s}");
    assert!(
        s.contains("\nlicense: CC0-1.0\nmetadata:\n  origin: starter-default\n  default: done-gate\n  tier: cross-cutting\n"),
        "{s}"
    );
    assert!(s.contains("# Done means checked\n\n> **"), "{s}");
    assert!(is_stamped(&s));
    assert_eq!(
        stamp("03-skills/done-gate/SKILL.md", &s, "x"),
        s,
        "once only"
    );

    let note = stamp("06-context/x.md", "# A note\n\nText.\n", "para");
    assert!(
        note.starts_with(
            "---\norigin: starter-default\ndefault: para\nlicense: CC0-1.0\n---\n\n# A note\n\n> **"
        ),
        "{note}"
    );
    let fm = stamp(
        "06-context/adr/README.md",
        "---\ntitle: \"\"\n---\n\n# T\n",
        "adr-folder",
    );
    assert!(fm.starts_with("---\norigin: starter-default\ndefault: adr-folder\nlicense: CC0-1.0\ntitle: \"\"\n---\n"), "{fm}");
    // A template isn't stamped: a note made from it would copy the stamp (L6.8).
    let template = "---\ntitle: \"\"\n---\n\n# T\n";
    assert_eq!(
        stamp("00-bootstrap/templates/adr.md", template, "adr-folder"),
        template
    );
    assert_eq!(
        stamp("06-context/change-ledger.jsonl", "", "change-ledger"),
        ""
    );
}

#[test]
fn an_unknown_default_is_refused() {
    let mut s = person();
    s.defaults = vec!["done-gate".to_owned(), "nope".to_owned()];
    assert!(build(&s, "2026-11-16").unwrap_err().contains("nope"));
    let mut s = person();
    s.skills[0].name = "done-gate".to_owned();
    s.skills[0].hub = None;
    s.defaults = vec!["done-gate".to_owned()];
    assert!(
        build(&s, "2026-11-16")
            .unwrap_err()
            .contains("starter defaults")
    );
}

/// Builds and writes a workspace with these defaults, and returns every check issue but the
/// person's own skill outlines.
fn checked(spec: &Spec, dest: &Path) -> Vec<String> {
    let plan = build(spec, "2026-11-16").unwrap();
    assert_eq!(build(spec, "2026-11-16").unwrap(), plan, "deterministic");
    crate::write(&plan, None, dest).unwrap();
    assert_eq!(crate::dialect::detect(dest).dialect, "snds-workspace");
    let inv = crate::inventory::inventory(dest, None).unwrap();
    assert_eq!(inv.unknown, Vec::<String>::new(), "every file typed");
    let mut ix =
        sy_index::Index::open_in_memory(dest, crate::dialect::layout("snds-workspace").unwrap())
            .unwrap();
    ix.refresh().unwrap();
    let report = sy_check::run(&ix).unwrap();
    assert!(report.migrated);
    report
        .issues
        .iter()
        .filter(|i| i.check != "skills.outline")
        .map(|i| format!("{:?} {} {:?}: {}", i.severity, i.check, i.nodes, i.summary))
        .collect()
}

#[test]
fn every_personas_workspace_passes_every_check() {
    let all = personas();
    let base: Vec<String> = all[0].2.iter().map(|(id, _)| id.clone()).collect();
    assert_eq!(all[0].1, 0, "the base first");
    let out = tempfile::tempdir().unwrap();
    let mut every: Vec<String> = Vec::new();
    for (persona, _, ds) in all.iter().skip(1) {
        let mut spec = person();
        spec.defaults = base.clone();
        spec.defaults.extend(ds.iter().map(|(id, _)| id.clone()));
        every.extend(spec.defaults.iter().cloned());
        let dest = out.path().join(persona);
        let issues = checked(&spec, &dest);
        assert!(issues.is_empty(), "{persona}: {issues:#?}");

        // Each default's files are there, recorded in the seed and stamped (templates aren't, so a
        // note made from one doesn't copy it); its skills route.
        let router = sy_route::Router::load(&dest);
        let seed = sy_model::seed::from_manifest(
            &std::fs::read_to_string(dest.join("workspace.json")).unwrap(),
        )
        .unwrap()
        .unwrap();
        for d in resolve(&spec.defaults).unwrap() {
            for f in &d.files {
                let target = f.target().unwrap();
                let text = std::fs::read_to_string(dest.join(target)).unwrap();
                let rec = seed
                    .file(target)
                    .unwrap_or_else(|| panic!("{persona}: {target}"));
                assert_eq!(rec.origin, ORIGIN, "{persona}: {target}");
                if sy_check::is_template_path(target) {
                    assert!(!is_stamped(&text), "{persona}: {target} stamped");
                    assert_eq!(rec.default.as_deref(), Some(d.id.as_str()));
                    continue;
                }
                if target.ends_with(".md") {
                    assert!(is_stamped(&text), "{persona}: {target} unstamped");
                    assert!(
                        text.contains(&format!("default: {}", d.id))
                            || text.contains("default: starter-contract"),
                        "{persona}: {target}"
                    );
                }
                if let Some(name) = target
                    .strip_prefix("03-skills/")
                    .and_then(|p| p.strip_suffix("/SKILL.md"))
                {
                    let first = text
                        .lines()
                        .find_map(|l| l.strip_prefix("  triggers: "))
                        .unwrap()
                        .trim_matches('"')
                        .split(',')
                        .next()
                        .unwrap()
                        .trim()
                        .to_owned();
                    let ls = router.load_set(&first);
                    assert!(
                        ls.load.iter().any(|n| n == name),
                        "{persona}: {first:?} loads {:?}",
                        ls.load
                    );
                }
            }
        }
        let agents = std::fs::read_to_string(dest.join("AGENTS.md")).unwrap();
        assert!(agents.contains("## Never without asking"), "{persona}");
        assert!(agents.contains("## How this workspace runs"), "{persona}");
        assert!(!agents.contains("{{"), "{persona}: {agents}");
    }
    // Every default at once, too.
    let mut spec = person();
    spec.defaults = every;
    let issues = checked(&spec, &out.path().join("all"));
    assert!(issues.is_empty(), "all: {issues:#?}");
}

#[test]
fn without_defaults_only_the_pattern_skills_are_stamped() {
    // The five pattern skills are in every workspace, written fresh by Create, so they're always
    // stamped as Synapse defaults (L6.8). Nothing else changes. The filing rules are a template too,
    // but never stamped: their check compares the copy.
    let spec = person();
    let plan = build(&spec, "2026-11-16").unwrap();
    let stamped: BTreeSet<&str> = plan
        .files
        .iter()
        .filter(|f| f.source.kind == "template" && !f.path.starts_with(crate::filing::DIR))
        .map(|f| f.path.as_str())
        .collect();
    let patterns: BTreeSet<String> = crate::create::PATTERN_SKILLS
        .iter()
        .map(|(n, _)| format!("03-skills/{n}/SKILL.md"))
        .collect();
    assert_eq!(
        stamped,
        patterns.iter().map(String::as_str).collect::<BTreeSet<_>>()
    );
    let crate::Content::Text { text } = &plan
        .files
        .iter()
        .find(|f| f.path == "AGENTS.md")
        .unwrap()
        .content
    else {
        panic!()
    };
    assert!(!is_stamped(text));
    assert!(text.contains("## Finding the right skill"));
}
