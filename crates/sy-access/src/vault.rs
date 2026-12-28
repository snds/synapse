//! Secure storage (Stage 4, item 6): the tokens the access process keeps across restarts.
//!
//! - **The vault:** one sealed file per identity class (`vault/<class>.sealed` in the access
//!   folder), XChaCha20-Poly1305 under that class's key, with the class in the associated data so
//!   one class's file can't stand in for another's. The file holds each identity's token and, for
//!   an MCP sign-in, what renews it. It is written whole, to a temporary file then renamed.
//! - **Class keys:** 32 random bytes per class, made on first use and held by the platform's
//!   [`KeyStore`]:
//!   - **Mac** ([`mac::Keychain`]): wrapped by a Secure Enclave key, and the wrapped key kept in
//!     the data protection keychain in the access process's own group, this device only. Only code
//!     signed with the access process's identifier can see either (SP3b). That needs the signed
//!     bundle with its profile; a bare program gets `-34018` and is told so. Every class
//!     opens with your session (D288): being logged in to this Mac is the check.
//!   - **Linux** ([`FileKeys`]): a key file only you can read. Any program running as you can read
//!     it too, so it guards the personal class only (D110) and refuses every other.
//!   - **Windows:** with item 17 (a TPM key).
//! - **Presence** (Touch ID, or your password) is asked for only by `sy as`, on every use
//!   ([`KeyStore::confirm_presence`]). Opening a class never asks, so nothing in the background
//!   can raise a prompt.
//! - **Memory hygiene:** keys and tokens are wiped on drop and never printed ([`Key`],
//!   [`crate::signin::Secret`]); the decrypted file is wiped once read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::daemon::{Held, RenewKind, Renewal};
use crate::policy::OPEN_CLASS;
use crate::signin::Secret;

/// The access process's keychain service and key labels (Mac).
pub const KEYCHAIN_SERVICE: &str = "design.snds.sy.access.vault";

/// A class key: 32 bytes, wiped on drop, never printed.
pub struct Key(Zeroizing<[u8; 32]>);

impl Key {
    pub fn random() -> Result<Self, String> {
        let mut k = Zeroizing::new([0u8; 32]);
        getrandom::fill(&mut k[..]).map_err(|e| format!("no randomness: {e}"))?;
        Ok(Self(k))
    }
    pub fn from_slice(b: &[u8]) -> Result<Self, String> {
        let arr: [u8; 32] = b
            .try_into()
            .map_err(|_| "a class key must be 32 bytes".to_owned())?;
        Ok(Self(Zeroizing::new(arr)))
    }
    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

/// Where class keys live, and the system's check that releases them.
pub trait KeyStore: Send + Sync {
    /// What `sy-access status` calls it.
    fn describe(&self) -> &'static str;
    /// The class's key, made and kept on first use. Never asks you anything.
    fn class_key(&self, class: &str) -> Result<Key, String>;
    /// The class's key for something you just did (a sign-in, removing a token). Only here may a
    /// key kept the old way, behind Touch ID, be opened: the system asks once, and the key is kept
    /// the new way from then on.
    fn class_key_for_you(&self, class: &str) -> Result<Key, String> {
        self.class_key(class)
    }
    /// Asks you to confirm you're here (Touch ID, or your password) now: `sy as` asks on every
    /// use. Err when you didn't, or the platform can't ask.
    fn confirm_presence(&self, _reason: &str) -> Result<(), String> {
        Err("this platform's storage can't ask you to confirm you're here".into())
    }
}

/// The class whose key only proves you're here (`sy as`, on the Mac): it seals nothing.
#[cfg(target_os = "macos")]
const CONFIRM_CLASS: &str = "confirm";

/// Keys in memory only. **For tests:** nothing survives the process, and nothing is checked.
#[derive(Default)]
pub struct MemoryKeys(std::sync::Mutex<BTreeMap<String, [u8; 32]>>);

impl KeyStore for MemoryKeys {
    fn describe(&self) -> &'static str {
        "memory only (tests)"
    }
    fn class_key(&self, class: &str) -> Result<Key, String> {
        let mut m = self.0.lock().map_err(|_| "the key lock is broken")?;
        if let Some(k) = m.get(class) {
            return Key::from_slice(k);
        }
        let k = Key::random()?;
        m.insert(class.to_owned(), *k.bytes());
        Ok(k)
    }
}

impl Drop for MemoryKeys {
    fn drop(&mut self) {
        if let Ok(m) = self.0.get_mut() {
            for k in m.values_mut() {
                k.zeroize();
            }
        }
    }
}

