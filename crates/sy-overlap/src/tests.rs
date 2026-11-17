use std::collections::BTreeMap;

use sy_index::sources::{Listed, SourceIndex};
use sy_model::schema::Schemas;
use sy_model::sources::{ItemKind, Preference, Source, SourceKind, SourcesLock};

use super::*;

const TDD_A: &str = "# Test first\n\nWrite one failing test for the next behaviour and watch it fail.\n\
Write the least production code that makes the failing test pass.\n\
Refactor names and duplication while every test stays green.\n\
Bug fixes start with a failing test that reproduces the bug.\n";

const TDD_B: &str = "# Test-driven development\n\nWrite a failing test for the behaviour and watch it fail first.\n\
Write the minimal production code that makes the failing test pass.\n\
Refactor duplication and names while the tests stay green.\n\
Every bug fix starts with a failing test reproducing the bug.\n\
Mocks stand in only for code you do not own, such as a payment service.\n\
Keep each red green refactor loop to a few minutes of work.\n";

fn skill(source: &str, name: &str, description: &str, body: &str) -> Candidate {
    Candidate {
        source: source.to_owned(),
        path: format!("skills/{name}"),
        kind: ItemKind::Skill,
        name: name.to_owned(),
        description: Some(description.to_owned()),
        triggers: Vec::new(),
        body: body.to_owned(),
    }
}

fn rule(source: &str, name: &str, body: &str) -> Candidate {
    Candidate {
        source: source.to_owned(),
        path: format!("rules/{name}.md"),
        kind: ItemKind::Rule,
        name: name.to_owned(),
        description: None,
        triggers: Vec::new(),
        body: body.to_owned(),
    }
}

fn src(id: &str, rank: u32) -> Source {
    Source {
        id: id.to_owned(),
        kind: SourceKind::GitRepo,
        location: id.to_owned(),
        git_ref: None,
        enabled: true,
        muted: false,
        rank,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    }
}

/// An index of the candidates' sources at the given ranks.
fn index(items: &[Candidate], ranks: &[(&str, u32)], prefer: Vec<Preference>) -> SourceIndex {
    let mut lock = SourcesLock::default();
    for (id, r) in ranks {
        lock.sources.push(src(id, *r));
    }
    lock.prefer = prefer;
    let mut by: BTreeMap<String, Vec<Listed>> = BTreeMap::new();
    for c in items {
        by.entry(c.source.clone()).or_default().push(Listed {
            path: c.path.clone(),
            kind: c.kind,
            name: c.name.clone(),
            plugin: None,
            category: None,
        });
    }
    SourceIndex::build(&lock, by)
}

fn pair() -> Vec<Candidate> {
    vec![
        skill(
            "alpha",
            "test-first",
            "Write a failing test before production code, then make it pass and refactor.",
            TDD_A,
        ),
        skill(
            "beta",
            "test-driven-development",
            "Use when implementing a feature or bugfix: write the failing test first, then minimal code to pass, then refactor.",
            TDD_B,
        ),
        skill(
            "beta",
            "api-design",
            "Design HTTP APIs with resource URLs, status codes and pagination.",
            "# API design\n\nUse plural nouns for collections and an id for one item.\n\
Return 404 when the resource is missing and 409 on a conflict.\n",
        ),
    ]
}

fn opts() -> Options {
    Options::new("2026-11-16T12:00:00Z")
}

fn ids(r: &Report) -> Vec<Vec<String>> {
    r.clusters
        .iter()
        .map(|c| {
            c.overlap
                .members
                .iter()
                .map(|m| format!("{}:{}", m.item.source, m.item.path))
                .collect()
        })
        .collect()
}

#[test]
fn the_stemmer_meets_word_forms() {
    for (a, b) in [
        ("testing", "tests"),
        ("test", "tested"),
        ("writing", "write"),
        ("debugging", "debug"),
        ("planning", "plans"),
        ("merging", "merge"),
        ("passes", "pass"),
    ] {
        assert_eq!(text::stem(a), text::stem(b), "{a} / {b}");
    }
    assert_eq!(text::stem("process"), "process");
}

#[test]
fn polarity_reads_do_and_dont() {
    assert!(text::polarity("Always squash the commits when you merge."));
    assert!(!text::polarity("Never squash the commits when you merge."));
    assert!(!text::polarity("Do not write tests while prototyping."));
}

