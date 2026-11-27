//! The scheduler: workspace tools run on a schedule (D80).
//!
//! - **Each run is safe to leave unattended:** a minimal environment, its whole process tree
//!   stopped at its timeout (Stage 1 security review), and writing runs only when the schedule
//!   says so.
//! - **Only checks that need no agent** (pi-desktop teardown, "agent-run schedules in one place").
//!   Anything that runs an agent belongs in Warpcore's Automations, which pause, ask and show
//!   their work. Asking an agent or a model needs the network, so a run that reaches the network
//!   can't be scheduled here; the minimal environment already leaves out every API key.
//! - **A schedule pauses when its tool changes** (scenario X2). When it's approved, the manifest's
//!   and script's bytes are fingerprinted. If either changes, the schedule pauses until it's
//!   reviewed and approved again.

use std::path::Path;
use std::time::{Duration, SystemTime};

use sy_check::tools::{self, Policy, RunResult, Tool};

/// One scheduled run.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub tool: String,
    /// The run's name; the tool's default when none.
    pub run: Option<String>,
    /// How often, in seconds.
    pub every_s: u64,
    /// May the run write? It still needs the run's own safety to allow it.
    pub allow_write: bool,
    /// The fingerprint of the tool when the schedule was approved.
    pub approved: String,
    /// When it last ran, in seconds since 1970.
    pub last_run: Option<u64>,
}

/// What the scheduler does with an entry now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Due {
    /// Not due yet.
    Wait,
    /// Due: run it.
    Run,
    /// Paused until reviewed, with why.
    Paused(String),
}

/// The tool's manifest and script, fingerprinted together.
pub fn fingerprint(root: &Path, tool: &Tool) -> Result<String, String> {
    let mut h = blake3::Hasher::new();
    for rel in [&tool.manifest_path, &tool.entry_path] {
        let bytes = std::fs::read(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        h.update(rel.as_bytes());
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    Ok(h.finalize().to_hex().to_string())
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether an entry is due, waiting, or paused because its tool is gone or changed.
pub fn due(root: &Path, entry: &Entry, tools: &[Tool], now: SystemTime) -> Due {
    let Some(tool) = tools.iter().find(|t| t.manifest.name == entry.tool) else {
        return Due::Paused(format!("the tool {} is gone", entry.tool));
    };
    if let Some(why) = refuse(tool, entry.run.as_deref()) {
        return Due::Paused(why);
    }
    match fingerprint(root, tool) {
        Ok(f) if f == entry.approved => {}
        Ok(_) => {
            return Due::Paused(format!(
                "{} changed since its schedule was approved; review it",
                entry.tool
            ));
        }
        Err(e) => return Due::Paused(e),
    }
    let next = entry.last_run.map_or(0, |t| t + entry.every_s);
    if secs(now) >= next {
        Due::Run
    } else {
        Due::Wait
    }
}

/// Runs an entry now, unattended: the person's own workspace, a minimal environment, and writes
/// only if the schedule allows them. Updates `last_run`.
pub fn run(
    root: &Path,
    entry: &mut Entry,
    tool: &Tool,
    now: SystemTime,
) -> Result<RunResult, String> {
    let plan = tool.plan(entry.run.as_deref(), &Default::default())?;
    let policy = Policy {
        allow_write: entry.allow_write,
        trusted: true,
        minimal_env: true,
    };
    let result = tools::execute(root, &plan, policy);
    entry.last_run = Some(secs(now));
    result
}

/// Why a run can't be scheduled here, if it can't: it reaches the network.
pub fn refuse(tool: &Tool, run: Option<&str>) -> Option<String> {
    let network = tool
        .traits(run.unwrap_or("default"))
        .map_or(tool.manifest.network, |(_, network, _, _)| network);
    network.then(|| {
        format!(
            "{} reaches the network, so it may ask an agent or a model. Schedule it in Warpcore's Automations instead; this schedule runs only checks that work offline.",
            tool.manifest.name
        )
    })
}

/// An approved entry for a tool, as it is now. A run that reaches the network is refused.
pub fn approve(
    root: &Path,
    tool: &Tool,
    run: Option<&str>,
    every: Duration,
) -> Result<Entry, String> {
    if let Some(why) = refuse(tool, run) {
        return Err(why);
    }
    Ok(Entry {
        tool: tool.manifest.name.clone(),
        run: run.map(str::to_owned),
        every_s: every.as_secs(),
        allow_write: false,
        approved: fingerprint(root, tool)?,
        last_run: None,
    })
}
