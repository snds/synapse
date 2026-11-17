//! The relay's wire protocol, shared by the server and the client. Documented for people and for
//! the phone web app (L5.14) in `docs/model/relay.md`.
//!
//! - **Plain JSON over HTTPS.** TLS ends at the relay's front: a tunnel, a proxy or the hosted
//!   relay's load balancer. Nothing in the protocol depends on TLS for secrecy: frames and bundles
//!   are sealed on the device ([`sy_hub::seal`]) and every request is signed.
//! - **A signature over a fresh challenge.** A device asks for a challenge, then signs one request
//!   with its ed25519 device key: the method, the path, its workspace, its id, the challenge and
//!   the body's SHA-256. A challenge works once and expires in a minute, so nothing can be replayed.
//!   There is no account, no password and no token to steal.
//! - **Only ciphertext.** A frame or a bundle must be a sealed [`sy_hub::seal::Wire`]: the only
//!   readable fields are the two device ids and random values. Anything else is refused.

use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sy_hub::seal::{self, Wire};

/// The protocol's version, in every path.
pub const VERSION: u32 = 1;
/// What an auth signature is made for, so it can't be taken for a lease's or a batch's.
pub const DOMAIN: &str = "sy-relay-auth-v1";
/// How long a challenge stays good, in seconds.
pub const CHALLENGE_SECS: u64 = 60;

pub const H_WORKSPACE: &str = "Sy-Workspace";
pub const H_DEVICE: &str = "Sy-Device";
pub const H_CHALLENGE: &str = "Sy-Challenge";
pub const H_SIGNATURE: &str = "Sy-Signature";

/// The words a sender may ask a push to say. A push carries one of these and a count, nothing more.
pub const NOTIFY_KINDS: &[&str] = &["approval", "session", "message"];

/// The bytes a device signs for one request.
pub fn auth_message(
    method: &str,
    path: &str,
    workspace: &str,
    device: &str,
    challenge: &str,
    body: &[u8],
) -> Vec<u8> {
    let digest: String = Sha256::digest(body)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("{DOMAIN}\0{method}\0{path}\0{workspace}\0{device}\0{challenge}\0{digest}").into_bytes()
}

/// An id the relay keeps (a workspace, a device, a bundle's name): letters, digits, `-`, `_` and
/// `.`, not leading `.`, at most 80 characters. The same rule as the hub's git drop.
pub fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && !s.starts_with('.')
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Checks that `frame` is a sealed frame from `from` to `to` and nothing else: a [`Wire`] with no
/// extra fields, of a known version, whose key, nonce and body are what sealing makes. This is how
/// the relay refuses to hold anything readable (LS19).
pub fn check_sealed(frame: &[u8], from: &str, to: &str) -> Result<(), String> {
    let w: Wire = serde_json::from_slice(frame).map_err(|_| "not a sealed frame".to_owned())?;
    if w.v != seal::VERSION {
        return Err(format!("frame version {} isn't known here", w.v));
    }
    if w.from != from {
        return Err("a frame must come from the device that sends it".to_owned());
    }
    if w.to != to {
        return Err("a frame must be for the mailbox it is left in".to_owned());
    }
    let b64 = base64::engine::general_purpose::STANDARD;
    let len = |s: &str| b64.decode(s).map(|v| v.len()).ok();
    if len(&w.eph) != Some(32) || len(&w.nonce) != Some(24) {
        return Err("not a sealed frame".to_owned());
    }
    // XChaCha20-Poly1305 adds a 16-byte tag, so a sealed body is never shorter.
    if len(&w.body).is_none_or(|n| n < 16) {
        return Err("not a sealed frame".to_owned());
    }
    Ok(())
}

/// The largest pairing message (L5.13): a hello or a welcome with a few roster entries.
pub const PAIR_BYTES: usize = 64 * 1024;
/// The most pairing messages waiting under one name.
pub const PAIR_WAITING: usize = 8;
/// How long a pairing name lives after its first message, in seconds: the code's two minutes and
/// the five to confirm, with room.
pub const PAIR_SECS: u64 = 600;

