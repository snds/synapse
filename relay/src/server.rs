//! The relay server (Stage L item L5.10; plan 18 §6.5; D256, D257; security review LS12, LS19).
//!
//! - **Store and forward.** A device leaves a sealed frame in another device's mailbox. That device
//!   takes it later. Taken frames are deleted; frames nobody takes are deleted after
//!   [`Config::frames_days`].
//! - **Git bundles** (D257). A device leaves sealed git bundles for another, so two devices that are
//!   never online together still sync. A workspace turns them off when it has a git remote.
//! - **Web Push.** When a sender asks, the phone gets a push that says a kind word and a count.
//! - **Caps** (LS19). A cap per workspace on everything it holds, a cap per frame and per bundle,
//!   a cap on frames waiting in one mailbox, and request rates per address and per device.
//! - **Who may do what.** Only a workspace's members may leave frames in it, and only a mailbox's
//!   own device may take from it, each proved by a signature over a fresh challenge.
//! - **Pairing's meeting place** (L5.13). A device that is pairing has no key the relay knows yet,
//!   so pairing's messages go to names only the two devices can work out (`pair-<id>-d`, `-p`),
//!   held in memory for [`proto::PAIR_SECS`], at most [`proto::PAIR_WAITING`] each, and only in
//!   pairing's sealed shapes ([`proto::check_pairing`]).

use std::collections::HashMap;
use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Serialize;
use tiny_http::{Header, Request, Response, Server};

use crate::db::{Db, Full};
use crate::proto::{self, About, Admit, Created, Limits, NewWorkspace, Problem, PushNote};
use crate::push::{self, Sender, Sent, Vapid};

const MIB: u64 = 1024 * 1024;

/// How the relay runs. [`Config::default`] is the hosted relay's setting.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where its database lives.
    pub data: PathBuf,
    pub listen: SocketAddr,
    /// `true` for Synapse's hosted relay (D256), `false` for a home server (D258).
    pub hosted: bool,
    /// Everything one workspace may hold at once: frames and bundles.
    pub workspace_bytes: u64,
    /// The largest frame. Never above the hub's own [`sy_hub::seal::FRAME_MAX`].
    pub frame_bytes: u64,
    /// The largest single bundle part. Never above [`sy_hub::seal::FRAME_MAX`]; larger bundles go
    /// in parts (`client::Client::send_bundle`).
    pub bundle_bytes: u64,
    /// The most frames waiting in one mailbox.
    pub mailbox_frames: u64,
    /// Whether this relay keeps git bundles at all.
    pub bundles: bool,
    pub frames_days: u64,
    pub bundles_days: u64,
    /// Requests per minute from one address, and from one device.
    pub requests_per_minute: u64,
    /// New workspaces per hour from one address.
    pub creates_per_hour: u64,
    /// The most workspaces this relay holds.
    pub max_workspaces: u64,
    /// When set, making a workspace needs this code.
    pub invite: Option<String>,
    /// Read the caller's address from `CF-Connecting-IP` or `X-Forwarded-For`: only behind a
    /// tunnel or proxy that sets them.
    pub trust_forwarded: bool,
    /// The VAPID subject: a `mailto:` or `https:` address push services can reach the operator at.
    pub push_subject: String,
    /// The push services' hosts subscriptions may name.
    pub push_hosts: Vec<String>,
    /// Allow plain-HTTP push addresses (tests only).
    pub push_insecure: bool,
    /// How long a challenge stays good.
    pub challenge_secs: u64,
    /// Threads answering requests.
    pub threads: usize,
    /// A home relay's address from outside, through a tunnel (`https://…`), told to the desktop
    /// when it links so it can reach the relay away from home (L5.11).
    pub public_url: Option<String>,
    /// How long after starting a home relay that isn't linked yet may be linked from the local
    /// network with no code (L5.11, D270). 0 turns this off, so linking always needs the code.
    pub lan_link_secs: u64,
    /// Count loopback as the local network for linking (tests only: on a server, loopback can be a
    /// tunnel's own end).
    pub lan_loopback: bool,
    /// The phone web app's built files (`pwa/dist`, L5.14). When set, the relay serves them at
    /// every path outside `/v1/` and `/healthz`, so a scanned QR opens the app from the relay.
    pub pwa: Option<PathBuf>,
    /// The update helper for server apps (L5.12): a home relay only, and only when the person
    /// turns it on. `None` is off.
    pub updates: Option<crate::updates::Helper>,
    /// Other products' service apps, shown read-only in Devices → Home server (X15e).
    pub service_apps: Vec<crate::updates::views::ServiceApp>,
    /// Single sign-on for the fallback sign-in page (L5.16, D260): a home relay only, and only
    /// when its owner sets it up. `None` is off.
    pub sso: Option<crate::signin::Sso>,
    /// Failed sign-in attempts from one address before sign-in locks there (LS16).
    pub signin_fails: u32,
    /// How long that lock lasts, and the window the failures count in, in seconds.
    pub signin_lock_secs: u64,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            data: PathBuf::from("relay-data"),
            listen: SocketAddr::from(([0, 0, 0, 0], 18787)),
            hosted: true,
            workspace_bytes: 256 * MIB,
            frame_bytes: sy_hub::seal::FRAME_MAX as u64,
            bundle_bytes: sy_hub::seal::FRAME_MAX as u64,
            mailbox_frames: sy_hub::links::INBOX_MAX as u64,
            bundles: true,
            frames_days: 30,
            bundles_days: 90,
            requests_per_minute: 600,
            creates_per_hour: 10,
            max_workspaces: 1_000_000,
            invite: None,
            trust_forwarded: false,
            push_subject: "mailto:relay@synapse.invalid".to_owned(),
            push_hosts: push::PUSH_HOSTS.iter().map(|s| (*s).to_owned()).collect(),
            push_insecure: false,
            challenge_secs: proto::CHALLENGE_SECS,
            threads: 8,
            public_url: None,
            lan_link_secs: 30 * 60,
            lan_loopback: false,
            pwa: None,
            updates: None,
            service_apps: Vec::new(),
            sso: None,
            signin_fails: crate::signin::FAILS,
            signin_lock_secs: crate::signin::LOCK_SECS,
        }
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

