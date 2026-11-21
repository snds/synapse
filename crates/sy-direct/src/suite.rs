//! The routing suite on directions (Stage L item L3.5; plan 11, plan 18 §5.2): the routing suite's
//! families run again on what `directions(item)` and the route files tell an agent, in either
//! frontmatter dialect (Sean's registry or wsx's), plus the token test.
//!
//! - **directions** (gate, X9): every routed item (skill, tool, project) gets a path. A skill's
//!   path follows its load chain in order and ends with its own `SKILL.md`, read in full. Every
//!   step names a file or item in the workspace, once, with the hash it has now. A step read at
//!   L0 or L1 has a fresh summary.
//! - **directions-request** (gate, X9): each skill's own trigger, asked as a request, gets a path
//!   that reads the skill's `SKILL.md` in full, in the router's load order.
//! - **route-files** (gate, X8): the route files on disk pass the hash check (`directions.stale`).
//!   A route file whose direction is no longer what would be made now is a warning.
//! - **tokens** (gate, X10): what a cold agent reads to reach each skill's file from
//!   `directions` (one call's answer, then the files it reads in full) against today's route files
//!   (`skills.registry.json` and `trigger-routes.json`, then every `SKILL.md` in the chain in
//!   full). Directions must cost fewer tokens in all once summaries are there; without any, a
//!   dearer path is a warning, since the saving is designed to come from summaries (D235).
//!
//! Nothing here writes to the workspace. Reference: `docs/model/routing-directions.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use sy_index::IndexItem;
use sy_model::sources::{ItemKind, SourceKind};
use sy_route::suite::{Finding, Severity, Tally};

use crate::directions::routes;
use crate::directions::{self, BYTES_PER_TOKEN, Depth, Directory, Inputs, Target};
use crate::summaries;

/// Today's route files: what a cold agent reads to find a skill's load chain before directions.
/// The router reads the same two (`sy_route`'s registry and curated routes).
pub const TODAY: [&str; 2] = [
    "03-skills/skills.registry.json",
    "02-shared-references/trigger-routes.json",
];

/// How many of the widest gaps the report names.
const NAMED: usize = 5;

/// What one reach costs, in tokens (four bytes a token).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Cost {
    /// Today: the route files, then every `SKILL.md` in the chain in full.
    pub today: u64,
    /// Today without the route files: the chain's files alone. No path can be cheaper than this
    /// without summaries.
    pub floor: u64,
    /// `Direction::tokens()`: what the steps cost (L1 summaries and whole files).
    pub steps: u64,
    /// One `directions` call: its answer (steps and the summaries they read), then each whole
    /// file it names.
    pub call: u64,
    /// From the route file instead: the item's own route file (`_directions/<item>.json`, which
    /// carries the summaries its L1 steps read), then each whole file.
    pub route_file: u64,
}

impl Cost {
    fn add(&mut self, o: &Cost) {
        self.today += o.today;
        self.floor += o.floor;
        self.steps += o.steps;
        self.call += o.call;
        self.route_file += o.route_file;
    }
}

/// The token test (X10) over every skill, and over each skill's own trigger asked as a request.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Tokens {
    /// Tokens of today's route files, read once per reach.
    pub map: u64,
    pub skills: usize,
    /// Skills whose path read at least one step at L1.
    pub with_summaries: usize,
    /// Summed over every skill.
    pub by_skill: Cost,
    /// Skills where one `directions` call costs more than today.
    pub dearer: usize,
    pub requests: usize,
    /// Requests whose path read at least one step at L1.
    pub requests_with_summaries: usize,
    /// Summed over every own-trigger request.
    pub by_request: Cost,
    /// `1 - call / today` over every skill: the share a cold agent saves.
    pub saving: f64,
    /// The same with summaries' help only: `1 - call / floor`. Negative when there are none.
    pub saving_over_floor: f64,
}

/// The route files on disk, checked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RouteFiles {
    pub files: usize,
    pub directions: usize,
    pub stale: usize,
    pub unread: usize,
    /// Directions that differ from what would be made now, though their hashes still hold.
    pub out_of_date: usize,
}

