//! L5.4: leases. Durations on the steady clock, margins, the grant counter, the contested state,
//! security review LS10 (forged or replayed leases; a removed device's leases refused by epoch) and
//! exit test X14 (a killed session's lease expires on time).

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{repo, session};
use crate::lease::{
    self, Lease, LeaseMode, LeaseState, LeaseTarget, Received, Refused, holder_ms, margin_ms,
    others_ms,
};
use crate::registry::{self, Store};
use crate::steady::{self, Tick};

fn skill() -> LeaseTarget {
    LeaseTarget::item("skill", "03-skills/figma-use/SKILL.md")
}

/// A hub (its own store, so its own device) with one session in `dir`.
fn hub(dir: &Path, name: &str) -> (tempfile::TempDir, Store, String) {
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let s = session(&store, dir, name);
    (reg, store, s)
}

fn t0() -> Tick {
    Tick {
        mono_ms: 1_000_000,
        boot_ms: 1_700_000_000_000,
    }
}

fn granted(
    store: &Store,
    s: &str,
    target: &LeaseTarget,
    mode: LeaseMode,
    d: u64,
    t: Tick,
) -> Lease {
    lease::grant_at(store, s, target, mode, d, t)
        .unwrap()
        .lease
        .expect("granted")
        .lease
}

fn view(store: &Store, id: &str, t: Tick) -> lease::LeaseView {
    lease::list_at(store, t)
        .unwrap()
        .into_iter()
        .find(|v| v.lease.id == id)
        .unwrap()
}

/// B trusts A's lease key, as pairing will (L5.13).
fn pair(a: &Store, b: &Store) {
    let (key, public) = lease::device_key(a).unwrap();
    lease::trust(b, &a.device().unwrap(), &key, &public).unwrap();
}

fn repo_of(store: &Store, s: &str) -> String {
    store.read().unwrap().session(s).unwrap().repo.clone()
}

#[test]
fn margins_end_it_early_for_the_holder_and_late_for_everyone_else() {
    assert_eq!(margin_ms(300), 30_000);
    assert_eq!(holder_ms(300), 270_000);
    assert_eq!(others_ms(300), 330_000);
    assert_eq!(margin_ms(5), 1_000, "at least a second");
    assert_eq!(margin_ms(86_400), 30_000, "at most thirty");
    assert_eq!(holder_ms(1), 500, "never less than half");

    let (_d, clone) = repo();
    let (_r, store, a) = hub(&clone, "a");
    let l = granted(&store, &a, &skill(), LeaseMode::Exclusive, 300, t0());
    assert!(lease::holds_at(&store, &l.id, t0().plus(269_000)).unwrap());
    assert!(
        !lease::holds_at(&store, &l.id, t0().plus(270_000)).unwrap(),
        "the holder stops early"
    );
    let v = view(&store, &l.id, t0().plus(329_000));
    assert_eq!(
        v.state,
        LeaseState::Held,
        "everyone else still sees it held"
    );
    assert_eq!((v.holder_left_s, v.others_left_s), (0, 1));
    let v = view(&store, &l.id, t0().plus(330_000));
    assert_eq!(v.state, LeaseState::Expired, "and it ends late for them");
}

