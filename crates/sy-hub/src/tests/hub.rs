//! L5.1: the hub's SQLite live state and its git ledger.

use std::path::Path;
use std::process::Command;

use super::{repo, session};
use crate::registry::{self, Store};
use crate::{ledger, score, store};

fn out(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Everything about a checkout that project work depends on.
fn project_state(dir: &Path) -> String {
    [
        out(dir, &["for-each-ref"]),
        out(dir, &["status", "--porcelain=v1", "--untracked-files=all"]),
        out(dir, &["rev-parse", "HEAD"]),
        out(dir, &["config", "--local", "--list"]),
    ]
    .join("\n--\n")
}

#[test]
fn live_state_is_one_sqlite_file_that_every_opener_shares() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &clone, "a");
    registry::claim(&store, &a, "paths", &["a.txt".to_owned()]).unwrap();

    assert!(reg.path().join(store::DB).is_file());
    assert!(
        !reg.path().join("registry.json").exists(),
        "no JSON file now"
    );
    let again = Store::at(reg.path()).read().unwrap();
    assert_eq!(again.session("a").unwrap().id, "a");
    assert_eq!(again.claims_of("a").count(), 1);
    let device = store.device().unwrap();
    assert!(device.starts_with("d-") && device.len() == 34, "{device}");
    assert_eq!(Store::at(reg.path()).device().unwrap(), device, "kept");
}

#[test]
fn an_empty_store_reads_as_empty_and_makes_nothing() {
    let reg = tempfile::tempdir().unwrap();
    let dir = reg.path().join("not-yet");
    let r = Store::at(&dir).read().unwrap();
    assert!(r.sessions.is_empty());
    assert!(!dir.exists());
}

#[test]
fn the_old_json_registry_is_read_in_once_and_kept_aside() {
    let reg = tempfile::tempdir().unwrap();
    std::fs::write(
        reg.path().join("registry.json"),
        r#"{"sessions":[{"id":"old","repo":"/r/.git","worktree":"/r","branch":"main","surface":"cli","agent":"t","model":null,"item":null,"pr":null,"started":1,"heartbeat":1,"attended":null,"pinned":false,"ended":null}],"claims":[{"session":"old","kind":"main","values":[],"at":1}],"reserved":[{"repo":"/r/.git","file":"docs/decisions.md","id":"D9","session":"old","at":4102444799}],"paused":[],"log":[{"at":1,"repo":"/r/.git","kind":"begin","session":"old","what":"old began"}]}"#,
    )
    .unwrap();
    let store = Store::at(reg.path());
    let r = store.read().unwrap();
    assert!(r.session("old").is_some());
    assert_eq!(r.reserved[0].id, "D9");
    assert!(!reg.path().join("registry.json").exists());
    assert!(reg.path().join("registry.json.imported").is_file());

    store.change(|_, _| Ok(())).unwrap();
    let r = store.read().unwrap();
    assert_eq!(r.sessions.len(), 1, "read in once");
    assert_eq!(
        r.log.iter().filter(|e| e.what == "old began").count(),
        1,
        "its log too, once"
    );
}

#[test]
fn an_unreadable_old_registry_is_set_aside_not_fatal() {
    let reg = tempfile::tempdir().unwrap();
    std::fs::write(reg.path().join("registry.json"), "{ not json").unwrap();
    let r = Store::at(reg.path()).read().unwrap();
    assert!(r.sessions.is_empty());
    assert!(reg.path().join("registry.json.unreadable").is_file());
}

#[test]
fn a_store_from_a_newer_synapse_is_refused_not_changed() {
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    store.change(|_, _| Ok(())).unwrap();
    let c = rusqlite::Connection::open(store.db()).unwrap();
    c.execute_batch("PRAGMA user_version = 99").unwrap();
    drop(c);
    let e = store.read().unwrap_err();
    assert!(e.contains("newer Synapse"), "{e}");
    assert!(store.change(|_, _| Ok(())).is_err());
}

#[test]
fn a_failed_change_saves_nothing() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    session(&store, &clone, "a");
    let e = store
        .change(|r, _| -> Result<(), String> {
            r.sessions.clear();
            Err("no".to_owned())
        })
        .unwrap_err();
    assert_eq!(e, "no");
    assert!(store.read().unwrap().session("a").is_some());
}