/// Everything the directions families report.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// The router's dialect: `registry` (frontmatter and `skills.registry.json`'s load chains) or
    /// `wsx` (frontmatter triggers, no chains).
    pub dialect: String,
    /// Routed items checked: skills, tools and projects.
    pub routed: usize,
    pub tokens: Tokens,
    pub route_files: RouteFiles,
    pub families: BTreeMap<String, Tally>,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn failed(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Fail)
            .count()
    }
    pub fn warned(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Warn)
            .count()
    }
}

fn tokens_of_len(n: u64) -> u64 {
    n.div_ceil(BYTES_PER_TOKEN)
}

fn file_tokens(root: &Path, rel: &str) -> u64 {
    std::fs::metadata(root.join(rel)).map_or(0, |m| tokens_of_len(m.len()))
}

fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(summaries::SELF, |(p, _)| p)
}

struct Run {
    families: BTreeMap<String, Tally>,
    findings: Vec<Finding>,
}

impl Run {
    fn count(&mut self, family: &str, passed: bool) {
        let t = self.families.entry(family.to_owned()).or_default();
        t.run += 1;
        if passed {
            t.passed += 1;
        }
    }

    fn note(
        &mut self,
        family: &str,
        severity: Severity,
        skill: Option<&str>,
        utterance: Option<&str>,
        message: String,
    ) {
        let t = self.families.entry(family.to_owned()).or_default();
        match severity {
            Severity::Fail => t.failed += 1,
            Severity::Warn => t.warned += 1,
            Severity::Info => {}
        }
        self.findings.push(Finding {
            family: family.to_owned(),
            severity,
            skill: skill.map(str::to_owned),
            utterance: utterance.map(str::to_owned),
            message,
        });
    }
}

/// Rebuilds the inputs (they are borrowed references, so this costs nothing).
fn again<'a>(i: &Inputs<'a>) -> Inputs<'a> {
    Inputs {
        root: i.root,
        items: i.items,
        files: i.files,
        router: i.router,
    }
}

/// Costs of a reach whose path is `d`, against today's reading of `chain_files`.
struct Pricer<'a> {
    root: &'a Path,
    map: u64,
    /// Each item's route file as it would be written now, in tokens.
    route_files: BTreeMap<String, u64>,
}

impl Pricer<'_> {
    fn cost(
        &self,
        d: &directions::ItemDirections,
        chain_files: &[String],
        route_item: Option<&str>,
    ) -> Cost {
        let floor: u64 = chain_files.iter().map(|f| file_tokens(self.root, f)).sum();
        let whole: u64 = d
            .direction
            .steps
            .iter()
            .filter(|s| s.depth == Depth::Full)
            .filter_map(|s| s.tokens)
            .sum();
        let answer = tokens_of_len(serde_json::to_string(d).map_or(0, |s| s.len() as u64));
        // An item's route file carries its summaries' text, so nothing else is read first.
        let route_file = route_item
            .and_then(|i| self.route_files.get(i).copied())
            .unwrap_or(answer)
            + whole;
        Cost {
            today: self.map + floor,
            floor,
            steps: d.direction.tokens(),
            call: answer + whole,
            route_file,
        }
    }
}

/// The skill a step reads, by its folder: an L1 step names the item, a whole step its `SKILL.md`.
fn step_item(path: &str) -> &str {
    path.strip_suffix("/SKILL.md").unwrap_or(path)
}

