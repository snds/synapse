//! Pairing (Stage L item L5.13; plan 18 §6.5 "Sign-in: the phone is a paired device"; security
//! review LS13, LS14; exit test X15b): how a phone or another desktop joins this hub's devices,
//! with no account and no password.
//!
//! - **Only a desktop makes codes** ([`Offer::new`]). The joining side ([`join`]) has no way to
//!   make one. The code works once and expires in 120 seconds ([`TTL_MS`], timed on the steady
//!   clock).
//! - **The QR code** is a link to the phone web app: `<relay>/pair#1.<payload>`. Its payload holds
//!   the relay address, a one-time id, the desktop's temporary X25519 key and a 32-byte secret. It
//!   sits after `#`, so the relay serving the page never receives it.
//! - **The typed code** (no camera): eight characters, `7KQM-4XPD`, shown under the QR and typed on
//!   the joining device. Both sides stretch it with PBKDF2 ([`CODE_ITERS`]) into a mailbox id and a
//!   secret, so the relay can't work the code out from the mailbox it sees within the two
//!   minutes. The desktop leaves its temporary key in that mailbox, sealed with the secret.
//! - **The key exchange** is X25519 between two temporary keys, keyed by the secret through HKDF
//!   and bound to both keys and the id ([`keys`]). The joining device's first message is sealed
//!   with it (AES-256-GCM): a relay without the secret can neither read it nor stand in the middle.
//! - **The safety phrase** is four words from both temporary keys, the id and the secret
//!   ([`phrase_words`]). Both screens show them; the person confirms on the desktop
//!   ([`Offer::confirm`]). A code someone else scanned first shows different words, or none.
//! - **Scoped keys** (LS14). The desktop signs the joining device into the roster
//!   ([`crate::roster`]) with its own device key. A phone gets the `phone` scope: it sees sessions
//!   and approves, nothing more. No private key ever crosses: each device makes its own.
//! - **Everyone is told.** The join is recorded as a roster note that the transport carries to
//!   every other desktop, each of which lists it with a 24-hour undo ([`crate::roster::undo`]).
//! - **Messages** go through a [`Mailbox`] on the relay (L5.10 fills it with HTTPS; tests use
//!   [`crate::links::MemoryNet`]). Mailbox names are `pair-<id>-d` (to the desktop) and
//!   `pair-<id>-p` (to the joining device). The relay sees only sealed bytes.
//!
//! The phone side of the same protocol is in `pwa/src/pair/`, in the browser's own cryptography.
//! A shared test vector (`pwa/src/pair/vector.json`, written by this crate's tests) keeps the two
//! byte for byte the same.

use std::sync::OnceLock;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::device_key::DeviceKey;
use crate::links::Mailbox;
use crate::roster::{self, Entry, Note, Scope};
use crate::steady::Tick;
use crate::store::Store;

/// How long a code works, in milliseconds.
pub const TTL_MS: u64 = 120_000;
/// How long the desktop waits for "Matches" once the words show, in milliseconds.
pub const CONFIRM_MS: u64 = 300_000;
/// PBKDF2-SHA256 rounds for the typed code.
pub const CODE_ITERS: u32 = 100_000;
/// The protocol's version.
pub const VERSION: u32 = 1;
/// The typed code's characters: Crockford's base 32 (no I, L, O or U).
pub const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// The path of the phone web app's pairing page, under the relay's address.
pub const PAGE: &str = "/pair";

const LABEL_OFFER: &str = "sy-pair-v1 offer";
const LABEL_HELLO: &str = "sy-pair-v1 hello";
const LABEL_WELCOME: &str = "sy-pair-v1 welcome";
const LABEL_PHRASE: &str = "sy-pair-v1 phrase";
const CODE_SALT: &str = "sy-pair-v1 code";

/// The 256 words the safety phrase is drawn from, one per byte.
pub fn words() -> &'static [&'static str] {
    static W: OnceLock<Vec<&'static str>> = OnceLock::new();
    W.get_or_init(|| include_str!("pair/words.txt").lines().collect())
}

fn b64u() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| format!("randomness: {e}"))?;
    Ok(b)
}

fn arr<const N: usize>(s: &str, what: &str) -> Result<[u8; N], String> {
    b64u()
        .decode(s)
        .ok()
        .and_then(|b| <[u8; N]>::try_from(b).ok())
        .ok_or_else(|| format!("{what} is malformed"))
}

// ---- The cryptography, as plain functions (the phone's code mirrors each one).

/// A typed code in its plain form: eight characters of [`ALPHABET`], upper case, no dash. `O` is
/// read as `0`, `I` and `L` as `1`.
pub fn normalize_code(code: &str) -> Option<String> {
    let s: String = code
        .chars()
        .filter(|c| !matches!(c, '-' | ' '))
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect();
    (s.len() == 8 && s.bytes().all(|b| ALPHABET.contains(&b))).then_some(s)
}