#[test]
fn changes_from_many_threads_are_never_lost() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let handles: Vec<_> = (0..8)
        .map(|i| {
            let (dir, clone) = (reg.path().to_path_buf(), clone.clone());
            std::thread::spawn(move || {
                let store = Store::at(dir);
                let id = session(&store, &clone, &format!("s{i}"));
                registry::claim(&store, &id, "item", &[format!("i-{i}")]).unwrap();
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let r = Store::at(reg.path()).read().unwrap();
    assert_eq!(r.sessions.len(), 8);
    assert_eq!(r.claims.len(), 8);
}

#[test]
fn what_happened_goes_to_the_git_ledger_in_order() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &clone, "a");
    registry::claim(&store, &a, "main", &[]).unwrap();
    registry::end(&store, &a).unwrap();

    assert_eq!(
        ledger::pending(&store).unwrap(),
        0,
        "written as it happened"
    );
    let entries = ledger::read(&store).unwrap();
    let kinds: Vec<&str> = entries.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["begin", "claim", "end"]);
    let device = store.device().unwrap();
    assert!(entries.iter().all(|e| e.device == device));
    assert!(entries.windows(2).all(|w| w[0].seq < w[1].seq));
    assert!(entries[0].repo.ends_with(".git"));
    assert!(entries[0].time.ends_with('Z') && entries[0].time.len() == 20);

    // One ref per device, one file per day, in the hub's own repository.
    let gd = ledger::dir(&store);
    let refs = out(&gd, &["for-each-ref", "--format=%(refname)"]);
    assert_eq!(refs.trim(), format!("refs/hub/{device}"));
    let files = out(&gd, &["ls-tree", "-r", "--name-only", refs.trim()]);
    assert_eq!(
        files.trim(),
        format!("events/{}.jsonl", &entries[0].time[..10])
    );
    // Each write is a commit on top of the last: history, never rewritten.
    let count = out(&gd, &["rev-list", "--count", refs.trim()]);
    assert_eq!(count.trim(), "3");
}

#[test]
fn the_ledger_never_touches_the_project() {
    let (_d, clone) = repo();
    let before = project_state(&clone);
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &clone, "a");
    registry::claim(&store, &a, "paths", &["a.txt".to_owned()]).unwrap();
    score::check_paths(&store, &a, &["a.txt".to_owned()]).unwrap();
    registry::end(&store, &a).unwrap();
    assert!(!ledger::read(&store).unwrap().is_empty());
    assert_eq!(project_state(&clone), before);
}

#[test]
fn a_ledger_that_cant_be_written_never_fails_a_change_and_catches_up() {
    // LS11: the hub failing must not stop work. Here its ledger can't be made.
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    std::fs::write(ledger::dir(&store), "in the way").unwrap();

    let a = session(&store, &clone, "a");
    registry::claim(&store, &a, "main", &[]).unwrap();
    assert_eq!(store.read().unwrap().claims_of(&a).count(), 1);
    assert_eq!(ledger::pending(&store).unwrap(), 2, "kept for later");
    assert!(ledger::flush(&store).is_err());

    std::fs::remove_file(ledger::dir(&store)).unwrap();
    registry::end(&store, &a).unwrap();
    assert_eq!(ledger::pending(&store).unwrap(), 0);
    let kinds: Vec<String> = ledger::read(&store)
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds, ["begin", "claim", "end"], "each once, in order");
}

#[test]
fn the_view_keeps_the_newest_entries_and_the_ledger_keeps_all() {
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let n = registry::LOG_MAX + 100;
    store
        .change(|r, at| {
            for i in 0..n {
                r.log.push(registry::Event {
                    at,
                    repo: "/r/.git".to_owned(),
                    kind: "pin".to_owned(),
                    session: None,
                    what: format!("e{i}"),
                });
            }
            Ok(())
        })
        .unwrap();
    let r = store.read().unwrap();
    assert_eq!(r.log.len(), registry::LOG_MAX);
    assert_eq!(r.log.last().unwrap().what, format!("e{}", n - 1), "newest");
    assert_eq!(ledger::read(&store).unwrap().len(), n);
}

#[test]
fn a_broken_hub_is_an_error_the_callers_let_through() {
    // The hooks treat any error as "allow" (fails open, plan 13 §6.3); here the error is plain.
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let a = session(&store, &clone, "a");
    std::fs::write(store.db(), "not a database at all, just text").unwrap();
    let _ = std::fs::remove_file(reg.path().join(format!("{}-wal", store::DB)));
    let _ = std::fs::remove_file(reg.path().join(format!("{}-shm", store::DB)));
    assert!(store.read().is_err());
    assert!(score::check_paths(&store, &a, &["a.txt".to_owned()]).is_err());
}

#[test]
fn times_are_iso_in_utc() {
    assert_eq!(ledger::iso(0), "1970-01-01T00:00:00Z");
    assert_eq!(ledger::iso(951_782_400 + 3661), "2000-02-29T01:01:01Z");
    assert_eq!(ledger::iso(1_763_251_200), "2025-11-16T00:00:00Z");
    assert_eq!(ledger::iso(4_102_444_799), "2099-12-31T23:59:59Z");
}
