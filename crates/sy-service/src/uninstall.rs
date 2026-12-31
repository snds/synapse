//! Uninstalling (exit test S12; Stage 2 item 16): `sy-service --uninstall` leaves nothing on the
//! computer outside the app's data folder, and `--uninstall --purge` removes that too.
//!
//! - **Autostart off:** the launch agent (Mac), the logon task (Windows), the XDG entry (Linux).
//! - **The app's files in the system's per-user folders:** preferences, caches, saved window
//!   state, the web view's storage (WebKit on the Mac, WebView2 on Windows), HTTP storage, logs.
//!   `scripts/leftovers.py` checks the same list from outside.
//! - **The data folder** (the index, settings, saved proposals) stays unless `--purge`: keeping it
//!   is your choice, and S12 counts only what's outside it.
//!
//! Remove in the app also saves [`snapshot`] first: the files it's about to change, as they are.
//!
//! Deleting the app itself is the system's job (the Trash, or Windows' Apps settings). The
//! service quits after this, so nothing writes the folders again.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sy_access::uninstall::{self as writes, Where};

use crate::autostart::LABEL;

/// The app's bundle ID (D37: identifiers never carry the app's name).
const BUNDLE_ID: &str = "design.snds.sy";

/// Where the app may have left files outside its data folder, under `home`, for this system.
pub fn places(home: &Path) -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        let lib = home.join("Library");
        vec![
            lib.join("LaunchAgents").join(format!("{LABEL}.plist")),
            lib.join("Preferences").join(format!("{BUNDLE_ID}.plist")),
            lib.join("Preferences").join(format!("{LABEL}.plist")),
            lib.join("Caches").join(BUNDLE_ID),
            lib.join("Caches").join(LABEL),
            lib.join("Saved Application State")
                .join(format!("{BUNDLE_ID}.savedState")),
            lib.join("WebKit").join(BUNDLE_ID),
            lib.join("HTTPStorages").join(BUNDLE_ID),
            lib.join("HTTPStorages")
                .join(format!("{BUNDLE_ID}.binarycookies")),
            lib.join("Logs").join(BUNDLE_ID),
            // The update folder the Mac's rebuild stages builds in (U4): a whole app's copy.
            lib.join("Application Support")
                .join("snds")
                .join("updates")
                .join(BUNDLE_ID),
        ]
    } else if cfg!(windows) {
        let local = std::env::var_os("LOCALAPPDATA")
            .map_or_else(|| home.join("AppData").join("Local"), PathBuf::from);
        let roaming = std::env::var_os("APPDATA")
            .map_or_else(|| home.join("AppData").join("Roaming"), PathBuf::from);
        vec![
            local.join(BUNDLE_ID),
            roaming.join(BUNDLE_ID),
            local.join("Temp").join(BUNDLE_ID),
        ]
    } else {
        vec![
            home.join(".config")
                .join("autostart")
                .join(format!("{LABEL}.desktop")),
            home.join(".cache").join(BUNDLE_ID),
        ]
    }
}

/// The snapshots' folder, inside the data folder.
pub const SNAPSHOTS: &str = "before-removal";

/// One file in a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// Where it was.
    pub path: String,
    /// Its copy's name, in the snapshot's folder.
    pub copy: String,
    /// Its permission bits, on systems that have them. The copy itself is for the owner only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<u32>,
}

/// `snapshot.json`: what a snapshot holds, so a file can be put back by hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub taken: String,
    pub files: Vec<Saved>,
}

/// The files undoing the recorded writes changes: each written file, the installers' own records,
/// the app's settings (its switch goes off) and the access process's login item.
fn changed_by_removal(w: &Where) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = writes::list(w)
        .into_iter()
        .map(|i| PathBuf::from(i.path))
        .collect();
    out.extend([
        w.settings(),
        w.access.join("installs.json"),
        w.access.join("surfaces.json"),
    ]);
    if let Ok(entries) = std::fs::read_dir(w.installs()) {
        out.extend(
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "json")),
        );
    }
    out.extend(sy_access::login_item::path(&w.home));
    out.sort();
    out.dedup();
    out
}

/// Limits a file or folder to its owner: agent apps' settings can hold keys.
fn private(path: &Path, mode: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        // The data folder is already the person's own on Windows.
        let _ = (path, mode);
        Ok(())
    }
}

fn mode_of(meta: &std::fs::Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(meta.permissions().mode() & 0o7777)
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        None
    }
}

/// Copies every file removal is about to change, as it is now, into
/// `<data folder>/before-removal/<time>`. The installers' own backups are from before each
/// install; this one has the edits made since. All or nothing: a file that's there but can't be
/// copied is an error, and no half snapshot stays. A file that's already gone is skipped.
/// It lives in the data folder, so it's kept or deleted with it.
pub fn snapshot(w: &Where, now: chrono::DateTime<chrono::Utc>) -> Result<PathBuf, String> {
    let all = w.app_data.join(SNAPSHOTS);
    let name = now.format("%Y%m%dT%H%M%S%3fZ").to_string();
    let part = all.join(format!("{name}.part"));
    let dest = all.join(name);
    let made = fill(w, &part, now).and_then(|()| {
        std::fs::rename(&part, &dest).map_err(|e| format!("{}: {e}", dest.display()))
    });
    match made {
        Ok(()) => Ok(dest),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&part);
            Err(e)
        }
    }
}

