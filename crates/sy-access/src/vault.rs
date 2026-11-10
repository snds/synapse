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
//!     bundle with its profile; a bare program gets `-34018` and is told so. The personal class
//!     opens with your session; any other class's Secure Enclave key asks for Touch ID or your
//!     password.
//!   - **Linux** ([`FileKeys`]): a key file only you can read. Any program running as you can read
//!     it too, so it guards the personal class only (D110) and refuses any class that needs
//!     presence.
//!   - **Windows:** with item 17 (a TPM key, Windows Hello for the employer class).
//! - **Presence:** a class that needs it (any class but the personal one) is opened for the
//!   presence interval (8 hours by default), then its key and its tokens are wiped from memory.
//! - **Memory hygiene:** keys and tokens are wiped on drop and never printed ([`Key`],
//!   [`crate::signin::Secret`]); the decrypted file is wiped once read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::daemon::{Held, RenewKind, Renewal};
use crate::policy::OPEN_CLASS;
use crate::signin::Secret;

/// How long a class that needs presence stays open after you confirm it.
pub const PRESENCE_DEFAULT: Duration = Duration::from_secs(8 * 3600);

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

/// Whether a class needs you present (Touch ID, or your password) before its key opens.
pub fn needs_presence(class: &str) -> bool {
    class != OPEN_CLASS
}

/// Where class keys live, and the system's check that releases them.
pub trait KeyStore: Send + Sync {
    /// What `sy-access status` calls it.
    fn describe(&self) -> &'static str;
    /// The class's key, made and kept on first use. For a class that [`needs_presence`], the
    /// system asks first, showing `reason`.
    fn class_key(&self, class: &str, reason: &str) -> Result<Key, String>;
    /// Asks you to confirm you're here (Touch ID, or your password) now, whatever is open:
    /// `sy as` asks on every use. Err when you didn't, or the platform can't ask. By default it
    /// opens [`CONFIRM_CLASS`]'s key, which a store that checks presence asks for each time.
    fn confirm_presence(&self, reason: &str) -> Result<(), String> {
        self.class_key(CONFIRM_CLASS, reason).map(drop)
    }
}

/// The class whose key only proves you're here (`sy as`): it seals nothing.
pub const CONFIRM_CLASS: &str = "confirm";

/// Keys in memory only. **For tests:** nothing survives the process, and nothing is checked.
#[derive(Default)]
pub struct MemoryKeys(std::sync::Mutex<BTreeMap<String, [u8; 32]>>);

