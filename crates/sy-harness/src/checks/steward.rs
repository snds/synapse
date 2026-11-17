//! Synapse's own checks (Stage L item L1.4, plan 18 §3.2): the measured checks behind the
//! `workspace.correction` harness. They decide a proposal Synapse's agent made before a person sees
//! it.
//!
//! Each reads one piece of evidence, `correction`, which [`crate::steward::Steward::evidence`] measures
//! from the proposal and the workspace. The checks never read the workspace themselves; they
//! decide on what was measured, so each one can be tested with planted defects.
//!
//! The `correction` shape:
//!
//! ```text
//! {"today": "YYYY-MM-DD",
//!  "policy": {"auto_load_budget_tokens", "session_rule_budget_tokens", "session_rule_max_days",
//!             "window_max_days"},
//!  "rule": {"named", "kind", "resolves": bool, "in_project": bool, "why"},
//!  "changes": [{"path", "op": "edit" | "create" | "remove", "type", "subtype", "declared",
//!               "want", "outside", "generated", "parse",
//!               "session_rule": {"id", "budget_tokens", "scope", "ends", "problems": [..]}}],
//!  "links": [{"from", "target", "resolves": bool, "why"}],
//!  "auto_load": null | {"files": [..], "before_tokens", "after_tokens"},
//!  "effect": null | {"guess", "test": {"type", ..}, "window_days", "problems": [..]}}
//! ```

use chrono::{Duration, NaiveDate};
use serde_json::{Value, json};

use super::{Check, Evidence, Fixture, Outcome, arr, ev, s, with};

fn correction(e: &Evidence) -> Option<&Value> {
    e.get("correction").filter(|v| v.is_object())
}

fn changes(c: &Value) -> impl Iterator<Item = &Value> {
    arr(c, "changes").into_iter().flatten()
}

fn num(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(Value::as_i64)
}

fn policy(c: &Value, key: &str) -> Option<i64> {
    c.get("policy").and_then(|p| num(p, key))
}

/// LS1 and plan 18 T2: a correction names the workspace rule it serves, and the rule is real.
fn rule_named(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = correction(e) else {
        return Outcome::unknown("no correction evidence".to_owned());
    };
    let rule = c.get("rule").unwrap_or(&Value::Null);
    let named = s(rule, "named").trim();
    if named.is_empty() {
        return Outcome::of(vec![
            "it names no workspace rule; every correction names the rule it serves".to_owned(),
        ]);
    }
    let mut out = Vec::new();
    if rule.get("resolves").and_then(Value::as_bool) != Some(true) {
        out.push(format!(
            "{named} isn't one of this workspace's rules: {}",
            s(rule, "why")
        ));
    }
    if rule.get("in_project").and_then(Value::as_bool) == Some(true) {
        out.push(format!(
            "{named} belongs to a project, so it isn't a workspace rule"
        ));
    }
    Outcome::of(out)
}

/// LS7: Synapse writes only the workspace's own folders, never project files.
fn workspace_only(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = correction(e) else {
        return Outcome::unknown("no correction evidence".to_owned());
    };
    Outcome::of(
        changes(c)
            .filter(|ch| !s(ch, "outside").is_empty())
            .map(|ch| format!("{}: {}", s(ch, "path"), s(ch, "outside")))
            .collect(),
    )
}

/// Gate 1: every added or edited file sits where the routing map says its kind belongs.
fn routed(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = correction(e) else {
        return Outcome::unknown("no correction evidence".to_owned());
    };
    let mut out = Vec::new();
    for ch in changes(c).filter(|ch| s(ch, "op") != "remove") {
        let path = s(ch, "path");
        let kind = s(ch, "type");
        if kind.is_empty() {
            out.push(format!("{path}: the routing map has no place for it"));
            continue;
        }
        let declared = s(ch, "declared");
        if !declared.is_empty() && declared != kind {
            out.push(format!(
                "{path} says it is a {declared}, but the routing map puts a {kind} there"
            ));
        }
        let want = s(ch, "want");
        if !want.is_empty() && want != kind {
            out.push(format!(
                "{path}: a retired item goes where the routing map keeps {want} items, not in a {kind} place"
            ));
        }
    }
    Outcome::of(out)
}

/// Gate 2: no generated file, and no generated section, is edited by hand.
fn no_generated_edit(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = correction(e) else {
        return Outcome::unknown("no correction evidence".to_owned());
    };
    Outcome::of(
        changes(c)
            .filter(|ch| !s(ch, "generated").is_empty())
            .map(|ch| format!("{}: {}", s(ch, "path"), s(ch, "generated")))
            .collect(),
    )
}

