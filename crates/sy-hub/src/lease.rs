//! Leases: claims with a time limit (plan 18 §6.2 and §6.5, D238, D239; Stage L item L5.4).
//!
//! A lease is held by one session on one thing: a context item, a path pattern or a branch. It is
//! exclusive or shared. Its shape is `schemas/v1/lease.schema.json`.
//!
//! - **Durations, not clock times.** A lease says "valid for `duration_s` from receipt". Each hub
//!   times it on its own steady clock ([`crate::steady`]) from when it received the lease, so clocks
//!   that disagree can't break it. A killed session's lease ends on time (exit test X14).
//! - **Safety margins.** The holder treats a lease as over a little early, everyone else a little
//!   late ([`margin_ms`]). So the holder stops before anyone else could start.
//! - **A grant counter per target.** Each grant on a target takes the next number. The holder writes
//!   it into its commits' trailer ([`trailer`]); [`fence`] then catches a late commit from an old
//!   holder (a fencing token).
//! - **Signed.** Every lease is signed by its holder's device key over every field but the signature
//!   and the receiver's own `state`. A lease from another hub is checked before it counts
//!   ([`receive`]): a forged, replayed or stale lease is refused, and so is one from a removed
//!   device or an older key epoch (security review LS10).
//! - **"Contested", not "locked".** When two hubs granted overlapping leases while cut off from each
//!   other, both carry on and both are marked `contested`. Collision scoring (L5.6) flags the pair
//!   and git's merge stays the judge. Advisory by default (D239).
//! - **Released when the session ends.** A lease whose holder on this machine has ended, or gone
//!   lost, is released at the next look.
//!
//! Live leases sit in the hub's SQLite (schema step 2). What happened goes to the git ledger as log
//! entries of kinds `lease`, `lease-released`, `lease-expired`, `lease-contested`, `lease-refused`
//! and `device-removed`.
//!
//! **Keys.** Leases are signed with this hub's device key ([`crate::device_key`]). Which keys are
//! trusted is the roster, filled by pairing ([`crate::pair`], [`crate::roster`]); only a key with
//! the `full` scope may sign a lease (LS14). Device removal ([`crate::removal`], L5.18) and
//! pairing's 24-hour undo stop trusting a device's keys through [`remove_keys`].

use base64::Engine;
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::registry::{Session, glob, now, overlaps};
use crate::steady::{self, Tick};
use crate::store::{Store, err};

/// The longest lease, as the schema allows: one day.
pub const MAX_DURATION_S: u64 = 86_400;
/// The commit trailer's key.
pub const TRAILER: &str = "Sy-Lease";
/// Ended leases stay listed this long, by the wall clock (history only).
const KEEP_ENDED_S: u64 = 24 * 60 * 60;
/// What a signature covers starts with this, so a lease's signature can't be reused for anything
/// else the device key signs.
const DOMAIN: &str = "sy-lease-v1";

/// A lease, as the schema has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Lease {
    pub id: String,
    pub holder: LeaseHolder,
    pub target: LeaseTarget,
    pub mode: LeaseMode,
    /// Seconds it is valid from receipt.
    #[ts(type = "number")]
    pub duration_s: u64,
    /// The grant counter for this target, written into the commit trailer.
    #[ts(type = "number")]
    pub grant: u64,
    /// The fleet's key epoch at grant.
    #[ts(type = "number")]
    pub epoch: u64,
    /// When it was granted, for the history only. Never used to time it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issued: Option<String>,
    /// The receiver's view. Not signed, and never trusted from another hub.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<LeaseState>,
    pub signature: LeaseSignature,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LeaseHolder {
    pub session: String,
    pub device: String,
    pub surface: String,
}

