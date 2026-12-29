//! Native notifications (Stage 2 items 5 and 14): which of the service's events notify, what they
//! say, and the link a click opens (D107).
//!
//! A notification names the kind of thing that happened, never the workspace's text, unless
//! Settings asks for details and the service isn't locked (T3: the screen may be locked, and a
//! notification can show there). The system's own preview setting applies on top.
//!
//! Settings → Notifications decides which kinds notify ([`allowed`]): each kind has its switch, and
//! quiet hours hold every kind. The same notice shows on the Mac, on Windows (a toast, from
//! [`toast_xml`]) and on Linux.

use serde_json::Value;

use crate::prefs::{Reader, resolve};

/// The switch in Settings → Notifications that covers each kind of notice, and its default there
/// (`NOTICES` in `app/src/components/settings/YouSections.tsx`). `None`: no switch covers it.
pub fn switch_for(kind: &str) -> Option<(&'static str, bool)> {
    match kind {
        // Anything that waits on you: a fix to review, a file set aside for you to choose.
        "proposal" | "contested" => Some(("notify.approvals", true)),
        // What upkeep found or did on its own: a problem with an account or setup, tools placed.
        "watch" | "agent_tools" => Some(("notify.upkeep", true)),
        // Nightly upkeep found something it hadn't the night before.
        "nightly" => Some(("notify.upkeep", true)),
        // A sign-in that ends soon, or has ended (tray design G5).
        "signin" => Some(("notify.upkeep", true)),
        // The sources' listener found changes (L2.3).
        "listener" => Some(("notify.upkeep", true)),
        // A harness run that didn't pass.
        "tool" => Some(("notify.harness", true)),
        // A finding that blocks or misleads agents, from the scheduled lint (L7.2, D267).
        "finding" => Some(("notify.findings", true)),
        // The weekly digest is ready (L7.2).
        "digest" => Some(("notify.digest", true)),
        // A new build is downloaded and waits for a restart (tray design G12).
        "update" => Some(("notify.upkeep", true)),
        // The service stopped and couldn't be started again (G12): no switch turns it off.
        _ => None,
    }
}

/// The kind the app posts when the service stopped and couldn't be started again (G12).
pub const STOPPED: &str = "stopped";
/// The kind the app posts when a new build waits for a restart (G12).
pub const UPDATE: &str = "update";

/// The key of the quiet hours in Settings → Notifications: `{"from": "19:00", "to": "08:00"}`.
pub const QUIET: &str = "notify.quiet";

