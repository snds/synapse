//! The desktop app's Rust side: the window's commands, forwarded to the service through the local
//! API (D91, D96). The service holds the index and runs the checks; the app holds no index of its
//! own, and no secrets.

mod access_lock;
mod approvals;
mod guard;
mod identities;
pub mod pwmanagers;
mod service_health;
mod tray;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_updates::shell::{self as updates_kit, Config, Host, LocalSource};

use serde_json::{Value, json};
use sy_service::server::{self, Client};
use sy_service::settings::data_dir;
use tauri::{Emitter, Manager};

/// The app's visible name, from the brand file at build time (D37).
const BRAND: &str = include_str!("../../../brand/brand.json");

/// The service program. In the Mac app's bundle, the helper app in `Contents/Library/LoginItems`
/// (D91: its own bundle ID, no Dock icon); elsewhere, and in development, beside the app's own
/// executable, where `cargo build` and Windows packaging put it.
fn service_exe() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    if cfg!(target_os = "macos")
        && let Some(helper) = helper_in_bundle(&dir)
    {
        return Some(helper);
    }
    let name = if cfg!(windows) {
        "sy-service.exe"
    } else {
        "sy-service"
    };
    Some(dir.join(name))
}

/// The service inside a Mac app bundle, from the app's `Contents/MacOS`: the first helper app in
/// `Contents/Library/LoginItems` that holds `sy-service`. Its name comes from the brand file at
/// build time, so it's found, not spelled.
fn helper_in_bundle(macos_dir: &std::path::Path) -> Option<PathBuf> {
    let items = macos_dir.parent()?.join("Library").join("LoginItems");
    let mut found: Vec<PathBuf> = std::fs::read_dir(items)
        .ok()?
        .flatten()
        .map(|e| e.path().join("Contents").join("MacOS").join("sy-service"))
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The app's resources folder, set at start-up, for the service it starts.
static RESOURCES: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// A client of the service, starting the service first if it isn't running.
fn connect(client: &str) -> Result<Client, String> {
    let path = server::socket_path(&data_dir().ok_or("no data folder")?);
    if let Ok(c) = Client::connect(&path, client) {
        return Ok(c);
    }
    let exe = service_exe()
        .filter(|p| p.exists())
        .ok_or("the service isn't running, and its program isn't beside the app")?;
    let mut cmd = std::process::Command::new(&exe);
    // Where the bundled matching model is (D273): the service looks there first.
    if let Some(r) = RESOURCES.get() {
        cmd.env("SY_APP_RESOURCES", r);
    }
    cmd.spawn()
        .map_err(|e| format!("can't start the service: {e}"))?;
    let start = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(100));
        match Client::connect(&path, client) {
            Ok(c) => return Ok(c),
            Err(e) if start.elapsed() > Duration::from_secs(15) => {
                return Err(format!("the service didn't start: {e}"));
            }
            Err(_) => {}
        }
    }
}

/// The system's folder picker, opened in `start` (the home folder, as the screen asks), with a
/// button to make a new folder. The folder chosen, or nothing when the person cancels (X16 fixes).
#[tauri::command]
async fn pick_folder(
    app: tauri::AppHandle,
    start: Option<String>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    tauri::async_runtime::spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Choose a folder for the workspace")
            .set_can_create_directories(true);
        if let Some(s) = start.filter(|s| std::path::Path::new(s).is_dir()) {
            d = d.set_directory(s);
        }
        d.blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| format!("the folder picker didn't finish: {e}"))
}

