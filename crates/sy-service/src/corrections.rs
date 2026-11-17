//! Course corrections in the service (Stage L item L3.7; plan 18 §3.3 and §5.3; D245).
//!
//! - **The notice** ([`notice`]): every proposal Synapse's agent makes with origin `correct`
//!   carries one. The agent may say what changed, why, what to do differently and who should be
//!   told; what it leaves out is written from the proposal and its rule. A notice that would push
//!   session start past its budget (300 tokens, X2) is refused before anything is saved.
//! - **Directions** ([`follow_up`], from `sy_direct::corrections`): once a correction is applied, the route files of the folders
//!   it touched are proposed again from the workspace as it is now, as one linked proposal.
//! - **The log** ([`log`], the `corrections` method, SY-51): each correction with its notice as
//!   the next agent sees it, the rule it served, who has read it, and whether its directions are
//!   up to date.
//!
//! Nothing here writes the workspace. The notice reaches `.sy/notices/` only when a person applies
//! the correction (`sy_write::ledger::apply`).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use sy_model::notice::{Level, Notice, Scope};
use sy_write::Proposal;
use sy_write::correction::Said;
use sy_write::store::{Saved, State};

/// A scope as an agent writes it: `workspace`, `project:<name>` or `surface:<name>`.
pub fn scope(s: &str) -> Result<Scope, String> {
    let s = s.trim();
    if s.is_empty() || s == "workspace" {
        return Ok(Scope::workspace());
    }
    let (level, name) = match s.split_once(':') {
        Some(("project", n)) => (Level::Project, n.trim()),
        Some(("surface", n)) => (Level::Surface, n.trim()),
        _ => {
            return Err(format!(
                "the notice's scope {s:?} isn't workspace, project:<name> or surface:<name>"
            ));
        }
    };
    if name.is_empty() {
        return Err(format!("the notice's scope {s:?} names nothing"));
    }
    Ok(Scope {
        level,
        name: Some(name.to_owned()),
    })
}

/// A scope as a person reads it.
pub fn scope_label(s: &Scope) -> String {
    match (s.level, &s.name) {
        (Level::Project, Some(n)) => format!("project:{n}"),
        (Level::Surface, Some(n)) => format!("surface:{n}"),
        _ => "workspace".to_owned(),
    }
}

/// The notice a correction proposal is saved with. `arg` is the tool's `notice` argument (or
/// null); `records` is the workspace's `.sy` folder, read to check session start's budget.
pub fn notice(
    p: &Proposal,
    rule: &str,
    arg: &Value,
    records: Option<&Path>,
    now: &str,
) -> Result<Notice, String> {
    if !arg.is_null() && !arg.is_object() {
        return Err("notice is an object: changed, why, do and scope".to_owned());
    }
    let text = |k: &str| arg.get(k).and_then(Value::as_str).map(str::to_owned);
    let said = Said {
        changed: text("changed"),
        why: text("why"),
        todo: text("do"),
        scope: text("scope").as_deref().map(scope).transpose()?,
    };
    let n = sy_write::correction::compose(p, rule, &said, now)?;
    fits(&n, records, now)?;
    Ok(n)
}

/// Whether session start still fits its budget with this notice waiting, for a session in its
/// scope (X2). Nothing is cut: a notice that doesn't fit is refused, naming what to clear.
pub fn fits(n: &Notice, records: Option<&Path>, now: &str) -> Result<(), String> {
    let (rules, mut notices) = match records {
        Some(dir) => sy_surface::contract::load(dir)?,
        None => (Vec::new(), Vec::new()),
    };
    notices.push(n.clone());
    let (project, surface) = match n.scope.level {
        Level::Project => (n.scope.name.as_deref(), None),
        Level::Surface => (None, n.scope.name.as_deref()),
        Level::Workspace => (None, None),
    };
    let today = now.get(..10).unwrap_or_default();
    sy_surface::contract::session_start(&rules, &notices, project, surface, today)
        .map(|_| ())
        .map_err(|e| format!("the notice doesn't fit session start: {e}"))
}

/// After a correction is applied: the proposal that brings its directions in line, saved and
/// linked to it (`sy_direct::corrections::save_follow_up`).
pub use sy_direct::corrections::save_follow_up as follow_up;

/// One session that read a notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CorrectionReader")]
pub struct Reader {
    pub session: String,
    pub surface: Option<String>,
    pub at: String,
}

