//! Scheduled lint, live alerts and the weekly digest (Stage L item L7.2; plan 18 §5.5, D267).
//!
//! The tray service runs the checks once a day at the person's time (07:00 unless Settings says
//! otherwise), on top of the runs every change already starts. Each finding is marked the way the
//! organising checks mark it (L3.6): **live** when it blocks or misleads agents, **digest** for the
//! rest. A live finding raises one alert, once, through the service's notifications and their
//! switches; everything else waits for the weekly digest. "Send everything live" turns every
//! finding into an alert, for seasoned users.
//!
//! The digest covers one week, from the digest's day and time to the same point a week later
//! (Monday 07:00 unless Settings says otherwise). It says how many findings are open against last
//! week, which ones are new, which were cleared, how many reached you live, and how many fixes
//! wait for review. The service may notify when one is ready.
//!
//! What's kept: `findings.json` in the app's data folder, beside the index. It holds the open
//! findings with when each was first seen, the week so far and the last twelve digests. Nothing
//! here writes the workspace.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveTime, TimeZone, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sy_check::CheckReport;
use sy_check::projects::{FindingDelivery, FindingRoute, ProjectCheck};

use crate::prefs::{Reader, resolve};

/// How often the service looks: for a lint that's due, findings to alert, and a digest to issue.
pub const TICK: std::time::Duration = std::time::Duration::from_secs(60);

/// The file in the app's data folder.
pub const FILE: &str = "findings.json";

/// A finding alerts only once it has stood this long, so a link broken for a moment while a file
/// is being written never taps anyone on the shoulder.
pub const SETTLE: Duration = Duration::seconds(120);

/// Digests kept, newest first.
const KEEP: usize = 12;

/// Findings one digest lists as new or cleared. The counts stay exact.
const LISTED: usize = 50;

/// The areas a finding can belong to, in the order the screens list them.
pub const AREAS: [&str; 7] = [
    "workspace",
    "knowledge",
    "projects",
    "sources",
    "harnesses",
    "coordination",
    "devices",
];

/// Settings → Notifications: the time of the daily lint, as "HH:MM".
pub const LINT_AT: &str = "findings.lint_at";
/// The day the weekly digest is issued, as an English weekday ("monday").
pub const DIGEST_DAY: &str = "findings.digest_day";
/// Send everything live (D267: for seasoned users). Off by default.
pub const ALL_LIVE: &str = "findings.all_live";

/// One finding as Findings (SY-50) and the digest (SY-55) show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Finding {
    /// Stable across runs: the check and the files it names.
    pub key: String,
    pub check: String,
    /// One of [`AREAS`].
    pub area: String,
    /// It blocks or misleads agents, so it reaches you as soon as it's found (D267).
    pub live: bool,
    /// The issue's severity, as the checks write it (`high`, `low`…).
    pub severity: String,
    pub summary: String,
    pub fix: String,
    pub fix_kind: String,
    pub nodes: Vec<String>,
    pub count: usize,
    /// The workspace rule a project finding serves (L3.6).
    pub rule: Option<String>,
    /// Only the project's owner can settle it: it goes to the project's asks (L3.9).
    pub ask: bool,
    /// When it was first seen (RFC 3339).
    pub since: String,
    /// It has reached the person as an alert.
    pub alerted: bool,
}

/// One week's digest. The week in progress has no `issued`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Digest {
    /// The week's start and end (RFC 3339); the end is the next digest's start.
    pub from: String,
    pub to: String,
    pub issued: Option<String>,
    /// Findings open when it was issued (or now, for the week in progress).
    pub open: usize,
    /// Findings open at the digest before, when there was one.
    pub open_before: Option<usize>,
    /// Findings first seen this week, and how many in all.
    pub new: Vec<Finding>,
    pub new_count: usize,
    /// Findings that went away this week, and how many in all.
    pub cleared: Vec<Finding>,
    pub cleared_count: usize,
    /// Findings that reached the person live this week.
    pub live: usize,
    /// Fixes waiting for review when it was issued (or now).
    pub waiting: usize,
}

