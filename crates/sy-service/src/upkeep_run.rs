//! Nightly upkeep, run from here (the plan of 2026-12-28; the workspace's contract is its
//! `nightly-maintenance-recipe.md`, "One list, two runners").
//!
//! - **The workspace owns the steps.** This starts the approved copy of its `upkeep.py`, under
//!   `~/.config/snds-workspace/lib/current`, once a night for each workspace you turned it on for.
//!   The checkout's own copy is never run: nobody approved it.
//! - **One fixed job.** The tool scheduler ([`crate::schedule`]) still refuses every run that
//!   reaches the network. This doesn't loosen it: it can start this tool and nothing else.
//! - **Only where changes land directly.** Upkeep commits and pushes to `main`, so a workspace
//!   whose changes go through review is refused ([`refuse`]).
//! - **Files shared with the workspace's fallback timer**, all in `~/.config/snds-workspace`: a row
//!   in `upkeep-owner.json` tells the timer to stand down, `upkeep-settings.json` holds the network
//!   switches, and `telemetry/upkeep.json` holds each run's results. The tool takes its own lock.
//! - **What a person approves** is the device's approved tools, through the `pin` installer (D147).
//!   Steps that wait for it are named here with what they run, change and reach.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use chrono::{DateTime, FixedOffset, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sy_check::tools::{self, Output, Plan, Policy, RunResult, Safety};
use sy_plan::scan::find_claude;

use crate::nightly::{Awake, State};
use crate::upkeep_helper as helper;

/// How often the service looks for a night that's due.
pub const TICK: Duration = Duration::from_secs(60);
/// The longest a run may take. The tool limits every step itself (the full workspace check alone
/// may take 45 minutes), so this only stops one that hangs outside its steps.
const LIMIT_S: u64 = 4 * 3600;
/// When it runs until the person picks a time: the fallback timer's own.
const AT: &str = "03:30";
/// This device's list of workspaces with upkeep on, in the app's data folder.
const FILE: &str = "nightly.json";
pub(crate) const TOOL: &str = "09-tools/upkeep.py";
/// How the tool's line about waiting steps starts.
const HELD_NOTICE: &str = "New or changed upkeep steps wait";
/// How the tool's line about the helper's questions starts and goes on.
const HELPER_NOTICE: (&str, &str) = ("Connections: ", " for a helper agent");
const STEPS: &str = "02-shared-references/upkeep-steps.json";

/// The runs under way, by workspace, so the page can say so and a second isn't started here.
static RUNNING: LazyLock<Mutex<BTreeSet<PathBuf>>> = LazyLock::new(Mutex::default);
/// Why each workspace's latest run here stopped early, when it did: such a run may leave no report.
static STOPPED: LazyLock<Mutex<BTreeMap<PathBuf, String>>> = LazyLock::new(Mutex::default);
/// Held while [`FILE`] is read, changed and saved.
static SAVING: Mutex<()> = Mutex::new(());

/// The shared folders whose workspaces were handed back for good ([`leave`]), so the last looks
/// before the service quits don't claim them again. Held while an owner row is claimed.
static LEFT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// The folders this works in.
#[derive(Debug, Clone)]
pub struct Places {
    /// The app's data folder.
    pub data: PathBuf,
    /// `~/.config/snds-workspace`, shared with the workspace's own tools.
    pub base: PathBuf,
}

impl Places {
    pub fn here() -> Option<Places> {
        Some(Places {
            data: crate::settings::data_dir()?,
            base: directories::UserDirs::new()?
                .home_dir()
                .join(".config")
                .join("snds-workspace"),
        })
    }

    pub(crate) fn current(&self) -> PathBuf {
        self.base.join("lib").join("current")
    }
}

/// The folder as the disk names it, in the form the workspace's tool and git take.
fn real(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).map_or_else(|_| p.to_path_buf(), |r| sy_session::for_git(&r).into())
}

pub(crate) fn read_json(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    crate::prefs::write_atomic(path, &format!("{text}\n"))
}

// ------------------------------------------------------------------ the approved tools

/// Whether this device's approved tools can run upkeep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "UpkeepTools")]
pub enum Tools {
    Ready,
    /// Approved before upkeep's steps were a list: they need the update.
    Old,
    /// Nothing is approved on this device.
    Missing,
}

