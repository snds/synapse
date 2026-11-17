//! Session rules over their life (Stage L item L3.8, plan 18 §3.3 and threat T1, D240).
//!
//! Session start is paid by every session, so an extra rule there carries three limits: a token
//! budget, a scope and an end date ([`sy_model::notice::SessionRule`]; the budget is enforced by
//! [`crate::contract`]). This module adds the rule's life around those limits:
//!
//! - **Adding a rule** makes two records at once: the rule (`.sy/session-rules/<id>.json`) and the
//!   change-ledger row it is judged by (plan 16, `origin: correct`, `class: rule`). The row's
//!   window ends on the rule's end date, so the evaluator's verdict is due when the rule is.
//! - **Reviewing** decides each active rule's fate from the evaluator's verdict on that row:
//!   - a **regressed** or **dead** verdict retires the rule at once, end date or not;
//!   - on its end date a rule **retires**, unless the verdict is **holds**;
//!   - a rule that **holds** runs one more term, the same length as its first, under a new ledger
//!     row, so it proves itself again each term instead of living on one old verdict.
//! - **Nothing writes here.** [`plan`] returns the record and contract-section changes for one
//!   proposal; the caller adds the ledger rows and saves it for review, like every workspace write.
//!
//! Verdicts come from the ledger, never from this module: the change evaluator
//! (`sy_harness::changes`) or the owner gives them (D186), and the caller passes them in.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{Duration, NaiveDate};
use serde::Serialize;
use serde_json::{Value, json};
use sy_model::notice::{RuleState, Scope, SessionRule, rule_path, rule_text};

use crate::contract;

/// A rule with no start date runs this many days per term.
pub const DEFAULT_TERM_DAYS: i64 = 30;
/// The longest term: the ledger's longest window (`window_days`, 365).
pub const MAX_TERM_DAYS: i64 = 365;

/// The evaluator's verdict on a rule's ledger row (plan 16 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Holds,
    Probation,
    Regressed,
    Dead,
}

impl Verdict {
    pub fn parse(s: &str) -> Option<Verdict> {
        Some(match s {
            "holds" => Verdict::Holds,
            "probation" => Verdict::Probation,
            "regressed" => Verdict::Regressed,
            "dead" => Verdict::Dead,
            _ => return None,
        })
    }

    pub fn word(self) -> &'static str {
        match self {
            Verdict::Holds => "holds",
            Verdict::Probation => "probation",
            Verdict::Regressed => "regressed",
            Verdict::Dead => "dead",
        }
    }
}

/// What the evaluator (or the owner) says about one ledger row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Judged {
    pub verdict: Verdict,
    /// Its one line of evidence.
    pub evidence: String,
}

/// What review does to one rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum Action {
    /// The record's state becomes `retired`; the contract section drops it.
    Retire,
    /// One more term: a new end date, judged by a new ledger row.
    Renew { ends: String, change: String },
}

/// One rule's review: what happens and why, in a plain sentence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decision {
    pub rule: String,
    #[serde(flatten)]
    pub action: Action,
    pub why: String,
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn ymd(d: NaiveDate) -> String {
    d.to_string()
}

/// Days from `a` to `b` (both YYYY-MM-DD), or none when either isn't a date.
pub fn days_between(a: &str, b: &str) -> Option<i64> {
    Some((date(b)? - date(a)?).num_days())
}

/// A rule's term: from its start to its end date, 1 to [`MAX_TERM_DAYS`];
/// [`DEFAULT_TERM_DAYS`] when it has no start date.
pub fn term_days(r: &SessionRule) -> i64 {
    r.added
        .as_deref()
        .and_then(|a| days_between(a, &r.ends))
        .unwrap_or(DEFAULT_TERM_DAYS)
        .clamp(1, MAX_TERM_DAYS)
}

/// The ledger row id for a rule's term ending on `ends`: the rule's id (cut to fit) and the date.
pub fn change_id(rule: &str, ends: &str) -> String {
    let head: String = rule.chars().take(64 - 1 - ends.len()).collect();
    format!("{}-{ends}", head.trim_end_matches('-'))
}

