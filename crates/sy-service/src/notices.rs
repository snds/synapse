//! Native notifications (Stage 2 items 5 and 14): which of the service's events notify, what they
//! say, and the link a click opens (D107).
//!
//! A notification names the kind of thing that happened, never the workspace's text, unless
//! Settings asks for details and the service isn't locked (T3: the screen may be locked, and a
//! notification can show there). The system's own preview setting applies on top.

use serde_json::Value;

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
fn encode(s: &str) -> String {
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
}
