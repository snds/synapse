//! The routing suite (plan 11) on workspaces built here: a clean one passes; every planted defect
//! is caught by the family that owns it; generated workspaces keep the matcher's promises; the
//! T2 corpus has no failure.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sy_route::suite::{self, Budget, HandCase, Report, Severity};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// One skill: (name, tier, hub, area, domain, triggers, description).
struct S<'a> {
    name: &'a str,
    tier: &'a str,
    hub: Option<&'a str>,
    area: Option<&'a str>,
    domain: &'a str,
    triggers: &'a [&'a str],
    description: &'a str,
}

/// A registry-dialect workspace: the registry, its load chains and each SKILL.md.
fn workspace(
    skills: &[S],
    chains: &[(&str, &[&str])],
    governed: &[(&str, &str)],
) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let mut reg = serde_json::Map::new();
    for s in skills {
        let lenses: Vec<&str> = governed
            .iter()
            .filter(|(a, _)| *a == s.name)
            .map(|(_, l)| *l)
            .collect();
        reg.insert(
            s.name.to_owned(),
            json!({"path": format!("03-skills/{}/SKILL.md", s.name), "tier": s.tier, "hub": s.hub,
                   "triggers": s.triggers, "related": [], "governed_by": lenses}),
        );
        let mut fm = format!(
            "---\nname: {}\ndescription: {:?}\ntier: {}\ndomain: {}\n",
            s.name, s.description, s.tier, s.domain
        );
        if let Some(h) = s.hub {
            fm.push_str(&format!("hub: {h}\n"));
        }
        if let Some(a) = s.area {
            fm.push_str(&format!("area: {a}\n"));
        }
        write(
            r,
            &format!("03-skills/{}/SKILL.md", s.name),
            &format!("{fm}---\n\n# {}\n\nBody text for {}.\n", s.name, s.name),
        );
    }
    let chains: serde_json::Map<String, Value> = chains
        .iter()
        .map(|(n, c)| ((*n).to_owned(), json!(c)))
        .collect();
    write(
        r,
        "03-skills/skills.registry.json",
        &serde_json::to_string(&json!({"skills": reg, "load_chains": chains})).unwrap(),
    );
    write(
        r,
        "02-shared-references/trigger-routes.json",
        r#"{"routes": {}}"#,
    );
    dir
}

fn clean() -> tempfile::TempDir {
    workspace(
        &[
            S {
                name: "craft-foundations",
                tier: "foundation",
                hub: None,
                area: None,
                domain: "craft",
                triggers: &["craft principles"],
                description: "Principles every craft skill loads first.",
            },
            S {
                name: "lead-woodwork",
                tier: "hub",
                hub: None,
                area: Some("woodwork"),
                domain: "craft",
                triggers: &["woodworking"],
                description: "The woodwork hub. Trigger on \"plan a woodworking project\".",
            },
            S {
                name: "wood-joinery",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["dovetail joint", "mortise and tenon"],
                description: "Joints. Trigger on \"cut a dovetail joint\".",
            },
            S {
                name: "wood-finishing",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["wood finish", "oil finish"],
                description: "Finishes for timber surfaces and their curing schedules.",
            },
            S {
                name: "craft-review",
                tier: "cross-cutting",
                hub: None,
                area: None,
                domain: "craft",
                triggers: &["craft review"],
                description: "Checks finished pieces against the brief after the work.",
            },
        ],
        &[
            ("craft-foundations", &["craft-foundations"]),
            ("lead-woodwork", &["craft-foundations", "lead-woodwork"]),
            (
                "wood-joinery",
                &["craft-foundations", "lead-woodwork", "wood-joinery"],
            ),
            (
                "wood-finishing",
                &["craft-foundations", "lead-woodwork", "wood-finishing"],
            ),
            ("craft-review", &["craft-review"]),
        ],
        &[("wood-joinery", "craft-review")],
    )
}

fn has(report: &Report, family: &str, severity: Severity, needle: &str) -> bool {
    report.findings.iter().any(|f| {
        f.family == family
            && f.severity == severity
            && (f.message.contains(needle) || f.skill.as_deref() == Some(needle))
    })
}

