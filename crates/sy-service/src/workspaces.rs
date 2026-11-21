//! The workspaces this device knows, and switching between them (X16 fixes; the briefs' Y-01).
//!
//! The service works on one workspace at a time: `settings.json`'s `workspace` ([`Settings`]).
//! Every workspace Create writes is remembered in the same file's `workspaces` list, so the
//! workspace menu shows it at once, with no separate import. Opening one sets `workspace` and
//! restarts the service, which opens the new folder's index on its way up.
//!
//! | Method | What it does |
//! |---|---|
//! | `workspaces` | The open workspace and the others this device knows, as the menu lists them |
//! | `workspace_open {path}` | Makes a known workspace the open one; the service restarts to open it |
//! | `create_dest {}` | Where a new workspace goes by default: a free `Synapse` folder in the home folder |
//!
//! [`Settings`]: crate::settings::Settings

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// The key in `settings.json` that lists the workspaces this device knows.
const KEY: &str = "workspaces";

/// The product's name, for the default folder (D37: from the brand file, never spelled).
fn brand_name() -> String {
    serde_json::from_str::<Value>(include_str!("../../../brand/brand.json"))
        .ok()
        .and_then(|v| v["name"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "Workspace".to_owned())
}

/// The workspaces remembered in `file`, in the order they were added.
pub fn known_in(file: &Path) -> Vec<PathBuf> {
    crate::settings::read_map(file)
        .ok()
        .and_then(|m| m.get(KEY).cloned())
        .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

/// Adds `path` to the list in `file`, once; the other keys stay as they are.
pub fn remember_in(file: &Path, path: &Path) -> Result<(), String> {
    let mut saved = crate::settings::read_map(file)?;
    let mut list = known_in(file);
    if list.iter().any(|p| p == path) {
        return Ok(());
    }
    list.push(path.to_path_buf());
    let list: Vec<String> = list.iter().map(|p| p.display().to_string()).collect();
    saved.insert(KEY.to_owned(), json!(list));
    let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    crate::prefs::write_atomic(file, &text)
}

/// The settings file in the app's data folder.
fn settings_file() -> Result<PathBuf, String> {
    Ok(crate::settings::data_dir()
        .ok_or("no data folder")?
        .join("settings.json"))
}

/// Remembers a workspace Create just wrote, so the menu lists it.
pub fn remember(path: &Path) -> Result<(), String> {
    remember_in(&settings_file()?, path)
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// The menu's rows: the open workspace first, then the others this device knows that are still
/// folders. `files` is the open one's count from the index; the others' aren't counted.
pub fn list_in(file: &Path, open: &Path, files: Option<u64>) -> Value {
    let mut rows = vec![json!({
        "path": open.display().to_string(), "name": name_of(open), "open": true,
        "remote": null, "persona": null, "files": files,
    })];
    for p in known_in(file) {
        if p == open || !p.is_dir() {
            continue;
        }
        rows.push(json!({
            "path": p.display().to_string(), "name": name_of(&p), "open": false,
            "remote": null, "persona": null, "files": null,
        }));
    }
    Value::Array(rows)
}

/// Makes `path` the open workspace in `file`. Only a workspace this device knows, or the open
/// one, and only while it is a folder.
pub fn open_in(file: &Path, open: &Path, path: &Path) -> Result<(), String> {
    if path != open && !known_in(file).iter().any(|p| p == path) {
        return Err(format!(
            "{} isn't a workspace on this device",
            path.display()
        ));
    }
    if !path.is_dir() {
        return Err(format!("{} isn't a folder any more", path.display()));
    }
    crate::settings::set_in(file, "workspace", Some(&path.display().to_string()))
}

/// The first free place for a new workspace in `home`: `<home>/<name>`, else `<name>-2`, `-3`…
/// A folder that is there but empty is free too, since Create writes into an empty folder.
pub fn default_dest_in(home: &Path, name: &str) -> PathBuf {
    let free = |p: &Path| match std::fs::read_dir(p) {
        Ok(mut d) => d.next().is_none(),
        Err(_) => !p.exists(),
    };
    let first = home.join(name);
    if free(&first) {
        return first;
    }
    (2..1000)
        .map(|n| home.join(format!("{name}-{n}")))
        .find(|p| free(p))
        .unwrap_or(first)
}

/// The `workspaces`, `workspace_open` and `create_dest` methods. `open` is the workspace the
/// service has open; `files` its file count.
pub fn api(method: &str, params: &Value, open: &Path, files: Option<u64>) -> Result<Value, String> {
    match method {
        "workspaces" => Ok(list_in(&settings_file()?, open, files)),
        "workspace_open" => {
            let path = params
                .get("path")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .ok_or("which workspace to open")?;
            let path = PathBuf::from(path);
            if path == open {
                return Ok(json!({"path": path.display().to_string(), "restarting": false}));
            }
            let file = settings_file()?;
            open_in(&file, open, &path)?;
            // The new workspace opens as the service starts: it exits once it has answered, and
            // the app's next call starts it again (as for an update, "quit").
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(300));
                std::process::exit(0);
            });
            Ok(json!({"path": path.display().to_string(), "restarting": true}))
        }
        "create_dest" => {
            let home = directories::UserDirs::new()
                .ok_or("no home folder")?
                .home_dir()
                .to_path_buf();
            let dest = default_dest_in(&home, &brand_name());
            Ok(json!({"home": home.display().to_string(), "dest": dest.display().to_string()}))
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_workspace_is_remembered_once_and_listed_after_the_open_one() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("data").join("settings.json");
        let open = d.path().join("workspace");
        let made = d.path().join("Synapse");
        std::fs::create_dir_all(&open).unwrap();
        std::fs::create_dir_all(&made).unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        crate::settings::set_in(&file, "region", Some("en-GB")).unwrap();
        remember_in(&file, &made).unwrap();
        remember_in(&file, &made).unwrap();
        assert_eq!(known_in(&file), vec![made.clone()]);
        // The other keys stay.
        assert_eq!(crate::settings::read_map(&file).unwrap()["region"], "en-GB");
        let rows = list_in(&file, &open, Some(12));
        let rows = rows.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["open"], true);
        assert_eq!(rows[0]["files"], 12);
        assert_eq!(rows[1]["name"], "Synapse");
        assert_eq!(rows[1]["open"], false);
        // A remembered folder that is gone isn't listed.
        std::fs::remove_dir(&made).unwrap();
        assert_eq!(list_in(&file, &open, None).as_array().unwrap().len(), 1);
    }

    #[test]
    fn only_a_known_folder_can_be_opened() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("settings.json");
        let open = d.path().join("workspace");
        let made = d.path().join("made");
        let stranger = d.path().join("stranger");
        for p in [&open, &made, &stranger] {
            std::fs::create_dir_all(p).unwrap();
        }
        let e = open_in(&file, &open, &stranger).unwrap_err();
        assert!(e.contains("isn't a workspace on this device"), "{e}");
        remember_in(&file, &made).unwrap();
        open_in(&file, &open, &made).unwrap();
        let saved = crate::settings::read_map(&file).unwrap();
        assert_eq!(saved["workspace"], made.display().to_string());
    }

    #[test]
    fn the_default_folder_is_the_first_free_one_in_the_home_folder() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        assert_eq!(default_dest_in(h, "Synapse"), h.join("Synapse"));
        // An empty folder is still free.
        std::fs::create_dir(h.join("Synapse")).unwrap();
        assert_eq!(default_dest_in(h, "Synapse"), h.join("Synapse"));
        std::fs::write(h.join("Synapse").join("notes.md"), "mine").unwrap();
        assert_eq!(default_dest_in(h, "Synapse"), h.join("Synapse-2"));
    }
}
