//! The fallback sign-in page's side on the relay (Stage L item L5.16; plan 18 §6.5 "A sign-in page
//! for when the fast path fails"; D260; security review LS16). The page is SY-P9 in the phone web
//! app (`pwa/src/pages/SignIn.tsx`); it offers three ways in, and none of them is a password.
//!
//! - **Single sign-on** ([`Sso`]): on a home relay whose owner set it up, the relay is an OpenID
//!   Connect client of the person's own sign-in service (Cloudflare Access, or any OIDC provider).
//!   It runs the authorization-code flow with PKCE as a public client, so it holds no client secret.
//!   The ID token comes straight from the provider's token endpoint over TLS, so its issuer,
//!   audience, nonce and times are checked and its signature need not be (OpenID Connect Core
//!   §3.1.3.7). A person on the owner's allow list then has their device's sign-in request handed to
//!   the workspace's desktops. Single sign-on proves who the person is; it never adds a device by
//!   itself: a desktop still shows the four words and the person chooses "Matches" there.
//! - **Another device**: the page shows a sign-in request as a QR code (`sy_hub::pair::Request`).
//!   A desktop that reads it answers through the pairing meeting place (`Offer::answering`). A
//!   paired device may also hand a request it scanned to the desktops here ([`Waiting`]).
//! - **The recovery kit** opens the restore page (L5.15). Before the phone leaves its hello, it
//!   proves the kit is the live one by signing in as the kit's fleet key (`POST /v1/signin/kit`). A
//!   kit for a retired fleet key isn't a member any more, so it is refused here (LS16).
//!
//! **Attempts are limited (LS16).** Sign-in calls have their own, lower rate per address. Each
//! failure (a refused kit, a single sign-on that didn't pass, a damaged request) counts against the
//! address; ten within fifteen minutes lock sign-in from it for fifteen minutes. The page asks
//! `GET /v1/signin` and shows the lock.
//!
//! What the relay keeps here lives in memory only and expires within minutes. A sign-in request's
//! link holds the meeting place's secret, so a request handed on by single sign-on or by a paired
//! device is seen by the relay; the four words, compared on both screens, are what stop a relay in
//! the middle (as with a typed code).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Failures from one address before sign-in locks there.
pub const FAILS: u32 = 10;
/// The window those failures count in, and how long the lock lasts, in seconds.
pub const LOCK_SECS: u64 = 15 * 60;
/// Sign-in calls per minute from one address.
pub const PER_MINUTE: u64 = 30;
/// How long a sign-in request waits for a desktop, in seconds: a pairing code's two minutes.
pub const REQUEST_SECS: u64 = 120;
/// How long a single sign-on may take, from the button to the provider's answer, in seconds.
pub const SSO_SECS: u64 = 300;
/// The most sign-in requests waiting in one workspace.
pub const WAITING_MAX: usize = 8;
/// The callback's path: the redirect URI registered with the provider ends with it.
pub const CALLBACK: &str = "/v1/signin/sso/callback";

/// Single sign-on through OpenID Connect, as the relay's owner set it up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sso {
    /// What the button says: "Cloudflare Access", or the provider's name.
    pub name: String,
    /// The provider's issuer URL. `https://`, or `http://` on loopback (tests).
    pub issuer: String,
    /// This relay's client id at the provider. A public client: there is no secret.
    pub client_id: String,
    /// Who may sign in: email addresses, or `@domain` for a whole domain. Never empty.
    pub allow: Vec<String>,
    /// The redirect URI registered at the provider: `<public url>/v1/signin/sso/callback`.
    pub redirect: String,
}

impl Sso {
    /// Checks the settings before the relay starts.
    pub fn check(&self) -> Result<(), String> {
        issuer_ok(&self.issuer)?;
        if self.client_id.trim().is_empty() {
            return Err("single sign-on needs the relay's client id".to_owned());
        }
        if self.allow.iter().all(|a| a.trim().is_empty()) {
            return Err("single sign-on needs a list of who may sign in".to_owned());
        }
        if !(self.redirect.starts_with("https://") || loopback(&self.redirect))
            || !self.redirect.ends_with(CALLBACK)
        {
            return Err(format!(
                "single sign-on's redirect address is https://<this relay>{CALLBACK}"
            ));
        }
        Ok(())
    }