/// Where a correction's directions stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "CorrectionDirections")]
pub enum Directions {
    /// Their refresh was applied.
    Updated,
    /// Their refresh waits for review.
    Waiting,
    /// Nothing needed updating.
    Current,
}

/// One course correction, for the log (SY-51) and its record (SY-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Correction {
    /// The notice's id.
    pub id: String,
    /// The proposal that made it, when this device keeps it.
    pub proposal: Option<String>,
    /// `applied` or `undone`.
    pub state: String,
    /// When it was applied (the notice's `created`).
    pub at: String,
    pub title: String,
    pub changed: String,
    pub why: String,
    #[serde(rename = "do")]
    #[ts(rename = "do")]
    pub todo: String,
    /// The workspace rule it served.
    pub rule: String,
    /// `workspace`, `project:<name>` or `surface:<name>`.
    pub scope: String,
    /// The files it left in place.
    pub paths: Vec<String>,
    /// The notice exactly as the next agent sees it at session start.
    pub card: String,
    /// About how many tokens the card costs (bytes / 4).
    pub tokens: u32,
    /// The sessions that have read it, on this machine.
    pub read_by: Vec<Reader>,
    pub directions: Directions,
    /// The directions' refresh proposal, when there is one.
    pub follow_up: Option<String>,
    /// Its change-ledger row.
    pub change: Option<String>,
}

/// Every correction, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct CorrectionsView {
    pub corrections: Vec<Correction>,
}

fn row(
    n: &Notice,
    from: Option<&Saved>,
    state: &str,
    marks: &BTreeMap<String, Vec<sy_session::seen::Mark>>,
    proposals: &[Saved],
) -> Correction {
    let card = sy_surface::contract::notice_block(&[n]).unwrap_or_default();
    let follow = from.and_then(|s| {
        proposals
            .iter()
            .rev()
            .find(|f| f.follows.as_deref() == Some(s.id.as_str()))
    });
    let directions = match follow.map(|f| f.state) {
        Some(State::Applied) => Directions::Updated,
        Some(State::Proposed) => Directions::Waiting,
        _ => Directions::Current,
    };
    let mut read_by: Vec<Reader> = n
        .seen_by
        .iter()
        .map(|s| Reader {
            session: s.session.clone(),
            surface: s.surface.clone(),
            at: s.at.clone(),
        })
        .collect();
    read_by.extend(marks.get(&n.id).into_iter().flatten().map(|m| Reader {
        session: m.session.clone(),
        surface: m.surface.clone(),
        at: m.at.clone(),
    }));
    Correction {
        id: n.id.clone(),
        proposal: from.map(|s| s.id.clone()),
        state: state.to_owned(),
        at: n.created.clone(),
        title: from.map_or_else(|| n.changed.clone(), |s| s.title.clone()),
        changed: n.changed.clone(),
        why: n.why.clone(),
        todo: n.todo.clone(),
        rule: n.rule.clone(),
        scope: scope_label(&n.scope),
        paths: n.paths.clone(),
        tokens: u32::try_from(sy_surface::contract::tokens(&card)).unwrap_or(u32::MAX),
        card,
        read_by,
        directions,
        follow_up: follow.map(|f| f.id.clone()),
        change: n.change.clone(),
    }
}

/// The log: every notice in the workspace's records (applied corrections, from any device), and
/// every correction this device applied and then undid. `marks` are this machine's seen marks
/// (`sy_session::seen::marks`).
pub fn log(
    records: Option<&Path>,
    proposals: &[Saved],
    marks: &BTreeMap<String, Vec<sy_session::seen::Mark>>,
) -> Result<CorrectionsView, String> {
    let notices = match records {
        Some(dir) => sy_surface::contract::load(dir)?.1,
        None => Vec::new(),
    };
    let made_by = |id: &str| {
        proposals
            .iter()
            .find(|s| s.state == State::Applied && s.notice.as_ref().is_some_and(|n| n.id == id))
    };
    let mut out: Vec<Correction> = notices
        .iter()
        .map(|n| row(n, made_by(&n.id), "applied", marks, proposals))
        .collect();
    for s in proposals.iter().filter(|s| s.state == State::Undone) {
        if let Some(n) = s.notice.as_ref().filter(|n| n.change.is_some()) {
            out.push(row(n, Some(s), "undone", marks, proposals));
        }
    }
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    Ok(CorrectionsView { corrections: out })
}

#[cfg(test)]
mod tests;