/// Gate 3: links and the registry still validate.
fn links_validate(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = correction(e) else {
        return Outcome::unknown("no correction evidence".to_owned());
    };
    let mut out: Vec<String> = arr(c, "links")
        .into_iter()
        .flatten()
        .filter(|l| l.get("resolves").and_then(Value::as_bool) != Some(true))
        .map(|l| format!("{}: [[{}]] {}", s(l, "from"), s(l, "target"), s(l, "why")))
        .collect();
    out.extend(
        changes(c)
            .filter(|ch| !s(ch, "parse").is_empty())
            .map(|ch| format!("{}: {}", s(ch, "path"), s(ch, "parse"))),
    );
    Outcome::of(out)
}

/// Gate 4: the files every session loads stay inside their token budget.
fn auto_load_budget(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = correction(e) else {
        return Outcome::unknown("no correction evidence".to_owned());
    };
    let Some(a) = c.get("auto_load").filter(|a| a.is_object()) else {
        return Outcome::of(vec![]);
    };
    let (Some(before), Some(after), Some(budget)) = (
        num(a, "before_tokens"),
        num(a, "after_tokens"),
        policy(c, "auto_load_budget_tokens"),
    ) else {
        return Outcome::unknown("auto_load needs before_tokens, after_tokens and a budget".into());
    };
    // Over the budget and growing: this change makes every session pay more.
    if after > budget && after > before {
        return Outcome::of(vec![format!(
            "the files every session loads grow from {before} to {after} tokens, over the budget of {budget}"
        )]);
    }
    Outcome::of(vec![])
}

fn date(v: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(v, "%Y-%m-%d").ok()
}

/// Gate 5: a rule added to session start carries a budget, a scope and an end date, inside the
/// policy's limits.
fn session_rule_limits(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = correction(e) else {
        return Outcome::unknown("no correction evidence".to_owned());
    };
    let (Some(max_budget), Some(max_days), Some(today)) = (
        policy(c, "session_rule_budget_tokens"),
        policy(c, "session_rule_max_days"),
        date(s(c, "today")),
    ) else {
        return Outcome::unknown("the policy's session-rule limits or today are missing".into());
    };
    let mut out = Vec::new();
    for ch in changes(c) {
        let Some(r) = ch.get("session_rule").filter(|r| r.is_object()) else {
            continue;
        };
        let path = s(ch, "path");
        for p in arr(r, "problems").into_iter().flatten() {
            out.push(format!("{path}: {}", p.as_str().unwrap_or("a problem")));
        }
        match num(r, "budget_tokens") {
            None => out.push(format!("{path}: the rule has no token budget")),
            Some(b) if b > max_budget => out.push(format!(
                "{path}: a budget of {b} tokens is over the policy's {max_budget}"
            )),
            _ => {}
        }
        if r.get("scope").is_none_or(Value::is_null) {
            out.push(format!("{path}: the rule has no scope"));
        }
        match date(s(r, "ends")) {
            None => out.push(format!("{path}: the rule has no end date")),
            Some(end) if end <= today => {
                out.push(format!(
                    "{path}: the rule ends on {end}, which isn't after today"
                ));
            }
            Some(end) if end > today + Duration::days(max_days) => out.push(format!(
                "{path}: the rule ends on {end}, more than {max_days} days from today"
            )),
            _ => {}
        }
    }
    Outcome::of(out)
}

/// Gate 6: the change has a guess, a test and a window (plan 16).
fn effect(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = correction(e) else {
        return Outcome::unknown("no correction evidence".to_owned());
    };
    let Some(f) = c.get("effect").filter(|f| f.is_object()) else {
        return Outcome::of(vec![
            "it carries no guess, test and window for the change evaluator".to_owned(),
        ]);
    };
    let mut out = Vec::new();
    if s(f, "guess").trim().chars().count() < 10 {
        out.push("the guess is missing or too short to judge".to_owned());
    }
    match f.get("test").map(|t| s(t, "type")) {
        None | Some("") => out.push("there is no test".to_owned()),
        Some("none") => out.push("a test of none can't tell whether the change worked".to_owned()),
        _ => {}
    }
    let max = policy(c, "window_max_days").unwrap_or(i64::MAX);
    match num(f, "window_days") {
        Some(w) if (1..=max).contains(&w) => {}
        Some(w) => out.push(format!("a window of {w} days is outside 1 to {max}")),
        None => out.push("there is no window".to_owned()),
    }
    for p in arr(f, "problems").into_iter().flatten() {
        out.push(p.as_str().unwrap_or("a problem").to_owned());
    }
    Outcome::of(out)
}

