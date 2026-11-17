//! This machine's device key (Stage L item L5.13; plan 18 §6.5 "Sign-in"; security review LS10,
//! LS14). One ed25519 key per hub, made once and kept in a private file beside its state:
//! `device-key`.
//!
//! - **What it signs:** this hub's leases, its event batches, and the roster entries it issues
//!   when it pairs a device ([`crate::roster`]). Its X25519 form is the hub's link key for sealed
//!   frames ([`crate::seal`]).
//! - **Where others learn it:** only through pairing ([`crate::pair`]). A hub trusts another key
//!   only once the safety phrase was confirmed on a desktop, or a trusted desktop vouched for it.
//! - **Its id** is `<device>-<first 8 hex of SHA-256 of the public key>`, so a key that changes
//!   gets a new id.
//! - **Private.** Mode 0600 on Mac and Linux. It never leaves this machine; no message carries it.
//! - **From the interim key.** Before pairing (L5.4 to L5.9) the hub made `lease-key.interim`, with
//!   the id `<device>-interim`. The first load moves that seed into `device-key`, so the hub keeps
//!   the same key, and [`crate::lease`] renames the roster row to the new id. Leases already signed
//!   under the old id stay valid here; other machines learn the key by pairing.
//! - TODO(L5.18): device removal rotates this key and re-wraps what it protects.

use std::io::Write;
use std::path::Path;

use base64::Engine;
use ed25519_dalek::{Signer as _, SigningKey};
use sha2::{Digest, Sha256};

use crate::store::Store;

/// The key's file, inside the store's folder.
pub const FILE: &str = "device-key";
/// The file the interim key (L5.4) lived in. Read once, then moved into [`FILE`].
pub const INTERIM_FILE: &str = "lease-key.interim";

/// This hub's device key, made on first use, or moved in from the interim key.
pub(crate) fn load_or_make(dir: &Path) -> Result<SigningKey, String> {
    let path = dir.join(FILE);
    if !path.exists() {
        let interim = dir.join(INTERIM_FILE);
        let seed = match std::fs::read_to_string(&interim) {
            Ok(text) => parse(&text)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let mut seed = [0u8; 32];
                getrandom::fill(&mut seed).map_err(|e| format!("the device key: {e}"))?;
                seed
            }
            Err(e) => return Err(format!("the interim key: {e}")),
        };
        write_new(dir, &seed)?;
        // The seed now lives in `device-key` alone: a second copy is one more place to leak it.
        let _ = std::fs::remove_file(&interim);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("the device key: {e}"))?;
    Ok(SigningKey::from_bytes(&parse(&text)?))
}

/// Writes a private temporary file, then links it into place: the link fails if another process
/// made the key first, and nobody ever reads a half-written key.
fn write_new(dir: &Path, seed: &[u8; 32]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("the device key: {e}"))?;
    let path = dir.join(FILE);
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
        .map_err(|e| format!("the device key: {e}"))?;
    f.write_all(hex(seed).as_bytes())
        .and_then(|()| f.sync_all())
        .map_err(|e| format!("the device key: {e}"))?;
    drop(f);
    let linked = std::fs::hard_link(&tmp, &path);
    let _ = std::fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(format!("the device key: {e}")),
    }
}

fn parse(text: &str) -> Result<[u8; 32], String> {
    let bytes = unhex(text.trim()).ok_or("the device key's file is damaged")?;
    bytes
        .try_into()
        .map_err(|_| "the device key's file is damaged".to_owned())
}

/// The public half, base64.
pub(crate) fn public_b64(key: &SigningKey) -> String {
    base64::engine::general_purpose::STANDARD.encode(key.verifying_key().as_bytes())
}

/// A key's id: the device and the first 8 hex digits of the public key's SHA-256.
pub fn key_id(device: &str, public: &[u8; 32]) -> String {
    let h = Sha256::digest(public);
    format!("{device}-{}", hex(&h[..4]))
}

/// The id the interim key had (L5.4).
pub(crate) fn interim_id(device: &str) -> String {
    format!("{device}-interim")
}

/// This hub's device key as a signer for the event stream ([`crate::stream::Signer`]) and for
/// roster entries.
pub struct DeviceKey {
    id: String,
    key: SigningKey,
}

impl DeviceKey {
    /// Loads the key and makes sure the roster names it as this device's, once.
    pub fn load(store: &Store) -> Result<DeviceKey, String> {
        let (id, _) = crate::lease::device_key(store)?;
        Ok(DeviceKey {
            id,
            key: load_or_make(store.dir())?,
        })
    }

    /// The key's id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The public half, base64.
    pub fn public_b64(&self) -> String {
        public_b64(&self.key)
    }

    /// An ed25519 signature over `bytes`, base64.
    pub fn sign_b64(&self, bytes: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(self.key.sign(bytes).to_bytes())
    }
}

impl crate::stream::Signer for DeviceKey {
    fn key(&self) -> String {
        self.id.clone()
    }

    fn sign(&self, bytes: &[u8]) -> Result<String, String> {
        Ok(self.sign_b64(bytes))
    }
}

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}