/// Linux: a key file, readable only by you. It keeps the personal class and refuses every other.
pub struct FileKeys {
    pub dir: PathBuf,
}

impl KeyStore for FileKeys {
    fn describe(&self) -> &'static str {
        "a key file only you can read (any program running as you can read it too)"
    }
    fn class_key(&self, class: &str) -> Result<Key, String> {
        if class != OPEN_CLASS {
            return Err(format!(
                "any program running as you can read this platform's storage, so it doesn't keep \
                 the {class} class; that is kept only on a Mac (and on Windows with item 17)"
            ));
        }
        check_class(class)?;
        let p = self.dir.join(format!("{class}.key"));
        match std::fs::read(&p) {
            Ok(b) => {
                let b = Zeroizing::new(b);
                return Key::from_slice(&b).map_err(|e| format!("{}: {e}", p.display()));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
        crate::daemon::private_dir(&self.dir)?;
        let k = Key::random()?;
        write_private(&p, k.bytes())?;
        Ok(k)
    }
}

/// The platform's key store for the running access process.
pub fn platform(data: &Path) -> Result<Box<dyn KeyStore>, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = data;
        Ok(Box::new(mac::Keychain))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Ok(Box::new(FileKeys {
            dir: data.join("vault").join("keys"),
        }))
    }
    #[cfg(windows)]
    {
        let _ = data;
        Err("secure storage on Windows comes with item 17".into())
    }
}

/// Whether `exe` runs from inside an app bundle (`….app/Contents/MacOS/<program>`). On the Mac
/// only a bundle carries the provisioning profile the keychain group and the Secure Enclave key
/// need (SP3b); a bare program gets `-34018`.
pub fn in_bundle(exe: &Path) -> bool {
    let mut parts = exe.components().rev().skip(1);
    matches!(
        (parts.next(), parts.next(), parts.next()),
        (Some(m), Some(c), Some(app))
            if m.as_os_str() == "MacOS"
                && c.as_os_str() == "Contents"
                && app.as_os_str().to_string_lossy().ends_with(".app")
    )
}

fn check_class(class: &str) -> Result<(), String> {
    if class.is_empty()
        || !class
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(format!("{class:?} isn't a class name"));
    }
    Ok(())
}

/// Writes `bytes` to `p` readable only by you: a temporary sibling, then a rename.
pub(crate) fn write_private(p: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = p.with_extension(format!("tmp-{}", std::process::id()));
    // A leftover from a crash is removed, then the file is made fresh: `create_new` refuses
    // anything already there (a symlink included), so the 0600 mode always applies and the
    // write can't be sent elsewhere.
    match std::fs::remove_file(&tmp) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", tmp.display())),
    }
    {
        use std::io::Write;
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let mut f = o
            .open(&tmp)
            .map_err(|e| format!("{}: {e}", tmp.display()))?;
        f.write_all(bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("{}: {e}", tmp.display()))?;
    }
    std::fs::rename(&tmp, p).map_err(|e| format!("{}: {e}", p.display()))
}

// ------------------------------------------------------------------ the sealed file

const AD: &[u8] = b"sy-access vault v1\0";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed {
    v: u32,
    nonce: String,
    data: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Entry {
    token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expires_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refresh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token_endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    client_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resource: Option<String>,
    /// How the token renews (D209); none means an MCP server's OAuth refresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    renew_kind: Option<String>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.token.zeroize();
        if let Some(r) = self.refresh.as_mut() {
            r.zeroize();
        }
    }
}

impl Entry {
    fn of(h: &Held) -> Self {
        let r = h.renewal.as_ref();
        Self {
            token: h.token.expose().to_owned(),
            expires_at: h.expires_at,
            refresh: r.map(|r| r.refresh.expose().to_owned()),
            token_endpoint: r.map(|r| r.token_endpoint.clone()),
            client_id: r.map(|r| r.client_id.clone()),
            resource: r.map(|r| r.resource.clone()),
            renew_kind: r
                .filter(|r| r.kind != RenewKind::McpOAuth)
                .map(|r| r.kind.name().to_owned()),
        }
    }
    fn held(&self) -> Held {
        let secret = |s: &str| Secret::new(s.as_bytes().to_vec());
        let renewal = match (
            &self.refresh,
            &self.token_endpoint,
            &self.client_id,
            &self.resource,
        ) {
            (Some(refresh), Some(e), Some(c), Some(r)) => Some(Renewal {
                refresh: secret(refresh),
                token_endpoint: e.clone(),
                client_id: c.clone(),
                resource: r.clone(),
                kind: self
                    .renew_kind
                    .as_deref()
                    .and_then(RenewKind::parse)
                    .unwrap_or_default(),
            }),
            _ => None,
        };
        Held {
            token: secret(&self.token),
            expires_at: self.expires_at,
            renewal,
        }
    }
}