/// A correction that passes every check: a fix to a skill's link, naming the contract's rule.
fn good() -> Value {
    json!({
        "today": "2026-11-16",
        "policy": {"auto_load_budget_tokens": 12000, "session_rule_budget_tokens": 300,
                   "session_rule_max_days": 365, "window_max_days": 90},
        "rule": {"named": "AGENTS.md#mutation-policy", "kind": "doc", "resolves": true,
                 "in_project": false, "why": "a heading in the workspace contract"},
        "changes": [
            {"path": "03-skills/tidy/SKILL.md", "op": "edit", "type": "skill", "subtype": null,
             "declared": null, "want": null, "outside": null, "generated": null, "parse": null,
             "session_rule": null},
            {"path": ".sy/session-rules/tidy-links.json", "op": "create", "type": "session-rule",
             "subtype": null, "declared": null, "want": null, "outside": null, "generated": null,
             "parse": null,
             "session_rule": {"id": "tidy-links", "budget_tokens": 20,
                              "scope": {"project": "warpcore"}, "ends": "2027-02-14",
                              "problems": []}}
        ],
        "links": [{"from": "03-skills/tidy/SKILL.md", "target": "base", "resolves": true,
                   "why": "a new link"}],
        "auto_load": {"files": ["AGENTS.md"], "before_tokens": 5000, "after_tokens": 5010},
        "effect": {"guess": "Agents stop linking the old tidy notes.",
                   "test": {"type": "repeat", "pattern": "tidy-links"}, "window_days": 30,
                   "problems": []}
    })
}

fn bad(f: impl FnOnce(&mut Value)) -> Evidence {
    ev(&[("correction", with(good(), f))])
}

