//! Where a project's work is happening, for Projects (plan 13, W0). Read-only.
//!
//! - **The tracker that leads (§4.1, P12):** Linear when the Open Agent Engine (OAE) has a working
//!   lane for the project's context profile; otherwise the tracker tied to the project's repo; the
//!   simple checklist when there's neither. Read from the workspace's lane index
//!   (`06-context/open-engine/README.md`) and the project's connections, never assumed.
//! - **Work in each checkout:** `sy_session::check` on every local checkout the project names, so
//!   collisions show beside the baton.

use std::path::Path;

use serde::Serialize;

use crate::project::{self, Connection};

/// The lane index, relative to the workspace root.
pub const LANES: &str = "06-context/open-engine/README.md";

/// The tracker a project's work list comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Tracker {
    /// `linear`, `github`, `jira`, `gitlab`, `bitbucket` or `checklist`.
    pub kind: String,
    /// What to call it: a repo, a Linear workspace, or "Checklist".
    pub label: String,
    pub url: Option<String>,
    /// Why this one leads, in a sentence.
    pub why: String,
    /// OAE setup to finish, when the project's lane exists but isn't working yet.
    pub unfinished: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ProjectWork {
    pub tracker: Tracker,
    /// One report per repository the project's checkouts are in.
    pub reports: Vec<sy_session::SessionReport>,
    /// Checkouts that couldn't be read, with the reason.
    pub unread: Vec<String>,
}

/// The project's tracker and the work in its checkouts.
pub fn work(root: &Path, baton: &str) -> Result<ProjectWork, String> {
    let links = project::connections(root, baton)?;
    let text = std::fs::read_to_string(root.join(baton)).unwrap_or_default();
    let profile = project::persona_of(&text).map(|(p, _)| p);
    let tracker = tracker(root, profile.as_deref(), &links);
    let mut reports: Vec<sy_session::SessionReport> = Vec::new();
    let mut unread = Vec::new();
    for c in links.iter().filter(|c| c.kind == "checkout") {
        let Some(dir) = &c.path else { continue };
        match sy_session::check(Path::new(dir), &sy_session::Options::default()) {
            Ok(r) if reports.iter().any(|x| x.repo == r.repo) => {}
            Ok(r) => reports.push(r),
            Err(e) => unread.push(format!("{dir}: {e}")),
        }
    }
    Ok(ProjectWork {
        tracker,
        reports,
        unread,
    })
}

/// Linear through a working OAE lane, else the repo's tracker, else the checklist.
pub fn tracker(root: &Path, profile: Option<&str>, links: &[Connection]) -> Tracker {
    let mut unfinished = None;
    if let Some(lane) = profile.and_then(|p| lane_for(root, p)) {
        if lane.working {
            return Tracker {
                kind: "linear".to_owned(),
                label: lane
                    .workspace
                    .clone()
                    .unwrap_or_else(|| "Linear".to_owned()),
                url: lane.workspace,
                why: format!(
                    "The OAE lane `{}` is set up for this project's context profile, so Linear leads.",
                    lane.name
                ),
                unfinished: None,
            };
        }
        unfinished = Some(format!(
            "The OAE lane `{}` isn't finished ({}). Until it is, the repo's tracker leads.",
            lane.name, lane.state
        ));
    }
    // The repo's own host first, then any other tracker the project names.
    let repo_host = links
        .iter()
        .filter(|c| c.kind == "checkout")
        .find_map(|c| c.url.as_deref().and_then(host_kind));
    let order = ["github", "gitlab", "bitbucket", "jira", "linear"];
    let pick = repo_host
        .and_then(|k| links.iter().find(|c| c.kind == k))
        .or_else(|| {
            order
                .iter()
                .find_map(|k| links.iter().find(|c| c.kind == *k))
        });
    match pick {
        Some(c) => Tracker {
            kind: c.kind.clone(),
            label: c.label.clone(),
            url: c.url.clone(),
            why: if c.kind == "github" {
                format!(
                    "No working OAE lane, so the repo's tracker leads: {}'s issues are the work list.",
                    c.label
                )
            } else {
                format!(
                    "No working OAE lane, so the tracker the project names leads: {}.",
                    c.label
                )
            },
            unfinished,
        },
        None => Tracker {
            kind: "checklist".to_owned(),
            label: "Checklist".to_owned(),
            url: None,
            why: "The project names no tracker, so Synapse's simple checklist is the work list."
                .to_owned(),
            unfinished,
        },
    }
}

fn host_kind(url: &str) -> Option<&'static str> {
    ["github", "gitlab", "bitbucket"]
        .into_iter()
        .find(|h| url.contains(&format!("{h}.com")) || url.contains(&format!("{h}.org")))
}

struct Lane {
    name: String,
    working: bool,
    /// The lane config's `status`, or why it couldn't be read.
    state: String,
    workspace: Option<String>,
}

