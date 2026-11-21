//! When the writing model removes itself (D273 §2, D274 §4).

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::{ModelRecord, Status};

/// Days without use before the model removes itself.
pub const UNUSED_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemovalReason {
    /// The interview is done and a connected agent app has run a session: it writes from now on.
    AgentTookOver,
    /// Not used for 30 days.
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
                "The local writing model was removed. You can download it again in Settings."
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

/// Should this model remove itself now? `None` keeps it. Only a ready model is removed; a download
/// in progress or a failed one is left alone. A model never used counts its 30 days from the
/// download.
pub fn should_remove(
    rec: &ModelRecord,
    now: DateTime<Utc>,
    interview_done: bool,
    agent_session_seen: bool,
) -> Option<RemovalReason> {
    if rec.status != Status::Ready {
        return None;
    }
    if interview_done && agent_session_seen {
        return Some(RemovalReason::AgentTookOver);
    }
    let since = rec.last_used.or(rec.downloaded_at)?;
    (now - since >= Duration::days(UNUSED_DAYS)).then_some(RemovalReason::Unused)
}