#[test]
fn a_clean_workspace_passes() {
    let ws = clean();
    let cases = vec![HandCase {
        id: "joint".into(),
        utterance: "How do I cut a dovetail joint by hand?".into(),
        expect_skills: vec!["wood-joinery".into()],
        forbid_skills: vec!["wood-finishing".into()],
        ..HandCase::default()
    }];
    let rep = suite::run(ws.path(), &cases, &Budget::default());
    let loud: Vec<_> = rep
        .findings
        .iter()
        .filter(|f| f.severity > Severity::Info)
        .collect();
    assert!(loud.is_empty(), "{loud:#?}");
    assert_eq!(rep.status, "pass");
    assert_eq!(rep.metrics.own_recall, 1.0);
    assert_eq!(rep.metrics.description_recall, Some(1.0));
    assert_eq!(
        rep.metrics.reach.unreachable + rep.metrics.reach.hub_prose,
        0
    );
    assert_eq!((rep.metrics.hand_cases, rep.metrics.hand_passed), (1, 1));
    assert_eq!(rep.metrics.noise_fire_rate, 0.0);
}

#[test]
fn every_planted_defect_is_caught() {
    let ws = workspace(
        &[
            S {
                name: "craft-foundations",
                tier: "foundation",
                hub: None,
                area: None,
                domain: "craft",
                triggers: &["craft principles"],
                description: "Principles.",
            },
            S {
                name: "lead-woodwork",
                tier: "hub",
                hub: None,
                area: Some("woodwork"),
                domain: "craft",
                triggers: &["woodworking"],
                description: "The hub. Trigger on \"spin widgets sideways\".",
            },
            // contested area
            S {
                name: "lead-carpentry",
                tier: "hub",
                hub: None,
                area: Some("woodwork"),
                domain: "craft",
                triggers: &["carpentry"],
                description: "A second hub for the same area.",
            },
            // hub prose only
            S {
                name: "wood-quiet",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &[],
                description: "A spoke with no trigger of its own.",
            },
            // unreachable and hubless
            S {
                name: "orphan-thing",
                tier: "spoke",
                hub: None,
                area: None,
                domain: "craft",
                triggers: &[],
                description: "Nobody routes here.",
            },
            // spoke loaded before its hub
            S {
                name: "wood-order",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["grain direction"],
                description: "Order.",
            },
            S {
                name: "wood-loud",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["the", "what is", "lunch"],
                description: "Stopword, filler and everyday triggers.",
            },
            // chain names a missing skill; spoke whose hub isn't in its chain
            S {
                name: "wood-ghosted",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["ghost plane"],
                description: "Ghost.",
            },
            S {
                name: "wood-chainless",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["hand plane"],
                description: "No hub in chain.",
            },
            // a prefix across two domains
            S {
                name: "dx-paint",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["paint the shed"],
                description: "Paint.",
            },
            S {
                name: "dx-model",
                tier: "spoke",
                hub: Some("lead-carpentry"),
                area: None,
                domain: "data",
                triggers: &["fit a regression"],
                description: "Model.",
            },
            // likely duplicates under different hubs
            S {
                name: "wood-sanding",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["sanding grit"],
                description: "Sanding progressions, grit selection, orbital sanders, block sanding, scratch removal, dust extraction and surface preparation before finishing.",
            },
            S {
                name: "carp-sanding",
                tier: "spoke",
                hub: Some("lead-carpentry"),
                area: None,
                domain: "craft",
                triggers: &["sanding sequence"],
                description: "Sanding progressions, grit selection, orbital sanders, block sanding, scratch removal, dust extraction and surface preparation for finishing.",
            },
        ],
        &[
            ("craft-foundations", &["craft-foundations"]),
            ("lead-woodwork", &["craft-foundations", "lead-woodwork"]),
            ("lead-carpentry", &["craft-foundations", "lead-carpentry"]),
            (
                "wood-quiet",
                &["craft-foundations", "lead-woodwork", "wood-quiet"],
            ),
            ("orphan-thing", &["orphan-thing"]),
            (
                "wood-order",
                &[
                    "craft-foundations",
                    "wood-loud",
                    "lead-woodwork",
                    "wood-order",
                ],
            ),
            (
                "wood-loud",
                &["craft-foundations", "lead-woodwork", "wood-loud"],
            ),
            ("wood-ghosted", &["ghost-hub", "wood-ghosted"]),
            ("wood-chainless", &["wood-chainless"]),
            (
                "dx-paint",
                &["craft-foundations", "lead-woodwork", "dx-paint"],
            ),
            (
                "dx-model",
                &["craft-foundations", "lead-carpentry", "dx-model"],
            ),
            (
                "wood-sanding",
                &["craft-foundations", "lead-woodwork", "wood-sanding"],
            ),
            (
                "carp-sanding",
                &["craft-foundations", "lead-carpentry", "carp-sanding"],
            ),
        ],
        &[],
    );
    let cases = vec![HandCase {
        id: "wrong-owner".into(),
        utterance: "Which hand plane should I buy?".into(),
        expect_skills: vec!["wood-order".into()],
        ..HandCase::default()
    }];
    let tight = Budget {
        tokens_p95: 1,
        noise_fire_rate: 0.0,
        ..Budget::default()
    };
    let rep = suite::run(ws.path(), &cases, &tight);
    let planted: [(&str, Severity, &str); 14] = [
        (
            "architecture",
            Severity::Fail,
            "area `woodwork` is claimed by",
        ),
        ("reach", Severity::Warn, "wood-quiet"),
        ("reach", Severity::Fail, "orphan-thing"),
        ("architecture", Severity::Warn, "a spoke with no `hub`"),
        (
            "chain",
            Severity::Fail,
            "loads a later tier before an earlier one",
        ),
        ("chain", Severity::Fail, "which no skill is"),
        (
            "chain",
            Severity::Fail,
            "its hub `lead-woodwork` isn't in its chain",
        ),
        ("lint", Severity::Fail, "is a stopword"),
        ("lint", Severity::Warn, "is only filler words"),
        ("noise", Severity::Fail, "everyday sentences load a skill"),
        ("architecture", Severity::Warn, "prefix `dx-` spans domains"),
        (
            "architecture",
            Severity::Info,
            "may duplicate `wood-sanding`",
        ),
        ("description", Severity::Warn, "lead-woodwork"),
        (
            "cases",
            Severity::Fail,
            "wrong-owner: expected skill `wood-order`",
        ),
    ];
    for (family, sev, needle) in planted {
        assert!(
            has(&rep, family, sev, needle),
            "missed {family} {sev:?} {needle:?}: {:#?}",
            rep.findings
        );
    }
    assert!(has(&rep, "efficiency", Severity::Fail, "p95 answer loads"));
    assert!(
        has(&rep, "noise", Severity::Warn, "wood-loud"),
        "lunch fires on an everyday sentence"
    );
    assert_eq!(rep.status, "fail");
}