/// Token buckets, one per key.
struct Buckets {
    per: f64,
    burst: f64,
    map: Mutex<HashMap<String, (f64, Instant)>>,
}

impl Buckets {
    /// `n` requests every `window`, with bursts up to `n`.
    fn new(n: u64, window: Duration) -> Buckets {
        let n = n.max(1) as f64;
        Buckets {
            per: n / window.as_secs_f64(),
            burst: n,
            map: Mutex::default(),
        }
    }

    /// Takes one token for `key`. On refusal, the seconds until one is free.
    fn take(&self, key: &str) -> Result<(), u64> {
        let mut m = lock(&self.map);
        if m.len() > 100_000 {
            // Bounded memory: under a flood of new addresses, start over.
            m.clear();
        }
        let t = Instant::now();
        let (tokens, last) = m.entry(key.to_owned()).or_insert((self.burst, t));
        *tokens = (*tokens + t.duration_since(*last).as_secs_f64() * self.per).min(self.burst);
        *last = t;
        if *tokens >= 1.0 {
            *tokens -= 1.0;
            Ok(())
        } else {
            Err(((1.0 - *tokens) / self.per).ceil() as u64)
        }
    }
}

struct Job {
    ws: String,
    dev: String,
    kind: String,
    count: u64,
}

/// Pairing messages waiting under one name, with when the name was first used.
type Waiting = (Instant, Vec<Vec<u8>>);

struct State {
    cfg: Config,
    db: Db,
    vapid: Vapid,
    challenges: Mutex<HashMap<String, Instant>>,
    by_ip: Buckets,
    by_device: Buckets,
    creates: Buckets,
    push_tx: SyncSender<Job>,
    swept: Mutex<Instant>,
    /// When the relay started: a home relay's local-network linking window counts from here.
    started: Instant,
    /// Held while a home relay is being linked, so two devices can't both link it.
    linking: Mutex<()>,
    /// Pairing's messages by name, with when the name was first used (L5.13). Memory only.
    pairs: Mutex<HashMap<String, Waiting>>,
    /// The fallback sign-in page's state (L5.16): attempts, single sign-ons, waiting requests.
    signin: crate::signin::SignIn,
    /// Sign-in calls per minute from one address (LS16), on top of `by_ip`.
    signin_rate: Buckets,
}

/// A refusal: a status and a sentence.
struct Fail(u16, String);

impl Fail {
    fn new(code: u16, why: impl Into<String>) -> Fail {
        Fail(code, why.into())
    }
}

impl From<String> for Fail {
    fn from(e: String) -> Fail {
        Fail(500, e)
    }
}

enum Reply {
    Json(u16, Vec<u8>),
    Bytes(Vec<u8>),
    /// A file of the phone web app: its type, whether it may be cached, and its bytes.
    File(&'static str, bool, Vec<u8>),
}

/// A file of the phone web app (L5.14), for a path outside the API. Only files inside the folder
/// are served; a path with no file extension (`/pair`, `/sessions`) gets `index.html`, so the app
/// routes it. Hashed build files may be cached for a year; the page and the service worker never.
fn pwa_file(dir: &std::path::Path, path: &str) -> Result<Reply, Fail> {
    let rel = path.trim_start_matches('/');
    let bad = !rel.is_empty()
        && rel
            .split('/')
            .any(|p| p.is_empty() || p.starts_with('.') || p.contains('\\') || p.contains('%'));
    if bad {
        return Err(Fail::new(404, "not found"));
    }
    let last = rel.rsplit('/').next().unwrap_or("");
    let (file, ext) = match last.rsplit_once('.') {
        Some((_, e)) if !rel.is_empty() => (rel.to_owned(), e.to_ascii_lowercase()),
        _ => ("index.html".to_owned(), "html".to_owned()),
    };
    let ctype = match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => return Err(Fail::new(404, "not found")),
    };
    let root = dir
        .canonicalize()
        .map_err(|_| Fail::new(404, "not found"))?;
    let full = root
        .join(&file)
        .canonicalize()
        .map_err(|_| Fail::new(404, "not found"))?;
    if !full.starts_with(&root) || !full.is_file() {
        return Err(Fail::new(404, "not found"));
    }
    let bytes = std::fs::read(&full).map_err(|_| Fail::new(404, "not found"))?;
    Ok(Reply::File(ctype, file.starts_with("assets/"), bytes))
}

fn json<T: Serialize>(code: u16, v: &T) -> Result<Reply, Fail> {
    Ok(Reply::Json(
        code,
        serde_json::to_vec(v).map_err(|e| e.to_string())?,
    ))
}

fn parse<'a, T: serde::Deserialize<'a>>(body: &'a [u8]) -> Result<T, Fail> {
    serde_json::from_slice(body).map_err(|e| Fail::new(400, format!("a malformed request: {e}")))
}

/// A running relay. Dropping it stops it.
pub struct Relay {
    addr: SocketAddr,
    server: Arc<Server>,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
    pusher: Option<JoinHandle<()>>,
    state: Option<Arc<State>>,
    push_key: String,
    link_code: Option<String>,
}

