//! Sealed facts in the service (Stage 4, item 15; D207): the write guard armed for the open
//! workspace. Unlocked, each persona store on this device is opened with the device data key and
//! its values arm the guard; locked, or with a store the key can't open, writes into the workspace
//! are refused, since nothing could check them. No store here: the guard is off.

use std::path::{Path, PathBuf};

use sy_write::sealed;

/// The persona stores: the app's data folder's `sealed/`.
pub fn dir() -> Option<PathBuf> {
    crate::settings::data_dir().map(|d| d.join("sealed"))
}

/// Arms or closes the guard for `root`, from the stores in `dir` and the device key, if unlocked.
/// Answers how many values arm it.
pub fn refresh_at(dir: &Path, root: &Path, key: Option<&age::x25519::Identity>) -> usize {
    let store = sealed::Store::at(dir);
    if !store.any() {
        sealed::closed(root, false);
        return 0;
    }
    let Some(key) = key else {
        sealed::closed(root, true);
        return 0;
    };
    let mut values = vec![];
    for p in store.personas() {
        match store.open(&p, key) {
            Ok(o) => values.extend(o.values()),
            // A store this device's key can't open can't be checked: fail closed.
            Err(_) => {
                sealed::closed(root, true);
                return 0;
            }
        }
    }
    let n = values.len();
    if n == 0 {
        // Stores with no values yet: nothing to guard.
        sealed::closed(root, false);
    } else {
        sealed::arm(root, values);
    }
    n
}

/// [`refresh_at`] with this device's stores.
pub fn refresh(root: &Path, key: Option<&age::x25519::Identity>) -> usize {
    match dir() {
        Some(d) => refresh_at(&d, root, key),
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guard_follows_the_lock() {
        let d = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let dir = d.path().join("sealed");
        assert_eq!(refresh_at(&dir, root.path(), None), 0, "no store: off");
        let key = age::x25519::Identity::generate();
        let store = sealed::Store::at(&dir);
        store.init("work", &[key.to_public()]).unwrap();
        let mut o = store.open("work", &key).unwrap();
        o.set(
            "n-1.host",
            sealed::Value::new("build.acme-employer.example".into()),
        )
        .unwrap();
        o.save(&store).unwrap();
        let write = |text: &str| {
            sy_write::apply(
                root.path(),
                &sy_write::Proposal {
                    title: "t".into(),
                    why: "w".into(),
                    changes: vec![sy_write::Change::new(
                        "a.md",
                        vec![],
                        text.as_bytes().to_vec(),
                    )],
                },
                std::time::Duration::ZERO,
            )
        };
        refresh_at(&dir, root.path(), None);
        assert!(write("hello\n").is_err(), "locked: nothing can be checked");
        assert_eq!(refresh_at(&dir, root.path(), Some(&key)), 1);
        write("hello\n").unwrap();
        assert!(write("see build.acme-employer.example\n").is_err());
        let stranger = age::x25519::Identity::generate();
        refresh_at(&dir, root.path(), Some(&stranger));
        assert!(
            write("again\n").is_err(),
            "a store this key can't open fails closed"
        );
        sealed::closed(root.path(), false);
    }
}
