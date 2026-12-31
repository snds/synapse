//! The service program (Stage 2 item 3, D91): always on from login, with the tray or menu-bar icon.
//! It holds the index, watches the workspace and checks each change; the app is its window.
//!
//! ```text
//! sy-service               run (one copy: a second one exits)
//! sy-service --once        check once, print the status and exit (no tray; for tests and scripts)
//! sy-service --autostart on|off|status
//! sy-service --uninstall [--purge]   leave nothing outside the data folder (S12); --purge removes it too
//! sy-service --mcp <workspace> [--dialect <name>]   the MCP tool surface on stdio (L1.1, D249)
//! ```

use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sy_index::Index;
use sy_model::layout::Layout;
use sy_service::api::{Shared, status_json};
use sy_service::settings::{Settings, data_dir};
use sy_service::status::{Level, NeedsYou, Status};
use sy_service::{Service, autostart, conform, icon, server, watch};
use sy_write::store::Store;
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// What the background threads tell the tray, on the main thread.
#[derive(Debug)]
enum Note {
    Status(Status),
    NextAction(Option<String>),
    NeedsYou(NeedsYou),
    /// Remote context's state, such as "Remote context: on 100.64.0.1:7414".
    Remote(String),
    Menu(MenuId),
    /// Whether the app's own tray is up (D4): the service's icon steps aside while it is.
    AppTray(bool),
}

fn icon_for(level: Level) -> Option<Icon> {
    Icon::from_rgba(icon::rgba(level), icon::SIZE, icon::SIZE).ok()
}

/// Opens the index for the workspace in the settings, refreshed.
fn open_index(settings: &Settings) -> Result<Index, String> {
    if !settings.workspace.is_dir() {
        return Err(format!("{} isn't a folder", settings.workspace.display()));
    }
    let layout = Layout::from_json(&settings.layout)?;
    let db = Index::default_path(&settings.workspace).ok_or("no data folder")?;
    let mut ix = Index::open(&db, &settings.workspace, layout).map_err(|e| e.to_string())?;
    let (_, delta) = ix.refresh_delta().map_err(|e| e.to_string())?;
    // The workspace's items in the one index (L3.2); a failure leaves the files index working.
    if let Err(e) = ix.sync_items(Some(&delta)) {
        eprintln!("sy-service: the workspace's items: {e}");
    }
    Ok(ix)
}

/// Watches the sources read in place on this machine, re-listing each into the one index when it
/// changes (Stage L L3.2). Each is listed once now, since it may have changed while the service
/// was off. None when there are none.
fn start_source_watch(
    ix: Arc<Mutex<Index>>,
    root: &Path,
) -> Option<sy_service::source_watch::SourceWatch> {
    use sy_service::source_watch::{Heard, Relist, SourceWatch, relist_into};
    let lock = sy_write::sources::read(root).ok().flatten()?;
    let cx = sy_source::Context::new(root, sy_source::Context::default_cache()?);
    let folders = sy_source::indexed::local_folders(&lock, &cx);
    if folders.is_empty() {
        return None;
    }
    let relist: Arc<Relist> = Arc::new(move |id: &str| {
        let s = lock
            .source(id)
            .ok_or_else(|| format!("{id} is no longer in sources.lock"))?;
        sy_source::list(s, &cx)
            .map(|l| sy_source::indexed::to_index(&l))
            .map_err(|e| e.to_string())
    });
    let heard: Arc<Heard> = Arc::new(|id: &str, r| {
        if let Err(e) = r {
            eprintln!("sy-service: source {id}: {e}");
        }
    });
    for (id, _) in &folders {
        heard(id, relist_into(&ix, id, relist.as_ref()));
    }
    let (w, failed) = SourceWatch::start(ix, folders, watch::Timing::default(), relist, heard);
    for f in failed {
        eprintln!("sy-service: can't watch the source {f}");
    }
    Some(w)
}

/// The checks' report, and the status it gives.
fn check(ix: &Mutex<Index>) -> (Option<sy_check::CheckReport>, Status) {
    match ix
        .lock()
        .map_err(|e| e.to_string())
        .and_then(|ix| sy_check::run(&ix))
    {
        Ok(report) => {
            let status = Status::of(&report);
            (Some(report), status)
        }
        Err(e) => (None, Status::unreachable(&e)),
    }
}

/// [`check`], then the editor guard, which judges by what the checks just found and joins their list.
fn check_all(ix: &Mutex<Index>, shared: &Shared) -> (Option<sy_check::CheckReport>, Status) {
    let (mut report, mut status) = check(ix);
    let root = ix.lock().ok().map(|ix| ix.root().to_path_buf());
    if let (Some(report), Some(root), Ok(mut guard)) = (&mut report, root, shared.editors.lock()) {
        let now = chrono::Local::now().fixed_offset();
        let found = guard.look(&root, &report.issues, now);
        if !found.is_empty() {
            report.issues.extend(found);
            report.issues.sort_by_key(|i| i.severity);
            status = Status::of(report);
        }
    }
    (report, status)
}

/// The next action from the most recently changed baton (D57), for the menu.
fn next_action(ix: &Mutex<Index>) -> Option<String> {
    let ix = ix.lock().ok()?;
    let root = ix.root().to_path_buf();
    let newest = ix
        .files()
        .ok()?
        .into_iter()
        .filter(|f| f.path.ends_with("SESSION-STATE.md"))
        .filter_map(|f| {
            let modified = std::fs::metadata(root.join(&f.path))
                .ok()?
                .modified()
                .ok()?;
            Some((modified, f.path))
        })
        .max()?;
    let text = std::fs::read_to_string(root.join(&newest.1)).ok()?;
    let action = sy_check::facts::baton_fields(&text).remove("next_action")?;
    let plain = action.replace("**", "");
    let short: String = plain.chars().take(70).collect();
    Some(if plain.chars().count() > 70 {
        format!("Next: {short}…")
    } else {
        format!("Next: {short}")
    })
}

