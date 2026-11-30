//! Remote context (Warpcore w6-01): the one door that lets workspace context leave this device, for
//! an agent's task that runs on another machine (a home server, a container). Off unless you turn
//! it on, and narrow when it is on.
//!
//! - **Read only, and only what a task asks for.** One method: `POST /v1/context {request}`. The
//!   router picks the skills the request matches, and the answer carries the files they load, as
//!   text. There is no way to name a file, list the workspace, or change anything.
//! - **Tailscale only.** It listens on one of this device's Tailscale addresses (100.64.0.0/10 or
//!   fd7a:115c:a1e0::/48), never on every address, and answers only the peers you allow, by their
//!   Tailscale address. Anyone else is dropped before a byte is read. Your tailnet's ACL is
//!   the second wall: see `docs/remote-context.md`.
//! - **A shared token.** `Authorization: Bearer …`, compared in constant time, from a file only you
//!   can read (`remote-context.token` in the data folder), at least 32 characters.
//! - **Work stays here.** Files whose frontmatter names a persona other than the layout's default
//!   (`personal`), files marked `remote: false`, and files under the folders you exclude are never
//!   sent. The answer says how many were held back, never which.
//! - **A glance, for Warpcore's phone app (G13).** `/v1/glance` answers the workspace's state in
//!   words and counts (`crate::glance`): never a title, a file name or a path.
//! - **Locked means nothing.** While the service is locked, the answer is 423 and no content.
//!
//! Settings (`settings.json` in the data folder, all strings):
//! - `remote_context_listen`: the address and port, such as `100.101.102.103:7414`.
//! - `remote_context_allow`: the peers' Tailscale addresses, comma separated.
//! - `remote_context_exclude`: workspace folders or globs that never leave, comma separated, such
//!   as `07-projects/acme-*, 08-knowledge/work/**`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use crate::api::Shared;

/// The token's file, in the data folder.
pub const TOKEN_FILE: &str = "remote-context.token";
/// A token shorter than this is refused: it could be guessed.
pub const TOKEN_MIN: usize = 32;
/// The most files one answer carries, and the most text.
pub const MAX_FILES: usize = 12;
pub const MAX_BYTES: usize = 240_000;
/// The most connections served at once; more are dropped.
const MAX_CONNECTIONS: usize = 4;
/// A request's head, and its body, can't be larger than these.
const MAX_HEAD: usize = 8 * 1024;
const MAX_BODY: usize = 16 * 1024;
/// The longest request text the router is given.
const MAX_REQUEST_CHARS: usize = 8_000;

/// What the listener needs, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub listen: SocketAddr,
    pub allow: Vec<IpAddr>,
    pub token: String,
    pub exclude: Vec<String>,
    /// Warpcore's Linear mirror door, `POST /v1/linear/<call>` (L8.12): off unless `remote_linear`
    /// is `"on"`.
    pub linear: bool,
    /// Warpcore's agent-app import door, `POST /v1/transcripts/<list|read>`: off unless
    /// `remote_transcripts` is `"on"`. Only personal repositories' sessions answer
    /// (`crate::transcripts`).
    pub transcripts: bool,
}

/// True for an address Tailscale gives a device: 100.64.0.0/10, or fd7a:115c:a1e0::/48.
pub fn is_tailscale(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            a == 100 && (64..128).contains(&b)
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0
        }
    }
}

