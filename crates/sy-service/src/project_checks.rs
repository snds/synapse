//! The organising checks on projects, each project with its asks beside them (Stage L items L3.6
//! and L3.9), for the Projects place (SY-33).
//!
//! - **`project_checks`** returns every project the checks know, with its findings
//!   ([`sy_check::projects::report`]), its asks from findings only the owner can settle
//!   ([`sy_plan::project_asks`]), and its own asks file when it has one. Groups that aren't a
//!   project (files loose in the projects area) come with `project: false`; their asks wait in the
//!   Workspace entry.
//! - **`project_work`** carries the project's finding asks too, in the checklist's working order.
//! - **Nothing here writes the workspace** (plan 18 T2). The only thing kept is the date each
//!   finding ask was first seen, in a record on this device beside the proposals. With no store
//!   (tests), nothing is kept and every ask dates from today.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sy_check::projects::ProjectCheck;
use sy_plan::project_asks::{self, ClosedAsk, FindingAsk, Seen};

/// One project as Projects' checks show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ProjectChecks {
    /// The folder, its title, its baton and every finding, with who fixes each.
    pub project: ProjectCheck,
    /// The findings only the owner can settle, as asks (L3.9), oldest first.
    pub asks: Vec<FindingAsk>,
    /// The project's own asks file (plan 14), when it has one.
    pub filed: Option<sy_session::asks::Asks>,
}

/// Every project's checks and asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ChecksReport {
    pub projects: Vec<ProjectChecks>,
    /// Asks closed by this look because their finding cleared.
    pub closed: Vec<ClosedAsk>,
}

/// Where this device keeps the finding asks' first-seen dates: beside the saved proposals, so
/// beside the index, never in the workspace.
pub fn record_path(store: Option<&Path>) -> Option<PathBuf> {
    store.map(|d| d.with_extension("project-asks.json"))
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

fn age(since: &str, today: chrono::NaiveDate) -> Option<i64> {
    chrono::NaiveDate::parse_from_str(since, "%Y-%m-%d")
        .ok()
        .map(|d| (today - d).num_days())
}

/// Every finding ask in the report, dated from the record at `record` (kept up to date there),
/// and the ones that closed because their finding cleared.
fn dated(report: &[ProjectCheck], record: Option<&Path>) -> (Vec<FindingAsk>, Vec<ClosedAsk>) {
    let day = today();
    let mut asks = project_asks::from_report(report);
    let mut seen = record.map(Seen::load).unwrap_or_default();
    let closed = project_asks::reconcile(&mut seen, &mut asks, &day.format("%Y-%m-%d").to_string());
    if let Some(path) = record {
        // A record that can't be saved only costs the dates; the asks still show.
        let _ = seen.save(path);
    }
    for a in &mut asks {
        a.age_days = age(&a.since, day);
    }
    (asks, closed)
}

/// One folder's asks, oldest first, less those its own asks file stands in for.
fn mine(
    asks: &[FindingAsk],
    folder: &str,
    filed: Option<&sy_session::asks::Asks>,
) -> Vec<FindingAsk> {
    let mut mine: Vec<FindingAsk> = project_asks::for_folder(asks, folder).cloned().collect();
    if let Some(f) = filed {
        mine = project_asks::without_filed(
            mine,
            f.asks
                .iter()
                .filter_map(|a| Some((a.id.as_deref()?, a.status.as_str()))),
        );
    }
    mine.sort_by(|a, b| (&a.since, &a.id).cmp(&(&b.since, &b.id)));
    mine
}

/// The finding asks of the project whose baton is `baton`. The whole report is read, so the
/// record closes what cleared anywhere.
pub fn for_baton(
    root: &Path,
    report: &[ProjectCheck],
    record: Option<&Path>,
    baton: &str,
) -> Vec<FindingAsk> {
    let (asks, _) = dated(report, record);
    let filed = crate::sessions::asks_of(root, baton);
    mine(&asks, folder_of(baton), filed.as_ref())
}

/// Every project with its findings and asks.
pub fn report(root: &Path, report: Vec<ProjectCheck>, record: Option<&Path>) -> ChecksReport {
    let (asks, closed) = dated(&report, record);
    let projects = report
        .into_iter()
        .map(|p| {
            let filed = p
                .baton
                .as_deref()
                .and_then(|b| crate::sessions::asks_of(root, b));
            ProjectChecks {
                asks: mine(&asks, &p.folder, filed.as_ref()),
                filed,
                project: p,
            }
        })
        .collect();
    ChecksReport { projects, closed }
}

/// The folder a baton's project is: the baton's own folder.
pub fn folder_of(baton: &str) -> &str {
    baton.rsplit_once('/').map_or("", |(d, _)| d)
}

#[cfg(test)]
#[path = "project_checks_tests.rs"]
mod tests;
