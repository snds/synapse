//! The tray service's core (Stage 2 item 2, docs/stage-2/STAGE-2.md): the file watcher, the live
//! index and the scheduler. The library has no user interface and no Tauri dependency. The service
//! program (`main.rs`) runs it in a process of its own, with the tray (D91).
//!
//! - [`watch`]: native file events, gathered into batches.
//! - [`live`]: a batch applied to the index, and what changed.
//! - [`parser`]: the live parser (Stage L item L3.1): only what changed is re-read, moves are
//!   seen as moves, and the dialect is re-checked when the workspace's shape changes.
//! - [`source_watch`]: the sources read in place, each watched and re-listed into the one index
//!   when it changes (Stage L item L3.2).
//! - [`schedule`]: tool runs on a schedule, paused when a tool's files change.
//! - [`runs`]: the workspace's tools run from Health, in the background, with results as issues.
//! - [`api`] and [`server`]: the local API (D96), its methods and its transport.
//! - [`mcp`]: the MCP tool surface v2 (Stage L item L1.1): ten tools, each tagged read-only,
//!   creates or destructive (D249), served with `rmcp`.
//! - [`guard`]: the destructive-tool guard's ask (L1.6, X4): an MCP tool waits here for the
//!   app's answer, and only the app may give it.
//! - [`bridge`]: the agent bridge (Stage L item L1.2): Claude Code, the Agent SDK, Codex CLI,
//!   Ollama and any MCP client, each on its own account, with the MCP tools attached.
//! - [`listener`]: the sources' listener (Stage L item L2.3), once a minute, each source at its
//!   own interval; changes go to its inbox, never into the workspace.
//! - [`remote`]: remote context, a read-only door for a task on another machine (off by default).
//! - [`conform`]: fixes drafted when files change, and the guard against fighting other writers.
//! - [`lock`]: the device data key's provider and the lock state (D93).
//! - [`views`]: what the screens show: batons, skills, the load simulator.
//! - [`region`]: which locale and time zone show values on this device.
//! - [`settings`], [`status`], [`icon`] and [`autostart`]: what the service program (`main.rs`)
//!   shares with the app, shows in the tray, and needs to start at login.

pub mod agentfix;
pub mod api;

/// The build this program came from (build.rs): its commit and committer time in UTC, or
/// "unknown" outside a git checkout. The app and the service carry the same stamp from one build.
pub mod build {
    pub const COMMIT: &str = env!("SY_BUILD_COMMIT");
    pub const COMMIT_TIME: &str = env!("SY_BUILD_COMMIT_TIME");
}
/// The adopt gate (Stage L item L2.4): preview, scans, consent, one proposal.
pub mod adopt;
pub mod author;
pub mod autostart;
/// The agent bridge (Stage L item L1.2): connected agent apps, each on its own account.
pub mod bridge;
pub mod cleanup;
pub mod combine;
pub mod commit;
// The Coordination place (Stage L item L5.19, SY-60 to SY-64).
pub mod conform;
pub mod connected;
pub mod coordination;
pub mod corrections;
pub mod creates;
pub mod directions;
pub mod externals;
/// Scheduled lint, live alerts and the weekly digest (Stage L item L7.2, D267).
pub mod filing;
pub mod findings;
pub mod fits;
pub mod gather;
pub mod glance;
// The editor guard: what editors and their plugins changed on their own, and your answer.
pub mod editors;
pub mod growth;
pub mod guard;
pub mod handled;
pub mod helper;
pub mod holding;
pub mod icon;
pub mod imports;
pub mod installs;
// The interview (Stage L item L6.2): the script's next step, said by the agent; the tailored setup.
pub mod interviews;
// Research my public work (Stage L item L6.3): the person's own links, read-only, within a budget.
pub mod keeper;
pub mod last_run;
pub mod left;
pub mod linear_route;
pub mod listener;
pub mod live;
pub mod lock;
pub mod make_skill;
pub mod mcp;
pub mod memory;
pub mod merges;
/// When nightly upkeep runs on this device: the person's time, caught up after sleep.
pub mod nightly;
pub mod notices;
pub mod overrides;
pub mod pairing;
pub mod parser;
pub mod pause;
pub mod prefs;
pub mod profile;
pub mod project;
pub mod project_checks;
pub mod recovery;
pub mod region;
pub mod remote;
pub mod remove;
pub mod research;
pub mod resume;
pub mod reviewed;
pub mod routing;
pub mod runs;
pub mod schedule;
pub mod sealed;
pub mod server;
pub mod sessions;
pub mod settings;
pub mod signins;
pub mod source_watch;
pub mod transcripts;
// The Sources place (Stage L item L2.9): SY-20 to SY-25.
pub mod sources;
pub mod status;
pub mod summaries;
// Sync and the relay, wired in (Stage L item L5.19, SY-71 and SY-72).
pub mod sync;
pub mod transport;
pub mod tray_owner;
pub mod uninstall;
pub mod upkeep;
/// Nightly upkeep: the workspace's approved tool, started from here.
pub mod upkeep_helper;
pub mod upkeep_run;
pub mod views;
pub mod watch;
pub mod workspace;
pub mod workspaces;

use std::sync::{Arc, Mutex};

use sy_index::Index;

/// The running service: the watcher, feeding the shared index. Dropping it stops the watcher.
pub struct Service {
    _watcher: watch::Watcher,
}

impl Service {
    /// Watches the index's workspace. Each batch updates the index, then `on_change` hears what
    /// changed (or why the update failed), on the watcher's thread.
    pub fn start(
        index: Arc<Mutex<Index>>,
        timing: watch::Timing,
        on_change: impl Fn(Result<live::Change, String>) + Send + 'static,
    ) -> Result<Service, String> {
        Service::start_parser(index, timing, parser::Parser::default(), move |u| {
            on_change(u.map(|u| u.change))
        })
    }

    /// [`Service::start`] through the live parser, hearing each batch file by file
    /// ([`parser::Update`]): for directions, summaries and checks (Stage L L3.1).
    pub fn start_parser(
        index: Arc<Mutex<Index>>,
        timing: watch::Timing,
        mut parser: parser::Parser,
        on_update: impl Fn(Result<parser::Update, String>) + Send + 'static,
    ) -> Result<Service, String> {
        let root = index
            .lock()
            .map_err(|e| e.to_string())?
            .root()
            .to_path_buf();
        let watcher = watch::watch(&root, timing, move |batch| {
            let result = index
                .lock()
                .map_err(|e| e.to_string())
                .and_then(|mut ix| parser.apply(&mut ix, &batch));
            on_update(result);
        })?;
        Ok(Service { _watcher: watcher })
    }
}
