//! The local API (D96): how the app, and later the CLI and the agent bridge, talk to the service.
//!
//! - **One JSON message per line,** in JSON-RPC 2.0's shape: requests with an `id`, answers with a
//!   `result` or an `error`, and events (notifications, with no `id`) that the service pushes.
//! - **`hello` comes first,** naming the API version the client speaks. Anything else before it is
//!   refused.
//! - **Methods (version 1):** `hello`, `status`, `overview`, `route`, `subscribe`, `agent_apps`, `region`, and for
//!   proposals (item 5): `proposals`, `proposal`, `apply` (with `commit`, its files are then
//!   committed), `undo`, `dismiss`, `release`.
//! - **Combine through chat (L2.8):** `overlap_combine_start` and `overlap_combine_finish`.
//! - **The adopt gate (L2.4):** `adopt_preview` and `adopt_propose`.
//! - **Provenance and revert (L2.6):** `adopt_provenance` and `adopt_revert`.
//! - **Import through the holding area (L6.9):** `holding_look`, `holding_start`, `holding_list`,
//!   `holding_get`, `holding_overrule`, `holding_layout`, `holding_connect`, `holding_preview`,
//!   `holding_promote`.
//! - **The clean-up scan (L6.10):** `cleanup_scan`, `cleanup_archive`, `cleanup_propose`,
//!   `cleanup_keep`.
//! - **The routing suite in Health (D134, D276):** `routing_test` (the full suite now, directions
//!   too) and `routing_last` ([`crate::routing`]); it also runs nightly, and its gate failures join
//!   `overview`'s issues.
//! - **The Sources place (L2.9):** `sources_*` ([`crate::sources`]): the list, a source's items,
//!   connect, switches, the order, mute, the inbox, drift, overlaps.
//! - **The destructive-tool guard (L1.6):** `guard_ask` (the MCP process, waiting for the
//!   answer), `guard_watch` and `guard_answer` (the app only, by the access registry's `ui` role).
//! - **Events:** `change` (a [`Change`](crate::live::Change)), `status`, `proposal` (a fix is
//!   waiting) and `contested` (a file was set aside), to clients that subscribed.
//! - **For the screens (items 6–11):** `projects`, `skills`, `simulate` (a route with its token
//!   cost), `history` (issue counts per check run) and `impact` (a fact's impact review, and with
//!   a new value, a saved proposal).
//! - **The Library (item 9):** `files` (the tree), `file` (a file to edit, with its issues and its
//!   frontmatter form), `save` (through the writer, with compare and swap and a merge when the
//!   file moved), `frontmatter` (one key's lines changed in the editor's text) and `backlinks`.
//! - **The graph (item 10):** `graph`, typed files and the links and relations between them.
//! - **The lock (item 14):** `lock_state`, `lock`, `unlock` and `activity`. While locked, every
//!   method that shows or changes workspace content is refused, and events go out without their
//!   details.
//! - **You (Sean's UI review, F6):** `profile`, your name and this device's, open while locked as a
//!   lock screen shows them.
//! - **Projects (F9):** `project_timeline`, `project_connections` and `project_work` (the tracker
//!   that leads, what would collide in its checkouts, and its registered sessions, plan 13 W0–W1)
//!   for a baton; `session_pin` puts a session first, a person's word;
//!   `project_worklist` reads a repository's open issues as the work list (W2), through gh, when
//!   asked; `work_add` and `work_view` save a checklist item or the baton's next-items view as a
//!   proposal, with its diff; `project_tickets`
//!   reads a GitHub repository's open issues and pull requests through your own `gh`; and
//!   `resume_launch` starts Claude Code, here or as a cloud session, with a prompt you've read;
//!   `open_url` opens a project's repository or ticket in your browser (http and https only),
//!   or a new chat in Warpcore's app (`warpcore://open/ask?…`).
//!
//! - **Import (Stage 3 item 6):** `imports`, `import_scores` (each write's scorecard), `import_prepare` (a snapshot, inventory, baseline and
//!   pre-pass, in the background), `import_scan` (only with `confirm_tokens`, the expected cost
//!   the screen showed; one at a time), `import_findings`, `import_review`, `import_write`
//!   (into a new folder, then scored) and `import_fixback` (a branch for your review in your own
//!   workspace; nothing for an employer's).
//! - **Import into this workspace (Stage 3 item 11, D99):** `merge_plan` (a snapshot of the source
//!   and the merge, item by item) and `merge_apply` (your choices over its defaults, as one proposal,
//!   saved and applied whole; `undo` puts it back).
//! - **Create (Stage 3 item 9):** `create_plan` (the files a profile makes, and the Create gate on a
//!   trial copy) and `create_write` (into a new folder, then the gate).
//! - **The interview (L6.2):** `interview_next`, `interview_ask`, `interview_said` and
//!   `interview_plan` (the tailored setup from the answers, its files and the gate).
//! - **Research my public work (L6.3):** `research_links`, `research_run`, `research_ask` and
//!   `research_said` (the person's own links, read-only within a budget; findings to keep or reject).
//! - **Skip to a persona or blank (L6.6):** `start_options` (the nine persona cards) and
//!   `start_plan` (a choice made into Create's spec, its files, skeleton and gate).
//! - **Preview and write (L6.7):** `start_fetch` (one catalog item read at its pin, into the
//!   cache), `start_preview` (every file grouped, with origins, licences and fallbacks, and the
//!   gate) and `start_write` (one step into a new folder, then the first commit).
//! - **Fit the copied skills to the person (D291):** `skills_fit` and `skills_fitted`
//!   ([`crate::fits`]).
//! - **The Surface installer (Stage 3 item 12):** `surface_plan` (the writes for one app, to review),
//!   `surface_install` (only the writes you reviewed), `surface_uninstall` and `surface_records`. An `import` event carries each change.
//!
//! - **The Workspace place (Stage L item L3.10):** `workspace_structure`, `workspace_items` and
//!   `workspace_item` ([`crate::workspace`]).
//! - **Pairing (Stage L item L5.13):** `pair_start`, `pair_state`, `pair_confirm`, `pair_cancel`,
//!   `pair_undo` and `devices` ([`crate::pairing`]). Device removal (L5.18): `device_remove`.
//! - **The fallback sign-in page (Stage L item L5.16):** `pair_answer` (a device's sign-in request,
//!   then the words and `pair_confirm` as for pairing) ([`crate::pairing::answer`]).
//!
//! Who may connect is the transport's job ([`crate::server`]): the same user, on this computer.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sy_check::{CheckReport, Issue, Snapshot};
use sy_index::{Coverage, Index, Report};

use crate::conform::Conformance;
use crate::lock::Lock;
use crate::status::Status;
use sy_write::store::{Saved, State, Store};

/// The API version this service speaks.
pub const VERSION: u32 = 1;

/// A request: `{"jsonrpc": "2.0", "id": …, "method": …, "params": …}`.
#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    #[serde(default)]
    pub jsonrpc: String,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

/// A JSON-RPC error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

impl RpcError {
    pub const PARSE: i64 = -32700;
    pub const INVALID: i64 = -32600;
    pub const NO_METHOD: i64 = -32601;
    pub const BAD_PARAMS: i64 = -32602;
    pub const FAILED: i64 = -32000;
    /// Locked: unlock to see or change the workspace.
    pub const LOCKED: i64 = -32001;

    fn new(code: i64, message: impl Into<String>) -> RpcError {
        RpcError {
            code,
            message: message.into(),
        }
    }
}

/// An answer, as one line of JSON.
pub fn answer(id: &Value, result: Result<Value, RpcError>) -> String {
    let body = match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    };
    body.to_string()
}

/// An event, as one line of JSON.
pub fn event(kind: &str, data: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "event", "params": {"kind": kind, "data": data}}).to_string()
}

/// Everything Home and Health need: the index's coverage and the checks' issues (D84).
#[derive(Debug, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Overview {
    pub workspace: String,
    pub report: Report,
    pub coverage: Coverage,
    /// What the built-in checks found, most severe first (one issue system, D84).
    pub issues: Vec<Issue>,
    /// False until the workspace declares a model version; v3 rules are grouped until then (D88).
    pub migrated: bool,
    /// The checks whose issues the engine fixes by itself (round 2, F21).
    pub automatic: Vec<&'static str>,
    /// The checks whose edits no agent is asked to draft, and why.
    pub not_for_agents: BTreeMap<&'static str, &'static str>,
    /// Workspace upkeep (D193): the checks Synapse resolves for the workspace, and how. They
    /// don't count toward Home or the sidebar.
    pub upkeep: BTreeMap<&'static str, &'static str>,
    /// The issues the person left for later, by id, and the day each comes back (`YYYY-MM-DD`).
    pub left: crate::left::Left,
}

/// What the service shares with every connection.
pub struct Shared {
    pub index: Arc<Mutex<Index>>,
    pub status: Mutex<Option<Status>>,
    /// The report of the index's latest update.
    pub last_report: Mutex<Report>,
    /// The checks' latest run, kept by the service's checker, so `overview` answers at once.
    pub checks: Mutex<Option<CheckReport>>,
    /// The router, loaded on the first `route` and dropped when files change.
    pub router: Mutex<Option<sy_route::Router>>,
    /// Saved proposals: the same folder the `sy` CLI uses, beside the index.
    pub store: Option<Store>,
    pub conformance: Mutex<Conformance>,
    pub lock: Mutex<Lock>,
    /// The hash each file had after the Library's last save of it: a file whose latest change was
    /// that save needs no quiet period before the next one.
    pub own_saves: Mutex<std::collections::BTreeMap<String, String>>,
    /// The workspace's tools run from Health, and who hears when one ends.
    pub runs: Arc<crate::runs::Runs>,
    /// Imports from the Import screen (Stage 3 item 6).
    pub imports: Arc<crate::imports::Imports>,
    /// Merges into this workspace (Stage 3 item 11, D99).
    pub merges: Arc<crate::merges::Merges>,
    /// Fixes an agent drafts on your OK (round 2, F22; D114).
    pub fixes: Arc<crate::agentfix::AgentFixes>,
    /// Watch's latest report (Stage 4 item 5): its findings join Health's one issue list.
    pub watch: Mutex<Option<sy_access::watch::Report>>,
    /// Destructive tools' asks, waiting for the app's answer (L1.6, X4).
    pub guard: Arc<crate::guard::Guards>,
    /// The routing suite's latest run, on demand or nightly (D134, D276): its gate failures join
    /// Health's issues.
    pub routing: Arc<crate::routing::Routing>,
    /// The editor guard: what editors changed on their own, and what the person allows.
    pub editors: Mutex<crate::editors::Editors>,
}

impl Shared {
    pub fn new(index: Arc<Mutex<Index>>) -> Shared {
        let shared = Shared {
            index,
            status: Mutex::new(None),
            last_report: Mutex::new(Report::default()),
            checks: Mutex::new(None),
            router: Mutex::new(None),
            store: None,
            conformance: Mutex::new(Conformance::default()),
            lock: Mutex::new(Lock::unavailable()),
            own_saves: Mutex::new(std::collections::BTreeMap::new()),
            runs: Arc::new(crate::runs::Runs::default()),
            imports: Arc::new(crate::imports::Imports::default()),
            merges: Arc::new(crate::merges::Merges::default()),
            fixes: Arc::new(crate::agentfix::AgentFixes::default()),
            watch: Mutex::new(None),
            guard: Arc::default(),
            routing: Arc::default(),
            editors: Mutex::default(),
        };
        // Sealed facts (item 15): the service starts locked, so a store here closes the guard.
        if let Ok(ix) = shared.index.lock() {
            crate::sealed::refresh(ix.root(), None);
        }
        shared
    }

    /// With a lock that has a key provider (item 14).
    pub fn with_lock(mut self, lock: Lock) -> Shared {
        self.lock = Mutex::new(lock);
        self
    }

    /// An event's data as it may go out: without details while locked.
    pub fn event_data(&self, kind: &str, data: Value) -> Value {
        let locked = self.lock.lock().is_ok_and(|l| l.locked());
        if locked && kind != "lock" {
            Value::Null
        } else {
            data
        }
    }

    /// With the guard's asks in `guard` (tests: a short wait, their own registry of the app).
    pub fn with_guard(mut self, guard: crate::guard::Guards) -> Shared {
        self.guard = Arc::new(guard);
        self
    }

    /// With merges kept in `merges` (tests keep them out of the app's data folder).
    pub fn with_merges(mut self, merges: crate::merges::Merges) -> Shared {
        self.merges = Arc::new(merges);
        self
    }

    /// With saved proposals in `store`.
    pub fn with_store(index: Arc<Mutex<Index>>, store: Store) -> Shared {
        // The fix runs are kept beside the proposals, so a restart finds them (D192).
        let runs = store.dir().with_extension("fix-runs");
        let editors = store.dir().with_extension("editors.json");
        Shared {
            editors: Mutex::new(crate::editors::Editors::at(editors)),
            store: Some(store),
            fixes: Arc::new(crate::agentfix::AgentFixes::default().keep_in(runs)),
            ..Shared::new(index)
        }
    }

    /// After the index changes: the router reloads on its next use. The checker replaces the
    /// checks' report when it has run again.
    pub fn changed(&self) {
        if let Ok(mut r) = self.router.lock() {
            *r = None;
        }
    }
}

