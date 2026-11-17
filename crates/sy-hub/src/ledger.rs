//! The git ledger: the hub's history, in git (plan 18 §6.2: "the history lives in git").
//!
//! - **Where.** A bare git repository the hub owns, `ledger.git` beside its SQLite file. It touches
//!   no project and no workspace: no branch, index, working tree or hook of anyone else's is read
//!   or moved. So nothing in project work depends on it (D239, security review LS7, LS11).
//! - **One line per device.** Each hub writes only its own ref, `refs/hub/<device>`, where the
//!   device is [`Store::device`]. Every record then has one writer and nothing needs merging, which
//!   is how the event stream and sync will carry it (plan 18 §6.5; L5.8, L5.9).
//! - **The shape.** Each commit adds lines to one file per day, `events/YYYY-MM-DD.jsonl`, one
//!   [`Entry`] per line. A line is never changed or removed. `(device, seq)` names each entry once,
//!   so a reader drops the rare repeat left by a crash between writing and marking.
//! - **Best effort.** [`flush`] runs after every registry change that logged something. If git is
//!   missing or the write fails, the entries wait in SQLite for the next try, and the change itself
//!   has already succeeded.
//! - **Readers.** [`read`] gives every entry, oldest first: for `sy sessions ledger`, and later the
//!   change evaluator, the batons' history and the last-run view (L4.4).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::{TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::registry::now;
use crate::run_git;
use crate::store::{Store, err};

/// The ledger's folder, inside the store's.
pub const LEDGER: &str = "ledger.git";
/// Each device's line: `refs/hub/<device>`.
pub const REF_PREFIX: &str = "refs/hub/";
/// Entries taken for writing by a process that then stopped are taken again after this long.
const TAKEN_STALE_S: u64 = 60;

/// One thing that happened, as the ledger keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The hub that wrote it.
    pub device: String,
    /// Its number on that hub, rising.
    pub seq: u64,
    /// When, in seconds since 1970, by that hub's clock.
    pub at: u64,
    /// The same, as an ISO 8601 time in UTC, for people.
    pub time: String,
    /// The repository it's about, as its shared git folder.
    pub repo: String,
    /// `begin`, `end`, `lost`, `item`, `claim`, `release`, `pin`, `reserve`, `paused` or `cleared`.
    pub kind: String,
    pub session: Option<String>,
    pub what: String,
    /// Typed facts the event stream adds (L5.8), such as a gate's hook, tool and outcome.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<BTreeMap<String, String>>,
}

/// What a [`flush`] wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Flushed {
    /// Entries written now.
    pub written: usize,
    /// This device's ref after the write, when anything was written.
    pub head: Option<String>,
}

/// The ledger's folder for a store.
pub fn dir(store: &Store) -> PathBuf {
    store.dir().join(LEDGER)
}