/// Exactly one of an item, a path pattern or a branch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LeaseTarget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<LeaseItem>,
    /// A glob relative to the workspace root: `*` within a folder, `**` across.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LeaseItem {
    /// `skill`, `rule`, `harness`… (the model's item kinds).
    pub kind: String,
    /// The item's key, relative to the workspace root: a skill's folder, or the item's file. A
    /// lease on it covers every file inside (L5.5).
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LeaseMode {
    Exclusive,
    Shared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LeaseState {
    Held,
    Released,
    Expired,
    Contested,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LeaseSignature {
    /// Always `ed25519`.
    pub alg: String,
    /// The device key's id.
    pub key: String,
    /// The signature, base64.
    pub sig: String,
}

impl LeaseTarget {
    pub fn item(kind: &str, path: &str) -> LeaseTarget {
        LeaseTarget {
            item: Some(LeaseItem {
                kind: kind.to_owned(),
                path: path.to_owned(),
            }),
            ..LeaseTarget::default()
        }
    }

    pub fn pattern(glob: &str) -> LeaseTarget {
        LeaseTarget {
            pattern: Some(glob.to_owned()),
            ..LeaseTarget::default()
        }
    }

    pub fn branch(name: &str) -> LeaseTarget {
        LeaseTarget {
            branch: Some(name.to_owned()),
            ..LeaseTarget::default()
        }
    }

    /// One string per target, for the grant counter: `item:<path>`, `pattern:<glob>` or
    /// `branch:<name>`. An item is named by its path; its kind doesn't make it another file.
    pub fn key(&self) -> String {
        match (&self.item, &self.pattern, &self.branch) {
            (Some(i), _, _) => format!("item:{}", i.path),
            (_, Some(p), _) => format!("pattern:{p}"),
            (_, _, Some(b)) => format!("branch:{b}"),
            _ => String::new(),
        }
    }

    /// Whether it is exactly one of the three, each well formed.
    fn check(&self) -> Result<(), String> {
        let rel = |p: &str| !p.is_empty() && !p.starts_with('/') && !p.starts_with('~');
        match (&self.item, &self.pattern, &self.branch) {
            (Some(i), None, None) if rel(&i.path) && !i.kind.is_empty() => Ok(()),
            (None, Some(p), None) if rel(p) => Ok(()),
            (None, None, Some(b)) if !b.is_empty() => Ok(()),
            (None, None, None) => Err("a lease names what it holds".to_owned()),
            (a, b, c)
                if [a.is_some(), b.is_some(), c.is_some()]
                    .iter()
                    .filter(|x| **x)
                    .count()
                    > 1 =>
            {
                Err("a lease holds exactly one item, pattern or branch".to_owned())
            }
            _ => Err("a lease's item or pattern is relative to the workspace root".to_owned()),
        }
    }

    /// Whether two targets can name the same thing.
    pub fn overlaps(&self, other: &LeaseTarget) -> bool {
        let path = |t: &LeaseTarget| t.item.as_ref().map(|i| i.path.clone());
        match (self, other) {
            (
                LeaseTarget {
                    branch: Some(a), ..
                },
                LeaseTarget {
                    branch: Some(b), ..
                },
            ) => a == b,
            (
                LeaseTarget {
                    branch: Some(_), ..
                },
                _,
            )
            | (
                _,
                LeaseTarget {
                    branch: Some(_), ..
                },
            ) => false,
            _ => match (path(self), &self.pattern, path(other), &other.pattern) {
                // An item covers its folder and every file in it (L5.5): a lease on a skill's
                // folder clashes with one on its `SKILL.md`.
                (Some(a), _, Some(b), _) => within(&a, &b) || within(&b, &a),
                (Some(a), _, _, Some(p)) | (_, Some(p), Some(a), _) => {
                    glob(p, &a) || overlaps(p, &a) || matches_under(p, &a)
                }
                (_, Some(p), _, Some(q)) => overlaps(p, q),
                _ => false,
            },
        }
    }

    /// Whether a write to `file` (relative to the workspace root) touches what this target names:
    /// the item itself or any file inside its folder (L5.5), or a file the pattern matches. A
    /// path naming a folder that holds the item counts too. A branch covers no file.
    pub fn covers(&self, file: &str) -> bool {
        self.overlaps(&LeaseTarget::item("file", file))
    }

    /// For people: `skill 03-skills/x/SKILL.md`, `src/**` or `branch main`.
    pub fn words(&self) -> String {
        match (&self.item, &self.pattern, &self.branch) {
            (Some(i), _, _) => format!("{} {}", i.kind, i.path),
            (_, Some(p), _) => p.clone(),
            (_, _, Some(b)) => format!("branch {b}"),
            _ => String::new(),
        }
    }
}

/// Whether `path` is the item at `item` or inside its folder. `.` is an item that is the whole
/// tree (a source that is one skill), so it holds every path.
fn within(item: &str, path: &str) -> bool {
    let item = item.trim_end_matches('/');
    let path = path.trim_end_matches('/');
    item == "." || item == path || path.starts_with(&format!("{item}/"))
}

/// Whether a glob can match some file inside the folder `dir`: `03-skills/**/SKILL.md` reaches
/// into `03-skills/x`. Matches the glob against `dir/` as a prefix of a longer path.
fn matches_under(pattern: &str, dir: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p {
            [] => s.is_empty(),
            // The folder's name has run out: what's left of the glob can name something inside.
            _ if s.is_empty() => true,
            [b'*', b'*', rest @ ..] => {
                let rest = rest.strip_prefix(b"/").unwrap_or(rest);
                (0..=s.len()).any(|i| go(rest, &s[i..]))
            }
            [b'*', rest @ ..] => (0..=s.len())
                .take_while(|i| !s[..*i].contains(&b'/'))
                .any(|i| go(rest, &s[i..])),
            [c, rest @ ..] => s.first() == Some(c) && go(rest, &s[1..]),
        }
    }
    let dir = dir.trim_end_matches('/');
    dir == "." || go(pattern.as_bytes(), format!("{dir}/").as_bytes())
}

impl LeaseMode {
    /// Whether two leases' modes keep them apart: any exclusive one does.
    pub fn clashes(self, other: LeaseMode) -> bool {
        self == LeaseMode::Exclusive || other == LeaseMode::Exclusive
    }
}

/// The safety margin for a duration: a tenth of it, at least one second and at most thirty.
pub fn margin_ms(duration_s: u64) -> u64 {
    (duration_s.saturating_mul(1000) / 10).clamp(1_000, 30_000)
}

/// How long the holder may treat a lease as its own: the duration less the margin, but never less
/// than half of it.
pub fn holder_ms(duration_s: u64) -> u64 {
    let d = duration_s.saturating_mul(1000);
    d.saturating_sub(margin_ms(duration_s)).max(d / 2)
}

/// How long everyone else treats a lease as held: the duration plus the margin.
pub fn others_ms(duration_s: u64) -> u64 {
    duration_s.saturating_mul(1000) + margin_ms(duration_s)
}

/// A lease as this hub sees it now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LeaseView {
    pub lease: Lease,
    pub state: LeaseState,
    /// The repository it's about, as its shared git folder on this machine.
    pub repo: String,
    /// Granted on this machine.
    pub local: bool,
    /// Seconds the holder may still act on it (it ends early for the holder).
    #[ts(type = "number")]
    pub holder_left_s: u64,
    /// Seconds everyone else still treats it as held (it ends late for them).
    #[ts(type = "number")]
    pub others_left_s: u64,
}

/// The answer to [`grant`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LeaseGranted {
    /// The new lease; none when another session holds something that clashes.
    pub lease: Option<LeaseView>,
    /// The live leases that clash with it.
    pub conflicts: Vec<LeaseView>,
}

/// Why a lease from another hub was refused (security review LS10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// Not a well-formed lease.
    Invalid(String),
    /// It claims this hub as its holder: this hub's leases are granted here, never received.
    OwnDevice,
    /// Signed with a key this hub doesn't trust.
    UnknownKey,
    /// The key belongs to another device than the holder named.
    WrongDevice,
    /// The holder's device was removed.
    RemovedDevice,
    /// The signature doesn't match.
    BadSignature,
    /// Signed at another key epoch than this hub's.
    Epoch { lease: u64, current: u64 },
    /// This lease was received before; receiving it again would restart its time.
    Replayed,
    /// A newer grant on the same target is already known.
    Stale { current: u64 },
    /// Its key is a scoped one (a phone's), which may not hold leases (LS14).
    Scope,
}

impl Refused {
    pub fn words(&self) -> String {
        match self {
            Refused::Invalid(e) => format!("not a valid lease: {e}"),
            Refused::OwnDevice => "it names this machine as its holder".to_owned(),
            Refused::UnknownKey => "it is signed by a key this machine doesn't trust".to_owned(),
            Refused::WrongDevice => "its key belongs to another device".to_owned(),
            Refused::RemovedDevice => "its device was removed".to_owned(),
            Refused::BadSignature => "its signature doesn't match".to_owned(),
            Refused::Epoch { lease, current } => {
                format!("it is from key epoch {lease}; this machine is at {current}")
            }
            Refused::Replayed => "it was received before".to_owned(),
            Refused::Stale { current } => format!("grant {current} on it is newer"),
            Refused::Scope => "its key may not hold leases".to_owned(),
        }
    }
}