/// The checks run on their own thread. Requests that arrive together become one run, with the
/// changed files they name gathered; after it, conformance drafts fixes for those files (item 5).
fn checker(
    ix: Arc<Mutex<Index>>,
    shared: Arc<Shared>,
    requests: Receiver<Vec<String>>,
    retry: Sender<Vec<String>>,
    send: impl Fn(Note) + Send + 'static,
    announce: impl Fn(&str, serde_json::Value) + Send + 'static,
) {
    std::thread::spawn(move || {
        while let Ok(first) = requests.recv() {
            let mut changed: BTreeSet<String> = first.into_iter().collect();
            while let Ok(more) = requests.recv_timeout(Duration::from_millis(300)) {
                changed.extend(more);
            }
            let (report, status) = check_all(&ix, &shared);
            if let Some(report) = &report
                && !changed.is_empty()
            {
                let created =
                    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                let after = conform::after_check(&shared, report, &changed, &created);
                for (kind, data) in after.events {
                    announce(kind, data);
                }
                // A baton still being written is looked at again once it's been still (D100).
                if !after.settle.is_empty() {
                    let (shared, retry) = (shared.clone(), retry.clone());
                    std::thread::spawn(move || {
                        std::thread::sleep(conform::SETTLE + Duration::from_secs(2));
                        for path in &after.settle {
                            conform::settled(&shared, path);
                        }
                        let _ = retry.send(after.settle);
                    });
                }
            }
            // Each run's counts, for Health's history.
            if let Some(report) = &report
                && let Ok(ix) = ix.lock()
            {
                let at = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                let _ = ix.record_run(&at, Status::counts(report));
            }
            // Kept for the API, so `overview` answers without running the checks again.
            if let Ok(mut slot) = shared.checks.lock() {
                *slot = report;
            }
            send(Note::Status(status));
            send(Note::NextAction(next_action(&ix)));
        }
    });
}

/// A native notification for one of the service's events, when Settings allows (items 5, 14):
/// its switch in Settings → Notifications is on and it isn't quiet hours, for this device, the
/// tray and the open workspace's class. Without details by default, and always while locked (T3).
fn notify(shared: &Shared, kind: &str, data: &serde_json::Value) {
    // Paused from the tray: the tray still shows what waits; nothing taps you on the shoulder.
    if !sy_service::settings::flag("notifications", true) || sy_service::pause::active() {
        return;
    }
    let prefs = sy_service::prefs::current();
    let who = sy_service::prefs::Reader::service(sy_service::profile::current().device);
    let now = {
        use chrono::Timelike;
        let t = chrono::Local::now();
        t.hour() * 60 + t.minute()
    };
    if !sy_service::notices::allowed(kind, &prefs, &who, now) {
        eprintln!("sy-service: {kind} not notified: Settings → Notifications");
        return;
    }
    let locked = shared.lock.lock().map_or(true, |l| l.locked());
    let details = !locked && sy_service::settings::flag("notification_details", false);
    let Some(notice) = sy_service::notices::for_event(kind, data, details) else {
        return;
    };
    #[cfg(target_os = "macos")]
    let shown = sy_os::mac::notify(&notice.title, &notice.body, &notice.link);
    #[cfg(windows)]
    let shown = sy_os::toast::show(
        &sy_service::notices::toast_xml(&notice),
        &sy_service::notices::tag(&notice.link),
    );
    #[cfg(target_os = "linux")]
    let shown = sy_os::freedesktop::notify(&notice.title, &notice.body, &notice.link);
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    let shown: Result<(), String> = {
        let _ = notice;
        Err("no notifications on this system".into())
    };
    if let Err(e) = shown {
        eprintln!("sy-service: no notification: {e}");
    }
}

/// The tray's tooltip: the workspace, the checks' words, then what waits on you.
fn tooltip(name: &str, words: &str, waiting: NeedsYou) -> String {
    match waiting.total() {
        0 => format!("{name}: {words}"),
        _ => format!("{name}: {words} · {}", waiting.words()),
    }
}

/// Opens one of the app's own links (D107) with the system's handler for the scheme.
fn open_link(link: &str) {
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(windows)]
    let opener = "explorer";
    #[cfg(not(any(target_os = "macos", windows)))]
    let opener = "xdg-open";
    if link.starts_with("sy-app:") {
        let _ = std::process::Command::new(opener).arg(link).spawn();
    }
}

/// What waits on you: saved fixes and harness changes still to review, and agents' asks to run an installer.
fn needs_you(shared: &Shared) -> NeedsYou {
    let waiting = sy_service::glance::waiting(shared.store.as_ref());
    let asks = sy_access::setup::data_dir().map_or(0, |dir| {
        sy_access::setup::requests(&dir)
            .iter()
            .filter(|r| r.state == "waiting")
            .count()
    });
    NeedsYou {
        fixes: waiting.fixes,
        harness_changes: waiting.harness_changes(),
        asks,
    }
}

/// Brings the app's window up: the installed app on the Mac, by its bundle ID.
fn open_app() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open")
        .args(["-b", "design.snds.sy"])
        .status();
    #[cfg(not(target_os = "macos"))]
    eprintln!("sy-service: opening the app from the tray comes with packaging (item 16)");
}

/// Exactly one copy runs: the first holds a lock on a file in the data folder.
fn single(data: &Path) -> Result<Option<std::fs::File>, String> {
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let file = std::fs::File::create(data.join("service.lock")).map_err(|e| e.to_string())?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e.to_string()),
    }
}

fn run() -> Result<(), String> {
    let data = data_dir().ok_or("no data folder")?;
    let Some(_lock) = single(&data)? else {
        eprintln!("sy-service: already running");
        return Ok(());
    };
    let settings = Settings::load()?;
    workspace_classes(&data, &settings);
    let name = settings
        .workspace
        .file_name()
        .map_or_else(|| "workspace".into(), |n| n.to_string_lossy().into_owned());

    let event_loop = EventLoopBuilder::<Note>::with_user_event().build();
    let api_path = server::socket_path(&data);
    #[cfg(target_os = "macos")]
    let event_loop = {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        let mut event_loop = event_loop;
        event_loop.set_activation_policy(ActivationPolicy::Accessory); // no Dock icon
        event_loop
    };
    tray_loop(event_loop, settings, name, &api_path)
}

