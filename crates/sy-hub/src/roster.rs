//! The device roster (Stage L item L5.13; plan 18 §6.5 "Sign-in: the phone is a paired device";
//! security review LS13, LS14): which keys this hub trusts, for which device, and what each may do.
//!
//! - **Scopes.** A desktop's key is `full`: it holds leases, sends its event stream and vouches for
//!   new devices. A phone's key is `phone`: it may see sessions and approve, nothing else
//!   ([`Scope::allows`]). [`crate::lease::receive`] and [`crate::stream::accept`] refuse a phone's
//!   key, and the transport never treats a phone as a hub. No device is ever given another
//!   device's private key: an entry holds public keys only.
//! - **Entries.** A device joins through an [`Entry`]: its id, name, scope and public keys, signed
//!   by the desktop that paired it ([`issue`]). Only a full key may sign one.
//! - **Every device is told** (§6.5): the pairing desktop records each entry as a [`Note`], and
//!   the transport carries its notes to every other desktop ([`notes_to_send`], [`apply`]). Each
//!   one then shows the join with a 24-hour undo ([`joins`]).
//! - **Undo** ([`undo`]) within 24 hours removes the device on this hub: its key stops being
//!   trusted and the key epoch goes up by one, so its leases are refused by epoch (X15b). A signed
//!   [`Removal`] tells the other desktops, which do the same. At any time, removal from the Devices
//!   screen does the same and more ([`crate::removal`], L5.18).
//! - **Keys, not devices, are removed.** A removal names the keys it removes. A removed key is
//!   never trusted again; the device can come back only by pairing again with a new key
//!   ([`crate::device_key`] makes one), and a late removal note for the old key leaves the new one
//!   alone.
//! - **Signatures** cover a JSON array in a fixed order with a domain tag, so the phone's web app
//!   can check them byte for byte.

use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::device_key::DeviceKey;
use crate::registry::now;
use crate::store::{Store, err};

/// What an entry's signature covers starts with this.
const ENTRY_DOMAIN: &str = "sy-roster-v1";
/// What a removal's signature covers starts with this.
const REMOVAL_DOMAIN: &str = "sy-roster-removal-v1";
/// The format's version.
pub const VERSION: u32 = 1;
/// How long a join can be undone, in seconds.
pub const UNDO_S: u64 = 24 * 60 * 60;
/// How long this hub keeps sending a note it issued, in seconds.
pub const NOTE_KEEP_S: u64 = 7 * 24 * 60 * 60;
/// The longest device name, in characters.
pub const NAME_MAX: usize = 64;

/// What a key may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "DeviceScope")]
pub enum Scope {
    /// A desktop: everything a device can do.
    Full,
    /// A phone: see live sessions, approve or decline.
    Phone,
}

/// One thing a key may or may not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ability {
    SeeSessions,
    Approve,
    HoldLeases,
    SendStream,
    AddDevices,
    ReadFiles,
}

impl Scope {
    pub fn word(self) -> &'static str {
        match self {
            Scope::Full => "full",
            Scope::Phone => "phone",
        }
    }

    pub fn parse(s: &str) -> Option<Scope> {
        [Scope::Full, Scope::Phone]
            .into_iter()
            .find(|x| x.word() == s)
    }

    /// Whether a key of this scope may do `a`.
    pub fn allows(self, a: Ability) -> bool {
        match self {
            Scope::Full => true,
            Scope::Phone => matches!(a, Ability::SeeSessions | Ability::Approve),
        }
    }
}

/// A device in the roster, signed by the desktop that added it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub v: u32,
    /// The device's id.
    pub device: String,
    /// What a person calls it ("iPhone", "Windows PC").
    pub name: String,
    pub scope: Scope,
    /// The key's id ([`crate::device_key::key_id`]).
    pub key: String,
    /// Its ed25519 public key, base64.
    pub sign: String,
    /// A phone's X25519 public key, base64, for sealing to it. A desktop's comes from `sign`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The device that added it, and that device's key id.
    pub by: String,
    pub by_key: String,
    /// When it was added, in seconds since 1970.
    pub at: u64,
    /// The signature by `by_key`, base64.
    pub sig: String,
}

