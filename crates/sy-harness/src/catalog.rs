//! The catalog (Stage L item L4.1; plan 18 §5.4): every harness the app can see, from the library,
//! the workspace and every connected source, one row each.
//!
//! Each row says what the harness **controls** (what it loads, in order), what it **gates** (the
//! criteria that refuse "done"), what it **supports** on (what it relies on, and where each part
//! comes from), where the harness itself comes from, whether a review approved it, its last run,
//! and whether it can block an agent in each agent app.
//!
//! The rows come from the one index (L3.2): a harness is an item of kind `harness`, in the
//! workspace (`harnesses/<id>.json`) or in any source (`harnesses/*.json`). The library's built-in
//! harnesses are added here, since they aren't in any source. A muted source's harnesses are
//! listed with the state `muted`; they are never live and never block (LS3).
//!
//! **Which copy is used.** The gate reads one copy per id: the workspace's own
//! `harnesses/<id>.json`, else the library's ([`crate::gate::harness_for`]). That copy is `used`.
//! Another copy of the same id (a library one the workspace overrides, or one in a source) is
//! listed, but it can't block anywhere until it is the one the gate reads.
//!
//! **Can block.** A harness can stop an agent in an app when all of these hold: the app can block
//! ([`crate::surface::reach`]), the gate reads this copy, a review approved it, and at least one
//! of its gates counts. Anything else is `false` for that app.

use std::collections::BTreeSet;

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

use crate::brief::plan;
use crate::gate::{Approvals, RunRecord, WORKSPACE_HARNESSES, tampered};
use crate::model::{Check, Harness, HarnessKind, JudgeStatus, Level};
use crate::resolve::{State, Workspace};
use crate::surface::Reach;

/// The source id the library's harnesses are listed under.
pub const LIBRARY: &str = "library";

/// How the catalog groups a harness (plan 18 §5.4), in the order the screen shows the groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "CatalogGroup")]
pub enum Group {
    /// Makes one kind of thing.
    Output,
    /// Holds a kind of work to a standard.
    Domain,
    /// A way of working.
    Role,
    /// The app's own harness, the one its agent's changes pass (L1.4). Named for the app in the
    /// screens; the code never spells the brand.
    Own,
}

/// One harness found in the one index, with its file's text read (or why it couldn't be).
#[derive(Debug, Clone)]
pub struct Found {
    /// Its source's id in `sources.lock`.
    pub source: String,
    /// Its source's kind, as the schema writes it (`workspace`, `git-repo`, …).
    pub source_kind: String,
    /// Its key in that source.
    pub path: String,
    /// `on`, `muted` or `off`.
    pub state: String,
    pub live: bool,
    pub text: Result<String, String>,
}

/// Where a harness, or a part it relies on, comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CatalogOrigin")]
pub struct Origin {
    /// `library`, or the source's id in `sources.lock` (`workspace` for the workspace).
    pub source: String,
    /// `library`, or the source's kind (`workspace`, `git-repo`, `plugin-marketplace`, …).
    pub kind: String,
    /// Its key in the source; none for the library's.
    pub path: Option<String>,
}

/// One criterion that refuses "done": a must or a must-not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CatalogGate")]
pub struct GateLine {
    pub id: String,
    /// `must` or `must-not`.
    pub level: String,
    pub statement: String,
    /// `measured`, `judged`, `person` or `unbound`.
    pub class: String,
    /// The check id, `a judge`, `the <who>`, or why it's unbound.
    pub by: String,
    /// Its verdict counts toward pass or fail today: a measured check the app has, a counting
    /// judge, or a person. An advisory judge or an unbound criterion doesn't.
    pub counts: bool,
}

/// One part a harness relies on, and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CatalogSupport")]
pub struct Support {
    /// `reading` (a file it reads before the work) or `check` (what decides a measured gate).
    pub kind: String,
    /// The file's path in the workspace, or the check's or tool's name.
    pub name: String,
    /// Where it comes from: a source id, `workspace`, or `built in` for the app's own checks.
    pub from: String,
}

/// The harness's latest run, in the run records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CatalogRun")]
pub struct LastRun {
    pub run: String,
    /// `pass`, `fail` or `blocked`.
    pub result: String,
    /// Why it's held, when blocked (`needs-person`, `harness-changed`, …).
    pub blocked: Option<String>,
    pub at: String,
}

/// Whether the harness can stop an agent in one app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CatalogSurface")]
pub struct SurfaceBlock {
    pub surface: String,
    pub label: String,
    pub can_block: bool,
}

/// One harness in the catalog.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CatalogEntry")]
pub struct Entry {
    /// The harness's id, or its file's name when it can't be read.
    pub id: String,
    pub title: String,
    pub version: u32,
    pub group: Group,
    pub domain: String,
    pub output: String,
    pub origin: Origin,
    /// `on`, `muted` or `off` (the library's are always on).
    pub state: String,
    pub live: bool,
    /// The gate reads this copy for its id.
    pub used: bool,
    /// A review approved this copy's hash: the library's own, or an applied proposal's.
    pub reviewed: bool,
    /// What it loads, in order: its load set, then the files its criteria read.
    pub controls: Vec<String>,
    pub gates: Vec<GateLine>,
    pub supports: Vec<Support>,
    /// Workspace-bound reading that this workspace doesn't supply.
    pub gaps: u32,
    pub last_run: Option<LastRun>,
    pub surfaces: Vec<SurfaceBlock>,
    /// Why it can't be read; the other fields are then empty.
    pub problem: Option<String>,
}

