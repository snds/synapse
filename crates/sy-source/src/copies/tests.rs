use std::cell::RefCell;

use sy_model::sources::SourceKind;

use super::*;

const BARE: &str = "---\nname: bare\ndescription: Has no licence.\n---\nHello.\n";

fn write(at: &Path, text: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

/// Packages that install without a network, or never do.
#[derive(Default)]
struct Fake {
    fails: bool,
    did: RefCell<Vec<String>>,
}

impl Packages for Fake {
    fn pypi(&self, _: &str, _: &str, _: &Path) -> Result<(), String> {
        Ok(())
    }

    fn npm(&self, name: &str, version: &str, cache: &Path, _: &Path) -> Result<(), String> {
        if self.fails {
            return Err("no network".to_owned());
        }
        self.did.borrow_mut().push(format!("add {name} {version}"));
        write(&cache.join("_cacache/x"), "x");
        Ok(())
    }

    fn npm_drop(&self, name: &str, version: &str, _: &Path) {
        self.did.borrow_mut().push(format!("drop {name} {version}"));
    }
}

/// A lock with one linked skill, its docs, a package and a connection.
fn lock(up: &Path) -> SourcesLock {
    let hash = sy_model::sources::content_hash(&up.join("skills/bare")).unwrap();
    let part = |id: &str, kind: &str, path: &str| {
        serde_json::json!({"id": id, "kind": kind, "name": id, "on": true, "source": "up",
            "path": path, "licence": "NONE"})
    };
    let mut package = part("pkg", "package", "packages/pkg");
    package["published"] = "npm:@o/pkg".into();
    package["version"] = "1.0.0".into();
    let parts = [
        part("bare", "skill", "skills/bare"),
        part("docs", "docs", "docs"),
        package,
        part("live", "connection", "."),
    ];
    let v = serde_json::json!({
        "version": 3,
        "sources": [{"id": "up", "kind": SourceKind::GitRepo, "location": up, "enabled": true,
            "muted": false, "rank": 1}],
        "integrations": [{"id": "up", "name": "Up", "added": "2026-12-28", "on": true,
            "projects": "all", "chats": true, "review": "off",
            "permissions": {"reads": "always", "changes": "ask-first", "runs": "ask-first",
                "sends": "ask-first"},
            "parts": parts}],
        "entries": [{"item": {"source": "up", "path": "skills/bare"}, "kind": "skill",
            "version": format!("hash:{hash}"), "hash": hash, "licence": "NONE",
            "adopted": "2026-12-28", "mode": "link"}],
    });
    sy_model::sources::parse(&v.to_string()).unwrap()
}

#[test]
fn each_part_gets_a_copy_that_outlives_its_source_and_goes_when_it_is_removed() {
    let d = tempfile::tempdir().unwrap();
    let up = d.path().join("up");
    write(&up.join("skills/bare/SKILL.md"), BARE);
    write(&up.join("docs/start.md"), "Start here.\n");
    std::fs::write(up.join("docs/tour.mp4"), vec![0xff; MEDIA_MAX + 1]).unwrap();
    let mut lock = lock(&up);
    let cx = Context::new(d.path().join("ws"), d.path().join("cache"));
    let copies = Copies::at(d.path().join("copies"));
    let fake = Fake::default();
    let at = |lock: &SourcesLock, id: &str| {
        let i = &lock.integrations[0];
        copies.found(lock, i, i.parts.iter().find(|p| p.id == id).unwrap())
    };

    assert_eq!(
        copies.sync(&lock, &Default::default(), &cx, &fake),
        BTreeMap::new()
    );
    assert_eq!(*fake.did.borrow(), ["add @o/pkg 1.0.0"]);
    assert_eq!(at(&lock, "live"), None);
    // The source is gone, and the copies still work.
    std::fs::remove_dir_all(&up).unwrap();
    assert_eq!(
        copies.sync(&lock, &Default::default(), &cx, &fake),
        BTreeMap::new()
    );
    // A linked item's copy is the item itself, so the router can check it against the lock.
    let bare = at(&lock, "bare").unwrap();
    assert!(bare.join("SKILL.md").exists());
    let hash = sy_model::sources::content_hash(&bare).unwrap();
    assert_eq!(hash, lock.entries[0].hash);
    let docs = at(&lock, "docs").unwrap();
    assert!(docs.join("start.md").exists() && !docs.join("tour.mp4").exists());
    assert_eq!(fake.did.borrow().len(), 1);

    // Quarantined keeps its copy; removed doesn't.
    lock.entries[0].held = Some(Held::Quarantined);
    lock.integrations[0].parts[1].held = Some(Held::Removed);
    copies.sync(&lock, &Default::default(), &cx, &fake);
    assert!(at(&lock, "bare").is_some());
    assert_eq!(at(&lock, "docs"), None);
    lock.entries[0].held = Some(Held::Removed);
    copies.sync(&lock, &Default::default(), &cx, &fake);
    assert_eq!(at(&lock, "bare"), None);

    // A new version that can't be fetched leaves the old one; once it can, the old one goes.
    let set = |lock: &mut SourcesLock, v: &str| {
        let parts = &mut lock.integrations[0].parts;
        let p = parts.iter_mut().find(|p| p.id == "pkg").unwrap();
        p.version = Some(v.to_owned());
    };
    set(&mut lock, "2.0.0");
    let offline = Fake {
        fails: true,
        ..Fake::default()
    };
    assert_eq!(
        copies.sync(&lock, &Default::default(), &cx, &offline).len(),
        1
    );
    assert_eq!(at(&lock, "pkg"), None);
    set(&mut lock, "1.0.0");
    assert!(at(&lock, "pkg").is_some());
    set(&mut lock, "2.0.0");
    copies.sync(&lock, &Default::default(), &cx, &fake);
    let did = fake.did.borrow();
    assert_eq!(did[1..], ["add @o/pkg 2.0.0", "drop @o/pkg 1.0.0"]);
}

#[test]
fn one_that_cant_be_copied_says_why_and_stops_no_other() {
    let d = tempfile::tempdir().unwrap();
    let up = d.path().join("up");
    write(&up.join("skills/bare/SKILL.md"), BARE);
    write(&up.join("docs/start.md"), "Start here.\n");
    let lock = lock(&up);
    write(&up.join("skills/bare/SKILL.md"), "Changed since.\n");
    let cx = Context::new(d.path().join("ws"), d.path().join("cache"));
    let copies = Copies::at(d.path().join("copies"));
    let offline = Fake {
        fails: true,
        ..Fake::default()
    };
    let failed = copies.sync(&lock, &Default::default(), &cx, &offline);
    let failed: Vec<_> = failed["up"]
        .iter()
        .map(|(p, e)| (p.as_str(), e.as_str()))
        .collect();
    assert_eq!(
        failed,
        [("bare", "bare in Up changed."), ("pkg", "no network")]
    );
    let i = &lock.integrations[0];
    let docs = i.parts.iter().find(|p| p.id == "docs").unwrap();
    assert!(copies.found(&lock, i, docs).is_some());
}

#[test]
fn a_name_stays_one_folder_and_a_worktree_shares_its_main_checkouts_key() {
    assert_eq!(plain("@o/pkg"), "@o+pkg");
    assert_eq!(plain(".."), "+");
    // The workspace's shared cases hold this pair too.
    assert_eq!(short_key("/srv/projects/workspace"), "3846e320cce52393");
    let d = tempfile::tempdir().unwrap();
    let (main, tree) = (d.path().join("main"), d.path().join("tree"));
    std::fs::create_dir_all(main.join(".git/worktrees/tree")).unwrap();
    let at = main.join(".git/worktrees/tree");
    write(&tree.join(".git"), &format!("gitdir: {}\n", at.display()));
    assert_eq!(key(&tree), key(&main));
}
