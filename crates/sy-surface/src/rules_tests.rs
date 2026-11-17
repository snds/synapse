use std::collections::BTreeMap;

use serde_json::json;
use sy_model::notice::{Level, RuleState, Scope, SessionRule};

use super::*;

const TS: &str = "2026-11-16T10:00:00Z";

fn rule(id: &str, added: &str, ends: &str, change: Option<&str>) -> SessionRule {
    SessionRule {
        id: id.into(),
        text: "Keep the Live handoff to the newest five entries.".into(),
        budget_tokens: 20,
        scope: Scope::workspace(),
        added: Some(added.into()),
        ends: ends.into(),
        state: RuleState::Active,
        notice: None,
        change: change.map(str::to_owned),
    }
}

fn judged(v: Verdict) -> Judged {
    Judged {
        verdict: v,
        evidence: "pattern baton-size has not come back".into(),
    }
}

fn who() -> Who<'static> {
    Who::engine("mbp")
}

#[test]
fn before_its_end_date_a_rule_is_left_alone_unless_it_regressed_or_died() {
    let r = rule("handoff-five", "2026-11-01", "2026-12-01", Some("c"));
    assert_eq!(decide(&r, None, "2026-11-20"), None);
    assert_eq!(
        decide(&r, Some(&judged(Verdict::Holds)), "2026-11-20"),
        None
    );
    assert_eq!(
        decide(&r, Some(&judged(Verdict::Probation)), "2026-11-20"),
        None
    );
    for v in [Verdict::Regressed, Verdict::Dead] {
        let d = decide(&r, Some(&judged(v)), "2026-11-20").unwrap();
        assert_eq!(d.action, Action::Retire, "{v:?}");
        assert!(d.why.contains("change evaluator"), "{}", d.why);
    }
}

#[test]
fn on_its_end_date_a_rule_retires_unless_it_holds() {
    let r = rule("handoff-five", "2026-11-01", "2026-12-01", Some("c"));
    for (j, word) in [
        (None, "no verdict"),
        (Some(judged(Verdict::Probation)), "can't yet say"),
    ] {
        let d = decide(&r, j.as_ref(), "2026-12-01").unwrap();
        assert_eq!(d.action, Action::Retire);
        assert!(d.why.contains(word), "{}", d.why);
    }
    let unlinked = rule("handoff-five", "2026-11-01", "2026-12-01", None);
    let d = decide(&unlinked, None, "2026-12-05").unwrap();
    assert!(d.why.contains("names no ledger change"), "{}", d.why);
}

#[test]
fn a_rule_that_holds_runs_one_more_term_under_a_new_row() {
    let r = rule("handoff-five", "2026-11-01", "2026-12-01", Some("c"));
    let d = decide(&r, Some(&judged(Verdict::Holds)), "2026-12-01").unwrap();
    assert_eq!(
        d.action,
        Action::Renew {
            ends: "2026-12-31".into(),
            change: "handoff-five-2026-12-31".into()
        }
    );
    assert!(d.why.contains("30 more days"), "{}", d.why);
    // A review a few days late counts the term from the review, so the rule gets a full term.
    let d = decide(&r, Some(&judged(Verdict::Holds)), "2026-12-04").unwrap();
    assert!(matches!(d.action, Action::Renew { ref ends, .. } if ends == "2027-01-03"));
}

#[test]
fn retired_rules_stay_retired() {
    let mut r = rule("handoff-five", "2026-11-01", "2026-12-01", Some("c"));
    r.state = RuleState::Retired;
    assert_eq!(decide(&r, Some(&judged(Verdict::Dead)), "2027-01-01"), None);
}

