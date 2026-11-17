//! Device removal (Stage L item L5.18; plan 18 §6.5; security review LS10, LS14; exit test X15b):
//! taking a phone or a desktop off this person's devices, at any time, from any desktop. The 24-hour
//! undo of a join ([`crate::roster::undo`]) is the early form of the same thing.
//!
//! [`remove`] does, in order:
//! 1. **Revoke here.** The device's keys stop being trusted, the key epoch goes up by one, and its
//!    live leases are dropped ([`crate::lease::remove_keys`]). A lease it signed, old or new, is
//!    refused by epoch (LS10, X15b). Its sync cursors and read view are forgotten.
//! 2. **Tell every other desktop.** A removal note, signed with this desktop's key, names the keys
//!    removed and the new epoch. The transport carries it in every frame for a week; each desktop
//!    that applies it does step 1 too ([`crate::roster::apply`]), so its leases are dropped and
//!    refused everywhere.
//! 3. **Revoke at the relay.** The relay takes the device out of the workspace, with its mailbox,
//!    its bundles both ways and its push subscription (`sy_relay::client::Client::remove`, through
//!    the [`Revoke`] seam, since the relay depends on the hub). When the relay can't be reached, or
//!    none is set up yet, the device waits in a list that [`retry_relay`] works through later.
//! 4. **Re-wrap under the fleet key** (the recovery kit's, L5.15). The desktop that holds the kit
//!    renews the fleet key's vouches for the desktops that stay ([`crate::kit::revouch`]): same
//!    key and generation, so the printed kit keeps working, but the removed desktop is no longer
//!    vouched for. Its relay backups went with step 3, and it can't get a new vouch, so nothing it
//!    made can be restored from the kit. The next kit vouches only for the remaining desktops too
//!    (`kit::make` vouches for trusted desktops only). A desktop without the seed leaves this to
//!    the one with it, which does it when the removal note arrives. When the removed desktop
//!    itself held the kit's seed, it could still use the kit, so the screen asks for a new kit
//!    ([`FleetStep::NewKitNeeded`]); that is "Make a new kit", which retires the old one.
//!
//! **Undone only by pairing again.** A removed key is never trusted again. The device comes back
//! only by pairing, with a new key: a desktop makes one when it answers a pairing code
//! ([`crate::pair::hub_hello`], [`crate::device_key::adopt_next`]), and a phone's web app makes new
//! keys each time it pairs. A late removal note names only the old keys, so it leaves the new one
//! alone.
//!
//! What it writes: only hub state (`hub.sqlite`). Nothing in the workspace, so no proposal (L1.5).

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::device_key::DeviceKey;
use crate::roster::{self, Ability, Scope};
use crate::store::{Store, err};

/// The `meta` key holding the devices still to revoke at the relay, as a JSON array.
const PENDING: &str = "relay-revoke-pending";

/// The relay's side of removal: takes a device out of the relay workspace. `sy_relay::client::Client`
/// fills it with `Client::remove`. Returns whether the relay had it.
pub trait Revoke {
    fn revoke(&self, device: &str) -> Result<bool, String>;
}

/// What happened at the relay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "state", rename_all = "kebab-case")]
#[ts(export, rename = "RelayRevoke")]
pub enum RelayStep {
    /// The relay took it out.
    Revoked,
    /// The relay didn't have it.
    NotThere,
    /// Waiting: no relay is set up, or it couldn't be reached. [`retry_relay`] tries again.
    Pending { why: String },
}

/// What happened to the recovery kit's fleet key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum FleetStep {
    /// There is no recovery kit yet.
    NoKit,
    /// This desktop holds the kit: it now vouches only for the desktops that stay.
    Revouched,
    /// Another desktop holds the kit; it renews the vouches when the removal reaches it.
    HeldElsewhere,
    /// The removed desktop held the kit's seed: make a new kit, which retires the old one.
    NewKitNeeded,
}