pub fn tools(at: &Places) -> Tools {
    let lib = at.current();
    if !lib.join(TOOL).is_file() {
        Tools::Missing
    } else if lib.join(STEPS).is_file() {
        Tools::Ready
    } else {
        Tools::Old
    }
}

/// Why upkeep can't run in a workspace at all, whatever the switches say.
pub fn refuse(access: &Path, root: &Path) -> Result<(), String> {
    use sy_access::workspaces::{DIRECT, get};
    if !root.join(STEPS).is_file() {
        return Err("This workspace has no nightly steps.".into());
    }
    match get(access, root)? {
        Some(w) if w.conduct == DIRECT => Ok(()),
        Some(_) => Err("Changes here go through review, and upkeep saves straight to main.".into()),
        None => Err("Say what this workspace is used for first, in Settings, Workspace.".into()),
    }
}

// ------------------------------------------------------------------ the network switches

/// What upkeep may reach on this device. Both are on until a person changes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "UpkeepNetwork")]
pub struct Network {
    pub github: bool,
    pub trackers: bool,
}

fn network_file(at: &Places) -> PathBuf {
    at.base.join("upkeep-settings.json")
}

/// The saved switches, read as `upkeep.py` reads them: no file means both on, and a file that
/// can't be read means both off.
pub fn network(at: &Places) -> Network {
    let text = match std::fs::read_to_string(network_file(at)) {
        Ok(t) => t,
        Err(e) => {
            let on = e.kind() == std::io::ErrorKind::NotFound;
            return Network {
                github: on,
                trackers: on,
            };
        }
    };
    let saved: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let one = |k: &str| match saved["network"].as_object()?.get(k) {
        None => Some(true),
        Some(v) => v.as_bool(),
    };
    match (one("github"), one("trackers")) {
        (Some(github), Some(trackers)) => Network { github, trackers },
        _ => Network {
            github: false,
            trackers: false,
        },
    }
}

/// Saves the switches, keeping anything else in the file.
pub fn set_network(at: &Places, to: Network) -> Result<(), String> {
    let mut saved = match read_json(&network_file(at)) {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    saved.insert("schema_version".into(), json!(1));
    saved.insert("network".into(), json!(to));
    write_json(&network_file(at), &saved)
}

// ------------------------------------------------------------------ the owner rows

fn owner_file(at: &Places) -> PathBuf {
    at.base.join("upkeep-owner.json")
}

fn is_row_for(row: &Value, root: &Path) -> bool {
    row["root"]
        .as_str()
        .is_some_and(|r| real(Path::new(r)) == real(root))
}

fn is_ours(row: &Value) -> bool {
    row["owner"] == "synapse"
}

/// Rewrites the owner rows; the file goes when none are left.
fn owners(at: &Places, change: impl FnOnce(&mut Vec<Value>)) -> Result<(), String> {
    let file = owner_file(at);
    let before = match read_json(&file)["workspaces"].take() {
        Value::Array(rows) => rows,
        _ => vec![],
    };
    let mut rows = before.clone();
    change(&mut rows);
    if rows == before {
        return Ok(());
    }
    if rows.is_empty() {
        return std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()));
    }
    write_json(&file, &json!({"schema_version": 1, "workspaces": rows}))
}

/// Tells the fallback timer that upkeep here is ours. `since` is written once: the timer counts its
/// 36 hours from it, so a fresh one at every look would keep the timer away for good.
fn claim(at: &Places, root: &Path, since: DateTime<FixedOffset>) -> Result<(), String> {
    let left = LEFT.lock().map_err(|e| e.to_string())?;
    if left.contains(&at.base) {
        return Ok(());
    }
    owners(at, |rows| {
        if !rows.iter().any(|r| is_row_for(r, root) && is_ours(r)) {
            rows.retain(|r| !is_row_for(r, root));
            rows.push(json!({
                "root": real(root), "owner": "synapse", "since": since.timestamp(),
            }));
        }
    })
}

/// Hands one workspace back to the fallback timer.
fn release(at: &Places, root: &Path) -> Result<(), String> {
    owners(at, |rows| {
        rows.retain(|r| !(is_row_for(r, root) && is_ours(r)));
    })
}

