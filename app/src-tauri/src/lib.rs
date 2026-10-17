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

/// The service program: beside the app's own executable, where packaging puts it and where
/// `cargo build` puts it in development.
fn service_exe() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "sy-service.exe"
    } else {
        "sy-service"
    };
    Some(std::env::current_exe().ok()?.parent()?.join(name))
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

/// What Home and Health show: the service's index and checks (`overview`).
#[tauri::command]
async fn overview() -> Result<Value, String> {
    let result =
        tauri::async_runtime::spawn_blocking(|| connect("app")?.call("overview", Value::Null))
            .await
            .map_err(|e| e.to_string())?;
    // Debug builds say what each call returned, so a run shows the window reached the service.
    #[cfg(debug_assertions)]
    match &result {
        Ok(o) => eprintln!(
            "overview: {} files, {} issues",
            o["coverage"]["files"],
            o["issues"].as_array().map_or(0, Vec::len)
        ),
        Err(e) => eprintln!("overview failed: {e}"),
    }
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let brand: serde_json::Value = serde_json::from_str(BRAND).expect("brand.json is valid");
    let name = brand["name"].as_str().unwrap_or("Workspace").to_owned();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![overview])
        .setup(move |app| {
            if let Some(window) = app.get_webview_window("main") {
                window.set_title(&name)?;
            }
            relay_events(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the app");
}

#[cfg(test)]
mod tests {
    use super::*;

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