fn list(value: Option<&str>) -> Vec<String> {
    value
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

impl Config {
    /// The listener's settings, checked: `None` when it's off (no `listen`), an error when it's
    /// on but unsafe or incomplete. Nothing listens unless every check passes.
    pub fn from_settings(
        listen: Option<&str>,
        allow: Option<&str>,
        exclude: Option<&str>,
        token: Option<&str>,
    ) -> Result<Option<Config>, String> {
        let Some(listen) = listen.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(None);
        };
        let listen: SocketAddr = listen
            .parse()
            .map_err(|_| format!("remote_context_listen: {listen} isn't an address and port"))?;
        if !is_tailscale(listen.ip()) {
            let ip = listen.ip();
            return Err(format!(
                "remote_context_listen: {ip} isn't a Tailscale address (100.64.0.0/10 or fd7a:115c:a1e0::/48)"
            ));
        }
        let mut peers = Vec::new();
        for peer in list(allow) {
            let ip: IpAddr = peer
                .parse()
                .map_err(|_| format!("remote_context_allow: {peer} isn't an address"))?;
            if !is_tailscale(ip) {
                return Err(format!(
                    "remote_context_allow: {ip} isn't a Tailscale address"
                ));
            }
            peers.push(ip);
        }
        if peers.is_empty() {
            return Err("remote_context_allow: name the device that may ask".into());
        }
        let token = token.map(str::trim).unwrap_or("");
        if token.chars().count() < TOKEN_MIN {
            return Err(format!(
                "{TOKEN_FILE}: needs at least {TOKEN_MIN} characters"
            ));
        }
        Ok(Some(Config {
            listen,
            allow: peers,
            token: token.to_owned(),
            exclude: list(exclude),
            linear: false,
            transcripts: false,
        }))
    }

    /// From `settings.json` and the token file in `data`. `None` when nothing there turns it on;
    /// an error, saying why, when something does but it can't be on: the file can't be read or
    /// doesn't parse, or the token or another `remote_context_*` key is there without `listen`.
    pub fn load(data: &Path) -> Result<Option<Config>, String> {
        let saved = crate::settings::read_map(&data.join("settings.json"))?;
        let get = |k: &str| saved.get(k).and_then(Value::as_str);
        let token = std::fs::read_to_string(data.join(TOKEN_FILE)).ok();
        if get("remote_context_listen").is_none_or(|s| s.trim().is_empty()) {
            let meant = token.is_some()
                || saved
                    .keys()
                    .any(|k| k.starts_with("remote_context_") && k != "remote_context_listen");
            return if meant {
                Err("settings.json has no remote_context_listen".into())
            } else {
                Ok(None)
            };
        }
        let linear = get("remote_linear") == Some("on");
        let transcripts = get("remote_transcripts") == Some("on");
        Config::from_settings(
            get("remote_context_listen"),
            get("remote_context_allow"),
            get("remote_context_exclude"),
            token.as_deref(),
        )
        .map(|c| {
            c.map(|c| Config {
                linear,
                transcripts,
                ..c
            })
        })
    }
}