/// A path quoted for a POSIX shell when it needs it.
fn shell_quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-~".contains(c))
    {
        s.to_owned()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// A status as the API sends it, in answers and events.
/// The access process's folder, where the policy and the audit log live.
fn access_dir() -> Result<std::path::PathBuf, RpcError> {
    sy_access::daemon::data_dir()
        .ok_or_else(|| RpcError::new(RpcError::FAILED, "no data folder for the access process"))
}

/// This machine's hostname, which the policy's devices are matched by.
fn hostname() -> String {
    #[cfg(unix)]
    {
        nix::unistd::gethostname()
            .map(|h| h.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
    #[cfg(not(unix))]
    {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    }
}

/// A Watch finding as one of Health's issues. It names no file: it's about the device. Its fix
/// is yours to run, so it's a decision, never a draft for an agent.
pub fn watch_issue(f: &sy_access::watch::Finding) -> Issue {
    use sy_access::watch::Level;
    Issue {
        check: f.check.clone(),
        severity: match f.level {
            Level::Critical => sy_check::Severity::Critical,
            Level::High => sy_check::Severity::High,
            Level::Medium => sy_check::Severity::Medium,
            Level::Low => sy_check::Severity::Low,
            Level::Info => sy_check::Severity::Info,
        },
        category: if matches!(
            f.check.as_str(),
            "watch.commit-identity" | "watch.gh-account"
        ) {
            "wall-leak"
        } else {
            "other"
        }
        .to_owned(),
        nodes: vec![],
        count: 1,
        line: None,
        summary: f.summary.clone(),
        fix: f.fix.clone(),
        fix_kind: "decide".to_owned(),
    }
}

pub fn status_json(status: Option<&Status>) -> Value {
    match status {
        Some(s) => json!({"level": format!("{:?}", s.level), "words": s.words}),
        None => json!({"level": "Checking", "words": "Checking…"}),
    }
}

/// A saved proposal as the API sends it; `diff` only when asked.
pub fn saved_json(s: &Saved, with_diff: bool) -> Value {
    let files: Vec<&str> = s.changes.iter().map(|c| c.path.as_str()).collect();
    let mut v = json!({"id": s.id, "title": s.title, "why": s.why, "created": s.created,
        "state": s.state, "files": files, "written": s.written});
    // The files it takes away (a retirement or a move, L1.1), so a review names what goes.
    let removes: Vec<&str> = s
        .changes
        .iter()
        .filter(|c| c.removes)
        .map(|c| c.path.as_str())
        .collect();
    if !removes.is_empty() {
        v["removes"] = json!(removes);
    }
    if with_diff {
        v["diff"] = json!(s.proposal().map(|p| p.diff()).unwrap_or_default());
    }
    // The change evaluator's record and the review context it was proposed with (L1.5, SY-04).
    if let Some(r) = &s.record {
        v["record"] = json!(r);
    }
    if let Some(r) = &s.review {
        v["proposed_with"] = json!(r);
    }
    // A course correction's notice, and the correction a directions refresh follows (L3.7).
    if let Some(n) = &s.notice {
        v["notice"] = json!(n);
    }
    if let Some(f) = &s.follows {
        v["follows"] = json!(f);
    }
    // The agent that asked for it, in its own words.
    if let Some(a) = crate::mcp::asked_of(s) {
        v["asked"] = json!(a);
    }
    v
}

/// A parameter that is a list of strings, when it's there.
fn strings(params: &Value, name: &str) -> Option<Vec<String>> {
    params.get(name).and_then(Value::as_array).map(|a| {
        a.iter()
            .filter_map(|c| c.as_str().map(str::to_owned))
            .collect()
    })
}

/// The checks' latest run: the checker's, or a fresh one when it hasn't run yet.
/// Every issue Checks lists: the checks' own, then each tool's latest failed run (item 7), the
/// routing suite's gate failures (D134, D276), and Watch's, about this device's accounts and
/// setup (Stage 4 item 5). Worst first.
pub(crate) fn all_issues(
    shared: &Shared,
    mut issues: Vec<sy_check::Issue>,
) -> Vec<sy_check::Issue> {
    issues.extend(shared.runs.issues());
    issues.extend(shared.routing.issues());
    if let Ok(w) = shared.watch.lock()
        && let Some(r) = w.as_ref()
    {
        issues.extend(r.findings.iter().map(watch_issue));
    }
    issues.sort_by_key(|i| i.severity);
    issues
}

fn latest_checks(shared: &Shared) -> Result<sy_check::CheckReport, RpcError> {
    if let Some(r) = shared.checks.lock().map_err(failed)?.clone() {
        return Ok(r);
    }
    let ix = shared.index.lock().map_err(failed)?;
    sy_check::run(&ix).map_err(failed)
}

/// Every issue of the checks' latest run, by project (L3.6), for the asks (L3.9).
fn project_report(shared: &Shared) -> Result<Vec<sy_check::projects::ProjectCheck>, RpcError> {
    let checks = latest_checks(shared)?;
    let ix = shared.index.lock().map_err(failed)?;
    let snap = sy_check::Snapshot::read(&ix).map_err(failed)?;
    Ok(sy_check::projects::report(
        &snap,
        ix.layout(),
        &checks.issues,
    ))
}

/// Where this device keeps the finding asks' first-seen dates: beside the proposals.
fn asks_record(shared: &Shared) -> Option<std::path::PathBuf> {
    crate::project_checks::record_path(shared.store.as_ref().map(|s| s.dir()))
}

/// The Linear route's refusal (the app isn't signed in, or the call isn't allowed): Warpcore waits it out.
const NOT_ALLOWED: i64 = -32003;

fn failed(e: impl ToString) -> RpcError {
    RpcError::new(RpcError::FAILED, e.to_string())
}

/// One connection's state: whether it has said hello, and whether it wants events.
#[derive(Debug, Default)]
pub struct Session {
    pub greeted: bool,
    pub subscribed: bool,
    /// The connecting process, from the socket (L1.6): only the app's may answer a guard's ask.
    pub peer_pid: Option<i32>,
}

/// Answers one request.
pub fn dispatch(shared: &Shared, session: &mut Session, req: &Request) -> Result<Value, RpcError> {
    if req.jsonrpc != "2.0" {
        return Err(RpcError::new(RpcError::INVALID, "jsonrpc must be \"2.0\""));
    }
    if req.method == "hello" {
        let api = req.params.get("api").and_then(Value::as_u64);
        if api != Some(u64::from(VERSION)) {
            return Err(RpcError::new(
                RpcError::BAD_PARAMS,
                format!("this service speaks API version {VERSION}"),
            ));
        }
        session.greeted = true;
        return Ok(json!({"api": VERSION, "service": env!("CARGO_PKG_VERSION")}));
    }
    if !session.greeted {
        return Err(RpcError::new(RpcError::INVALID, "say hello first"));
    }
    // While locked, only the lock, the status words and who you are (the profile, as a lock
    // screen shows) are open, and the build stamp and quit, so an update can restart the service.
    const OPEN: [&str; 10] = [
        "status",
        "region",
        "profile",
        "subscribe",
        "lock_state",
        "lock",
        "unlock",
        "activity",
        "build",
        "quit",
    ];
    if !OPEN.contains(&req.method.as_str()) && shared.lock.lock().map_err(failed)?.locked() {
        return Err(RpcError::new(
            RpcError::LOCKED,
            "locked: unlock to see or change the workspace",
        ));
    }
    match req.method.as_str() {
        "lock_state" => Ok(shared.lock.lock().map_err(failed)?.state()),
        // Which build this service is (U4): the app compares it with its own after an update and
        // asks an older service to step aside.
        "build" => {
            Ok(json!({"commit": crate::build::COMMIT, "commit_time": crate::build::COMMIT_TIME}))
        }
        // The app is about to restart or install an update: the service exits once it has
        // answered, and starts again from the app (or at login). Not on the window's list.
        "quit" => {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(300));
                std::process::exit(0);
            });
            Ok(json!(true))
        }
        // You, as this device knows you (F6): no account for personal use.
        "profile" => Ok(json!(crate::profile::current())),
        "lock" => {
            let mut lock = shared.lock.lock().map_err(failed)?;
            lock.lock();
            // Sealed facts (item 15): locked, writes can't be checked, so they wait.
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::sealed::refresh(&root, None);
            Ok(lock.state())
        }
        "unlock" => {
            let mut lock = shared.lock.lock().map_err(failed)?;
            lock.unlock(std::time::Instant::now()).map_err(failed)?;
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::sealed::refresh(&root, lock.key());
            Ok(lock.state())
        }
        "activity" => {
            shared
                .lock
                .lock()
                .map_err(failed)?
                .activity(std::time::Instant::now());
            Ok(json!(true))
        }
        "status" => {
            let status = shared.status.lock().map_err(failed)?;
            Ok(status_json(status.as_ref()))
        }
        "overview" => {
            let ix = shared.index.lock().map_err(failed)?;
            let cached = shared.checks.lock().map_err(failed)?.clone();
            let checks = match cached {
                Some(c) => c,
                None => sy_check::run(&ix).map_err(failed)?,
            };
            let issues = all_issues(shared, checks.issues);
            let overview = Overview {
                workspace: ix.root().display().to_string(),
                report: shared.last_report.lock().map_err(failed)?.clone(),
                coverage: ix.coverage().map_err(failed)?,
                issues,
                migrated: checks.migrated,
                automatic: sy_check::fixes::FIXABLE.to_vec(),
                not_for_agents: crate::agentfix::NOT_FOR_AGENTS.into_iter().collect(),
                upkeep: crate::upkeep::UPKEEP.into_iter().collect(),
                left: crate::left::here(&ix.root().display().to_string()),
            };
            serde_json::to_value(overview).map_err(failed)
        }
        "route" => {
            let request = req
                .params
                .get("request")
                .and_then(Value::as_str)
                .ok_or_else(|| RpcError::new(RpcError::BAD_PARAMS, "route needs a request"))?;
            // Where it was asked and what the app can show: what integrations are chosen by.
            let asking: sy_route::integrations::Asking = serde_json::from_value(req.params.clone())
                .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, format!("route: {e}")))?;
            let (project, caller) = asking.split();
            let mut router = shared.router.lock().map_err(failed)?;
            if router.is_none() {
                let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
                *router = Some(sy_route::Router::load(&root));
            }
            let route = router
                .as_ref()
                .map(|r| r.route_for(request, &project, &caller));
            serde_json::to_value(route).map_err(failed)
        }
        "subscribe" => {
            session.subscribed = true;
            Ok(json!(true))
        }
        // The destructive-tool guard (L1.6): the MCP process asks and waits; only the app watches
        // and answers.
        "guard_ask" => shared.guard.ask(&req.params).map_err(failed),
        "guard_watch" | "guard_answer" => {
            shared.guard.is_app(session.peer_pid).map_err(|e| {
                RpcError::new(RpcError::FAILED, format!("only the app answers: {e}"))
            })?;
            if req.method == "guard_watch" {
                let after = req.params.get("after").and_then(Value::as_u64);
                let wait = req
                    .params
                    .get("wait_s")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                Ok(shared.guard.watch(after, wait))
            } else {
                let n =
                    req.params.get("n").and_then(Value::as_u64).ok_or_else(|| {
                        RpcError::new(RpcError::BAD_PARAMS, "guard_answer needs n")
                    })?;
                let yes = req
                    .params
                    .get("yes")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| RpcError::new(RpcError::BAD_PARAMS, "guard_answer needs yes"))?;
                let plan = req.params.get("plan").and_then(Value::as_str).unwrap_or("");
                let answered = shared.guard.answer(n, yes, plan).map_err(failed)?;
                Ok(json!({"answered": answered}))
            }
        }
        "tools" => {
            let ix = shared.index.lock().map_err(failed)?;
            let snap = Snapshot::read(&ix).map_err(failed)?;
            serde_json::to_value(crate::runs::list(&snap).map_err(failed)?).map_err(failed)
        }
        "tool_jobs" => serde_json::to_value(shared.runs.jobs()).map_err(failed),
        "mcp_servers" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            serde_json::to_value(crate::runs::mcp_servers(&root)).map_err(failed)
        }
        "agent_fix_estimate" => {
            let (checks, paths) = (
                strings(&req.params, "checks"),
                strings(&req.params, "paths"),
            );
            let report = latest_checks(shared)?;
            let est =
                crate::agentfix::estimate(shared, &report, checks.as_deref(), paths.as_deref())
                    .map_err(failed)?;
            serde_json::to_value(est).map_err(failed)
        }
        "agent_fix" => {
            let (checks, paths) = (
                strings(&req.params, "checks"),
                strings(&req.params, "paths"),
            );
            let tokens = req
                .params
                .get("confirm_tokens")
                .and_then(Value::as_u64)
                .ok_or_else(|| {
                    RpcError::new(
                        RpcError::BAD_PARAMS,
                        "agent_fix needs confirm_tokens: the expected cost you showed",
                    )
                })?;
            let budget = req
                .params
                .get("budget_usd")
                .and_then(Value::as_f64)
                .unwrap_or(1.0);
            let total = req.params.get("total_usd").and_then(Value::as_f64);
            // A bulk fix is made and committed when the run ends; others wait for review.
            let apply = req
                .params
                .get("apply")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let report = latest_checks(shared)?;
            let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            let job = shared
                .fixes
                .start(
                    shared,
                    &report,
                    checks.as_deref(),
                    paths.as_deref(),
                    tokens,
                    budget,
                    total,
                    apply,
                    &now,
                )
                .map_err(failed)?;
            serde_json::to_value(job).map_err(failed)
        }
        "agent_fix_jobs" => serde_json::to_value(shared.fixes.jobs()).map_err(failed),
        // D192: stop a run; the files being drafted finish and what's drafted is kept.
        "agent_fix_stop" => Ok(json!({"stopping": shared.fixes.stop(param(&req.params, "id")?)})),
        // "Copy as prompt" (D194): the issue, its file and the rules, for an agent to fix and hand
        // back through the sy-health tool.
        "issue_prompt" => {
            let id = param(&req.params, "id")?;
            let ix = shared.index.lock().map_err(failed)?;
            let cached = shared.checks.lock().map_err(failed)?.clone();
            let checks = match cached {
                Some(c) => c,
                None => sy_check::run(&ix).map_err(failed)?,
            };
            let i = sy_plan::handoff::find(&checks, id)
                .ok_or_else(|| failed(format!("no open issue {id}")))?;
            Ok(json!({"prompt": sy_plan::handoff::prompt(ix.root(), id, i)}))
        }
        // A decision made in the app: an issue as a question with its choices (null when it isn't
        // settled here), then the choice as one proposal to review.
        "issue_question" | "issue_decide" => {
            let id = param(&req.params, "id")?;
            let ix = shared.index.lock().map_err(failed)?;
            let cached = shared.checks.lock().map_err(failed)?.clone();
            let checks = match cached {
                Some(c) => c,
                None => sy_check::run(&ix).map_err(failed)?,
            };
            let i = sy_plan::handoff::find(&checks, id)
                .ok_or_else(|| failed(format!("no open issue {id}")))?;
            if req.method == "issue_question" {
                let q = sy_check::decide::question(&ix, i).map_err(failed)?;
                return serde_json::to_value(q).map_err(failed);
            }
            let archive = sy_harness::steward::archive_dir(ix.layout(), ix.root());
            let now = chrono::Local::now();
            let today = now.format("%Y-%m-%d").to_string();
            let picked = param(&req.params, "choice")?;
            let plan = sy_check::decide::decide(&ix, i, picked, &archive, &today)
                .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e))?;
            drop(ix);
            let store = shared
                .store
                .as_ref()
                .ok_or_else(|| failed("this service keeps no proposals"))?;
            let created = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            let saved = store.save(&plan, &created).map_err(failed)?;
            Ok(json!({"proposal": saved_json(&saved, true)}))
        }
        // "Leave it for now": these issues stay out of Checks until `until`, or come back (null).
        "issue_leave" => {
            let ids = strings(&req.params, "ids").unwrap_or_default();
            let until = match req.params.get("until") {
                None | Some(Value::Null) => None,
                Some(d) => Some(
                    d.as_str()
                        .and_then(|d| d.parse::<chrono::NaiveDate>().ok())
                        .ok_or_else(|| {
                            RpcError::new(RpcError::BAD_PARAMS, "until is a day, as 2027-02-01")
                        })?,
                ),
            };
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let dir = crate::settings::data_dir().ok_or_else(|| failed("no home folder"))?;
            let today = chrono::Local::now().date_naive();
            let left = crate::left::set(&dir, &root.display().to_string(), &ids, until, today)
                .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e))?;
            Ok(json!({"left": left}))
        }
        "imports" => serde_json::to_value(shared.imports.list()).map_err(failed),
        "import_scores" => serde_json::to_value(shared.imports.scores()).map_err(failed),
        "import_prepare" => {
            let source = param(&req.params, "source")?;
            let info = shared
                .imports
                .prepare(std::path::Path::new(source))
                .map_err(failed)?;
            serde_json::to_value(info).map_err(failed)
        }
        "import_scan" => {
            let id = param(&req.params, "id")?;
            let tokens = req
                .params
                .get("confirm_tokens")
                .and_then(Value::as_u64)
                .ok_or_else(|| {
                    RpcError::new(
                        RpcError::BAD_PARAMS,
                        "import_scan needs confirm_tokens: the expected cost you showed",
                    )
                })?;
            let budget = req
                .params
                .get("budget_usd")
                .and_then(Value::as_f64)
                .unwrap_or(10.0);
            let total = req.params.get("total_usd").and_then(Value::as_f64);
            let info = shared
                .imports
                .scan(id, tokens, budget, total)
                .map_err(failed)?;
            serde_json::to_value(info).map_err(failed)
        }
        "import_findings" => shared
            .imports
            .findings(param(&req.params, "id")?)
            .map_err(failed),
        "import_review" => {
            let id = param(&req.params, "id")?;
            let finding = param(&req.params, "finding")?;
            let decision = param(&req.params, "decision")?;
            let note = req.params.get("note").and_then(Value::as_str);
            let r = shared
                .imports
                .decide(id, finding, decision, note)
                .map_err(failed)?;
            serde_json::to_value(r).map_err(failed)
        }
        "merge_plan" => {
            let source = param(&req.params, "source")?;
            let target = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let (id, plan) = shared
                .merges
                .plan(std::path::Path::new(source), &target)
                .map_err(failed)?;
            Ok(json!({"id": id, "plan": plan}))
        }
        "merge_apply" => {
            let id = param(&req.params, "id")?;
            let choices: std::collections::BTreeMap<String, sy_plan::merge::Action> =
                match req.params.get("choices") {
                    None | Some(Value::Null) => Default::default(),
                    Some(v) => serde_json::from_value(v.clone()).map_err(|e| {
                        RpcError::new(RpcError::BAD_PARAMS, format!("choices: {e}"))
                    })?,
                };
            let proposal = shared.merges.proposal(id, &choices).map_err(failed)?;
            let store = shared
                .store
                .as_ref()
                .ok_or_else(|| failed("this service keeps no proposals"))?;
            let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            let saved = store.save(&proposal, &now).map_err(failed)?;
            // Applied whole, as any proposal is, so undo puts it all back.
            proposals(shared, "apply", &json!({"id": saved.id}))
        }
        "import_fixback" => {
            let id = param(&req.params, "id")?;
            let said = req
                .params
                .get("owner")
                .and_then(Value::as_str)
                .and_then(sy_plan::fixback::Owner::parse);
            let info = shared.imports.fix_back(id, said).map_err(failed)?;
            serde_json::to_value(info).map_err(failed)
        }
        "import_write" => {
            let id = param(&req.params, "id")?;
            let dest = param(&req.params, "dest")?;
            let info = shared
                .imports
                .write(id, std::path::Path::new(dest))
                .map_err(failed)?;
            serde_json::to_value(info).map_err(failed)
        }
        "tool_run" => {
            let tool = param(&req.params, "tool")?;
            let run = param(&req.params, "run")?;
            let allow_write = req
                .params
                .get("allow_write")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let snap = {
                let ix = shared.index.lock().map_err(failed)?;
                Snapshot::read(&ix).map_err(failed)?
            };
            let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            let job = crate::runs::start(&shared.runs, &snap, tool, run, allow_write, &now)
                .map_err(failed)?;
            Ok(crate::runs::job_json(&job))
        }
        "region" => {
            let setting = crate::settings::Settings::load()
                .ok()
                .and_then(|s| s.region);
            serde_json::to_value(crate::region::effective(setting.as_deref())).map_err(failed)
        }
        "harnesses" => harnesses(shared),
        "harness_catalog" => harness_catalog(shared, chrono::Utc::now()),
        "harness_graph" => harness_graph(shared, param(&req.params, "id")?),
        // The last-run view (L4.4, SY-42): the harness's runs from the hub's gate events.
        "harness_last_run" => harness_last_run(
            shared,
            param(&req.params, "id")?,
            req.params.get("run").and_then(Value::as_str),
        ),
        "harness_trust_tool" => {
            // A person trusts a workspace tool to decide the checks it implements (D140, D143), or
            // withdraws that trust (`revoke`).
            let (root, layout) = {
                let ix = shared.index.lock().map_err(failed)?;
                (ix.root().to_path_buf(), ix.layout().clone())
            };
            let runs = harness_runs(&root)?;
            if req.params.get("revoke").and_then(Value::as_bool) == Some(true) {
                // Withdrawing only sends its checks back to a person (D144).
                let n = sy_harness::gate::revoke_tool(&runs, param(&req.params, "tool")?)
                    .map_err(failed)?;
                return Ok(json!({"trusted": false, "revoked": n}));
            }
            let ws = sy_harness::Workspace::open(&root, layout).map_err(failed)?;
            let hash = sy_harness::gate::trust_tool(&ws, &runs, param(&req.params, "tool")?)
                .map_err(failed)?;
            Ok(json!({"trusted": true, "hash": hash}))
        }
        "harness_intent" => {
            // The intent gate: replays each merged workspace tool against its lock and trusts the
            // ones that hold. It can't trust an unmerged edit, so the window may ask for it.
            let (root, layout) = {
                let ix = shared.index.lock().map_err(failed)?;
                (ix.root().to_path_buf(), ix.layout().clone())
            };
            let runs = harness_runs(&root)?;
            let ws = sy_harness::Workspace::open(&root, layout).map_err(failed)?;
            let found = sy_harness::intent::record(&ws, &runs, true).map_err(failed)?;
            Ok(serde_json::to_value(found).map_err(failed)?)
        }
        "harness_decide" => {
            // A person's decision, taken in the app's review (D140).
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let runs = harness_runs(&root)?;
            let result = param(&req.params, "result")?;
            let at = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            sy_harness::gate::decide(
                &runs,
                param(&req.params, "run")?,
                param(&req.params, "criterion")?,
                result,
                "owner",
                &at,
                req.params.get("note").and_then(Value::as_str),
            )
            .map_err(failed)?;
            Ok(json!({"recorded": true}))
        }
        "projects" => {
            let ix = shared.index.lock().map_err(failed)?;
            serde_json::to_value(crate::views::projects(&ix).map_err(failed)?).map_err(failed)
        }
        "skills" => {
            let ix = shared.index.lock().map_err(failed)?;
            serde_json::to_value(crate::views::skills(&ix).map_err(failed)?).map_err(failed)
        }
        "simulate" => {
            let request = req
                .params
                .get("request")
                .and_then(Value::as_str)
                .ok_or_else(|| RpcError::new(RpcError::BAD_PARAMS, "simulate needs a request"))?;
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let mut router = shared.router.lock().map_err(failed)?;
            let router = router.get_or_insert_with(|| sy_route::Router::load(&root));
            Ok(crate::views::simulate(router, &root, request))
        }
        // Memory as records (pi-desktop teardown, harness research): each record's one line,
        // standing ones first, and what a load within `budget` tokens holds, as the agent gets it.
        "memory" => {
            let budget = req
                .params
                .get("budget")
                .and_then(Value::as_u64)
                .map_or(crate::memory::DEFAULT_BUDGET, |b| b.min(200_000) as usize);
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            serde_json::to_value(crate::memory::view(&root, budget)).map_err(failed)
        }
        "history" => {
            let limit = req
                .params
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(100);
            let ix = shared.index.lock().map_err(failed)?;
            serde_json::to_value(ix.runs(limit.min(1000) as usize).map_err(failed)?).map_err(failed)
        }
        "impact" => impact(shared, &req.params),
        // Course corrections (L3.7, SY-51): each with its notice, its rule and who has read it.
        "corrections" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let records = root.join(sy_model::notice::RECORDS);
            let proposals = match shared.store.as_ref() {
                Some(s) => s.list().map_err(failed)?,
                None => Vec::new(),
            };
            let marks = sy_session::registry::Store::default_dir()
                .map(sy_session::registry::Store::at)
                .and_then(|s| sy_session::seen::marks(&s).ok())
                .unwrap_or_default();
            let view = crate::corrections::log(
                Some(records.as_path()).filter(|d| d.is_dir()),
                &proposals,
                &marks,
            )
            .map_err(failed)?;
            serde_json::to_value(view).map_err(failed)
        }
        // Findings and the weekly digest (L7.2, SY-50 and SY-55): what the scheduled lint keeps.
        "findings" | "digest" => {
            let state = crate::findings::default_path()
                .map(|p| crate::findings::State::load(&p))
                .unwrap_or_default();
            let plan = crate::findings::Plan::current();
            let now = chrono::Local::now().fixed_offset();
            if req.method == "findings" {
                serde_json::to_value(state.view(now, &plan)).map_err(failed)
            } else {
                let waiting = crate::glance::waiting(shared.store.as_ref()).fixes;
                serde_json::to_value(crate::findings::DigestView {
                    week: state.week_now(now, &plan, waiting),
                    digests: state.digests,
                })
                .map_err(failed)
            }
        }
        // Sean's gate overrides and this device's receipts of them (the History place).
        "overrides" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            serde_json::to_value(crate::overrides::list(&root)).map_err(failed)
        }
        "settings" => {
            let setting = crate::settings::Settings::load()
                .ok()
                .and_then(|s| s.region);
            Ok(json!({
                "region": crate::region::effective(setting.as_deref()),
                "region_setting": setting,
                "autostart": crate::autostart::enabled(),
                "lock": shared.lock.lock().map_err(failed)?.state(),
            }))
        }
        "prefs" => {
            // Opening the app counts as a sync starting until the app's own sync exists (D149).
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::prefs::sync_started(&root).map_err(failed)?;
            crate::prefs::load().map_err(failed)
        }
        "prefs_backup_status" | "prefs_backup_now" | "prefs_choose" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            match req.method.as_str() {
                "prefs_backup_status" => crate::prefs::status(&root),
                "prefs_backup_now" => crate::prefs::backup_now(&root),
                _ => {
                    let choice = req
                        .params
                        .get("choice")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let take = req
                        .params
                        .get("take")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    crate::prefs::choose(&root, choice, &take)
                }
            }
            .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e))
        }
        "set_pref" => {
            // One setting in one scope (D149); a null value clears that scope's entry.
            let key = req
                .params
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| RpcError::new(RpcError::BAD_PARAMS, "set_pref needs a key"))?;
            let value = req.params.get("value").cloned().filter(|v| !v.is_null());
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::prefs::set(key, req.params.get("scope"), value, Some(&root))
                .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e))
        }
        "set_region" => {
            // A BCP 47 tag overrides the system's region on this device; null goes back to it.
            let region = req.params.get("region").and_then(Value::as_str);
            if let Some(tag) = region
                && !sy_model::values::is_locale(tag)
            {
                return Err(RpcError::new(
                    RpcError::BAD_PARAMS,
                    format!("{tag} isn't a BCP 47 tag such as en-GB"),
                ));
            }
            crate::settings::set("region", region).map_err(failed)?;
            serde_json::to_value(crate::region::effective(region)).map_err(failed)
        }
        "autostart" => {
            match req.params.get("on").and_then(Value::as_bool) {
                Some(true) => {
                    let exe = std::env::current_exe().map_err(failed)?;
                    crate::autostart::enable(&exe).map_err(failed)?;
                }
                Some(false) => crate::autostart::disable().map_err(failed)?,
                None => {}
            }
            Ok(json!(crate::autostart::enabled()))
        }
        // What one agent app loads when it starts in a folder of the workspace: its own rules
        // files, then each folder's from the root down, with sizes, limits and imports.
        "load_chain" => {
            let surface = req
                .params
                .get("surface")
                .and_then(Value::as_str)
                .ok_or_else(|| RpcError::new(RpcError::BAD_PARAMS, "load_chain needs a surface"))?;
            let folder = req
                .params
                .get("folder")
                .and_then(Value::as_str)
                .unwrap_or(".");
            let catalog = sy_surface::catalog().map_err(failed)?;
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let chain = sy_surface::chain::chain(
                &catalog,
                &sy_surface::Env::here(false),
                surface,
                &root,
                folder,
            )
            .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e))?;
            serde_json::to_value(chain).map_err(failed)
        }
        "agent_apps" => {
            let catalog = sy_surface::catalog().map_err(failed)?;
            let endpoints = req.params.get("endpoints").and_then(Value::as_bool) == Some(true);
            let apps = sy_surface::probe(&catalog, &sy_surface::Env::here(endpoints));
            serde_json::to_value(apps).map_err(failed)
        }
        // Synapse's entries in each agent app's MCP config (Stage 4 item 13): which are in place,
        // and which went missing, were edited, or run a `sy` that isn't there or was rebuilt since
        // it was registered. Read-only; placing
        // them is `sy access surfaces --apply`, run by a person.
        "agent_entries" => {
            use sy_access::surfaces;
            let access = access_dir()?;
            let drift = surfaces::drift(&access);
            let ix = shared.index.lock().map_err(failed)?;
            let workspace = ix.root().display().to_string();
            drop(ix);
            let files: Vec<Value> = surfaces::load_records(&access)
                .into_iter()
                .map(|r| {
                    let entries: Vec<Value> = r
                        .entries
                        .keys()
                        .map(|n| {
                            let how = drift
                                .iter()
                                .find(|d| d.path == r.path && &d.entry == n)
                                .map_or("in place", |d| d.how.as_str());
                            json!({"name": n, "state": how})
                        })
                        .collect();
                    json!({"path": r.path, "apps": r.apps, "entries": entries, "written_at": r.written_at})
                })
                .collect();
            let health = files.iter().any(|f| {
                f["entries"]
                    .as_array()
                    .is_some_and(|e| e.iter().any(|x| x["name"] == "sy-health"))
            });
            // Whole and copy-paste ready: the folder first, `sy` by its full path when it sits
            // beside this service (a build), else from PATH.
            let sy = crate::keeper::sy_beside().map_or_else(
                || "sy".to_owned(),
                |p| shell_quote(&p.display().to_string()),
            );
            let ws = shell_quote(&workspace);
            let command = format!("cd {ws} && {sy} access surfaces --workspace {ws} --apply");
            Ok(json!({
                "files": files,
                "health_placed": health,
                // D197: Synapse keeps its entries in every agent app by itself.
                "keep": crate::keeper::on(),
                // The command a person runs to place or refresh them, with this workspace's Health.
                "command": command,
            }))
        }
        // The hosted surfaces checklist (item 13, D200): vendor connectors and cloud environments,
        // which sign in out of the gateway's reach, each with its reminder date.
        "hosted_surfaces" => {
            use sy_access::hosted;
            let access = access_dir()?;
            let h = hosted::load(&access).map_err(failed)?;
            let policy = sy_access::daemon::load_policy(&access).ok();
            let services = policy
                .as_ref()
                .map(|p| hosted::routed_services(&access, p))
                .unwrap_or_default();
            let today = chrono::Utc::now().date_naive().to_string();
            let items = hosted::checklist(
                policy.as_ref(),
                &h,
                &hosted::load_checks(&access),
                &services,
                hosted::day(&today).unwrap_or_default(),
            );
            Ok(json!({
                "items": items,
                "file": hosted::file(&access).display().to_string(),
                "environments": h.environments.len(),
                "today": today,
            }))
        }
        // A person's check of one item, from the app: today, and for a connector, off or still on.
        "hosted_check" => {
            let access = access_dir()?;
            let key = req
                .params
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| failed("say which item: key"))?;
            let state = req.params.get("state").and_then(Value::as_str);
            let state = match (key.starts_with("connector:"), state) {
                (true, None) => Some("off"),
                (_, s) => s,
            };
            let today = chrono::Utc::now().date_naive().to_string();
            sy_access::hosted::record(&access, key, &today, state).map_err(failed)?;
            Ok(json!({"key": key, "date": today, "state": state}))
        }
        // D197's switch: on, the entries are placed now and kept from then on; off, they stay
        // where they are until "Disconnect all".
        "agent_tools_keep" => {
            let on = req
                .params
                .get("on")
                .and_then(Value::as_bool)
                .ok_or_else(|| failed("say on: true or false"))?;
            crate::settings::set(crate::keeper::KEY, Some(if on { "on" } else { "off" }))
                .map_err(failed)?;
            let mut placed = vec![];
            if on {
                let access = access_dir()?;
                std::fs::create_dir_all(&access).map_err(failed)?;
                let sy = crate::keeper::sy_beside()
                    .ok_or_else(|| failed("no sy beside the app to run the entries"))?;
                let ws = shared.index.lock().map_err(failed)?.root().to_path_buf();
                placed = crate::keeper::keep(
                    &access,
                    &ws,
                    &crate::keeper::targets_for(Some(&access), Some(&ws)),
                    &sy,
                )
                .map_err(failed)?;
            }
            Ok(json!({"keep": on, "placed": placed}))
        }
        // "Disconnect all": every file put back, and the switch off.
        "agent_tools_remove" => {
            let access = access_dir()?;
            crate::settings::set(crate::keeper::KEY, Some("off")).map_err(failed)?;
            let r = sy_access::surfaces::uninstall(&access);
            Ok(
                json!({"restored": r.restored, "entries_removed": r.entries_removed, "deleted": r.deleted,
                      "kept": r.kept.iter().map(|(p, w)| json!({"path": p, "why": w})).collect::<Vec<_>>()}),
            )
        }
        "create_plan" | "create_write" => {
            crate::creates::call(&req.method, &req.params).map_err(failed)
        }
        // The workspaces this device knows, switching the open one, and where a new one goes by
        // default (X16 fixes). Before the Workspace place's `workspace_` methods below.
        "workspaces" | "workspace_open" | "workspace_update" | "workspace_forget"
        | "create_dest" => {
            // What a workspace is used for decides its accounts, so once the access process is
            // set up, only the app may change it.
            if matches!(req.method.as_str(), "workspace_update" | "workspace_forget")
                && sy_access::daemon::Registry::load(&access_dir()?)
                    .map_err(failed)?
                    .helpers
                    .iter()
                    .any(|h| h.role == sy_access::daemon::Role::Ui)
            {
                shared.guard.is_app(session.peer_pid).map_err(|e| {
                    RpcError::new(RpcError::FAILED, format!("only the app changes this: {e}"))
                })?;
            }
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let files = shared.last_report.lock().map_err(failed)?.seen as u64;
            crate::workspaces::api(&req.method, &req.params, &root, Some(files)).map_err(failed)
        }
        // Draft the first few skills from what the person said about their work (X16 fixes): one
        // short run on a small model, through the bridge.
        "skills_draft" | "skills_drafted" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::interviews::skills(crate::bridge::here, &root, &req.method, &req.params)
                .map_err(failed)
        }
        // Fit the copied skills to the person (D291): one short run, through the bridge.
        "skills_fit" | "skills_fitted" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::fits::api(crate::bridge::here, &root, &req.method, &req.params).map_err(failed)
        }
        "start_options" | "start_plan" => {
            crate::creates::start(&req.method, &req.params).map_err(failed)
        }
        // Preview and write (L6.7, SY-87): one item fetched, the grouped preview, the write.
        "start_fetch" | "start_preview" | "start_write" => {
            crate::creates::preview(&req.method, &req.params).map_err(failed)
        }
        "surface_plan" | "surface_install" | "surface_uninstall" | "surface_records" => {
            crate::installs::call(shared, &req.method, &req.params).map_err(failed)
        }
        "proposals" | "proposal" | "apply" | "commit" | "undo" | "dismiss" | "release"
        | "draft_fixes" => proposals(shared, &req.method, &req.params),
        // The growth loop (L7.1, SY-52): each proposal's place in it, and the blocked follow-ups.
        // With `propose`, the follow-ups due now are saved first.
        "growth" => growth(shared, &req.params),
        // "Make this a skill" (L7.3, SY-52): repeated steps from the hub, drafted on request.
        "make_skill" | "make_skill_draft" | "make_skill_later" => {
            make_skill(shared, &req.method, &req.params)
        }
        "graph" => {
            let ix = shared.index.lock().map_err(failed)?;
            let issues = shared
                .checks
                .lock()
                .map_err(failed)?
                .as_ref()
                .map(|c| c.issues.clone())
                .unwrap_or_default();
            serde_json::to_value(crate::views::graph(&ix, &issues).map_err(failed)?).map_err(failed)
        }
        "files" => {
            let ix = shared.index.lock().map_err(failed)?;
            serde_json::to_value(crate::views::entries(&ix).map_err(failed)?).map_err(failed)
        }
        "file" => file(shared, param(&req.params, "path")?),
        // Warpcore's Linear mirror (L8.12): carried to the access process through `sy`.
        m if m.starts_with("linear.") => {
            let run = crate::linear_route::beside()
                .map_err(|r| RpcError::new(RpcError::FAILED, r.message))?;
            crate::linear_route::forward(&m["linear.".len()..], &req.params, &run).map_err(|r| {
                let code = match r.status {
                    400 => RpcError::BAD_PARAMS,
                    404 => RpcError::NO_METHOD,
                    _ => NOT_ALLOWED,
                };
                RpcError::new(code, r.message)
            })
        }
        "save" => save(shared, &req.params),
        "frontmatter" => frontmatter(&req.params),
        // Rename or move a note with every link to it: one saved proposal, with its diff.
        "rename" => {
            let ix = shared.index.lock().map_err(failed)?;
            let plan = sy_check::rename::rename(
                &ix,
                param(&req.params, "path")?,
                param(&req.params, "to")?,
            )
            .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e))?;
            drop(ix);
            let store = shared
                .store
                .as_ref()
                .ok_or_else(|| failed("this service keeps no proposals"))?;
            let created = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            let saved = store.save(&plan.proposal, &created).map_err(failed)?;
            Ok(
                json!({"proposal": saved_json(&saved, true), "links": plan.links, "files": plan.files}),
            )
        }
        // One scaffold for new projects, skills and daily notes: a saved proposal, applied at once
        // by the app. `asks` is what a template still wants to know.
        "scaffold" => scaffold(shared, &req.params),
        "editors" | "editor_diff" | "editor_revert" | "editor_allow" | "editor_allow_end" => {
            editors(shared, &req.method, &req.params)
        }
        "backlinks" => {
            let ix = shared.index.lock().map_err(failed)?;
            let path = param(&req.params, "path")?;
            serde_json::to_value(crate::views::backlinks(&ix, path).map_err(failed)?)
                .map_err(failed)
        }
        // Settings › Connected apps (tray design G4): whether Warpcore is here, found with no config.
        "connected_apps" => Ok(json!({"warpcore": crate::connected::current()})),
        // G14: Settings › About › Remove. The list of what goes, then the removal; the service
        // quits once it has answered, and the app moves itself to the Trash.
        "remove_plan" => Ok(crate::remove::plan()),
        "remove_apply" => {
            let keep = req
                .params
                .get("keep_data")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let done = crate::remove::apply(keep).map_err(failed)?;
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(300));
                std::process::exit(0);
            });
            Ok(done)
        }
        // G13: the glance Warpcore's phone app shows in its Workspace section. Counts only.
        "glance" => Ok(crate::glance::shape(
            &crate::glance::gather(shared),
            chrono::Utc::now().timestamp(),
        )),
        // G10: what upkeep did on its own today, for the tray's quiet line.
        "handled" => {
            let dir = crate::settings::data_dir().ok_or_else(|| failed("no home folder"))?;
            serde_json::to_value(crate::handled::today(&dir, chrono::Local::now())).map_err(failed)
        }
        // Run checks now, from the tray's More menu: a fresh run replaces the cached one.
        "run_checks" => {
            let ix = shared.index.lock().map_err(failed)?;
            let report = sy_check::run(&ix).map_err(failed)?;
            drop(ix);
            let count = report.issues.len();
            *shared.checks.lock().map_err(failed)? = Some(report);
            Ok(json!({"issues": count}))
        }
        // Pause from the tray's More menu: it always ends by itself (board TrayMore).
        "pause_state" => Ok(json!({"until": crate::pause::until()})),
        "pause" => {
            let minutes = req
                .params
                .get("minutes")
                .and_then(Value::as_i64)
                .unwrap_or(60);
            let until = crate::pause::pause(minutes).map_err(failed)?;
            Ok(json!({"until": until}))
        }
        "resume" => {
            crate::pause::resume().map_err(failed)?;
            Ok(json!({"until": null}))
        }
        // Settings › Helper model and the tray's helper row (tray design G6).
        "helper" | "helper_download" | "helper_remove" => match req.method.as_str() {
            "helper" => crate::helper::current(),
            "helper_download" => crate::helper::download(),
            _ => crate::helper::remove(),
        }
        .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e)),
        // Where the workspace's files open on the web, for links that work on a phone (D107).
        "web_base" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            Ok(json!(crate::project::web_base(&root)))
        }
        // A project's past and connections (F9). The index lock is let go before git or gh runs.
        "project_timeline" | "project_connections" | "project_work" | "ask_ref" => {
            let (root, path, title) = {
                let ix = shared.index.lock().map_err(failed)?;
                let path = crate::views::baton(&ix, param(&req.params, "path")?).map_err(failed)?;
                let title = crate::views::projects(&ix)
                    .map_err(failed)?
                    .into_iter()
                    .find(|p| p.path == path)
                    .map(|p| p.title)
                    .unwrap_or_default();
                (ix.root().to_path_buf(), path, title)
            };
            if req.method == "project_timeline" {
                serde_json::to_value(crate::project::past(&root, &path, &title).map_err(failed)?)
                    .map_err(failed)
            } else if req.method == "ask_ref" {
                let r = param(&req.params, "ref")?;
                serde_json::to_value(crate::sessions::ref_doc(&root, &path, r).map_err(failed)?)
                    .map_err(failed)
            } else if req.method == "project_work" {
                // With the findings only its owner can settle, as asks (L3.9).
                let report = project_report(shared)?;
                let record = asks_record(shared);
                let checks =
                    crate::project_checks::for_baton(&root, &report, record.as_deref(), &path);
                serde_json::to_value(
                    crate::sessions::work_with(&root, &path, checks).map_err(failed)?,
                )
                .map_err(failed)
            } else {
                serde_json::to_value(crate::project::connections(&root, &path).map_err(failed)?)
                    .map_err(failed)
            }
        }
        // Every project's checks with its asks beside them (L3.6, L3.9; SY-33). Reads only; the
        // asks' first-seen dates are kept on this device.
        "project_checks" => {
            let report = project_report(shared)?;
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let record = asks_record(shared);
            serde_json::to_value(crate::project_checks::report(
                &root,
                report,
                record.as_deref(),
            ))
            .map_err(failed)
        }
        // Workspace setup (D147): the installers, the pinned rules, agents' requests, standing
        // permissions and the runs. The doctor's own check runs through `tool_run`.
        "setup" | "setup_plan" | "setup_apply" | "setup_permit" | "setup_dismiss" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let env = sy_access::Env::from_process();
            let dir = sy_access::setup::data_dir()
                .ok_or_else(|| RpcError::new(RpcError::INVALID, "no data folder"))?;
            let p = &req.params;
            let text = |k: &str| p.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
            let action = text("action").unwrap_or("install");
            match req.method.as_str() {
                "setup" => serde_json::to_value(sy_access::setup::status(&root, &env, Some(&dir)))
                    .map_err(failed),
                // What an installer would do; writes nothing.
                "setup_plan" => serde_json::to_value(
                    sy_access::setup::plan(&root, &env, param(p, "name")?, text("arg"), action)
                        .map_err(failed)?,
                )
                .map_err(failed),
                // Your click: an approval for exactly the plan you saw, then the run.
                "setup_apply" => {
                    let run = sy_access::setup::apply(
                        &root,
                        &dir,
                        &env,
                        param(p, "name")?,
                        text("arg"),
                        action,
                        sy_access::setup::Approve {
                            plan_sha: param(p, "plan_sha")?,
                            by: "person",
                            request: text("request"),
                        },
                    )
                    .map_err(failed)?;
                    if let Some(id) = text("request") {
                        let state = if run.ok { "applied" } else { "refused" };
                        let _ = sy_access::setup::settle(&dir, id, state, None);
                    }
                    serde_json::to_value(run).map_err(failed)
                }
                // A standing permission, given or taken back.
                "setup_permit" => serde_json::to_value(
                    sy_access::setup::permit(
                        &root,
                        &dir,
                        &env,
                        param(p, "name")?,
                        p.get("on").and_then(Value::as_bool).unwrap_or(false),
                    )
                    .map_err(failed)?,
                )
                .map_err(failed),
                _ => {
                    sy_access::setup::settle(&dir, param(p, "id")?, "dismissed", None)
                        .map_err(failed)?;
                    Ok(json!(true))
                }
            }
        }
        // Nightly upkeep: when it runs, what it may reach, and what the last run found.
        "upkeep" | "upkeep_set" | "upkeep_run" | "upkeep_undo" => {
            use crate::upkeep_run as upkeep;
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let access = access_dir()?;
            let at = upkeep::Places::here()
                .ok_or_else(|| RpcError::new(RpcError::INVALID, "no home folder"))?;
            let setup = sy_access::setup::data_dir()
                .ok_or_else(|| RpcError::new(RpcError::INVALID, "no data folder"))?;
            let now = chrono::Local::now().fixed_offset();
            // Agents may read this. Once the access process is set up, only the app may change it:
            // turning network use on takes a person.
            if req.method != "upkeep"
                && sy_access::daemon::Registry::load(&access)
                    .map_err(failed)?
                    .helpers
                    .iter()
                    .any(|h| h.role == sy_access::daemon::Role::Ui)
            {
                shared.guard.is_app(session.peer_pid).map_err(|e| {
                    RpcError::new(RpcError::FAILED, format!("only the app changes this: {e}"))
                })?;
            }
            match req.method.as_str() {
                "upkeep_set" => {
                    let patch = &req.params["patch"];
                    let on = patch["automatic"].as_bool();
                    if on == Some(true) {
                        upkeep::refuse(&access, &root).map_err(failed)?;
                    }
                    if !patch["network"].is_null() {
                        let to = serde_json::from_value(patch["network"].clone())
                            .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e.to_string()))?;
                        upkeep::set_network(&at, to).map_err(failed)?;
                    }
                    if on.is_some() || patch["at"].is_string() {
                        upkeep::set(&at, &root, on, patch["at"].as_str(), now).map_err(failed)?;
                        // Nothing runs at night if a restart leaves the service off. Upkeep stays on
                        // when this fails; the page says what's missing.
                        if on == Some(true)
                            && !crate::autostart::starts()
                            && let Ok(exe) = std::env::current_exe()
                            && let Err(e) = crate::autostart::enable(&exe)
                        {
                            eprintln!("sy-service: upkeep: starting at login: {e}");
                        }
                    }
                    if let Some(on) = patch["helper"].as_bool() {
                        if on {
                            upkeep::refuse(&access, &root).map_err(failed)?;
                        }
                        upkeep::set_helper(&at, &root, on, now).map_err(failed)?;
                    }
                    if let Some(on) = patch["fix_safe"].as_bool() {
                        let env = sy_access::Env::from_process();
                        upkeep::set_fix_safe(&root, &setup, &env, on).map_err(failed)?;
                    }
                }
                "upkeep_undo" => {
                    let skill = param(&req.params, "skill")?.to_owned();
                    upkeep::undo_now(at.clone(), &access, &root, skill, now).map_err(failed)?;
                }
                "upkeep_run" => upkeep::run_now(at.clone(), &access, &root, now, |ran| {
                    if let Err(e) = ran {
                        eprintln!("sy-service: upkeep: {e}");
                    }
                })
                .map_err(failed)?,
                _ => {}
            }
            serde_json::to_value(
                upkeep::view(&at, &access, &setup, &root, crate::autostart::starts())
                    .map_err(failed)?,
            )
            .map_err(failed)
        }
        // Personas & access, read-only (D146): the workspace's identities and owner rules, and
        // what this device holds. No secret is read or returned.
        "access" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            serde_json::to_value(sy_access::overview(&root, &sy_access::Env::from_process()))
                .map_err(failed)
        }
        // The Integrations screen (item 16, D113, D206): per persona, each MCP server and CLI with
        // its account, status and tool policy, and the workspace's externals (D108) when a person
        // trusts its manager.
        "integrations" => {
            let dir = access_dir()?;
            let watch = shared.watch.lock().map_err(failed)?.clone();
            let view = sy_access::screens::integrations(&dir, &hostname(), watch.as_ref());
            let (root, layout) = {
                let ix = shared.index.lock().map_err(failed)?;
                (ix.root().to_path_buf(), ix.layout().clone())
            };
            let runs = harness_runs(&root)?;
            let ws = sy_harness::Workspace::open(&root, layout).map_err(failed)?;
            let (trusted, hash) = crate::externals::trusted(&ws, &root, &runs);
            let list = if trusted {
                crate::externals::run(&root, &["list".into()])
                    .unwrap_or_else(|e| json!({"ok": false, "error": e}))
            } else {
                Value::Null
            };
            Ok(json!({
                "access": view,
                "externals": {
                    "present": hash.is_some(),
                    "trusted": trusted,
                    "hash": hash,
                    "list": list,
                    // How a person trusts it, whole and ready to copy.
                    "trust": format!("sy harness trust-tool {} externals", shell_quote(&root.display().to_string())),
                },
            }))
        }
        // One change to an external, as a reviewed plan: the dry run, then the same arguments
        // with the plan's hash, refused by the manager if the plan changed since.
        "externals_plan" | "externals_apply" => {
            let (root, layout) = {
                let ix = shared.index.lock().map_err(failed)?;
                (ix.root().to_path_buf(), ix.layout().clone())
            };
            let runs = harness_runs(&root)?;
            let ws = sy_harness::Workspace::open(&root, layout).map_err(failed)?;
            if !crate::externals::trusted(&ws, &root, &runs).0 {
                return Err(failed(
                    "the workspace's externals tool isn't trusted at its current version; trust it first",
                ));
            }
            let args = if req.method == "externals_plan" {
                crate::externals::args(&req.params)
            } else {
                crate::externals::apply_args(&req.params)
            }
            .map_err(failed)?;
            crate::externals::run(&root, &args).map_err(failed)
        }
        // Stage 4 item 10, read-only: Identities, Rules and the rule tester, Activity. They read
        // the access process's own files and Watch's last report; none reads a secret.
        "access_identities" => {
            let dir = access_dir()?;
            let watch = shared.watch.lock().map_err(failed)?.clone();
            serde_json::to_value(sy_access::screens::identities(
                &dir,
                &hostname(),
                watch.as_ref(),
            ))
            .map_err(failed)
        }
        "access_rules" => {
            serde_json::to_value(sy_access::screens::rules(&access_dir()?, &hostname()))
                .map_err(failed)
        }
        "access_explain" => {
            let kind = param(&req.params, "kind")?;
            let value = req
                .params
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let target = match kind {
                "repo" if !value.is_empty() => sy_access::engine::Target::Repo(value),
                "service" if !value.is_empty() => sy_access::engine::Target::Service(value),
                "default" => sy_access::engine::Target::Default,
                _ => {
                    return Err(RpcError::new(
                        RpcError::BAD_PARAMS,
                        "kind is repo, service or default, with a value for the first two",
                    ));
                }
            };
            let mut remotes: Vec<String> = req
                .params
                .get("remotes")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            if let Some(folder) = req
                .params
                .get("folder")
                .and_then(Value::as_str)
                .filter(|f| !f.is_empty())
            {
                remotes.extend(
                    sy_access::policy::remotes_in(std::path::Path::new(folder)).map_err(failed)?,
                );
            }
            let folder = req
                .params
                .get("folder")
                .and_then(Value::as_str)
                .filter(|f| !f.is_empty())
                .map(std::path::Path::new);
            let device = req
                .params
                .get("device")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let d = sy_access::screens::explain(
                &access_dir()?,
                &hostname(),
                target,
                remotes,
                folder,
                device,
            )
            .map_err(failed)?;
            serde_json::to_value(d).map_err(failed)
        }
        "access_activity" => {
            let limit = req
                .params
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(200)
                .min(2_000) as usize;
            serde_json::to_value(sy_access::screens::activity(&access_dir()?, limit))
                .map_err(failed)
        }
        // The handoff hook (D146): which connection a repo gets, never a token.
        "access_resolve" => {
            let repo = param(&req.params, "repo")?;
            let family = req
                .params
                .get("family")
                .and_then(Value::as_str)
                .unwrap_or("*");
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            serde_json::to_value(sy_access::resolve(
                &root,
                repo,
                family,
                &sy_access::Env::from_process(),
            ))
            .map_err(failed)
        }
        // A project's work list from GitHub's open issues, through your own gh, only when asked.
        "project_worklist" => {
            let repo = param(&req.params, "repo")?;
            serde_json::to_value(sy_session::work::github(repo).map_err(failed)?).map_err(failed)
        }
        // A checklist item, or the baton's next-items view brought up to date: saved as proposals
        // for review, with their diffs, never written here (plan 13 §4).
        "work_add" | "work_view" => {
            let (root, path, title) = {
                let ix = shared.index.lock().map_err(failed)?;
                let path = crate::views::baton(&ix, param(&req.params, "path")?).map_err(failed)?;
                let title = crate::views::projects(&ix)
                    .map_err(failed)?
                    .into_iter()
                    .find(|p| p.path == path)
                    .map(|p| p.title)
                    .unwrap_or_default();
                (ix.root().to_path_buf(), path, title)
            };
            let proposal = if req.method == "work_add" {
                let text = |k: &str| req.params.get(k).and_then(Value::as_str).map(str::to_owned);
                let new = sy_session::work::NewItem {
                    title: param(&req.params, "title")?.to_owned(),
                    id: text("id").filter(|x| !x.is_empty()),
                    goal: text("goal").filter(|x| !x.is_empty()),
                    needs: text("needs")
                        .map(|n| {
                            n.split(',')
                                .map(|x| x.trim().to_owned())
                                .filter(|x| !x.is_empty())
                                .collect()
                        })
                        .unwrap_or_default(),
                    priority: req
                        .params
                        .get("priority")
                        .and_then(Value::as_u64)
                        .map(|p| p as u32),
                    ask: text("ask").filter(|x| !x.is_empty()),
                };
                Some(
                    sy_session::work::propose_add(&root, &path, &title, &new)
                        .map_err(failed)?
                        .0,
                )
            } else {
                let repo = req.params.get("repo").and_then(Value::as_str);
                let list = crate::sessions::list_for(&root, &path, repo).map_err(failed)?;
                sy_session::work::propose_view(&root, &path, &list).map_err(failed)?
            };
            let Some(proposal) = proposal else {
                return Ok(Value::Null);
            };
            let store = shared
                .store
                .as_ref()
                .ok_or_else(|| failed("this service keeps no proposals"))?;
            let created = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            let saved = store.save(&proposal, &created).map_err(failed)?;
            Ok(saved_json(&saved, true))
        }
        // Asks (plan 14, A2): an answer, a drop or the baton's open-asks view, each saved as a
        // proposal for review. The window is a person's click, so an answer is that person's own.
        "ask_answer" | "ask_drop" | "asks_view" => {
            let path = {
                let ix = shared.index.lock().map_err(failed)?;
                crate::views::baton(&ix, param(&req.params, "path")?).map_err(failed)?
            };
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let mut decision = None;
            let proposal = match req.method.as_str() {
                "ask_answer" => {
                    let via = req
                        .params
                        .get("via")
                        .and_then(Value::as_str)
                        .unwrap_or("app");
                    let (p, d) = crate::sessions::answer(
                        &root,
                        &path,
                        param(&req.params, "id")?,
                        param(&req.params, "answer")?,
                        via,
                    )
                    .map_err(failed)?;
                    decision = d;
                    Some(p)
                }
                "ask_drop" => Some(
                    crate::sessions::drop_ask(
                        &root,
                        &path,
                        param(&req.params, "id")?,
                        param(&req.params, "reason")?,
                    )
                    .map_err(failed)?,
                ),
                _ => crate::sessions::asks_view(&root, &path).map_err(failed)?,
            };
            let Some(proposal) = proposal else {
                return Ok(Value::Null);
            };
            let store = shared
                .store
                .as_ref()
                .ok_or_else(|| failed("this service keeps no proposals"))?;
            let created = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            let saved = store.save(&proposal, &created).map_err(failed)?;
            if req.method == "ask_answer" {
                Ok(json!({"proposal": saved_json(&saved, true), "decision": decision}))
            } else {
                Ok(saved_json(&saved, true))
            }
        }
        // Asks' GitHub copies (plan 14 §6, A3). Making them publishes the questions, so only on a
        // person's click; reading them back writes nothing.
        "asks_copy" | "asks_sync" => {
            let path = {
                let ix = shared.index.lock().map_err(failed)?;
                crate::views::baton(&ix, param(&req.params, "path")?).map_err(failed)?
            };
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            if req.method == "asks_sync" {
                return serde_json::to_value(
                    crate::sessions::asks_sync(&root, &path).map_err(failed)?,
                )
                .map_err(failed);
            }
            let (proposal, report) = crate::sessions::asks_copy(&root, &path).map_err(failed)?;
            let saved = match proposal {
                Some(p) => {
                    let store = shared
                        .store
                        .as_ref()
                        .ok_or_else(|| failed("this service keeps no proposals"))?;
                    let created =
                        chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                    Some(saved_json(&store.save(&p, &created).map_err(failed)?, true))
                }
                None => None,
            };
            Ok(json!({"proposal": saved, "report": report}))
        }
        // A person puts a session first, or not (plan 13 §6.3). The window is a person's click;
        // agents reach the registry through the CLI, which asks at a terminal for this.
        // Pairing (L5.13, screen SY-73): a code, the words, the person's answer, the 24-hour undo.
        // Pairing, device removal (L5.18) and the fallback sign-in page's answer (L5.16, D260).
        "pair_start" | "pair_state" | "pair_confirm" | "pair_cancel" | "pair_undo" | "devices"
        | "device_remove" | "pair_answer" => {
            crate::pairing::call(&req.method, &req.params).map_err(failed)
        }
        // The recovery kit (L5.15, screen SY-74): make one, show its words, print or save it, and
        // where its copies are. Locked, the gate above refuses these like any other.
        "recovery_state" | "recovery_make" | "recovery_words" | "recovery_print"
        | "recovery_save" | "recovery_copy" => {
            crate::recovery::call(&req.method, &req.params).map_err(failed)
        }
        // The Coordination place (L5.19, SY-60 to SY-64): read-only views of the hub, and cancelling
        // a handoff. A new handoff's baton change is saved here as a proposal for review.
        "coord_sessions" | "coord_claims" | "coord_collision" | "coord_handoffs"
        | "coord_family" | "handoff_cancel" => {
            crate::coordination::call(&req.method, &req.params).map_err(failed)
        }
        "handoff_offer" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let o = crate::coordination::offer_params(&req.params).map_err(failed)?;
            let hub = crate::coordination::store().map_err(failed)?;
            let (h, proposal) = crate::coordination::offer(&hub, &root, &o).map_err(failed)?;
            let saved = match (proposal, shared.store.as_ref()) {
                (Some(p), Some(store)) => {
                    let created =
                        chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                    Some(saved_json(&store.save(&p, &created).map_err(failed)?, true))
                }
                _ => None,
            };
            Ok(json!({"handoff": h, "proposal": saved}))
        }
        // Sync and the relay (L5.19, SY-71 and SY-72): the relay choice, the transport, the git
        // bundle store and the home server's app updates. Sign-in requests come with `relay_state`.
        "relay_state" | "relay_choose" | "relay_forget" | "relay_bundles" | "transport_status"
        | "server_check" | "server_update" | "server_rollback" => {
            let access = sy_access::daemon::data_dir().unwrap_or_default();
            crate::sync::call(&req.method, &req.params, &access).map_err(failed)
        }
        "session_pin" => {
            let id = param(&req.params, "id")?;
            let on = req
                .params
                .get("on")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true);
            crate::sessions::pin(id, on).map_err(failed)?;
            Ok(json!(true))
        }
        // Open GitHub issues and pull requests, through your own gh, only when you ask.
        "project_tickets" => {
            let repo = param(&req.params, "repo")?;
            serde_json::to_value(crate::project::tickets(repo).map_err(failed)?).map_err(failed)
        }
        // A project's repository, ticket or tracker, in your browser (http and https only).
        "open_url" => {
            crate::resume::open_url(param(&req.params, "url")?).map_err(failed)?;
            Ok(json!(true))
        }
        // The agent bridge (Stage L item L1.2): accounts, checks, runs.
        m if m.starts_with("bridge_") => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let bridge = crate::bridge::here().map_err(failed)?;
            crate::bridge::api(bridge, m, &req.params, &root).map_err(failed)
        }
        // Summaries (Stage L item L3.3): each folder's file and freshness, proposals, an agent's words.
        m if m.starts_with("summaries_") => crate::summaries::api(
            &shared.index,
            shared.store.as_ref(),
            crate::bridge::here,
            m,
            &req.params,
        )
        .map_err(failed),
        // The interview (Stage L item L6.2): the next step, said by the agent; the tailored setup.
        m if m.starts_with("interview_") => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::interviews::api(crate::bridge::here, &root, m, &req.params).map_err(failed)
        }
        // Research my public work (Stage L item L6.3): given links only, read-only, within a budget.
        m if m.starts_with("research_") => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::research::api(crate::bridge::here, &root, m, &req.params).map_err(failed)
        }
        // Combine through chat (Stage L item L2.8): an overlap's draft, through the bridge.
        m if m.starts_with("overlap_combine_") => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let bridge = crate::bridge::here().map_err(failed)?;
            let v = crate::combine::api(bridge, m, &req.params, &root, shared.store.as_ref())
                .map_err(failed)?;
            // The Sources place keeps each overlap's decision across runs (L2.9): a combined
            // cluster stays proposed.
            if m == "overlap_combine_finish"
                && let Ok(paths) = crate::sources::Paths::of(&root)
            {
                let _ = crate::sources::remember(&paths, &v["overlap"]);
            }
            Ok(v)
        }
        // The Sources place (Stage L item L2.9, SY-20 to SY-25).
        m if m.starts_with("sources_") || m.starts_with("integrations_") => {
            crate::sources::api(&shared.index, shared.store.as_ref(), m, &req.params)
                .map_err(failed)
        }
        // The Workspace place (Stage L item L3.10, SY-30 and SY-31): the one index by kind, and one
        // item's facts. Read-only.
        m if m.starts_with("workspace_") => crate::workspace::api(
            &shared.index,
            || {
                latest_checks(shared)
                    .map(|r| r.issues)
                    .map_err(|e| e.message)
            },
            m,
            &req.params,
        )
        .map_err(failed),
        // Directions (Stage L item L3.4): an item's read path (SY-31), the route files' check, proposals.
        m if m.starts_with("directions_") => {
            crate::directions::api(&shared.index, shared.store.as_ref(), m, &req.params)
                .map_err(failed)
        }
        // Reverting one adoption (Stage L item L2.6), with the device key for a sealed proposal.
        "adopt_revert" => {
            let store = shared
                .store
                .as_ref()
                .ok_or_else(|| failed("this service keeps no proposals"))?;
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let saved = crate::adopt::revert(
                &root,
                store,
                &req.params,
                &crate::reviewed::ledger_now(),
                |s| open(shared, s).map_err(|e| e.message),
            )
            .map_err(failed)?;
            let mut c = shared.conformance.lock().map_err(failed)?;
            for path in &saved.written {
                c.forget(path);
            }
            drop(c);
            Ok(json!({ "proposal": saved_json(&saved, false) }))
        }
        // The clean-up scan (Stage L item L6.10, SY-53): findings by rule, each with a proposal.
        // The routing suite in Health (D134, D276): the full suite now, or the latest run.
        "routing_test" | "routing_last" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::routing::api(&req.method, &root, &shared.routing).map_err(failed)
        }
        m if m.starts_with("cleanup_") => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::cleanup::api(m, &req.params, &root, shared.store.as_ref()).map_err(failed)
        }
        // Import through the holding area (Stage L item L6.9): sort, map, then batches through the gate.
        m if m.starts_with("holding_") => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::holding::api(m, &req.params, &root, shared.store.as_ref()).map_err(failed)
        }
        // The adopt gate (Stage L item L2.4): preview, then one proposal with every yes.
        m if m.starts_with("adopt_") => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            crate::adopt::api(m, &req.params, &root, shared.store.as_ref()).map_err(failed)
        }
        // Make, edit and retire a harness (Stage L item L4.6, SY-44): drafts, the chat, proposals.
        m if m.starts_with("harness_author_") || m == "harness_retire" => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let bridge = crate::bridge::here().ok();
            crate::author::api(crate::author::here(), bridge, m, &req.params, &root).map_err(failed)
        }
        // "Gather what I already know" (Stage L item L1.7): search, draft, write, propose.
        m if m.starts_with("gather_") => {
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            let bridge = crate::bridge::here().map_err(failed)?;
            crate::gather::api(crate::gather::here(), bridge, m, &req.params, &root).map_err(failed)
        }
        // Starts Claude Code (here, or a cloud session) with a prompt you've read (F9).
        "resume_launch" => {
            let mode = crate::resume::Mode::parse(param(&req.params, "mode")?)
                .ok_or_else(|| RpcError::new(RpcError::INVALID, "mode is local or cloud"))?;
            let cwd = std::path::PathBuf::from(param(&req.params, "cwd")?);
            if !cwd.is_absolute() {
                return Err(RpcError::new(RpcError::INVALID, "cwd must be a full path"));
            }
            let prompt = param(&req.params, "prompt")?;
            let data = crate::settings::data_dir()
                .ok_or_else(|| RpcError::new(RpcError::INVALID, "no data folder"))?;
            Ok(json!(
                crate::resume::launch(&data, mode, &cwd, prompt).map_err(failed)?
            ))
        }
        other => Err(RpcError::new(
            RpcError::NO_METHOD,
            format!("no method {other}"),
        )),
    }
}

