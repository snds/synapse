//! Starting the service at login, as you, never as an administrator (D91, T1):
//! - **Mac:** from the app's bundle, a login item through `SMAppService`, listed with the app's
//!   name in System Settings → General → Login Items (item 14); a development build, a launch
//!   agent in `~/Library/LaunchAgents`.
//! - **Windows:** a logon task, through `schtasks`.
//! - **Linux:** an XDG autostart entry, for development.
//!
//! On by default; Settings turns it off. Uninstalling removes it (S12).

use std::path::{Path, PathBuf};

/// The launch agent's label and the task's name. Identifiers never carry the app's name (D37).
pub const LABEL: &str = "design.snds.sy.service";

/// The launch agent: start at login, and again if it crashes, but not after a clean quit.
pub fn launch_agent(exe: &Path) -> String {
    let exe = exe.display().to_string();
    let escaped = exe
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{escaped}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <dict>
    <key>SuccessfulExit</key>
    <false/>
  </dict>
  <key>ProcessType</key>
  <string>Interactive</string>
</dict>
</plist>
"#
    )
}

/// The XDG autostart entry.
pub fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={LABEL}\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n",
        exe.display()
    )
}

/// Where this system keeps the autostart entry, under `home` (none on Windows: a task).
pub fn entry_path(home: &Path) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(home.join(format!("Library/LaunchAgents/{LABEL}.plist")))
    } else if cfg!(windows) {
        None
    } else {
        Some(home.join(format!(".config/autostart/{LABEL}.desktop")))
    }
}

fn home() -> Result<PathBuf, String> {
    Ok(directories::UserDirs::new()
        .ok_or("no home folder")?
        .home_dir()
        .to_path_buf())
}

/// Whether the Mac's login item applies: the service runs from inside the app's bundle.
#[cfg(target_os = "macos")]
fn login_item() -> bool {
    sy_os::mac::in_bundle()
}

/// Turns starting at login on, for this program.
pub fn enable(exe: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if login_item() {
        // A launch agent from before the bundle would start a second copy: it goes.
        let _ = disable_entry();
        return match sy_os::mac::login_item(Some(true))? {
            "on" => Ok(()),
            "needs approval" => Err("Allow it in System Settings → General → Login Items.".into()),
            other => Err(format!("the login item is {other}")),
        };
    }
    if cfg!(windows) {
        let quoted = format!("\"{}\"", exe.display());
        let ok = std::process::Command::new("schtasks")
            .args([
                "/Create", "/TN", LABEL, "/SC", "ONLOGON", "/RL", "LIMITED", "/F", "/TR",
            ])
            .arg(quoted)
            .status()
            .is_ok_and(|s| s.success());
        return if ok {
            Ok(())
        } else {
            Err("schtasks couldn't create the logon task".into())
        };
    }
    let path = entry_path(&home()?).ok_or("no autostart folder")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = if cfg!(target_os = "macos") {
        launch_agent(exe)
    } else {
        desktop_entry(exe)
    };
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Turns starting at login off: the login item, and any launch agent or entry.
pub fn disable() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if login_item() {
        sy_os::mac::login_item(Some(false))?;
    }
    disable_entry()
}

/// Removes the autostart entry this system keeps in a file, or the logon task.
fn disable_entry() -> Result<(), String> {
    if cfg!(windows) {
        let _ = std::process::Command::new("schtasks")
            .args(["/Delete", "/TN", LABEL, "/F"])
            .status();
        return Ok(());
    }
    let path = entry_path(&home()?).ok_or("no autostart folder")?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Whether the service will start at the next login. A Mac login item that still waits for approval
/// in System Settings is on ([`enabled`]) but doesn't start.
pub fn starts() -> bool {
    #[cfg(target_os = "macos")]
    if login_item() {
        return sy_os::mac::login_item(None).is_ok_and(|s| s == "on");
    }
    enabled()
}

/// Whether starting at login is on.
pub fn enabled() -> bool {
    #[cfg(target_os = "macos")]
    if login_item() {
        return sy_os::mac::login_item(None).is_ok_and(|s| s == "on" || s == "needs approval");
    }
    if cfg!(windows) {
        return std::process::Command::new("schtasks")
            .args(["/Query", "/TN", LABEL])
            .output()
            .is_ok_and(|o| o.status.success());
    }
    home()
        .ok()
        .and_then(|h| entry_path(&h))
        .is_some_and(|p| p.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entries_name_this_program() {
        let exe = Path::new("/Applications/A & B.app/Contents/MacOS/sy-service");
        let plist = launch_agent(exe);
        assert!(plist.contains("<string>design.snds.sy.service</string>"));
        assert!(plist.contains("A &amp; B.app"), "{plist}");
        assert!(plist.contains("<key>RunAtLoad</key>\n  <true/>"));
        let entry = desktop_entry(Path::new("/opt/sy/sy-service"));
        assert!(entry.contains("Exec=\"/opt/sy/sy-service\""));
    }
}
