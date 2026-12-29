//! The last look for updates to each integration, kept on this device and never in the workspace.
//!
//! - A check within [`FRESH`] of the last one answers with that one, so a refresh button can't
//!   overload a source. Approving another version asks for a new one at once.
//! - One that fails keeps the last good answer and says why.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sy_model::sources::SourcesLock;
use sy_source::Context;
use sy_source::integrate::update::{self, Checked};

/// How long a check stays the answer.
const FRESH: Duration = Duration::minutes(15);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Last {
    /// When it last tried, whether or not that worked.
    pub tried: Option<DateTime<Utc>>,
    /// When it last worked.
    pub checked: Option<String>,
    pub found: Option<Checked>,
    /// Why the last try failed.
    pub failed: Option<String>,
}

pub type Checks = BTreeMap<String, Last>;

/// The stored checks. None yet, or a file that doesn't read, is the same as never checked.
pub fn read(path: &Path) -> Checks {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Checks one integration, or all of them, and stores what it found.
pub fn run(
    lock: &SourcesLock,
    one: Option<&str>,
    cx: &Context,
    path: &Path,
    now: DateTime<Utc>,
) -> Result<Checks, String> {
    let mut all = read(path);
    all.retain(|id, _| lock.integrations.iter().any(|i| i.id == *id));
    let day = now.format("%Y-%m-%d").to_string();
    for i in &lock.integrations {
        if one.is_some_and(|id| id != i.id) {
            continue;
        }
        let last = all.entry(i.id.clone()).or_default();
        // A clock set back must not stop checks until it catches up.
        let age = last.tried.map(|t| now - t);
        let pin = lock.source(&i.id).and_then(|s| s.git_ref.as_deref());
        let pin = pin.filter(|p| sy_source::tree::is_commit(p));
        let seen = last.found.as_ref().and_then(|c| c.commit.as_deref());
        let moved = pin.is_some() && seen.is_some() && pin != seen;
        if !moved && age.is_some_and(|a| a >= Duration::zero() && a < FRESH) {
            continue;
        }
        last.tried = Some(now);
        match update::check(lock, &i.id, cx, &day) {
            Ok(c) => {
                last.checked = Some(now.to_rfc3339_opts(SecondsFormat::Secs, true));
                last.found = Some(c);
                last.failed = None;
            }
            Err(e) => last.failed = Some(e),
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(all)
}
