//! Watch (Stage 4, item 5; the access plan's Phase 1, moved here by D95): it looks, and holds and
//! changes nothing. Each check reads what the device already says about itself, through `gh`'s
//! and git's own reports and plain files, and never a token's value: `gh` is asked for its JSON
//! status (which carries no token) and for one `/user` call's headers, never `--show-token`.
//!
//! The checks:
//! - `watch.gh-token`: each `gh` account that can't sign in (an expired or revoked token).
//! - `watch.token-expiry`: the active account's token expiring within the warning window.
//! - `watch.gh-account`: the active `gh` account isn't the device's default identity's.
//! - `watch.git-credential`: git asks another store for github.com's token while `gh` is signed
//!   in, so the two can disagree. On 2026-11-03 that left a stale keychain token failing
//!   `git pull` while `gh` was fine.
//! - `watch.commit-identity`: a repo's commit email isn't its identity's (by the policy's routes).
//! - `watch.shell-leftovers`: a marked block a spike or an install left in a shell startup file.
//!   On 2026-11-03 SP5's blocks outlived its teardown and hid the real `gh`.
//! - `watch.clock`: the clock is off by more than two minutes (from GitHub's `Date` header).
//! - `watch.disk-encryption`: FileVault is off (Mac).
//! - `watch.policy` and `watch.access`: the access policy has errors; the access process isn't running.
//! - `watch.audit`: the audit log's hash chain is broken (item 9, K15).
//! - `watch.surfaces`: a gateway entry Synapse placed in an app's MCP config is gone, was edited,
//!   or runs a `sy` that's no longer there (item 13, A9).
//! - `watch.hosted`: a hosted surface's check is past its reminder date, or found a problem (a
//!   vendor's own connector still on, a cloud environment's GitHub connection that can't reach a
//!   repo it attaches). Only once the checklist is started (item 13, D200).
//!
//! Not yet: Vaultwarden (its own
//! track; Watch adds it once it's up), SSO state (it shows only on an org's own resources), and
//! Windows' disk encryption (item 17).

use crate::engine::{Target, decide_in};
use crate::policy::{Policy, Severity as PolicySeverity};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// How long any one command may take.
const LIMIT: Duration = Duration::from_secs(15);
/// The clock may be this far off before Watch says so.
const SKEW_S: i64 = 120;
/// Warn this many days before a token expires, unless the policy says otherwise.
const EXPIRY_DAYS: i64 = 14;
/// Never fewer days of warning than this (item 7).
const MIN_EXPIRY_DAYS: i64 = 7;
/// What a marked block in a startup file starts with: every block this project writes.
const MARKER: &str = "# >>> sy-";
/// Blocks an install put there on purpose (item 8's `gh` stand-in): not leftovers.
const INSTALLED: [&str; 1] = ["sy-doors"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

/// One thing Watch found. `key` is stable while the problem is the same one, so a problem is
/// announced once, not on every run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub key: String,
    pub check: String,
    pub level: Level,
    pub summary: String,
    /// What to run or do, in your own terminal. Watch runs nothing that changes anything.
    pub fix: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// Seconds since 1970, when the run started.
    pub at: i64,
    pub findings: Vec<Finding>,
    /// Each check that ran, and those that couldn't (with why), so a quiet report means "looked".
    pub ran: Vec<String>,
    pub skipped: Vec<String>,
}

/// One command's result.
#[derive(Debug, Clone)]
pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a program: None when it isn't installed or didn't finish in time.
pub type RunFn<'a> = dyn Fn(&str, &[&str], Option<&Path>) -> Option<Out> + 'a;
/// Reads a file: None when it isn't there.
pub type ReadFn<'a> = dyn Fn(&Path) -> Option<String> + 'a;

/// What Watch can see. Tests build one by hand.
pub struct Probe<'a> {
    pub run: &'a RunFn<'a>,
    pub read: &'a ReadFn<'a>,
    pub home: Option<PathBuf>,
    pub os: &'static str,
    pub now: i64,
    /// The access process's folder (policy, socket).
    pub access: Option<PathBuf>,
    /// The repos whose commit identity to check.
    pub repos: Vec<PathBuf>,
    /// This machine's hostname, for the policy's device.
    pub hostname: String,
}

