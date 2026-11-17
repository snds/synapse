//! End-to-end encryption for the transport (Stage L item L5.9; plan 18 §6.5 "Never sent in the
//! clear"; security review LS12). Every frame is sealed on this device for one other device before
//! it reaches any link: the local network, Tailscale, iroh, the Synapse relay, Cloudflare or a git
//! remote. Each of those is untrusted transport. It sees which devices talk, when, and how much,
//! never what.
//!
//! - **Keys.** Each hub's link key is the X25519 form of its ed25519 device key
//!   ([`crate::device_key`]). A peer's link key is read from its ed25519 public
//!   key in the trusted roster ([`crate::roster`], filled by pairing). So one roster decides who may sign, send and read,
//!   and removing a device (`lease::remove_device`) stops all three.
//! - **The box.** A fresh ephemeral X25519 key per frame. The frame key comes from HKDF-SHA256 over
//!   two Diffie-Hellman results, ephemeral-to-receiver and sender-to-receiver, bound to both device
//!   ids. Only the named sender could have made it, and only the named receiver can open it. The
//!   body is XChaCha20-Poly1305 with a random nonce; the header is authenticated with it.

use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{SigningKey, VerifyingKey};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::store::Store;

/// The frame format's version.
pub const VERSION: u32 = 1;
/// What a frame key is derived for, so it can't be taken for any other key.
const DOMAIN: &str = "sy-hub-link-v1";
/// The largest frame accepted, in bytes.
pub const FRAME_MAX: usize = 8 * 1024 * 1024;

/// A sealed frame as it crosses a link. Only the two device ids are readable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wire {
    pub v: u32,
    pub from: String,
    pub to: String,
    /// The ephemeral public key, base64.
    pub eph: String,
    /// The 24-byte nonce, base64.
    pub nonce: String,
    /// The encrypted body with its tag, base64.
    pub body: String,
}

/// This device's link key.
pub struct LinkKey {
    secret: StaticSecret,
}

impl LinkKey {
    /// The link key for this hub's device key.
    pub fn load(store: &Store) -> Result<LinkKey, String> {
        Ok(LinkKey::from_signing(&crate::device_key::load_or_make(
            store.dir(),
        )?))
    }

    pub(crate) fn from_signing(key: &SigningKey) -> LinkKey {
        LinkKey {
            secret: StaticSecret::from(key.to_scalar_bytes()),
        }
    }

    /// A link key from a raw X25519 secret: a phone's own link key, in tests that stand in for
    /// the phone web app.
    #[cfg(test)]
    pub(crate) fn from_secret(secret: [u8; 32]) -> LinkKey {
        LinkKey {
            secret: StaticSecret::from(secret),
        }
    }

    /// The public half, as peers derive it from the device key.
    pub fn public(&self) -> [u8; 32] {
        PublicKey::from(&self.secret).to_bytes()
    }
}

/// A peer's link key, from its ed25519 public key (base64) in the roster.
pub fn peer_public(ed25519_b64: &str) -> Result<[u8; 32], String> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(ed25519_b64)
        .map_err(|e| format!("a device key: {e}"))?;
    let bytes: [u8; 32] = raw
        .try_into()
        .map_err(|_| "an ed25519 public key is 32 bytes".to_owned())?;
    let vk = VerifyingKey::from_bytes(&bytes).map_err(|e| format!("a device key: {e}"))?;
    if vk.is_weak() {
        return Err("a device key is weak".to_owned());
    }
    Ok(vk.to_montgomery().to_bytes())
}

/// Reads a frame's header without opening it: who it says it's from and to.
pub fn peek(frame: &[u8]) -> Option<(String, String)> {
    if frame.len() > FRAME_MAX {
        return None;
    }
    let w: Wire = serde_json::from_slice(frame).ok()?;
    Some((w.from, w.to))
}

/// Seals `plain` from device `from` (this hub, holding `key`) for device `to`, whose link key is
/// `theirs`.
pub fn seal(
    key: &LinkKey,
    from: &str,
    to: &str,
    theirs: &[u8; 32],
    plain: &[u8],
) -> Result<Vec<u8>, String> {
    let mut eph_seed = [0u8; 32];
    getrandom::fill(&mut eph_seed).map_err(|e| format!("a frame key: {e}"))?;
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce).map_err(|e| format!("a nonce: {e}"))?;
    seal_fixed(key, from, to, theirs, plain, eph_seed, nonce)
}

