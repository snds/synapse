//! The plan and the brief (Stage H, H1; plan 09 §3, items 5–6).
//!
//! [`plan`] binds a harness to one workspace for one task and keys the result by the harness's
//! hash, the index's content hash and the task: the same key always gives the same plan, so a run
//! can be reused (H2) and a brief can be trusted not to drift.
//!
//! [`Plan::brief`] is what the agent reads, in three levels:
//!
//! - **Level 1, always:** the criteria, what each is checked by, and what's missing. A few hundred
//!   tokens ([`LEVEL1_BUDGET`]).
//! - **Level 2, on start:** the router's own load set for the task, narrowed to the files the
//!   criteria's supply names, foundations first. Choosing the harness selects its area, so the
//!   load set is the task's plus the harness hub's own load chain, merged foundations first
//!   (D133); without that, a request whose words miss the hub's triggers would brief nothing.
//!   Level 2 is never more than that load set: the brief only drops reading the criteria don't
//!   need.
//! - **Level 3, on demand:** one criterion's deeper reading (knowledge, references, frameworks
//!   and anything the router didn't load), opened when the work reaches it.
//!
//! Tokens are estimated as bytes / 4, as the routing suite does.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::model::{Check, Harness, JudgeStatus, Level, Selector};
use crate::resolve::{Resolution, State, Workspace, resolve};

/// Level 1's ceiling (HE5).
pub const LEVEL1_BUDGET: usize = 600;

/// What a plan is keyed by: same key, same plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Key {
    pub harness: String,
    pub version: u32,
    pub harness_hash: String,
    pub index_hash: String,
    /// The request, as given; empty when the plan is for the harness alone.
    pub task: String,
    /// blake3 of the three hashes and the task.
    pub key: String,
}

/// One criterion's check, as the brief states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckLine {
    pub id: String,
    pub level: Level,
    pub statement: String,
    /// `measured`, `judged`, `person` or `unbound`.
    pub class: String,
    /// What decides it, in a few words.
    pub by: String,
    /// Whether its result counts toward the verdict (an advisory judge, a person's word or an
    /// unbound criterion don't, D117 and D119).
    pub counts: bool,
    /// A judge's question, given in Level 3.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rubric: Option<String>,
}

/// A harness bound to one workspace for one task.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plan {
    pub key: Key,
    pub title: String,
    pub resolution: Resolution,
    pub checks: Vec<CheckLine>,
    /// The request the router was asked about for Level 2: the task, or the harness's own
    /// triggers when there is no task.
    pub routed: String,
    /// The router's load set for `routed` plus the hub's chain, foundations first, as workspace
    /// paths.
    pub load_set: Vec<String>,
    /// Its cost in tokens.
    pub load_set_tokens: usize,
}

/// One file to read, and its cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reading {
    pub path: String,
    pub tokens: usize,
    /// The criteria whose supply names it.
    pub for_criteria: Vec<String>,
}

/// One criterion's Level 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Deep {
    pub criterion: String,
    pub reading: Vec<Reading>,
    /// What the workspace can't supply, or what binds per task or project.
    pub notes: Vec<String>,
    pub tokens: usize,
}

/// The brief: Level 1 always, Level 2 on start, and which criteria have a Level 3.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Brief {
    pub key: Key,
    pub level1: String,
    pub level1_tokens: usize,
    pub level2: Vec<Reading>,
    pub level2_tokens: usize,
    /// The router's own load set's cost, for comparison (HE5).
    pub load_set_tokens: usize,
    /// Files in the load set the criteria don't need, so Level 2 leaves them out.
    pub dropped: Vec<String>,
    /// Criteria with deeper reading, opened with [`Plan::open`].
    pub level3: Vec<String>,
}

fn tokens_of(ws: &Workspace, path: &str) -> usize {
    ws.sizes.get(path).map_or(0, |b| (*b / 4) as usize)
}

