//! The sources the person approved, each at one exact version (safer sources, 2026-12-28).
//!
//! - **An approval is for a commit, not a repository.** A new version waits for its own, so a
//!   hijacked project can't come in as an update.
//! - **It is kept in the workspace**, in [`FILE`], so every device has the same list. It isn't in
//!   `sources.lock`, whose readers refuse a field they don't know. Each change is a proposal.
//! - **Skipping** a version hides it until the next one.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sy_write::{Change, Proposal};

use crate::gallery::{From, Kind, Listing};
use crate::nightly::Scan;
use crate::tree::is_commit;

/// The file's name, at the workspace root.
pub const FILE: &str = "approved-sources.json";

const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approvals {
    pub version: u32,
    #[serde(default)]
    pub approved: Vec<Approval>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<Skip>,
}

impl Default for Approvals {
    fn default() -> Self {
        Approvals {
            version: VERSION,
            approved: Vec::new(),
            skipped: Vec::new(),
        }
    }
}

/// One repository at the version that was approved, with enough to list it by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    /// `owner/repo` in lowercase, as the gallery has it.
    pub id: String,
    pub name: String,
    pub location: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub kinds: BTreeSet<Kind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(flatten)]
    pub pin: Pin,
    /// The day it was approved, `YYYY-MM-DD`.
    pub on: String,
    /// The version approved before this one, to go back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Pin>,
}

/// One version: its commit, and what its maker calls it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub commit: String,
    #[serde(rename = "version", default, skip_serializing_if = "Option::is_none")]
    pub called: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skip {
    pub id: String,
    pub commit: String,
}

impl Approvals {
    /// The workspace's list; empty when there is none yet. One that doesn't read is an error, so
    /// it is never written over.
    pub fn read(root: &Path) -> Result<Approvals, String> {
        let (_, a) = read(root)?;
        Ok(a)
    }

    pub fn get(&self, id: &str) -> Option<&Approval> {
        self.approved.iter().find(|a| a.id == id)
    }

    pub fn skips(&self, id: &str, commit: &str) -> bool {
        let mut all = self.skipped.iter();
        all.any(|s| s.id == id && s.commit == commit)
    }

    /// Adds the approved sources a list doesn't have, because one that fell off the public lists
    /// is still approved.
    pub fn listed(&self, mut all: Vec<Listing>) -> Vec<Listing> {
        for a in &self.approved {
            if all.iter().any(|l| l.id == a.id) {
                continue;
            }
            all.push(Listing {
                id: a.id.clone(),
                name: a.name.clone(),
                location: a.location.clone(),
                description: a.description.clone(),
                kinds: a.kinds.clone(),
                from: BTreeSet::from([From::Github]),
                topics: BTreeSet::new(),
                stars: None,
                downloads: None,
                created: None,
                pushed: None,
                licence: a.licence.clone(),
                archived: false,
                out: None,
            });
        }
        all
    }
}

fn read(root: &Path) -> Result<(Vec<u8>, Approvals), String> {
    let path = sy_write::proposal::inside(root, FILE).map_err(|e| e.to_string())?;
    let bytes = match sy_model::text::read_capped(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(e) => return Err(format!("{FILE}: {e}")),
    };
    let a: Approvals = serde_json::from_slice(&bytes).map_err(|e| format!("{FILE}: {e}"))?;
    if a.version != VERSION {
        return Err(format!("{FILE}: made by a newer version of the app"));
    }
    if let Some(bad) = a.approved.iter().find(|x| !is_commit(&x.pin.commit)) {
        return Err(format!("{FILE}: {} has no exact version", bad.id));
    }
    Ok((bytes, a))
}

/// The proposal that approves the version this scan read, or skips it. `today` is `YYYY-MM-DD`.
pub fn decide(root: &Path, scan: &Scan, approve: bool, today: &str) -> Result<Proposal, String> {
    let (before, mut a) = read(root)?;
    let called = scan.version.as_deref().unwrap_or("this version");
    a.skipped.retain(|s| s.id != scan.id);
    let title = if approve {
        let had = a.approved.iter().position(|x| x.id == scan.id);
        let had = had.map(|n| a.approved.remove(n));
        let pin = scan.pin();
        a.approved.push(Approval {
            id: scan.id.clone(),
            name: scan.name.clone(),
            location: scan.location.clone(),
            description: scan.description.clone(),
            kinds: scan.kinds.clone(),
            licence: scan.licence.clone(),
            on: today.to_owned(),
            before: had.and_then(|h| if h.pin == pin { h.before } else { Some(h.pin) }),
            pin,
        });
        format!("Approve {}, {called}", scan.name)
    } else {
        a.skipped.push(Skip {
            id: scan.id.clone(),
            commit: scan.commit.clone(),
        });
        format!("Skip {called} of {}", scan.name)
    };
    a.approved.sort_by(|x, y| x.id.cmp(&y.id));
    a.skipped.sort_by(|x, y| x.id.cmp(&y.id));
    let mut after = serde_json::to_vec_pretty(&a).map_err(|e| e.to_string())?;
    after.push(b'\n');
    Ok(Proposal {
        title,
        why: format!("{} at {}.", scan.location, scan.commit),
        changes: vec![Change::new(FILE, before, after)],
    })
}