/// `impact {fact, value?}`: a fact's impact review; with a new value, also a saved proposal that
/// changes its home, slots and views (item 11).
fn impact(shared: &Shared, params: &Value) -> Result<Value, RpcError> {
    let fact = param(params, "fact")?;
    let (node, field) = fact.split_once('.').ok_or_else(|| {
        RpcError::new(
            RpcError::BAD_PARAMS,
            format!("{fact} isn't <node-id>.<field>"),
        )
    })?;
    let ix = shared.index.lock().map_err(failed)?;
    let snap = sy_check::Snapshot::read(&ix).map_err(failed)?;
    let Some(value) = params.get("value").and_then(Value::as_str) else {
        let review = sy_check::facts::impact(&snap, node, field).map_err(failed)?;
        return Ok(json!({"impact": review, "proposal": null}));
    };
    let rules = sy_write::linter::Rules::load(ix.root());
    let (review, proposal) =
        sy_check::fixes::fact_update(&snap, node, field, value, &rules).map_err(failed)?;
    let store = shared
        .store
        .as_ref()
        .ok_or_else(|| failed("this service keeps no proposals"))?;
    let created = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    let saved = store.save(&proposal, &created).map_err(failed)?;
    Ok(json!({"impact": review, "proposal": saved_json(&saved, false)}))
}

