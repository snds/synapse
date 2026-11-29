//! When a local model goes (D273 §2, D274 §4; retired by D5 of the tray design, 2026-11-28).
//!
//! The writing model used to remove itself once the interview was done and an agent app had run a
//! session, or after 30 days unused. The tray design makes it the lasting helper model: the small
//! on-device model the app's background jobs use (titles, summaries, drafted fixes), so it stays
//! until the person removes it in Settings. Records from before keep their reason, so an old
//! notice still reads right.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemovalReason {
    /// Before D5: the interview was done and an agent app had run a session. Read, never written.
    AgentTookOver,
    /// Before D5: not used for 30 days. Read, never written.
    Unused,
    /// The person removed it.
    ByPerson,
}

impl RemovalReason {
    /// The one-line notice (SY-95).
    pub fn notice(self) -> &'static str {
        match self {
            Self::AgentTookOver => {
                "The local writing model was removed: your connected agent app writes suggestions now. You can download it again in Settings."
            }
            Self::Unused => {
                "The local writing model was removed after 30 days unused. You can download it again in Settings."
            }
            Self::ByPerson => {
                "The helper model was removed. You can download it again in Settings."
            }
        }
    }
}

/// When and why a model was removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removal {
    pub at: DateTime<Utc>,
    pub reason: RemovalReason,
}
