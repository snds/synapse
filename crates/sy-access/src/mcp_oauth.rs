//! MCP sign-in (Stage 4, item 12): OAuth 2.1 the way the MCP spec asks for it, so a hosted MCP
//! server (Linear's, first) can be used without pasting a token.
//!
//! 1. **Discovery:** the server's protected-resource metadata (RFC 9728) names its authorization
//!    server; that server's metadata (RFC 8414, or OpenID's) names the endpoints.
//! 2. **Registration:** a public client registered on the spot (RFC 7591), with a loopback
//!    redirect (RFC 8252). Nothing about the client is secret.
//! 3. **Authorization:** the browser opens the sign-in page with PKCE (S256), a random `state`
//!    and the server as `resource` (RFC 8707). The answer comes back to a one-shot listener on
//!    127.0.0.1, which checks `state`.
//! 4. **Tokens:** the code is swapped for an access token and, usually, a refresh token.
//!
//! Every endpoint must be https, except on the loopback address (tests, a local server). Tokens
//! are [`Secret`]s: never printed, never logged, never on disk. The access process holds them in
//! memory until secure storage (item 6), and [`refresh`] renews them.

use crate::signin::Secret;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

/// How long the browser has to come back.
pub const WAIT: Duration = Duration::from_secs(300);

/// The endpoints sign-in needs, found by discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    /// The MCP server itself: the `resource` every token is for.
    pub resource: String,
    pub issuer: String,
    pub authorize: String,
    pub token: String,
    pub register: String,
}

/// What a sign-in or a refresh gives back.
pub struct Grant {
    pub access: Secret,
    pub refresh: Option<Secret>,
    /// Unix seconds; None when the server didn't say.
    pub expires_at: Option<i64>,
    pub client_id: String,
    pub token_endpoint: String,
    pub resource: String,
}

impl std::fmt::Debug for Grant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Grant")
            .field("expires_at", &self.expires_at)
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