/// Gives each workspace what it's used for, once, from what was set up before workspaces had a
/// class, and moves the preferences that followed a persona (D278). A failure is said and changes
/// nothing: it's tried again at the next start.
fn workspace_classes(data: &Path, settings: &Settings) {
    use sy_service::{prefs, workspaces};
    let Some(access) = sy_access::daemon::data_dir() else {
        return;
    };
    let open = &settings.workspace;
    let done = prefs::carry_over(&workspaces::identity_classes(&access, open)).and_then(|focus| {
        workspaces::seed(&access, &data.join("settings.json"), open, focus.as_deref())
    });
    if let Err(e) = done {
        eprintln!("sy-service: what each workspace is used for: {e}");
    }
}

fn tray_loop(
    event_loop: tao::event_loop::EventLoop<Note>,
    settings: Settings,
    name: String,
    api_path: &Path,
) -> Result<(), String> {
    let proxy = event_loop.create_proxy();
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let _ = menu_proxy.send_event(Note::Menu(e.id));
    })));

    // The index, the local API, the watcher and the checker. A workspace that can't be read
    // leaves the tray showing so, rather than quitting.
    let (ask, requests) = channel::<Vec<String>>();
    let mut service = None;
    let mut source_watch = None;
    let mut first = None;
    // What the system's lock signals lock, and where they announce it (item 14).
    let mut lock_target: Option<(Arc<Shared>, Option<Arc<server::Server>>)> = None;
    // The fix runs, so Quit can stop them gracefully (D192).
    let mut fix_runs: Option<Arc<sy_service::agentfix::AgentFixes>> = None;
    match open_index(&settings) {
        Ok(ix) => {
            let ix = Arc::new(Mutex::new(ix));
            source_watch = start_source_watch(ix.clone(), &settings.workspace);
            // Saved proposals: the same folder the `sy` CLI uses, beside the index.
            let shared = Arc::new(match Index::default_path(&settings.workspace) {
                Some(db) => {
                    Shared::with_store(ix.clone(), Store::at(&db.with_extension("proposals")))
                }
                None => Shared::new(ix.clone()),
            });
            let api = server::start(shared.clone(), api_path)
                .map_err(|e| eprintln!("sy-service: no local API: {e}"))
                .ok()
                .map(Arc::new);
            // Remote context (Warpcore w6-01): off unless settings.json turns it on, and only
            // on a Tailscale address, for the peers it names, with the token (remote.rs).
            // Its state goes to the log and, once there's something to say, to the tray's menu.
            let say = {
                let note = proxy.clone();
                move |line: String| {
                    eprintln!("sy-service: {line}");
                    let _ = note.send_event(Note::Remote(line));
                }
            };
            match data_dir().map(|d| sy_service::remote::Config::load(&d)) {
                Some(Ok(Some(config))) => sy_service::remote::start(shared.clone(), config, say),
                Some(Ok(None)) => eprintln!("sy-service: remote context off: not set up"),
                Some(Err(e)) => say(format!("Remote context: off: {e}")),
                None => eprintln!("sy-service: remote context off: no data folder"),
            }
            let (note, api2, shared2, api3) =
                (proxy.clone(), api.clone(), shared.clone(), api.clone());
            // A tool run from Health is announced when it ends (item 7); a failed harness run
            // notifies too, when Settings allows.
            {
                let (api, me) = (api.clone(), Arc::downgrade(&shared));
                shared.runs.on_done(move |kind, data| {
                    if let Some(s) = me.upgrade() {
                        notify(&s, kind, &data);
                    }
                    if let Some(api) = &api {
                        api.broadcast(kind, data);
                    }
                });
            }
            // What waits on you, for the tray: looked at every 10 seconds, sent when it changes.
            {
                let (shared, note) = (shared.clone(), proxy.clone());
                std::thread::spawn(move || {
                    let mut last = None;
                    loop {
                        let now = needs_you(&shared);
                        if last != Some(now) {
                            last = Some(now);
                            let _ = note.send_event(Note::NeedsYou(now));
                        }
                        std::thread::sleep(Duration::from_secs(10));
                    }
                });
            }
            // Sync (L5.19): every 30 seconds, once a relay is linked, this desktop signs in with
            // its device key, admits paired devices, runs one transport round walled by the access
            // policy, serves the recovery kit's phones and backs up when due. A proposal a phone
            // approved is applied as the app's Apply would. With no relay, nothing happens.
            {
                let (ix, shared) = (ix.clone(), shared.clone());
                std::thread::spawn(move || {
                    let access = sy_access::daemon::data_dir().unwrap_or_default();
                    loop {
                        std::thread::sleep(sy_service::sync::TICK);
                        let Some(dir) = sy_session::registry::Store::default_dir() else {
                            continue;
                        };
                        let hub = sy_session::registry::Store::at(dir);
                        let root = ix.lock().ok().map(|i| i.root().to_path_buf());
                        let round = sy_service::sync::tick(
                            &hub,
                            root.as_deref(),
                            &access,
                            shared.store.as_ref(),
                        );
                        for id in round.approved {
                            if let Err(e) = sy_service::api::apply_saved(&shared, &id, false) {
                                eprintln!(
                                    "sy-service: applying {id} from the phone: {}",
                                    e.message
                                );
                            }
                        }
                    }
                });
            }
            // Log watching (L5.3): once a minute, sessions in apps with no hooks join the hub's
            // registry from their logs. Only who, where and when is kept (LS8). Off per app with
            // `sy sessions watch off <app>`.
            std::thread::spawn(|| {
                let roots = sy_session::logwatch::Roots::for_this_machine();
                loop {
                    if let Some(dir) = sy_session::registry::Store::default_dir() {
                        let store = sy_session::registry::Store::at(dir);
                        let _ = sy_session::logwatch::look(&store, &roots);
                    }
                    std::thread::sleep(Duration::from_secs(60));
                }
            });
            // The sources' listener (L2.3): once a minute, each connected source that is due is
            // listed through its connector. Changes go to the listener's inbox; an adopted item
            // whose upstream moved gets at most one proposal, never a silent update (LS5).
            if let Some(store) = shared.store.clone() {
                let (ix, api, shared) = (ix.clone(), api.clone(), shared.clone());
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(sy_service::listener::TICK);
                        let Ok(root) = ix.lock().map(|i| i.root().to_path_buf()) else {
                            continue;
                        };
                        let pass = match sy_service::listener::tick(&root, &store) {
                            Ok(p) => p,
                            Err(e) => {
                                eprintln!("sy-service: listener: {e}");
                                continue;
                            }
                        };
                        for (id, e) in &pass.failed {
                            eprintln!("sy-service: listener: {id}: {e}");
                        }
                        // Integrations have a daily check of their own, and copies to keep here.
                        // The lock can also change by a git pull, so the usable-parts file is
                        // looked at each time.
                        let kept = sy_service::sources::daily(&root, &store)
                            .and_then(|()| sy_service::sources::note_usable(&root));
                        if let Err(e) = kept {
                            eprintln!("sy-service: integrations: {e}");
                        }
                        for id in &pass.proposals {
                            let data =
                                serde_json::json!({"id": id, "files": [sy_model::sources::FILE]});
                            notify(&shared, "proposal", &data);
                            if let Some(api) = &api {
                                api.broadcast("proposal", shared.event_data("proposal", data));
                            }
                        }
                        if let Some(data) = sy_service::listener::event(&pass) {
                            notify(&shared, "listener", &data);
                            if let Some(api) = &api {
                                api.broadcast("listener", shared.event_data("listener", data));
                            }
                        }
                    }
                });
            }
            // Scheduled lint and the weekly digest (L7.2, D267): once a minute, the checks' latest
            // report is read for findings. Each day at the person's time the checks run afresh.
            // A finding that blocks or misleads agents alerts once; the rest wait for the weekly
            // digest, which may notify when it's ready. Both go through Settings → Notifications.
            if let Some(path) = sy_service::findings::default_path() {
                let (ix, api, shared) = (ix.clone(), api.clone(), shared.clone());
                std::thread::spawn(move || {
                    let mut runner = sy_service::findings::Runner::at(path);
                    loop {
                        // Paused from the tray: this pass waits until the pause ends.
                        if sy_service::pause::active() {
                            std::thread::sleep(sy_service::pause::RECHECK);
                            continue;
                        }
                        std::thread::sleep(sy_service::findings::TICK);
                        let latest = shared.checks.lock().ok().and_then(|c| c.clone());
                        let pass = runner.tick(
                            chrono::Local::now().fixed_offset(),
                            &sy_service::findings::Plan::current(),
                            latest,
                            || check_all(&ix, &shared).0,
                            |report| {
                                let Ok(ix) = ix.lock() else {
                                    return Vec::new();
                                };
                                sy_check::Snapshot::read(&ix)
                                    .map(|snap| {
                                        sy_check::projects::report(
                                            &snap,
                                            ix.layout(),
                                            &report.issues,
                                        )
                                    })
                                    .unwrap_or_default()
                            },
                            || needs_you(&shared).fixes,
                        );
                        if let Some(report) = pass.linted {
                            if let Ok(ix) = ix.lock() {
                                let at = chrono::Local::now()
                                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                                let _ = ix.record_run(&at, Status::counts(&report));
                            }
                            if let Ok(mut slot) = shared.checks.lock() {
                                *slot = Some(report);
                            }
                        }
                        let events = sy_service::findings::alert_event(&pass.alerts)
                            .map(|d| ("finding", d))
                            .into_iter()
                            .chain(
                                pass.digest
                                    .as_ref()
                                    .map(|d| ("digest", sy_service::findings::digest_event(d))),
                            );
                        for (kind, data) in events {
                            notify(&shared, kind, &data);
                            if let Some(api) = &api {
                                api.broadcast(kind, shared.event_data(kind, data));
                            }
                        }
                    }
                });
            }
            // The editor guard hears no file change when an allowed time ends, or when what an
            // editor changed is committed: then the checks run once more.
            {
                let (shared, ask) = (shared.clone(), ask.clone());
                let root = settings.workspace.clone();
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(sy_service::findings::TICK);
                        let due = shared
                            .editors
                            .lock()
                            .is_ok_and(|e| e.due(&root, chrono::Local::now().fixed_offset()));
                        if due && ask.send(Vec::new()).is_err() {
                            break;
                        }
                    }
                });
            }
            // And each agent fix run (round 2, F22): its files stay out of the event while locked.
            if let Some(api) = api.clone() {
                let quiet = Arc::downgrade(&shared);
                shared.fixes.on_done(move |kind, data| {
                    if let Some(s) = quiet.upgrade() {
                        api.broadcast(kind, s.event_data(kind, data));
                    }
                });
            }
            // A bulk fix's proposal is applied and committed the way `apply` does it.
            {
                let me = Arc::downgrade(&shared);
                shared.fixes.on_apply(move |id| {
                    let s = me.upgrade().ok_or("the service is stopping")?;
                    sy_service::api::apply_saved(&s, id, true).map_err(|e| e.message)
                });
            }
            // So is each change to an import (Stage 3 item 6).
            if let Some(api) = api.clone() {
                shared
                    .imports
                    .on_change(move |kind, data| api.broadcast(kind, data));
            }
            // Workspace setup (D147): agents' requests that hold a standing permission run here,
            // live and with no window open; the rest wait for your click. The window hears of each.
            {
                let (ix, api) = (ix.clone(), api.clone());
                std::thread::spawn(move || {
                    let env = sy_access::Env::from_process();
                    loop {
                        std::thread::sleep(Duration::from_secs(30));
                        let (Some(dir), Ok(root)) = (
                            sy_access::setup::data_dir(),
                            ix.lock().map(|i| i.root().to_path_buf()),
                        ) else {
                            continue;
                        };
                        let made = sy_access::setup::tick(&root, &dir, &env);
                        // G10: runs by a standing permission were done on their own.
                        sy_service::handled::record_here(
                            &made
                                .iter()
                                .filter(|r| r.ok && r.by == "standing")
                                .map(|r| r.label.clone())
                                .collect::<Vec<_>>(),
                        );
                        if let (false, Some(api)) = (made.is_empty(), &api) {
                            api.broadcast("setup", serde_json::json!({"runs": made.len()}));
                        }
                    }
                });
            }
            // Nightly upkeep: each workspace it's on for, at its time, with the workspace's own
            // approved tool. What newly needs a look is told once.
            if let (Some(at), Some(access)) = (
                sy_service::upkeep_run::Places::here(),
                sy_access::daemon::data_dir(),
            ) {
                let shared = shared.clone();
                std::thread::spawn(move || {
                    let now = || chrono::Local::now().fixed_offset();
                    let mut awake = sy_service::nightly::Awake::new(now());
                    loop {
                        std::thread::sleep(sy_service::upkeep_run::TICK);
                        // Paused from the tray: a night that falls due meanwhile runs after it.
                        if sy_service::pause::active() {
                            awake.look(now());
                            continue;
                        }
                        for ran in sy_service::upkeep_run::tick(&at, &access, &mut awake, now) {
                            match ran {
                                Err(e) => eprintln!("sy-service: upkeep: {e}"),
                                Ok(ran) => {
                                    use sy_service::upkeep_run::Ended;
                                    match &ran.ended {
                                        Ended::Finished => sy_service::handled::record_here(&[
                                            "Ran nightly upkeep".to_owned(),
                                        ]),
                                        Ended::StoodDown => {}
                                        Ended::Stopped(why) => {
                                            eprintln!("sy-service: upkeep stopped: {why}")
                                        }
                                    }
                                    if ran.helped > 0 {
                                        sy_service::handled::record_here(&[
                                            "Added phrases that help find skills".to_owned(),
                                        ]);
                                    }
                                    if let Some(data) = sy_service::upkeep_run::event(&ran) {
                                        notify(&shared, "nightly", &data);
                                    }
                                }
                            }
                        }
                    }
                });
            }
            // The change ledger (plan 16 step 3b, D187): once a day, the due changes' tests run
            // with no agent, and their verdicts become one proposal to review (D184: never an
            // undo, never a write on its own). A workspace with its own evaluator is left to it,
            // and while an earlier verdict proposal waits for review, no second one is made.
            if let Some(store) = shared.store.clone() {
                let (ix, api, shared) = (ix.clone(), api.clone(), shared.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(5 * 60));
                    loop {
                        // Paused from the tray: this pass waits until the pause ends.
                        if sy_service::pause::active() {
                            std::thread::sleep(sy_service::pause::RECHECK);
                            continue;
                        }
                        if let Ok(root) = ix.lock().map(|i| i.root().to_path_buf()) {
                            let waiting = store.list().unwrap_or_default().iter().any(|s| {
                                s.state == sy_write::store::State::Proposed
                                    && s.changes
                                        .iter()
                                        .any(|c| c.path == sy_harness::changes::LEDGER)
                            });
                            let routes = std::env::var_os("HOME")
                                .map(|h| {
                                    sy_harness::changes::read_routes(
                                        &sy_harness::changes::route_log_dir(std::path::Path::new(
                                            &h,
                                        )),
                                    )
                                })
                                .unwrap_or_default();
                            let made = if waiting {
                                None
                            } else {
                                sy_harness::changes::propose(
                                    &root,
                                    &routes,
                                    chrono::Utc::now(),
                                    "unknown",
                                )
                            };
                            if let Some((proposal, _)) = made {
                                let created = chrono::Local::now()
                                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                                match store.save(&proposal, &created) {
                                    Ok(saved) => {
                                        let data = serde_json::json!({"id": saved.id, "title": saved.title,
                                            "files": [sy_harness::changes::LEDGER]});
                                        notify(&shared, "proposal", &data);
                                        if let Some(api) = &api {
                                            api.broadcast(
                                                "proposal",
                                                shared.event_data("proposal", data),
                                            );
                                        }
                                    }
                                    Err(e) => eprintln!("sy-service: change ledger: {e}"),
                                }
                            }
                            // The growth loop (L7.1): each change whose window closed gets its
                            // follow-up (keep and archive, revert, or retire) as a proposal.
                            let key = shared.lock.lock().ok().and_then(|l| l.key().cloned());
                            match sy_service::growth::tick(&root, &store, key.as_ref()) {
                                Ok(made) => {
                                    for saved in made {
                                        let files: Vec<&str> =
                                            saved.changes.iter().map(|c| c.path.as_str()).collect();
                                        let data = serde_json::json!({"id": saved.id,
                                            "title": saved.title, "files": files});
                                        notify(&shared, "proposal", &data);
                                        if let Some(api) = &api {
                                            api.broadcast(
                                                "proposal",
                                                shared.event_data("proposal", data),
                                            );
                                        }
                                    }
                                }
                                Err(e) => eprintln!("sy-service: growth loop: {e}"),
                            }
                        }
                        std::thread::sleep(Duration::from_secs(24 * 3600));
                    }
                });
            }
            // The filing rules: a workspace opened here that has none is offered them once, and a
            // newer version once, as a proposal to review. Nothing is written.
            if let Some(store) = shared.store.clone() {
                let (ix, api, shared) = (ix.clone(), api.clone(), shared.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(sy_service::filing::FIRST);
                    while sy_service::pause::active() {
                        std::thread::sleep(sy_service::pause::RECHECK);
                    }
                    let Ok(root) = ix.lock().map(|i| i.root().to_path_buf()) else {
                        return;
                    };
                    let created =
                        chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                    match sy_service::filing::offer(&root, &store, &created) {
                        Ok(Some(saved)) => {
                            let files: Vec<&str> =
                                saved.changes.iter().map(|c| c.path.as_str()).collect();
                            let data = serde_json::json!({"id": saved.id, "title": saved.title,
                                "files": files});
                            notify(&shared, "proposal", &data);
                            if let Some(api) = &api {
                                api.broadcast("proposal", shared.event_data("proposal", data));
                            }
                        }
                        Ok(None) => {}
                        Err(e) => eprintln!("sy-service: filing rules: {e}"),
                    }
                });
            }
            // The routing suite, nightly (D134, D276): the full suite, directions too, soon after
            // start and then once a day. Its gate failures join Health's issues; nothing is written.
            {
                let (ix, api, shared) = (ix.clone(), api.clone(), shared.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(sy_service::routing::FIRST);
                    loop {
                        // Paused from the tray: this pass waits until the pause ends.
                        if sy_service::pause::active() {
                            std::thread::sleep(sy_service::pause::RECHECK);
                            continue;
                        }
                        if let Ok(root) = ix.lock().map(|i| i.root().to_path_buf()) {
                            match shared.routing.test(&root, "nightly") {
                                Ok(run) => {
                                    if let Some(api) = &api {
                                        let data = serde_json::json!({"status": run.status,
                                            "failed": run.failed, "metric": run.metric});
                                        api.broadcast(
                                            "routing",
                                            shared.event_data("routing", data),
                                        );
                                    }
                                }
                                Err(e) => eprintln!("sy-service: routing suite: {e}"),
                            }
                        }
                        std::thread::sleep(sy_service::routing::EVERY);
                    }
                });
            }
            // Watch (Stage 4 item 5): it looks at this device's accounts and setup soon after
            // start, then every 30 minutes. A new problem notifies once; every finding joins
            // Health's issues. It reads no token and changes nothing.
            {
                let (ix, api, shared) = (ix.clone(), api.clone(), shared.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(20));
                    loop {
                        // Paused from the tray: this pass waits until the pause ends.
                        if sy_service::pause::active() {
                            std::thread::sleep(sy_service::pause::RECHECK);
                            continue;
                        }
                        let repos: Vec<std::path::PathBuf> = ix
                            .lock()
                            .map(|i| vec![i.root().to_path_buf()])
                            .unwrap_or_default();
                        let run = sy_access::watch::run_real;
                        let read = sy_access::watch::read_real;
                        let probe = sy_access::watch::Probe::device(&run, &read, repos);
                        let report = sy_access::watch::run(&probe);
                        let before = probe
                            .access
                            .as_deref()
                            .and_then(sy_access::watch::load_last);
                        for f in sy_access::watch::new_since(before.as_ref(), &report) {
                            let data = serde_json::json!({"key": f.key, "check": f.check, "summary": f.summary});
                            notify(&shared, "watch", &data);
                            if let Some(api) = &api {
                                api.broadcast("watch", shared.event_data("watch", data));
                            }
                        }
                        if let Some(dir) = probe.access.as_deref()
                            && let Err(e) = sy_access::watch::save_last(dir, &report)
                        {
                            eprintln!("sy-service: watch: {e}");
                        }
                        if let Ok(mut slot) = shared.watch.lock() {
                            *slot = Some(report);
                        }
                        std::thread::sleep(Duration::from_secs(30 * 60));
                    }
                });
            }
            // D197: with the switch on, Synapse's entries are kept in every agent app: a pass soon
            // after start, then every 5 minutes, placing what a new app or a removed entry lacks.
            // Each change notifies once; nothing happens with the switch off.
            {
                let (ix, api, shared) = (ix.clone(), api.clone(), shared.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(30));
                    loop {
                        // Paused from the tray: this pass waits until the pause ends.
                        if sy_service::pause::active() {
                            std::thread::sleep(sy_service::pause::RECHECK);
                            continue;
                        }
                        if sy_service::keeper::on()
                            && let (Some(access), Some(sy)) = (
                                sy_access::daemon::data_dir(),
                                sy_service::keeper::sy_beside(),
                            )
                            && let Ok(ws) = ix.lock().map(|i| i.root().to_path_buf())
                        {
                            let targets = sy_service::keeper::targets_for(Some(&access), Some(&ws));
                            match sy_service::keeper::keep(&access, &ws, &targets, &sy) {
                                Ok(done) if !done.is_empty() => {
                                    // G10: counted in the tray's "Handled today" line.
                                    sy_service::handled::record_here(
                                        &done
                                            .iter()
                                            .map(|d| format!("Kept tools in {d}"))
                                            .collect::<Vec<_>>(),
                                    );
                                    let data = serde_json::json!({"placed": done});
                                    notify(&shared, "agent_tools", &data);
                                    if let Some(api) = &api {
                                        api.broadcast(
                                            "agent_tools",
                                            shared.event_data("agent_tools", data),
                                        );
                                    }
                                }
                                Ok(_) => {}
                                Err(e) => eprintln!("sy-service: agent tools: {e}"),
                            }
                        }
                        std::thread::sleep(Duration::from_secs(5 * 60));
                    }
                });
            }
            // Sign-ins that run out (tray design G5): an hourly look at the access process's record
            // of the Linear app token. A week before it ends, and once it has, one notification.
            {
                let (api, shared) = (api.clone(), shared.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(60));
                    loop {
                        let said = sy_service::linear_route::beside().ok().and_then(|run| {
                            sy_service::linear_route::forward(
                                "signin",
                                &serde_json::json!({}),
                                &run,
                            )
                            .ok()
                        });
                        let now = chrono::Utc::now().timestamp();
                        if let (Some(said), Some(dir)) = (said, sy_service::settings::data_dir())
                            && let Some(e) = sy_service::signins::ending("linear", &said, now)
                            && sy_service::signins::first_time(&dir, &e)
                        {
                            notify(&shared, "signin", &e.data());
                            if let Some(api) = &api {
                                api.broadcast("signin", e.data());
                            }
                        }
                        std::thread::sleep(Duration::from_secs(60 * 60));
                    }
                });
            }
            lock_target = Some((shared.clone(), api.clone()));
            fix_runs = Some(shared.fixes.clone());
            let notify_shared = shared.clone();
            let announce = move |kind: &str, data: serde_json::Value| {
                eprintln!("sy-service: {kind} {data}");
                notify(&notify_shared, kind, &data);
                if let Some(api) = &api3 {
                    api.broadcast(kind, data);
                }
            };
            checker(
                ix.clone(),
                shared.clone(),
                requests,
                ask.clone(),
                move |n| {
                    if let Note::Status(s) = &n {
                        if let Ok(mut slot) = shared2.status.lock() {
                            *slot = Some(s.clone());
                        }
                        if let Some(api) = &api2 {
                            api.broadcast("status", status_json(Some(s)));
                        }
                    }
                    let _ = note.send_event(n);
                },
                announce,
            );
            let again = ask.clone();
            service = Service::start(ix, watch::Timing::default(), move |change| {
                let mut paths = Vec::new();
                match change {
                    Ok(c) => {
                        paths.clone_from(&c.paths);
                        if let Ok(mut r) = shared.last_report.lock() {
                            *r = c.report.clone();
                        }
                        shared.changed();
                        if let (Some(api), Ok(data)) = (&api, serde_json::to_value(&c)) {
                            api.broadcast("change", data);
                        }
                    }
                    Err(e) => eprintln!("sy-service: {e}"),
                }
                let _ = again.send(paths);
            })
            .map_err(|e| eprintln!("sy-service: can't watch: {e}"))
            .ok();
            let _ = ask.send(Vec::new());
        }
        Err(e) => first = Some(Status::unreachable(&e)),
    }

    let workspace = MenuItem::new(format!("Workspace: {name}"), false, None);
    let issues = MenuItem::new("Checking…", false, None);
    let needs = MenuItem::new(NeedsYou::default().words(), false, None);
    let next = MenuItem::new("Next: …", false, None);
    let run_checks = MenuItem::new("Run checks now", true, None);
    let open = MenuItem::new("Open", true, None);
    let lock = MenuItem::new("Lock", false, None); // item 14
    // Shown only once remote context has something to say: set up, or set up and failing.
    let remote = MenuItem::new("", false, None);
    let mut remote_shown = false;
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[
        &workspace,
        &issues,
        &needs,
        &next,
        &PredefinedMenuItem::separator(),
        &run_checks,
        &open,
        &lock,
        &PredefinedMenuItem::separator(),
        &quit,
    ]);
    let mut tray: Option<TrayIcon> = None;
    // What the tooltip says: the checks' words, then what waits on you.
    let mut words = String::from("Checking…");
    let mut waiting = NeedsYou::default();
    // The icon's level, kept so the icon can be made again when the app's tray goes away.
    let mut level = Level::Good;
    // One menu-bar icon (D4): while the app's tray is up, this one isn't shown.
    let mut app_tray = data_dir().is_some_and(|d| sy_service::tray_owner::app_holds(&d));
    {
        let note = proxy.clone();
        std::thread::spawn(move || {
            let mut last = None;
            loop {
                std::thread::sleep(sy_service::tray_owner::EVERY);
                let now = data_dir().is_some_and(|d| sy_service::tray_owner::app_holds(&d));
                if last != Some(now) {
                    last = Some(now);
                    let _ = note.send_event(Note::AppTray(now));
                }
            }
        });
    }
    let tray_menu = menu.clone();
    let make_tray = move |level: Level, tip: String| {
        let builder = TrayIconBuilder::new()
            .with_menu(Box::new(tray_menu.clone()))
            .with_tooltip(tip);
        let mark = icon_for(level).expect("a valid icon");
        // A plain mark is drawn as a template on the Mac (it follows the menu bar's colour); a
        // mark with a coloured dot keeps its colours.
        #[cfg(target_os = "macos")]
        let builder = if icon::template(level) {
            builder.with_icon_templated(mark)
        } else {
            builder.with_icon(mark)
        };
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(mark);
        builder
            .build()
            .map_err(|e| eprintln!("sy-service: no tray icon: {e}"))
            .ok()
    };

    // From the app's bundle: notifications (asked for once), and locking when the screen locks
    // or the Mac sleeps. Both are registered on the main thread, before the loop runs.
    #[cfg(target_os = "macos")]
    if sy_os::mac::in_bundle() {
        if let Err(e) = sy_os::mac::notifications_start() {
            eprintln!("sy-service: no notifications: {e}");
        }
        if let Some((shared, api)) = lock_target.clone() {
            sy_os::mac::on_lock_signals(move |why| {
                let Ok(mut lock) = shared.lock.lock() else {
                    return;
                };
                if lock.available() && !lock.locked() {
                    lock.lock();
                    eprintln!("sy-service: locked: {why}");
                    if let Some(api) = &api {
                        api.broadcast("lock", lock.state());
                    }
                }
            });
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = &lock_target;
    // Windows and Linux: the identity toasts need, and the desktop's notification service.
    #[cfg(windows)]
    if let Err(e) = sy_os::toast::register(&sy_service::notices::app_name()) {
        eprintln!("sy-service: no notifications: {e}");
    }
    #[cfg(target_os = "linux")]
    if let Err(e) = sy_os::freedesktop::start(&sy_service::notices::app_name()) {
        eprintln!("sy-service: no notifications: {e}");
    }

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let _keep = &service;
        let _sources = &source_watch;
        match event {
            // The icon is made once the loop runs, as the Mac requires.
            Event::NewEvents(StartCause::Init) => {
                let status = first.take().unwrap_or(Status {
                    level: Level::Good,
                    counts: Default::default(),
                    words: "Checking…".into(),
                });
                issues.set_text(&status.words);
                words.clone_from(&status.words);
                level = status.level;
                if !app_tray {
                    tray = make_tray(level, tooltip(&name, &words, waiting));
                }
            }
            Event::UserEvent(Note::AppTray(up)) => {
                app_tray = up;
                if up {
                    tray = None;
                } else if tray.is_none() {
                    tray = make_tray(level, tooltip(&name, &words, waiting));
                    if let Some(t) = &tray {
                        t.set_title((waiting.total() > 0).then(|| waiting.total().to_string()));
                    }
                }
            }
            Event::UserEvent(Note::Status(status)) => {
                issues.set_text(&status.words);
                words.clone_from(&status.words);
                level = status.level;
                if let Some(t) = &tray {
                    // Only the Mac swaps the mark here, as before (tray-icon's old combined call
                    // did nothing elsewhere).
                    #[cfg(target_os = "macos")]
                    let _ = if icon::template(status.level) {
                        t.set_icon_templated(icon_for(status.level))
                    } else {
                        t.set_icon(icon_for(status.level))
                    };
                    let _ = t.set_tooltip(Some(tooltip(&name, &words, waiting)));
                }
                eprintln!("sy-service: {:?}, {}", status.level, status.words);
            }
            // The count beside the icon (the Mac's menu bar, and Linux's indicators; Windows shows
            // it in the tooltip), and a menu line that opens what waits.
            Event::UserEvent(Note::NeedsYou(now)) => {
                waiting = now;
                needs.set_text(now.words());
                needs.set_enabled(now.total() > 0);
                if let Some(t) = &tray {
                    t.set_title((now.total() > 0).then(|| now.total().to_string()));
                    let _ = t.set_tooltip(Some(tooltip(&name, &words, waiting)));
                }
            }
            Event::UserEvent(Note::Remote(line)) => {
                remote.set_text(line);
                if !remote_shown {
                    // After "Next": the status lines, then the actions.
                    remote_shown = menu.insert(&remote, 4).is_ok();
                }
            }
            Event::UserEvent(Note::NextAction(text)) => {
                next.set_text(text.unwrap_or_else(|| "Next: none recorded".into()));
            }
            Event::UserEvent(Note::Menu(id)) => {
                if id == quit.id() {
                    // A fix run stops gracefully: the files being drafted get a moment to finish,
                    // and whatever doesn't is kept as drafted; the next start shows it (D192).
                    if let Some(f) = &fix_runs {
                        f.stop_all(Duration::from_secs(20));
                    }
                    tray = None;
                    *control_flow = ControlFlow::Exit;
                } else if id == run_checks.id() {
                    let _ = ask.send(Vec::new());
                } else if id == open.id() {
                    open_app();
                } else if id == needs.id() {
                    open_link(waiting.link());
                }
            }
            _ => {}
        }
    });
}