impl Relay {
    /// Opens the database, makes the VAPID key once, and starts answering on `cfg.listen`.
    pub fn start(mut cfg: Config) -> Result<Relay, String> {
        let max = sy_hub::seal::FRAME_MAX as u64;
        cfg.frame_bytes = cfg.frame_bytes.min(max);
        cfg.bundle_bytes = cfg.bundle_bytes.min(max);
        let db = Db::open(&cfg.data)?;
        let vapid = match db.meta("vapid")? {
            Some(hex) => Vapid::from_secret(
                p256::SecretKey::from_slice(&unhex(&hex).ok_or("the VAPID key is damaged")?)
                    .map_err(|_| "the VAPID key is damaged")?,
            ),
            None => {
                let v = Vapid::from_secret(push::new_secret()?);
                db.set_meta("vapid", &hex(&v.secret_bytes()))?;
                v
            }
        };
        let push_key = vapid.public_b64u();
        let link_code = if cfg.hosted {
            None
        } else {
            home_link_code(&db, cfg.invite.as_deref())?
        };
        let server = Arc::new(
            Server::http(cfg.listen).map_err(|e| format!("listen on {}: {e}", cfg.listen))?,
        );
        let addr = server
            .server_addr()
            .to_ip()
            .ok_or("the relay isn't on an IP address")?;
        let (push_tx, push_rx) = std::sync::mpsc::sync_channel(1_024);
        if let Some(sso) = &cfg.sso {
            if cfg.hosted {
                return Err("single sign-on is for a home relay (--home)".to_owned());
            }
            sso.check()?;
        }
        let (cfg_fails, cfg_lock) = (cfg.signin_fails, cfg.signin_lock_secs);
        let minute = Duration::from_secs(60);
        let state = Arc::new(State {
            by_ip: Buckets::new(cfg.requests_per_minute, minute),
            by_device: Buckets::new(cfg.requests_per_minute, minute),
            creates: Buckets::new(cfg.creates_per_hour, Duration::from_secs(3_600)),
            cfg,
            db,
            vapid,
            challenges: Mutex::default(),
            push_tx,
            swept: Mutex::new(Instant::now()),
            started: Instant::now(),
            linking: Mutex::default(),
            pairs: Mutex::default(),
            signin: crate::signin::SignIn::new(cfg_fails, cfg_lock),
            signin_rate: Buckets::new(crate::signin::PER_MINUTE, minute),
        });
        let stop = Arc::new(AtomicBool::new(false));
        let workers = (0..state.cfg.threads.max(1))
            .map(|_| {
                let (server, stop, state) = (server.clone(), stop.clone(), state.clone());
                std::thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        if let Ok(Some(req)) = server.recv_timeout(Duration::from_millis(200)) {
                            answer(&state, req);
                        }
                    }
                })
            })
            .collect();
        let pusher = {
            let state = state.clone();
            let sender = Sender::new(
                &state.cfg.push_subject,
                state.cfg.push_hosts.clone(),
                state.cfg.push_insecure,
            );
            let weak = Arc::downgrade(&state);
            drop(state);
            Some(std::thread::spawn(move || pushes(&weak, &sender, &push_rx)))
        };
        Ok(Relay {
            addr,
            server,
            stop,
            workers,
            pusher,
            state: Some(state),
            push_key,
            link_code,
        })
    }

    /// A home relay's link code while it isn't linked to a workspace: the one thing a person
    /// copies from the server when the desktop can't link it by itself. None once linked, and for
    /// the hosted relay.
    pub fn link_code(&self) -> Option<&str> {
        self.link_code.as_deref()
    }

    pub fn address(&self) -> SocketAddr {
        self.addr
    }

    /// The relay's address as a URL, for clients on this machine.
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// The VAPID public key, base64url.
    pub fn push_key(&self) -> &str {
        &self.push_key
    }

    /// Serves until the process ends.
    pub fn wait(mut self) {
        for w in std::mem::take(&mut self.workers) {
            let _ = w.join();
        }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for _ in 0..self.workers.len() {
            self.server.unblock();
        }
        for w in std::mem::take(&mut self.workers) {
            let _ = w.join();
        }
        // The last strong handle goes, the push queue closes, and the pusher ends.
        self.state.take();
        if let Some(p) = self.pusher.take() {
            let _ = p.join();
        }
    }
}

fn pushes(state: &std::sync::Weak<State>, sender: &Sender, rx: &Receiver<Job>) {
    while let Ok(job) = rx.recv() {
        let Some(st) = state.upgrade() else { return };
        let Ok(Some(sub)) = st.db.subscription(&job.ws, &job.dev) else {
            continue;
        };
        let note = PushNote {
            v: 1,
            kind: job.kind,
            count: job.count,
        };
        if sender.send(&st.vapid, &sub, &note, now()) == Sent::Gone {
            let _ = st.db.unsubscribe(&job.ws, &job.dev);
        }
    }
}

fn client_ip(req: &Request, trust_forwarded: bool) -> String {
    if trust_forwarded {
        for name in ["CF-Connecting-IP", "X-Forwarded-For"] {
            if let Some(v) = header(req, name)
                && let Some(first) = v.split(',').next()
                && let Ok(ip) = first.trim().parse::<IpAddr>()
            {
                return ip.to_string();
            }
        }
    }
    req.remote_addr()
        .map_or_else(|| "unknown".to_owned(), |a| a.ip().to_string())
}

fn header(req: &Request, name: &str) -> Option<String> {
    req.headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().to_owned())
}

fn answer(state: &State, mut req: Request) {
    let ip = client_ip(&req, state.cfg.trust_forwarded);
    let result = match state.by_ip.take(&ip) {
        Err(wait) => Err((Fail::new(429, "too many requests"), Some(wait))),
        Ok(()) => read_body(state, &mut req)
            .and_then(|body| route(state, &req, &ip, &body))
            .map_err(|f| match f {
                Fail(429, why) => (Fail(429, why), Some(60)),
                f => (f, None),
            }),
    };
    let resp = match result {
        Ok(Reply::Json(code, b)) => Response::from_data(b)
            .with_status_code(code)
            .with_header(ctype("application/json")),
        Ok(Reply::Bytes(b)) => {
            Response::from_data(b).with_header(ctype("application/octet-stream"))
        }
        Ok(Reply::File(t, cache, b)) => Response::from_data(b)
            .with_header(ctype(t))
            .with_header(
                Header::from_bytes(
                    "Cache-Control",
                    if cache {
                        "public, max-age=31536000, immutable"
                    } else {
                        "no-cache"
                    },
                )
                .expect("a fixed header is valid"),
            )
            .with_header(
                Header::from_bytes("X-Content-Type-Options", "nosniff")
                    .expect("a fixed header is valid"),
            ),
        Err((Fail(code, why), wait)) => {
            let mut r = Response::from_data(
                serde_json::to_vec(&Problem { error: why }).unwrap_or_default(),
            )
            .with_status_code(code)
            .with_header(ctype("application/json"));
            if let Some(s) = wait
                && let Ok(h) = Header::from_bytes("Retry-After", s.to_string())
            {
                r = r.with_header(h);
            }
            r
        }
    };
    let _ = req.respond(resp);
}

