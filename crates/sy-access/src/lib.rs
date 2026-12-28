//! Personas & access, read-only (D146): which connection a repo gets, and what this device holds.
//!
//! Synapse is the one place an agent asks which identity and credential a repo gets, but the
//! rules stay where they're declared: the workspace's own tables (`devices.json`,
//! `context-remotes.json`) and its own resolver (`09-tools/profile_resolve.py`). This crate
//! reads those, plus what the device itself holds: the logins `gh`'s config files name and git's
//! global identity and credential helpers. It never reads a token's value, stores nothing, and
//! hands out nothing: a resolution describes the connection; Stage 4's Broker will grant it.

use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub mod agent;
pub mod approvals;
pub mod audit;
pub mod client;
pub mod connect;
pub mod daemon;
pub mod doors;
pub mod engine;
pub mod gateway;
pub mod gh;
pub mod gitconfig;
pub mod hosted;
pub mod install;
pub mod linear_app;
pub mod linear_mirror;
pub mod lock;
pub mod login_item;
pub mod mcp_oauth;
pub mod policy;
pub mod relay;
pub mod run;
pub mod screens;
pub mod setup;
pub mod signin;
pub mod ssh;
pub mod surfaces;
pub mod uninstall;
pub mod vault;
pub mod watch;
pub mod workspaces;

pub const DEVICES: &str = "02-shared-references/devices.json";
pub const OWNERS: &str = "02-shared-references/delivery-playbooks/context-remotes.json";
pub const RESOLVER: &str = "09-tools/profile_resolve.py";
const RESOLVER_LIMIT: Duration = Duration::from_secs(15);
const GIT_LIMIT: Duration = Duration::from_secs(5);

/// What the process can see of its surroundings. Tests build one by hand.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub home: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub appdata: Option<PathBuf>,
    pub gh_config_dir: Option<PathBuf>,
    /// The Python that runs the workspace's resolver.
    pub python: String,
    pub git: String,
}

impl Env {
    pub fn from_process() -> Self {
        let var = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Self {
            home: var("HOME").or_else(|| var("USERPROFILE")),
            xdg_config_home: var("XDG_CONFIG_HOME"),
            appdata: var("APPDATA"),
            gh_config_dir: var("GH_CONFIG_DIR"),
            python: if cfg!(windows) { "python" } else { "python3" }.to_owned(),
            git: "git".to_owned(),
        }
    }
}

