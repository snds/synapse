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
//! - **Grows by numbered steps.** Each schema change is one more entry in [`STEPS`], run once, in
//!   order (`PRAGMA user_version`). Later Stage L items add theirs the same way (leases are L5.4,
//!   handoffs and the family tree L5.7).
//!   A file from a newer Synapse is refused, never changed.
//! - **The old registry** (`registry.json`, from before L5.1) is read in once and kept beside it as
//!   `registry.json.imported`.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::registry::{Claim, Event, LOG_MAX, Paused, Registry, Reservation, Session, now};

/// The file, inside the store's folder.
pub const DB: &str = "hub.sqlite";
/// The registry's file before L5.1.
const LEGACY: &str = "registry.json";
/// The log entries kept at most, written or not; past this the oldest go even if unwritten, so a
/// ledger that can never be written can't grow the file without end.
const LOG_HARD_MAX: usize = 20_000;
/// How long a change waits for another to finish.
const BUSY_MS: u64 = 10_000;

/// The schema, one step per change, in order. Never edit a step that has shipped; add one.
pub const STEPS: &[&str] = &[
    // 1 (L5.1): the registry, the log and the hub's own facts.
    "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
     CREATE TABLE sessions (n INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, repo TEXT NOT NULL,
                            json TEXT NOT NULL);
     CREATE TABLE claims (n INTEGER PRIMARY KEY, session TEXT NOT NULL, kind TEXT NOT NULL,
                          json TEXT NOT NULL);
     CREATE TABLE reserved (n INTEGER PRIMARY KEY, repo TEXT NOT NULL, file TEXT NOT NULL,
                            id TEXT NOT NULL, json TEXT NOT NULL);
     CREATE TABLE paused (n INTEGER PRIMARY KEY, session TEXT NOT NULL, path TEXT NOT NULL,
                          json TEXT NOT NULL);
     CREATE TABLE events (seq INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL,
                          repo TEXT NOT NULL, kind TEXT NOT NULL, session TEXT, what TEXT NOT NULL,
                          ledger INTEGER NOT NULL DEFAULT 0, taken TEXT, taken_at INTEGER);
     CREATE INDEX events_pending ON events (ledger, seq);",
    // 2 (L5.4): leases, the grant counter per target, the lease ids seen (to refuse a replay), the
    // trusted lease keys, and the key epoch.
    "CREATE TABLE leases (id TEXT PRIMARY KEY, target TEXT NOT NULL, grant_n INTEGER NOT NULL,
                         session TEXT NOT NULL, device TEXT NOT NULL, repo TEXT NOT NULL,
                         state TEXT NOT NULL, mono_ms INTEGER NOT NULL, boot_ms INTEGER NOT NULL,
                         holder_over INTEGER NOT NULL DEFAULT 0, ended_at INTEGER,
                         json TEXT NOT NULL);
     CREATE INDEX leases_state ON leases (state);
     CREATE TABLE lease_grants (target TEXT PRIMARY KEY, grant_n INTEGER NOT NULL);
     CREATE TABLE lease_seen (id TEXT PRIMARY KEY, target TEXT NOT NULL, grant_n INTEGER NOT NULL);
     CREATE TABLE lease_keys (key TEXT PRIMARY KEY, device TEXT NOT NULL, public TEXT NOT NULL,
                              removed INTEGER NOT NULL DEFAULT 0);
     INSERT OR IGNORE INTO meta (key, value) VALUES ('epoch', '1');",
    // 3 (L5.2): who has seen each notice, marked at session start (crate::seen).
    "CREATE TABLE notices_seen (notice TEXT NOT NULL, session TEXT NOT NULL, surface TEXT,
                                at TEXT NOT NULL, PRIMARY KEY (notice, session));",
    // 4 (L5.8): the event stream's typed facts for an entry, as JSON (a gate's hook, tool and
    // outcome). Only `sy_hub::stream` writes it, from typed records.
    "ALTER TABLE events ADD COLUMN data TEXT;",
    // 5 (L5.7): the family tree (which session started which, kept a month) and handoffs, with
    // the leases each one keeps for the next session.
    "CREATE TABLE family (session TEXT PRIMARY KEY, parent TEXT, repo TEXT NOT NULL,
                         at INTEGER NOT NULL, json TEXT NOT NULL);
     CREATE INDEX family_repo ON family (repo);
     CREATE TABLE handoffs (id TEXT PRIMARY KEY, repo TEXT NOT NULL, state TEXT NOT NULL,
                           from_session TEXT NOT NULL, at INTEGER NOT NULL, json TEXT NOT NULL);
     CREATE INDEX handoffs_state ON handoffs (state);
     CREATE TABLE handoff_leases (lease TEXT PRIMARY KEY, handoff TEXT NOT NULL);",
    // 6 (L5.9): the transport. Each paired device's cursors and route, and the read view of its
    // stream. Only `sy_hub::transport` writes them, from batches it has checked.
    "CREATE TABLE peers (device TEXT PRIMARY KEY, read_through INTEGER NOT NULL DEFAULT 0,
                        acked INTEGER NOT NULL DEFAULT 0, got_n INTEGER NOT NULL DEFAULT 0, gap INTEGER NOT NULL DEFAULT 0,
                        route TEXT, sent_at INTEGER, heard TEXT, seen_at INTEGER);
     CREATE TABLE remote_events (device TEXT NOT NULL, seq INTEGER NOT NULL, at INTEGER NOT NULL,
                                 json TEXT NOT NULL, PRIMARY KEY (device, seq));",
    // 7 (L5.13): pairing. Each trusted key's scope (`full` for a desktop, `phone` for a scoped
    // key), its name, a phone's X25519 key, and the roster entry that vouched for it; the joins
    // with their 24-hour undo; the roster notes this hub issued, to send; the notes applied.
    // Only `sy_hub::roster` and `sy_hub::pair` write them.
    "ALTER TABLE lease_keys ADD COLUMN scope TEXT NOT NULL DEFAULT 'full';
     ALTER TABLE lease_keys ADD COLUMN name TEXT;
     ALTER TABLE lease_keys ADD COLUMN link TEXT;
     ALTER TABLE lease_keys ADD COLUMN entry TEXT;
     CREATE TABLE joins (device TEXT PRIMARY KEY, key TEXT NOT NULL, at INTEGER NOT NULL,
                         undo_until INTEGER NOT NULL, state TEXT NOT NULL, json TEXT NOT NULL);
     CREATE TABLE roster_notes (id TEXT PRIMARY KEY, at INTEGER NOT NULL, json TEXT NOT NULL);
     CREATE TABLE roster_seen (id TEXT PRIMARY KEY, at INTEGER NOT NULL);",
    // 8 (L5.14): the phone. What this hub asks a phone to approve, each with its one-time value
    // and deadline, and how it ended (LS15); what each phone was last sent, so an unchanged view
    // isn't sent again. Only `sy_hub::phone` writes them.
    "CREATE TABLE phone_asks (id TEXT PRIMARY KEY, nonce TEXT NOT NULL, deadline INTEGER NOT NULL,
                             state TEXT NOT NULL, notified INTEGER NOT NULL DEFAULT 0,
                             decided_at INTEGER, decided_by TEXT, json TEXT NOT NULL);
     CREATE TABLE phone_sent (device TEXT PRIMARY KEY, digest TEXT NOT NULL, at INTEGER NOT NULL);",
    // 9 (L5.15): the recovery kit. Each fleet key this hub knows (`live` or `retired`, by
    // generation) with its signed record, and where the live kit's copies are kept. Only
    // `sy_hub::kit` writes them.
    "CREATE TABLE fleet_keys (key TEXT PRIMARY KEY, device TEXT NOT NULL, public TEXT NOT NULL,
                             gen INTEGER NOT NULL, state TEXT NOT NULL, at INTEGER NOT NULL,
                             json TEXT);
     CREATE TABLE kit_copies (kit TEXT NOT NULL, place TEXT NOT NULL, at INTEGER NOT NULL,
                             PRIMARY KEY (kit, place));",
];

