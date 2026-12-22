//! "Ask first" (item 12, S8): a tool call that may change something, for an identity whose policy
//! says `mcp_writes = "ask"`, waits here for a person's answer.
//!
//! - **How you're asked:** on the Mac, a dialog ("Allow once" or "Deny", Deny the default). Any
//!   platform: `sy-access approvals` lists what's waiting, `sy-access approve <n>` or
//!   `sy-access deny <n>` answers it. The app's window lists and answers them too, as the access
//!   process's `ui` role (never a helper): it watches the list ([`Approvals::watch`]), and while it
//!   does, the Mac's dialog steps aside for it.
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
    /// The answer, and where it was given ("in the app", "in the Mac's dialog", …).
    answer: Option<(bool, String)>,
    /// The list's version when the call was added: the app has it once a watch returned this.
    added: u64,
}

#[derive(Default)]
struct State {
    next: u64,
    /// Moves on every change to the list: a call added, answered, or taken off.
    version: u64,
    slots: BTreeMap<u64, Slot>,
    /// The newest version a watching app was handed.
    delivered: u64,
    /// Until when an app counts as watching (it's waiting on [`Approvals::watch`], or did a moment
    /// ago and is about to again).
    watched_until: Option<Instant>,
    /// Identities a gateway asked for that need you to sign in again, by identity.
    signins: BTreeMap<String, SigninNeed>,
}

/// An identity the gateway couldn't use because it needs a sign-in: no token, an expired one
/// that couldn't be renewed, or one the vault can't open. The app offers Reconnect for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SigninNeed {
    pub identity: String,
    pub service: String,
    /// The access process's own sentence, for the dialog's detail.
    pub reason: String,
    /// Unix seconds when it was first seen.
    pub since: i64,
}

/// How long after a watch ends the app still counts as watching: it asks again straight away.
pub const GRACE: Duration = Duration::from_secs(5);

/// How long a new call waits for a watching app to pick it up before the Mac's dialog shows.
pub const HANDOFF: Duration = Duration::from_secs(3);

/// What every connection shares: the calls waiting for an answer.
#[derive(Default)]
pub struct Approvals {
    state: Mutex<State>,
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

impl State {
    fn waiting(&self) -> Vec<Waiting> {
        let now = Instant::now();
        self.slots
            .iter()
            .filter(|(_, s)| s.answer.is_none())
            .map(|(n, s)| Waiting {
                n: *n,
                request: s.request.clone(),
                refused_in: s.until.saturating_duration_since(now).as_secs(),
            })
            .collect()
    }
}

impl Approvals {
    /// Adds a call to the list. Returns its number.
    pub fn add(&self, request: Request, wait: Duration) -> u64 {
        let Ok(mut g) = self.state.lock() else {
            return 0;
        };
        g.next += 1;
        g.version += 1;
        let (n, added) = (g.next, g.version);
        g.slots.insert(
            n,
            Slot {
                request,
                until: Instant::now() + wait,
                answer: None,
                added,
            },
        );
        drop(g);
        self.changed.notify_all();
        n
    }

    /// Waits for call `n`'s answer, and takes it off the list.
    pub fn wait(&self, n: u64) -> Outcome {
        self.wait_for(n).0
    }

    /// Waits for call `n`'s answer, and takes it off the list: how it ended, and where it was
    /// answered ("" when no one answered).
    pub fn wait_for(&self, n: u64) -> (Outcome, String) {
        let Ok(mut g) = self.state.lock() else {
            return (Outcome::Denied, String::new());
        };
        let out = loop {
            let Some(slot) = g.slots.get(&n) else {
                return (Outcome::Denied, String::new());
            };
            if let Some((allow, by)) = &slot.answer {
                break (
                    if *allow {
                        Outcome::Allowed
                    } else {
                        Outcome::Denied
                    },
                    by.clone(),
                );
            }
            let left = slot.until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break (Outcome::TimedOut, String::new());
            }
            g = match self.changed.wait_timeout(g, left) {
                Ok((g, _)) => g,
                Err(_) => return (Outcome::Denied, String::new()),
            };
        };
        g.slots.remove(&n);
        g.version += 1;
        drop(g);
        // A watching app learns the call is finished.
        self.changed.notify_all();
        out
    }

    /// Answers call `n`, saying where (for the audit log). False when nothing by that number is
    /// waiting (answered, or timed out).
    pub fn answer(&self, n: u64, allow: bool, by: &str) -> bool {
        let Ok(mut g) = self.state.lock() else {
            return false;
        };
        let Some(slot) = g.slots.get_mut(&n) else {
            return false;
        };
        if slot.answer.is_some() || slot.until <= Instant::now() {
            return false;
        }
        slot.answer = Some((allow, by.to_owned()));
        g.version += 1;
        drop(g);
        self.changed.notify_all();
        true
    }

