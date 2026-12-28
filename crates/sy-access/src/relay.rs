//! `sy mcp <service>`'s first step (item 12), and what the agent app is told when it fails.
//!
//! An agent app starts `sy mcp <service>` as a local MCP server and hides its stderr. So a
//! refusal that only went to stderr reached nobody: the app showed a closed connection and no
//! reason. Here the relay keeps the reason and its fix together ([`Refusal`]) and answers the
//! app's `initialize` request with them as a JSON-RPC error ([`answer`]), which the app shows as
//! why the server failed. Nothing about who is trusted changes: the access process still decides,
//! and a refused relay still opens nothing.
//!
//! **Staying up ([`serve`]):** an agent app starts its MCP servers once per session, so a relay
//! that exited on a refusal left the session with no tools until a restart. Now a refused relay
//! keeps running: it answers `initialize` itself, offers the tools it last saw for the service
//! ([`ToolCache`]), answers every call with what's wrong and the fix, and asks the access process
//! again on a backoff (and at once when a tool is called). Once access is restored it opens the
//! gateway, replays the app's `initialize` upstream, and from then on only relays. It also tells
//! the app `notifications/tools/list_changed`, for the apps that act on it; the cached list is for
//! the ones that don't. The same happens if the access process goes away mid-session. Each try is
//! a fresh `gateway.open`, decided and recorded by the access process as before: a program it
//! refuses still gets nothing but the refusal.

#[cfg(unix)]
use crate::client::Client;
use crate::client::fix_for;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// JSON-RPC's code for a server's own error: the relay refused, whatever the request was.
pub const REFUSED: i64 = -32000;

/// Why the relay didn't open, and what a person does about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub reason: String,
    pub fix: String,
}

impl Refusal {
    /// A refusal the access process never got to explain itself (it isn't running, its socket is
    /// blocked, it turned this program away, it stopped answering): the fix comes from the reason.
    pub fn of(reason: String) -> Self {
        Self {
            fix: fix_for(&reason),
            reason,
        }
    }

    /// One line for a person: `sy mcp linear: refused. Fix: <fix>. Reason: <reason>.` The same
    /// line goes to stderr and into the answer to `initialize`. The fix comes first because an
    /// app may show only the start of an error (Claude Code gives its model about 200
    /// characters), and the command to paste is the part that must survive.
    pub fn line(&self, service: &str) -> String {
        let reason = self.reason.trim().trim_end_matches('.');
        let fix = self.fix.trim().trim_end_matches('.');
        if fix.is_empty() {
            format!("sy mcp {service}: refused. Reason: {reason}.")
        } else {
            format!("sy mcp {service}: refused. Fix: {fix}. Reason: {reason}.")
        }
    }

    /// [`Self::line`] while the relay stays up: the same fix first, then that nothing needs
    /// restarting. This is what the app and its model see on every call until access is back.
    pub fn waiting_line(&self, service: &str) -> String {
        format!("{} {WAITING_TAIL}", self.line(service))
    }
}

/// What follows the refusal while the relay waits.
pub const WAITING_TAIL: &str =
    "The tools connect on their own once that's fixed: no restart needed.";

/// Asks the access process to open `service` for the repo with these remotes, from `folder`. `Ok` is a
/// connection that now only relays lines; `Err` is every way it can be refused, each with a fix.
#[cfg(unix)]
pub fn open(
    data: &Path,
    service: &str,
    remotes: &[String],
    folder: &Path,
    surface: &str,
) -> Result<Client, Refusal> {
    let mut client = Client::connect(data, "sy mcp").map_err(Refusal::of)?;
    let opened = client
        .call(
            "gateway.open",
            crate::workspaces::with_folder(
                json!({"service": service, "remotes": remotes, "surface": surface}),
                data,
                folder,
            ),
        )
        .map_err(Refusal::of)?;
    if opened["relay"] == true {
        return Ok(client);
    }
    // The access process decided, and says why and what to do itself.
    let o = &opened["outcome"];
    Err(Refusal {
        reason: o["reason"].as_str().unwrap_or("refused").to_owned(),
        fix: o["fix"].as_str().unwrap_or_default().to_owned(),
    })
}

/// One open gateway connection: the access process's lines, and where the app's lines go.
pub struct Upstream {
    pub lines: Box<dyn BufRead + Send>,
    pub write: Box<dyn Write + Send>,
}

