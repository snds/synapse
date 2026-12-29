//! The nightly scan: it reads popular repositories ahead of time, so there is something to approve
//! ([`crate::approved`]). It reads files as [`crate::look`] does, and runs none.
//!
//! - **One repository a call** ([`next`], then [`Scans::scan`]), so no call takes long and the
//!   caller can stop between them.
//! - **Approved ones first**, once a day: a new version of one waits for its own approval.
//! - **Then the ones worth suggesting**, a few a day, and none while enough already wait. A list
//!   nobody can get through isn't a review.
//! - **One that couldn't be checked in full isn't offered.** Known malware, or nothing that can be
//!   added, isn't either. Each stays in the record, so it isn't read again every night.
//! - **What it read is thrown away**, and only what it found is kept, on this device.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sy_model::sources::integration::{Group, PartKind};
use sy_model::sources::{SourceKind, SourcesLock};

use crate::Context;
use crate::approved::{Approvals, Pin};
use crate::gallery::{Kind, Listing, spread};
use crate::integrate::update::What;
use crate::look::rate::{Rating, Reason};
use crate::look::{self, CheckId, Look, State};
use crate::tree::{self, Where};

/// The most new repositories it reads in a day.
const A_DAY: usize = 12;

/// How many can wait for the person before it stops reading new ones.
const WAITING: usize = 12;

/// How long before one that couldn't be read is tried again.
const AGAIN: Duration = Duration::days(2);

/// How long before one that changed since is read again.
const CHANGED: Duration = Duration::days(7);

/// What the scan found in one repository, at one commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scan {
    /// `owner/repo` in lowercase, as the gallery has it.
    pub id: String,
    pub name: String,
    pub location: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub kinds: BTreeSet<Kind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    /// Empty when it couldn't be read.
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub at: DateTime<Utc>,
    pub parts: Vec<Seen>,
    /// What changed since the approved version, when there is one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Changed>,
    /// Why it isn't offered, for the log; none when it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not: Option<Not>,
}

/// Why a scan isn't offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Not {
    /// It couldn't be read or checked in full.
    Failed(String),
    /// Nothing in it can be added.
    Stopped(String),
}

/// One part, as the scan rated it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub id: String,
    pub kind: PartKind,
    pub group: Group,
    pub name: String,
    pub rating: Rating,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<Reason>,
}

/// One part that isn't the same as in the approved version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changed {
    pub name: String,
    pub kind: PartKind,
    pub group: Group,
    pub what: What,
}

impl Scan {
    pub fn pin(&self) -> Pin {
        Pin {
            commit: self.commit.clone(),
            called: self.version.clone(),
        }
    }

    /// Whether it waits for the person: it was read, and this version isn't decided.
    pub fn waits(&self, a: &Approvals) -> bool {
        self.not.is_none()
            && !a.skips(&self.id, &self.commit)
            && a.get(&self.id).is_none_or(|x| x.pin.commit != self.commit)
    }
}

/// Every scan this device keeps, by repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scans {
    #[serde(default)]
    pub by: BTreeMap<String, Scan>,
}

impl Scans {
    /// The stored scans. None yet, or a file that doesn't read, is the same as never scanned.
    pub fn load(path: &Path) -> Scans {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn store(&self, path: &Path) -> Result<(), String> {
        let at = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(at)?;
        }
        let text = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(at)
    }

    /// When it last read one.
    pub fn last(&self) -> Option<DateTime<Utc>> {
        self.by.values().map(|s| s.at).max()
    }

    /// The scans waiting for the person, by name.
    pub fn waiting(&self, a: &Approvals) -> Vec<&Scan> {
        let mut all: Vec<&Scan> = self.by.values().filter(|s| s.waits(a)).collect();
        all.sort_by_key(|s| s.name.to_lowercase());
        all
    }

    /// Reads one repository and keeps what it found.
    pub fn scan(&mut self, l: &Listing, a: &Approvals, cx: &Context, now: DateTime<Utc>) {
        let pin = a.get(&l.id).map(|x| x.pin.commit.as_str());
        let mut s = Scan {
            id: l.id.clone(),
            name: l.name.clone(),
            location: l.location.clone(),
            description: l.description.clone(),
            kinds: l.kinds.clone(),
            licence: l.licence.clone(),
            commit: String::new(),
            version: None,
            at: now,
            parts: Vec::new(),
            changes: Vec::new(),
            not: None,
        };
        if let Err(e) = read(&mut s, pin, cx, now) {
            s.not = Some(Not::Failed(e));
        }
        self.by.insert(l.id.clone(), s);
    }
}