/// https, or http only to the loopback address.
pub fn safe_url(u: &str) -> bool {
    if u.starts_with("https://") {
        return true;
    }
    let Some(rest) = u.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split(['/', '?']).next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
    matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

/// `https://host:port` of a URL.
fn origin(u: &str) -> Option<&str> {
    let after = u.find("://")? + 3;
    let end = u[after..].find('/').map_or(u.len(), |i| after + i);
    Some(&u[..end])
}

/// The path of a URL, without its query, and without a trailing slash.
fn path_of(u: &str) -> &str {
    let o = origin(u).map_or(0, str::len);
    let p = &u[o..];
    let p = p.split(['?', '#']).next().unwrap_or("");
    p.trim_end_matches('/')
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent("sy-access")
        .build()
        .into()
}

fn read(
    r: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    what: &str,
) -> Result<(u16, Value), String> {
    let mut r = r.map_err(|e| format!("couldn't reach {what} ({e})"))?;
    let status = r.status().as_u16();
    let text = r.body_mut().read_to_string().unwrap_or_default();
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

fn get_json(url: &str) -> Result<(u16, Value), String> {
    if !safe_url(url) {
        return Err(format!("{url} isn't https"));
    }
    read(
        agent().get(url).header("Accept", "application/json").call(),
        url,
    )
}

/// Finds the authorization server and its endpoints for an MCP server.
pub fn discover(resource: &str) -> Result<Server, String> {
    if !safe_url(resource) {
        return Err(format!("{resource} isn't https"));
    }
    let o = origin(resource).ok_or("not a URL")?;
    let p = path_of(resource);
    // RFC 9728: the path-specific document first, then the origin's.
    let mut issuer = None;
    for u in [
        format!("{o}/.well-known/oauth-protected-resource{p}"),
        format!("{o}/.well-known/oauth-protected-resource"),
    ] {
        if let Ok((200, v)) = get_json(&u)
            && let Some(a) = v["authorization_servers"][0].as_str()
        {
            issuer = Some(a.trim_end_matches('/').to_owned());
            break;
        }
    }
    // Older servers have no resource document: the server's own origin is the issuer.
    let issuer = issuer.unwrap_or_else(|| o.to_owned());
    if !safe_url(&issuer) {
        return Err(format!("the authorization server {issuer} isn't https"));
    }
    let io = origin(&issuer).ok_or("the authorization server isn't a URL")?;
    let ip = path_of(&issuer);
    let mut meta = None;
    for u in [
        format!("{io}/.well-known/oauth-authorization-server{ip}"),
        format!("{io}/.well-known/openid-configuration{ip}"),
        format!("{issuer}/.well-known/openid-configuration"),
    ] {
        if let Ok((200, v)) = get_json(&u)
            && v.is_object()
        {
            meta = Some(v);
            break;
        }
    }
    let meta = meta.ok_or_else(|| format!("{issuer} publishes no OAuth metadata"))?;
    // RFC 8414 §3.3: the metadata must be for the server we asked.
    if let Some(i) = meta["issuer"].as_str()
        && i.trim_end_matches('/') != issuer
    {
        return Err(format!(
            "the metadata at {issuer} names another issuer ({i})"
        ));
    }
    if let Some(m) = meta["code_challenge_methods_supported"].as_array()
        && !m.iter().any(|x| x == "S256")
    {
        return Err(format!("{issuer} doesn't offer PKCE with S256"));
    }
    let field = |k: &str| -> Result<String, String> {
        let v = meta[k]
            .as_str()
            .ok_or_else(|| format!("{issuer}'s metadata has no {k}"))?;
        if safe_url(v) {
            Ok(v.to_owned())
        } else {
            Err(format!("{issuer}'s {k} isn't https"))
        }
    };
    Ok(Server {
        resource: resource.to_owned(),
        issuer: issuer.clone(),
        authorize: field("authorization_endpoint")?,
        token: field("token_endpoint")?,
        register: field("registration_endpoint").map_err(|_| {
            format!("{issuer} offers no dynamic registration, which this sign-in needs")
        })?,
    })
}

/// Registers a public client for one redirect address. Returns its client id.
pub fn register(server: &Server, redirect: &str) -> Result<String, String> {
    let body = json!({
        "client_name": "Synapse",
        "redirect_uris": [redirect],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    });
    let (status, v) = read(
        agent()
            .post(&server.register)
            .header("Accept", "application/json")
            .send_json(&body),
        "the registration endpoint",
    )?;
    if !(200..300).contains(&status) {
        return Err(format!(
            "registration was refused (HTTP {status}{})",
            v["error"]
                .as_str()
                .map(|e| format!(": {e}"))
                .unwrap_or_default()
        ));
    }
    v["client_id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "registration answered without a client id".into())
}

/// Random bytes from the operating system.
fn random(n: usize) -> Result<Vec<u8>, String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|e| format!("no randomness ({e})"))?;
    Ok(b)
}

/// Base64url without padding.
pub fn b64url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        let take = c.len() + 1;
        for i in 0..take {
            out.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
        }
    }
    out
}

/// PKCE's S256 challenge for a verifier.
pub fn challenge(verifier: &str) -> String {
    b64url(&Sha256::digest(verifier.as_bytes()))
}

/// Percent-encodes a query value.
pub fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A query string's value for one key.
pub fn query(q: &str, key: &str) -> Option<String> {
    q.split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| dec(v))
}

/// One sign-in in progress: the loopback listener, and what the browser's answer is checked against.
pub struct Pending {
    listener: TcpListener,
    pub redirect: String,
    pub url: String,
    verifier: String,
    state: String,
    client_id: String,
    server: Server,
}