#[test]
fn review_looks_verdicts_up_by_each_rules_change() {
    let rules = vec![
        rule("b-rule", "2026-11-01", "2026-12-01", Some("b-row")),
        rule("a-rule", "2026-11-01", "2026-12-01", Some("a-row")),
        rule("c-rule", "2026-11-01", "2027-01-01", Some("c-row")),
    ];
    let mut j = BTreeMap::new();
    j.insert("a-row".to_owned(), judged(Verdict::Holds));
    j.insert("c-row".to_owned(), judged(Verdict::Dead));
    let ds = review(&rules, &j, "2026-12-01");
    let got: Vec<(&str, bool)> = ds
        .iter()
        .map(|d| (d.rule.as_str(), d.action == Action::Retire))
        .collect();
    assert_eq!(
        got,
        vec![("a-rule", false), ("b-rule", true), ("c-rule", true)]
    );
    let after = after_review(&rules, &ds);
    let a = after.iter().find(|r| r.id == "a-rule").unwrap();
    assert_eq!(
        (a.ends.as_str(), a.change.as_deref()),
        ("2026-12-31", Some("a-rule-2026-12-31"))
    );
    assert!(
        after
            .iter()
            .filter(|r| r.id != "a-rule")
            .all(|r| r.state == RuleState::Retired)
    );
}

#[test]
fn terms_and_ids() {
    let mut r = rule("x1", "2026-11-01", "2027-02-01", None);
    assert_eq!(term_days(&r), 92);
    r.added = None;
    assert_eq!(term_days(&r), DEFAULT_TERM_DAYS);
    r.added = Some("2020-01-01".into());
    assert_eq!(term_days(&r), MAX_TERM_DAYS);
    let long = "a".repeat(64);
    let id = change_id(&long, "2027-01-01");
    assert_eq!(id.len(), 64);
    assert!(id.ends_with("-2027-01-01"));
}

fn new_rule_input() -> NewRule {
    NewRule {
        id: "handoff-five".into(),
        text: "Keep the Live handoff to the newest five entries.".into(),
        budget_tokens: 20,
        scope: Scope {
            level: Level::Project,
            name: Some("warpcore".into()),
        },
        ends: "2026-12-16".into(),
        guess: "If agents read this, no baton passes 12 KB again this month.".into(),
        pattern: Some("baton-size".into()),
        notice: Some("baton-split-warpcore".into()),
    }
}

#[test]
fn a_new_rule_comes_with_the_ledger_row_it_is_judged_by() {
    let (r, row) = new_rule(&new_rule_input(), &[], "2026-11-16", TS, who()).unwrap();
    assert_eq!(r.change.as_deref(), Some("handoff-five-2026-12-16"));
    assert_eq!(r.added.as_deref(), Some("2026-11-16"));
    let schemas = sy_model::schema::Schemas::load().unwrap();
    schemas.validate("change-effect", &row).unwrap();
    assert_eq!(row["origin"], "correct");
    assert_eq!(row["class"], "rule");
    assert_eq!(row["window_days"], 30, "the window ends with the term");
    assert_eq!(
        row["test"],
        json!({"type": "repeat", "pattern": "baton-size"})
    );
    assert_eq!(row["ref"], ".sy/session-rules/handoff-five.json");

    let mut no_pattern = new_rule_input();
    no_pattern.pattern = None;
    let (_, row) = new_rule(&no_pattern, &[], "2026-11-16", TS, who()).unwrap();
    assert_eq!(row["test"], json!({"type": "none"}));
    schemas.validate("change-effect", &row).unwrap();
}

#[test]
fn a_new_rule_needs_all_three_limits_in_range() {
    let ok = new_rule_input();
    let (taken, _) = new_rule(&ok, &[], "2026-11-16", TS, who()).unwrap();
    let e = new_rule(&ok, &[taken], "2026-11-16", TS, who()).unwrap_err();
    assert!(e.contains("already exists"), "{e}");
    for (ends, word) in [
        ("2026-11-16", "isn't after today"),
        ("2028-01-01", "at most 365"),
        ("soon", "isn't YYYY-MM-DD"),
    ] {
        let mut n = new_rule_input();
        n.ends = ends.into();
        let e = new_rule(&n, &[], "2026-11-16", TS, who()).unwrap_err();
        assert!(e.contains(word), "{ends}: {e}");
    }
    let mut n = new_rule_input();
    n.budget_tokens = 301;
    assert!(
        new_rule(&n, &[], "2026-11-16", TS, who())
            .unwrap_err()
            .contains("budget_tokens")
    );
    let mut n = new_rule_input();
    n.scope = Scope {
        level: Level::Project,
        name: None,
    };
    assert!(
        new_rule(&n, &[], "2026-11-16", TS, who())
            .unwrap_err()
            .contains("must name its project")
    );
}

