//! Connected apps (tray design G4, approved 2026-11-28): the service finds Warpcore on the same
//! computer with no config. Warpcore's desktop app keeps its data under its identifier,
//! `design.snds.warpcore`, in the system's app-data folder; the folder being there means Warpcore
//! is installed for this person. Its server, on another machine, is paired through the remote
//! listener instead (`remote_context_listen` set), so that's reported too. Nothing is read
//! from Warpcore's folder: only whether it exists.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Warpcore's app identifier (its tauri.conf.json).
pub const WARPCORE_ID: &str = "design.snds.warpcore";

/// What Settings › Connected apps shows for Warpcore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warpcore {
    /// Installed on this computer.
    pub here: bool,
    /// A Warpcore elsewhere may reach this one: the remote listener is set up.
    pub remote: bool,
}

/// Where Warpcore's desktop app keeps its data: Tauri's app-data folder, by identifier.
pub fn warpcore_dirs(data: Option<&Path>, local: Option<&Path>) -> Vec<PathBuf> {
    [data, local]
        .into_iter()
        .flatten()
        .map(|d| d.join(WARPCORE_ID))
        .collect()
}

/// Whether Warpcore is here, by `exists`, and whether the remote listener serves one elsewhere.
pub fn warpcore(dirs: &[PathBuf], exists: &dyn Fn(&Path) -> bool, remote: bool) -> Warpcore {
    Warpcore {
        here: dirs.iter().any(|d| exists(d)),
        remote,
    }
}

/// The real look: this person's app-data folders, and the remote settings.
pub fn current() -> Warpcore {
    let base = directories::BaseDirs::new();
    let dirs = warpcore_dirs(
        base.as_ref().map(directories::BaseDirs::data_dir),
        base.as_ref().map(directories::BaseDirs::data_local_dir),
    );
    let remote = crate::settings::data_dir()
        .is_some_and(|d| matches!(crate::remote::Config::load(&d), Ok(Some(_))));
    warpcore(&dirs, &|p| p.is_dir(), remote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warpcore_is_found_by_its_app_folder_and_nothing_else() {
        let d = tempfile::tempdir().unwrap();
        let dirs = warpcore_dirs(Some(d.path()), None);
        assert_eq!(dirs, vec![d.path().join("design.snds.warpcore")]);
        let real = |p: &Path| p.is_dir();
        assert!(!warpcore(&dirs, &real, false).here);
        std::fs::create_dir(&dirs[0]).unwrap();
        assert_eq!(
            warpcore(&dirs, &real, true),
            Warpcore {
                here: true,
                remote: true
            }
        );
    }
}