/// The answer to [`receive`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    /// It now counts here. `contested` names the live leases it clashes with; each is now
    /// marked contested, and so is it.
    Accepted {
        contested: Vec<String>,
    },
    /// The same lease again while it is still live: nothing changes and its time isn't restarted.
    Again,
    Refused(Refused),
}

/// What a commit's lease trailer says about the commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Fence {
    pub lease: String,
    #[ts(type = "number")]
    pub grant: u64,
    /// `current`, `stale`, `contested` or `unknown` (a lease this hub hasn't seen: advisory, so
    /// it doesn't block).
    pub verdict: String,
    /// Why, in a sentence.
    pub what: String,
}

// ---- The public calls, on the steady clock now.

/// Grants `session` a lease on `target`. A live lease of another session that clashes stops it, and
/// comes back in `conflicts`. The session's own live lease on the same target is replaced: the new
/// grant takes the next number, so a commit carrying the old one is caught as stale.
pub fn grant(
    store: &Store,
    session: &str,
    target: &LeaseTarget,
    mode: LeaseMode,
    duration_s: u64,
) -> Result<LeaseGranted, String> {
    grant_at(store, session, target, mode, duration_s, steady::now())
}

/// A new grant for a live lease, with its target, mode and duration; the old one is released.
pub fn renew(store: &Store, id: &str) -> Result<LeaseGranted, String> {
    renew_at(store, id, steady::now())
}

/// Releases a lease. Returns whether it was live.
pub fn release(store: &Store, id: &str) -> Result<bool, String> {
    release_at(store, id, steady::now())
}

/// Releases every live lease a session holds. Returns how many.
pub fn release_session(store: &Store, session: &str) -> Result<usize, String> {
    release_session_at(store, session, steady::now())
}

/// Every lease this hub knows, live first, after ending what has run out.
pub fn list(store: &Store) -> Result<Vec<LeaseView>, String> {
    list_at(store, steady::now())
}

/// Whether the holder may still act on a lease: it is live and inside the holder's (early) end.
pub fn holds(store: &Store, id: &str) -> Result<bool, String> {
    holds_at(store, id, steady::now())
}

/// Checks a lease from another hub and, if it passes, counts it from now (LS10).
pub fn receive(store: &Store, lease: &Lease, repo: &str) -> Result<Received, String> {
    receive_at(store, lease, repo, steady::now())
}

/// The verdict on each lease trailer in a commit message.
pub fn fence(store: &Store, message: &str) -> Result<Vec<Fence>, String> {
    fence_at(store, message, steady::now())
}

/// The trailer line a holder adds to its commits: `Sy-Lease: <id> grant=<n>`.
pub fn trailer(lease: &Lease) -> String {
    format!("{TRAILER}: {} grant={}", lease.id, lease.grant)
}

/// Ends a lease another hub granted, when that hub says it ended (the transport, L5.9). Only the
/// holder's own device can end its lease here; the caller has checked that the word came from it.
/// Returns whether the lease was live here.
pub fn ended_remote(store: &Store, device: &str, id: &str) -> Result<bool, String> {
    change(store, steady::now(), |tx, me, at| {
        let Some(r) = row_by_id(tx, id)? else {
            return Ok((false, false));
        };
        if device == me || r.lease.holder.device != device || !live(r.state) {
            return Ok((false, false));
        }
        end_row(tx, id, LeaseState::Released, at)?;
        note(
            tx,
            at,
            &r.repo,
            "lease-released",
            Some(&r.lease.holder.session),
            format!("{id} was released on {device}"),
        )?;
        Ok((true, true))
    })
}

/// Whether this hub has seen a lease id, live, ended or refused as a replay.
pub fn seen(store: &Store, id: &str) -> Result<bool, String> {
    let conn = store.open()?;
    Ok(row_by_id(&conn, id)?.is_some()
        || conn
            .query_row("SELECT 1 FROM lease_seen WHERE id = ?1", [id], |_| Ok(()))
            .optional()
            .map_err(err)?
            .is_some())
}

/// Whether a lease state is live: held or contested.
pub fn is_live(s: LeaseState) -> bool {
    live(s)
}

// ---- Keys and epochs (the roster is pairing's, L5.13; device removal is L5.18's `removal`).

/// This hub's lease key: its id and public half, base64.
pub fn device_key(store: &Store) -> Result<(String, String), String> {
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let (id, key) = my_key(store, &tx)?;
    tx.commit().map_err(err)?;
    Ok((id, crate::device_key::public_b64(&key)))
}

/// The fleet's key epoch, as this hub knows it.
pub fn epoch(store: &Store) -> Result<u64, String> {
    let conn = store.open()?;
    read_epoch(&conn)
}

/// Raises the key epoch to at least `n` (a removal another desktop made, or the fleet's epoch a
/// joining desktop is handed). It never goes down. Returns the epoch now.
pub fn raise_epoch(store: &Store, n: u64) -> Result<u64, String> {
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let cur = read_epoch(&tx)?;
    if n > cur {
        tx.execute(
            "UPDATE meta SET value = ?1 WHERE key = 'epoch'",
            [n.to_string()],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)?;
    Ok(cur.max(n))
}

/// Trusts another device's key with the full scope, with no roster entry. Pairing
/// ([`crate::pair`]) is the way keys are trusted; this stays for tests and for tools that set up
/// hubs side by side.
pub fn trust(store: &Store, device: &str, key: &str, public_b64: &str) -> Result<(), String> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(public_b64)
        .map_err(|e| format!("{key}: {e}"))?;
    let bytes: [u8; 32] = raw
        .try_into()
        .map_err(|_| format!("{key}: an ed25519 public key is 32 bytes"))?;
    VerifyingKey::from_bytes(&bytes).map_err(|e| format!("{key}: {e}"))?;
    let conn = store.open()?;
    if device == me(&conn)? {
        return Err("this machine's own key is trusted already".to_owned());
    }
    conn.execute(
        "INSERT INTO lease_keys (key, device, public, removed, scope) VALUES (?1, ?2, ?3, 0, 'full')
         ON CONFLICT (key) DO UPDATE SET device = ?2, public = ?3
         WHERE removed = 0",
        params![key, device, public_b64],
    )
    .map_err(err)?;
    Ok(())
}

/// Removes a device: its keys stop being trusted, the key epoch goes up by one, and its live leases
/// are dropped. Returns the new epoch. A lease signed before is then refused by epoch (LS10, X15b).
/// Device removal ([`crate::removal`], L5.18) calls [`remove_keys`], which this is the whole-device
/// form of.
pub fn remove_device(store: &Store, device: &str) -> Result<u64, String> {
    remove_keys(store, device, &[]).map(|(epoch, _)| epoch)
}

