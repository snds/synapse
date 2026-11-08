//! The access process's own SSH agent (item 7, D209): how a key kept in the vault signs in to a
//! host without ever leaving the access process.
//!
//! - **One session per decision.** When `sy ssh` is released for a repo, the access process opens
//!   a socket for that one decision in its own `run/agent/` folder (0700), and `ssh` is pointed at
//!   it (`IdentityAgent`). The socket accepts connections for [`SESSION_S`] seconds, then goes.
//! - **Only what signing needs.** The agent lists exactly one key, the released identity's, and
//!   signs only with it. Every signature is decided again by the rules and logged, like a door
//!   request, so D110 and the walls hold for each one. Everything else (adding, removing or
//!   locking keys, extensions, any other message) is refused. No message ever carries the private
//!   key: the only answers are the public key, a signature, or a failure.
//! - **What a stranger gets.** A program running as you that finds the socket in its few seconds
//!   can at most ask for signatures for the repo the rules already gave it, as with a token from
//!   the doors. Nothing it can do carries the key away.
//! - **Ed25519 keys only.** `ssh-key generate` makes them; an imported key of another type stays
//!   in your own agent (D205).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use signature::Signer;
use ssh_key::PrivateKey;

/// How long a session's socket takes connections.
pub const SESSION_S: u64 = 60;
/// The longest agent message read; anything longer closes the connection.
pub const MAX_MESSAGE: usize = 256 * 1024;

const FAILURE: u8 = 5;
const REQUEST_IDENTITIES: u8 = 11;
const IDENTITIES_ANSWER: u8 = 12;
const SIGN_REQUEST: u8 = 13;
const SIGN_RESPONSE: u8 = 14;

/// A kept key, parsed and checked: Ed25519, no passphrase.
pub struct Key {
    private: PrivateKey,
    blob: Vec<u8>,
    comment: String,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Key({})", self.comment)
    }
}

impl Key {
    /// Reads an OpenSSH private key (as `ssh-keygen` writes it).
    pub fn parse(openssh: &str, comment: &str) -> Result<Self, String> {
        let private = PrivateKey::from_openssh(openssh.as_bytes())
            .map_err(|_| "that isn't an OpenSSH private key".to_owned())?;
        if private.is_encrypted() {
            return Err("the key has a passphrase; keep it in your own SSH agent".into());
        }
        if private.algorithm() != ssh_key::Algorithm::Ed25519 {
            return Err(format!(
                "only Ed25519 keys are kept in the vault (this is {}); keep it in your own SSH agent and import its public key",
                private.algorithm()
            ));
        }
        let blob = private
            .public_key()
            .to_bytes()
            .map_err(|e| format!("the public key: {e}"))?;
        Ok(Self {
            private,
            blob,
            comment: comment.to_owned(),
        })
    }

    /// The public key in the agent protocol's form.
    pub fn blob(&self) -> &[u8] {
        &self.blob
    }

    fn sign(&self, data: &[u8]) -> Option<Vec<u8>> {
        let sig: ssh_key::Signature = self.private.try_sign(data).ok()?;
        let mut out = vec![];
        put_string(&mut out, sig.algorithm().as_str().as_bytes());
        put_string(&mut out, sig.as_bytes());
        Some(out)
    }
}

fn put_string(out: &mut Vec<u8>, s: &[u8]) {
    out.extend_from_slice(&u32::try_from(s.len()).unwrap_or(0).to_be_bytes());
    out.extend_from_slice(s);
}

fn take_string<'a>(b: &mut &'a [u8]) -> Option<&'a [u8]> {
    if b.len() < 4 {
        return None;
    }
    let n = usize::try_from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])).ok()?;
    let rest = &b[4..];
    if rest.len() < n {
        return None;
    }
    let (s, tail) = rest.split_at(n);
    *b = tail;
    Some(s)
}

/// The answer to one agent message. `allow_sign` decides (and logs) each signature.
pub fn answer(key: &Key, message: &[u8], allow_sign: &dyn Fn() -> bool) -> Vec<u8> {
    let Some((&kind, mut body)) = message.split_first() else {
        return vec![FAILURE];
    };
    match kind {
        REQUEST_IDENTITIES if body.is_empty() => {
            let mut out = vec![IDENTITIES_ANSWER];
            out.extend_from_slice(&1u32.to_be_bytes());
            put_string(&mut out, key.blob());
            put_string(&mut out, key.comment.as_bytes());
            out
        }
        SIGN_REQUEST => {
            let (Some(blob), Some(data)) = (take_string(&mut body), take_string(&mut body)) else {
                return vec![FAILURE];
            };
            // The flags only choose an RSA hash; an Ed25519 signature has none.
            if body.len() != 4 || blob != key.blob() || !allow_sign() {
                return vec![FAILURE];
            }
            match key.sign(data) {
                Some(sig) => {
                    let mut out = vec![SIGN_RESPONSE];
                    put_string(&mut out, &sig);
                    out
                }
                None => vec![FAILURE],
            }
        }
        // Adding, removing, locking, extensions and anything unknown.
        _ => vec![FAILURE],
    }
}

/// Serves one connection until it closes, goes quiet, or sends something too long.
pub fn serve_connection<S: Read + Write>(key: &Key, mut stream: S, allow_sign: &dyn Fn() -> bool) {
    loop {
        let mut len = [0u8; 4];
        if stream.read_exact(&mut len).is_err() {
            return;
        }
        let Ok(n) = usize::try_from(u32::from_be_bytes(len)) else {
            return;
        };
        if n == 0 || n > MAX_MESSAGE {
            return;
        }
        let mut msg = vec![0u8; n];
        if stream.read_exact(&mut msg).is_err() {
            return;
        }
        let reply = answer(key, &msg, allow_sign);
        let mut framed = u32::try_from(reply.len())
            .unwrap_or(0)
            .to_be_bytes()
            .to_vec();
        framed.extend_from_slice(&reply);
        if stream.write_all(&framed).is_err() {
            return;
        }
    }
}

/// Where sessions' sockets live.
pub fn sessions_dir(data: &Path) -> PathBuf {
    data.join("run").join("agent")
}

/// Opens a session's socket for `key`, taking connections until `SESSION_S` seconds pass. Each
/// signature asks `allow_sign`. Returns the socket's path.
#[cfg(unix)]
pub fn open_session(
    data: &Path,
    key: Key,
    allow_sign: Box<dyn Fn() -> bool + Send + Sync>,
) -> Result<PathBuf, String> {
    use std::os::unix::net::UnixListener;
    let dir = sessions_dir(data);
    crate::daemon::private_dir(&dir)?;
    let mut name = [0u8; 8];
    getrandom::fill(&mut name).map_err(|e| format!("no randomness: {e}"))?;
    let path = dir.join(format!(
        "{}.sock",
        name.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ));
    let listener = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let shown = path.clone();
    let key = std::sync::Arc::new(key);
    let allow = std::sync::Arc::new(allow_sign);
    std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(SESSION_S);
        while Instant::now() < until {
            match listener.accept() {
                Ok((stream, _)) => {
                    let (key, allow) = (key.clone(), allow.clone());
                    std::thread::spawn(move || {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(SESSION_S)));
                        serve_connection(&key, stream, &|| allow());
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(_) => break,
            }
        }
        let _ = std::fs::remove_file(&shown);
    });
    Ok(path)
}

#[cfg(not(unix))]
pub fn open_session(
    _: &Path,
    _: Key,
    _: Box<dyn Fn() -> bool + Send + Sync>,
) -> Result<PathBuf, String> {
    Err("the access process's SSH agent comes to Windows with item 17".into())
}
