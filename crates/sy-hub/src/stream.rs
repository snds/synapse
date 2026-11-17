//! The event stream (Stage L item L5.8; plan 18 §6.2, §6.5 "What syncs"): this hub's live state as
//! one log per device, numbered, in order, and signed before it leaves the machine.
//!
//! - **One writer per record.** Every entry in the hub's log (`events` in `hub.sqlite`) is this
//!   device's, numbered by `seq`, rising with no reuse. Another hub and the phone keep a read view
//!   per device and never write into it, so nothing ever merges.
//! - **Ordering.** `(device, seq)` names an event once. Within a device, `seq` is the order. Across
//!   devices there is no shared order; a reader sorts by `at` only to show them.
//! - **Types.** Each event has a `kind` and the `family` it belongs to ([`family`]): `session`,
//!   `claim`, `lease`, `gate`, `handoff` or `other`. New kinds from later items need no change here.
//! - **Reading here** ([`since`], [`Subscription`]): the service and the app read from a cursor,
//!   filtered by repository, session or family. Entries trimmed from SQLite are read back from the
//!   git ledger. A local read sees every repository: the persona walls apply when events leave.
//! - **Leaving the machine** ([`outbound`]): the persona walls (D15) run first. Only events whose
//!   repository is in the open class ([`SENDABLE`]) go; anything employer-walled, or whose class
//!   isn't known, stays here. The batch is then signed ([`Signer`]). Encryption is the transport's
//!   job (L5.9, LS12).
//! - **Arriving** ([`accept`]): a batch from another hub counts only when its key is trusted for
//!   that device, its signature matches, and it starts exactly where the reader's cursor is.
//! - **Never in the clear** (§6.5, LS12): no prompt, transcript, file content or diff is ever an
//!   event. The hub's own sentences hold ids, paths and counts; a gate ([`Gate`]) is typed and keeps
//!   only the hook, the tool, the outcome, the gate's id and a path.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::process::Command;
use std::time::{Duration, Instant};

use base64::Engine;
use ed25519_dalek::VerifyingKey;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::lease::LeaseSignature;
use crate::ledger::{self, iso};
use crate::registry::now;
use crate::store::{Store, err};

/// The wire format's version.
pub const VERSION: u32 = 1;
/// What a batch signature covers starts with this, so it can't be taken for a lease's.
const DOMAIN: &str = "sy-hub-stream-v1";
/// The one class whose events may leave this machine: the open class (`sy_access`'s
/// `OPEN_CLASS`). Employer and every other walled class stay here (D15).
pub const SENDABLE: &str = "personal";
/// The longest sentence an event carries, in characters.
pub const WHAT_MAX: usize = 300;
/// The longest typed value an event carries, in characters.
pub const VALUE_MAX: usize = 512;
/// The most events one read returns.
pub const PAGE: usize = 500;
/// The typed facts an event may carry. Anything else is never written and never sent.
pub const DATA_KEYS: &[&str] = &[
    "hook", "tool", "outcome", "gate", "path", "ms",
    // The harness run a gate decision belongs to (L4.4's last-run view).
    "harness", "run",
];
/// How often a waiting subscription looks again.
const POLL: Duration = Duration::from_millis(200);

/// One event, as the stream carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct StreamEvent {
    /// The hub that wrote it: its only writer.
    pub device: String,
    /// Its number on that hub, rising, never reused.
    #[ts(type = "number")]
    pub seq: u64,
    /// When, in seconds since 1970, by that hub's clock.
    #[ts(type = "number")]
    pub at: u64,
    /// The same, as an ISO 8601 time in UTC.
    pub time: String,
    /// The repository it's about, as its shared git folder. The persona walls are decided by it.
    pub repo: String,
    pub kind: String,
    /// `session`, `claim`, `lease`, `gate`, `handoff` or `other`.
    pub family: String,
    pub session: Option<String>,
    /// What happened, in a sentence of ids, paths and counts.
    pub what: String,
    /// Typed facts, only from [`DATA_KEYS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<BTreeMap<String, String>>,
}