/// The service methods the window may call, and nothing else (threat T2).
const ALLOWED: &[&str] = &[
    "overview",
    "linear.signin",
    "overrides",
    "draft_fixes",
    "agent_fix_estimate",
    "agent_fix",
    "agent_fix_jobs",
    "agent_fix_stop",
    "issue_prompt",
    "issue_question",
    "issue_decide",
    "skills_fit",
    "skills_fitted",
    "agent_entries",
    "agent_tools_keep",
    "agent_tools_remove",
    "hosted_surfaces",
    "hosted_check",
    "integrations",
    "externals_plan",
    "externals_apply",
    "web_base",
    "connected_apps",
    "helper",
    "helper_download",
    "helper_remove",
    "pause_state",
    "run_checks",
    "handled",
    // G14: what Remove takes out. The removal itself is `remove_and_quit`, never the window's.
    "remove_plan",
    "pause",
    "resume",
    "open_url",
    "profile",
    "project_timeline",
    "project_connections",
    "project_work",
    "project_checks",
    "session_pin",
    // Pairing (L5.13, SY-73): the code, the words, the answer, the 24-hour undo, the roster.
    // The workspaces this device knows, opening one, and a new one's default folder (X16 fixes).
    "workspaces",
    "workspace_open",
    // What a workspace is used for, and taking one off this device's list (D278).
    "workspace_update",
    "workspace_forget",
    "create_dest",
    // The first skills drafted from what the person said about their work (X16 fixes).
    "skills_draft",
    "skills_drafted",
    // Fitting the copied skills to the person (D291).
    "skills_fit",
    "skills_fitted",
    "pair_start",
    "pair_state",
    "pair_confirm",
    "pair_cancel",
    "pair_undo",
    "devices",
    // Device removal (L5.18, SY-70).
    "device_remove",
    // A sign-in request from the fallback sign-in page, answered here (L5.16, L5.19).
    "pair_answer",
    // The Coordination place (L5.19, SY-60 to SY-64): live sessions, claims, a collision, handoffs
    // and the family tree; offering and cancelling a handoff.
    "coord_sessions",
    "coord_claims",
    "coord_collision",
    "coord_handoffs",
    "coord_family",
    "handoff_offer",
    "handoff_cancel",
    // Sync and the relay (L5.19, SY-71 and SY-72): the relay choice, the transport, the git bundle
    // store, and the home server's app updates.
    "relay_state",
    "relay_choose",
    "relay_forget",
    "relay_bundles",
    "transport_status",
    "server_check",
    "server_update",
    "server_rollback",
    // Methods the window already calls that L5.15 (SY-74) and L7.3 (SY-52) left off the list.
    "recovery_state",
    "recovery_make",
    "recovery_words",
    "recovery_print",
    "recovery_save",
    "make_skill",
    "make_skill_draft",
    "make_skill_later",
    "project_worklist",
    "work_add",
    "work_view",
    "ask_answer",
    "ask_drop",
    "asks_view",
    "asks_copy",
    "asks_sync",
    "ask_ref",
    "project_tickets",
    "resume_launch",
    "projects",
    "skills",
    "simulate",
    "memory",
    "history",
    "impact",
    "proposals",
    "proposal",
    // The growth loop (Stage L item L7.1, SY-52): each proposal's place in it.
    "growth",
    "apply",
    "commit",
    "undo",
    "dismiss",
    "release",
    "region",
    "agent_apps",
    "load_chain",
    "status",
    "lock_state",
    "lock",
    "unlock",
    "activity",
    "settings",
    "set_region",
    // Preferences with a scope (D149): read the list, set one entry.
    "prefs",
    "set_pref",
    // Its backup in the workspace, and which source a workspace's preferences come from.
    "prefs_backup_status",
    "prefs_backup_now",
    "prefs_choose",
    "autostart",
    "files",
    "file",
    "save",
    "frontmatter",
    "backlinks",
    // Rename or move a note with every link to it: a proposal, applied like any other.
    "rename",
    "scaffold",
    // The editor guard: what editors changed on their own, and the person's answer.
    "editors",
    "editor_diff",
    "editor_revert",
    "editor_allow",
    "editor_allow_end",
    "graph",
    // Health's workspace tools (item 7): list them, start a run, see the runs.
    "tools",
    "tool_run",
    "tool_jobs",
    // The MCP servers the workspace's agent settings name (Tools, canvas v66). Read only.
    "mcp_servers",
    // Import as a new workspace (Stage 3 item 6). A scan starts only with the cost it showed.
    "imports",
    "import_scores",
    "import_prepare",
    "import_scan",
    "import_findings",
    "import_review",
    "import_write",
    "import_fixback",
    // Import into this workspace (Stage 3 item 11): a plan, then one proposal applied whole.
    "merge_plan",
    "merge_apply",
    // The Surface installer (Stage 3 item 12): plan, install as reviewed, uninstall, records.
    "surface_plan",
    "surface_install",
    "surface_uninstall",
    "surface_records",
    // Create (Stage 3 item 9): a profile's files and gate, then the write.
    "create_plan",
    "create_write",
    // Skip to a starter persona or a blank workspace (Stage L item L6.6): the cards, then a choice's plan.
    "start_options",
    "start_plan",
    // Preview and write (L6.7): one catalog item fetched, the grouped preview, the write.
    "start_fetch",
    "start_preview",
    "start_write",
    // Personas & access, read-only (D146): what the device holds, and the handoff hook's answer.
    "access",
    "access_resolve",
    // Identities & access (Stage 4 item 10), read-only: the access process's files and Watch's report.
    "access_identities",
    "access_rules",
    "access_explain",
    "access_activity",
    // Workspace setup (D147): installer status, agents' requests, previews, your approvals and standing permissions.
    "setup",
    "setup_plan",
    "setup_apply",
    "setup_permit",
    "setup_dismiss",
    // Nightly upkeep: its settings and results, the person's changes, a run now, and taking back
    // what its helper added.
    "upkeep",
    "upkeep_set",
    "upkeep_run",
    "upkeep_undo",
    // The Harnesses screen (Stage H, H3): the list and runs, a person's decision on a criterion, and
    // trusting or withdrawing trust in a workspace tool (D140, D143, D144).
    "harnesses",
    "harness_catalog",
    "harness_graph",
    // The last-run view (Stage L item L4.4): a harness's runs from the hub's gate events, read-only.
    "harness_last_run",
    "harness_decide",
    "harness_trust_tool",
    "harness_intent",
    // The agent bridge (Stage L item L1.2): the agent apps and accounts, a check of what a run
    // starts, the entry for any MCP client, and runs (start, follow, stop).
    "bridge_agents",
    "bridge_connect",
    "bridge_disconnect",
    "bridge_check",
    "bridge_entry",
    "bridge_start",
    "bridge_run",
    "bridge_runs",
    "bridge_stop",
    // Connect an agent app through its own sign-in (D274, L6.13): the apps, the four steps, cancel,
    // and who writes suggestions. Synapse never holds the app's password or token.
    "bridge_signin_apps",
    "bridge_signin_begin",
    "bridge_signin_open",
    "bridge_signin_state",
    "bridge_signin_cancel",
    "bridge_writers",
    // Combine through chat (L2.8): an overlap's draft through the bridge, then one proposal.
    "overlap_combine_start",
    "overlap_combine_finish",
    // Findings and the weekly digest (Stage L item L7.2): read-only.
    "findings",
    "digest",
    // The adopt gate (L2.4): preview, then one proposal with every yes (SY-26).
    "adopt_preview",
    "adopt_propose",
    // "Gather what I already know" (Stage L item L1.7): a note or skill drafted from local sources.
    "gather_start",
    "gather_run",
    // Provenance and exact revert (L2.6): where an adopted item came from, and taking it back.
    "adopt_provenance",
    "adopt_revert",
    // Course corrections (Stage L item L3.7, SY-51): read-only.
    "corrections",
    // Harness authoring (Stage L item L4.6, SY-44): read a draft, retire a harness.
    "harness_author_get",
    "harness_retire",
    // The guided interview (Stage L item L6.2, SY-82 and SY-84).
    "interview_next",
    "interview_ask",
    "interview_said",
    "interview_plan",
    // Research my public work (Stage L item L6.3, SY-83).
    "research_links",
    "research_run",
    "research_ask",
    "research_said",
    // "Make this a skill" (Stage L item L7.3, SY-52).
    // The recovery kit (Stage L item L5.15, SY-74).
    // The recovery kit (Stage L item L5.15, SY-74).
    // Import through the holding area (L6.9): the quick look and scan, the sort, the layout map,
    // then each batch through the adopt gate as one proposal (SY-100 to SY-104).
    "holding_look",
    "holding_start",
    "holding_list",
    "holding_get",
    "holding_overrule",
    "holding_layout",
    "holding_connect",
    "holding_preview",
    "holding_promote",
    // The clean-up scan (Stage L item L6.10, SY-53): the scan, one archive proposal for what is
    // ticked, one proposal per move, baton or link, and the person's keeps.
    "cleanup_scan",
    "cleanup_archive",
    "cleanup_propose",
    "cleanup_keep",
    // The routing suite in Health (D134, D276): the full suite now, and the latest run.
    "routing_test",
    "routing_last",
    "recovery_copy",
    // The Sources place (Stage L item L2.9, SY-20 to SY-25): reads, then each change to
    // sources.lock as a proposal; the inbox's read marks and the overlap runs stay in the data folder.
    "sources_list",
    "sources_source",
    "sources_detect",
    "sources_items",
    "sources_inbox",
    "sources_inbox_read",
    "sources_file",
    "sources_overlaps",
    "sources_overlaps_run",
    "sources_refresh",
    "sources_connect",
    "sources_switch",
    "sources_order",
    "sources_prefer",
    "sources_mute",
    "sources_listen",
    "sources_keep_first",
    "sources_drift_keep",
    "sources_drift_put_back",
    // An adopted item's lifecycle (skill sources): each step a proposal.
    "sources_park",
    "sources_unpark",
    "sources_archive",
    "sources_restore",
    "sources_delete",
    "sources_forget",
    "sources_disconnect_ask",
    "sources_disconnect",
    "sources_refetch",
    "sources_export",
    "sources_scan",
    "sources_lock",
    "sources_offered",
    "sources_look",
    "integrations_gallery",
    "integrations_approvals",
    "integrations_approve",
    "integrations_list",
    "integrations_add",
    "integrations_set",
    "integrations_order",
    "integrations_check",
    "integrations_update",
    "integrations_hold",
    "integrations_copies",
    "integrations_remove",
    "sources_drift",
    // The Workspace place (Stage L item L3.10, SY-30 to SY-33): the one index by kind and one
    // item's facts (read-only); summaries (L3.3) and directions (L3.4), whose changes are proposals.
    "workspace_structure",
    "workspace_items",
    "workspace_item",
    "summaries_list",
    "summaries_folder",
    "summaries_propose",
    "summaries_ask",
    "summaries_take",
    "directions_item",
    "directions_check",
    "directions_propose",
];