/// `file {path}`: a file to edit, or why it's read-only; its node, the checks' issues for it, and
/// the form for its frontmatter when its node type has a schema.
fn file(shared: &Shared, path: &str) -> Result<Value, RpcError> {
    let ix = shared.index.lock().map_err(failed)?;
    let row = ix
        .files()
        .map_err(failed)?
        .into_iter()
        .find(|f| f.path == path);
    let (opened, readonly) = match sy_write::editor::open(ix.root(), path) {
        Ok(o) => (Some(o), None),
        Err(e) => (None, Some(e)),
    };
    let issues: Vec<Issue> = shared
        .checks
        .lock()
        .map_err(failed)?
        .as_ref()
        .map(|c| {
            c.issues
                .iter()
                .filter(|i| i.nodes.iter().any(|n| n == path))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let form = row
        .as_ref()
        .and_then(sy_check::schema_for)
        .and_then(sy_model::schema::form);
    Ok(json!({
        "file": opened,
        "readonly": readonly,
        "node": row.as_ref().map(|f| json!({
            "type": f.node_type, "id": f.id, "title": f.title, "class": f.class,
            "frontmatter": f.frontmatter, "fm_error": f.fm_error,
        })),
        "issues": issues,
        "form": form,
    }))
}

/// `save {path, base, base_text?, text}`: the editor's text over the file it opened at `base`.
fn save(shared: &Shared, params: &Value) -> Result<Value, RpcError> {
    let path = param(params, "path")?;
    let base = param(params, "base")?;
    let text = param(params, "text")?;
    let base_text = params.get("base_text").and_then(Value::as_str);
    let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
    let mut own = shared.own_saves.lock().map_err(failed)?;
    // The quiet period guards against typing elsewhere that hasn't landed yet. When the file's
    // latest change was this editor's own save, there's nothing to wait for.
    let quiet = if own.get(path).is_some_and(|h| h == base) {
        std::time::Duration::ZERO
    } else {
        sy_write::proposal::QUIET
    };
    let saved =
        sy_write::editor::save(&root, path, base, base_text, text, quiet).map_err(failed)?;
    if let sy_write::editor::Saved::Written { hash } = &saved {
        own.insert(path.to_owned(), hash.clone());
    }
    drop(own);
    if let Ok(mut lock) = shared.lock.lock() {
        lock.activity(std::time::Instant::now());
    }
    serde_json::to_value(saved).map_err(failed)
}

/// `scaffold {kind, …, answers}`: a new `project` (title, summary, triggers), `skill` (name, tier,
/// hub, description, triggers) or today's `daily` note, as one saved proposal.
fn scaffold(shared: &Shared, params: &Value) -> Result<Value, RpcError> {
    use sy_plan::scaffold::{Kind, Refused, machine, plan};
    let text = |k: &str| {
        params
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let triggers = params
        .get("triggers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    let kind = match param(params, "kind")? {
        "project" => Kind::Project {
            title: text("title"),
            summary: text("summary"),
            triggers,
        },
        "skill" => Kind::Skill {
            name: text("name"),
            tier: text("tier"),
            hub: Some(text("hub")),
            description: text("description"),
            triggers,
        },
        "daily" => Kind::Daily,
        other => {
            return Err(RpcError::new(
                RpcError::BAD_PARAMS,
                format!("nothing makes a {other}"),
            ));
        }
    };
    let answers = params
        .get("answers")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| RpcError::new(RpcError::BAD_PARAMS, e.to_string()))?
        .unwrap_or_default();
    let store = shared
        .store
        .as_ref()
        .ok_or_else(|| failed("this service keeps no proposals"))?;
    let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
    let now = chrono::Local::now();
    let answers = machine(&root, &hostname(), answers);
    let made = match plan(&root, &kind, now.naive_local(), &answers) {
        Ok(m) => m,
        Err(Refused::Asks(asks)) => {
            return Ok(json!({"path": null, "proposal": null, "asks": asks}));
        }
        Err(Refused::Words(w)) => return Err(RpcError::new(RpcError::BAD_PARAMS, w)),
    };
    let saved = made
        .proposal
        .map(|p| store.save(&p, &now.to_rfc3339_opts(chrono::SecondsFormat::Secs, false)))
        .transpose()
        .map_err(failed)?;
    Ok(json!({"path": made.path, "proposal": saved.map(|s| saved_json(&s, false)), "asks": []}))
}

/// The editor guard (`editors`): what waits for an answer and what's allowed, then the answers.
///
/// | Method | What it does |
/// |---|---|
/// | `editors` | The changes that need an answer, what's allowed now, and Settings' scope |
/// | `editor_diff {editor}` | One editor's changes as a unified diff |
/// | `editor_revert {editor}` | Puts its files back to the last commit; `undo` is the proposal that brings them back |
/// | `editor_allow {editor, always, scope}` | Until the end of the day, or always; written to the rules file |
/// | `editor_allow_end {editor, paths}` | Stops allowing |
fn editors(shared: &Shared, method: &str, params: &Value) -> Result<Value, RpcError> {
    use crate::editors as guard;
    let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
    let now = chrono::Local::now().fixed_offset();
    let prefs = crate::prefs::current();
    let who = crate::prefs::Reader::service(crate::profile::current().device);
    let (scope, only) = guard::scope_setting(&prefs, &who);
    if method == "editors" {
        let changes = shared.editors.lock().map_err(failed)?.changes.clone();
        let mut allow = guard::Rules::load(&root)
            .map(|r| r.allow)
            .unwrap_or_default();
        allow.retain(|a| a.holds(now));
        return Ok(
            json!({"changes": changes, "allow": allow, "scope": scope.as_str(), "scope_only": only}),
        );
    }
    let editor = param(params, "editor")?;
    let store = shared
        .store
        .as_ref()
        .ok_or_else(|| failed("this service keeps no proposals"))?;
    let created = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    // The answer is the person's own click, so it's written at once; undo is the proposal's.
    let answer = |p: &sy_write::Proposal, commit: bool| -> Result<Value, RpcError> {
        let saved = store.save(p, &created).map_err(failed)?;
        apply_saved(shared, &saved.id, commit).inspect_err(|_| {
            // Nothing was written, so nothing waits for review either.
            if let Ok(mut s) = store.load(&saved.id) {
                s.state = State::Dismissed;
                let _ = store.update(&s);
            }
        })
    };
    if method == "editor_allow_end" {
        let paths = strings(params, "paths").unwrap_or_default();
        let p = guard::allowing(&root, &format!("Stop allowing {editor}"), now, |list| {
            list.retain(|a| !(a.editor == editor && a.paths == paths));
        })
        .map_err(failed)?;
        return answer(&p, !guard::rules_dirty(&root));
    }
    let change = shared
        .editors
        .lock()
        .map_err(failed)?
        .changes
        .iter()
        .find(|c| c.editor == editor)
        .cloned()
        .ok_or_else(|| failed(format!("nothing from {editor} is waiting")))?;
    let done = match method {
        "editor_diff" => return Ok(json!({"diff": guard::diff(&root, &change)})),
        "editor_revert" => {
            let plan = guard::revert(&root, &change).map_err(failed)?;
            let paths: Vec<String> = plan
                .proposal
                .changes
                .iter()
                .map(|c| c.path.clone())
                .collect();
            let undo = if paths.is_empty() {
                Value::Null
            } else {
                answer(&plan.proposal, false)?["id"].clone()
            };
            guard::unstage(&root, &paths);
            guard::restore(&root, &plan.by_git).map_err(failed)?;
            json!({"undo": undo, "files": paths.len() + plan.by_git.len()})
        }
        _ => {
            let always = params
                .get("always")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            // The setting decides when it's the only scope; else the person's pick, else the setting.
            let asked = params
                .get("scope")
                .and_then(Value::as_str)
                .and_then(guard::Scope::parse);
            let scope = if only { scope } else { asked.unwrap_or(scope) };
            let entry = guard::EditorAllow {
                editor: editor.to_owned(),
                paths: guard::reach(&change, scope),
                until: (!always).then(|| guard::end_of_day(now)),
                reason: params
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("Allowed in Synapse")
                    .to_owned(),
            };
            let title = format!(
                "Allow {editor} {}",
                if always {
                    "always"
                } else {
                    "until the end of the day"
                }
            );
            let p = guard::allowing(&root, &title, now, |list| {
                list.retain(|a| !(a.editor == entry.editor && a.paths == entry.paths));
                list.push(entry);
            })
            .map_err(failed)?;
            answer(&p, !guard::rules_dirty(&root))?
        }
    };
    // Answered: it leaves the list now, not at the next run of the checks.
    shared
        .editors
        .lock()
        .map_err(failed)?
        .changes
        .retain(|c| c.editor != editor);
    if let Some(report) = shared.checks.lock().map_err(failed)?.as_mut() {
        report.issues.retain(|i| {
            i.check != guard::CHECK || !change.files.iter().any(|f| i.nodes.contains(&f.path))
        });
    }
    Ok(done)
}

/// `frontmatter {text, key, value, ending}`: the editor's text with one key's lines changed (D79).
/// `metadata.tier` sets a nested key; a null value removes the key. Nothing is written: the editor
/// takes the text and saves it as usual. Without a key: the text's frontmatter values, for the
/// form, read from the editor's text rather than the last saved file.
fn frontmatter(params: &Value) -> Result<Value, RpcError> {
    use sy_write::frontmatter::{FmValue, remove, remove_in, set, set_in};
    let text = param(params, "text")?;
    let Some(key) = params.get("key").and_then(Value::as_str) else {
        // No key: the text's frontmatter values, read as the index reads them.
        return Ok(match sy_index::parse::frontmatter_of(text) {
            sy_index::parse::Frontmatter::None => json!({"values": null, "error": null}),
            sy_index::parse::Frontmatter::Ok(v) => json!({"values": v, "error": null}),
            sy_index::parse::Frontmatter::Invalid(e) => json!({"values": null, "error": e}),
        });
    };
    let ending = params.get("ending").and_then(Value::as_str).unwrap_or("\n");
    if !matches!(ending, "\n" | "\r\n" | "\r") {
        return Err(RpcError::new(
            RpcError::BAD_PARAMS,
            "ending must be a line ending",
        ));
    }
    let bad = |e: String| RpcError::new(RpcError::BAD_PARAMS, e);
    let value = params.get("value").unwrap_or(&Value::Null);
    let out = match (key.split_once('.'), value) {
        (Some((parent, child)), Value::Null) => remove_in(text, parent, child).map_err(bad)?,
        (Some((parent, child)), Value::String(v)) => {
            set_in(text, parent, child, v, ending).map_err(bad)?
        }
        (None, Value::Null) => remove(text, key),
        (None, Value::String(v)) => {
            set(text, key, &FmValue::Text(v.clone()), ending).map_err(bad)?
        }
        (None, Value::Array(items)) => {
            let items = items
                .iter()
                .map(|i| i.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad("a list holds text only".to_owned()))?;
            set(text, key, &FmValue::List(items), ending).map_err(bad)?
        }
        _ => {
            return Err(bad(format!(
                "{key}: a value is text, a list of text, or null"
            )));
        }
    };
    Ok(json!({"text": out}))
}

/// A sealed proposal opened with the device's data key, which only an unlocked service holds.
fn open(shared: &Shared, saved: Saved) -> Result<Saved, RpcError> {
    if saved.sealed.is_none() {
        return Ok(saved);
    }
    let lock = shared.lock.lock().map_err(failed)?;
    let key = lock
        .key()
        .ok_or_else(|| RpcError::new(RpcError::LOCKED, "locked: unlock to read this proposal"))?;
    saved.open(key).map_err(failed)
}

fn param<'a>(params: &'a Value, name: &str) -> Result<&'a str, RpcError> {
    params
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(RpcError::BAD_PARAMS, format!("{name} is needed")))
}

