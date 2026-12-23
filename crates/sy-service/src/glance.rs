//! A glance at the workspace for another app (tray design G13, D3): when Warpcore is here too,
//! its phone app is the one phone app, and its Workspace section shows this. Counts and words
//! only: no proposal titles, file names or paths ever leave in it (G11), so it is the same for a
//! personal or a work workspace. Locked, it says only that. Each row carries the `sy-app://` link
//! (D107) that opens it here, on a computer with this app.

use serde_json::{Value, json};

use crate::status::Level;

/// What the glance is made from, read from the service by [`gather`].
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// The checks' level; `None` until the first run.
    pub level: Option<Level>,
    /// Critical and high issues.
    pub serious: usize,
    /// Proposals waiting for review.
    pub proposals: usize,
    /// The one waiting proposal's id, when there is only one: its row links straight to it.
    pub only_proposal: Option<String>,
    /// When the Linear sign-in runs out, in seconds since 1970, when signed in.
    pub linear_ends: Option<i64>,
    /// What upkeep did on its own today.
    pub handled: usize,
    /// The devices this workspace syncs with: (name, is a phone, is this one).
    pub devices: Vec<(String, bool, bool)>,
    /// The workspace's folder name.
    pub workspace: String,
}

/// A week, in seconds: how far ahead a sign-in that runs out is shown (as the tray, G5).
const WARN_S: i64 = 7 * 24 * 60 * 60;

/// The glance, as of `now` (seconds since 1970). The worst row sets `dot`: `urgent` runs out or
/// breaks something soon, `review` waits for you.
pub fn shape(f: &Facts, now: i64) -> Value {
    let app = crate::notices::app_name();
    if f.level == Some(Level::Locked) {
        return json!({"app": app, "workspace": f.workspace, "locked": true,
            "state": {"dot": null, "words": "Locked"}, "for_you": [], "handled": 0, "devices": []});
    }
    let mut rows = Vec::new();
    if let Some(at) = f.linear_ends.filter(|at| at - now <= WARN_S) {
        let ended = at <= now;
        rows.push(json!({"tone": "urgent", "kind": "signin", "service": "Linear", "ends_at": at, "ended": ended,
            "title": if ended { "Linear signed out".to_owned() } else { "Linear sign-in ends soon".to_owned() },
            "detail": if ended { "Agents can't use it until you reconnect" } else { "Agents can't use it after that" },
            "link": "sy-app://settings?section=access"}));
    }
    if f.serious > 0 {
        rows.push(json!({"tone": "urgent", "kind": "checks", "count": f.serious,
            "title": if f.serious == 1 { "1 problem to fix".to_owned() } else { format!("{} problems to fix", f.serious) },
            "detail": "Critical and high", "link": "sy-app://health"}));
    }
    if f.proposals > 0 {
        let mut link = "sy-app://health?tab=fixes".to_owned();
        if let (1, Some(id)) = (f.proposals, &f.only_proposal) {
            link = format!("{link}&fix={}", crate::notices::encode(id));
        }
        rows.push(json!({"tone": "review", "kind": "proposals", "count": f.proposals,
            "title": if f.proposals == 1 { "1 fix to review".to_owned() } else { format!("{} fixes to review", f.proposals) },
            "detail": "Nothing changes until you approve", "link": link}));
    }
    let dot = if rows.iter().any(|r| r["tone"] == "urgent") {
        Some("urgent")
    } else if rows.is_empty() {
        None
    } else {
        Some("review")
    };
    let words = match (f.level, dot) {
        (None, _) => "Checking…",
        (Some(Level::Unreachable), _) => "Can't read the workspace",
        (_, Some("urgent")) => "Needs a fix",
        (_, Some(_)) => "For you",
        _ => "All good",
    };
    let devices: Vec<Value> = f
        .devices
        .iter()
        .map(|(name, phone, this)| json!({"name": name, "phone": phone, "this": this}))
        .collect();
    json!({"app": app, "workspace": f.workspace, "locked": false,
        "state": {"dot": dot, "words": words}, "for_you": rows, "handled": f.handled, "devices": devices})
}