/// Whether `name` is a pairing mailbox: `pair-<22 base64url characters>-d` or `-p`.
pub fn pair_name_ok(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("pair-") else {
        return false;
    };
    let Some((id, side)) = rest.rsplit_once('-') else {
        return false;
    };
    (side == "d" || side == "p")
        && id.len() == 22
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Checks a pairing message (Stage L item L5.13) is one of pairing's own shapes, sealed: the relay
/// keeps nothing readable here either. An offer, a hello and a welcome carry a 12-byte nonce and
/// an AES-GCM body at least as long as its tag; a hello also a 32-byte temporary key.
pub fn check_pairing(msg: &[u8]) -> Result<(), String> {
    use sy_hub::pair::Msg;
    if msg.len() > PAIR_BYTES {
        return Err("a pairing message is too large".to_owned());
    }
    let m: Msg = serde_json::from_slice(msg).map_err(|_| "not a pairing message".to_owned())?;
    let b64u = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let len = |s: &str| b64u.decode(s).map(|v| v.len()).ok();
    let sealed = |v: u32, n: &str, b: &str| {
        v == sy_hub::pair::VERSION && len(n) == Some(12) && len(b).is_some_and(|x| x >= 16)
    };
    let ok = match &m {
        Msg::Offer { v, n, b } | Msg::Welcome { v, n, b } => sealed(*v, n, b),
        Msg::Hello { v, e, n, b } => sealed(*v, n, b) && len(e) == Some(32),
        Msg::Cancel { v } => *v == sy_hub::pair::VERSION,
    };
    if ok {
        Ok(())
    } else {
        Err("not a sealed pairing message".to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub challenge: String,
    pub seconds: u64,
}

/// Makes a workspace with this device as its first member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewWorkspace {
    pub device: String,
    /// The device's ed25519 public key, base64.
    pub key: String,
    /// The relay's invite code, when it asks for one.
    #[serde(default)]
    pub invite: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Created {
    pub workspace: String,
}

/// A member lets another device in: its id and public key, as pairing (L5.13) learned them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Admit {
    pub device: String,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remove {
    pub device: String,
}

/// A workspace's own setting: whether the relay keeps git bundles for it. Off for people with a
/// git remote (D257).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub bundles: bool,
}

/// What a workspace holds on the relay, against its cap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    pub bytes: u64,
    pub cap: u64,
    pub frames: u64,
    pub bundles: u64,
    /// Whether the relay keeps git bundles for this workspace.
    pub bundles_on: bool,
    pub devices: Vec<String>,
    /// Each member's public key, as it was admitted. A device restoring from the recovery kit
    /// (L5.15) reads a backup's sender from it, then checks it against the kit's own vouch.
    #[serde(default)]
    pub keys: Vec<MemberKey>,
}

/// A member of a workspace and its ed25519 public key, base64.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemberKey {
    pub device: String,
    pub key: String,
}

/// Frames taken from a mailbox, oldest first, each base64. `more` when some are still waiting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Taken {
    pub frames: Vec<String>,
    pub more: bool,
}

/// A bundle waiting for this device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleInfo {
    pub from: String,
    pub name: String,
    pub bytes: u64,
    /// When it was left, in seconds since 1970.
    pub at: u64,
}

/// A browser's push subscription (the Push API's `PushSubscription`), for one device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subscription {
    pub endpoint: String,
    /// The browser's P-256 public key, base64url, uncompressed (65 bytes).
    pub p256dh: String,
    /// The 16-byte auth secret, base64url.
    pub auth: String,
}

/// What a push says, once the phone decrypts it: a kind word and a count. Never what is waiting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PushNote {
    pub v: u32,
    pub kind: String,
    pub count: u64,
}

/// The relay's limits, as it states them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub workspace_bytes: u64,
    pub frame_bytes: u64,
    pub bundle_bytes: u64,
    pub mailbox_frames: u64,
    pub requests_per_minute: u64,
    pub frames_kept_days: u64,
    pub bundles_kept_days: u64,
}

/// What the relay is, what it can see and what it keeps, stated plainly (LS19). Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct About {
    pub v: u32,
    /// `hosted` (Synapse's, D256) or `home` (the person's own container, D258).
    pub kind: String,
    /// Whether this relay keeps git bundles at all.
    pub bundles: bool,
    /// Whether making a workspace needs an invite code.
    pub invite: bool,
    pub sees: Vec<String>,
    pub never_sees: Vec<String>,
    pub limits: Limits,
    /// The key push services check, base64url: the browser subscribes with it.
    pub push_key: String,
}

/// An error's body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub error: String,
}

/// What a relay says about linking (L5.11, D270), at `GET /v1/link`. The desktop reads it to find a
/// home relay and to decide whether linking can happen with no step for the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkInfo {
    pub v: u32,
    /// `hosted` or `home`.
    pub kind: String,
    /// A home relay that already belongs to a workspace. A new device then joins by pairing with
    /// a trusted device (L5.13), never by linking.
    pub linked: bool,
    /// Whether this very request could link the relay with no code: a home relay not linked yet,
    /// asked from the local network, while its first-start window is open.
    pub nearby: bool,
    /// The relay's own identity: its push key, base64url. The desktop pins it once linked.
    pub relay: String,
    /// The address the person gave the relay for reaching it from outside (a tunnel), if any.
    #[serde(default)]
    pub public_url: Option<String>,
}

/// Whether `ip` is on a private network: RFC 1918, link-local, or IPv6 unique-local and
/// link-local. Loopback is not counted: on a server it can be a tunnel's own end.
pub fn private_ip(ip: &std::net::IpAddr) -> bool {
    match ip.to_canonical() {
        std::net::IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        std::net::IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    }
}

/// Puts a link code in one form: capitals, no spaces or dashes. People may type it either way.
pub fn link_code_norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}
