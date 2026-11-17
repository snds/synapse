//! Session rules are kept up (`session-rules.*`; Stage L item L3.8, plan 18 §3.3, threat T1).
//!
//! Every session pays for the rules at session start, so a rule that has stopped helping must
//! go. The records live in `.sy/session-rules/` ([`sy_model::notice::RECORDS`]); each is judged by
//! a row in the change ledger (plan 16). This check reads both and says which rules need a
//! review. It never decides: `sy rules review` does, from the change evaluator's verdicts, as a
//! proposal.
//!
//! - `session-rules.records`: a record that fails its schema. Nothing reaches session start until
//!   it is fixed.
//! - `session-rules.ended`: an active rule past its end date. It already stopped showing; its
//!   record still says active.
//! - `session-rules.verdict`: an active rule whose ledger row was judged regressed or dead.
//! - `session-rules.unjudged`: an active rule with no ledger row, so nothing can say it holds; it
//!   will retire at its end date.

use std::path::Path;

use sy_model::notice::{RECORDS, RULES_DIR, RuleState};

use crate::{Issue, Severity, Snapshot, changes};

/// The issues for the session rules under `root` on `today` (YYYY-MM-DD).
pub fn issues(root: &Path, today: &str) -> Vec<Issue> {
    let dir = format!("{RECORDS}/{RULES_DIR}");
    let rules = match sy_model::notice::load(&root.join(RECORDS)) {
        Ok((rules, _)) => rules,
        Err(e) => {
            return vec![Issue::one(
                "session-rules.records",
                Severity::High,
                "quality",
                &dir,
                format!("A session-start record doesn't read: {e}"),
                "Correct the record so it matches its schema; until then no session rule or notice reaches session start.",
                "edit",
            )];
        }
    };
    let ledger =
        sy_model::text::read_to_string_capped(root.join(changes::LEDGER)).unwrap_or_default();
    let (ids, closed) = changes::closing(&ledger);
    let mut out = Vec::new();
    for r in rules.iter().filter(|r| r.state == RuleState::Active) {
        let path = sy_model::notice::rule_path(&r.id);
        let review = "Run 'sy rules review': it retires the rule, or renews it for one more term when the change evaluator says it still holds.";
        if today >= r.ends.as_str() {
            out.push(Issue::one(
                "session-rules.ended",
                Severity::Medium,
                "quality",
                &path,
                format!(
                    "Session rule {} reached its end date ({}). It no longer shows at session start, but its record still says active.",
                    r.id, r.ends
                ),
                review,
                "mechanical",
            ));
            continue;
        }
        match r.change.as_deref() {
            Some(c) if matches!(closed.get(c).map(String::as_str), Some("regressed" | "dead")) => {
                out.push(Issue::one(
                    "session-rules.verdict",
                    Severity::Medium,
                    "quality",
                    &path,
                    format!(
                        "Session rule {} is still in force, but the change evaluator judged its change {c} {}.",
                        r.id, closed[c]
                    ),
                    review,
                    "mechanical",
                ));
            }
            Some(c) if !ids.contains(c) => out.push(Issue::one(
                "session-rules.unjudged",
                Severity::Low,
                "quality",
                &path,
                format!(
                    "Session rule {} names change {c}, which the change ledger doesn't record, so nothing can say it holds.",
                    r.id
                ),
                "Record the rule's change in the ledger with a test, or let the rule retire at its end date.",
                "edit",
            )),
            None => out.push(Issue::one(
                "session-rules.unjudged",
                Severity::Low,
                "quality",
                &path,
                format!(
                    "Session rule {} names no change in the ledger, so nothing can say it holds.",
                    r.id
                ),
                "Record the rule's change in the ledger with a test, or let the rule retire at its end date.",
                "edit",
            )),
            _ => {}
        }
    }
    out
}

pub(crate) fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let today = chrono::Utc::now().date_naive().to_string();
    issues.extend(self::issues(&snap.root, &today));
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: &str = r#"{"id":"handoff-five","text":"Keep the Live handoff short.","budget_tokens":20,
        "scope":{"level":"workspace"},"added":"2026-11-16","ends":"2026-12-16","state":"active",
        "change":"handoff-five-2026-12-16"}"#;
    const CHANGE: &str = r#"{"kind":"change","id":"handoff-five-2026-12-16","ts":"2026-11-16T10:00:00Z","ref":".sy/session-rules/handoff-five.json","class":"rule","guess":"If agents read this, batons stay small.","test":{"type":"none"},"window_days":30,"surface":"sy","family":"sy","device":"mbp","origin":"correct"}"#;

    fn ws(rule: &str, ledger: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".sy/session-rules")).unwrap();
        std::fs::create_dir_all(d.path().join("06-context")).unwrap();
        std::fs::write(d.path().join(".sy/session-rules/handoff-five.json"), rule).unwrap();
        std::fs::write(d.path().join(changes::LEDGER), ledger).unwrap();
        d
    }

    fn checks(d: &tempfile::TempDir, today: &str) -> Vec<String> {
        issues(d.path(), today)
            .into_iter()
            .map(|i| i.check)
            .collect()
    }

    #[test]
    fn a_judged_rule_in_its_term_is_fine() {
        let d = ws(RULE, &format!("{CHANGE}\n"));
        assert!(checks(&d, "2026-11-20").is_empty());
        // No records at all is fine too.
        assert!(issues(tempfile::tempdir().unwrap().path(), "2026-11-20").is_empty());
    }

    #[test]
    fn an_ended_rule_still_marked_active_needs_review() {
        let d = ws(RULE, &format!("{CHANGE}\n"));
        assert_eq!(checks(&d, "2026-12-16"), vec!["session-rules.ended"]);
        let retired = RULE.replace(r#""state":"active""#, r#""state":"retired""#);
        assert!(checks(&ws(&retired, CHANGE), "2027-01-01").is_empty());
    }

    #[test]
    fn a_regressed_or_dead_verdict_needs_review() {
        let verdict = r#"{"kind":"verdict","id":"handoff-five-2026-12-16","ts":"2026-11-30T00:00:00Z","verdict":"dead","evidence":"never fired","by":"check","surface":"sy","family":"sy","device":"mbp"}"#;
        let d = ws(RULE, &format!("{CHANGE}\n{verdict}\n"));
        let found = issues(d.path(), "2026-12-01");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].check, "session-rules.verdict");
        assert!(found[0].summary.contains("dead"), "{}", found[0].summary);
    }

    #[test]
    fn a_rule_nothing_can_judge_is_named() {
        assert_eq!(
            checks(&ws(RULE, ""), "2026-11-20"),
            vec!["session-rules.unjudged"]
        );
        let unlinked = RULE.replace(r#","change":"handoff-five-2026-12-16""#, "");
        assert_eq!(
            checks(&ws(&unlinked, ""), "2026-11-20"),
            vec!["session-rules.unjudged"]
        );
    }

    #[test]
    fn a_record_that_fails_its_schema_is_one_high_issue() {
        let bad = RULE.replace(r#""budget_tokens":20"#, r#""budget_tokens":900"#);
        let found = issues(ws(&bad, "").path(), "2026-11-20");
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].check.as_str(), found[0].severity),
            ("session-rules.records", Severity::High)
        );
    }
}
