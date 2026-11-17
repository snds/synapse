//! The change ledger is well formed (`changes.ledger`; plan 16, D182–D190).
//!
//! A self-improving workspace records each change it makes to itself in
//! `06-context/change-ledger.jsonl`: the guess it was made on, a test that proves it, and a
//! window, with verdicts appended later. The verdicts are only as good as the rows, so every line
//! is checked against `schemas/v1/change-effect.schema.json`, every change id is used once, and
//! every verdict names a change recorded above it. Running the tests themselves is the
//! workspace's ledger tool (or, later, the service), never this check: a check reads, it doesn't
//! judge whether a change helped.
//!
//! No ledger is fine: a workspace that hasn't recorded a change yet has nothing to check.

use std::collections::BTreeSet;

use serde_json::Value;
use sy_model::schema::Schemas;

use crate::{Issue, Severity, Snapshot};

/// Where the ledger lives in every workspace (D190).
pub const LEDGER: &str = "06-context/change-ledger.jsonl";

/// Verdicts that close a change; probation keeps it open (plan 16 §2).
pub const CLOSING: [&str; 3] = ["holds", "regressed", "dead"];

/// The ledger's change ids, and each change's latest closing verdict, from its text. Lines that
/// don't read are skipped here; [`problems`] names them.
pub fn closing(text: &str) -> (BTreeSet<String>, std::collections::BTreeMap<String, String>) {
    let mut ids = BTreeSet::new();
    let mut closed = std::collections::BTreeMap::new();
    for row in text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let id = row.get("id").and_then(Value::as_str).unwrap_or_default();
        match row.get("kind").and_then(Value::as_str) {
            Some("change") => {
                ids.insert(id.to_owned());
            }
            Some("verdict") => {
                if let Some(v) = row
                    .get("verdict")
                    .and_then(Value::as_str)
                    .filter(|v| CLOSING.contains(v))
                {
                    closed.insert(id.to_owned(), v.to_owned());
                }
            }
            _ => {}
        }
    }
    (ids, closed)
}

/// Problems in a ledger's text, one per line that has one: `(line number, problem)`.
pub fn problems(text: &str, schemas: &Schemas) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut ids = BTreeSet::new();
    for (n, line) in text.lines().enumerate() {
        let n = n + 1;
        if line.trim().is_empty() {
            continue;
        }
        let row: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                out.push((n, format!("isn't JSON ({e})")));
                continue;
            }
        };
        if let Err(errs) = schemas.validate("change-effect", &row) {
            out.push((n, schema_problem(&row, errs)));
            continue;
        }
        let id = row
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        match row.get("kind").and_then(Value::as_str) {
            Some("change") => {
                if !ids.insert(id.clone()) {
                    out.push((n, format!("change id `{id}` is already used above")));
                }
            }
            Some("verdict") if !ids.contains(&id) => {
                out.push((
                    n,
                    format!("verdict names `{id}`, which no change above records"),
                ));
            }
            _ => {}
        }
    }
    out
}

/// A schema failure in words. A row is either a change or a verdict, so the validator's own
/// message ("not valid under any of the schemas") says neither which nor why: name the kind and
/// the field that's wrong instead.
fn schema_problem(row: &Value, errs: Vec<String>) -> String {
    let kind = row.get("kind").and_then(Value::as_str);
    let Some(kind @ ("change" | "verdict")) = kind else {
        return "has no `kind` of `change` or `verdict`".to_owned();
    };
    let known: &[&str] = if kind == "change" {
        &[
            "kind",
            "id",
            "ts",
            "ref",
            "class",
            "guess",
            "test",
            "window_days",
            "surface",
            "family",
            "device",
            "fires",
            "window_sessions",
            "baseline",
            "note",
            "origin",
        ]
    } else {
        &[
            "kind", "id", "ts", "verdict", "evidence", "by", "surface", "family", "device",
        ]
    };
    if let Some(obj) = row.as_object()
        && let Some(extra) = obj.keys().find(|k| !known.contains(&k.as_str()))
    {
        return format!("is a {kind} row with a field the schema doesn't have: `{extra}`");
    }
    let id = row.get("id").and_then(Value::as_str).unwrap_or_default();
    let slug = id.len() >= 2
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.starts_with('-');
    if !slug {
        return format!(
            "is a {kind} row whose `id` `{id}` isn't a slug of 2 to 64 lowercase letters, digits and hyphens"
        );
    }
    if kind == "verdict" {
        let by = row.get("by").and_then(Value::as_str).unwrap_or_default();
        if !matches!(by, "check" | "owner" | "sean") {
            return format!(
                "is a verdict by `{by}`; only the ledger's check or the owner gives one"
            );
        }
    }
    let first = errs.into_iter().next().unwrap_or_default();
    let short: String = first.chars().take(100).collect();
    format!("is a {kind} row the change-effect schema refuses ({short})")
}

