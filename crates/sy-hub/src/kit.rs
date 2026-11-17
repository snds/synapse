//! The recovery kit and the fleet key (Stage L item L5.15; plan 18 §6.5 "A printable recovery kit
//! for everyone", D259; security review LS17; exit test X15f).
//!
//! The kit is the last way back into your workspace when every device and every password manager
//! is lost. It is a QR code plus 24 words, printed or saved as a file. A password manager may keep
//! a copy too, never instead of it.
//!
//! - **The kit is the fleet key's seed.** 22 random bytes (176 bits) and a 2-byte checksum make
//!   24 bytes, one word each from the same 256-word list as the safety phrase
//!   (`pair/words.txt`). The QR holds the same bytes, base64url, in a link to the phone web app's
//!   restore page: `<relay>/restore#1.<kit>.<relay workspace>`. The part after `#` never reaches
//!   the relay that serves the page.
//! - **The fleet key** is an ed25519 key made from the seed by HKDF-SHA256 ([`Kit::fleet`]). Its
//!   device id is `fleet-<8 hex>`. It is the fleet's root: it vouches for a device restored from
//!   the kit, and it is a member of the relay workspace, so a device that has nothing else can sign
//!   in with it.
//! - **Where it lives.** The desktop that made the kit keeps the seed in a private file,
//!   `fleet-kit` (mode 0600), so Settings can show the words again or print the kit. Every other
//!   desktop learns only the public key, from a [`Fleet`] note signed by that desktop and by the
//!   fleet key itself, carried like any roster note.
//! - **A new kit retires the old** ([`make`]). Its fleet record has the next generation number;
//!   every desktop marks the old key retired when the note arrives, and refuses anything it signs.
//!   On the relay the old fleet member is removed (`sy_relay::recover::enroll`), so the old kit
//!   can no longer sign in.
//! - **A restore alerts every device.** A desktop restored from the kit ([`adopt`]) gets a roster
//!   entry signed by the fleet key. It is recorded as a join, so every desktop lists it with the
//!   24-hour undo, and it is sent to the desktops still around in a frame sealed by the fleet key
//!   ([`announce`], [`receive_announce`]). A phone restored from the kit ([`serve`]) joins the same
//!   way pairing joins it.
//! - **Backups for the kit.** A desktop leaves a git bundle of the workspace sealed for the fleet
//!   key on the relay ([`backup_bytes`]), so a device that has only the kit can get the workspace
//!   back. Each backup carries the fleet key's vouch for the desktop that made it ([`Vouch`]), so
//!   a relay can't slip in a bundle of its own.
//!
//! Nothing here writes the workspace. A restore clones a workspace into an empty folder the person
//! chose; it makes no proposal because there is nothing to propose against yet.

use std::io::Write;
use std::path::Path;
use std::process::Command;

use base64::Engine;
use ed25519_dalek::{Signer as _, SigningKey};
use hkdf::Hkdf;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::device_key::{self, DeviceKey, hex};
use crate::links::Mailbox;
use crate::pair::{self, HelloBody, Msg, Sponsor, WelcomeBody};
use crate::registry::now;
use crate::roster::{self, Entry, Note, Scope};
use crate::seal::{self, LinkKey};
use crate::store::{Store, err};

/// The kit's version.
pub const VERSION: u32 = 1;
/// The words on a kit.
pub const WORDS: usize = 24;
/// The random bytes in a kit.
pub const SEED: usize = 22;
/// The seed's file, inside the hub's folder, on the desktop that made the kit.
pub const FILE: &str = "fleet-kit";
/// The phone web app's restore page, under the relay's address.
pub const PAGE: &str = "/restore";
/// The relay bundle a desktop leaves for the fleet key.
pub const BACKUP: &str = "kit-backup";
/// Fleet keys' device ids start with this.
pub const FLEET_PREFIX: &str = "fleet-";

const SALT: &str = "sy-kit-v1";
const LABEL_CHECK: &str = "sy-kit-v1 check";
const LABEL_SIGN: &str = "sy-kit-v1 fleet";
const LABEL_BOX: &str = "sy-kit-v1 box";
const LABEL_HELLO: &str = "sy-kit-v1 hello";
const LABEL_WELCOME: &str = "sy-kit-v1 welcome";
const FLEET_DOMAIN: &str = "sy-fleet-v1";
const VOUCH_DOMAIN: &str = "sy-fleet-vouch-v1";
const BACKUP_MAGIC: &[u8] = b"sy-kit-backup-v1\n";

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

fn b64u() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
}

// ---- The kit itself.

/// A recovery kit: the fleet key's seed. Its `Debug` never shows the seed.
#[derive(Clone, PartialEq, Eq)]
pub struct Kit {
    seed: [u8; SEED],
}

impl std::fmt::Debug for Kit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Kit({})", self.fleet().device())
    }
}

/// Where the workspace lives, as a kit's link says: the relay's address and its workspace id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Where {
    pub relay: Option<String>,
    pub workspace: Option<String>,
}

fn checksum(seed: &[u8; SEED]) -> [u8; 2] {
    let mut h = Sha256::new();
    h.update(LABEL_CHECK.as_bytes());
    h.update(seed);
    let d = h.finalize();
    [d[0], d[1]]
}

impl Kit {
    /// A new kit, from the system's randomness.
    pub fn generate() -> Result<Kit, String> {
        let mut seed = [0u8; SEED];
        getrandom::fill(&mut seed).map_err(|e| format!("randomness: {e}"))?;
        Ok(Kit { seed })
    }

    /// A kit from known bytes. For tests and the shared test vector.
    pub fn from_seed(seed: [u8; SEED]) -> Kit {
        Kit { seed }
    }

