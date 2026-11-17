//! The key this hub signs its leases with, for now (security review LS10).
//!
//! **Interim.** No device signing key exists yet: Stage 4's device data key is an `age` key for
//! sealing, held by the service, and the fleet's device keys come with pairing. So the hub makes its
//! own ed25519 key, once, in a clearly named file beside its state: `lease-key.interim`.
//!
//! - It is private to you (mode 0600 on Mac and Linux) and never leaves this machine.
//! - Its id is `<device>-interim`, so a lease signed with it says so.
//! - TODO(L5.13): pairing makes the real device key and the trusted roster; leases are signed with
//!   that key and this file is retired.
//! - TODO(L5.18): device removal revokes and rotates keys; [`crate::lease::remove_device`] is the
//!   stand-in until then.

use std::io::Write;
use std::path::Path;

use base64::Engine;
use ed25519_dalek::SigningKey;

/// The key's file, inside the store's folder.
pub const FILE: &str = "lease-key.interim";

/// This hub's interim signing key, made on first use.
pub(crate) fn load_or_make(dir: &Path) -> Result<SigningKey, String> {
    let path = dir.join(FILE);
    if !path.exists() {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| format!("the lease key: {e}"))?;
        // Write a private temporary file, then link it into place: the link fails if another
        // process made the key first, and nobody ever reads a half-written key.
        let tmp = dir.join(format!("{FILE}.{}", std::process::id()));
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(|e| format!("the lease key: {e}"))?;
        f.write_all(hex(&seed).as_bytes())
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("the lease key: {e}"))?;
        drop(f);
        let linked = std::fs::hard_link(&tmp, &path);
        let _ = std::fs::remove_file(&tmp);
        match linked {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("the lease key: {e}")),
        }
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("the lease key: {e}"))?;
    let bytes = unhex(text.trim()).ok_or("the lease key's file is damaged")?;
    let seed: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "the lease key's file is damaged".to_owned())?;
    Ok(SigningKey::from_bytes(&seed))
}

/// The public half, base64.
pub(crate) fn public_b64(key: &SigningKey) -> String {
    base64::engine::general_purpose::STANDARD.encode(key.verifying_key().as_bytes())
}

fn hex(b: &[u8]) -> String {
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