    /// Whether this is Cloudflare Access, which the page names on its first button.
    pub fn kind(&self) -> &'static str {
        let host = host(&self.issuer).to_ascii_lowercase();
        if host.ends_with(".cloudflareaccess.com")
            || self.name.to_ascii_lowercase().contains("cloudflare")
        {
            "cloudflare"
        } else {
            "oidc"
        }
    }

    /// Whether `email` is on the allow list.
    fn allows(&self, email: &str) -> bool {
        let email = email.trim().to_ascii_lowercase();
        self.allow.iter().any(|a| {
            let a = a.trim().to_ascii_lowercase();
            !a.is_empty()
                && (a == email
                    || (a.starts_with('@') && email.ends_with(&a) && email.len() > a.len()))
        })
    }
}

/// The app's name, read from the brand file (D37: it's never written in code).
pub fn app_name() -> String {
    serde_json::from_str::<serde_json::Value>(include_str!("../../brand/brand.json"))
        .ok()
        .and_then(|b| b["name"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "the app".to_owned())
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let hostport = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = hostport.rsplit_once('@').map_or(hostport, |(_, h)| h);
    if let Some(v6) = hostport.strip_prefix('[') {
        return v6.split(']').next().unwrap_or("");
    }
    hostport.split(':').next().unwrap_or("")
}

fn loopback(url: &str) -> bool {
    url.starts_with("http://") && matches!(host(url), "127.0.0.1" | "localhost" | "::1")
}

fn issuer_ok(issuer: &str) -> Result<(), String> {
    if issuer.starts_with("https://") || loopback(issuer) {
        Ok(())
    } else {
        Err("single sign-on's issuer is an https:// address".to_owned())
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn b64u() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
}

fn random_b64u<const N: usize>() -> Result<String, String> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| format!("randomness: {e}"))?;
    Ok(b64u().encode(b))
}

// ---- What crosses.

/// `GET /v1/signin`: what the page may offer here, and whether it is locked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub v: u32,
    /// Single sign-on, when the relay's owner set it up.
    pub sso: Option<SsoAbout>,
    pub lock: Lock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SsoAbout {
    pub name: String,
    /// `cloudflare` or `oidc`.
    pub kind: String,
}

/// Where this address stands against the limit (LS16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lock {
    pub locked: bool,
    /// Seconds until the lock lifts; 0 when not locked.
    pub seconds: u64,
    /// Failures left before it locks.
    pub left: u32,
}

/// `POST /v1/signin/sso/start`'s body: the sign-in request this person's device shows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Start {
    pub link: String,
}

/// Its answer: where to send the browser, and a handle to ask how it went.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Started {
    pub url: String,
    pub handle: String,
}

/// `GET /v1/signin/sso/status/<handle>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SsoStatus {
    /// `waiting`, `signed-in` or `refused`.
    pub state: String,
    /// The signed-in person's email, once signed in.
    pub who: Option<String>,
}

/// A sign-in request waiting for this workspace's desktops (`POST /v1/signin/requests`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// The request's link, for `sy_hub::pair::parse_request` and `Offer::answering`.
    pub link: String,
    /// `sso` or `device`.
    pub via: String,
    /// Who: the single sign-on email, or the paired device that handed it on.
    pub who: String,
    /// The device's name, as it asks to be named.
    pub name: String,
    /// When it came, in Unix seconds.
    pub at: u64,
}

/// `POST /v1/signin/ask`'s body: a request a paired device scanned.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ask {
    pub link: String,
}

/// `POST /v1/signin/kit`'s answer: the kit is the live one for this workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitOk {
    pub ok: bool,
    pub workspace: String,
}

// ---- The relay's state for sign-in. Memory only.

#[derive(Default)]
struct Fails {
    at: Vec<Instant>,
    until: Option<Instant>,
}

struct Pending {
    verifier: String,
    nonce: String,
    link: String,
    name: String,
    handle: String,
    at: Instant,
}

/// What the provider's discovery document says.
#[derive(Debug, Clone, Deserialize)]
struct Discovery {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
}