fn check_line(c: &crate::model::Criterion) -> CheckLine {
    let (class, by, counts) = match &c.check {
        Check::Measured { check, threshold } => (
            "measured",
            match threshold {
                Some(t) => format!("`{check}` at {t}"),
                None => format!("`{check}`"),
            },
            true,
        ),
        Check::Judged { calibration, .. } => match calibration.status {
            // The rubric itself waits for Level 3, so Level 1 stays short.
            JudgeStatus::Counting => (
                "judged",
                "a judge (its question in Level 3)".to_owned(),
                true,
            ),
            JudgeStatus::Advisory => (
                "judged",
                "a judge, advisory: shown, not counted (its question in Level 3)".to_owned(),
                false,
            ),
        },
        Check::Person { who } => ("person", format!("the {who}"), false),
        Check::Unbound { note } => ("unbound", format!("nothing yet: {note}"), false),
    };
    CheckLine {
        id: c.id.clone(),
        level: c.level,
        statement: c.statement.clone(),
        class: class.to_owned(),
        by,
        counts,
        rubric: match &c.check {
            Check::Judged { rubric, .. } => Some(rubric.clone()),
            _ => None,
        },
    }
}

fn level_word(l: Level) -> &'static str {
    match l {
        Level::Must => "must",
        Level::MustNot => "must not",
        Level::Should => "should",
    }
}

/// Short words for a selector, for gap lines: Level 1 names at most two topic words.
pub(crate) fn selector_words(s: &Selector, short: bool) -> String {
    let some = |words: &[String]| {
        if short && words.len() > 2 {
            format!("{} and more", words[..2].join(", "))
        } else {
            words.join(", ")
        }
    };
    match s {
        Selector::Foundation { area, .. } => format!("{area} foundations"),
        Selector::Hub { area, .. } => format!("{area} hub"),
        Selector::Spokes { area, topic, .. } => format!("{area} spokes on {}", some(topic)),
        Selector::Framework { governs, .. } => format!("framework for {governs}"),
        Selector::Knowledge { triggers, .. } => format!("knowledge on {}", some(triggers)),
        Selector::Intent(kind) => format!("the task's {kind}"),
        Selector::Values { kind } => format!("the project's {kind}"),
        Selector::Reference { topic } => format!("reference on {}", some(topic)),
    }
}

