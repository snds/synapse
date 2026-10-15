//! The desktop app's Rust side: commands the interface calls, backed by the engine crates.
//! Everything shown comes from the index (D85), never from a second copy of the logic.

use std::path::PathBuf;

use serde::Serialize;
use sy_check::Issue;
use sy_index::{Coverage, Index, Report};
use sy_model::layout::Layout;
use tauri::Manager;

/// The app's visible name, from the brand file at build time (D37).
const BRAND: &str = include_str!("../../../brand/brand.json");
/// The layout for Sean's workspace until workspaces carry a workspace.json of their own.
const DEFAULT_LAYOUT: &str =
    include_str!("../../../docs/model/dialects/snds-workspace.layout.json");

/// Which workspace to show, and with what layout. Read from settings.json in the app's data folder
/// when it exists; otherwise ~/Projects/workspace with the built-in layout.
struct Settings {
    workspace: PathBuf,
    layout: String,
}

fn settings() -> Result<Settings, String> {
    let dirs = directories::ProjectDirs::from("design", "snds", "sy").ok_or("no home folder")?;
    let file = dirs.data_local_dir().join("settings.json");
    let saved: serde_json::Value = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let home = directories::UserDirs::new()
        .ok_or("no home folder")?
        .home_dir()
        .to_path_buf();
    let workspace = saved
        .get("workspace")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("Projects/workspace"));
    let layout = match saved.get("layout").and_then(|v| v.as_str()) {
        Some(path) => std::fs::read_to_string(path)
            .map_err(|e| format!("can't read the layout {path}: {e}"))?,
        None => DEFAULT_LAYOUT.to_owned(),
    };
    Ok(Settings { workspace, layout })
}

/// Everything Home and Health need from one index refresh and one run of the checks.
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
}

fn overview_for(settings: &Settings, db: Option<PathBuf>) -> Result<Overview, String> {
    let layout = Layout::from_json(&settings.layout)?;
    let db = db
        .or_else(|| Index::default_path(&settings.workspace))
        .ok_or_else(|| format!("can't find the folder {}", settings.workspace.display()))?;
    let mut ix = Index::open(&db, &settings.workspace, layout).map_err(|e| e.to_string())?;
    let report = ix.refresh().map_err(|e| e.to_string())?;
    let coverage = ix.coverage().map_err(|e| e.to_string())?;
    let checks = sy_check::run(&ix)?;
    Ok(Overview {
        workspace: settings.workspace.display().to_string(),
        report,
        coverage,
        issues: checks.issues,
        migrated: checks.migrated,
    })
}

/// Refreshes the index, runs the checks and returns what Home and Health show. Runs off the main
/// thread; a full index of a 2,000-file workspace takes about a second, and an unchanged one with
/// its checks about 0.2 s.
#[tauri::command]
async fn overview() -> Result<Overview, String> {
    let result = tauri::async_runtime::spawn_blocking(|| overview_for(&settings()?, None))
        .await
        .map_err(|e| e.to_string())?;
    // Debug builds say what each call returned, so a run shows the interface reached the engine.
    #[cfg(debug_assertions)]
    match &result {
        Ok(o) => eprintln!(
            "overview: {} files, {} issues, {} re-read in {} ms",
            o.coverage.files,
            o.issues.len(),
            o.report.parsed,
            o.report.millis
        ),
        Err(e) => eprintln!("overview failed: {e}"),
    }
    result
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
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the app");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overview_reports_coverage_and_issues() {
        let ws = std::env::temp_dir().join(format!("sy-app-test-{}", std::process::id()));
        std::fs::create_dir_all(ws.join("06-context/memory")).unwrap();
        std::fs::create_dir_all(ws.join("07-projects/other/.git")).unwrap();
        std::fs::write(ws.join("AGENTS.md"), "# Contract\n").unwrap();
        std::fs::write(
            ws.join("06-context/memory/bad.md"),
            "---\ndescription: @x\n---\n",
        )
        .unwrap();
        let db = ws.with_extension("sqlite");
        let o = overview_for(
            &Settings {
                workspace: ws.clone(),
                layout: DEFAULT_LAYOUT.to_owned(),
            },
            Some(db.clone()),
        )
        .unwrap();
        assert_eq!(o.coverage.files, 2);
        assert_eq!(o.coverage.nested_repos, 1);
        let checks: Vec<&str> = o.issues.iter().map(|i| i.check.as_str()).collect();
        // Most severe first. AGENTS.md has no ID yet: before migration that's one grouped item (D88).
        assert_eq!(
            checks,
            [
                "structure.schema",
                "coverage.should-move",
                "identity.present"
            ]
        );
        assert!(!o.migrated);
        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_file(&db);
    }
}