    /// The 24 bytes the words and the QR carry: the seed, then its checksum.
    fn bytes(&self) -> [u8; WORDS] {
        let mut out = [0u8; WORDS];
        out[..SEED].copy_from_slice(&self.seed);
        out[SEED..].copy_from_slice(&checksum(&self.seed));
        out
    }

    fn from_bytes(b: &[u8]) -> Result<Kit, String> {
        if b.len() != WORDS {
            return Err("a recovery kit has 24 words".to_owned());
        }
        let mut seed = [0u8; SEED];
        seed.copy_from_slice(&b[..SEED]);
        if checksum(&seed) != b[SEED..] {
            return Err(
                "these words aren't a recovery kit: check each word and their order".to_owned(),
            );
        }
        Ok(Kit { seed })
    }

    /// The 24 words, in order.
    pub fn words(&self) -> Vec<String> {
        pair::phrase_words_all(&self.bytes())
    }

    /// A kit from its 24 words. Case, spaces, commas, line breaks and numbering don't matter.
    pub fn from_words(text: &str) -> Result<Kit, String> {
        let tokens = tokens(text);
        if tokens.len() != WORDS {
            return Err(format!(
                "a recovery kit has 24 words; this has {}",
                tokens.len()
            ));
        }
        let list = pair::words();
        let mut b = Vec::with_capacity(WORDS);
        for (i, t) in tokens.iter().enumerate() {
            let at = list
                .iter()
                .position(|w| w == t)
                .ok_or_else(|| format!("word {}, \"{t}\", isn't on a recovery kit", i + 1))?;
            b.push(at as u8);
        }
        Kit::from_bytes(&b)
    }

    /// The kit as the QR and the file carry it: base64url of its 24 bytes.
    pub fn payload(&self) -> String {
        b64u().encode(self.bytes())
    }

    /// The QR code's link: the phone web app's restore page on `relay`, with the kit and the relay
    /// workspace after `#`.
    pub fn link(&self, relay: &str, workspace: &str) -> String {
        format!(
            "{}{PAGE}#{VERSION}.{}.{}",
            relay.trim_end_matches('/'),
            self.payload(),
            b64u().encode(workspace.as_bytes())
        )
    }

    /// Reads a kit from anything that holds one: its link (the QR), the kit file or page, or the
    /// 24 words typed in. The link also says where the workspace lives.
    pub fn parse(text: &str) -> Result<(Kit, Where), String> {
        if let Some(found) = find_link(text) {
            return found;
        }
        let tokens = tokens(&strip_tags(text));
        let list = pair::words();
        // The 24 words in a row, anywhere in the text: on a printed page they sit among others.
        let mut run: Vec<u8> = Vec::new();
        for t in &tokens {
            match list.iter().position(|w| w == t) {
                Some(i) => {
                    run.push(i as u8);
                    if run.len() >= WORDS
                        && let Ok(k) = Kit::from_bytes(&run[run.len() - WORDS..])
                    {
                        return Ok((k, Where::default()));
                    }
                }
                None => run.clear(),
            }
        }
        Kit::from_words(text).map(|k| (k, Where::default()))
    }

    fn hkdf(&self, label: &str, ctx: &[u8], out: &mut [u8]) {
        let mut info = label.as_bytes().to_vec();
        info.extend_from_slice(ctx);
        // 32- and 16-byte outputs from HKDF-SHA256 never fail.
        let _ = Hkdf::<Sha256>::new(Some(SALT.as_bytes()), &self.seed).expand(&info, out);
    }

    /// The fleet key this kit is the seed of.
    pub fn fleet(&self) -> FleetKey {
        let mut s = [0u8; 32];
        self.hkdf(LABEL_SIGN, &[], &mut s);
        FleetKey {
            key: SigningKey::from_bytes(&s),
        }
    }

    /// The meeting-place id a phone restoring from this kit uses.
    pub fn box_id(&self) -> [u8; 16] {
        let mut id = [0u8; 16];
        self.hkdf(LABEL_BOX, &[], &mut id);
        id
    }

    /// The keys a phone's restore hello and the desktop's welcome are sealed with.
    pub fn box_keys(&self) -> ([u8; 32], [u8; 32]) {
        let id = self.box_id();
        let mut hello = [0u8; 32];
        let mut welcome = [0u8; 32];
        self.hkdf(LABEL_HELLO, &id, &mut hello);
        self.hkdf(LABEL_WELCOME, &id, &mut welcome);
        (hello, welcome)
    }
}