fn fill(w: &Where, into: &Path, now: chrono::DateTime<chrono::Utc>) -> Result<(), String> {
    let at = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(into).map_err(|e| at(into, e))?;
    // Closed to others before anything is in it.
    private(into, 0o700).map_err(|e| at(into, e))?;
    let mut files = Vec::new();
    for path in changed_by_removal(w) {
        // Through a link, to what the app reads (dotfiles are often links).
        let meta = match std::fs::metadata(&path) {
            Ok(m) if m.is_file() => m,
            // Not a file any more: removal has nothing of its own to change there.
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(at(&path, e)),
        };
        let bytes = std::fs::read(&path).map_err(|e| at(&path, e))?;
        // Numbered, since two files can have one name.
        let copy = format!(
            "{:03}-{}",
            files.len() + 1,
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        let to = into.join(&copy);
        std::fs::write(&to, bytes).map_err(|e| at(&to, e))?;
        private(&to, 0o600).map_err(|e| at(&to, e))?;
        files.push(Saved {
            path: path.display().to_string(),
            copy,
            mode: mode_of(&meta),
        });
    }
    let manifest = Manifest {
        taken: now.to_rfc3339(),
        files,
    };
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    let to = into.join("snapshot.json");
    std::fs::write(&to, text).map_err(|e| at(&to, e))?;
    private(&to, 0o600).map_err(|e| at(&to, e))
}

/// What an uninstall removed, and what it couldn't.
#[derive(Debug, Default)]
pub struct Removed {
    pub removed: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
}

fn remove(path: &Path, out: &mut Removed) {
    let gone = match std::fs::symlink_metadata(path) {
        Err(_) => return,
        // A link is removed itself, never followed.
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
    };
    match gone {
        Ok(()) => out.removed.push(path.to_path_buf()),
        Err(e) => out.failed.push((path.to_path_buf(), e.to_string())),
    }
}

/// Removes the app's files outside its data folder under `home`, and the data folder too when
/// `purge`. Autostart is switched off first by the caller (it may need the system's tools).
pub fn clean(home: &Path, data: Option<&Path>, purge: bool) -> Removed {
    let mut out = Removed::default();
    for p in places(home) {
        remove(&p, &mut out);
    }
    if purge && let Some(d) = data {
        remove(d, &mut out);
    }
    out
}

/// The report `--uninstall` prints.
pub fn report(r: &Removed, data: Option<&Path>, purge: bool) -> String {
    let mut lines: Vec<String> = r
        .removed
        .iter()
        .map(|p| format!("removed: {}", p.display()))
        .collect();
    lines.extend(
        r.failed
            .iter()
            .map(|(p, e)| format!("couldn't remove {}: {e}", p.display())),
    );
    if let Some(d) = data {
        lines.push(if purge {
            format!("data folder removed: {}", d.display())
        } else {
            format!(
                "data folder kept (add --purge to remove it): {}",
                d.display()
            )
        });
    }
    lines.push(if r.failed.is_empty() {
        "Uninstalled: nothing is left outside the data folder. Now delete the app.".to_owned()
    } else {
        format!("{} item(s) couldn't be removed.", r.failed.len())
    });
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstall_removes_what_it_left_and_keeps_the_data_unless_purged() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        let left = places(home);
        // Some of the places, as files and folders.
        for (n, p) in left.iter().enumerate().take(4) {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            if n % 2 == 0 {
                std::fs::write(p, "x").unwrap();
            } else {
                std::fs::create_dir_all(p.join("inner")).unwrap();
            }
        }
        let data = home.join("data-folder");
        std::fs::create_dir_all(&data).unwrap();
        // A link among them is removed itself; what it points to stays.
        let outside = home.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        #[cfg(unix)]
        {
            let last = left.last().unwrap();
            std::fs::create_dir_all(last.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(&outside, last).unwrap();
        }

        let r = clean(home, Some(&data), false);
        assert!(r.failed.is_empty(), "{:?}", r.failed);
        assert!(
            left.iter().all(|p| std::fs::symlink_metadata(p).is_err()),
            "every place is clear"
        );
        assert!(data.exists(), "the data folder stays");
        assert!(outside.exists(), "a link's target is never followed");
        assert!(report(&r, Some(&data), false).contains("data folder kept"));

        let again = clean(home, Some(&data), true);
        assert!(!data.exists(), "--purge removes the data folder");
        assert_eq!(again.removed, vec![data.clone()]);
    }
}