/// The family a kind belongs to, for filters and for the screens that read the stream.
pub fn family(kind: &str) -> &'static str {
    match kind {
        "begin" | "end" | "lost" | "item" | "pin" => "session",
        "claim" | "release" | "reserve" | "paused" | "cleared" => "claim",
        "device-removed" => "lease",
        "gate" => "gate",
        // A lease passed in a handoff, and the family tree's links, belong with handoffs (L5.7).
        "lease-passed" | "family" => "handoff",
        k if k == "lease" || k.starts_with("lease-") => "lease",
        k if k == "handoff" || k.starts_with("handoff-") => "handoff",
        _ => "other",
    }
}

/// What a read returned.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct StreamBatch {
    /// This hub.
    pub device: String,
    /// The events after the cursor that matched, oldest first.
    pub events: Vec<StreamEvent>,
    /// The last number looked at: the next read starts after it.
    #[ts(type = "number")]
    pub through: u64,
    /// Some events after the cursor are gone from both the hub and the ledger (the ledger couldn't
    /// be written for a long time). The read goes on past them.
    pub missed: bool,
}

/// Which events a reader wants. Empty means all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub repo: Option<String>,
    pub session: Option<String>,
    pub families: Vec<String>,
}

impl Filter {
    pub fn matches(&self, e: &StreamEvent) -> bool {
        self.repo.as_ref().is_none_or(|r| *r == e.repo)
            && self
                .session
                .as_ref()
                .is_none_or(|s| e.session.as_ref() == Some(s))
            && (self.families.is_empty() || self.families.contains(&e.family))
    }
}

/// This hub's events after `after`, up to `limit`, oldest first.
pub fn since(store: &Store, after: u64, limit: usize) -> Result<StreamBatch, String> {
    read(store, after, limit, &Filter::default())
}

