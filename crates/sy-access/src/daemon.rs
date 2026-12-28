//! The access process (Stage 4, item 4): `sy-access serve`. It is the only part of the app that
//! will ever hold a secret (D91), so it is its own small program, beside the tray service and
//! never inside it. This module is its protocol and its rules; [`transport`] is the socket.
//!
//! - **The channel:** one JSON-RPC 2.0 message per line, over a Unix socket in a folder only you
//!   can open (0700; the socket 0600). A line over [`MAX_LINE`] bytes, a field the method doesn't
//!   name, or a request before `hello` is refused. Windows waits for item 17; there the program
//!   says so and serves nothing.
//! - **Who's calling:** every connection must come from your own user, and from a program
//!   registered in `helpers.json` with its install path and SHA-256 (D110, until builds are
//!   signed and SP2's signature check replaces it). The registry, not the caller, sets the role.
//!   The Mac's rebuild may add the next build's hash to a program you registered (D202), never
//!   a new program.
//! - **Three roles:** a *helper* (git's helper, the `gh` shim, the relay) may ask for a decision;
//!   the *UI* (the app) may check the policy and test rules, and reads no secret; the *admin* CLI
//!   may do both, and only it may override with `as`.
//! - **D110:** until callers are checked by signature, only the open class (personal) is
//!   released. An employer identity is refused with that reason, whatever the policy says.
//! - **Fails closed:** a missing or broken policy, an unknown device, or anything unexpected
//!   refuses. A tool that can't reach the process at all gets a refusal too ([`crate::client`]).
//!
//! No credential is held or handed out yet: secure storage is item 6 and the doors item 8. A
//! release here names the identity, nothing more.

use crate::engine::{Decision, Outcome, Request, Target, decide_in};
use crate::policy::{OPEN_CLASS, Policy, Severity};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The protocol's version; `hello` must name it.
pub const API: u32 = 1;
/// The longest line read. Anything longer closes the connection.
pub const MAX_LINE: usize = 64 * 1024;

/// The longest a watching app's `approvals.list` waits for news: under the connection's idle
/// limit, so the connection stays open between watches.
pub const WATCH_MAX_S: u64 = 20;

/// The access process's folder: the policy, the registry of helpers, and the socket.
pub fn data_dir() -> Option<PathBuf> {
    Some(
        directories::ProjectDirs::from("design", "snds", "sy")?
            .data_local_dir()
            .join("access"),
    )
}

pub fn socket_path(data: &Path) -> PathBuf {
    data.join("run").join("access.sock")
}

pub fn policy_path(data: &Path) -> PathBuf {
    data.join("policy.toml")
}

pub fn helpers_path(data: &Path) -> PathBuf {
    data.join("helpers.json")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Helper,
    Ui,
    Admin,
}

impl Role {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "helper" => Some(Self::Helper),
            "ui" => Some(Self::Ui),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Helper => "helper",
            Self::Ui => "ui",
            Self::Admin => "admin",
        }
    }
}

/// One registered program (D110): its install path and the SHA-256 recorded when it was registered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registered {
    pub path: String,
    pub sha256: String,
    pub role: Role,
    /// The SHA-256 of the next build for this same path (D202): the Mac's rebuild records it,
    /// for a program you registered yourself, before the build is offered as an update. The
    /// program at `path` may match either hash, so the running build and the update both work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_sha256: Option<String>,
}

/// What [`Registry::carry_forward`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CarriedForward {
    /// The next build's hash is recorded for the registered program.
    Recorded(Registered),
    /// Nothing is registered at that path with that role, so nothing was carried: the first
    /// registration stays yours, from your own terminal.
    NotRegistered(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub helpers: Vec<Registered>,
}

impl Registry {
    pub fn load(data: &Path) -> Result<Self, String> {
        let p = helpers_path(data);
        match std::fs::read_to_string(&p) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }

    /// Records `exe` (resolved to its real path) with its current SHA-256, replacing an older entry.
    pub fn register(data: &Path, exe: &Path, role: Role) -> Result<Registered, String> {
        let path = std::fs::canonicalize(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
        let entry = Registered {
            path: path.display().to_string(),
            sha256: sha256_file(&path)?,
            role,
            next_sha256: None,
        };
        let mut reg = Self::load(data)?;
        reg.helpers.retain(|h| h.path != entry.path);
        reg.helpers.push(entry.clone());
        reg.save(data)?;
        Ok(entry)
    }

    /// Records the SHA-256 of `next` (a new build, not yet installed) as the next accepted hash
    /// for the program already registered at `installed` with `role` (D202). It never registers
    /// a program: with no such entry it changes nothing. The hash the entry keeps as current is
    /// the installed program's, only when that program already matches one the entry accepts;
    /// otherwise the recorded one stays. So at most two hashes are accepted, and neither is ever
    /// taken from a file that wasn't already trusted or isn't the new build.
    pub fn carry_forward(
        data: &Path,
        installed: &Path,
        next: &Path,
        role: Role,
    ) -> Result<CarriedForward, String> {
        let shown = match std::fs::canonicalize(installed) {
            Ok(p) => p,
            Err(_) if installed.is_absolute() => installed.to_path_buf(),
            Err(e) => return Err(format!("{}: {e}", installed.display())),
        }
        .display()
        .to_string();
        let next = std::fs::canonicalize(next).map_err(|e| format!("{}: {e}", next.display()))?;
        let next_sha = sha256_file(&next)?;
        let mut reg = Self::load(data)?;
        let Some(h) = reg
            .helpers
            .iter_mut()
            .find(|h| h.path == shown && h.role == role)
        else {
            return Ok(CarriedForward::NotRegistered(shown));
        };
        if let Ok(now) = sha256_file(Path::new(&shown))
            && h.next_sha256.as_deref() == Some(now.as_str())
        {
            h.sha256 = now;
        }
        h.next_sha256 = (next_sha != h.sha256).then_some(next_sha);
        let entry = h.clone();
        reg.save(data)?;
        Ok(CarriedForward::Recorded(entry))
    }

    fn save(&self, data: &Path) -> Result<(), String> {
        private_dir(data)?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(helpers_path(data), text + "\n").map_err(|e| e.to_string())
    }

    /// Whether the program at `exe` is registered but no longer the build that was: a rebuild
    /// changed it, so [`Self::role_of`] refuses it until a person registers it again. A program
    /// that was never registered, or can't be read, isn't "changed".
    pub fn changed(&self, exe: &Path) -> bool {
        let shown = exe.display().to_string();
        self.helpers.iter().any(|h| h.path == shown)
            && self
                .role_of(exe)
                .is_err_and(|e| e.ends_with("has changed since it was registered"))
    }

    /// The role of the program at `exe`, if it is registered and unchanged since.
    pub fn role_of(&self, exe: &Path) -> Result<Role, String> {
        let shown = exe.display().to_string();
        let Some(h) = self.helpers.iter().find(|h| h.path == shown) else {
            return Err(format!("{shown} isn't a registered helper"));
        };
        let now = cached_sha256(exe)?;
        if now != h.sha256 && h.next_sha256.as_deref() != Some(now.as_str()) {
            return Err(format!("{shown} has changed since it was registered"));
        }
        Ok(h.role)
    }
}

/// The SHA-256 of `p`, remembered while the file is provably the same one: same device, inode,
/// size, modification time and change time. Any write, rename over it or permission change moves
/// the change time, which no program can set back, so a replaced or edited program is hashed
/// again. Hashing a large program on every connection would cost more than A3's 50 ms.
pub fn cached_sha256(p: &Path) -> Result<String, String> {
    #[cfg(unix)]
    {
        use std::collections::HashMap;
        use std::os::unix::fs::MetadataExt;
        use std::sync::{Mutex, OnceLock};
        type Key = (u64, u64, u64, i64, i64, i64, i64);
        static CACHE: OnceLock<Mutex<HashMap<PathBuf, (Key, String)>>> = OnceLock::new();
        let key_of = |m: &std::fs::Metadata| -> Key {
            (
                m.dev(),
                m.ino(),
                m.size(),
                m.mtime(),
                m.mtime_nsec(),
                m.ctime(),
                m.ctime_nsec(),
            )
        };
        let before = std::fs::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let cache = CACHE.get_or_init(Mutex::default);
        if let Ok(c) = cache.lock()
            && let Some((k, sha)) = c.get(p)
            && *k == key_of(&before)
        {
            return Ok(sha.clone());
        }
        let sha = sha256_file(p)?;
        // Only remember it if nothing changed while it was read.
        let after = std::fs::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if key_of(&before) == key_of(&after)
            && let Ok(mut c) = cache.lock()
        {
            c.insert(p.to_path_buf(), (key_of(&after), sha.clone()));
        }
        Ok(sha)
    }
    #[cfg(not(unix))]
    {
        sha256_file(p)
    }
}

pub fn sha256_file(p: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(format!("{:x}", Sha256::digest(&bytes)))
}

/// The folder, created if needed, readable only by you.
pub fn private_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    Ok(())
}