fn ctype(v: &str) -> Header {
    Header::from_bytes("Content-Type", v).expect("a fixed header is valid")
}

fn read_body(state: &State, req: &mut Request) -> Result<Vec<u8>, Fail> {
    let limit = state.cfg.frame_bytes.max(state.cfg.bundle_bytes) + 64 * 1024;
    if req.body_length().is_some_and(|n| n as u64 > limit) {
        return Err(Fail::new(413, "too large"));
    }
    let mut body = Vec::new();
    req.as_reader()
        .take(limit + 1)
        .read_to_end(&mut body)
        .map_err(|_| Fail::new(400, "the request's body didn't arrive"))?;
    if body.len() as u64 > limit {
        return Err(Fail::new(413, "too large"));
    }
    Ok(body)
}

fn route(state: &State, req: &Request, ip: &str, body: &[u8]) -> Result<Reply, Fail> {
    let method = req.method().as_str().to_owned();
    let url = req.url().to_owned();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let cfg = &state.cfg;
    match (method.as_str(), parts.as_slice()) {
        ("GET", ["healthz"]) => Ok(Reply::Json(200, b"{\"ok\":true}".to_vec())),
        ("GET", ["v1", "about"]) => json(200, &about(state)),
        ("GET", ["v1", "link"]) => json(200, &link_info(state, req)?),
        ("GET", ["v1", "push", "key"]) => json(
            200,
            &serde_json::json!({ "key": state.vapid.public_b64u() }),
        ),
        ("POST", ["v1", "challenge"]) => challenge(state),
        ("POST", ["v1", "workspaces"]) => create(state, req, ip, &url, body),
        ("POST", ["v1", "pair", name]) => pair_put(state, name, body),
        ("POST", ["v1", "pair", name, "take"]) => pair_take(state, name),
        ("GET", ["v1", "signin"]) => json(200, &signin_about(state, ip)),
        ("POST", ["v1", "signin", "sso", "start"]) => {
            signin_guarded(state, ip, |s| sso_start(s, ip, body))
        }
        ("GET", ["v1", "signin", "sso", "callback"]) => sso_callback(state, ip, query),
        ("GET", ["v1", "signin", "sso", "status", handle]) => signin_guarded(state, ip, |s| {
            json(
                200,
                &s.signin
                    .status(handle)
                    .ok_or_else(|| Fail::new(404, "no such sign-in"))?,
            )
        }),
        ("POST", ["v1", "signin", "kit"]) => {
            signin_guarded(state, ip, |s| signin_kit(s, req, ip, &url, body))
        }
        ("GET", _) if parts.first() != Some(&"v1") && cfg.pwa.is_some() => pwa_file(
            cfg.pwa.as_deref().unwrap_or(std::path::Path::new(".")),
            path,
        ),
        _ => {
            let (ws, me) = authed(state, req, &method, &url, body)?;
            sweep(state);
            match (method.as_str(), parts.as_slice()) {
                ("POST", ["v1", "admit"]) => {
                    let a: Admit = parse(body)?;
                    if !proto::name_ok(&a.device) {
                        return Err(Fail::new(400, "not a device id"));
                    }
                    peer_key(&a.key).map_err(|e| Fail::new(400, e))?;
                    let added = state
                        .db
                        .admit(&ws, &a.device, &a.key, now())
                        .map_err(|e| Fail::new(409, e))?;
                    json(200, &serde_json::json!({ "added": added }))
                }
                ("POST", ["v1", "remove"]) => {
                    let r: proto::Remove = parse(body)?;
                    let removed = state.db.remove(&ws, &r.device)?;
                    json(200, &serde_json::json!({ "removed": removed }))
                }
                ("POST", ["v1", "settings"]) => {
                    let s: proto::Settings = parse(body)?;
                    state.db.set_bundles(&ws, s.bundles)?;
                    json(200, &state.db.usage(&ws, cfg.workspace_bytes)?)
                }
                ("GET", ["v1", "usage"]) => json(200, &state.db.usage(&ws, cfg.workspace_bytes)?),
                ("POST", ["v1", "mail", to]) => mail(state, &ws, &me, to, query, body),
                ("POST", ["v1", "take"]) => {
                    let (frames, more) = state.db.take(&ws, &me, 16 * MIB)?;
                    let b64 = base64::engine::general_purpose::STANDARD;
                    json(
                        200,
                        &proto::Taken {
                            frames: frames.iter().map(|f| b64.encode(f)).collect(),
                            more,
                        },
                    )
                }
                ("POST", ["v1", "bundles", to, name]) => bundle_in(state, &ws, &me, to, name, body),
                ("GET", ["v1", "bundles"]) => json(200, &state.db.bundles(&ws, &me)?),
                ("GET", ["v1", "bundles", from, name]) => state
                    .db
                    .bundle(&ws, from, &me, name)?
                    .map(Reply::Bytes)
                    .ok_or_else(|| Fail::new(404, "no such bundle")),
                ("DELETE", ["v1", "bundles", from, name]) => {
                    let gone = state.db.drop_bundle(&ws, from, &me, name)?;
                    json(200, &serde_json::json!({ "removed": gone }))
                }
                ("POST", ["v1", "push"]) => {
                    let s: proto::Subscription = parse(body)?;
                    state
                        .push_allowed(&s.endpoint)
                        .and_then(|()| push::subscription_ok(&s))
                        .map_err(|e| Fail::new(400, e))?;
                    state.db.subscribe(&ws, &me, &s)?;
                    json(200, &serde_json::json!({ "subscribed": true }))
                }
                ("DELETE", ["v1", "push"]) => {
                    let gone = state.db.unsubscribe(&ws, &me)?;
                    json(200, &serde_json::json!({ "removed": gone }))
                }
                ("POST", ["v1", "signin", "requests"]) => json(200, &state.signin.waiting(&ws)),
                ("POST", ["v1", "signin", "ask"]) => signin_ask(state, &ws, &me, body),
                ("GET", ["v1", "updates"]) => json(200, &updates_status(state)?),
                ("POST", ["v1", "updates", app, what]) => update_call(state, app, what),
                _ => Err(Fail::new(404, "no such call")),
            }
        }
    }
}

