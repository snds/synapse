//! Hosted surfaces (Stage 4, item 13): claude.ai's and ChatGPT's connectors and cloud agents' environments
//! sign in on the vendor's servers, out of the gateway's reach. Synapse can't see or change them, so
//! they're a checklist with reminder dates (D200).
//!
//! - **Connectors:** for each vendor and each service the gateway routes, one item: turn that
//!   vendor's own connector off, so agents use the `-sy` entries. A connector recorded as still on
//!   bypasses the policy, and says so.
//! - **Cloud environments** (D145), listed by a person in `hosted.toml` in the access folder: each
//!   names the repos it attaches and the accounts its GitHub connection reaches. Per repo, the
//!   checklist names the persona it falls under (the policy's class), the identity its route picks,
//!   and the GitHub connection it needs; a repo whose owner the connection doesn't reach is a problem.
//! - **Reminders:** a check is good for 30 days (`every_days` changes it). Checks are recorded in
//!   `hosted-checks.json`, beside the file, so the person's `hosted.toml` is never rewritten.
//!
//! Both files live in the access folder, never in git: an environment's repos name an employer's
//! org (D181's reason).

use crate::engine::{classify, repo_route};
use crate::policy::{Policy, Remote, parse_remote};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A check holds this many days unless `hosted.toml` says otherwise.
pub const EVERY_DAYS: u32 = 30;

/// The vendors whose connectors bypass the gateway, and where each one's switch is.
pub const VENDORS: [(&str, &str); 2] = [
    (
        "claude.ai",
        "claude.ai → Settings → Connectors (also /mcp in Claude Code)",
    ),
    ("chatgpt", "ChatGPT → Settings → Connectors"),
];

pub fn file(access: &Path) -> PathBuf {
    access.join("hosted.toml")
}

pub fn checks_file(access: &Path) -> PathBuf {
    access.join("hosted-checks.json")
}

/// `hosted.toml`, as a person writes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Hosted {
    /// How long a check holds, in days.
    #[serde(default)]
    pub every_days: Option<u32>,
    #[serde(default, rename = "environment")]
    pub environments: Vec<Environment>,
}

/// One cloud environment: a vendor's agent sandbox with the repos it attaches.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    pub name: String,
    /// Whose cloud it is (`claude-code`, `cursor`, `codex`…), for the checklist's words only.
    #[serde(default)]
    pub vendor: Option<String>,
    /// `github.com/owner/name`, or any remote URL.
    #[serde(default)]
    pub repos: Vec<String>,
    /// The accounts and orgs its GitHub connection reaches. Empty: not said yet.
    #[serde(default)]
    pub github: Vec<String>,
}

/// What a person recorded when they last looked.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Check {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// For a connector: `off`, or `on` when it's still there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// Reads `hosted.toml`: none is an empty list; a file that doesn't read is an error, never guessed at.
pub fn load(access: &Path) -> Result<Hosted, String> {
    match std::fs::read_to_string(file(access)) {
        Ok(t) => parse(&t),
        Err(_) => Ok(Hosted::default()),
    }
}

pub fn parse(text: &str) -> Result<Hosted, String> {
    toml::from_str(text).map_err(|e| format!("hosted.toml doesn't read: {e}"))
}

pub fn load_checks(access: &Path) -> BTreeMap<String, Check> {
    parse_checks(&std::fs::read_to_string(checks_file(access)).unwrap_or_default())
}

pub fn parse_checks(text: &str) -> BTreeMap<String, Check> {
    serde_json::from_str(text).unwrap_or_default()
}

/// Records a person's check of one item today.
pub fn record(access: &Path, key: &str, date: &str, state: Option<&str>) -> Result<(), String> {
    if !key.starts_with("connector:") && !key.starts_with("environment:") {
        return Err(format!("{key}: not a checklist item"));
    }
    if let Some(s) = state
        && s != "on"
        && s != "off"
    {
        return Err(format!("{s}: a connector is on or off"));
    }
    crate::daemon::private_dir(access)?;
    let mut all = load_checks(access);
    all.insert(
        key.to_owned(),
        Check {
            date: date.to_owned(),
            state: state.map(str::to_owned),
        },
    );
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(checks_file(access), text + "\n").map_err(|e| e.to_string())
}

/// `YYYY-MM-DD` → days since 1970.
pub fn day(s: &str) -> Option<i64> {
    let p: Vec<i64> = s
        .trim()
        .split('-')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    match p.as_slice() {
        [y, m, d] if (1..=12).contains(m) && (1..=31).contains(d) => {
            Some(crate::watch::days_from_civil(*y, *m, *d))
        }
        _ => None,
    }
}

/// Days since 1970 → `YYYY-MM-DD` (the inverse of [`day`]).
pub fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// One repo of an environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoLine {
    pub repo: String,
    /// The policy's class for it: `personal`, `employer`…; `personal` when no rule covers it (D178).
    pub persona: String,
    /// The identity its route picks, and that identity's account.
    pub identity: Option<String>,
    pub account: Option<String>,
    /// The GitHub connection it needs, in words.
    pub needs: String,
    /// Whether the environment's GitHub connection reaches it; None when the file doesn't say.
    pub reached: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Checked, and within its reminder.
    Ok,
    /// Never checked, or past its reminder date.
    Due,
    /// Something's wrong: a connector still on, a repo the connection can't reach.
    Problem,
}