/// What every connection shares: where the files are, and which device this is.
#[derive(Debug, Clone)]
pub struct Ctx {
    pub data: PathBuf,
    /// The policy's device id for this machine; None: worked out from the hostname per request.
    pub device: Option<String>,
    pub hostname: String,
    /// Until secure storage (item 6), where a released identity's token comes from: `gh`, asked
    /// at that moment for that account's token. Nothing is kept. Tests point it at a stand-in.
    pub gh: String,
    /// Tokens handed to the running process for identities `gh` can't serve (the MCP sign-in, or
    /// `sy-access token set`), kept in the vault (item 6) when the process has one.
    pub tokens: Tokens,
    /// Gateway calls waiting for a person's answer ("ask first").
    pub approvals: std::sync::Arc<crate::approvals::Approvals>,
    /// How a waiting call is shown: the Mac's dialog in the real process, nothing in tests.
    pub prompt: crate::gateway::Prompt,
}

/// The tokens the running process holds, by identity, and the vault that keeps them across
/// restarts (item 6).
pub type Tokens = std::sync::Arc<TokenStore>;

/// Tokens in memory, backed by the vault when there is one. With no vault (tests, or a platform
/// without secure storage yet) tokens live in memory only, as before item 6.
#[derive(Default)]
pub struct TokenStore {
    held: std::sync::Mutex<std::collections::BTreeMap<String, Held>>,
    /// Each held identity's class, so a renewed token is kept in the same one.
    class_of: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
    vault: Option<crate::vault::Vault>,
    /// The lock that follows the computer's (D289). None never locks.
    lock: Option<std::sync::Arc<crate::lock::Lock>>,
}

impl std::fmt::Debug for TokenStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TokenStore({:?})", self.vault)
    }
}

type HeldMap = std::collections::BTreeMap<String, Held>;

impl TokenStore {
    pub fn with_vault(vault: crate::vault::Vault) -> Self {
        Self {
            vault: Some(vault),
            ..Self::default()
        }
    }

    pub fn with_lock(mut self, lock: std::sync::Arc<crate::lock::Lock>) -> Self {
        self.lock = Some(lock);
        self
    }

    /// The lock on access, when this process has one.
    pub fn access_lock(&self) -> Option<&std::sync::Arc<crate::lock::Lock>> {
        self.lock.as_ref()
    }

    /// Whether nothing may be released right now (D289).
    pub fn locked(&self) -> bool {
        self.lock.as_ref().is_some_and(|l| l.locked())
    }

    pub fn vault(&self) -> Option<&crate::vault::Vault> {
        self.vault.as_ref()
    }

    /// The tokens in memory.
    pub fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, HeldMap>> {
        self.held.lock()
    }

    /// Puts `identity`'s kept token in memory if it isn't there: from the vault, in `class`.
    pub fn load(&self, identity: &str, class: &str) -> Result<(), String> {
        if self.held.lock().is_ok_and(|h| h.contains_key(identity)) {
            return Ok(());
        }
        let Some(v) = &self.vault else { return Ok(()) };
        if let Some(h) = v.get(identity, class)? {
            self.remember(identity, Some(class), h);
        }
        Ok(())
    }

    fn remember(&self, identity: &str, class: Option<&str>, held: Held) {
        if let Ok(mut m) = self.held.lock() {
            m.insert(identity.to_owned(), held);
        }
        if let (Some(c), Ok(mut m)) = (class, self.class_of.lock()) {
            m.insert(identity.to_owned(), c.to_owned());
        }
    }

    /// Holds `held` for `identity`, and keeps it in the vault when its class is known and there
    /// is a vault. Returns whether it was kept; an Err says why it wasn't (it is still held).
    pub fn keep(&self, identity: &str, class: Option<&str>, held: Held) -> Result<bool, String> {
        let kept = match (&self.vault, class) {
            (Some(v), Some(c)) => v.put(identity, c, &held).map(|()| true),
            _ => Ok(false),
        };
        self.remember(identity, class, held);
        kept
    }

    /// Drops `identity`'s token from memory and from the vault.
    pub fn forget(&self, identity: &str) -> Result<bool, String> {
        let mut any = self
            .held
            .lock()
            .map(|mut h| h.remove(identity).is_some())
            .unwrap_or(false);
        if let Ok(mut m) = self.class_of.lock() {
            m.remove(identity);
        }
        if let Some(v) = &self.vault {
            any |= v.remove(identity)?;
        }
        Ok(any)
    }

    /// The class `identity`'s token was held under, if known.
    fn class(&self, identity: &str) -> Option<String> {
        self.class_of.lock().ok()?.get(identity).cloned()
    }
}

/// One identity's token, and how to renew it when the MCP sign-in left a refresh token.
#[derive(Debug)]
pub struct Held {
    pub token: crate::signin::Secret,
    /// Unix seconds; None when unknown.
    pub expires_at: Option<i64>,
    pub renewal: Option<Renewal>,
}

#[derive(Debug)]
pub struct Renewal {
    pub refresh: crate::signin::Secret,
    pub token_endpoint: String,
    pub client_id: String,
    /// The MCP server the token is for (RFC 8707); empty for a GitHub App.
    pub resource: String,
    pub kind: RenewKind,
}

/// Which refresh a held token takes (D209).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenewKind {
    /// An MCP server's OAuth refresh, with `resource` (item 12).
    #[default]
    McpOAuth,
    /// A GitHub App's user token (D112): GitHub's own refresh, due in the last 15 minutes of
    /// the token's 8 hours.
    GitHubApp,
}

impl RenewKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::McpOAuth => "mcp-oauth",
            Self::GitHubApp => "github-app",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "mcp-oauth" => Some(Self::McpOAuth),
            "github-app" => Some(Self::GitHubApp),
            _ => None,
        }
    }
    /// Seconds before expiry when a renewal is due.
    pub fn ahead_s(self) -> i64 {
        match self {
            Self::McpOAuth => 60,
            Self::GitHubApp => crate::signin::REFRESH_AHEAD_S,
        }
    }
}

impl Held {
    pub fn from_grant(g: crate::mcp_oauth::Grant) -> Self {
        Self {
            token: g.access,
            expires_at: g.expires_at,
            renewal: g.refresh.map(|refresh| Renewal {
                refresh,
                token_endpoint: g.token_endpoint,
                client_id: g.client_id,
                resource: g.resource,
                kind: RenewKind::McpOAuth,
            }),
        }
    }

    /// A GitHub App sign-in's tokens (D112), renewed at GitHub's token endpoint `endpoint`.
    pub fn from_github(t: crate::signin::Tokens, endpoint: &str, client_id: &str) -> Self {
        Self {
            token: t.access,
            expires_at: t.expires_at,
            renewal: t.refresh.map(|refresh| Renewal {
                refresh,
                token_endpoint: endpoint.to_owned(),
                client_id: client_id.to_owned(),
                resource: String::new(),
                kind: RenewKind::GitHubApp,
            }),
        }
    }
}

/// GitHub's token endpoint under its web address (`https://github.com`).
pub const GITHUB_TOKEN_PATH: &str = "/login/oauth/access_token";

/// Renews a held token with its refresh token. The network call runs with the store unlocked.
pub fn renew_held(tokens: &Tokens, identity: &str) -> Option<crate::signin::Secret> {
    let (endpoint, client, resource, refresh, kind) = {
        let t = tokens.lock().ok()?;
        let r = t.get(identity)?.renewal.as_ref()?;
        (
            r.token_endpoint.clone(),
            r.client_id.clone(),
            r.resource.clone(),
            crate::signin::Secret::new(r.refresh.expose().as_bytes().to_vec()),
            r.kind,
        )
    };
    let held = match kind {
        RenewKind::McpOAuth => Held::from_grant(
            crate::mcp_oauth::refresh(&endpoint, &client, &resource, &refresh, now_s()).ok()?,
        ),
        RenewKind::GitHubApp => {
            let web = endpoint.strip_suffix(GITHUB_TOKEN_PATH)?;
            let ep = crate::signin::Endpoints {
                web: web.to_owned(),
                ..Default::default()
            };
            let t = crate::signin::refresh(&crate::signin::Https, &ep, &client, &refresh, now_s())
                .ok()?;
            Held::from_github(t, &endpoint, &client)
        }
    };
    let fresh = crate::signin::Secret::new(held.token.expose().as_bytes().to_vec());
    // The renewed token is kept where the old one was; if the vault refuses, it's still held.
    let class = tokens.class(identity);
    let _ = tokens.keep(identity, class.as_deref(), held);
    Some(fresh)
}

