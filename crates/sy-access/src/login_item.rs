//! The access process's login item: the Mac's launch agent that starts `sy-access serve` at login
//! (and again after a crash), or Linux's XDG autostart entry. `sy-access autostart` turns it on
//! and off; `sy uninstall --apply` turns it off with everything else Synapse put outside its
//! folders, so nothing starts the access process again after an uninstall.

use std::path::{Path, PathBuf};

/// The launch agent's label. Identifiers never carry the app's name (D37).
pub const LABEL: &str = "design.snds.sy.access";

/// Where the login item lives under `home`, or None where there isn't one (Windows, item 17).
pub fn path(home: &Path) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(home.join(format!("Library/LaunchAgents/{LABEL}.plist")))
    } else if cfg!(windows) {
        None
    } else {
        Some(home.join(format!(".config/autostart/{LABEL}.desktop")))
    }
}

/// Unloads the launch agent from this login session (the Mac), so the running access process
/// stops and launchd won't start it again. Harmless when it isn't loaded.
pub fn unload() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let uid = std::process::Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    if uid.is_empty() {
        return;
    }
    let _ = std::process::Command::new("launchctl")
        .args(["bootout", &format!("gui/{uid}/{LABEL}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// What turning the login item off did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Off {
    /// It was there and is gone.
    Removed(PathBuf),
    /// There was nothing to remove.
    AlreadyOff,
}

/// Turns the login item off under `home`: unloads it first when `unload_it` (the real login
/// session; tests pass false), then deletes its file.
pub fn off(home: &Path, unload_it: bool) -> Result<Off, String> {
    let Some(p) = path(home) else {
        return Ok(Off::AlreadyOff);
    };
    if unload_it {
        unload();
    }
    match std::fs::remove_file(&p) {
        Ok(()) => Ok(Off::Removed(p)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Off::AlreadyOff),
        Err(e) => Err(format!("{}: {e}", p.display())),
    }
}