type Entries = BTreeMap<String, Entry>;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd hex".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn ad(class: &str) -> Vec<u8> {
    [AD, class.as_bytes()].concat()
}

fn seal(key: &Key, class: &str, entries: &Entries) -> Result<Vec<u8>, String> {
    let plain = Zeroizing::new(serde_json::to_vec(entries).map_err(|e| e.to_string())?);
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce).map_err(|e| format!("no randomness: {e}"))?;
    let cipher = XChaCha20Poly1305::new(key.bytes().into());
    let data = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &plain,
                aad: &ad(class),
            },
        )
        .map_err(|_| "sealing failed".to_owned())?;
    let s = Sealed {
        v: 1,
        nonce: hex(&nonce),
        data: hex(&data),
    };
    serde_json::to_vec_pretty(&s).map_err(|e| e.to_string())
}

fn open(key: &Key, class: &str, text: &[u8]) -> Result<Entries, String> {
    let s: Sealed = serde_json::from_slice(text).map_err(|e| format!("not a vault file: {e}"))?;
    if s.v != 1 {
        return Err(format!("vault version {} isn't known", s.v));
    }
    let nonce = unhex(&s.nonce)?;
    if nonce.len() != 24 {
        return Err("the nonce is the wrong length".into());
    }
    let data = unhex(&s.data)?;
    let cipher = XChaCha20Poly1305::new(key.bytes().into());
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &data,
                    aad: &ad(class),
                },
            )
            .map_err(|_| {
                "the vault file doesn't open with this class's key (changed, or from another device)"
                    .to_owned()
            })?,
    );
    serde_json::from_slice(&plain).map_err(|e| format!("the vault's contents: {e}"))
}

// ------------------------------------------------------------------ the vault

/// The vault: sealed files in `dir`, keys from a [`KeyStore`].
pub struct Vault {
    dir: PathBuf,
    keys: Box<dyn KeyStore>,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Vault({}, {})", self.dir.display(), self.keys.describe())
    }
}

impl Vault {
    /// The vault in the access folder `data`.
    pub fn new(data: &Path, keys: Box<dyn KeyStore>) -> Self {
        Self {
            dir: data.join("vault"),
            keys,
        }
    }

    pub fn describe(&self) -> &'static str {
        self.keys.describe()
    }

    fn path(&self, class: &str) -> PathBuf {
        self.dir.join(format!("{class}.sealed"))
    }

    /// Asks you to confirm you're here now (`sy as`).
    pub fn confirm_presence(&self, reason: &str) -> Result<(), String> {
        self.keys.confirm_presence(reason)
    }

    /// The class's entries and its key, which `key` opens. None when nothing is kept.
    fn read(
        &self,
        class: &str,
        key: impl FnOnce(&str) -> Result<Key, String>,
    ) -> Result<Option<(Key, Entries)>, String> {
        check_class(class)?;
        let p = self.path(class);
        let text = match std::fs::read(&p) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", p.display())),
        };
        let key = key(class)?;
        let entries = open(&key, class, &text).map_err(|e| format!("{}: {e}", p.display()))?;
        Ok(Some((key, entries)))
    }

    fn write(&self, class: &str, key: &Key, entries: &Entries) -> Result<(), String> {
        crate::daemon::private_dir(&self.dir)?;
        let p = self.path(class);
        if entries.is_empty() {
            return match std::fs::remove_file(&p) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("{}: {e}", p.display())),
            };
        }
        write_private(&p, &seal(key, class, entries)?)
    }

    /// Keeps `held` as `identity`'s token in `class` (the policy's class for that identity; a
    /// token is only ever read back from the class the policy names now).
    pub fn put(&self, identity: &str, class: &str, held: &Held) -> Result<(), String> {
        let (key, mut entries) = match self.read(class, |c| self.keys.class_key_for_you(c))? {
            Some(x) => x,
            None => (self.keys.class_key_for_you(class)?, Entries::new()),
        };
        entries.insert(identity.to_owned(), Entry::of(held));
        self.write(class, &key, &entries)
    }

    /// `identity`'s token in `class`, if kept.
    pub fn get(&self, identity: &str, class: &str) -> Result<Option<Held>, String> {
        Ok(self
            .read(class, |c| self.keys.class_key(c))?
            .and_then(|(_, e)| e.get(identity).map(Entry::held)))
    }

    /// Removes `identity` from every class. Returns whether anything was kept.
    pub fn remove(&self, identity: &str) -> Result<bool, String> {
        let mut any = false;
        for class in self.classes()? {
            any |= self.remove_from(&class, identity)?;
        }
        Ok(any)
    }

    fn remove_from(&self, class: &str, identity: &str) -> Result<bool, String> {
        let Some((key, mut entries)) = self.read(class, |c| self.keys.class_key_for_you(c))? else {
            return Ok(false);
        };
        let had = entries.remove(identity).is_some();
        if had {
            self.write(class, &key, &entries)?;
        }
        Ok(had)
    }

    /// The classes with a vault file.
    pub fn classes(&self) -> Result<Vec<String>, String> {
        let rd = match std::fs::read_dir(&self.dir) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(format!("{}: {e}", self.dir.display())),
        };
        let mut out: Vec<String> = rd
            .filter_map(Result::ok)
            .filter_map(|e| {
                e.file_name()
                    .to_str()
                    .and_then(|n| n.strip_suffix(".sealed"))
                    .map(str::to_owned)
            })
            .filter(|c| check_class(c).is_ok())
            .collect();
        out.sort();
        Ok(out)
    }
}

