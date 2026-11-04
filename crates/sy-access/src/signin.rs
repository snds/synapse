//! Sign-in and tokens (Stage 4, item 7). GitHub first: the device flow through a GitHub App you
//! register (D112), a token imported from `gh`, or one pasted in. Every way in ends at the same
//! gate, [`verify`]:
//!
//! - **Identity pinning (S11, K5):** the token must belong to the identity's own account. A
//!   sign-in to any other account is refused, whatever the browser happened to be signed in as.
//! - **Limits:** a token with a scope the policy refuses (`refuse_scopes`), or that lives longer
//!   than `max_token_lifetime_days` (or never expires while a limit is set), is refused.
//! - **Lifecycle:** [`refresh_due`] says when to refresh (GitHub App tokens last 8 hours), and
//!   Watch flags expiry at least 7 days ahead.
//!
//! A token is a [`Secret`]: it can't be printed, logged or serialized, and its bytes are wiped
//! when it's dropped. Nothing here stores one; secure storage is item 6, so until then a sign-in
//! is checked and then let go.

use crate::policy::{Identity, Thresholds};
use serde_json::Value;
use std::fmt;
use zeroize::Zeroize;

/// A token. No `Debug` contents, no `Display`, no `Serialize`; wiped on drop.
pub struct Secret(Vec<u8>);

impl Secret {
    pub fn new(mut bytes: Vec<u8>) -> Self {
        // Trailing whitespace from a pipe or a paste isn't part of a token.
        while bytes.last().is_some_and(u8::is_ascii_whitespace) {
            bytes.pop();
        }
        Self(bytes)
    }
    /// The token, for the one HTTP header that needs it.
    pub fn expose(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("")
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// Where GitHub answers. Config, not code, so a GitHub Enterprise host (or a test's stand-in)
/// is a different value, never a different build.
#[derive(Debug, Clone)]
pub struct Endpoints {
    /// `https://github.com`: the device and token endpoints.
    pub web: String,
    /// `https://api.github.com`: `/user`.
    pub api: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            web: "https://github.com".into(),
            api: "https://api.github.com".into(),
        }
    }
}

/// One HTTP answer: status, headers (names lowercased) and body.
#[derive(Debug, Clone)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// The two requests sign-in makes. Tests answer them by hand.
pub trait Http {
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, String>;
    fn get_bearer(&self, url: &str, token: &Secret) -> Result<Answer, String>;
}

/// HTTPS through `ureq`, checking certificates against the operating system's trust store (so a
/// company's own certificate authority works on a work Mac). Errors never include a token.
pub struct Https;

fn answer_of(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Answer, String> {
    let mut r = r.map_err(|e| format!("couldn't reach GitHub ({e})"))?;
    let status = r.status().as_u16();
    let headers = r
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_ascii_lowercase(),
                v.to_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    let body = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    Ok(Answer {
        status,
        headers,
        body,
    })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .user_agent("sy-access")
        .build()
        .into()
}

impl Http for Https {
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, String> {
        answer_of(
            agent()
                .post(url)
                .header("Accept", "application/json")
                .send_form(form.iter().copied()),
        )
    }
    fn get_bearer(&self, url: &str, token: &Secret) -> Result<Answer, String> {
        let mut auth = format!("Bearer {}", token.expose());
        let r = agent()
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .header("Authorization", &auth)
            .call();
        auth.zeroize();
        answer_of(r)
    }
}

/// What the device flow shows you: a code to type at a page.
#[derive(Debug)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    /// Seconds between polls; GitHub raises it with `slow_down`.
    pub interval: u64,
    /// Seconds since 1970 when the code stops working.
    pub expires_at: i64,
    device_code: Secret,
}

/// Tokens from a sign-in or a refresh. Times are seconds since 1970.
#[derive(Debug)]
pub struct Tokens {
    pub access: Secret,
    pub expires_at: Option<i64>,
    pub refresh: Option<Secret>,
    pub refresh_expires_at: Option<i64>,
}

