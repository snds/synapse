//! The event stream (Stage L item L5.8; plan 18 §6.2, §6.5 "What syncs"): this hub's live state as
//! one log per device, numbered, in order, and signed before it leaves the machine.
//!
//! - **One writer per record.** Every entry in the hub's log (`events` in `hub.sqlite`) is this
//!   device's, numbered by `seq`, rising with no reuse. Another hub and the phone keep a read view
//!   per device and never write into it, so nothing ever merges.
//! - **Ordering.** `(device, seq)` names an event once. Within a device, `seq` is the order. Across
//!   devices there is no shared order; a reader sorts by `at` only to show them.
//! - **Types.** Each event has a `kind` and the `family` it belongs to ([`family`]): `session`,
//!   `claim`, `lease`, `gate`, `handoff` or `other`. New kinds from later items need no change here.
//! - **Reading here** ([`since`], [`Subscription`]): the service and the app read from a cursor,
//!   filtered by repository, session or family. Entries trimmed from SQLite are read back from the
//!   git ledger. A local read sees every repository: the persona walls apply when events leave.
//! - **Leaving the machine** ([`outbound`]): the persona walls (D15) run first. Only events whose
//!   repository is in the open class ([`SENDABLE`]) go; anything employer-walled, or whose class
//!   isn't known, stays here. The batch is then signed ([`Signer`]). Encryption is the transport's
//!   job (L5.9, LS12).
//! - **Arriving** ([`accept`]): a batch from another hub counts only when its key is trusted for
//!   that device, its signature matches, and it starts exactly where the reader's cursor is.
//! - **Never in the clear** (§6.5, LS12): no prompt, transcript, file content or diff is ever an
//!   event. The hub's own sentences hold ids, paths and counts; a gate ([`Gate`]) is typed and keeps
//!   only the hook, the tool, the outcome, the gate's id and a path.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::process::Command;

use base64::Engine;
use ed25519_dalek::VerifyingKey;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

pub use crate::kept::events::*;
use crate::lease::LeaseSignature;
use crate::store::{Store, err};

/// The wire format's version.
pub const VERSION: u32 = 1;
/// What a batch signature covers starts with this, so it can't be taken for a lease's.
const DOMAIN: &str = "sy-hub-stream-v1";
/// The one class whose events may leave this machine: the open class (`sy_access`'s
/// `OPEN_CLASS`). Employer and every other walled class stay here (D15).
pub const SENDABLE: &str = "personal";
// ---- The persona walls (D15): what may leave this machine.

/// Which persona class a repository is in. `None` when it can't be told; such a repository's
/// events stay on this machine.
pub trait Walls {
    fn class_of(&self, repo: &str) -> Option<String>;
}

/// Knows no class, so nothing leaves. The default until the service supplies the access policy.
#[derive(Debug, Clone, Copy, Default)]
pub struct Closed;

impl Walls for Closed {
    fn class_of(&self, _: &str) -> Option<String> {
        None
    }
}

impl<F: Fn(&str) -> Option<String>> Walls for F {
    fn class_of(&self, repo: &str) -> Option<String> {
        self(repo)
    }
}

/// Classes a repository by its remotes' URLs, the way the access policy does (`sy_access`'s
/// `engine::classify`, D145): the service passes that function in, so the hub holds no policy and
/// no secret. Each repository is looked up once. A repository git can't read is unknown.
pub struct ByRemotes<F: Fn(&[String]) -> Option<String>> {
    classify: F,
    seen: RefCell<BTreeMap<String, Option<String>>>,
}

impl<F: Fn(&[String]) -> Option<String>> ByRemotes<F> {
    pub fn new(classify: F) -> Self {
        ByRemotes {
            classify,
            seen: RefCell::new(BTreeMap::new()),
        }
    }
}

impl<F: Fn(&[String]) -> Option<String>> Walls for ByRemotes<F> {
    fn class_of(&self, repo: &str) -> Option<String> {
        if repo.is_empty() {
            return None;
        }
        if let Some(c) = self.seen.borrow().get(repo) {
            return c.clone();
        }
        let mut cmd = Command::new("git");
        cmd.arg(format!("--git-dir={repo}")).args(["remote", "-v"]);
        let class = match crate::run_git(cmd, "remote", None) {
            Ok(text) => {
                let mut urls: Vec<String> = text
                    .lines()
                    .filter_map(|l| l.split_whitespace().nth(1).map(str::to_owned))
                    .collect();
                urls.sort();
                urls.dedup();
                (self.classify)(&urls)
            }
            Err(_) => None,
        };
        self.seen
            .borrow_mut()
            .insert(repo.to_owned(), class.clone());
        class
    }
}

// ---- Signing: the device key.

/// Signs a batch before it leaves. The hub's device key ([`crate::device_key::DeviceKey`]) is the
/// one implementation; pairing (L5.13) is how other machines come to trust it.
pub trait Signer {
    /// The key's id, as the receivers' roster names it.
    fn key(&self) -> String;
    /// An ed25519 signature over `bytes`, base64.
    fn sign(&self, bytes: &[u8]) -> Result<String, String>;
}

/// The old name of the hub's signer, from before pairing made device keys (L5.8). It is the
/// device key now; new code names [`crate::device_key::DeviceKey`].
pub type InterimKey = crate::device_key::DeviceKey;

