//! Windows notifications (toasts), so the service tells you what waits on Windows as it does on
//! the Mac (Stage 2 items 5 and 14).
//!
//! A program that isn't installed from a package has no identity of its own, and Windows shows a
//! toast only for an app it can name. [`register`] gives the service one: an AppUserModelID under
//! `HKCU\Software\Classes\AppUserModelId`, with the name the toast shows. It's per user, needs no
//! administrator, and [`forget`] removes it when uninstalling (S12).
//!
//! A click opens the toast's `sy-app://` link through the protocol the app registers (D107), so no
//! callback into this process is needed. There's no `unsafe` here: the WinRT calls have safe
//! bindings, and the registry is written with Windows' own `reg` tool.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::core::HSTRING;

/// The service's AppUserModelID: the app's bundle ID (D37: identifiers never carry its name).
pub const APP_ID: &str = "design.snds.sy";

/// Where the ID is registered, for this user only.
const KEY: &str = r"HKCU\Software\Classes\AppUserModelId\design.snds.sy";

/// No console window flashes when the tray service runs `reg`.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn reg(args: &[&str]) -> Result<(), String> {
    let ok = Command::new("reg")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err(format!("reg {} failed", args.first().unwrap_or(&"")))
    }
}

/// Registers the service's identity, with `name` as the name its toasts show. Run at start; it's
/// the same each time.
pub fn register(name: &str) -> Result<(), String> {
    reg(&[
        "add",
        KEY,
        "/v",
        "DisplayName",
        "/t",
        "REG_SZ",
        "/d",
        name,
        "/f",
    ])
}

/// Removes the identity [`register`] made. Nothing to remove is fine.
pub fn forget() -> Result<(), String> {
    if reg(&["query", KEY]).is_err() {
        return Ok(());
    }
    reg(&["delete", KEY, "/f"])
}

/// Shows a toast. `xml` is the toast's content (built by the service, which tests it), and `tag`
/// identifies it, so a second toast about the same item replaces the first.
pub fn show(xml: &str, tag: &str) -> Result<(), String> {
    let doc = XmlDocument::new().map_err(|e| e.to_string())?;
    doc.LoadXml(&HSTRING::from(xml))
        .map_err(|e| e.to_string())?;
    let toast = ToastNotification::CreateToastNotification(&doc).map_err(|e| e.to_string())?;
    toast
        .SetTag(&HSTRING::from(tag))
        .map_err(|e| e.to_string())?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))
        .map_err(|e| e.to_string())?
        .Show(&toast)
        .map_err(|e| e.to_string())
}
