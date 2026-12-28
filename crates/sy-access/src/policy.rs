//! The access policy (Stage 4, item 3): one TOML file of devices, identities, routes, walls and
//! limits, and the checks that run before it's saved. Model: [how it works](../../../docs/plan/access/03-how-it-works.md#the-policy-rules-you-write-once).
//!
//! The file holds no secret, only names. It lives in the app's data folder on each device, never
//! in git, since an employer identity's routes name the employer's org. Its shape is
//! `schemas/v1/policy.schema.json` (v1, frozen with item 3); serde here refuses any field that
//! schema doesn't name, so the two can't drift apart silently (a test checks them against each other).
//!
//! **Classes.** Every identity has a class. `personal` is the open class: a repo is personal
//! only when nothing else claims it. Any other class (`employer`, or one you add) takes over a
//! whole repo as soon as one of its remotes matches a route to that class. That's what stops a
//! personal remote, added to an employer repo, from carrying employer code out.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The only schema version this build reads.
pub const SCHEMA: u32 = 1;
/// The open class: a repo is in it only when no other class claims one of its remotes.
pub const OPEN_CLASS: &str = "personal";

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub schema: u32,
    pub fleet: Fleet,
    #[serde(default)]
    pub devices: Vec<Device>,
    #[serde(default)]
    pub identities: Vec<Identity>,
    #[serde(default)]
    pub routes: Vec<Route>,
    /// Walls are always enforced; listing them only makes the file say so. An unknown wall is an error.
    #[serde(default)]
    pub walls: Vec<Wall>,
    /// `default`, then per identity id; an identity's entry overrides the default field by field.
    #[serde(default)]
    pub thresholds: BTreeMap<String, Thresholds>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fleet {
    pub name: String,
    /// What an unmatched request gets. v1 has one answer.
    pub default: Unmatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unmatched {
    Deny,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub id: String,
    pub os: Os,
    /// How this device recognises itself when no device is named.
    #[serde(default)]
    pub hostnames: Vec<String>,
    /// The classes of identity that may be released here.
    pub classes: Vec<String>,
    pub role: Role,
    /// The identity for a request from outside any repo (for example `gh api user`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Os {
    Macos,
    Windows,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Admin,
    Member,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub id: String,
    pub provider: String,
    pub class: String,
    /// The login a sign-in must match (item 7 refuses any other).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sign_in: Vec<String>,
    /// The GitHub App's client id for the device flow (D112), so the app can start a sign-in
    /// (D210). Not a secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<Commit>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Commit {
    pub name: String,
    pub email: String,
}

/// Either a repo route (`match`) or a service route (`service`, optionally `where`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    #[serde(rename = "match", default, skip_serializing_if = "Option::is_none")]
    pub repos: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// `repo:<pattern>`: the service route applies inside repos matching the pattern.
    #[serde(rename = "where", default, skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
    #[serde(rename = "use")]
    pub identity: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    pub never: WallKind,
}

/// The two walls. Neither can be turned off or crossed, not even by `sy as`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WallKind {
    /// An identity is used only in a repo of its own class.
    CrossClass,
    /// An identity is released only on a device that allows its class.
    OffDevice,
}

impl WallKind {
    pub fn sentence(self) -> &'static str {
        match self {
            Self::CrossClass => "an identity is never used in a repo of another class",
            Self::OffDevice => {
                "an identity is never released on a device that doesn't allow its class"
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Thresholds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiry_warning_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_token_lifetime_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handouts_per_minute_alert: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refuse_scopes: Option<Vec<String>>,
    /// `always`, `never`, or a window such as `8h`. Checked for form and otherwise unused since
    /// D288 (being logged in to the computer is the check); kept so older policies still load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<String>,
    /// The calling surfaces allowed (`claude-code`, or one install such as `claude-desktop@work`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surfaces: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_writes: Option<McpWrites>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_deny: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum McpWrites {
    Allow,
    Ask,
    Deny,
}

impl Thresholds {
    /// `over` wins field by field.
    pub fn merged(&self, over: &Thresholds) -> Thresholds {
        Thresholds {
            expiry_warning_days: over.expiry_warning_days.or(self.expiry_warning_days),
            max_token_lifetime_days: over
                .max_token_lifetime_days
                .or(self.max_token_lifetime_days),
            handouts_per_minute_alert: over
                .handouts_per_minute_alert
                .or(self.handouts_per_minute_alert),
            refuse_scopes: over
                .refuse_scopes
                .clone()
                .or_else(|| self.refuse_scopes.clone()),
            presence: over.presence.clone().or_else(|| self.presence.clone()),
            surfaces: over.surfaces.clone().or_else(|| self.surfaces.clone()),
            mcp_writes: over.mcp_writes.or(self.mcp_writes),
            mcp_deny: over.mcp_deny.clone().or_else(|| self.mcp_deny.clone()),
        }
    }
}

/// A repo, normalised: host, owner and name, lowercase, no `.git`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct RepoRef {
    pub host: String,
    pub owner: String,
    pub name: String,
}

impl fmt::Display for RepoRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.host, self.owner, self.name)
    }
}