#[cfg(unix)]
impl From<Client> for Upstream {
    fn from(c: Client) -> Self {
        let (lines, write) = c.into_relay();
        Self {
            lines: Box::new(lines),
            write: Box::new(write),
        }
    }
}

/// How long the relay waits before asking the access process again, by how many tries have
/// failed in a row: quick at first (an approval or a sign-in is often seconds away), then every
/// five minutes, so a refusal left alone adds at most a dozen lines an hour to the audit log.
pub fn backoff(failed: u32) -> Duration {
    const STEPS: [u64; 8] = [1, 2, 5, 10, 30, 60, 120, 300];
    Duration::from_secs(STEPS[(failed as usize).min(STEPS.len() - 1)])
}

/// A tool call while waiting asks again at once, but no more often than this.
pub const CALL_RETRY_GAP: Duration = Duration::from_secs(2);

/// The tools the service last listed, kept so a relay that starts refused can still offer them
/// to an app that never asks for the list again. Names and schemas only: no token, no answer.
/// A list from a later session replaces it.
#[derive(Debug, Clone)]
pub struct ToolCache {
    path: PathBuf,
}

impl ToolCache {
    /// The cache for `service` in `dir`; `None` for a service name that isn't a plain word.
    pub fn new(dir: &Path, service: &str) -> Option<Self> {
        let plain = !service.is_empty()
            && service
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        plain.then(|| Self {
            path: dir.join(format!("{service}.tools.json")),
        })
    }

    /// Where a relay keeps it: `relay/` beside the access process's folder, outside it, since the
    /// relay is not the access process and nothing there should be written by anyone else.
    pub fn beside(access: &Path, service: &str) -> Option<Self> {
        Self::new(&access.parent()?.join("relay"), service)
    }

    pub fn load(&self) -> Vec<Value> {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["tools"].as_array().cloned())
            .unwrap_or_default()
    }

    pub fn save(&self, tools: &[Value]) {
        let Some(dir) = self.path.parent() else {
            return;
        };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let tmp = self.path.with_extension("json.tmp");
        let text = json!({"tools": tools}).to_string();
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &self.path);
        }
    }
}

/// The id the relay gives its own replayed `initialize`, never one an app would pick.
const OWN_INIT: &str = "sy-relay:initialize";

enum Event {
    App(String),
    AppClosed,
    Up(u64, String),
    UpClosed(u64),
}

/// What [`serve`] needs: a way to open the gateway, the app's lines and where answers go.
pub struct Serve<'a, W: Write> {
    pub service: &'a str,
    /// Asks the access process to open the gateway once.
    pub open: Box<dyn FnMut() -> Result<Upstream, Refusal> + 'a>,
    /// The app's lines; the sender dropping means the app closed its side.
    pub app: Receiver<String>,
    pub out: W,
    pub cache: Option<ToolCache>,
    /// The wait before the next try after `n` failed tries in a row ([`backoff`]).
    pub backoff: fn(u32) -> Duration,
    /// Told each time the relay starts waiting or is connected again (stderr in `sy mcp`).
    pub note: Box<dyn FnMut(&str) + 'a>,
}

struct State<W: Write> {
    service: String,
    out: W,
    cache: Option<ToolCache>,
    /// The app's `initialize`, kept to replay upstream on every new connection.
    init: Option<Value>,
    /// Whether the app has sent `notifications/initialized`.
    initialized: bool,
    up: Option<(u64, Box<dyn Write + Send>)>,
    /// Set while the replayed `initialize` is waiting for its answer; app lines wait with it.
    splicing: bool,
    held: Vec<String>,
    /// Requests sent upstream and not yet answered, by their id's text, so they can be answered
    /// with the refusal if the connection drops.
    inflight: BTreeMap<String, Value>,
    /// Which of those are `tools/list`, whose answer refreshes the cache.
    lists: BTreeSet<String>,
    refusal: Option<Refusal>,
}

impl<W: Write> State<W> {
    fn send_app(&mut self, v: &Value) -> bool {
        writeln!(self.out, "{v}")
            .and_then(|()| self.out.flush())
            .is_ok()
    }

    fn send_up(&mut self, line: &str) -> bool {
        let Some((_, w)) = self.up.as_mut() else {
            return false;
        };
        writeln!(w, "{line}").and_then(|()| w.flush()).is_ok()
    }

