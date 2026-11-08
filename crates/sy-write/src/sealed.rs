//! Sealed facts (Stage 4, item 15; D64, D111, D207): sensitive specifics kept out of plain files.
//!
//! - **The persona store:** each persona's values, `age`-encrypted (D73) under that persona's own
//!   key, in the app's data folder, outside git, per device until Stage 6 (D111). The persona key
//!   is itself sealed to the keys that may open it: the device data key and, if you give one, a
//!   recovery key. A plain index beside it names the slots it holds (`n-4k2m9c7d.ds_package`), never
//!   their values.
//! - **Sealed slots** in plain files keep a generic stand-in between markers (model v1 §9.1):
//!   `<!-- sy:sealed n-4k2m9c7d.ds_package -->[the employer's package]<!-- /sy:sealed -->`.
//!   [`slots`] finds them; with an open store, [`resolve`] pairs each with its value.
//! - **The write guard:** while armed, every write through this crate (a proposal, the Library's
//!   editor, a merge's result, an agent's fix) is refused if it would put a sealed value into a file
//!   more times than the file already had it. The refusal names the slot and the file, never the
//!   value. While a store exists but its values aren't open (locked), writes are refused outright,
//!   since nothing could check them.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};

use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

/// The shortest value a slot may hold: a shorter one would match ordinary text everywhere.
pub const MIN_VALUE: usize = 4;

fn valid_persona(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 40
        && p.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// `node.field`, as a sealed marker names it.
pub fn valid_slot(s: &str) -> bool {
    let Some((node, field)) = s.split_once('.') else {
        return false;
    };
    !node.is_empty()
        && node
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !field.is_empty()
        && field.split('.').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        })
}

/// A value, wiped from memory when dropped.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Value(String);

impl Value {
    pub fn new(s: String) -> Value {
        Value(s)
    }
    /// The value itself. Callers never log or print it.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl Drop for Value {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Value(…)")
    }
}

/// The plain index beside a persona's store: what's there, never a value.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Index {
    pub persona: String,
    /// The persona key's public half: values are sealed to it.
    pub recipient: String,
    pub slots: Vec<String>,
}

/// The persona stores in one folder (the app's data folder's `sealed/`).
pub struct Store {
    dir: PathBuf,
}

fn encrypt(recipients: &[age::x25519::Recipient], plain: &[u8]) -> Result<Vec<u8>, String> {
    let rs: Vec<&dyn age::Recipient> = recipients
        .iter()
        .map(|r| r as &dyn age::Recipient)
        .collect();
    let enc = age::Encryptor::with_recipients(rs.into_iter()).map_err(|e| e.to_string())?;
    let mut out = vec![];
    let armor = age::armor::ArmoredWriter::wrap_output(&mut out, age::armor::Format::AsciiArmor)
        .map_err(|e| e.to_string())?;
    let mut w = enc.wrap_output(armor).map_err(|e| e.to_string())?;
    w.write_all(plain).map_err(|e| e.to_string())?;
    w.finish()
        .and_then(|a| a.finish())
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn decrypt(identity: &age::x25519::Identity, sealed: &[u8]) -> Result<Vec<u8>, String> {
    let d =
        age::Decryptor::new(age::armor::ArmoredReader::new(sealed)).map_err(|e| e.to_string())?;
    let mut r = d
        .decrypt(std::iter::once(identity as &dyn age::Identity))
        .map_err(|_| "this key doesn't open it".to_owned())?;
    let mut out = vec![];
    r.read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

fn private_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700));
        }
    }
    let tmp = path.with_extension("sy-tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

impl Store {
    pub fn at(dir: &Path) -> Store {
        Store {
            dir: dir.to_path_buf(),
        }
    }

    fn file(&self, persona: &str, ext: &str) -> Result<PathBuf, String> {
        if !valid_persona(persona) {
            return Err(format!(
                "{persona}: a persona id is lowercase letters, digits and dashes"
            ));
        }
        Ok(self.dir.join(format!("{persona}.{ext}")))
    }

    /// The personas with a store here.
    pub fn personas(&self) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                e.file_name()
                    .to_str()?
                    .strip_suffix(".index.json")
                    .map(str::to_owned)
            })
            .collect();
        out.sort();
        out
    }

    /// Whether any persona has a store on this device.
    pub fn any(&self) -> bool {
        !self.personas().is_empty()
    }

    pub fn index(&self, persona: &str) -> Result<Index, String> {
        let p = self.file(persona, "index.json")?;
        let t = std::fs::read_to_string(&p)
            .map_err(|_| format!("no sealed store for {persona} here"))?;
        serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// Makes a persona's store: a new persona key, sealed to `openers` (the device key, a
    /// recovery key), and an empty set of values. Refused when one exists.
    pub fn init(&self, persona: &str, openers: &[age::x25519::Recipient]) -> Result<Index, String> {
        if openers.is_empty() {
            return Err("give at least one key that may open the store".into());
        }
        if self.file(persona, "index.json")?.exists() {
            return Err(format!("{persona} already has a sealed store here"));
        }
        let key = age::x25519::Identity::generate();
        let mut secret = {
            use age::secrecy::ExposeSecret;
            key.to_string().expose_secret().to_owned()
        };
        let wrapped = encrypt(openers, secret.as_bytes());
        secret.zeroize();
        private_write(&self.file(persona, "key.age")?, &wrapped?)?;
        let index = Index {
            persona: persona.to_owned(),
            recipient: key.to_public().to_string(),
            slots: vec![],
        };
        let opened = Opened {
            persona: persona.to_owned(),
            recipient: key.to_public(),
            values: BTreeMap::new(),
        };
        opened.save(self)?;
        Ok(index)
    }

    /// Opens a persona's values with a key that may open its persona key.
    pub fn open(&self, persona: &str, opener: &age::x25519::Identity) -> Result<Opened, String> {
        let wrapped = std::fs::read(self.file(persona, "key.age")?)
            .map_err(|_| format!("no sealed store for {persona} here"))?;
        let mut secret =
            String::from_utf8(decrypt(opener, &wrapped)?).map_err(|e| e.to_string())?;
        let key: Result<age::x25519::Identity, _> = secret.trim().parse();
        secret.zeroize();
        let key = key.map_err(|_| format!("{persona}'s key doesn't read"))?;
        let sealed = std::fs::read(self.file(persona, "age")?).map_err(|e| e.to_string())?;
        let mut plain = decrypt(&key, &sealed)?;
        let map: Result<BTreeMap<String, String>, String> =
            serde_json::from_slice(&plain).map_err(|e| e.to_string());
        plain.zeroize();
        let values = map?.into_iter().map(|(k, v)| (k, Value(v))).collect();
        Ok(Opened {
            persona: persona.to_owned(),
            recipient: key.to_public(),
            values,
        })
    }
}