/// What a remote URL turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remote {
    Repo(RepoRef),
    /// A path on this machine (`/srv/x.git`, `../x`, `file://…`): it needs no credential.
    Local,
}

/// Reads a remote URL: `https://host/owner/name(.git)`, `ssh://[user@]host[:port]/owner/name`,
/// `git://…`, and scp-like `user@host:owner/name`. Anything else is an error, never a guess, so an
/// odd spelling can't slip a remote past classification.
pub fn parse_remote(url: &str) -> Result<Remote, String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("an empty remote".into());
    }
    if u.starts_with("file://") || u.starts_with('/') || u.starts_with("./") || u.starts_with("../")
        || u.starts_with('~')
        // A Windows drive path (C:\… or C:/…).
        || (u.len() > 2 && u.as_bytes()[1] == b':' && u.as_bytes()[0].is_ascii_alphabetic()
            && matches!(u.as_bytes()[2], b'\\' | b'/'))
    {
        return Ok(Remote::Local);
    }
    let (host, path) = if let Some((scheme, rest)) = u.split_once("://") {
        if !matches!(
            scheme,
            "https" | "http" | "ssh" | "git" | "git+ssh" | "ssh+git"
        ) {
            return Err(format!("{url}: an unknown scheme {scheme}"));
        }
        let (auth, path) = rest
            .split_once('/')
            .ok_or_else(|| format!("{url}: no path"))?;
        let hostport = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
        let host = hostport.split_once(':').map_or(hostport, |(h, _)| h);
        (host, path)
    } else if let Some((left, path)) = u.split_once(':') {
        // scp-like: [user@]host:owner/name
        if left.contains('/') {
            return Err(format!("{url}: not a URL git understands here"));
        }
        let host = left.rsplit_once('@').map_or(left, |(_, h)| h);
        (host, path)
    } else {
        return Err(format!("{url}: not a URL git understands here"));
    };
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let parts: Vec<&str> = path.split('/').collect();
    let ok = |s: &str| !s.is_empty() && s != "." && s != "..";
    // Hosts that nest groups (GitLab) are read as host/owner/name with the owner being the top group.
    if host.is_empty() || parts.len() < 2 || !parts.iter().all(|p| ok(p)) {
        return Err(format!("{url}: expected host/owner/name"));
    }
    Ok(Remote::Repo(RepoRef {
        host: host.to_ascii_lowercase(),
        owner: parts[0].to_ascii_lowercase(),
        name: parts[1..].join("/").to_ascii_lowercase(),
    }))
}

/// A repo pattern: `host/owner/name` (exact), `host/owner/*` or `host/*`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pattern {
    pub host: String,
    pub owner: Option<String>,
    pub name: Option<String>,
}

impl Pattern {
    pub fn parse(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.split('/').collect();
        let bad = || format!("{s}: a pattern is host/owner/name, host/owner/* or host/*");
        if s != s.to_ascii_lowercase() {
            return Err(format!("{s}: patterns are lowercase"));
        }
        let lit = |p: &str| !p.is_empty() && !p.contains('*');
        match parts.as_slice() {
            [h, "*"] if lit(h) => Ok(Self {
                host: (*h).into(),
                owner: None,
                name: None,
            }),
            [h, o, "*"] if lit(h) && lit(o) => Ok(Self {
                host: (*h).into(),
                owner: Some((*o).into()),
                name: None,
            }),
            [h, o, rest @ ..]
                if lit(h) && lit(o) && !rest.is_empty() && rest.iter().all(|p| lit(p)) =>
            {
                Ok(Self {
                    host: (*h).into(),
                    owner: Some((*o).into()),
                    name: Some(rest.join("/")),
                })
            }
            _ => Err(bad()),
        }
    }

