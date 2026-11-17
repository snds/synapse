//! What the relay keeps, in one SQLite file (`relay.sqlite` in its data folder).
//!
//! - **workspaces**: an id, when it was made, and whether bundles are on.
//! - **devices**: each member's id and ed25519 public key. Never a private key.
//! - **frames**: sealed frames waiting in a mailbox, with who sent them, when, and the push kind
//!   word the sender asked for. Taken frames are deleted.
//! - **bundles**: the latest sealed git bundle per sender, receiver and name.
//! - **push**: a device's push subscription.
//! - **meta**: the relay's own VAPID key; on a home relay, its link code until it is linked, then
//!   the workspace that owns it (L5.11).
//!
//! Everything a frame or a bundle says is sealed for one device before it arrives, so nothing here
//! can be read by the relay, its operator or anyone who copies the file.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, params};

use crate::proto::{BundleInfo, Subscription, Usage};

const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS workspaces (
  id TEXT PRIMARY KEY,
  created INTEGER NOT NULL,
  bundles INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS devices (
  ws TEXT NOT NULL,
  id TEXT NOT NULL,
  key TEXT NOT NULL,
  added INTEGER NOT NULL,
  PRIMARY KEY (ws, id)
);
CREATE TABLE IF NOT EXISTS frames (
  n INTEGER PRIMARY KEY AUTOINCREMENT,
  ws TEXT NOT NULL,
  to_dev TEXT NOT NULL,
  from_dev TEXT NOT NULL,
  at INTEGER NOT NULL,
  kind TEXT,
  body BLOB NOT NULL
);
CREATE INDEX IF NOT EXISTS frames_to ON frames (ws, to_dev, n);
CREATE TABLE IF NOT EXISTS bundles (
  ws TEXT NOT NULL,
  from_dev TEXT NOT NULL,
  to_dev TEXT NOT NULL,
  name TEXT NOT NULL,
  at INTEGER NOT NULL,
  body BLOB NOT NULL,
  PRIMARY KEY (ws, from_dev, to_dev, name)
);
CREATE TABLE IF NOT EXISTS push (
  ws TEXT NOT NULL,
  dev TEXT NOT NULL,
  endpoint TEXT NOT NULL,
  p256dh TEXT NOT NULL,
  auth TEXT NOT NULL,
  PRIMARY KEY (ws, dev)
);
";

/// Why a write was refused for space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Full {
    /// The workspace's cap would be passed.
    Workspace,
    /// The mailbox already holds its most frames.
    Mailbox,
}

pub struct Db {
    conn: Mutex<Connection>,
}

fn err(e: rusqlite::Error) -> String {
    format!("the relay's store: {e}")
}