#[test]
fn a_duplicate_pair_clusters_and_the_odd_one_out_does_not() {
    let items = pair();
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    assert_eq!(
        ids(&r),
        vec![vec![
            "alpha:skills/test-first".to_owned(),
            "beta:skills/test-driven-development".to_owned()
        ]]
    );
    let c = &r.clusters[0];
    assert_eq!(c.overlap.kind, Kind::Duplicate);
    assert!(c.overlap.signals.len() >= 2);
    // Every agreeing signal says what matched.
    assert!(c.why.iter().all(|w| !w.shared.is_empty()), "{:?}", c.why);
    assert_eq!(c.in_use.as_ref().map(|r| r.source.as_str()), Some("alpha"));
}

#[test]
fn a_cluster_never_merges_by_itself() {
    // T3: detecting proposes nothing and changes nothing; the cluster waits, open.
    let items = pair();
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    for c in &r.clusters {
        assert_eq!(c.overlap.state, State::Open);
        assert_eq!(c.overlap.proposal, None);
    }
}

#[test]
fn the_order_of_sources_ranks_before_evidence() {
    let items = pair();
    let idx = index(&items, &[("alpha", 2), ("beta", 1)], Vec::new());
    let mut ev = EvidenceMap::new();
    ev.insert(
        ("alpha".into(), "skills/test-first".into()),
        Evidence {
            loads: Some(50),
            ..Evidence::default()
        },
    );
    let r = detect(&items, &idx, &ev, &opts());
    let m = &r.clusters[0].overlap.members;
    assert_eq!(m[0].item.source, "beta", "beta is ranked first");
    assert_eq!(m[1].evidence.as_ref().and_then(|e| e.loads), Some(50));
}

#[test]
fn evidence_orders_members_the_order_cannot_separate() {
    let items = pair();
    // Same rank: the index orders them by source id (alpha first); evidence overrides that.
    let idx = index(&items, &[("alpha", 1), ("beta", 1)], Vec::new());
    let mut ev = EvidenceMap::new();
    ev.insert(
        ("alpha".into(), "skills/test-first".into()),
        Evidence {
            loads: Some(2),
            verdict: Some(Verdict::Holds),
            updated: Some("2026-11-01".into()),
        },
    );
    ev.insert(
        ("beta".into(), "skills/test-driven-development".into()),
        Evidence {
            loads: Some(9),
            ..Evidence::default()
        },
    );
    let r = detect(&items, &idx, &ev, &opts());
    assert_eq!(r.clusters[0].overlap.members[0].item.source, "beta");

    // A preference list beats evidence.
    let prefer = vec![Preference {
        items: vec![items[0].item_ref(), items[1].item_ref()],
        note: None,
    }];
    let idx = index(&items, &[("alpha", 1), ("beta", 1)], prefer);
    let r = detect(&items, &idx, &ev, &opts());
    assert_eq!(r.clusters[0].overlap.members[0].item.source, "alpha");
}

#[test]
fn evidence_breaks_ties_by_loads_then_verdict_then_freshness() {
    let e = |loads, verdict, updated: &str| Evidence {
        loads: Some(loads),
        verdict,
        updated: Some(updated.to_owned()),
    };
    use std::cmp::Ordering::Less;
    let a = e(5, None, "2026-01-01");
    let b = e(4, Some(Verdict::Holds), "2026-11-01");
    assert_eq!(by_evidence(Some(&a), Some(&b)), Less);
    let a = e(4, Some(Verdict::Holds), "2026-01-01");
    let b = e(4, Some(Verdict::Regressed), "2026-11-01");
    assert_eq!(by_evidence(Some(&a), Some(&b)), Less);
    let a = e(4, None, "2026-11-02");
    let b = e(4, None, "2026-11-01");
    assert_eq!(by_evidence(Some(&a), Some(&b)), Less);
}

#[test]
fn nothing_loads_any_of_them_so_retire() {
    let items = pair();
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let mut ev = EvidenceMap::new();
    for c in &items[..2] {
        ev.insert(
            (c.source.clone(), c.path.clone()),
            Evidence {
                loads: Some(0),
                ..Evidence::default()
            },
        );
    }
    let r = detect(&items, &idx, &ev, &opts());
    assert_eq!(
        r.clusters[0].overlap.recommendation.outcome,
        Outcome::Retire
    );
}

