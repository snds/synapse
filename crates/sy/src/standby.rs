//! A tool server that waits until an agent needs it (D295).
//!
//! A chat whose project doesn't list the server ([`crate::tool_lists`]) gets two small tools in
//! place of the server's own: `open_server` starts it for this chat and answers with its tools, and
//! `use_tool` calls one. Neither needs the app to notice a changed tool list, which many don't. For
//! the ones that do, the server's own tools join the list too.
//!
//! Until it's opened, nothing of the server runs: the access process isn't asked, and no index is
//! read. Once open, lines pass straight through, so progress, cancelling and the server's own
//! questions work as they would without this. The real server runs in this same process, so the
//! access process sees the same program asking as before.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

const OPEN: &str = "open_server";
const USE: &str = "use_tool";
/// The start of the ids this gives its own requests, never one an app would pick.
const OWN: &str = "sy-standby:";
/// How long the server has to answer while it opens. Apps give up on a call after about a minute.
const OPEN_WAIT: Duration = Duration::from_secs(45);
/// How long answers still on their way have once the app leaves.
const LAST_WAIT: Duration = Duration::from_secs(5);

/// The real server: reads the app's lines, writes its own, and returns when the lines end.
pub(crate) type Real = Arc<dyn Fn(Receiver<String>, Lines) -> Result<(), String> + Send + Sync>;

pub(crate) enum Event {
    App(String),
    AppClosed,
    Server(u64, String),
    ServerClosed(u64, String),
}

/// Where the real server writes: each whole line becomes an event.
pub(crate) struct Lines {
    tx: Sender<Event>,
    run: u64,
    part: Vec<u8>,
}

impl Write for Lines {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.part.extend_from_slice(b);
        while let Some(i) = self.part.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.part.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line).trim_end().to_owned();
            self.tx
                .send(Event::Server(self.run, line))
                .map_err(|_| std::io::ErrorKind::BrokenPipe)?;
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The app's lines as a reader, for a server that reads one.
pub(crate) struct Input {
    rx: Receiver<String>,
    left: VecDeque<u8>,
}

impl Input {
    pub(crate) fn new(rx: Receiver<String>) -> Self {
        Self {
            rx,
            left: VecDeque::new(),
        }
    }
}

impl Read for Input {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.left.is_empty() {
            let Ok(line) = self.rx.recv() else {
                return Ok(0);
            };
            self.left.extend(line.bytes());
            self.left.push_back(b'\n');
        }
        self.left.read(buf)
    }
}

/// The app's lines on stdin, readable from another thread.
pub(crate) fn stdin_lines() -> impl Iterator<Item = String> + Send + 'static {
    std::iter::from_fn(|| {
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(n) if n > 0 => Some(line.trim_end().to_owned()),
            _ => None,
        }
    })
}

struct Standby<W: Write> {
    name: String,
    about: String,
    real: Real,
    out: W,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    /// The app's lines that came while the server was opening.
    held: VecDeque<Event>,
    /// What the app said of itself, for the server's own handshake.
    hello: Value,
    server: Option<Sender<String>>,
    /// Counts the server's starts, so a stopped one's last lines are told from the next one's.
    run: u64,
    asked: u64,
    /// The app's requests the server hasn't answered, by their id's text.
    inflight: BTreeMap<String, Value>,
    /// Which of those list the tools, from the start of the list.
    lists: BTreeSet<String>,
    /// What the server said of itself as it opened: how to use it, or why it can't be reached.
    said: String,
}

/// Runs until the app closes its side. `app` is the app's lines.
pub(crate) fn serve(
    name: &str,
    about: &str,
    app: impl Iterator<Item = String> + Send + 'static,
    out: impl Write,
    real: Real,
) {
    let (tx, rx) = channel();
    let app_tx = tx.clone();
    std::thread::spawn(move || {
        for line in app {
            if app_tx.send(Event::App(line)).is_err() {
                return;
            }
        }
        let _ = app_tx.send(Event::AppClosed);
    });
    Standby {
        name: name.to_owned(),
        about: about.to_owned(),
        real,
        out,
        tx,
        rx,
        held: VecDeque::new(),
        hello: json!({"protocolVersion": "2025-06-18", "capabilities": {},
                      "clientInfo": {"name": "sy", "version": env!("CARGO_PKG_VERSION")}}),
        server: None,
        run: 0,
        asked: 0,
        inflight: BTreeMap::new(),
        lists: BTreeSet::new(),
        said: String::new(),
    }
    .run();
}

