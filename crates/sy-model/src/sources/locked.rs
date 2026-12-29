//! The parts that are a clear risk and were added all the same, each as a locked copy (safer
//! sources, 2026-12-28).
//!
//! - **In `sources.lock` such a part is quarantined**, so a reader that doesn't know this file
//!   never uses it. Only one that says it enforces the limits is given it.
//! - **A mark is for one version.** Once the part is at another, or its hold was changed some
//!   other way, the mark says nothing.
//! - **One that was left out** is marked too, so it can't be switched on later as if it were
//!   ordinary.
//! - **Unlocking** lifts the hold, and the mark stays as the person's own choice.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::SourcesLock;
use super::integration::{Held, Part, held};

/// The file's name, at the workspace root.
pub const FILE: &str = "locked-parts.json";

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Locked {
    pub version: u32,
    #[serde(default)]
    pub parts: Vec<Mark>,
}

impl Default for Locked {
    fn default() -> Self {
        Locked {
            version: VERSION,
            parts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub integration: String,
    pub part: String,
    /// The version that was looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(rename = "version", default, skip_serializing_if = "Option::is_none")]
    pub called: Option<String>,
    /// Why, with the proof, as the look gave it.
    #[serde(default)]
    pub reasons: serde_json::Value,
    /// The day it was added, `YYYY-MM-DD`.
    pub on: String,
    /// It was left out when the integration was added.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left_out: bool,
    /// The day the person unlocked it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlocked: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Locked,
    /// Used like any other part, by the person's choice.
    Unlocked,
}

impl Locked {
    /// Reads the file's text. One this app can't read is an error, so it is never written over.
    pub fn parse(bytes: &[u8]) -> Result<Locked, String> {
        let l: Locked = serde_json::from_slice(bytes).map_err(|e| format!("{FILE}: {e}"))?;
        if l.version != VERSION {
            return Err(format!("{FILE}: made by a newer version of the app"));
        }
        Ok(l)
    }

    /// The workspace's marks. With none that read, every part they were for stays quarantined.
    pub fn read(root: &Path) -> Locked {
        let bytes = crate::text::read_capped(root.join(FILE)).unwrap_or_default();
        Locked::parse(&bytes).unwrap_or_default()
    }

    fn of(&self, integration: &str, p: &Part) -> Option<&Mark> {
        self.parts.iter().find(|m| {
            m.integration == integration
                && m.part == p.id
                && m.commit == p.commit
                && m.called == p.version
        })
    }

    /// Whether this part is a clear risk that was left out, at the version it is at.
    pub fn left_out(&self, integration: &str, p: &Part) -> bool {
        self.of(integration, p).is_some_and(|m| m.left_out)
    }

    /// The mark that holds for this part, at the version it is at.
    pub fn mark(&self, lock: &SourcesLock, integration: &str, p: &Part) -> Option<(&Mark, State)> {
        let m = self.of(integration, p).filter(|m| !m.left_out)?;
        match (held(lock, p), &m.unlocked) {
            (Some(Held::Quarantined), None) => Some((m, State::Locked)),
            (None, Some(_)) => Some((m, State::Unlocked)),
            _ => None,
        }
    }

    pub fn is_locked(&self, lock: &SourcesLock, integration: &str, p: &Part) -> bool {
        matches!(self.mark(lock, integration, p), Some((_, State::Locked)))
    }
}