/// A persona's values, open in memory.
pub struct Opened {
    pub persona: String,
    recipient: age::x25519::Recipient,
    values: BTreeMap<String, Value>,
}

impl Opened {
    pub fn slots(&self) -> Vec<String> {
        self.values.keys().cloned().collect()
    }

    pub fn get(&self, slot: &str) -> Option<&Value> {
        self.values.get(slot)
    }

    /// Sets a slot's value. Refused for a malformed slot or a value too short to guard.
    pub fn set(&mut self, slot: &str, value: Value) -> Result<(), String> {
        if !valid_slot(slot) {
            return Err(format!(
                "{slot}: a slot is <node>.<field>, as its sealed marker names it"
            ));
        }
        if value.reveal().trim().chars().count() < MIN_VALUE {
            return Err(format!(
                "a sealed value needs at least {MIN_VALUE} characters, or the guard would match ordinary text"
            ));
        }
        self.values
            .insert(slot.to_owned(), Value(value.reveal().trim().to_owned()));
        Ok(())
    }

    pub fn remove(&mut self, slot: &str) -> bool {
        self.values.remove(slot).is_some()
    }

    /// Seals the values to the persona key and writes them, with the plain index.
    pub fn save(&self, store: &Store) -> Result<(), String> {
        let map: BTreeMap<&str, &str> = self
            .values
            .iter()
            .map(|(k, v)| (k.as_str(), v.reveal()))
            .collect();
        let mut plain = serde_json::to_vec(&map).map_err(|e| e.to_string())?;
        let sealed = encrypt(std::slice::from_ref(&self.recipient), &plain);
        plain.zeroize();
        private_write(&store.file(&self.persona, "age")?, &sealed?)?;
        let index = Index {
            persona: self.persona.clone(),
            recipient: self.recipient.to_string(),
            slots: self.slots(),
        };
        private_write(
            &store.file(&self.persona, "index.json")?,
            (serde_json::to_string_pretty(&index).map_err(|e| e.to_string())? + "\n").as_bytes(),
        )
    }

    /// The values, for arming the guard.
    pub fn values(&self) -> Vec<(String, Value)> {
        self.values
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

// ---- slots in plain files ----

/// One sealed slot in a text: its name, its stand-in and its 1-based line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Slot {
    pub slot: String,
    pub stand_in: String,
    pub line: usize,
}

/// The sealed slots in a text, by the model's markers.
pub fn slots(text: &str) -> Vec<Slot> {
    sy_model::markers::scan(text)
        .0
        .into_iter()
        .filter_map(|r| match r.kind {
            sy_model::markers::Kind::Sealed { node, field } => Some(Slot {
                slot: format!("{node}.{field}"),
                stand_in: text[r.inner.0..r.inner.1].to_owned(),
                line: r.line,
            }),
            _ => None,
        })
        .collect()
}

/// Each slot in a text with its value from an open store, when the store has one.
pub fn resolve<'a>(text: &str, opened: &'a Opened) -> Vec<(Slot, Option<&'a Value>)> {
    slots(text)
        .into_iter()
        .map(|s| {
            let v = opened.get(&s.slot);
            (s, v)
        })
        .collect()
}