impl State {
    fn push_allowed(&self, endpoint: &str) -> Result<(), String> {
        push::endpoint_ok(endpoint, &self.cfg.push_hosts, self.cfg.push_insecure)
    }
}

/// The update helper, on a home relay that has it turned on (L5.12).
fn updates_helper(state: &State) -> Result<&crate::updates::Helper, Fail> {
    state
        .cfg
        .updates
        .as_ref()
        .filter(|_| !state.cfg.hosted)
        .ok_or_else(|| Fail::new(404, "this relay doesn't update apps"))
}

/// Every app on the home server: the ones the relay updates, then each product's service app, read
/// only (X15e). A relay with neither answers 404, as before.
fn updates_status(state: &State) -> Result<crate::updates::Updates, Fail> {
    let views = &state.cfg.service_apps;
    let mut all = match updates_helper(state) {
        Ok(h) => h.status(),
        Err(e) if views.is_empty() || state.cfg.hosted => return Err(e),
        Err(_) => crate::updates::Updates { apps: Vec::new() },
    };
    all.apps
        .extend(views.iter().map(crate::updates::views::read));
    Ok(all)
}

/// "Check for updates", "Restart to update" and "Roll back" for one server app (L5.12). Any
/// member of the relay's workspace may ask. The last two run on their own and answer at once.
fn update_call(state: &State, app: &str, what: &str) -> Result<Reply, Fail> {
    if !state.cfg.hosted && state.cfg.service_apps.iter().any(|s| s.id == app) {
        return Err(Fail::new(
            409,
            format!(
                "{app}'s updates are run by its own service app. Open its Settings → Updates to \
                 accept or roll back."
            ),
        ));
    }
    let h = updates_helper(state)?;
    if !h.knows(app) {
        return Err(Fail::new(
            404,
            format!("{app}: not an app this server updates"),
        ));
    }
    match what {
        "check" => json(200, &h.check(app).map_err(|e| Fail::new(502, e))?),
        "update" => json(202, &h.start_update(app).map_err(|e| Fail::new(409, e))?),
        "rollback" => json(202, &h.start_rollback(app).map_err(|e| Fail::new(409, e))?),
        _ => Err(Fail::new(404, "no such call")),
    }
}

fn about(state: &State) -> About {
    let c = &state.cfg;
    let mut sees = vec![
        "Which devices are in each workspace, and their public keys.".to_owned(),
        "Which device leaves something for which, when, and how large it is.".to_owned(),
        "The network address each request comes from.".to_owned(),
        "A phone's push address, and how many notifications of each kind wait for it.".to_owned(),
    ];
    if c.hosted {
        sees.push(
            "This is Synapse's hosted relay: Synapse runs it and can see the above.".to_owned(),
        );
    } else {
        sees.push(
            "This is your own relay: only whoever runs your server can see the above.".to_owned(),
        );
    }
    About {
        v: proto::VERSION,
        kind: if c.hosted { "hosted" } else { "home" }.to_owned(),
        bundles: c.bundles,
        invite: c.invite.is_some(),
        sees,
        never_sees: vec![
            "What any frame or git bundle says: each is sealed on your device for one other device.".to_owned(),
            "Any device's private key.".to_owned(),
            "Your files, diffs, prompts, transcripts, approvals or credentials.".to_owned(),
        ],
        limits: Limits {
            workspace_bytes: c.workspace_bytes,
            frame_bytes: c.frame_bytes,
            bundle_bytes: c.bundle_bytes,
            mailbox_frames: c.mailbox_frames,
            requests_per_minute: c.requests_per_minute,
            frames_kept_days: c.frames_days,
            bundles_kept_days: c.bundles_days,
        },
        push_key: state.vapid.public_b64u(),
    }
}

fn challenge(state: &State) -> Result<Reply, Fail> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| e.to_string())?;
    let c = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw);
    let mut m = lock(&state.challenges);
    let t = Instant::now();
    if m.len() >= 50_000 {
        m.retain(|_, until| *until > t);
        if m.len() >= 50_000 {
            return Err(Fail::new(429, "too many challenges waiting"));
        }
    }
    m.insert(c.clone(), t + Duration::from_secs(state.cfg.challenge_secs));
    json(
        200,
        &proto::Challenge {
            challenge: c,
            seconds: state.cfg.challenge_secs,
        },
    )
}

/// Uses up a challenge: it must exist and be in time.
fn spend(state: &State, c: &str) -> Result<(), Fail> {
    match lock(&state.challenges).remove(c) {
        Some(until) if until > Instant::now() => Ok(()),
        _ => Err(Fail::new(401, "a challenge is unknown, used or expired")),
    }
}

fn peer_key(b64: &str) -> Result<VerifyingKey, String> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| "a device key isn't base64")?;
    let bytes: [u8; 32] = raw
        .try_into()
        .map_err(|_| "an ed25519 public key is 32 bytes")?;
    let vk = VerifyingKey::from_bytes(&bytes).map_err(|_| "not an ed25519 public key")?;
    if vk.is_weak() {
        return Err("a device key is weak".to_owned());
    }
    Ok(vk)
}

