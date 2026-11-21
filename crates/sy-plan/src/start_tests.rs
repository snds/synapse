use std::collections::BTreeSet;

use super::*;
use crate::create::build;

const DATE: &str = "2026-11-16";

fn catalog() -> Catalog {
    Catalog::builtin().expect("the builtin catalog reads")
}

fn ada() -> Person {
    Person {
        name: "Ada Lovelace".to_owned(),
        handle: String::new(),
    }
}

/// Writes a plan, indexes it and runs every check: the critical and high issues (the Create gate).
fn gate(plan: &crate::Plan) -> Vec<String> {
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("ws");
    crate::write(plan, None, &dest).unwrap();
    let mut ix =
        sy_index::Index::open_in_memory(&dest, crate::dialect::layout("snds-workspace").unwrap())
            .unwrap();
    ix.refresh().unwrap();
    sy_check::run(&ix)
        .unwrap()
        .issues
        .into_iter()
        .filter(|i| i.severity <= sy_check::Severity::High)
        .map(|i| format!("{} {:?}: {}", i.check, i.nodes, i.summary))
        .collect()
}

#[test]
fn a_choice_is_parsed_from_one_word() {
    assert_eq!(Start::parse("blank"), Start::Blank);
    assert_eq!(
        Start::parse("designer"),
        Start::Persona {
            persona: "designer".to_owned()
        }
    );
}

#[test]
fn every_persona_becomes_a_spec_with_its_bundles_defaults_and_passes_the_create_gate() {
    let c = catalog();
    for b in bundle::bundles(&c) {
        let s = spec(
            &c,
            &Start::Persona {
                persona: b.id.clone(),
            },
            &ada(),
        )
        .unwrap();
        assert_eq!(s.persona.as_deref(), Some(b.id.as_str()));
        assert_eq!(s.spec.name, "Ada Lovelace");
        assert_eq!(s.spec.handle, "ada");
        assert_eq!(s.spec.id, format!("ada-{}", b.id));
        let want: Vec<String> = b.defaults.iter().map(|d| d.id.clone()).collect();
        assert_eq!(s.spec.defaults, want, "{}", b.id);
        // Nothing of the person's own: everything comes from Create, the defaults or the catalog.
        assert!(s.spec.skills.is_empty() && s.spec.projects.is_empty());

        // Every item that's on is placed once; add-ons stay off.
        let on: Vec<&BundleItem> = b.items.iter().filter(|i| i.on).collect();
        assert_eq!(s.placements.len(), on.len(), "{}", b.id);
        let mut places = BTreeSet::new();
        for (p, i) in s.placements.iter().zip(on) {
            assert_eq!(p.licence, i.provenance.licence);
            assert_eq!(p.commit, i.provenance.commit);
            match i.kind {
                ItemKind::McpServer => {
                    assert_eq!((p.mode.as_str(), p.place.as_deref()), ("link", None));
                }
                ItemKind::Skill | ItemKind::Plugin => {
                    // Before its files are read; the copy then goes under the skill's own
                    // `name` (`start::adopted`, tested in preview_tests).
                    assert_eq!(p.mode, "copy");
                    assert_eq!(p.place, Some(format!("03-skills/{}", slug(&i.name))));
                }
                ItemKind::Folder => {
                    assert_eq!(
                        p.place,
                        Some(format!("00-bootstrap/templates/{}", slug(&i.name)))
                    );
                }
                _ => assert_eq!(p.mode, "link", "{}: {}", b.id, i.name),
            }
            if let Some(place) = &p.place {
                assert!(places.insert(place.clone()), "{}: {place} twice", b.id);
            }
        }

        let plan = build(&s.spec, DATE).unwrap();
        assert_eq!(gate(&plan), Vec::<String>::new(), "{}", b.id);
    }
}