/// Binds `h` to `ws` for `task` (empty for none). Deterministic: the same harness, index and task
/// give an identical plan.
pub fn plan(h: &Harness, ws: &Workspace, task: &str) -> Plan {
    let resolution = resolve(h, ws);
    let harness_hash = h.hash();
    let task = task.trim().to_owned();
    let mut k = blake3::Hasher::new();
    for part in [harness_hash.as_str(), ws.index_hash.as_str(), task.as_str()] {
        k.update(part.as_bytes());
        k.update(&[0]);
    }
    let routed = if task.is_empty() {
        h.scope.triggers.join("; ")
    } else {
        task.clone()
    };
    let mut names = ws.router.load_set(&routed).load;
    if let Some(hub) = ws.hub_for(&h.scope.area, &h.scope.domain, &h.scope.terms) {
        for n in ws.router.load_chain(&hub.name) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    let names = sy_route::foundations_first(&names, |n| {
        ws.router.tier(n) == Some("foundation")
            || ws.skill(n).and_then(|s| s.tier.as_deref()) == Some("foundation")
    });
    let load_set: Vec<String> = names
        .iter()
        .filter_map(|n| ws.skill(n).map(|s| s.path.clone()))
        .collect();
    let load_set_tokens = load_set.iter().map(|p| tokens_of(ws, p)).sum();
    Plan {
        key: Key {
            harness: h.id.clone(),
            version: h.version,
            harness_hash,
            index_hash: ws.index_hash.clone(),
            task,
            key: k.finalize().to_hex().to_string(),
        },
        title: h.title.clone(),
        checks: h.criteria.iter().map(check_line).collect(),
        resolution,
        routed,
        load_set,
        load_set_tokens,
    }
}

impl Plan {
    /// Every resolved path and the criteria that name it, in first-named order.
    fn supply(&self) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for c in &self.resolution.criteria {
            for b in c.supply.iter().filter(|b| b.state == State::Resolved) {
                for p in &b.paths {
                    match out.iter_mut().find(|(q, _)| q == p) {
                        Some((_, ids)) if !ids.contains(&c.id) => ids.push(c.id.clone()),
                        Some(_) => {}
                        None => out.push((p.clone(), vec![c.id.clone()])),
                    }
                }
            }
        }
        out
    }

    fn level1(&self) -> String {
        let mut s = format!(
            "# {} ({} v{})\n\nDone means every counted criterion passes; the gate decides, not the agent.\n\n",
            self.title, self.key.harness, self.key.version
        );
        for (c, sup) in self.checks.iter().zip(&self.resolution.criteria) {
            s.push_str(&format!(
                "- **{}** {}: {} Checked by {}.\n",
                c.id,
                level_word(c.level),
                c.statement,
                c.by
            ));
            let gaps: Vec<String> = sup
                .supply
                .iter()
                .filter(|b| b.state == State::Gap)
                .map(|b| selector_words(&b.selector, true))
                .collect();
            if !gaps.is_empty() {
                s.push_str(&format!("  - Missing here: {}.\n", gaps.join("; ")));
            }
        }
        s
    }

    /// Level 1 and Level 2, and which criteria have a Level 3.
    pub fn brief(&self, ws: &Workspace) -> Brief {
        let level1 = self.level1();
        let supply = self.supply();
        let mut level2 = Vec::new();
        let mut dropped = Vec::new();
        for p in &self.load_set {
            match supply.iter().find(|(q, _)| q == p) {
                Some((_, ids)) => level2.push(Reading {
                    path: p.clone(),
                    tokens: tokens_of(ws, p),
                    for_criteria: ids.clone(),
                }),
                None => dropped.push(p.clone()),
            }
        }
        let level2_tokens = level2.iter().map(|r| r.tokens).sum();
        let level3 = self
            .resolution
            .criteria
            .iter()
            .filter(|c| {
                let d = self.deep(ws, &c.id, &level2);
                !d.reading.is_empty() || !d.notes.is_empty()
            })
            .map(|c| c.id.clone())
            .collect();
        Brief {
            key: self.key.clone(),
            level1_tokens: level1.len() / 4,
            level1,
            level2,
            level2_tokens,
            load_set_tokens: self.load_set_tokens,
            dropped,
            level3,
        }
    }

    fn deep(&self, ws: &Workspace, criterion: &str, level2: &[Reading]) -> Deep {
        let in_level2: BTreeSet<&str> = level2.iter().map(|r| r.path.as_str()).collect();
        let mut reading: Vec<Reading> = Vec::new();
        let mut notes = Vec::new();
        if let Some(c) = self.resolution.criteria.iter().find(|c| c.id == criterion) {
            for b in &c.supply {
                match b.state {
                    State::Resolved => {
                        for p in &b.paths {
                            if !in_level2.contains(p.as_str())
                                && !reading.iter().any(|r| &r.path == p)
                            {
                                reading.push(Reading {
                                    path: p.clone(),
                                    tokens: tokens_of(ws, p),
                                    for_criteria: vec![c.id.clone()],
                                });
                            }
                        }
                    }
                    State::Gap => notes.push(format!(
                        "missing here, {}: {}",
                        selector_words(&b.selector, false),
                        b.note
                    )),
                    State::TaskBound | State::ProjectBound => notes.push(b.note.clone()),
                }
            }
            if let Some(r) = self
                .checks
                .iter()
                .find(|l| l.id == criterion)
                .and_then(|l| l.rubric.as_ref())
            {
                notes.push(format!("the judge's question: {r}"));
            }
        }
        let tokens = reading.iter().map(|r| r.tokens).sum();
        Deep {
            criterion: criterion.to_owned(),
            reading,
            notes,
            tokens,
        }
    }

    /// Level 3 for one criterion: its supply beyond Level 2, and what binds elsewhere. `None` for
    /// a criterion the harness doesn't have.
    pub fn open(&self, ws: &Workspace, criterion: &str) -> Option<Deep> {
        if !self.resolution.criteria.iter().any(|c| c.id == criterion) {
            return None;
        }
        let brief = self.brief(ws);
        Some(self.deep(ws, criterion, &brief.level2))
    }
}