/// One checklist item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// `connector:<vendor>:<service>` or `environment:<name>`: what `--done` takes.
    pub key: String,
    pub title: String,
    /// Where the person looks.
    pub look: String,
    pub state: State,
    pub checked: Option<String>,
    /// The reminder date: when the check is next due. Today when never checked.
    pub due: String,
    pub problems: Vec<String>,
    pub repos: Vec<RepoLine>,
}

/// The checklist, for the services the gateway routes and the environments in `hosted`.
pub fn checklist(
    policy: Option<&Policy>,
    hosted: &Hosted,
    checks: &BTreeMap<String, Check>,
    services: &[String],
    today: i64,
) -> Vec<Item> {
    let every = i64::from(hosted.every_days.unwrap_or(EVERY_DAYS).max(1));
    let timing = |key: &str| {
        let c = checks.get(key);
        let at = c.and_then(|c| day(&c.date));
        let due = at.map_or(today, |d| d + every);
        (c.cloned(), date(due), due <= today)
    };
    let mut out = vec![];
    for (vendor, look) in VENDORS {
        for svc in services {
            let key = format!("connector:{vendor}:{svc}");
            let (c, due, late) = timing(&key);
            let on = c.as_ref().and_then(|c| c.state.as_deref()) == Some("on");
            let mut problems = vec![];
            if on {
                problems.push(format!(
                    "{vendor}'s own {svc} connector is on, so agents there reach {svc} without the gateway's rules or audit; turn it off"
                ));
            }
            out.push(Item {
                title: format!("{vendor}: the {svc} connector is off"),
                look: look.to_owned(),
                state: if on {
                    State::Problem
                } else if late {
                    State::Due
                } else {
                    State::Ok
                },
                checked: c.map(|c| c.date),
                due,
                problems,
                repos: vec![],
                key,
            });
        }
    }
    for env in &hosted.environments {
        let key = format!("environment:{}", env.name);
        let (c, due, late) = timing(&key);
        let mut problems = vec![];
        let mut repos = vec![];
        for r in &env.repos {
            let url = if r.contains("://") || r.contains('@') {
                r.clone()
            } else {
                format!("https://{r}")
            };
            let repo = match parse_remote(&url) {
                Ok(Remote::Repo(x)) => x,
                _ => {
                    problems.push(format!("{r} isn't a repo Synapse can read"));
                    continue;
                }
            };
            let (persona, identity) = match policy {
                None => ("not known: no access policy here".to_owned(), None),
                Some(p) => match classify(p, std::slice::from_ref(&repo)) {
                    Err(e) => {
                        problems.push(format!("{repo}: {e}"));
                        ("refused".to_owned(), None)
                    }
                    Ok(class) => {
                        let id = repo_route(p, &repo).ok().flatten().map(|(_, id)| id);
                        (
                            class.unwrap_or_else(|| crate::policy::OPEN_CLASS.to_owned()),
                            id.and_then(|id| p.identity(id)).cloned(),
                        )
                    }
                },
            };
            let reached = (!env.github.is_empty() && repo.host == "github.com").then(|| {
                env.github
                    .iter()
                    .any(|g| g.trim().eq_ignore_ascii_case(&repo.owner))
            });
            if reached == Some(false) {
                problems.push(format!(
                    "{repo} needs a GitHub connection that reaches {}, and this environment's reaches only {}",
                    repo.owner,
                    env.github.join(", ")
                ));
            }
            repos.push(RepoLine {
                needs: if repo.host == "github.com" {
                    format!("a GitHub connection that reaches {}", repo.owner)
                } else {
                    format!("a connection to {}", repo.host)
                },
                repo: repo.to_string(),
                persona,
                account: identity.as_ref().and_then(|i| i.account.clone()),
                identity: identity.map(|i| i.id),
                reached,
            });
        }
        if env.github.is_empty() && repos.iter().any(|r| r.repo.starts_with("github.com/")) {
            problems.push(
                "say which accounts or orgs its GitHub connection reaches (github = [\"…\"] in hosted.toml)"
                    .to_owned(),
            );
        }
        out.push(Item {
            title: format!(
                "{}{}: repos, personas and GitHub connection",
                env.vendor
                    .as_deref()
                    .map(|v| format!("{v} cloud environment "))
                    .unwrap_or_else(|| "Cloud environment ".to_owned()),
                env.name
            ),
            look: "the vendor's environment settings: its repos and its GitHub connection"
                .to_owned(),
            state: if !problems.is_empty() {
                State::Problem
            } else if late {
                State::Due
            } else {
                State::Ok
            },
            checked: c.map(|c| c.date),
            due,
            problems,
            repos,
            key,
        });
    }
    out
}

/// The services the gateway serves under `policy`: every routed service with a known endpoint.
pub fn routed_services(access: &Path, policy: &Policy) -> Vec<String> {
    let mut s: Vec<String> = policy
        .routes
        .iter()
        .filter_map(|r| r.service.clone())
        .filter(|s| crate::gateway::endpoint(access, s).is_some())
        .collect();
    s.sort();
    s.dedup();
    s
}