    /// 3 exact repo, 2 owner, 1 host. The most specific match wins.
    pub fn specificity(&self) -> u8 {
        match (&self.owner, &self.name) {
            (Some(_), Some(_)) => 3,
            (Some(_), None) => 2,
            _ => 1,
        }
    }

    pub fn matches(&self, r: &RepoRef) -> bool {
        self.host == r.host
            && self.owner.as_ref().is_none_or(|o| *o == r.owner)
            && self.name.as_ref().is_none_or(|n| *n == r.name)
    }

    /// Every repo this pattern matches is also matched by `wider`.
    pub fn within(&self, wider: &Pattern) -> bool {
        self.host == wider.host
            && match (&wider.owner, &self.owner) {
                (None, _) => true,
                (Some(w), Some(o)) => {
                    w == o
                        && wider
                            .name
                            .as_ref()
                            .is_none_or(|n| self.name.as_ref() == Some(n))
                }
                (Some(_), None) => false,
            }
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.owner, &self.name) {
            (Some(o), Some(n)) => write!(f, "{}/{o}/{n}", self.host),
            (Some(o), None) => write!(f, "{}/{o}/*", self.host),
            _ => write!(f, "{}/*", self.host),
        }
    }
}

/// A service route's `where`, parsed. v1 has one form, `repo:<pattern>`.
pub fn parse_within(s: &str) -> Result<Pattern, String> {
    s.strip_prefix("repo:")
        .ok_or_else(|| format!("{s}: `where` is repo:<pattern>"))
        .and_then(Pattern::parse)
}

/// One problem the checker found. Errors stop a save; warnings are shown.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Problem {
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
    Error,
    Warning,
}