/// Shows nothing: for tests, and anywhere a dialog can't be shown.
pub fn no_prompt(
    _: std::sync::Arc<crate::approvals::Approvals>,
    _: u64,
    _: &crate::approvals::Request,
) {
}

/// One connection's state. The role comes from the caller check, never from the caller.
pub struct Session {
    pub role: Role,
    pub greeted: bool,
    /// The calling program's path, from the caller check, for the audit log.
    pub caller: String,
    /// Once `gateway.open` succeeds, the connection only relays MCP messages (item 12).
    pub gateway: Option<Box<crate::gateway::Session>>,
}

impl Session {
    pub fn new(role: Role) -> Self {
        Self {
            role,
            greeted: false,
            caller: String::new(),
            gateway: None,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Message {
    jsonrpc: String,
    /// Read from the raw message before this is parsed; named here so it isn't an unknown field.
    #[allow(dead_code)]
    id: Value,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hello {
    api: u32,
    client: String,
}

/// What a tool asks: the same shape the engine takes, minus the device, which the process
/// works out itself (a caller never names the device it runs on).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    target: AskTarget,
    #[serde(default)]
    remotes: Vec<String>,
    /// The folder the request comes from, when it's in a workspace this device knows.
    #[serde(default)]
    folder: Option<String>,
    #[serde(default)]
    surface: Option<String>,
    #[serde(default, rename = "as")]
    as_identity: Option<String>,
}

impl Ask {
    fn place(&self) -> Place {
        Place {
            remotes: self.remotes.clone(),
            folder: self.folder.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "kebab-case",
    tag = "kind",
    content = "value"
)]
enum AskTarget {
    Repo(String),
    Service(String),
    Default,
}

/// Where a request comes from: its repo's remotes, and its folder when that's in a workspace.
#[derive(Debug, Clone, Default)]
pub struct Place {
    pub remotes: Vec<String>,
    pub folder: Option<String>,
}

impl From<Vec<String>> for Place {
    fn from(remotes: Vec<String>) -> Self {
        Self {
            remotes,
            folder: None,
        }
    }
}

const PARSE: i64 = -32700;
const INVALID: i64 = -32600;
const NO_METHOD: i64 = -32601;
const BAD_PARAMS: i64 = -32602;
const NOT_GREETED: i64 = -32002;
const NOT_ALLOWED: i64 = -32003;

fn error(id: &Value, code: i64, message: impl Into<String>) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
        .to_string()
}

fn answer(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// Reads the policy and refuses to use one with errors: it fails closed rather than guess.
pub fn load_policy(data: &Path) -> Result<Policy, String> {
    let p = policy_path(data);
    let text =
        std::fs::read_to_string(&p).map_err(|e| format!("no policy at {}: {e}", p.display()))?;
    let policy = Policy::parse(&text)
        .map_err(|e| format!("{} doesn't read as a v1 policy: {e}", p.display()))?;
    let errors: Vec<String> = policy
        .check()
        .into_iter()
        .filter(|x| x.severity == Severity::Error)
        .map(|x| x.message)
        .collect();
    if !errors.is_empty() {
        return Err(format!(
            "the policy has {} error(s); `sy access check` names them",
            errors.len()
        ));
    }
    Ok(policy)
}

/// This machine's device id: the one the process was started with, or the policy's device whose
/// hostnames include this machine's (with or without `.local`).
fn device_of(ctx: &Ctx, policy: &Policy) -> Option<String> {
    if let Some(d) = &ctx.device {
        return Some(d.clone());
    }
    let h = ctx.hostname.to_ascii_lowercase();
    let bare = h.strip_suffix(".local").unwrap_or(&h).to_owned();
    [h.clone(), bare.clone(), format!("{bare}.local")]
        .iter()
        .find_map(|n| policy.device_by_hostname(n))
        .map(|d| d.id.clone())
}

fn refusal(reason: impl Into<String>, fix: impl Into<String>) -> Decision {
    Decision {
        outcome: Outcome::Refuse {
            reason: reason.into(),
            fix: fix.into(),
            wall: None,
        },
        steps: vec![],
    }
}

/// D110: until callers are checked by code signature, only the open class is released. Some(why)
/// when `identity` is held back for that.
pub fn d110(policy: &Policy, identity: &str) -> Option<String> {
    policy
        .identity(identity)
        .is_some_and(|i| i.class != OPEN_CLASS)
        .then(|| format!(
            "{identity} is not {OPEN_CLASS}, and until builds are signed only {OPEN_CLASS} identities are released (D110)"
        ))
}

/// One decision, with the process's own rules on top of the engine's (the device, D110).
pub fn ask(
    ctx: &Ctx,
    req_target: Target,
    place: Place,
    surface: Option<String>,
    as_identity: Option<String>,
) -> Decision {
    let policy = match load_policy(&ctx.data) {
        Ok(p) => p,
        Err(e) => return refusal(e, "fix the policy, then try again"),
    };
    let Some(device) = device_of(ctx, &policy) else {
        return refusal(
            format!(
                "no device in the policy has this machine's hostname ({})",
                ctx.hostname
            ),
            "add it to the device's hostnames, or start the process with --device",
        );
    };
    let workspace = match &place.folder {
        None => None,
        Some(f) => match crate::workspaces::class_of(&ctx.data, Path::new(f)) {
            Ok(c) => c,
            Err(e) => {
                return refusal(
                    format!("this device's workspaces can't be read ({e})"),
                    "open the app and set what each workspace is used for",
                );
            }
        },
    };
    let req = Request {
        target: req_target,
        remotes: place.remotes,
        device,
        surface,
        as_identity,
    };
    let mut d = decide_in(&policy, &req, workspace.as_deref());
    if let Some(reason) = d.released().and_then(|id| d110(&policy, id)) {
        d.steps.push(crate::engine::Step {
            step: "refuse",
            detail: reason.clone(),
        });
        d.outcome = Outcome::Refuse {
            reason,
            fix: "employer identities wait for signed builds and the signature check (SP2)".into(),
            wall: None,
        };
    }
    d
}

pub(crate) fn now_s() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

fn target_text(t: &Target) -> String {
    match t {
        Target::Repo(u) => u.clone(),
        Target::Service(x) => format!("service:{x}"),
        Target::Default => "default".into(),
    }
}

/// Writes one decision to the audit log (item 9). Ok(()) when it's recorded.
fn record(
    ctx: &Ctx,
    s: &Session,
    kind: &str,
    target: &Target,
    surface: Option<&str>,
    d: &Decision,
) -> Result<(), String> {
    let (granted, identity, why, wall, overridden) = match &d.outcome {
        Outcome::Release {
            identity,
            overridden,
            ..
        } => {
            let rule = d
                .steps
                .iter()
                .rev()
                .find(|x| x.step == "rule")
                .map(|x| x.detail.clone())
                .unwrap_or_default();
            (true, Some(identity.clone()), rule, None, *overridden)
        }
        Outcome::Refuse { reason, wall, .. } => (
            false,
            None,
            reason.clone(),
            wall.map(|w| {
                serde_json::to_value(w)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default()
            }),
            false,
        ),
    };
    crate::audit::append(
        &ctx.data,
        crate::audit::Decision {
            at: now_s(),
            kind: kind.into(),
            caller: s.caller.clone(),
            role: s.role.name().into(),
            surface: surface.map(str::to_owned),
            target: target_text(target),
            granted,
            identity,
            why,
            wall,
            overridden,
        },
    )
    .map(|_| ())
}

/// A caller refused at the door, before it could ask anything (item 9).
pub fn record_refused_caller(data: &Path, caller: &str, why: &str) {
    let _ = crate::audit::append(
        data,
        crate::audit::Decision {
            at: now_s(),
            kind: "connect".into(),
            caller: caller.into(),
            role: "none".into(),
            target: "-".into(),
            why: why.into(),
            ..Default::default()
        },
    );
}

/// A decision, and for a release, the identity's token (item 8). Until item 6 the token is read
/// from `gh` for that identity's own account at this moment, and nothing is kept; only GitHub
/// identities have one this way. The answer is the only place the token appears, and the
/// transport wipes it once written.
/// An identity's token, until secure storage (item 6): `gh`'s for a GitHub account, else one
/// handed to the running process. Err is (reason, fix).
pub fn token_for(
    ctx: &Ctx,
    identity: &crate::policy::Identity,
) -> Result<crate::signin::Secret, (String, String)> {
    if ctx.tokens.locked() {
        return Err(crate::lock::refusal());
    }
    // Item 6: a token kept in the vault comes back into memory first.
    let vault_error = ctx.tokens.load(&identity.id, &identity.class).err();
    let held = ctx.tokens.lock().ok().and_then(|t| {
        t.get(&identity.id).map(|h| {
            (
                crate::signin::Secret::new(h.token.expose().as_bytes().to_vec()),
                h.expires_at,
                h.renewal.is_some(),
                h.renewal.as_ref().map_or(60, |r| r.kind.ahead_s()),
            )
        })
    });
    if let Some((tok, expires, renewable, ahead)) = held {
        // About to expire: renew first, if the sign-in left a way to.
        if expires.is_some_and(|e| e <= now_s() + ahead) {
            if renewable && let Some(fresh) = renew_held(&ctx.tokens, &identity.id) {
                return Ok(fresh);
            }
            return Err((
                format!("{}'s token has expired", identity.id),
                format!("sy-access signin {} --mcp", identity.id),
            ));
        }
        return Ok(tok);
    }
    let (Some(account), "github") = (identity.account.as_deref(), identity.provider.as_str())
    else {
        if let Some(e) = vault_error {
            return Err((
                format!("{}'s kept token can't be opened: {e}", identity.id),
                "check `sy-access status`, then sign in again if the vault was reset".into(),
            ));
        }
        return Err((
            format!(
                "{} has no token here yet: sign in, and the access process keeps it",
                identity.id
            ),
            format!(
                "sy-access signin {} --mcp (a browser sign-in), or sy-access token set {} (reads a token from stdin)",
                identity.id, identity.id
            ),
        ));
    };
    let out = std::process::Command::new(&ctx.gh)
        .args([
            "auth",
            "token",
            "--hostname",
            "github.com",
            "--user",
            account,
        ])
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    let token = match out {
        Ok(o) if o.status.success() => crate::signin::Secret::new(o.stdout),
        _ => crate::signin::Secret::new(vec![]),
    };
    if token.is_empty() {
        return Err((
            format!(
                "gh holds no token for {account}, so {} can't be served",
                identity.id
            ),
            format!(
                "sign in: gh auth login --hostname github.com --git-protocol https --web (as {account})"
            ),
        ));
    }
    Ok(token)
}

fn credential(
    ctx: &Ctx,
    s: &Session,
    target: Target,
    place: Place,
    surface: Option<String>,
) -> Value {
    let d = ask(ctx, target.clone(), place, surface.clone(), None);
    let logged = record(ctx, s, "credential", &target, surface.as_deref(), &d);
    let refused = |reason: String, fix: &str| json!({"outcome": {"outcome": "refuse", "reason": reason, "fix": fix}});
    let Some(id) = d.released().map(str::to_owned) else {
        return serde_json::to_value(&d).unwrap_or(Value::Null);
    };
    // Nothing is handed out that the log didn't record.
    if let Err(e) = logged {
        return refused(
            format!("the audit log couldn't record this ({e})"),
            "check the access process's folder",
        );
    }
    release(ctx, &id)
}

/// The released identity's account and token, as `credential` answers.
fn release(ctx: &Ctx, id: &str) -> Value {
    let refused = |reason: String, fix: &str| json!({"outcome": {"outcome": "refuse", "reason": reason, "fix": fix}});
    let Ok(policy) = load_policy(&ctx.data) else {
        return refused("the policy changed while deciding".into(), "try again");
    };
    let Some(identity) = policy.identity(id) else {
        return refused(format!("{id} isn't defined"), "fix the policy");
    };
    let token = match token_for(ctx, identity) {
        Ok(t) => t,
        Err((reason, fix)) => return refused(reason, &fix),
    };
    let account = identity.account.clone().unwrap_or_default();
    json!({
        "outcome": {"outcome": "release", "identity": id},
        "username": account,
        "password": token.expose(),
    })
}

/// `credential.as` (`sy as <identity> -- <command>`, D211): the admin CLI uses a named identity
/// once. The rules still decide with the override: it never crosses a wall, and a walled identity
/// still serves only a repo its own class claims (D178). Only once they'd release it are you asked
/// to confirm you're here, every time, never from an open class. Then it is logged, then the token
/// goes to the CLI, which hands it to the one command.
fn credential_as(
    ctx: &Ctx,
    s: &Session,
    target: Target,
    place: Place,
    surface: Option<String>,
    as_identity: String,
) -> Value {
    let refused = |reason: String, fix: &str| json!({"outcome": {"outcome": "refuse", "reason": reason, "fix": fix}});
    let d = ask(
        ctx,
        target.clone(),
        place,
        surface.clone(),
        Some(as_identity),
    );
    let Some(id) = d.released().map(str::to_owned) else {
        let _ = record(ctx, s, "credential.as", &target, surface.as_deref(), &d);
        return serde_json::to_value(&d).unwrap_or(Value::Null);
    };
    let Some(vault) = ctx.tokens.vault() else {
        return refused(
            "an override needs you to confirm you're here (Touch ID or your password), and this access process has no secure storage to ask with".into(),
            "run it on a Mac whose access process keeps its tokens in the vault",
        );
    };
    if let Err(e) = vault.confirm_presence(&format!("use {id} once, for one command")) {
        return refused(
            format!("you didn't confirm you're here ({e}), so {id} wasn't used"),
            "run it again and confirm with Touch ID or your password",
        );
    }
    // Nothing is handed out that the log didn't record.
    if let Err(e) = record(ctx, s, "credential.as", &target, surface.as_deref(), &d) {
        return refused(
            format!("the audit log couldn't record this ({e})"),
            "check the access process's folder",
        );
    }
    release(ctx, &id)
}

/// `ssh.session`'s params: a helper names the request, as for `credential`; the admin CLI may
/// name the identity instead (for `sy-access ssh-key check`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SshSession {
    #[serde(default)]
    ask: Option<Ask>,
    #[serde(default)]
    identity: Option<String>,
}

/// `ssh.keep` keeps an identity's private key in the vault and its public key beside it;
/// `ssh.forget` removes both (D209). The key arrives in `params["private_key"]` and is wiped
/// from the params once copied.
fn ssh_keep(ctx: &Ctx, method: &str, params: &mut Value) -> Result<Value, String> {
    let identity = params["identity"]
        .as_str()
        .map(str::to_owned)
        .ok_or("identity is needed")?;
    let policy = load_policy(&ctx.data)?;
    let class = policy
        .identity(&identity)
        .map(|i| i.class.clone())
        .ok_or_else(|| format!("no identity {identity} in the policy"))?;
    let name = crate::ssh::vault_name(&identity);
    if method == "ssh.forget" {
        let kept = match ctx.tokens.vault() {
            Some(v) => v.remove(&name)?,
            None => false,
        };
        let p = crate::ssh::key_path(&ctx.data, &identity);
        let public = p.exists();
        if public {
            std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        return Ok(
            json!({"identity": identity, "private_removed": kept, "public_removed": public}),
        );
    }
    let public = params["public_key"]
        .as_str()
        .map(str::to_owned)
        .ok_or("public_key is needed")?;
    let private = match params.get_mut("private_key").map(Value::take) {
        Some(Value::String(mut t)) => {
            let s = crate::signin::Secret::new(t.as_bytes().to_vec());
            zeroize::Zeroize::zeroize(&mut t);
            Some(s)
        }
        _ => None,
    };
    if !crate::ssh::public_ok(&public) {
        return Err("public_key isn't an SSH public key".into());
    }
    if let Some(private) = private {
        crate::agent::Key::parse(private.expose(), &identity)?;
        let v = ctx.tokens.vault().ok_or(
            "this platform has no secure storage yet, so a private key can't be kept here; keep it in your SSH agent and import only its public key",
        )?;
        v.put(
            &name,
            &class,
            &Held {
                token: private,
                expires_at: None,
                renewal: None,
            },
        )?;
    }
    let kept = ctx
        .tokens
        .vault()
        .and_then(|v| v.get(&name, &class).ok().flatten())
        .is_some();
    let p = crate::ssh::write_public(&ctx.data, &identity, &public)?;
    Ok(json!({"identity": identity, "public_key": p.display().to_string(), "private_kept": kept}))
}

/// A request as it was decided: the target, where it came from, and the calling surface.
type Asked = (Target, Place, Option<String>);

/// `ssh.session`: decides like `credential` (logged as `ssh`). For a release whose identity's
/// private key is kept in the vault, it opens a session of the access process's own SSH agent
/// ([`crate::agent`]) for that one key, and answers with its socket. The key never leaves this
/// process: the agent only lists it and signs with it, deciding and logging each signature
/// again. A key in your own agent (D205) needs no session, so `agent` is null.
fn ssh_session(ctx: &Ctx, s: &Session, p: SshSession) -> Value {
    let refused = |reason: String, fix: &str| json!({"outcome": {"outcome": "refuse", "reason": reason, "fix": fix}});
    // What each signature asks again: the same request, decided and logged anew.
    let (id, again): (String, Option<Asked>) = match (p.ask, p.identity, s.role) {
        (Some(a), None, _) => {
            if a.as_identity.is_some() {
                return refused("only the admin CLI may override with `as`".into(), "");
            }
            let place = a.place();
            let target = match a.target {
                AskTarget::Repo(u) => Target::Repo(u),
                AskTarget::Service(x) => Target::Service(x),
                AskTarget::Default => Target::Default,
            };
            let d = ask(ctx, target.clone(), place.clone(), a.surface.clone(), None);
            let logged = record(ctx, s, "ssh", &target, a.surface.as_deref(), &d);
            let Some(id) = d.released().map(str::to_owned) else {
                return serde_json::to_value(&d).unwrap_or(Value::Null);
            };
            if let Err(e) = logged {
                return refused(
                    format!("the audit log couldn't record this ({e})"),
                    "check the access process's folder",
                );
            }
            (id, Some((target, place, a.surface)))
        }
        (None, Some(id), Role::Admin) => (id, None),
        (None, Some(_), _) => {
            return refused("only the admin CLI may name the identity".into(), "");
        }
        _ => {
            return refused(
                "name the request (ask) or, for the admin CLI, the identity".into(),
                "",
            );
        }
    };
    let Ok(policy) = load_policy(&ctx.data) else {
        return refused("the policy changed while deciding".into(), "try again");
    };
    let Some(identity) = policy.identity(&id) else {
        return refused(format!("{id} isn't defined"), "fix the policy");
    };
    // D110 holds here too: only the open class is served until callers are checked by signature.
    if identity.class != OPEN_CLASS {
        return refused(
            format!(
                "{id} is {}, and only {OPEN_CLASS} identities are served until builds are signed (D110)",
                identity.class
            ),
            "wait for signed builds",
        );
    }
    if ctx.tokens.locked() {
        let (why, fix) = crate::lock::refusal();
        return refused(why, &fix);
    }
    let name = crate::ssh::vault_name(&id);
    let kept = match ctx.tokens.vault() {
        Some(v) => match v.get(&name, &identity.class) {
            Ok(k) => k,
            Err(e) => {
                return refused(
                    format!("{id}'s kept SSH key can't be opened: {e}"),
                    "sy-access status",
                );
            }
        },
        None => None,
    };
    let Some(held) = kept else {
        return json!({"outcome": {"outcome": "release", "identity": id}, "agent": null});
    };
    let key = match crate::agent::Key::parse(held.token.expose(), &format!("{id} (sy-access)")) {
        Ok(k) => k,
        Err(e) => {
            return refused(
                format!("{id}'s kept SSH key: {e}"),
                "sy-access ssh-key generate",
            );
        }
    };
    let (sctx, caller, role, who) = (ctx.clone(), s.caller.clone(), s.role, id.clone());
    let allow: Box<dyn Fn() -> bool + Send + Sync> = Box::new(move || {
        if sctx.tokens.locked() {
            return false;
        }
        let mut sess = Session::new(role);
        sess.caller = caller.clone();
        match &again {
            Some((target, place, surface)) => {
                let d = ask(&sctx, target.clone(), place.clone(), surface.clone(), None);
                let logged = record(&sctx, &sess, "ssh-sign", target, surface.as_deref(), &d);
                logged.is_ok() && d.released() == Some(who.as_str())
            }
            // The admin CLI's check: the identity must still be one this device serves.
            None => load_policy(&sctx.data)
                .ok()
                .is_some_and(|p| p.identity(&who).is_some_and(|i| i.class == OPEN_CLASS)),
        }
    });
    match crate::agent::open_session(&ctx.data, key, allow) {
        Ok(sock) => json!({
            "outcome": {"outcome": "release", "identity": id},
            "agent": sock.display().to_string(),
            "for_s": crate::agent::SESSION_S,
        }),
        Err(e) => refused(e, "check the access process's folder"),
    }
}

/// Opens a gateway connection: the rules pick the identity for the service in this repo, the
/// token is found, and the connection turns into a relay. A refusal answers with why.
fn gateway_open(
    ctx: &Ctx,
    s: &mut Session,
    service: String,
    place: Place,
    surface: Option<String>,
) -> Value {
    let target = Target::Service(service.clone());
    let d = ask(ctx, target.clone(), place, surface.clone(), None);
    let logged = record(ctx, s, "gateway", &target, surface.as_deref(), &d);
    let refused = |reason: String, fix: &str| json!({"outcome": {"outcome": "refuse", "reason": reason, "fix": fix}});
    let Some(id) = d.released().map(str::to_owned) else {
        return serde_json::to_value(&d).unwrap_or(Value::Null);
    };
    if let Err(e) = logged {
        return refused(
            format!("the audit log couldn't record this ({e})"),
            "check the access process's folder",
        );
    }
    let Ok(policy) = load_policy(&ctx.data) else {
        return refused("the policy changed while deciding".into(), "try again");
    };
    let Some(identity) = policy.identity(&id) else {
        return refused(format!("{id} isn't defined"), "fix the policy");
    };
    let Some(url) = crate::gateway::endpoint(&ctx.data, &service) else {
        return refused(
            format!("no MCP server is known for {service}"),
            "name it in services.toml in the access process's folder",
        );
    };
    // Before the token: locked isn't signed out, so the app must not offer Reconnect.
    if ctx.tokens.locked() {
        let (why, fix) = crate::lock::refusal();
        return refused(why, &fix);
    }
    let token = match token_for(ctx, identity) {
        Ok(t) => {
            ctx.approvals.signed_in(&id);
            t
        }
        Err((reason, fix)) => {
            // A sign-in fixes this one: the app offers Reconnect, and the fix says so too.
            if identity.provider != "github" || identity.github_app.is_some() {
                ctx.approvals.need_signin(crate::approvals::SigninNeed {
                    identity: id.clone(),
                    service: service.clone(),
                    reason: reason.clone(),
                    since: now_s(),
                });
                return refused(
                    reason,
                    &format!("press Reconnect in the app, which opens the sign-in page; or: {fix}"),
                );
            }
            return refused(reason, &fix);
        }
    };
    let mut g =
        crate::gateway::Session::new(&service, &id, url, token, &policy.thresholds_for(&id));
    g.ask = Some(crate::gateway::Ask {
        approvals: ctx.approvals.clone(),
        prompt: ctx.prompt,
        wait: crate::approvals::WAIT,
    });
    let (tokens, who) = (ctx.tokens.clone(), id.clone());
    g.renew = Some(Box::new(move || renew_held(&tokens, &who)));
    let tokens = ctx.tokens.clone();
    g.locked = Some(Box::new(move || tokens.locked()));
    s.gateway = Some(Box::new(g));
    json!({"outcome": {"outcome": "release", "identity": id}, "service": service, "relay": true})
}

/// A tool call through the gateway, for the audit log.
pub fn record_tool(ctx: &Ctx, s: &Session, t: &crate::gateway::ToolDecision) {
    let Some(g) = &s.gateway else { return };
    let _ = crate::audit::append(
        &ctx.data,
        crate::audit::Decision {
            at: now_s(),
            kind: "tool".into(),
            caller: s.caller.clone(),
            role: s.role.name().into(),
            target: format!("{}:{}", g.service, t.tool),
            granted: t.allowed,
            identity: Some(g.identity.clone()),
            why: t.why.clone(),
            ..Default::default()
        },
    );
}

/// The mirror's app identity: the one Linear identity of class `app` in the policy.
pub fn linear_app_identity(policy: &Policy) -> Result<&crate::policy::Identity, String> {
    let apps: Vec<_> = policy
        .identities
        .iter()
        .filter(|i| i.provider == "linear" && i.class == "app")
        .collect();
    match apps.as_slice() {
        [one] => Ok(one),
        [] => Err(
            "the policy has no Linear app identity (provider = \"linear\", class = \"app\")".into(),
        ),
        _ => Err("the policy has more than one Linear app identity; keep one".into()),
    }
}

/// Whether the Linear app identity holds a token, and when it runs out (Unix seconds, or null
/// when Linear gave none). Only the record is read: the token itself stays where it is.
fn linear_signin(ctx: &Ctx, identity: &crate::policy::Identity) -> Value {
    let _ = ctx.tokens.load(&identity.id, &identity.class);
    let held = ctx
        .tokens
        .lock()
        .ok()
        .and_then(|t| t.get(&identity.id).map(|h| h.expires_at));
    match held {
        Some(expires_at) => json!({"signed_in": true, "expires_at": expires_at}),
        None => json!({"signed_in": false, "expires_at": null}),
    }
}

/// Runs one mirror call with the app identity's token, and records it in the audit log first.
pub fn linear_mirror(
    ctx: &Ctx,
    s: &Session,
    call: &crate::linear_mirror::Call,
    gql: &dyn crate::linear_mirror::GraphQl,
) -> Result<Value, String> {
    let policy = load_policy(&ctx.data)?;
    let identity = linear_app_identity(&policy)?;
    if *call == crate::linear_mirror::Call::SignIn {
        return Ok(linear_signin(ctx, identity));
    }
    let token = token_for(ctx, identity).map_err(|(why, fix)| format!("{why} ({fix})"))?;
    let team = crate::linear_mirror::TEAM.to_owned();
    // Nothing goes to Linear that the log didn't record.
    crate::audit::append(
        &ctx.data,
        crate::audit::Decision {
            at: now_s(),
            kind: "linear.mirror".into(),
            caller: s.caller.clone(),
            role: s.role.name().into(),
            target: format!("linear:{}:{}", team, call.name()),
            granted: true,
            identity: Some(identity.id.clone()),
            why: "Warpcore's mirror route".into(),
            ..Default::default()
        },
    )
    .map_err(|e| format!("the audit log couldn't record this ({e})"))?;
    // The token goes only to https (a `services.toml` entry can point at a test server, never plain http).
    let url = crate::gateway::endpoint(&ctx.data, "linear-graphql")
        .filter(|u| u.starts_with("https://"))
        .unwrap_or_else(|| crate::linear_mirror::GRAPHQL_URL.to_owned());
    crate::linear_mirror::run(gql, &url, &token, &team, call)
}

/// Handles one line. Returns the answer to write, or None for a notification (no `id`).
pub fn handle_line(ctx: &Ctx, s: &mut Session, line: &str) -> Option<String> {
    let raw: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(error(&Value::Null, PARSE, "not JSON")),
    };
    let id = raw.get("id").cloned().unwrap_or(Value::Null);
    if !(id.is_number() || id.is_string()) {
        // JSON-RPC notifications get no answer; this protocol has none, so they are ignored.
        return raw
            .get("id")
            .map(|_| error(&Value::Null, INVALID, "an id is a number or a string"));
    }
    let msg: Message = match serde_json::from_value(raw) {
        Ok(m) => m,
        Err(e) => return Some(error(&id, INVALID, e.to_string())),
    };
    if msg.jsonrpc != "2.0" {
        return Some(error(&id, INVALID, "jsonrpc must be \"2.0\""));
    }
    if msg.method != "hello" && !s.greeted {
        return Some(error(&id, NOT_GREETED, "say hello first"));
    }
    let params = if msg.params.is_null() {
        json!({})
    } else {
        msg.params
    };
    let allowed = |roles: &[Role]| roles.contains(&s.role);
    let out = match msg.method.as_str() {
        "hello" => {
            let h: Hello = match serde_json::from_value(params) {
                Ok(h) => h,
                Err(e) => return Some(error(&id, BAD_PARAMS, e.to_string())),
            };
            if h.api != API {
                return Some(error(
                    &id,
                    INVALID,
                    format!("this process speaks api {API}, not {}", h.api),
                ));
            }
            if h.client.is_empty() || h.client.len() > 64 {
                return Some(error(&id, BAD_PARAMS, "client is a short name"));
            }
            s.greeted = true;
            json!({"api": API, "role": s.role.name()})
        }
        "lock.get" | "lock.set" => {
            // Yours to choose, in the app or your terminal: a helper, which any agent runs, can't.
            if !allowed(&[Role::Ui, Role::Admin]) {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!("{} isn't for the {} role", msg.method, s.role.name()),
                ));
            }
            let Some(lock) = ctx.tokens.access_lock() else {
                return Some(error(&id, INVALID, "this access process has no lock"));
            };
            if msg.method == "lock.set" {
                let when: crate::lock::When = match serde_json::from_value(params["when"].clone()) {
                    Ok(w) => w,
                    Err(_) => {
                        return Some(error(&id, BAD_PARAMS, "when is sleep, screen or never"));
                    }
                };
                // Nothing changes that the log didn't record.
                let logged = crate::audit::append(
                    &ctx.data,
                    crate::audit::Decision {
                        at: now_s(),
                        kind: "lock.set".into(),
                        caller: s.caller.clone(),
                        role: s.role.name().into(),
                        target: params["when"].as_str().unwrap_or_default().into(),
                        granted: true,
                        why: "when access locks was changed".into(),
                        ..Default::default()
                    },
                );
                if let Err(e) = logged {
                    let why = format!("the audit log couldn't record this ({e})");
                    return Some(error(&id, INVALID, why));
                }
                if let Err(e) = lock.set(when) {
                    return Some(error(&id, INVALID, e));
                }
            }
            json!({"supported": lock.supported(), "when": lock.when()})
        }
        "status" => {
            if params != json!({}) {
                return Some(error(&id, BAD_PARAMS, "status takes no params"));
            }
            let policy = load_policy(&ctx.data);
            json!({
                "api": API,
                "policy": match &policy { Ok(_) => "loaded".to_owned(), Err(e) => e.clone() },
                "device": policy.ok().and_then(|p| device_of(ctx, &p)),
                "brokering": OPEN_CLASS,
                "storage": ctx.tokens.vault().map_or("memory only: this platform has no secure storage yet", |v| v.describe()),
                "kept_classes": ctx.tokens.vault().and_then(|v| v.classes().ok()).unwrap_or_default(),
            })
        }
        "decide" | "explain" => {
            let who: &[Role] = if msg.method == "decide" {
                &[Role::Helper, Role::Admin]
            } else {
                &[Role::Ui, Role::Admin]
            };
            if !allowed(who) {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!("{} isn't for the {} role", msg.method, s.role.name()),
                ));
            }
            let a: Ask = match serde_json::from_value(params) {
                Ok(a) => a,
                Err(e) => return Some(error(&id, BAD_PARAMS, e.to_string())),
            };
            if a.as_identity.is_some() && s.role != Role::Admin {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    "only the admin CLI may override with `as`",
                ));
            }
            if a.remotes.len() > 64 {
                return Some(error(&id, BAD_PARAMS, "at most 64 remotes"));
            }
            let place = a.place();
            let target = match a.target {
                AskTarget::Repo(u) => Target::Repo(u),
                AskTarget::Service(x) => Target::Service(x),
                AskTarget::Default => Target::Default,
            };
            let d = ask(ctx, target.clone(), place, a.surface.clone(), a.as_identity);
            // `explain` is a rule test from the UI, not a decision: only `decide` is recorded.
            if msg.method == "decide" {
                let _ = record(ctx, s, "decide", &target, a.surface.as_deref(), &d);
            }
            serde_json::to_value(d).unwrap_or(Value::Null)
        }
        "gateway.open" => {
            if s.role != Role::Helper {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!(
                        "gateway.open is only for helpers, not the {} role",
                        s.role.name()
                    ),
                ));
            }
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Open {
                service: String,
                #[serde(default)]
                remotes: Vec<String>,
                #[serde(default)]
                folder: Option<String>,
                #[serde(default)]
                surface: Option<String>,
            }
            let o: Open = match serde_json::from_value(params) {
                Ok(o) => o,
                Err(e) => return Some(error(&id, BAD_PARAMS, e.to_string())),
            };
            if o.remotes.len() > 64 {
                return Some(error(&id, BAD_PARAMS, "at most 64 remotes"));
            }
            let place = Place {
                remotes: o.remotes,
                folder: o.folder,
            };
            gateway_open(ctx, s, o.service, place, o.surface)
        }
        "token.set" | "token.clear" => {
            if s.role != Role::Admin {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!("{} is only for the admin CLI", msg.method),
                ));
            }
            let Some(identity) = params["identity"].as_str().map(str::to_owned) else {
                return Some(error(&id, BAD_PARAMS, "identity is needed"));
            };
            if msg.method == "token.clear" {
                match ctx.tokens.forget(&identity) {
                    Ok(_) => json!({"cleared": identity}),
                    Err(e) => {
                        return Some(error(&id, INVALID, format!("cleared from memory, but {e}")));
                    }
                }
            } else {
                let mut params = params;
                let mut secret = |k: &str| match params.get_mut(k).map(Value::take) {
                    Some(Value::String(mut t)) => {
                        let s = crate::signin::Secret::new(t.as_bytes().to_vec());
                        zeroize::Zeroize::zeroize(&mut t);
                        Some(s)
                    }
                    _ => None,
                };
                let Some(token) = secret("token") else {
                    return Some(error(&id, BAD_PARAMS, "token is needed"));
                };
                let refresh = secret("refresh");
                let text = |k: &str| params[k].as_str().map(str::to_owned);
                let kind = match params["renew_kind"].as_str() {
                    None => RenewKind::McpOAuth,
                    Some(k) => match RenewKind::parse(k) {
                        Some(k) => k,
                        None => {
                            return Some(error(&id, BAD_PARAMS, "renew_kind isn't known"));
                        }
                    },
                };
                // A GitHub App's refresh names no resource.
                let resource =
                    text("resource").or_else(|| (kind == RenewKind::GitHubApp).then(String::new));
                let renewal = match (refresh, text("token_endpoint"), text("client_id"), resource) {
                    (Some(refresh), Some(token_endpoint), Some(client_id), Some(resource)) => {
                        if !crate::mcp_oauth::safe_url(&token_endpoint) {
                            return Some(error(&id, BAD_PARAMS, "token_endpoint must be https"));
                        }
                        if kind == RenewKind::GitHubApp
                            && !token_endpoint.ends_with(GITHUB_TOKEN_PATH)
                        {
                            return Some(error(
                                &id,
                                BAD_PARAMS,
                                "a GitHub App's token_endpoint ends in /login/oauth/access_token",
                            ));
                        }
                        Some(Renewal {
                            refresh,
                            token_endpoint,
                            client_id,
                            resource,
                            kind,
                        })
                    }
                    (None, None, None, _) => None,
                    _ => {
                        return Some(error(
                            &id,
                            BAD_PARAMS,
                            "a refresh token needs token_endpoint, client_id and resource",
                        ));
                    }
                };
                let renews = renewal.is_some();
                ctx.approvals.signed_in(&identity);
                // The policy names the identity's class, and so which vault file keeps it. An
                // identity the policy doesn't name is held in memory only.
                let class = load_policy(&ctx.data)
                    .ok()
                    .and_then(|p| p.identity(&identity).map(|i| i.class.clone()));
                let kept = ctx.tokens.keep(
                    &identity,
                    class.as_deref(),
                    Held {
                        token,
                        expires_at: params["expires_at"].as_i64(),
                        renewal,
                    },
                );
                let (until, why) = match kept {
                    Ok(true) => ("you clear it", None),
                    Ok(false) if class.is_none() => (
                        "this process stops",
                        Some("the policy doesn't name this identity".to_owned()),
                    ),
                    Ok(false) => (
                        "this process stops",
                        Some("this platform has no secure storage yet".to_owned()),
                    ),
                    Err(e) => ("this process stops", Some(e)),
                };
                json!({"held": identity, "until": until, "renews": renews, "not_kept": why})
            }
        }
        "approvals.list" | "approvals.answer" => {
            if !allowed(&[Role::Ui, Role::Admin]) {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!("{} isn't for the {} role", msg.method, s.role.name()),
                ));
            }
            if msg.method == "approvals.list" {
                // `{}` answers now. `{"after": v, "wait_s": s}` is the app watching: it answers
                // when the list moves on from version `v`, or after `s` seconds with nothing new.
                let after = params.get("after").map(Value::as_u64);
                let (version, waiting) = match after {
                    None => ctx.approvals.snapshot(),
                    Some(None) => {
                        return Some(error(&id, BAD_PARAMS, "after is the list's version"));
                    }
                    Some(Some(v)) => {
                        let s = params["wait_s"].as_u64().unwrap_or(0).min(WATCH_MAX_S);
                        ctx.approvals.watch(v, Duration::from_secs(s))
                    }
                };
                // Sign-ins done since (in the app or a terminal) come off the list here.
                let mut signins = ctx.approvals.signins();
                signins.retain(|n| {
                    // A token held and not run out means a sign-in happened since.
                    let held = ctx.tokens.lock().is_ok_and(|t| {
                        t.get(&n.identity)
                            .is_some_and(|h| h.expires_at.is_none_or(|e| e > now_s()))
                    });
                    if held {
                        ctx.approvals.signed_in(&n.identity);
                    }
                    !held
                });
                json!({"waiting": waiting, "version": version, "signins": signins})
            } else {
                let (Some(n), Some(allow)) = (params["n"].as_u64(), params["allow"].as_bool())
                else {
                    return Some(error(&id, BAD_PARAMS, "n and allow are needed"));
                };
                let by = if s.role == Role::Ui {
                    "in the app"
                } else {
                    "with sy-access"
                };
                json!({"answered": ctx.approvals.answer(n, allow, by)})
            }
        }
        "credential" => {
            if s.role != Role::Helper {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!(
                        "credential is only for helpers, not the {} role",
                        s.role.name()
                    ),
                ));
            }
            let a: Ask = match serde_json::from_value(params) {
                Ok(a) => a,
                Err(e) => return Some(error(&id, BAD_PARAMS, e.to_string())),
            };
            if a.as_identity.is_some() {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    "only the admin CLI may override with `as`",
                ));
            }
            if a.remotes.len() > 64 {
                return Some(error(&id, BAD_PARAMS, "at most 64 remotes"));
            }
            let place = a.place();
            let target = match a.target {
                AskTarget::Repo(u) => Target::Repo(u),
                AskTarget::Service(x) => Target::Service(x),
                AskTarget::Default => Target::Default,
            };
            credential(ctx, s, target, place, a.surface)
        }
        "credential.as" => {
            if s.role != Role::Admin {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!(
                        "credential.as is only for the admin CLI, not the {} role",
                        s.role.name()
                    ),
                ));
            }
            let a: Ask = match serde_json::from_value(params) {
                Ok(a) => a,
                Err(e) => return Some(error(&id, BAD_PARAMS, e.to_string())),
            };
            let place = a.place();
            let Some(as_identity) = a.as_identity else {
                return Some(error(
                    &id,
                    BAD_PARAMS,
                    "credential.as names the identity to use in `as`",
                ));
            };
            if a.remotes.len() > 64 {
                return Some(error(&id, BAD_PARAMS, "at most 64 remotes"));
            }
            let target = match a.target {
                AskTarget::Repo(u) => Target::Repo(u),
                AskTarget::Service(x) => Target::Service(x),
                AskTarget::Default => Target::Default,
            };
            credential_as(ctx, s, target, place, a.surface, as_identity)
        }
        "identities.state" | "identity.connect" | "identity.forget" => {
            // The app's Identities screen (D210): the `ui` role, never a helper. No token or key
            // is ever in an answer.
            if !allowed(&[Role::Ui, Role::Admin]) {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!("{} isn't for the {} role", msg.method, s.role.name()),
                ));
            }
            let policy = match load_policy(&ctx.data) {
                Ok(p) => p,
                Err(e) => return Some(error(&id, INVALID, e)),
            };
            if msg.method == "identities.state" {
                json!({"identities": policy.identities.iter().map(|i| crate::connect::view(&ctx.data, &ctx.tokens, i)).collect::<Vec<_>>()})
            } else {
                let Some(name) = params["identity"].as_str() else {
                    return Some(error(&id, BAD_PARAMS, "identity is needed"));
                };
                let Some(identity) = policy.identity(name).cloned() else {
                    return Some(error(
                        &id,
                        BAD_PARAMS,
                        format!("no identity {name} in the policy"),
                    ));
                };
                let what = if msg.method == "identity.connect" {
                    let limits = policy.thresholds_for(name);
                    let a = crate::connect::start(
                        &ctx.data,
                        &ctx.tokens,
                        &identity,
                        limits,
                        crate::signin::Https,
                        crate::signin::Endpoints::default(),
                        now_s(),
                    );
                    Ok(a.json())
                } else {
                    crate::connect::forget(&ctx.data, &ctx.tokens, name)
                };
                let _ = crate::audit::append(
                    &ctx.data,
                    crate::audit::Decision {
                        at: now_s(),
                        kind: msg.method.clone(),
                        caller: s.caller.clone(),
                        role: s.role.name().into(),
                        target: name.into(),
                        granted: what.is_ok(),
                        identity: Some(name.into()),
                        why: what.as_ref().err().cloned().unwrap_or_default(),
                        ..Default::default()
                    },
                );
                match what {
                    Ok(v) => v,
                    Err(e) => return Some(error(&id, INVALID, e)),
                }
            }
        }
        "ssh.keep" | "ssh.forget" => {
            if s.role != Role::Admin {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!("{} is only for the admin CLI", msg.method),
                ));
            }
            let mut params = params;
            match ssh_keep(ctx, &msg.method, &mut params) {
                Ok(v) => v,
                Err(e) => return Some(error(&id, INVALID, e)),
            }
        }
        "ssh.session" => {
            if !allowed(&[Role::Helper, Role::Admin]) {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!("ssh.session isn't for the {} role", s.role.name()),
                ));
            }
            let p: SshSession = match serde_json::from_value(params) {
                Ok(p) => p,
                Err(e) => return Some(error(&id, BAD_PARAMS, e.to_string())),
            };
            ssh_session(ctx, s, p)
        }
        "policy.check" => {
            if !allowed(&[Role::Ui, Role::Admin]) {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!("policy.check isn't for the {} role", s.role.name()),
                ));
            }
            if params != json!({}) {
                return Some(error(&id, BAD_PARAMS, "policy.check takes no params"));
            }
            let p = policy_path(&ctx.data);
            match std::fs::read_to_string(&p)
                .map_err(|e| e.to_string())
                .and_then(|t| Policy::parse(&t))
            {
                Ok(policy) => json!({"read": true, "problems": policy.check()}),
                Err(e) => json!({"read": false, "error": e}),
            }
        }
        "linear.mirror" => {
            // Warpcore's Linear mirror (L8.12): five named calls with the Linear app token, which
            // never leaves this process. Only the registered `sy` asks, for `sy linear-mirror`.
            if s.role != Role::Helper {
                return Some(error(
                    &id,
                    NOT_ALLOWED,
                    format!(
                        "linear.mirror is only for helpers, not the {} role",
                        s.role.name()
                    ),
                ));
            }
            let Some(name) = params["call"].as_str() else {
                return Some(error(&id, BAD_PARAMS, "call is needed"));
            };
            let call = match crate::linear_mirror::Call::parse(name, &params["params"]) {
                Ok(c) => c,
                Err(e) => return Some(error(&id, BAD_PARAMS, e)),
            };
            match linear_mirror(ctx, s, &call, &crate::linear_mirror::Https) {
                Ok(v) => v,
                Err(e) => return Some(error(&id, NOT_ALLOWED, e)),
            }
        }
        other => return Some(error(&id, NO_METHOD, format!("no method {other}"))),
    };
    Some(answer(&id, out))
}