#[allow(clippy::too_many_arguments)]
fn verify(
    vk: &VerifyingKey,
    sig_b64: &str,
    method: &str,
    url: &str,
    ws: &str,
    dev: &str,
    ch: &str,
    body: &[u8],
) -> Result<(), Fail> {
    let sig = base64::engine::general_purpose::STANDARD
        .decode(sig_b64)
        .ok()
        .and_then(|b| Signature::from_slice(&b).ok())
        .ok_or_else(|| Fail::new(401, "a malformed signature"))?;
    vk.verify_strict(&proto::auth_message(method, url, ws, dev, ch, body), &sig)
        .map_err(|_| Fail::new(401, "the signature doesn't verify"))
}

fn creds(req: &Request) -> Result<(String, String, String), Fail> {
    let need = |n| header(req, n).ok_or_else(|| Fail::new(401, format!("{n} is missing")));
    Ok((
        need(proto::H_DEVICE)?,
        need(proto::H_CHALLENGE)?,
        need(proto::H_SIGNATURE)?,
    ))
}

/// Checks a request's signature. Returns its workspace and device.
fn authed(
    state: &State,
    req: &Request,
    method: &str,
    url: &str,
    body: &[u8],
) -> Result<(String, String), Fail> {
    let ws = header(req, proto::H_WORKSPACE)
        .ok_or_else(|| Fail::new(401, format!("{} is missing", proto::H_WORKSPACE)))?;
    let (dev, ch, sig) = creds(req)?;
    if !proto::name_ok(&ws) || !proto::name_ok(&dev) {
        return Err(Fail::new(401, "not a workspace or device id"));
    }
    spend(state, &ch)?;
    let key = state
        .db
        .key(&ws, &dev)?
        .ok_or_else(|| Fail::new(401, "not a member of that workspace"))?;
    let vk = peer_key(&key)?;
    verify(&vk, &sig, method, url, &ws, &dev, &ch, body)?;
    state
        .by_device
        .take(&format!("{ws}/{dev}"))
        .map_err(|_| Fail::new(429, "too many requests from this device"))?;
    Ok((ws, dev))
}

fn create(state: &State, req: &Request, ip: &str, url: &str, body: &[u8]) -> Result<Reply, Fail> {
    let n: NewWorkspace = parse(body)?;
    let (dev, ch, sig) = creds(req)?;
    if dev != n.device || !proto::name_ok(&dev) {
        return Err(Fail::new(400, "not a device id"));
    }
    spend(state, &ch)?;
    let vk = peer_key(&n.key).map_err(|e| Fail::new(400, e))?;
    // Proof that the caller holds the key it names.
    verify(&vk, &sig, "POST", url, "", &dev, &ch, body)?;
    // A home relay belongs to one workspace: the first device to link it, with its link code or
    // from the local network while the window is open (L5.11, D270).
    let _linking = (!state.cfg.hosted).then(|| lock(&state.linking));
    if state.cfg.hosted {
        if let Some(code) = &state.cfg.invite
            && n.invite.as_deref() != Some(code.as_str())
        {
            return Err(Fail::new(403, "this relay needs an invite code"));
        }
    } else {
        if state.db.meta(OWNER)?.is_some() {
            return Err(Fail::new(
                409,
                "this relay is already linked: pair with a trusted device",
            ));
        }
        let code_ok = match (state.db.meta(LINK_CODE)?, n.invite.as_deref()) {
            (Some(code), Some(given)) => same(&code, &proto::link_code_norm(given)),
            _ => false,
        };
        if !code_ok && !nearby(state, req) {
            return Err(Fail::new(403, "this relay needs its link code"));
        }
    }
    state
        .creates
        .take(ip)
        .map_err(|_| Fail::new(429, "too many new workspaces from this address"))?;
    if state.db.workspaces()? >= state.cfg.max_workspaces {
        return Err(Fail::new(507, "this relay is full"));
    }
    let mut raw = [0u8; 16];
    getrandom::fill(&mut raw).map_err(|e| e.to_string())?;
    let ws = format!("w{}", hex(&raw));
    state.db.create(&ws, &dev, &n.key, now())?;
    if !state.cfg.hosted {
        state.db.set_meta(OWNER, &ws)?;
        state.db.del_meta(LINK_CODE)?;
    }
    json(201, &Created { workspace: ws })
}

/// Meta keys of a home relay: its link code until it is linked, then the workspace that owns it.
const LINK_CODE: &str = "link_code";
const OWNER: &str = "owner";

/// The link code's alphabet: Crockford's base32, without letters people misread.
const CODE_ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A home relay's link code: the operator's own (`--invite`), else one made on first start and
/// kept until the relay is linked. None once linked.
fn home_link_code(db: &Db, given: Option<&str>) -> Result<Option<String>, String> {
    if db.meta(OWNER)?.is_some() {
        return Ok(None);
    }
    if let Some(code) = given {
        let code = proto::link_code_norm(code);
        if code.len() < 8 {
            return Err("a link code needs at least 8 letters or digits".to_owned());
        }
        db.set_meta(LINK_CODE, &code)?;
        return Ok(Some(code));
    }
    if let Some(code) = db.meta(LINK_CODE)? {
        return Ok(Some(code));
    }
    // 20 characters of base32: 100 bits.
    let mut raw = [0u8; 20];
    getrandom::fill(&mut raw).map_err(|e| e.to_string())?;
    let code: String = raw
        .iter()
        .map(|b| char::from(CODE_ALPHABET[usize::from(b % 32)]))
        .collect();
    db.set_meta(LINK_CODE, &code)?;
    Ok(Some(code))
}