/// Hands every workspace back, when the app is uninstalled.
pub fn release_all(at: &Places) -> Result<(), String> {
    owners(at, |rows| rows.retain(|r| !is_ours(r)))
}

/// [`release_all`] from the running service, which is about to quit: nothing is claimed again.
pub fn leave(at: &Places) -> Result<(), String> {
    let mut left = LEFT.lock().map_err(|e| e.to_string())?;
    release_all(at)?;
    left.insert(at.base.clone());
    Ok(())
}

// ------------------------------------------------------------------ the results

/// The latest run of upkeep in a workspace, whoever ran it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "UpkeepReport")]
pub struct Report {
    /// Seconds since 1970.
    #[ts(type = "number")]
    pub at: i64,
    /// What it found that needs a look, in the workspace's own words.
    pub notices: Vec<String>,
    #[serde(skip)]
    held: Vec<String>,
    /// When a run of ours last finished.
    #[serde(skip)]
    finished: Option<i64>,
}

/// A workspace's results. Tools approved before 2026-12-29 write one report for the whole device
/// instead of a row for each workspace; that one is read too.
pub fn report(at: &Places, root: &Path) -> Option<Report> {
    let saved = read_json(&at.base.join("telemetry").join("upkeep.json"));
    let row = match saved["workspaces"].as_array() {
        Some(rows) => rows.iter().find(|r| is_row_for(r, root))?.clone(),
        None if is_row_for(&saved, root) => saved,
        None => return None,
    };
    let words = |k: &str| -> Vec<String> {
        row[k]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().or_else(|| v["text"].as_str()))
            .map(str::to_owned)
            .collect()
    };
    Some(Report {
        at: row["ts"].as_i64()?,
        notices: words("notices"),
        held: words("held"),
        finished: row["finished"]["synapse"].as_i64(),
    })
}

/// A step that waits for the person's OK, with what it would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "UpkeepHeld")]
pub struct Held {
    pub id: String,
    /// What it does, in the workspace's words; none for a check that isn't a step of its own.
    pub does: Option<String>,
    /// Changed since it was approved, rather than new.
    pub changed: bool,
    pub network: Option<String>,
    /// `read-only`, `writes-device`, `writes-workspace` or `writes-remote`.
    pub safety: Option<String>,
    /// The commands it runs.
    pub runs: Vec<String>,
}

pub(crate) fn steps(folder: &Path) -> Vec<Value> {
    match read_json(&folder.join(STEPS))["steps"].take() {
        Value::Array(s) => s,
        _ => vec![],
    }
}

/// The steps that wait for the person: the ones the latest run held back, or all of them while the
/// approved tools can't run any. Once the tools are updated none wait, though the report says so
/// until the next run.
fn held(at: &Places, root: &Path, last: Option<&Report>) -> Vec<Held> {
    if tools(at) != Tools::Ready {
        return steps(root)
            .iter()
            .filter_map(|s| s["id"].as_str())
            .map(|id| held_step(id, root, at))
            .collect();
    }
    let Some(last) = last.filter(|r| !r.held.is_empty()) else {
        return vec![];
    };
    let approved_at = std::fs::symlink_metadata(at.current())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    if approved_at > last.at {
        return vec![];
    }
    last.held.iter().map(|id| held_step(id, root, at)).collect()
}

fn held_step(id: &str, root: &Path, at: &Places) -> Held {
    let is = |s: &Value| s["id"] == id;
    let step = steps(root).into_iter().find(is).unwrap_or(Value::Null);
    let text = |k: &str| step[k].as_str().map(str::to_owned);
    Held {
        id: id.to_owned(),
        does: text("does"),
        changed: steps(&at.current()).iter().any(is),
        network: text("network"),
        safety: text("safety"),
        runs: step["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                let args = r["args"].as_array().into_iter().flatten();
                std::iter::once(&r["tool"])
                    .chain(args)
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect(),
    }
}

// ------------------------------------------------------------------ the workspaces it's on for

/// One workspace with upkeep set up here.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    root: PathBuf,
    on: bool,
    at: String,
    state: State,
    /// The connection helper may go after a run ([`crate::upkeep_helper`]).
    #[serde(default)]
    helper: bool,
    #[serde(default)]
    helper_problem: Option<String>,
    /// The commit from before the helper's oldest one that GitHub doesn't have yet.
    #[serde(default)]
    helper_unsent: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    workspaces: Vec<Entry>,
}