/// Reads one line of at most `max` bytes. Ok(None): the connection closed. Err: too long or broken.
pub fn read_line_limited(
    r: &mut impl std::io::BufRead,
    max: usize,
) -> Result<Option<String>, String> {
    let mut buf = Vec::new();
    loop {
        // A signal (a child process exiting, say) can interrupt a read; it isn't a failure, so
        // read again, as std's own line reader does.
        let chunk = match r.fill_buf() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        };
        if chunk.is_empty() {
            return if buf.is_empty() {
                Ok(None)
            } else {
                Err("the connection closed mid-line".into())
            };
        }
        let (take, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        // Room for the line ending (\r\n); the content itself is checked below.
        if buf.len() + take > max + 2 {
            return Err(format!("a line over {max} bytes"));
        }
        buf.extend_from_slice(&chunk[..take]);
        r.consume(take);
        if done {
            buf.pop();
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
            if buf.len() > max {
                return Err(format!("a line over {max} bytes"));
            }
            return String::from_utf8(buf)
                .map(Some)
                .map_err(|_| "a line that isn't UTF-8".into());
        }
    }
}

#[cfg(unix)]
pub mod transport {
    //! The socket (Mac and Linux). Each connection is checked before anything is read: your own
    //! user, then a registered program (D110). A refused connection gets one error line, so the
    //! tool can say why, and is closed.
    use super::*;
    use std::io::{BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// Connections served at once; more are refused rather than queued.
    pub const MAX_CONNECTIONS: usize = 32;
    /// A connection that sends nothing for this long is closed.
    pub const IDLE: Duration = Duration::from_secs(30);

    /// The caller's user id and process id, from the socket itself.
    fn peer(stream: &UnixStream) -> Option<(u32, i32)> {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            let c =
                nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
                    .ok()?;
            Some((c.uid(), c.pid()))
        }
        #[cfg(target_os = "macos")]
        {
            let (uid, _) = nix::unistd::getpeereid(stream).ok()?;
            let pid = nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::LocalPeerPid)
                .ok()?;
            Some((uid.as_raw(), pid))
        }
        #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos")))]
        {
            let _ = stream;
            None
        }
    }

    /// The executable a process runs. On Linux, from /proc; on the Mac, from `ps`, which prints
    /// the full path (a stopgap: SP2's audit-token signature check replaces this whole step).
    pub fn exe_of(pid: i32) -> Option<PathBuf> {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            // A binary replaced since it started reads as "… (deleted)" and won't match.
            std::fs::read_link(format!("/proc/{pid}/exe")).ok()
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        {
            let out = std::process::Command::new("ps")
                .args(["-o", "comm=", "-p", &pid.to_string()])
                .output()
                .ok()?;
            let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            (out.status.success() && p.starts_with('/')).then(|| PathBuf::from(p))
        }
    }

    /// Who may connect: Ok(role), or the sentence the caller gets before the connection closes.
    /// Ok((role, program)), or (why, the program when known): the audit log records both.
    pub fn check_caller(
        data: &Path,
        stream: &UnixStream,
    ) -> Result<(Role, String), (String, String)> {
        let me = nix::unistd::Uid::current().as_raw();
        let Some((uid, pid)) = peer(stream) else {
            return Err(("the caller can't be identified".into(), String::new()));
        };
        if uid != me {
            return Err((
                "only your own user may connect".into(),
                format!("uid {uid}"),
            ));
        }
        let Some(exe) = exe_of(pid) else {
            return Err((
                "the caller's program can't be found".into(),
                format!("pid {pid}"),
            ));
        };
        let shown = exe.display().to_string();
        match Registry::load(data).and_then(|r| r.role_of(&exe)) {
            Ok(role) => Ok((role, shown)),
            Err(e) => Err((e, shown)),
        }
    }

    pub struct Server {
        pub path: PathBuf,
    }

    fn serve(ctx: Arc<Ctx>, role: Role, caller: String, stream: UnixStream) {
        let _ = stream.set_read_timeout(Some(IDLE));
        let Ok(mut write) = stream.try_clone() else {
            return;
        };
        let mut read = BufReader::new(stream);
        let mut session = Session::new(role);
        session.caller = caller;
        loop {
            let line = match read_line_limited(&mut read, MAX_LINE) {
                Ok(Some(l)) => l,
                Ok(None) => return,
                Err(e) => {
                    let _ = writeln!(write, "{}", super::error(&Value::Null, super::INVALID, e));
                    return; // a long or broken line ends the connection
                }
            };
            if line.trim().is_empty() {
                continue;
            }
            // A gateway connection (item 12) only relays, and may sit idle as long as the app does.
            if session.gateway.is_some() {
                let _ = read.get_ref().set_read_timeout(None);
                let (out, tool) = match session.gateway.as_deref_mut() {
                    Some(g) => crate::gateway::relay(g, &line),
                    None => (vec![], None),
                };
                if let Some(t) = &tool {
                    record_tool(&ctx, &session, t);
                }
                for o in out {
                    if writeln!(write, "{o}").and_then(|()| write.flush()).is_err() {
                        return;
                    }
                }
                continue;
            }
            if let Some(mut a) = handle_line(&ctx, &mut session, &line) {
                let sent = writeln!(write, "{a}").and_then(|()| write.flush());
                // An answer may carry a token (`credential`): wiped once written.
                zeroize::Zeroize::zeroize(&mut a);
                if sent.is_err() {
                    return;
                }
            }
        }
    }

    pub fn start(ctx: Ctx) -> Result<Server, String> {
        let path = socket_path(&ctx.data);
        private_dir(&ctx.data)?;
        let dir = path.parent().ok_or("no folder for the socket")?;
        private_dir(dir)?;
        // Another copy already serving? Then this one stops, rather than taking its socket.
        if UnixStream::connect(&path).is_ok() {
            return Err(format!(
                "the access process is already running ({})",
                path.display()
            ));
        }
        let _ = std::fs::remove_file(&path); // a socket left by a copy that crashed
        let listener = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
        let ctx = Arc::new(ctx);
        let open = Arc::new(AtomicUsize::new(0));
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let refuse = |stream: &mut UnixStream, why: &str| {
                    let _ = writeln!(
                        stream,
                        "{}",
                        super::error(&Value::Null, super::NOT_ALLOWED, why)
                    );
                };
                if open.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                    refuse(&mut stream, "too many connections; try again");
                    continue;
                }
                let (role, caller) = match check_caller(&ctx.data, &stream) {
                    Ok(r) => r,
                    Err((why, caller)) => {
                        record_refused_caller(&ctx.data, &caller, &why);
                        refuse(&mut stream, &why);
                        continue;
                    }
                };
                open.fetch_add(1, Ordering::SeqCst);
                let (ctx, open) = (ctx.clone(), open.clone());
                std::thread::spawn(move || {
                    serve(ctx, role, caller, stream);
                    open.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Ok(Server { path })
    }
}
