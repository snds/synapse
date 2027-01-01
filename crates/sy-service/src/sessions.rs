//! Where a project's work is happening, for Projects (plan 13, W0). Read-only.
//!
//! - **The tracker that leads (§4.1, P12):** Linear when the Open Agent Engine (OAE) has a working
//!   lane for the project's context profile; otherwise the tracker tied to the project's repo; the
//!   simple checklist when there's neither. Read from the workspace's lane index
//!   (`06-context/open-engine/README.md`) and the project's connections, never assumed.
//! - **Work in each checkout:** `sy_session::check` on every local checkout the project names, so
//!   collisions show beside the baton.

use std::path::Path;

use serde::Serialize;

use crate::project::{self, Connection};

/// The lane index, relative to the workspace root.
pub const LANES: &str = "06-context/open-engine/README.md";

/// The tracker a project's work list comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Tracker {
    /// `linear`, `github`, `jira`, `gitlab`, `bitbucket` or `checklist`.
    pub kind: String,
    /// What to call it: a repo, a Linear workspace, or "Checklist".
    pub label: String,
    pub url: Option<String>,
    /// Why this one leads, in a sentence.
    pub why: String,
    /// OAE setup to finish, when the project's lane exists but isn't working yet.
    pub unfinished: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ProjectWork {
    pub tracker: Tracker,
    /// One report per repository the project's checkouts are in.
    pub reports: Vec<sy_session::SessionReport>,
    /// Sessions registered in those repositories (W1), newest first.
    pub sessions: Vec<SessionRow>,
    /// What happened to them lately: begins, claims, pauses, releases. Newest first.
    pub events: Vec<sy_session::registry::Event>,
    /// The checklist, when it's the work list (W2). A GitHub list is read only when asked
    /// (`project_worklist`), like tickets.
    pub work: Option<sy_session::work::WorkList>,
    /// Whether the baton has the next-items view's markers.
    pub has_view: bool,
    /// The project's open questions (plan 14), when it has an asks file.
    pub asks: Option<sy_session::asks::Asks>,
    /// Harness runs for this project that wait on a person's decision (plan 14 §12.3).
    pub runs: Vec<RunAsk>,
    /// Findings only the project's owner can settle, as asks (L3.9): worked out from the checks,
    /// never written into the asks file, gone once the finding clears.
    pub checks: Vec<sy_plan::project_asks::FindingAsk>,
    /// The checklist and its open asks as one list, in working order (plan 14 §12.4), when the
    /// checklist is the work list.
    pub order: Option<Vec<sy_session::order::OrderEntry>>,
    /// Whether the baton has the open-asks view's markers.
    pub has_asks_view: bool,
    /// Where a decide answer's row goes, when the project names a decision log.
    pub decisions: Option<DecisionLog>,
    /// Checkouts that couldn't be read, with the reason.
    pub unread: Vec<String>,
}

/// A registered session as Projects shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SessionRow {
    pub session: sy_session::registry::Session,
    /// `active`, `quiet`, `lost` or `ended`.
    pub state: String,
    pub claims: Vec<sy_session::registry::Claim>,
    pub score: sy_session::score::Score,
    pub paused: Vec<sy_session::registry::Paused>,
}

/// A reference's doc, for the sheet that opens it in place (plan 14 §12.5, A6.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct RefDoc {
    /// `workspace` or `checkout`.
    pub place: String,
    /// Its path: in the workspace, or in the checkout.
    pub file: String,
    /// The checkout's folder, for `checkout`.
    pub dir: Option<String>,
    pub text: String,
    pub anchor: Option<String>,
    /// The anchor's line, from 1; none when there's no anchor or it isn't in the doc.
    #[ts(type = "number | null")]
    pub line: Option<usize>,
}

/// The doc a project's ask refers to: found beside the asks file, in the workspace or in one of the
/// project's checkouts, never outside them. A web link isn't a doc here; it opens in the browser.
pub fn ref_doc(root: &Path, baton: &str, reference: &str) -> Result<RefDoc, String> {
    use sy_session::asks;
    if asks::is_web(reference) {
        return Err(format!(
            "{reference} is a web link; it opens in the browser"
        ));
    }
    let (file, anchor) = asks::split_ref(reference);
    let from = asks::asks_path(baton);
    let own = from.rsplit('/').next().unwrap_or(asks::ASKS).to_owned();
    let file = if file.is_empty() { own.as_str() } else { file };
    let checkouts = sy_session::home::project_checkouts(root, baton);
    let found = sy_session::home::find_ref(root, &from, &checkouts, file)
        .ok_or_else(|| format!("{file} isn't in the workspace or the project's repository"))?;
    let text = sy_session::home::read_found(root, &found)
        .ok_or_else(|| format!("{file} can't be read as text"))?;
    Ok(RefDoc {
        line: anchor.and_then(|a| asks::anchor_line(&text, a)),
        place: found.place,
        file: found.file,
        dir: found.dir.map(|d| d.display().to_string()),
        text,
        anchor: anchor.map(str::to_owned),
    })
}

