//! One menu-bar icon (D4 of the tray design, 2026-11-28). The app draws the tray while it runs;
//! the service's text menu is the fallback for when the app isn't running. The app holds a lock on
//! `app-tray.lock` in the data folder for as long as its tray is up. The service looks every few
//! seconds and shows its own icon only while nobody holds that lock, so there is never two.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::time::Duration;

/// The lock file, in the data folder.
pub const FILE: &str = "app-tray.lock";

/// How often the service looks.
pub const EVERY: Duration = Duration::from_secs(3);

fn open(data: &Path) -> std::io::Result<File> {
    std::fs::create_dir_all(data)?;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(data.join(FILE))
}

/// Takes the tray for the app. Keep the file for as long as the tray is up; dropping it (or the
/// app quitting or crashing) hands the icon back to the service. None when another copy holds it.
pub fn hold(data: &Path) -> Result<Option<File>, String> {
    let file = open(data).map_err(|e| e.to_string())?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e.to_string()),
    }
}

/// Whether the app's tray is up. An error reads as no: the service's icon is the safer default.
pub fn app_holds(data: &Path) -> bool {
    let Ok(file) = open(data) else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(TryLockError::WouldBlock) => true,
        Err(TryLockError::Error(_)) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_service_yields_only_while_the_app_holds_the_tray() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!app_holds(dir.path()));
        let held = hold(dir.path()).unwrap().expect("first holder");
        assert!(app_holds(dir.path()));
        assert!(hold(dir.path()).unwrap().is_none(), "a second app copy");
        drop(held);
        // Another test starting a program at this moment gives it a copy of the lock for an instant.
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while app_holds(dir.path()) && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!app_holds(dir.path()));
    }
}