impl Db {
    pub fn open(dir: &Path) -> Result<Db, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("the relay's folder: {e}"))?;
        let conn = Connection::open(dir.join("relay.sqlite")).map_err(err)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(err)?;
        conn.execute_batch(SCHEMA).map_err(err)?;
        Ok(Db {
            conn: Mutex::new(conn),
        })
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>, String> {
        self.c()
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .map_err(err)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        self.c()
            .execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map(|_| ())
            .map_err(err)
    }

    pub fn del_meta(&self, key: &str) -> Result<(), String> {
        self.c()
            .execute("DELETE FROM meta WHERE key = ?1", [key])
            .map(|_| ())
            .map_err(err)
    }

    pub fn workspaces(&self) -> Result<u64, String> {
        self.c()
            .query_row("SELECT COUNT(*) FROM workspaces", [], |r| r.get(0))
            .map_err(err)
    }

    /// Makes workspace `ws` with `device` (public key `key`) as its first member.
    pub fn create(&self, ws: &str, device: &str, key: &str, at: u64) -> Result<(), String> {
        let mut c = self.c();
        let tx = c.transaction().map_err(err)?;
        tx.execute(
            "INSERT INTO workspaces (id, created) VALUES (?1, ?2)",
            params![ws, at],
        )
        .map_err(err)?;
        tx.execute(
            "INSERT INTO devices (ws, id, key, added) VALUES (?1, ?2, ?3, ?4)",
            params![ws, device, key, at],
        )
        .map_err(err)?;
        tx.commit().map_err(err)
    }

    /// A member's public key.
    pub fn key(&self, ws: &str, device: &str) -> Result<Option<String>, String> {
        self.c()
            .query_row(
                "SELECT key FROM devices WHERE ws = ?1 AND id = ?2",
                params![ws, device],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)
    }

    /// A workspace `device` is a member of: for a recovery kit's fleet key signing in with its
    /// words alone (L5.16), whose id is made from its key.
    pub fn workspace_of(&self, device: &str) -> Result<Option<String>, String> {
        self.c()
            .query_row(
                "SELECT ws FROM devices WHERE id = ?1 ORDER BY added DESC LIMIT 1",
                params![device],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)
    }

    /// Lets `device` in. A device already in keeps its key: a key is changed only by removing the
    /// device and admitting it again.
    pub fn admit(&self, ws: &str, device: &str, key: &str, at: u64) -> Result<bool, String> {
        if let Some(k) = self.key(ws, device)? {
            return if k == key {
                Ok(false)
            } else {
                Err("that device is in with another key; remove it first".to_owned())
            };
        }
        self.c()
            .execute(
                "INSERT INTO devices (ws, id, key, added) VALUES (?1, ?2, ?3, ?4)",
                params![ws, device, key, at],
            )
            .map(|_| true)
            .map_err(err)
    }

    /// Takes `device` out, with its mailbox, its bundles both ways and its push subscription.
    pub fn remove(&self, ws: &str, device: &str) -> Result<bool, String> {
        let mut c = self.c();
        let tx = c.transaction().map_err(err)?;
        let n = tx
            .execute(
                "DELETE FROM devices WHERE ws = ?1 AND id = ?2",
                params![ws, device],
            )
            .map_err(err)?;
        tx.execute(
            "DELETE FROM frames WHERE ws = ?1 AND (to_dev = ?2 OR from_dev = ?2)",
            params![ws, device],
        )
        .map_err(err)?;
        tx.execute(
            "DELETE FROM bundles WHERE ws = ?1 AND (to_dev = ?2 OR from_dev = ?2)",
            params![ws, device],
        )
        .map_err(err)?;
        tx.execute(
            "DELETE FROM push WHERE ws = ?1 AND dev = ?2",
            params![ws, device],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(n > 0)
    }

    pub fn bundles_on(&self, ws: &str) -> Result<bool, String> {
        self.c()
            .query_row("SELECT bundles FROM workspaces WHERE id = ?1", [ws], |r| {
                r.get::<_, i64>(0)
            })
            .map(|b| b != 0)
            .map_err(err)
    }

    /// Turns bundles on or off. Off drops every bundle the workspace has.
    pub fn set_bundles(&self, ws: &str, on: bool) -> Result<(), String> {
        let mut c = self.c();
        let tx = c.transaction().map_err(err)?;
        tx.execute(
            "UPDATE workspaces SET bundles = ?2 WHERE id = ?1",
            params![ws, i64::from(on)],
        )
        .map_err(err)?;
        if !on {
            tx.execute("DELETE FROM bundles WHERE ws = ?1", [ws])
                .map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    fn used(c: &Connection, ws: &str) -> Result<u64, String> {
        c.query_row(
            "SELECT (SELECT COALESCE(SUM(LENGTH(body)), 0) FROM frames WHERE ws = ?1)
                  + (SELECT COALESCE(SUM(LENGTH(body)), 0) FROM bundles WHERE ws = ?1)",
            [ws],
            |r| r.get(0),
        )
        .map_err(err)
    }

    pub fn usage(&self, ws: &str, cap: u64) -> Result<Usage, String> {
        let c = self.c();
        let count = |sql: &str| -> Result<u64, String> {
            c.query_row(sql, [ws], |r| r.get(0)).map_err(err)
        };
        let mut st = c
            .prepare("SELECT id FROM devices WHERE ws = ?1 ORDER BY id")
            .map_err(err)?;
        let devices = st
            .query_map([ws], |r| r.get(0))
            .map_err(err)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(err)?;
        let mut st = c
            .prepare("SELECT id, key FROM devices WHERE ws = ?1 ORDER BY id")
            .map_err(err)?;
        let keys = st
            .query_map([ws], |r| {
                Ok(crate::proto::MemberKey {
                    device: r.get(0)?,
                    key: r.get(1)?,
                })
            })
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(Usage {
            bytes: Self::used(&c, ws)?,
            cap,
            frames: count("SELECT COUNT(*) FROM frames WHERE ws = ?1")?,
            bundles: count("SELECT COUNT(*) FROM bundles WHERE ws = ?1")?,
            bundles_on: c
                .query_row("SELECT bundles FROM workspaces WHERE id = ?1", [ws], |r| {
                    r.get::<_, i64>(0)
                })
                .map_err(err)?
                != 0,
            devices,
            keys,
        })
    }

    /// Leaves a frame in `to`'s mailbox, within the workspace's cap and the mailbox's count.
    /// Returns how many frames of `kind` now wait there.
    #[allow(clippy::too_many_arguments)]
    pub fn put(
        &self,
        ws: &str,
        from: &str,
        to: &str,
        kind: Option<&str>,
        body: &[u8],
        at: u64,
        cap: u64,
        mailbox_max: u64,
    ) -> Result<Result<u64, Full>, String> {
        let mut c = self.c();
        let tx = c.transaction().map_err(err)?;
        if Self::used(&tx, ws)? + body.len() as u64 > cap {
            return Ok(Err(Full::Workspace));
        }
        let waiting: u64 = tx
            .query_row(
                "SELECT COUNT(*) FROM frames WHERE ws = ?1 AND to_dev = ?2",
                params![ws, to],
                |r| r.get(0),
            )
            .map_err(err)?;
        if waiting >= mailbox_max {
            return Ok(Err(Full::Mailbox));
        }
        tx.execute(
            "INSERT INTO frames (ws, to_dev, from_dev, at, kind, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![ws, to, from, at, kind, body],
        )
        .map_err(err)?;
        let of_kind: u64 = tx
            .query_row(
                "SELECT COUNT(*) FROM frames WHERE ws = ?1 AND to_dev = ?2 AND kind IS ?3",
                params![ws, to, kind],
                |r| r.get(0),
            )
            .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(Ok(of_kind))
    }

    /// Takes the oldest frames waiting for `me`, up to `max_bytes` (at least one), and deletes
    /// them. Says whether more wait.
    pub fn take(&self, ws: &str, me: &str, max_bytes: u64) -> Result<(Vec<Vec<u8>>, bool), String> {
        let mut c = self.c();
        let tx = c.transaction().map_err(err)?;
        let mut out = Vec::new();
        let mut taken = Vec::new();
        let mut more = false;
        {
            let mut st = tx
                .prepare("SELECT n, body FROM frames WHERE ws = ?1 AND to_dev = ?2 ORDER BY n")
                .map_err(err)?;
            let mut rows = st.query(params![ws, me]).map_err(err)?;
            let mut size = 0u64;
            while let Some(r) = rows.next().map_err(err)? {
                let body: Vec<u8> = r.get(1).map_err(err)?;
                if !out.is_empty() && size + body.len() as u64 > max_bytes {
                    more = true;
                    break;
                }
                size += body.len() as u64;
                taken.push(r.get::<_, i64>(0).map_err(err)?);
                out.push(body);
            }
        }
        for n in taken {
            tx.execute("DELETE FROM frames WHERE n = ?1", [n])
                .map_err(err)?;
        }
        tx.commit().map_err(err)?;
        Ok((out, more))
    }

    /// Keeps a bundle, replacing the last one with the same sender, receiver and name.
    #[allow(clippy::too_many_arguments)]
    pub fn put_bundle(
        &self,
        ws: &str,
        from: &str,
        to: &str,
        name: &str,
        body: &[u8],
        at: u64,
        cap: u64,
    ) -> Result<Result<(), Full>, String> {
        let mut c = self.c();
        let tx = c.transaction().map_err(err)?;
        let old: u64 = tx
            .query_row(
                "SELECT COALESCE(SUM(LENGTH(body)), 0) FROM bundles
                 WHERE ws = ?1 AND from_dev = ?2 AND to_dev = ?3 AND name = ?4",
                params![ws, from, to, name],
                |r| r.get(0),
            )
            .map_err(err)?;
        if Self::used(&tx, ws)? - old + body.len() as u64 > cap {
            return Ok(Err(Full::Workspace));
        }
        tx.execute(
            "INSERT INTO bundles (ws, from_dev, to_dev, name, at, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (ws, from_dev, to_dev, name) DO UPDATE SET at = excluded.at, body = excluded.body",
            params![ws, from, to, name, at, body],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(Ok(()))
    }

    pub fn bundles(&self, ws: &str, me: &str) -> Result<Vec<BundleInfo>, String> {
        let c = self.c();
        let mut st = c
            .prepare(
                "SELECT from_dev, name, LENGTH(body), at FROM bundles
                 WHERE ws = ?1 AND to_dev = ?2 ORDER BY from_dev, name",
            )
            .map_err(err)?;
        st.query_map(params![ws, me], |r| {
            Ok(BundleInfo {
                from: r.get(0)?,
                name: r.get(1)?,
                bytes: r.get(2)?,
                at: r.get(3)?,
            })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)
    }

    pub fn bundle(
        &self,
        ws: &str,
        from: &str,
        me: &str,
        name: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        self.c()
            .query_row(
                "SELECT body FROM bundles WHERE ws = ?1 AND from_dev = ?2 AND to_dev = ?3 AND name = ?4",
                params![ws, from, me, name],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)
    }

    pub fn drop_bundle(&self, ws: &str, from: &str, me: &str, name: &str) -> Result<bool, String> {
        self.c()
            .execute(
                "DELETE FROM bundles WHERE ws = ?1 AND from_dev = ?2 AND to_dev = ?3 AND name = ?4",
                params![ws, from, me, name],
            )
            .map(|n| n > 0)
            .map_err(err)
    }

    pub fn subscribe(&self, ws: &str, dev: &str, s: &Subscription) -> Result<(), String> {
        self.c()
            .execute(
                "INSERT INTO push (ws, dev, endpoint, p256dh, auth) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (ws, dev) DO UPDATE SET endpoint = excluded.endpoint,
                   p256dh = excluded.p256dh, auth = excluded.auth",
                params![ws, dev, s.endpoint, s.p256dh, s.auth],
            )
            .map(|_| ())
            .map_err(err)
    }

    pub fn unsubscribe(&self, ws: &str, dev: &str) -> Result<bool, String> {
        self.c()
            .execute(
                "DELETE FROM push WHERE ws = ?1 AND dev = ?2",
                params![ws, dev],
            )
            .map(|n| n > 0)
            .map_err(err)
    }

    pub fn subscription(&self, ws: &str, dev: &str) -> Result<Option<Subscription>, String> {
        self.c()
            .query_row(
                "SELECT endpoint, p256dh, auth FROM push WHERE ws = ?1 AND dev = ?2",
                params![ws, dev],
                |r| {
                    Ok(Subscription {
                        endpoint: r.get(0)?,
                        p256dh: r.get(1)?,
                        auth: r.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(err)
    }

    /// Deletes frames left before `frames_before` and bundles left before `bundles_before`.
    pub fn sweep(&self, frames_before: u64, bundles_before: u64) -> Result<(), String> {
        let c = self.c();
        c.execute("DELETE FROM frames WHERE at < ?1", [frames_before])
            .map_err(err)?;
        c.execute("DELETE FROM bundles WHERE at < ?1", [bundles_before])
            .map_err(err)?;
        Ok(())
    }
}