/// The week's runs, across every harness.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CatalogWeek")]
pub struct Week {
    pub runs: u32,
    pub passed: u32,
    pub failed: u32,
    pub blocked: u32,
}

/// The whole catalog, in group order, then by title.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Catalog {
    pub entries: Vec<Entry>,
    /// How many distinct sources hold the harnesses listed (the library counts as one).
    pub sources: u32,
    pub week: Week,
}

/// What the catalog reads.
pub struct Inputs<'a> {
    pub ws: &'a Workspace,
    /// Every harness item in the one index, read.
    pub found: Vec<Found>,
    pub library: &'a [Harness],
    pub approvals: &'a Approvals,
    pub runs: &'a [RunRecord],
    pub reach: &'a [Reach],
    pub now: DateTime<Utc>,
    /// The source a workspace path's item belongs to, from the one index; none when the index
    /// doesn't hold it (it is then the workspace's own file).
    pub source_of: &'a dyn Fn(&str) -> Option<String>,
}

/// The group a harness is listed under. Synapse's own is only the copy the app or the workspace
/// holds: a source can't make its harness look like Synapse's own by its id.
pub fn group_of(h: &Harness, origin: &Origin) -> Group {
    let own = origin.source == LIBRARY || origin.kind == "workspace";
    if own && h.id == crate::steward::HARNESS {
        return Group::Own;
    }
    match h.scope.kind.unwrap_or(HarnessKind::Output) {
        HarnessKind::Output => Group::Output,
        HarnessKind::Domain => Group::Domain,
        HarnessKind::Role => Group::Role,
    }
}

fn level_str(l: Level) -> Option<&'static str> {
    match l {
        Level::Must => Some("must"),
        Level::MustNot => Some("must-not"),
        Level::Should => None,
    }
}

/// The criteria that refuse "done": every must and must-not, with how each is decided.
pub fn gates(h: &Harness) -> Vec<GateLine> {
    h.criteria
        .iter()
        .filter_map(|c| {
            let level = level_str(c.level)?;
            let (class, by, counts) = match &c.check {
                Check::Measured { check, .. } => (
                    "measured",
                    check.clone(),
                    crate::checks::bind(check).is_some(),
                ),
                Check::Judged { calibration, .. } => (
                    "judged",
                    "a judge".to_owned(),
                    calibration.status == JudgeStatus::Counting,
                ),
                Check::Person { who } => ("person", format!("the {who}"), true),
                Check::Unbound { note } => ("unbound", note.clone(), false),
            };
            Some(GateLine {
                id: c.id.clone(),
                level: level.to_owned(),
                statement: c.statement.clone(),
                class: class.to_owned(),
                by,
                counts,
            })
        })
        .collect()
}

fn push_once(v: &mut Vec<String>, s: &str) {
    if !v.iter().any(|x| x == s) {
        v.push(s.to_owned());
    }
}

/// One readable harness's row.
fn entry(h: &Harness, origin: Origin, state: &str, live: bool, used: bool, i: &Inputs) -> Entry {
    let p = plan(h, i.ws, "");
    let mut controls = Vec::new();
    for path in &p.load_set {
        push_once(&mut controls, path);
    }
    let mut readings = Vec::new();
    let mut gaps = 0u32;
    for c in &p.resolution.criteria {
        for b in &c.supply {
            match b.state {
                State::Resolved => {
                    for path in &b.paths {
                        push_once(&mut controls, path);
                        push_once(&mut readings, path);
                    }
                }
                State::Gap => gaps += 1,
                State::TaskBound | State::ProjectBound => {}
            }
        }
    }
    let from = |path: &str| (i.source_of)(path).unwrap_or_else(|| "workspace".to_owned());
    let mut supports: Vec<Support> = readings
        .iter()
        .map(|path| Support {
            kind: "reading".to_owned(),
            name: path.clone(),
            from: from(path),
        })
        .collect();
    let gate_lines = gates(h);
    let mut seen = BTreeSet::new();
    for g in gate_lines.iter().filter(|g| g.class == "measured") {
        if !seen.insert(g.by.clone()) {
            continue;
        }
        if crate::checks::bind(&g.by).is_some() {
            supports.push(Support {
                kind: "check".to_owned(),
                name: g.by.clone(),
                from: "built in".to_owned(),
            });
        }
        for t in
            i.ws.tools()
                .iter()
                .filter(|t| t.manifest.implements.contains(&g.by))
        {
            supports.push(Support {
                kind: "check".to_owned(),
                name: t.manifest.name.clone(),
                from: from(&t.manifest_path),
            });
        }
    }
    let reviewed = tampered(h, i.approvals).is_none();
    let counts = gate_lines.iter().any(|g| g.counts);
    let last_run = if used { last_run(&h.id, i.runs) } else { None };
    let surfaces = i
        .reach
        .iter()
        .map(|r| SurfaceBlock {
            surface: r.surface.clone(),
            label: r.label.clone(),
            can_block: r.can_block && used && reviewed && counts,
        })
        .collect();
    Entry {
        id: h.id.clone(),
        title: h.title.clone(),
        version: h.version,
        group: group_of(h, &origin),
        domain: h.scope.domain.clone(),
        output: h.scope.output.clone(),
        origin,
        state: state.to_owned(),
        live,
        used,
        reviewed,
        controls,
        gates: gate_lines,
        supports,
        gaps,
        last_run,
        surfaces,
        problem: None,
    }
}