impl Probe<'_> {
    /// The real device.
    pub fn device<'a>(run: &'a RunFn<'a>, read: &'a ReadFn<'a>, repos: Vec<PathBuf>) -> Probe<'a> {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let hostname = run("hostname", &[], None)
            .map(|o| o.stdout.trim().to_owned())
            .unwrap_or_default();
        Probe {
            run,
            read,
            home,
            os: std::env::consts::OS,
            now: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0)),
            access: crate::daemon::data_dir(),
            repos,
            hostname,
        }
    }
}

/// Runs a program for real, with a time limit and no terminal.
pub fn run_real(cmd: &str, args: &[&str], dir: Option<&Path>) -> Option<Out> {
    let mut c = Command::new(cmd);
    c.args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_NO_UPDATE_NOTIFIER", "1");
    if let Some(d) = dir {
        c.current_dir(d);
    }
    let (code, stdout, stderr) = crate::run(&mut c, LIMIT).ok()?;
    Some(Out {
        code,
        stdout,
        stderr,
    })
}

pub fn read_real(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

fn finding(
    key: impl Into<String>,
    check: &str,
    level: Level,
    summary: impl Into<String>,
    fix: impl Into<String>,
) -> Finding {
    Finding {
        key: key.into(),
        check: check.into(),
        level,
        summary: summary.into(),
        fix: fix.into(),
    }
}

/// One `gh` account as `gh auth status --json hosts` reports it.
#[derive(Debug, Clone, Deserialize)]
struct GhAccount {
    #[serde(default)]
    state: String,
    #[serde(default)]
    error: String,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    host: String,
    #[serde(default)]
    login: String,
    #[serde(rename = "tokenSource", default)]
    token_source: String,
}

fn gh_accounts(p: &Probe) -> Option<Vec<GhAccount>> {
    let out = (p.run)("gh", &["auth", "status", "--json", "hosts"], None)?;
    let v: Value = serde_json::from_str(&out.stdout).ok()?;
    let mut all = vec![];
    for (_, list) in v.get("hosts")?.as_object()? {
        for a in list.as_array()? {
            if let Ok(acc) = serde_json::from_value::<GhAccount>(a.clone()) {
                all.push(acc);
            }
        }
    }
    Some(all)
}

/// One `gh api -i user` answer: its status line, its headers (names lowercased), and the login.
type UserAnswer = (String, Vec<(String, String)>, Option<String>);

fn gh_user(p: &Probe, host: &str) -> Option<UserAnswer> {
    let out = (p.run)("gh", &["api", "-i", "--hostname", host, "user"], None)?;
    let text = out.stdout.replace("\r\n", "\n");
    let (head, body) = text.split_once("\n\n").unwrap_or((text.as_str(), ""));
    let mut lines = head.lines();
    let status = lines.next().unwrap_or_default().to_owned();
    let headers = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    let login = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["login"].as_str().map(str::to_owned));
    Some((status, headers, login))
}

fn header<'h>(h: &'h [(String, String)], name: &str) -> Option<&'h str> {
    h.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// Days from 1970-01-01 for a civil date (Howard Hinnant's algorithm), so no date crate is needed.
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `2026-12-01 10:00:00 UTC` (GitHub's token expiry header) → seconds since 1970.
pub fn parse_expiry(s: &str) -> Option<i64> {
    let s = s.trim().trim_end_matches("UTC").trim();
    let (date, time) = s.split_once(' ').unwrap_or((s, "00:00:00"));
    let d: Vec<i64> = date
        .split('-')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let t: Vec<i64> = time
        .split(':')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let [y, mo, da] = d[..] else { return None };
    let (h, mi, se) = (
        *t.first()?,
        *t.get(1).unwrap_or(&0),
        *t.get(2).unwrap_or(&0),
    );
    Some(days_from_civil(y, mo, da) * 86_400 + h * 3600 + mi * 60 + se)
}

/// `Wed, 04 Nov 2026 14:43:25 GMT` (an HTTP Date header) → seconds since 1970.
pub fn parse_http_date(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let [_, day, mon, year, time, _] = parts[..] else {
        return None;
    };
    let m = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|x| *x == mon)? as i64
        + 1;
    parse_expiry(&format!("{year}-{m}-{day} {time}"))
}

fn load_policy(p: &Probe) -> Option<Result<Policy, String>> {
    let dir = p.access.as_ref()?;
    let text = (p.read)(&crate::daemon::policy_path(dir))?;
    Some(Policy::parse(&text))
}