/// Equal, in time that doesn't depend on where they differ.
fn same_secret(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

/// A file that may not leave: excluded by you, marked `remote: false`, or another persona's.
fn withheld(path: &str, frontmatter: Option<&Value>, persona: &str, exclude: &[String]) -> bool {
    let excluded = exclude.iter().any(|x| {
        let x = x.trim_end_matches('/');
        sy_model::layout::full_match(path, x)
            || sy_model::layout::full_match(path, &format!("{x}/**"))
    });
    if excluded {
        return true;
    }
    let Some(fm) = frontmatter else {
        return false;
    };
    let remote = fm.get("remote");
    if remote == Some(&Value::Bool(false)) || remote.and_then(Value::as_str) == Some("false") {
        return true;
    }
    match fm.get("persona") {
        None | Some(Value::Null) => false,
        Some(Value::String(p)) => {
            let p = p.trim().trim_start_matches("[[").trim_end_matches("]]");
            !p.is_empty() && !p.eq_ignore_ascii_case(persona)
        }
        // A list, or anything else: not plainly the default, so it stays.
        Some(_) => true,
    }
}

/// The context for one request: what the router picks, without what may not leave.
pub fn context(shared: &Shared, exclude: &[String], request: &str) -> Result<Value, String> {
    if shared.lock.lock().map_err(|e| e.to_string())?.locked() {
        return Ok(json!({"state": "locked"}));
    }
    let (root, rows, persona) = {
        let ix = shared.index.lock().map_err(|e| e.to_string())?;
        let persona = ix.layout().default_persona.clone();
        let rows = ix.files().map_err(|e| e.to_string())?;
        (ix.root().to_path_buf(), rows, persona)
    };
    let persona = persona.unwrap_or_else(|| "personal".into());
    let route = {
        let mut router = shared.router.lock().map_err(|e| e.to_string())?;
        router
            .get_or_insert_with(|| sy_route::Router::load(&root))
            .route(request)
    };
    let (mut files, mut left, mut held, mut bytes) = (Vec::new(), Vec::new(), 0usize, 0usize);
    for path in &route.load_set.paths {
        // Only files the index knows and types: nothing outside the workspace or that it excludes.
        let row = rows.iter().find(|r| &r.path == path && r.class == "typed");
        let Some(row) = row else {
            held += 1;
            continue;
        };
        if withheld(path, row.frontmatter.as_ref(), &persona, exclude) {
            held += 1;
            continue;
        }
        if files.len() >= MAX_FILES {
            left.push(path.clone());
            continue;
        }
        let Ok(opened) = sy_write::editor::open(&root, path) else {
            left.push(path.clone());
            continue;
        };
        if bytes + opened.text.len() > MAX_BYTES {
            left.push(path.clone());
            continue;
        }
        bytes += opened.text.len();
        let tokens = crate::views::est_tokens(opened.text.len());
        files.push(json!({"path": path, "tokens": tokens, "text": opened.text}));
    }
    // A skill's name is shown only when one of its files went: a withheld skill isn't named.
    let sent: Vec<&str> = files.iter().filter_map(|f| f["path"].as_str()).collect();
    let skills: Vec<&String> = route
        .load_set
        .matched
        .iter()
        .filter(|name| {
            sent.iter()
                .any(|p| p.split('/').any(|seg| seg == name.as_str()))
        })
        .collect();
    let state = if files.is_empty() { "none" } else { "attached" };
    Ok(json!({
        "state": state,
        "skills": skills,
        "files": files,
        "left": left,
        "withheld": held,
    }))
}

/// One HTTP answer, then the connection closes.
fn respond(out: &mut impl Write, status: u16, body: &Value) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        403 => "Forbidden",
        423 => "Locked",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    };
    let text = body.to_string();
    let len = text.len();
    let _ = write!(
        out,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {len}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{text}"
    );
    let _ = out.flush();
}

fn problem(out: &mut impl Write, status: u16, words: &str) {
    respond(out, status, &json!({"error": words}));
}

