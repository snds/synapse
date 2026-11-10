//! The audit log (Stage 4, item 9; K15): every decision the access process makes, granted or
//! refused, with which program and surface asked, the target, the identity and the rule. Never a
//! secret value: an entry holds names and a sentence, and a test sweeps the file for a canary token.
//!
//! - **Hash-chained:** each line carries the SHA-256 of the line before it and of itself, so an
//!   edited or removed line breaks the chain at that point. [`verify`] walks it.
//! - **The head** (`audit.head`: the last entry's number and hash) is written after each entry,
//!   so cutting lines off the end is caught too. A program running as you could rewrite both
//!   files together (T2, as for K14); signing the head with the device key comes with item 6.
//! - **Checked:** Watch verifies the chain on every run (`watch.audit`).
//! - **Append-only from here:** one writer at a time (a lock), each line flushed to disk.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// 1, 2, 3, …: its place in the chain.
    pub n: u64,
    /// Seconds since 1970.
    pub at: i64,
    /// `decide`, `credential`, `credential.as` (`sy as`), or `connect` for a caller refused
    /// before it could ask.
    pub kind: String,
    /// The program that asked (its path) and its role, from the caller check.
    pub caller: String,
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    /// What was asked for: a repo URL, `service:<name>`, or `default`.
    pub target: String,
    /// `granted` or `refused`.
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
    /// The rule that decided, or the refusal's reason.
    pub why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<String>,
    #[serde(default)]
    pub overridden: bool,
    /// The previous entry's hash (64 zeros for the first).
    pub prev: String,
    /// SHA-256 of `prev` and this entry with `hash` empty.
    pub hash: String,
}

pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub fn log_path(dir: &Path) -> PathBuf {
    dir.join("audit.jsonl")
}

pub fn head_path(dir: &Path) -> PathBuf {
    dir.join("audit.head")
}

fn hash_of(e: &Entry) -> String {
    let mut bare = e.clone();
    bare.hash = String::new();
    let body = serde_json::to_string(&bare).unwrap_or_default();
    format!(
        "{:x}",
        Sha256::digest(format!("{}\n{body}", e.prev).as_bytes())
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Head {
    n: u64,
    hash: String,
}

fn read_head(dir: &Path) -> Option<Head> {
    serde_json::from_str(&std::fs::read_to_string(head_path(dir)).ok()?).ok()
}

/// One writer at a time, across every connection's thread.
static WRITER: Mutex<()> = Mutex::new(());

/// What to record; `n`, `prev` and `hash` are filled in here.
#[derive(Debug, Clone, Default)]
pub struct Decision {
    pub at: i64,
    pub kind: String,
    pub caller: String,
    pub role: String,
    pub surface: Option<String>,
    pub target: String,
    pub granted: bool,
    pub identity: Option<String>,
    pub why: String,
    pub wall: Option<String>,
    pub overridden: bool,
}

/// Appends one entry to the chain. The chain continues from the head; a missing head starts it.
pub fn append(dir: &Path, d: Decision) -> Result<Entry, String> {
    let _guard = WRITER
        .lock()
        .map_err(|_| "the audit log's lock is broken")?;
    crate::daemon::private_dir(dir)?;
    let head = read_head(dir).unwrap_or(Head {
        n: 0,
        hash: GENESIS.into(),
    });
    let mut e = Entry {
        n: head.n + 1,
        at: d.at,
        kind: d.kind,
        caller: d.caller,
        role: d.role,
        surface: d.surface,
        target: d.target,
        outcome: if d.granted { "granted" } else { "refused" }.into(),
        identity: d.identity,
        why: d.why,
        wall: d.wall,
        overridden: d.overridden,
        prev: head.hash,
        hash: String::new(),
    };
    e.hash = hash_of(&e);
    let line = serde_json::to_string(&e).map_err(|x| x.to_string())?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path(dir))
        .map_err(|x| format!("{}: {x}", log_path(dir).display()))?;
    writeln!(f, "{line}")
        .and_then(|()| f.sync_data())
        .map_err(|x| x.to_string())?;
    let h = serde_json::to_string(&Head {
        n: e.n,
        hash: e.hash.clone(),
    })
    .map_err(|x| x.to_string())?;
    let tmp = head_path(dir).with_extension("tmp");
    std::fs::write(&tmp, h)
        .and_then(|()| std::fs::rename(&tmp, head_path(dir)))
        .map_err(|x| x.to_string())?;
    Ok(e)
}

/// The chain checked from the first entry: Ok(how many), or where it breaks and how.
pub fn verify(dir: &Path) -> Result<u64, String> {
    let text = match std::fs::read_to_string(log_path(dir)) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return match read_head(dir) {
                None => Ok(0),
                Some(h) => Err(format!(
                    "the log is gone, but the head says {} entries were written",
                    h.n
                )),
            };
        }
        Err(e) => return Err(e.to_string()),
    };
    let mut prev = GENESIS.to_owned();
    let mut n = 0u64;
    for (i, line) in text.lines().enumerate() {
        let at = i + 1;
        let e: Entry =
            serde_json::from_str(line).map_err(|_| format!("line {at} isn't an entry"))?;
        if e.n != n + 1 {
            return Err(format!(
                "line {at} is entry {}, but entry {} was expected (one removed or added)",
                e.n,
                n + 1
            ));
        }
        if e.prev != prev {
            return Err(format!(
                "entry {} doesn't follow the one before it (removed or reordered)",
                e.n
            ));
        }
        if hash_of(&e) != e.hash {
            return Err(format!("entry {} was changed after it was written", e.n));
        }
        prev = e.hash;
        n = e.n;
    }
    match read_head(dir) {
        Some(h) if h.n == n && h.hash == prev => Ok(n),
        Some(h) if h.n > n => Err(format!(
            "the log ends at entry {n}, but {} were written (cut short)",
            h.n
        )),
        Some(_) => Err("the log and its head disagree".into()),
        None if n == 0 => Ok(0),
        None => Err("the log's head is missing".into()),
    }
}

/// The newest entries first, refusals before grants (Activity's order), up to `limit`.
pub fn recent(dir: &Path, limit: usize) -> Vec<Entry> {
    let mut all: Vec<Entry> = std::fs::read_to_string(log_path(dir))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    all.reverse();
    all.truncate(limit);
    all.sort_by_key(|e| (e.outcome != "refused", std::cmp::Reverse(e.n)));
    all
}