pub(crate) fn check(snap: &Snapshot, schemas: &Schemas, issues: &mut Vec<Issue>) {
    let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join(LEDGER)) else {
        return;
    };
    let found = problems(&text, schemas);
    if found.is_empty() {
        return;
    }
    let lines: Vec<String> = found
        .iter()
        .take(3)
        .map(|(n, p)| format!("line {n} {p}"))
        .collect();
    let more = found.len().saturating_sub(3);
    issues.push(Issue::one(
        "changes.ledger",
        Severity::High,
        "quality",
        LEDGER,
        format!(
            "{} in the change ledger: {}{}",
            crate::counted(found.len(), "line has a problem", "lines have a problem"),
            lines.join("; "),
            if more > 0 {
                format!("; and {more} more")
            } else {
                String::new()
            }
        ),
        "Correct the line by appending a new row, never by editing an old one; a row the schema refuses can't get a verdict.",
        "edit",
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schemas() -> Schemas {
        Schemas::load().expect("schemas compile")
    }

    const CHANGE: &str = r#"{"kind":"change","id":"route-palette","ts":"2026-11-05T15:12:21Z","ref":"03-skills/x/SKILL.md","class":"route","guess":"If I add this, the next agent loads x.","test":{"type":"route","utterance":"palette","expect":["x"]},"window_days":14,"surface":"claude-code","family":"claude","device":"mbp"}"#;
    const VERDICT: &str = r#"{"kind":"verdict","id":"route-palette","ts":"2026-11-19T15:12:21Z","verdict":"holds","evidence":"loads x","by":"check","surface":"claude-code","family":"claude","device":"mbp"}"#;

    #[test]
    fn a_clean_ledger_has_no_problems() {
        let text = format!("{CHANGE}\n{VERDICT}\n\n");
        assert!(problems(&text, &schemas()).is_empty());
    }

    #[test]
    fn bad_lines_are_named_by_number() {
        let s = schemas();
        let found = problems(&format!("{CHANGE}\nnot json\n{CHANGE}\n"), &s);
        assert_eq!(
            found.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert!(found[1].1.contains("already used"));
    }

    #[test]
    fn a_verdict_needs_its_change_above_it() {
        let found = problems(&format!("{VERDICT}\n{CHANGE}\n"), &schemas());
        assert_eq!(found.len(), 1);
        assert!(found[0].1.contains("no change above"));
    }

    #[test]
    fn a_short_id_is_named() {
        let bad = CHANGE.replace(r#""id":"route-palette""#, r#""id":"a""#);
        let found = problems(&format!("{bad}\n"), &schemas());
        assert!(found[0].1.contains("isn't a slug"), "{}", found[0].1);
    }

    #[test]
    fn an_unknown_field_is_named() {
        let bad = CHANGE.replace(r#""window_days":14"#, r#""window_days":14,"score":3"#);
        let found = problems(&format!("{bad}\n"), &schemas());
        assert!(found[0].1.contains("`score`"), "{}", found[0].1);
    }

    #[test]
    fn the_schema_refuses_a_self_graded_verdict() {
        let bad = VERDICT.replace(r#""by":"check""#, r#""by":"claude""#);
        let found = problems(&format!("{CHANGE}\n{bad}\n"), &schemas());
        assert_eq!(found.len(), 1);
        assert!(
            found[0].1.contains("only the ledger's check or the owner"),
            "{}",
            found[0].1
        );
    }
}