#[test]
fn a_clashing_lease_is_refused_and_shared_ones_sit_together() {
    let (d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let one = super::worktree(&clone, d.path(), "one");
    let a = session(&store, &clone, "a");
    let b = session(&store, &one, "b");
    let held = granted(&store, &a, &skill(), LeaseMode::Exclusive, 300, t0());

    let got = lease::grant_at(
        &store,
        &b,
        &LeaseTarget::pattern("03-skills/**"),
        LeaseMode::Shared,
        300,
        t0(),
    )
    .unwrap();
    assert!(
        got.lease.is_none(),
        "a pattern over an exclusive item clashes"
    );
    assert_eq!(got.conflicts.len(), 1);
    assert_eq!(got.conflicts[0].lease.id, held.id);
    assert_eq!(got.conflicts[0].others_left_s, 330);

    // Shared with shared is fine; a branch never clashes with a path.
    let p = LeaseTarget::pattern("docs/**");
    granted(&store, &a, &p, LeaseMode::Shared, 60, t0());
    granted(&store, &b, &p, LeaseMode::Shared, 60, t0());
    granted(
        &store,
        &b,
        &LeaseTarget::branch("main"),
        LeaseMode::Exclusive,
        60,
        t0(),
    );

    // Once the holder's lease has run out for everyone, the other session gets it.
    let later = t0().plus(others_ms(300));
    let l = granted(&store, &b, &skill(), LeaseMode::Exclusive, 300, later);
    assert_eq!(l.grant, 2, "the target's second grant");
}

#[test]
fn a_bad_lease_is_refused_before_anything_is_stored() {
    let (_d, clone) = repo();
    let (_r, store, a) = hub(&clone, "a");
    let two = LeaseTarget {
        pattern: Some("a/**".to_owned()),
        branch: Some("main".to_owned()),
        ..LeaseTarget::default()
    };
    assert!(lease::grant_at(&store, &a, &two, LeaseMode::Shared, 60, t0()).is_err());
    assert!(
        lease::grant_at(
            &store,
            &a,
            &LeaseTarget::pattern("/etc/*"),
            LeaseMode::Shared,
            60,
            t0()
        )
        .is_err()
    );
    assert!(lease::grant_at(&store, &a, &skill(), LeaseMode::Shared, 0, t0()).is_err());
    assert!(lease::grant_at(&store, &a, &skill(), LeaseMode::Shared, 86_401, t0()).is_err());
    assert!(lease::grant_at(&store, "nobody", &skill(), LeaseMode::Shared, 60, t0()).is_err());
    assert!(lease::list_at(&store, t0()).unwrap().is_empty());
}

#[test]
fn a_restart_ends_it_for_the_holder_and_restarts_it_for_everyone_else() {
    let (_d, clone) = repo();
    let (_r, store, a) = hub(&clone, "a");
    let l = granted(&store, &a, &skill(), LeaseMode::Exclusive, 60, t0());
    // After a restart the steady clock starts again near zero, and the boot moved.
    let after = Tick {
        mono_ms: 5_000,
        boot_ms: t0().boot_ms + 3_600_000,
    };
    let v = view(&store, &l.id, after);
    assert_eq!(v.state, LeaseState::Held);
    assert_eq!(v.holder_left_s, 0, "the holder treats it as over");
    assert_eq!(
        v.others_left_s,
        others_ms(60) / 1000,
        "a whole duration again"
    );
    assert!(!lease::holds_at(&store, &l.id, after).unwrap());
    let v = view(&store, &l.id, after.plus(others_ms(60)));
    assert_eq!(v.state, LeaseState::Expired);

    // The steady clock itself: same boot, forward only.
    let a = steady::now();
    std::thread::sleep(Duration::from_millis(20));
    let b = steady::now();
    assert!(b.since(a).unwrap() >= 20);
    assert_eq!(a.since(b), None, "backwards is unknown");
}

#[test]
fn the_grant_counter_goes_in_the_trailer_and_catches_a_late_commit() {
    let (_d, clone) = repo();
    let (_r, store, a) = hub(&clone, "a");
    let first = granted(&store, &a, &skill(), LeaseMode::Exclusive, 300, t0());
    assert_eq!(first.grant, 1);
    let msg = |l: &Lease| format!("Edit the skill\n\n{}\n", lease::trailer(l));
    assert_eq!(
        lease::trailer(&first),
        format!("Sy-Lease: {} grant=1", first.id)
    );
    let f = lease::fence_at(&store, &msg(&first), t0()).unwrap();
    assert_eq!(f[0].verdict, "current");

    let second = lease::renew_at(&store, &first.id, t0().plus(10_000))
        .unwrap()
        .lease
        .unwrap()
        .lease;
    assert_eq!(second.grant, 2);
    assert_eq!(
        view(&store, &first.id, t0().plus(10_000)).state,
        LeaseState::Released
    );
    let f = lease::fence_at(&store, &msg(&first), t0().plus(10_000)).unwrap();
    assert_eq!(f[0].verdict, "stale", "{}", f[0].what);
    let f = lease::fence_at(&store, &msg(&second), t0().plus(10_000)).unwrap();
    assert_eq!(f[0].verdict, "current");

    // A commit after the holder's early end is late.
    let f = lease::fence_at(&store, &msg(&second), t0().plus(10_000 + holder_ms(300))).unwrap();
    assert_eq!(f[0].verdict, "stale");
    // A wrong grant number, and a lease nobody here knows.
    let at = t0().plus(10_000);
    let forged = format!("x\n\nSy-Lease: {} grant=9\n", second.id);
    assert_eq!(
        lease::fence_at(&store, &forged, at).unwrap()[0].verdict,
        "stale"
    );
    let unknown = "x\n\nSy-Lease: lease-0000000000000000 grant=1\n";
    assert_eq!(
        lease::fence_at(&store, unknown, at).unwrap()[0].verdict,
        "unknown"
    );
    assert!(
        lease::fence_at(&store, "no trailer", at)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn ending_a_session_releases_its_leases() {
    let (_d, clone) = repo();
    let (_r, store, a) = hub(&clone, "a");
    let l = granted(&store, &a, &skill(), LeaseMode::Exclusive, 300, t0());
    registry::end(&store, &a).unwrap();
    assert_eq!(view(&store, &l.id, t0()).state, LeaseState::Released);

    let a = session(&store, &clone, "a");
    let l = granted(&store, &a, &skill(), LeaseMode::Exclusive, 300, t0());
    assert_eq!(lease::release_session_at(&store, &a, t0()).unwrap(), 1);
    assert_eq!(view(&store, &l.id, t0()).state, LeaseState::Released);
    assert!(
        !lease::release_at(&store, &l.id, t0()).unwrap(),
        "already ended"
    );
}

#[test]
fn leases_reach_the_ledger_and_the_schema_examples_read() {
    let (_d, clone) = repo();
    let (_r, store, a) = hub(&clone, "a");
    let l = granted(&store, &a, &skill(), LeaseMode::Exclusive, 60, t0());
    lease::list_at(&store, t0().plus(others_ms(60))).unwrap();
    let kinds: Vec<String> = crate::ledger::read(&store)
        .unwrap()
        .into_iter()
        .filter(|e| e.what.contains(&l.id))
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds, ["lease", "lease-expired"]);

    // What the hub writes has the schema's shape, and the schema's examples read here.
    let ours = serde_json::to_value(&l).unwrap();
    for field in [
        "id",
        "holder",
        "target",
        "mode",
        "duration_s",
        "grant",
        "epoch",
        "signature",
    ] {
        assert!(ours.get(field).is_some(), "{field}");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/v1/examples");
    for ok in ["lease.valid.json", "lease.valid-shared-pattern.json"] {
        let text = std::fs::read_to_string(root.join(ok)).unwrap();
        serde_json::from_str::<Lease>(&text).unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    let text = std::fs::read_to_string(root.join("lease.invalid-clock-time.json")).unwrap();
    assert!(
        serde_json::from_str::<Lease>(&text).is_err(),
        "a clock time is no field of ours"
    );
}

// ------------------------------------------------------------------ LS10

#[test]
fn ls10_a_lease_from_a_trusted_hub_is_accepted_once() {
    let (_d, clone) = repo();
    let (_ra, a_hub, a) = hub(&clone, "a");
    let (_rb, b_hub, _b) = hub(&clone, "b");
    pair(&a_hub, &b_hub);
    let repo = repo_of(&b_hub, "b");
    let l = granted(&a_hub, &a, &skill(), LeaseMode::Exclusive, 300, t0());

    assert_eq!(
        lease::receive_at(&b_hub, &l, &repo, t0()).unwrap(),
        Received::Accepted { contested: vec![] }
    );
    // The same lease again, while live, changes nothing and doesn't restart its time.
    assert_eq!(
        lease::receive_at(&b_hub, &l, &repo, t0().plus(200_000)).unwrap(),
        Received::Again
    );
    let v = view(&b_hub, &l.id, t0().plus(200_000));
    assert!(!v.local);
    assert_eq!(v.others_left_s, 130, "timed from the first receipt");
}

#[test]
fn ls10_forged_leases_are_refused() {
    let (_d, clone) = repo();
    let (_ra, a_hub, a) = hub(&clone, "a");
    let (_rb, b_hub, _b) = hub(&clone, "b");
    let (_rc, c_hub, c) = hub(&clone, "c");
    pair(&a_hub, &b_hub);
    pair(&c_hub, &b_hub);
    let repo = repo_of(&b_hub, "b");
    let l = granted(&a_hub, &a, &skill(), LeaseMode::Exclusive, 300, t0());
    let refused = |x: &Lease| match lease::receive_at(&b_hub, x, &repo, t0()).unwrap() {
        Received::Refused(r) => r,
        other => panic!("accepted a forged lease: {other:?}"),
    };

    // A field changed after signing: a longer lease, another holder session, a higher grant.
    let mut x = l.clone();
    x.duration_s = 86_400;
    assert_eq!(refused(&x), Refused::BadSignature);
    let mut x = l.clone();
    x.holder.session = "intruder".to_owned();
    assert_eq!(refused(&x), Refused::BadSignature);
    let mut x = l.clone();
    x.grant = 99;
    assert_eq!(refused(&x), Refused::BadSignature);

    // Signed by a key B doesn't trust.
    let (_rz, z_hub, z) = hub(&clone, "z");
    let stranger = granted(&z_hub, &z, &skill(), LeaseMode::Exclusive, 300, t0());
    assert_eq!(refused(&stranger), Refused::UnknownKey);

    // C's real key, but naming A as the holder.
    let mut x = granted(
        &c_hub,
        &c,
        &LeaseTarget::branch("c"),
        LeaseMode::Shared,
        60,
        t0(),
    );
    x.holder.device = a_hub.device().unwrap();
    assert_eq!(refused(&x), Refused::WrongDevice);

    // A lease naming B itself as holder: B's leases are granted at B, never received.
    let mut x = l.clone();
    x.holder.device = b_hub.device().unwrap();
    assert_eq!(refused(&x), Refused::OwnDevice);

    // Not well formed.
    let mut x = l.clone();
    x.signature.alg = "none".to_owned();
    assert!(matches!(refused(&x), Refused::Invalid(_)));

    // Nothing forged counts; each refusal is logged.
    assert!(lease::list_at(&b_hub, t0()).unwrap().is_empty());
    let refusals = crate::ledger::read(&b_hub)
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == "lease-refused")
        .count();
    assert_eq!(refusals, 7);
}

#[test]
fn ls10_replayed_and_stale_leases_are_refused() {
    let (_d, clone) = repo();
    let (_ra, a_hub, a) = hub(&clone, "a");
    let (_rb, b_hub, _b) = hub(&clone, "b");
    pair(&a_hub, &b_hub);
    let repo = repo_of(&b_hub, "b");
    let first = granted(&a_hub, &a, &skill(), LeaseMode::Exclusive, 60, t0());
    let second = lease::renew_at(&a_hub, &first.id, t0())
        .unwrap()
        .lease
        .unwrap()
        .lease;

    // B hears the newer grant first, so the older one is stale when it turns up.
    assert!(matches!(
        lease::receive_at(&b_hub, &second, &repo, t0()).unwrap(),
        Received::Accepted { .. }
    ));
    assert_eq!(
        lease::receive_at(&b_hub, &first, &repo, t0()).unwrap(),
        Received::Refused(Refused::Stale { current: 2 })
    );

    // Once it has run out, sending it again can't bring it back with fresh time.
    let later = t0().plus(others_ms(60));
    assert_eq!(view(&b_hub, &second.id, later).state, LeaseState::Expired);
    assert_eq!(
        lease::receive_at(&b_hub, &second, &repo, later).unwrap(),
        Received::Refused(Refused::Replayed)
    );
    // Nor after a release.
    let third = lease::grant_at(
        &a_hub,
        &a,
        &LeaseTarget::branch("x"),
        LeaseMode::Shared,
        60,
        later,
    )
    .unwrap()
    .lease
    .unwrap()
    .lease;
    lease::receive_at(&b_hub, &third, &repo, later).unwrap();
    // B learns of the release (the event stream will carry it, L5.8); here B releases its copy.
    assert!(lease::release_at(&b_hub, &third.id, later).unwrap());
    assert_eq!(
        lease::receive_at(&b_hub, &third, &repo, later).unwrap(),
        Received::Refused(Refused::Replayed)
    );
}

#[test]
fn ls10_x15b_a_removed_devices_leases_are_refused_by_epoch() {
    let (_d, clone) = repo();
    let (_ra, a_hub, a) = hub(&clone, "a");
    let (_rb, b_hub, _b) = hub(&clone, "b");
    let (_rc, c_hub, c) = hub(&clone, "c");
    pair(&a_hub, &b_hub);
    pair(&c_hub, &b_hub);
    let repo = repo_of(&b_hub, "b");
    let held = granted(&a_hub, &a, &skill(), LeaseMode::Exclusive, 300, t0());
    lease::receive_at(&b_hub, &held, &repo, t0()).unwrap();
    let from_c = granted(
        &c_hub,
        &c,
        &LeaseTarget::branch("c"),
        LeaseMode::Shared,
        300,
        t0(),
    );

    assert_eq!(lease::epoch(&b_hub).unwrap(), 1);
    assert_eq!(
        lease::remove_device(&b_hub, &a_hub.device().unwrap()).unwrap(),
        2
    );
    assert_eq!(
        view(&b_hub, &held.id, t0()).state,
        LeaseState::Released,
        "its live lease is dropped"
    );

    // A's next lease is refused: its key is no longer trusted.
    let next = granted(
        &a_hub,
        &a,
        &LeaseTarget::branch("a"),
        LeaseMode::Shared,
        300,
        t0(),
    );
    assert_eq!(
        lease::receive_at(&b_hub, &next, &repo, t0()).unwrap(),
        Received::Refused(Refused::RemovedDevice)
    );
    // C's lease, signed before the removal, is from the old epoch.
    assert_eq!(
        lease::receive_at(&b_hub, &from_c, &repo, t0()).unwrap(),
        Received::Refused(Refused::Epoch {
            lease: 1,
            current: 2
        })
    );
    assert!(lease::remove_device(&b_hub, &b_hub.device().unwrap()).is_err());
    let kinds: Vec<String> = crate::ledger::read(&b_hub)
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert!(kinds.contains(&"device-removed".to_owned()));
}

#[test]
fn two_hubs_cut_off_from_each_other_are_contested_not_locked() {
    let (_d, clone) = repo();
    let (_ra, a_hub, a) = hub(&clone, "a");
    let (_rb, b_hub, b) = hub(&clone, "b");
    pair(&a_hub, &b_hub);
    let repo = repo_of(&b_hub, "b");
    // Each granted the same skill while they couldn't reach each other.
    let theirs = granted(&a_hub, &a, &skill(), LeaseMode::Exclusive, 300, t0());
    let mine = granted(&b_hub, &b, &skill(), LeaseMode::Exclusive, 300, t0());
    assert_eq!((theirs.grant, mine.grant), (1, 1));

    assert_eq!(
        lease::receive_at(&b_hub, &theirs, &repo, t0()).unwrap(),
        Received::Accepted {
            contested: vec![mine.id.clone()]
        }
    );
    // Both carry on, both marked; the trailer says git's merge decides.
    assert_eq!(view(&b_hub, &mine.id, t0()).state, LeaseState::Contested);
    assert_eq!(view(&b_hub, &theirs.id, t0()).state, LeaseState::Contested);
    assert!(lease::holds_at(&b_hub, &mine.id, t0()).unwrap());
    let f = lease::fence_at(&b_hub, &lease::trailer(&mine), t0()).unwrap();
    assert_eq!(f[0].verdict, "contested");
}

// ------------------------------------------------------------------ X14

/// The child half of X14: takes a lease, says so, then waits to be killed. Does nothing unless the
/// parent started it.
#[test]
fn x14_child() {
    let Ok(dir) = std::env::var("SY_X14_STORE") else {
        return;
    };
    let repo = PathBuf::from(std::env::var("SY_X14_REPO").unwrap());
    let store = Store::at(&dir);
    let s = session(&store, &repo, "doomed");
    let l = lease::grant(&store, &s, &skill(), LeaseMode::Exclusive, 2)
        .unwrap()
        .lease
        .unwrap();
    std::fs::write(Path::new(&dir).join("x14-lease"), &l.lease.id).unwrap();
    std::thread::sleep(Duration::from_secs(120));
}

#[test]
fn x14_a_killed_sessions_lease_expires_on_time() {
    let (_d, clone) = repo();
    let reg = tempfile::tempdir().unwrap();
    let store = Store::at(reg.path());
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "tests::lease::x14_child",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("SY_X14_STORE", reg.path())
        .env("SY_X14_REPO", &clone)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let marker = reg.path().join("x14-lease");
    let start = std::time::Instant::now();
    while !marker.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "the child never leased"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let id = std::fs::read_to_string(&marker).unwrap();
    // Killed: no end, no release, no heartbeat. Its session still looks active.
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(
        store
            .read()
            .unwrap()
            .session("doomed")
            .unwrap()
            .state(registry::now()),
        "active"
    );

    // The receipt, on the steady clock; the lease is 2 s, so others see it until 3 s after.
    let rx = {
        let c = rusqlite::Connection::open(store.db()).unwrap();
        c.query_row(
            "SELECT mono_ms, boot_ms FROM leases WHERE id = ?1",
            [&id],
            |r| {
                Ok(Tick {
                    mono_ms: r.get::<_, i64>(0)? as u64,
                    boot_ms: r.get(1)?,
                })
            },
        )
        .unwrap()
    };
    let end = others_ms(2);
    assert_eq!(end, 3_000);
    let other = super::worktree(&clone, _d.path(), "other");
    let next = session(&store, &other, "next");
    loop {
        let t = steady::now();
        let since = t.since(rx).expect("same boot");
        let v = lease::list_at(&store, t)
            .unwrap()
            .into_iter()
            .find(|v| v.lease.id == id)
            .unwrap();
        if since < end {
            assert_eq!(
                v.state,
                LeaseState::Held,
                "not before its time ({since} ms)"
            );
            assert!(!lease::holds(&store, &id).unwrap() || since < holder_ms(2));
        } else {
            assert_eq!(v.state, LeaseState::Expired, "on time ({since} ms)");
            assert!(since < end + 1_000, "and promptly ({since} ms)");
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // And someone else can take it.
    let got = lease::grant(&store, &next, &skill(), LeaseMode::Exclusive, 60).unwrap();
    assert_eq!(got.lease.unwrap().lease.grant, 2);
}