fn json(a: &Answer) -> Result<Value, String> {
    serde_json::from_str(&a.body)
        .map_err(|_| format!("GitHub answered {} with something unreadable", a.status))
}

/// Starts the device flow for the GitHub App with this client id (D112).
pub fn start_device(
    http: &dyn Http,
    ep: &Endpoints,
    client_id: &str,
    now: i64,
) -> Result<DeviceCode, String> {
    let a = http.post_form(
        &format!("{}/login/device/code", ep.web),
        &[("client_id", client_id)],
    )?;
    let v = json(&a)?;
    if let Some(e) = v["error"].as_str() {
        return Err(format!("GitHub refused to start a sign-in: {e}"));
    }
    let s = |k: &str| {
        v[k].as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("GitHub's answer has no {k}"))
    };
    Ok(DeviceCode {
        user_code: s("user_code")?,
        verification_uri: s("verification_uri")?,
        interval: v["interval"].as_u64().unwrap_or(5).max(1),
        expires_at: now + v["expires_in"].as_i64().unwrap_or(900),
        device_code: Secret::new(s("device_code")?.into_bytes()),
    })
}

fn tokens_of(v: &mut Value, now: i64) -> Result<Tokens, String> {
    // The token's own string is wiped once copied into the Secret. (The JSON parser's working
    // copies are a residual that item 6's leak tests, A6, measure.)
    let mut take = |k: &str| -> Option<Secret> {
        match v.get_mut(k)?.take() {
            Value::String(mut s) => {
                let secret = Secret::new(s.as_bytes().to_vec());
                s.zeroize();
                Some(secret)
            }
            _ => None,
        }
    };
    let access = take("access_token").ok_or("GitHub's answer has no token")?;
    let refresh = take("refresh_token");
    Ok(Tokens {
        access,
        expires_at: v["expires_in"].as_i64().map(|s| now + s),
        refresh,
        refresh_expires_at: v["refresh_token_expires_in"].as_i64().map(|s| now + s),
    })
}

/// Waits for you to enter the code, polling as GitHub asks. `sleep` is how the caller waits (a
/// test passes one that doesn't); `clock` says what time it is now.
pub fn poll_device(
    http: &dyn Http,
    ep: &Endpoints,
    client_id: &str,
    dc: &DeviceCode,
    clock: &dyn Fn() -> i64,
    sleep: &dyn Fn(u64),
) -> Result<Tokens, String> {
    let mut interval = dc.interval;
    loop {
        sleep(interval);
        // Checked after the wait, so an expired code is never sent.
        if clock() >= dc.expires_at {
            return Err("the code expired before it was entered; start again".into());
        }
        let a = http.post_form(
            &format!("{}/login/oauth/access_token", ep.web),
            &[
                ("client_id", client_id),
                ("device_code", dc.device_code.expose()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ],
        )?;
        let mut a = a;
        let parsed = json(&a);
        a.body.zeroize();
        let mut v = parsed?;
        match v["error"].as_str() {
            None => return tokens_of(&mut v, clock()),
            Some("authorization_pending") => {}
            // GitHub says how long to wait now; otherwise add 5 seconds, as its docs ask.
            Some("slow_down") => interval = v["interval"].as_u64().unwrap_or(interval + 5),
            Some("expired_token") => {
                return Err("the code expired before it was entered; start again".into());
            }
            Some("access_denied") => return Err("the sign-in was cancelled in the browser".into()),
            Some(other) => return Err(format!("GitHub refused the sign-in: {other}")),
        }
    }
}

/// Swaps a refresh token for new tokens.
pub fn refresh(
    http: &dyn Http,
    ep: &Endpoints,
    client_id: &str,
    refresh: &Secret,
    now: i64,
) -> Result<Tokens, String> {
    let a = http.post_form(
        &format!("{}/login/oauth/access_token", ep.web),
        &[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh.expose()),
        ],
    )?;
    let mut a = a;
    let parsed = json(&a);
    a.body.zeroize();
    let mut v = parsed?;
    if let Some(e) = v["error"].as_str() {
        return Err(format!("GitHub refused the refresh ({e}); sign in again"));
    }
    tokens_of(&mut v, now)
}