/// Reads the facts from the running service. Anything that can't be read counts as nothing.
pub fn gather(shared: &crate::api::Shared) -> Facts {
    let locked = shared.lock.lock().map(|l| l.locked()).unwrap_or(true);
    let workspace = shared
        .index
        .lock()
        .ok()
        .and_then(|ix| {
            ix.root()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .unwrap_or_default();
    if locked {
        return Facts {
            level: Some(Level::Locked),
            workspace,
            ..Facts::default()
        };
    }
    let status = shared.status.lock().ok().and_then(|s| s.clone());
    let serious = status.as_ref().map_or(0, |s| {
        s.counts
            .iter()
            .filter(|(sev, _)| {
                matches!(sev, sy_check::Severity::Critical | sy_check::Severity::High)
            })
            .map(|(_, n)| n)
            .sum()
    });
    let waiting: Vec<String> = shared
        .store
        .as_ref()
        .and_then(|s| s.list().ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.state == sy_write::store::State::Proposed)
        .map(|p| p.id)
        .collect();
    let linear_ends = crate::linear_route::beside()
        .and_then(|run| crate::linear_route::forward("signin", &json!({}), &run))
        .ok()
        .filter(|v| v["signed_in"] == true)
        .and_then(|v| v["expires_at"].as_i64());
    let handled = crate::settings::data_dir()
        .map_or(0, |d| crate::handled::today(&d, chrono::Local::now()).count);
    Facts {
        level: status.map(|s| s.level),
        serious,
        proposals: waiting.len(),
        only_proposal: waiting.into_iter().next(),
        linear_ends,
        handled,
        devices: crate::pairing::device_names(),
        workspace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    #[test]
    fn all_good_when_nothing_waits() {
        let f = Facts {
            level: Some(Level::Good),
            workspace: "brain".into(),
            ..Facts::default()
        };
        let v = shape(&f, NOW);
        assert_eq!(v["state"]["words"], "All good");
        assert_eq!(v["state"]["dot"], Value::Null);
        assert_eq!(v["for_you"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn a_sign_in_running_out_outranks_fixes_to_review() {
        let f = Facts {
            level: Some(Level::Warnings),
            proposals: 2,
            linear_ends: Some(NOW + 3600),
            ..Facts::default()
        };
        let v = shape(&f, NOW);
        assert_eq!(v["state"]["dot"], "urgent");
        assert_eq!(v["state"]["words"], "Needs a fix");
        assert_eq!(v["for_you"][0]["kind"], "signin");
        assert_eq!(v["for_you"][1]["title"], "2 fixes to review");
        let later = Facts {
            linear_ends: Some(NOW + 30 * 86_400),
            proposals: 1,
            level: Some(Level::Good),
            ..Facts::default()
        };
        let v = shape(&later, NOW);
        assert_eq!(v["state"]["dot"], "review", "a month away isn't shown");
        assert_eq!(v["for_you"][0]["title"], "1 fix to review");
    }

    #[test]
    fn each_row_links_to_its_own_place() {
        let one = Facts {
            level: Some(Level::Critical),
            serious: 22,
            proposals: 1,
            only_proposal: Some("p-20261222-ab12".into()),
            linear_ends: Some(NOW + 3600),
            ..Facts::default()
        };
        let links = |f: &Facts| -> Vec<String> {
            let rows = shape(f, NOW)["for_you"].clone();
            let rows = rows.as_array().unwrap().iter();
            rows.map(|r| r["link"].as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(
            links(&one),
            [
                "sy-app://settings?section=access",
                "sy-app://health",
                "sy-app://health?tab=fixes&fix=p-20261222-ab12"
            ]
        );
        let four = Facts {
            proposals: 4,
            ..one
        };
        assert_eq!(links(&four)[2], "sy-app://health?tab=fixes");
    }

    #[test]
    fn locked_says_only_that() {
        let f = Facts {
            level: Some(Level::Locked),
            proposals: 4,
            handled: 3,
            devices: vec![("Mac".into(), false, true)],
            ..Facts::default()
        };
        let v = shape(&f, NOW);
        assert_eq!(v["locked"], true);
        assert_eq!(v["handled"], 0);
        assert_eq!(v["devices"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn no_titles_or_paths_leave() {
        let f = Facts {
            level: Some(Level::Critical),
            serious: 3,
            proposals: 1,
            ..Facts::default()
        };
        let text = shape(&f, NOW).to_string();
        assert!(!text.contains(".md"), "{text}");
        assert!(text.contains("3 problems to fix"));
    }
}
