//! One checklist in working order (plan 14 §12.4, A6.3): a project's work items and the asks that
//! hold them up, as one list.
//!
//! - **Items keep the work list's order** (W2), which already places each after what it needs.
//! - **An ask sits right above the first open item it blocks**, so it's answered before that work
//!   starts. Asks above the same item go by how many open items they hold up (with what waits on
//!   those), then oldest first, then as they were given.
//! - **An ask that blocks nothing open goes at the end of its goal**: the goal of an item it names,
//!   else its own `goal`, else the end of the list (Sean, 2026-10-28).
//! - **A collision moves an ask up:** when a running session has claimed an item the ask blocks, is
//!   on that item, or has claimed paths the item will touch, the ask is marked "answer before that
//!   session reaches it" and goes to the top of its goal.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::registry::{Claim, overlaps};
use crate::work::{WorkItem, WorkList};

/// An open ask as the order sees it: from the asks file, or a harness run waiting on a person.
#[derive(Debug, Clone, Default)]
pub struct Pending {
    /// `ask` for the asks file's, `run` for a harness run waiting on a person, `check` for a
    /// finding only the project's owner can settle (L3.9).
    pub kind: String,
    pub id: String,
    pub blocks: Vec<String>,
    pub goal: Option<String>,
    /// Days since it was asked; none sorts after any number.
    pub age_days: Option<i64>,
}

/// A running session and what it holds.
#[derive(Debug, Clone, Default)]
pub struct Live {
    pub session: String,
    /// What to call it: its branch, else its agent.
    pub label: String,
    /// The item it's on.
    pub item: Option<String>,
    pub claims: Vec<Claim>,
}

/// Why an ask moved up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Before {
    pub session: String,
    pub label: String,
    /// The blocked item the session holds or will touch.
    pub item: String,
    /// In a few words: "is on it", "claimed it", or the paths both name.
    pub why: String,
}

/// One row of the checklist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OrderEntry {
    /// `item`, `ask`, `run` (a harness run waiting on a person) or `check` (a finding only the
    /// project's owner can settle, L3.9).
    pub kind: String,
    /// The item's id (`line:<n>` for one without), the ask's, or the run's.
    pub id: String,
    /// The goal it's listed under; none for items outside any goal.
    pub goal: Option<String>,
    /// For an ask: the item it sits above; none when it blocks nothing open.
    pub above: Option<String>,
    /// For an ask: a running session that would reach what it blocks.
    pub before: Option<Before>,
}

fn item_id(i: &WorkItem) -> String {
    i.id.clone().unwrap_or_else(|| format!("line:{}", i.line))
}

/// The first running session that would reach this item, and how.
fn collision(item: &WorkItem, live: &[Live]) -> Option<Before> {
    let id = item.id.as_deref()?;
    live.iter().find_map(|s| {
        let why = if s.item.as_deref() == Some(id) {
            Some("is on it".to_owned())
        } else if s
            .claims
            .iter()
            .any(|c| c.kind == "item" && c.values.iter().any(|v| v == id))
        {
            Some("claimed it".to_owned())
        } else {
            let both: Vec<String> = s
                .claims
                .iter()
                .filter(|c| c.kind == "paths")
                .flat_map(|c| c.values.iter())
                .filter(|v| item.paths.iter().any(|p| overlaps(v, p)))
                .cloned()
                .collect();
            (!both.is_empty()).then(|| format!("claimed {}", both.join(", ")))
        };
        why.map(|why| Before {
            session: s.session.clone(),
            label: s.label.clone(),
            item: id.to_owned(),
            why,
        })
    })
}

