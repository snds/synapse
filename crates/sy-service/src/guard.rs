//! The destructive-tool guard's ask, in the service (Stage L item L1.6, LS2, exit test X4).
//!
//! A destructive MCP tool (`propose_retire`) runs in `sy-service --mcp`, a process the agent app
//! starts. Before it saves anything it asks a person here, through the local API, and waits:
//!
//! - **`guard_ask`** (from the MCP process): the planned effect, and the plan's hash. It waits for
//!   the person's answer, at most [`WAIT`]. No answer is a no. With no app watching, it is a no at
//!   once: there is no one to ask.
//! - **`guard_watch`** and **`guard_answer`** (from the app only): the app's shell follows what is
//!   waiting, shows it (SY-05), and answers. Only a connection from the program registered as the
//!   access process's `ui` role may watch or answer (the same caller check as "Ask first", D110,
//!   D199). The agent's MCP tools have no way to answer, and neither does an agent's shell: `sy`,
//!   a script or any other program running as you is refused.
//! - **A yes names the plan.** The answer carries the hash of the plan the person saw. A yes for
//!   any other plan is refused, so what is saved is exactly what was shown.
//!
//! The waiting list itself is the access process's [`Approvals`] (one call, one answer, a deadline,
//! and whether an app is watching), reused here, never copied. Reference: `docs/stage-l/guard.md`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{Value, json};
use sy_access::approvals::{Approvals, Outcome, Request};

/// How long an ask waits for the person before it is a no.
pub const WAIT: Duration = sy_access::approvals::WAIT;

/// The longest one `guard_watch` waits for news (under the app's own wait for the answer).
pub const WATCH_MAX_S: u64 = 20;

/// The words an agent gets for each kind of no.
pub const NO_APP: &str = "This removes or moves files, so a person must confirm it in Synapse first, and Synapse isn't open to ask. Nothing was proposed.";
pub const TIMED_OUT: &str =
    "No one answered in Synapse within 2 minutes, so it's a no. Nothing was proposed.";
pub const DECLINED: &str = "The person said no in Synapse. Nothing was proposed.";

/// The asks waiting for a person, and who may answer them.
pub struct Guards {
    waiting: Approvals,
    /// Each waiting ask's planned effect, by number, as the app shows it.
    asks: Mutex<BTreeMap<u64, Value>>,
    /// How long an ask waits.
    pub wait: Duration,
    /// The access process's folder, whose registry says which program is the app.
    pub access: Option<PathBuf>,
}

impl Default for Guards {
    fn default() -> Guards {
        Guards {
            waiting: Approvals::default(),
            asks: Mutex::default(),
            wait: WAIT,
            access: sy_access::daemon::data_dir(),
        }
    }
}

impl std::fmt::Debug for Guards {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Guards")
    }
}

/// The text fields an ask carries, and the most of each.
const FIELDS: [(&str, usize); 4] = [("tool", 64), ("agent", 120), ("title", 200), ("why", 500)];

impl Guards {
    /// With asks waiting `wait`, and the app known from the registry in `access`.
    pub fn new(wait: Duration, access: Option<PathBuf>) -> Guards {
        Guards {
            wait,
            access,
            ..Guards::default()
        }
    }

    /// Asks the person, and waits for the answer: `{"answer": "yes"}`, or
    /// `{"answer": "no", "why": …}` for the agent.
    pub fn ask(&self, params: &Value) -> Result<Value, String> {
        let ask = shape(params)?;
        if !self.waiting.app_watching() {
            return Ok(no(NO_APP));
        }
        let request = Request {
            service: "synapse".to_owned(),
            identity: ask["agent"].as_str().unwrap_or("").to_owned(),
            tool: ask["tool"].as_str().unwrap_or("").to_owned(),
            arguments: ask["plan"].as_str().unwrap_or("").to_owned(),
        };
        let n = self.waiting.add(request, self.wait);
        if let Ok(mut asks) = self.asks.lock() {
            asks.insert(n, ask);
        }
        let (outcome, _) = self.waiting.wait_for(n);
        if let Ok(mut asks) = self.asks.lock() {
            asks.remove(&n);
        }
        Ok(match outcome {
            Outcome::Allowed => json!({"answer": "yes"}),
            Outcome::Denied => no(DECLINED),
            Outcome::TimedOut => no(TIMED_OUT),
        })
    }