fn clock(hhmm: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(hhmm.trim(), "%H:%M").ok()
}

/// The saved list. A file that doesn't parse is an error, so it's never saved over.
fn load(at: &Places) -> Result<Saved, String> {
    let file = at.data.join(FILE);
    match std::fs::read_to_string(&file) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// Changes one workspace's entry, making it when there's none.
fn update(
    at: &Places,
    root: &Path,
    now: DateTime<FixedOffset>,
    change: impl FnOnce(&mut Entry),
) -> Result<Entry, String> {
    let _one = SAVING.lock().map_err(|e| e.to_string())?;
    let mut saved = load(at)?;
    let root = real(root);
    let i = match saved.workspaces.iter().position(|e| e.root == root) {
        Some(i) => i,
        None => {
            saved.workspaces.push(Entry {
                root,
                on: false,
                at: AT.into(),
                state: State::new(now),
                helper: false,
                helper_problem: None,
                helper_unsent: None,
            });
            saved.workspaces.len() - 1
        }
    };
    change(&mut saved.workspaces[i]);
    let entry = saved.workspaces[i].clone();
    write_json(&at.data.join(FILE), &saved)?;
    Ok(entry)
}

/// Turns nightly upkeep on or off for a workspace, or moves its time.
pub fn set(
    at: &Places,
    root: &Path,
    on: Option<bool>,
    time: Option<&str>,
    now: DateTime<FixedOffset>,
) -> Result<(), String> {
    if let Some(t) = time
        && clock(t).is_none()
    {
        return Err(format!("{t} isn't a time such as 03:30"));
    }
    let entry = update(at, root, now, |e| {
        if on == Some(true) && !e.on {
            e.state = State::new(now); // the nights before now aren't owed
        }
        e.on = on.unwrap_or(e.on);
        if let Some(t) = time {
            e.at = t.trim().to_owned();
        }
    })?;
    if entry.on && tools(at) == Tools::Ready {
        claim(at, root, now)
    } else {
        release(at, root)
    }
}

/// Lets the connection helper go after a run here, or stops it.
pub fn set_helper(
    at: &Places,
    root: &Path,
    on: bool,
    now: DateTime<FixedOffset>,
) -> Result<(), String> {
    update(at, root, now, |e| {
        e.helper = on;
        e.helper_problem = None;
    })
    .map(drop)
}

pub(crate) fn unsent(at: &Places, root: &Path) -> Option<String> {
    let root = real(root);
    let saved = load(at).ok()?.workspaces;
    saved.into_iter().find(|e| e.root == root)?.helper_unsent
}

pub(crate) fn set_unsent(
    at: &Places,
    root: &Path,
    from: Option<String>,
    now: DateTime<FixedOffset>,
) -> Result<(), String> {
    update(at, root, now, |e| e.helper_unsent = from).map(drop)
}

// ------------------------------------------------------------------ the page

/// The Upkeep page's nightly half.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export, rename = "Upkeep")]
pub struct View {
    pub automatic: bool,
    /// "03:30", on this device's clock.
    pub at: String,
    pub network: Network,
    pub running: bool,
    pub tools: Tools,
    /// Why this workspace can't have nightly upkeep, when it can't.
    pub refused: Option<String>,
    /// Why the latest run here stopped early, when it did.
    pub stopped: Option<String>,
    pub last: Option<Report>,
    pub held: Vec<Held>,
    /// Whether every installer the workspace marks as backed up may run without asking (D147);
    /// none when it marks no installer so.
    pub fix_safe: Option<bool>,
    /// None when the workspace has no such helper, or can't have upkeep.
    pub helper: Option<helper::View>,
    /// Whether the service starts at login; without it, a restart ends nightly upkeep.
    pub starts: bool,
}

/// The installers the workspace marks `backed-up` in its `APP_RISK` table, read as text, never run.
pub fn backed_up(installers: &str) -> Vec<String> {
    let Some((_, table)) = installers.split_once("APP_RISK = {") else {
        return vec![];
    };
    let table = table.split('}').next().unwrap_or_default();
    table
        .split(',')
        .filter_map(|pair| pair.split_once(':'))
        .filter(|(_, risk)| risk.trim().trim_matches('"') == "backed-up")
        .map(|(name, _)| name.trim().trim_matches('"').to_owned())
        .collect()
}

fn safe_installers(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join(sy_access::setup::INSTALLERS))
        .map_or_else(|_| vec![], |t| backed_up(&t))
}