/// Stops trusting some of a device's keys (all of them when `keys` is empty). When any key was
/// still trusted, the key epoch goes up by one and the device's live leases are dropped. Returns
/// the epoch now and whether anything changed. A key the device was paired with again later is
/// left alone when `keys` names only the old ones (L5.18).
pub fn remove_keys(store: &Store, device: &str, keys: &[String]) -> Result<(u64, bool), String> {
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    if device == me(&tx)? {
        return Err("a machine can't remove itself".to_owned());
    }
    let live: Vec<String> = {
        let mut stmt = tx
            .prepare("SELECT key FROM lease_keys WHERE device = ?1 AND removed = 0")
            .map_err(err)?;
        stmt.query_map([device], |r| r.get(0))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?
    };
    let gone: Vec<&String> = live
        .iter()
        .filter(|k| keys.is_empty() || keys.contains(k))
        .collect();
    if gone.is_empty() {
        let epoch = read_epoch(&tx)?;
        tx.commit().map_err(err)?;
        return Ok((epoch, false));
    }
    for k in &gone {
        tx.execute("UPDATE lease_keys SET removed = 1 WHERE key = ?1", [k])
            .map_err(err)?;
    }
    let next = read_epoch(&tx)? + 1;
    tx.execute(
        "UPDATE meta SET value = ?1 WHERE key = 'epoch'",
        [next.to_string()],
    )
    .map_err(err)?;
    let at = now();
    let dropped: Vec<(String, String, String)> = {
        let mut stmt = tx
            .prepare(
                "SELECT id, repo, session FROM leases
                 WHERE device = ?1 AND state IN ('held', 'contested')",
            )
            .map_err(err)?;
        stmt.query_map([device], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?
    };
    for (id, repo, session) in &dropped {
        end_row(&tx, id, LeaseState::Released, at)?;
        note(
            &tx,
            at,
            repo,
            "lease-released",
            Some(session),
            format!("{id} was dropped: its device {device} was removed"),
        )?;
    }
    note(
        &tx,
        at,
        "",
        "device-removed",
        None,
        format!("{device} was removed; the key epoch is now {next}"),
    )?;
    tx.commit().map_err(err)?;
    drop(conn);
    let _ = crate::ledger::flush(store);
    Ok((next, true))
}

/// After this hub's own key changed (L5.18): the old key's row stops being trusted here, and this
/// hub's live leases, signed with the old key, are let go. Returns how many were let go.
pub(crate) fn retire_own_key(store: &Store, old_key: &str) -> Result<usize, String> {
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let device = me(&tx)?;
    tx.execute(
        "UPDATE lease_keys SET removed = 1 WHERE key = ?1 AND device = ?2",
        params![old_key, device],
    )
    .map_err(err)?;
    let at = now();
    let mine: Vec<(String, String, String)> = {
        let mut stmt = tx
            .prepare(
                "SELECT id, repo, session FROM leases
                 WHERE device = ?1 AND state IN ('held', 'contested')",
            )
            .map_err(err)?;
        stmt.query_map([&device], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?
    };
    for (id, repo, session) in &mine {
        end_row(&tx, id, LeaseState::Released, at)?;
        note(
            &tx,
            at,
            repo,
            "lease-released",
            Some(session),
            format!("{id} was let go: this machine's key changed"),
        )?;
    }
    note(
        &tx,
        at,
        "",
        "device-key-rotated",
        None,
        format!("this machine's key changed; {old_key} is no longer used"),
    )?;
    tx.commit().map_err(err)?;
    drop(conn);
    let _ = crate::ledger::flush(store);
    Ok(mine.len())
}

// ---- The same calls at a given reading of the steady clock (tests use these).

pub(crate) fn grant_at(
    store: &Store,
    session: &str,
    target: &LeaseTarget,
    mode: LeaseMode,
    duration_s: u64,
    t: Tick,
) -> Result<LeaseGranted, String> {
    target.check()?;
    if !(1..=MAX_DURATION_S).contains(&duration_s) {
        return Err(format!(
            "a lease lasts 1 to {MAX_DURATION_S} seconds, not {duration_s}"
        ));
    }
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let at = now();
    let device = me(&tx)?;
    let (key_id, key) = my_key(store, &tx)?;
    let s = session_row(&tx, session)?.ok_or_else(|| format!("{session}: no such session"))?;
    if !s.live(at) {
        return Err(format!("{session} isn't live; begin it again"));
    }
    let mut logged = sweep(&tx, &device, t, at)?;
    let tkey = target.key();
    let live = live_rows(&tx)?;
    let conflicts: Vec<LeaseView> = live
        .iter()
        .filter(|r| r.repo == s.repo && r.lease.holder.session != session)
        .filter(|r| r.lease.target.overlaps(target) && r.lease.mode.clashes(mode))
        .map(|r| r.view(&device, t))
        .collect();
    if !conflicts.is_empty() {
        tx.commit().map_err(err)?;
        drop(conn);
        if logged {
            let _ = crate::ledger::flush(store);
        }
        return Ok(LeaseGranted {
            lease: None,
            conflicts,
        });
    }
    for r in live
        .iter()
        .filter(|r| r.lease.holder.session == session && r.target == tkey)
    {
        end_row(&tx, &r.lease.id, LeaseState::Released, at)?;
        note(
            &tx,
            at,
            &r.repo,
            "lease-released",
            Some(session),
            format!("{} was replaced by a new grant", r.lease.id),
        )?;
    }
    let n = top_grant(&tx, &tkey)? + 1;
    let mut lease = Lease {
        id: new_id()?,
        holder: LeaseHolder {
            session: session.to_owned(),
            device: device.clone(),
            surface: s.surface.clone(),
        },
        target: target.clone(),
        mode,
        duration_s,
        grant: n,
        epoch: read_epoch(&tx)?,
        issued: Some(crate::ledger::iso(at)),
        state: None,
        signature: LeaseSignature {
            alg: "ed25519".to_owned(),
            key: key_id,
            sig: String::new(),
        },
    };
    lease.signature.sig = sign(&key, &lease)?;
    insert(&tx, &lease, &s.repo, LeaseState::Held, t)?;
    note(
        &tx,
        at,
        &s.repo,
        "lease",
        Some(session),
        format!(
            "{session} leased {} ({}, {} s, grant {n}) as {}",
            target.words(),
            mode_word(mode),
            duration_s,
            lease.id
        ),
    )?;
    logged = true;
    let row = row_by_id(&tx, &lease.id)?.ok_or("the new lease went missing")?;
    let view = row.view(&device, t);
    tx.commit().map_err(err)?;
    drop(conn);
    if logged {
        let _ = crate::ledger::flush(store);
    }
    Ok(LeaseGranted {
        lease: Some(view),
        conflicts: Vec::new(),
    })
}

pub(crate) fn renew_at(store: &Store, id: &str, t: Tick) -> Result<LeaseGranted, String> {
    let conn = store.open()?;
    let row = row_by_id(&conn, id)?.ok_or_else(|| format!("{id}: no such lease"))?;
    drop(conn);
    if !matches!(row.state, LeaseState::Held | LeaseState::Contested) {
        return Err(format!("{id} has ended; take a new lease"));
    }
    grant_at(
        store,
        &row.lease.holder.session,
        &row.lease.target,
        row.lease.mode,
        row.lease.duration_s,
        t,
    )
}

pub(crate) fn release_at(store: &Store, id: &str, t: Tick) -> Result<bool, String> {
    change(store, t, |tx, _, at| {
        let Some(r) = row_by_id(tx, id)? else {
            return Ok((false, false));
        };
        if !matches!(r.state, LeaseState::Held | LeaseState::Contested) {
            return Ok((false, false));
        }
        end_row(tx, id, LeaseState::Released, at)?;
        note(
            tx,
            at,
            &r.repo,
            "lease-released",
            Some(&r.lease.holder.session),
            format!("{} released {id}", r.lease.holder.session),
        )?;
        Ok((true, true))
    })
}

pub(crate) fn release_session_at(store: &Store, session: &str, t: Tick) -> Result<usize, String> {
    change(store, t, |tx, device, at| {
        let mine: Vec<Row> = live_rows(tx)?
            .into_iter()
            .filter(|r| r.lease.holder.session == session && r.lease.holder.device == device)
            .collect();
        for r in &mine {
            end_row(tx, &r.lease.id, LeaseState::Released, at)?;
            note(
                tx,
                at,
                &r.repo,
                "lease-released",
                Some(session),
                format!("{session} released {}", r.lease.id),
            )?;
        }
        Ok((mine.len(), !mine.is_empty()))
    })
}

pub(crate) fn list_at(store: &Store, t: Tick) -> Result<Vec<LeaseView>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    change(store, t, |tx, device, _| {
        let mut stmt = tx
            .prepare(&format!(
                "SELECT {COLS} FROM leases
                 ORDER BY state NOT IN ('held', 'contested'), rowid"
            ))
            .map_err(err)?;
        let rows = stmt
            .query_map([], Row::from_sql)
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        let views = rows
            .into_iter()
            .map(|r| r.map(|r| r.view(device, t)))
            .collect::<Result<Vec<_>, String>>()?;
        Ok((views, false))
    })
}

pub(crate) fn holds_at(store: &Store, id: &str, t: Tick) -> Result<bool, String> {
    let views = list_at(store, t)?;
    let held = views
        .iter()
        .any(|v| v.lease.id == id && v.local && v.holder_left_s > 0 && live(v.state));
    // A lease offered in a handoff (L5.7) is kept for the next session; its holder has let it go.
    Ok(held && !crate::handoff::in_open_handoff(&store.open()?, id)?)
}

pub(crate) fn receive_at(
    store: &Store,
    lease: &Lease,
    repo: &str,
    t: Tick,
) -> Result<Received, String> {
    change(store, t, |tx, device, at| {
        let refused = |why: Refused| -> Result<(Received, bool), String> {
            note(
                tx,
                at,
                repo,
                "lease-refused",
                Some(&lease.holder.session),
                format!(
                    "a lease {} from {} was refused: {}",
                    lease.id,
                    lease.holder.device,
                    why.words()
                ),
            )?;
            Ok((Received::Refused(why), true))
        };
        if let Err(e) = shape(lease) {
            return refused(Refused::Invalid(e));
        }
        if lease.holder.device == device {
            return refused(Refused::OwnDevice);
        }
        let key: Option<(String, String, bool, String)> = tx
            .query_row(
                "SELECT device, public, removed, scope FROM lease_keys WHERE key = ?1",
                [&lease.signature.key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0, r.get(3)?)),
            )
            .optional()
            .map_err(err)?;
        let Some((key_device, public, removed, scope)) = key else {
            return refused(Refused::UnknownKey);
        };
        if key_device != lease.holder.device {
            return refused(Refused::WrongDevice);
        }
        if removed {
            return refused(Refused::RemovedDevice);
        }
        if scope != crate::roster::Scope::Full.word() {
            return refused(Refused::Scope);
        }
        if !verify(&public, lease)? {
            return refused(Refused::BadSignature);
        }
        let current = read_epoch(tx)?;
        if lease.epoch != current {
            return refused(Refused::Epoch {
                lease: lease.epoch,
                current,
            });
        }
        if let Some(r) = row_by_id(tx, &lease.id)? {
            let same = r.lease.clone().unsigned_state() == lease.clone().unsigned_state();
            if same && live(r.state) {
                return Ok((Received::Again, false));
            }
            return refused(Refused::Replayed);
        }
        let seen: bool = tx
            .query_row(
                "SELECT 1 FROM lease_seen WHERE id = ?1",
                [&lease.id],
                |_| Ok(()),
            )
            .optional()
            .map_err(err)?
            .is_some();
        if seen {
            return refused(Refused::Replayed);
        }
        let tkey = lease.target.key();
        let top = top_grant(tx, &tkey)?;
        if lease.grant < top {
            return refused(Refused::Stale { current: top });
        }
        let clashing: Vec<Row> = live_rows(tx)?
            .into_iter()
            .filter(|r| r.repo == repo && r.lease.holder.session != lease.holder.session)
            .filter(|r| r.lease.target.overlaps(&lease.target) && r.lease.mode.clashes(lease.mode))
            .collect();
        let mut incoming = lease.clone();
        incoming.state = None;
        let state = if clashing.is_empty() {
            LeaseState::Held
        } else {
            LeaseState::Contested
        };
        insert(tx, &incoming, repo, state, t)?;
        note(
            tx,
            at,
            repo,
            "lease",
            Some(&lease.holder.session),
            format!(
                "{} on {} leased {} ({}, {} s, grant {}) as {}",
                lease.holder.session,
                lease.holder.device,
                lease.target.words(),
                mode_word(lease.mode),
                lease.duration_s,
                lease.grant,
                lease.id
            ),
        )?;
        for r in &clashing {
            tx.execute(
                "UPDATE leases SET state = 'contested' WHERE id = ?1",
                [&r.lease.id],
            )
            .map_err(err)?;
            note(
                tx,
                at,
                repo,
                "lease-contested",
                Some(&r.lease.holder.session),
                format!(
                    "{} and {} both hold {}: granted while cut off from each other",
                    r.lease.id,
                    lease.id,
                    lease.target.words()
                ),
            )?;
        }
        Ok((
            Received::Accepted {
                contested: clashing.iter().map(|r| r.lease.id.clone()).collect(),
            },
            true,
        ))
    })
}