/// A harness run that waits on a person, as its project shows it: a decide ask, read from the run
/// record and never copied into the asks file (plan 14 Q7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct RunAsk {
    pub run: String,
    pub harness: String,
    pub task: String,
    /// The criteria waiting on you.
    pub criteria: Vec<String>,
    /// The work-list item the run was for, which it holds up.
    pub item: Option<String>,
    /// When its latest attempt was gated.
    pub at: String,
    #[ts(type = "number | null")]
    pub age_days: Option<i64>,
}

/// The harness runs recorded for this project that wait on a person.
pub fn run_asks(root: &Path, baton: &str) -> Vec<RunAsk> {
    let Some(dir) = sy_index::Index::default_path(root).map(|p| p.with_extension("runs")) else {
        return Vec::new();
    };
    let today = chrono::Local::now().date_naive();
    sy_harness::gate::Runs::at(&dir)
        .list()
        .into_iter()
        .filter(|r| r.project.as_deref() == Some(baton))
        .filter_map(|r| {
            let criteria = r.waiting_on_person();
            if criteria.is_empty() {
                return None;
            }
            let at = r
                .attempts
                .last()
                .and_then(|a| a.verdict["at"].as_str())
                .unwrap_or("")
                .to_owned();
            let age_days = chrono::DateTime::parse_from_rfc3339(&at)
                .ok()
                .map(|d| (today - d.date_naive()).num_days());
            Some(RunAsk {
                run: r.run,
                harness: r.harness,
                task: r.task,
                criteria,
                item: r.item,
                at,
                age_days,
            })
        })
        .collect()
}

/// The sessions still running, and what they hold, for the checklist's collision marks.
fn live(rows: &[SessionRow]) -> Vec<sy_session::order::Live> {
    let held = |r: &SessionRow, kind: &str| {
        r.claims
            .iter()
            .filter(|c| c.kind == kind)
            .flat_map(|c| c.values.clone())
            .collect()
    };
    rows.iter()
        .filter(|r| matches!(r.state.as_str(), "active" | "quiet"))
        .map(|r| sy_session::order::Live {
            session: r.session.id.clone(),
            label: r
                .session
                .branch
                .clone()
                .unwrap_or_else(|| r.session.agent.clone()),
            item: r.session.item.clone(),
            items: held(r, "item"),
            paths: held(r, "paths"),
        })
        .collect()
}

/// How many recent events Projects shows.
const EVENTS: usize = 20;

/// The project's tracker and the work in its checkouts.
pub fn work(root: &Path, baton: &str) -> Result<ProjectWork, String> {
    work_with(root, baton, Vec::new())
}

/// [`work`], with the project's finding asks (L3.9) in its checklist's working order: each blocks
/// nothing, so it goes at the end, oldest first.
pub fn work_with(
    root: &Path,
    baton: &str,
    checks: Vec<sy_plan::project_asks::FindingAsk>,
) -> Result<ProjectWork, String> {
    let links = project::connections(root, baton)?;
    let text = std::fs::read_to_string(root.join(baton)).unwrap_or_default();
    let profile = project::persona_of(&text).map(|(p, _)| p);
    let tracker = tracker(root, profile.as_deref(), &links);
    let mut reports: Vec<sy_session::SessionReport> = Vec::new();
    let mut unread = Vec::new();
    for c in links.iter().filter(|c| c.kind == "checkout") {
        let Some(dir) = &c.path else { continue };
        match sy_session::check(Path::new(dir), &sy_session::Options::default()) {
            Ok(r) if reports.iter().any(|x| x.repo == r.repo) => {}
            Ok(r) => reports.push(r),
            Err(e) => unread.push(format!("{dir}: {e}")),
        }
    }
    let (sessions, events) = registered(&reports);
    let work = (tracker.kind == "checklist").then(|| checklist(root, baton));
    let has_view = text.contains(&format!("<!-- sy:view {} -->", sy_session::work::NEXT_VIEW));
    let asks = asks_of(root, baton);
    let decisions = asks
        .as_ref()
        .and_then(|a| decision_log(root, baton, a, &links));
    let runs = run_asks(root, baton);
    let order = work.as_ref().map(|w| {
        let mut pending = asks
            .as_ref()
            .map(sy_session::order::pending)
            .unwrap_or_default();
        pending.extend(runs.iter().map(|r| sy_session::order::Pending {
            kind: "run".into(),
            id: r.run.clone(),
            blocks: r.item.iter().cloned().collect(),
            goal: None,
            age_days: r.age_days,
        }));
        pending.extend(checks.iter().map(|c| sy_session::order::Pending {
            kind: "check".into(),
            id: c.id.clone(),
            blocks: Vec::new(),
            goal: None,
            age_days: c.age_days,
        }));
        sy_session::order::working_order(w, &pending, &live(&sessions))
    });
    Ok(ProjectWork {
        tracker,
        reports,
        sessions,
        events,
        work,
        has_view,
        asks,
        runs,
        checks,
        order,
        has_asks_view: text.contains(&format!("<!-- sy:view {} -->", sy_session::asks::ASKS_VIEW)),
        decisions,
        unread,
    })
}