/// The review of one rule on `today`, given the verdict on its ledger row. None: nothing to do
/// (retired already, or in force with no verdict against it).
pub fn decide(r: &SessionRule, judged: Option<&Judged>, today: &str) -> Option<Decision> {
    if r.state == RuleState::Retired {
        return None;
    }
    let retire = |why: String| {
        Some(Decision {
            rule: r.id.clone(),
            action: Action::Retire,
            why,
        })
    };
    if let Some(j) = judged.filter(|j| matches!(j.verdict, Verdict::Regressed | Verdict::Dead)) {
        return retire(format!(
            "The change evaluator says the rule {}: {}",
            if j.verdict == Verdict::Dead {
                "never fired"
            } else {
                "made things worse"
            },
            j.evidence
        ));
    }
    if today < r.ends.as_str() {
        return None;
    }
    match judged {
        Some(Judged {
            verdict: Verdict::Holds,
            evidence,
        }) => {
            let term = term_days(r);
            let ends =
                date(today).map_or_else(|| r.ends.clone(), |d| ymd(d + Duration::days(term)));
            let change = change_id(&r.id, &ends);
            Some(Decision {
                rule: r.id.clone(),
                why: format!(
                    "Its end date came, and the change evaluator says it still holds ({evidence}). \
                     It runs {term} more days, to {ends}, and is judged again then."
                ),
                action: Action::Renew { ends, change },
            })
        }
        Some(Judged {
            verdict: Verdict::Probation,
            evidence,
        }) => retire(format!(
            "Its end date came, and the change evaluator can't yet say it holds ({evidence})."
        )),
        _ => retire(match &r.change {
            Some(c) => format!(
                "Its end date came, and the ledger has no verdict on its change {c} that says it holds."
            ),
            None => {
                "Its end date came, and it names no ledger change, so nothing can say it holds."
                    .to_owned()
            }
        }),
    }
}

/// The review of every rule on `today`. `judged` holds the verdicts by ledger change id.
pub fn review(
    rules: &[SessionRule],
    judged: &BTreeMap<String, Judged>,
    today: &str,
) -> Vec<Decision> {
    let mut rules: Vec<&SessionRule> = rules.iter().collect();
    rules.sort_by(|a, b| a.id.cmp(&b.id));
    rules
        .into_iter()
        .filter_map(|r| {
            let j = r.change.as_ref().and_then(|c| judged.get(c));
            decide(r, j, today)
        })
        .collect()
}

/// The rules after review: retired ones say so; renewed ones carry their new end date and change.
pub fn after_review(rules: &[SessionRule], decisions: &[Decision]) -> Vec<SessionRule> {
    rules
        .iter()
        .map(|r| {
            let mut r = r.clone();
            match decisions.iter().find(|d| d.rule == r.id).map(|d| &d.action) {
                Some(Action::Retire) => r.state = RuleState::Retired,
                Some(Action::Renew { ends, change }) => {
                    r.ends = ends.clone();
                    r.change = Some(change.clone());
                }
                None => {}
            }
            r
        })
        .collect()
}

/// Who records a ledger row: the schema's `surface`, `family` and `device`.
#[derive(Debug, Clone, Copy)]
pub struct Who<'a> {
    pub surface: &'a str,
    pub family: &'a str,
    pub device: &'a str,
}

impl Who<'_> {
    /// The engine itself.
    pub fn engine(device: &str) -> Who<'_> {
        Who {
            surface: "sy",
            family: "sy",
            device,
        }
    }
}

/// The ledger row a rule's term is judged by (plan 16): class `rule`, origin `correct`, a window
/// that ends with the term. `test` is the row's test: `repeat` on the pattern the rule should stop
/// coming back, or `none` when only the owner can say it holds.
pub fn change_row(
    r: &SessionRule,
    change: &str,
    guess: &str,
    test: Value,
    window_days: i64,
    ts: &str,
    who: Who,
) -> Value {
    json!({
        "kind": "change", "id": change, "ts": ts, "ref": rule_path(&r.id), "class": "rule",
        "guess": guess, "test": test, "window_days": window_days.clamp(1, MAX_TERM_DAYS),
        "surface": who.surface, "family": who.family, "device": who.device, "origin": "correct",
    })
}

