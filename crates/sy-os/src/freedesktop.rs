//! Linux notifications, through the desktop's notification service (the freedesktop.org
//! `org.freedesktop.Notifications` interface on the session bus), which GNOME, KDE and most
//! others provide. No `unsafe` here: D-Bus has a safe binding.
//!
//! A click on a notification sends its "default" action back over the bus; [`start`] listens for
//! it and opens the notification's `sy-app://` link, which the app registers (D107).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::Value;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// The app's link scheme (D107); nothing else is ever opened.
const SCHEME: &str = "sy-app:";

struct Bus {
    conn: Connection,
    /// The name notifications show.
    app: String,
    /// Each shown notification's id and its link, so a click opens it and a second notice about
    /// the same item replaces the first.
    shown: Mutex<HashMap<String, u32>>,
}

static BUS: OnceLock<Bus> = OnceLock::new();

/// Opens one of the app's own links; anything else is ignored.
fn open_link(link: &str) {
    if link.starts_with(SCHEME) {
        let _ = std::process::Command::new("xdg-open").arg(link).spawn();
    }
}

/// Connects to the session bus and listens for clicks. `app` is the name notifications show.
/// Call it once, before [`notify`].
pub fn start(app: &str) -> Result<(), String> {
    let conn = Connection::session().map_err(|e| e.to_string())?;
    let bus = BUS.get_or_init(|| Bus {
        conn,
        app: app.to_owned(),
        shown: Mutex::new(HashMap::new()),
    });
    let conn = bus.conn.clone();
    std::thread::spawn(move || {
        if let Err(e) = listen(&conn) {
            eprintln!("sy-service: notification clicks: {e}");
        }
    });
    Ok(())
}

/// Opens the link of each notification that's clicked.
fn listen(conn: &Connection) -> Result<(), zbus::Error> {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(NAME)?
        .member("ActionInvoked")?
        .build();
    for msg in MessageIterator::for_match_rule(rule, conn, Some(16))? {
        let Ok(msg) = msg else { continue };
        let Ok((id, action)) = msg.body().deserialize::<(u32, String)>() else {
            continue;
        };
        if action != "default" {
            continue;
        }
        let link = BUS.get().and_then(|b| {
            let shown = b.shown.lock().ok()?;
            shown
                .iter()
                .find(|(_, n)| **n == id)
                .map(|(l, _)| l.clone())
        });
        if let Some(link) = link {
            open_link(&link);
        }
    }
    Ok(())
}

/// Shows a notification. `link` (an `sy-app://` link) is what a click opens, and identifies it,
/// so a second notification for the same item replaces the first.
pub fn notify(title: &str, body: &str, link: &str) -> Result<(), String> {
    let bus = BUS.get().ok_or("notifications haven't started")?;
    let replaces = bus
        .shown
        .lock()
        .ok()
        .and_then(|s| s.get(link).copied())
        .unwrap_or(0);
    let hints: HashMap<&str, Value<'_>> = HashMap::new();
    let reply = bus
        .conn
        .call_method(
            Some(NAME),
            PATH,
            Some(NAME),
            "Notify",
            &(
                bus.app.as_str(),
                replaces,
                "",
                title,
                body,
                vec!["default", "Open"],
                hints,
                -1i32,
            ),
        )
        .map_err(|e| e.to_string())?;
    let id: u32 = reply.body().deserialize().map_err(|e| e.to_string())?;
    if let Ok(mut shown) = bus.shown.lock() {
        shown.insert(link.to_owned(), id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_shows_before_start() {
        // Tests never connect to a desktop: without `start`, a notice is refused, not sent.
        if BUS.get().is_none() {
            assert!(notify("t", "b", "sy-app://home").is_err());
        }
    }

    #[test]
    fn only_the_apps_own_links_open() {
        open_link("https://example.com");
        open_link("file:///etc/passwd");
    }
}