pub(crate) fn fence_at(store: &Store, message: &str, t: Tick) -> Result<Vec<Fence>, String> {
    let wanted: Vec<(String, u64)> = message
        .lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            if !k.trim().eq_ignore_ascii_case(TRAILER) {
                return None;
            }
            let mut words = v.split_whitespace();
            let id = words.next()?.to_owned();
            let grant = words.next()?.strip_prefix("grant=")?.parse().ok()?;
            Some((id, grant))
        })
        .collect();
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let views = list_at(store, t)?;
    let conn = store.open()?;
    let mut out = Vec::new();
    for (id, grant) in wanted {
        let Some(v) = views.iter().find(|v| v.lease.id == id) else {
            out.push(Fence {
                what: format!("{id} isn't a lease this machine knows"),
                lease: id,
                grant,
                verdict: "unknown".to_owned(),
            });
            continue;
        };
        let top = top_grant(&conn, &v.lease.target.key())?;
        let (verdict, what) = if grant != v.lease.grant {
            (
                "stale",
                format!("{id} is grant {}, not {grant}", v.lease.grant),
            )
        } else if top > grant {
            (
                "stale",
                format!(
                    "grant {top} on {} is newer than {grant}",
                    v.lease.target.words()
                ),
            )
        } else if !live(v.state) || v.holder_left_s == 0 {
            ("stale", format!("{id} ended before this commit"))
        } else if v.state == LeaseState::Contested {
            (
                "contested",
                format!(
                    "{id} is contested; git's merge decides {}",
                    v.lease.target.words()
                ),
            )
        } else {
            ("current", format!("{id} is held, grant {grant}"))
        };
        out.push(Fence {
            lease: id,
            grant,
            verdict: verdict.to_owned(),
            what,
        });
    }
    Ok(out)
}