/// Where a decide answer's row goes (plan 14 §4.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DecisionLog {
    /// `workspace`: the row is written with the answer, in one proposal. `checkout`: the log is in
    /// the project's repository, so the row is drafted for a branch and pull request there.
    pub place: String,
    /// The log's path: in the workspace, or in the checkout.
    pub file: String,
    /// The checkout's folder, for `checkout`.
    pub dir: Option<String>,
}

/// A decide answer's row, with the number reserved for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct DecisionDraft {
    pub id: String,
    pub row: String,
    pub log: DecisionLog,
}

/// Today, for dating asks and answers.
fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// The project's asks file, read and checked against its checklist, or none when it has none.
pub fn asks_of(root: &Path, baton: &str) -> Option<sy_session::asks::Asks> {
    use sy_session::asks;
    let text = asks::read(root, baton)
        .ok()
        .filter(|t| !t.trim().is_empty())?;
    let mut a = asks::parse(&text, &asks::asks_path(baton), &today());
    let more = asks::check_all(&a, root, baton);
    a.problems.extend(more);
    Some(a)
}

/// The decision log the asks file names, else `decisions.md` beside the baton when there is one.
pub fn decision_log(
    root: &Path,
    baton: &str,
    asks: &sy_session::asks::Asks,
    links: &[Connection],
) -> Option<DecisionLog> {
    match asks.decisions.as_deref() {
        Some(named) => match named.strip_prefix("checkout:") {
            Some(rel) => links
                .iter()
                .find(|c| c.kind == "checkout" && c.path.is_some())
                .map(|c| DecisionLog {
                    place: "checkout".into(),
                    file: rel.trim_start_matches('/').to_owned(),
                    dir: c.path.clone(),
                }),
            None => Some(DecisionLog {
                place: "workspace".into(),
                file: named.to_owned(),
                dir: None,
            }),
        },
        None => {
            let beside = match baton.rsplit_once('/') {
                Some((dir, _)) => format!("{dir}/decisions.md"),
                None => "decisions.md".to_owned(),
            };
            root.join(&beside).is_file().then_some(DecisionLog {
                place: "workspace".into(),
                file: beside,
                dir: None,
            })
        }
    }
}

/// A person answers an ask in the app: the app is that person, so the answer is theirs (`by` is the
/// ask's own `who`, `via` is `app`). A decide answer reserves the log's next number and adds its
/// row: in the same proposal when the log is in the workspace, else as a draft for the repository.
pub fn answer(
    root: &Path,
    baton: &str,
    id: &str,
    words: &str,
    via: &str,
) -> Result<(sy_write::Proposal, Option<DecisionDraft>), String> {
    let store = sy_session::registry::Store::default_dir()
        .map(sy_session::registry::Store::at)
        .ok_or_else(|| "no data folder on this system".to_owned())?;
    answer_via(&store, root, baton, id, words, via)
}

/// `answer`, reserving the number in this registry.
pub fn answer_in(
    store: &sy_session::registry::Store,
    root: &Path,
    baton: &str,
    id: &str,
    words: &str,
) -> Result<(sy_write::Proposal, Option<DecisionDraft>), String> {
    answer_via(store, root, baton, id, words, "app")
}