/// What Findings (SY-50) shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FindingsView {
    /// What blocks or misleads agents, most severe first.
    pub live: Vec<Finding>,
    /// The rest, by area, most severe first within each.
    pub digest: Vec<Finding>,
    pub all_live: bool,
    /// When the last check ran on the schedule, and when the next one and the next digest are due.
    pub last_lint: Option<String>,
    pub next_lint: String,
    pub next_digest: String,
    pub open: usize,
    /// Open at the last digest, for the trend.
    pub open_last_digest: Option<usize>,
    /// Reached you live this week.
    pub reached_live: usize,
    /// Areas with nothing found.
    pub quiet: Vec<String>,
}

/// What the weekly digest (SY-55) shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DigestView {
    /// The week so far.
    pub week: Digest,
    /// Issued digests, newest first.
    pub digests: Vec<Digest>,
}

/// When the lint runs and the digest goes out, and whether everything is live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub at: NaiveTime,
    pub day: Weekday,
    pub all_live: bool,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            at: NaiveTime::from_hms_opt(7, 0, 0).expect("07:00"),
            day: Weekday::Mon,
            all_live: false,
        }
    }
}

impl Plan {
    /// The plan Settings gives `who`. A value that doesn't read keeps the default.
    pub fn from_prefs(list: &[Value], who: &Reader) -> Plan {
        let d = Plan::default();
        let at = resolve(list, LINT_AT, who)
            .and_then(Value::as_str)
            .and_then(|s| NaiveTime::parse_from_str(s.trim(), "%H:%M").ok())
            .unwrap_or(d.at);
        let day = resolve(list, DIGEST_DAY, who)
            .and_then(Value::as_str)
            .and_then(|s| s.trim().parse::<Weekday>().ok())
            .unwrap_or(d.day);
        let all_live = resolve(list, ALL_LIVE, who)
            .and_then(Value::as_bool)
            .unwrap_or(d.all_live);
        Plan { at, day, all_live }
    }

    /// The plan for the tray service on this device.
    pub fn current() -> Plan {
        let prefs = crate::prefs::current();
        let who = Reader::service(&prefs, crate::profile::current().device);
        Plan::from_prefs(&prefs, &who)
    }
}

fn stamp(t: DateTime<FixedOffset>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

fn parse(s: &str) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(s).ok()
}

fn on(date: chrono::NaiveDate, at: NaiveTime, tz: FixedOffset) -> DateTime<FixedOffset> {
    tz.from_local_datetime(&date.and_time(at))
        .single()
        .expect("a fixed offset has one local time")
}

/// The first daily `at` strictly after `after`.
pub fn next_daily(after: DateTime<FixedOffset>, at: NaiveTime) -> DateTime<FixedOffset> {
    let today = on(after.date_naive(), at, *after.offset());
    if today > after {
        today
    } else {
        today + Duration::days(1)
    }
}

/// The latest digest point (`plan.day` at `plan.at`) at or before `now`.
pub fn last_boundary(now: DateTime<FixedOffset>, plan: &Plan) -> DateTime<FixedOffset> {
    let back = (now.weekday().num_days_from_monday() + 7 - plan.day.num_days_from_monday()) % 7;
    let t = on(
        now.date_naive() - Duration::days(i64::from(back)),
        plan.at,
        *now.offset(),
    );
    if t > now { t - Duration::days(7) } else { t }
}

/// The first digest point strictly after `after`.
pub fn next_boundary(after: DateTime<FixedOffset>, plan: &Plan) -> DateTime<FixedOffset> {
    last_boundary(after, plan) + Duration::days(7)
}

/// The area a check's finding belongs to. A finding the organising checks file under a project
/// is the project's; the rest go by the check's family.
pub fn area_of(check: &str, in_project: bool) -> &'static str {
    let family = check.split('.').next().unwrap_or(check);
    match family {
        _ if in_project => "projects",
        "projects" | "batons" => "projects",
        "facts" | "validity" | "decisions" | "values" => "knowledge",
        "sources" | "overlap" => "sources",
        "harness" | "harnesses" => "harnesses",
        "sessions" | "claims" | "leases" => "coordination",
        "watch" | "access" | "sync" => "devices",
        _ => "workspace",
    }
}

