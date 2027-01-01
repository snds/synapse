//! The file Synapse's live state is in, `hub.sqlite` in the app's data folder: opening it, and its
//! schema (plan 18 §6.2, D239).
//!
//! - **One file, still shared.** The seen marks ([`super::seen`]) and the record of check runs
//!   ([`super::events`]) stay in it; the session registry, leases, handoffs, pairing and the phone
//!   have tables here too, until they're removed (D298). Removing them never edits a step below.
//! - **Grows by numbered steps.** Each schema change is one more entry in [`STEPS`], run once, in
//!   order (`PRAGMA user_version`). A file from a newer Synapse is refused, never changed.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, TransactionBehavior};

/// The file, inside the store's folder.
pub const DB: &str = "hub.sqlite";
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

    /// This hub's device id: made once, at random, and kept in the file. Each hub writes only its
    /// own records under it (plan 18 §6.5), so it names this machine's line in the ledger. Pairing
    /// (L5.13) ties it to a device key.
    pub fn device(&self) -> Result<String, String> {
        let conn = self.open_db()?;
        conn.query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
            r.get(0)
        })
        .map_err(err)
    }

    /// Opens the file, making it and stepping its schema up as needed. SQLite answers
    /// "locked" at once, without the busy timeout, when another connection is setting the file up
    /// (the journal mode switch needs it alone), so a busy or locked open is tried again with a
    /// short wait, for up to the busy timeout in all.
    pub fn open_db(&self) -> Result<Connection, String> {
        retrying(|| self.open_once())
    }

    /// One try at [`Store::open_db`].
    pub(crate) fn open_once(&self) -> Result<Connection, String> {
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
        if have < STEPS.len() {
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
            tx.commit().map_err(err)?;
        }
        Ok(conn)
    }
}

/// Runs `open` again with a short wait while SQLite says the file is locked or busy, for up to the
/// busy timeout in all.
pub(crate) fn retrying<T>(mut open: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    let start = std::time::Instant::now();
    let mut wait = 5u64;
    loop {
        match open() {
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

/// The time, in seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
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