fn fix_safe(root: &Path, setup: &Path) -> Option<bool> {
    let names = safe_installers(root);
    if names.is_empty() {
        return None;
    }
    let print = sy_access::setup::fingerprint(root)?;
    let given = sy_access::setup::permissions(setup);
    Some(names.iter().all(|n| {
        given
            .iter()
            .any(|p| p.installer == *n && p.fingerprint == print)
    }))
}

/// Gives or takes back the standing permission of every backed-up installer. The access crate
/// checks each one's risk again before it gives anything.
pub fn set_fix_safe(
    root: &Path,
    setup: &Path,
    env: &sy_access::Env,
    on: bool,
) -> Result<(), String> {
    for name in safe_installers(root) {
        sy_access::setup::permit(root, setup, env, &name, on)?;
    }
    Ok(())
}

pub fn view(
    at: &Places,
    access: &Path,
    setup: &Path,
    root: &Path,
    starts: bool,
) -> Result<View, String> {
    let root = real(root);
    let entry = load(at)?.workspaces.into_iter().find(|e| e.root == root);
    let mut last = report(at, &root);
    let held = held(at, &root, last.as_ref());
    // The page names the waiting steps itself.
    if let Some(r) = &mut last {
        r.notices.retain(|n| !n.starts_with(HELD_NOTICE));
    }
    let refused = refuse(access, &root).err();
    let (on, problem) = entry
        .as_ref()
        .map_or((false, None), |e| (e.helper, e.helper_problem.clone()));
    let helper = helper::view(at, &root, on, problem).filter(|_| refused.is_none());
    // Nor does it ask the person for what the helper does.
    if let (Some(r), Some(h)) = (&mut last, &helper)
        && h.on
        && h.refused.is_none()
    {
        r.notices.retain(|n| !is_for_helper(n));
    }
    Ok(View {
        starts,
        helper,
        automatic: entry.as_ref().is_some_and(|e| e.on),
        at: entry.map_or_else(|| AT.to_owned(), |e| e.at),
        network: network(at),
        running: RUNNING.lock().is_ok_and(|r| r.contains(&root)),
        stopped: STOPPED.lock().ok().and_then(|s| s.get(&root).cloned()),
        tools: tools(at),
        held: if refused.is_some() { vec![] } else { held },
        refused,
        fix_safe: fix_safe(&root, setup),
        last,
    })
}

// ------------------------------------------------------------------ a run

fn is_for_helper(notice: &str) -> bool {
    notice.starts_with(HELPER_NOTICE.0) && notice.contains(HELPER_NOTICE.1)
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// It went through its steps. What needs a look is in the report.
    Finished,
    /// Another run had this workspace, so it did nothing.
    StoodDown,
    /// It stopped before its steps, or didn't answer.
    Stopped(String),
}

/// What the run's JSON says about how it ended.
fn ended(answer: Option<&Value>) -> Option<Ended> {
    let v = answer?.as_object()?;
    if v.get("stood_down").is_some_and(|s| !s.is_null()) {
        return Some(Ended::StoodDown);
    }
    let stop = v
        .get("steps")?
        .as_array()?
        .iter()
        .find(|s| s["step"] == "preflight" && s["ok"] == false);
    Some(stop.map_or(Ended::Finished, |s| {
        Ended::Stopped(s["note"].as_str().unwrap_or("it stopped early").to_owned())
    }))
}