/// The checklist: every item in the list's order, each open ask placed by the rules above.
pub fn working_order(work: &WorkList, asks: &[Pending], live: &[Live]) -> Vec<OrderEntry> {
    let at: BTreeMap<&str, usize> = work
        .items
        .iter()
        .enumerate()
        .filter_map(|(n, i)| i.id.as_deref().map(|id| (id, n)))
        .collect();
    // Each ask's place: (the item it sits above, or none) and its goal.
    struct Placed {
        above: Option<usize>,
        goal: Option<String>,
        weight: u32,
        before: Option<Before>,
        n: usize,
    }
    let placed: Vec<Placed> = asks
        .iter()
        .enumerate()
        .map(|(n, a)| {
            let named: Vec<usize> = a
                .blocks
                .iter()
                .filter_map(|b| at.get(b.as_str()).copied())
                .collect();
            let open: Vec<usize> = named
                .iter()
                .copied()
                .filter(|&m| work.items[m].open())
                .collect();
            let above = open.iter().copied().min();
            let goal = match above {
                Some(m) => work.items[m].goal.clone(),
                None => named
                    .iter()
                    .find_map(|&m| work.items[m].goal.clone())
                    .or_else(|| a.goal.clone()),
            };
            let weight = open.iter().map(|&m| 1 + work.items[m].dependents).sum();
            let before = open.iter().find_map(|&m| collision(&work.items[m], live));
            Placed {
                above,
                goal,
                weight,
                before,
                n,
            }
        })
        .collect();
    let rank = |p: &Placed| {
        (
            std::cmp::Reverse(p.weight),
            asks[p.n].age_days.map_or(i64::MAX, |d| -d),
            p.n,
        )
    };
    let ask_entry = |p: &Placed| OrderEntry {
        kind: if asks[p.n].kind.is_empty() {
            "ask".into()
        } else {
            asks[p.n].kind.clone()
        },
        id: asks[p.n].id.clone(),
        goal: p.goal.clone(),
        above: p.above.map(|m| item_id(&work.items[m])),
        before: p.before.clone(),
    };
    // Goals in the order they first show: the list's goals, then any an ask names alone.
    let mut goals: Vec<Option<String>> = Vec::new();
    for g in work
        .items
        .iter()
        .map(|i| i.goal.clone())
        .chain(placed.iter().map(|p| p.goal.clone()))
    {
        if !goals.contains(&g) {
            goals.push(g);
        }
    }
    // Items with no goal, and asks with nowhere to go, come last.
    if let Some(n) = goals.iter().position(Option::is_none) {
        let none = goals.remove(n);
        goals.push(none);
    }
    let mut out = Vec::new();
    for g in &goals {
        let mut moved: Vec<&Placed> = placed
            .iter()
            .filter(|p| &p.goal == g && p.before.is_some())
            .collect();
        moved.sort_by_key(|p| (p.above, rank(p)));
        out.extend(moved.iter().map(|p| ask_entry(p)));
        for (m, i) in work.items.iter().enumerate().filter(|(_, i)| &i.goal == g) {
            let mut here: Vec<&Placed> = placed
                .iter()
                .filter(|p| p.above == Some(m) && p.before.is_none())
                .collect();
            here.sort_by_key(|p| rank(p));
            out.extend(here.iter().map(|p| ask_entry(p)));
            out.push(OrderEntry {
                kind: "item".into(),
                id: item_id(i),
                goal: i.goal.clone(),
                above: None,
                before: None,
            });
        }
        let mut last: Vec<&Placed> = placed
            .iter()
            .filter(|p| &p.goal == g && p.above.is_none() && p.before.is_none())
            .collect();
        last.sort_by_key(|p| rank(p));
        out.extend(last.iter().map(|p| ask_entry(p)));
    }
    out
}

/// The asks file's open asks, for the order. A `wait` ask holds up work as much as any other.
pub fn pending(asks: &crate::asks::Asks) -> Vec<Pending> {
    asks.asks
        .iter()
        .filter(|a| a.open())
        .filter_map(|a| {
            Some(Pending {
                kind: "ask".into(),
                id: a.id.clone()?,
                blocks: a.blocks.clone(),
                goal: a.goal.clone(),
                age_days: a.age_days,
            })
        })
        .collect()
}