/// Compares two codes in time that doesn't depend on where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Headers a proxy or tunnel adds. A request with any of them came from somewhere else, whatever
/// address it arrives from.
const FORWARDED: &[&str] = &[
    "forwarded",
    "x-forwarded-",
    "x-real-ip",
    "x-client-ip",
    "x-original-forwarded-for",
    "true-client-ip",
    "cf-",
    "tailscale-",
    "fly-",
    "via",
];

/// Whether this request may link a home relay with no code (D270): the relay isn't linked yet, its
/// first-start window is open, and the request comes straight from the local network, with no sign
/// of a proxy or tunnel in between.
fn nearby(state: &State, req: &Request) -> bool {
    let c = &state.cfg;
    if c.hosted || c.lan_link_secs == 0 {
        return false;
    }
    if state.started.elapsed() >= Duration::from_secs(c.lan_link_secs) {
        return false;
    }
    if !matches!(state.db.meta(OWNER), Ok(None)) {
        return false;
    }
    let proxied = req.headers().iter().any(|h| {
        let name = h.field.as_str().as_str().to_ascii_lowercase();
        FORWARDED
            .iter()
            .any(|f| name == *f || (f.ends_with('-') && name.starts_with(f)))
    });
    if proxied {
        return false;
    }
    // The socket's own peer, never a forwarded address.
    req.remote_addr().is_some_and(|a| {
        let ip = a.ip().to_canonical();
        proto::private_ip(&ip) || (c.lan_loopback && ip.is_loopback())
    })
}

fn link_info(state: &State, req: &Request) -> Result<proto::LinkInfo, Fail> {
    let home = !state.cfg.hosted;
    Ok(proto::LinkInfo {
        v: proto::VERSION,
        kind: if home { "home" } else { "hosted" }.to_owned(),
        linked: home && state.db.meta(OWNER)?.is_some(),
        nearby: home && nearby(state, req),
        relay: state.vapid.public_b64u(),
        public_url: state.cfg.public_url.clone(),
    })
}

/// The one query a mail call takes: `notify=<kind>`, from a closed list.
fn notify_kind(query: &str) -> Result<Option<String>, Fail> {
    if query.is_empty() {
        return Ok(None);
    }
    match query.split_once('=') {
        Some(("notify", k)) if proto::NOTIFY_KINDS.contains(&k) => Ok(Some(k.to_owned())),
        _ => Err(Fail::new(
            400,
            "notify must be one of approval, session or message",
        )),
    }
}

fn member(state: &State, ws: &str, me: &str, other: &str) -> Result<(), Fail> {
    if !proto::name_ok(other) {
        return Err(Fail::new(400, "not a device id"));
    }
    if other == me {
        return Err(Fail::new(400, "a device can't send to itself"));
    }
    if state.db.key(ws, other)?.is_none() {
        return Err(Fail::new(404, "no such device in this workspace"));
    }
    Ok(())
}

fn full(f: &Full) -> Fail {
    match f {
        Full::Workspace => Fail::new(507, "this workspace is at its size cap"),
        Full::Mailbox => Fail::new(507, "that mailbox is full"),
    }
}

fn mail(
    state: &State,
    ws: &str,
    me: &str,
    to: &str,
    query: &str,
    body: &[u8],
) -> Result<Reply, Fail> {
    let cfg = &state.cfg;
    member(state, ws, me, to)?;
    let kind = notify_kind(query)?;
    if body.len() as u64 > cfg.frame_bytes {
        return Err(Fail::new(413, "a frame is too large"));
    }
    proto::check_sealed(body, me, to).map_err(|e| Fail::new(400, e))?;
    let count = state
        .db
        .put(
            ws,
            me,
            to,
            kind.as_deref(),
            body,
            now(),
            cfg.workspace_bytes,
            cfg.mailbox_frames,
        )?
        .map_err(|f| full(&f))?;
    if let Some(kind) = kind {
        // A full queue drops the push: the next one carries the count again.
        let _ = state.push_tx.try_send(Job {
            ws: ws.to_owned(),
            dev: to.to_owned(),
            kind,
            count,
        });
    }
    json(201, &serde_json::json!({ "left": true }))
}

fn bundle_in(
    state: &State,
    ws: &str,
    me: &str,
    to: &str,
    name: &str,
    body: &[u8],
) -> Result<Reply, Fail> {
    let cfg = &state.cfg;
    if !cfg.bundles || !state.db.bundles_on(ws)? {
        return Err(Fail::new(403, "git bundles are off for this workspace"));
    }
    member(state, ws, me, to)?;
    if !proto::name_ok(name) {
        return Err(Fail::new(400, "not a bundle name"));
    }
    if body.len() as u64 > cfg.bundle_bytes {
        return Err(Fail::new(413, "a bundle part is too large"));
    }
    proto::check_sealed(body, me, to).map_err(|e| Fail::new(400, e))?;
    state
        .db
        .put_bundle(ws, me, to, name, body, now(), cfg.workspace_bytes)?
        .map_err(|f| full(&f))?;
    json(201, &serde_json::json!({ "kept": true }))
}

// ---- The fallback sign-in page (L5.16, D260, LS16). The logic is in `crate::signin`.

fn signin_about(state: &State, ip: &str) -> crate::signin::About {
    crate::signin::About {
        v: proto::VERSION,
        sso: state
            .cfg
            .sso
            .as_ref()
            .filter(|_| !state.cfg.hosted)
            .map(|s| crate::signin::SsoAbout {
                name: s.name.clone(),
                kind: s.kind().to_owned(),
            }),
        lock: state.signin.lock_of(ip),
    }
}

/// A sign-in call: refused while this address is locked out, and at a lower rate than the rest.
fn signin_guarded(
    state: &State,
    ip: &str,
    f: impl FnOnce(&State) -> Result<Reply, Fail>,
) -> Result<Reply, Fail> {
    state.signin.open_for(ip).map_err(|(c, w)| Fail(c, w))?;
    state
        .signin_rate
        .take(ip)
        .map_err(|_| Fail::new(429, "too many sign-in calls from this address"))?;
    f(state)
}

