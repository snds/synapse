//! The hub's live state, in SQLite (plan 18 §6.2, D239): one file per machine in the app's data
//! folder, `hub.sqlite`.
//!
//! - **What it holds:** the registry's sessions, claims, reserved numbers and paused paths, the
//!   recent log, and this hub's device id. Each row keeps its whole record as JSON beside the
//!   columns a query needs, so a new field never needs a new table.
//! - **One change at a time.** [`Store::change`] runs in one write transaction, so the CLI, the
//!   hooks and the service never overwrite each other. A reader sees one consistent state.
//! - **Live, not durable.** Delete the file and only who holds what right now is lost. The log's
//!   entries go on to the git ledger ([`crate::ledger`]), which keeps them all; the file keeps the
//!   newest [`LOG_MAX`] that are already there, and everything not yet written.
//! - **The file itself,** its schema and how it grows are in [`crate::kept::state`], since Synapse
//!   keeps the file when the registry goes (D298).
//! - **The old registry** (`registry.json`, from before L5.1) is read in once and kept beside it as
//!   `registry.json.imported`.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

pub(crate) use crate::kept::state::err;
pub use crate::kept::state::{DB, STEPS, Store};
use crate::kept::state::{now, retrying};
use crate::registry::{Claim, Event, LOG_MAX, Paused, Registry, Reservation, Session};

/// The registry's file before L5.1.
const LEGACY: &str = "registry.json";
/// The log entries kept at most, written or not; past this the oldest go even if unwritten, so a
/// ledger that can never be written can't grow the file without end.
const LOG_HARD_MAX: usize = 20_000;

impl Store {
    /// The registry as it stands, expired to now (not saved). With nothing stored yet, it is empty
    /// and nothing is made on disk.
    pub fn read(&self) -> Result<Registry, String> {
        if !self.db().exists() && !self.dir().join(LEGACY).exists() {
            return Ok(Registry::default());
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let mut r = load(&tx)?;
        r.expire(now());
        Ok(r)
    }

    /// Changes the registry in one write transaction: load, expire, change, save. When `f` fails,
    /// nothing is saved. New log entries then go to the git ledger, best effort: a ledger that
    /// can't be written never fails the change (D239, LS11), and they wait for the next try.
    pub fn change<T>(
        &self,
        f: impl FnOnce(&mut Registry, u64) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut conn = self.open()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let at = now();
        let mut r = load(&tx)?;
        let loaded = r.log.len();
        r.expire(at);
        let out = f(&mut r, at)?;
        save(&tx, &r, loaded)?;
        tx.commit().map_err(err)?;
        drop(conn);
        if r.log.len() > loaded {
            let _ = crate::ledger::flush(self);
        }
        Ok(out)
    }

    /// Opens the file ([`Store::open_db`]), and reads in the old registry once.
    pub(crate) fn open(&self) -> Result<Connection, String> {
        retrying(|| {
            let mut conn = self.open_once()?;
            let legacy = self.dir().join(LEGACY);
            if legacy.exists() {
                let tx = conn
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(err)?;
                let moved = import_legacy(&tx, &legacy)?;
                tx.commit().map_err(err)?;
                if let Some(to) = moved {
                    let _ = std::fs::rename(&legacy, self.dir().join(to));
                }
            }
            Ok(conn)
        })
    }
}

/// Reads `registry.json` in, once. Returns the name to keep it under afterwards.
fn import_legacy(tx: &Transaction, legacy: &Path) -> Result<Option<&'static str>, String> {
    let done: Option<String> = tx
        .query_row("SELECT value FROM meta WHERE key = 'legacy'", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    if done.is_some() {
        return Ok(Some("registry.json.imported"));
    }
    let text = match std::fs::read_to_string(legacy) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("the old session registry: {e}")),
    };
    // A file that doesn't read is set aside, not fatal: it held only live state.
    let Ok(old) = serde_json::from_str::<Registry>(&text) else {
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('legacy', 'unreadable')",
            [],
        )
        .map_err(err)?;
        return Ok(Some("registry.json.unreadable"));
    };
    save(tx, &old, 0)?;
    tx.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('legacy', 'imported')",
        [],
    )
    .map_err(err)?;
    Ok(Some("registry.json.imported"))
}

