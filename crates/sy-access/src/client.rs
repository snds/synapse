//! How a tool asks the access process (item 4), and what it gets when the process can't answer:
//! a refusal that says how to fix it, never a guess and never a partial answer (S12, K7).

#[cfg(unix)]
use crate::daemon::{API, MAX_LINE, read_line_limited, socket_path};
use crate::engine::{Decision, Outcome};
use serde_json::Value;
#[cfg(unix)]
use serde_json::json;
#[cfg(unix)]
use std::io::{BufReader, Write};
use std::path::Path;
use std::time::Duration;

/// How long a tool waits for an answer before it refuses on its own.
pub const WAIT: Duration = Duration::from_secs(10);

#[cfg(unix)]
pub struct Client {
    read: BufReader<std::os::unix::net::UnixStream>,
    write: std::os::unix::net::UnixStream,
    next: u64,
    pub role: String,
}

#[cfg(unix)]
impl Client {
    /// The connection itself, once a gateway is open: from here it only relays lines (item 12).
    /// The answer limit ([`WAIT`]) is lifted: a relay may sit quiet as long as the app does, or
    /// while you decide on an "ask first" call, and that quiet isn't the end of the connection.
    pub fn into_relay(
        self,
    ) -> (
        BufReader<std::os::unix::net::UnixStream>,
        std::os::unix::net::UnixStream,
    ) {
        let _ = self.read.get_ref().set_read_timeout(None);
        (self.read, self.write)
    }

    /// How long to wait for each answer from here on ([`WAIT`] at first): a watch
    /// (`approvals.list` with `wait_s`) needs longer than its own wait.
    pub fn set_wait(&self, wait: Duration) -> Result<(), String> {
        self.read
            .get_ref()
            .set_read_timeout(Some(wait))
            .map_err(|e| e.to_string())
    }

    /// Connects and says hello. An error is a sentence for the person.
    pub fn connect(data: &Path, client: &str) -> Result<Self, String> {
        let path = socket_path(data);
        let s =
            std::os::unix::net::UnixStream::connect(&path).map_err(|e| connect_error(&path, &e))?;
        s.set_read_timeout(Some(WAIT)).map_err(|e| e.to_string())?;
        let write = s.try_clone().map_err(|e| e.to_string())?;
        let mut c = Self {
            read: BufReader::new(s),
            write,
            next: 0,
            role: String::new(),
        };
        let hello = c.call("hello", json!({"api": API, "client": client}))?;
        c.role = hello["role"].as_str().unwrap_or_default().to_owned();
        Ok(c)
    }

    /// One request and its answer.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        if writeln!(self.write, "{line}")
            .and_then(|()| self.write.flush())
            .is_err()
        {
            // The process may have refused this caller and closed before reading: its one line
            // saying why is still waiting, so read it rather than lose it.
            if let Ok(Some(text)) = read_line_limited(&mut self.read, MAX_LINE)
                && let Ok(msg) = serde_json::from_str::<Value>(&text)
                && let Some(m) = msg["error"]["message"].as_str()
            {
                return Err(m.to_owned());
            }
            return Err("the access process closed the connection".to_owned());
        }
        loop {
            let Some(text) = read_line_limited(&mut self.read, MAX_LINE)? else {
                return Err("the access process closed the connection".into());
            };
            let msg: Value = serde_json::from_str(&text)
                .map_err(|_| "the access process answered with something unreadable".to_owned())?;
            // A refusal before hello (the caller check) comes with a null id.
            if let Some(e) = msg.get("error")
                && (msg["id"] == json!(id) || msg["id"].is_null())
            {
                return Err(e["message"].as_str().unwrap_or("refused").to_owned());
            }
            if msg["id"] == json!(id) {
                return Ok(msg["result"].clone());
            }
        }
    }
}

/// What a failed connection means. No socket, or no one listening on it, is a stopped process.
/// Anything else (most often "Operation not permitted" from a sandbox such as Claude Code's, which
/// denies the agent's tools the socket) means the process may be running but this caller can't
/// reach it, and starting it again wouldn't help.
pub fn connect_error(path: &Path, e: &std::io::Error) -> String {
    use std::io::ErrorKind::{ConnectionRefused, NotFound};
    match e.kind() {
        NotFound | ConnectionRefused => NOT_RUNNING.to_owned(),
        _ => format!("{BLOCKED} ({e}) at {}", path.display()),
    }
}

/// The reason when nothing is listening.
pub const NOT_RUNNING: &str = "the access process isn't running";
/// How a blocked connection's reason starts.
pub const BLOCKED: &str = "this tool isn't allowed to reach the access process's socket";

/// `sy-access` as a person can paste it into a terminal: its full path when it can be found from
/// this program ([`access_near`]), since it may not be on PATH; otherwise the bare name.
pub fn access_program() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|e| access_near(&e))
        .map_or_else(
            || "sy-access".to_owned(),
            |p| shell_word(&p.display().to_string()),
        )
}

