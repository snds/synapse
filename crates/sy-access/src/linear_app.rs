//! A Linear app token (Stage L item L8.11): the token Warpcore's Linear mirror acts with, held
//! next to the personal one and never handed to Warpcore (Warpcore TX16, TS10; LS29 here).
//!
//! Linear gives an app its own actor (`actor=app`): its comments and agent sessions show as the
//! app, not as you. The app is one you create in Linear's settings (Settings → API → OAuth
//! applications), which gives a client id and a client secret. With those, the client
//! credentials grant gives an app token straight away, with no browser: a POST to Linear's token
//! endpoint naming the scopes. Tokens from it last 30 days and have no refresh token, so the next
//! one comes from running the sign-in again.
//!
//! Least scope is code, not config: the mirror needs [`MIRROR_SCOPES`] and nothing more, so the
//! sign-in asks for exactly those and refuses an answer that grants anything else (or less).
//! The client secret is read from stdin, used for that one request and dropped; only the token
//! goes to the running access process, which keeps it in its vault like any other.

use crate::signin::{Http, Secret};
use serde_json::Value;

/// What Warpcore's mirror needs (Warpcore plan T3): read the team's issues, write states and
/// comments, and be assignable and mentionable as an agent. `admin` and the other `*:create`
/// scopes are never asked for.
pub const MIRROR_SCOPES: &[&str] = &["read", "write", "app:assignable", "app:mentionable"];

/// Linear's OAuth token endpoint.
pub const TOKEN_URL: &str = "https://api.linear.app/oauth/token";

/// What a sign-in gives back.
pub struct AppToken {
    pub access: Secret,
    /// Unix seconds.
    pub expires_at: Option<i64>,
    /// The scopes Linear granted, in its order.
    pub scopes: Vec<String>,
}

impl std::fmt::Debug for AppToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppToken")
            .field("expires_at", &self.expires_at)
            .field("scopes", &self.scopes)
            .finish_non_exhaustive()
    }
}

/// Linear writes scopes comma-separated in requests and has answered with commas or spaces.
fn split_scopes(s: &str) -> Vec<String> {
    s.split([',', ' '])
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_owned)
        .collect()
}

/// LS29's check: the granted scopes must be exactly the ones asked for. An extra scope means the
/// token can do more than the mirror needs; a missing one means the mirror would fail later, far
/// from the reason.
pub fn check_granted(asked: &[&str], granted: &[String]) -> Result<(), String> {
    let extra: Vec<&str> = granted
        .iter()
        .map(String::as_str)
        .filter(|g| !asked.contains(g))
        .collect();
    if !extra.is_empty() {
        return Err(format!(
            "Linear granted more than the mirror needs ({}); the token was not kept. Remove those scopes from the app in Linear's settings, then sign in again",
            extra.join(", ")
        ));
    }
    let missing: Vec<&str> = asked
        .iter()
        .copied()
        .filter(|a| !granted.iter().any(|g| g == a))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "Linear didn't grant {} that the mirror needs; the token was not kept",
            missing.join(", ")
        ));
    }
    Ok(())
}

/// The client credentials grant for an app token with exactly [`MIRROR_SCOPES`]. `now` is unix
/// seconds. Errors never include the secret or the token.
pub fn mint(
    http: &dyn Http,
    token_url: &str,
    client_id: &str,
    client_secret: &Secret,
    now: i64,
) -> Result<AppToken, String> {
    if client_id.trim().is_empty() {
        return Err("no client id".into());
    }
    if client_secret.is_empty() {
        return Err("no client secret on stdin".into());
    }
    let scope = MIRROR_SCOPES.join(",");
    let a = http.post_form(
        token_url,
        &[
            ("grant_type", "client_credentials"),
            ("client_id", client_id),
            ("client_secret", client_secret.expose()),
            ("scope", &scope),
        ],
    )?;
    let v: Value = serde_json::from_str(&a.body).unwrap_or_default();
    if a.status != 200 {
        let why = v["error_description"]
            .as_str()
            .or_else(|| v["error"].as_str())
            .unwrap_or("no reason given");
        return Err(format!("Linear refused the sign-in ({}: {why})", a.status));
    }
    let Some(access) = v["access_token"].as_str().filter(|t| !t.is_empty()) else {
        return Err("Linear's answer had no token".into());
    };
    let access = Secret::new(access.as_bytes().to_vec());
    // An answer that doesn't say what it granted is refused: least scope has to be shown.
    let Some(granted) = v["scope"].as_str() else {
        return Err(
            "Linear's answer didn't say which scopes it granted; the token was not kept".into(),
        );
    };
    let scopes = split_scopes(granted);
    check_granted(MIRROR_SCOPES, &scopes)?;
    Ok(AppToken {
        access,
        expires_at: v["expires_in"].as_i64().map(|s| now + s),
        scopes,
    })
}