/// [`seal`] with the ephemeral key and nonce given: for the phone web app's shared test vector
/// only (`pwa/src/phone/vector.json`). A real frame always gets fresh ones.
pub(crate) fn seal_fixed(
    key: &LinkKey,
    from: &str,
    to: &str,
    theirs: &[u8; 32],
    plain: &[u8],
    eph_seed: [u8; 32],
    nonce: [u8; 24],
) -> Result<Vec<u8>, String> {
    let eph = StaticSecret::from(eph_seed);
    let eph_pub = PublicKey::from(&eph).to_bytes();
    let their = PublicKey::from(*theirs);
    let k = frame_key(
        &eph.diffie_hellman(&their),
        &key.secret.diffie_hellman(&their),
        &eph_pub,
        theirs,
        from,
        to,
    )?;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut w = Wire {
        v: VERSION,
        from: from.to_owned(),
        to: to.to_owned(),
        eph: b64.encode(eph_pub),
        nonce: b64.encode(nonce),
        body: String::new(),
    };
    let aad = header(&w)?;
    let body = XChaCha20Poly1305::new(chacha20poly1305::Key::from_slice(&k))
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: &aad,
            },
        )
        .map_err(|_| "a frame couldn't be sealed".to_owned())?;
    w.body = b64.encode(body);
    serde_json::to_vec(&w).map_err(|e| e.to_string())
}

/// Opens a frame for this device (`me`, holding `key`). `theirs` gives the sender's link key when
/// the sender is a trusted device. Returns the sender and the body.
pub fn open(
    key: &LinkKey,
    me: &str,
    frame: &[u8],
    theirs: impl Fn(&str) -> Option<[u8; 32]>,
) -> Result<(String, Vec<u8>), String> {
    if frame.len() > FRAME_MAX {
        return Err("a frame is too large".to_owned());
    }
    let w: Wire = serde_json::from_slice(frame).map_err(|_| "not a frame".to_owned())?;
    if w.v != VERSION {
        return Err(format!("frame version {} isn't known here", w.v));
    }
    if w.to != me {
        return Err("a frame for another device".to_owned());
    }
    if w.from == me {
        return Err("a frame can't come from this machine".to_owned());
    }
    let Some(sender) = theirs(&w.from) else {
        return Err(format!("{}: not a trusted device", w.from));
    };
    let b64 = base64::engine::general_purpose::STANDARD;
    let eph: [u8; 32] = b64
        .decode(&w.eph)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or("a frame's key is malformed")?;
    let nonce: [u8; 24] = b64
        .decode(&w.nonce)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or("a frame's nonce is malformed")?;
    let body = b64
        .decode(&w.body)
        .map_err(|_| "a frame's body is malformed")?;
    let mine = PublicKey::from(&key.secret).to_bytes();
    let k = frame_key(
        &key.secret.diffie_hellman(&PublicKey::from(eph)),
        &key.secret.diffie_hellman(&PublicKey::from(sender)),
        &eph,
        &mine,
        &w.from,
        &w.to,
    )?;
    let aad = header(&w)?;
    let plain = XChaCha20Poly1305::new(chacha20poly1305::Key::from_slice(&k))
        .decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &body,
                aad: &aad,
            },
        )
        .map_err(|_| "a frame doesn't open: changed, or not from its sender".to_owned())?;
    Ok((w.from, plain))
}

fn frame_key(
    eph_dh: &x25519_dalek::SharedSecret,
    static_dh: &x25519_dalek::SharedSecret,
    eph_pub: &[u8; 32],
    to_pub: &[u8; 32],
    from: &str,
    to: &str,
) -> Result<[u8; 32], String> {
    if !eph_dh.was_contributory() || !static_dh.was_contributory() {
        return Err("a frame's key exchange is degenerate".to_owned());
    }
    let mut ikm = [0u8; 64];
    ikm[..32].copy_from_slice(eph_dh.as_bytes());
    ikm[32..].copy_from_slice(static_dh.as_bytes());
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(eph_pub);
    salt[32..].copy_from_slice(to_pub);
    let info = format!("{DOMAIN}\0{from}\0{to}");
    let mut okm = [0u8; 32];
    Hkdf::<Sha256>::new(Some(&salt), &ikm)
        .expand(info.as_bytes(), &mut okm)
        .map_err(|_| "a frame key couldn't be made".to_owned())?;
    Ok(okm)
}

fn header(w: &Wire) -> Result<Vec<u8>, String> {
    #[derive(Serialize)]
    struct Header<'a> {
        domain: &'a str,
        v: u32,
        from: &'a str,
        to: &'a str,
        eph: &'a str,
        nonce: &'a str,
    }
    serde_json::to_vec(&Header {
        domain: DOMAIN,
        v: w.v,
        from: &w.from,
        to: &w.to,
        eph: &w.eph,
        nonce: &w.nonce,
    })
    .map_err(|e| e.to_string())
}