/// A harness file that can't be read or isn't a valid harness: listed with why, never dropped.
fn unreadable(f: &Found, why: String, reach: &[Reach]) -> Entry {
    let stem = f
        .path
        .rsplit('/')
        .next()
        .unwrap_or(&f.path)
        .trim_end_matches(".json")
        .to_owned();
    Entry {
        id: stem.clone(),
        title: stem,
        version: 0,
        group: Group::Output,
        domain: String::new(),
        output: String::new(),
        origin: Origin {
            source: f.source.clone(),
            kind: f.source_kind.clone(),
            path: Some(f.path.clone()),
        },
        state: f.state.clone(),
        live: f.live,
        used: false,
        reviewed: false,
        controls: Vec::new(),
        gates: Vec::new(),
        supports: Vec::new(),
        gaps: 0,
        last_run: None,
        surfaces: reach
            .iter()
            .map(|r| SurfaceBlock {
                surface: r.surface.clone(),
                label: r.label.clone(),
                can_block: false,
            })
            .collect(),
        problem: Some(why),
    }
}

/// The newest run of a harness by id, by its last attempt's time.
fn last_run(id: &str, runs: &[RunRecord]) -> Option<LastRun> {
    runs.iter()
        .filter(|r| r.harness == id)
        .filter_map(|r| {
            let v = &r.attempts.last()?.verdict;
            Some(LastRun {
                run: r.run.clone(),
                result: v["result"].as_str().unwrap_or("").to_owned(),
                blocked: v["blocked"]["reason"].as_str().map(str::to_owned),
                at: v["at"].as_str().unwrap_or("").to_owned(),
            })
        })
        .max_by(|a, b| a.at.cmp(&b.at).then_with(|| a.run.cmp(&b.run)))
}

/// The runs whose last attempt is within seven days of `now`.
fn week(runs: &[RunRecord], now: DateTime<Utc>) -> Week {
    let from = now - Duration::days(7);
    let mut w = Week::default();
    for r in runs {
        let Some(v) = r.attempts.last().map(|a| &a.verdict) else {
            continue;
        };
        let at = v["at"]
            .as_str()
            .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
            .map(|t| t.with_timezone(&Utc));
        if !at.is_some_and(|t| t >= from && t <= now) {
            continue;
        }
        w.runs += 1;
        match v["result"].as_str() {
            Some("pass") => w.passed += 1,
            Some("fail") => w.failed += 1,
            Some("blocked") => w.blocked += 1,
            _ => {}
        }
    }
    w
}

/// The catalog: the library's harnesses, then every one the index found, grouped and ordered.
pub fn catalog(i: Inputs) -> Catalog {
    let own_file = |id: &str| format!("{WORKSPACE_HARNESSES}/{id}.json");
    // The ids the workspace overrides: the gate reads its file before the library's.
    let overridden: BTreeSet<String> = i
        .library
        .iter()
        .filter(|h| i.ws.root.join(own_file(&h.id)).is_file())
        .map(|h| h.id.clone())
        .collect();
    let mut entries: Vec<Entry> = i
        .library
        .iter()
        .map(|h| {
            let origin = Origin {
                source: LIBRARY.to_owned(),
                kind: LIBRARY.to_owned(),
                path: None,
            };
            entry(h, origin, "on", true, !overridden.contains(&h.id), &i)
        })
        .collect();
    for f in &i.found {
        let parsed = f.text.clone().and_then(|t| Harness::parse(&t));
        match parsed {
            Ok(h) => {
                let workspace = f.source_kind == "workspace";
                let used = workspace && f.path == own_file(&h.id);
                let origin = Origin {
                    source: f.source.clone(),
                    kind: f.source_kind.clone(),
                    path: Some(f.path.clone()),
                };
                entries.push(entry(&h, origin, &f.state, f.live, used, &i));
            }
            Err(why) => entries.push(unreadable(f, why, i.reach)),
        }
    }
    entries.sort_by(|a, b| {
        (a.group, a.title.to_lowercase(), &a.origin.source).cmp(&(
            b.group,
            b.title.to_lowercase(),
            &b.origin.source,
        ))
    });
    let sources = entries
        .iter()
        .map(|e| e.origin.source.as_str())
        .collect::<BTreeSet<_>>()
        .len() as u32;
    Catalog {
        entries,
        sources,
        week: week(i.runs, i.now),
    }
}