// ------------------------------------------------------------------ Mac

/// The Mac's key store: the data protection keychain and the Secure Enclave (SP3b).
#[cfg(target_os = "macos")]
pub mod mac {
    use super::{CONFIRM_CLASS, KEYCHAIN_SERVICE, Key, KeyStore};
    use crate::policy::OPEN_CLASS;
    use security_framework::access_control::{ProtectionMode, SecAccessControl};
    use security_framework::item::{
        ItemClass, ItemSearchOptions, KeyClass, Location, Reference, SearchResult,
    };
    use security_framework::key::{Algorithm, GenerateKeyOptions, KeyType, SecKey, Token};
    use security_framework::passwords::{
        delete_generic_password_options, generic_password, set_generic_password_options,
    };
    use security_framework::passwords_options::{AccessControlOptions, PasswordOptions};
    use zeroize::Zeroizing;

    /// `errSecMissingEntitlement`: a bare program, not the signed bundle with its profile.
    const MISSING_ENTITLEMENT: i32 = -34018;
    const NOT_FOUND: i32 = -25300;

    pub struct Keychain;

    fn explain(code: i32, what: &str) -> String {
        if code == MISSING_ENTITLEMENT {
            format!(
                "{what}: the keychain refused (-34018): the access process must run from its signed \
                 bundle with its profile (scripts/bundle-access.py), not as a bare program"
            )
        } else {
            format!("{what}: keychain error {code}")
        }
    }

    fn label(presence: bool) -> String {
        format!(
            "{KEYCHAIN_SERVICE}.se.{}",
            if presence { "presence" } else { "session" }
        )
    }