/// `answer_in`, saying how the words arrived: `app`, or `github` when they were read from the
/// ask's copy (plan 14 §6) and recorded with a click.
pub fn answer_via(
    store: &sy_session::registry::Store,
    root: &Path,
    baton: &str,
    id: &str,
    words: &str,
    via: &str,
) -> Result<(sy_write::Proposal, Option<DecisionDraft>), String> {
    use sy_session::asks;
    if !matches!(via, "app" | "github") {
        return Err(format!(
            "an answer arrives through the app or its GitHub copy, not {via}"
        ));
    }
    let text = asks::read(root, baton)?;
    let day = today();
    let list = asks::parse(&text, &asks::asks_path(baton), &day);
    let ask = list
        .get(id)
        .ok_or_else(|| format!("{id} isn't an ask in {}", list.from))?;
    let who = ask
        .who
        .clone()
        .ok_or_else(|| format!("{id} names no one to answer it"))?;
    let a = asks::Answer {
        words: words.to_owned(),
        by: who,
        via: via.into(),
    };
    let rel = asks::asks_path(baton);
    let links = project::connections(root, baton).unwrap_or_default();
    let log = (ask.kind == "decide")
        .then(|| decision_log(root, baton, &list, &links))
        .flatten();
    let Some(log) = log else {
        return Ok((asks::propose_answer(root, baton, id, &a, &day)?, None));
    };
    // The number, held for this answer (plan 13's reserve_id), from the log's own repository.
    let dir = match &log.dir {
        Some(d) => std::path::PathBuf::from(d),
        None => root.to_path_buf(),
    };
    let file_in_repo = if log.place == "workspace" {
        let top = sy_session::registry::locate(&dir)?.1;
        let top = std::fs::canonicalize(&top).unwrap_or_else(|_| top.into());
        let abs = std::fs::canonicalize(root.join(&log.file))
            .map_err(|e| format!("{}: {e}", log.file))?;
        abs.strip_prefix(&top)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| log.file.clone())
    } else {
        log.file.clone()
    };
    let number = sy_session::registry::reserve(store, &dir, &file_in_repo, "D", None)?;
    let row = asks::decision_row(&number, ask, &a, &day);
    let after = asks::answer_as(&text, id, &a, Some(&number), &day)?;
    let mut changes = vec![sy_write::Change::new(
        &rel,
        text.clone().into_bytes(),
        after.into_bytes(),
    )];
    if log.place == "workspace" {
        let path = sy_write::proposal::inside(root, &log.file).map_err(|e| e.to_string())?;
        let before = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", log.file))?;
        let with = asks::append_row(&before, &row)?;
        changes.push(sy_write::Change::new(
            &log.file,
            before.into_bytes(),
            with.into_bytes(),
        ));
    }
    let title = if log.place == "workspace" {
        format!("Answer {id} and record {number} in {}", log.file)
    } else {
        format!("Answer {id} in {rel}")
    };
    Ok((
        sy_write::Proposal {
            title,
            why: format!(
                "answered by {} {}, quoted word for word; a decision becomes {number} \
                 (plan 14 §4.1)",
                a.by,
                if via == "github" {
                    "on the ask's GitHub copy"
                } else {
                    "in the app"
                }
            ),
            changes,
        },
        Some(DecisionDraft {
            id: number,
            row,
            log,
        }),
    ))
}

/// A person drops an ask in the app, with a reason.
pub fn drop_ask(
    root: &Path,
    baton: &str,
    id: &str,
    reason: &str,
) -> Result<sy_write::Proposal, String> {
    use sy_session::asks;
    let text = asks::read(root, baton)?;
    let day = today();
    let list = asks::parse(&text, &asks::asks_path(baton), &day);
    let who = list
        .get(id)
        .and_then(|a| a.who.clone())
        .ok_or_else(|| format!("{id} isn't an ask with someone to answer it"))?;
    asks::propose_drop(root, baton, id, reason, &who, &day)
}

/// The project's open asks copied to GitHub (plan 14 §6, A3), and a proposal linking each copy.
/// This publishes the questions there, so it runs only on a person's click.
pub fn asks_copy(
    root: &Path,
    baton: &str,
) -> Result<(Option<sy_write::Proposal>, sy_session::copies::CopyReport), String> {
    use sy_session::copies::{self, Record};
    let path = Record::default_path().ok_or_else(|| "no data folder on this system".to_owned())?;
    let mut record = Record::load(&path);
    let mut gh = copies::gh_cli;
    let made = copies::propose_copies(root, baton, &today(), &mut record, &mut gh);
    // What was made is recorded even if linking failed, so a copy is never made twice.
    record
        .save(&path)
        .map_err(|e| format!("made copies but couldn't record them: {e}"))?;
    made
}

/// What the project's GitHub copies say (plan 14 §6): answers by each ask's who, and notes on
/// the rest. Reads only; each answer is recorded with its own click.
pub fn asks_sync(root: &Path, baton: &str) -> Result<sy_session::copies::SyncReport, String> {
    let text = sy_session::asks::read(root, baton)?;
    let mut gh = sy_session::copies::gh_cli;
    sy_session::copies::sync(
        &text,
        &sy_session::asks::asks_path(baton),
        &today(),
        &mut gh,
    )
}