impl Entry {
    /// The bytes the signature covers.
    pub fn signed_bytes(&self) -> Vec<u8> {
        serde_json::json!([
            ENTRY_DOMAIN,
            self.v,
            self.device,
            self.name,
            self.scope.word(),
            self.key,
            self.sign,
            self.link,
            self.by,
            self.by_key,
            self.at
        ])
        .to_string()
        .into_bytes()
    }
}

/// A device taken off the roster, signed by the desktop that took it off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Removal {
    pub v: u32,
    pub device: String,
    /// The key epoch on the remover after the removal.
    pub epoch: u64,
    pub by: String,
    pub by_key: String,
    pub at: u64,
    /// The key ids removed (L5.18). Empty means every key the device had.
    #[serde(default)]
    pub keys: Vec<String>,
    pub sig: String,
}

impl Removal {
    pub fn signed_bytes(&self) -> Vec<u8> {
        serde_json::json!([
            REMOVAL_DOMAIN,
            self.v,
            self.device,
            self.epoch,
            self.by,
            self.by_key,
            self.at,
            self.keys
        ])
        .to_string()
        .into_bytes()
    }
}

/// What desktops tell each other about the roster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Note {
    Join {
        entry: Entry,
    },
    Removed {
        removal: Removal,
    },
    /// A new recovery kit's fleet key, which retires the one before it (L5.15, [`crate::kit`]).
    Fleet {
        fleet: crate::kit::Fleet,
    },
}

impl Note {
    /// A note's id: the start of the SHA-256 of what it signs.
    pub fn id(&self) -> String {
        let b = match self {
            Note::Join { entry } => entry.signed_bytes(),
            Note::Removed { removal } => removal.signed_bytes(),
            Note::Fleet { fleet } => fleet.signed_bytes(),
        };
        crate::device_key::hex(&Sha256::digest(b)[..12])
    }
}

/// A join as each desktop shows it, with its undo window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "DeviceJoin")]
pub struct JoinView {
    pub device: String,
    pub name: String,
    pub scope: Scope,
    /// The device that added it.
    pub by: String,
    #[ts(type = "number")]
    pub at: u64,
    /// The undo ends at this time, in seconds since 1970.
    #[ts(type = "number")]
    pub undo_until: u64,
    /// `live`, `undone` (on this hub) or `removed` (told by another).
    pub state: String,
}

/// A device in the roster, for the screens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "RosterDevice")]
pub struct Device {
    pub device: String,
    pub name: Option<String>,
    pub scope: Scope,
    pub key: String,
    pub removed: bool,
    /// This machine.
    pub this: bool,
    /// When it was added, in seconds since 1970, from its signed entry (L5.18).
    #[ts(type = "number | null")]
    pub added_at: Option<u64>,
    /// The device that added it.
    pub added_by: Option<String>,
}

/// Makes a signed entry for a new device. Only this hub's own full key signs one.
#[allow(clippy::too_many_arguments)]
pub fn issue(
    store: &Store,
    key: &DeviceKey,
    device: &str,
    name: &str,
    scope: Scope,
    sign: &[u8; 32],
    link: Option<&[u8; 32]>,
    at: u64,
) -> Result<Entry, String> {
    let me = store.device()?;
    if !own_scope(store, key.id())?.allows(Ability::AddDevices) {
        return Err("this machine's key may not add devices".to_owned());
    }
    check_name(name)?;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut e = Entry {
        v: VERSION,
        device: device.to_owned(),
        name: name.to_owned(),
        scope,
        key: crate::device_key::key_id(device, sign),
        sign: b64.encode(sign),
        link: link.map(|l| b64.encode(l)),
        by: me,
        by_key: key.id().to_owned(),
        at,
        sig: String::new(),
    };
    e.sig = key.sign_b64(&e.signed_bytes());
    Ok(e)
}