// ---- the write guard ----

#[derive(Default)]
struct Guard {
    /// A store exists on this device: writes are checked, or refused while its values are closed.
    present: bool,
    values: Vec<(String, Value)>,
}

/// The guard, by workspace root: the service arms its workspace's.
static GUARD: LazyLock<RwLock<BTreeMap<PathBuf, Guard>>> =
    LazyLock::new(|| RwLock::new(BTreeMap::new()));

fn key(root: &Path) -> PathBuf {
    std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

/// Arms the guard for writes into `root` with open values (the service does this on unlock).
pub fn arm(root: &Path, values: Vec<(String, Value)>) {
    if let Ok(mut g) = GUARD.write() {
        g.insert(
            key(root),
            Guard {
                present: true,
                values,
            },
        );
    }
}

/// Says a store exists while its values are closed (locked): every write into `root` is refused
/// until [`arm`]. With `false`, the guard for `root` is off (no store on this device).
pub fn closed(root: &Path, present: bool) {
    if let Ok(mut g) = GUARD.write() {
        if present {
            g.insert(
                key(root),
                Guard {
                    present: true,
                    values: vec![],
                },
            );
        } else {
            g.remove(&key(root));
        }
    }
}

/// How many times `needle` appears in `hay`, ignoring ASCII case.
fn count(hay: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let h = hay.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    h.matches(n.as_str()).count()
}

/// The guard's check of one write: Err names the slot and the file, never the value.
pub fn check_with(
    values: &[(String, Value)],
    path: &str,
    before: &[u8],
    after: &[u8],
) -> Result<(), String> {
    let b = String::from_utf8_lossy(before);
    let a = String::from_utf8_lossy(after);
    for (slot, v) in values {
        if count(&a, v.reveal()) > count(&b, v.reveal()) {
            return Err(format!(
                "{path}: the write would put {slot}'s sealed value into a plain file; keep its sealed marker and stand-in there instead"
            ));
        }
    }
    Ok(())
}

/// The guard's check, used by every write in this crate. A root it was armed for is checked
/// against its values, or refused while they're closed; any other root (a new workspace, an
/// import's copy) is checked against every value armed anywhere.
pub fn check(root: &Path, path: &str, before: &[u8], after: &[u8]) -> Result<(), String> {
    let Ok(g) = GUARD.read() else {
        return Err("the sealed-facts guard isn't readable, so nothing is written".into());
    };
    if g.is_empty() {
        return Ok(());
    }
    match g.get(&key(root)) {
        Some(mine) if mine.present && mine.values.is_empty() => Err(format!(
            "{path}: sealed facts are locked on this device, so this write can't be checked; unlock and try again"
        )),
        Some(mine) => check_with(&mine.values, path, before, after),
        None => {
            let all: Vec<(String, Value)> =
                g.values().flat_map(|x| x.values.iter().cloned()).collect();
            check_with(&all, path, before, after)
        }
    }
}

/// Every place a value sits in plain text (A10's sweep): `(file, line, slot)`.
pub fn sweep(
    files: &[(String, String)],
    values: &[(String, Value)],
) -> Vec<(String, usize, String)> {
    let mut out = vec![];
    for (path, text) in files {
        for (n, line) in text.lines().enumerate() {
            for (slot, v) in values {
                if count(line, v.reveal()) > 0 {
                    out.push((path.clone(), n + 1, slot.clone()));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Change, Proposal, Refused};
    use std::time::Duration;

    const CANARY: &str = "ds-internal.acme-employer.example";

    fn store() -> (
        tempfile::TempDir,
        Store,
        age::x25519::Identity,
        age::x25519::Identity,
    ) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(&d.path().join("sealed"));
        let device = age::x25519::Identity::generate();
        let recovery = age::x25519::Identity::generate();
        s.init("work", &[device.to_public(), recovery.to_public()])
            .unwrap();
        (d, s, device, recovery)
    }

    #[test]
    fn values_are_sealed_per_persona_and_open_with_either_key() {
        let (d, s, device, recovery) = store();
        let mut o = s.open("work", &device).unwrap();
        o.set("n-4k2m9c7d.ds_package", Value::new(CANARY.into()))
            .unwrap();
        o.save(&s).unwrap();
        // Nothing on disk carries the value: not the store, the key or the index.
        for e in std::fs::read_dir(d.path().join("sealed"))
            .unwrap()
            .flatten()
        {
            let bytes = std::fs::read(e.path()).unwrap();
            assert!(
                !String::from_utf8_lossy(&bytes).contains(CANARY),
                "{}",
                e.path().display()
            );
        }
        assert_eq!(s.index("work").unwrap().slots, ["n-4k2m9c7d.ds_package"]);
        assert_eq!(s.personas(), ["work"]);
        let again = s.open("work", &recovery).unwrap();
        assert_eq!(again.get("n-4k2m9c7d.ds_package").unwrap().reveal(), CANARY);
        let stranger = age::x25519::Identity::generate();
        assert!(s.open("work", &stranger).is_err());
        assert!(
            s.init("work", &[device.to_public()]).is_err(),
            "never replaced"
        );
        assert!(format!("{:?}", again.get("n-4k2m9c7d.ds_package").unwrap()) == "Value(…)");
    }

    #[test]
    fn a_slot_is_named_like_its_marker_and_a_short_value_is_refused() {
        let (_d, s, device, _) = store();
        let mut o = s.open("work", &device).unwrap();
        assert!(o.set("no-field", Value::new(CANARY.into())).is_err());
        assert!(o.set("n-1.Field", Value::new(CANARY.into())).is_err());
        assert!(
            o.set("n-1.host", Value::new("abc".into()))
                .unwrap_err()
                .contains("at least")
        );
        assert!(Store::at(Path::new("/x")).open("../etc", &device).is_err());
    }

    #[test]
    fn slots_in_a_plain_file_keep_their_stand_in_and_resolve_when_open() {
        let (_d, s, device, _) = store();
        let mut o = s.open("work", &device).unwrap();
        o.set("n-4k2m9c7d.ds_package", Value::new(CANARY.into()))
            .unwrap();
        let text = "Fixes land in\n<!-- sy:sealed n-4k2m9c7d.ds_package -->[the employer's package]<!-- /sy:sealed --> first.\n`<!-- sy:sealed n-x.y -->[in code]<!-- /sy:sealed -->`\n";
        let found = slots(text);
        assert_eq!(found.len(), 1, "markers in code are only examples");
        assert_eq!(found[0].stand_in, "[the employer's package]");
        assert_eq!(found[0].line, 2);
        let r = resolve(text, &o);
        assert_eq!(r[0].1.unwrap().reveal(), CANARY);
    }

    fn propose(root: &Path, rel: &str, after: &str) -> Result<crate::Applied, Refused> {
        let before = std::fs::read(root.join(rel)).unwrap_or_default();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![Change::new(rel, before, after.as_bytes().to_vec())],
        };
        crate::apply(root, &p, Duration::ZERO)
    }

    #[test]
    fn the_guard_refuses_a_sealed_value_in_any_write_and_names_only_the_slot() {
        let ws = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let values = vec![(
            "n-4k2m9c7d.ds_package".to_owned(),
            Value::new(CANARY.into()),
        )];
        arm(ws.path(), values.clone());
        // An agent's fix, a merge's result or the editor: all go through apply.
        let e = propose(
            ws.path(),
            "note.md",
            &format!("See {}.\n", CANARY.to_uppercase()),
        )
        .unwrap_err();
        let Refused::Sealed(msg) = &e else {
            panic!("{e:?}")
        };
        assert!(
            msg.contains("n-4k2m9c7d.ds_package") && !msg.to_lowercase().contains(CANARY),
            "{msg}"
        );
        assert!(!ws.path().join("note.md").exists(), "nothing written");
        // Plain text without it is fine; so is a file that already had it, edited elsewhere.
        propose(ws.path(), "note.md", "The stand-in only.\n").unwrap();
        std::fs::write(ws.path().join("old.md"), format!("legacy {CANARY}\n")).unwrap();
        propose(ws.path(), "old.md", &format!("legacy {CANARY}\nmore\n")).unwrap();
        assert!(
            propose(ws.path(), "old.md", &format!("{CANARY} {CANARY}\n")).is_err(),
            "a second copy"
        );
        // Another root (an import's copy) is checked against every armed value.
        assert!(propose(other.path(), "x.md", CANARY).is_err());
        // Locked: nothing can be checked, so nothing is written.
        closed(ws.path(), true);
        assert!(
            propose(ws.path(), "note.md", "hello\n")
                .unwrap_err()
                .to_string()
                .contains("locked")
        );
        closed(ws.path(), false);
        propose(ws.path(), "note.md", "hello\n").unwrap();
        // A10's sweep finds a value already sitting in a file.
        let hits = sweep(
            &[("old.md".into(), format!("a\nlegacy {CANARY}\n"))],
            &values,
        );
        assert_eq!(
            hits,
            [("old.md".to_owned(), 2, "n-4k2m9c7d.ds_package".to_owned())]
        );
    }
}