    /// Records that `need.identity` needs a sign-in, so a watching app hears of it. A need already
    /// known keeps its first time and moves nothing, so a relay asking again doesn't re-alert.
    pub fn need_signin(&self, need: SigninNeed) {
        let Ok(mut g) = self.state.lock() else {
            return;
        };
        if g.signins.contains_key(&need.identity) {
            return;
        }
        g.signins.insert(need.identity.clone(), need);
        g.version += 1;
        drop(g);
        self.changed.notify_all();
    }

    /// Takes `identity` off the sign-in list (it signed in, or was removed).
    pub fn signed_in(&self, identity: &str) {
        let Ok(mut g) = self.state.lock() else {
            return;
        };
        if g.signins.remove(identity).is_some() {
            g.version += 1;
            drop(g);
            self.changed.notify_all();
        }
    }

    /// The identities that need a sign-in, by name.
    pub fn signins(&self) -> Vec<SigninNeed> {
        self.state
            .lock()
            .map(|g| g.signins.values().cloned().collect())
            .unwrap_or_default()
    }

    /// What's waiting now, oldest first.
    pub fn list(&self) -> Vec<Waiting> {
        self.snapshot().1
    }

    /// The list's version and what's waiting now.
    pub fn snapshot(&self) -> (u64, Vec<Waiting>) {
        let Ok(g) = self.state.lock() else {
            return (0, vec![]);
        };
        (g.version, g.waiting())
    }

    /// For a watching app: returns as soon as the list's version isn't `after` (at once if it
    /// already isn't), or after `up_to` with nothing new. The app counts as watching meanwhile,
    /// and a moment after ([`GRACE`]), so the Mac's dialog steps aside for it.
    pub fn watch(&self, after: u64, up_to: Duration) -> (u64, Vec<Waiting>) {
        let Ok(mut g) = self.state.lock() else {
            return (0, vec![]);
        };
        let until = Instant::now() + up_to;
        g.watched_until = Some(until + GRACE);
        while g.version == after {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            g = match self.changed.wait_timeout(g, left) {
                Ok((g, _)) => g,
                Err(_) => return (0, vec![]),
            };
        }
        g.delivered = g.delivered.max(g.version);
        g.watched_until = Some(Instant::now() + GRACE);
        (g.version, g.waiting())
    }

    /// Whether an app is watching the list now.
    pub fn app_watching(&self) -> bool {
        self.state
            .lock()
            .is_ok_and(|g| g.watched_until.is_some_and(|t| Instant::now() < t))
    }

    /// Whether a watching app has been handed call `n` (or it's no longer waiting).
    pub fn in_the_app(&self, n: u64) -> bool {
        self.state.lock().is_ok_and(|g| {
            g.slots
                .get(&n)
                .is_none_or(|s| s.answer.is_some() || s.added <= g.delivered)
        })
    }

    /// Whether the Mac's dialog should stay away for call `n`: an app is watching and picks it up
    /// within `handoff`. With no app watching, or one that doesn't pick it up, the dialog shows.
    pub fn handed_to_app(&self, n: u64, handoff: Duration) -> bool {
        if !self.app_watching() {
            return false;
        }
        let until = Instant::now() + handoff;
        loop {
            if self.in_the_app(n) {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Shows the Mac's dialog for call `n`, and answers it with the button clicked. Runs on its own
/// thread; a dialog that can't be shown leaves the CLI answer, then the timeout.
#[cfg(target_os = "macos")]
pub fn prompt(approvals: std::sync::Arc<Approvals>, n: u64, request: &Request) {
    let text = request.question();
    std::thread::spawn(move || {
        // The app shows it instead, without taking the keyboard from what you're typing.
        if approvals.handed_to_app(n, HANDOFF) {
            return;
        }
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
                approvals.answer(n, true, "in the Mac's dialog");
            } else if String::from_utf8_lossy(&o.stderr).contains("(-128)") {
                // Deny is the cancel button: osascript reports "User canceled. (-128)". Any other
                // failure (no screen to show it on) leaves the call to the CLI and the timeout.
                approvals.answer(n, false, "in the Mac's dialog");
            }
        }
    });
}

/// Elsewhere there's no dialog yet: the call waits for `sy-access approve`.
#[cfg(not(target_os = "macos"))]
pub fn prompt(_: std::sync::Arc<Approvals>, _: u64, _: &Request) {}
