//! The desktop app's Rust side: the window's commands, forwarded to the service through the local
//! API (D91, D96). The service holds the index and runs the checks; the app holds no index of its
//! own, and no secrets.

use std::path::PathBuf;
use std::time::{Duration, Instant};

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

/// A client of the service, starting the service first if it isn't running.
fn connect(client: &str) -> Result<Client, String> {
    let path = server::socket_path(&data_dir().ok_or("no data folder")?);
    if let Ok(c) = Client::connect(&path, client) {
        return Ok(c);
    }
    let exe = service_exe()
        .filter(|p| p.exists())
        .ok_or("the service isn't running, and its program isn't beside the app")?;
    std::process::Command::new(&exe)
        .spawn()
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

/// The service methods the window may call, and nothing else (threat T2).
const ALLOWED: [&str; 96] = [
    "overview",
    "overrides",
    "draft_fixes",
    "agent_fix_estimate",
    "agent_fix",
    "agent_fix_jobs",
    "agent_fix_stop",
    "issue_prompt",
    "agent_entries",
    "agent_tools_keep",
    "agent_tools_remove",
    "web_base",
    "open_url",
    "profile",
    "project_timeline",
    "project_connections",
    "project_work",
    "session_pin",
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
    "history",
    "impact",
    "proposals",
    "proposal",
    "apply",
    "commit",
    "undo",
    "dismiss",
    "release",
    "region",
    "agent_apps",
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
    "graph",
    // Health's workspace tools (item 7): list them, start a run, see the runs.
    "tools",
    "tool_run",
    "tool_jobs",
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
    // The Harnesses screen (Stage H, H3): the list and runs, a person's decision on a criterion, and
    // trusting or withdrawing trust in a workspace tool (D140, D143, D144).
    "harnesses",
    "harness_decide",
    "harness_trust_tool",
    "harness_intent",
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
                    let _ = c.events(|kind, data| {
                        let _ = app.emit("sy:event", json!({"kind": kind, "data": data}));
                    });
                }
                Err(e) => eprintln!("events: {e}"),
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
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
    if let Ok(mut kept) = app.state::<OpenedLink>().0.lock() {
        *kept = Some(url);
    }
    let _ = app.emit("sy:open", ());
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The waiting link, once: the page navigates to it.
#[tauri::command]
fn take_link(kept: tauri::State<'_, OpenedLink>) -> Option<String> {
    kept.0.lock().ok().and_then(|mut l| l.take())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let brand: serde_json::Value = serde_json::from_str(BRAND).expect("brand.json is valid");
    let name = brand["name"].as_str().unwrap_or("Workspace").to_owned();
    tauri::Builder::default()
        // First: a second start (how Windows opens a link) hands its link to this one and exits.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .manage(OpenedLink::default())
        .invoke_handler(tauri::generate_handler![api, take_link])
        .setup(move |app| {
            use tauri_plugin_deep_link::DeepLinkExt;
            if let Some(window) = app.get_webview_window("main") {
                window.set_title(&name)?;
            }
            relay_events(app.handle().clone());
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
        .run(tauri::generate_context!())
        .expect("error while running the app");
}

#[cfg(test)]
mod tests {
    use super::*;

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