// ---- Passing a lease on in a handoff (L5.7), inside the handoff's own transaction.

/// A live lease held on this machine by `session`, as it stands at `t`, after ending what has run
/// out. Refuses one it doesn't hold.
pub(crate) fn held_in(
    tx: &Transaction,
    id: &str,
    session: &str,
    t: Tick,
) -> Result<LeaseView, String> {
    let device = me(tx)?;
    let r = row_by_id(tx, id)?.ok_or_else(|| format!("{id}: no such lease"))?;
    if r.lease.holder.device != device || r.lease.holder.session != session {
        return Err(format!("{id} isn't held by {session} on this machine"));
    }
    let v = r.view(&device, t);
    if !live(v.state) || v.holder_left_s == 0 {
        return Err(format!("{id} has ended or is about to; take a new lease"));
    }
    Ok(v)
}

/// Ends what has run out, in the caller's transaction. Returns whether it logged.
pub(crate) fn sweep_in(tx: &Transaction, t: Tick, at: u64) -> Result<bool, String> {
    let device = me(tx)?;
    sweep(tx, &device, t, at)
}

/// Releases a lease its holder lets go in a handoff.
pub(crate) fn let_go_in(tx: &Transaction, id: &str, why: &str, at: u64) -> Result<(), String> {
    let r = row_by_id(tx, id)?.ok_or_else(|| format!("{id}: no such lease"))?;
    end_row(tx, id, LeaseState::Released, at)?;
    note(
        tx,
        at,
        &r.repo,
        "lease-released",
        Some(&r.lease.holder.session),
        format!("{} let go of {id}: {why}", r.lease.holder.session),
    )
}

/// Passes a live lease to `to`, a live session on this machine, in one step with no gap: the old
/// grant is released and a new one is made for `to` on the same target, with the same mode and
/// duration. The new grant takes the next number, so a late commit carrying the old holder's
/// trailer is caught as stale by [`fence`]; it is signed by this machine's key like any grant, and
/// counted from now. A contested lease stays contested. Returns `None` when the lease ran out
/// before it could be passed (it is never revived).
pub(crate) fn pass_in(
    store: &Store,
    tx: &Transaction,
    id: &str,
    to: &str,
    t: Tick,
    at: u64,
) -> Result<Option<LeaseView>, String> {
    let device = me(tx)?;
    let Some(old) = row_by_id(tx, id)? else {
        return Ok(None);
    };
    if !live(old.state) || old.lease.holder.device != device {
        return Ok(None);
    }
    let s = session_row(tx, to)?.ok_or_else(|| format!("{to}: no such session"))?;
    if !s.live(at) {
        return Err(format!("{to} isn't live; begin it again"));
    }
    if s.repo != old.repo {
        return Err(format!("{to} works in another repository than {id}"));
    }
    let (key_id, key) = my_key(store, tx)?;
    let tkey = old.lease.target.key();
    end_row(tx, id, LeaseState::Released, at)?;
    let n = top_grant(tx, &tkey)? + 1;
    let mut lease = Lease {
        id: new_id()?,
        holder: LeaseHolder {
            session: to.to_owned(),
            device: device.clone(),
            surface: s.surface.clone(),
        },
        target: old.lease.target.clone(),
        mode: old.lease.mode,
        duration_s: old.lease.duration_s,
        grant: n,
        epoch: read_epoch(tx)?,
        issued: Some(crate::ledger::iso(at)),
        state: None,
        signature: LeaseSignature {
            alg: "ed25519".to_owned(),
            key: key_id,
            sig: String::new(),
        },
    };
    lease.signature.sig = sign(&key, &lease)?;
    let state = if old.state == LeaseState::Contested {
        LeaseState::Contested
    } else {
        LeaseState::Held
    };
    insert(tx, &lease, &old.repo, state, t)?;
    note(
        tx,
        at,
        &old.repo,
        "lease-passed",
        Some(to),
        format!(
            "{} passed {} to {to} as {} (grant {n})",
            old.lease.holder.session,
            old.lease.target.words(),
            lease.id
        ),
    )?;
    let row = row_by_id(tx, &lease.id)?.ok_or("the passed lease went missing")?;
    Ok(Some(row.view(&device, t)))
}

// ---- Inside.

const COLS: &str = "id, target, grant_n, repo, state, mono_ms, boot_ms, holder_over, json";

