//! Connect, reconnect and remove an identity from the app (Stage 4 item 10, D210).
//!
//! The app's window asks its shell, and the shell asks the access process as its `ui` role (the
//! caller check knows the app by path and hash, D199). The access process runs the sign-in
//! itself, so no token ever reaches the app:
//!
//! - **GitHub** (an identity with `github_app` in the policy): the device flow. The access process
//!   starts it and answers with the code to type and the page to type it at. It waits for you in
//!   the background, then checks the token belongs to the identity's account and is within its
//!   limits (S11), and keeps it with its refresh token (D209).
//! - **An MCP server** (a service `services.toml` names): the browser sign-in. The access process
//!   opens your browser itself and waits for it on the loopback address, then checks the
//!   workspace and keeps the tokens.
//! - **Reconnect** is the same sign-in again. The old token stays until a new one passes.
//! - **Remove** forgets this device's token and SSH key for the identity. It changes no rule:
//!   the policy is still edited as text.
//!
//! One sign-in per identity runs at a time; [`state`] says where each one is.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Value, json};

use crate::daemon::{Held, Tokens};
use crate::policy::{Identity, Thresholds};

/// Where one identity's sign-in is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attempt {
    /// Type `code` at `page` (GitHub's device flow), before `expires_at`.
    Code {
        code: String,
        page: String,
        expires_at: i64,
    },
    /// Finish signing in in the browser the access process opened at `url`.
    Browser {
        url: String,
    },
    /// Signed in and kept.
    Done {
        account: String,
    },
    Failed {
        reason: String,
    },
}

impl Attempt {
    pub fn json(&self) -> Value {
        match self {
            Self::Code {
                code,
                page,
                expires_at,
            } => json!({"state": "code", "code": code, "page": page, "expires_at": expires_at}),
            Self::Browser { url } => json!({"state": "browser", "url": url}),
            Self::Done { account } => json!({"state": "done", "account": account}),
            Self::Failed { reason } => json!({"state": "failed", "reason": reason}),
        }
    }
    fn waiting(&self) -> bool {
        matches!(self, Self::Code { .. } | Self::Browser { .. })
    }
}

type Attempts = Mutex<BTreeMap<(String, String), Attempt>>;

fn attempts() -> &'static Attempts {
    static A: OnceLock<Attempts> = OnceLock::new();
    A.get_or_init(Attempts::default)
}

fn key(data: &Path, id: &str) -> (String, String) {
    (data.display().to_string(), id.to_owned())
}

fn set(data: &Path, id: &str, a: Attempt) {
    if let Ok(mut m) = attempts().lock() {
        m.insert(key(data, id), a);
    }
}

/// Where `id`'s sign-in is, if one started since the access process did.
pub fn state(data: &Path, id: &str) -> Option<Attempt> {
    attempts().lock().ok()?.get(&key(data, id)).cloned()
}

/// How an identity can be connected from the app, or why not.
pub fn way(data: &Path, identity: &Identity) -> Result<&'static str, String> {
    if identity.provider == "github" {
        return match identity.github_app {
            Some(_) => Ok("github-app"),
            None => Err(format!(
                "name its GitHub App in the policy (github_app = \"<client id>\" under {}), or sign in from your terminal with sy-access signin {} --from-gh",
                identity.id, identity.id
            )),
        };
    }
    match crate::gateway::endpoint(data, &identity.provider) {
        Some(_) => Ok("browser"),
        None => Err(format!(
            "no MCP server is known for {}; name it in services.toml",
            identity.provider
        )),
    }
}

/// Starts a sign-in for `identity`, answering at once with where it stands. GitHub's endpoints
/// and HTTP client are passed in, so a test can stand in for GitHub.
pub fn start<H: crate::signin::Http + Send + Sync + 'static>(
    data: &Path,
    tokens: &Tokens,
    identity: &Identity,
    limits: Thresholds,
    http: H,
    ep: crate::signin::Endpoints,
    now: i64,
) -> Attempt {
    if state(data, &identity.id).is_some_and(|a| a.waiting()) {
        return state(data, &identity.id).unwrap_or(Attempt::Failed {
            reason: "a sign-in is already running".into(),
        });
    }
    let a = match way(data, identity) {
        Ok("github-app") => github(data, tokens, identity, limits, http, ep, now),
        Ok(_) => browser(data, tokens, identity, now),
        Err(reason) => Attempt::Failed { reason },
    };
    set(data, &identity.id, a.clone());
    a
}