/// A small deterministic generator: no new dependency for property tests.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick<'a>(&mut self, xs: &'a [&'a str]) -> &'a str {
        xs[(self.next() as usize) % xs.len()]
    }
}

const WORDS: [&str; 24] = [
    "lathe",
    "chisel",
    "veneer",
    "kerf",
    "rabbet",
    "dado",
    "spline",
    "bevel",
    "router",
    "jig",
    "tenon",
    "burl",
    "spokeshave",
    "gouge",
    "inlay",
    "marquetry",
    "plywood",
    "kiln",
    "awl",
    "rasp",
    "froe",
    "adze",
    "drawknife",
    "shellac",
];

#[test]
fn generated_workspaces_keep_the_matchers_promises() {
    let mut g = Lcg(0x5eed);
    for round in 0..25 {
        let n = 3 + (g.next() % 8) as usize;
        let names: Vec<String> = (0..n).map(|i| format!("gen-skill-{round}-{i}")).collect();
        let triggers: Vec<Vec<String>> = (0..n)
            .map(|_| {
                (0..1 + g.next() % 3)
                    .map(|_| {
                        let a = g.pick(&WORDS);
                        if g.next().is_multiple_of(2) {
                            a.to_owned()
                        } else {
                            format!("{a} {}", g.pick(&WORDS))
                        }
                    })
                    .collect()
            })
            .collect();
        let skills: Vec<S> = names
            .iter()
            .zip(&triggers)
            .enumerate()
            .map(|(i, (name, t))| S {
                name,
                tier: if i == 0 { "hub" } else { "spoke" },
                hub: (i > 0).then_some(names[0].as_str()),
                area: (i == 0).then_some("generated"),
                domain: "craft",
                triggers: Box::leak(
                    t.iter()
                        .map(|s| &*Box::leak(s.clone().into_boxed_str()))
                        .collect::<Vec<&str>>()
                        .into_boxed_slice(),
                ),
                description: "Generated.",
            })
            .collect();
        let chain_lists: Vec<Vec<&str>> = names
            .iter()
            .enumerate()
            .map(|(i, nm)| {
                if i == 0 {
                    vec![nm.as_str()]
                } else {
                    vec![names[0].as_str(), nm.as_str()]
                }
            })
            .collect();
        let chains: Vec<(&str, &[&str])> = names
            .iter()
            .zip(&chain_lists)
            .map(|(nm, c)| (nm.as_str(), c.as_slice()))
            .collect();
        let ws = workspace(&skills, &chains, &[]);
        // No time budget: a slow machine's slowest answer would change the efficiency tally.
        let budget = Budget {
            micros_max: u128::MAX,
            ..Budget::default()
        };
        let rep = suite::run(ws.path(), &[], &budget);
        assert_eq!(
            rep.metrics.own_recall, 1.0,
            "round {round}: {:#?}",
            rep.findings
        );
        assert_eq!(rep.metrics.noise_fire_rate, 0.0, "round {round}");
        assert!(
            !rep.findings
                .iter()
                .any(|f| f.family == "chain" && f.severity == Severity::Fail),
            "round {round}: {:#?}",
            rep.findings
        );
        // The same workspace twice gives the same report, apart from timings.
        let again = suite::run(ws.path(), &[], &budget);
        assert_eq!(rep.families, again.families, "round {round}");
    }
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_t2_corpus_has_no_failure() {
    let mut seen = 0;
    for e in fs::read_dir(repo().join("corpus/t2")).unwrap().flatten() {
        if !e.path().join("AGENTS.md").is_file() {
            continue;
        }
        seen += 1;
        let rep = suite::run(&e.path(), &[], &Budget::default());
        let fails: Vec<_> = rep
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Fail)
            .collect();
        assert!(fails.is_empty(), "{}: {fails:#?}", e.path().display());
        assert_eq!(rep.metrics.own_recall, 1.0);
        assert_eq!(rep.dialect, "wsx");
    }
    assert_eq!(seen, 10);
}