impl<W: Write> Standby<W> {
    fn run(mut self) {
        loop {
            let ev = match self.held.pop_front() {
                Some(e) => e,
                None => match self.rx.recv() {
                    Ok(e) => e,
                    Err(_) => return,
                },
            };
            let gone = match ev {
                Event::App(line) => self.app_line(line).is_err(),
                Event::AppClosed => {
                    self.finish();
                    true
                }
                other => self.server_event(other).is_err(),
            };
            if gone {
                return;
            }
        }
    }

    /// The app left: the server gets to answer what it was already asked.
    fn finish(&mut self) {
        if self.server.take().is_none() {
            return;
        }
        let end = Instant::now() + LAST_WAIT;
        let run = self.run;
        while let Ok(ev) = self
            .rx
            .recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            let last = matches!(&ev, Event::ServerClosed(r, _) if *r == run);
            if self.server_event(ev).is_err() || last {
                return;
            }
        }
    }

    fn send(&mut self, v: &Value) -> std::io::Result<()> {
        writeln!(self.out, "{v}")?;
        self.out.flush()
    }

    fn answer(&mut self, id: &Value, result: &Value) -> std::io::Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    fn say(&mut self, id: &Value, text: &str, bad: bool) -> std::io::Result<()> {
        self.answer(
            id,
            &json!({"content": [{"type": "text", "text": text}], "isError": bad}),
        )
    }

    fn own_tools(&self) -> [Value; 2] {
        let name = &self.name;
        [
            json!({"name": OPEN,
                "description": format!("{} Not started in this project by default. Call this when the work needs {name}: it starts for this chat, and the answer lists its tools.", self.about),
                "inputSchema": {"type": "object", "properties": {}},
                "annotations": {"readOnlyHint": true}}),
            json!({"name": USE,
                "description": format!("Calls one of {name}'s tools, by the name {OPEN} gave."),
                "inputSchema": {"type": "object", "required": ["name"], "properties": {
                    "name": {"type": "string"}, "arguments": {"type": "object"}}},
                "annotations": {"destructiveHint": true, "openWorldHint": true}}),
        ]
    }

    fn app_line(&mut self, line: String) -> std::io::Result<()> {
        let Ok(mut msg) = serde_json::from_str::<Value>(&line) else {
            return Ok(());
        };
        let method = msg["method"].as_str().unwrap_or_default().to_owned();
        let id = msg.get("id").filter(|i| !i.is_null()).cloned();
        let (Some(id), false) = (id, method.is_empty()) else {
            // A notification, or an answer to something the server asked. The handshake's own
            // notification was sent as the server opened.
            if method != "notifications/initialized" {
                self.pass(line);
            }
            return Ok(());
        };
        match method.as_str() {
            "initialize" => {
                if msg["params"].is_object() {
                    self.hello = msg["params"].take();
                }
                let version = self.hello["protocolVersion"]
                    .as_str()
                    .unwrap_or("2025-06-18");
                let result = json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": true}},
                    "serverInfo": {"name": self.name, "version": env!("CARGO_PKG_VERSION")},
                    "instructions": format!("{} isn't started in this project. Call {OPEN} when the work needs it.", self.name),
                });
                self.answer(&id, &result)
            }
            "ping" => self.answer(&id, &json!({})),
            "tools/list" if self.server.is_none() => {
                let tools = self.own_tools();
                self.answer(&id, &json!({"tools": tools}))
            }
            "tools/call" => self.call(&id, msg),
            _ if self.server.is_some() => {
                if method == "tools/list" && msg["params"]["cursor"].is_null() {
                    self.lists.insert(id.to_string());
                }
                self.forward(&id, line)
            }
            _ => self.send(&json!({"jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": format!("no method {method}")}})),
        }
    }

    fn call(&mut self, id: &Value, mut msg: Value) -> std::io::Result<()> {
        let tool = msg["params"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if tool == USE {
            let mut given = msg["params"]["arguments"].take();
            let Some(name) = given["name"].as_str().map(str::to_owned) else {
                return self.say(
                    id,
                    &format!("Name the tool to call. {OPEN} lists them."),
                    true,
                );
            };
            let args = match given["arguments"].take() {
                Value::Null => json!({}),
                // Some models write the arguments as text.
                Value::String(s) => match serde_json::from_str(&s) {
                    Ok(v @ Value::Object(_)) => v,
                    _ => return self.say(id, "arguments isn't an object", true),
                },
                v => v,
            };
            msg["params"]["name"] = json!(name);
            msg["params"]["arguments"] = args;
        }
        if self.server.is_none()
            && let Err(e) = self.open()?
        {
            return self.say(id, &format!("{} didn't open: {e}", self.name), true);
        }
        if tool != OPEN {
            return self.forward(id, msg.to_string());
        }
        let tools = match self.tools()? {
            Ok(t) => t,
            Err(e) => return self.say(id, &format!("{}: {e}", self.name), true),
        };
        if tools.is_empty() {
            let why = if self.said.is_empty() {
                format!("{} has no tools.", self.name)
            } else {
                self.said.clone()
            };
            return self.say(id, &why, true);
        }
        let list: Vec<Value> = tools
            .iter()
            .map(|t| {
                json!({"name": t["name"], "description": t["description"],
                    "inputSchema": t["inputSchema"]})
            })
            .collect();
        let text = format!(
            "{}\n\nCall these with {USE}:\n{}",
            self.said,
            Value::from(list)
        );
        self.say(id, text.trim_start(), false)
    }

    /// Starts the real server and does its handshake as the app would have.
    fn open(&mut self) -> std::io::Result<Result<(), String>> {
        self.run += 1;
        let (run, tx, real) = (self.run, self.tx.clone(), self.real.clone());
        let (to_server, from_app) = channel();
        std::thread::spawn(move || {
            let out = Lines {
                tx: tx.clone(),
                run,
                part: vec![],
            };
            let why = match real(from_app, out) {
                Ok(()) => "it stopped".to_owned(),
                Err(e) => e,
            };
            let _ = tx.send(Event::ServerClosed(run, why));
        });
        self.server = Some(to_server);
        let hello = self.hello.clone();
        match self.ask("initialize", &hello)? {
            Ok(r) => r["instructions"]
                .as_str()
                .unwrap_or_default()
                .clone_into(&mut self.said),
            Err(e) => {
                self.server = None;
                return Ok(Err(e));
            }
        }
        self.pass(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string());
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}))?;
        Ok(Ok(()))
    }

    /// Every tool the server has now.
    fn tools(&mut self) -> std::io::Result<Result<Vec<Value>, String>> {
        let mut all = vec![];
        let mut params = json!({});
        loop {
            let mut got = match self.ask("tools/list", &params)? {
                Ok(g) => g,
                Err(e) => return Ok(Err(e)),
            };
            if let Value::Array(page) = got["tools"].take() {
                all.extend(page);
            }
            match got["nextCursor"].take() {
                Value::Null => return Ok(Ok(all)),
                cursor if params["cursor"] == cursor => return Ok(Ok(all)),
                cursor => params = json!({"cursor": cursor}),
            }
        }
    }

    /// One request of this program's own. What the app sends meanwhile is kept for after.
    fn ask(&mut self, method: &str, params: &Value) -> std::io::Result<Result<Value, String>> {
        self.asked += 1;
        let id = json!(format!("{OWN}{}", self.asked));
        self.pass(
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string(),
        );
        let end = Instant::now() + OPEN_WAIT;
        loop {
            match self
                .rx
                .recv_timeout(end.saturating_duration_since(Instant::now()))
            {
                Ok(e @ (Event::App(_) | Event::AppClosed)) => self.held.push_back(e),
                Ok(Event::Server(run, line)) => {
                    let msg = serde_json::from_str::<Value>(&line).unwrap_or(Value::Null);
                    if run == self.run && msg["id"] == id && msg.get("method").is_none() {
                        return Ok(match msg.get("error") {
                            Some(e) => Err(e["message"].as_str().unwrap_or("an error").to_owned()),
                            None => Ok(msg["result"].clone()),
                        });
                    }
                    self.server_event(Event::Server(run, line))?;
                }
                Ok(Event::ServerClosed(run, why)) => {
                    let ours = run == self.run;
                    self.server_event(Event::ServerClosed(run, why.clone()))?;
                    if ours {
                        return Ok(Err(why));
                    }
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    return Ok(Err(format!("no answer in {} seconds", OPEN_WAIT.as_secs())));
                }
            }
        }
    }

    /// A line for the server, when it's open.
    fn pass(&mut self, line: String) {
        if let Some(s) = &self.server {
            // A server that has just stopped says so in its own event.
            let _ = s.send(line);
        }
    }

    fn forward(&mut self, id: &Value, line: String) -> std::io::Result<()> {
        self.inflight.insert(id.to_string(), id.clone());
        self.pass(line);
        Ok(())
    }

    fn server_event(&mut self, ev: Event) -> std::io::Result<()> {
        match ev {
            Event::Server(run, line) if run == self.run => {
                let Ok(mut msg) = serde_json::from_str::<Value>(&line) else {
                    return Ok(());
                };
                if msg.get("method").is_none() {
                    if msg["id"].as_str().is_some_and(|i| i.starts_with(OWN)) {
                        return Ok(()); // the answer to a question given up on
                    }
                    let key = msg["id"].to_string();
                    self.inflight.remove(&key);
                    if self.lists.remove(&key)
                        && let Some(tools) = msg["result"]["tools"].as_array_mut()
                    {
                        tools.splice(0..0, self.own_tools());
                    }
                }
                self.send(&msg)
            }
            Event::ServerClosed(run, why) if run == self.run => {
                self.server = None; // the next call opens it again
                self.lists.clear();
                let text = format!("{}: {why}", self.name);
                for id in std::mem::take(&mut self.inflight).into_values() {
                    self.send(&json!({"jsonrpc": "2.0", "id": id,
                        "error": {"code": -32000, "message": text}}))?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A small server: `add` sums, `die` stops it. Counts its starts.
    fn adder(starts: Arc<AtomicUsize>) -> Real {
        Arc::new(move |rx, mut out| {
            starts.fetch_add(1, Ordering::SeqCst);
            for line in rx {
                let m: Value = serde_json::from_str(&line).unwrap();
                let Some(id) = m.get("id") else { continue };
                let r = match m["method"].as_str().unwrap() {
                    "initialize" => json!({"instructions": "Sums."}),
                    // Two pages, as a long list comes.
                    "tools/list" if m["params"]["cursor"].is_null() => {
                        json!({"tools": [{"name": "add"}], "nextCursor": "2"})
                    }
                    "tools/list" => json!({"tools": [{"name": "die"}]}),
                    _ if m["params"]["name"] == "die" => return Err("it broke".into()),
                    _ => {
                        let n = &m["params"]["arguments"]["n"];
                        let sum: i64 = n.as_array().unwrap().iter().filter_map(Value::as_i64).sum();
                        json!({"sum": sum, "meta": m["params"]["_meta"]})
                    }
                };
                writeln!(out, "{}", json!({"id": id, "result": r})).unwrap();
            }
            Ok(())
        })
    }

    /// Every answer to `asks`, by id, sent one at a time as an app would wait for each.
    fn talk(real: Real, asks: &[(&str, Value)]) -> (Vec<Value>, Vec<Value>) {
        struct Out(Sender<Value>);
        impl Write for Out {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                for l in String::from_utf8_lossy(b).lines().filter(|l| !l.is_empty()) {
                    self.0.send(serde_json::from_str(l).unwrap()).unwrap();
                }
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let (app, lines) = channel::<String>();
        let (tx, rx) = channel();
        let t = std::thread::spawn(move || {
            serve(
                "sums-sy",
                "Sums.",
                lines.into_iter(),
                std::io::LineWriter::new(Out(tx)),
                real,
            );
        });
        let (mut answers, mut told) = (vec![], vec![]);
        for (i, (method, params)) in asks.iter().enumerate() {
            app.send(json!({"id": i, "method": method, "params": params}).to_string())
                .unwrap();
            loop {
                let v = rx.recv_timeout(Duration::from_secs(10)).unwrap();
                if v["id"] == json!(i) {
                    answers.push(v);
                    break;
                }
                told.push(v);
            }
        }
        drop(app);
        t.join().unwrap();
        (answers, told)
    }

    fn names(v: &Value) -> Vec<&str> {
        v["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn it_waits_with_two_tools_and_starts_nothing() {
        let starts = Arc::new(AtomicUsize::new(0));
        let (a, told) = talk(
            adder(starts.clone()),
            &[
                ("initialize", json!({"protocolVersion": "2025-03-26"})),
                ("tools/list", json!({})),
                ("ping", json!({})),
                ("resources/list", json!({})),
            ],
        );
        assert_eq!(a[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(names(&a[1]), [OPEN, USE]);
        assert_eq!(a[3]["error"]["code"], -32601);
        assert!(told.is_empty());
        assert_eq!(starts.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn an_agent_opens_it_mid_chat_and_calls_its_tools() {
        let starts = Arc::new(AtomicUsize::new(0));
        let (a, told) = talk(
            adder(starts.clone()),
            &[
                ("tools/call", json!({"name": OPEN})),
                (
                    "tools/call",
                    json!({"name": USE, "_meta": {"progressToken": 7},
                           "arguments": {"name": "add", "arguments": {"n": [2, 3]}}}),
                ),
                (
                    "tools/call",
                    json!({"name": USE, "arguments": {"name": "add", "arguments": "{\"n\": [4]}"}}),
                ),
                (
                    "tools/call",
                    json!({"name": "add", "arguments": {"n": [5]}}),
                ),
                ("tools/call", json!({"name": USE, "arguments": {}})),
                ("tools/list", json!({})),
                ("tools/list", json!({"cursor": "2"})),
            ],
        );
        let text = a[0]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(
            text.starts_with("Sums.\n\nCall these with use_tool:"),
            "{text}"
        );
        assert!(
            text.contains("\"add\"") && text.contains("\"die\""),
            "{text}"
        );
        assert_eq!(
            a[1]["result"],
            json!({"sum": 5, "meta": {"progressToken": 7}})
        );
        assert_eq!(a[2]["result"]["sum"], 4);
        assert_eq!(a[3]["result"]["sum"], 5);
        assert_eq!(a[4]["result"]["isError"], true);
        // An app that asks again gets the server's own tools too, and ours once.
        assert_eq!(names(&a[5]), [OPEN, USE, "add"]);
        assert_eq!(names(&a[6]), ["die"]);
        assert_eq!(told[0]["method"], "notifications/tools/list_changed");
        assert_eq!(starts.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_server_that_stops_says_why_and_opens_again_on_the_next_call() {
        let starts = Arc::new(AtomicUsize::new(0));
        let add = json!({"name": USE, "arguments": {"name": "add", "arguments": {"n": [1]}}});
        let (a, _) = talk(
            adder(starts.clone()),
            &[
                // Straight to a tool, without opening it first.
                ("tools/call", add.clone()),
                ("tools/call", json!({"name": "die"})),
                ("tools/call", add),
            ],
        );
        assert_eq!(a[0]["result"]["sum"], 1);
        assert_eq!(a[1]["error"]["message"], "sums-sy: it broke");
        assert_eq!(a[2]["result"]["sum"], 1);
        assert_eq!(starts.load(Ordering::SeqCst), 2);

        let (a, _) = talk(
            Arc::new(|_, _| Err("no index".into())),
            &[("tools/call", json!({"name": OPEN}))],
        );
        assert_eq!(a[0]["result"]["isError"], true);
        assert_eq!(
            a[0]["result"]["content"][0]["text"],
            "sums-sy didn't open: no index"
        );
    }
}
