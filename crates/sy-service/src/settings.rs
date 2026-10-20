//! Which workspace the app and the service work on, and with what layout. Both read the same
//! `settings.json` in the app's data folder. Without one: `~/Projects/workspace` and the built-in
//! layout, until workspaces carry a `workspace.json` of their own.

use std::path::PathBuf;

/// The layout for Sean's workspace.
pub const DEFAULT_LAYOUT: &str =
    include_str!("../../../docs/model/dialects/snds-workspace.layout.json");

/// The app's data folder: the index, saved proposals, settings and the service's lock.
pub fn data_dir() -> Option<PathBuf> {
    Some(
        directories::ProjectDirs::from("design", "snds", "sy")?
            .data_local_dir()
            .to_path_buf(),
    )
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub workspace: PathBuf,
    /// The layout map's JSON.
    pub layout: String,
    /// A BCP 47 tag that overrides the system's region on this device (item 12).
    pub region: Option<String>,
}

/// An on/off setting in `settings.json` (`"on"` or `"off"`), or `default` when it isn't set.
pub fn flag(key: &str, default: bool) -> bool {
    data_dir()
        .and_then(|d| std::fs::read_to_string(d.join("settings.json")).ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get(key).and_then(|x| x.as_str()).map(|s| s == "on"))
        .unwrap_or(default)
}

/// Sets one key in `settings.json`, keeping the others; `None` removes it. Only the app's own
/// settings: never the workspace.
pub fn set(key: &str, value: Option<&str>) -> Result<(), String> {
    let dir = data_dir().ok_or("no home folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("settings.json");
    let mut saved: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    match value {
        Some(v) => saved.insert(key.to_owned(), serde_json::Value::String(v.to_owned())),
        None => saved.remove(key),
    };
    let tmp = file.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &file).map_err(|e| e.to_string())
}

impl Settings {
    pub fn load() -> Result<Settings, String> {
        let file = data_dir().ok_or("no home folder")?.join("settings.json");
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
        let region = saved
            .get("region")
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        Ok(Settings {
            workspace,
            layout,
            region,
        })
    }
}