#[test]
fn accepted_exceptions_are_listed_not_raised() {
    use sy_route::exceptions;
    let ws = workspace(
        &[
            S {
                name: "craft-foundations",
                tier: "foundation",
                hub: None,
                area: None,
                domain: "craft",
                triggers: &["craft principles"],
                description: "Principles.",
            },
            S {
                name: "lead-woodwork",
                tier: "hub",
                hub: None,
                area: Some("woodwork"),
                domain: "craft",
                triggers: &["woodworking"],
                description: "The hub.",
            },
            S {
                name: "wood-lunch",
                tier: "spoke",
                hub: Some("lead-woodwork"),
                area: None,
                domain: "craft",
                triggers: &["lunch"],
                description: "An everyday trigger the owner keeps.",
            },
        ],
        &[
            ("craft-foundations", &["craft-foundations"]),
            ("lead-woodwork", &["craft-foundations", "lead-woodwork"]),
            (
                "wood-lunch",
                &["craft-foundations", "lead-woodwork", "wood-lunch"],
            ),
        ],
        &[],
    );
    let ex = exceptions::read(
        r#"{"id": "lunch", "family": "noise", "skill": "wood-lunch", "reason": "a lunch-break skill; the word is the point", "accepted_by": "Sean", "date": "2026-10-23"}
{"id": "gone", "skill": "no-such-skill", "reason": "was true once", "accepted_by": "Sean", "date": "2026-10-01"}"#,
    )
    .unwrap();
    let before = suite::run(ws.path(), &[], &Budget::default());
    assert!(has(&before, "noise", Severity::Warn, "wood-lunch"));
    let after = suite::run_with(ws.path(), &[], &Budget::default(), &ex);
    assert!(
        !has(&after, "noise", Severity::Warn, "wood-lunch"),
        "{:#?}",
        after.findings
    );
    assert!(
        after
            .accepted
            .iter()
            .any(|a| a.exception == "lunch" && a.finding.family == "noise")
    );
    assert_eq!(
        after.families["noise"].warned + after.families["noise"].accepted,
        before.families["noise"].warned
    );
    assert!(
        has(
            &after,
            "exceptions",
            Severity::Info,
            "exception `gone` matches nothing"
        ),
        "{:#?}",
        after.findings
    );
}