    fn waiting_text(&self) -> String {
        self.refusal
            .as_ref()
            .map(|r| r.waiting_line(&self.service))
            .unwrap_or_else(|| {
                format!(
                    "sy mcp {}: connecting to the access process. {WAITING_TAIL}",
                    self.service
                )
            })
    }

    /// An app line while connected: passed up, with its id noted.
    fn forward(&mut self, line: String, msg: &Value) -> bool {
        if let (Some(m), Some(id)) = (msg["method"].as_str(), msg.get("id"))
            && !id.is_null()
        {
            let key = id.to_string();
            if m == "tools/list" {
                self.lists.insert(key.clone());
            }
            self.inflight.insert(key, id.clone());
        }
        self.send_up(&line)
    }

    /// An app request while there's no connection: answered here.
    fn answer_waiting(&mut self, msg: &Value) -> bool {
        let (Some(method), Some(id)) = (msg["method"].as_str(), msg.get("id")) else {
            return true; // a notification or an answer: nothing to say
        };
        if id.is_null() {
            return true;
        }
        let text = self.waiting_text();
        let result = match method {
            "initialize" => json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": {"tools": {"listChanged": true}},
                "serverInfo": {"name": format!("sy-{}", self.service), "version": env!("CARGO_PKG_VERSION")},
                "instructions": text,
            }),
            "ping" => json!({}),
            "tools/list" => {
                json!({"tools": self.cache.as_ref().map(ToolCache::load).unwrap_or_default()})
            }
            "tools/call" => json!({"content": [{"type": "text", "text": text}], "isError": true}),
            _ => {
                return self.send_app(&json!({
                    "jsonrpc": "2.0", "id": id, "error": {"code": REFUSED, "message": text},
                }));
            }
        };
        self.send_app(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    /// The connection dropped: every request it was carrying is answered with the reason.
    fn drop_up(&mut self, why: Refusal) -> bool {
        self.up = None;
        self.splicing = false;
        self.refusal = Some(why);
        self.lists.clear();
        let text = self.waiting_text();
        let ids: Vec<Value> = std::mem::take(&mut self.inflight).into_values().collect();
        let mut ok = true;
        for id in ids {
            ok &= self.send_app(&json!({
                "jsonrpc": "2.0", "id": id,
                "result": {"content": [{"type": "text", "text": text}], "isError": true},
            }));
        }
        // Lines held for the replay are answered as if waiting.
        for line in std::mem::take(&mut self.held) {
            if let Ok(m) = serde_json::from_str::<Value>(&line) {
                ok &= self.answer_waiting(&m);
            }
        }
        ok
    }
}

struct Opener<'o, 'a> {
    service: &'o str,
    open: &'o mut Box<dyn FnMut() -> Result<Upstream, Refusal> + 'a>,
    note: &'o mut Box<dyn FnMut(&str) + 'a>,
    tx: Sender<Event>,
    generation: u64,
    failed: u32,
    next_try: Instant,
    last_try: Option<Instant>,
    backoff: fn(u32) -> Duration,
}

impl Opener<'_, '_> {
    /// One try to open the gateway. On success, an app that already initialized with the relay
    /// has its `initialize` replayed upstream; the answer finishes the splice in [`serve`].
    fn try_open<W: Write>(&mut self, st: &mut State<W>) -> bool {
        self.last_try = Some(Instant::now());
        match (self.open)() {
            Ok(up) => {
                self.generation += 1;
                let g = self.generation;
                let tx = self.tx.clone();
                let mut lines = up.lines;
                std::thread::spawn(move || {
                    let mut line = String::new();
                    while lines.read_line(&mut line).unwrap_or(0) > 0 {
                        if tx.send(Event::Up(g, std::mem::take(&mut line))).is_err() {
                            return;
                        }
                    }
                    let _ = tx.send(Event::UpClosed(g));
                });
                st.up = Some((g, up.write));
                if st.refusal.take().is_some() {
                    (self.note)(&format!(
                        "sy mcp {}: access is back; connected",
                        self.service
                    ));
                }
                self.failed = 0;
                if let Some(mut replay) = st.init.clone() {
                    st.splicing = true;
                    replay["id"] = json!(OWN_INIT);
                    let line = replay.to_string();
                    st.send_up(&line);
                }
                true
            }
            Err(r) => {
                if st.refusal.as_ref() != Some(&r) {
                    (self.note)(&format!(
                        "{} (still running: it tries again on its own)",
                        r.line(self.service)
                    ));
                }
                st.refusal = Some(r);
                self.next_try = Instant::now() + (self.backoff)(self.failed);
                self.failed = self.failed.saturating_add(1);
                false
            }
        }
    }
}