impl Policy {
    /// Reads the TOML. A field the schema doesn't name is an error, as is a wrong type.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn identity(&self, id: &str) -> Option<&Identity> {
        self.identities.iter().find(|i| i.id == id)
    }

    pub fn device(&self, id: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.id == id)
    }

    /// The device whose hostnames include `host` (case-insensitive).
    pub fn device_by_hostname(&self, host: &str) -> Option<&Device> {
        let h = host.to_ascii_lowercase();
        self.devices
            .iter()
            .find(|d| d.hostnames.iter().any(|n| n.to_ascii_lowercase() == h))
    }

    /// An identity's limits: `default`, then its own entry.
    pub fn thresholds_for(&self, identity: &str) -> Thresholds {
        let base = self.thresholds.get("default").cloned().unwrap_or_default();
        match self.thresholds.get(identity) {
            Some(own) => base.merged(own),
            None => base,
        }
    }

    /// Repo routes, parsed, with their index in the file.
    pub(crate) fn repo_routes(&self) -> Vec<(usize, Pattern, &str)> {
        self.routes
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let p = Pattern::parse(r.repos.as_deref()?).ok()?;
                Some((i, p, r.identity.as_str()))
            })
            .collect()
    }

    /// The checks that run before the policy is saved. Empty means good to save.
    pub fn check(&self) -> Vec<Problem> {
        let mut out = BTreeSet::new();
        let mut err = |m: String| {
            out.insert(Problem {
                severity: Severity::Error,
                message: m,
            });
        };
        let mut warns = BTreeSet::new();
        let mut warn = |m: String| {
            warns.insert(Problem {
                severity: Severity::Warning,
                message: m,
            });
        };

        if self.schema != SCHEMA {
            err(format!(
                "schema {} isn't one this build reads (it reads {SCHEMA})",
                self.schema
            ));
        }
        let slug = |s: &str| is_slug(s);
        // Ids: unique, and slugs.
        let mut seen = BTreeSet::new();
        for d in &self.devices {
            if !slug(&d.id) {
                err(format!(
                    "device {:?}: an id is lowercase letters, digits and dashes",
                    d.id
                ));
            }
            if !seen.insert(("device", d.id.as_str())) {
                err(format!("device {} is listed twice", d.id));
            }
            if d.classes.is_empty() {
                err(format!(
                    "device {} allows no class, so nothing can ever be released on it",
                    d.id
                ));
            }
            for c in &d.classes {
                if !slug(c) {
                    err(format!("device {}: class {c:?} isn't a slug", d.id));
                }
            }
        }
        for i in &self.identities {
            if !slug(&i.id) {
                err(format!(
                    "identity {:?}: an id is lowercase letters, digits and dashes",
                    i.id
                ));
            }
            if !seen.insert(("identity", i.id.as_str())) {
                err(format!("identity {} is listed twice", i.id));
            }
            if !slug(&i.class) {
                err(format!(
                    "identity {}: class {:?} isn't a slug",
                    i.id, i.class
                ));
            }
            if !self.devices.iter().any(|d| d.classes.contains(&i.class)) {
                warn(format!(
                    "identity {} ({}) can't be released anywhere: no device allows the {} class",
                    i.id, i.class, i.class
                ));
            }
        }
        // Hostnames point at one device each.
        let mut hosts: BTreeMap<String, &str> = BTreeMap::new();
        for d in &self.devices {
            for h in &d.hostnames {
                if let Some(other) = hosts.insert(h.to_ascii_lowercase(), &d.id)
                    && other != d.id
                {
                    err(format!(
                        "hostname {h} names two devices, {other} and {}",
                        d.id
                    ));
                }
            }
        }
        // Device defaults: a known identity, of a class the device allows.
        for d in &self.devices {
            if let Some(id) = &d.default {
                match self.identity(id) {
                    None => err(format!(
                        "device {}: default identity {id} isn't defined",
                        d.id
                    )),
                    Some(i) if !d.classes.contains(&i.class) => err(format!(
                        "device {}: its default {id} is {}, a class the device doesn't allow (wall: off-device)",
                        d.id, i.class
                    )),
                    _ => {}
                }
            }
        }
        // Routes: well formed, and no two equally specific for the same thing.
        let mut repo_keys: BTreeMap<Pattern, usize> = BTreeMap::new();
        let mut service_keys: BTreeMap<(String, Option<Pattern>), usize> = BTreeMap::new();
        for (n, r) in self.routes.iter().enumerate() {
            let at = format!("route {} (use {})", n + 1, r.identity);
            if self.identity(&r.identity).is_none() {
                err(format!("{at}: identity {} isn't defined", r.identity));
            }
            match (&r.repos, &r.service) {
                (Some(_), Some(_)) => {
                    err(format!("{at}: a route has `match` or `service`, not both"))
                }
                (None, None) => err(format!("{at}: a route needs `match` or `service`")),
                (Some(m), None) => {
                    if r.within.is_some() {
                        err(format!("{at}: `where` belongs to a service route"));
                    }
                    match Pattern::parse(m) {
                        Err(e) => err(format!("{at}: {e}")),
                        Ok(p) => {
                            if let Some(first) = repo_keys.insert(p.clone(), n) {
                                err(format!(
                                    "routes {} and {} both match {p}: two equally specific rules",
                                    first + 1,
                                    n + 1
                                ));
                            }
                        }
                    }
                }
                (None, Some(s)) => {
                    if !slug(s) {
                        err(format!("{at}: service {s:?} isn't a slug"));
                    }
                    let w = match r.within.as_deref().map(parse_within) {
                        Some(Err(e)) => {
                            err(format!("{at}: {e}"));
                            continue;
                        }
                        Some(Ok(p)) => Some(p),
                        None => None,
                    };
                    if let Some(first) = service_keys.insert((s.clone(), w.clone()), n) {
                        err(format!(
                            "routes {} and {} both route {s}{}: two equally specific rules",
                            first + 1,
                            n + 1,
                            w.map(|p| format!(" in {p}")).unwrap_or_default()
                        ));
                    }
                }
            }
        }
        // Wall conflicts the file states outright: a service route whose identity's class differs
        // from the class of the repos its `where` names would be refused on every request.
        let repos = self.repo_routes();
        for (n, r) in self.routes.iter().enumerate() {
            let (Some(s), Some(Ok(w)), Some(i)) = (
                &r.service,
                r.within.as_deref().map(parse_within),
                self.identity(&r.identity),
            ) else {
                continue;
            };
            // The route that classifies repos under `w`: the most specific one covering all of it.
            let cover = repos
                .iter()
                .filter(|(_, p, _)| w.within(p))
                .max_by_key(|(_, p, _)| p.specificity());
            if let Some((_, p, id)) = cover
                && let Some(c) = self.identity(id)
                && c.class != i.class
            {
                err(format!(
                    "route {} sends {s} in {w} to {} ({}), but {p} makes those repos {} (wall: cross-class)",
                    n + 1,
                    i.id,
                    i.class,
                    c.class
                ));
            }
        }
        // Identities nothing can reach.
        for i in &self.identities {
            let used = self.routes.iter().any(|r| r.identity == i.id)
                || self
                    .devices
                    .iter()
                    .any(|d| d.default.as_deref() == Some(&i.id));
            if !used {
                warn(format!(
                    "identity {} is unreachable: no route or device default uses it (only `sy as` could)",
                    i.id
                ));
            }
        }
        // Thresholds: keys and values.
        for (k, t) in &self.thresholds {
            if k != "default" && self.identity(k).is_none() {
                err(format!("thresholds.{k}: no identity {k}"));
            }
            if let Some(p) = &t.presence
                && presence_window(p).is_err()
            {
                err(format!(
                    "thresholds.{k}.presence: {p:?} is always, never, or a window such as 8h or 30m"
                ));
            }
            for s in t.surfaces.iter().flatten() {
                let ok = s
                    .split_once('@')
                    .map_or(slug(s), |(a, b)| slug(a) && slug(b));
                if !ok {
                    err(format!(
                        "thresholds.{k}.surfaces: {s:?} is a surface id, optionally @instance"
                    ));
                }
            }
        }
        out.extend(warns);
        out.into_iter().collect()
    }
}