/// `--once`: the status, printed, with no tray.
fn once() -> Result<String, String> {
    let settings = Settings::load()?;
    let ix = Mutex::new(open_index(&settings)?);
    let (_, status) = check(&ix);
    let next = next_action(&ix).unwrap_or_default();
    Ok(format!("{:?}: {}\n{next}", status.level, status.words))
}

/// `--uninstall [--purge]` (S12): autostart off, then the app's files outside its data folder, and
/// the data folder too with `--purge`. Refused while the service runs, which would write them again.
fn uninstall(purge: bool) -> Result<String, String> {
    let data = data_dir();
    if let Some(d) = &data
        && sy_service::server::Client::connect(&sy_service::server::socket_path(d), "uninstall")
            .is_ok()
    {
        return Err("The service is running: quit it from its menu, then run this again.".into());
    }
    // Synapse's writes outside its folders (the doors, its MCP entries, the workspace in each
    // app) come out first, with `sy uninstall`: their backups are in the data folder, and an
    // entry left behind would run a `sy` that's about to be deleted (D208).
    if let Some(w) = sy_access::uninstall::Where::here()
        && sy_access::uninstall::anything_left(&w)
    {
        return Err(format!(
            "Synapse still has {} write(s) recorded outside its folders: git's helper, agent apps' MCP entries or the workspace's rules. Run `sy uninstall --apply` in your own terminal first, then this again.",
            sy_access::uninstall::list(&w).len()
        ));
    }
    autostart::disable()?;
    // The identity Windows shows notifications under (S12).
    #[cfg(windows)]
    sy_os::toast::forget()?;
    let home = directories::UserDirs::new()
        .ok_or("no home folder")?
        .home_dir()
        .to_path_buf();
    // The workspace's fallback timer takes nightly upkeep back.
    if let Some(at) = sy_service::upkeep_run::Places::here() {
        sy_service::upkeep_run::release_all(&at)?;
    }
    let removed = sy_service::uninstall::clean(&home, data.as_deref(), purge);
    let text = sy_service::uninstall::report(&removed, data.as_deref(), purge);
    if removed.failed.is_empty() {
        Ok(text)
    } else {
        Err(text)
    }
}