/// Where the hub keeps its state: a folder holding [`DB`] and the ledger.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn at(dir: impl Into<PathBuf>) -> Store {
        Store { dir: dir.into() }
    }

    /// The app's own data folder: `…/sy/sessions`, where the registry has always lived.
    pub fn default_dir() -> Option<PathBuf> {
        Some(
            directories::ProjectDirs::from("design", "snds", "sy")?
                .data_local_dir()
                .join("sessions"),
        )
    }

    /// The store's folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The SQLite file.
    pub fn db(&self) -> PathBuf {
        self.dir.join(DB)
    }

    /// The registry as it stands, expired to now (not saved). With nothing stored yet, it is empty
    /// and nothing is made on disk.
    pub fn read(&self) -> Result<Registry, String> {
        if !self.db().exists() && !self.dir.join(LEGACY).exists() {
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

    /// This hub's device id: made once, at random, and kept in the file. Each hub writes only its
    /// own records under it (plan 18 §6.5), so it names this machine's line in the ledger. Pairing
    /// (L5.13) ties it to a device key.
    pub fn device(&self) -> Result<String, String> {
        let conn = self.open()?;
        conn.query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
            r.get(0)
        })
        .map_err(err)
    }

    /// Opens the file, making it and stepping its schema up as needed, and reads in the old
    /// registry once. SQLite answers "locked" at once, without the busy timeout, when another
    /// connection is setting the file up (the journal mode switch needs it alone), so a busy or
    /// locked open is tried again with a short wait, for up to the busy timeout in all.
    pub(crate) fn open(&self) -> Result<Connection, String> {
        let start = std::time::Instant::now();
        let mut wait = 5u64;
        loop {
            match self.open_once() {
                Err(e)
                    if (e.contains("locked") || e.contains("busy"))
                        && start.elapsed() < std::time::Duration::from_millis(BUSY_MS) =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(wait));
                    wait = (wait * 2).min(200);
                }
                other => return other,
            }
        }
    }

    fn open_once(&self) -> Result<Connection, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("the hub's folder: {e}"))?;
        let mut conn = Connection::open(self.db()).map_err(err)?;
        conn.busy_timeout(std::time::Duration::from_millis(BUSY_MS))
            .map_err(err)?;
        let _: String = conn
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .map_err(err)?;
        let have = conn
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .map_err(err)? as usize;
        if have > STEPS.len() {
            return Err(format!(
                "the hub's state ({}) was made by a newer Synapse (schema {have}, this one knows {})",
                self.db().display(),
                STEPS.len()
            ));
        }
        let legacy = self.dir.join(LEGACY);
        if have < STEPS.len() || legacy.exists() {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(err)?;
            // Another process may have stepped it up while this one waited.
            let have = tx
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .map_err(err)? as usize;
            for (i, step) in STEPS.iter().enumerate().skip(have) {
                tx.execute_batch(step).map_err(err)?;
                tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))
                    .map_err(err)?;
            }
            tx.execute(
                "INSERT OR IGNORE INTO meta (key, value) VALUES ('device', ?1)",
                [new_device_id()],
            )
            .map_err(err)?;
            let moved = import_legacy(&tx, &legacy)?;
            tx.commit().map_err(err)?;
            if let Some(to) = moved {
                let _ = std::fs::rename(&legacy, self.dir.join(to));
            }
        }
        Ok(conn)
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

/// A random id for this hub: `d-` and 32 hex digits. It names a line in the ledger; it is not a
/// secret and proves nothing (the device key does that, L5.13).
fn new_device_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut words = [0u64; 2];
    for (i, w) in words.iter_mut().enumerate() {
        // Each RandomState is seeded from the operating system's randomness.
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.write_u32(std::process::id());
        h.write_usize(i);
        *w = h.finish();
    }
    format!("d-{:016x}{:016x}", words[0], words[1])
}

pub(crate) fn err(e: rusqlite::Error) -> String {
    format!("the hub's state: {e}")
}