/// Registers a client and builds the sign-in page's address. The caller opens it.
pub fn begin(server: &Server) -> Result<Pending, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let client_id = register(server, &redirect)?;
    let verifier = b64url(&random(32)?);
    let state = b64url(&random(16)?);
    let sep = if server.authorize.contains('?') {
        '&'
    } else {
        '?'
    };
    let url = format!(
        "{}{sep}response_type=code&client_id={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256&state={}&resource={}",
        server.authorize,
        enc(&client_id),
        enc(&redirect),
        challenge(&verifier),
        enc(&state),
        enc(&server.resource),
    );
    Ok(Pending {
        listener,
        redirect,
        url,
        verifier,
        state,
        client_id,
        server: server.clone(),
    })
}

fn reply(stream: &mut std::net::TcpStream, code: &str, text: &str) {
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>Synapse</title><body style=\"font:16px system-ui;margin:3em\"><p>{text}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// Waits for the browser to come back, checks `state`, and swaps the code for tokens.
pub fn finish(p: Pending, wait: Duration, now: i64) -> Result<Grant, String> {
    let until = Instant::now() + wait;
    p.listener
        .set_nonblocking(true)
        .map_err(|e| e.to_string())?;
    let code = loop {
        if Instant::now() > until {
            return Err("the browser didn't come back in time; run the sign-in again".into());
        }
        let mut stream = match p.listener.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        let _ = BufReader::new(&stream).read_line(&mut line);
        let target = line.split_whitespace().nth(1).unwrap_or("");
        let Some(q) = target.strip_prefix("/callback?") else {
            reply(&mut stream, "404 Not Found", "Not here.");
            continue;
        };
        if query(q, "state").as_deref() != Some(p.state.as_str()) {
            // Someone else's answer, or a forged one: not ours, and the sign-in goes on waiting.
            reply(
                &mut stream,
                "400 Bad Request",
                "That answer wasn't for this sign-in.",
            );
            continue;
        }
        if let Some(e) = query(q, "error") {
            reply(
                &mut stream,
                "200 OK",
                "The sign-in was refused. You can close this tab.",
            );
            return Err(format!(
                "the sign-in was refused ({e}{})",
                query(q, "error_description")
                    .map(|d| format!(": {d}"))
                    .unwrap_or_default()
            ));
        }
        let Some(code) = query(q, "code") else {
            reply(&mut stream, "400 Bad Request", "No code came back.");
            return Err("the sign-in came back without a code".into());
        };
        reply(
            &mut stream,
            "200 OK",
            "Signed in. You can close this tab and go back to the terminal.",
        );
        break code;
    };
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", p.redirect.as_str()),
        ("client_id", p.client_id.as_str()),
        ("code_verifier", p.verifier.as_str()),
        ("resource", p.server.resource.as_str()),
    ];
    token_request(
        &p.server.token,
        &form,
        &p.client_id,
        &p.server.resource,
        None,
        now,
    )
}

/// POSTs to the token endpoint and reads the grant. A refresh that comes back without a new
/// refresh token keeps the old one.
fn token_request(
    endpoint: &str,
    form: &[(&str, &str)],
    client_id: &str,
    resource: &str,
    old_refresh: Option<&Secret>,
    now: i64,
) -> Result<Grant, String> {
    if !safe_url(endpoint) {
        return Err(format!("{endpoint} isn't https"));
    }
    let (status, mut v) = read(
        agent()
            .post(endpoint)
            .header("Accept", "application/json")
            .send_form(form.iter().copied()),
        "the token endpoint",
    )?;
    if !(200..300).contains(&status) {
        return Err(format!(
            "the token endpoint refused (HTTP {status}{})",
            v["error"]
                .as_str()
                .map(|e| format!(": {e}"))
                .unwrap_or_default()
        ));
    }
    let take = |v: &mut Value, k: &str| match v.get_mut(k).map(Value::take) {
        Some(Value::String(mut s)) => {
            let t = Secret::new(s.as_bytes().to_vec());
            zeroize::Zeroize::zeroize(&mut s);
            Some(t)
        }
        _ => None,
    };
    let access = take(&mut v, "access_token").ok_or("the token endpoint sent no access token")?;
    if let Some(t) = v["token_type"].as_str()
        && !t.eq_ignore_ascii_case("bearer")
    {
        return Err(format!("the token is a {t} token, not a bearer token"));
    }
    let refresh = take(&mut v, "refresh_token")
        .or_else(|| old_refresh.map(|r| Secret::new(r.expose().as_bytes().to_vec())));
    Ok(Grant {
        access,
        refresh,
        expires_at: v["expires_in"].as_i64().map(|s| now + s),
        client_id: client_id.to_owned(),
        token_endpoint: endpoint.to_owned(),
        resource: resource.to_owned(),
    })
}