fn check_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty()
        || name.chars().count() > NAME_MAX
        || name.chars().any(char::is_control)
    {
        return Err("a device name is 1 to 64 plain characters".to_owned());
    }
    Ok(())
}

fn own_scope(store: &Store, key: &str) -> Result<Scope, String> {
    let conn = store.open()?;
    let s: Option<String> = conn
        .query_row(
            "SELECT scope FROM lease_keys WHERE key = ?1 AND removed = 0",
            [key],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    s.and_then(|s| Scope::parse(&s))
        .ok_or_else(|| format!("{key}: not a trusted key"))
}

/// The scope of a trusted key; none when the key isn't trusted or was removed.
pub fn scope_of(store: &Store, key: &str) -> Result<Option<Scope>, String> {
    let conn = store.open()?;
    let s: Option<String> = conn
        .query_row(
            "SELECT scope FROM lease_keys WHERE key = ?1 AND removed = 0",
            [key],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    Ok(s.and_then(|s| Scope::parse(&s)))
}

/// Whether a trusted key may do `a`. For the phone's requests (L5.14): see sessions, approve.
pub fn allows(store: &Store, key: &str, a: Ability) -> Result<bool, String> {
    Ok(scope_of(store, key)?.is_some_and(|s| s.allows(a)))
}

/// Checks an entry's signature against the key that signed it, which this hub must trust with the
/// full scope for the device it names.
pub fn verify_entry(store: &Store, e: &Entry) -> Result<(), String> {
    if e.v != VERSION {
        return Err(format!("roster version {} isn't known here", e.v));
    }
    check_name(&e.name)?;
    let sign = key_bytes(&e.sign)?;
    if crate::device_key::key_id(&e.device, &sign) != e.key {
        return Err(format!("{}: the key id doesn't match its key", e.device));
    }
    if let Some(l) = &e.link {
        key_bytes(l)?;
    }
    let public = voucher(store, &e.by, &e.by_key)?;
    check_sig(&public, &e.signed_bytes(), &e.sig)
}

/// The public key of a full, trusted key that belongs to `device`.
fn voucher(store: &Store, device: &str, key: &str) -> Result<String, String> {
    let conn = store.open()?;
    let row: Option<(String, String, i64, String)> = conn
        .query_row(
            "SELECT device, public, removed, scope FROM lease_keys WHERE key = ?1",
            [key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(err)?;
    match row {
        Some((d, public, 0, scope)) if d == device && scope == Scope::Full.word() => Ok(public),
        Some(_) => Err(format!("{key}: may not vouch for a device")),
        // The live recovery kit's fleet key vouches for a device restored from it (L5.15).
        None => crate::kit::voucher(store, device, key)?
            .ok_or_else(|| format!("{key}: this key isn't trusted")),
    }
}

/// The public key of a trusted, unremoved key that belongs to `device`.
pub fn public_of(store: &Store, device: &str, key: &str) -> Result<Option<String>, String> {
    let conn = store.open()?;
    conn.query_row(
        "SELECT public FROM lease_keys WHERE key = ?1 AND device = ?2 AND removed = 0",
        [key, device],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Keeps the signed entry for one of this hub's own keys (a desktop restored from the recovery
/// kit keeps the fleet key's entry for itself, L5.15).
pub(crate) fn keep_entry(store: &Store, e: &Entry) -> Result<(), String> {
    let conn = store.open()?;
    conn.execute(
        "UPDATE lease_keys SET entry = ?1 WHERE key = ?2 AND device = ?3",
        params![
            serde_json::to_string(e).map_err(|x| x.to_string())?,
            e.key,
            e.device
        ],
    )
    .map_err(err)?;
    Ok(())
}

/// Checks an ed25519 signature (base64) by a public key (base64).
pub fn check_sig(public_b64: &str, bytes: &[u8], sig_b64: &str) -> Result<(), String> {
    let vk = VerifyingKey::from_bytes(&key_bytes(public_b64)?).map_err(|e| e.to_string())?;
    let sig = base64::engine::general_purpose::STANDARD
        .decode(sig_b64)
        .ok()
        .and_then(|b| Signature::from_slice(&b).ok())
        .ok_or("a signature is malformed")?;
    vk.verify_strict(bytes, &sig)
        .map_err(|_| "a signature doesn't match".to_owned())
}

/// A 32-byte key from base64.
pub fn key_bytes(b64: &str) -> Result<[u8; 32], String> {
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .ok_or_else(|| "a public key is 32 bytes, base64".to_owned())
}

/// Puts a checked entry in the roster: its key is trusted with its scope from now on. With
/// `alert`, the join is listed with its 24-hour undo. Returns false when it was there already.
pub(crate) fn admit(store: &Store, e: &Entry, alert: bool) -> Result<bool, String> {
    let me = store.device()?;
    if e.device == me {
        return Ok(false);
    }
    let mut conn = store.open()?;
    let tx = conn.transaction().map_err(err)?;
    let known: Vec<(String, i64)> = {
        let mut stmt = tx
            .prepare("SELECT key, removed FROM lease_keys WHERE device = ?1")
            .map_err(err)?;
        stmt.query_map([&e.device], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?
    };
    // A removed key stays removed. The device may come back with a new key, paired again (L5.18).
    if known
        .iter()
        .any(|(k, removed)| *k == e.key && *removed != 0)
    {
        return Err(format!(
            "{}: this key was removed; pair the device again and it makes a new key",
            e.device
        ));
    }
    if known.iter().any(|(k, _)| *k == e.key) {
        return Ok(false);
    }
    if known.iter().any(|(_, removed)| *removed == 0) {
        return Err(format!(
            "{}: this device already has another key; a key never changes silently",
            e.device
        ));
    }
    tx.execute(
        "INSERT INTO lease_keys (key, device, public, removed, scope, name, link, entry)
         VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?7)",
        params![
            e.key,
            e.device,
            e.sign,
            e.scope.word(),
            e.name,
            e.link,
            serde_json::to_string(e).map_err(|x| x.to_string())?
        ],
    )
    .map_err(err)?;
    if alert {
        let view = JoinView {
            device: e.device.clone(),
            name: e.name.clone(),
            scope: e.scope,
            by: e.by.clone(),
            at: e.at,
            undo_until: e.at + UNDO_S,
            state: "live".to_owned(),
        };
        tx.execute(
            "INSERT OR REPLACE INTO joins (device, key, at, undo_until, state, json)
             VALUES (?1, ?2, ?3, ?4, 'live', ?5)",
            params![
                e.device,
                e.key,
                e.at as i64,
                view.undo_until as i64,
                serde_json::to_string(&view).map_err(|x| x.to_string())?
            ],
        )
        .map_err(err)?;
        tx.execute(
            "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, '', 'device-joined', NULL, ?2)",
            params![
                now() as i64,
                if e.by.starts_with(crate::kit::FLEET_PREFIX) {
                    format!(
                        "{} ({}) was restored from the recovery kit; it can be undone for 24 hours",
                        e.device,
                        e.scope.word()
                    )
                } else {
                    format!(
                        "{} ({}) joined, added by {}; it can be undone for 24 hours",
                        e.device,
                        e.scope.word(),
                        e.by
                    )
                }
            ],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)?;
    drop(conn);
    if known.iter().any(|(_, removed)| *removed != 0) {
        crate::removal::clear_pending(store, &e.device)?;
    }
    let _ = crate::ledger::flush(store);
    Ok(true)
}

/// Keeps a note this hub issued, to send to every other desktop.
pub(crate) fn record(store: &Store, n: &Note) -> Result<(), String> {
    let conn = store.open()?;
    conn.execute(
        "INSERT OR IGNORE INTO roster_notes (id, at, json) VALUES (?1, ?2, ?3)",
        params![
            n.id(),
            now() as i64,
            serde_json::to_string(n).map_err(|e| e.to_string())?
        ],
    )
    .map_err(err)?;
    conn.execute(
        "INSERT OR IGNORE INTO roster_seen (id, at) VALUES (?1, ?2)",
        params![n.id(), now() as i64],
    )
    .map_err(err)?;
    Ok(())
}

/// The notes this hub issued in the last week: every frame carries them, and the receivers keep
/// the ones they haven't seen.
pub fn notes_to_send(store: &Store) -> Result<Vec<Note>, String> {
    let conn = store.open()?;
    let since = now().saturating_sub(NOTE_KEEP_S) as i64;
    let mut stmt = conn
        // In the order they were issued: a removal before a later join of the same device with a new
        // key (L5.18), even within one second.
        .prepare("SELECT json FROM roster_notes WHERE at >= ?1 ORDER BY rowid")
        .map_err(err)?;
    let rows = stmt
        .query_map([since], |r| r.get::<_, String>(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.iter()
        .map(|j| serde_json::from_str(j).map_err(|e| format!("a roster note: {e}")))
        .collect()
}

/// What [`apply`] did with a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// Seen before; nothing changed.
    Known,
    /// A device joined; it is listed with its undo.
    Joined(String),
    /// A device was removed here too; the key epoch is now this.
    Removed(String, u64),
    /// A new recovery kit's fleet key is live here; the old one, if any, is retired.
    Fleet(String),
}

/// Applies a note from another desktop, after the frame that carried it was opened. Refused when
/// its signer isn't a full key this hub trusts for the device it names.
pub fn apply(store: &Store, n: &Note) -> Result<Applied, String> {
    let id = n.id();
    {
        let conn = store.open()?;
        let seen: Option<i64> = conn
            .query_row("SELECT 1 FROM roster_seen WHERE id = ?1", [&id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(err)?;
        if seen.is_some() {
            return Ok(Applied::Known);
        }
    }
    let out = match n {
        Note::Join { entry } => {
            verify_entry(store, entry)?;
            if admit(store, entry, true)? {
                Applied::Joined(entry.device.clone())
            } else {
                Applied::Known
            }
        }
        Note::Removed { removal } => {
            if removal.v != VERSION {
                return Err(format!("roster version {} isn't known here", removal.v));
            }
            let public = voucher(store, &removal.by, &removal.by_key)?;
            check_sig(&public, &removal.signed_bytes(), &removal.sig)?;
            if removal.device == store.device()? {
                let mine = crate::lease::device_key(store)?.0;
                if removal.keys.is_empty() || removal.keys.contains(&mine) {
                    return Err(
                        "a note removes this machine; it stays until removed here".to_owned()
                    );
                }
                // It names a key this machine had before it was paired again: nothing to do.
                Applied::Known
            } else {
                let epoch =
                    remove_here(store, &removal.device, &removal.keys, Some(removal.epoch))?;
                // The desktop that holds the recovery kit stops vouching for it (L5.18).
                if crate::kit::current(store)?.is_some() {
                    crate::kit::revouch(store, &DeviceKey::load(store)?, now())?;
                }
                Applied::Removed(removal.device.clone(), epoch)
            }
        }
        Note::Fleet { fleet } => {
            crate::kit::apply_fleet(store, fleet)?;
            Applied::Fleet(fleet.device.clone())
        }
    };
    let conn = store.open()?;
    conn.execute(
        "INSERT OR IGNORE INTO roster_seen (id, at) VALUES (?1, ?2)",
        params![id, now() as i64],
    )
    .map_err(err)?;
    Ok(out)
}

/// Removes a device's keys on this hub (all of them when `keys` is empty): they stop being
/// trusted, the epoch goes up (and to at least `at_least`), its leases are dropped, and its join is
/// marked. Its sync cursors and read view are forgotten. Returns the epoch now.
pub(crate) fn remove_here(
    store: &Store,
    device: &str,
    keys: &[String],
    at_least: Option<u64>,
) -> Result<u64, String> {
    let (mut epoch, changed) = crate::lease::remove_keys(store, device, keys)?;
    if let Some(n) = at_least {
        epoch = crate::lease::raise_epoch(store, n)?;
    }
    if changed {
        crate::transport::forget(store, device)?;
    }
    let conn = store.open()?;
    let all = keys.is_empty();
    let joined: Option<String> = conn
        .query_row("SELECT key FROM joins WHERE device = ?1", [device], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    if joined.is_some_and(|k| all || keys.contains(&k)) {
        conn.execute(
            "UPDATE joins SET state = CASE WHEN state = 'live' THEN 'removed' ELSE state END,
               json = json_set(json, '$.state', CASE WHEN state = 'live' THEN 'removed' ELSE state END)
             WHERE device = ?1",
            [device],
        )
        .map_err(err)?;
    }
    Ok(epoch)
}

/// The key ids of a device this hub still trusts.
pub fn live_keys(store: &Store, device: &str) -> Result<Vec<String>, String> {
    let conn = store.open()?;
    let mut stmt = conn
        .prepare("SELECT key FROM lease_keys WHERE device = ?1 AND removed = 0 ORDER BY rowid")
        .map_err(err)?;
    stmt.query_map([device], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)
}

/// Whether this key was removed here: it is never trusted again.
pub fn key_removed(store: &Store, key: &str) -> Result<bool, String> {
    let conn = store.open()?;
    let r: Option<i64> = conn
        .query_row(
            "SELECT removed FROM lease_keys WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    Ok(r.is_some_and(|r| r != 0))
}

/// A removal note for `keys` of `device`, signed by this hub's key, kept to send to every other
/// desktop.
pub(crate) fn issue_removal(
    store: &Store,
    key: &DeviceKey,
    device: &str,
    keys: Vec<String>,
    epoch: u64,
    at: u64,
) -> Result<Removal, String> {
    let mut r = Removal {
        v: VERSION,
        device: device.to_owned(),
        epoch,
        by: store.device()?,
        by_key: key.id().to_owned(),
        at,
        keys,
        sig: String::new(),
    };
    r.sig = key.sign_b64(&r.signed_bytes());
    record(store, &Note::Removed { removal: r.clone() })?;
    Ok(r)
}

/// The joins this hub knows of, newest first, with their undo windows.
pub fn joins(store: &Store) -> Result<Vec<JoinView>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    let conn = store.open()?;
    let mut stmt = conn
        .prepare("SELECT json FROM joins ORDER BY at DESC, device")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.iter()
        .map(|j| serde_json::from_str(j).map_err(|e| format!("a join: {e}")))
        .collect()
}

/// Undoes a join within its 24 hours: the device is removed here, the key epoch goes up, and every
/// other desktop is told. Returns the new epoch. `at` is the wall clock, in seconds since 1970.
pub fn undo(store: &Store, key: &DeviceKey, device: &str, at: u64) -> Result<u64, String> {
    let row: Option<(i64, String)> = {
        let conn = store.open()?;
        conn.query_row(
            "SELECT undo_until, state FROM joins WHERE device = ?1",
            [device],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?
    };
    let Some((until, state)) = row else {
        return Err(format!("{device}: no join to undo"));
    };
    if state != "live" {
        return Err(format!("{device}: this join was {state} already"));
    }
    if at > until as u64 {
        return Err(format!(
            "{device}: the 24 hours to undo this join are over; remove the device instead"
        ));
    }
    let keys = live_keys(store, device)?;
    let epoch = remove_here(store, device, &keys, None)?;
    {
        let conn = store.open()?;
        conn.execute(
            "UPDATE joins SET state = 'undone', json = json_set(json, '$.state', 'undone')
             WHERE device = ?1",
            [device],
        )
        .map_err(err)?;
    }
    issue_removal(store, key, device, keys, epoch, at)?;
    crate::removal::fleet_after(store, key, device, at)?;
    Ok(epoch)
}

/// Every key in the roster, for the screens.
pub fn devices(store: &Store) -> Result<Vec<Device>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    let me = store.device()?;
    let conn = store.open()?;
    let mut stmt = conn
        .prepare("SELECT device, name, scope, key, removed, entry FROM lease_keys ORDER BY rowid")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)? != 0,
                r.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, _, key, _, _)| !key.ends_with("-interim"))
        .map(|(device, name, scope, key, removed, entry)| {
            let entry = entry.and_then(|j| serde_json::from_str::<Entry>(&j).ok());
            Device {
                this: device == me,
                device,
                name,
                scope: Scope::parse(&scope).unwrap_or(Scope::Phone),
                key,
                removed,
                added_at: entry.as_ref().map(|e| e.at),
                added_by: entry.map(|e| e.by),
            }
        })
        .collect())
}

/// A trusted device's key, with its public half: what the relay is told to admit (L5.19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedKey {
    pub device: String,
    pub scope: Scope,
    /// The key's id.
    pub key: String,
    /// Its ed25519 public key, base64.
    pub public: String,
}

/// Every trusted device's live key, oldest first. Interim keys and removed keys are left out.
pub fn trusted_keys(store: &Store) -> Result<Vec<TrustedKey>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    let conn = store.open()?;
    let mut stmt = conn
        .prepare(
            "SELECT device, scope, key, public FROM lease_keys
             WHERE removed = 0 AND key NOT LIKE '%-interim' ORDER BY rowid",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(rows
        .into_iter()
        .map(|(device, scope, key, public)| TrustedKey {
            device,
            scope: Scope::parse(&scope).unwrap_or(Scope::Phone),
            key,
            public,
        })
        .collect())
}

/// A roster row: device, name, scope, public key, link key, entry.
type KeyRow = (
    String,
    Option<String>,
    String,
    String,
    Option<String>,
    Option<String>,
);

/// Entries for every trusted device, vouched for by this hub, to hand a device that just joined:
/// its roster. Devices added before pairing existed get an entry signed now.
pub(crate) fn vouch_all(store: &Store, key: &DeviceKey, at: u64) -> Result<Vec<Entry>, String> {
    let me = store.device()?;
    let rows: Vec<KeyRow> = {
        let conn = store.open()?;
        let mut stmt = conn
            .prepare(
                "SELECT device, name, scope, public, link, entry FROM lease_keys
                 WHERE removed = 0 AND key NOT LIKE '%-interim' ORDER BY rowid",
            )
            .map_err(err)?;
        stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?
    };
    let mut out = Vec::new();
    for (device, name, scope, public, link, entry) in rows {
        // An entry this hub signed is handed on as it is, unless this hub's key has changed since
        // (L5.18): then it is signed again with the key it has now.
        if let Some(j) = entry
            && let Ok(e) = serde_json::from_str::<Entry>(&j)
            && e.by == me
            && e.by_key == key.id()
        {
            out.push(e);
            continue;
        }
        let link = link.map(|l| key_bytes(&l)).transpose()?;
        let name = name.unwrap_or_else(|| {
            if device == me {
                "This desktop".to_owned()
            } else {
                device.clone()
            }
        });
        let scope = Scope::parse(&scope).unwrap_or(Scope::Phone);
        let mut e = Entry {
            v: VERSION,
            key: crate::device_key::key_id(&device, &key_bytes(&public)?),
            device,
            name,
            scope,
            sign: public,
            link: link.map(|l| base64::engine::general_purpose::STANDARD.encode(l)),
            by: me.clone(),
            by_key: key.id().to_owned(),
            at,
            sig: String::new(),
        };
        e.sig = key.sign_b64(&e.signed_bytes());
        out.push(e);
    }
    Ok(out)
}

/// Sets this hub's name in the roster, as the screens and new devices see it.
pub fn set_name(store: &Store, key: &DeviceKey, name: &str) -> Result<(), String> {
    check_name(name)?;
    let conn = store.open()?;
    conn.execute(
        "UPDATE lease_keys SET name = ?1 WHERE key = ?2",
        params![name, key.id()],
    )
    .map_err(err)?;
    Ok(())
}