/// Runs the directions families on one parse of a workspace. `paths` is the workspace's file list
/// (`Index::paths`), where route files are found.
pub fn run(inputs: Inputs, paths: &[String], now: &str) -> Report {
    let root = inputs.root;
    let router = inputs.router;
    let mut r = Run {
        families: BTreeMap::new(),
        findings: Vec::new(),
    };
    let dialect = if router.is_wsx() { "wsx" } else { "registry" }.to_owned();

    // Every path on disk now, hashed once.
    let hashes = std::cell::RefCell::new(BTreeMap::<String, Option<String>>::new());
    let hash_now = |rel: &str| {
        hashes
            .borrow_mut()
            .entry(rel.to_owned())
            .or_insert_with(|| directions::hash_of(root, rel))
            .clone()
    };
    let indexed: BTreeSet<&str> = paths.iter().map(String::as_str).collect();
    let items: BTreeMap<&str, &IndexItem> = inputs
        .items
        .iter()
        .filter(|i| i.source_kind == SourceKind::Workspace)
        .map(|i| (i.path.as_str(), i))
        .collect();

    let wanted = routes::wanted(again(&inputs), now);
    let pricer = Pricer {
        root,
        map: TODAY.iter().map(|f| file_tokens(root, f)).sum(),
        route_files: wanted
            .iter()
            .map(|(item, f)| {
                let text = routes::to_text(f);
                (item.clone(), tokens_of_len(text.len() as u64))
            })
            .collect(),
    };
    let mut tokens = Tokens {
        map: pricer.map,
        ..Tokens::default()
    };

    // Checks one direction's steps; returns the problems.
    let check_steps = |d: &directions::ItemDirections| -> Vec<String> {
        let mut out = Vec::new();
        if d.direction.steps.is_empty() {
            out.push("its direction has no step".to_owned());
        }
        for m in &d.missing {
            out.push(format!("its path names {m}, which isn't in the workspace"));
        }
        let mut seen = BTreeSet::new();
        for s in &d.direction.steps {
            if !seen.insert(s.path.as_str()) {
                out.push(format!("step {} is named twice", s.path));
            }
            match s.depth {
                Depth::Full if !indexed.contains(s.path.as_str()) => {
                    out.push(format!("step {} isn't a workspace file", s.path));
                }
                Depth::L0 | Depth::L1 if !items.contains_key(s.path.as_str()) => {
                    out.push(format!(
                        "step {} is read from a summary but isn't an item",
                        s.path
                    ));
                }
                _ => {}
            }
            match hash_now(&s.path) {
                Some(h) if h == s.hash => {}
                Some(_) => out.push(format!("step {} carries a hash it doesn't have", s.path)),
                None => out.push(format!("step {} isn't there", s.path)),
            }
        }
        out
    };

    // directions (X9): every routed item, and every skill's path in its chain's order.
    let dir = Directory::new(again(&inputs));
    let routed = dir.routed();
    let mut by_skill: Vec<(u64, String)> = Vec::new();
    for t in &routed {
        let d = dir.direction(t, now);
        let name = d.direction.item.path.clone();
        let mut problems = check_steps(&d);
        if let Target::Item(i) = t
            && i.kind == ItemKind::Skill
        {
            let own = format!("{}/SKILL.md", i.path);
            match d.direction.steps.last() {
                Some(s) if s.path == own && s.depth == Depth::Full => {}
                _ => problems.push(format!("its path doesn't end with {own}, read in full")),
            }
            // The chain's skills, in order, as the router loads them.
            let chain = router.load_chain(&i.name);
            let want: Vec<String> = chain
                .iter()
                .filter_map(|n| router.skill_path(n).map(|p| parent(p).to_owned()))
                .collect();
            let got: Vec<&str> = d
                .direction
                .steps
                .iter()
                .map(|s| step_item(&s.path))
                .collect();
            if router.skill_path(&i.name).is_some() && got != want {
                problems.push(format!(
                    "its steps ({}) aren't its load chain in order ({})",
                    got.join(" → "),
                    want.join(" → ")
                ));
            }
            let mut chain_files: Vec<String> = chain
                .iter()
                .filter_map(|n| router.skill_path(n).map(str::to_owned))
                .collect();
            if router.skill_path(&i.name).is_none() {
                // A skill the router doesn't list: today an agent reads its file alone.
                chain_files.push(own.clone());
            }
            let cost = pricer.cost(&d, &chain_files, Some(&i.path));
            tokens.skills += 1;
            if d.direction.steps.iter().any(|s| s.depth != Depth::Full) {
                tokens.with_summaries += 1;
            }
            if cost.call > cost.today {
                tokens.dearer += 1;
            }
            by_skill.push((cost.today.saturating_sub(cost.call), i.name.clone()));
            tokens.by_skill.add(&cost);
        }
        r.count("directions", problems.is_empty());
        for p in problems {
            r.note("directions", Severity::Fail, Some(&name), None, p);
        }
    }

    // directions-request (X9): each skill's own trigger, as a request, reads the skill's file.
    for view in router.skill_views() {
        let own = view.path.clone();
        for trig in &view.triggers {
            if trig.trim().chars().count() < 2 {
                continue; // the routing suite's lint reports it
            }
            let ls = router.load_set(trig);
            let d = match directions::for_request(again(&inputs), trig, now) {
                Ok(d) => d,
                Err(e) => {
                    r.count("directions-request", false);
                    r.note(
                        "directions-request",
                        Severity::Fail,
                        Some(&view.name),
                        Some(trig),
                        e,
                    );
                    continue;
                }
            };
            let mut problems = check_steps(&d);
            if !d
                .direction
                .steps
                .iter()
                .any(|s| s.path == own && s.depth == Depth::Full)
            {
                problems.push(format!("its own trigger's path doesn't read {own} in full"));
            }
            let want: Vec<&str> = ls.paths.iter().map(|p| parent(p)).collect();
            let got: Vec<&str> = d
                .direction
                .steps
                .iter()
                .map(|s| step_item(&s.path))
                .collect();
            if got != want {
                problems.push(format!(
                    "its steps ({}) aren't what the router loads, in order ({})",
                    got.join(" → "),
                    want.join(" → ")
                ));
            }
            r.count("directions-request", problems.is_empty());
            for p in problems {
                r.note(
                    "directions-request",
                    Severity::Fail,
                    Some(&view.name),
                    Some(trig),
                    p,
                );
            }
            tokens.requests += 1;
            if d.direction.steps.iter().any(|s| s.depth != Depth::Full) {
                tokens.requests_with_summaries += 1;
            }
            tokens.by_request.add(&pricer.cost(&d, &ls.paths, None));
        }
    }

    // route-files (X8): the route files on disk, by hash, and against what would be made now.
    let v = routes::verify(root, paths);
    let mut rf = RouteFiles {
        files: v.files.len(),
        directions: v.directions,
        stale: v.stale.len(),
        unread: v.problems.len(),
        out_of_date: 0,
    };
    for p in &v.problems {
        r.count("route-files", false);
        r.note(
            "route-files",
            Severity::Fail,
            None,
            None,
            format!("{} doesn't read: {}", p.file, p.why),
        );
    }
    let stale: BTreeSet<&str> = v.stale.iter().map(|d| d.item.as_str()).collect();
    for s in &v.stale {
        let steps: Vec<String> = s
            .steps
            .iter()
            .map(|t| {
                let fault = serde_json::to_value(t.fault).unwrap_or_default();
                format!("{} {}", t.path, fault.as_str().unwrap_or_default())
            })
            .collect();
        r.note(
            "route-files",
            Severity::Fail,
            Some(&s.item),
            None,
            format!(
                "stale in {}: {}; run 'sy directions propose'",
                s.file,
                steps.join(", ")
            ),
        );
    }
    for rel in &v.files {
        let on_disk: Vec<(directions::Direction, Option<BTreeMap<String, String>>)> =
            match routes::item_of_file(rel) {
                Some(item) => match routes::read(root, item) {
                    Ok(Some(f)) => vec![(f.direction, Some(f.summaries))],
                    _ => continue,
                },
                // The first shape, one file per folder: every direction in it is replaced by the
                // next proposal.
                None => routes::read_all(root, std::slice::from_ref(rel))
                    .0
                    .into_iter()
                    .flat_map(|(_, ds)| ds)
                    .map(|d| (d, None))
                    .collect(),
            };
        for (d, sums) in on_disk {
            let fresh = !stale.contains(d.item.path.as_str());
            r.count("route-files", fresh);
            if !fresh {
                continue;
            }
            let current = sums.is_some_and(|sums| {
                wanted.get(d.item.path.as_str()).is_some_and(|m| {
                    m.direction.item == d.item
                        && m.direction.steps == d.steps
                        && m.summaries == sums
                })
            });
            if !current {
                rf.out_of_date += 1;
                r.note("route-files", Severity::Warn, Some(&d.item.path), None, format!("in {rel}, its direction isn't what would be made now (a summary turned fresh or stale, the item went, or the file is in the first one-per-folder shape); run 'sy directions propose'"));
            }
        }
    }

    // tokens (X10).
    let b = &tokens.by_skill;
    if b.today > 0 {
        tokens.saving = 1.0 - b.call as f64 / b.today as f64;
    }
    if b.floor > 0 {
        tokens.saving_over_floor = 1.0 - b.call as f64 / b.floor as f64;
    }
    if tokens.skills > 0 {
        let ok = b.call < b.today;
        r.count("tokens", ok);
        if !ok {
            // The saving is designed to come from summaries (D235): without one, a small map
            // can cost less than the hashes a direction carries, which is worth knowing, not a
            // broken router.
            r.note(
                "tokens",
                if tokens.with_summaries > 0 {
                    Severity::Fail
                } else {
                    Severity::Warn
                },
                None,
                None,
                format!(
                    "reaching every skill from directions costs {} tokens, today's route files {}",
                    b.call, b.today
                ),
            );
        }
        if tokens.dearer > 0 {
            r.note(
                "tokens",
                Severity::Warn,
                None,
                None,
                format!(
                    "{} of {} skills cost more from directions than from today's route files",
                    tokens.dearer, tokens.skills
                ),
            );
        }
        if b.route_file >= b.today {
            r.note("tokens", Severity::Warn, None, None, format!("reaching every skill from the route files costs {} tokens, more than today's {}", b.route_file, b.today));
        }
        if tokens.with_summaries == 0 {
            r.note("tokens", Severity::Info, None, None, "no skill's path reads a fresh summary, so every step is a whole file: directions save only today's route files ('sy summaries propose' adds the rest)".to_owned());
        }
        by_skill.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (saved, name) in by_skill.iter().take(NAMED).filter(|(s, _)| *s > 0) {
            r.note(
                "tokens",
                Severity::Info,
                Some(name),
                None,
                format!("one of the widest savings: {saved} tokens"),
            );
        }
    }
    if tokens.requests > 0 {
        let q = &tokens.by_request;
        let ok = q.call < q.today;
        r.count("tokens", ok);
        if !ok {
            r.note(
                "tokens",
                if tokens.requests_with_summaries > 0 {
                    Severity::Fail
                } else {
                    Severity::Warn
                },
                None,
                None,
                format!(
                    "answering every own trigger from directions costs {} tokens, today's route files {}",
                    q.call, q.today
                ),
            );
        }
    }

    let mut findings = r.findings;
    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then(a.family.cmp(&b.family))
            .then(a.skill.cmp(&b.skill))
    });
    Report {
        dialect,
        routed: routed.len(),
        tokens,
        route_files: rf,
        families: r.families,
        findings,
    }
}

