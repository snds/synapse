use super::*;

fn reply(q: &str, text: &str) -> Reply {
    Reply {
        question: q.into(),
        follow_up: false,
        text: text.into(),
    }
}

fn script() -> Script {
    Script::builtin().unwrap()
}

fn starters() -> Catalog {
    Catalog::builtin().unwrap()
}

fn ids(s: &Suggested) -> Vec<&str> {
    s.items.iter().map(|i| i.id.as_str()).collect()
}

/// The model, or a clear note that the model tests are skipped.
fn model() -> Option<&'static Model> {
    let m = sy_embed::shared();
    if m.is_none() {
        eprintln!(
            "SKIPPED: the matching model isn't cached, so only the keyword fallback was tested. \
             Run `cargo run -p sy-embed --features fetch --bin sy-embed-fetch` to fetch it \
             (or set {} to a folder holding it).",
            sy_embed::DIR_ENV
        );
    }
    m
}

// ---- The catalog ----------------------------------------------------------------------------

#[test]
fn the_catalog_is_synapses_defaults_without_the_ones_every_workspace_gets() {
    let c = catalog();
    assert!(!c.is_empty());
    for d in &c {
        assert_ne!(d.personas, "all", "{}", d.id);
        assert!(defaults::get(&d.id).is_some(), "{}", d.id);
    }
    for every in ["starter-contract", "done-gate", "session-start"] {
        assert!(!c.iter().any(|d| d.id == every), "{every}");
    }
}

#[test]
fn each_default_is_matched_by_its_name_and_a_line_of_prose() {
    for d in catalog() {
        let t = text(d);
        assert!(t.starts_with(&d.name), "{t}");
        assert!(t.chars().count() > d.name.chars().count() + 20, "{t}");
        assert!(!t.contains("**") && !t.contains("---"), "{t}");
    }
}

// ---- With the model -------------------------------------------------------------------------

#[test]
fn the_model_ranks_fixed_answers_the_same_way_every_time() {
    let Some(m) = model() else { return };
    let s = script();
    let cases: Vec<(Vec<Reply>, Vec<&str>)> = vec![
        (
            vec![reply("use", "I write a weekly newsletter and essays")],
            vec!["writing-harness", "style-guide"],
        ),
        (
            vec![reply(
                "use",
                "data analysis in notebooks and SQL dashboards",
            )],
            vec!["reproducibility-check", "analysis-log"],
        ),
        (
            vec![reply("use", "we're a seed-stage startup raising a round")],
            vec!["founder-harness"],
        ),
        (
            vec![
                reply("use", "product specs and roadmaps"),
                reply("apps", "Claude and Cursor"),
                reply("ship", "I'm a PM; I hand over decisions and specs"),
            ],
            vec!["prd-template", "spec-completeness"],
        ),
        // Nothing in the catalog is about writing code: nothing is suggested.
        (vec![reply("use", "coding a Rust backend")], vec![]),
    ];
    for (replies, want) in cases {
        let a = by_model(m, &s, &replies, None).unwrap();
        assert_eq!(a.by, "model");
        assert_eq!(ids(&a), want, "{:?}", replies[0].text);
        let b = by_model(m, &s, &replies, None).unwrap();
        assert_eq!(a, b, "same answers, same list and scores");
        for i in &a.items {
            let sc = i.score.expect("the model scores what it suggests");
            assert!((FLOOR..=1000).contains(&sc), "{sc}");
        }
        assert!(a.items.len() <= TOP);
    }
}

#[test]
fn what_is_being_typed_counts_and_skips_do_not() {
    let Some(m) = model() else { return };
    let s = script();
    let none = by_model(m, &s, &[], None).unwrap();
    assert!(none.items.is_empty());
    let skipped = by_model(m, &s, &[reply("use", "skip")], None).unwrap();
    assert!(skipped.items.is_empty());
    let typing = by_model(
        m,
        &s,
        &[],
        Some("literature reviews and research questions"),
    )
    .unwrap();
    assert_eq!(ids(&typing).first(), Some(&"research-harness"));
}

#[test]
fn the_step_carries_the_models_suggestions() {
    let Some(m) = model() else { return };
    let (s, c) = (script(), starters());
    let r = vec![reply("use", "I write a weekly newsletter and essays")];
    let step = super::super::next_with(&s, &c, &r, Some(m), None);
    assert_eq!(step.suggested.by, "model");
    assert_eq!(ids(&step.suggested), vec!["writing-harness", "style-guide"]);
}

// ---- Without the model: keywords ------------------------------------------------------------

#[test]
fn without_the_model_the_scripts_keywords_suggest() {
    let (s, c) = (script(), starters());
    let none = super::super::next_with(&s, &c, &[], None, None);
    assert_eq!(none.suggested.by, "keywords");
    assert!(
        none.suggested.items.is_empty(),
        "no answers, no suggestions"
    );

    let r = vec![
        reply("use", "writing"),
        reply("apps", "Claude"),
        reply("ship", "documents"),
        reply("filing", "by topic"),
        reply("remember", "my voice and style"),
        reply("never", "send emails or pay for anything"),
    ];
    let step = super::super::next_with(&s, &c, &r, None, None);
    assert_eq!(step.suggested.by, "keywords");
    let got = ids(&step.suggested);
    for want in ["para", "style-guide", "side-effects-safety"] {
        assert!(got.contains(&want), "{want} in {got:?}");
    }
    assert!(step.suggested.items.iter().all(|i| i.score.is_none()));
    assert!(got.len() <= TOP);
    assert_eq!(
        step,
        super::super::next_with(&s, &c, &r, None, None),
        "same answers, same step"
    );
}

#[test]
fn without_the_model_what_is_being_typed_counts_as_the_current_answer() {
    let (s, c) = (script(), starters());
    let r = vec![
        reply("use", "skip"),
        reply("apps", "skip"),
        reply("ship", "skip"),
    ];
    let before = by_keywords(&s, &c, &r, None);
    assert!(!ids(&before).contains(&"para"));
    let typing = by_keywords(&s, &c, &r, Some("by topic"));
    assert!(ids(&typing).contains(&"para"), "{:?}", ids(&typing));
}

#[test]
fn keyword_suggestions_are_only_synapses_own_defaults() {
    let (s, c) = (script(), starters());
    let r = vec![reply(
        "use",
        "research and writing for my startup's investors",
    )];
    for i in by_keywords(&s, &c, &r, None).items {
        assert!(catalog().iter().any(|d| d.id == i.id), "{}", i.id);
    }
}