fn github<H: crate::signin::Http + Send + Sync + 'static>(
    data: &Path,
    tokens: &Tokens,
    identity: &Identity,
    limits: Thresholds,
    http: H,
    ep: crate::signin::Endpoints,
    now: i64,
) -> Attempt {
    let client = identity.github_app.clone().unwrap_or_default();
    let dc = match crate::signin::start_device(&http, &ep, &client, now) {
        Ok(dc) => dc,
        Err(reason) => return Attempt::Failed { reason },
    };
    let shown = Attempt::Code {
        code: dc.user_code.clone(),
        page: dc.verification_uri.clone(),
        expires_at: dc.expires_at,
    };
    let (data, tokens, identity) = (data.to_path_buf(), Arc::clone(tokens), identity.clone());
    std::thread::spawn(move || {
        let clock = crate::daemon::now_s;
        let sleep = |s: u64| std::thread::sleep(std::time::Duration::from_secs(s));
        let end = match crate::signin::poll_device(&http, &ep, &client, &dc, &clock, &sleep) {
            Err(reason) => Attempt::Failed { reason },
            Ok(t) => match crate::signin::verify(&http, &ep, &identity, &limits, &t, clock()) {
                Err(reason) => Attempt::Failed {
                    reason: format!("refused: {reason}"),
                },
                Ok(v) => {
                    let endpoint = format!("{}{}", ep.web, crate::daemon::GITHUB_TOKEN_PATH);
                    let held = Held::from_github(t, &endpoint, &client);
                    match tokens.keep(&identity.id, Some(&identity.class), held) {
                        Ok(_) => Attempt::Done { account: v.login },
                        Err(e) => Attempt::Failed {
                            reason: format!(
                                "signed in as {}, but it couldn't be kept: {e}",
                                v.login
                            ),
                        },
                    }
                }
            },
        };
        set(&data, &identity.id, end);
    });
    shown
}

fn browser(data: &Path, tokens: &Tokens, identity: &Identity, now: i64) -> Attempt {
    use crate::mcp_oauth;
    let Some(url) = crate::gateway::endpoint(data, &identity.provider) else {
        return Attempt::Failed {
            reason: format!("no MCP server is known for {}", identity.provider),
        };
    };
    let pending = match mcp_oauth::discover(&url).and_then(|s| mcp_oauth::begin(&s)) {
        Ok(p) => p,
        Err(reason) => return Attempt::Failed { reason },
    };
    let shown = Attempt::Browser {
        url: pending.url.clone(),
    };
    mcp_oauth::open_browser(&pending.url);
    let (data, tokens, identity) = (data.to_path_buf(), Arc::clone(tokens), identity.clone());
    std::thread::spawn(move || {
        let end = match mcp_oauth::finish(pending, mcp_oauth::WAIT, now) {
            Err(reason) => Attempt::Failed { reason },
            Ok(grant) => match mcp_oauth::check_owner(&url, &identity, &grant.access) {
                Err(reason) => Attempt::Failed {
                    reason: format!("refused: {reason}"),
                },
                Ok(owner) => {
                    let account = owner.unwrap_or_else(|| identity.id.clone());
                    match tokens.keep(&identity.id, Some(&identity.class), Held::from_grant(grant))
                    {
                        Ok(_) => Attempt::Done { account },
                        Err(e) => Attempt::Failed {
                            reason: format!("signed in, but it couldn't be kept: {e}"),
                        },
                    }
                }
            },
        };
        set(&data, &identity.id, end);
    });
    shown
}

/// Forgets this device's token and SSH key for `id`. Returns what was there.
pub fn forget(data: &Path, tokens: &Tokens, id: &str) -> Result<Value, String> {
    let token = tokens.forget(id)?;
    let ssh = match tokens.vault() {
        Some(v) => v.remove(&crate::ssh::vault_name(id), std::time::Instant::now())?,
        None => false,
    };
    let public = crate::ssh::key_path(data, id);
    let had_public = public.exists();
    if had_public {
        std::fs::remove_file(&public).map_err(|e| format!("{}: {e}", public.display()))?;
    }
    if let Ok(mut m) = attempts().lock() {
        m.remove(&key(data, id));
    }
    Ok(json!({"identity": id, "token": token, "ssh_key": ssh || had_public}))
}

/// What the app shows per identity: whether a token and an SSH key are here, never their values.
/// A class that needs presence isn't opened for this; its token shows as `locked`.
pub fn view(data: &Path, tokens: &Tokens, identity: &Identity) -> Value {
    let now = std::time::Instant::now();
    let held = tokens.lock().ok().and_then(|t| {
        t.get(&identity.id)
            .map(|h| (h.expires_at, h.renewal.is_some()))
    });
    let open = tokens
        .vault()
        .is_none_or(|v| v.is_open(&identity.class, now));
    let kept = if open {
        tokens
            .vault()
            .and_then(|v| v.get(&identity.id, &identity.class, now).ok().flatten())
            .map(|h| (h.expires_at, h.renewal.is_some()))
    } else {
        None
    };
    let (token, (expires_at, renews)) = match (kept, held) {
        (Some(k), _) => ("kept", k),
        (None, Some(h)) => ("held", h),
        (None, None) if !open => ("locked", (None, false)),
        _ => ("none", (None, false)),
    };
    let ssh_kept = open
        && tokens.vault().is_some_and(|v| {
            v.get(&crate::ssh::vault_name(&identity.id), &identity.class, now)
                .ok()
                .flatten()
                .is_some()
        });
    let ssh = if ssh_kept {
        "kept"
    } else if crate::ssh::key_path(data, &identity.id).is_file() {
        "agent"
    } else {
        "none"
    };
    let (way, why_not) = match way(data, identity) {
        Ok(w) => (Some(w), None),
        Err(e) => (None, Some(e)),
    };
    json!({
        "id": identity.id,
        "token": token,
        "expires_at": expires_at,
        "renews": renews,
        "ssh": ssh,
        "connect_by": way,
        "cannot_connect": why_not,
        "attempt": state(data, &identity.id).map(|a| a.json()),
    })
}