/// The row for a renewed term: the earlier row's guess, test and baseline, under a new id, from
/// now, with a window as long as the term.
pub fn renewal_row(earlier: &Value, change: &str, window_days: i64, ts: &str, who: Who) -> Value {
    let mut row = earlier.clone();
    if let Some(o) = row.as_object_mut() {
        for (k, v) in [
            ("id", json!(change)),
            ("ts", json!(ts)),
            ("window_days", json!(window_days.clamp(1, MAX_TERM_DAYS))),
            ("surface", json!(who.surface)),
            ("family", json!(who.family)),
            ("device", json!(who.device)),
            ("origin", json!("correct")),
        ] {
            o.insert(k.to_owned(), v);
        }
    }
    row
}

/// A new rule, as `sy rules add` takes it.
#[derive(Debug, Clone)]
pub struct NewRule {
    pub id: String,
    pub text: String,
    pub budget_tokens: u32,
    pub scope: Scope,
    pub ends: String,
    /// The guess the rule is made on, word for word (plan 16): "if agents read this, Y".
    pub guess: String,
    /// The rule-of-three pattern the rule should stop coming back, for a `repeat` test.
    pub pattern: Option<String>,
    /// The notice whose fix led to the rule.
    pub notice: Option<String>,
}

/// The rule record and its ledger row for a new rule added on `today`. Refused when the id is
/// taken, the end date isn't after today or is more than a year out, or the record fails its
/// schema's limits.
pub fn new_rule(
    new: &NewRule,
    existing: &[SessionRule],
    today: &str,
    ts: &str,
    who: Who,
) -> Result<(SessionRule, Value), String> {
    if existing.iter().any(|r| r.id == new.id) {
        return Err(format!(
            "a session rule {} already exists; pick another id",
            new.id
        ));
    }
    let days = days_between(today, &new.ends)
        .ok_or_else(|| format!("the end date {:?} isn't YYYY-MM-DD", new.ends))?;
    if days < 1 {
        return Err(format!(
            "the end date {} isn't after today ({today})",
            new.ends
        ));
    }
    if days > MAX_TERM_DAYS {
        return Err(format!(
            "the end date {} is {days} days out; a term is at most {MAX_TERM_DAYS} days",
            new.ends
        ));
    }
    if new.guess.chars().count() < 10 {
        return Err(
            "the guess must say what the rule should change, in 10 characters or more".into(),
        );
    }
    let change = change_id(&new.id, &new.ends);
    let rule = SessionRule {
        id: new.id.clone(),
        text: new.text.clone(),
        budget_tokens: new.budget_tokens,
        scope: new.scope.clone(),
        added: Some(today.to_owned()),
        ends: new.ends.clone(),
        state: RuleState::Active,
        notice: new.notice.clone(),
        change: Some(change.clone()),
    };
    rule.check()?;
    let test = match &new.pattern {
        Some(p) => json!({"type": "repeat", "pattern": p}),
        None => json!({"type": "none"}),
    };
    let row = change_row(&rule, &change, &new.guess, test, days, ts, who);
    Ok((rule, row))
}

/// The record and contract-section changes that turn `before` into `after`: each rule record that
/// differs is written (created when new), and the contract section in `contract_file` is
/// regenerated for `today`. Over budget is an error, so a rule that doesn't fit is never added.
pub fn plan(
    root: &Path,
    contract_file: &str,
    before: &[SessionRule],
    after: &[SessionRule],
    today: &str,
) -> Result<Vec<sy_write::Change>, String> {
    let schemas = sy_model::schema::Schemas::load()?;
    let mut changes = Vec::new();
    for r in after {
        let was = before.iter().find(|b| b.id == r.id);
        if was == Some(r) {
            continue;
        }
        r.check()?;
        let text = rule_text(r);
        let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        schemas
            .validate("session-rule", &v)
            .map_err(|e| format!("session rule {}: {}", r.id, e.join("; ")))?;
        let rel = rule_path(&r.id);
        let path = sy_write::proposal::inside(root, &rel).map_err(|e| e.to_string())?;
        let old = match sy_model::text::read_capped(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("{rel}: {e}")),
        };
        changes.push(sy_write::Change::new(&rel, old, text.into_bytes()));
    }
    let section =
        contract::propose(root, contract_file, after, today).map_err(|e| e.to_string())?;
    changes.extend(section.proposal.into_iter().flat_map(|p| p.changes));
    Ok(changes)
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