    /// For the app: returns when what's waiting changes (at once when `after` isn't the current
    /// version), or after `wait_s` seconds: `{"version", "waiting": [ask + n + refused_in]}`.
    pub fn watch(&self, after: Option<u64>, wait_s: u64) -> Value {
        let (version, waiting) = match after {
            Some(v) => self
                .waiting
                .watch(v, Duration::from_secs(wait_s.min(WATCH_MAX_S))),
            None => self.waiting.watch(u64::MAX, Duration::ZERO),
        };
        let asks = self.asks.lock().map(|a| a.clone()).unwrap_or_default();
        let waiting: Vec<Value> = waiting
            .into_iter()
            .filter_map(|w| {
                let mut a = asks.get(&w.n)?.clone();
                a["n"] = json!(w.n);
                a["refused_in"] = json!(w.refused_in);
                Some(a)
            })
            .collect();
        json!({"version": version, "waiting": waiting})
    }

    /// For the app: the person's answer to ask `n`, for the plan they saw. Ok(false) when it is no
    /// longer waiting (answered, or out of time).
    pub fn answer(&self, n: u64, yes: bool, plan: &str) -> Result<bool, String> {
        let shown = self
            .asks
            .lock()
            .map_err(|e| e.to_string())?
            .get(&n)
            .and_then(|a| a["plan"].as_str().map(str::to_owned));
        let Some(shown) = shown else {
            return Ok(false);
        };
        if yes && shown != plan {
            return Err("that isn't the plan this ask showed; nothing was answered".to_owned());
        }
        Ok(self.waiting.answer(n, yes, "in the app"))
    }

    /// Whether the program behind `pid` is the app: registered as the access process's `ui`
    /// role, at its path and hash (D110). Err says why not.
    pub fn is_app(&self, pid: Option<i32>) -> Result<(), String> {
        let access = self
            .access
            .as_deref()
            .ok_or("no data folder for the access process")?;
        let pid = pid.ok_or("the caller can't be identified")?;
        app_program(access, pid)
    }
}

#[cfg(unix)]
fn app_program(access: &Path, pid: i32) -> Result<(), String> {
    use sy_access::daemon::{Registry, Role};
    let exe =
        sy_access::daemon::transport::exe_of(pid).ok_or("the caller's program can't be found")?;
    match Registry::load(access)?.role_of(&exe)? {
        Role::Ui => Ok(()),
        other => Err(format!(
            "{} is registered as the {} role; only the app answers",
            exe.display(),
            other.name()
        )),
    }
}

#[cfg(not(unix))]
fn app_program(_: &Path, _: i32) -> Result<(), String> {
    Err("the app's caller check isn't built for this system yet".to_owned())
}

fn no(why: &str) -> Value {
    json!({"answer": "no", "why": why})
}

/// An ask as the app shows it: the known fields only, each bounded, with as many places kept
/// as files that go.
fn shape(p: &Value) -> Result<Value, String> {
    let mut out = serde_json::Map::new();
    for (k, max) in FIELDS {
        let t = p[k].as_str().unwrap_or("");
        if t.chars().count() > max {
            return Err(format!("{k} is too long"));
        }
        out.insert(k.to_owned(), json!(t));
    }
    let list = |k: &str| -> Vec<String> {
        p[k].as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let (removes, creates) = (list("removes"), list("creates"));
    if removes.is_empty() || removes.len() > 20 || removes.len() != creates.len() {
        return Err("an ask names 1 to 20 files that go, each with where it is kept".to_owned());
    }
    let plan = p["plan"].as_str().unwrap_or("");
    if plan.len() != 64 || !plan.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("an ask carries its plan's hash".to_owned());
    }
    out.insert("removes".to_owned(), json!(removes));
    out.insert("creates".to_owned(), json!(creates));
    out.insert("plan".to_owned(), json!(plan));
    Ok(Value::Object(out))
}