pub fn device_id(policy: &Policy, hostname: &str) -> Option<String> {
    let h = hostname.to_ascii_lowercase();
    let bare = h.strip_suffix(".local").unwrap_or(&h).to_owned();
    [h.clone(), bare.clone(), format!("{bare}.local")]
        .iter()
        .find_map(|n| policy.device_by_hostname(n))
        .map(|d| d.id.clone())
}

/// Runs every check. Each one that can't run says why in `skipped`; none of them changes anything.
pub fn run(p: &Probe) -> Report {
    let mut f = vec![];
    let (mut ran, mut skipped) = (vec![], vec![]);
    let policy = load_policy(p);
    let policy_ok = match &policy {
        Some(Ok(pol)) => Some(pol),
        _ => None,
    };

    // The policy, and the access process.
    match &policy {
        None => skipped.push("watch.policy: no access policy on this device yet".into()),
        Some(Err(e)) => {
            ran.push("watch.policy".into());
            f.push(finding(
                "watch.policy/unreadable",
                "watch.policy",
                Level::High,
                format!("The access policy doesn't read: {e}"),
                "fix it; `sy access check <policy>` names the problem",
            ));
        }
        Some(Ok(pol)) => {
            ran.push("watch.policy".into());
            let errors = pol
                .check()
                .into_iter()
                .filter(|x| x.severity == PolicySeverity::Error)
                .count();
            if errors > 0 {
                f.push(finding("watch.policy/errors", "watch.policy", Level::High,
                    format!("The access policy has {errors} error(s), so the access process refuses every request"),
                    "run `sy access check` on it and fix them"));
            }
        }
    }
    // The audit log's chain (item 9, K15): a broken chain means a decision was hidden or edited.
    if let Some(dir) = &p.access
        && crate::audit::log_path(dir).exists()
    {
        ran.push("watch.audit".into());
        if let Err(why) = crate::audit::verify(dir) {
            f.push(finding(
                "watch.audit/broken",
                "watch.audit",
                Level::Critical,
                format!("The access process's audit log has been tampered with: {why}"),
                "find out what changed it; the log's entries up to the break are still good",
            ));
        }
    }
    if let Some(dir) = &p.access
        && policy.is_some()
    {
        ran.push("watch.access".into());
        if !crate::daemon::socket_path(dir).exists() {
            f.push(finding(
                "watch.access/stopped",
                "watch.access",
                Level::Medium,
                "The access process isn't running, so every door refuses",
                "start it: `sy-access serve`, or `sy-access autostart on`",
            ));
        }
    }

    // The gateway's entries in each app (item 13): still there, as written, and runnable.
    if let Some(dir) = &p.access
        && !crate::surfaces::load_records(dir).is_empty()
    {
        ran.push("watch.surfaces".into());
        for d in crate::surfaces::drift(dir) {
            // A project's own config is placed again with its folder named.
            let again = match &d.project {
                Some(p) => format!("`sy access surfaces --project {p} --apply`"),
                None => "`sy access surfaces --apply`".to_owned(),
            };
            let (what, fix) = match d.how.as_str() {
                "missing" => ("is gone", format!("put it back: {again}")),
                "edited" => (
                    "was edited by hand or by the app",
                    format!(
                        "put it back: {again}, or undo Synapse's entries: `sy access surfaces --uninstall`"
                    ),
                ),
                "rebuilt-sy" => (
                    "runs a `sy` that was rebuilt since you registered it; the access process refuses it",
                    crate::client::fix_for(&format!(
                        "{} has changed since it was registered",
                        d.program.as_deref().unwrap_or_default()
                    )),
                ),
                _ => (
                    "runs a `sy` that isn't there any more",
                    format!("point it at this build: {again}"),
                ),
            };
            f.push(finding(
                format!("watch.surfaces/{}:{}", d.path, d.entry),
                "watch.surfaces",
                Level::Medium,
                format!(
                    "{} in {} {what}, so agents there can't use the gateway",
                    d.entry, d.path
                ),
                fix,
            ));
        }
    }

    // Hosted surfaces (item 13, D200): once the checklist is started (either of its files exists),
    // each item past its reminder date, and each problem, is a finding.
    if let Some(dir) = &p.access {
        let text = (p.read)(&crate::hosted::file(dir));
        let checks = (p.read)(&crate::hosted::checks_file(dir));
        if text.is_some() || checks.is_some() {
            ran.push("watch.hosted".into());
            match crate::hosted::parse(text.as_deref().unwrap_or_default()) {
                Err(e) => f.push(finding(
                    "watch.hosted/unreadable",
                    "watch.hosted",
                    Level::Low,
                    e,
                    "fix hosted.toml in the access folder; `sy access hosted` names the problem",
                )),
                Ok(h) => {
                    let services = policy_ok
                        .map(|pol| crate::hosted::routed_services(dir, pol))
                        .unwrap_or_default();
                    let checks = crate::hosted::parse_checks(checks.as_deref().unwrap_or_default());
                    let items = crate::hosted::checklist(
                        policy_ok,
                        &h,
                        &checks,
                        &services,
                        p.now.div_euclid(86_400),
                    );
                    for i in items {
                        let (level, summary) = match i.state {
                            crate::hosted::State::Ok => continue,
                            crate::hosted::State::Due => (
                                Level::Low,
                                format!("Hosted surfaces: check that {} (due {})", i.title, i.due),
                            ),
                            crate::hosted::State::Problem => (
                                Level::Medium,
                                format!("Hosted surfaces: {}", i.problems.join("; ")),
                            ),
                        };
                        f.push(finding(
                            format!("watch.hosted/{}", i.key),
                            "watch.hosted",
                            level,
                            summary,
                            format!(
                                "look in {}, then record it: `sy access hosted --done {}`",
                                i.look, i.key
                            ),
                        ));
                    }
                }
            }
        }
    }

    // gh: each account signs in, the active one's token isn't about to expire, and it's the device's.
    match gh_accounts(p) {
        None => skipped.push("watch.gh-token: gh isn't installed or didn't answer".into()),
        Some(accounts) => {
            ran.push("watch.gh-token".into());
            for a in accounts.iter().filter(|a| a.state != "success") {
                let who = if a.login.is_empty() {
                    a.token_source.clone()
                } else {
                    a.login.clone()
                };
                // gh's own message, which never carries the token.
                let why = a
                    .error
                    .split(" body:")
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                f.push(finding(
                    format!("watch.gh-token/{}/{who}", a.host),
                    "watch.gh-token",
                    Level::High,
                    format!(
                        "gh can't sign in to {} as {who}{}",
                        a.host,
                        if why.is_empty() {
                            String::new()
                        } else {
                            format!(": {why}")
                        }
                    ),
                    format!(
                        "gh auth login --hostname {} --git-protocol https --web",
                        a.host
                    ),
                ));
            }
            // Item 7: expiry is flagged at least 7 days ahead, whatever the policy says.
            let expiry_days = policy_ok
                .map(|pol| {
                    pol.thresholds_for("")
                        .expiry_warning_days
                        .map_or(EXPIRY_DAYS, i64::from)
                })
                .unwrap_or(EXPIRY_DAYS)
                .max(MIN_EXPIRY_DAYS);
            for a in accounts.iter().filter(|a| a.active && a.state == "success") {
                let Some((status, headers, login)) = gh_user(p, &a.host) else {
                    skipped.push(format!("watch.token-expiry: {} didn't answer", a.host));
                    continue;
                };
                ran.push("watch.token-expiry".into());
                if let Some(exp) = header(&headers, "github-authentication-token-expiration")
                    .and_then(parse_expiry)
                {
                    let left = (exp - p.now) / 86_400;
                    if left <= expiry_days {
                        f.push(finding(
                            format!("watch.token-expiry/{}/{}", a.host, a.login),
                            "watch.token-expiry",
                            if left <= 1 {
                                Level::High
                            } else {
                                Level::Medium
                            },
                            format!("{}'s token on {} expires in {left} day(s)", a.login, a.host),
                            format!(
                                "gh auth refresh --hostname {}, or sign in again before then",
                                a.host
                            ),
                        ));
                    }
                }
                if let Some(l) = login
                    && !a.login.is_empty()
                    && !l.eq_ignore_ascii_case(&a.login)
                {
                    f.push(finding(
                        format!("watch.gh-token/{}/{}/mismatch", a.host, a.login),
                        "watch.gh-token",
                        Level::High,
                        format!("gh says {} but {}'s token belongs to {l}", a.login, a.host),
                        "sign in again as the account you mean",
                    ));
                }
                // The clock, from the same answer.
                if status.contains(" 200")
                    && let Some(server) = header(&headers, "date").and_then(parse_http_date)
                {
                    ran.push("watch.clock".into());
                    let skew = p.now - server;
                    if skew.abs() > SKEW_S {
                        f.push(finding(
                            "watch.clock/skew",
                            "watch.clock",
                            Level::Medium,
                            format!(
                                "This device's clock is {} s {} GitHub's",
                                skew.abs(),
                                if skew > 0 { "ahead of" } else { "behind" }
                            ),
                            "turn on setting the time automatically",
                        ));
                    }
                }
            }
            // The device's default identity is the active account.
            if let Some(pol) = policy_ok
                && let Some(dev) = device_id(pol, &p.hostname).and_then(|d| pol.device(&d).cloned())
                && let Some(want) = dev.default.as_deref().and_then(|id| pol.identity(id))
                && want.provider == "github"
                && let Some(account) = &want.account
            {
                ran.push("watch.gh-account".into());
                let active: Vec<&GhAccount> = accounts
                    .iter()
                    .filter(|a| a.active && a.host == "github.com")
                    .collect();
                if let Some(a) = active.first()
                    && !a.login.is_empty()
                    && !a.login.eq_ignore_ascii_case(account)
                {
                    f.push(finding(format!("watch.gh-account/{}", a.login), "watch.gh-account", Level::Medium,
                        format!("gh's active account is {}, but {}'s default identity is {} ({account})", a.login, dev.id, want.id),
                        format!("gh auth switch --hostname github.com --user {account}")));
                }
            }
            // git's token for github.com comes from gh, or the two can disagree.
            if accounts
                .iter()
                .any(|a| a.host == "github.com" && a.state == "success")
            {
                match (p.run)(
                    "git",
                    &[
                        "config",
                        "--global",
                        "--get-all",
                        "credential.https://github.com.helper",
                    ],
                    None,
                )
                .filter(|o| o.code == 0)
                .or_else(|| (p.run)("git", &["config", "--get-all", "credential.helper"], None))
                {
                    None => skipped.push("watch.git-credential: git didn't answer".into()),
                    Some(o) => {
                        ran.push("watch.git-credential".into());
                        let helpers: Vec<&str> = o
                            .stdout
                            .lines()
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .collect();
                        // gh's own helper, or the doors' (`sy git-credential`, item 8), which asks the access process.
                        let from_gh = helpers.iter().any(|h| {
                            h.contains("gh auth git-credential") || h.contains(" git-credential")
                        });
                        if !from_gh {
                            f.push(finding("watch.git-credential/github.com", "watch.git-credential", Level::Low,
                                format!("git gets github.com's token from {}, not from gh, so the two can disagree (a stale token there fails `git pull` while gh works)",
                                    if helpers.is_empty() { "nowhere".to_owned() } else { helpers.join(", ") }),
                                "gh auth setup-git"));
                        }
                    }
                }
            }
        }
    }

    // Commit identity in each repo, by the policy's routes.
    if let Some(pol) = policy_ok {
        if let Some(dev) = device_id(pol, &p.hostname) {
            for repo in &p.repos {
                let Ok(remotes) = crate::policy::remotes_in(repo) else {
                    continue;
                };
                let workspace = match &p.access {
                    Some(a) => crate::workspaces::class_of(a, repo).unwrap_or_default(),
                    None => None,
                };
                let target = match (remotes.first(), &workspace) {
                    (Some(url), _) => Target::Repo(url.clone()),
                    (None, Some(_)) => Target::Default,
                    (None, None) => continue,
                };
                if let Some(w) = &workspace {
                    ran.push("watch.workspace-class".into());
                    let repos: Vec<_> = remotes
                        .iter()
                        .filter_map(|u| match crate::policy::parse_remote(u) {
                            Ok(crate::policy::Remote::Repo(r)) => Some(r),
                            _ => None,
                        })
                        .collect();
                    if let Ok(Some(r)) = crate::engine::classify(pol, &repos)
                        && r != *w
                    {
                        f.push(finding(
                            format!("watch.workspace-class/{}", repo.display()),
                            "watch.workspace-class",
                            Level::Medium,
                            format!("{} has {r} remotes, but it's in a {w} workspace", repo.display()),
                            "move the repo to a workspace of its own class, or change what this workspace is used for",
                        ));
                    }
                }
                let d = decide_in(
                    pol,
                    &crate::engine::Request {
                        target,
                        remotes: remotes.clone(),
                        device: dev.clone(),
                        surface: None,
                        as_identity: None,
                    },
                    workspace.as_deref(),
                );
                // An identity limited to some surfaces would refuse a request with none; the repo's
                // class is what matters here, so take the rule's identity from the steps.
                let id = d.released().map(str::to_owned).or_else(|| {
                    d.steps
                        .iter()
                        .find(|s| s.step == "rule")
                        .and_then(|s| s.detail.rsplit(" → ").next().map(str::to_owned))
                });
                let Some(want) = id
                    .as_deref()
                    .and_then(|i| pol.identity(i))
                    .and_then(|i| i.commit.clone())
                else {
                    continue;
                };
                ran.push("watch.commit-identity".into());
                let got = (p.run)("git", &["config", "--get", "user.email"], Some(repo))
                    .map(|o| o.stdout.trim().to_owned())
                    .unwrap_or_default();
                if !got.eq_ignore_ascii_case(&want.email) {
                    f.push(finding(
                        format!("watch.commit-identity/{}", repo.display()),
                        "watch.commit-identity",
                        Level::High,
                        format!(
                            "{} commits as {}, but its identity commits as {}",
                            repo.display(),
                            if got.is_empty() {
                                "nobody (no user.email)"
                            } else {
                                &got
                            },
                            want.email
                        ),
                        format!(
                            "git -C \"{}\" config user.email {}",
                            repo.display(),
                            want.email
                        ),
                    ));
                }
            }
        } else {
            skipped.push(format!(
                "watch.commit-identity: no device in the policy has the hostname {}",
                p.hostname
            ));
        }
    }

    // Marked blocks left in shell startup files.
    if let Some(home) = &p.home {
        ran.push("watch.shell-leftovers".into());
        for name in [
            ".zshenv",
            ".zprofile",
            ".zshrc",
            ".bash_profile",
            ".bashrc",
            ".profile",
        ] {
            let Some(text) = (p.read)(&home.join(name)) else {
                continue;
            };
            let blocks: BTreeSet<String> = text
                .lines()
                .filter_map(|l| l.trim().strip_prefix(MARKER))
                .map(|rest| format!("sy-{}", rest.split_whitespace().next().unwrap_or("")))
                .filter(|b| !INSTALLED.contains(&b.as_str()))
                .collect();
            for b in blocks {
                f.push(finding(format!("watch.shell-leftovers/{name}/{b}"), "watch.shell-leftovers", Level::Medium,
                    format!("~/{name} still holds a `{b}` block, which can put a stand-in program first on PATH"),
                    format!("remove the block between `# >>> {b}` and its `# <<<` line, then open a new terminal")));
            }
        }
    }

    // Disk encryption (Mac; Windows with item 17).
    if p.os == "macos" {
        match (p.run)("fdesetup", &["status"], None) {
            Some(o) => {
                ran.push("watch.disk-encryption".into());
                if !o.stdout.contains("FileVault is On") {
                    f.push(finding(
                        "watch.disk-encryption/off",
                        "watch.disk-encryption",
                        Level::High,
                        "FileVault is off, so this Mac's disk isn't encrypted",
                        "turn on FileVault: System Settings → Privacy & Security → FileVault",
                    ));
                }
            }
            None => skipped.push("watch.disk-encryption: fdesetup didn't answer".into()),
        }
    } else {
        skipped.push(format!("watch.disk-encryption: not checked on {}", p.os));
    }

    f.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.key.cmp(&b.key)));
    f.dedup_by(|a, b| a.key == b.key);
    ran.sort();
    ran.dedup();
    Report {
        at: p.now,
        findings: f,
        ran,
        skipped,
    }
}

/// The problems in `now` that `before` didn't have: what gets a notification. A problem that
/// clears and comes back is announced again.
pub fn new_since<'r>(before: Option<&Report>, now: &'r Report) -> Vec<&'r Finding> {
    let seen: BTreeSet<&str> = before
        .map(|b| b.findings.iter().map(|f| f.key.as_str()).collect())
        .unwrap_or_default();
    now.findings
        .iter()
        .filter(|f| !seen.contains(f.key.as_str()))
        .collect()
}

/// Where the last report is kept, beside the access process's files.
pub fn state_path(access: &Path) -> PathBuf {
    access.join("watch.json")
}

pub fn load_last(access: &Path) -> Option<Report> {
    serde_json::from_str(&std::fs::read_to_string(state_path(access)).ok()?).ok()
}

pub fn save_last(access: &Path, r: &Report) -> Result<(), String> {
    crate::daemon::private_dir(access)?;
    let text = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    std::fs::write(state_path(access), text + "\n").map_err(|e| e.to_string())
}