/// Refresh when less than this many seconds are left.
pub const REFRESH_AHEAD_S: i64 = 15 * 60;

/// True when an access token should be refreshed now.
pub fn refresh_due(expires_at: Option<i64>, now: i64) -> bool {
    expires_at.is_some_and(|t| t - now <= REFRESH_AHEAD_S)
}

/// What a token turned out to be, once it passed every check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub login: String,
    pub scopes: Vec<String>,
    pub expires_at: Option<i64>,
}

/// The gate every token passes before it's kept: it works, it's the identity's own account, and
/// it's within the identity's limits. The refusal is one sentence, with no token in it.
pub fn verify(
    http: &dyn Http,
    ep: &Endpoints,
    identity: &Identity,
    limits: &Thresholds,
    tokens: &Tokens,
    now: i64,
) -> Result<Verified, String> {
    if identity.provider != "github" {
        return Err(format!("{} isn't a GitHub identity", identity.id));
    }
    let Some(account) = identity.account.as_deref() else {
        return Err(format!(
            "{} names no account, so nothing could be pinned to it; add `account` to it in the policy",
            identity.id
        ));
    };
    if tokens.access.is_empty() {
        return Err("the token is empty".into());
    }
    let a = http.get_bearer(&format!("{}/user", ep.api), &tokens.access)?;
    if a.status == 401 {
        return Err("GitHub doesn't accept this token (expired, revoked or mistyped)".into());
    }
    if a.status != 200 {
        return Err(format!(
            "GitHub answered {} when asked whose token this is",
            a.status
        ));
    }
    let login = json(&a)?["login"].as_str().unwrap_or_default().to_owned();
    // S11: the account must be the identity's, whatever the browser was signed in as.
    if !login.eq_ignore_ascii_case(account) {
        return Err(format!(
            "this token belongs to {login}, but {} is {account}; sign in as {account}",
            identity.id
        ));
    }
    let scopes: Vec<String> = a
        .header("x-oauth-scopes")
        .map(|s| {
            s.split(',')
                .map(|x| x.trim().to_owned())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let refused: Vec<&String> = limits
        .refuse_scopes
        .iter()
        .flatten()
        .filter(|r| scopes.contains(r))
        .collect();
    if !refused.is_empty() {
        return Err(format!(
            "this token can {}, which {}'s limits refuse; make one without {}",
            refused
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            identity.id,
            if refused.len() == 1 { "it" } else { "them" }
        ));
    }
    let expires_at = tokens.expires_at.or_else(|| {
        a.header("github-authentication-token-expiration")
            .and_then(crate::watch::parse_expiry)
    });
    if let Some(days) = limits.max_token_lifetime_days {
        let max = now + i64::from(days) * 86_400;
        match expires_at {
            None => {
                return Err(format!(
                    "this token never expires, and {}'s limit is {days} days; make one that expires",
                    identity.id
                ));
            }
            Some(t) if t > max => {
                return Err(format!(
                    "this token lives {} days, longer than {}'s limit of {days}",
                    (t - now + 86_399) / 86_400,
                    identity.id
                ));
            }
            _ => {}
        }
    }
    Ok(Verified {
        login,
        scopes,
        expires_at,
    })
}

/// Reads the token `gh` holds for one account, to bring it in (it then goes through [`verify`]).
/// The bytes go straight into a [`Secret`]; nothing prints them.
pub fn import_from_gh(host: &str, account: &str) -> Result<Secret, String> {
    let out = std::process::Command::new("gh")
        .args(["auth", "token", "--hostname", host, "--user", account])
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|_| "gh isn't installed".to_owned())?;
    let secret = Secret::new(out.stdout);
    if !out.status.success() || secret.is_empty() {
        return Err(format!("gh holds no token for {account} on {host}"));
    }
    Ok(secret)
}