/// Writes every entry not yet in the ledger, in one commit on this device's ref.
pub fn flush(store: &Store) -> Result<Flushed, String> {
    let mut conn = store.open()?;
    let device: String = conn
        .query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    let token = format!(
        "{}-{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    );
    let at = now();
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    tx.execute(
        "UPDATE events SET taken = ?1, taken_at = ?2
         WHERE ledger = 0 AND (taken IS NULL OR taken_at < ?3)",
        params![token, at as i64, at.saturating_sub(TAKEN_STALE_S) as i64],
    )
    .map_err(err)?;
    let entries = {
        let mut stmt = tx
            .prepare(
                "SELECT seq, at, repo, kind, session, what, data FROM events WHERE taken = ?1
                 ORDER BY seq",
            )
            .map_err(err)?;
        stmt.query_map([&token], |r| {
            let at = r.get::<_, i64>(1)? as u64;
            Ok(Entry {
                device: device.clone(),
                seq: r.get::<_, i64>(0)? as u64,
                at,
                time: iso(at),
                repo: r.get(2)?,
                kind: r.get(3)?,
                session: r.get(4)?,
                what: r.get(5)?,
                data: r
                    .get::<_, Option<String>>(6)?
                    .and_then(|d| serde_json::from_str(&d).ok()),
            })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?
    };
    tx.commit().map_err(err)?;
    if entries.is_empty() {
        return Ok(Flushed::default());
    }
    match write(&dir(store), &device, &entries, &token) {
        Ok(head) => {
            conn.execute(
                "UPDATE events SET ledger = 1, taken = NULL, taken_at = NULL WHERE taken = ?1",
                [&token],
            )
            .map_err(err)?;
            Ok(Flushed {
                written: entries.len(),
                head: Some(head),
            })
        }
        Err(e) => {
            conn.execute(
                "UPDATE events SET taken = NULL, taken_at = NULL WHERE taken = ?1",
                [&token],
            )
            .map_err(err)?;
            Err(e)
        }
    }
}

/// How many entries wait to be written.
pub fn pending(store: &Store) -> Result<usize, String> {
    let conn = store.open()?;
    conn.query_row("SELECT count(*) FROM events WHERE ledger = 0", [], |r| {
        r.get::<_, i64>(0)
    })
    .map(|n| n as usize)
    .map_err(err)
}

/// Every entry in the ledger, from every device's line, oldest first, each once.
pub fn read(store: &Store) -> Result<Vec<Entry>, String> {
    let gd = dir(store);
    if !gd.join("HEAD").exists() {
        return Ok(Vec::new());
    }
    let refs = git(
        &gd,
        &["for-each-ref", "--format=%(refname)", REF_PREFIX],
        &[],
        None,
    )?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for r in refs.lines().filter(|l| !l.is_empty()) {
        for file in days(&gd, r)? {
            let text = git(
                &gd,
                &["cat-file", "blob", &format!("{r}:{file}")],
                &[],
                None,
            )?;
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                let Ok(e) = serde_json::from_str::<Entry>(line) else {
                    continue;
                };
                if seen.insert((e.device.clone(), e.seq)) {
                    out.push(e);
                }
            }
        }
    }
    out.sort_by(|a, b| (a.at, &a.device, a.seq).cmp(&(b.at, &b.device, b.seq)));
    Ok(out)
}

/// The day files on a ref.
fn days(gd: &Path, at: &str) -> Result<BTreeSet<String>, String> {
    Ok(git(
        gd,
        &["ls-tree", "-r", "--name-only", at, "events/"],
        &[],
        None,
    )?
    .lines()
    .filter(|l| l.ends_with(".jsonl"))
    .map(str::to_owned)
    .collect())
}

/// Appends `entries` to this device's line in one commit; returns the new commit.
fn write(gd: &Path, device: &str, entries: &[Entry], token: &str) -> Result<String, String> {
    if !gd.join("HEAD").exists() {
        let mut cmd = Command::new("git");
        cmd.args(["-c", "init.defaultBranch=hub", "init", "--bare", "-q"])
            .arg(gd);
        run_git(cmd, "init", None)?;
    }
    let refname = format!("{REF_PREFIX}{device}");
    let mut by_day: BTreeMap<String, String> = BTreeMap::new();
    for e in entries {
        let line = serde_json::to_string(e).map_err(|x| x.to_string())?;
        let file = by_day
            .entry(format!("events/{}.jsonl", &e.time[..10]))
            .or_default();
        file.push_str(&line);
        file.push('\n');
    }
    let index = gd.join(format!("hub-index-{token}"));
    let index_env = [("GIT_INDEX_FILE", index.display().to_string())];
    // Another process of this hub may move the ref between reading and writing it; then go again.
    let mut last = String::new();
    for _ in 0..3 {
        let old = git(
            gd,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{refname}^{{commit}}"),
            ],
            &[],
            None,
        )
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
        let present = match &old {
            Some(o) => days(gd, o)?,
            None => BTreeSet::new(),
        };
        let _ = std::fs::remove_file(&index);
        let built = (|| -> Result<String, String> {
            match &old {
                Some(o) => git(gd, &["read-tree", o], &index_env, None)?,
                None => git(gd, &["read-tree", "--empty"], &index_env, None)?,
            };
            for (file, lines) in &by_day {
                let mut text = match &old {
                    Some(o) if present.contains(file) => {
                        git(gd, &["cat-file", "blob", &format!("{o}:{file}")], &[], None)?
                    }
                    _ => String::new(),
                };
                text.push_str(lines);
                let blob = git(
                    gd,
                    &["hash-object", "-w", "--stdin"],
                    &[],
                    Some(text.as_bytes()),
                )?;
                git(
                    gd,
                    &[
                        "update-index",
                        "--add",
                        "--cacheinfo",
                        &format!("100644,{},{file}", blob.trim()),
                    ],
                    &index_env,
                    None,
                )?;
            }
            Ok(git(gd, &["write-tree"], &index_env, None)?
                .trim()
                .to_owned())
        })();
        let _ = std::fs::remove_file(&index);
        let tree = built?;
        let (first, last_seq) = (entries[0].seq, entries[entries.len() - 1].seq);
        let msg = format!(
            "{} {}, {first}–{last_seq}",
            entries.len(),
            if entries.len() == 1 {
                "entry"
            } else {
                "entries"
            }
        );
        let mut args = vec!["commit-tree", "--no-gpg-sign", &tree, "-m", &msg];
        if let Some(o) = &old {
            args.extend(["-p", o]);
        }
        let email = format!("{device}@hub.sy.invalid");
        let who = [
            ("GIT_AUTHOR_NAME", "sy-hub".to_owned()),
            ("GIT_AUTHOR_EMAIL", email.clone()),
            ("GIT_COMMITTER_NAME", "sy-hub".to_owned()),
            ("GIT_COMMITTER_EMAIL", email),
        ];
        let commit = git(gd, &args, &who, None)?.trim().to_owned();
        match git(
            gd,
            &[
                "update-ref",
                "-m",
                "sy-hub ledger",
                &refname,
                &commit,
                old.as_deref().unwrap_or(""),
            ],
            &[],
            None,
        ) {
            Ok(_) => return Ok(commit),
            Err(e) => last = e,
        }
    }
    Err(format!("the ledger: {last}"))
}

fn git(
    gd: &Path,
    args: &[&str],
    env: &[(&str, String)],
    input: Option<&[u8]>,
) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.arg(format!("--git-dir={}", gd.display())).args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    run_git(cmd, args.first().copied().unwrap_or("git"), input)
}

/// Seconds since 1970 as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn iso(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}