/// The newest number this hub has given an event; 0 before the first.
pub fn head(store: &Store) -> Result<u64, String> {
    let conn = store.open()?;
    let n: Option<i64> = conn
        .query_row(
            "SELECT seq FROM sqlite_sequence WHERE name = 'events'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    Ok(n.unwrap_or(0).max(0) as u64)
}

fn read(store: &Store, after: u64, limit: usize, filter: &Filter) -> Result<StreamBatch, String> {
    let limit = limit.clamp(1, PAGE);
    let conn = store.open()?;
    let device: String = conn
        .query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    let oldest: Option<i64> = conn
        .query_row("SELECT min(seq) FROM events", [], |r| r.get(0))
        .map_err(err)?;
    let mut out: Vec<StreamEvent> = Vec::new();
    let mut missed = false;
    let mut through = after;
    // Older entries are trimmed from SQLite once the ledger has them: read those from the ledger.
    if let Some(oldest) = oldest.map(|o| o as u64)
        && oldest > after + 1
    {
        let mut old: Vec<StreamEvent> = ledger::read(store)?
            .into_iter()
            .filter(|e| e.device == device && e.seq > after && e.seq < oldest)
            .map(|e| StreamEvent {
                family: family(&e.kind).to_owned(),
                device: e.device,
                seq: e.seq,
                at: e.at,
                time: e.time,
                repo: e.repo,
                kind: e.kind,
                session: e.session,
                what: e.what,
                data: e.data,
            })
            .collect();
        old.sort_by_key(|e| e.seq);
        let mut want = after + 1;
        for e in old.into_iter().take(limit) {
            missed |= e.seq != want;
            want = e.seq + 1;
            through = e.seq;
            out.push(e);
        }
        if out.len() < limit {
            missed |= want != oldest;
            through = through.max(oldest - 1);
        }
    }
    if out.len() < limit {
        let mut stmt = conn
            .prepare(
                "SELECT seq, at, repo, kind, session, what, data FROM events WHERE seq > ?1
                 ORDER BY seq LIMIT ?2",
            )
            .map_err(err)?;
        let rows = stmt
            .query_map(params![through as i64, (limit - out.len()) as i64], |r| {
                let at = r.get::<_, i64>(1)? as u64;
                let kind: String = r.get(3)?;
                Ok(StreamEvent {
                    device: device.clone(),
                    seq: r.get::<_, i64>(0)? as u64,
                    at,
                    time: iso(at),
                    repo: r.get(2)?,
                    family: family(&kind).to_owned(),
                    kind,
                    session: r.get(4)?,
                    what: r.get(5)?,
                    data: r
                        .get::<_, Option<String>>(6)?
                        .and_then(|d| serde_json::from_str(&d).ok()),
                })
            })
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        for e in rows {
            through = e.seq;
            out.push(e);
        }
    }
    out.retain(|e| filter.matches(e));
    Ok(StreamBatch {
        device,
        events: out,
        through,
        missed,
    })
}

/// A local reader that follows the stream from a cursor: for the service and the app (the
/// last-run view, L4.4; the Coordination place, L5.19). It reads the hub's file, so it sees what
/// the CLI, the hooks and the service write, from any process.
#[derive(Debug, Clone)]
pub struct Subscription {
    store: Store,
    cursor: u64,
    filter: Filter,
}

impl Subscription {
    /// Starts after everything already logged.
    pub fn from_now(store: &Store, filter: Filter) -> Result<Subscription, String> {
        Ok(Subscription {
            cursor: head(store)?,
            store: store.clone(),
            filter,
        })
    }

    /// Starts after `cursor`; 0 replays from the start (L4.4's replay).
    pub fn after(store: &Store, cursor: u64, filter: Filter) -> Subscription {
        Subscription {
            store: store.clone(),
            cursor,
            filter,
        }
    }

    /// The last number read.
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    /// What's new, without waiting. Moves the cursor past everything looked at.
    pub fn poll(&mut self) -> Result<StreamBatch, String> {
        let b = read(&self.store, self.cursor, PAGE, &self.filter)?;
        self.cursor = b.through;
        Ok(b)
    }

    /// Waits up to `timeout` for something new that matches, then returns what there is.
    pub fn wait(&mut self, timeout: Duration) -> Result<StreamBatch, String> {
        let start = Instant::now();
        loop {
            let b = if head(&self.store)? > self.cursor {
                self.poll()?
            } else {
                StreamBatch {
                    device: String::new(),
                    events: Vec::new(),
                    through: self.cursor,
                    missed: false,
                }
            };
            if !b.events.is_empty() || b.missed || start.elapsed() >= timeout {
                return Ok(b);
            }
            std::thread::sleep(POLL.min(timeout.saturating_sub(start.elapsed())));
        }
    }
}

// ---- Gates: a hook's decision, typed (for the last-run view, L4.4, and X12).

/// What a gate decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum GateOutcome {
    Allow,
    Block,
    Ask,
    Warn,
}

impl GateOutcome {
    pub fn word(self) -> &'static str {
        match self {
            GateOutcome::Allow => "allow",
            GateOutcome::Block => "block",
            GateOutcome::Ask => "ask",
            GateOutcome::Warn => "warn",
        }
    }
}

/// One gate decision in a session. It holds names, never what the tool was given: no command, no
/// file content, no diff and no prompt can be put in one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Gate {
    pub session: String,
    /// The hook, such as `PreToolUse`.
    pub hook: String,
    /// The tool, such as `Edit`.
    pub tool: String,
    pub outcome: GateOutcome,
    /// The gate's or rule's id, when one decided.
    pub gate: Option<String>,
    /// The file the tool was pointed at, relative to the session's worktree when inside it.
    pub path: Option<String>,
    /// How long the gate took.
    #[ts(type = "number | null")]
    pub ms: Option<u64>,
}