/// Where `sy-access` is, seen from the program at `exe`: beside it (a build puts the two
/// together), or, for a program inside an installed Mac app, in that app's own access bundle
/// beside it (`<Name>.app` and `<Name> Access.app`, as `scripts/bundle-access.py` names it).
pub fn access_near(exe: &Path) -> Option<std::path::PathBuf> {
    let beside = exe.parent()?.join("sy-access");
    if beside.is_file() {
        return Some(beside);
    }
    // The outermost `.app` holding this program: a helper app sits inside the app itself.
    let app = exe
        .ancestors()
        .filter(|a| a.extension().is_some_and(|x| x == "app"))
        .last()?;
    let name = app.file_stem()?.to_str()?;
    let bundled = app
        .parent()?
        .join(format!("{name} Access.app"))
        .join("Contents")
        .join("MacOS")
        .join("sy-access");
    bundled.is_file().then_some(bundled)
}

/// A word quoted for a POSIX shell when it needs it.
fn shell_word(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-~:".contains(c))
    {
        s.to_owned()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// The fix that goes with a refusal's reason, when the access process never got to answer the
/// request itself: it isn't running, its socket is blocked, or it turned the caller away.
pub fn fix_for(reason: &str) -> String {
    fix_with(reason, &access_program())
}

/// [`fix_for`], naming `sy-access` as `access` (its full path where that's known), so each
/// command is one a person can paste.
pub fn fix_with(reason: &str, access: &str) -> String {
    // The access process names the program it turned away: `<path> isn't a registered helper`.
    let turned_away = [
        " isn't a registered helper",
        " has changed since it was registered",
    ]
    .iter()
    .find_map(|tail| reason.find(tail).map(|at| reason[..at].trim()));
    if reason.starts_with(BLOCKED) {
        "a sandbox is likely blocking the socket: allow that path for this tool (in Claude Code, add the socket's path to `sandbox.network.allowUnixSockets` in its settings), or run the tool outside the sandbox".into()
    } else if reason == NOT_RUNNING {
        format!(
            "start the access process with `{access} serve`, or turn on starting at login (`{access} autostart on`)"
        )
    } else if reason.contains("can't be found") {
        // On the Mac the caller check reads the path as it was typed (K2's known gap until SP3b).
        "start the program by its full path (/Users/…/sy, not target/debug/sy)".into()
    } else if let Some(program) = turned_away {
        let program = if program.is_empty() {
            "<full path>".to_owned()
        } else {
            shell_word(program)
        };
        format!(
            "in a plain terminal, run `{access} register helper {program}` (a rebuild changes its SHA-256, so the program is registered again by hand)"
        )
    } else {
        format!("see `{access} audit --last 5` for what the access process recorded")
    }
}

/// Asks for a decision. Whatever goes wrong (not running, refused caller, timeout, a malformed
/// answer), the tool gets a refusal with a fix, so it hands out nothing.
pub fn decide(data: &Path, client: &str, params: Value) -> Decision {
    let closed = |why: String| Decision {
        outcome: Outcome::Refuse {
            fix: fix_for(&why),
            reason: why,
            wall: None,
        },
        steps: vec![],
    };
    #[cfg(unix)]
    {
        let answer = Client::connect(data, client).and_then(|mut c| c.call("decide", params));
        match answer {
            Ok(v) => serde_json::from_value::<DecisionIn>(v)
                .map(DecisionIn::into_decision)
                .unwrap_or_else(|_| {
                    closed("the access process answered with something unreadable".into())
                }),
            Err(e) => closed(e),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (data, client, params);
        closed("the access process isn't built for Windows yet (item 17)".into())
    }
}

/// A decision as it comes over the wire. A tool needs only the outcome; `explain` shows steps.
#[derive(serde::Deserialize)]
struct DecisionIn {
    outcome: OutcomeIn,
}

#[derive(serde::Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
enum OutcomeIn {
    Release {
        identity: String,
        presence: bool,
        presence_window_minutes: Option<u32>,
        #[serde(rename = "override")]
        overridden: bool,
    },
    Refuse {
        reason: String,
        fix: String,
    },
}

impl DecisionIn {
    fn into_decision(self) -> Decision {
        let outcome = match self.outcome {
            OutcomeIn::Release {
                identity,
                presence,
                presence_window_minutes,
                overridden,
            } => Outcome::Release {
                identity,
                presence,
                presence_window_minutes,
                overridden,
            },
            OutcomeIn::Refuse { reason, fix } => Outcome::Refuse {
                reason,
                fix,
                wall: None,
            },
        };
        Decision {
            outcome,
            steps: vec![],
        }
    }
}