/// The relay's sign-in state. Owned by the server.
pub(crate) struct SignIn {
    fails: u32,
    lock_for: Duration,
    by_ip: Mutex<HashMap<String, Fails>>,
    pending: Mutex<HashMap<String, Pending>>,
    status: Mutex<HashMap<String, (Instant, SsoStatus)>>,
    waiting: Mutex<HashMap<String, Vec<(Instant, Waiting)>>>,
    discovery: Mutex<Option<Discovery>>,
    agent: ureq::Agent,
}

/// A refusal: a status and a sentence, as the server's own.
pub(crate) type Refusal = (u16, String);

const MAP_MAX: usize = 10_000;

impl SignIn {
    pub(crate) fn new(fails: u32, lock_secs: u64) -> SignIn {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(15)))
            .build()
            .into();
        SignIn {
            fails: fails.max(1),
            lock_for: Duration::from_secs(lock_secs.max(1)),
            by_ip: Mutex::default(),
            pending: Mutex::default(),
            status: Mutex::default(),
            waiting: Mutex::default(),
            discovery: Mutex::default(),
            agent,
        }
    }

    /// Where `ip` stands.
    pub(crate) fn lock_of(&self, ip: &str) -> Lock {
        let mut m = lock(&self.by_ip);
        let t = Instant::now();
        let Some(f) = m.get_mut(ip) else {
            return Lock {
                locked: false,
                seconds: 0,
                left: self.fails,
            };
        };
        if let Some(u) = f.until {
            if u > t {
                return Lock {
                    locked: true,
                    seconds: (u - t).as_secs().max(1),
                    left: 0,
                };
            }
            f.until = None;
            f.at.clear();
        }
        f.at.retain(|a| t.duration_since(*a) < self.lock_for);
        Lock {
            locked: false,
            seconds: 0,
            left: self.fails.saturating_sub(f.at.len() as u32),
        }
    }

    /// Refuses when `ip` is locked out.
    pub(crate) fn open_for(&self, ip: &str) -> Result<(), Refusal> {
        let l = self.lock_of(ip);
        if l.locked {
            Err((
                429,
                format!(
                    "Sign-in is locked here for {} more minutes after too many tries.",
                    l.seconds.div_ceil(60)
                ),
            ))
        } else {
            Ok(())
        }
    }

    /// Counts one failed attempt from `ip`. The tenth within the window locks it.
    pub(crate) fn failed(&self, ip: &str) {
        let mut m = lock(&self.by_ip);
        if m.len() >= MAP_MAX && !m.contains_key(ip) {
            // Bounded memory: under a flood of new addresses, drop those not locked.
            let t = Instant::now();
            m.retain(|_, f| f.until.is_some_and(|u| u > t));
        }
        let t = Instant::now();
        let f = m.entry(ip.to_owned()).or_default();
        f.at.retain(|a| t.duration_since(*a) < self.lock_for);
        f.at.push(t);
        if f.at.len() as u32 >= self.fails {
            f.until = Some(t + self.lock_for);
        }
    }

    /// Puts a sign-in request where workspace `ws`'s desktops read it.
    pub(crate) fn queue(&self, ws: &str, w: Waiting) -> Result<(), Refusal> {
        let mut m = lock(&self.waiting);
        let life = Duration::from_secs(REQUEST_SECS);
        m.retain(|_, v| {
            v.retain(|(at, _)| at.elapsed() < life);
            !v.is_empty()
        });
        if m.len() >= MAP_MAX && !m.contains_key(ws) {
            return Err((507, "too many sign-ins at once".to_owned()));
        }
        let list = m.entry(ws.to_owned()).or_default();
        if list.iter().any(|(_, x)| x.link == w.link) {
            return Ok(());
        }
        if list.len() >= WAITING_MAX {
            return Err((
                507,
                "too many sign-ins waiting in this workspace".to_owned(),
            ));
        }
        list.push((Instant::now(), w));
        Ok(())
    }

    /// The requests waiting in `ws`, newest last.
    pub(crate) fn waiting(&self, ws: &str) -> Vec<Waiting> {
        let life = Duration::from_secs(REQUEST_SECS);
        let mut m = lock(&self.waiting);
        let Some(list) = m.get_mut(ws) else {
            return Vec::new();
        };
        list.retain(|(at, _)| at.elapsed() < life);
        list.iter().map(|(_, w)| w.clone()).collect()
    }

    fn discover(&self, sso: &Sso) -> Result<Discovery, String> {
        if let Some(d) = lock(&self.discovery).clone() {
            return Ok(d);
        }
        let url = format!(
            "{}/.well-known/openid-configuration",
            sso.issuer.trim_end_matches('/')
        );
        let body = self.get(&url)?;
        let d: Discovery = serde_json::from_slice(&body)
            .map_err(|_| "the sign-in service's settings didn't read".to_owned())?;
        if d.issuer.trim_end_matches('/') != sso.issuer.trim_end_matches('/') {
            return Err("the sign-in service names another issuer".to_owned());
        }
        for u in [&d.authorization_endpoint, &d.token_endpoint] {
            issuer_ok(u)
                .map_err(|_| "the sign-in service's addresses aren't https://".to_owned())?;
        }
        *lock(&self.discovery) = Some(d.clone());
        Ok(d)
    }

    fn agent_for(&self, url: &str) -> ureq::Agent {
        if loopback(url) {
            ureq::Agent::config_builder()
                .http_status_as_error(false)
                .timeout_global(Some(Duration::from_secs(15)))
                .proxy(None)
                .build()
                .into()
        } else {
            self.agent.clone()
        }
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        let mut r = self
            .agent_for(url)
            .get(url)
            .call()
            .map_err(|e| format!("the sign-in service: {e}"))?;
        let status = r.status().as_u16();
        let body = r
            .body_mut()
            .with_config()
            .limit(256 * 1024)
            .read_to_vec()
            .map_err(|e| format!("the sign-in service: {e}"))?;
        if status != 200 {
            return Err(format!("the sign-in service answered {status}"));
        }
        Ok(body)
    }

    /// Starts a single sign-on for the request `link`: the provider's address to open, with PKCE,
    /// a fresh `state` and `nonce`.
    pub(crate) fn start(&self, sso: &Sso, link: &str) -> Result<Started, Refusal> {
        let req = sy_hub::pair::parse_request(link).map_err(|e| (400, e))?;
        let d = self.discover(sso).map_err(|e| (502, e))?;
        let state = random_b64u::<32>().map_err(|e| (500, e))?;
        let nonce = random_b64u::<32>().map_err(|e| (500, e))?;
        let verifier = random_b64u::<32>().map_err(|e| (500, e))?;
        let handle = random_b64u::<24>().map_err(|e| (500, e))?;
        let challenge = b64u().encode(Sha256::digest(verifier.as_bytes()));
        {
            let mut p = lock(&self.pending);
            let life = Duration::from_secs(SSO_SECS);
            p.retain(|_, x| x.at.elapsed() < life);
            if p.len() >= MAP_MAX {
                return Err((507, "too many sign-ins at once".to_owned()));
            }
            p.insert(
                state.clone(),
                Pending {
                    verifier,
                    nonce: nonce.clone(),
                    link: link.to_owned(),
                    name: req.name,
                    handle: handle.clone(),
                    at: Instant::now(),
                },
            );
            let mut s = lock(&self.status);
            s.retain(|_, (at, _)| at.elapsed() < life * 2);
            s.insert(
                handle.clone(),
                (
                    Instant::now(),
                    SsoStatus {
                        state: "waiting".to_owned(),
                        who: None,
                    },
                ),
            );
        }
        let q = [
            ("response_type", "code"),
            ("client_id", sso.client_id.as_str()),
            ("redirect_uri", sso.redirect.as_str()),
            ("scope", "openid email"),
            ("state", state.as_str()),
            ("nonce", nonce.as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
        ];
        let sep = if d.authorization_endpoint.contains('?') {
            '&'
        } else {
            '?'
        };
        Ok(Started {
            url: format!("{}{sep}{}", d.authorization_endpoint, form(&q)),
            handle,
        })
    }

    /// How a single sign-on started with `handle` went.
    pub(crate) fn status(&self, handle: &str) -> Option<SsoStatus> {
        let life = Duration::from_secs(SSO_SECS * 2);
        lock(&self.status)
            .get(handle)
            .filter(|(at, _)| at.elapsed() < life)
            .map(|(_, s)| s.clone())
    }

    /// The provider sent the browser back. On success, the person's request goes to the desktops
    /// of `ws` (the home relay's workspace) and the answer is the signed-in email.
    pub(crate) fn callback(
        &self,
        sso: &Sso,
        ws: Option<&str>,
        query: &str,
    ) -> Result<String, String> {
        let params = parse_query(query);
        let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let state = get("state").ok_or("This sign-in didn't start here.")?;
        let p = lock(&self.pending)
            .remove(state)
            .filter(|p| p.at.elapsed() < Duration::from_secs(SSO_SECS))
            .ok_or("This sign-in expired or was used already.")?;
        let result = (|| {
            if get("error").is_some() {
                return Err("The sign-in service said no.".to_owned());
            }
            let code = get("code").ok_or("The sign-in service sent no code.")?;
            let email = self.redeem(sso, code, &p)?;
            let ws = ws.ok_or("This relay isn't linked to a workspace yet.")?;
            self.queue(
                ws,
                Waiting {
                    link: p.link.clone(),
                    via: "sso".to_owned(),
                    who: email.clone(),
                    name: p.name.clone(),
                    at: now(),
                },
            )
            .map_err(|(_, why)| why)?;
            Ok(email)
        })();
        let st = match &result {
            Ok(email) => SsoStatus {
                state: "signed-in".to_owned(),
                who: Some(email.clone()),
            },
            Err(_) => SsoStatus {
                state: "refused".to_owned(),
                who: None,
            },
        };
        lock(&self.status).insert(p.handle.clone(), (Instant::now(), st));
        result
    }

    /// Trades the code for an ID token (PKCE, no client secret) and checks it. Returns the email.
    fn redeem(&self, sso: &Sso, code: &str, p: &Pending) -> Result<String, String> {
        let d = self.discover(sso)?;
        let body = form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", sso.redirect.as_str()),
            ("client_id", sso.client_id.as_str()),
            ("code_verifier", p.verifier.as_str()),
        ]);
        let mut r = self
            .agent_for(&d.token_endpoint)
            .post(&d.token_endpoint)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("Accept", "application/json")
            .send(body.as_bytes())
            .map_err(|_| "The sign-in service couldn't be reached.".to_owned())?;
        let status = r.status().as_u16();
        let bytes = r
            .body_mut()
            .with_config()
            .limit(256 * 1024)
            .read_to_vec()
            .map_err(|_| "The sign-in service's answer didn't arrive.".to_owned())?;
        if status != 200 {
            return Err("The sign-in service refused the code.".to_owned());
        }
        #[derive(Deserialize)]
        struct Tokens {
            id_token: String,
        }
        let t: Tokens = serde_json::from_slice(&bytes)
            .map_err(|_| "The sign-in service sent no ID token.".to_owned())?;
        let claims = id_claims(&t.id_token)?;
        check_claims(sso, &d.issuer, &p.nonce, &claims, now())
    }
}