/// A typed code's mailbox id and secret: PBKDF2-SHA256 over the plain code, 48 bytes, split.
pub fn code_keys(code: &str) -> Result<([u8; 16], [u8; 32]), String> {
    let plain = normalize_code(code).ok_or("a code is eight letters and digits")?;
    let mut out = [0u8; 48];
    pbkdf2::pbkdf2_hmac::<Sha256>(plain.as_bytes(), CODE_SALT.as_bytes(), CODE_ITERS, &mut out);
    let mut id = [0u8; 16];
    let mut psk = [0u8; 32];
    id.copy_from_slice(&out[..16]);
    psk.copy_from_slice(&out[16..]);
    Ok((id, psk))
}

/// What both sides bind the exchange to: the id and both temporary keys.
pub fn transcript(id: &[u8; 16], desktop: &[u8; 32], joiner: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"sy-pair-v1\0");
    h.update(id);
    h.update(desktop);
    h.update(joiner);
    h.finalize().into()
}

/// The keys from one exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    pub hello: [u8; 32],
    pub welcome: [u8; 32],
    pub phrase: [u8; 4],
}

fn hkdf(salt: &[u8], ikm: &[u8], label: &str, ctx: &[u8], out: &mut [u8]) -> Result<(), String> {
    let mut info = label.as_bytes().to_vec();
    info.extend_from_slice(ctx);
    Hkdf::<Sha256>::new(Some(salt), ikm)
        .expand(&info, out)
        .map_err(|_| "a key couldn't be made".to_owned())
}

/// The exchange's keys: HKDF-SHA256 with the secret as salt over the Diffie-Hellman result, each
/// bound to the transcript.
pub fn keys(psk: &[u8; 32], dh: &[u8; 32], th: &[u8; 32]) -> Result<Keys, String> {
    let mut k = Keys {
        hello: [0; 32],
        welcome: [0; 32],
        phrase: [0; 4],
    };
    hkdf(psk, dh, LABEL_HELLO, th, &mut k.hello)?;
    hkdf(psk, dh, LABEL_WELCOME, th, &mut k.welcome)?;
    hkdf(psk, dh, LABEL_PHRASE, th, &mut k.phrase)?;
    Ok(k)
}

/// The key the desktop seals its offer with, for the typed code.
pub fn offer_key(psk: &[u8; 32], id: &[u8; 16]) -> Result<[u8; 32], String> {
    let mut k = [0u8; 32];
    hkdf(b"sy-pair-v1", psk, LABEL_OFFER, id, &mut k)?;
    Ok(k)
}

/// Words for any bytes, one per byte, from the same list (the recovery kit's 24, L5.15).
pub fn phrase_words_all(bytes: &[u8]) -> Vec<String> {
    bytes
        .iter()
        .map(|b| words()[*b as usize].to_owned())
        .collect()
}

/// The safety phrase: four words, one per byte.
pub fn phrase_words(p: &[u8; 4]) -> Vec<String> {
    p.iter().map(|b| words()[*b as usize].to_owned()).collect()
}

fn aad(label: &str, id: &[u8; 16]) -> Vec<u8> {
    let mut a = label.as_bytes().to_vec();
    a.extend_from_slice(id);
    a
}

/// AES-256-GCM.
pub fn seal_with(
    key: &[u8; 32],
    nonce: &[u8; 12],
    label: &str,
    id: &[u8; 16],
    plain: &[u8],
) -> Result<Vec<u8>, String> {
    Aes256Gcm::new_from_slice(key)
        .map_err(|_| "a key is malformed".to_owned())?
        .encrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: plain,
                aad: &aad(label, id),
            },
        )
        .map_err(|_| "a message couldn't be sealed".to_owned())
}

pub fn open_with(
    key: &[u8; 32],
    nonce: &[u8; 12],
    label: &str,
    id: &[u8; 16],
    body: &[u8],
) -> Result<Vec<u8>, String> {
    Aes256Gcm::new_from_slice(key)
        .map_err(|_| "a key is malformed".to_owned())?
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: body,
                aad: &aad(label, id),
            },
        )
        .map_err(|_| "a message doesn't open: another code, or changed on the way".to_owned())
}

fn dh(secret: &StaticSecret, theirs: &[u8; 32]) -> Result<[u8; 32], String> {
    let s = secret.diffie_hellman(&PublicKey::from(*theirs));
    if !s.was_contributory() {
        return Err("the key exchange is degenerate".to_owned());
    }
    Ok(*s.as_bytes())
}

// ---- The wire.

/// One message through the relay's mailbox. Binary fields are base64url.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Msg {
    /// The desktop's temporary key, sealed with the typed code's secret.
    Offer { v: u32, n: String, b: String },
    /// The joining device's temporary key in the clear, and what it is, sealed.
    Hello {
        v: u32,
        e: String,
        n: String,
        b: String,
    },
    /// The desktop's answer, sealed.
    Welcome { v: u32, n: String, b: String },
    /// The joining device gave up ("Words don't match").
    Cancel { v: u32 },
}

impl Msg {
    fn bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// The desktop's offer, once opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferBody {
    /// The desktop's temporary key, base64url.
    pub k: String,
    /// The desktop's name.
    pub n: String,
    /// The workspace's name.
    pub w: String,
}

/// What the joining device says about itself, sealed in its hello.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelloBody {
    pub kind: Scope,
    pub name: String,
    /// A desktop's own device id. A phone gets one from the desktop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// Its ed25519 public key, base64.
    pub sign: String,
    /// A phone's X25519 public key, base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