/// The baton's open-asks view brought up to date, or none when it already is.
pub fn asks_view(root: &Path, baton: &str) -> Result<Option<sy_write::Proposal>, String> {
    sy_session::asks::propose_view(root, baton, &today())
}

/// The project's checklist, empty when it has none yet.
pub fn checklist(root: &Path, baton: &str) -> sy_session::work::WorkList {
    let rel = sy_session::work::checklist_path(baton);
    let text = std::fs::read_to_string(root.join(&rel)).unwrap_or_default();
    sy_session::work::parse(&text, &rel)
}

/// The work list the project's tracker leads with, for the next-items view: the checklist, or a
/// GitHub repository's open issues (through gh, so only when asked).
pub fn list_for(
    root: &Path,
    baton: &str,
    repo: Option<&str>,
) -> Result<sy_session::work::WorkList, String> {
    match repo {
        Some(r) => sy_session::work::github(r),
        None => Ok(checklist(root, baton)),
    }
}

/// The registry's sessions and events for these repositories. An unreadable registry shows none.
fn registered(
    reports: &[sy_session::SessionReport],
) -> (Vec<SessionRow>, Vec<sy_session::registry::Event>) {
    use sy_session::registry::{Store, locate, now};
    let Some(r) = Store::default_dir().and_then(|d| Store::at(d).read().ok()) else {
        return (Vec::new(), Vec::new());
    };
    let keys: Vec<String> = reports
        .iter()
        .filter_map(|x| locate(Path::new(&x.repo)).ok().map(|k| k.0))
        .collect();
    let at = now();
    let mut rows: Vec<SessionRow> = r
        .sessions
        .iter()
        .filter(|s| keys.contains(&s.repo))
        .map(|s| SessionRow {
            state: s.state(at).to_owned(),
            claims: r.claims_of(&s.id).cloned().collect(),
            score: sy_session::score::of_session(s, &r, at, &[]),
            paused: r
                .paused
                .iter()
                .filter(|p| p.session == s.id)
                .cloned()
                .collect(),
            session: s.clone(),
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.session.heartbeat));
    let events = r
        .log
        .iter()
        .rev()
        .filter(|e| keys.contains(&e.repo))
        .take(EVENTS)
        .cloned()
        .collect();
    (rows, events)
}

/// A person puts a session first, or takes that back, from the app (plan 13 §6.3: your word).
pub fn pin(id: &str, on: bool) -> Result<(), String> {
    let dir = sy_session::registry::Store::default_dir()
        .ok_or_else(|| "no data folder on this system".to_owned())?;
    sy_session::registry::pin(&sy_session::registry::Store::at(dir), id, on)
}

/// Linear through a working OAE lane, else the repo's tracker, else the checklist.
pub fn tracker(root: &Path, profile: Option<&str>, links: &[Connection]) -> Tracker {
    let mut unfinished = None;
    if let Some(lane) = profile.and_then(|p| lane_for(root, p)) {
        if lane.working {
            return Tracker {
                kind: "linear".to_owned(),
                label: lane
                    .workspace
                    .clone()
                    .unwrap_or_else(|| "Linear".to_owned()),
                url: lane.workspace,
                why: format!(
                    "The OAE lane `{}` is set up for this project's context profile, so Linear leads.",
                    lane.name
                ),
                unfinished: None,
            };
        }
        unfinished = Some(format!(
            "The OAE lane `{}` isn't finished ({}). Until it is, the repo's tracker leads.",
            lane.name, lane.state
        ));
    }
    // The repo's own host first, then any other tracker the project names.
    let repo_host = links
        .iter()
        .filter(|c| c.kind == "checkout")
        .find_map(|c| c.url.as_deref().and_then(host_kind));
    let order = ["github", "gitlab", "bitbucket", "jira", "linear"];
    let pick = repo_host
        .and_then(|k| links.iter().find(|c| c.kind == k))
        .or_else(|| {
            order
                .iter()
                .find_map(|k| links.iter().find(|c| c.kind == *k))
        });
    match pick {
        Some(c) => Tracker {
            kind: c.kind.clone(),
            label: c.label.clone(),
            url: c.url.clone(),
            why: if c.kind == "github" {
                format!(
                    "No working OAE lane, so the repo's tracker leads: {}'s issues are the work list.",
                    c.label
                )
            } else {
                format!(
                    "No working OAE lane, so the tracker the project names leads: {}.",
                    c.label
                )
            },
            unfinished,
        },
        None => Tracker {
            kind: "checklist".to_owned(),
            label: "Checklist".to_owned(),
            url: None,
            why: "The project names no tracker, so Synapse's simple checklist is the work list."
                .to_owned(),
            unfinished,
        },
    }
}