/// Adds the directions families to a routing suite report: their tallies and findings, with the
/// workspace's accepted exceptions applied, and the status worked out again.
pub fn merge(
    into: &mut sy_route::suite::Report,
    d: &Report,
    exceptions: &[sy_route::exceptions::Exception],
) {
    for (name, t) in &d.families {
        into.families.insert(name.clone(), t.clone());
    }
    for f in &d.findings {
        match exceptions.iter().find(|e| {
            e.covers_finding(
                &f.family,
                f.skill.as_deref(),
                &f.message,
                f.utterance.as_deref(),
            )
        }) {
            Some(e) => {
                let t = into.families.entry(f.family.clone()).or_default();
                match f.severity {
                    Severity::Fail => t.failed = t.failed.saturating_sub(1),
                    Severity::Warn => t.warned = t.warned.saturating_sub(1),
                    Severity::Info => {}
                }
                t.accepted += 1;
                into.accepted.push(sy_route::suite::Accepted {
                    finding: f.clone(),
                    exception: e.id.clone(),
                    reason: e.reason.clone(),
                });
            }
            None => into.findings.push(f.clone()),
        }
    }
    into.findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then(a.family.cmp(&b.family))
            .then(a.skill.cmp(&b.skill))
    });
    into.status = if into.failed() > 0 {
        "fail"
    } else if into.warned() > 0 {
        "warn"
    } else {
        "pass"
    }
    .to_owned();
}