/// Runs the relay until the app closes its side ([module docs](self)). Returns whether the
/// gateway was ever open.
pub fn serve<W: Write>(s: Serve<'_, W>) -> bool {
    let Serve {
        service,
        mut open,
        app,
        out,
        cache,
        backoff,
        mut note,
    } = s;
    let (tx, rx): (Sender<Event>, Receiver<Event>) = channel();
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in app {
                if tx.send(Event::App(line)).is_err() {
                    return;
                }
            }
            let _ = tx.send(Event::AppClosed);
        });
    }
    let mut st = State {
        service: service.to_owned(),
        out,
        cache,
        init: None,
        initialized: false,
        up: None,
        splicing: false,
        held: vec![],
        inflight: BTreeMap::new(),
        lists: BTreeSet::new(),
        refusal: None,
    };
    let mut o = Opener {
        service,
        open: &mut open,
        note: &mut note,
        tx: tx.clone(),
        generation: 0,
        failed: 0,
        next_try: Instant::now(),
        last_try: None,
        backoff,
    };
    let mut ever = false;
    ever |= o.try_open(&mut st);
    loop {
        let ev = if st.up.is_some() {
            rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            rx.recv_timeout(o.next_try.saturating_duration_since(Instant::now()))
        };
        let ev = match ev {
            Ok(e) => e,
            Err(RecvTimeoutError::Timeout) => {
                ever |= o.try_open(&mut st);
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return ever,
        };
        match ev {
            Event::AppClosed => return ever,
            Event::App(line) => {
                let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                    if st.up.is_some() && !st.splicing {
                        st.send_up(&line);
                    }
                    continue;
                };
                let method = msg["method"].as_str().unwrap_or_default();
                if method == "initialize" {
                    st.init = Some(msg.clone());
                }
                if method == "notifications/initialized" {
                    st.initialized = true;
                }
                // A call while waiting asks again at once, so access fixed a moment ago is used.
                if st.up.is_none()
                    && method == "tools/call"
                    && o.last_try.is_none_or(|t| t.elapsed() >= CALL_RETRY_GAP)
                {
                    ever |= o.try_open(&mut st);
                }
                let ok = if st.splicing {
                    st.held.push(line);
                    true
                } else if st.up.is_some() {
                    st.forward(line, &msg)
                } else {
                    st.answer_waiting(&msg)
                };
                if !ok && st.up.is_none() {
                    return ever; // the app's side is gone
                }
            }
            Event::Up(g, line) => {
                if st.up.as_ref().map(|u| u.0) != Some(g) {
                    continue;
                }
                let msg: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
                if st.splicing && msg["id"] == json!(OWN_INIT) {
                    // The replayed `initialize` is answered: finish the handshake, send what
                    // waited, and tell the app its tools may have changed.
                    st.splicing = false;
                    if st.initialized {
                        st.send_up(
                            &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
                                .to_string(),
                        );
                    }
                    for held in std::mem::take(&mut st.held) {
                        let m: Value = serde_json::from_str(&held).unwrap_or(Value::Null);
                        if m["method"] == "initialize" || m["method"] == "notifications/initialized"
                        {
                            continue;
                        }
                        st.forward(held, &m);
                    }
                    st.send_app(
                        &json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}),
                    );
                    ever = true;
                    continue;
                }
                if let Some(id) = msg.get("id").filter(|_| msg.get("method").is_none()) {
                    let key = id.to_string();
                    st.inflight.remove(&key);
                    if st.lists.remove(&key)
                        && let (Some(c), Some(tools)) =
                            (st.cache.as_ref(), msg["result"]["tools"].as_array())
                    {
                        c.save(tools);
                    }
                }
                if writeln!(st.out, "{}", line.trim_end())
                    .and_then(|()| st.out.flush())
                    .is_err()
                {
                    return ever;
                }
            }
            Event::UpClosed(g) => {
                if st.up.as_ref().map(|u| u.0) != Some(g) {
                    continue;
                }
                let why = Refusal::of("the access process closed the connection".into());
                (o.note)(&why.waiting_line(service));
                if !st.drop_up(why) {
                    return ever;
                }
                o.failed = 0;
                o.next_try = Instant::now() + backoff(0);
            }
        }
    }
}