fn host_kind(url: &str) -> Option<&'static str> {
    ["github", "gitlab", "bitbucket"]
        .into_iter()
        .find(|h| url.contains(&format!("{h}.com")) || url.contains(&format!("{h}.org")))
}

struct Lane {
    name: String,
    working: bool,
    /// The lane config's `status`, or why it couldn't be read.
    state: String,
    workspace: Option<String>,
}

/// The lane whose context profile is `profile`, from the lane index's table and its config.
fn lane_for(root: &Path, profile: &str) -> Option<Lane> {
    let index = std::fs::read_to_string(root.join(LANES)).ok()?;
    let mut cols: Option<(usize, usize, usize)> = None;
    for line in index.lines() {
        let Some(row) = line.trim().strip_prefix('|') else {
            continue;
        };
        let cells: Vec<String> = row
            .split('|')
            .map(|c| c.trim().trim_matches('`').to_owned())
            .collect();
        let Some((lane_at, config_at, profile_at)) = cols else {
            let at = |name: &str| cells.iter().position(|c| c.eq_ignore_ascii_case(name));
            if let (Some(l), Some(c), Some(p)) = (at("Lane"), at("Config"), at("Profile")) {
                cols = Some((l, c, p));
            }
            continue;
        };
        if cells.get(profile_at).map(String::as_str) != Some(profile) {
            continue;
        }
        let name = cells.get(lane_at)?.clone();
        let config = cells.get(config_at)?;
        // `[personal.md](personal.md)` beside the index, or a path from the workspace root.
        let rel = match (config.find("]("), config.rfind(')')) {
            (Some(a), Some(b)) if b > a => format!("06-context/open-engine/{}", &config[a + 2..b]),
            _ => config.clone(),
        };
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else {
            return Some(Lane {
                name,
                working: false,
                state: format!("its config, {rel}, isn't on this device"),
                workspace: None,
            });
        };
        let status = frontmatter(&text, "status").unwrap_or_else(|| "no status".to_owned());
        let workspace = text
            .lines()
            .find(|l| l.trim_start().starts_with("| Workspace"))
            .and_then(|l| {
                let at = l.find("https://linear.app/")?;
                let end = l[at..]
                    .find(['>', ')', ' ', '|'])
                    .map_or(l.len(), |e| at + e);
                Some(l[at..end].to_owned())
            });
        return Some(Lane {
            name,
            working: status == "operational",
            state: format!("status: {status}"),
            workspace,
        });
    }
    None
}