/// Swaps a refresh token for a new access token.
pub fn refresh(
    endpoint: &str,
    client_id: &str,
    resource: &str,
    refresh: &Secret,
    now: i64,
) -> Result<Grant, String> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.expose()),
        ("client_id", client_id),
        ("resource", resource),
    ];
    token_request(endpoint, &form, client_id, resource, Some(refresh), now)
}

/// Opens a URL in the person's browser. The URL is also printed by the caller, in case this fails.
pub fn open_browser(url: &str) {
    let cmd = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(cmd)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Checks a sign-in landed in the identity's own workspace (S11): the service's "who am I" tool's
/// answer must name it. Ok(Some(what was checked)), Ok(None) when there's nothing to pin against.
pub fn pin(
    provider: &str,
    workspace: Option<&str>,
    whoami_text: &str,
) -> Result<Option<String>, String> {
    let Some(ws) = workspace else {
        return Ok(None);
    };
    match provider {
        "linear" => {
            let v: Value = serde_json::from_str(whoami_text)
                .map_err(|_| "Linear's whoami answer couldn't be read".to_owned())?;
            let url = v["workspace"]["url"].as_str().unwrap_or("");
            let key = url.trim_end_matches('/').rsplit('/').next().unwrap_or("");
            if key.eq_ignore_ascii_case(ws) {
                Ok(Some(format!("workspace {key}")))
            } else {
                Err(format!(
                    "the browser signed in to the Linear workspace \"{key}\", not \"{ws}\"; sign in to {ws} and try again"
                ))
            }
        }
        _ => Ok(None),
    }
}

/// The tool that says who a token belongs to, per provider.
pub fn whoami_tool(provider: &str) -> Option<&'static str> {
    match provider {
        "linear" => Some("whoami"),
        _ => None,
    }
}

/// Asks the server who the new token belongs to, through the gateway's own relay, and checks it
/// against the identity (S11). Ok(Some(what matched)), Ok(None) when there's nothing to check.
pub fn check_owner(
    url: &str,
    identity: &crate::policy::Identity,
    token: &Secret,
) -> Result<Option<String>, String> {
    let Some(tool) = whoami_tool(&identity.provider) else {
        return Ok(None);
    };
    if identity.workspace.is_none() {
        return Ok(None);
    }
    let mut s = crate::gateway::Session::new(
        &identity.provider,
        &identity.id,
        url.to_owned(),
        Secret::new(token.expose().as_bytes().to_vec()),
        &crate::policy::Thresholds::default(),
    );
    let msg = |id: u64, method: &str, params: Value| {
        json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
    };
    let (out, _) = crate::gateway::relay(
        &mut s,
        &msg(
            1,
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "sy-access", "version": "1"}}),
        ),
    );
    if out.iter().any(|o| o.contains("\"error\"")) {
        return Err(format!(
            "the server refused the new token ({})",
            out.join(" ")
        ));
    }
    crate::gateway::relay(
        &mut s,
        &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
    );
    let (out, _) = crate::gateway::relay(
        &mut s,
        &msg(2, "tools/call", json!({"name": tool, "arguments": {}})),
    );
    let text = out
        .iter()
        .filter_map(|o| serde_json::from_str::<Value>(o).ok())
        .find_map(|v| {
            v["result"]["content"][0]["text"]
                .as_str()
                .map(str::to_owned)
        })
        .ok_or_else(|| format!("{tool} didn't answer, so the account can't be checked"))?;
    pin(&identity.provider, identity.workspace.as_deref(), &text)
}