/// A workspace's harness run records, beside its index in the app's state (as the CLI keeps them).
fn harness_runs(root: &std::path::Path) -> Result<sy_harness::gate::Runs, RpcError> {
    sy_index::Index::default_path(root)
        .map(|p| sy_harness::gate::Runs::at(&p.with_extension("runs")))
        .ok_or_else(|| failed("no state folder for this workspace"))
}

/// The Harnesses screen (Stage H item 14): each harness's supply here and how each criterion is
/// decided, the latest runs and their verdicts, how each agent app reaches the gate, the built-in
/// checks' self-tests, and the harness proposals waiting for review.
fn harnesses(shared: &Shared) -> Result<Value, RpcError> {
    let (root, layout) = {
        let ix = shared.index.lock().map_err(failed)?;
        (ix.root().to_path_buf(), ix.layout().clone())
    };
    let ws = sy_harness::Workspace::open(&root, layout).map_err(failed)?;
    let runs = harness_runs(&root)?;
    let approvals = sy_harness::gate::Approvals::load(&runs.dir);
    let mut ids: Vec<String> = sy_harness::library::harnesses()
        .map_err(failed)?
        .into_iter()
        .map(|h| h.id)
        .collect();
    if let Ok(rd) = std::fs::read_dir(root.join(sy_harness::gate::WORKSPACE_HARNESSES)) {
        for e in rd.flatten() {
            if let Some(id) = e.file_name().to_str().and_then(|n| n.strip_suffix(".json"))
                && !ids.iter().any(|i| i == id)
            {
                ids.push(id.to_owned());
            }
        }
    }
    let mut list = Vec::new();
    for id in &ids {
        let Ok((h, source)) = sy_harness::gate::harness_for(&root, id) else {
            continue;
        };
        let cov = sy_harness::lint::coverage(std::slice::from_ref(&h), &ws).remove(0);
        let resolution = sy_harness::resolve(&h, &ws);
        let criteria: Vec<Value> = h
            .criteria
            .iter()
            .map(|c| {
                let (class, check, built, counts) = match &c.check {
                    sy_harness::Check::Measured { check, .. } => {
                        let built = sy_harness::checks::bind(check).is_some();
                        ("measured", check.clone(), built, built)
                    }
                    sy_harness::Check::Judged { calibration, .. } => (
                        "judged",
                        "a judge".to_owned(),
                        false,
                        calibration.status == sy_harness::model::JudgeStatus::Counting,
                    ),
                    sy_harness::Check::Person { who } => {
                        ("person", format!("the {who}"), true, true)
                    }
                    sy_harness::Check::Unbound { note } => ("unbound", note.clone(), false, false),
                };
                let gaps: Vec<String> = resolution
                    .criteria
                    .iter()
                    .find(|s| s.id == c.id)
                    .into_iter()
                    .flat_map(|s| s.supply.iter())
                    .filter(|b| b.state == sy_harness::State::Gap)
                    .map(|b| b.note.clone())
                    .collect();
                json!({"id": c.id, "level": c.level, "statement": c.statement, "class": class,
                    "check": check, "built": built, "counts": counts, "gaps": gaps})
            })
            .collect();
        list.push(json!({
            "id": h.id, "title": h.title, "version": h.version, "domain": h.scope.domain,
            "source": source, "reviewed": sy_harness::gate::tampered(&h, &approvals).is_none(),
            "coverage": cov, "criteria": criteria,
        }));
    }
    let mut recent: Vec<Value> = runs
        .list()
        .into_iter()
        .filter_map(|r| {
            let v = r.attempts.last()?.verdict.clone();
            Some(json!({"run": r.run, "harness": r.harness, "task": r.task, "attempts": r.attempts.len(),
                "result": v["result"], "blocked": v["blocked"], "at": v["at"], "mode": v["mode"],
                "criteria": v["criteria"], "proposals": r.proposals, "decisions": r.decisions,
                "project": r.project, "item": r.item}))
        })
        .collect();
    recent.sort_by(|a, b| {
        b["at"]
            .as_str()
            .unwrap_or("")
            .cmp(a["at"].as_str().unwrap_or(""))
    });
    recent.truncate(50);
    let catalog: Value = serde_json::from_str(sy_surface::CATALOG).map_err(failed)?;
    let checks: Vec<Value> = sy_harness::checks::all()
        .iter()
        .map(|c| {
            let bad = c.self_test();
            json!({"id": c.id, "rule": c.rule, "reads": c.reads,
                "planted": c.fixtures().iter().filter(|f| f.3 == "fail").count(), "ok": bad.is_empty(), "problems": bad})
        })
        .collect();
    let proposals: Vec<Value> = match shared.store.as_ref() {
        Some(store) => store
            .list()
            .map_err(failed)?
            .iter()
            .filter(|p| {
                p.state != State::Applied && sy_harness::propose::is_harness_change(&p.title)
            })
            .map(|p| saved_json(p, false))
            .collect(),
        None => Vec::new(),
    };
    let tools: Vec<Value> = sy_harness::gate::workspace_checks(&ws, &approvals)
        .into_iter()
        .map(|(tool, implements, hash, trusted)| {
            let found = ws.tools().iter().find(|t| t.manifest.name == tool);
            let (by, why) = found
                .map(|t| sy_harness::intent::standing(&ws, &approvals, t))
                .unwrap_or((None, String::new()));
            // What approving it means approving: the files its hash covers, so a person can read them first.
            let (manifest, entry, files) = found
                .map(|t| (t.manifest_path.clone(), t.entry_path.clone(), sy_harness::gate::tool_file_list(&root, t)))
                .unwrap_or_default();
            json!({"tool": tool, "implements": implements, "hash": hash, "trusted": trusted,
                   "trusted_by": by, "why": why, "manifest": manifest, "entry": entry, "files": files})
        })
        .collect();
    // Calibration rounds (plan 15, D158, D160): each tool that can be replayed, with its rounds'
    // counts; whether one is due follows the owner's cadence, which the window reads from prefs.
    let rounds = sy_harness::calibrate::history(&runs.dir);
    let calibration: Vec<Value> = ws
        .tools()
        .iter()
        .filter(|t| t.manifest.run.contains_key("intent"))
        .map(|t| {
            let mine: Vec<&sy_harness::calibrate::Summary> = rounds
                .iter()
                .filter(|r| r.tool == t.manifest.name)
                .collect();
            json!({"tool": t.manifest.name, "rounds": mine})
        })
        .collect();
    // Manifests that don't load as tools: named with why, so a tool never vanishes from the screen.
    let unreadable: Vec<Value> = ws
        .tool_problems()
        .iter()
        .map(|(path, why)| json!({"path": path, "why": why}))
        .collect();
    Ok(json!({
        "harnesses": list, "runs": recent, "surfaces": sy_harness::surface::reach(&catalog),
        "checks": checks, "tools": tools, "proposals": proposals, "calibration": calibration,
        "unreadable": unreadable,
    }))
}