/// The claims an ID token carries that the relay reads.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Claims {
    #[serde(default)]
    pub iss: String,
    #[serde(default)]
    pub aud: serde_json::Value,
    pub azp: Option<String>,
    #[serde(default)]
    pub exp: u64,
    #[serde(default)]
    pub iat: u64,
    pub nonce: Option<String>,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
}

/// The middle part of a JWT, read.
pub fn id_claims(jwt: &str) -> Result<Claims, String> {
    let mut parts = jwt.split('.');
    let (Some(_), Some(body), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
        return Err("The ID token is damaged.".to_owned());
    };
    let raw = b64u()
        .decode(body.trim_end_matches('='))
        .map_err(|_| "The ID token is damaged.".to_owned())?;
    serde_json::from_slice(&raw).map_err(|_| "The ID token is damaged.".to_owned())
}

/// OpenID Connect Core §3.1.3.7, for a token from the token endpoint over TLS: the issuer, the
/// audience (and `azp` when there are several), the times and the nonce; then the allow list.
pub fn check_claims(
    sso: &Sso,
    issuer: &str,
    nonce: &str,
    c: &Claims,
    at: u64,
) -> Result<String, String> {
    const SKEW: u64 = 120;
    if c.iss.trim_end_matches('/') != issuer.trim_end_matches('/') {
        return Err("The ID token is from another issuer.".to_owned());
    }
    let auds: Vec<&str> = match &c.aud {
        serde_json::Value::String(s) => vec![s.as_str()],
        serde_json::Value::Array(a) => a.iter().filter_map(serde_json::Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !auds.contains(&sso.client_id.as_str()) {
        return Err("The ID token is for another app.".to_owned());
    }
    if auds.len() > 1 && c.azp.as_deref() != Some(sso.client_id.as_str()) {
        return Err("The ID token is for another app.".to_owned());
    }
    if c.exp + SKEW <= at || c.iat > at + SKEW {
        return Err("The ID token is out of date.".to_owned());
    }
    if c.nonce.as_deref() != Some(nonce) {
        return Err("The ID token is for another sign-in.".to_owned());
    }
    if c.email_verified == Some(false) {
        return Err("This account's email isn't verified.".to_owned());
    }
    let email = c
        .email
        .as_deref()
        .filter(|e| e.contains('@'))
        .ok_or("The sign-in service gave no email.")?;
    if !sso.allows(email) {
        return Err(format!("{email} may not sign in here."));
    }
    Ok(email.to_owned())
}

/// `application/x-www-form-urlencoded`, and a URL's query.
pub fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A query string's pairs, decoded.
pub fn parse_query(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (dec(k), dec(v))
        })
        .collect()
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match std::str::from_utf8(&b[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The page the provider's redirect lands on: one line of state and what to do. Plain HTML, no
/// script. The browser may be the in-app one iOS opens; the app itself waits underneath.
pub fn callback_page(app: &str, outcome: &Result<String, String>) -> Vec<u8> {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let (title, line) = match outcome {
        Ok(email) => (
            format!("Signed in as {}", esc(email)),
            format!(
                "Go back to {}. Your computer shows four words to match.",
                esc(app)
            ),
        ),
        Err(why) => (
            "Not signed in".to_owned(),
            format!(
                "{} Go back to {} and pick another way in.",
                esc(why),
                esc(app)
            ),
        ),
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width,initial-scale=1\"><meta name=\"referrer\" content=\"no-referrer\">\
         <title>{title}</title><style>body{{font:16px/1.5 system-ui,sans-serif;margin:0;padding:24px;\
         background:#1c181a;color:#f3eff0}}@media (prefers-color-scheme:light){{body{{background:#f6f3f4;\
         color:#1c181a}}}}h1{{font-size:24px;line-height:1.3}}</style></head><body><h1>{title}</h1>\
         <p>{line}</p></body></html>"
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sso() -> Sso {
        Sso {
            name: "Cloudflare Access".to_owned(),
            issuer: "https://team.cloudflareaccess.com/cdn-cgi/access/sso/oidc/abc".to_owned(),
            client_id: "synapse".to_owned(),
            allow: vec!["sean@example.com".to_owned(), "@family.example".to_owned()],
            redirect: format!("https://relay.example{CALLBACK}"),
        }
    }

    fn claims() -> Claims {
        Claims {
            iss: sso().issuer,
            aud: serde_json::json!("synapse"),
            azp: None,
            exp: 2_000,
            iat: 1_000,
            nonce: Some("n".to_owned()),
            email: Some("Sean@Example.com".to_owned()),
            email_verified: Some(true),
        }
    }

    #[test]
    fn the_settings_are_checked() {
        assert!(sso().check().is_ok());
        assert_eq!(sso().kind(), "cloudflare");
        let mut s = sso();
        s.issuer = "http://idp.example".to_owned();
        assert!(s.check().is_err());
        s.issuer = "http://127.0.0.1:9000".to_owned();
        assert!(s.check().is_ok());
        assert_eq!(s.kind(), "cloudflare", "named so");
        s.name = "Authentik".to_owned();
        assert_eq!(s.kind(), "oidc");
        let mut s = sso();
        s.allow.clear();
        assert!(s.check().is_err());
        let mut s = sso();
        s.redirect = "https://relay.example/elsewhere".to_owned();
        assert!(s.check().is_err());
    }

    #[test]
    fn an_id_token_is_checked_claim_by_claim() {
        let s = sso();
        let iss = s.issuer.clone();
        assert_eq!(
            check_claims(&s, &iss, "n", &claims(), 1_500).unwrap(),
            "Sean@Example.com"
        );
        let refused = |c: Claims, at: u64| check_claims(&s, &iss, "n", &c, at).unwrap_err();
        assert!(
            refused(
                Claims {
                    iss: "https://evil".into(),
                    ..claims()
                },
                1_500
            )
            .contains("issuer")
        );
        assert!(
            refused(
                Claims {
                    aud: serde_json::json!("other"),
                    ..claims()
                },
                1_500
            )
            .contains("another app")
        );
        assert!(
            refused(
                Claims {
                    aud: serde_json::json!(["synapse", "other"]),
                    ..claims()
                },
                1_500
            )
            .contains("another app")
        );
        assert!(
            check_claims(
                &s,
                &iss,
                "n",
                &Claims {
                    aud: serde_json::json!(["synapse", "x"]),
                    azp: Some("synapse".into()),
                    ..claims()
                },
                1_500
            )
            .is_ok()
        );
        assert!(refused(claims(), 3_000).contains("out of date"));
        assert!(
            refused(
                Claims {
                    iat: 9_000,
                    ..claims()
                },
                1_500
            )
            .contains("out of date")
        );
        assert!(
            refused(
                Claims {
                    nonce: Some("x".into()),
                    ..claims()
                },
                1_500
            )
            .contains("another sign-in")
        );
        assert!(
            refused(
                Claims {
                    nonce: None,
                    ..claims()
                },
                1_500
            )
            .contains("another sign-in")
        );
        assert!(
            refused(
                Claims {
                    email_verified: Some(false),
                    ..claims()
                },
                1_500
            )
            .contains("verified")
        );
        assert!(
            refused(
                Claims {
                    email: None,
                    ..claims()
                },
                1_500
            )
            .contains("no email")
        );
        assert!(
            refused(
                Claims {
                    email: Some("eve@example.com".into()),
                    ..claims()
                },
                1_500
            )
            .contains("may not")
        );
        // A whole domain, but not a look-alike.
        assert!(
            check_claims(
                &s,
                &iss,
                "n",
                &Claims {
                    email: Some("kid@family.example".into()),
                    ..claims()
                },
                1_500
            )
            .is_ok()
        );
        assert!(
            refused(
                Claims {
                    email: Some("x@evilfamily.example".into()),
                    ..claims()
                },
                1_500
            )
            .contains("may not")
        );
    }

    #[test]
    fn ten_failures_lock_sign_in_for_a_while() {
        let s = SignIn::new(FAILS, LOCK_SECS);
        assert_eq!(s.lock_of("1.2.3.4").left, FAILS);
        for i in 1..FAILS {
            s.failed("1.2.3.4");
            assert_eq!(s.lock_of("1.2.3.4").left, FAILS - i);
            assert!(s.open_for("1.2.3.4").is_ok());
        }
        s.failed("1.2.3.4");
        let l = s.lock_of("1.2.3.4");
        assert!(l.locked && l.seconds > LOCK_SECS - 5 && l.left == 0);
        assert_eq!(s.open_for("1.2.3.4").unwrap_err().0, 429);
        // Another address is untouched.
        assert!(s.open_for("5.6.7.8").is_ok());
        // A short lock lifts by itself.
        let s = SignIn::new(2, 1);
        s.failed("a");
        s.failed("a");
        assert!(s.lock_of("a").locked);
        std::thread::sleep(Duration::from_millis(1_100));
        assert!(!s.lock_of("a").locked);
        assert_eq!(s.lock_of("a").left, 2);
    }

    #[test]
    fn queries_and_forms_round_trip() {
        let f = form(&[
            ("redirect_uri", "https://r.example/v1/x?y=1&z"),
            ("s", "a b+c"),
        ]);
        assert_eq!(
            parse_query(&f),
            vec![
                (
                    "redirect_uri".to_owned(),
                    "https://r.example/v1/x?y=1&z".to_owned()
                ),
                ("s".to_owned(), "a b+c".to_owned())
            ]
        );
        assert_eq!(
            parse_query("a=%zz&b=%4"),
            vec![("a".into(), "%zz".into()), ("b".into(), "%4".into())]
        );
    }

    #[test]
    fn the_callback_page_escapes_what_it_shows() {
        let p = String::from_utf8(callback_page(&app_name(), &Ok("<b>@x".into()))).unwrap();
        assert!(p.contains("&lt;b&gt;@x") && !p.contains("<b>@x"));
        assert!(!p.contains("<script"));
    }
}