/// Everything the Personas & access section shows.
#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    /// The workspace declares identities (its tables exist and parse).
    pub declared: bool,
    /// Why the tables couldn't be read, when they couldn't.
    pub problem: Option<String>,
    /// The workspace's resolver, when it has one.
    pub resolver: Option<String>,
    pub device: Option<Device>,
    pub identities: Vec<Identity>,
    pub owners: Vec<Owner>,
    /// The conduct profile a repo with an owner no table names falls under.
    pub unknown_owner: Option<String>,
    /// The identity rules as the table writes them, one map of fields per rule.
    pub rules: Vec<Map<String, Value>>,
    pub invariants: Vec<Invariant>,
    pub gh: Vec<gh::Config>,
    pub git: GitSetup,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Device {
    pub id: Option<String>,
    pub label: Option<String>,
    pub default_identity: Option<String>,
    pub known: bool,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Identity {
    pub id: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub class: String,
    pub accounts: Vec<Account>,
    /// How it pushes, as the table says: transport and credential route.
    pub push: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Account {
    pub login: String,
    pub host: String,
    /// Named in the default `gh` config, the one the workspace's route uses.
    pub signed_in: bool,
    /// `gh`'s active account for the host.
    pub active: bool,
    /// Where its token lives: `keychain`, `plain-file` or `none`. Never the token.
    pub token: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Owner {
    pub host: String,
    pub owner: String,
    pub class: String,
    pub profile: Option<String>,
    /// The identities of that class.
    pub identities: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Invariant {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct GitSetup {
    pub name: Option<String>,
    pub email: Option<String>,
    /// `personal`, `employer` or `unknown`, from the tables' markers.
    pub email_class: Option<String>,
    pub helpers: Vec<Helper>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Helper {
    /// The URL the helper is for, or `all`.
    pub scope: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub id: String,
    /// `high`, `warn` or `info`.
    pub severity: &'static str,
    pub title: String,
    pub detail: String,
    /// What to run, in your own terminal; Synapse doesn't run it (D146).
    pub fix: Option<String>,
}

struct Tables {
    devices: Value,
    owners: Value,
}

fn load(root: &Path) -> Result<Tables, String> {
    let read = |rel: &str| -> Result<Value, String> {
        let text = std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        serde_json::from_str(&text).map_err(|e| format!("{rel}: {e}"))
    };
    Ok(Tables {
        devices: read(DEVICES)?,
        owners: read(OWNERS)?,
    })
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::to_owned)
}

fn rows<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> {
    v.get(k).and_then(Value::as_array).into_iter().flatten()
}

fn strings(v: &Value, k: &str) -> Vec<String> {
    rows(v, k)
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

/// Reads the device's view: the workspace's tables, `gh`'s config files and git's global config.
pub fn overview(root: &Path, env: &Env) -> Overview {
    let gh = gh::configs(env);
    let git = git_setup(env);
    let resolver = root.join(RESOLVER).is_file().then(|| RESOLVER.to_owned());
    let tables = match load(root) {
        Ok(t) => t,
        Err(problem) => {
            let declared = !problem.contains("No such file") && !problem.contains("cannot find");
            return Overview {
                declared,
                problem: declared.then_some(problem),
                resolver,
                device: None,
                identities: vec![],
                owners: vec![],
                unknown_owner: None,
                rules: vec![],
                invariants: vec![],
                gh,
                git,
                findings: vec![],
            };
        }
    };
    let default_gh = gh.iter().find(|c| c.source == "default");
    let identities: Vec<Identity> = rows(&tables.devices, "identities")
        .filter_map(|i| {
            let push = i.get("push").map(|p| {
                [s(p, "transport"), s(p, "credential")]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ")
            });
            Some(Identity {
                id: s(i, "id")?,
                name: s(i, "name"),
                email: s(i, "email"),
                class: s(i, "class").unwrap_or_else(|| "unknown".into()),
                accounts: strings(i, "accounts")
                    .into_iter()
                    .map(|login| account(default_gh, "github.com", login))
                    .collect(),
                push,
            })
        })
        .collect();
    let owners = rows(&tables.owners, "owners")
        .filter_map(|o| {
            let class = s(o, "class")?;
            Some(Owner {
                host: s(o, "host")?,
                owner: s(o, "owner")?,
                identities: identities
                    .iter()
                    .filter(|i| i.class == class)
                    .map(|i| i.id.clone())
                    .collect(),
                class,
                profile: s(o, "profile"),
            })
        })
        .collect();
    let rules = rows(&tables.devices, "identity_rules")
        .filter_map(|r| r.as_object().cloned())
        .collect();
    let invariants = rows(&tables.devices, "invariants")
        .filter_map(|r| {
            Some(Invariant {
                id: s(r, "id")?,
                text: s(r, "text")?,
            })
        })
        .collect();
    let device = resolver
        .as_ref()
        .map(|_| device(root, env, &tables.devices));
    let mut git = git;
    git.email_class = git
        .email
        .as_deref()
        .map(|e| email_class(&tables.devices, e).to_owned());
    let mut o = Overview {
        declared: true,
        problem: None,
        resolver,
        device,
        identities,
        owners,
        unknown_owner: tables
            .owners
            .get("unknown_owner")
            .and_then(|u| s(u, "conduct")),
        rules,
        invariants,
        gh,
        git,
        findings: vec![],
    };
    o.findings = findings(&o);
    o
}

fn account(default_gh: Option<&gh::Config>, host: &str, login: String) -> Account {
    let h = default_gh.and_then(|c| c.hosts.iter().find(|h| h.host == host));
    let user = h.and_then(|h| {
        h.users
            .iter()
            .find(|u| u.login.eq_ignore_ascii_case(&login))
    });
    Account {
        signed_in: user.is_some(),
        active: h
            .and_then(|h| h.active.as_deref())
            .is_some_and(|a| a.eq_ignore_ascii_case(&login)),
        token: match user {
            Some(u) if u.plain_token => "plain-file",
            Some(_) => "keychain",
            None => "none",
        },
        host: host.to_owned(),
        login,
    }
}

fn email_class(devices: &Value, email: &str) -> &'static str {
    let email = email.to_ascii_lowercase();
    let domain = email.rsplit('@').next().unwrap_or("");
    let has = |section: &str, key: &str, want: &str| {
        devices
            .get(section)
            .map(|v| strings(v, key))
            .unwrap_or_default()
            .iter()
            .any(|x| x.eq_ignore_ascii_case(want))
    };
    for i in rows(devices, "identities") {
        if s(i, "email").is_some_and(|e| e.eq_ignore_ascii_case(&email)) {
            return if s(i, "class").as_deref() == Some("employer") {
                "employer"
            } else {
                "personal"
            };
        }
    }
    if has("personal_markers", "emails", &email) || has("personal_markers", "email_domains", domain)
    {
        "personal"
    } else if has("employer_allowlist", "email_domains", domain) {
        "employer"
    } else {
        "unknown"
    }
}

fn device(root: &Path, env: &Env, devices: &Value) -> Device {
    match run_resolver(root, env, &["device", "--json"]) {
        Ok((_, v)) => {
            let d = v.get("device").cloned().unwrap_or(Value::Null);
            let id = s(&d, "id");
            let default_identity = id.as_deref().and_then(|id| {
                rows(devices, "devices")
                    .find(|r| s(r, "id").as_deref() == Some(id))
                    .and_then(|r| s(r, "default_identity"))
            });
            Device {
                label: s(&d, "label"),
                known: v
                    .get("hostname_known")
                    .and_then(Value::as_bool)
                    .unwrap_or(id.is_some()),
                notice: s(&v, "notice"),
                id,
                default_identity,
            }
        }
        Err(e) => Device {
            id: None,
            label: None,
            default_identity: None,
            known: false,
            notice: Some(e),
        },
    }
}

fn findings(o: &Overview) -> Vec<Finding> {
    let mut out = Vec::new();
    let default_gh = o.gh.iter().find(|c| c.source == "default");
    if let Some(d) = &o.device
        && !d.known
    {
        out.push(Finding {
            id: "device-unknown".into(),
            severity: "warn",
            title: "This device isn't in the workspace's device table".into(),
            detail: d
                .notice
                .clone()
                .unwrap_or_else(|| "The rules can't pick a device default here.".into()),
            fix: None,
        });
    }
    let default_account = o
        .device
        .as_ref()
        .and_then(|d| d.default_identity.as_deref())
        .and_then(|id| o.identities.iter().find(|i| i.id == id))
        .and_then(|i| i.accounts.first());
    for i in &o.identities {
        for a in &i.accounts {
            if !a.signed_in {
                let owners: Vec<String> = o
                    .owners
                    .iter()
                    .filter(|w| w.host == a.host && w.identities.contains(&i.id))
                    .map(|w| format!("{}/{}", w.host, w.owner))
                    .collect();
                let switch_back = default_account
                    .filter(|d| d.login != a.login)
                    .map(|d| {
                        format!(
                            ", then gh auth switch --hostname {} --user {}",
                            d.host, d.login
                        )
                    })
                    .unwrap_or_default();
                out.push(Finding {
                    id: format!("not-signed-in:{}", a.login),
                    severity: "warn",
                    title: format!("{} isn't signed in to gh on this device", a.login),
                    detail: format!(
                        "The rules route {} repos to {} ({}). Until {} signs in here, those repos get no credential on this device.",
                        if owners.is_empty() { "no".to_owned() } else { owners.join(", ") },
                        i.id,
                        i.class,
                        a.login,
                    ),
                    fix: Some(format!("gh auth login --hostname {}{switch_back}", a.host)),
                });
            }
            if a.token == "plain-file" {
                out.push(Finding {
                    id: format!("plain-token:{}", a.login),
                    severity: "high",
                    title: format!("{}'s token sits in a plain file", a.login),
                    detail: "gh saved this token in its hosts.yml instead of the system keychain, where any program running as you can read it.".into(),
                    fix: Some(format!("gh auth logout --hostname {h} --user {u}, then gh auth login --hostname {h} (with the keychain available)", h = a.host, u = a.login)),
                });
            }
        }
    }
    if let (Some(d), Some(h)) = (
        default_account,
        default_gh.and_then(|c| c.hosts.iter().find(|h| h.host == "github.com")),
    ) && let Some(active) = &h.active
        && !active.eq_ignore_ascii_case(&d.login)
    {
        out.push(Finding {
            id: "active-not-default".into(),
            severity: "info",
            title: format!("gh's active account is {active}"),
            detail: format!("This device's default is {}. Tools that don't go through the workspace's route use the active account.", d.login),
            fix: Some(format!("gh auth switch --hostname github.com --user {}", d.login)),
        });
    }
    let github_accounts = o
        .identities
        .iter()
        .flat_map(|i| &i.accounts)
        .filter(|a| a.host == "github.com")
        .count();
    let helper = o
        .git
        .helpers
        .iter()
        .rev()
        .find(|h| h.scope == "https://github.com")
        .or_else(|| o.git.helpers.iter().rev().find(|h| h.scope == "all"));
    if github_accounts > 1
        && let Some(h) = helper
        && !h.command.contains("git-credential-ws")
    {
        let active = default_gh
            .and_then(|c| c.hosts.iter().find(|h| h.host == "github.com"))
            .and_then(|h| h.active.clone())
            .unwrap_or_else(|| "whichever account is active".into());
        out.push(Finding {
            id: "helper-not-routed".into(),
            severity: "warn",
            title: "git over HTTPS isn't routed by owner".into(),
            detail: format!(
                "git's global helper for github.com is `{}`, so a push from a terminal gets {active}'s token whatever the repo's owner. The workspace's route (git-credential-ws) picks the account from the owner.",
                h.command
            ),
            fix: None,
        });
    }
    if o.git.email_class.as_deref() == Some("unknown") {
        out.push(Finding {
            id: "git-email-unknown".into(),
            severity: "info",
            title: "git's global email belongs to no identity".into(),
            detail: "Commits in a repo no rule covers use it; the workspace's tables don't mark it personal or employer.".into(),
            fix: None,
        });
    }
    out
}

fn git_setup(env: &Env) -> GitSetup {
    let git = |args: &[&str]| -> Result<String, String> {
        let mut c = Command::new(&env.git);
        c.args(["config", "--global"]).args(args);
        if let Some(h) = &env.home {
            c.env("HOME", h);
        }
        match run(&mut c, GIT_LIMIT) {
            Ok((0, out, _)) => Ok(out),
            Ok((1, _, _)) => Ok(String::new()), // not set
            Ok((_, _, err)) => Err(err),
            Err(e) => Err(e),
        }
    };
    let mut g = GitSetup::default();
    match git(&["--get", "user.name"]) {
        Ok(v) => g.name = Some(v.trim().to_owned()).filter(|v| !v.is_empty()),
        Err(e) => {
            g.problem = Some(e);
            return g;
        }
    }
    g.email = git(&["--get", "user.email"])
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());
    let listed = git(&["--get-regexp", r"^credential\..*helper$"]).unwrap_or_default();
    g.helpers = helpers(&listed);
    g
}

/// git's helper list per scope, as git applies it: an empty value clears the ones before it.
pub fn helpers(listed: &str) -> Vec<Helper> {
    let mut by_scope: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in listed.lines() {
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        let Some(rest) = key.strip_prefix("credential.") else {
            continue;
        };
        let scope = rest
            .strip_suffix("helper")
            .map(|r| r.trim_end_matches('.'))
            .unwrap_or(rest);
        let scope = if scope.is_empty() { "all" } else { scope };
        let list = by_scope.entry(scope.to_owned()).or_default();
        if value.trim().is_empty() {
            list.clear();
        } else {
            list.push(value.trim().to_owned());
        }
    }
    by_scope
        .into_iter()
        .flat_map(|(scope, list)| {
            list.into_iter().map(move |command| Helper {
                scope: scope.clone(),
                command,
            })
        })
        .collect()
}

/// What an agent gets for a repo: the handoff hook's answer (D146). Never a token.
#[derive(Debug, Clone, Serialize)]
pub struct Resolution {
    pub repo: String,
    pub family: String,
    /// `ready`, `refused`, `undetermined` or `not-signed-in`.
    pub verdict: &'static str,
    pub reasons: Vec<String>,
    pub device: Option<String>,
    pub repo_class: Option<String>,
    /// The conduct profile the repo falls under.
    pub profile: Option<String>,
    pub rule: Option<String>,
    pub identity: Option<String>,
    pub account: Option<String>,
    pub host: Option<String>,
    pub author: Option<Author>,
    /// How the credential reaches git and gh, as the identity's table row declares it.
    pub credential: Option<String>,
    pub signed_in: bool,
    pub invariants_hit: Vec<String>,
    pub notice: Option<String>,
    /// Always "none": this version describes the connection and hands out nothing.
    pub grant: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Author {
    pub name: Option<String>,
    pub email: Option<String>,
}

impl Resolution {
    /// The CLI's exit code: 0 ready, 1 refused, 2 undetermined, 3 not signed in here.
    pub fn exit_code(&self) -> i32 {
        match self.verdict {
            "ready" => 0,
            "refused" => 1,
            "not-signed-in" => 3,
            _ => 2,
        }
    }
}

pub const FAMILIES: [&str; 6] = ["claude", "cursor", "codex", "human", "auto", "*"];

/// Asks the workspace's resolver which identity a repo gets, then joins the answer to that
/// identity's account and whether the account is signed in here. Fails closed: anything it
/// can't determine is `undetermined`, never a default.
pub fn resolve(root: &Path, repo: &str, family: &str, env: &Env) -> Resolution {
    let mut r = Resolution {
        repo: repo.to_owned(),
        family: family.to_owned(),
        verdict: "undetermined",
        reasons: vec![],
        device: None,
        repo_class: None,
        profile: None,
        rule: None,
        identity: None,
        account: None,
        host: None,
        author: None,
        credential: None,
        signed_in: false,
        invariants_hit: vec![],
        notice: None,
        grant: "none",
    };
    if repo.trim().is_empty() || repo.starts_with('-') || repo.contains(['\n', '\r', '\0']) {
        r.reasons.push("not a repo path or owner/name".into());
        return r;
    }
    if !FAMILIES.contains(&family) {
        r.reasons.push(format!(
            "unknown app family {family}: one of {}",
            FAMILIES.join(", ")
        ));
        return r;
    }
    let tables = match load(root) {
        Ok(t) => t,
        Err(e) => {
            r.reasons
                .push(format!("the workspace declares no identities ({e})"));
            return r;
        }
    };
    if !root.join(RESOLVER).is_file() {
        r.reasons
            .push(format!("the workspace has no resolver at {RESOLVER}"));
        return r;
    }
    let fam = if family == "*" { "auto" } else { family };
    // A path the caller can see is passed whole; anything else is a slug or URL.
    let target = std::env::current_dir()
        .ok()
        .map(|cwd| cwd.join(repo))
        .filter(|p| p.exists())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| repo.to_owned());
    let repo = target.as_str();
    let answer = match run_resolver(
        root,
        env,
        &["identity", "--repo", repo, "--family", fam, "--json"],
    ) {
        Ok((code, v)) if code == 0 || code == 1 => v,
        Ok((code, v)) => {
            r.reasons.push(format!(
                "the resolver couldn't decide (exit {code}){}",
                s(&v, "error").map(|e| format!(": {e}")).unwrap_or_default()
            ));
            return r;
        }
        Err(e) => {
            r.reasons.push(e);
            return r;
        }
    };
    r.device = s(&answer, "device");
    r.repo_class = s(&answer, "repo_class");
    r.rule = s(&answer, "rule");
    r.notice = s(&answer, "notice");
    r.invariants_hit = rows(&answer, "invariants_hit")
        .filter_map(|x| x.as_str().map(str::to_owned).or_else(|| s(x, "id")))
        .collect();
    // A slug names no host; the workspace's route reads it as GitHub's.
    let mut host = "github.com".to_owned();
    if let Ok((_, v)) = run_resolver(root, env, &["repo", repo, "--json"]) {
        r.profile = s(&v, "profile");
        if let Some(h) = rows(&v, "remotes").find_map(|x| s(x, "host")) {
            host = h;
        }
    }
    let expected = s(&answer, "expected");
    let allowed = strings(&answer, "allowed");
    if !r.invariants_hit.is_empty() {
        r.verdict = "refused";
        r.reasons
            .push(format!("a wall: {}", r.invariants_hit.join(", ")));
        return r;
    }
    match r.repo_class.as_deref() {
        Some("personal" | "employer" | "third-party") => {}
        other => {
            r.reasons.push(format!(
                "the repo's owner class is {}: no rule names its owner, so no identity is chosen",
                other.unwrap_or("missing")
            ));
            return r;
        }
    }
    let Some(id) = expected.filter(|e| allowed.is_empty() || allowed.contains(e)) else {
        r.reasons
            .push("the resolver chose no identity this repo allows".into());
        return r;
    };
    let Some(row) =
        rows(&tables.devices, "identities").find(|i| s(i, "id").as_deref() == Some(&id))
    else {
        r.reasons
            .push(format!("identity {id} isn't in the device table"));
        return r;
    };
    r.identity = Some(id);
    r.author = Some(Author {
        name: s(row, "name"),
        email: s(row, "email"),
    });
    r.credential = row.get("push").map(|p| {
        [s(p, "transport"), s(p, "credential")]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    });
    r.host = Some(host.clone());
    if host != "github.com" {
        r.reasons.push(format!(
            "sign-ins are read for github.com only so far, not {host}"
        ));
        return r;
    }
    let gh = gh::configs(env);
    let a = strings(row, "accounts")
        .into_iter()
        .next()
        .map(|login| account(gh.iter().find(|c| c.source == "default"), &host, login));
    let Some(a) = a else {
        r.reasons.push("the identity names no account".into());
        return r;
    };
    r.signed_in = a.signed_in;
    r.account = Some(a.login.clone());
    if a.signed_in {
        r.verdict = "ready";
    } else {
        r.verdict = "not-signed-in";
        r.reasons
            .push(format!("{} isn't signed in to gh on this device", a.login));
    }
    r
}

fn run_resolver(root: &Path, env: &Env, args: &[&str]) -> Result<(i32, Value), String> {
    let mut c = Command::new(&env.python);
    // A neutral folder, so a slug like `owner/name` is never read as a path inside the workspace.
    c.arg("-I")
        .arg(root.join(RESOLVER))
        .args(args)
        .current_dir(std::env::temp_dir());
    for k in [
        "PYTHONPATH",
        "PYTHONHOME",
        "PYTHONSTARTUP",
        "PYTHONINSPECT",
        "PYTHONUSERBASE",
    ] {
        c.env_remove(k);
    }
    let (code, out, err) = run(&mut c, RESOLVER_LIMIT)
        .map_err(|e| format!("the workspace's resolver didn't run: {e}"))?;
    let v: Value = serde_json::from_str(&out).map_err(|_| {
        let err = err.trim();
        format!(
            "the workspace's resolver gave no answer (exit {code}){}",
            if err.is_empty() {
                String::new()
            } else {
                format!(": {err}")
            }
        )
    })?;
    Ok((code, v))
}

/// Runs a command with a time limit: exit code, stdout, stderr.
pub(crate) fn run(cmd: &mut Command, limit: Duration) -> Result<(i32, String, String), String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Read both pipes on threads, so a chatty child can't fill one and stall.
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let out_t = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_string(&mut s);
        }
        s
    });
    let err_t = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_string(&mut s);
        }
        s
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(st) => break st,
            None if start.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("no answer within {} s", limit.as_secs()));
            }
            None => std::thread::sleep(Duration::from_millis(15)),
        }
    };
    let out = out_t.join().unwrap_or_default();
    let err = err_t.join().unwrap_or_default();
    Ok((status.code().unwrap_or(-1), out, err))
}

#[cfg(test)]
mod approvals_tests;
#[cfg(test)]
mod audit_tests;
#[cfg(all(test, unix))]
mod connect_tests;
#[cfg(all(test, unix))]
mod daemon_tests;
#[cfg(all(test, unix))]
mod doors_tests;
#[cfg(all(test, unix))]
mod gateway_tests;
#[cfg(test)]
mod hosted_tests;
#[cfg(all(test, unix))]
mod install_tests;
#[cfg(test)]
mod linear_app_tests;
#[cfg(test)]
mod linear_mirror_tests;
#[cfg(all(test, unix))]
mod lock_tests;
#[cfg(test)]
mod mcp_oauth_tests;
#[cfg(test)]
mod policy_tests;
#[cfg(all(test, unix))]
mod relay_tests;
#[cfg(test)]
mod screens_tests;
#[cfg(test)]
mod signin_tests;
#[cfg(test)]
mod surfaces_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vault_tests;
#[cfg(test)]
mod watch_tests;
#[cfg(test)]
mod workspaces_tests;