impl Gate {
    /// A gate from a Claude Code hook's input. Only `session_id`, `hook_event_name`, `tool_name`
    /// and `tool_input`'s `file_path` or `notebook_path` are read; everything else in the input
    /// (the command, the new text, the prompt, the transcript's path) is never looked at.
    pub fn from_claude_hook(
        input: &serde_json::Value,
        outcome: GateOutcome,
        gate: Option<&str>,
    ) -> Option<Gate> {
        let sid = input["session_id"].as_str().filter(|s| !s.is_empty())?;
        let path = ["file_path", "notebook_path"]
            .iter()
            .find_map(|k| input["tool_input"][*k].as_str())
            .map(str::to_owned);
        Some(Gate {
            session: format!("cc-{}", sid.chars().take(36).collect::<String>()),
            hook: input["hook_event_name"].as_str()?.to_owned(),
            tool: input["tool_name"].as_str()?.to_owned(),
            outcome,
            gate: gate.map(str::to_owned),
            path,
            ms: None,
        })
    }
}

/// The harness run a gate decision belongs to: the harness's id and the run's, as the harness
/// gate's run records name them (L4.4). Both are ids, never what the run was about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct RunRef {
    pub harness: String,
    pub run: String,
}

/// Logs a gate decision for a session this hub knows. Returns its number.
pub fn record_gate(store: &Store, g: &Gate) -> Result<u64, String> {
    record_gate_in(store, g, None)
}

/// Logs a gate decision, and the harness run it belongs to when there is one (L4.4). Returns its
/// number.
pub fn record_gate_in(store: &Store, g: &Gate, run: Option<&RunRef>) -> Result<u64, String> {
    if let Some(r) = run
        && !(token(&r.harness) && token(&r.run))
    {
        return Err(
            "a run's harness and id are letters, digits and . _ : @ - (up to 64)".to_owned(),
        );
    }
    for (what, v) in [
        ("session", &g.session),
        ("hook", &g.hook),
        ("tool", &g.tool),
    ] {
        if !token(v) {
            return Err(format!(
                "a gate's {what} is letters, digits and . _ : @ - (up to 64)"
            ));
        }
    }
    if g.gate.as_deref().is_some_and(|x| !token(x)) {
        return Err("a gate's id is letters, digits and . _ : @ - (up to 64)".to_owned());
    }
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let row: Option<(String, String)> = tx
        .query_row(
            "SELECT repo, json FROM sessions WHERE id = ?1",
            [&g.session],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    let Some((repo, json)) = row else {
        return Err(format!("{}: no such session", g.session));
    };
    let worktree = serde_json::from_str::<serde_json::Value>(&json)
        .ok()
        .and_then(|v| v["worktree"].as_str().map(str::to_owned));
    let path = match &g.path {
        Some(p) => Some(relative(p, worktree.as_deref()).ok_or_else(|| {
            format!("a gate's path is up to {VALUE_MAX} characters with no control characters")
        })?),
        None => None,
    };
    let mut data = BTreeMap::new();
    data.insert("hook".to_owned(), g.hook.clone());
    data.insert("tool".to_owned(), g.tool.clone());
    data.insert("outcome".to_owned(), g.outcome.word().to_owned());
    if let Some(x) = &g.gate {
        data.insert("gate".to_owned(), x.clone());
    }
    if let Some(p) = &path {
        data.insert("path".to_owned(), p.clone());
    }
    if let Some(ms) = g.ms {
        data.insert("ms".to_owned(), ms.to_string());
    }
    if let Some(r) = run {
        data.insert("harness".to_owned(), r.harness.clone());
        data.insert("run".to_owned(), r.run.clone());
    }
    let what = clip(&format!(
        "{} {} {}{}: {}{}",
        g.session,
        g.hook,
        g.tool,
        path.as_ref()
            .map(|p| format!(" on {p}"))
            .unwrap_or_default(),
        g.outcome.word(),
        g.gate
            .as_ref()
            .map(|x| format!(" by {x}"))
            .unwrap_or_default()
    ));
    tx.execute(
        "INSERT INTO events (at, repo, kind, session, what, data) VALUES (?1, ?2, 'gate', ?3, ?4, ?5)",
        params![
            now() as i64,
            repo,
            g.session,
            what,
            serde_json::to_string(&data).map_err(|e| e.to_string())?
        ],
    )
    .map_err(err)?;
    let seq = tx.last_insert_rowid() as u64;
    tx.commit().map_err(err)?;
    drop(conn);
    let _ = ledger::flush(store);
    Ok(seq)
}

/// One harness run as the hooks saw it: its gate events in order (L4.4's last-run view). Built
/// only from events, never inferred.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct GateRun {
    pub harness: String,
    pub run: String,
    /// The session whose hooks wrote it.
    pub session: Option<String>,
    /// Its first and last event, in seconds since 1970.
    #[ts(type = "number")]
    pub from: u64,
    #[ts(type = "number")]
    pub to: u64,
    /// Its gate events, oldest first.
    pub events: Vec<StreamEvent>,
}

