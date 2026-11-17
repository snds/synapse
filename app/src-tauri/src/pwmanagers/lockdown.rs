//! Lockdown, Sean's password manager, over a local channel (plan 18 §6.5).
//!
//! Synapse asks the Lockdown desktop app to keep the recovery kit (which is also the fleet key's
//! backup: the fleet key is made from the kit) and, if the person turns it on, to give a second
//! approval before a new device joins.
//!
//! Lockdown doesn't expose a local channel yet, so this is a client against [`LockdownChannel`],
//! with [`Fake`] for tests. [`channel`] gives [`NotYet`] until the real transport is built. What
//! Lockdown must expose is listed in `docs/model/password-managers.md`. The likely transport is
//! the `ecosystem-identity` crate's local handshake (a Unix socket or named pipe, each side
//! checking the other's signed program, and a six-digit code the first time).

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;

use super::{KitSecret, Label, Reach};

/// What Lockdown can do for Synapse, as it says in its hello.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Offer {
    /// Keep the recovery kit, and with it the fleet key's backup.
    KeepKit,
    /// Give a second approval for a new device.
    ApproveDevice,
}

/// Lockdown's answer to hello.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    pub version: String,
    /// The vault is open, so it can keep something now.
    pub unlocked: bool,
    pub offers: Vec<Offer>,
}

/// A new device waiting to join, as Lockdown shows it for a second approval. Nothing secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceAsk {
    /// The workspace's name.
    pub workspace: String,
    /// The new device's name, as it gave it.
    pub device: String,
    /// `desktop` or `phone`.
    pub kind: String,
    /// The pairing's safety phrase, which the person compares on both screens.
    pub phrase: String,
}

/// Lockdown's answer to a second approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Approval {
    Approved,
    Refused,
    /// Lockdown wasn't there or doesn't give second approvals, so it wasn't asked.
    NotAsked,
}

/// The local channel to the Lockdown desktop app.
pub trait LockdownChannel {
    /// Whether the app is there and what it offers. Read-only.
    fn hello(&self) -> Result<Hello, String>;
    /// Whether the Lockdown app is installed, whether or not its channel answers.
    fn installed(&self) -> bool;
    /// Keeps the kit. A kit kept for the same workspace before is replaced.
    fn keep_kit(&self, kit: &KitSecret, label: &Label) -> Result<(), String>;
    /// Asks the person, in Lockdown and behind its own unlock, to approve a new device.
    fn approve_device(&self, ask: &DeviceAsk) -> Result<Approval, String>;
}

/// Where Lockdown stands, from its hello.
pub fn reach(ch: &dyn LockdownChannel) -> Reach {
    match ch.hello() {
        Ok(h) if !h.offers.contains(&Offer::KeepKit) => Reach::Unavailable,
        Ok(h) if h.unlocked => Reach::Ready,
        Ok(_) => Reach::Locked,
        Err(_) if ch.installed() => Reach::Unavailable,
        Err(_) => Reach::Missing,
    }
}

/// The optional second approval for a new device: Lockdown's answer, or `NotAsked` when it isn't
/// there or doesn't offer it. Pairing goes ahead on its own approval when this is `NotAsked`; a
/// `Refused` stops it.
pub fn second_approval(ch: &dyn LockdownChannel, ask: &DeviceAsk) -> Approval {
    match ch.hello() {
        Ok(h) if h.offers.contains(&Offer::ApproveDevice) => {
            // An answer that never came is a no: the person turned the approval on.
            ch.approve_device(ask).unwrap_or(Approval::Refused)
        }
        _ => Approval::NotAsked,
    }
}

/// The real channel, until Lockdown exposes one: it answers that it isn't there, and knows only
/// whether the app is installed.
pub struct NotYet;

impl NotYet {
    fn places() -> Vec<PathBuf> {
        let mut out = Vec::new();
        if cfg!(target_os = "macos") {
            out.push(PathBuf::from("/Applications/Lockdown.app"));
            if let Some(home) = std::env::var_os("HOME") {
                out.push(PathBuf::from(home).join("Applications/Lockdown.app"));
            }
        } else if cfg!(windows) {
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                out.push(PathBuf::from(local).join("Programs\\Lockdown\\Lockdown.exe"));
            }
        } else {
            out.push(PathBuf::from("/usr/bin/lockdown"));
            out.push(PathBuf::from("/opt/Lockdown/lockdown"));
        }
        out
    }
}

impl LockdownChannel for NotYet {
    fn hello(&self) -> Result<Hello, String> {
        Err("Lockdown has no local channel yet.".to_owned())
    }

    fn installed(&self) -> bool {
        NotYet::places().iter().any(|p| p.exists())
    }

    fn keep_kit(&self, _kit: &KitSecret, _label: &Label) -> Result<(), String> {
        Err("Lockdown has no local channel yet.".to_owned())
    }

    fn approve_device(&self, _ask: &DeviceAsk) -> Result<Approval, String> {
        Ok(Approval::NotAsked)
    }
}

/// Lockdown's channel on this computer.
pub fn channel() -> Box<dyn LockdownChannel + Send + Sync> {
    Box::new(NotYet)
}

/// A Lockdown that keeps what it's given in memory, for tests and for building the real channel
/// against.
pub struct Fake {
    pub hello: Result<Hello, String>,
    pub installed: bool,
    /// Its answer to a second approval.
    pub answer: Result<Approval, String>,
    /// What it keeps: (title, words, link, fleet), one per workspace title.
    pub kept: Mutex<Vec<(String, String, String, String)>>,
    pub asked: Mutex<Vec<DeviceAsk>>,
}

impl Fake {
    pub fn ready() -> Fake {
        Fake {
            hello: Ok(Hello {
                version: "1.0.0".to_owned(),
                unlocked: true,
                offers: vec![Offer::KeepKit, Offer::ApproveDevice],
            }),
            installed: true,
            answer: Ok(Approval::Approved),
            kept: Mutex::new(Vec::new()),
            asked: Mutex::new(Vec::new()),
        }
    }
}

impl LockdownChannel for Fake {
    fn hello(&self) -> Result<Hello, String> {
        self.hello.clone()
    }

    fn installed(&self) -> bool {
        self.installed
    }

    fn keep_kit(&self, kit: &KitSecret, label: &Label) -> Result<(), String> {
        let mut kept = self.kept.lock().map_err(|e| e.to_string())?;
        kept.retain(|k| k.0 != label.title);
        kept.push((
            label.title.clone(),
            kit.words().to_owned(),
            kit.link().to_owned(),
            kit.fleet.clone(),
        ));
        Ok(())
    }

    fn approve_device(&self, ask: &DeviceAsk) -> Result<Approval, String> {
        self.asked
            .lock()
            .map_err(|e| e.to_string())?
            .push(ask.clone());
        self.answer.clone()
    }
}