/// The desktop that added a device, as the welcome names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sponsor {
    pub device: String,
    pub name: String,
    pub key: String,
    /// Its ed25519 public key, base64.
    pub sign: String,
}

/// The desktop's answer, once opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WelcomeBody {
    /// Whether the person confirmed the words.
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Sponsor>,
    /// The joining device's roster entry, signed by `by`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub you: Option<Entry>,
    /// Every trusted device, vouched for by `by`.
    #[serde(default)]
    pub roster: Vec<Entry>,
    /// The fleet's key epoch.
    #[serde(default)]
    pub epoch: u64,
    /// The pairing desktop's relay link (`sy_relay::link::LinkRecord`: addresses, the relay's
    /// workspace and identity; no secret), so a desktop that joins signs in to the same relay by
    /// itself (`link::adopt`). Opaque here: the hub doesn't depend on the relay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_link: Option<serde_json::Value>,
}

/// The mailbox to the desktop.
pub fn to_desktop(id: &[u8; 16]) -> String {
    format!("pair-{}-d", b64u().encode(id))
}

/// The mailbox to the joining device.
pub fn to_joiner(id: &[u8; 16]) -> String {
    format!("pair-{}-p", b64u().encode(id))
}

/// What the QR code's link holds after `#1.`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkBody {
    /// The relay's address.
    pub r: String,
    /// The one-time id.
    pub i: String,
    /// The desktop's temporary key.
    pub k: String,
    /// The secret.
    pub s: String,
    /// The desktop's name.
    pub n: String,
    /// The workspace's name.
    pub w: String,
}

/// The path of the phone web app's sign-in page (L5.16, D260), under the relay's address.
pub const SIGNIN_PAGE: &str = "/signin";

/// A sign-in request (L5.16, D260): the reverse of a pairing code. A device that isn't paired (a
/// phone whose passkey path failed, or a new browser) makes one and shows it as a QR code for
/// `<relay>/signin#1.<payload>`. A desktop that reads it answers with [`Offer::answering`], and
/// from there it runs as a typed code does: the device reads the desktop's sealed offer, answers,
/// both show the four words, and the person confirms on the desktop. The request grants nothing
/// by itself: only a desktop's "Matches" adds a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The relay whose meeting place the device is watching.
    pub relay: String,
    /// The one-time id: the meeting place's mailbox names come from it.
    pub id: [u8; 16],
    pub(crate) psk: [u8; 32],
    /// What the device calls itself, as it asks to be named.
    pub name: String,
}

/// What a sign-in request's link holds after `#1.`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestBody {
    /// The relay's address.
    pub r: String,
    /// The one-time id.
    pub i: String,
    /// The secret.
    pub s: String,
    /// The device's name.
    pub n: String,
}

impl Request {
    /// A new request from a device that isn't paired. Fresh id and secret each time.
    pub fn generate(relay: &str, name: &str) -> Result<Request, String> {
        Ok(Request {
            relay: relay.trim_end_matches('/').to_owned(),
            id: random()?,
            psk: random()?,
            name: name.to_owned(),
        })
    }

    /// The QR code's link: the sign-in page on the relay, with the request after `#`.
    pub fn link(&self) -> String {
        let body = RequestBody {
            r: self.relay.clone(),
            i: b64u().encode(self.id),
            s: b64u().encode(self.psk),
            n: self.name.clone(),
        };
        let json = serde_json::to_vec(&body).unwrap_or_default();
        format!("{}{SIGNIN_PAGE}#1.{}", self.relay, b64u().encode(json))
    }

    /// What the asking device holds while it waits: a ticket like a typed code's, whose
    /// desktop key comes from the desktop's sealed offer.
    pub fn ticket(&self) -> Ticket {
        Ticket {
            relay: self.relay.clone(),
            id: self.id,
            psk: self.psk,
            desktop: None,
            name: None,
            workspace: None,
        }
    }
}