fn frontmatter(text: &str, key: &str) -> Option<String> {
    let body = text.strip_prefix("---\n")?;
    let end = body.find("\n---")?;
    body[..end].lines().find_map(|l| {
        let v = l.strip_prefix(key)?.strip_prefix(':')?;
        Some(v.trim().trim_matches(['"', '\'']).to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(kind: &str, label: &str, url: Option<&str>) -> Connection {
        Connection {
            kind: kind.to_owned(),
            label: label.to_owned(),
            url: url.map(str::to_owned),
            repo: None,
            path: None,
        }
    }

    const INDEX: &str = "# Lanes\n\n| Lane | Config | Tracked | Profile | Movement-only |\n|---|---|---|---|---|\n| `personal` | [personal.md](personal.md) | yes | `personal-solo` | no |\n| `work` | `07-projects/x/open-engine.local.md` | no | `employer-engineering` | yes |\n";

    fn workspace(status: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("06-context/open-engine");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("README.md"), INDEX).unwrap();
        std::fs::write(
            dir.join("personal.md"),
            format!("---\nstatus: {status}\n---\n\n| Field | Value |\n|---|---|\n| Workspace | `snds` — <https://linear.app/snds/> |\n"),
        )
        .unwrap();
        d
    }

    #[test]
    fn a_working_lane_for_the_profile_makes_linear_lead() {
        let d = workspace("operational");
        let links = [link(
            "github",
            "acme/widget",
            Some("https://github.com/acme/widget"),
        )];
        let t = tracker(d.path(), Some("personal-solo"), &links);
        assert_eq!(t.kind, "linear");
        assert_eq!(t.url.as_deref(), Some("https://linear.app/snds/"));
        assert!(t.unfinished.is_none());
    }

    #[test]
    fn an_unfinished_lane_falls_back_to_the_repo_and_says_so() {
        let d = workspace("draft");
        let mut checkout = link("checkout", "widget", Some("https://github.com/acme/widget"));
        checkout.path = Some("/nowhere".to_owned());
        let links = [
            link(
                "jira",
                "ABC-1",
                Some("https://acme.atlassian.net/browse/ABC-1"),
            ),
            link(
                "github",
                "acme/widget",
                Some("https://github.com/acme/widget"),
            ),
            checkout,
        ];
        let t = tracker(d.path(), Some("personal-solo"), &links);
        assert_eq!(
            (t.kind.as_str(), t.label.as_str()),
            ("github", "acme/widget")
        );
        assert!(t.unfinished.unwrap().contains("status: draft"));
    }

    #[test]
    fn a_lane_whose_config_is_on_another_device_is_unfinished_here() {
        let d = workspace("operational");
        let t = tracker(d.path(), Some("employer-engineering"), &[]);
        assert_eq!(t.kind, "checklist");
        assert!(t.unfinished.unwrap().contains("isn't on this device"));
    }

    #[test]
    fn no_lane_and_no_tracker_means_the_checklist() {
        let d = tempfile::tempdir().unwrap();
        let t = tracker(d.path(), Some("personal-solo"), &[]);
        assert_eq!(t.kind, "checklist");
        assert!(t.unfinished.is_none());
        let t = tracker(
            d.path(),
            None,
            &[link(
                "linear",
                "SEA-7",
                Some("https://linear.app/snds/issue/SEA-7"),
            )],
        );
        assert_eq!(t.kind, "linear", "a named tracker, without OAE");
    }

    // ------------------------------------------------------------------ asks (plan 14, A2)

    fn git_init(dir: &Path) {
        for args in [
            vec!["init", "-q", "-b", "main"],
            vec!["add", "-A"],
            vec![
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "start",
            ],
        ] {
            let ok = std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(&args)
                .status()
                .unwrap()
                .success();
            assert!(ok, "git {args:?}");
        }
    }

    const LOG: &str = "# Decisions\n\n| ID | Date | Decision | Why | Rejected |\n|---|---|---|---|---|\n| D41 <a name=\"d41\"></a> | 2026-10-01 | Old | Because | — |\n\nAfter the table.\n";

    fn asks_workspace(header: &str) -> (tempfile::TempDir, tempfile::TempDir, String) {
        let ws = tempfile::tempdir().unwrap();
        let p = ws.path().join("07-projects/s");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("SESSION-STATE.md"), "# SESSION-STATE — S\n").unwrap();
        std::fs::write(p.join("decisions.md"), LOG).unwrap();
        std::fs::write(
            p.join("asks.md"),
            format!(
                "# Asks — S\n{header}\n- [ ] Where are updates published? <a name=\"a-up\"></a>\n  <!-- sy:ask id=a-up kind=decide who=sean since=2026-10-18 options=\"a releases repo | a bucket\" rec=\"a releases repo\" -->\n- [ ] Confirm D101 <a name=\"a-c\"></a> <!-- sy:ask id=a-c kind=answer who=sean since=2026-10-18 -->\n"
            ),
        )
        .unwrap();
        git_init(ws.path());
        (
            ws,
            tempfile::tempdir().unwrap(),
            "07-projects/s/SESSION-STATE.md".to_owned(),
        )
    }

    #[test]
    fn a_decide_answer_in_the_app_records_the_answer_and_the_decision_together() {
        let (ws, reg, baton) = asks_workspace("");
        let store = sy_session::registry::Store::at(reg.path());
        let a = asks_of(ws.path(), &baton).unwrap();
        assert_eq!(a.asks.len(), 2);
        let log = decision_log(ws.path(), &baton, &a, &[]).unwrap();
        assert_eq!(
            (log.place.as_str(), log.file.as_str()),
            ("workspace", "07-projects/s/decisions.md")
        );

        let (p, d) = answer_in(
            &store,
            ws.path(),
            &baton,
            "a-up",
            "A releases repo, public.",
        )
        .unwrap();
        let d = d.unwrap();
        assert_eq!(d.id, "D42", "the log's next number, reserved");
        assert_eq!(
            p.changes.len(),
            2,
            "one proposal: the answer and the row, applied whole"
        );
        assert_eq!(
            p.title,
            "Answer a-up and record D42 in 07-projects/s/decisions.md"
        );
        let asks_after = String::from_utf8(p.changes[0].after.clone()).unwrap();
        assert!(asks_after.contains("by=sean via=app"), "{asks_after}");
        assert!(asks_after.contains("decision=D42"));
        let log_after = String::from_utf8(p.changes[1].after.clone()).unwrap();
        let row = log_after.lines().find(|l| l.starts_with("| D42")).unwrap();
        assert!(row.contains("**Decided by sean"), "{row}");
        assert!(row.contains("\"A releases repo, public.\""));
        assert!(
            row.ends_with("| a bucket |"),
            "the option not chosen is rejected: {row}"
        );
        let after_d41 = log_after
            .lines()
            .position(|l| l.starts_with("| D41"))
            .unwrap();
        assert_eq!(
            log_after.lines().nth(after_d41 + 1),
            Some(row),
            "right after the last row"
        );
        assert!(log_after.ends_with("After the table.\n"));

        // The number is held: a second decision gets the next one.
        let (_, d2) = answer_in(&store, ws.path(), &baton, "a-up", "x").unwrap();
        assert_eq!(d2.unwrap().id, "D43");

        // An answer ask is just answered.
        let (p, d) = answer_in(&store, ws.path(), &baton, "a-c", "Confirmed.").unwrap();
        assert!(d.is_none());
        assert_eq!(p.changes.len(), 1);
    }

    #[test]
    fn a_log_in_the_repository_gets_a_drafted_row_not_a_workspace_write() {
        let (ws, reg, baton) =
            asks_workspace("<!-- sy:asks decisions=\"checkout:docs/plan/decisions.md\" -->");
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join("docs/plan")).unwrap();
        std::fs::write(
            repo.path().join("docs/plan/decisions.md"),
            LOG.replace("D41", "D155"),
        )
        .unwrap();
        git_init(repo.path());
        let mut checkout = link("checkout", "repo", None);
        checkout.path = Some(repo.path().to_string_lossy().into_owned());
        let a = asks_of(ws.path(), &baton).unwrap();
        let log = decision_log(ws.path(), &baton, &a, &[checkout]).unwrap();
        assert_eq!(log.place, "checkout");
        assert_eq!(log.file, "docs/plan/decisions.md");
        // answer_in reads the project's own connections, which name no checkout here, so the
        // drafted path is exercised through decision_log and the row itself.
        let store = sy_session::registry::Store::at(reg.path());
        let n = sy_session::registry::reserve(&store, repo.path(), &log.file, "D", None).unwrap();
        assert_eq!(n, "D156");
    }

    #[test]
    fn a_drop_in_the_app_is_the_asks_own_person_with_a_reason() {
        let (ws, _reg, baton) = asks_workspace("");
        let p = drop_ask(ws.path(), &baton, "a-c", "D101 was superseded").unwrap();
        let after = String::from_utf8(p.changes[0].after.clone()).unwrap();
        assert!(after.contains("status=dropped") && after.contains("by=sean"));
        assert!(drop_ask(ws.path(), &baton, "a-none", "x").is_err());
    }

    #[test]
    fn every_workspace_reference_opens_at_its_anchor_or_says_it_is_missing() {
        let ws = tempfile::tempdir().unwrap();
        let dir = ws.path().join("07-projects/26-synapse");
        std::fs::create_dir_all(&dir).unwrap();
        let baton = "07-projects/26-synapse/SESSION-STATE.md";
        std::fs::write(ws.path().join(baton), "# SESSION-STATE — Synapse\n").unwrap();
        std::fs::write(
            dir.join("decisions.md"),
            "# Decisions\n\n| ID |\n|---|\n| D144 <a name=\"d144\"></a> |\n",
        )
        .unwrap();
        std::fs::create_dir_all(ws.path().join("02-shared-references")).unwrap();
        std::fs::write(
            ws.path().join("02-shared-references/rules.md"),
            "# Rules\n\nIntro.\n\n## Plain words\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("asks.md"),
            "# Asks\n\n- [ ] One <a name=\"a-one\"></a>\n",
        )
        .unwrap();

        let d = ref_doc(ws.path(), baton, "decisions.md#d144").unwrap();
        assert_eq!(
            (d.place.as_str(), d.file.as_str()),
            ("workspace", "07-projects/26-synapse/decisions.md")
        );
        assert_eq!(d.line, Some(5));
        let d = ref_doc(
            ws.path(),
            baton,
            "02-shared-references/rules.md#plain-words",
        )
        .unwrap();
        assert_eq!(d.line, Some(5));
        assert_eq!(
            ref_doc(ws.path(), baton, "#a-one").unwrap().line,
            Some(3),
            "the asks file itself"
        );
        // A missing anchor still opens the doc, at the top, with no line: the sheet says so.
        let d = ref_doc(ws.path(), baton, "decisions.md#d999").unwrap();
        assert_eq!((d.anchor.as_deref(), d.line), (Some("d999"), None));
        assert!(d.text.starts_with("# Decisions"));
        // Nothing outside the workspace or the project's checkouts, and no web pages.
        assert!(ref_doc(ws.path(), baton, "gone.md").is_err());
        assert!(ref_doc(ws.path(), baton, "../../../etc/hosts").is_err());
        assert!(ref_doc(ws.path(), baton, "https://example.com/#x").is_err());
    }
}