/// How to run the suite on a workspace: [`workspace`].
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Also run the directions families (a full parse of the workspace). `sy routing test
    /// --no-directions` and a workspace's CI leave them out (D276).
    pub directions: bool,
    /// The cases file; the workspace's own [`sy_route::suite::CASES`] when none is named.
    pub cases: Option<std::path::PathBuf>,
    /// The accepted exceptions; the workspace's own [`sy_route::exceptions::EXCEPTIONS`] when
    /// none is named.
    pub exceptions: Option<std::path::PathBuf>,
    pub budget: sy_route::suite::Budget,
}

/// One run of the suite on a workspace.
#[derive(Debug, Clone)]
pub struct WorkspaceRun {
    /// The router's families, with the directions families merged in when they ran.
    pub report: sy_route::suite::Report,
    /// The directions report, when they ran.
    pub directions: Option<Report>,
    /// How many accepted exceptions the workspace keeps.
    pub exceptions: usize,
}

/// The routing suite on the workspace at `root`, as `sy routing test` and Health run it (plan 11,
/// D134 as D276 approved it). A named cases or exceptions file that can't be read is an error; a
/// workspace without its own is run without them. Nothing is written.
pub fn workspace(root: &Path, o: &Options, now: &str) -> Result<WorkspaceRun, String> {
    use sy_route::{exceptions, suite};
    let read = |named: &Option<std::path::PathBuf>, own: &str| -> Result<Option<String>, String> {
        let path = named.clone().unwrap_or_else(|| root.join(own));
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(_) if named.is_none() => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    };
    let shown = |named: &Option<std::path::PathBuf>, own: &str| {
        named
            .clone()
            .unwrap_or_else(|| root.join(own))
            .display()
            .to_string()
    };
    let cases = match read(&o.cases, suite::CASES)? {
        Some(text) => suite::read_cases(&text)
            .map_err(|e| format!("{}: {e}", shown(&o.cases, suite::CASES)))?,
        None => Vec::new(),
    };
    let accepted = match read(&o.exceptions, exceptions::EXCEPTIONS)? {
        Some(text) => exceptions::read(&text)
            .map_err(|e| format!("{}: {e}", shown(&o.exceptions, exceptions::EXCEPTIONS)))?,
        None => Vec::new(),
    };
    let mut report = suite::run_with(root, &cases, &o.budget, &accepted);
    let directions = if o.directions {
        let d = on_disk(root, now)?;
        merge(&mut report, &d, &accepted);
        Some(d)
    } else {
        None
    };
    Ok(WorkspaceRun {
        report,
        directions,
        exceptions: accepted.len(),
    })
}

/// The directions families on the workspace at `root`: a full parse into an index in memory.
fn on_disk(root: &Path, now: &str) -> Result<Report, String> {
    let (dialect, _) = sy_index::Dialects::builtin().detect(root);
    let (items, files, paths) = sy_index::Index::open_in_memory(root, dialect)
        .and_then(|mut ix| {
            ix.refresh()?;
            ix.sync_items(None)?;
            Ok((
                ix.items(&sy_index::ItemQuery::default())?,
                ix.files()?,
                ix.paths()?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let router = sy_route::Router::load(root);
    let inputs = Inputs {
        root,
        items: &items,
        files: &files,
        router: &router,
    };
    Ok(run(inputs, &paths, now))
}
