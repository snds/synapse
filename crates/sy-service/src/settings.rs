//! Which workspace the app and the service work on, and with what layout. Both read the same
//! `settings.json` in the app's data folder. Without one: `~/Projects/workspace` and the built-in
//! layout, until workspaces carry a `workspace.json` of their own.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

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
    set_in(&dir.join("settings.json"), key, value)
}

/// [`set`], on `file`. A file that's there but can't be read or doesn't parse is left alone.
pub fn set_in(file: &Path, key: &str, value: Option<&str>) -> Result<(), String> {
    let mut saved = read_map(file)?;
    match value {
        Some(v) => saved.insert(key.to_owned(), Value::String(v.to_owned())),
        None => saved.remove(key),
    };
    let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    crate::prefs::write_atomic(file, &text)
}

/// The saved settings, for a writer: empty when there's no file yet, and an error when there is
/// one that can't be read or doesn't parse (a hand edit with a stray comma, or a half-written
/// file). Saving over such a file would lose every key in it.
pub fn read_map(file: &Path) -> Result<Map<String, Value>, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| format!("{} doesn't parse: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(format!("{} can't be read: {e}", file.display())),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_does_not_parse_is_never_saved_over() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("settings.json");
        // No file yet: the first key makes one.
        set_in(&file, "region", Some("en-GB")).unwrap();
        set_in(&file, "remote_context_listen", Some("100.64.0.1:7414")).unwrap();
        let kept = read_map(&file).unwrap();
        assert_eq!(kept.len(), 2);
        // A hand edit with a stray comma, or a half-written file: refused, and left as it is.
        for broken in ["{\"region\": \"en-GB\",}", "{\"region\": \"en", "", "[]"] {
            std::fs::write(&file, broken).unwrap();
            let e = set_in(&file, "auto_check", Some("on")).unwrap_err();
            assert!(e.contains("doesn't parse"), "{e}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        }
        // Removing a key keeps the others.
        std::fs::write(&file, "{\"a\": \"1\", \"b\": \"2\"}").unwrap();
        set_in(&file, "a", None).unwrap();
        assert_eq!(read_map(&file).unwrap().keys().collect::<Vec<_>>(), ["b"]);
    }
}