/// Lower-case words of letters only: numbering, punctuation and line breaks drop out.
fn tokens(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphabetic())
        .filter(|t| !t.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// A page's text without its tags, so words split across markup still read in order.
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for c in text.chars() {
        match c {
            '<' => {
                inside = true;
                out.push(' ');
            }
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// A kit link (`…#1.<kit>[.<workspace>]`) anywhere in the text.
fn find_link(text: &str) -> Option<Result<(Kit, Where), String>> {
    let marker = format!("{PAGE}#{VERSION}.");
    let at = text.find(&marker)?;
    let start = text[..at]
        .rfind(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '>' | '(' | '<'))
        .map_or(0, |i| i + 1);
    let relay = &text[start..at];
    let rest = &text[at + marker.len()..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        .unwrap_or(rest.len());
    let mut parts = rest[..end].split('.');
    let payload = parts.next().unwrap_or("");
    let ws = parts.next();
    Some((|| {
        let bytes = b64u()
            .decode(payload)
            .map_err(|_| "the kit's code is damaged".to_owned())?;
        let kit = Kit::from_bytes(&bytes)?;
        let workspace = ws
            .and_then(|w| b64u().decode(w).ok())
            .and_then(|w| String::from_utf8(w).ok())
            .filter(|w| !w.is_empty());
        let relay = (relay.starts_with("https://") || relay.starts_with("http://"))
            .then(|| relay.to_owned());
        Ok((kit, Where { relay, workspace }))
    })())
}

// ---- The fleet key.

/// The fleet key: made from the kit, never stored apart from it.
pub struct FleetKey {
    key: SigningKey,
}

impl FleetKey {
    /// Its device id, `fleet-<8 hex>`: the relay member it signs in as.
    pub fn device(&self) -> String {
        let h = Sha256::digest(self.key.verifying_key().as_bytes());
        format!("{FLEET_PREFIX}{}", hex(&h[..4]))
    }

    /// Its key id, as roster entries name it.
    pub fn key_id(&self) -> String {
        device_key::key_id(&self.device(), self.key.verifying_key().as_bytes())
    }

    /// The public half, base64.
    pub fn public_b64(&self) -> String {
        b64().encode(self.key.verifying_key().as_bytes())
    }

    /// An ed25519 signature, base64.
    pub fn sign_b64(&self, bytes: &[u8]) -> String {
        b64().encode(self.key.sign(bytes).to_bytes())
    }

    /// Its X25519 form, for frames and bundles sealed for it or by it.
    pub fn link_key(&self) -> LinkKey {
        LinkKey::from_signing(&self.key)
    }

    /// The fleet key's word that `device`, with this public key, is one of the fleet's desktops.
    pub fn vouch(&self, device: &str, sign: &str) -> Vouch {
        let mut v = Vouch {
            device: device.to_owned(),
            sign: sign.to_owned(),
            sig: String::new(),
        };
        v.sig = self.sign_b64(&v.signed_bytes(&self.device()));
        v
    }

    /// A second handle on the same key, for a relay client that takes its signer by value.
    pub fn clone_key(&self) -> FleetKey {
        FleetKey {
            key: self.key.clone(),
        }
    }
}

impl crate::stream::Signer for FleetKey {
    fn key(&self) -> String {
        self.key_id()
    }

    fn sign(&self, bytes: &[u8]) -> Result<String, String> {
        Ok(self.sign_b64(bytes))
    }
}

/// The fleet key's word for one desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vouch {
    pub device: String,
    /// The desktop's ed25519 public key, base64.
    pub sign: String,
    /// The fleet key's signature, base64.
    pub sig: String,
}

impl Vouch {
    pub fn signed_bytes(&self, fleet: &str) -> Vec<u8> {
        serde_json::json!([VOUCH_DOMAIN, fleet, self.device, self.sign])
            .to_string()
            .into_bytes()
    }

    /// Checks the vouch against a fleet key's public half.
    pub fn verify(&self, fleet: &str, fleet_public: &str) -> Result<(), String> {
        roster::check_sig(fleet_public, &self.signed_bytes(fleet), &self.sig)
    }
}

/// A fleet key as desktops tell each other about it: made by `by`, signed by `by`'s device key and
/// by the fleet key itself. A higher `generation` retires every lower one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fleet {
    pub v: u32,
    pub generation: u64,
    /// The fleet key's device id and key id.
    pub device: String,
    pub key: String,
    /// Its ed25519 public key, base64.
    pub sign: String,
    pub by: String,
    pub by_key: String,
    pub at: u64,
    /// The desktops the fleet key vouched for when it was made.
    pub vouches: Vec<Vouch>,
    /// By `by_key`.
    pub sig: String,
    /// By the fleet key: whoever sent this held the kit.
    pub proof: String,
}

impl Fleet {
    pub fn signed_bytes(&self) -> Vec<u8> {
        let vouches: Vec<_> = self
            .vouches
            .iter()
            .map(|v| serde_json::json!([v.device, v.sign, v.sig]))
            .collect();
        serde_json::json!([
            FLEET_DOMAIN,
            self.v,
            self.generation,
            self.device,
            self.key,
            self.sign,
            self.by,
            self.by_key,
            self.at,
            vouches
        ])
        .to_string()
        .into_bytes()
    }
}

/// The live fleet key here: its device id, public key and generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Live {
    pub device: String,
    pub key: String,
    pub public: String,
    pub generation: u64,
    pub vouches: Vec<Vouch>,
}