impl KeyStore for MemoryKeys {
    fn describe(&self) -> &'static str {
        "memory only (tests)"
    }
    fn class_key(&self, class: &str, _reason: &str) -> Result<Key, String> {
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

/// Linux: a key file per class, readable only by you. Refuses any class that needs presence.
pub struct FileKeys {
    pub dir: PathBuf,
}

impl KeyStore for FileKeys {
    fn describe(&self) -> &'static str {
        "a key file only you can read (any program running as you can read it too)"
    }
    fn class_key(&self, class: &str, _reason: &str) -> Result<Key, String> {
        if needs_presence(class) {
            return Err(format!(
                "the {class} class needs presence, which this platform's storage can't ask for; \
                 it is kept only on a Mac (and on Windows with item 17)"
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
fn write_private(p: &Path, bytes: &[u8]) -> Result<(), String> {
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

/// One class that needs presence, opened: its key, until when.
struct Open {
    key: Key,
    until: Instant,
}

/// The vault: sealed files in `dir`, keys from a [`KeyStore`].
pub struct Vault {
    dir: PathBuf,
    keys: Box<dyn KeyStore>,
    presence: Duration,
    open: std::sync::Mutex<BTreeMap<String, Open>>,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Vault({}, {})", self.dir.display(), self.keys.describe())
    }
}

impl Vault {
    /// The vault in the access folder `data`.
    pub fn new(data: &Path, keys: Box<dyn KeyStore>, presence: Duration) -> Self {
        Self {
            dir: data.join("vault"),
            keys,
            presence,
            open: Default::default(),
        }
    }

    pub fn describe(&self) -> &'static str {
        self.keys.describe()
    }

    fn path(&self, class: &str) -> PathBuf {
        self.dir.join(format!("{class}.sealed"))
    }

    /// The class's key: from the store each time for the personal class (it opens with your
    /// session), or held for the presence interval for any other.
    fn key(&self, class: &str, now: Instant) -> Result<Key, String> {
        check_class(class)?;
        if !needs_presence(class) {
            return self
                .keys
                .class_key(class, "open your personal tokens for the access process");
        }
        let mut open = self.open.lock().map_err(|_| "the vault's lock is broken")?;
        if let Some(o) = open.get(class)
            && now < o.until
        {
            return Key::from_slice(o.key.bytes());
        }
        open.remove(class);
        let k = self.keys.class_key(
            class,
            &format!("open your {class} tokens for the access process"),
        )?;
        open.insert(
            class.to_owned(),
            Open {
                key: Key::from_slice(k.bytes())?,
                until: now + self.presence,
            },
        );
        Ok(k)
    }

    /// Asks you to confirm you're here now (`sy as`), never from what's already open.
    pub fn confirm_presence(&self, reason: &str) -> Result<(), String> {
        self.keys.confirm_presence(reason)
    }

    /// Whether a class that needs presence is open now.
    pub fn is_open(&self, class: &str, now: Instant) -> bool {
        !needs_presence(class)
            || self
                .open
                .lock()
                .is_ok_and(|o| o.get(class).is_some_and(|o| now < o.until))
    }

    /// Wipes every class key held past its interval. Returns the classes closed.
    pub fn close_expired(&self, now: Instant) -> Vec<String> {
        let Ok(mut open) = self.open.lock() else {
            return vec![];
        };
        let gone: Vec<String> = open
            .iter()
            .filter(|(_, o)| now >= o.until)
            .map(|(c, _)| c.clone())
            .collect();
        for c in &gone {
            open.remove(c);
        }
        gone
    }

    fn read(&self, class: &str, now: Instant) -> Result<Option<(Key, Entries)>, String> {
        let p = self.path(class);
        let text = match std::fs::read(&p) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", p.display())),
        };
        let key = self.key(class, now)?;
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
    pub fn put(
        &self,
        identity: &str,
        class: &str,
        held: &Held,
        now: Instant,
    ) -> Result<(), String> {
        let (key, mut entries) = match self.read(class, now)? {
            Some(x) => x,
            None => (self.key(class, now)?, Entries::new()),
        };
        entries.insert(identity.to_owned(), Entry::of(held));
        self.write(class, &key, &entries)
    }

    /// `identity`'s token in `class`, if kept.
    pub fn get(&self, identity: &str, class: &str, now: Instant) -> Result<Option<Held>, String> {
        Ok(self
            .read(class, now)?
            .and_then(|(_, e)| e.get(identity).map(Entry::held)))
    }

    /// Removes `identity` from every class. Returns whether anything was kept.
    pub fn remove(&self, identity: &str, now: Instant) -> Result<bool, String> {
        let mut any = false;
        for class in self.classes()? {
            any |= self.remove_from(&class, identity, now)?;
        }
        Ok(any)
    }

    fn remove_from(&self, class: &str, identity: &str, now: Instant) -> Result<bool, String> {
        let Some((key, mut entries)) = self.read(class, now)? else {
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
    use super::{KEYCHAIN_SERVICE, Key, KeyStore, needs_presence};
    use security_framework::access_control::{ProtectionMode, SecAccessControl};
    use security_framework::item::{
        ItemClass, ItemSearchOptions, KeyClass, Location, Reference, SearchResult,
    };
    use security_framework::key::{Algorithm, GenerateKeyOptions, KeyType, SecKey, Token};
    use security_framework::passwords::{generic_password, set_generic_password_options};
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

    fn item(class: &str) -> PasswordOptions {
        let mut o = PasswordOptions::new_generic_password(KEYCHAIN_SERVICE, class);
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

        /// Unwrapping with the presence key asks every time. The first use only makes the
        /// class key (making it asks nothing), so it unwraps once more to ask.
        fn confirm_presence(&self, reason: &str) -> Result<(), String> {
            let existed = generic_password(item(super::CONFIRM_CLASS)).is_ok();
            self.class_key(super::CONFIRM_CLASS, reason)?;
            if !existed {
                self.class_key(super::CONFIRM_CLASS, reason)?;
            }
            Ok(())
        }

        fn class_key(&self, class: &str, _reason: &str) -> Result<Key, String> {
            let presence = needs_presence(class);
            let se = enclave_key(presence)?;
            match generic_password(item(class)) {
                Ok(wrapped) => {
                    let plain = Zeroizing::new(
                        se.decrypt_data(ALG, &wrapped)
                            .map_err(|e| format!("unwrapping the {class} key: {e}"))?,
                    );
                    return Key::from_slice(&plain);
                }
                Err(e) if e.code() == NOT_FOUND => {}
                Err(e) => return Err(explain(e.code(), &format!("reading the {class} key"))),
            }
            let key = Key::random()?;
            let public = se
                .public_key()
                .ok_or("the Secure Enclave key has no public half")?;
            let wrapped = public
                .encrypt_data(ALG, key.bytes())
                .map_err(|e| format!("wrapping the {class} key: {e}"))?;
            let mut o = item(class);
            o.set_access_control(
                SecAccessControl::create_with_protection(
                    Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly),
                    0,
                )
                .map_err(|e| explain(e.code(), "the class key's access control"))?,
            );
            set_generic_password_options(&wrapped, o)
                .map_err(|e| explain(e.code(), &format!("keeping the {class} key")))?;
            Ok(key)
        }
    }
}