fn sso_of(state: &State) -> Result<&crate::signin::Sso, Fail> {
    state
        .cfg
        .sso
        .as_ref()
        .filter(|_| !state.cfg.hosted)
        .ok_or_else(|| Fail::new(404, "single sign-on isn't set up on this relay"))
}

fn sso_start(state: &State, ip: &str, body: &[u8]) -> Result<Reply, Fail> {
    let sso = sso_of(state)?;
    let s: crate::signin::Start = parse(body)?;
    match state.signin.start(sso, &s.link) {
        Ok(started) => json(200, &started),
        Err((code, why)) => {
            if code == 400 {
                state.signin.failed(ip);
            }
            Err(Fail(code, why))
        }
    }
}

fn sso_callback(state: &State, ip: &str, query: &str) -> Result<Reply, Fail> {
    let sso = sso_of(state)?;
    let outcome = match state.signin.open_for(ip) {
        Err((_, why)) => Err(why),
        Ok(()) => {
            let ws = state.db.meta(OWNER)?;
            state.signin.callback(sso, ws.as_deref(), query)
        }
    };
    if outcome.is_err() {
        state.signin.failed(ip);
    }
    Ok(Reply::File(
        "text/html; charset=utf-8",
        false,
        crate::signin::callback_page(&crate::signin::app_name(), &outcome),
    ))
}

/// The recovery kit's check (LS16): the phone signs one request as the kit's fleet key. A kit
/// whose fleet key isn't a member (a retired kit, or another workspace's) is refused and counted.
/// With no workspace named (the 24 words typed alone), the fleet key's own workspace is found.
fn signin_kit(
    state: &State,
    req: &Request,
    ip: &str,
    url: &str,
    body: &[u8],
) -> Result<Reply, Fail> {
    let refused = || {
        state.signin.failed(ip);
        Fail::new(
            401,
            "This recovery kit doesn't open a workspace here: a newer kit replaced it, or it \
             belongs to another relay.",
        )
    };
    let (dev, ch, sig) = creds(req)?;
    if !dev.starts_with(sy_hub::kit::FLEET_PREFIX) || !proto::name_ok(&dev) {
        return Err(refused());
    }
    spend(state, &ch)?;
    let named = header(req, proto::H_WORKSPACE);
    let ws = match &named {
        Some(w) if proto::name_ok(w) => Some(w.clone()),
        Some(_) => None,
        None => state.db.workspace_of(&dev)?,
    };
    let Some(ws) = ws else {
        return Err(refused());
    };
    let Some(key) = state.db.key(&ws, &dev)? else {
        return Err(refused());
    };
    let vk = peer_key(&key)?;
    let signed_ws = named.as_deref().unwrap_or("");
    if verify(&vk, &sig, "POST", url, signed_ws, &dev, &ch, body).is_err() {
        return Err(refused());
    }
    json(
        200,
        &crate::signin::KitOk {
            ok: true,
            workspace: ws,
        },
    )
}

/// A paired device hands on a sign-in request it scanned, for this workspace's desktops.
fn signin_ask(state: &State, ws: &str, me: &str, body: &[u8]) -> Result<Reply, Fail> {
    let a: crate::signin::Ask = parse(body)?;
    let r = sy_hub::pair::parse_request(&a.link).map_err(|e| Fail::new(400, e))?;
    state
        .signin
        .queue(
            ws,
            crate::signin::Waiting {
                link: a.link,
                via: "device".to_owned(),
                who: me.to_owned(),
                name: r.name,
                at: now(),
            },
        )
        .map_err(|(c, w)| Fail(c, w))?;
    json(201, &serde_json::json!({ "waiting": true }))
}

/// The most pairing names held at once.
const PAIRS_MAX: usize = 10_000;

fn pair_put(state: &State, name: &str, body: &[u8]) -> Result<Reply, Fail> {
    if !proto::pair_name_ok(name) {
        return Err(Fail::new(404, "no such call"));
    }
    proto::check_pairing(body).map_err(|e| Fail::new(400, e))?;
    let mut pairs = lock(&state.pairs);
    let life = Duration::from_secs(proto::PAIR_SECS);
    pairs.retain(|_, (at, _)| at.elapsed() < life);
    if pairs.len() >= PAIRS_MAX && !pairs.contains_key(name) {
        return Err(Fail::new(507, "too many pairings at once"));
    }
    let (_, waiting) = pairs
        .entry(name.to_owned())
        .or_insert_with(|| (Instant::now(), Vec::new()));
    if waiting.len() >= proto::PAIR_WAITING {
        return Err(Fail::new(507, "that pairing mailbox is full"));
    }
    waiting.push(body.to_vec());
    json(201, &serde_json::json!({ "kept": true }))
}

fn pair_take(state: &State, name: &str) -> Result<Reply, Fail> {
    if !proto::pair_name_ok(name) {
        return Err(Fail::new(404, "no such call"));
    }
    let mut pairs = lock(&state.pairs);
    let life = Duration::from_secs(proto::PAIR_SECS);
    let taken = match pairs.get_mut(name) {
        Some((at, waiting)) if at.elapsed() < life => std::mem::take(waiting),
        _ => Vec::new(),
    };
    let b64 = base64::engine::general_purpose::STANDARD;
    json(
        200,
        &taken.iter().map(|m| b64.encode(m)).collect::<Vec<_>>(),
    )
}

fn sweep(state: &State) {
    let mut last = lock(&state.swept);
    if last.elapsed() < Duration::from_secs(60) {
        return;
    }
    *last = Instant::now();
    let t = now();
    let _ = state.db.sweep(
        t.saturating_sub(state.cfg.frames_days * 86_400),
        t.saturating_sub(state.cfg.bundles_days * 86_400),
    );
    let i = Instant::now();
    lock(&state.challenges).retain(|_, until| *until > i);
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}