/// `--mcp <workspace>`: the MCP tool surface v2 for a connected agent, on stdio (L1.1). Destructive
/// tools ask the person in the app, through the service (L1.6); with no app, they refuse.
fn mcp(workspace: &str, dialect: Option<&str>) -> Result<String, String> {
    let mut surface = sy_service::mcp::Surface::open(Path::new(workspace), dialect)?;
    if let Some(guard) = sy_service::mcp::AppGuard::here() {
        surface.guard = Box::new(guard);
    }
    sy_service::mcp::server::serve_stdio(surface).map(|()| String::new())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().unwrap_or_default();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => run().map(|()| String::new()),
        ["--once"] => once(),
        ["--autostart", "on"] => autostart::enable(&exe).map(|()| "Starts at login.".into()),
        ["--autostart", "off"] => autostart::disable().map(|()| "Doesn't start at login.".into()),
        ["--autostart", "status"] => Ok(if autostart::enabled() { "on" } else { "off" }.into()),
        ["--version"] => Ok(format!("sy-service {}", env!("CARGO_PKG_VERSION"))),
        ["--uninstall"] => uninstall(false),
        ["--uninstall", "--purge"] => uninstall(true),
        ["--mcp", ws] => mcp(ws, None),
        ["--mcp", ws, "--dialect", d] => mcp(ws, Some(d)),
        _ => Err("usage: sy-service [--once | --autostart on|off|status | --uninstall [--purge] | --mcp <workspace> [--dialect <name>] | --version]".into()),
    };
    match result {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("sy-service: {e}");
            ExitCode::FAILURE
        }
    }
}