#[test]
fn blank_is_create_with_the_common_base_only_and_shows_the_whole_baseline() {
    let c = catalog();
    let s = spec(&c, &Start::Blank, &ada()).unwrap();
    assert_eq!(s.persona, None);
    assert!(s.placements.is_empty(), "no skills, method or connectors");
    let base: Vec<String> = c
        .base()
        .unwrap()
        .defaults
        .iter()
        .map(|d| d.id.clone())
        .collect();
    assert_eq!(s.spec.defaults, base);
    let plan = build(&s.spec, DATE).unwrap();
    assert_eq!(gate(&plan), Vec::<String>::new());

    // The skeleton has each of the baseline's seven parts (plan 18 §7.2), and nothing else.
    let parts = skeleton(&plan);
    let ids: Vec<&str> = parts.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "contract", "context", "routing", "handoff", "session", "checks", "ledger"
        ]
    );
    let all: usize = parts.iter().map(|p| p.files.len()).sum();
    assert_eq!(all, plan.files.len(), "every file is in one part");
    let path = |id: &str| parts.iter().find(|p| p.id == id).unwrap().path.clone();
    assert_eq!(path("contract"), "AGENTS.md");
    assert_eq!(path("ledger"), "06-context/change-ledger.jsonl");
    assert_eq!(path("context"), "06-context/");
    assert_eq!(path("session"), "03-skills/session-start/SKILL.md");
    assert_eq!(path("routing"), "03-skills/skills.registry.json");
}

#[test]
fn a_spec_needs_a_name_and_a_persona_that_exists() {
    let c = catalog();
    let nobody = Person {
        name: "  ".to_owned(),
        handle: String::new(),
    };
    assert!(spec(&c, &Start::Blank, &nobody).is_err());
    let none = Start::Persona {
        persona: "astronaut".to_owned(),
    };
    assert!(spec(&c, &none, &ada()).unwrap_err().contains("astronaut"));
    let base = Start::Persona {
        persona: "base".to_owned(),
    };
    assert!(spec(&c, &base, &ada()).unwrap_err().contains("common base"));
    // A handle given is kept, as a folder name.
    let p = Person {
        name: "Ada Lovelace".to_owned(),
        handle: "Countess A".to_owned(),
    };
    assert_eq!(
        spec(&c, &Start::Blank, &p).unwrap().spec.handle,
        "countess-a"
    );
    // A number picks the same persona as its id.
    let by_number = spec(
        &c,
        &Start::Persona {
            persona: "3".to_owned(),
        },
        &ada(),
    )
    .unwrap();
    assert_eq!(by_number.persona.as_deref(), Some("designer"));
}

#[test]
fn the_cards_are_the_nine_bundles_with_one_default_and_the_shared_base() {
    let c = catalog();
    let o = cards(&c);
    assert_eq!(o.personas.len(), 9);
    let numbers: Vec<u32> = o.personas.iter().map(|p| p.number).collect();
    assert_eq!(numbers, (1..=9).collect::<Vec<_>>());
    let defaults: Vec<&str> = o
        .personas
        .iter()
        .filter(|p| p.default)
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(defaults, ["everyday"]);
    for (card, b) in o.personas.iter().zip(bundle::bundles(&c)) {
        assert_eq!(card.skills as usize, b.counts.skills);
        assert_eq!(card.defaults as usize, b.counts.defaults);
        assert!(card.skills as usize >= card.skill_names.len());
    }
    assert_eq!(
        o.base.skills,
        ["skill-creator", "docx", "pdf", "pptx", "xlsx"]
    );
    assert_eq!(o.base.connectors, ["filesystem", "fetch"]);
    assert!(o.base.defaults.contains(&"starter-contract".to_owned()));
}

#[test]
fn a_choice_applied_to_a_spec_keeps_its_answers_and_adds_the_defaults_once() {
    let c = catalog();
    let mut mine = spec(&c, &Start::Blank, &ada()).unwrap().spec;
    mine.defaults = vec!["para".to_owned(), "done-gate".to_owned()];
    mine.projects = vec!["garden".to_owned()];
    let s = apply(
        &c,
        &Start::Persona {
            persona: "writer".to_owned(),
        },
        mine,
    )
    .unwrap();
    assert_eq!(s.spec.projects, ["garden"]);
    assert_eq!(&s.spec.defaults[..2], ["para", "done-gate"]);
    let unique: BTreeSet<&String> = s.spec.defaults.iter().collect();
    assert_eq!(unique.len(), s.spec.defaults.len(), "each default once");
    assert!(s.spec.defaults.contains(&"writing-harness".to_owned()));
    assert!(build(&s.spec, DATE).is_ok());
}