fn key_of(check: &str, nodes: &[String]) -> String {
    format!("{check}:{}", nodes.join("|"))
}

/// A run's issues as findings, each marked live or digest and given its area. `projects` is the
/// organising checks' report of the same run (L3.6), which says which project each belongs to,
/// the rule it serves and who fixes it.
pub fn findings_of(report: &CheckReport, projects: &[ProjectCheck]) -> Vec<Finding> {
    let mut filed: BTreeMap<String, (bool, &str, FindingRoute, FindingDelivery)> = BTreeMap::new();
    for p in projects {
        for f in &p.findings {
            filed.insert(
                key_of(&f.issue.check, &f.issue.nodes),
                (p.project, f.rule.as_str(), f.route, f.delivery),
            );
        }
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for i in &report.issues {
        let key = key_of(&i.check, &i.nodes);
        if !seen.insert(key.clone()) {
            continue;
        }
        let own = filed.get(&key);
        let delivery =
            own.map_or_else(|| sy_check::projects::delivery(&i.check), |(_, _, _, d)| *d);
        out.push(Finding {
            area: area_of(&i.check, own.is_some_and(|(p, ..)| *p)).to_owned(),
            live: delivery == FindingDelivery::Live,
            severity: serde_json::to_value(i.severity)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
            summary: i.summary.clone(),
            fix: i.fix.clone(),
            fix_kind: i.fix_kind.clone(),
            nodes: i.nodes.clone(),
            count: i.count,
            rule: own.map(|(_, r, ..)| (*r).to_owned()),
            ask: own.is_some_and(|(_, _, route, _)| *route == FindingRoute::Ask),
            check: i.check.clone(),
            key,
            since: String::new(),
            alerted: false,
        });
    }
    out
}

/// What's kept between passes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub open: BTreeMap<String, Finding>,
    /// The week so far; none before the first pass.
    pub week: Option<Digest>,
    /// Issued digests, newest first.
    pub digests: Vec<Digest>,
    pub last_lint: Option<String>,
}

fn severity_rank(s: &str) -> u8 {
    match s {
        "critical" => 0,
        "high" => 1,
        "medium" => 2,
        "low" => 3,
        _ => 4,
    }
}

fn empty_week(from: DateTime<FixedOffset>, plan: &Plan) -> Digest {
    Digest {
        from: stamp(from),
        to: stamp(next_boundary(from, plan)),
        issued: None,
        open: 0,
        open_before: None,
        new: Vec::new(),
        new_count: 0,
        cleared: Vec::new(),
        cleared_count: 0,
        live: 0,
        waiting: 0,
    }
}

impl State {
    /// The state in `path`; empty when there's none, or when it doesn't read (it's only ever
    /// the service's own record, so starting again loses nothing the workspace holds).
    pub fn load(path: &Path) -> State {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::prefs::write_atomic(path, &text)
    }

    /// Whether the daily lint is due. Before the first pass it isn't: the service checked when
    /// it started, and the first pass only marks the time.
    pub fn lint_due(&self, now: DateTime<FixedOffset>, plan: &Plan) -> bool {
        self.last_lint
            .as_deref()
            .and_then(parse)
            .is_some_and(|last| next_daily(last, plan.at) <= now)
    }

    fn week_mut(&mut self, now: DateTime<FixedOffset>, plan: &Plan) -> &mut Digest {
        self.week
            .get_or_insert_with(|| empty_week(last_boundary(now, plan), plan))
    }

