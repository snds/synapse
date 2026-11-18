//! The recovery kit in the service (Stage L item L5.15; plan 18 §6.5, D259): the API behind screen
//! SY-74. The engine is `sy_hub::kit`.
//!
//! - **Methods:** `recovery_state` (the kit and where its copies are; it also answers a phone
//!   restoring from the kit, through the relay's meeting place, when a relay is set up),
//!   `recovery_make` (a new kit; the old one stops working), `recovery_words` (the 24 words and the
//!   QR's link, for showing and printing), `recovery_print` and `recovery_save` (the printable page
//!   the app built, opened for printing or saved as a file), and `recovery_copy` (a copy kept
//!   somewhere, such as a password manager, L5.17).
//! - **The words are a secret.** None of these methods works while the service is locked
//!   (`api.rs`'s gate), so showing the words takes the unlock: Touch ID once the lock's provider is
//!   tied in.
//! - **Printing never uploads.** The page is written to a private temporary file and opened in the
//!   system browser, whose print dialog prints it or saves a PDF. The file is deleted after ten
//!   minutes. "Save as file" writes it to the Downloads folder, which the person asked for.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use sy_session::device_key::DeviceKey;
use sy_session::kit::{self, Place};
use sy_session::registry::{Store, now};

/// How long the page opened for printing stays on disk.
pub const PRINT_KEEP: Duration = Duration::from_secs(600);
/// The largest page the app may hand over.
const PAGE_MAX: usize = 512 * 1024;

fn store() -> Result<Store, String> {
    Store::default_dir()
        .map(Store::at)
        .ok_or_else(|| "no data folder for the hub".to_owned())
}

/// The kit and its copies. With a relay set up, phones restoring from the kit are answered too.
pub fn state(store: &Store) -> Result<Value, String> {
    let mut restored = Vec::new();
    if kit::current(store)?.is_some() {
        let key = DeviceKey::load(store)?;
        if let Some(r) = crate::pairing::with_mailbox(|m| kit::serve(store, &key, m, now())) {
            restored = r?;
        }
    }
    let mut v = serde_json::to_value(kit::status(store)?).map_err(|e| e.to_string())?;
    v["restored"] = json!(restored.iter().map(|e| &e.device).collect::<Vec<_>>());
    Ok(v)
}

/// Makes a new kit. The one before it stops working everywhere.
pub fn make(store: &Store) -> Result<Value, String> {
    let key = DeviceKey::load(store)?;
    let made = kit::make(store, &key, now())?;
    // The new kit's fleet key joins the relay workspace and the retired one leaves (L5.19).
    let fleet = made.kit.fleet();
    crate::sync::after_kit(
        &fleet.device(),
        &fleet.public_b64(),
        made.retired.as_deref(),
    );
    Ok(json!({
        "fleet": made.kit.fleet().device(),
        "retired": made.retired,
        "status": kit::status(store)?,
    }))
}

/// The relay this hub is linked to, from its saved link (L5.11's `relay-link.json`): its first
/// address and the workspace id. No secret is in that file.
fn relay_of(store: &Store) -> Option<(String, String)> {
    let text = std::fs::read_to_string(store.dir().join("relay-link.json")).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let url = v["urls"].get(0)?.as_str()?.to_owned();
    let ws = v["workspace"].as_str()?.to_owned();
    Some((url, ws))
}

/// The 24 words and what the QR holds. Only on the desktop that holds the kit.
pub fn words(store: &Store) -> Result<Value, String> {
    let k = kit::current(store)?.ok_or("This desktop doesn't hold the recovery kit.")?;
    let relay = relay_of(store);
    let link = match &relay {
        Some((url, ws)) => k.link(url, ws),
        // No relay yet: the QR still holds the kit, for typing in or a later scan.
        None => format!("sy-kit:{}", k.link("", "")),
    };
    Ok(json!({
        "words": k.words(),
        "link": link,
        "relay": relay.as_ref().map(|r| &r.0),
        "relay_workspace": relay.as_ref().map(|r| &r.1),
        "fleet": k.fleet().device(),
    }))
}

fn check_page(html: &str) -> Result<(), String> {
    if html.len() > PAGE_MAX || !html.trim_start().starts_with("<!doctype html>") {
        return Err("not a recovery kit page".to_owned());
    }
    Ok(())
}

/// Writes `html` to `path`, readable by this user only.
fn write_private(path: &Path, html: &str) -> Result<(), String> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    f.write_all(html.as_bytes())
        .and_then(|()| f.sync_all())
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn opener(path: &Path) -> std::process::Command {
    if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(path);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler").arg(path);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path);
        c
    }
}

fn stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Opens the printable page the app built in the system browser, for its print dialog. Counts as
/// the paper copy.
pub fn print(store: &Store, html: &str) -> Result<Value, String> {
    check_page(html)?;
    // A name nobody can guess ahead of time; the file is made new, never opened if it exists.
    let name = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let path = std::env::temp_dir().join(format!("recovery-kit-{name}.html"));
    write_private(&path, html)?;
    let opened = opener(&path).status();
    let gone = path.clone();
    std::thread::spawn(move || {
        std::thread::sleep(PRINT_KEEP);
        let _ = std::fs::remove_file(gone);
    });
    match opened {
        Ok(s) if s.success() => {}
        _ => {
            let _ = std::fs::remove_file(&path);
            return Err("The page couldn't be opened for printing.".to_owned());
        }
    }
    kit::mark_copy(store, Place::Paper, now())?;
    Ok(json!({"status": kit::status(store)?}))
}