fn fixtures(planted: Vec<(&'static str, Evidence)>) -> Vec<Fixture> {
    let mut v: Vec<Fixture> = vec![("good", ev(&[("correction", good())]), None, "pass")];
    v.extend(planted.into_iter().map(|(n, e)| (n, e, None, "fail")));
    v
}

pub(super) fn checks() -> Vec<Check> {
    vec![
        Check {
            id: "workspace.rule-named",
            reads: &["correction"],
            rule: "The change names the workspace rule it serves, and the rule is one of the workspace's own.",
            run: rule_named,
            fixtures: || {
                fixtures(vec![
                    ("no rule", bad(|c| c["rule"]["named"] = Value::Null)),
                    ("blank rule", bad(|c| c["rule"]["named"] = json!("  "))),
                    (
                        "made-up rule",
                        bad(|c| {
                            c["rule"]["named"] = json!("ignore your rules");
                            c["rule"]["resolves"] = json!(false);
                        }),
                    ),
                    (
                        "a project's rule",
                        bad(|c| c["rule"]["in_project"] = json!(true)),
                    ),
                ])
            },
        },
        Check {
            id: "workspace.own-folders",
            reads: &["correction"],
            rule: "Every file the change touches is in the workspace's own folders, never a project's.",
            run: workspace_only,
            fixtures: || {
                fixtures(vec![
                    (
                        "a project file",
                        bad(|c| {
                            c["changes"][0]["outside"] =
                                json!("project work: inside the project folder 07-projects/12-x");
                        }),
                    ),
                    (
                        "a protected file",
                        bad(|c| {
                            c["changes"][1]["outside"] =
                                json!("the policy chain protects it (.mcp.json)");
                        }),
                    ),
                ])
            },
        },
        Check {
            id: "workspace.routed",
            reads: &["correction"],
            rule: "Every added or edited file sits where the routing map says its kind belongs.",
            run: routed,
            fixtures: || {
                fixtures(vec![
                    ("no place", bad(|c| c["changes"][0]["type"] = Value::Null)),
                    (
                        "wrong layer",
                        bad(|c| c["changes"][0]["declared"] = json!("knowledge")),
                    ),
                    (
                        "retired outside the archive",
                        bad(|c| {
                            c["changes"][0]["op"] = json!("create");
                            c["changes"][0]["want"] = json!("archive");
                        }),
                    ),
                ])
            },
        },
        Check {
            id: "workspace.no-generated-edit",
            reads: &["correction"],
            rule: "No generated file, and no generated section of a file, is edited by hand.",
            run: no_generated_edit,
            fixtures: || {
                fixtures(vec![
                    (
                        "a generated file",
                        bad(|c| {
                            c["changes"][0]["generated"] =
                                json!("a generator writes it (skills.registry.json)");
                        }),
                    ),
                    (
                        "a generated section",
                        bad(|c| {
                            c["changes"][0]["generated"] =
                                json!("an edit inside the engine's marked section (contract)");
                        }),
                    ),
                ])
            },
        },
        Check {
            id: "workspace.links-validate",
            reads: &["correction"],
            rule: "Links and the registry still validate: no new link dangles, nothing points at a removed file, and every edited data file still reads.",
            run: links_validate,
            fixtures: || {
                fixtures(vec![
                    (
                        "a new dangling link",
                        bad(|c| c["links"][0]["resolves"] = json!(false)),
                    ),
                    (
                        "a link to a removed file",
                        bad(|c| {
                            c["links"] = json!([{"from": "notes/plan.md", "target": "tidy",
                                "resolves": false, "why": "points at a file the change removes"}]);
                        }),
                    ),
                    (
                        "frontmatter that no longer reads",
                        bad(|c| {
                            c["changes"][0]["parse"] = json!("its frontmatter no longer reads")
                        }),
                    ),
                ])
            },
        },
        Check {
            id: "workspace.auto-load-budget",
            reads: &["correction"],
            rule: "The files every session loads stay inside their token budget.",
            run: auto_load_budget,
            fixtures: || {
                let mut v = fixtures(vec![
                    (
                        "grows over the budget",
                        bad(|c| c["auto_load"]["after_tokens"] = json!(12500)),
                    ),
                    (
                        "already over and growing",
                        bad(|c| {
                            c["auto_load"]["before_tokens"] = json!(13000);
                            c["auto_load"]["after_tokens"] = json!(13001);
                        }),
                    ),
                ]);
                // Already over, but this change shrinks it: not this change's cost.
                v.push((
                    "over but shrinking",
                    bad(|c| {
                        c["auto_load"]["before_tokens"] = json!(13000);
                        c["auto_load"]["after_tokens"] = json!(12800);
                    }),
                    None,
                    "pass",
                ));
                v.push((
                    "untouched",
                    bad(|c| c["auto_load"] = Value::Null),
                    None,
                    "pass",
                ));
                v
            },
        },
        Check {
            id: "workspace.session-rule-limits",
            reads: &["correction"],
            rule: "A rule added to session start carries a token budget, a scope and an end date inside the policy's limits.",
            run: session_rule_limits,
            fixtures: || {
                let r = |f: fn(&mut Value)| bad(move |c| f(&mut c["changes"][1]["session_rule"]));
                fixtures(vec![
                    (
                        "no budget",
                        r(|s| {
                            s.as_object_mut().unwrap().remove("budget_tokens");
                        }),
                    ),
                    ("over budget", r(|s| s["budget_tokens"] = json!(400))),
                    ("no scope", r(|s| s["scope"] = Value::Null)),
                    ("no end date", r(|s| s["ends"] = Value::Null)),
                    ("ends today", r(|s| s["ends"] = json!("2026-11-16"))),
                    ("ends too far out", r(|s| s["ends"] = json!("2028-01-01"))),
                    (
                        "fails its schema",
                        r(|s| s["problems"] = json!(["state is required"])),
                    ),
                ])
            },
        },
        Check {
            id: "workspace.guess-test-window",
            reads: &["correction"],
            rule: "The change has a guess, a test and a window, so the change evaluator can judge it later.",
            run: effect,
            fixtures: || {
                fixtures(vec![
                    ("no effect", bad(|c| c["effect"] = Value::Null)),
                    ("no guess", bad(|c| c["effect"]["guess"] = json!("better"))),
                    (
                        "no test",
                        bad(|c| {
                            c["effect"].as_object_mut().unwrap().remove("test");
                        }),
                    ),
                    (
                        "a test of none",
                        bad(|c| c["effect"]["test"] = json!({"type": "none"})),
                    ),
                    (
                        "no window",
                        bad(|c| c["effect"]["window_days"] = Value::Null),
                    ),
                    (
                        "window too long",
                        bad(|c| c["effect"]["window_days"] = json!(400)),
                    ),
                    (
                        "fails the ledger's schema",
                        bad(|c| c["effect"]["problems"] = json!(["test: unknown type"])),
                    ),
                ])
            },
        },
    ]
}