/// One call to the service's local API, for a method on the list.
#[tauri::command]
async fn api(method: String, params: Value) -> Result<Value, String> {
    if !ALLOWED.contains(&method.as_str()) {
        return Err(format!("the window may not call {method}"));
    }
    let label = method.clone();
    let result =
        tauri::async_runtime::spawn_blocking(move || connect("app")?.call(&method, params))
            .await
            .map_err(|e| e.to_string())?;
    // Debug builds say when a call failed, so a run shows whether the window reached the service.
    #[cfg(debug_assertions)]
    if let Err(e) = &result {
        eprintln!("{label} failed: {e}");
    }
    #[cfg(not(debug_assertions))]
    let _ = label;
    result
}

/// Relays the service's events to the window as `sy:event`, reconnecting if the service restarts.
fn relay_events(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        loop {
            match connect("app-events") {
                Ok(c) => {
                    service_seen(&app, |h, now| h.up(now));
                    let _ = c.events(|kind, data| {
                        let _ = app.emit("sy:event", json!({"kind": kind, "data": data}));
                    });
                    // The stream ended: the service stopped. The next pass starts it again (G7).
                    service_seen(&app, |h, now| h.dropped(now));
                }
                Err(e) => {
                    eprintln!("events: {e}");
                    service_seen(&app, |h, _| h.failed());
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Records what the relay saw of the service, and tells the windows when what they show changes.
fn service_seen(app: &tauri::AppHandle, f: impl FnOnce(&mut service_health::Health, i64)) {
    let before = service_health::current();
    if let Ok(mut h) = service_health::HEALTH.lock() {
        f(&mut h, service_health::now_ms());
    }
    let now = service_health::current();
    if now != before {
        let _ = app.emit(SERVICE_EVENT, &now);
    }
    // G12: once, when it goes from running to stopped. The service can't say so itself.
    if before == service_health::ServiceState::Running && now != before {
        std::thread::spawn(|| {
            sy_service::notices::post_from_app(sy_service::notices::STOPPED, &json!({}))
        });
    }
}

/// G14: Settings › About › Remove. The service undoes what it added and quits; then the app
/// moves its own bundle to the Trash (Mac) or opens the system's app list (Windows) and quits.
/// An error leaves everything running, with the reason for the dialog.
#[tauri::command]
async fn remove_and_quit(app: tauri::AppHandle, keep_data: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        connect("app-remove")?.call("remove_apply", json!({"keep_data": keep_data}))
    })
    .await
    .map_err(|e| e.to_string())??;
    remove_bundle();
    app.exit(0);
    Ok(())
}

/// The app's own copy, gone the system's way. A failure only leaves the app for the person to
/// delete; everything it added is out already.
fn remove_bundle() {
    #[cfg(target_os = "macos")]
    if let Some(bundle) = std::env::current_exe().ok().and_then(|e| {
        e.ancestors()
            .find(|p| p.extension().is_some_and(|x| x == "app"))
            .map(PathBuf::from)
    }) && let Some(home) = std::env::var_os("HOME")
    {
        let trash = PathBuf::from(home).join(".Trash");
        let name = bundle.file_name().map(PathBuf::from).unwrap_or_default();
        let mut to = trash.join(&name);
        if to.exists() {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            to = trash.join(format!("{} {secs}", name.display()));
        }
        if let Err(e) = std::fs::rename(&bundle, &to) {
            eprintln!("remove: couldn't move the app to the Trash: {e}");
        }
    }
    #[cfg(windows)]
    {
        // Windows removes an installed app itself: open its list, where this one is.
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", "ms-settings:appsfeatures"])
            .spawn();
    }
}

/// The event the service's state is sent on (app/src/lib/service.ts).
const SERVICE_EVENT: &str = "sy:service";

/// Whether the service is running, stopped, or keeps stopping (G7).
#[tauri::command]
fn service_state() -> service_health::ServiceState {
    service_health::current()
}

/// Restart: start the service, as any call does when it finds it down.
#[tauri::command]
async fn service_restart(app: tauri::AppHandle) -> service_health::ServiceState {
    let reached = tauri::async_runtime::spawn_blocking(|| connect("app-restart").is_ok())
        .await
        .unwrap_or(false);
    service_seen(&app, |h, now| if reached { h.up(now) } else { h.failed() });
    service_health::current()
}

/// Repair, after a second stop within the hour: set up starting at login again, then restart.
/// No reinstall and no health checks; the counting starts again.
#[tauri::command]
async fn service_repair(app: tauri::AppHandle) -> Result<service_health::ServiceState, String> {
    let exe = service_exe()
        .filter(|p| p.exists())
        .ok_or("the service's program isn't beside the app")?;
    let done = tauri::async_runtime::spawn_blocking(move || {
        sy_service::autostart::enable(&exe)?;
        connect("app-repair").map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?;
    service_seen(&app, |h, now| match &done {
        Ok(()) => {
            h.repaired();
            h.up(now);
        }
        Err(_) => h.failed(),
    });
    done.map(|()| service_health::current())
}

/// The access process's folder, where "ask first" is asked (D199).
fn access_data() -> Result<PathBuf, String> {
    sy_access::daemon::data_dir().ok_or_else(|| "no data folder for the access process".to_owned())
}

/// This app's own program, as the access process's caller check sees it.
fn this_program() -> PathBuf {
    std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .unwrap_or_default()
}

/// Wakes the follower early: the window got through after the follower gave up for a while
/// (the app was registered since, or the access process started).
static POKE: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<()>>> =
    std::sync::OnceLock::new();

/// The gateway's calls waiting for your answer, now (`app/src/lib/approvals.ts`).
#[tauri::command]
async fn approvals_list() -> Result<Value, String> {
    let view = tauri::async_runtime::spawn_blocking(|| {
        Ok::<_, String>(approvals::list(&access_data()?, &this_program()))
    })
    .await
    .map_err(|e| e.to_string())??;
    if view["reach"] == "ready"
        && let Some(Ok(poke)) = POKE.get().map(|p| p.lock())
    {
        let _ = poke.send(());
    }
    Ok(view)
}

/// Allow once, or deny, call `n`. False when it's no longer waiting.
#[tauri::command]
async fn approvals_answer(n: u64, allow: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || approvals::answer(&access_data()?, n, allow))
        .await
        .map_err(|e| e.to_string())?
}

/// The destructive-tool guard (L1.6, SY-05): the person's answer to ask `n`, for the plan the
/// window showed. False when it's no longer waiting.
#[tauri::command]
async fn guard_answer(n: u64, yes: bool, plan: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let socket = server::socket_path(&data_dir().ok_or("no data folder")?);
        guard::answer(&socket, n, yes, &plan)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The guard's latest view, for a window that loads after it was sent.
static GUARD_VIEW: std::sync::Mutex<Value> = std::sync::Mutex::new(Value::Null);

/// What's waiting for your yes now (`app/src/lib/guard.ts`).
#[tauri::command]
fn guard_view() -> Value {
    GUARD_VIEW.lock().map(|v| v.clone()).unwrap_or(Value::Null)
}

/// Sends the window every change in the asks waiting for a person (`sy:guard`), and a
/// notification for a new one while the window isn't in front (L1.6).
fn follow_guard(app: tauri::AppHandle) {
    let Some(data) = data_dir() else { return };
    let socket = server::socket_path(&data);
    std::thread::spawn(move || {
        let mut seen = std::collections::BTreeSet::new();
        guard::follow(
            &socket,
            |view| {
                if let Ok(mut kept) = GUARD_VIEW.lock() {
                    *kept = view.clone();
                }
                let _ = app.emit(guard::EVENT, view);
                let fresh = approvals::new_since(&mut seen, view);
                let in_front = app
                    .get_webview_window("main")
                    .and_then(|w| w.is_focused().ok())
                    .unwrap_or(false);
                if !in_front && sy_service::settings::flag("notifications", true) {
                    for w in fresh {
                        let (title, body) = guard::notice(&w);
                        #[cfg(target_os = "macos")]
                        if let Err(e) = sy_os::mac::notify(&title, &body, guard::LINK) {
                            eprintln!("guard: no notification: {e}");
                        }
                        #[cfg(not(target_os = "macos"))]
                        let _ = (title, body);
                    }
                }
            },
            std::thread::sleep,
            || false,
        );
    });
}

/// When access locks on this computer (D289, `app/src/lib/access-lock.ts`).
#[tauri::command]
async fn access_lock_state() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        Ok::<_, String>(access_lock::state(&access_data()?, &this_program()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Changes when access locks: `sleep`, `screen` or `never`.
#[tauri::command]
async fn access_lock_set(when: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || access_lock::set(&access_data()?, &when))
        .await
        .map_err(|e| e.to_string())?
}

/// Each identity's token and SSH key on this device, never their values (D210,
/// `app/src/lib/identities.ts`).
#[tauri::command]
async fn identities_state() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        Ok::<_, String>(identities::state(&access_data()?, &this_program()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Starts `identity`'s sign-in in the access process: a code to type, or a browser page.
#[tauri::command]
async fn identity_connect(identity: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || identities::connect(&access_data()?, &identity))
        .await
        .map_err(|e| e.to_string())?
}

/// Forgets this device's token and SSH key for `identity`.
#[tauri::command]
async fn identity_forget(identity: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || identities::forget(&access_data()?, &identity))
        .await
        .map_err(|e| e.to_string())?
}

/// The password managers on this computer and where each stands (L5.17, SY-74). Read-only.
#[tauri::command]
async fn pw_managers() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let found = pwmanagers::detect(&pwmanagers::Tools::here());
        serde_json::to_value(found).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Keeps a copy of the recovery kit in `manager` (L5.17). The kit goes from the service (whose
/// lock gates `recovery_words`) straight into the manager's input; the window gets back only the
/// kit's state, with the copy recorded.
#[tauri::command]
async fn pw_save(manager: String, workspace: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let m = pwmanagers::Manager::parse(&manager)
            .ok_or_else(|| format!("{manager}: not a password manager"))?;
        let brand: Value = serde_json::from_str(BRAND).map_err(|e| e.to_string())?;
        let label =
            pwmanagers::Label::new(brand["name"].as_str().unwrap_or("Workspace"), &workspace);
        let mut service = connect("app")?;
        let kit = pwmanagers::KitSecret::from_answer(service.call("recovery_words", json!({}))?)?;
        pwmanagers::save(&pwmanagers::Tools::here(), m, &kit, &label)?;
        drop(kit);
        service.call("recovery_copy", json!({"place": m.word()}))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A double-click on the title bar (the app's own top row on macOS): what macOS's "Double-click a
/// window's title bar to" setting asks for, read with the system's `defaults` tool, since the
/// direct Core Foundation call needs `unsafe`. Zoom when the setting can't be read.
#[tauri::command]
fn title_double_click(window: tauri::WebviewWindow) -> Result<(), String> {
    let r = match title_action() {
        TitleAction::Minimize => window.minimize(),
        TitleAction::Nothing => Ok(()),
        TitleAction::Zoom => {
            if window.is_maximized().unwrap_or(false) {
                window.unmaximize()
            } else {
                window.maximize()
            }
        }
    };
    r.map_err(|e| e.to_string())
}

#[derive(Debug, PartialEq, Eq)]
enum TitleAction {
    Zoom,
    Minimize,
    Nothing,
}

fn title_action() -> TitleAction {
    #[cfg(target_os = "macos")]
    {
        let read = |key: &str| {
            std::process::Command::new("/usr/bin/defaults")
                .args(["read", "-g", key])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        };
        title_action_from(
            read("AppleActionOnDoubleClick").as_deref(),
            read("AppleMiniaturizeOnDoubleClick").as_deref(),
        )
    }
    // Elsewhere the native frame handles its own double-click; zoom is the fallback.
    #[cfg(not(target_os = "macos"))]
    title_action_from(None, None)
}

/// The setting's value (`Maximize`, `Fill`, `Minimize`, `None`), or the older on/off key when
/// the newer one was never written.
fn title_action_from(action: Option<&str>, older: Option<&str>) -> TitleAction {
    match action {
        Some("Minimize") => TitleAction::Minimize,
        Some("None") | Some("Do Nothing") => TitleAction::Nothing,
        Some(_) => TitleAction::Zoom,
        None if older == Some("1") => TitleAction::Minimize,
        None => TitleAction::Zoom,
    }
}

/// Lockdown's second approval for a device joining (L5.17, wired by L5.19): asked when the person
/// says the words match, before pairing finishes. `not-asked` when Lockdown isn't there or doesn't
/// give second approvals; then pairing goes ahead on the person's own approval.
#[tauri::command]
async fn pw_second_approval(
    workspace: String,
    device: String,
    kind: String,
    phrase: String,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ask = pwmanagers::lockdown::DeviceAsk {
            workspace,
            device,
            kind,
            phrase,
        };
        let tools = pwmanagers::Tools::here();
        let answer = pwmanagers::lockdown::second_approval(tools.lockdown.as_ref(), &ask);
        serde_json::to_value(answer).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Sends the window every change in what's waiting (`sy:approvals`), and a notification for a new
/// call while the window isn't in front.
fn follow_approvals(app: tauri::AppHandle) {
    let Ok(data) = access_data() else { return };
    let (poke, poked) = std::sync::mpsc::channel::<()>();
    let _ = POKE.set(std::sync::Mutex::new(poke));
    std::thread::spawn(move || {
        let exe = this_program();
        let mut seen = std::collections::BTreeSet::new();
        let mut seen_signins = std::collections::BTreeSet::new();
        approvals::follow(
            &data,
            &exe,
            |view| {
                let _ = app.emit(approvals::EVENT, view);
                let fresh = approvals::new_since(&mut seen, view);
                let signins = approvals::new_signins(&mut seen_signins, view);
                let in_front = app
                    .get_webview_window("main")
                    .and_then(|w| w.is_focused().ok())
                    .unwrap_or(false);
                if !in_front && sy_service::settings::flag("notifications", true) {
                    for w in fresh {
                        notify_waiting(&w);
                    }
                    for n in signins {
                        notify_signin(&n);
                    }
                }
            },
            |wait| {
                let _ = poked.recv_timeout(wait);
            },
            || false,
        );
    });
}

/// A notification for one waiting call; a click opens the window's list.
fn notify_waiting(w: &Value) {
    let (title, body) = approvals::notice(w);
    let link = format!("{}?n={}", approvals::LINK, w["n"].as_u64().unwrap_or(0));
    #[cfg(target_os = "macos")]
    if let Err(e) = sy_os::mac::notify(&title, &body, &link) {
        eprintln!("approvals: no notification: {e}");
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (title, body, link);
}

/// A notification for an identity that needs a sign-in; a click opens the Reconnect dialog.
fn notify_signin(n: &Value) {
    let (title, body) = approvals::signin_notice(n);
    #[cfg(target_os = "macos")]
    if let Err(e) = sy_os::mac::notify(&title, &body, approvals::RECONNECT_LINK) {
        eprintln!("approvals: no notification: {e}");
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (title, body);
}

/// The scheme a link to an item opens the app with (D107): `sy-app://health?issue=…`. `sy://` is
/// the secret-reference scheme (D37), never this one.
const SCHEME: &str = "sy-app:";

/// The newest link the app was opened with, until the window takes it. A link can arrive before
/// the page has loaded (opening the app with it), so the page asks for it rather than only
/// listening.
#[derive(Default)]
struct OpenedLink(std::sync::Mutex<Option<String>>);

/// Keeps a link for the window and tells it one is waiting (`sy:open`). Only this scheme's links
/// are kept; the page checks the rest before going anywhere.
fn opened(app: &tauri::AppHandle, urls: impl IntoIterator<Item = String>) {
    let Some(url) = urls.into_iter().filter(|u| u.starts_with(SCHEME)).last() else {
        return;
    };
    // A waiting call's notification: not a place, so the list opens over the page you're on.
    let open_event = if url.starts_with(approvals::RECONNECT_LINK) {
        Some(approvals::RECONNECT_EVENT)
    } else if url.starts_with(approvals::LINK) {
        Some(approvals::OPEN_EVENT)
    } else if url.starts_with(guard::LINK) {
        Some(guard::OPEN_EVENT)
    } else {
        None
    };
    if let Some(event) = open_event {
        let _ = app.emit(event, ());
        tray::show_main(app);
        return;
    }
    if let Ok(mut kept) = app.state::<OpenedLink>().0.lock() {
        *kept = Some(url);
    }
    let _ = app.emit("sy:open", ());
    tray::show_main(app);
}

/// The waiting link, once: the page navigates to it.
#[tauri::command]
fn take_link(kept: tauri::State<'_, OpenedLink>) -> Option<String> {
    kept.0.lock().ok().and_then(|mut l| l.take())
}

/// The event every change in where updates stand is sent on (like `sy:event`; `sy://` is the
/// secret-reference scheme, D37).
const UPDATE_EVENT: &str = "sy:update";

/// The update key's public half, built in from `updater.pub` (build.rs), if the file was there when
/// this build was made (U3). Without it, updates from the web feed are off in this build. The
/// Mac's own rebuild (D198) needs no key: only a build signed by the same Apple team is installed.
fn built_in_key() -> Option<&'static str> {
    Some(env!("SY_UPDATER_PUBKEY")).filter(|k| !k.is_empty())
}

/// The ID of this app's own update key, once Sean has made it: sixteen hex digits, from the
/// first line of the decoded `updater.pub` (`minisign public key: <ID>`). A test holds the
/// committed `updater.pub` to it, so set it in the same commit that adds the file.
#[cfg(test)]
const RELEASE_KEY_ID: Option<&str> = None;

/// The setting that holds "Check automatically" (`settings.json`, on by default).
const AUTO_CHECK: &str = "updates_auto_check";

/// What the update kit asks of this app (U4): where the switch is kept, and that the service steps
/// aside before the app closes, so it starts again from the new build.
struct AppHost;

impl Host for AppHost {
    fn auto_check(&self) -> bool {
        sy_service::settings::flag(AUTO_CHECK, true)
    }

    fn set_auto_check(&self, on: bool) -> Result<(), String> {
        sy_service::settings::set(AUTO_CHECK, Some(if on { "on" } else { "off" }))
    }

    fn before_restart(&self, _handle: &tauri::AppHandle) {
        quit_service();
    }

    /// G12: says once per new version that it's downloaded and installs on the next restart.
    fn on_status(&self, _handle: &tauri::AppHandle, status: &app_updates::UpdateStatus) {
        static TOLD: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        if status.state != app_updates::UpdateState::Ready {
            return;
        }
        let Some(version) = status.offered.clone() else {
            return;
        };
        let Ok(mut told) = TOLD.lock() else { return };
        if told.as_deref() == Some(version.as_str()) {
            return;
        }
        *told = Some(version.clone());
        std::thread::spawn(move || {
            sy_service::notices::post_from_app(
                sy_service::notices::UPDATE,
                &json!({ "version": version }),
            )
        });
    }
}

/// Asks the running service to exit; it starts again from the app (or at login). Quietly does
/// nothing when no service is running.
fn quit_service() {
    let Some(data) = data_dir() else { return };
    if let Ok(mut c) = Client::connect(&server::socket_path(&data), "app-update") {
        let _ = c.call("quit", json!({}));
    }
}

/// After an update the service may still be the old build (it was running, or its login item
/// started it again before the new bundle was in place): an older one steps aside, and the next
/// call starts the one beside this app.
fn match_service_build() {
    let Some(data) = data_dir() else { return };
    let Ok(mut c) = Client::connect(&server::socket_path(&data), "app-build") else {
        return;
    };
    let theirs = c
        .call("build", json!({}))
        .ok()
        .and_then(|v| v.get("commit").and_then(Value::as_str).map(str::to_owned));
    let ours = sy_service::build::COMMIT;
    if ours != "unknown" && theirs.as_deref() != Some(ours) {
        let _ = c.call("quit", json!({}));
    }
}

/// The installed copy the Mac's rebuild puts in place (`~/Applications/<name>.app`), and the
/// updates folder it stages builds in. The local channel runs only in a Mac bundle with a known
/// build; elsewhere the app says updates are off in this build.
fn local_source(name: &str, identifier: &str) -> Option<LocalSource> {
    if !cfg!(target_os = "macos") || sy_service::build::COMMIT == "unknown" {
        return None;
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(LocalSource {
        updates_dir: app_updates::local::updates_dir(&home, identifier),
        build: app_updates::local::LocalBuild {
            commit: sy_service::build::COMMIT.to_owned(),
            commit_time: sy_service::build::COMMIT_TIME.to_owned(),
        },
        installed_bundle: home.join("Applications").join(format!("{name}.app")),
    })
}

/// The updates commands the page calls (`app/src/lib/updates.ts`).
mod update_commands {
    use app_updates::UpdateStatus;
    use app_updates::shell as kit;
    use tauri::AppHandle;

    /// Where updates stand.
    #[tauri::command]
    pub async fn update_status(handle: AppHandle) -> Result<UpdateStatus, String> {
        kit::status(&handle)
    }

    /// "Check for updates": reads what the rebuild staged; the outcome arrives on `sy:update`.
    #[tauri::command]
    pub async fn update_check(handle: AppHandle) -> Result<UpdateStatus, String> {
        kit::check_now(&handle)
    }

    /// "Restart to update": the service steps aside, the staged build is installed, the app opens
    /// again.
    #[tauri::command]
    pub async fn update_restart(handle: AppHandle) -> Result<(), String> {
        tauri::async_runtime::spawn_blocking(move || kit::restart(&handle))
            .await
            .map_err(|e| format!("the call didn't finish: {e}"))?
    }

    /// The "Check automatically" switch.
    #[tauri::command]
    pub async fn update_auto_set(handle: AppHandle, on: bool) -> Result<UpdateStatus, String> {
        kit::set_auto_check(handle, on).await
    }

    /// "Reload app": the app and its service close and open again (with a build ready, this is
    /// "Restart to update").
    #[tauri::command]
    pub async fn app_reload(handle: AppHandle) -> Result<(), String> {
        tauri::async_runtime::spawn_blocking(move || kit::reload(&handle))
            .await
            .map_err(|e| format!("the call didn't finish: {e}"))?
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let brand: serde_json::Value = serde_json::from_str(BRAND).expect("brand.json is valid");
    let name = brand["name"].as_str().unwrap_or("Workspace").to_owned();
    // The kit takes the name for its words ("<name> is up to date."); it lives as long as the app.
    let app_name: &'static str = Box::leak(name.clone().into_boxed_str());
    tauri::Builder::default()
        // First: a second start (how Windows opens a link) hands its link to this one and exits.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Starting the app again opens its window (G2: the tray is the way in, this the door).
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_deep_link::init())
        // The folder picker (X16 fixes), used only from Rust by `pick_folder`.
        .plugin(tauri_plugin_dialog::init())
        // Tauri's updater, set up from Rust: `plugins.updater` in tauri.conf.json holds only what
        // it can't take from code. The window gets no updater permission; the kit drives it.
        .plugin(updates_kit::plugin())
        .manage(OpenedLink::default())
        .invoke_handler(tauri::generate_handler![
            api,
            remove_and_quit,
            take_link,
            approvals_list,
            approvals_answer,
            guard_answer,
            guard_view,
            access_lock_state,
            access_lock_set,
            identities_state,
            identity_connect,
            identity_forget,
            pw_managers,
            pw_save,
            pw_second_approval,
            title_double_click,
            pick_folder,
            update_commands::update_status,
            update_commands::update_check,
            update_commands::update_restart,
            update_commands::update_auto_set,
            update_commands::app_reload,
            tray::tray_open,
            tray::tray_hide,
            tray::tray_quit,
            tray::tray_icon,
            service_state,
            service_restart,
            service_repair,
        ])
        // Closing the window hides it: the app keeps running in the tray (G2).
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                api.prevent_close();
                tray::hide_main(window);
            }
        })
        .setup(move |app| {
            use tauri_plugin_deep_link::DeepLinkExt;
            if let Ok(r) = app.path().resource_dir() {
                let _ = RESOURCES.set(r);
            }
            if let Some(window) = app.get_webview_window("main") {
                window.set_title(&name)?;
            }
            // The tray is the way in (G1, D1). The window starts hidden and opens only when asked,
            // or on the first run, when there's no workspace yet to watch.
            tray::start(app.handle(), &name)?;
            let set_up = sy_service::settings::Settings::load().is_ok_and(|s| s.workspace.is_dir());
            if set_up {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            } else {
                tray::show_main(app.handle());
            }
            relay_events(app.handle().clone());
            // "Ask first" (D199): what's waiting for you, live, and a notification for each new call.
            #[cfg(target_os = "macos")]
            if let Err(e) = sy_os::mac::notifications_start() {
                eprintln!("approvals: {e}");
            }
            follow_approvals(app.handle().clone());
            // The destructive-tool guard (L1.6, SY-05): asks waiting for your yes, live.
            follow_guard(app.handle().clone());
            // Updates (U4): the local channel the Mac's rebuild stages builds for, checked at
            // launch and every five minutes. A service left over from an older build steps aside.
            std::thread::spawn(match_service_build);
            let identifier = app.config().identifier.clone();
            updates_kit::start(
                app.handle(),
                Config {
                    feed: app_updates::Feed {
                        app: app_name,
                        // The web feed comes with the paid Apple membership (U4); until then the
                        // local channel stands in for it on the Mac, and nothing is published
                        // here. A build follows this feed only when it has the key, a stamped
                        // `-main.` version, and no local channel.
                        main_endpoint: "https://github.com/snds/releases/releases/download/sy-main/latest.json",
                        main_page: "https://github.com/snds/releases/releases/tag/sy-main",
                        stable_endpoint: None,
                        stable_page: None,
                        hosts: &app_updates::GITHUB_HOSTS,
                    },
                    key: built_in_key(),
                    test: None,
                    event: UPDATE_EVENT,
                    menu_id: "sy-check-for-updates",
                    local: local_source(app_name, &identifier),
                },
                Arc::new(AppHost),
            );
            // Releases register the scheme when installed (the Mac bundle's Info.plist, the
            // Windows installer). A development build registers itself on Windows and Linux; on
            // the Mac only a bundle can.
            #[cfg(all(debug_assertions, any(windows, target_os = "linux")))]
            if let Err(e) = app.deep_link().register_all() {
                eprintln!("links: {e}");
            }
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                opened(&handle, event.urls().into_iter().map(String::from));
            });
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                opened(app.handle(), urls.into_iter().map(String::from));
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running the app")
        .run(|handle, event| {
            // A staged build not taken installs as the app quits (U4).
            if let tauri::RunEvent::Exit = event {
                updates_kit::on_exit(handle);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_bar_double_click_follows_the_macos_setting() {
        assert_eq!(
            title_action_from(Some("Minimize"), None),
            TitleAction::Minimize
        );
        assert_eq!(title_action_from(Some("Maximize"), None), TitleAction::Zoom);
        assert_eq!(title_action_from(Some("Fill"), None), TitleAction::Zoom);
        assert_eq!(title_action_from(Some("None"), None), TitleAction::Nothing);
        assert_eq!(title_action_from(None, Some("1")), TitleAction::Minimize);
        assert_eq!(title_action_from(None, Some("0")), TitleAction::Zoom);
        assert_eq!(title_action_from(None, None), TitleAction::Zoom);
        // The newer key wins over the older one.
        assert_eq!(
            title_action_from(Some("Maximize"), Some("1")),
            TitleAction::Zoom
        );
    }

    #[test]
    fn only_the_apps_own_scheme_opens_it() {
        assert!("sy-app://health?issue=x".starts_with(SCHEME));
        assert!(
            !"sy://gh-personal/token".starts_with(SCHEME),
            "secret references aren't links"
        );
        assert!(!"sy-app-other://x".starts_with(SCHEME));
    }

    /// Every `api("method")` call in the window's own code (not the browser's sample data).
    fn methods_the_window_calls() -> std::collections::BTreeSet<String> {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    if p.file_name()
                        .is_some_and(|n| n != "mock" && n != "generated")
                    {
                        walk(&p, out);
                    }
                } else if p.extension().is_some_and(|x| x == "ts" || x == "tsx") {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src"),
            &mut files,
        );
        let mut found = std::collections::BTreeSet::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            // `api(` or `api<T>(`, then a quoted method name
            for (i, _) in text.match_indices("api") {
                let before = text[..i].chars().last();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                    continue;
                }
                let mut rest = &text[i + 3..];
                if rest.starts_with('<') {
                    let mut depth = 0;
                    let Some(end) = rest.char_indices().find_map(|(j, c)| {
                        match c {
                            '<' => depth += 1,
                            '>' => depth -= 1,
                            _ => {}
                        }
                        (depth == 0).then_some(j)
                    }) else {
                        continue;
                    };
                    rest = &rest[end + 1..];
                }
                let Some(rest) = rest.strip_prefix('(') else {
                    continue;
                };
                let rest = rest.trim_start();
                let Some(rest) = rest.strip_prefix('"') else {
                    continue;
                };
                if let Some(end) = rest.find('"') {
                    found.insert(rest[..end].to_owned());
                }
            }
        }
        found
    }

    /// The committed `updater.pub`, when there is one, is this app's own key, whole. With no file
    /// the build has no key and follows no web feed.
    #[test]
    fn the_built_in_key_is_the_committed_one() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("updater.pub");
        let Ok(file) = std::fs::read_to_string(file) else {
            assert_eq!(built_in_key(), None, "no updater.pub: no key is built in");
            assert_eq!(
                RELEASE_KEY_ID, None,
                "RELEASE_KEY_ID is set but updater.pub isn't committed"
            );
            return;
        };
        assert!(
            app_updates::key_is_valid(&file),
            "updater.pub doesn't parse as a minisign public key"
        );
        assert_eq!(built_in_key(), Some(file.trim()));
        assert!(
            RELEASE_KEY_ID.is_some(),
            "updater.pub is committed: set RELEASE_KEY_ID to its ID in the same commit"
        );
        assert_eq!(app_updates::key_id(&file).as_deref(), RELEASE_KEY_ID);
    }

    /// Without a key, or on a plain version, a build follows no web feed. With one, a stamped
    /// main build follows `sy-main` on snds/releases, on GitHub's hosts only.
    #[test]
    fn only_a_keyed_main_build_follows_the_feed() {
        use app_updates::{Feed, GITHUB_HOSTS, Off, plan};
        let feed = Feed {
            app: "App",
            main_endpoint: "https://github.com/snds/releases/releases/download/sy-main/latest.json",
            main_page: "https://github.com/snds/releases/releases/tag/sy-main",
            stable_endpoint: None,
            stable_page: None,
            hosts: &GITHUB_HOSTS,
        };
        let main = "0.1.0-main.20261114120000".parse().unwrap();
        assert_eq!(plan(&feed, &main, None, None), Err(Off::NoKey));
        assert_eq!(
            plan(&feed, &main, Some("not a key"), None),
            Err(Off::BadKey)
        );
        if let Some(key) = built_in_key() {
            let source = plan(&feed, &main, Some(key), None).unwrap();
            assert_eq!(source.endpoint, feed.main_endpoint);
            assert_eq!(
                plan(&feed, &"0.1.0".parse().unwrap(), Some(key), None),
                Err(Off::StableNotBuilt)
            );
        }
    }

    /// The updater takes only signed, newer builds, and the window can't reach it: the kit
    /// drives it from Rust.
    #[test]
    fn the_updater_is_signed_only_and_closed_to_the_window() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let conf: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("tauri.conf.json")).unwrap())
                .unwrap();
        let updater = &conf["plugins"]["updater"];
        assert_eq!(updater["requireSignedVersion"], json!(true));
        assert_eq!(updater["windows"]["installMode"], json!("passive"));
        assert_eq!(
            updater["pubkey"],
            json!(""),
            "the key comes from updater.pub"
        );
        assert_eq!(updater["endpoints"], json!([]), "the feed comes from code");
        for entry in std::fs::read_dir(dir.join("capabilities"))
            .unwrap()
            .flatten()
        {
            let text = std::fs::read_to_string(entry.path()).unwrap();
            assert!(
                !text.contains("updater"),
                "{:?} gives the window an updater permission",
                entry.path()
            );
        }
    }

    #[test]
    fn every_method_the_window_calls_is_on_the_list() {
        let called = methods_the_window_calls();
        assert!(
            called.contains("overview") && called.contains("harnesses"),
            "{called:?}"
        );
        let missing: Vec<&String> = called
            .iter()
            .filter(|m| !ALLOWED.contains(&m.as_str()))
            .collect();
        assert!(
            missing.is_empty(),
            "the window calls methods the app refuses (add them to ALLOWED): {missing:?}"
        );
    }

    #[test]
    fn methods_off_the_list_are_refused() {
        let refused = tauri::async_runtime::block_on(api("shutdown".into(), Value::Null));
        assert!(refused.unwrap_err().contains("may not call"));
    }

    #[test]
    fn in_a_mac_bundle_the_service_is_the_helper_app() {
        let d = tempfile::tempdir().unwrap();
        let contents = d.path().join("App.app").join("Contents");
        let macos = contents.join("MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        assert_eq!(helper_in_bundle(&macos), None, "no helper: none found");
        let helper = contents.join("Library/LoginItems/App Service.app/Contents/MacOS");
        std::fs::create_dir_all(&helper).unwrap();
        std::fs::write(helper.join("sy-service"), "").unwrap();
        assert_eq!(helper_in_bundle(&macos), Some(helper.join("sy-service")));
    }

    #[test]
    fn the_service_sits_beside_the_app() {
        let exe = service_exe().unwrap();
        assert_eq!(
            exe.parent(),
            std::env::current_exe().unwrap().parent(),
            "{exe:?}"
        );
        assert!(exe.file_stem().is_some_and(|s| s == "sy-service"));
    }
}