#[test]
fn a_member_with_more_to_say_means_combine_and_a_copy_means_keep_first() {
    let items = pair();
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    // beta has lines about mocks and loop length that alpha lacks.
    let rec = &r.clusters[0].overlap.recommendation;
    assert_eq!(rec.outcome, Outcome::Combine, "{}", rec.reason);
    assert!(rec.reason.contains("test-driven-development"));

    // Rank beta first: alpha says nothing beta doesn't, so keep beta.
    let idx = index(&items, &[("alpha", 2), ("beta", 1)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    let rec = &r.clusters[0].overlap.recommendation;
    assert_eq!(rec.outcome, Outcome::KeepFirst, "{}", rec.reason);
}

#[test]
fn look_alikes_with_different_bodies_split_their_triggers() {
    let items = vec![
        skill(
            "alpha",
            "code-review",
            "Code review for a pull request: answer the reviewer's comments on your changes.",
            "# Answering review\n\nRead each comment and restate what it asks for.\n\
Push back with a technical reason when the suggestion is wrong.\n",
        ),
        skill(
            "beta",
            "requesting-code-review",
            "Get a code review of your pull request changes from a reviewer before merging.",
            "# Asking for review\n\nFind the base commit and the head commit of the branch.\n\
Write a summary of what was built and the plan it meets.\n",
        ),
    ];
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    assert_eq!(r.clusters.len(), 1);
    let rec = &r.clusters[0].overlap.recommendation;
    assert_eq!(rec.outcome, Outcome::SplitTriggers, "{}", rec.reason);
}

#[test]
fn rules_that_say_do_and_dont_conflict() {
    let items = vec![
        rule(
            "alpha",
            "merging",
            "Always squash the commits of a branch into one commit when you merge it.\n\
Delete the branch after it is merged.\n",
        ),
        rule(
            "beta",
            "history",
            "Never squash the commits of a branch when you merge it.\n\
Delete the merged branch afterwards.\n",
        ),
    ];
    let idx = index(&items, &[("alpha", 2), ("beta", 1)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    assert_eq!(r.clusters.len(), 1);
    let c = &r.clusters[0];
    assert_eq!(c.overlap.kind, Kind::ConflictingRules);
    assert_eq!(c.overlap.members[0].item.source, "beta");
    let (first, second) = c.clash.clone().expect("a clash");
    assert!(
        first.starts_with("Never"),
        "the first-ranked rule's line comes first"
    );
    assert!(second.starts_with("Always"));
    assert_eq!(c.overlap.recommendation.outcome, Outcome::KeepFirst);
    assert!(c.overlap.recommendation.reason.contains("contradict"));
}

#[test]
fn rules_that_agree_are_duplicates_not_conflicts() {
    let items = vec![
        rule(
            "alpha",
            "plain",
            "Answer first in the first sentence.\nUse one idea per sentence and ordinary words.\n",
        ),
        rule(
            "beta",
            "style",
            "Put the answer first in the first sentence.\nWrite one idea per sentence in ordinary words.\n",
        ),
    ];
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    assert_eq!(r.clusters.len(), 1);
    assert_eq!(r.clusters[0].overlap.kind, Kind::Duplicate);
    assert_eq!(r.clusters[0].clash, None);
}

#[test]
fn one_source_and_different_kinds_never_cluster() {
    let mut items = pair();
    items[1].source = "alpha".into();
    let idx = index(&items, &[("alpha", 1)], Vec::new());
    assert!(
        detect(&items, &idx, &EvidenceMap::new(), &opts())
            .clusters
            .is_empty()
    );

    let mut items = pair();
    items[1].kind = ItemKind::Agent;
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    assert!(
        detect(&items, &idx, &EvidenceMap::new(), &opts())
            .clusters
            .is_empty()
    );
}

#[test]
fn members_the_index_lacks_go_last_with_a_note() {
    let items = pair();
    let idx = index(&items[..1], &[("alpha", 1)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    assert_eq!(r.clusters[0].overlap.members[1].item.source, "beta");
    assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
}

#[test]
fn ids_are_stable_and_fit_the_schema() {
    let items = pair();
    let refs = vec![items[0].item_ref(), items[1].item_ref()];
    let back: Vec<ItemRef> = refs.iter().rev().cloned().collect();
    let id = cluster_id(&refs);
    assert_eq!(id, cluster_id(&back));
    assert!(id.starts_with("ov-test-first-"), "{id}");
    assert!(id.len() <= 64);
    assert_ne!(id, cluster_id(&[items[0].item_ref(), items[2].item_ref()]));
}

#[test]
fn every_cluster_is_a_valid_overlap_record() {
    let items = pair();
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let mut ev = EvidenceMap::new();
    ev.insert(
        ("alpha".into(), "skills/test-first".into()),
        Evidence {
            loads: Some(3),
            verdict: Some(Verdict::Probation),
            updated: Some("2026-11-10".into()),
        },
    );
    let mut r = detect(&items, &idx, &ev, &opts());
    let schemas = Schemas::load().expect("schemas");
    let v = serde_json::to_value(&r.clusters[0].overlap).expect("serialises");
    schemas.validate("overlap", &v).expect("valid");
    assert!(v["members"][0]["evidence"]["verdict"] == "probation");
    assert!(v["members"][1].get("evidence").is_none());

    // A proposed cluster names its proposal, as the schema asks.
    r.clusters[0].overlap.state = State::Proposed;
    r.clusters[0].overlap.proposal = Some("combine-test-first".into());
    let v = serde_json::to_value(&r.clusters[0].overlap).expect("serialises");
    schemas.validate("overlap", &v).expect("valid");
}

#[test]
fn a_dismissed_cluster_stays_dismissed() {
    let items = pair();
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let first = detect(&items, &idx, &EvidenceMap::new(), &opts());
    let mut old = first.clusters[0].overlap.clone();
    old.state = State::Dismissed;
    old.found = "2026-11-01T08:00:00Z".into();
    let mut again = detect(
        &items,
        &idx,
        &EvidenceMap::new(),
        &Options::new("2026-11-17T12:00:00Z"),
    );
    carry(&[old], &mut again);
    assert_eq!(again.clusters[0].overlap.state, State::Dismissed);
    assert_eq!(again.clusters[0].overlap.found, "2026-11-01T08:00:00Z");
}

#[test]
fn compare_explains_a_pair() {
    let items = pair();
    let s = compare(&items, 0, 2, &Thresholds::default());
    assert!(s.iter().any(|s| s.signal == Signal::Embedding));
    assert!(s.iter().all(|s| s.score < 0.3), "{s:?}");
}

/// Two contradicting rules, the first from `ws` and the second from `other`.
fn conflicting(ws: &str, other: &str) -> (Vec<Candidate>, Report) {
    let items = vec![
        rule(
            ws,
            "history",
            "Never squash the commits of a branch when you merge it.\n\
Delete the merged branch afterwards.\n",
        ),
        rule(
            other,
            "merging",
            "Always squash the commits of a branch into one commit when you merge it.\n\
Delete the branch after it is merged.\n",
        ),
    ];
    let idx = index(&items, &[(ws, 1), (other, 2)], Vec::new());
    let r = detect(&items, &idx, &EvidenceMap::new(), &opts());
    (items, r)
}

#[test]
fn a_conflicting_rules_record_carries_both_lines_and_fits_the_schema() {
    let (_, r) = conflicting("vault", "team");
    let o = &r.clusters[0].overlap;
    let c = o.contradicts.as_ref().expect("lines");
    assert!(c.lines[0].starts_with("Never") && c.lines[1].starts_with("Always"));
    let schemas = Schemas::load().expect("schemas");
    schemas
        .validate("overlap", &serde_json::to_value(o).unwrap())
        .expect("valid");
    // A duplicate has no contradiction slot.
    let items = pair();
    let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
    let d = detect(&items, &idx, &EvidenceMap::new(), &opts());
    assert!(d.clusters[0].overlap.contradicts.is_none());
}

#[test]
fn the_link_proposal_survives_a_new_run() {
    let (_, r) = conflicting("vault", "team");
    let mut old = r.clusters[0].overlap.clone();
    old.contradicts.as_mut().unwrap().proposal = Some("link-history".into());
    let (_, mut again) = conflicting("vault", "team");
    carry(&[old], &mut again);
    let c = again.clusters[0].overlap.contradicts.as_ref().unwrap();
    assert_eq!(c.proposal.as_deref(), Some("link-history"));
}

mod links {
    use super::*;
    use std::time::Duration;

    fn ws(files: &[(&str, &str)]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for (p, t) in files {
            let path = d.path().join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, t).unwrap();
        }
        d
    }

    fn read(d: &tempfile::TempDir, p: &str) -> String {
        std::fs::read_to_string(d.path().join(p)).unwrap()
    }

    #[test]
    fn both_rules_in_the_workspace_link_each_other_through_the_writer() {
        let (_, r) = conflicting("vault", "vault2");
        // Put both members in the workspace source.
        let mut o = r.clusters[0].overlap.clone();
        for m in &mut o.members {
            m.item.source = "vault".into();
        }
        o.members[1].item.path = "rules/team/merging.md".into();
        let before_history = "---\ntitle: History\nrelations:\n  builds-on:\n    - \"[[git]]\"\n---\nNever squash.\n";
        let before_merging = "# Merging\n\nAlways squash.\n";
        let d = ws(&[
            ("rules/history.md", before_history),
            ("rules/team/merging.md", before_merging),
        ]);
        let linked = contradicts::propose(d.path(), "vault", &o).unwrap();
        let p = linked.proposal.expect("a proposal");
        assert!(p.title.contains("contradicting"), "{}", p.title);
        assert!(p.why.contains("Never squash"), "{}", p.why);
        assert_eq!(p.changes.len(), 2);
        assert_eq!(
            read(&d, "rules/history.md"),
            before_history,
            "nothing written yet"
        );

        let applied = sy_write::apply(d.path(), &p, Duration::ZERO).unwrap();
        assert_eq!(
            read(&d, "rules/history.md"),
            before_history.replace(
                "    - \"[[git]]\"\n",
                "    - \"[[git]]\"\n  contradicts:\n    - \"[[rules/team/merging]]\"\n"
            ),
            "only the new lines are added"
        );
        assert_eq!(
            read(&d, "rules/team/merging.md"),
            format!(
                "---\nrelations:\n  contradicts:\n    - \"[[rules/history]]\"\n---\n{before_merging}"
            )
        );
        // The index reads each link as a typed contradicts edge.
        let parsed = sy_index::parse::parse(
            "rules/history.md",
            read(&d, "rules/history.md").as_bytes(),
            None,
        );
        assert!(
            parsed
                .edges
                .iter()
                .any(|e| e.kind == sy_model::node::EdgeKind::Contradicts
                    && e.target == "rules/team/merging"
                    && e.origin == "relations.contradicts"),
            "{:?}",
            parsed.edges
        );

        // Asking again proposes nothing new.
        let again = contradicts::propose(d.path(), "vault", &o).unwrap();
        assert!(again.proposal.is_none());
        assert_eq!(again.notes.len(), 2, "{:?}", again.notes);

        sy_write::undo(d.path(), &applied).unwrap();
        assert_eq!(read(&d, "rules/history.md"), before_history);
        assert_eq!(read(&d, "rules/team/merging.md"), before_merging);
    }

    #[test]
    fn a_rule_from_another_source_is_named_from_the_workspace_side_only() {
        let (_, r) = conflicting("vault", "team");
        let o = &r.clusters[0].overlap;
        assert_eq!(o.members[0].item.source, "vault");
        let d = ws(&[(
            "rules/history.md",
            "---\nrelations:\n  contradicts: \"[[older]]\"\n---\nNever squash.\n",
        )]);
        let linked = contradicts::propose(d.path(), "vault", o).unwrap();
        assert_eq!(linked.notes.len(), 1, "{:?}", linked.notes);
        assert!(linked.notes[0].starts_with("team:rules/merging.md"));
        let p = linked.proposal.unwrap();
        assert_eq!(p.changes.len(), 1);
        sy_write::apply(d.path(), &p, Duration::ZERO).unwrap();
        assert_eq!(
            read(&d, "rules/history.md"),
            "---\nrelations:\n  contradicts:\n    - \"[[older]]\"\n    - team:rules/merging.md\n---\nNever squash.\n",
            "the existing target stays first"
        );
        let fm = match sy_index::parse::frontmatter_of(&read(&d, "rules/history.md")) {
            sy_index::parse::Frontmatter::Ok(v) => v,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            sy_model::validity::contradicts(&fm),
            vec!["older", "team:rules/merging.md"]
        );
    }

    #[test]
    fn nothing_in_the_workspace_means_no_proposal_and_duplicates_are_refused() {
        let (_, r) = conflicting("team", "other");
        let d = ws(&[]);
        let linked = contradicts::propose(d.path(), "vault", &r.clusters[0].overlap).unwrap();
        assert!(linked.proposal.is_none());
        assert_eq!(linked.notes.len(), 2);

        let items = pair();
        let idx = index(&items, &[("alpha", 1), ("beta", 2)], Vec::new());
        let dup = detect(&items, &idx, &EvidenceMap::new(), &opts());
        assert!(contradicts::propose(d.path(), "alpha", &dup.clusters[0].overlap).is_err());
    }
}
