//! Password-manager hand-offs for the recovery kit (Stage L item L5.17; plan 18 §6.5, D254, D259;
//! screen SY-74). Doc: `docs/model/password-managers.md`.
//!
//! - **Passkeys need no code.** Any manager the operating system treats as a passkey provider
//!   holds Synapse's passkey on its own.
//! - **1Password and Bitwarden** keep a copy of the kit through their own command-line tools,
//!   `op` and `bw` ([`cli`]).
//! - **Lockdown** keeps the kit (which is also the fleet key's backup) and can give a second
//!   approval for a new device, over a local channel ([`lockdown`]). Lockdown doesn't expose that
//!   channel yet, so the client is built against a trait with a fake.
//!
//! **The kit is a secret.** It comes from the service (`recovery_words`, which the lock gates)
//! and goes straight into the manager's standard input through a pipe. It is never on a command
//! line, in an environment variable, in a log or in a file. Its holder, [`KitSecret`], wipes
//! itself on drop and prints nothing. The window never sees it on this path: the commands answer
//! only with states.
//!
//! **Finding the managers is read-only:** where the program is, then `op account list` or
//! `bw status`, which change nothing.

pub mod cli;
pub mod lockdown;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use zeroize::Zeroizing;

use lockdown::LockdownChannel;

/// A password manager Synapse can hand the kit to. Its word is the service's copy place
/// (`sy_hub::kit::Place`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Manager {
    Lockdown,
    OnePassword,
    Bitwarden,
}

impl Manager {
    pub const ALL: [Manager; 3] = [Manager::Lockdown, Manager::OnePassword, Manager::Bitwarden];

    /// The copy place the service records (`recovery_copy`).
    pub fn word(self) -> &'static str {
        match self {
            Manager::Lockdown => "lockdown",
            Manager::OnePassword => "one-password",
            Manager::Bitwarden => "bitwarden",
        }
    }

    pub fn parse(s: &str) -> Option<Manager> {
        Manager::ALL.into_iter().find(|m| m.word() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Manager::Lockdown => "Lockdown",
            Manager::OnePassword => "1Password",
            Manager::Bitwarden => "Bitwarden",
        }
    }
}

/// Where a manager stands on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reach {
    /// Installed and ready to keep a copy.
    Ready,
    /// Installed, but locked: unlock it, then try again.
    Locked,
    /// Installed, with no account signed in.
    SignedOut,
    /// Installed, but it offers no way in yet (Lockdown's local channel).
    Unavailable,
    /// Not installed.
    Missing,
}

/// One manager's state, for the screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub manager: Manager,
    pub reach: Reach,
}

/// The recovery kit on its way to a manager: the 24 words and the QR's link. Wiped on drop; its
/// `Debug` shows nothing.
pub struct KitSecret {
    words: Zeroizing<String>,
    link: Zeroizing<String>,
    /// The fleet key's device id. Not secret: it names which kit this is.
    pub fleet: String,
}

impl std::fmt::Debug for KitSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "KitSecret({})", self.fleet)
    }
}

impl KitSecret {
    pub fn new(words: Zeroizing<String>, link: Zeroizing<String>, fleet: String) -> KitSecret {
        KitSecret { words, link, fleet }
    }

    /// Takes the kit out of the service's `recovery_words` answer, wiping the answer's strings as
    /// it goes.
    pub fn from_answer(mut v: Value) -> Result<KitSecret, String> {
        let take = |v: &mut Value| match v.take() {
            Value::String(s) => Some(Zeroizing::new(s)),
            _ => None,
        };
        let link = take(&mut v["link"]).ok_or("the service gave no kit")?;
        let fleet = v["fleet"].as_str().unwrap_or_default().to_owned();
        let mut words = Zeroizing::new(String::with_capacity(24 * 10));
        let Value::Array(list) = v["words"].take() else {
            return Err("the service gave no kit".to_owned());
        };
        for (i, w) in list.into_iter().enumerate() {
            let Value::String(w) = w else {
                return Err("the service gave no kit".to_owned());
            };
            let w = Zeroizing::new(w);
            if i > 0 {
                words.push(' ');
            }
            words.push_str(&w);
        }
        if words.split(' ').count() != 24 {
            return Err("the service gave no kit".to_owned());
        }
        Ok(KitSecret { words, link, fleet })
    }