/// A signed batch: every event of this device in `(after, through]` that may leave it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Sealed {
    pub v: u32,
    pub device: String,
    #[ts(type = "number")]
    pub after: u64,
    #[ts(type = "number")]
    pub through: u64,
    pub events: Vec<StreamEvent>,
    pub signature: LeaseSignature,
}

pub(crate) fn signed_bytes(s: &Sealed) -> Result<Vec<u8>, String> {
    #[derive(Serialize)]
    struct Signed<'a> {
        domain: &'a str,
        v: u32,
        device: &'a str,
        after: u64,
        through: u64,
        events: &'a [StreamEvent],
        alg: &'a str,
        key: &'a str,
    }
    serde_json::to_vec(&Signed {
        domain: DOMAIN,
        v: s.v,
        device: &s.device,
        after: s.after,
        through: s.through,
        events: &s.events,
        alg: &s.signature.alg,
        key: &s.signature.key,
    })
    .map_err(|e| e.to_string())
}

/// Whether an event may cross: typed facts only, short plain text.
fn clean(e: &StreamEvent) -> bool {
    token(&e.kind)
        && plain(&e.what, WHAT_MAX)
        && plain(&e.repo, 4096)
        && e.session.as_deref().is_none_or(token)
        && e.data.as_ref().is_none_or(|d| {
            d.iter()
                .all(|(k, v)| DATA_KEYS.contains(&k.as_str()) && plain(v, VALUE_MAX))
        })
}

/// The next batch to send to another device or the phone: this hub's events after `after`, with the
/// persona walls applied, signed. An event leaves only when `walls` puts its repository in
/// [`SENDABLE`]; nothing says how many stayed.
pub fn outbound(
    store: &Store,
    walls: &dyn Walls,
    signer: &dyn Signer,
    after: u64,
    limit: usize,
) -> Result<Sealed, String> {
    let b = since(store, after, limit)?;
    let events = b
        .events
        .into_iter()
        .filter(|e| walls.class_of(&e.repo).as_deref() == Some(SENDABLE))
        .map(|mut e| {
            e.what = clip(&e.what);
            e
        })
        .filter(clean)
        .collect();
    let mut s = Sealed {
        v: VERSION,
        device: b.device,
        after,
        through: b.through,
        events,
        signature: LeaseSignature {
            alg: "ed25519".to_owned(),
            key: signer.key(),
            sig: String::new(),
        },
    };
    s.signature.sig = signer.sign(&signed_bytes(&s)?)?;
    Ok(s)
}

/// Checks a batch from another hub before its events count, given the reader's cursor for that
/// device. Returns its events; the reader's cursor becomes `through`. Refused when the key isn't
/// trusted for that device or was removed, the signature doesn't match, it doesn't start at the
/// cursor (a gap or a replay), or an event is out of range, from another device, or not plain.
pub fn accept(store: &Store, s: &Sealed, cursor: u64) -> Result<Vec<StreamEvent>, String> {
    if s.v != VERSION {
        return Err(format!("stream version {} isn't known here", s.v));
    }
    let conn = store.open()?;
    let me: String = conn
        .query_row("SELECT value FROM meta WHERE key = 'device'", [], |r| {
            r.get(0)
        })
        .map_err(err)?;
    if s.device == me {
        return Err("a batch can't come from this machine".to_owned());
    }
    let key: Option<(String, String, i64, String)> = conn
        .query_row(
            "SELECT device, public, removed, scope FROM lease_keys WHERE key = ?1",
            [&s.signature.key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(err)?;
    let Some((device, public, removed, scope)) = key else {
        return Err(format!("{}: this key isn't trusted", s.signature.key));
    };
    if device != s.device || removed != 0 {
        return Err(format!(
            "{}: this key isn't trusted for {}",
            s.signature.key, s.device
        ));
    }
    // A scoped key (a phone's) reads; it never writes a stream (LS14).
    if scope != crate::roster::Scope::Full.word() {
        return Err(format!(
            "{}: this key may not send a stream",
            s.signature.key
        ));
    }
    if !verify(&public, s)? {
        return Err("the batch's signature doesn't match".to_owned());
    }
    if s.after < cursor {
        return Err(format!("a replay: events up to {cursor} were read already"));
    }
    if s.after > cursor {
        return Err(format!(
            "a gap: this batch starts after {}, the reader is at {cursor}",
            s.after
        ));
    }
    if s.through < s.after {
        return Err("the batch's range is backwards".to_owned());
    }
    let mut last = s.after;
    for e in &s.events {
        if e.device != s.device || e.seq <= last || e.seq > s.through {
            return Err(format!("event {} is out of order or range", e.seq));
        }
        if !clean(e) || e.family != family(&e.kind) {
            return Err(format!(
                "event {} carries more than the stream allows",
                e.seq
            ));
        }
        last = e.seq;
    }
    Ok(s.events.clone())
}

fn verify(public_b64: &str, s: &Sealed) -> Result<bool, String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    if s.signature.alg != "ed25519" {
        return Ok(false);
    }
    let Some(vk) = b64
        .decode(public_b64)
        .ok()
        .and_then(|pk| <[u8; 32]>::try_from(pk).ok())
        .and_then(|pk| VerifyingKey::from_bytes(&pk).ok())
    else {
        return Ok(false);
    };
    let Some(sig) = b64
        .decode(&s.signature.sig)
        .ok()
        .and_then(|b| ed25519_dalek::Signature::from_slice(&b).ok())
    else {
        return Ok(false);
    };
    Ok(vk.verify_strict(&signed_bytes(s)?, &sig).is_ok())
}