/// The harness catalog (Stage L L4.1, SY-40): every harness from the library, the workspace and
/// every source, found through the one index (L3.2), with what each controls, gates and relies
/// on, its last run and whether it can block in each agent app. Read-only: a source's harness is
/// read where its last listing left it, never fetched.
pub fn harness_catalog(
    shared: &Shared,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Value, RpcError> {
    use sy_model::sources::ItemKind;
    let (root, layout, items, lock) = {
        let ix = shared.index.lock().map_err(failed)?;
        let items = ix
            .items(&sy_index::ItemQuery::kind(ItemKind::Harness))
            .map_err(failed)?;
        let lock = ix.items_lock().map_err(failed)?;
        (ix.root().to_path_buf(), ix.layout().clone(), items, lock)
    };
    let ws = sy_harness::Workspace::open(&root, layout).map_err(failed)?;
    let runs = harness_runs(&root)?;
    let approvals = sy_harness::gate::Approvals::load(&runs.dir);
    let library = sy_harness::library::harnesses().map_err(failed)?;
    let cx = sy_source::Context::default_cache().map(|c| sy_source::Context::new(&root, c));
    let found: Vec<sy_harness::catalog::Found> = items
        .iter()
        .map(|i| {
            let at = i.dir.clone().unwrap_or_else(|| i.path.clone());
            let text = if i.source_kind == sy_model::sources::SourceKind::Workspace {
                sy_source::tree::safe_rel(&at)
                    .ok_or_else(|| format!("{at}: not a path inside the workspace"))
                    .and_then(|p| {
                        sy_model::text::read_to_string_capped(root.join(p))
                            .map_err(|e| format!("{at}: {e}"))
                    })
            } else {
                match (lock.source(&i.source), cx.as_ref()) {
                    (Some(s), Some(cx)) => sy_source::read_listed(s, &at, i.hash.as_deref(), cx),
                    (None, _) => Err(format!("{} is no longer in sources.lock", i.source)),
                    (_, None) => Err("no cache folder to read sources from".to_owned()),
                }
            };
            sy_harness::catalog::Found {
                source: i.source.clone(),
                source_kind: serde_json::to_value(i.source_kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                path: i.path.clone(),
                state: i.state.as_str().to_owned(),
                live: i.live,
                text,
            }
        })
        .collect();
    let adopted = adopted(&lock);
    let source_of = |path: &str| adopted_from(&adopted, path);
    let surfaces: Value = serde_json::from_str(sy_surface::CATALOG).map_err(failed)?;
    let reach = sy_harness::surface::reach(&surfaces);
    let list = runs.list();
    let cat = sy_harness::catalog::catalog(sy_harness::catalog::Inputs {
        ws: &ws,
        found,
        library: &library,
        approvals: &approvals,
        runs: &list,
        reach: &reach,
        now,
        source_of: &source_of,
    });
    serde_json::to_value(cat).map_err(failed)
}

/// Where each adopted item landed in the workspace, and the source it was taken from, by the
/// lock's records.
fn adopted(lock: &sy_model::sources::SourcesLock) -> Vec<(String, String)> {
    lock.entries
        .iter()
        .filter_map(|e| Some((e.path.clone()?, e.item.source.clone())))
        .collect()
}

/// Where a workspace file came from: the source an adopted item was taken from; none for the
/// workspace's own.
fn adopted_from(adopted: &[(String, String)], path: &str) -> Option<String> {
    adopted
        .iter()
        .find(|(at, _)| {
            path == at
                || path
                    .strip_prefix(at.as_str())
                    .is_some_and(|r| r.starts_with('/'))
        })
        .map(|(_, s)| s.clone())
}

/// A harness's diagram, design view (Stage L L4.2, SY-41): nodes, typed ports and edges, and a
/// layout built from the files. The copy drawn is the one the gate reads: the workspace's own
/// `harnesses/<id>.json`, else the library's. Read-only.
pub fn harness_graph(shared: &Shared, id: &str) -> Result<Value, RpcError> {
    serde_json::to_value(design_graph(shared, id)?).map_err(failed)
}

/// The design view's graph of a harness, for [`harness_graph`] and [`harness_last_run`].
fn design_graph(shared: &Shared, id: &str) -> Result<sy_harness::graph::Graph, RpcError> {
    let (root, layout, lock) = {
        let ix = shared.index.lock().map_err(failed)?;
        let lock = ix.items_lock().map_err(failed)?;
        (ix.root().to_path_buf(), ix.layout().clone(), lock)
    };
    let (h, _) = sy_harness::gate::harness_for(&root, id).map_err(failed)?;
    let ws = sy_harness::Workspace::open(&root, layout).map_err(failed)?;
    let adopted = adopted(&lock);
    Ok(sy_harness::graph::graph(&h, &ws, &|path: &str| {
        adopted_from(&adopted, path)
    }))
}

/// A harness's last-run view (Stage L L4.4, SY-42): its runs as this machine's hooks recorded them
/// in the hub's stream, newest first, and the chosen one (`run`, else the last) laid onto the
/// design view's nodes. Built only from events. Read-only.
pub fn harness_last_run(shared: &Shared, id: &str, run: Option<&str>) -> Result<Value, RpcError> {
    let g = design_graph(shared, id)?;
    let runs = match sy_session::registry::Store::default_dir() {
        Some(dir) => sy_session::stream::gate_runs(&sy_session::registry::Store::at(dir), id)
            .unwrap_or_default(),
        None => Vec::new(),
    };
    serde_json::to_value(crate::last_run::view(&g, &runs, run)).map_err(failed)
}

/// Applies a saved proposal: writes it, records a reviewed harness change, and tells conformance
/// the writes are ours. With `commit`, the written files are then committed to the workspace's
/// current branch, alone (a bulk fix, Sean's app feedback 2026-10-28); a workspace that isn't a
/// git repository is written but not committed, and the answer says so.
pub fn apply_saved(shared: &Shared, id: &str, commit: bool) -> Result<Value, RpcError> {
    let store = shared
        .store
        .as_ref()
        .ok_or_else(|| failed("this service keeps no proposals"))?;
    let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
    let mut saved = open(shared, store.load(id).map_err(failed)?)?;
    if saved.state == State::Applied {
        return Err(failed(format!("{} is already applied", saved.id)));
    }
    // With its change-ledger row, in the same write (L1.5).
    let done = crate::reviewed::apply(&root, &mut saved, sy_write::proposal::QUIET)
        .map_err(|e| failed(format!("nothing written: {e}")))?;
    saved.state = State::Applied;
    saved.written = done.written.iter().map(|c| c.path.clone()).collect();
    saved.created_dirs = done.created_dirs.clone();
    store.update(&saved).map_err(failed)?;
    // A reviewed harness proposal: its new hash is what the gate now accepts (Stage H item 11).
    if let Some(runs) = sy_index::Index::default_path(&root) {
        let runs = sy_harness::gate::Runs::at(&runs.with_extension("runs"));
        let at = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        sy_harness::propose::record_applied(&root, &runs, &saved.written, &saved.id, &at).map_err(
            |e| {
                failed(format!(
                    "applied, but the harness approval wasn't recorded: {e}"
                ))
            },
        )?;
    }
    let now = std::time::Instant::now();
    {
        let mut c = shared.conformance.lock().map_err(failed)?;
        for w in &done.written {
            c.applied(&w.path, &w.before_hash, now);
        }
    }
    let mut v = saved_json(&saved, false);
    // A course correction (L3.7): its directions are proposed again from where its files are now,
    // linked to it. A refresh that can't be made doesn't undo the correction; the answer says so.
    if sy_write::correction::is_correction(&saved) {
        let at = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        match crate::corrections::follow_up(store, &root, &saved, &at) {
            Ok(Some(f)) => v["follow_up"] = json!(f.id),
            Ok(None) => {}
            Err(e) => v["follow_up_error"] = json!(e),
        }
    }
    if commit {
        commit_saved(shared, &root, &mut saved)?;
        v = saved_json(&saved, false);
        v["commit"] = json!(saved.commit);
        if let Some(e) = &saved.commit_error {
            v["commit_error"] = json!(e);
        }
    }
    Ok(v)
}

/// Commits an applied proposal's files, after the workspace's trusted `before-commit` runs
/// (D191), and records on the proposal what happened: the commit, or why not (D192). A refused
/// commit leaves the fixes in the files, unstaged, for Commit again.
fn commit_saved(
    shared: &Shared,
    root: &std::path::Path,
    saved: &mut Saved,
) -> Result<(), RpcError> {
    let store = shared
        .store
        .as_ref()
        .ok_or_else(|| failed("this service keeps no proposals"))?;
    let layout = shared.index.lock().map_err(failed)?.layout().clone();
    let prepare = || -> Result<(), String> {
        let ws = sy_harness::Workspace::open(root, layout.clone())?;
        let runs = harness_runs(root).map_err(|e| e.message)?;
        sy_harness::gate::run_before_commit(&ws, &runs).map(|_| ())
    };
    match crate::commit::commit_prepared(root, &saved.written, &saved.title, &prepare) {
        Ok(sha) => {
            saved.commit = Some(sha);
            saved.commit_error = None;
        }
        Err(e) => saved.commit_error = Some(e),
    }
    store.update(saved).map_err(failed)?;
    Ok(())
}

/// The proposal methods: list, show, apply, undo, dismiss, and release a set-aside file.
/// The growth loop's view (L7.1, SY-52), after proposing the follow-ups due when asked.
fn growth(shared: &Shared, params: &Value) -> Result<Value, RpcError> {
    let store = shared
        .store
        .as_ref()
        .ok_or_else(|| failed("this service keeps no proposals"))?;
    let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
    let key = shared.lock.lock().map_err(failed)?.key().cloned();
    if params.get("propose").and_then(Value::as_bool) == Some(true) {
        crate::growth::tick(&root, store, key.as_ref()).map_err(failed)?;
    }
    crate::growth::view(&root, store, key.as_ref()).map_err(failed)
}

/// "Make this a skill" (L7.3, SY-52): the candidates from this machine's hub, a draft, or "Not now".
fn make_skill(shared: &Shared, method: &str, params: &Value) -> Result<Value, RpcError> {
    let store = shared
        .store
        .as_ref()
        .ok_or_else(|| failed("this service keeps no proposals"))?;
    let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
    let key = shared.lock.lock().map_err(failed)?.key().cloned();
    let saved = crate::growth::opened(store, key.as_ref());
    let now = sy_session::registry::now();
    let access = sy_access::daemon::data_dir();
    let steps = crate::make_skill::hub_steps(&root, access.as_deref(), now);
    let routes = crate::make_skill::routes();
    let data = crate::make_skill::data_dir().ok_or_else(|| failed("no data folder"))?;
    let i = crate::make_skill::Inputs {
        root: &root,
        saved: &saved,
        steps: &steps,
        routes: &routes,
        data: &data,
        now,
    };
    let bridge = crate::bridge::here().ok();
    crate::make_skill::api(method, params, &i, bridge).map_err(failed)
}

fn proposals(shared: &Shared, method: &str, params: &Value) -> Result<Value, RpcError> {
    if method == "release" {
        let path = param(params, "path")?;
        let released = shared.conformance.lock().map_err(failed)?.release(path);
        return Ok(json!(released));
    }
    let store = shared
        .store
        .as_ref()
        .ok_or_else(|| failed("this service keeps no proposals"))?;
    let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
    match method {
        // Automatic fixes drafted on request (F22): all of them, or one check's.
        "draft_fixes" => {
            let checks = strings(params, "checks");
            let report = latest_checks(shared)?;
            let created = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            crate::conform::draft(shared, &report, checks.as_deref(), &created).map_err(failed)
        }
        "proposals" => {
            let list = store.list().map_err(failed)?;
            Ok(json!(
                list.iter()
                    .map(|s| saved_json(s, false))
                    .collect::<Vec<_>>()
            ))
        }
        "proposal" => {
            let saved = open(shared, store.load(param(params, "id")?).map_err(failed)?)?;
            let mut v = saved_json(&saved, true);
            // Review context (plan 12, D136), built against the workspace as it is now.
            if let Ok(p) = saved.proposal() {
                let edits: Vec<sy_route::review::Edit> = p
                    .effective()
                    .map(|c| sy_route::review::Edit {
                        path: &c.path,
                        before: &c.before,
                        after: &c.after,
                    })
                    .collect();
                let mut context = sy_route::review::context(&root, &edits);
                // A harness change brings its own: what changes, where it relaxes the gate, and
                // which recent runs it would change (plan 12 §3).
                if sy_harness::review::touches_harness(&edits) {
                    let layout = shared.index.lock().map_err(failed)?.layout().clone();
                    if let (Ok(ws), Ok(runs)) = (
                        sy_harness::Workspace::open(&root, layout),
                        harness_runs(&root),
                    ) {
                        let at = chrono::Local::now()
                            .to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                        context = sy_harness::review::merge(
                            context,
                            sy_harness::review::context(&ws, &runs, &edits, &at),
                        );
                    }
                }
                v["context"] = json!(context);
            }
            Ok(v)
        }
        "apply" => {
            let commit = params
                .get("commit")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            apply_saved(shared, param(params, "id")?, commit)
        }
        // D192: an applied proposal whose commit was refused, committed again once the cause is
        // fixed. Its files keep the fixes meanwhile, unstaged.
        "commit" => {
            let mut saved = store.load(param(params, "id")?).map_err(failed)?;
            if saved.state != State::Applied {
                return Err(failed(format!("{} isn't applied", saved.id)));
            }
            if saved.commit.is_some() {
                return Err(failed(format!("{} is already committed", saved.id)));
            }
            let root = shared.index.lock().map_err(failed)?.root().to_path_buf();
            commit_saved(shared, &root, &mut saved)?;
            let mut v = saved_json(&saved, false);
            v["commit"] = json!(saved.commit);
            if let Some(e) = &saved.commit_error {
                v["commit_error"] = json!(e);
            }
            Ok(v)
        }
        "undo" => {
            let saved = match params.get("id").and_then(Value::as_str) {
                Some(id) => store.load(id).map_err(failed)?,
                None => store
                    .list()
                    .map_err(failed)?
                    .into_iter()
                    .rev()
                    .find(|s| s.state == State::Applied)
                    .ok_or_else(|| failed("no applied proposal to undo"))?,
            };
            if saved.state != State::Applied {
                return Err(failed(format!("{} isn't applied", saved.id)));
            }
            let mut saved = open(shared, saved)?;
            // The ledger is append-only: its row gets a closing verdict (L1.5).
            crate::reviewed::undo(&root, &saved)
                .map_err(|e| failed(format!("nothing written: {e}")))?;
            // Your own undo: the files going back aren't another writer fighting the fix.
            let mut c = shared.conformance.lock().map_err(failed)?;
            for path in &saved.written {
                c.forget(path);
            }
            drop(c);
            saved.state = State::Undone;
            store.update(&saved).map_err(failed)?;
            Ok(saved_json(&saved, false))
        }
        _ => {
            let mut saved = store.load(param(params, "id")?).map_err(failed)?;
            if saved.state != State::Proposed {
                return Err(failed(format!("{} isn't waiting for review", saved.id)));
            }
            saved.state = State::Dismissed;
            store.update(&saved).map_err(failed)?;
            Ok(saved_json(&saved, false))
        }
    }
}

/// Reads one line as a request and answers it. Notifications from a client (no `id`) get no answer.
pub fn handle_line(shared: &Shared, session: &mut Session, line: &str) -> Option<String> {
    match serde_json::from_str::<Request>(line) {
        Ok(req) => {
            let result = dispatch(shared, session, &req);
            req.id.as_ref().map(|id| answer(id, result))
        }
        Err(e) => Some(answer(
            &Value::Null,
            Err(RpcError::new(RpcError::PARSE, e.to_string())),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared() -> (tempfile::TempDir, Shared) {
        let ws = tempfile::tempdir().unwrap();
        std::fs::write(ws.path().join("AGENTS.md"), "# A\n").unwrap();
        let layout = sy_model::layout::Layout::from_json(
            r#"{"name": "t", "layout": [{"match": "AGENTS.md", "type": "workspace"}], "exclude": []}"#,
        )
        .unwrap();
        let mut ix = Index::open_in_memory(ws.path(), layout).unwrap();
        ix.refresh().unwrap();
        (ws, Shared::new(Arc::new(Mutex::new(ix))))
    }

    fn call(shared: &Shared, session: &mut Session, line: &str) -> Value {
        serde_json::from_str(&handle_line(shared, session, line).unwrap()).unwrap()
    }

    #[test]
    fn watch_findings_join_healths_issues_as_decisions() {
        let ws = tempfile::tempdir().unwrap();
        std::fs::write(ws.path().join("AGENTS.md"), "# Contract\n").unwrap();
        let layout = sy_model::layout::Layout::from_json(crate::settings::DEFAULT_LAYOUT).unwrap();
        let mut ix = Index::open_in_memory(ws.path(), layout).unwrap();
        ix.refresh().unwrap();
        let shared = Shared::new(Arc::new(Mutex::new(ix)));
        *shared.watch.lock().unwrap() = Some(sy_access::watch::Report {
            at: 0,
            findings: vec![sy_access::watch::Finding {
                key: "watch.gh-token/github.com/snds".into(),
                check: "watch.gh-token".into(),
                level: sy_access::watch::Level::High,
                summary: "gh can't sign in to github.com as snds".into(),
                fix: "gh auth login --hostname github.com --git-protocol https --web".into(),
            }],
            ran: vec!["watch.gh-token".into()],
            skipped: vec![],
        });
        let mut s = Session::default();
        call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"hello","params":{"api":1}}"#,
        );
        let o = call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":2,"method":"overview"}"#,
        );
        let issues = o["result"]["issues"].as_array().unwrap();
        let w = issues
            .iter()
            .find(|i| i["check"] == "watch.gh-token")
            .unwrap();
        assert_eq!(w["severity"], "high");
        assert_eq!(w["fix_kind"], "decide");
        assert_eq!(w["nodes"], serde_json::json!([]));
    }

    #[test]
    fn overview_reports_coverage_and_issues() {
        let ws = tempfile::tempdir().unwrap();
        let r = ws.path();
        std::fs::create_dir_all(r.join("06-context/memory")).unwrap();
        std::fs::create_dir_all(r.join("07-projects/other/.git")).unwrap();
        std::fs::write(r.join("AGENTS.md"), "# Contract\n").unwrap();
        std::fs::write(
            r.join("06-context/memory/bad.md"),
            "---\ndescription: @x\n---\n",
        )
        .unwrap();
        let layout = sy_model::layout::Layout::from_json(crate::settings::DEFAULT_LAYOUT).unwrap();
        let mut ix = Index::open_in_memory(r, layout).unwrap();
        ix.refresh().unwrap();
        let shared = Shared::new(Arc::new(Mutex::new(ix)));
        let mut s = Session::default();
        call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"hello","params":{"api":1}}"#,
        );
        let o = call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":2,"method":"overview"}"#,
        );
        let o = &o["result"];
        assert_eq!(
            (
                o["coverage"]["files"].as_u64(),
                o["coverage"]["nested_repos"].as_u64()
            ),
            (Some(2), Some(1))
        );
        let checks: Vec<&str> = o["issues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["check"].as_str().unwrap())
            .collect();
        // Most severe first. AGENTS.md has no ID yet: before migration that's one grouped item (D88).
        assert_eq!(
            checks,
            [
                "structure.schema",
                "coverage.should-move",
                "identity.present"
            ]
        );
        assert_eq!(o["migrated"], false);
    }

    #[test]
    fn hello_first_then_methods() {
        let (_ws, shared) = shared();
        let mut s = Session::default();
        let early = call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"status"}"#,
        );
        assert_eq!(early["error"]["code"], RpcError::INVALID);
        let wrong = call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":2,"method":"hello","params":{"api":9}}"#,
        );
        assert_eq!(wrong["error"]["code"], RpcError::BAD_PARAMS);
        let hi = call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":3,"method":"hello","params":{"api":1}}"#,
        );
        assert_eq!(hi["result"]["api"], 1);
        let o = call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":4,"method":"overview"}"#,
        );
        assert_eq!(o["result"]["coverage"]["files"], 1, "{o}");
        assert_eq!(o["id"], 4);
        let none = call(
            &shared,
            &mut s,
            r#"{"jsonrpc":"2.0","id":5,"method":"frobnicate"}"#,
        );
        assert_eq!(none["error"]["code"], RpcError::NO_METHOD);
        let bad = call(&shared, &mut s, "not json");
        assert_eq!(bad["error"]["code"], RpcError::PARSE);
        assert!(handle_line(&shared, &mut s, r#"{"jsonrpc":"2.0","method":"status"}"#).is_none());
    }
}