    /// The Secure Enclave key for one level of check, made and kept in the keychain on first use.
    fn enclave_key(presence: bool) -> Result<SecKey, String> {
        let l = label(presence);
        let mut q = ItemSearchOptions::new();
        // The private key only: the search also finds its public half, which can't unwrap.
        q.class(ItemClass::key())
            .key_class(KeyClass::private())
            .label(&l)
            .load_refs(true)
            .ignore_legacy_keychains();
        match q.search() {
            Ok(found) => {
                for r in found {
                    if let SearchResult::Ref(Reference::Key(k)) = r {
                        return Ok(k);
                    }
                }
            }
            Err(e) if e.code() == NOT_FOUND => {}
            Err(e) => return Err(explain(e.code(), "finding the Secure Enclave key")),
        }
        let mut flags = AccessControlOptions::PRIVATE_KEY_USAGE.bits();
        if presence {
            flags |= AccessControlOptions::USER_PRESENCE.bits();
        }
        let ac = SecAccessControl::create_with_protection(
            Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly),
            flags,
        )
        .map_err(|e| explain(e.code(), "the Secure Enclave key's access control"))?;
        let mut o = GenerateKeyOptions::default();
        o.set_key_type(KeyType::ec_sec_prime_random())
            .set_size_in_bits(256)
            .set_label(l)
            .set_token(Token::SecureEnclave)
            .set_location(Location::DataProtectionKeychain)
            .set_access_control(ac);
        SecKey::new(&o).map_err(|e| explain(e.code() as i32, "making the Secure Enclave key"))
    }

    fn item(account: &str) -> PasswordOptions {
        let mut o = PasswordOptions::new_generic_password(KEYCHAIN_SERVICE, account);
        o.use_protected_keychain();
        o
    }

    const ALG: Algorithm = Algorithm::ECIESEncryptionCofactorVariableIVX963SHA256AESGCM;

    impl KeyStore for Keychain {
        fn describe(&self) -> &'static str {
            let bundled = std::env::current_exe().is_ok_and(|e| super::in_bundle(&e));
            if bundled {
                "the data protection keychain, with class keys wrapped by a Secure Enclave key"
            } else {
                "not usable yet: this program isn't running from its signed bundle, so the keychain refuses it (-34018); tokens stay in memory and Touch ID can't be asked. See docs/stage-4/secure-storage-mac.md"
            }
        }

        /// Unwrapping with the presence key asks every time. The first use only makes the key
        /// (making it asks nothing), so it unwraps once more to ask.
        fn confirm_presence(&self, _reason: &str) -> Result<(), String> {
            if unwrap(CONFIRM_CLASS, CONFIRM_CLASS, true)?.is_none() {
                make(CONFIRM_CLASS, CONFIRM_CLASS, true)?;
                unwrap(CONFIRM_CLASS, CONFIRM_CLASS, true)?
                    .ok_or("the key that checks you're here wasn't kept")?;
            }
            Ok(())
        }

        fn class_key(&self, class: &str) -> Result<Key, String> {
            let account = account(class);
            if let Some(k) = unwrap(class, &account, false)? {
                return Ok(k);
            }
            if account != class && wrapped(class, class)?.is_some() {
                return Err(format!(
                    "the {class} sign-ins were kept behind Touch ID by an earlier version; sign in again to keep them the new way"
                ));
            }
            make(class, &account, false)
        }

        fn class_key_for_you(&self, class: &str) -> Result<Key, String> {
            let account = account(class);
            if account != class
                && wrapped(class, &account)?.is_none()
                && let Some(k) = unwrap(class, class, true)?
            {
                // Kept the new way first, and only then is the old item removed.
                keep(class, &account, &k, false)?;
                if let Err(e) = delete_generic_password_options(item(class)) {
                    eprintln!("sy-access: the old {class} key item stays: {}", e.code());
                }
                return Ok(k);
            }
            self.class_key(class)
        }
    }

    /// The keychain account a class's key is kept under. An item under the bare name of any class
    /// but the personal one is from before D288, and opens only with Touch ID.
    fn account(class: &str) -> String {
        if class == OPEN_CLASS {
            class.to_owned()
        } else {
            format!("{class}.session")
        }
    }

    /// The wrapped key under `account`, if there is one. Reading it asks nothing.
    fn wrapped(class: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
        match generic_password(item(account)) {
            Ok(w) => Ok(Some(w)),
            Err(e) if e.code() == NOT_FOUND => Ok(None),
            Err(e) => Err(explain(e.code(), &format!("reading the {class} key"))),
        }
    }

    /// The key under `account`, unwrapped. With `presence` the system asks first.
    fn unwrap(class: &str, account: &str, presence: bool) -> Result<Option<Key>, String> {
        let Some(w) = wrapped(class, account)? else {
            return Ok(None);
        };
        let plain = Zeroizing::new(
            enclave_key(presence)?
                .decrypt_data(ALG, &w)
                .map_err(|e| format!("unwrapping the {class} key: {e}"))?,
        );
        Key::from_slice(&plain).map(Some)
    }

    /// A new key, kept under `account`.
    fn make(class: &str, account: &str, presence: bool) -> Result<Key, String> {
        let key = Key::random()?;
        keep(class, account, &key, presence)?;
        Ok(key)
    }

    fn keep(class: &str, account: &str, key: &Key, presence: bool) -> Result<(), String> {
        let public = enclave_key(presence)?
            .public_key()
            .ok_or("the Secure Enclave key has no public half")?;
        let wrapped = public
            .encrypt_data(ALG, key.bytes())
            .map_err(|e| format!("wrapping the {class} key: {e}"))?;
        let mut o = item(account);
        o.set_access_control(
            SecAccessControl::create_with_protection(
                Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly),
                0,
            )
            .map_err(|e| explain(e.code(), "the class key's access control"))?,
        );
        set_generic_password_options(&wrapped, o)
            .map_err(|e| explain(e.code(), &format!("keeping the {class} key")))
    }
}