/// Saves the page as a file in `dir` (the Downloads folder by default). Counts as the file copy.
pub fn save(store: &Store, html: &str, dir: Option<&Path>) -> Result<Value, String> {
    check_page(html)?;
    let dir: PathBuf = match dir {
        Some(d) => d.to_path_buf(),
        None => directories::UserDirs::new()
            .and_then(|u| u.download_dir().map(Path::to_path_buf))
            .ok_or("no Downloads folder")?,
    };
    let app = crate::notices::app_name();
    let mut path = dir.join(format!("{app} recovery kit {}.html", stamp()));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{app} recovery kit {} ({n}).html", stamp()));
        n += 1;
    }
    write_private(&path, html)?;
    kit::mark_copy(store, Place::File, now())?;
    Ok(json!({"path": path, "status": kit::status(store)?}))
}

/// Records a copy kept at `place` (a password manager's, through L5.17's hand-offs).
pub fn copy(store: &Store, place: &str) -> Result<Value, String> {
    let p = Place::parse(place).ok_or_else(|| format!("{place}: not a place for a copy"))?;
    kit::mark_copy(store, p, now())?;
    serde_json::to_value(kit::status(store)?).map_err(|e| e.to_string())
}

/// The API's methods, on the hub's own store.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
    let html = || {
        params
            .get("html")
            .and_then(Value::as_str)
            .ok_or("the page is missing")
    };
    match method {
        "recovery_state" => state(&store()?),
        "recovery_make" => make(&store()?),
        "recovery_words" => words(&store()?),
        "recovery_print" => print(&store()?, html()?),
        "recovery_save" => save(&store()?, html()?, None),
        "recovery_copy" => copy(
            &store()?,
            params
                .get("place")
                .and_then(Value::as_str)
                .ok_or("name the place")?,
        ),
        _ => Err(format!("{method}: not a recovery kit method")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hub() -> (tempfile::TempDir, Store) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path());
        s.device().unwrap();
        (d, s)
    }

    const PAGE: &str = "<!doctype html><title>Recovery kit</title>";

    #[test]
    fn the_screen_makes_a_kit_shows_its_words_and_tracks_its_copies() {
        let (_d, s) = hub();
        let v = state(&s).unwrap();
        assert_eq!(v["made"], false);
        assert!(words(&s).unwrap_err().contains("doesn't hold"));
        let first = make(&s).unwrap();
        assert!(first["retired"].is_null());
        let w = words(&s).unwrap();
        assert_eq!(w["words"].as_array().unwrap().len(), 24);
        let link = w["link"].as_str().unwrap();
        assert!(link.starts_with("sy-kit:/restore#1."), "{link}");
        // The link and the words name the same kit.
        let (from_link, _) = kit::Kit::parse(link).unwrap();
        let typed: Vec<String> = serde_json::from_value(w["words"].clone()).unwrap();
        assert_eq!(kit::Kit::from_words(&typed.join(" ")).unwrap(), from_link);

        // Saved as a file: private, and the file copy is counted.
        let out = tempfile::tempdir().unwrap();
        let v = save(&s, PAGE, Some(out.path())).unwrap();
        let path = PathBuf::from(v["path"].as_str().unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), PAGE);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert_eq!(v["status"]["needs_copy"], false);
        // A second save doesn't overwrite the first.
        let again = save(&s, PAGE, Some(out.path())).unwrap();
        assert_ne!(again["path"], v["path"]);
        // Anything that isn't a page is refused.
        assert!(save(&s, "words in the clear", Some(out.path())).is_err());

        // A password manager's copy is recorded by its hand-off.
        let v = copy(&s, "lockdown").unwrap();
        assert_eq!(v["copies"].as_array().unwrap().len(), 2);
        assert!(copy(&s, "a drawer").is_err());

        // A new kit: the old one is retired, and its copies no longer count.
        let second = make(&s).unwrap();
        assert_eq!(second["retired"], first["fleet"]);
        assert_eq!(second["status"]["needs_copy"], true);
        assert_ne!(words(&s).unwrap()["words"], w["words"]);
    }

    #[test]
    fn the_kits_link_names_the_relay_it_is_linked_to() {
        let (_d, s) = hub();
        make(&s).unwrap();
        std::fs::write(
            s.dir().join("relay-link.json"),
            r#"{"v":1,"kind":"home","urls":["http://192.168.1.20:18787"],"workspace":"ws-7","relay":"x","linked_at":0}"#,
        )
        .unwrap();
        let w = words(&s).unwrap();
        let link = w["link"].as_str().unwrap();
        assert!(
            link.starts_with("http://192.168.1.20:18787/restore#1."),
            "{link}"
        );
        let (_, at) = kit::Kit::parse(link).unwrap();
        assert_eq!(at.workspace.as_deref(), Some("ws-7"));
    }
}