/// Step 4 for `device`, just removed: renews the kit's vouches if this desktop holds its seed, and
/// says whether a new kit is needed.
pub(crate) fn fleet_after(
    store: &Store,
    key: &DeviceKey,
    device: &str,
    at: u64,
) -> Result<FleetStep, String> {
    let Some(live) = crate::kit::live(store)? else {
        return Ok(FleetStep::NoKit);
    };
    let renewed = crate::kit::revouch(store, key, at)?.is_some();
    // The desktop that made the kit holds its seed, as does one restored from it.
    let made_by: Option<String> = {
        let conn = store.open()?;
        conn.query_row(
            "SELECT json FROM fleet_keys WHERE key = ?1",
            [&live.key],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()
        .map_err(err)?
        .flatten()
        .and_then(|j| serde_json::from_str::<crate::kit::Fleet>(&j).ok())
        .map(|f| f.by)
    };
    Ok(if made_by.as_deref() == Some(device) {
        FleetStep::NewKitNeeded
    } else if renewed {
        FleetStep::Revouched
    } else {
        FleetStep::HeldElsewhere
    })
}

/// A removal, as the Devices screen (SY-70) reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "DeviceRemoved")]
pub struct Removed {
    pub device: String,
    pub name: Option<String>,
    pub scope: Scope,
    /// The key ids removed.
    pub keys: Vec<String>,
    /// The key epoch now.
    #[ts(type = "number")]
    pub epoch: u64,
    pub relay: RelayStep,
    pub fleet: FleetStep,
}

/// Removes `device` from this person's devices, from this desktop. `at` is the wall clock, in
/// seconds since 1970. `relay` is the relay client, when one is set up.
pub fn remove(
    store: &Store,
    key: &DeviceKey,
    device: &str,
    at: u64,
    relay: Option<&dyn Revoke>,
) -> Result<Removed, String> {
    if device == store.device()? {
        return Err("this machine can't remove itself; remove it from another desktop".to_owned());
    }
    if !roster::allows(store, key.id(), Ability::AddDevices)? {
        return Err("only a desktop can remove a device".to_owned());
    }
    let keys = roster::live_keys(store, device)?;
    if keys.is_empty() {
        return Err(format!("{device}: not a paired device, or removed already"));
    }
    let (name, scope) = {
        let conn = store.open()?;
        let row: Option<(Option<String>, String)> = conn
            .query_row(
                "SELECT name, scope FROM lease_keys WHERE key = ?1",
                [&keys[keys.len() - 1]],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(err)?;
        let (name, scope) = row.unwrap_or((None, "full".to_owned()));
        (name, Scope::parse(&scope).unwrap_or(Scope::Phone))
    };
    // 1 and 2: revoke here, and tell every other desktop.
    let epoch = roster::remove_here(store, device, &keys, None)?;
    roster::issue_removal(store, key, device, keys.clone(), epoch, at)?;
    // 3: the relay.
    let relay = match relay {
        Some(r) => match r.revoke(device) {
            Ok(true) => RelayStep::Revoked,
            Ok(false) => RelayStep::NotThere,
            Err(e) => {
                add_pending(store, device)?;
                RelayStep::Pending { why: e }
            }
        },
        None => {
            add_pending(store, device)?;
            RelayStep::Pending {
                why: "no relay is set up yet".to_owned(),
            }
        }
    };
    // 4: the fleet key.
    let fleet = fleet_after(store, key, device, at)?;
    Ok(Removed {
        device: device.to_owned(),
        name,
        scope,
        keys,
        epoch,
        relay,
        fleet,
    })
}

/// The devices still to revoke at the relay.
pub fn pending_relay(store: &Store) -> Result<Vec<String>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    let conn = store.open()?;
    let v: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [PENDING], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    Ok(v.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

fn set_pending(store: &Store, list: &[String]) -> Result<(), String> {
    let conn = store.open()?;
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = ?2",
        [
            PENDING,
            &serde_json::to_string(list).map_err(|e| e.to_string())?,
        ],
    )
    .map_err(err)?;
    Ok(())
}

fn add_pending(store: &Store, device: &str) -> Result<(), String> {
    let mut list = pending_relay(store)?;
    if !list.iter().any(|d| d == device) {
        list.push(device.to_owned());
    }
    set_pending(store, &list)
}

/// Takes a device off the waiting list: it was paired again, and its admission to the relay
/// replaces the old one (remove, then admit).
pub(crate) fn clear_pending(store: &Store, device: &str) -> Result<(), String> {
    let list = pending_relay(store)?;
    if list.iter().any(|d| d == device) {
        let left: Vec<String> = list.into_iter().filter(|d| d != device).collect();
        set_pending(store, &left)?;
    }
    Ok(())
}

/// Tries the relay again for every device still waiting. Returns the ones it took out (or didn't
/// have); the rest keep waiting.
pub fn retry_relay(store: &Store, relay: &dyn Revoke) -> Result<Vec<String>, String> {
    let mut done = Vec::new();
    let mut left = Vec::new();
    for d in pending_relay(store)? {
        match relay.revoke(&d) {
            Ok(_) => done.push(d),
            Err(_) => left.push(d),
        }
    }
    set_pending(store, &left)?;
    Ok(done)
}