/// Serves one request on a connection from an allowed peer.
pub fn serve(shared: &Shared, config: &Config, read: impl Read, mut write: impl Write) {
    let mut reader = BufReader::new(read.take((MAX_HEAD + MAX_BODY) as u64));
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() || first.len() > MAX_HEAD {
        return;
    }
    let (mut length, mut bearer, mut seen) = (None::<usize>, None::<String>, first.len());
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(n) => seen += n,
        }
        if seen > MAX_HEAD {
            return problem(&mut write, 413, "too large");
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            return problem(&mut write, 400, "bad header");
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            length = value.parse().ok();
        } else if name.eq_ignore_ascii_case("authorization") {
            bearer = value
                .strip_prefix("Bearer ")
                .or_else(|| value.strip_prefix("bearer "))
                .map(str::to_owned);
        }
    }
    let mut parts = first.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    // The token first: without it, nothing says which paths exist.
    if !bearer.is_some_and(|b| same_secret(b.as_bytes(), config.token.as_bytes())) {
        return problem(&mut write, 401, "token");
    }
    let linear_call = target.strip_prefix("/v1/linear/").filter(|_| config.linear);
    let transcripts_call = target
        .strip_prefix("/v1/transcripts/")
        .filter(|c| config.transcripts && matches!(*c, "list" | "read"));
    // G13: the glance for Warpcore's phone app. Counts and words only, so it needs no switch.
    if target == "/v1/glance" {
        return respond(
            &mut write,
            200,
            &crate::glance::shape(
                &crate::glance::gather(shared),
                chrono::Utc::now().timestamp(),
            ),
        );
    }
    if target != "/v1/context" && linear_call.is_none() && transcripts_call.is_none() {
        return problem(&mut write, 404, "only /v1/context");
    }
    if method != "POST" {
        return problem(&mut write, 405, "POST");
    }
    let Some(length) = length.filter(|n| *n <= MAX_BODY) else {
        return problem(&mut write, 413, "body too large or unsized");
    };
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return problem(&mut write, 400, "short body");
    }
    let asked = serde_json::from_slice::<Value>(&body).ok();
    if let Some(call) = linear_call {
        return serve_linear(shared, call, asked, &mut write);
    }
    if let Some(call) = transcripts_call {
        return serve_transcripts(shared, call, asked, &mut write);
    }
    let Some(request) = asked.as_ref().and_then(|v| v["request"].as_str()) else {
        return problem(&mut write, 400, "needs {\"request\": \"…\"}");
    };
    let request: String = request.chars().take(MAX_REQUEST_CHARS).collect();
    match context(shared, &config.exclude, &request) {
        Ok(answer) if answer["state"] == "locked" => respond(&mut write, 423, &answer),
        Ok(answer) => respond(&mut write, 200, &answer),
        Err(e) => {
            eprintln!("sy-service: remote context: {e}");
            problem(&mut write, 500, "failed")
        }
    }
}

/// One Linear mirror call (L8.12). Locked means nothing goes out, as for context.
fn serve_linear(shared: &Shared, call: &str, params: Option<Value>, write: &mut impl Write) {
    let locked = shared.lock.lock().map(|l| l.locked()).unwrap_or(true);
    if locked {
        return problem(write, 423, "locked");
    }
    if !crate::linear_route::CALLS.contains(&call) {
        return problem(write, 404, "not a Linear mirror call");
    }
    let Some(params) = params else {
        return problem(write, 400, "the body isn't JSON");
    };
    let answer = crate::linear_route::beside()
        .and_then(|run| crate::linear_route::forward(call, &params, &run));
    match answer {
        Ok(v) => respond(write, 200, &v),
        Err(r) => {
            eprintln!("sy-service: linear mirror: {}", r.message);
            respond(write, r.status, &serde_json::json!({"error": r.message}))
        }
    }
}