/// Minutes after midnight for "HH:MM".
fn minutes(hhmm: &str) -> Option<u32> {
    let (h, m) = hhmm.split_once(':')?;
    let (h, m) = (h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Whether `now` (minutes after midnight) is inside quiet hours. They may run past midnight.
pub fn quiet(hours: &Value, now: u32) -> bool {
    let at = |k: &str| hours.get(k).and_then(Value::as_str).and_then(minutes);
    match (at("from"), at("to")) {
        (Some(from), Some(to)) if from <= to => (from..to).contains(&now),
        (Some(from), Some(to)) => now >= from || now < to,
        _ => false,
    }
}

/// Whether Settings → Notifications lets this kind notify now, for `who` (this device, the tray,
/// the open workspace's class). `now` is the local time in minutes after midnight.
pub fn allowed(kind: &str, prefs: &[Value], who: &Reader, now: u32) -> bool {
    // Quiet hours hold every kind but a stop (G12): with the service down, nothing else can say so.
    if kind != STOPPED && resolve(prefs, QUIET, who).is_some_and(|h| quiet(h, now)) {
        return false;
    }
    match switch_for(kind) {
        Some((key, on)) => resolve(prefs, key, who)
            .and_then(Value::as_bool)
            .unwrap_or(on),
        None => true,
    }
}

/// Posts one of the app's own notices (G12: an update ready, the service stopped) when Settings
/// allows, as the service does for its events: the Notifications switch, the kind's switch and quiet
/// hours (a stop goes through them), never while paused unless it's a stop. Never with details:
/// these carry none.
pub fn post_from_app(kind: &str, data: &Value) {
    if !crate::settings::flag("notifications", true) || (kind != STOPPED && crate::pause::active())
    {
        return;
    }
    let prefs = crate::prefs::current();
    let who = Reader::service(crate::profile::current().device);
    let now = {
        use chrono::Timelike;
        let t = chrono::Local::now();
        t.hour() * 60 + t.minute()
    };
    if !allowed(kind, &prefs, &who, now) {
        return;
    }
    let Some(notice) = for_event(kind, data, false) else {
        return;
    };
    #[cfg(target_os = "macos")]
    let shown = sy_os::mac::notify(&notice.title, &notice.body, &notice.link);
    #[cfg(windows)]
    let shown = sy_os::toast::show(&toast_xml(&notice), &tag(&notice.link));
    #[cfg(target_os = "linux")]
    let shown = sy_os::freedesktop::notify(&notice.title, &notice.body, &notice.link);
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    let shown: Result<(), String> = {
        let _ = notice;
        Err("no notifications on this system".into())
    };
    if let Err(e) = shown {
        eprintln!("notices: no notification: {e}");
    }
}

/// The app's name, read from the brand file (D37: it's never written in code).
pub fn app_name() -> String {
    serde_json::from_str::<Value>(include_str!("../../../brand/brand.json"))
        .ok()
        .and_then(|b| b["name"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "sy".to_owned())
}

/// Escapes text for XML.
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// A notice as a Windows toast: its title and body, and a click opens its link through the app's
/// protocol (D107).
pub fn toast_xml(n: &Notice) -> String {
    format!(
        r#"<toast activationType="protocol" launch="{}"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        xml(&n.link),
        xml(&n.title),
        xml(&n.body)
    )
}

/// A short, stable name for a notice's link, which Windows uses to replace an earlier toast about
/// the same item (a toast's tag holds at most 64 characters, and a link can be longer).
pub fn tag(link: &str) -> String {
    blake3::hash(link.as_bytes()).to_hex()[..16].to_owned()
}

/// What one notification says and opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    /// The `sy-app://` link a click opens; also the notification's identifier, so a second
    /// notice about the same thing replaces the first.
    pub link: String,
}

/// Percent-encodes a value for a link's query or fragment.
pub(crate) fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The notice for one of the service's events, or `None` for events that don't notify.
/// `details`: Settings allows the workspace's own text, and the service is unlocked.
pub fn for_event(kind: &str, data: &Value, details: bool) -> Option<Notice> {
    match kind {
        // A fix drafted after a change: one review away.
        "proposal" => {
            let id = data["id"].as_str()?;
            let files = data["files"].as_array().map_or(0, Vec::len);
            let body = if details {
                data["title"].as_str().unwrap_or("A fix").to_owned()
            } else if files == 1 {
                "A fix for one file. Open it to see the change before it's made.".to_owned()
            } else {
                format!("A fix for {files} files. Open it to see the changes before they're made.")
            };
            Some(Notice {
                title: "A fix is waiting for review".to_owned(),
                body,
                link: format!("sy-app://health?tab=fixes&fix={}", encode(id)),
            })
        }
        // The fight guard set a file aside: something else keeps undoing a fix.
        "contested" => {
            let path = data["path"].as_str()?;
            let body = if details {
                format!("{path}: another app keeps undoing a fix. Open it to choose.")
            } else {
                "Another app keeps undoing a fix to a file. Open it to choose.".to_owned()
            };
            Some(Notice {
                title: "A file was set aside".to_owned(),
                body,
                // The path makes the identifier unique; the link opens the waiting fixes.
                link: format!("sy-app://health?tab=fixes#set-aside:{}", encode(path)),
            })
        }
        // Watch found a new problem with an account or this device's setup (Stage 4 item 5).
        "watch" => {
            let key = data["key"].as_str()?;
            let body = if details {
                data["summary"]
                    .as_str()
                    .unwrap_or("A problem with an account or this device's setup.")
                    .to_owned()
            } else {
                "A problem with an account or this device's setup. Open Health to see it."
                    .to_owned()
            };
            Some(Notice {
                title: "Something needs your attention".to_owned(),
                body,
                link: format!("sy-app://health#watch:{}", encode(key)),
            })
        }
        // Nightly upkeep found something it hadn't the night before.
        "nightly" => {
            let found: Vec<&str> = data["found"]
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let body = match (found.len(), details) {
                (0, _) => return None,
                (_, true) => found.join(" "),
                (1, false) => "One thing needs a look. Open Upkeep to see it.".to_owned(),
                (n, false) => format!("{n} things need a look. Open Upkeep to see them."),
            };
            Some(Notice {
                title: "Nightly upkeep found something".to_owned(),
                body,
                link: "sy-app://settings?section=upkeep".to_owned(),
            })
        }
        // The sources' listener found changes in sources you watch (L2.3, SY-25).
        "listener" => {
            let n = data["entries"].as_array()?.len();
            if n == 0 {
                return None;
            }
            let body = if details {
                let names: Vec<&str> = data["sources"]
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                format!("Changed: {}.", names.join(", "))
            } else if n == 1 {
                "One source you watch changed. Open the inbox to see it.".to_owned()
            } else {
                format!("{n} sources you watch changed. Open the inbox to see them.")
            };
            Some(Notice {
                title: "Sources changed".to_owned(),
                body,
                link: "sy-app://sources?tab=listener".to_owned(),
            })
        }
        // D197: Synapse put its tools in an agent app (a new one, or an entry that had gone).
        "agent_tools" => {
            let n = data["placed"].as_array()?.len();
            if n == 0 {
                return None;
            }
            let body = if details {
                data["placed"]
                    .as_array()?
                    .iter()
                    .filter_map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            } else {
                format!(
                    "Its tools are now in {n} agent {}.",
                    if n == 1 {
                        "app's settings"
                    } else {
                        "apps' settings"
                    }
                )
            };
            Some(Notice {
                title: "Agent apps updated".to_owned(),
                body,
                link: "sy-app://settings?section=apps".to_owned(),
            })
        }
        // G12: a new build is downloaded; it installs on the next restart.
        "update" => {
            let version = data["version"].as_str().unwrap_or("A new version");
            Some(Notice {
                title: "An update is ready".to_owned(),
                body: format!("{version} installs when {} restarts.", app_name()),
                link: "sy-app://settings?section=about".to_owned(),
            })
        }
        // G12: the service stopped and the app couldn't start it again. Checks and sync wait.
        "stopped" => Some(Notice {
            title: format!("{} stopped", app_name()),
            body: "Checks and sync wait until it runs again. Open it to restart.".to_owned(),
            link: "sy-app://health".to_owned(),
        }),
        // A harness run that didn't pass its gate (a run of the workspace's harness from Health).
        "tool" => {
            if data["tool"].as_str()? != "workspace-harness" || data["passed"].as_bool()? {
                return None;
            }
            let id = data["id"].as_str()?;
            Some(Notice {
                title: "A harness run failed".to_owned(),
                body: "A checked run didn't pass its gate. Open it to see why.".to_owned(),
                link: format!("sy-app://health?tab=tools&run={}", encode(id)),
            })
        }
        // Findings that block or mislead agents (L7.2, D267): how many, and their summaries
        // only with details.
        "finding" => {
            let n = data["count"].as_u64()?;
            if n == 0 {
                return None;
            }
            let body = if details {
                data["summaries"]
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            } else if n == 1 {
                "A finding blocks or misleads agents. Open Findings to fix it.".to_owned()
            } else {
                format!("{n} findings block or mislead agents. Open Findings to fix them.")
            };
            Some(Notice {
                title: if n == 1 {
                    "A finding needs you now".to_owned()
                } else {
                    format!("{n} findings need you now")
                },
                body,
                link: "sy-app://health?tab=findings".to_owned(),
            })
        }
        // A sign-in that ends soon, or has ended (tray design G5). The date is on the person's clock.
        "signin" => {
            if data["service"].as_str()? != "linear" {
                return None;
            }
            let at = data["expires_at"].as_i64()?;
            let title = if data["ended"].as_bool() == Some(true) {
                "Linear signed out".to_owned()
            } else {
                let day = chrono::DateTime::from_timestamp(at, 0)?
                    .with_timezone(&chrono::Local)
                    .format("%b %-d");
                format!("Linear sign-in ends {day}")
            };
            Some(Notice {
                title,
                body: "The Linear mirror stops then. Reconnect in Settings.".to_owned(),
                link: "sy-app://settings?section=access".to_owned(),
            })
        }
        // The weekly digest (L7.2): counts only, which are never the workspace's text.
        "digest" => {
            let open = data["open"].as_u64()?;
            let trend = match data["open_before"].as_u64() {
                Some(b) if b > open => format!(", down from {b}"),
                Some(b) if b < open => format!(", up from {b}"),
                _ => String::new(),
            };
            let new = data["new"].as_u64().unwrap_or(0);
            let cleared = data["cleared"].as_u64().unwrap_or(0);
            let open_words = if open == 1 { "finding" } else { "findings" };
            Some(Notice {
                title: "Your weekly digest is ready".to_owned(),
                body: format!("{open} {open_words} open{trend}. {new} new, {cleared} cleared."),
                link: "sy-app://health?tab=digest".to_owned(),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_fix_notifies_with_a_link_to_it_and_no_workspace_text() {
        let data = json!({"id": "p-20261019-ab12", "title": "Quote the version in 03-skills/a/SKILL.md", "files": ["03-skills/a/SKILL.md"]});
        let n = for_event("proposal", &data, false).unwrap();
        assert_eq!(n.title, "A fix is waiting for review");
        assert!(
            !n.body.contains("SKILL"),
            "no workspace text by default: {}",
            n.body
        );
        assert_eq!(n.link, "sy-app://health?tab=fixes&fix=p-20261019-ab12");
        let d = for_event("proposal", &data, true).unwrap();
        assert!(
            d.body.contains("03-skills/a/SKILL.md"),
            "details when allowed"
        );
    }

    #[test]
    fn a_sign_in_that_ends_soon_says_when_and_opens_settings() {
        let soon = for_event(
            "signin",
            &json!({"service": "linear", "expires_at": 1_766_620_800, "ended": false}),
            false,
        )
        .unwrap();
        assert!(
            soon.title.starts_with("Linear sign-in ends Dec "),
            "{}",
            soon.title
        );
        assert_eq!(soon.link, "sy-app://settings?section=access");
        let ended = for_event(
            "signin",
            &json!({"service": "linear", "expires_at": 1, "ended": true}),
            false,
        )
        .unwrap();
        assert_eq!(ended.title, "Linear signed out");
        assert_eq!(switch_for("signin"), Some(("notify.upkeep", true)));
    }

    #[test]
    fn a_watch_problem_notifies_without_its_details_by_default() {
        let data = json!({"key": "watch.gh-token/github.com/snds", "summary": "gh can't sign in to github.com as snds"});
        let n = for_event("watch", &data, false).unwrap();
        assert!(!n.body.contains("snds"), "{}", n.body);
        assert_eq!(
            n.link,
            "sy-app://health#watch:watch.gh-token%2Fgithub.com%2Fsnds"
        );
        assert!(
            for_event("watch", &data, true)
                .unwrap()
                .body
                .contains("snds")
        );
        assert!(for_event("watch", &json!({}), false).is_none());
    }

    #[test]
    fn a_file_set_aside_notifies_and_other_events_dont() {
        let n = for_event("contested", &json!({"path": "06-context/a b.md"}), false).unwrap();
        assert!(!n.body.contains("a b.md"));
        assert_eq!(
            n.link,
            "sy-app://health?tab=fixes#set-aside:06-context%2Fa%20b.md"
        );
        assert!(for_event("applied", &json!({"id": "x"}), false).is_none());
        assert!(for_event("change", &json!({}), false).is_none());
        assert!(
            for_event("proposal", &json!({}), false).is_none(),
            "no id, no notice"
        );
    }

    #[test]
    fn a_failed_harness_run_notifies_and_a_passed_one_or_another_tool_doesnt() {
        let failed = json!({"id": "run-3", "tool": "workspace-harness", "passed": false});
        let n = for_event("tool", &failed, false).unwrap();
        assert_eq!(n.link, "sy-app://health?tab=tools&run=run-3");
        let passed = json!({"id": "run-4", "tool": "workspace-harness", "passed": true});
        assert!(for_event("tool", &passed, false).is_none());
        let doctor = json!({"id": "run-5", "tool": "workspace-doctor", "passed": false});
        assert!(for_event("tool", &doctor, false).is_none());
    }

    fn reader() -> Reader {
        Reader {
            device: "desk".to_owned(),
            surface: "tray",
            class: None,
        }
    }

    fn set(key: &str, value: Value) -> Value {
        json!({"key": key, "scope": {"kind": "everywhere"}, "value": value})
    }

    #[test]
    fn each_kind_follows_its_switch_and_its_default() {
        let none: Vec<Value> = Vec::new();
        assert!(allowed("proposal", &none, &reader(), 600), "on by default");
        let off = vec![set("notify.approvals", json!(false))];
        assert!(!allowed("proposal", &off, &reader(), 600));
        assert!(!allowed("contested", &off, &reader(), 600));
        assert!(allowed("watch", &off, &reader(), 600), "another switch");
        let upkeep = vec![set("notify.upkeep", json!(false))];
        assert!(!allowed("watch", &upkeep, &reader(), 600));
        assert!(!allowed("agent_tools", &upkeep, &reader(), 600));
        let harness = vec![set("notify.harness", json!(false))];
        assert!(!allowed("tool", &harness, &reader(), 600));
        assert!(
            allowed("lock", &harness, &reader(), 600),
            "no switch covers it"
        );
    }

    #[test]
    fn quiet_hours_hold_every_kind_even_past_midnight() {
        let night = vec![set(QUIET, json!({"from": "19:00", "to": "08:00"}))];
        assert!(!allowed("proposal", &night, &reader(), 23 * 60));
        assert!(!allowed("proposal", &night, &reader(), 7 * 60 + 59));
        assert!(allowed("proposal", &night, &reader(), 8 * 60));
        assert!(allowed("proposal", &night, &reader(), 18 * 60 + 59));
        let lunch = json!({"from": "12:00", "to": "13:00"});
        assert!(quiet(&lunch, 12 * 60 + 30));
        assert!(!quiet(&lunch, 13 * 60));
        assert!(
            !quiet(&json!({"from": "25:00", "to": "08:00"}), 0),
            "a bad time is ignored"
        );
        assert!(!quiet(&Value::Null, 0));
    }

    #[test]
    fn a_stop_gets_through_quiet_hours_and_an_update_waits() {
        let night = vec![set(QUIET, json!({"from": "19:00", "to": "08:00"}))];
        assert!(
            allowed(STOPPED, &night, &reader(), 23 * 60),
            "a stop is never held"
        );
        assert!(!allowed(UPDATE, &night, &reader(), 23 * 60));
        assert!(allowed(UPDATE, &night, &reader(), 9 * 60));
        let off = vec![set("notify.upkeep", json!(false))];
        assert!(
            !allowed(UPDATE, &off, &reader(), 9 * 60),
            "upkeep's switch turns it off"
        );
        assert!(
            allowed(STOPPED, &off, &reader(), 9 * 60),
            "no switch turns a stop off"
        );
    }

    #[test]
    fn the_app_notices_say_what_happened_and_where_to_go() {
        let up = for_event(UPDATE, &json!({"version": "2.4.0"}), false).unwrap();
        assert_eq!(up.title, "An update is ready");
        assert!(up.body.starts_with("2.4.0 installs when "), "{}", up.body);
        assert_eq!(up.link, "sy-app://settings?section=about");
        let stop = for_event(STOPPED, &json!({}), false).unwrap();
        assert_eq!(stop.title, format!("{} stopped", app_name()));
        assert_eq!(stop.link, "sy-app://health");
    }

    #[test]
    fn a_toast_carries_its_link_and_escapes_its_text() {
        let n = Notice {
            title: "Fix <a> & b".to_owned(),
            body: "Say \"hi\"".to_owned(),
            link: "sy-app://health?tab=fixes&fix=p-1".to_owned(),
        };
        let x = toast_xml(&n);
        assert!(
            x.contains(r#"launch="sy-app://health?tab=fixes&amp;fix=p-1""#),
            "{x}"
        );
        assert!(x.contains("<text>Fix &lt;a&gt; &amp; b</text>"), "{x}");
        assert!(x.contains("<text>Say &quot;hi&quot;</text>"), "{x}");
        assert_eq!(tag(&n.link).len(), 16);
        assert_eq!(tag(&n.link), tag("sy-app://health?tab=fixes&fix=p-1"));
        assert_ne!(tag(&n.link), tag("sy-app://health"));
    }

    #[test]
    fn the_name_comes_from_the_brand_file() {
        assert!(!app_name().is_empty());
        assert_ne!(app_name(), "sy");
    }
}