struct Row {
    lease: Lease,
    target: String,
    repo: String,
    state: LeaseState,
    rx: Tick,
    holder_over: bool,
}

impl Row {
    fn from_sql(r: &rusqlite::Row) -> rusqlite::Result<Result<Row, String>> {
        let json: String = r.get(8)?;
        let state: String = r.get(4)?;
        Ok((|| {
            Ok(Row {
                lease: serde_json::from_str(&json).map_err(|e| format!("a lease: {e}"))?,
                target: r.get(1).map_err(err)?,
                repo: r.get(3).map_err(err)?,
                state: parse_state(&state)?,
                rx: Tick {
                    mono_ms: r.get::<_, i64>(5).map_err(err)? as u64,
                    boot_ms: r.get(6).map_err(err)?,
                },
                holder_over: r.get::<_, i64>(7).map_err(err)? != 0,
            })
        })())
    }

    fn elapsed(&self, t: Tick) -> u64 {
        t.since(self.rx).unwrap_or(0)
    }

    fn view(&self, device: &str, t: Tick) -> LeaseView {
        let e = self.elapsed(t);
        let d = self.lease.duration_s;
        let on = live(self.state);
        let left = |end: u64| {
            if on {
                end.saturating_sub(e).div_ceil(1000)
            } else {
                0
            }
        };
        let mut lease = self.lease.clone();
        lease.state = Some(self.state);
        LeaseView {
            lease,
            state: self.state,
            repo: self.repo.clone(),
            local: self.lease.holder.device == device,
            holder_left_s: if self.holder_over {
                0
            } else {
                left(holder_ms(d))
            },
            others_left_s: left(others_ms(d)),
        }
    }
}

impl Lease {
    /// The lease without the receiver's view, for comparing two copies.
    fn unsigned_state(mut self) -> Lease {
        self.state = None;
        self
    }
}

fn live(s: LeaseState) -> bool {
    matches!(s, LeaseState::Held | LeaseState::Contested)
}

fn parse_state(s: &str) -> Result<LeaseState, String> {
    serde_json::from_value(serde_json::Value::String(s.to_owned()))
        .map_err(|e| format!("a lease's state: {e}"))
}

fn state_word(s: LeaseState) -> &'static str {
    match s {
        LeaseState::Held => "held",
        LeaseState::Released => "released",
        LeaseState::Expired => "expired",
        LeaseState::Contested => "contested",
    }
}

fn mode_word(m: LeaseMode) -> &'static str {
    match m {
        LeaseMode::Exclusive => "exclusive",
        LeaseMode::Shared => "shared",
    }
}

/// Runs `f` in one write transaction after ending what has run out, then writes the ledger if
/// anything was logged. `f` returns its answer and whether it logged.
fn change<T>(
    store: &Store,
    t: Tick,
    f: impl FnOnce(&Transaction, &str, u64) -> Result<(T, bool), String>,
) -> Result<T, String> {
    let mut conn = store.open()?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let at = now();
    let device = me(&tx)?;
    let swept = sweep(&tx, &device, t, at)?;
    let (out, logged) = f(&tx, &device, at)?;
    tx.commit().map_err(err)?;
    drop(conn);
    if swept || logged {
        let _ = crate::ledger::flush(store);
    }
    Ok(out)
}

/// Ends what has run out, releases leases whose session here has ended, and tidies. Returns
/// whether it logged anything.
fn sweep(tx: &Transaction, device: &str, t: Tick, at: u64) -> Result<bool, String> {
    let mut logged = false;
    for r in live_rows(tx)? {
        let Some(e) = t.since(r.rx) else {
            // The time since receipt can't be known (a restart, or a wall clock stepped far):
            // the holder treats it as over, everyone else counts its whole duration again.
            tx.execute(
                "UPDATE leases SET mono_ms = ?2, boot_ms = ?3,
                   holder_over = holder_over OR ?4 WHERE id = ?1",
                params![
                    r.lease.id,
                    t.mono_ms as i64,
                    t.boot_ms,
                    r.lease.holder.device == device
                ],
            )
            .map_err(err)?;
            continue;
        };
        if e >= others_ms(r.lease.duration_s) {
            end_row(tx, &r.lease.id, LeaseState::Expired, at)?;
            note(
                tx,
                at,
                &r.repo,
                "lease-expired",
                Some(&r.lease.holder.session),
                format!(
                    "{} on {} ran out after {} s",
                    r.lease.id,
                    r.lease.target.words(),
                    r.lease.duration_s
                ),
            )?;
            logged = true;
            continue;
        }
        if r.lease.holder.device == device {
            let gone = session_row(tx, &r.lease.holder.session)?.is_none_or(|s| !s.live(at));
            // A lease offered in a handoff waits for the next session (L5.7); its time still runs.
            if gone && !crate::handoff::in_open_handoff(tx, &r.lease.id)? {
                end_row(tx, &r.lease.id, LeaseState::Released, at)?;
                note(
                    tx,
                    at,
                    &r.repo,
                    "lease-released",
                    Some(&r.lease.holder.session),
                    format!(
                        "{} was released: {} ended",
                        r.lease.id, r.lease.holder.session
                    ),
                )?;
                logged = true;
            }
        }
    }
    tx.execute(
        "DELETE FROM leases WHERE state NOT IN ('held', 'contested') AND ended_at < ?1",
        [at.saturating_sub(KEEP_ENDED_S) as i64],
    )
    .map_err(err)?;
    // A seen id below its target's top grant is refused as stale anyway.
    tx.execute(
        "DELETE FROM lease_seen WHERE grant_n <
           (SELECT g.grant_n FROM lease_grants g WHERE g.target = lease_seen.target)",
        [],
    )
    .map_err(err)?;
    Ok(logged)
}

fn live_rows(tx: &rusqlite::Connection) -> Result<Vec<Row>, String> {
    let mut stmt = tx
        .prepare(&format!(
            "SELECT {COLS} FROM leases WHERE state IN ('held', 'contested') ORDER BY rowid"
        ))
        .map_err(err)?;
    stmt.query_map([], Row::from_sql)
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?
        .into_iter()
        .collect()
}

fn row_by_id(tx: &rusqlite::Connection, id: &str) -> Result<Option<Row>, String> {
    tx.query_row(
        &format!("SELECT {COLS} FROM leases WHERE id = ?1"),
        [id],
        Row::from_sql,
    )
    .optional()
    .map_err(err)?
    .transpose()
}