fn load(tx: &Transaction) -> Result<Registry, String> {
    fn rows<T: serde::de::DeserializeOwned>(tx: &Transaction, sql: &str) -> Result<Vec<T>, String> {
        let mut stmt = tx.prepare(sql).map_err(err)?;
        let texts = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        texts
            .iter()
            .map(|t| serde_json::from_str(t).map_err(|e| format!("the hub's state: {e}")))
            .collect()
    }
    let sessions: Vec<Session> = rows(tx, "SELECT json FROM sessions ORDER BY n")?;
    let claims: Vec<Claim> = rows(tx, "SELECT json FROM claims ORDER BY n")?;
    let reserved: Vec<Reservation> = rows(tx, "SELECT json FROM reserved ORDER BY n")?;
    let paused: Vec<Paused> = rows(tx, "SELECT json FROM paused ORDER BY n")?;
    let mut stmt = tx
        .prepare(
            "SELECT at, repo, kind, session, what FROM
               (SELECT * FROM events ORDER BY seq DESC LIMIT ?1) ORDER BY seq",
        )
        .map_err(err)?;
    let log = stmt
        .query_map([LOG_MAX as i64], |r| {
            Ok(Event {
                at: r.get::<_, i64>(0)? as u64,
                repo: r.get(1)?,
                kind: r.get(2)?,
                session: r.get(3)?,
                what: r.get(4)?,
            })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(Registry {
        sessions,
        claims,
        reserved,
        paused,
        log,
    })
}

/// Saves the registry. The log is append-only: entries from `r.log[loaded..]` are added.
fn save(tx: &Transaction, r: &Registry, loaded: usize) -> Result<(), String> {
    fn json<T: serde::Serialize>(v: &T) -> Result<String, String> {
        serde_json::to_string(v).map_err(|e| e.to_string())
    }
    tx.execute_batch(
        "DELETE FROM sessions; DELETE FROM claims; DELETE FROM reserved; DELETE FROM paused;",
    )
    .map_err(err)?;
    for (n, s) in r.sessions.iter().enumerate() {
        tx.execute(
            "INSERT INTO sessions (n, id, repo, json) VALUES (?1, ?2, ?3, ?4)",
            params![n as i64, s.id, s.repo, json(s)?],
        )
        .map_err(err)?;
    }
    for (n, c) in r.claims.iter().enumerate() {
        tx.execute(
            "INSERT INTO claims (n, session, kind, json) VALUES (?1, ?2, ?3, ?4)",
            params![n as i64, c.session, c.kind, json(c)?],
        )
        .map_err(err)?;
    }
    for (n, x) in r.reserved.iter().enumerate() {
        tx.execute(
            "INSERT INTO reserved (n, repo, file, id, json) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![n as i64, x.repo, x.file, x.id, json(x)?],
        )
        .map_err(err)?;
    }
    for (n, p) in r.paused.iter().enumerate() {
        tx.execute(
            "INSERT INTO paused (n, session, path, json) VALUES (?1, ?2, ?3, ?4)",
            params![n as i64, p.session, p.path, json(p)?],
        )
        .map_err(err)?;
    }
    for e in r.log.iter().skip(loaded) {
        tx.execute(
            "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![e.at as i64, e.repo, e.kind, e.session, e.what],
        )
        .map_err(err)?;
    }
    // Written entries past the newest LOG_MAX go; past LOG_HARD_MAX, any go.
    tx.execute(
        "DELETE FROM events WHERE ledger != 0 AND seq <=
           (SELECT seq FROM events ORDER BY seq DESC LIMIT 1 OFFSET ?1)",
        [LOG_MAX as i64],
    )
    .map_err(err)?;
    tx.execute(
        "DELETE FROM events WHERE seq <=
           (SELECT seq FROM events ORDER BY seq DESC LIMIT 1 OFFSET ?1)",
        [LOG_HARD_MAX as i64],
    )
    .map_err(err)?;
    Ok(())
}
