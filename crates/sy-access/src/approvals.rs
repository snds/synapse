//! "Ask first" (item 12, S8): a tool call that may change something, for an identity whose policy
//! says `mcp_writes = "ask"`, waits here for a person's answer.
//!
//! - **How you're asked:** on the Mac, a dialog ("Allow once" or "Deny", Deny the default). Any
//!   platform: `sy-access approvals` lists what's waiting, `sy-access approve <n>` or
//!   `sy-access deny <n>` answers it. The Synapse app gets the same two methods later.
//! - **No answer is a no:** after [`WAIT`], the call is refused. Nothing is ever allowed for
//!   longer than the one call; there is no "always".
//! - **The arguments shown come from the agent** and are labelled so: a model can write anything
//!   there, including words meant to talk you into clicking Allow.

use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// How long a call waits for an answer before it's refused.
pub const WAIT: Duration = Duration::from_secs(120);

/// What a person is asked about.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Request {
    pub service: String,
    pub identity: String,
    pub tool: String,
    /// The call's arguments as the agent sent them, cut to [`PREVIEW`] characters.
    pub arguments: String,
}

/// How much of the arguments a prompt shows.
pub const PREVIEW: usize = 400;

impl Request {
    pub fn new(service: &str, identity: &str, tool: &str, args: &serde_json::Value) -> Self {
        let mut a = if args.is_null() {
            String::new()
        } else {
            args.to_string()
        };
        if a.chars().count() > PREVIEW {
            a = a.chars().take(PREVIEW).collect::<String>() + "…";
        }
        Self {
            service: service.into(),
            identity: identity.into(),
            tool: tool.into(),
            arguments: a,
        }
    }

    /// The question, as the dialog shows it.
    pub fn question(&self) -> String {
        let mut q = format!(
            "Let {} run {} on {}, once?",
            self.identity, self.tool, self.service
        );
        if !self.arguments.is_empty() {
            q.push_str(&format!(
                "\n\nArguments, as the agent wrote them (not checked):\n{}",
                self.arguments
            ));
        }
        q
    }
}

/// One waiting call, as listed.
#[derive(Debug, Clone, Serialize)]
pub struct Waiting {
    pub n: u64,
    #[serde(flatten)]
    pub request: Request,
    /// Seconds until it's refused.
    pub refused_in: u64,
}

struct Slot {
    request: Request,
    until: Instant,
    answer: Option<bool>,
}

/// What every connection shares: the calls waiting for an answer.
#[derive(Default)]
pub struct Approvals {
    slots: Mutex<(u64, BTreeMap<u64, Slot>)>,
    changed: Condvar,
}

impl std::fmt::Debug for Approvals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Approvals")
    }
}

/// How the call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Allowed,
    Denied,
    TimedOut,
}

impl Approvals {
    /// Adds a call to the list. Returns its number.
    pub fn add(&self, request: Request, wait: Duration) -> u64 {
        let Ok(mut g) = self.slots.lock() else {
            return 0;
        };
        g.0 += 1;
        let n = g.0;
        g.1.insert(
            n,
            Slot {
                request,
                until: Instant::now() + wait,
                answer: None,
            },
        );
        drop(g);
        self.changed.notify_all();
        n
    }

    /// Waits for call `n`'s answer, and takes it off the list.
    pub fn wait(&self, n: u64) -> Outcome {
        let Ok(mut g) = self.slots.lock() else {
            return Outcome::Denied;
        };
        loop {
            let Some(slot) = g.1.get(&n) else {
                return Outcome::Denied;
            };
            if let Some(a) = slot.answer {
                g.1.remove(&n);
                return if a { Outcome::Allowed } else { Outcome::Denied };
            }
            let left = slot.until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                g.1.remove(&n);
                return Outcome::TimedOut;
            }
            g = match self.changed.wait_timeout(g, left) {
                Ok((g, _)) => g,
                Err(_) => return Outcome::Denied,
            };
        }
    }

    /// Answers call `n`. False when nothing by that number is waiting (answered, or timed out).
    pub fn answer(&self, n: u64, allow: bool) -> bool {
        let Ok(mut g) = self.slots.lock() else {
            return false;
        };
        let Some(slot) = g.1.get_mut(&n) else {
            return false;
        };
        if slot.answer.is_some() {
            return false;
        }
        slot.answer = Some(allow);
        drop(g);
        self.changed.notify_all();
        true
    }

    /// What's waiting now, oldest first.
    pub fn list(&self) -> Vec<Waiting> {
        let Ok(g) = self.slots.lock() else {
            return vec![];
        };
        let now = Instant::now();
        g.1.iter()
            .filter(|(_, s)| s.answer.is_none())
            .map(|(n, s)| Waiting {
                n: *n,
                request: s.request.clone(),
                refused_in: s.until.saturating_duration_since(now).as_secs(),
            })
            .collect()
    }
}

/// Shows the Mac's dialog for call `n`, and answers it with the button clicked. Runs on its own
/// thread; a dialog that can't be shown leaves the CLI answer, then the timeout.
#[cfg(target_os = "macos")]
pub fn prompt(approvals: std::sync::Arc<Approvals>, n: u64, request: &Request) {
    let text = request.question();
    std::thread::spawn(move || {
        // The text goes in as an argument, never into the script, so nothing in it can run. It
        // always starts with "Let", so osascript can't mistake it for an option.
        let script = format!(
            "display dialog (item 1 of argv) with title \"Synapse: ask first\" buttons {{\"Deny\", \"Allow once\"}} default button \"Deny\" cancel button \"Deny\" giving up after {} with icon caution",
            WAIT.as_secs().saturating_sub(5)
        );
        let out = std::process::Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                script.as_str(),
                "-e",
                "end run",
                text.as_str(),
            ])
            .stdin(std::process::Stdio::null())
            .output();
        if let Ok(o) = out {
            let said = String::from_utf8_lossy(&o.stdout);
            if o.status.success()
                && said.contains("button returned:Allow once")
                && !said.contains("gave up:true")
            {
                approvals.answer(n, true);
            } else if String::from_utf8_lossy(&o.stderr).contains("(-128)") {
                // Deny is the cancel button: osascript reports "User canceled. (-128)". Any other
                // failure (no screen to show it on) leaves the call to the CLI and the timeout.
                approvals.answer(n, false);
            }
        }
    });
}

/// Elsewhere there's no dialog yet: the call waits for `sy-access approve`.
#[cfg(not(target_os = "macos"))]
pub fn prompt(_: std::sync::Arc<Approvals>, _: u64, _: &Request) {}