/// Where the tool finds git, gh and Python: the workspace's own first, then Homebrew's, as the
/// workspace's scheduled jobs do, then what this service has. An app opened from the Dock or at
/// sign-in has a short PATH.
fn path(at: &Places) -> OsString {
    let mut dirs = vec![at.base.join("bin")];
    if cfg!(unix) {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    let own = std::env::var_os("PATH").unwrap_or_default();
    dirs.extend(std::env::split_paths(&own));
    std::env::join_paths(dirs).unwrap_or(own)
}

/// Runs one program of the workspace's upkeep from its folder, and waits for it.
pub(crate) fn start(
    at: &Places,
    root: &Path,
    program: &str,
    args: &[&str],
    (safety, output): (Safety, Output),
    timeout_s: u64,
    more: &[(&str, OsString)],
) -> Result<RunResult, String> {
    let plan = Plan {
        tool: "upkeep".into(),
        run: "synapse".into(),
        program: program.into(),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        network: safety == Safety::WritesOutside,
        safety,
        output,
        timeout_s,
    };
    // No key or token goes in; git's own sign-in over SSH needs the agent's address.
    let policy = Policy {
        allow_write: true,
        trusted: true,
        minimal_env: true,
    };
    let mut env = vec![("PATH", path(at))];
    if let Some(sock) = std::env::var_os("SSH_AUTH_SOCK") {
        env.push(("SSH_AUTH_SOCK", sock));
    }
    env.extend(more.iter().cloned());
    tools::execute_with(root, &plan, policy, &env)
}

/// Runs the approved tool in a workspace and waits for it.
fn execute(at: &Places, root: &Path) -> Ended {
    if tools(at) != Tools::Ready {
        return Ended::Stopped("this device's approved tools need an update".into());
    }
    let tool = at.current().join(TOOL).display().to_string();
    let folder = root.display().to_string();
    let args = [&tool, "run", "--by", "synapse", "--root", &folder, "--json"];
    let python = if cfg!(windows) { "python" } else { "python3" };
    let how = (Safety::WritesOutside, Output::Json);
    match start(at, root, python, &args, how, LIMIT_S, &[]) {
        Err(e) => Ended::Stopped(e),
        Ok(r) if r.timed_out => Ended::Stopped("it took too long".into()),
        Ok(r) => ended(r.json.as_ref()).unwrap_or_else(|| {
            let why = r.stderr.lines().rev().find(|l| !l.trim().is_empty());
            Ended::Stopped(why.unwrap_or("it gave no answer").trim().to_owned())
        }),
    }
}

/// Holds a workspace's place in [`RUNNING`] for as long as it lives.
struct Turn(PathBuf);

impl Turn {
    /// None when a run is under way there already.
    fn take(root: &Path) -> Option<Turn> {
        let root = real(root);
        RUNNING
            .lock()
            .ok()?
            .insert(root.clone())
            .then_some(Turn(root))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if let Ok(mut r) = RUNNING.lock() {
            r.remove(&self.0);
        }
    }
}

/// One run that ended, for the caller to tell.
#[derive(Debug, Clone)]
pub struct Ran {
    pub root: PathBuf,
    pub ended: Ended,
    /// What needs a look now and didn't after the run before.
    pub news: Vec<String>,
    /// How many skills the connection helper added phrases to.
    pub helped: usize,
}

/// The connection helper's part, after a run that finished. None when its
/// questions still wait.
fn help(
    at: &Places,
    root: &Path,
    claude: Option<&Path>,
    now: DateTime<FixedOffset>,
) -> Result<Option<usize>, String> {
    let got = helper::run(at, root, claude, now);
    update(at, root, now, |e| {
        e.helper_problem = match &got {
            Ok(_) => None,
            Err(helper::Fail::Other(why)) => Some(why.clone()),
            Err(helper::Fail::Armed) => {
                e.helper = false;
                Some("Claude Code can't start without tools here, so this was turned off.".into())
            }
        }
    })?;
    Ok(got.unwrap_or(None))
}

/// Takes back what the helper added to a skill, in the background: the workspace tests itself first.
pub fn undo_now(
    at: Places,
    access: &Path,
    root: &Path,
    skill: String,
    now: DateTime<FixedOffset>,
) -> Result<(), String> {
    refuse(access, root)?;
    let turn = Turn::take(root).ok_or("Upkeep is already running.")?;
    std::thread::spawn(move || {
        let problem = helper::undo(&at, &turn.0, &skill, now).err();
        if let Err(e) = update(&at, &turn.0, now, |e| e.helper_problem = problem) {
            eprintln!("sy-service: upkeep: {e}");
        }
    });
    Ok(())
}

fn run(
    at: &Places,
    turn: Turn,
    claude: Option<&Path>,
    now: DateTime<FixedOffset>,
) -> Result<Ran, String> {
    let root = turn.0.clone();
    let before = report(at, &root).map_or_else(Vec::new, |r| r.notices);
    // Saved before it starts, so a crash or a quit during it still counts as a try.
    update(at, &root, now, |e| {
        if let Some(t) = clock(&e.at) {
            e.state.start(now, t);
        }
    })?;
    // Upkeep can't replay the helper's commit, so one still here goes first.
    if unsent(at, &root).is_some() {
        let problem = helper::send(at, &root, now).err();
        update(at, &root, now, |e| e.helper_problem = problem)?;
    }
    let ended = execute(at, &root);
    if let Ok(mut s) = STOPPED.lock() {
        match &ended {
            Ended::Stopped(why) => drop(s.insert(root.clone(), why.clone())),
            _ => drop(s.remove(&root)),
        }
    }
    let entry = update(at, &root, now, |e| match &ended {
        Ended::Finished => e.state.finish(),
        Ended::StoodDown => e.state.stood_down(),
        Ended::Stopped(_) => {}
    })?;
    let helped = if entry.helper && ended == Ended::Finished {
        help(at, &root, claude, now)?
    } else {
        None
    };
    let news = match ended {
        Ended::StoodDown => vec![],
        _ => report(at, &root)
            .map_or_else(Vec::new, |r| r.notices)
            .into_iter()
            .filter(|n| !before.contains(n) && !(helped.is_some() && is_for_helper(n)))
            .collect(),
    };
    Ok(Ran {
        root,
        ended,
        news,
        helped: helped.unwrap_or(0),
    })
}

/// Starts a run because the person asked, in the background. `done` hears how it ended.
pub fn run_now(
    at: Places,
    access: &Path,
    root: &Path,
    now: DateTime<FixedOffset>,
    done: impl FnOnce(Result<Ran, String>) + Send + 'static,
) -> Result<(), String> {
    refuse(access, root)?;
    if tools(&at) != Tools::Ready {
        return Err("This device's approved tools need an update first.".into());
    }
    let turn = Turn::take(root).ok_or("Upkeep is already running.")?;
    std::thread::spawn(move || done(run(&at, turn, find_claude().as_deref(), now)));
    Ok(())
}

/// One look: runs what's due, one workspace after another, and keeps the owner rows true. A
/// workspace that can't run here is handed back to the fallback timer.
pub fn tick(
    at: &Places,
    access: &Path,
    awake: &mut Awake,
    now: impl Fn() -> DateTime<FixedOffset>,
) -> Vec<Result<Ran, String>> {
    let up = awake.look(now());
    let saved = match load(at) {
        Ok(s) => s,
        Err(e) => return vec![Err(e)],
    };
    let mut out = Vec::new();
    for mut e in saved.workspaces.into_iter().filter(|e| e.on) {
        if tools(at) != Tools::Ready || refuse(access, &e.root).is_err() {
            out.extend(release(at, &e.root).err().map(Err));
            continue;
        }
        let when = now();
        out.extend(claim(at, &e.root, when).err().map(Err));
        // The results file outlives this service: a run it lost sight of still counts.
        if let Some(f) = report(at, &e.root)
            .and_then(|r| r.finished)
            .and_then(|s| when.timezone().timestamp_opt(s, 0).single())
        {
            e.state.finished = e.state.finished.max(Some(f));
        }
        let Some(time) = clock(&e.at) else { continue };
        if e.state.due(when, time, up)
            && let Some(turn) = Turn::take(&e.root)
        {
            out.push(run(at, turn, find_claude().as_deref(), when));
        }
    }
    // A run can take an hour; that gap wasn't a sleep.
    awake.stayed_up(now());
    out
}

/// What the service's notice says about a run, when something new needs a look.
pub fn event(ran: &Ran) -> Option<Value> {
    (!ran.news.is_empty()).then(|| json!({"found": ran.news}))
}

#[cfg(test)]
#[path = "upkeep_run_tests.rs"]
mod tests;