/// The most runs [`gate_runs`] returns for one harness.
pub const RUNS_KEPT: usize = 20;

/// A harness's runs as this hub's hooks recorded them, newest first (by their last event), at most
/// [`RUNS_KEPT`]. The first is the harness's last run.
pub fn gate_runs(store: &Store, harness: &str) -> Result<Vec<GateRun>, String> {
    let top = head(store)?;
    let filter = Filter {
        families: vec!["gate".to_owned()],
        ..Filter::default()
    };
    let mut sub = Subscription::after(store, 0, filter);
    let mut runs: BTreeMap<String, GateRun> = BTreeMap::new();
    loop {
        let before = sub.cursor();
        let b = sub.poll()?;
        for e in b.events {
            let Some(d) = &e.data else { continue };
            let (Some(h), Some(r)) = (d.get("harness"), d.get("run")) else {
                continue;
            };
            if h != harness {
                continue;
            }
            let run = runs.entry(r.clone()).or_insert_with(|| GateRun {
                harness: h.clone(),
                run: r.clone(),
                session: e.session.clone(),
                from: e.at,
                to: e.at,
                events: Vec::new(),
            });
            run.to = run.to.max(e.at);
            run.events.push(e);
        }
        if b.through >= top || b.through == before {
            break;
        }
    }
    let mut out: Vec<GateRun> = runs.into_values().collect();
    let last = |r: &GateRun| r.events.last().map_or(0, |e| e.seq);
    out.sort_by(|a, b| b.to.cmp(&a.to).then_with(|| last(b).cmp(&last(a))));
    out.truncate(RUNS_KEPT);
    Ok(out)
}

pub(crate) fn token(s: &str) -> bool {
    (1..=64).contains(&s.chars().count())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:@-".contains(c))
}

fn plain(s: &str, max: usize) -> bool {
    s.chars().count() <= max && !s.chars().any(char::is_control)
}

fn clip(s: &str) -> String {
    if s.chars().count() <= WHAT_MAX {
        return s.to_owned();
    }
    let mut t: String = s.chars().take(WHAT_MAX - 1).collect();
    t.push('…');
    t
}

fn relative(path: &str, worktree: Option<&str>) -> Option<String> {
    let p = match worktree {
        Some(w) => path
            .strip_prefix(w)
            .and_then(|r| r.strip_prefix('/'))
            .unwrap_or(path),
        None => path,
    };
    (!p.is_empty() && plain(p, VALUE_MAX)).then(|| p.to_owned())
}

// ---- The persona walls (D15): what may leave this machine.

/// Which persona class a repository is in. `None` when it can't be told; such a repository's
/// events stay on this machine.
pub trait Walls {
    fn class_of(&self, repo: &str) -> Option<String>;
}

/// Knows no class, so nothing leaves. The default until the service supplies the access policy.
#[derive(Debug, Clone, Copy, Default)]
pub struct Closed;

impl Walls for Closed {
    fn class_of(&self, _: &str) -> Option<String> {
        None
    }
}