/// The fleet key that is live on this hub, if any.
pub fn live(store: &Store) -> Result<Option<Live>, String> {
    if !store.db().exists() {
        return Ok(None);
    }
    let conn = store.open()?;
    let row: Option<(String, String, String, i64, Option<String>)> = conn
        .query_row(
            "SELECT device, key, public, gen, json FROM fleet_keys WHERE state = 'live'
             ORDER BY gen DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(err)?;
    Ok(row.map(|(device, key, public, generation, json)| Live {
        vouches: json
            .and_then(|j| serde_json::from_str::<Fleet>(&j).ok())
            .map(|f| f.vouches)
            .unwrap_or_default(),
        device,
        key,
        public,
        generation: generation as u64,
    }))
}

/// The public key of a live fleet key with this device id and key id, for checking what it signed.
pub(crate) fn voucher(store: &Store, device: &str, key: &str) -> Result<Option<String>, String> {
    let conn = store.open()?;
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT device, public, state FROM fleet_keys WHERE key = ?1",
            [key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(err)?;
    match row {
        Some((d, public, state)) if d == device && state == "live" => Ok(Some(public)),
        Some((_, _, state)) if state == "retired" => Err(format!(
            "{key}: this recovery kit was replaced by a newer one"
        )),
        _ => Ok(None),
    }
}

// ---- The seed's file.

/// This hub's kit, when it made it or was restored from it.
pub fn current(store: &Store) -> Result<Option<Kit>, String> {
    let path = store.dir().join(FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("the recovery kit: {e}")),
    };
    let bytes = b64u()
        .decode(text.trim())
        .map_err(|_| "the recovery kit's file is damaged".to_owned())?;
    let kit = Kit::from_bytes(&bytes)?;
    // A kit on disk that isn't the live one (a newer kit came from another desktop) shows nothing.
    match live(store)? {
        Some(l) if l.device == kit.fleet().device() => Ok(Some(kit)),
        _ => Ok(None),
    }
}

/// Writes the seed's file: a private temporary file renamed into place, so a reader never sees half.
fn write_seed(store: &Store, kit: &Kit) -> Result<(), String> {
    let dir = store.dir();
    std::fs::create_dir_all(dir).map_err(|e| format!("the recovery kit: {e}"))?;
    let tmp = dir.join(format!("{FILE}.{}", std::process::id()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("the recovery kit: {e}"))?;
    f.write_all(kit.payload().as_bytes())
        .and_then(|()| f.sync_all())
        .map_err(|e| format!("the recovery kit: {e}"))?;
    drop(f);
    std::fs::rename(&tmp, dir.join(FILE)).map_err(|e| format!("the recovery kit: {e}"))
}

// ---- Making a kit, and restoring from one.

/// What [`make`] did.
#[derive(Debug)]
pub struct Made {
    pub kit: Kit,
    pub fleet: Fleet,
    /// The fleet key the new kit retired, by device id: take it off the relay.
    pub retired: Option<String>,
}

/// Makes a new kit on this desktop. The fleet key it seeds becomes the live one here and, through
/// a [`Fleet`] note, on every desktop; the kit before it stops working everywhere. Only a desktop
/// (a `full` key) makes kits. `at` is the wall clock, in seconds since 1970.
pub fn make(store: &Store, key: &DeviceKey, at: u64) -> Result<Made, String> {
    if roster::scope_of(store, key.id())? != Some(Scope::Full) {
        return Err("only a desktop makes a recovery kit".to_owned());
    }
    let kit = Kit::generate()?;
    let fleet_key = kit.fleet();
    let before = live(store)?;
    let generation = before.as_ref().map_or(0, |l| l.generation) + 1;
    let vouches = full_devices(store)?
        .into_iter()
        .map(|(device, sign)| fleet_key.vouch(&device, &sign))
        .collect();
    let mut fleet = Fleet {
        v: VERSION,
        generation,
        device: fleet_key.device(),
        key: fleet_key.key_id(),
        sign: fleet_key.public_b64(),
        by: store.device()?,
        by_key: key.id().to_owned(),
        at,
        vouches,
        sig: String::new(),
        proof: String::new(),
    };
    fleet.sig = key.sign_b64(&fleet.signed_bytes());
    fleet.proof = fleet_key.sign_b64(&fleet.signed_bytes());
    write_seed(store, &kit)?;
    let retired = take_fleet(store, &fleet)?;
    roster::record(
        store,
        &Note::Fleet {
            fleet: fleet.clone(),
        },
    )?;
    {
        let conn = store.open()?;
        conn.execute(
            "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, '', 'kit-made', NULL, ?2)",
            params![
                now() as i64,
                if retired.is_some() {
                    "A new recovery kit was made; the old kit stopped working"
                } else {
                    "A recovery kit was made"
                }
            ],
        )
        .map_err(err)?;
    }
    let _ = crate::ledger::flush(store);
    Ok(Made {
        kit,
        fleet,
        retired,
    })
}

/// Renews the live kit's vouches for the desktops still trusted here (L5.18, after a removal): the
/// same fleet key and generation, so the printed kit keeps working, but a removed desktop is no
/// longer vouched for, so a backup it made can't be restored from and it can't get a new vouch.
/// Only a desktop that holds the kit's seed can do it; returns none on any other. The new record
/// goes to every desktop as a [`Fleet`] note.
pub fn revouch(store: &Store, key: &DeviceKey, at: u64) -> Result<Option<Fleet>, String> {
    let Some(kit) = current(store)? else {
        return Ok(None);
    };
    let Some(before) = live(store)? else {
        return Ok(None);
    };
    let fleet_key = kit.fleet();
    let kept_at: i64 = {
        let conn = store.open()?;
        conn.query_row(
            "SELECT at FROM fleet_keys WHERE key = ?1",
            [&before.key],
            |r| r.get(0),
        )
        .map_err(err)?
    };
    let mut fleet = Fleet {
        v: VERSION,
        generation: before.generation,
        device: fleet_key.device(),
        key: fleet_key.key_id(),
        sign: fleet_key.public_b64(),
        by: store.device()?,
        by_key: key.id().to_owned(),
        // Never older than the record it replaces.
        at: at.max(kept_at.max(0) as u64),
        vouches: full_devices(store)?
            .into_iter()
            .map(|(device, sign)| fleet_key.vouch(&device, &sign))
            .collect(),
        sig: String::new(),
        proof: String::new(),
    };
    fleet.sig = key.sign_b64(&fleet.signed_bytes());
    fleet.proof = fleet_key.sign_b64(&fleet.signed_bytes());
    take_fleet(store, &fleet)?;
    roster::record(
        store,
        &Note::Fleet {
            fleet: fleet.clone(),
        },
    )?;
    Ok(Some(fleet))
}

/// Every trusted desktop key: its device and public key.
fn full_devices(store: &Store) -> Result<Vec<(String, String)>, String> {
    let conn = store.open()?;
    let mut stmt = conn
        .prepare(
            "SELECT device, public FROM lease_keys WHERE removed = 0 AND scope = 'full'
             AND key NOT LIKE '%-interim' ORDER BY rowid",
        )
        .map_err(err)?;
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)
}

/// Makes `fleet` the live key here, retiring any lower generation. Returns the device id of the
/// key it retired. A fleet key of a generation this hub has already passed is refused.
fn take_fleet(store: &Store, fleet: &Fleet) -> Result<Option<String>, String> {
    let mut conn = store.open()?;
    let tx = conn.transaction().map_err(err)?;
    let known: Option<String> = tx
        .query_row(
            "SELECT state FROM fleet_keys WHERE key = ?1",
            [&fleet.key],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    if known.as_deref() == Some("retired") {
        return Err(format!(
            "{}: this recovery kit was replaced by a newer one",
            fleet.device
        ));
    }
    // The same key again, with its vouches renewed after a removal (L5.18): only a newer record
    // replaces the one kept, so a late copy of the old one can't bring a removed desktop back.
    if known.as_deref() == Some("live") {
        let kept: i64 = tx
            .query_row(
                "SELECT at FROM fleet_keys WHERE key = ?1",
                [&fleet.key],
                |r| r.get(0),
            )
            .map_err(err)?;
        if (fleet.at as i64) < kept {
            tx.commit().map_err(err)?;
            return Ok(None);
        }
    }
    let top: Option<i64> = tx
        .query_row("SELECT MAX(gen) FROM fleet_keys", [], |r| r.get(0))
        .map_err(err)?;
    if known.is_none() && top.is_some_and(|g| g as u64 >= fleet.generation) && fleet.generation > 0
    {
        return Err(format!(
            "{}: an older recovery kit than the one in use",
            fleet.device
        ));
    }
    let retired: Option<String> = tx
        .query_row(
            "SELECT device FROM fleet_keys WHERE state = 'live' AND key != ?1
             ORDER BY gen DESC LIMIT 1",
            [&fleet.key],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    tx.execute(
        "UPDATE fleet_keys SET state = 'retired' WHERE state = 'live' AND key != ?1",
        [&fleet.key],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT OR REPLACE INTO fleet_keys (key, device, public, gen, state, at, json)
         VALUES (?1, ?2, ?3, ?4, 'live', ?5, ?6)",
        params![
            fleet.key,
            fleet.device,
            fleet.sign,
            fleet.generation as i64,
            fleet.at as i64,
            serde_json::to_string(fleet).map_err(|e| e.to_string())?
        ],
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(retired)
}

/// Applies a [`Fleet`] note from another desktop: checked against its signer, who must be a desktop
/// this hub trusts, and against the fleet key's own signature.
pub(crate) fn apply_fleet(store: &Store, fleet: &Fleet) -> Result<Option<String>, String> {
    if fleet.v != VERSION {
        return Err(format!("kit version {} isn't known here", fleet.v));
    }
    let sign = roster::key_bytes(&fleet.sign)?;
    if !fleet.device.starts_with(FLEET_PREFIX)
        || device_key::key_id(&fleet.device, &sign) != fleet.key
    {
        return Err(format!("{}: not a fleet key", fleet.device));
    }
    let by = match roster::scope_of(store, &fleet.by_key)? {
        Some(Scope::Full) => roster::public_of(store, &fleet.by, &fleet.by_key)?,
        _ => None,
    }
    .ok_or_else(|| format!("{}: may not make a recovery kit", fleet.by_key))?;
    roster::check_sig(&by, &fleet.signed_bytes(), &fleet.sig)?;
    roster::check_sig(&fleet.sign, &fleet.signed_bytes(), &fleet.proof)?;
    let renewed = live(store)?.is_some_and(|l| l.key == fleet.key);
    let retired = take_fleet(store, fleet)?;
    if renewed {
        // The same kit, vouching for fewer desktops after a removal (L5.18).
        return Ok(retired);
    }
    let conn = store.open()?;
    conn.execute(
        "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, '', 'kit-made', NULL, ?2)",
        params![
            now() as i64,
            format!(
                "{} made a new recovery kit; the old kit stopped working",
                fleet.by
            )
        ],
    )
    .map_err(err)?;
    Ok(retired)
}

/// Takes in a kit on a desktop restored from it: the fleet key becomes the live one here, the seed
/// is kept (so this desktop can show the kit again), and this desktop gets a roster entry signed by
/// the fleet key. The entry is recorded as a join, so every desktop lists it with the 24-hour undo.
/// Returns the entry. `at` is the wall clock, in seconds since 1970.
pub fn adopt(store: &Store, kit: &Kit, name: &str, at: u64) -> Result<Entry, String> {
    let fleet_key = kit.fleet();
    let key = DeviceKey::load(store)?;
    let me = store.device()?;
    // This hub knows the fleet key only from the kit: generation 0 until a newer note arrives.
    let mut fleet = Fleet {
        v: VERSION,
        generation: 0,
        device: fleet_key.device(),
        key: fleet_key.key_id(),
        sign: fleet_key.public_b64(),
        by: me.clone(),
        by_key: key.id().to_owned(),
        at,
        vouches: vec![fleet_key.vouch(&me, &key.public_b64())],
        sig: String::new(),
        proof: String::new(),
    };
    fleet.sig = key.sign_b64(&fleet.signed_bytes());
    fleet.proof = fleet_key.sign_b64(&fleet.signed_bytes());
    take_fleet(store, &fleet)?;
    write_seed(store, kit)?;
    let mut e = Entry {
        v: roster::VERSION,
        device: me.clone(),
        name: name.to_owned(),
        scope: Scope::Full,
        key: key.id().to_owned(),
        sign: key.public_b64(),
        link: None,
        by: fleet_key.device(),
        by_key: fleet_key.key_id(),
        at,
        sig: String::new(),
    };
    e.sig = fleet_key.sign_b64(&e.signed_bytes());
    roster::verify_entry(store, &e)?;
    roster::set_name(store, &key, name)?;
    roster::keep_entry(store, &e)?;
    roster::record(store, &Note::Join { entry: e.clone() })?;
    let conn = store.open()?;
    conn.execute(
        "INSERT INTO events (at, repo, kind, session, what) VALUES (?1, '', 'kit-restore', NULL, ?2)",
        params![
            now() as i64,
            "This desktop was restored from the recovery kit; every device is told"
        ],
    )
    .map_err(err)?;
    drop(conn);
    let _ = crate::ledger::flush(store);
    Ok(e)
}

// ---- Telling the desktops still around.

/// What a frame sealed by the fleet key holds: roster notes for a desktop that doesn't know the
/// restored device's key yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FleetFrame {
    pub v: u32,
    pub notes: Vec<Note>,
}

/// A frame from the fleet key to the desktop `to` (whose ed25519 public key is `to_public`),
/// carrying `notes`: how a restored desktop tells the others it joined.
pub fn announce(kit: &Kit, to: &str, to_public: &str, notes: &[Note]) -> Result<Vec<u8>, String> {
    let fk = kit.fleet();
    let plain = serde_json::to_vec(&FleetFrame {
        v: VERSION,
        notes: notes.to_vec(),
    })
    .map_err(|e| e.to_string())?;
    seal::seal(
        &fk.link_key(),
        &fk.device(),
        to,
        &seal::peer_public(to_public)?,
        &plain,
    )
}

/// Whether a frame says it comes from a fleet key.
pub fn from_fleet(frame: &[u8]) -> bool {
    seal::peek(frame).is_some_and(|(from, _)| from.starts_with(FLEET_PREFIX))
}

/// Opens a frame sealed by the live fleet key and applies its notes. Refused when the fleet key
/// isn't the live one here: a retired kit tells nobody anything.
pub fn receive_announce(store: &Store, frame: &[u8]) -> Result<Vec<roster::Applied>, String> {
    let me = store.device()?;
    let Some((from, _)) = seal::peek(frame) else {
        return Err("not a frame".to_owned());
    };
    let fleet = live(store)?
        .filter(|l| l.device == from)
        .ok_or_else(|| format!("{from}: not the recovery kit in use here"))?;
    let theirs = seal::peer_public(&fleet.public)?;
    let (_, plain) = seal::open(&LinkKey::load(store)?, &me, frame, |d| {
        (d == fleet.device).then_some(theirs)
    })?;
    let f: FleetFrame =
        serde_json::from_slice(&plain).map_err(|e| format!("a frame from the kit: {e}"))?;
    if f.v != VERSION {
        return Err(format!("kit version {} isn't known here", f.v));
    }
    f.notes.iter().map(|n| roster::apply(store, n)).collect()
}

// ---- A phone restoring from the kit.

/// What a phone sends to restore from the kit, through the relay's pairing meeting place: its keys
/// and name, sealed with a key from the kit. `e` is random, so two hellos never look alike.
pub fn phone_hello(kit: &Kit, me: &HelloBody, mailbox: &dyn Mailbox) -> Result<(), String> {
    let mut e = [0u8; 32];
    let mut n = [0u8; 12];
    getrandom::fill(&mut e).map_err(|x| format!("randomness: {x}"))?;
    getrandom::fill(&mut n).map_err(|x| format!("randomness: {x}"))?;
    mailbox.put(&pair::to_desktop(&kit.box_id()), &hello_msg(kit, me, e, n)?)
}

/// The hello's bytes, with its random parts given. For the shared test vector.
pub fn hello_msg(kit: &Kit, me: &HelloBody, e: [u8; 32], n: [u8; 12]) -> Result<Vec<u8>, String> {
    let (hello, _) = kit.box_keys();
    let body = pair::seal_with(
        &hello,
        &n,
        LABEL_HELLO,
        &kit.box_id(),
        &serde_json::to_vec(me).map_err(|x| x.to_string())?,
    )?;
    serde_json::to_vec(&Msg::Hello {
        v: pair::VERSION,
        e: b64u().encode(e),
        n: b64u().encode(n),
        b: b64u().encode(body),
    })
    .map_err(|x| x.to_string())
}

/// The desktop's welcome, read by the phone: its roster entry, checked against the desktop that
/// signed it. None while nothing has come.
pub fn phone_answer(kit: &Kit, mailbox: &dyn Mailbox) -> Result<Option<WelcomeBody>, String> {
    let (_, welcome) = kit.box_keys();
    for raw in mailbox.take(&pair::to_joiner(&kit.box_id()))? {
        let Ok(Msg::Welcome { n, b, .. }) = serde_json::from_slice::<Msg>(&raw) else {
            continue;
        };
        let (Ok(n), Ok(b)) = (b64u().decode(&n), b64u().decode(&b)) else {
            continue;
        };
        let Ok(n) = <[u8; 12]>::try_from(n) else {
            continue;
        };
        let plain = pair::open_with(&welcome, &n, LABEL_WELCOME, &kit.box_id(), &b)?;
        let w: WelcomeBody =
            serde_json::from_slice(&plain).map_err(|_| "the desktop's answer is damaged")?;
        if let (Some(by), Some(you)) = (&w.by, &w.you) {
            roster::check_sig(&by.sign, &you.signed_bytes(), &you.sig)?;
        }
        return Ok(Some(w));
    }
    Ok(None)
}

/// On the desktop that holds the kit: reads phones' restore hellos and signs each phone in, as
/// pairing does (scope `phone`, a join every desktop lists with its 24-hour undo). Returns the
/// entries, for the caller to admit each phone to the relay workspace.
pub fn serve(
    store: &Store,
    key: &DeviceKey,
    mailbox: &dyn Mailbox,
    at: u64,
) -> Result<Vec<Entry>, String> {
    let Some(kit) = current(store)? else {
        return Ok(Vec::new());
    };
    let (hello, welcome) = kit.box_keys();
    let id = kit.box_id();
    let mut out = Vec::new();
    for raw in mailbox.take(&pair::to_desktop(&id))? {
        let Ok(Msg::Hello { n, b, .. }) = serde_json::from_slice::<Msg>(&raw) else {
            continue;
        };
        let (Ok(n), Ok(b)) = (b64u().decode(&n), b64u().decode(&b)) else {
            continue;
        };
        let Ok(n) = <[u8; 12]>::try_from(n) else {
            continue;
        };
        // Only a holder of the kit could have sealed it; anything else is dropped unread.
        let Ok(plain) = pair::open_with(&hello, &n, LABEL_HELLO, &id, &b) else {
            continue;
        };
        let Ok(me) = serde_json::from_slice::<HelloBody>(&plain) else {
            continue;
        };
        if me.kind != Scope::Phone {
            continue;
        }
        let mut dev = [0u8; 8];
        getrandom::fill(&mut dev).map_err(|e| format!("randomness: {e}"))?;
        let device = format!("p-{}", hex(&dev));
        let sign = roster::key_bytes(&me.sign)?;
        let link = me.link.as_deref().map(roster::key_bytes).transpose()?;
        let e = roster::issue(
            store,
            key,
            &device,
            &me.name,
            Scope::Phone,
            &sign,
            link.as_ref(),
            at,
        )?;
        roster::admit(store, &e, true)?;
        roster::record(store, &Note::Join { entry: e.clone() })?;
        let body = WelcomeBody {
            ok: true,
            by: Some(Sponsor {
                device: store.device()?,
                name: roster::devices(store)?
                    .into_iter()
                    .find(|d| d.key == key.id())
                    .and_then(|d| d.name)
                    .unwrap_or_else(|| "This desktop".to_owned()),
                key: key.id().to_owned(),
                sign: key.public_b64(),
            }),
            you: Some(e.clone()),
            roster: roster::vouch_all(store, key, at)?,
            epoch: crate::lease::epoch(store)?,
            // The relay link this desktop saved (L5.11's `relay-link.json`: addresses, workspace,
            // the relay's identity; no secret), so the phone app (L5.14) signs in to it.
            relay_link: std::fs::read_to_string(store.dir().join("relay-link.json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok()),
        };
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).map_err(|x| format!("randomness: {x}"))?;
        let sealed = pair::seal_with(
            &welcome,
            &nonce,
            LABEL_WELCOME,
            &id,
            &serde_json::to_vec(&body).map_err(|x| x.to_string())?,
        )?;
        mailbox.put(
            &pair::to_joiner(&id),
            &serde_json::to_vec(&Msg::Welcome {
                v: pair::VERSION,
                n: b64u().encode(nonce),
                b: b64u().encode(sealed),
            })
            .map_err(|x| x.to_string())?,
        )?;
        out.push(e);
    }
    Ok(out)
}

// ---- Backups for the kit.

/// A git bundle of the workspace at `repo` (every branch and tag, and `HEAD`), wrapped with this
/// desktop's vouch from the live fleet key, ready to seal for the fleet key. A desktop the fleet
/// key hasn't vouched for gets a vouch now if it holds the kit; otherwise it can't make one.
pub fn backup_bytes(store: &Store, repo: &Path) -> Result<Vec<u8>, String> {
    let me = store.device()?;
    let key = DeviceKey::load(store)?;
    let fleet = live(store)?.ok_or("there is no recovery kit yet")?;
    let vouch = match fleet
        .vouches
        .iter()
        .find(|v| v.device == me && v.sign == key.public_b64())
    {
        Some(v) => v.clone(),
        None => current(store)?
            .ok_or("the recovery kit hasn't vouched for this desktop yet")?
            .fleet()
            .vouch(&me, &key.public_b64()),
    };
    let out = Command::new("git")
        .args(["bundle", "create", "-", "HEAD", "--all"])
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git couldn't bundle the workspace: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let mut bytes = BACKUP_MAGIC.to_vec();
    bytes.extend_from_slice(&serde_json::to_vec(&vouch).map_err(|e| e.to_string())?);
    bytes.push(b'\n');
    bytes.extend_from_slice(&out.stdout);
    Ok(bytes)
}

/// Checks a backup opened from `sender` (whose public key the relay listed as `sender_public`):
/// the fleet key must have vouched for exactly that device and key. Returns the git bundle.
pub fn open_backup<'a>(
    kit: &Kit,
    sender: &str,
    sender_public: &str,
    bytes: &'a [u8],
) -> Result<&'a [u8], String> {
    let rest = bytes
        .strip_prefix(BACKUP_MAGIC)
        .ok_or("not a backup for the recovery kit")?;
    let cut = rest
        .iter()
        .position(|b| *b == b'\n')
        .ok_or("a backup with no vouch")?;
    let vouch: Vouch =
        serde_json::from_slice(&rest[..cut]).map_err(|_| "a backup's vouch is damaged")?;
    let fk = kit.fleet();
    vouch.verify(&fk.device(), &fk.public_b64())?;
    if vouch.device != sender || vouch.sign != sender_public {
        return Err(format!(
            "a backup from {sender} carries another device's vouch"
        ));
    }
    Ok(&rest[cut + 1..])
}

/// Clones a git bundle into `dest`, which must not exist or be empty. The clone keeps no remote
/// pointing at the bundle. `remote`, when given, becomes its `origin`.
pub fn clone_bundle(bundle: &[u8], dest: &Path, remote: Option<&str>) -> Result<(), String> {
    if dest.exists()
        && std::fs::read_dir(dest)
            .map_err(|e| format!("{}: {e}", dest.display()))?
            .next()
            .is_some()
    {
        return Err(format!("{}: not an empty folder", dest.display()));
    }
    let tmp = tempfile_path(dest)?;
    std::fs::write(&tmp, bundle).map_err(|e| format!("the backup: {e}"))?;
    let r = (|| {
        git(None, &["bundle", "verify", &tmp.to_string_lossy()])?;
        git(
            None,
            &[
                "clone",
                "-q",
                &tmp.to_string_lossy(),
                &dest.to_string_lossy(),
            ],
        )?;
        git(Some(dest), &["remote", "remove", "origin"])?;
        if let Some(r) = remote {
            git(Some(dest), &["remote", "add", "origin", r])?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&tmp);
    r
}

/// Clones the workspace from its git remote into `dest`: the other way back, for a workspace with a
/// remote of its own. The person's own git sign-in reaches the remote.
pub fn clone_remote(remote: &str, dest: &Path) -> Result<(), String> {
    git(None, &["clone", "-q", remote, &dest.to_string_lossy()])
}

fn tempfile_path(near: &Path) -> Result<std::path::PathBuf, String> {
    let parent = near
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let mut r = [0u8; 6];
    getrandom::fill(&mut r).map_err(|e| format!("randomness: {e}"))?;
    Ok(parent.join(format!(".sy-kit-{}.bundle", hex(&r))))
}

fn git(dir: Option<&Path>, args: &[&str]) -> Result<(), String> {
    let mut c = Command::new("git");
    if let Some(d) = dir {
        c.current_dir(d);
    }
    let out = c.args(args).output().map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "git {}: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

// ---- Where the copies are (screen SY-74).

/// Where a copy of the kit is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "KitPlace")]
pub enum Place {
    /// Lockdown, over its local channel (L5.17).
    Lockdown,
    /// Printed on paper.
    Paper,
    /// The kit's file, saved somewhere safe.
    File,
    /// 1Password, through `op` (L5.17).
    OnePassword,
    /// Bitwarden or Vaultwarden, through `bw` (L5.17).
    Bitwarden,
}

impl Place {
    pub fn word(self) -> &'static str {
        match self {
            Place::Lockdown => "lockdown",
            Place::Paper => "paper",
            Place::File => "file",
            Place::OnePassword => "one-password",
            Place::Bitwarden => "bitwarden",
        }
    }

    pub fn parse(s: &str) -> Option<Place> {
        [
            Place::Lockdown,
            Place::Paper,
            Place::File,
            Place::OnePassword,
            Place::Bitwarden,
        ]
        .into_iter()
        .find(|p| p.word() == s)
    }

    /// A copy apart from every device and password manager: paper or a file.
    pub fn off_devices(self) -> bool {
        matches!(self, Place::Paper | Place::File)
    }
}

/// One copy of the live kit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "KitCopy")]
pub struct Copy {
    pub place: Place,
    /// When it was made, in seconds since 1970.
    #[ts(type = "number")]
    pub at: u64,
}

/// The kit as screen SY-74 shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "KitStatus")]
pub struct Status {
    /// There is a live kit.
    pub made: bool,
    /// When it was made, in seconds since 1970.
    #[ts(type = "number | null")]
    pub at: Option<u64>,
    /// The fleet key's device id.
    pub fleet: Option<String>,
    /// This desktop holds the kit, so it can show and print it.
    pub here: bool,
    /// Where its copies are.
    pub copies: Vec<Copy>,
    /// No copy apart from the devices yet: nothing printed or saved as a file.
    pub needs_copy: bool,
}

/// The kit's state: whether there is one, where its copies are.
pub fn status(store: &Store) -> Result<Status, String> {
    let Some(l) = live(store)? else {
        return Ok(Status {
            made: false,
            at: None,
            fleet: None,
            here: false,
            copies: Vec::new(),
            needs_copy: true,
        });
    };
    let at: Option<i64> = {
        let conn = store.open()?;
        conn.query_row("SELECT at FROM fleet_keys WHERE key = ?1", [&l.key], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?
    };
    let copies = copies(store, &l.key)?;
    Ok(Status {
        made: true,
        at: at.map(|a| a as u64),
        here: current(store)?.is_some(),
        needs_copy: !copies.iter().any(|c| c.place.off_devices()),
        fleet: Some(l.device),
        copies,
    })
}

fn copies(store: &Store, kit: &str) -> Result<Vec<Copy>, String> {
    let conn = store.open()?;
    let mut stmt = conn
        .prepare("SELECT place, at FROM kit_copies WHERE kit = ?1 ORDER BY at")
        .map_err(err)?;
    let rows = stmt
        .query_map([kit], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(rows
        .into_iter()
        .filter_map(|(p, at)| {
            Place::parse(&p).map(|place| Copy {
                place,
                at: at as u64,
            })
        })
        .collect())
}

/// Records a copy of the live kit kept at `place`. Copies of an older kit don't count.
pub fn mark_copy(store: &Store, place: Place, at: u64) -> Result<(), String> {
    let l = live(store)?.ok_or("there is no recovery kit yet")?;
    let conn = store.open()?;
    conn.execute(
        "INSERT OR REPLACE INTO kit_copies (kit, place, at) VALUES (?1, ?2, ?3)",
        params![l.key, place.word(), at as i64],
    )
    .map_err(err)?;
    Ok(())
}