/// The repository to read next; none when there is nothing left to do today. `used` holds the ones
/// already added by hand, which nobody needs to approve.
pub fn next<'a>(
    scans: &Scans,
    a: &Approvals,
    listings: &'a [Listing],
    used: &BTreeSet<String>,
    now: DateTime<Utc>,
) -> Option<&'a Listing> {
    // A clock set back counts as long ago, so it can't stop the scan until it catches up.
    let age = |s: &Scan| Some(now - s.at).filter(|d| *d >= Duration::zero());
    let within = |s: &Scan, d: Duration| age(s).is_some_and(|x| x < d);
    let day = Duration::hours(20);
    let due = |l: &&Listing| {
        a.get(&l.id).is_some() && !scans.by.get(&l.id).is_some_and(|s| within(s, day))
    };
    if let Some(l) = listings.iter().find(due) {
        return Some(l);
    }
    let new = |s: &&Scan| a.get(&s.id).is_none();
    let today = scans.by.values().filter(new).filter(|s| within(s, day));
    let mine = |s: &&Scan| !used.contains(&s.id);
    let waiting = scans.waiting(a).into_iter().filter(new).filter(mine);
    if today.count() >= A_DAY || waiting.count() >= WAITING {
        return None;
    }
    let open = listings
        .iter()
        .filter(|l| l.out.is_none() && !used.contains(&l.id) && a.get(&l.id).is_none());
    let (known, never): (Vec<&Listing>, Vec<&Listing>) =
        open.partition(|l| scans.by.contains_key(&l.id));
    let again = |l: &&Listing| {
        let Some(s) = scans.by.get(&l.id) else {
            return false;
        };
        match s.not {
            Some(Not::Failed(_)) => !within(s, AGAIN),
            _ => !within(s, CHANGED) && l.pushed.is_some_and(|p| p > s.at),
        }
    };
    let mut never = spread(never, now).into_iter();
    never.next().or_else(|| known.into_iter().find(again))
}

fn read(s: &mut Scan, pin: Option<&str>, cx: &Context, now: DateTime<Utc>) -> Result<(), String> {
    let day = now.format("%Y-%m-%d").to_string();
    let cx = &cx.remembering();
    let (seen, hashes) = version(&s.location, None, cx, &day)?;
    s.commit = seen.commit.clone().ok_or("it has no version to approve")?;
    s.version = called(&seen);
    s.licence = Some(seen.licence.clone());
    s.parts = seen
        .parts
        .iter()
        .map(|p| Seen {
            id: p.id.clone(),
            kind: p.kind,
            group: p.group,
            name: p.name.clone(),
            rating: p.rating,
            reasons: p.reasons.clone(),
        })
        .collect();
    if let Some(stop) = seen.checks.iter().find(|c| c.state == State::Stop) {
        s.not = Some(Not::Stopped(stop.seen.join("; ")));
        return Ok(());
    }
    // Nobody can say it's fine when the list of known problems didn't answer. With no package to
    // ask about, the check says nothing at all.
    let asked = seen.checks.iter().find(|c| c.id == CheckId::Security);
    if let Some(c) = asked.filter(|c| c.state == State::Unknown && !c.seen.is_empty()) {
        return Err(c.seen.join("; "));
    }
    if let Some(pin) = pin.filter(|p| *p != s.commit) {
        let old = version(&s.location, Some(pin), cx, &day)?;
        s.changes = changes(&old, &(seen, hashes));
    }
    Ok(())
}

type Hashes = BTreeMap<String, Option<String>>;

/// One version of a repository: what is in it, and the content hash of each of its items. Its
/// files are gone from the cache afterwards.
fn version(
    location: &str,
    at: Option<&str>,
    cx: &Context,
    day: &str,
) -> Result<(Look, Hashes), String> {
    let read = || {
        let seen = look::look(location, at, cx)?;
        let kind = SourceKind::GitRepo;
        // At the commit just read, so both saw the same files.
        let pin = at.or(seen.commit.as_deref());
        let s = crate::new_source(&SourcesLock::default(), kind, location, pin, day)?;
        let l = crate::list(&s, cx).map_err(|e| e.to_string())?;
        let hashes = l.items.into_iter().map(|i| (i.path, i.hash)).collect();
        Ok((seen, hashes))
    };
    let out: Result<(Look, Hashes), String> = read();
    if let Ok(Where::Git(url)) = Where::of(location, cx) {
        tree::forget(&url, at, cx);
        if let Ok((seen, _)) = &out {
            tree::forget(&url, seen.commit.as_deref(), cx);
        }
    }
    out
}

/// What its maker calls this version: the one most of its parts have.
fn called(seen: &Look) -> Option<String> {
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    let own = seen.parts.iter().filter(|p| p.from.is_none());
    for v in own.filter_map(|p| p.version.as_deref()) {
        *by.entry(v).or_default() += 1;
    }
    let most = by.into_iter().max_by_key(|(_, n)| *n);
    most.map(|(v, _)| v.to_owned())
}

fn changes((a, old): &(Look, Hashes), (b, new): &(Look, Hashes)) -> Vec<Changed> {
    let same = |x: &look::Part, y: &look::Part| {
        x.kind == y.kind
            && x.from == y.from
            && if x.kind.item().is_some() {
                x.path == y.path
            } else {
                x.name == y.name
            }
    };
    let told = |p: &look::Part, what: What| Changed {
        name: p.name.clone(),
        kind: p.kind,
        group: p.group,
        what,
    };
    let mut out = Vec::new();
    for p in &b.parts {
        let Some(was) = a.parts.iter().find(|x| same(x, p)) else {
            out.push(told(p, What::New));
            continue;
        };
        let moved = match (old.get(&was.path), new.get(&p.path)) {
            (Some(Some(x)), Some(Some(y))) if p.from.is_none() => x != y,
            _ => was.version != p.version || was.url != p.url,
        };
        if moved {
            out.push(told(p, What::Changed));
        }
    }
    let gone = |x: &&look::Part| !b.parts.iter().any(|p| same(x, p));
    out.extend(a.parts.iter().filter(gone).map(|p| told(p, What::Gone)));
    out
}

#[cfg(test)]
mod tests;