    /// Takes in what a run found. Returns the findings to alert now: each live one (every one,
    /// with everything live) that has stood for [`SETTLE`] and hasn't alerted before.
    pub fn observe(
        &mut self,
        found: &[Finding],
        now: DateTime<FixedOffset>,
        plan: &Plan,
    ) -> Vec<Finding> {
        self.week_mut(now, plan);
        let current: BTreeSet<&str> = found.iter().map(|f| f.key.as_str()).collect();
        let gone: Vec<String> = self
            .open
            .keys()
            .filter(|k| !current.contains(k.as_str()))
            .cloned()
            .collect();
        let mut cleared = Vec::new();
        for k in gone {
            if let Some(f) = self.open.remove(&k) {
                cleared.push(f);
            }
        }
        let mut new = Vec::new();
        for f in found {
            match self.open.get_mut(&f.key) {
                Some(kept) => {
                    *kept = Finding {
                        since: kept.since.clone(),
                        alerted: kept.alerted,
                        ..f.clone()
                    };
                }
                None => {
                    let fresh = Finding {
                        since: stamp(now),
                        alerted: false,
                        ..f.clone()
                    };
                    new.push(fresh.clone());
                    self.open.insert(f.key.clone(), fresh);
                }
            }
        }
        let mut alerts = Vec::new();
        for f in self.open.values_mut() {
            let settled = parse(&f.since).is_none_or(|since| now - since >= SETTLE);
            if (f.live || plan.all_live) && !f.alerted && settled {
                f.alerted = true;
                alerts.push(f.clone());
            }
        }
        let week = self.week_mut(now, plan);
        week.new_count += new.len();
        week.cleared_count += cleared.len();
        week.live += alerts.len();
        for f in new {
            if week.new.len() < LISTED {
                week.new.push(f);
            }
        }
        for f in cleared {
            if week.cleared.len() < LISTED {
                week.cleared.push(f);
            }
        }
        alerts
    }

    /// Whether the week is over, so its digest is due.
    pub fn digest_due(&self, now: DateTime<FixedOffset>, plan: &Plan) -> bool {
        self.week
            .as_ref()
            .and_then(|w| parse(&w.from))
            .is_some_and(|from| next_boundary(from, plan) <= now)
    }

    /// Closes the week as a digest and starts the next. A service that was off for weeks issues
    /// one digest, for everything since the last.
    pub fn close_week(
        &mut self,
        now: DateTime<FixedOffset>,
        plan: &Plan,
        waiting: usize,
    ) -> Digest {
        let mut d = self
            .week
            .take()
            .unwrap_or_else(|| empty_week(last_boundary(now, plan), plan));
        let start = last_boundary(now, plan);
        d.to = stamp(start);
        d.issued = Some(stamp(now));
        d.open = self.open.len();
        d.open_before = self.digests.first().map(|p| p.open);
        d.waiting = waiting;
        self.digests.insert(0, d.clone());
        self.digests.truncate(KEEP);
        self.week = Some(empty_week(start, plan));
        d
    }

    /// The week so far, with its counts as they are now.
    pub fn week_now(&self, now: DateTime<FixedOffset>, plan: &Plan, waiting: usize) -> Digest {
        let mut w = self
            .week
            .clone()
            .unwrap_or_else(|| empty_week(last_boundary(now, plan), plan));
        w.open = self.open.len();
        w.open_before = self.digests.first().map(|p| p.open);
        w.waiting = waiting;
        w
    }

    /// What Findings shows now.
    pub fn view(&self, now: DateTime<FixedOffset>, plan: &Plan) -> FindingsView {
        let order = |f: &Finding| {
            (
                AREAS
                    .iter()
                    .position(|a| *a == f.area)
                    .unwrap_or(AREAS.len()),
                severity_rank(&f.severity),
                f.check.clone(),
                f.key.clone(),
            )
        };
        let (mut live, mut digest): (Vec<Finding>, Vec<Finding>) =
            self.open.values().cloned().partition(|f| f.live);
        live.sort_by_key(|f| (severity_rank(&f.severity), f.key.clone()));
        digest.sort_by_key(order);
        let busy: BTreeSet<&str> = self.open.values().map(|f| f.area.as_str()).collect();
        let last = self.last_lint.as_deref().and_then(parse);
        FindingsView {
            live,
            digest,
            all_live: plan.all_live,
            last_lint: self.last_lint.clone(),
            next_lint: stamp(next_daily(last.unwrap_or(now), plan.at)),
            next_digest: stamp(next_boundary(now, plan)),
            open: self.open.len(),
            open_last_digest: self.digests.first().map(|d| d.open),
            reached_live: self.week.as_ref().map_or(0, |w| w.live),
            quiet: AREAS
                .iter()
                .filter(|a| !busy.contains(**a))
                .map(|a| (*a).to_owned())
                .collect(),
        }
    }
}