    pub(crate) fn words(&self) -> &str {
        &self.words
    }

    pub(crate) fn link(&self) -> &str {
        &self.link
    }

    /// A manager's message, unless it echoes the kit back: the words, the link, or any two words
    /// of the kit side by side.
    pub(crate) fn redact(&self, text: &str) -> String {
        let list: Vec<&str> = self.words().split(' ').collect();
        let pairs = list.windows(2).map(|p| format!("{} {}", p[0], p[1]));
        let leaks = [self.words().to_owned(), self.link().to_owned()]
            .into_iter()
            .chain(pairs)
            .any(|s| !s.is_empty() && text.contains(s.as_str()));
        if leaks {
            "(its message held the kit, so it isn't shown)".to_owned()
        } else {
            text.to_owned()
        }
    }
}

/// What the saved item is called and says. Nothing secret.
#[derive(Debug, Clone)]
pub struct Label {
    /// "<app> recovery kit · <workspace>".
    pub title: String,
    /// A note beside the secret fields.
    pub note: String,
}

impl Label {
    pub fn new(app: &str, workspace: &str) -> Label {
        let workspace = if workspace.trim().is_empty() {
            "workspace"
        } else {
            workspace.trim()
        };
        Label {
            title: format!("{app} recovery kit · {workspace}"),
            note: format!(
                "The 24 words and the restore link get you back into {workspace} when every device is lost. Keep the printed kit too. Making a new kit in {app} retires this one."
            ),
        }
    }
}

/// The managers' programs and channel on this computer.
pub struct Tools {
    pub op: Option<PathBuf>,
    pub bw: Option<PathBuf>,
    pub lockdown: Box<dyn LockdownChannel + Send + Sync>,
    /// How long a save may take, Touch ID or a manager's own prompt included.
    pub wait: Duration,
    /// How long a read-only check may take.
    pub check: Duration,
}

impl Tools {
    /// The real ones: `op` and `bw` where they are installed, and Lockdown's channel.
    pub fn here() -> Tools {
        Tools {
            op: cli::locate("op"),
            bw: cli::locate("bw"),
            lockdown: lockdown::channel(),
            wait: Duration::from_secs(120),
            check: Duration::from_secs(10),
        }
    }
}

/// Each manager's state. Read-only.
pub fn detect(tools: &Tools) -> Vec<Found> {
    Manager::ALL
        .into_iter()
        .map(|manager| {
            let reach = match manager {
                Manager::Lockdown => lockdown::reach(tools.lockdown.as_ref()),
                Manager::OnePassword => match &tools.op {
                    Some(op) => cli::op_reach(op, tools.check),
                    None => Reach::Missing,
                },
                Manager::Bitwarden => match &tools.bw {
                    Some(bw) => cli::bw_reach(bw, tools.check),
                    None => Reach::Missing,
                },
            };
            Found { manager, reach }
        })
        .collect()
}

/// Hands the kit to `manager`. The caller records the copy (`recovery_copy`) once this succeeds.
pub fn save(tools: &Tools, manager: Manager, kit: &KitSecret, label: &Label) -> Result<(), String> {
    match manager {
        Manager::Lockdown => {
            if lockdown::reach(tools.lockdown.as_ref()) != Reach::Ready {
                return Err("Lockdown isn't ready.".to_owned());
            }
            tools.lockdown.keep_kit(kit, label)
        }
        Manager::OnePassword => {
            let op = tools.op.as_ref().ok_or("1Password's op isn't installed.")?;
            cli::op_save(op, kit, label, tools.wait)
        }
        Manager::Bitwarden => {
            let bw = tools.bw.as_ref().ok_or("Bitwarden's bw isn't installed.")?;
            match cli::bw_reach(bw, tools.check) {
                Reach::Ready => cli::bw_save(bw, kit, label, tools.wait),
                Reach::Locked => Err("Bitwarden is locked.".to_owned()),
                _ => Err("Bitwarden isn't signed in.".to_owned()),
            }
        }
    }
}
