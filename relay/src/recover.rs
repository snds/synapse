//! The recovery kit on the relay (Stage L item L5.15; plan 18 §6.5, D259; security review LS17;
//! exit test X15f). The kit is the fleet key's seed ([`sy_hub::kit`]); here the fleet key is an
//! ordinary member of the relay workspace, so a device that has nothing but the kit can sign in.
//!
//! - **Enrolled when a kit is made** ([`enroll`]): the desktop that made it admits the fleet key's
//!   device id and public key, and removes the retired kit's member. The relay then refuses the old
//!   kit at sign-in, and drops the bundles left for it.
//! - **Backups** ([`backup`]): a desktop leaves a git bundle of the workspace for the fleet key,
//!   sealed for it like any bundle (`kit-backup`, replaced each time). Each carries the kit's vouch
//!   for the desktop that made it, so a relay can't slip in a workspace of its own.
//! - **Restore** ([`restore`]): a new device signs in as the fleet key, admits its own new key,
//!   reads the newest backup (or clones the workspace's own git remote), and takes the kit in
//!   (`kit::adopt`). It then tells every other desktop, in a frame sealed by the fleet key, which
//!   lists the join with its 24-hour undo.
//! - **A phone** restores through the pairing meeting place; the desktop holding the kit answers
//!   it and admits its key ([`serve_phones`]).
//!
//! The relay sees only that a device named `fleet-…` is a member, and sealed bytes.

use std::path::Path;

use sy_hub::device_key::DeviceKey;
use sy_hub::kit::{self, Kit};
use sy_hub::links::Mailbox;
use sy_hub::registry::{Store, now};
use sy_hub::roster::{self, Entry};
use sy_hub::seal::{self, LinkKey};

use crate::client::Client;

/// Puts a kit's fleet key in the workspace `member` is signed in to, and takes the retired kit's
/// member out (with the bundles left for it). From `kit::make`: its fleet key's device id and
/// public key, and `Made::retired`.
pub fn enroll(
    member: &Client,
    fleet_device: &str,
    fleet_public: &str,
    retired: Option<&str>,
) -> Result<(), String> {
    member.admit(fleet_device, fleet_public)?;
    if let Some(old) = retired.filter(|o| *o != fleet_device) {
        member.remove(old)?;
    }
    Ok(())
}

/// Leaves this desktop's backup of the workspace at `repo` for the live kit. Returns how many parts.
pub fn backup(member: &Client, store: &Store, repo: &Path) -> Result<usize, String> {
    let live = kit::live(store)?.ok_or("there is no recovery kit yet")?;
    let bytes = kit::backup_bytes(store, repo)?;
    member.send_bundle(
        &LinkKey::load(store)?,
        &live.device,
        &seal::peer_public(&live.public)?,
        kit::BACKUP,
        &bytes,
    )
}

/// A client signed in as the kit's fleet key, in the relay workspace `workspace` at `url`.
pub fn fleet_client(url: &str, workspace: &str, kit: &Kit) -> Result<Client, String> {
    let fk = kit.fleet();
    Ok(Client::new(
        url,
        &fk.device(),
        &fk.public_b64(),
        Box::new(fk.clone_key()),
    )?
    .in_workspace(workspace))
}

/// Where a restore gets the workspace from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source<'a> {
    /// The newest backup left on the relay for the kit.
    Relay,
    /// The workspace's own git remote. The person's git sign-in reaches it.
    Remote(&'a str),
}

/// What a restore did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// This device's roster entry, signed by the fleet key.
    pub entry: Entry,
    /// The desktop whose backup came back; none when the workspace came from its git remote.
    pub backup_from: Option<String>,
    /// The desktops told of the restore.
    pub told: Vec<String>,
}

/// Restores a wiped desktop from the kit alone: this device (its hub at `store`, called `name`)
/// signs in as the fleet key, joins the relay workspace with its new key, gets the workspace into
/// `dest` (an empty or missing folder), takes the kit in, and tells every other desktop. A retired
/// kit is refused at the relay's door.
pub fn restore(
    url: &str,
    workspace: &str,
    kit: &Kit,
    store: &Store,
    name: &str,
    dest: &Path,
    from: Source<'_>,
) -> Result<Restored, String> {
    let fk = kit.fleet();
    let fc = fleet_client(url, workspace, kit)?;
    let key = DeviceKey::load(store)?;
    let me = store.device()?;
    fc.admit(&me, &key.public_b64()).map_err(|e| {
        if e.starts_with("401") {
            "This recovery kit doesn't open this workspace: it was replaced by a newer kit, or it \
             belongs to another workspace."
                .to_owned()
        } else {
            e
        }
    })?;
    let usage = fc.usage()?;
    let backup_from = match from {
        Source::Remote(r) => {
            kit::clone_remote(r, dest)?;
            None
        }
        Source::Relay => {
            let first = format!("{}.0", kit::BACKUP);
            let mut list: Vec<_> = fc
                .bundles()?
                .into_iter()
                .filter(|b| b.name == first)
                .collect();
            list.sort_by_key(|b| std::cmp::Reverse(b.at));
            let link = fk.link_key();
            let mut why = "No backup for the recovery kit is on the relay.".to_owned();
            let mut got = None;
            for b in list {
                let Some(m) = usage.keys.iter().find(|k| k.device == b.from) else {
                    continue;
                };
                let tried = (|| {
                    let theirs = seal::peer_public(&m.key)?;
                    let (bytes, _) = fc
                        .read_bundle(&link, &b.from, &theirs, kit::BACKUP)?
                        .ok_or("the backup went while it was read")?;
                    let bundle = kit::open_backup(kit, &b.from, &m.key, &bytes)?;
                    kit::clone_bundle(bundle, dest, None)
                })();
                match tried {
                    Ok(()) => {
                        got = Some(b.from.clone());
                        break;
                    }
                    Err(e) => why = e,
                }
            }
            Some(got.ok_or(why)?)
        }
    };
    let entry = kit::adopt(store, kit, name, now())?;
    let notes = roster::notes_to_send(store)?;
    let mut told = Vec::new();
    for m in &usage.keys {
        // Desktops only: a phone reads its alerts through the phone app (L5.14).
        if m.device == me || m.device.starts_with(kit::FLEET_PREFIX) || m.device.starts_with("p-") {
            continue;
        }
        let frame = kit::announce(kit, &m.device, &m.key, &notes)?;
        fc.leave(&m.device, &frame, None)?;
        told.push(m.device.clone());
    }
    Ok(Restored {
        entry,
        backup_from,
        told,
    })
}

/// On the desktop that holds the kit: answers phones restoring from it (through `pairing`, the
/// relay's meeting place) and admits each to the relay workspace `member` is signed in to.
pub fn serve_phones(
    member: &Client,
    store: &Store,
    pairing: &dyn Mailbox,
) -> Result<Vec<Entry>, String> {
    let key = DeviceKey::load(store)?;
    let joined = kit::serve(store, &key, pairing, now())?;
    for e in &joined {
        member.admit(&e.device, &e.sign)?;
    }
    Ok(joined)
}