#[test]
fn a_renewal_row_keeps_the_guess_and_test_and_counts_afresh() {
    let (r, first) = new_rule(&new_rule_input(), &[], "2026-11-16", TS, who()).unwrap();
    let row = renewal_row(
        &first,
        &change_id(&r.id, "2027-01-15"),
        30,
        "2026-12-16T09:00:00Z",
        who(),
    );
    assert_eq!(row["id"], "handoff-five-2027-01-15");
    assert_eq!(row["guess"], first["guess"]);
    assert_eq!(row["test"], first["test"]);
    assert_eq!(row["ts"], "2026-12-16T09:00:00Z");
    sy_model::schema::Schemas::load()
        .unwrap()
        .validate("change-effect", &row)
        .unwrap();
}

#[test]
fn plan_writes_the_records_and_the_section_and_nothing_else() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("AGENTS.md"), "# Mine\r\n\r\nMy text.\r\n").unwrap();
    let (r, _) = new_rule(&new_rule_input(), &[], "2026-11-16", TS, who()).unwrap();
    let changes = plan(
        d.path(),
        "AGENTS.md",
        &[],
        std::slice::from_ref(&r),
        "2026-11-16",
    )
    .unwrap();
    let paths: Vec<&str> = changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(
        paths,
        vec![".sy/session-rules/handoff-five.json", "AGENTS.md"]
    );
    assert!(changes[0].before.is_empty(), "a new record is created");
    let after = String::from_utf8(changes[1].after.clone()).unwrap();
    assert!(after.starts_with("# Mine\r\n\r\nMy text.\r\n"), "{after}");
    assert!(
        after.contains("- In project warpcore: Keep the Live handoff"),
        "{after}"
    );
    // Applied, the records read back as the rules planned.
    let p = sy_write::Proposal {
        title: "t".into(),
        why: "w".into(),
        changes,
    };
    sy_write::proposal::apply(d.path(), &p, std::time::Duration::ZERO).unwrap();
    let (rules, _) = crate::contract::load(&d.path().join(".sy")).unwrap();
    assert_eq!(rules, vec![r.clone()]);

    // Retiring it rewrites the record and takes the section out; an unchanged rule isn't touched.
    let mut retired = r.clone();
    retired.state = RuleState::Retired;
    let changes = plan(
        d.path(),
        "AGENTS.md",
        std::slice::from_ref(&r),
        &[retired],
        "2026-11-20",
    )
    .unwrap();
    assert_eq!(changes.len(), 2);
    let after = String::from_utf8(changes[1].after.clone()).unwrap();
    assert_eq!(after, "# Mine\r\n\r\nMy text.\r\n");
    assert!(
        plan(
            d.path(),
            "AGENTS.md",
            std::slice::from_ref(&r),
            std::slice::from_ref(&r),
            "2026-11-16"
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn plan_refuses_a_rule_that_breaks_the_budget() {
    let d = tempfile::tempdir().unwrap();
    let rules: Vec<SessionRule> = (0..20)
        .map(|i| {
            let mut r = rule(&format!("rule-{i:02}"), "2026-11-01", "2027-01-01", None);
            r.text = format!("Rule number {i}: keep every handoff short, plain and current.");
            r
        })
        .collect();
    let e = plan(d.path(), "AGENTS.md", &[], &rules, "2026-11-16").unwrap_err();
    assert!(e.contains("over the budget of 300"), "{e}");
}