impl<F: Fn(&str) -> Option<String>> Walls for F {
    fn class_of(&self, repo: &str) -> Option<String> {
        self(repo)
    }
}

/// Classes a repository by its remotes' URLs, the way the access policy does (`sy_access`'s
/// `engine::classify`, D145): the service passes that function in, so the hub holds no policy and
/// no secret. Each repository is looked up once. A repository git can't read is unknown.
pub struct ByRemotes<F: Fn(&[String]) -> Option<String>> {
    classify: F,
    seen: RefCell<BTreeMap<String, Option<String>>>,
}

impl<F: Fn(&[String]) -> Option<String>> ByRemotes<F> {
    pub fn new(classify: F) -> Self {
        ByRemotes {
            classify,
            seen: RefCell::new(BTreeMap::new()),
        }
    }
}

impl<F: Fn(&[String]) -> Option<String>> Walls for ByRemotes<F> {
    fn class_of(&self, repo: &str) -> Option<String> {
        if repo.is_empty() {
            return None;
        }
        if let Some(c) = self.seen.borrow().get(repo) {
            return c.clone();
        }
        let mut cmd = Command::new("git");
        cmd.arg(format!("--git-dir={repo}")).args(["remote", "-v"]);
        let class = match crate::run_git(cmd, "remote", None) {
            Ok(text) => {
                let mut urls: Vec<String> = text
                    .lines()
                    .filter_map(|l| l.split_whitespace().nth(1).map(str::to_owned))
                    .collect();
                urls.sort();
                urls.dedup();
                (self.classify)(&urls)
            }
            Err(_) => None,
        };
        self.seen
            .borrow_mut()
            .insert(repo.to_owned(), class.clone());
        class
    }
}

// ---- Signing: the device key.

/// Signs a batch before it leaves. The hub's device key ([`crate::device_key::DeviceKey`]) is the
/// one implementation; pairing (L5.13) is how other machines come to trust it.
pub trait Signer {
    /// The key's id, as the receivers' roster names it.
    fn key(&self) -> String;
    /// An ed25519 signature over `bytes`, base64.
    fn sign(&self, bytes: &[u8]) -> Result<String, String>;
}

/// The old name of the hub's signer, from before pairing made device keys (L5.8). It is the
/// device key now; new code names [`crate::device_key::DeviceKey`].
pub type InterimKey = crate::device_key::DeviceKey;

/// A signed batch: every event of this device in `(after, through]` that may leave it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Sealed {
    pub v: u32,
    pub device: String,
    #[ts(type = "number")]
    pub after: u64,
    #[ts(type = "number")]
    pub through: u64,
    pub events: Vec<StreamEvent>,
    pub signature: LeaseSignature,
}

pub(crate) fn signed_bytes(s: &Sealed) -> Result<Vec<u8>, String> {
    #[derive(Serialize)]
    struct Signed<'a> {
        domain: &'a str,
        v: u32,
        device: &'a str,
        after: u64,
        through: u64,
        events: &'a [StreamEvent],
        alg: &'a str,
        key: &'a str,
    }
    serde_json::to_vec(&Signed {
        domain: DOMAIN,
        v: s.v,
        device: &s.device,
        after: s.after,
        through: s.through,
        events: &s.events,
        alg: &s.signature.alg,
        key: &s.signature.key,
    })
    .map_err(|e| e.to_string())
}

/// Whether an event may cross: typed facts only, short plain text.
fn clean(e: &StreamEvent) -> bool {
    token(&e.kind)
        && plain(&e.what, WHAT_MAX)
        && plain(&e.repo, 4096)
        && e.session.as_deref().is_none_or(token)
        && e.data.as_ref().is_none_or(|d| {
            d.iter()
                .all(|(k, v)| DATA_KEYS.contains(&k.as_str()) && plain(v, VALUE_MAX))
        })
}