/// The lane whose context profile is `profile`, from the lane index's table and its config.
fn lane_for(root: &Path, profile: &str) -> Option<Lane> {
    let index = std::fs::read_to_string(root.join(LANES)).ok()?;
    let mut cols: Option<(usize, usize, usize)> = None;
    for line in index.lines() {
        let Some(row) = line.trim().strip_prefix('|') else {
            continue;
        };
        let cells: Vec<String> = row
            .split('|')
            .map(|c| c.trim().trim_matches('`').to_owned())
            .collect();
        let Some((lane_at, config_at, profile_at)) = cols else {
            let at = |name: &str| cells.iter().position(|c| c.eq_ignore_ascii_case(name));
            if let (Some(l), Some(c), Some(p)) = (at("Lane"), at("Config"), at("Profile")) {
                cols = Some((l, c, p));
            }
            continue;
        };
        if cells.get(profile_at).map(String::as_str) != Some(profile) {
            continue;
        }
        let name = cells.get(lane_at)?.clone();
        let config = cells.get(config_at)?;
        // `[personal.md](personal.md)` beside the index, or a path from the workspace root.
        let rel = match (config.find("]("), config.rfind(')')) {
            (Some(a), Some(b)) if b > a => format!("06-context/open-engine/{}", &config[a + 2..b]),
            _ => config.clone(),
        };
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else {
            return Some(Lane {
                name,
                working: false,
                state: format!("its config, {rel}, isn't on this device"),
                workspace: None,
            });
        };
        let status = frontmatter(&text, "status").unwrap_or_else(|| "no status".to_owned());
        let workspace = text
            .lines()
            .find(|l| l.trim_start().starts_with("| Workspace"))
            .and_then(|l| {
                let at = l.find("https://linear.app/")?;
                let end = l[at..]
                    .find(['>', ')', ' ', '|'])
                    .map_or(l.len(), |e| at + e);
                Some(l[at..end].to_owned())
            });
        return Some(Lane {
            name,
            working: status == "operational",
            state: format!("status: {status}"),
            workspace,
        });
    }
    None
}

fn frontmatter(text: &str, key: &str) -> Option<String> {
    let body = text.strip_prefix("---\n")?;
    let end = body.find("\n---")?;
    body[..end].lines().find_map(|l| {
        let v = l.strip_prefix(key)?.strip_prefix(':')?;
        Some(v.trim().trim_matches(['"', '\'']).to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(kind: &str, label: &str, url: Option<&str>) -> Connection {
        Connection {
            kind: kind.to_owned(),
            label: label.to_owned(),
            url: url.map(str::to_owned),
            repo: None,
            path: None,
        }
    }

    const INDEX: &str = "# Lanes\n\n| Lane | Config | Tracked | Profile | Movement-only |\n|---|---|---|---|---|\n| `personal` | [personal.md](personal.md) | yes | `personal-solo` | no |\n| `work` | `07-projects/x/open-engine.local.md` | no | `employer-engineering` | yes |\n";

    fn workspace(status: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("06-context/open-engine");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("README.md"), INDEX).unwrap();
        std::fs::write(
            dir.join("personal.md"),
            format!("---\nstatus: {status}\n---\n\n| Field | Value |\n|---|---|\n| Workspace | `snds` — <https://linear.app/snds/> |\n"),
        )
        .unwrap();
        d
    }

    #[test]
    fn a_working_lane_for_the_profile_makes_linear_lead() {
        let d = workspace("operational");
        let links = [link(
            "github",
            "acme/widget",
            Some("https://github.com/acme/widget"),
        )];
        let t = tracker(d.path(), Some("personal-solo"), &links);
        assert_eq!(t.kind, "linear");
        assert_eq!(t.url.as_deref(), Some("https://linear.app/snds/"));
        assert!(t.unfinished.is_none());
    }

    #[test]
    fn an_unfinished_lane_falls_back_to_the_repo_and_says_so() {
        let d = workspace("draft");
        let mut checkout = link("checkout", "widget", Some("https://github.com/acme/widget"));
        checkout.path = Some("/nowhere".to_owned());
        let links = [
            link(
                "jira",
                "ABC-1",
                Some("https://acme.atlassian.net/browse/ABC-1"),
            ),
            link(
                "github",
                "acme/widget",
                Some("https://github.com/acme/widget"),
            ),
            checkout,
        ];
        let t = tracker(d.path(), Some("personal-solo"), &links);
        assert_eq!(
            (t.kind.as_str(), t.label.as_str()),
            ("github", "acme/widget")
        );
        assert!(t.unfinished.unwrap().contains("status: draft"));
    }

    #[test]
    fn a_lane_whose_config_is_on_another_device_is_unfinished_here() {
        let d = workspace("operational");
        let t = tracker(d.path(), Some("employer-engineering"), &[]);
        assert_eq!(t.kind, "checklist");
        assert!(t.unfinished.unwrap().contains("isn't on this device"));
    }

    #[test]
    fn no_lane_and_no_tracker_means_the_checklist() {
        let d = tempfile::tempdir().unwrap();
        let t = tracker(d.path(), Some("personal-solo"), &[]);
        assert_eq!(t.kind, "checklist");
        assert!(t.unfinished.is_none());
        let t = tracker(
            d.path(),
            None,
            &[link(
                "linear",
                "SEA-7",
                Some("https://linear.app/snds/issue/SEA-7"),
            )],
        );
        assert_eq!(t.kind, "linear", "a named tracker, without OAE");
    }
}