fn insert(
    tx: &Transaction,
    lease: &Lease,
    repo: &str,
    state: LeaseState,
    t: Tick,
) -> Result<(), String> {
    let tkey = lease.target.key();
    let json = serde_json::to_string(lease).map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO leases (id, target, grant_n, session, device, repo, state, mono_ms, boot_ms,
                             json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            lease.id,
            tkey,
            lease.grant as i64,
            lease.holder.session,
            lease.holder.device,
            repo,
            state_word(state),
            t.mono_ms as i64,
            t.boot_ms,
            json
        ],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT OR IGNORE INTO lease_seen (id, target, grant_n) VALUES (?1, ?2, ?3)",
        params![lease.id, tkey, lease.grant as i64],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT INTO lease_grants (target, grant_n) VALUES (?1, ?2)
         ON CONFLICT (target) DO UPDATE SET grant_n = max(grant_n, ?2)",
        params![tkey, lease.grant as i64],
    )
    .map_err(err)?;
    Ok(())
}

fn end_row(tx: &Transaction, id: &str, state: LeaseState, at: u64) -> Result<(), String> {
    tx.execute(
        "UPDATE leases SET state = ?2, ended_at = ?3 WHERE id = ?1",
        params![id, state_word(state), at as i64],
    )
    .map_err(err)?;
    Ok(())
}

fn top_grant(tx: &rusqlite::Connection, target: &str) -> Result<u64, String> {
    Ok(tx
        .query_row(
            "SELECT grant_n FROM lease_grants WHERE target = ?1",
            [target],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or(0) as u64)
}

fn note(
    tx: &Transaction,
    at: u64,
    repo: &str,
    kind: &str,
    session: Option<&str>,
    what: String,
) -> Result<(), String> {
    tx.execute(
        "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![at as i64, repo, kind, session, what],
    )
    .map_err(err)?;
    Ok(())
}

fn session_row(tx: &rusqlite::Connection, id: &str) -> Result<Option<Session>, String> {
    let json: Option<String> = tx
        .query_row("SELECT json FROM sessions WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    json.map(|j| serde_json::from_str(&j).map_err(|e| format!("the hub's state: {e}")))
        .transpose()
}

fn me(conn: &rusqlite::Connection) -> Result<String, String> {
    conn.query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
        r.get(0)
    })
    .map_err(err)
}

fn read_epoch(conn: &rusqlite::Connection) -> Result<u64, String> {
    let v: String = conn
        .query_row("SELECT value FROM meta WHERE key = 'epoch'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    v.parse().map_err(|_| format!("the key epoch: {v}"))
}

/// This hub's device key and its id, trusted for its own device with the full scope. A row the
/// interim key left (`<device>-interim`, L5.4) is renamed to the device key's id: the key itself
/// is the same ([`crate::device_key`]).
fn my_key(store: &Store, tx: &Transaction) -> Result<(String, SigningKey), String> {
    let device = me(tx)?;
    let key = crate::device_key::load_or_make(store.dir())?;
    let id = crate::device_key::key_id(&device, key.verifying_key().as_bytes());
    let public = crate::device_key::public_b64(&key);
    tx.execute(
        "UPDATE lease_keys SET key = ?1 WHERE key = ?2 AND device = ?3 AND public = ?4
           AND NOT EXISTS (SELECT 1 FROM lease_keys WHERE key = ?1)",
        params![id, crate::device_key::interim_id(&device), device, public],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT OR IGNORE INTO lease_keys (key, device, public, removed, scope) VALUES (?1, ?2, ?3, 0, 'full')",
        params![id, device, public],
    )
    .map_err(err)?;
    Ok((id, key))
}

/// What a signature covers: a domain tag and every field but the signature and the state, in a
/// fixed order.
fn signed_bytes(lease: &Lease) -> Result<Vec<u8>, String> {
    #[derive(Serialize)]
    struct Signed<'a> {
        domain: &'a str,
        id: &'a str,
        holder: &'a LeaseHolder,
        target: &'a LeaseTarget,
        mode: LeaseMode,
        duration_s: u64,
        grant: u64,
        epoch: u64,
        issued: &'a Option<String>,
        alg: &'a str,
        key: &'a str,
    }
    serde_json::to_vec(&Signed {
        domain: DOMAIN,
        id: &lease.id,
        holder: &lease.holder,
        target: &lease.target,
        mode: lease.mode,
        duration_s: lease.duration_s,
        grant: lease.grant,
        epoch: lease.epoch,
        issued: &lease.issued,
        alg: &lease.signature.alg,
        key: &lease.signature.key,
    })
    .map_err(|e| e.to_string())
}

pub(crate) fn sign(key: &SigningKey, lease: &Lease) -> Result<String, String> {
    let sig = key.sign(&signed_bytes(lease)?);
    Ok(base64::engine::general_purpose::STANDARD.encode(sig.to_bytes()))
}

fn verify(public_b64: &str, lease: &Lease) -> Result<bool, String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let Ok(pk) = b64.decode(public_b64) else {
        return Ok(false);
    };
    let Ok(pk) = <[u8; 32]>::try_from(pk) else {
        return Ok(false);
    };
    let Ok(vk) = VerifyingKey::from_bytes(&pk) else {
        return Ok(false);
    };
    let Ok(sig) = b64.decode(&lease.signature.sig) else {
        return Ok(false);
    };
    let Ok(sig) = ed25519_dalek::Signature::from_slice(&sig) else {
        return Ok(false);
    };
    Ok(vk.verify_strict(&signed_bytes(lease)?, &sig).is_ok())
}

/// The schema's rules that the types don't already hold.
fn shape(lease: &Lease) -> Result<(), String> {
    let id_ok = lease.id.len() >= 2
        && lease.id.len() <= 64
        && lease
            .id
            .starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && lease
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !id_ok {
        return Err(format!("{}: not a lease id", lease.id));
    }
    lease.target.check()?;
    if !(1..=MAX_DURATION_S).contains(&lease.duration_s) {
        return Err(format!("duration {} s", lease.duration_s));
    }
    if lease.grant < 1 || lease.grant > i64::MAX as u64 {
        return Err(format!("grant {}", lease.grant));
    }
    if lease.signature.alg != "ed25519" {
        return Err(format!("{}: only ed25519 signatures", lease.signature.alg));
    }
    let h = &lease.holder;
    if h.session.is_empty() || h.device.is_empty() || h.surface.is_empty() {
        return Err("a holder names its session, device and surface".to_owned());
    }
    Ok(())
}

/// `lease-` and 16 hex digits, at random.
fn new_id() -> Result<String, String> {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).map_err(|e| format!("a lease id: {e}"))?;
    Ok(format!(
        "lease-{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    ))
}