/// One agent-app transcripts call, for Warpcore's import. Locked means nothing goes out; only
/// sessions in repositories the access policy classes personal are listed or read.
fn serve_transcripts(shared: &Shared, call: &str, params: Option<Value>, write: &mut impl Write) {
    let locked = shared.lock.lock().map(|l| l.locked()).unwrap_or(true);
    if locked {
        return problem(write, 423, "locked");
    }
    let Some(params) = params else {
        return problem(write, 400, "the body isn't JSON");
    };
    let Some(access) = sy_access::daemon::data_dir() else {
        return problem(write, 503, "no access policy here");
    };
    let walls = crate::transport::walls(&access);
    let roots = sy_session::logwatch::Roots::for_this_machine();
    match call {
        "list" => {
            let apps: Vec<String> = params["apps"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let found = crate::transcripts::list(&roots, &walls, &apps, params["since"].as_u64());
            respond(write, 200, &json!({ "sessions": found }))
        }
        _ => {
            let (Some(app), Some(id)) = (params["app"].as_str(), params["id"].as_str()) else {
                return problem(write, 400, "needs {\"app\": \"…\", \"id\": \"…\"}");
            };
            match crate::transcripts::read(&roots, &walls, app, id) {
                Some(t) => respond(write, 200, &serde_json::to_value(t).unwrap_or(Value::Null)),
                None => problem(write, 404, "no such session here"),
            }
        }
    }
}

/// The running listener. It stops when the service exits.
pub struct Remote {
    pub address: SocketAddr,
}

/// Serves `listener`, answering only `config.allow`. Separate from [`start`] so tests can bind a
/// loopback address, which [`Config`] refuses.
pub fn serve_on(shared: Arc<Shared>, config: Config, listener: TcpListener) -> Remote {
    let address = listener.local_addr().unwrap_or(config.listen);
    let busy = Arc::new(AtomicUsize::new(0));
    let config = Arc::new(config);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let peer = stream.peer_addr().map(|p| p.ip()).ok();
            if !peer.is_some_and(|ip| config.allow.contains(&ip)) {
                // Closed before anything is read, and named, so a wrong allow list shows.
                let who = peer.map_or_else(|| "unknown".into(), |ip| ip.to_string());
                eprintln!("sy-service: remote context dropped {who}: not on remote_context_allow");
                continue;
            }
            if busy.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                continue; // dropped: busy
            }
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
            let Ok(write) = stream.try_clone() else {
                continue;
            };
            busy.fetch_add(1, Ordering::SeqCst);
            let (shared, config, busy) = (shared.clone(), config.clone(), busy.clone());
            std::thread::spawn(move || {
                serve(&shared, &config, &stream, write);
                // Done writing; then read what the peer still sends (the body of a refused
                // request) before closing. Closing with input unread resets the connection, and
                // on Windows the reset throws away the answer before the peer reads it.
                let _ = stream.shutdown(std::net::Shutdown::Write);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                let _ = std::io::copy(&mut (&stream).take(MAX_BODY as u64), &mut std::io::sink());
                busy.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    Remote { address }
}

/// Starts the listener when the settings turn it on. Tailscale may come up after the service, so
/// until its address can be bound, it tries again every 30 seconds, saying why once. `say` gets
/// each change of state in a few words, for the log and the tray.
pub fn start(shared: Arc<Shared>, config: Config, say: impl Fn(String) + Send + 'static) {
    std::thread::spawn(move || {
        let mut said = false;
        loop {
            match TcpListener::bind(config.listen) {
                Ok(listener) => {
                    let remote = serve_on(shared, config, listener);
                    say(format!("Remote context: on {}", remote.address));
                    return;
                }
                Err(e) if !said => {
                    say(format!(
                        "Remote context: waiting for {} ({e})",
                        config.listen
                    ));
                    said = true;
                }
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_secs(30));
        }
    });
}

/// A client, for tests: one request, and its status and answer.
pub fn ask(address: SocketAddr, token: &str, request: &str) -> Result<(u16, Value), String> {
    let mut stream = TcpStream::connect(address).map_err(|e| e.to_string())?;
    let body = json!({"request": request}).to_string();
    let len = body.len();
    write!(
        stream,
        "POST /v1/context HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {len}\r\n\r\n{body}"
    )
    .map_err(|e| e.to_string())?;
    let mut text = String::new();
    stream
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let status = text
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or("no status")?;
    let body = text.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    Ok((status, serde_json::from_str(body).unwrap_or(Value::Null)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tailscale_addresses_count() {
        let yes = [
            "100.64.0.1",
            "100.101.102.103",
            "100.127.255.254",
            "fd7a:115c:a1e0::1",
        ];
        for ip in yes {
            assert!(is_tailscale(ip.parse().unwrap()), "{ip}");
        }
        let no = [
            "0.0.0.0",
            "127.0.0.1",
            "192.168.1.10",
            "100.63.0.1",
            "100.128.0.1",
            "::",
            "::1",
            "fd7a:115c:a1e1::1",
        ];
        for ip in no {
            assert!(!is_tailscale(ip.parse().unwrap()), "{ip}");
        }
    }

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn on(listen: &str, allow: &str, token: Option<&str>) -> Result<Option<Config>, String> {
        Config::from_settings(Some(listen), Some(allow), None, token)
    }

    #[test]
    fn settings_are_off_by_default_and_refused_when_unsafe() {
        assert_eq!(Config::from_settings(None, None, None, None), Ok(None));
        assert_eq!(Config::from_settings(Some(" "), None, None, None), Ok(None));
        assert!(on("0.0.0.0:7414", "100.64.0.2", Some(TOKEN)).is_err());
        assert!(on("[::]:7414", "100.64.0.2", Some(TOKEN)).is_err());
        assert!(on("192.168.1.5:7414", "100.64.0.2", Some(TOKEN)).is_err());
        assert!(on("100.64.0.1:7414", "", Some(TOKEN)).is_err());
        assert!(on("100.64.0.1:7414", "192.168.1.20", Some(TOKEN)).is_err());
        assert!(on("100.64.0.1:7414", "100.64.0.2", Some("short")).is_err());
        assert!(on("100.64.0.1:7414", "100.64.0.2", None).is_err());
        let good = on("100.64.0.1:7414", "100.64.0.2, 100.64.0.3", Some(TOKEN));
        let good = good.unwrap().unwrap();
        assert_eq!(good.allow.len(), 2);
        assert_eq!(good.token, TOKEN);
    }

    #[test]
    fn loading_says_why_it_stays_off() {
        let d = tempfile::tempdir().unwrap();
        let settings = d.path().join("settings.json");
        // Nothing there, or nothing about remote context: off, and nothing to say.
        assert_eq!(Config::load(d.path()), Ok(None));
        std::fs::write(&settings, r#"{"region": "en-GB"}"#).unwrap();
        assert_eq!(Config::load(d.path()), Ok(None));
        // A file that doesn't parse.
        std::fs::write(
            &settings,
            r#"{"remote_context_listen": "100.64.0.1:7414",}"#,
        )
        .unwrap();
        assert!(
            Config::load(d.path())
                .unwrap_err()
                .contains("doesn't parse")
        );
        // The other keys or the token without listen: it was meant to be on.
        std::fs::write(&settings, r#"{"remote_context_allow": "100.64.0.2"}"#).unwrap();
        assert!(
            Config::load(d.path())
                .unwrap_err()
                .contains("no remote_context_listen")
        );
        std::fs::write(&settings, "{}").unwrap();
        std::fs::write(d.path().join(TOKEN_FILE), TOKEN).unwrap();
        assert!(
            Config::load(d.path())
                .unwrap_err()
                .contains("no remote_context_listen")
        );
        // All there: on.
        std::fs::write(
            &settings,
            r#"{"remote_context_listen": "100.64.0.1:7414", "remote_context_allow": "100.64.0.2"}"#,
        )
        .unwrap();
        assert!(Config::load(d.path()).unwrap().is_some());
    }

    #[test]
    fn secrets_compare_whole() {
        assert!(same_secret(b"abc", b"abc"));
        assert!(!same_secret(b"abc", b"abd"));
        assert!(!same_secret(b"abc", b"abcd"));
        assert!(!same_secret(b"", b"a"));
        assert!(!same_secret(b"a", b""));
    }

    #[test]
    fn work_and_marked_files_are_withheld() {
        let ex = vec![
            "07-projects/acme".to_owned(),
            "08-knowledge/*-work".to_owned(),
        ];
        let held = |path: &str, fm: Option<Value>| withheld(path, fm.as_ref(), "personal", &ex);
        assert!(!held("03-skills/a/SKILL.md", None));
        assert!(held("07-projects/acme/notes.md", None));
        assert!(held("08-knowledge/acme-work/x.md", None));
        assert!(!held("07-projects/acme-other/x.md", None));
        assert!(held("a.md", Some(json!({"persona": "work"}))));
        assert!(held("a.md", Some(json!({"persona": "[[employer]]"}))));
        assert!(!held("a.md", Some(json!({"persona": "[[personal]]"}))));
        assert!(held("a.md", Some(json!({"persona": ["personal", "work"]}))));
        assert!(held("a.md", Some(json!({"remote": false}))));
        assert!(!held("a.md", Some(json!({"remote": true}))));
    }
}