/// Reads a sign-in request's link (`<relay>/signin#1.<payload>`), from anywhere in `text`.
pub fn parse_request(text: &str) -> Result<Request, String> {
    let marker = format!("{SIGNIN_PAGE}#1.");
    let at = text.find(&marker).ok_or("not a sign-in link")?;
    let rest = &text[at + marker.len()..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
        .unwrap_or(rest.len());
    let json = b64u()
        .decode(&rest[..end])
        .map_err(|_| "the sign-in link is damaged")?;
    let b: RequestBody =
        serde_json::from_slice(&json).map_err(|_| "the sign-in link is damaged")?;
    let relay = b.r.trim_end_matches('/').to_owned();
    if !(relay.starts_with("https://") || relay.starts_with("http://")) {
        return Err("the sign-in link names no relay".to_owned());
    }
    let name = b.n.trim();
    if name.is_empty()
        || name.chars().count() > roster::NAME_MAX
        || name.chars().any(char::is_control)
    {
        return Err("the sign-in link's device name isn't usable".to_owned());
    }
    Ok(Request {
        relay,
        id: arr(&b.i, "the link's id")?,
        psk: arr(&b.s, "the link's secret")?,
        name: name.to_owned(),
    })
}

// ---- The desktop's side.

/// Where a pairing stands on the desktop, for screen SY-73.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "PairStage")]
pub enum Stage {
    /// The code shows; nothing has scanned it.
    Waiting,
    /// A device answered; the words show, waiting on "Matches".
    Words,
    /// Matched: the device is in the roster.
    Paired,
    /// "Don't match": nothing was shared.
    Declined,
    /// The code ran out, or the words waited too long.
    Expired,
    /// Stopped here, or by the joining device.
    Cancelled,
}

/// A pairing, as screen SY-73 shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "PairState")]
pub struct OfferView {
    /// The pairing's id (the QR's one-time id).
    pub id: String,
    pub stage: Stage,
    /// The QR code's link; none once it can't be used.
    pub link: Option<String>,
    /// The typed code, `XXXX-XXXX`; none once it can't be used.
    pub code: Option<String>,
    /// Seconds left on the code, or on the wait for "Matches".
    #[ts(type = "number")]
    pub seconds_left: u64,
    /// The four words, once a device answered.
    pub words: Option<Vec<String>>,
    /// The joining device's name and kind, once it answered.
    pub joining: Option<String>,
    pub scope: Option<Scope>,
    /// The device id it was given, once paired.
    pub device: Option<String>,
    /// Answers refused, in a sentence each: a replayed or expired code, another code.
    pub refused: Vec<String>,
}

struct Heard {
    id: [u8; 16],
    keys: Keys,
    body: HelloBody,
    at: Tick,
}

/// A pairing code this desktop made. Its secrets live only in memory, for one pairing.
pub struct Offer {
    qr_id: [u8; 16],
    secret: [u8; 32],
    code: String,
    code_id: [u8; 16],
    code_psk: [u8; 32],
    eph: StaticSecret,
    eph_pub: [u8; 32],
    relay: String,
    name: String,
    workspace: String,
    made: Tick,
    stage: Stage,
    heard: Option<Heard>,
    device: Option<String>,
    refused: Vec<String>,
    relay_link: Option<serde_json::Value>,
    /// Made to answer a sign-in request: no QR code or typed code of its own to show.
    answering: bool,
}

impl Offer {
    /// Hands this desktop's relay link to the device that joins, in the sealed welcome.
    pub fn with_relay_link(mut self, link: serde_json::Value) -> Offer {
        self.relay_link = Some(link);
        self
    }

    /// Makes a pairing code on this desktop, and leaves the desktop's sealed offer in the typed
    /// code's mailbox. Only a hub whose own key has the full scope makes one (LS13).
    pub fn new(
        store: &Store,
        mailbox: &dyn Mailbox,
        relay: &str,
        workspace: &str,
        t: Tick,
    ) -> Result<Offer, String> {
        let code: String = random::<8>()?
            .iter()
            .map(|b| ALPHABET[(*b & 31) as usize] as char)
            .collect();
        let (code_id, code_psk) = code_keys(&code)?;
        Offer::make(store, mailbox, relay, workspace, t, code, code_id, code_psk)
    }

    /// Answers a sign-in request (L5.16, D260): a device that isn't paired shows a QR code for
    /// `<relay>/signin#1.<request>`, and this desktop read it (scanned, pasted, or handed on by
    /// the relay after single sign-on). The desktop leaves its sealed offer under the request's
    /// id, sealed with the request's secret, exactly as for a typed code; the device then answers
    /// as it would a typed code, both show the four words, and the person confirms here.
    /// Only a desktop answers one (LS13). The offer has no QR code or typed code of its own.
    pub fn answering(
        store: &Store,
        mailbox: &dyn Mailbox,
        request: &Request,
        workspace: &str,
        t: Tick,
    ) -> Result<Offer, String> {
        let mut o = Offer::make(
            store,
            mailbox,
            &request.relay,
            workspace,
            t,
            String::new(),
            request.id,
            request.psk,
        )?;
        o.answering = true;
        Ok(o)
    }

    #[allow(clippy::too_many_arguments)]
    fn make(
        store: &Store,
        mailbox: &dyn Mailbox,
        relay: &str,
        workspace: &str,
        t: Tick,
        code: String,
        code_id: [u8; 16],
        code_psk: [u8; 32],
    ) -> Result<Offer, String> {
        let key = DeviceKey::load(store)?;
        if !roster::allows(store, key.id(), roster::Ability::AddDevices)? {
            return Err("only a desktop makes pairing codes".to_owned());
        }
        let name = this_name(store, &key)?;
        let relay = relay.trim_end_matches('/').to_owned();
        if !(relay.starts_with("https://") || relay.starts_with("http://")) {
            return Err("the relay's address starts with https://".to_owned());
        }
        let eph = StaticSecret::from(random::<32>()?);
        let eph_pub = PublicKey::from(&eph).to_bytes();
        let o = Offer {
            qr_id: random()?,
            secret: random()?,
            code,
            code_id,
            code_psk,
            eph,
            eph_pub,
            relay,
            name,
            workspace: workspace.to_owned(),
            made: t,
            stage: Stage::Waiting,
            heard: None,
            device: None,
            refused: Vec::new(),
            relay_link: None,
            answering: false,
        };
        let body = OfferBody {
            k: b64u().encode(o.eph_pub),
            n: o.name.clone(),
            w: o.workspace.clone(),
        };
        let nonce: [u8; 12] = random()?;
        let sealed = seal_with(
            &offer_key(&o.code_psk, &o.code_id)?,
            &nonce,
            LABEL_OFFER,
            &o.code_id,
            &serde_json::to_vec(&body).map_err(|e| e.to_string())?,
        )?;
        let msg = Msg::Offer {
            v: VERSION,
            n: b64u().encode(nonce),
            b: b64u().encode(sealed),
        };
        mailbox.put(&to_joiner(&o.code_id), &msg.bytes())?;
        Ok(o)
    }

    /// The QR code's link.
    pub fn link(&self) -> String {
        let body = LinkBody {
            r: self.relay.clone(),
            i: b64u().encode(self.qr_id),
            k: b64u().encode(self.eph_pub),
            s: b64u().encode(self.secret),
            n: self.name.clone(),
            w: self.workspace.clone(),
        };
        let json = serde_json::to_vec(&body).unwrap_or_default();
        format!("{}{PAGE}#1.{}", self.relay, b64u().encode(json))
    }

    /// The typed code, `XXXX-XXXX`.
    pub fn code(&self) -> String {
        format!("{}-{}", &self.code[..4], &self.code[4..])
    }

    pub fn id(&self) -> String {
        b64u().encode(self.qr_id)
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The four words, once a device answered.
    pub fn words(&self) -> Option<Vec<String>> {
        self.heard.as_ref().map(|h| phrase_words(&h.keys.phrase))
    }

    /// Answers refused so far.
    pub fn refused(&self) -> &[String] {
        &self.refused
    }

    /// Reads the mailboxes and moves on: a valid answer shows the words; a late one, a second one
    /// or one sealed for another code is refused. Times run on the steady clock.
    pub fn poll(&mut self, mailbox: &dyn Mailbox, t: Tick) -> Result<Stage, String> {
        self.tick(t);
        for (id, psk) in [(self.qr_id, self.secret), (self.code_id, self.code_psk)] {
            for frame in mailbox.take(&to_desktop(&id))? {
                match serde_json::from_slice::<Msg>(&frame) {
                    Ok(Msg::Hello { v, e, n, b }) => {
                        if let Err(why) = self.hello(&id, &psk, v, &e, &n, &b, t) {
                            self.refused.push(why);
                        }
                    }
                    Ok(Msg::Cancel { .. }) if self.stage == Stage::Words => {
                        self.stage = Stage::Cancelled;
                    }
                    Ok(_) => {}
                    Err(_) => self
                        .refused
                        .push("a message that isn't pairing's".to_owned()),
                }
            }
        }
        Ok(self.stage)
    }

    fn tick(&mut self, t: Tick) {
        let over = |from: Tick, ms: u64| t.since(from).is_none_or(|e| e > ms);
        match self.stage {
            Stage::Waiting if over(self.made, TTL_MS) => self.stage = Stage::Expired,
            Stage::Words if self.heard.as_ref().is_some_and(|h| over(h.at, CONFIRM_MS)) => {
                self.stage = Stage::Expired
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hello(
        &mut self,
        id: &[u8; 16],
        psk: &[u8; 32],
        v: u32,
        e: &str,
        n: &str,
        b: &str,
        t: Tick,
    ) -> Result<(), String> {
        match self.stage {
            Stage::Waiting => {}
            Stage::Expired => return Err("an answer came after the code expired".to_owned()),
            _ => return Err("an answer to a code that was used already: a replay".to_owned()),
        }
        if v != VERSION {
            return Err(format!("pairing version {v} isn't known here"));
        }
        let joiner: [u8; 32] = arr(e, "a temporary key")?;
        let th = transcript(id, &self.eph_pub, &joiner);
        let k = keys(psk, &dh(&self.eph, &joiner)?, &th)?;
        let plain = open_with(
            &k.hello,
            &arr(n, "a nonce")?,
            LABEL_HELLO,
            id,
            &b64u().decode(b).map_err(|_| "a message is malformed")?,
        )?;
        let body: HelloBody =
            serde_json::from_slice(&plain).map_err(|e| format!("a hello: {e}"))?;
        roster::key_bytes(&body.sign)?;
        if let Some(l) = &body.link {
            roster::key_bytes(l)?;
        }
        match (body.kind, &body.device) {
            (Scope::Full, Some(d)) if crate::stream::token(d) => {}
            (Scope::Full, _) => return Err("a desktop names its device id".to_owned()),
            (Scope::Phone, None) => {}
            (Scope::Phone, Some(_)) => return Err("a phone's id comes from the desktop".to_owned()),
        }
        // Used now: any later answer to this code, on either path, is refused.
        self.stage = Stage::Words;
        self.heard = Some(Heard {
            id: *id,
            keys: k,
            body,
            at: t,
        });
        Ok(())
    }

    /// The person's answer to "Do the words match?". With a match, the device joins the roster
    /// with its scope, the join is listed with its 24-hour undo and told to every other desktop,
    /// and the device is sent its roster entry. Without, it is told no and nothing is shared.
    pub fn confirm(
        &mut self,
        store: &Store,
        mailbox: &dyn Mailbox,
        matches: bool,
        t: Tick,
        at: u64,
    ) -> Result<Option<Entry>, String> {
        self.tick(t);
        if self.stage != Stage::Words {
            return Err(format!(
                "nothing to confirm: the pairing is {}",
                self.word()
            ));
        }
        let Some(h) = &self.heard else {
            return Err("nothing to confirm".to_owned());
        };
        let key = DeviceKey::load(store)?;
        let mut body = WelcomeBody {
            ok: false,
            by: None,
            you: None,
            roster: Vec::new(),
            epoch: 0,
            relay_link: None,
        };
        let mut entry = None;
        // A removed key never comes back (L5.18): the device must pair again with a new key. The
        // joining side is told no, so it doesn't wait.
        let removed_key = match (&h.body.kind, &h.body.device) {
            (Scope::Full, Some(d)) => roster::key_removed(
                store,
                &crate::device_key::key_id(d, &roster::key_bytes(&h.body.sign)?),
            )?,
            _ => false,
        };
        let removed_note = (matches && removed_key).then(|| {
            format!(
                "{} offered a key that was removed; on that desktop, pair again: it makes a new key",
                h.body.name
            )
        });
        let matches = matches && !removed_key;
        if matches {
            let device = match (&h.body.kind, &h.body.device) {
                (Scope::Full, Some(d)) => d.clone(),
                _ => format!("p-{}", crate::device_key::hex(&random::<8>()?)),
            };
            let sign = roster::key_bytes(&h.body.sign)?;
            let link = h.body.link.as_deref().map(roster::key_bytes).transpose()?;
            let e = roster::issue(
                store,
                &key,
                &device,
                &h.body.name,
                h.body.kind,
                &sign,
                link.as_ref(),
                at,
            )?;
            roster::admit(store, &e, true)?;
            roster::record(store, &Note::Join { entry: e.clone() })?;
            body = WelcomeBody {
                ok: true,
                by: Some(Sponsor {
                    device: store.device()?,
                    name: self.name.clone(),
                    key: key.id().to_owned(),
                    sign: key.public_b64(),
                }),
                you: Some(e.clone()),
                roster: roster::vouch_all(store, &key, at)?,
                epoch: crate::lease::epoch(store)?,
                relay_link: self.relay_link.clone(),
            };
            self.device = Some(device);
            entry = Some(e);
        }
        let nonce: [u8; 12] = random()?;
        let sealed = seal_with(
            &h.keys.welcome,
            &nonce,
            LABEL_WELCOME,
            &h.id,
            &serde_json::to_vec(&body).map_err(|e| e.to_string())?,
        )?;
        mailbox.put(
            &to_joiner(&h.id),
            &Msg::Welcome {
                v: VERSION,
                n: b64u().encode(nonce),
                b: b64u().encode(sealed),
            }
            .bytes(),
        )?;
        self.stage = if matches {
            Stage::Paired
        } else {
            Stage::Declined
        };
        if let Some(why) = removed_note {
            self.refused.push(why);
        }
        Ok(entry)
    }

    /// Stops this pairing here. The code stops working.
    pub fn cancel(&mut self) {
        if matches!(self.stage, Stage::Waiting | Stage::Words) {
            self.stage = Stage::Cancelled;
        }
    }

    fn word(&self) -> &'static str {
        match self.stage {
            Stage::Waiting => "waiting",
            Stage::Words => "showing the words",
            Stage::Paired => "done",
            Stage::Declined => "declined",
            Stage::Expired => "expired",
            Stage::Cancelled => "cancelled",
        }
    }

    /// The pairing as screen SY-73 shows it, at `t`.
    pub fn view(&mut self, t: Tick) -> OfferView {
        self.tick(t);
        let left = |from: Tick, ms: u64| ms.saturating_sub(t.since(from).unwrap_or(ms)) / 1000;
        let open = self.stage == Stage::Waiting;
        OfferView {
            id: self.id(),
            stage: self.stage,
            link: (open && !self.answering).then(|| self.link()),
            code: (open && !self.answering).then(|| self.code()),
            seconds_left: match (&self.stage, &self.heard) {
                (Stage::Waiting, _) => left(self.made, TTL_MS),
                (Stage::Words, Some(h)) => left(h.at, CONFIRM_MS),
                _ => 0,
            },
            words: self.words(),
            joining: self.heard.as_ref().map(|h| h.body.name.clone()),
            scope: self.heard.as_ref().map(|h| h.body.kind),
            device: self.device.clone(),
            refused: self.refused.clone(),
        }
    }
}

/// This hub's name in the roster, or a plain stand-in.
fn this_name(store: &Store, key: &DeviceKey) -> Result<String, String> {
    Ok(roster::devices(store)?
        .into_iter()
        .find(|d| d.key == key.id())
        .and_then(|d| d.name)
        .unwrap_or_else(|| "This desktop".to_owned()))
}

// ---- The joining side: a desktop joining another (the Windows PC), or the simulated phone.

/// What the joining device was given: from the QR's link, or from the typed code and the relay
/// it opened the app from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub relay: String,
    pub id: [u8; 16],
    pub(crate) psk: [u8; 32],
    /// The desktop's temporary key: in the QR; for a typed code, read from its sealed offer.
    pub desktop: Option<[u8; 32]>,
    pub name: Option<String>,
    pub workspace: Option<String>,
}

/// Reads a QR code's link.
pub fn parse_link(link: &str) -> Result<Ticket, String> {
    let (_, frag) = link.split_once('#').ok_or("not a pairing link")?;
    let payload = frag
        .strip_prefix("1.")
        .ok_or("a pairing link of another version")?;
    let json = b64u()
        .decode(payload)
        .map_err(|_| "the pairing link is damaged")?;
    let b: LinkBody = serde_json::from_slice(&json).map_err(|_| "the pairing link is damaged")?;
    Ok(Ticket {
        relay: b.r,
        id: arr(&b.i, "the link's id")?,
        psk: arr(&b.s, "the link's secret")?,
        desktop: Some(arr(&b.k, "the link's key")?),
        name: Some(b.n),
        workspace: Some(b.w),
    })
}

/// A typed code, with the relay the joining device uses.
pub fn from_code(code: &str, relay: &str) -> Result<Ticket, String> {
    let (id, psk) = code_keys(code)?;
    Ok(Ticket {
        relay: relay.trim_end_matches('/').to_owned(),
        id,
        psk,
        desktop: None,
        name: None,
        workspace: None,
    })
}

/// The joining side of one pairing, between its hello and the desktop's answer.
pub struct Joining {
    pub ticket: Ticket,
    keys: Keys,
    desktop: [u8; 32],
}

/// The desktop's answer, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The words matched: this device's entry, who signed it, and the roster.
    Welcome {
        you: Box<Entry>,
        by: Sponsor,
        roster: Vec<Entry>,
        epoch: u64,
        /// The sponsor's relay link, for `sy_relay::link::adopt`.
        relay_link: Option<serde_json::Value>,
    },
    /// The person chose "Don't match" on the desktop.
    Declined,
}

/// Answers a pairing code: reads the desktop's sealed offer for a typed code, then sends this
/// device's hello, sealed with the exchange's key. `me` says what this device is; its keys are
/// its own and never leave it.
pub fn join(mut ticket: Ticket, me: &HelloBody, mailbox: &dyn Mailbox) -> Result<Joining, String> {
    if ticket.desktop.is_none() {
        let key = offer_key(&ticket.psk, &ticket.id)?;
        let mut found = None;
        for frame in mailbox.take(&to_joiner(&ticket.id))? {
            if let Ok(Msg::Offer { v: VERSION, n, b }) = serde_json::from_slice(&frame) {
                let body = b64u().decode(&b).map_err(|_| "an offer is malformed")?;
                if let Ok(plain) =
                    open_with(&key, &arr(&n, "a nonce")?, LABEL_OFFER, &ticket.id, &body)
                {
                    found = serde_json::from_slice::<OfferBody>(&plain).ok();
                }
            }
        }
        let o = found.ok_or("no desktop is showing this code; it may have expired")?;
        ticket.desktop = Some(arr(&o.k, "the desktop's key")?);
        ticket.name = Some(o.n);
        ticket.workspace = Some(o.w);
    }
    let desktop = ticket.desktop.ok_or("no desktop key")?;
    let eph = StaticSecret::from(random::<32>()?);
    let mine = PublicKey::from(&eph).to_bytes();
    let th = transcript(&ticket.id, &desktop, &mine);
    let keys = keys(&ticket.psk, &dh(&eph, &desktop)?, &th)?;
    let nonce: [u8; 12] = random()?;
    let sealed = seal_with(
        &keys.hello,
        &nonce,
        LABEL_HELLO,
        &ticket.id,
        &serde_json::to_vec(me).map_err(|e| e.to_string())?,
    )?;
    mailbox.put(
        &to_desktop(&ticket.id),
        &Msg::Hello {
            v: VERSION,
            e: b64u().encode(mine),
            n: b64u().encode(nonce),
            b: b64u().encode(sealed),
        }
        .bytes(),
    )?;
    Ok(Joining {
        ticket,
        keys,
        desktop,
    })
}

impl Joining {
    /// The four words this side shows.
    pub fn words(&self) -> Vec<String> {
        phrase_words(&self.keys.phrase)
    }

    /// The desktop's temporary key, as the exchange used it.
    pub fn desktop_key(&self) -> [u8; 32] {
        self.desktop
    }

    /// Gives up: tells the desktop, and forgets the keys.
    pub fn cancel(self, mailbox: &dyn Mailbox) -> Result<(), String> {
        mailbox.put(
            &to_desktop(&self.ticket.id),
            &Msg::Cancel { v: VERSION }.bytes(),
        )
    }

    /// The desktop's answer, when it has come. A welcome counts only when it opens with this
    /// exchange's key and the entry in it is this device's, signed by the desktop it names.
    pub fn answer(&self, mailbox: &dyn Mailbox, me: &HelloBody) -> Result<Option<Answer>, String> {
        for frame in mailbox.take(&to_joiner(&self.ticket.id))? {
            let Ok(Msg::Welcome { v: VERSION, n, b }) = serde_json::from_slice(&frame) else {
                continue;
            };
            let body = b64u().decode(&b).map_err(|_| "a welcome is malformed")?;
            let plain = open_with(
                &self.keys.welcome,
                &arr(&n, "a nonce")?,
                LABEL_WELCOME,
                &self.ticket.id,
                &body,
            )?;
            let w: WelcomeBody =
                serde_json::from_slice(&plain).map_err(|e| format!("a welcome: {e}"))?;
            if !w.ok {
                return Ok(Some(Answer::Declined));
            }
            let (Some(you), Some(by)) = (w.you, w.by) else {
                return Err("a welcome without an entry".to_owned());
            };
            roster::check_sig(&by.sign, &you.signed_bytes(), &you.sig)?;
            if you.sign != me.sign || you.scope != me.kind || you.by != by.device {
                return Err("the welcome's entry isn't this device's".to_owned());
            }
            if you.by_key != by.key {
                return Err("the welcome's entry names another key".to_owned());
            }
            return Ok(Some(Answer::Welcome {
                you: Box::new(you),
                by,
                roster: w.roster,
                epoch: w.epoch,
                relay_link: w.relay_link,
            }));
        }
        Ok(None)
    }
}

/// A desktop's hello: its own device id, name and device key. A hub that already knows other
/// devices may have been removed by them, and a removed key is never trusted again, so it sends a
/// new key ([`crate::device_key::make_next`], L5.18). The new key takes the old one's place only
/// when the welcome comes ([`take_welcome`]).
pub fn hub_hello(store: &Store, name: &str) -> Result<HelloBody, String> {
    let key = DeviceKey::load(store)?;
    roster::set_name(store, &key, name)?;
    let me = store.device()?;
    let others = roster::devices(store)?.iter().any(|d| d.device != me);
    let sign = if others {
        crate::device_key::make_next(store.dir())?
    } else {
        crate::device_key::discard_next(store.dir());
        key.public_b64()
    };
    Ok(HelloBody {
        kind: Scope::Full,
        name: name.to_owned(),
        device: Some(me),
        sign,
        link: None,
    })
}

/// A desktop that joined takes the welcome in: it trusts the desktop that added it and every
/// device that desktop vouched for, and takes the fleet's key epoch. Every entry must be signed
/// by the sponsor, whose key came through the exchange.
pub fn take_welcome(store: &Store, answer: &Answer) -> Result<usize, String> {
    let Answer::Welcome {
        by, roster, epoch, ..
    } = answer
    else {
        return Ok(0);
    };
    let me = store.device()?;
    // This hub sent a new key (it had paired before): the new key takes the old one's place now.
    if let Answer::Welcome { you, .. } = answer
        && crate::device_key::next_public(store.dir()).as_deref() == Some(you.sign.as_str())
    {
        crate::device_key::adopt_next(store)?;
    }
    let mut n = 0;
    // The sponsor first, so later checks find its key.
    let mut ordered: Vec<&Entry> = roster.iter().filter(|e| e.device == by.device).collect();
    ordered.extend(roster.iter().filter(|e| e.device != by.device));
    for e in ordered {
        if e.device == me {
            continue;
        }
        if e.by != by.device || e.by_key != by.key {
            return Err(format!("{}: not vouched for by {}", e.device, by.device));
        }
        roster::check_sig(&by.sign, &e.signed_bytes(), &e.sig)?;
        let sign = roster::key_bytes(&e.sign)?;
        if crate::device_key::key_id(&e.device, &sign) != e.key {
            return Err(format!("{}: the key id doesn't match its key", e.device));
        }
        if e.device == by.device && (e.sign != by.sign || e.scope != Scope::Full) {
            return Err("the sponsor's entry doesn't match its key".to_owned());
        }
        if roster::admit(store, e, false)? {
            n += 1;
        }
    }
    crate::lease::raise_epoch(store, *epoch)?;
    Ok(n)
}

/// For the shared test vector only: the joining side's hello with fixed keys and nonce.
#[doc(hidden)]
pub fn vector_hello(
    ticket: &Ticket,
    eph_secret: [u8; 32],
    nonce: [u8; 12],
    me: &HelloBody,
) -> Result<(Keys, Vec<u8>), String> {
    let desktop = ticket.desktop.ok_or("no desktop key")?;
    let eph = StaticSecret::from(eph_secret);
    let mine = PublicKey::from(&eph).to_bytes();
    let th = transcript(&ticket.id, &desktop, &mine);
    let k = keys(&ticket.psk, &dh(&eph, &desktop)?, &th)?;
    let sealed = seal_with(
        &k.hello,
        &nonce,
        LABEL_HELLO,
        &ticket.id,
        &serde_json::to_vec(me).map_err(|e| e.to_string())?,
    )?;
    let msg = Msg::Hello {
        v: VERSION,
        e: b64u().encode(mine),
        n: b64u().encode(nonce),
        b: b64u().encode(sealed),
    };
    Ok((k, msg.bytes()))
}

/// Base64 (standard) of a key, as the roster stores keys.
pub fn key_b64(k: &[u8; 32]) -> String {
    b64().encode(k)
}