/// The model's slug (common.schema.json): lowercase words of letters and digits, joined by single dashes.
pub fn is_slug(s: &str) -> bool {
    s.len() <= 64
        && s.split('-').all(|w| {
            !w.is_empty()
                && w.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// `always` (every request), `never`, or a window in minutes. Ok(None) is never.
pub fn presence_window(s: &str) -> Result<Option<u32>, String> {
    match s {
        "always" => Ok(Some(0)),
        "never" => Ok(None),
        _ => {
            let (n, unit) = s.split_at(s.len().saturating_sub(1));
            let n: u32 = n
                .parse()
                .map_err(|_| format!("{s:?} isn't a presence window"))?;
            match unit {
                "h" if n > 0 => Ok(Some(n * 60)),
                "m" if n > 0 => Ok(Some(n)),
                _ => Err(format!("{s:?} isn't a presence window")),
            }
        }
    }
}

/// A repo folder's remote URLs, read from its git config as text (no git process; SP1 measured
/// this well under A3's 50 ms). A worktree's or submodule's `.git` file is followed.
pub fn remotes_in(folder: &std::path::Path) -> Result<Vec<String>, String> {
    let mut dir = folder.to_path_buf();
    let gitdir = loop {
        let dot = dir.join(".git");
        if dot.is_dir() {
            break dot;
        }
        if dot.is_file() {
            let text =
                std::fs::read_to_string(&dot).map_err(|e| format!("{}: {e}", dot.display()))?;
            let rel = text
                .strip_prefix("gitdir:")
                .ok_or_else(|| format!("{}: not a gitdir file", dot.display()))?
                .trim();
            break dir.join(rel);
        }
        if !dir.pop() {
            return Ok(vec![]);
        }
    };
    let common = std::fs::read_to_string(gitdir.join("commondir"))
        .map(|c| gitdir.join(c.trim()))
        .unwrap_or(gitdir);
    let text = std::fs::read_to_string(common.join("config"))
        .map_err(|e| format!("{}: {e}", common.display()))?;
    let mut out = vec![];
    let mut in_remote = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_remote = l.starts_with("[remote ");
        } else if in_remote
            // `pushurl` too: a push goes there, so it must count toward the repo's class.
            && let Some(v) = l
                .strip_prefix("pushurl")
                .or_else(|| l.strip_prefix("url"))
                .map(str::trim_start)
                .and_then(|r| r.strip_prefix('='))
        {
            out.push(v.trim().trim_matches('"').to_owned());
        }
    }
    Ok(out)
}