/// The `finding` event for a pass's alerts: counts, checks and keys, never the workspace's text
/// (the notice adds summaries only when Settings allows details). None when there's nothing.
pub fn alert_event(alerts: &[Finding]) -> Option<Value> {
    if alerts.is_empty() {
        return None;
    }
    let checks: BTreeSet<&str> = alerts.iter().map(|f| f.check.as_str()).collect();
    Some(json!({
        "count": alerts.len(),
        "checks": checks,
        "keys": alerts.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(),
        "summaries": alerts.iter().map(|f| f.summary.as_str()).collect::<Vec<_>>(),
    }))
}

/// The `digest` event for an issued digest: dates and counts only.
pub fn digest_event(d: &Digest) -> Value {
    json!({
        "from": d.from,
        "to": d.to,
        "open": d.open,
        "open_before": d.open_before,
        "new": d.new_count,
        "cleared": d.cleared_count,
        "live": d.live,
        "waiting": d.waiting,
    })
}

/// What one pass did, for the service to announce.
#[derive(Debug, Default)]
pub struct Pass {
    pub alerts: Vec<Finding>,
    pub digest: Option<Digest>,
    /// The lint ran this pass, with its report.
    pub linted: Option<CheckReport>,
}

/// The service's side: the state on disk, and the last run's findings, worked out again only
/// when the checks' report changes.
pub struct Runner {
    path: PathBuf,
    pub state: State,
    seen: Option<(String, Vec<Finding>)>,
}

/// Where the state lives: the app's data folder.
pub fn default_path() -> Option<PathBuf> {
    crate::settings::data_dir().map(|d| d.join(FILE))
}

fn fingerprint(report: &CheckReport) -> String {
    let text = serde_json::to_string(&report.issues).unwrap_or_default();
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

impl Runner {
    pub fn at(path: PathBuf) -> Runner {
        Runner {
            state: State::load(&path),
            path,
            seen: None,
        }
    }

    /// One pass. `latest` is the checks' latest report (the service's checker keeps it);
    /// `lint` runs the checks afresh and `projects` sorts a report's issues by project, both on
    /// the index. `waiting` counts the fixes waiting for review.
    pub fn tick(
        &mut self,
        now: DateTime<FixedOffset>,
        plan: &Plan,
        latest: Option<CheckReport>,
        lint: impl FnOnce() -> Option<CheckReport>,
        projects: impl FnOnce(&CheckReport) -> Vec<ProjectCheck>,
        waiting: impl FnOnce() -> usize,
    ) -> Pass {
        let before = self.state.clone();
        let mut pass = Pass::default();
        let report = if self.state.last_lint.is_none() {
            self.state.last_lint = Some(stamp(now));
            latest
        } else if self.state.lint_due(now, plan) {
            self.state.last_lint = Some(stamp(now));
            pass.linted = lint();
            pass.linted.clone().or(latest)
        } else {
            latest
        };
        if let Some(report) = report {
            let fp = fingerprint(&report);
            if self.seen.as_ref().is_none_or(|(f, _)| *f != fp) {
                let found = findings_of(&report, &projects(&report));
                self.seen = Some((fp, found));
            }
            if let Some((_, found)) = &self.seen {
                pass.alerts = self.state.observe(found, now, plan);
            }
        }
        if self.state.digest_due(now, plan) {
            pass.digest = Some(self.state.close_week(now, plan, waiting()));
        }
        if self.state != before
            && let Err(e) = self.state.save(&self.path)
        {
            eprintln!("sy-service: findings: {e}");
        }
        pass
    }
}

#[cfg(test)]
mod tests;