/// The next batch to send to another device or the phone: this hub's events after `after`, with the
/// persona walls applied, signed. An event leaves only when `walls` puts its repository in
/// [`SENDABLE`]; nothing says how many stayed.
pub fn outbound(
    store: &Store,
    walls: &dyn Walls,
    signer: &dyn Signer,
    after: u64,
    limit: usize,
) -> Result<Sealed, String> {
    let b = since(store, after, limit)?;
    let events = b
        .events
        .into_iter()
        .filter(|e| walls.class_of(&e.repo).as_deref() == Some(SENDABLE))
        .map(|mut e| {
            e.what = clip(&e.what);
            e
        })
        .filter(clean)
        .collect();
    let mut s = Sealed {
        v: VERSION,
        device: b.device,
        after,
        through: b.through,
        events,
        signature: LeaseSignature {
            alg: "ed25519".to_owned(),
            key: signer.key(),
            sig: String::new(),
        },
    };
    s.signature.sig = signer.sign(&signed_bytes(&s)?)?;
    Ok(s)
}

/// Checks a batch from another hub before its events count, given the reader's cursor for that
/// device. Returns its events; the reader's cursor becomes `through`. Refused when the key isn't
/// trusted for that device or was removed, the signature doesn't match, it doesn't start at the
/// cursor (a gap or a replay), or an event is out of range, from another device, or not plain.
pub fn accept(store: &Store, s: &Sealed, cursor: u64) -> Result<Vec<StreamEvent>, String> {
    if s.v != VERSION {
        return Err(format!("stream version {} isn't known here", s.v));
    }
    let conn = store.open()?;
    let me: String = conn
        .query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    if s.device == me {
        return Err("a batch can't come from this machine".to_owned());
    }
    let key: Option<(String, String, i64, String)> = conn
        .query_row(
            "SELECT device, public, removed, scope FROM lease_keys WHERE key = ?1",
            [&s.signature.key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(err)?;
    let Some((device, public, removed, scope)) = key else {
        return Err(format!("{}: this key isn't trusted", s.signature.key));
    };
    if device != s.device || removed != 0 {
        return Err(format!(
            "{}: this key isn't trusted for {}",
            s.signature.key, s.device
        ));
    }
    // A scoped key (a phone's) reads; it never writes a stream (LS14).
    if scope != crate::roster::Scope::Full.word() {
        return Err(format!(
            "{}: this key may not send a stream",
            s.signature.key
        ));
    }
    if !verify(&public, s)? {
        return Err("the batch's signature doesn't match".to_owned());
    }
    if s.after < cursor {
        return Err(format!("a replay: events up to {cursor} were read already"));
    }
    if s.after > cursor {
        return Err(format!(
            "a gap: this batch starts after {}, the reader is at {cursor}",
            s.after
        ));
    }
    if s.through < s.after {
        return Err("the batch's range is backwards".to_owned());
    }
    let mut last = s.after;
    for e in &s.events {
        if e.device != s.device || e.seq <= last || e.seq > s.through {
            return Err(format!("event {} is out of order or range", e.seq));
        }
        if !clean(e) || e.family != family(&e.kind) {
            return Err(format!(
                "event {} carries more than the stream allows",
                e.seq
            ));
        }
        last = e.seq;
    }
    Ok(s.events.clone())
}

fn verify(public_b64: &str, s: &Sealed) -> Result<bool, String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    if s.signature.alg != "ed25519" {
        return Ok(false);
    }
    let Some(vk) = b64
        .decode(public_b64)
        .ok()
        .and_then(|pk| <[u8; 32]>::try_from(pk).ok())
        .and_then(|pk| VerifyingKey::from_bytes(&pk).ok())
    else {
        return Ok(false);
    };
    let Some(sig) = b64
        .decode(&s.signature.sig)
        .ok()
        .and_then(|b| ed25519_dalek::Signature::from_slice(&b).ok())
    else {
        return Ok(false);
    };
    Ok(vk.verify_strict(&signed_bytes(s)?, &sig).is_ok())
}
