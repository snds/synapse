//! L5.18: device removal. Three or four hubs in one process and a simulated phone, over an
//! in-memory relay mailbox, with a stand-in relay for the revoke step (`relay/tests/removal.rs`
//! does it through a real relay on loopback). Removal after the 24 hours raises the epoch, tells
//! every desktop, drops and refuses the device's leases everywhere (LS10, X15b), revokes it at the
//! relay, and is undone only by pairing again with a new key; a phone removed may not approve
//! (LS14).

use std::cell::RefCell;

use super::pair::{Phone, hub, pair_desktop, pair_phone, transport};
use super::{repo, session};
use crate::device_key::{self, DeviceKey};
use crate::lease::{self, LeaseMode, LeaseTarget, Received, Refused};
use crate::links::MemoryNet;
use crate::pair::{self, Answer, Offer, Stage};
use crate::registry::{Store, now};
use crate::removal::{self, FleetStep, RelayStep, Revoke};
use crate::roster::{self, Ability, Note, Scope};
use crate::steady;
use crate::transport::Route;

const DAY: u64 = 24 * 60 * 60;

/// A stand-in relay: records what it was asked to revoke, or fails.
#[derive(Default)]
struct FakeRelay {
    down: bool,
    revoked: RefCell<Vec<String>>,
}

impl Revoke for FakeRelay {
    fn revoke(&self, device: &str) -> Result<bool, String> {
        if self.down {
            return Err("503: the relay is down".to_owned());
        }
        self.revoked.borrow_mut().push(device.to_owned());
        Ok(true)
    }
}

fn live_leases_of(store: &Store, device: &str) -> usize {
    lease::list(store)
        .unwrap()
        .iter()
        .filter(|v| v.lease.holder.device == device && lease::is_live(v.state))
        .count()
}

fn grant(store: &Store, session: &str, item: &str) -> lease::Lease {
    lease::grant(
        store,
        session,
        &LeaseTarget::item("skill", item),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap()
    .lease
    .unwrap()
    .lease
}

#[test]
fn x15b_ls10_a_desktop_removed_after_24_hours_loses_its_leases_everywhere() {
    let (d, clone) = repo();
    let (_a, a) = hub();
    let (_b, b) = hub();
    let (_c, c) = hub();
    let net = MemoryNet::new();
    pair_desktop(&a, &c, "Work MBP", &net);
    pair_desktop(&a, &b, "Windows PC", &net);
    let (da, db, dc) = (
        a.device().unwrap(),
        b.device().unwrap(),
        c.device().unwrap(),
    );
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tb = transport(&b).link(Box::new(net.link(&db, Route::Direct)));
    let tc = transport(&c).link(Box::new(net.link(&dc, Route::Direct)));
    for _ in 0..2 {
        ta.sync().unwrap();
        tb.sync().unwrap();
        tc.sync().unwrap();
    }
    // B holds a lease, and A and C take it.
    let s = session(&b, &clone, "on-b");
    let l = grant(&b, &s, "y");
    for hub in [&a, &c] {
        assert!(matches!(
            lease::receive(hub, &l, "r").unwrap(),
            Received::Accepted { .. }
        ));
        assert_eq!(live_leases_of(hub, &db), 1);
    }
    let e0 = lease::epoch(&a).unwrap();

    // Two days on, the undo is closed; removal still works.
    let key = DeviceKey::load(&a).unwrap();
    let later = now() + 2 * DAY;
    assert!(
        roster::undo(&a, &key, &db, later)
            .unwrap_err()
            .contains("24 hours")
    );
    let relay = FakeRelay::default();
    let r = removal::remove(&a, &key, &db, later, Some(&relay)).unwrap();
    assert_eq!(r.epoch, e0 + 1);
    assert_eq!(r.scope, Scope::Full);
    assert_eq!(r.relay, RelayStep::Revoked);
    assert_eq!(r.fleet, FleetStep::NoKit);
    assert_eq!(*relay.revoked.borrow(), vec![db.clone()]);
    assert!(removal::pending_relay(&a).unwrap().is_empty());

    // On A: B's lease is dropped, and its leases, old or new, are refused.
    assert_eq!(live_leases_of(&a, &db), 0);
    let l2 = grant(&b, &s, "z");
    assert!(matches!(
        lease::receive(&a, &l2, "r").unwrap(),
        Received::Refused(Refused::RemovedDevice | Refused::Epoch { .. })
    ));
    assert!(!roster::allows(&a, &r.keys[0], Ability::HoldLeases).unwrap());

    // C hears it from A's next frame: same epoch, B's lease dropped there too, and refused.
    ta.sync().unwrap();
    let got = tc.sync().unwrap();
    assert!(got.refused.is_empty(), "{:?}", got.refused);
    assert_eq!(lease::epoch(&c).unwrap(), e0 + 1);
    assert_eq!(live_leases_of(&c, &db), 0);
    assert!(matches!(
        lease::receive(&c, &l2, "r").unwrap(),
        Received::Refused(Refused::RemovedDevice | Refused::Epoch { .. })
    ));
    // A lease C itself grants now carries the new epoch, which A accepts.
    let sc = session(&c, &clone, "on-c");
    let lc = grant(&c, &sc, "w");
    assert_eq!(lc.epoch, e0 + 1);
    assert!(matches!(
        lease::receive(&a, &lc, "r").unwrap(),
        Received::Accepted { .. }
    ));
    // B's frames are no longer read on A.
    tb.sync().unwrap();
    let from_b = ta.sync().unwrap();
    assert!(from_b.received.iter().all(|g| g.events == 0), "{from_b:?}");

    // Removed already: a second removal says so.
    assert!(
        removal::remove(&a, &key, &db, later, None)
            .unwrap_err()
            .contains("removed already")
    );
    drop(d);
}

#[test]
fn ls14_a_removed_phone_may_not_approve_and_the_relay_is_told_when_it_comes_back() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let (_, answer) = pair_phone(&desk, &net, &Phone::new());
    let Answer::Welcome { you, .. } = answer else {
        panic!()
    };
    assert!(roster::allows(&desk, &you.key, Ability::Approve).unwrap());
    let key = DeviceKey::load(&desk).unwrap();
    let e0 = lease::epoch(&desk).unwrap();

    // No relay set up yet: the device waits to be revoked there.
    let r = removal::remove(&desk, &key, &you.device, now() + 3 * DAY, None).unwrap();
    assert_eq!(r.scope, Scope::Phone);
    assert_eq!(r.epoch, e0 + 1);
    assert!(matches!(r.relay, RelayStep::Pending { .. }));
    assert!(!roster::allows(&desk, &you.key, Ability::Approve).unwrap());
    assert!(!roster::allows(&desk, &you.key, Ability::SeeSessions).unwrap());
    assert_eq!(
        roster::joins(&desk).unwrap()[0].state,
        "removed",
        "its join shows it was removed"
    );
    // A note goes to the other desktops, naming the key it removes.
    let notes = roster::notes_to_send(&desk).unwrap();
    assert!(notes.iter().any(|n| matches!(
        n,
        Note::Removed { removal } if removal.device == you.device && removal.keys == vec![you.key.clone()]
    )));

    // The relay is down: it keeps waiting. Then it's back: revoked, and the list empties.
    let down = FakeRelay {
        down: true,
        ..FakeRelay::default()
    };
    assert!(removal::retry_relay(&desk, &down).unwrap().is_empty());
    assert_eq!(
        removal::pending_relay(&desk).unwrap(),
        vec![you.device.clone()]
    );
    let up = FakeRelay::default();
    assert_eq!(
        removal::retry_relay(&desk, &up).unwrap(),
        vec![you.device.clone()]
    );
    assert!(removal::pending_relay(&desk).unwrap().is_empty());
}

#[test]
fn removal_is_undone_only_by_pairing_again_with_a_new_key() {
    let (d, clone) = repo();
    let (_a, a) = hub();
    let (_b, b) = hub();
    let (_c, c) = hub();
    let net = MemoryNet::new();
    pair_desktop(&a, &c, "Work MBP", &net);
    pair_desktop(&a, &b, "Windows PC", &net);
    let (da, db, dc) = (
        a.device().unwrap(),
        b.device().unwrap(),
        c.device().unwrap(),
    );
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tc = transport(&c).link(Box::new(net.link(&dc, Route::Direct)));
    let old_key = DeviceKey::load(&b).unwrap().id().to_owned();
    let key = DeviceKey::load(&a).unwrap();
    removal::remove(&a, &key, &db, now(), None).unwrap();

    // B offers its old key again: refused, and told no so it doesn't wait.
    let t = steady::now();
    let mut offer = Offer::new(&a, &net, super::pair::RELAY, "snds/workspace", t).unwrap();
    let mut stale = pair::hub_hello(&b, "Windows PC").unwrap();
    stale.sign = DeviceKey::load(&b).unwrap().public_b64();
    let joining = pair::join(
        pair::from_code(&offer.code(), super::pair::RELAY).unwrap(),
        &stale,
        &net,
    )
    .unwrap();
    offer.poll(&net, t.plus(2_000)).unwrap();
    assert!(
        offer
            .confirm(&a, &net, true, t.plus(4_000), now())
            .unwrap()
            .is_none()
    );
    assert_eq!(offer.stage(), Stage::Declined);
    assert!(
        offer.refused()[0].contains("removed"),
        "{:?}",
        offer.refused()
    );
    assert_eq!(
        joining.answer(&net, &stale).unwrap(),
        Some(Answer::Declined)
    );
    device_key::discard_next(b.dir());
    assert_eq!(
        DeviceKey::load(&b).unwrap().id(),
        old_key,
        "nothing changed on B"
    );

    // B pairs again the normal way: it makes a new key, which takes the old one's place.
    let s = session(&b, &clone, "on-b");
    let old_lease = grant(&b, &s, "y");
    pair_desktop(&a, &b, "Windows PC", &net);
    let new_key = DeviceKey::load(&b).unwrap().id().to_owned();
    assert_ne!(new_key, old_key);
    assert!(!b.dir().join(device_key::NEXT_FILE).exists());
    // On A: the new key is trusted, the old one stays removed.
    assert!(roster::allows(&a, &new_key, Ability::HoldLeases).unwrap());
    assert!(roster::key_removed(&a, &old_key).unwrap());
    // On B: the old key's lease was let go, and its row is no longer trusted.
    assert!(!lease::holds(&b, &old_lease.id).unwrap());
    assert!(roster::key_removed(&b, &old_key).unwrap());
    let named: Vec<_> = roster::devices(&b)
        .unwrap()
        .into_iter()
        .filter(|x| x.this && !x.removed)
        .collect();
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].key, new_key);
    assert_eq!(named[0].name.as_deref(), Some("Windows PC"));
    // A new lease from B, under its new key at the fleet's epoch, is accepted on A.
    let fresh = grant(&b, &s, "z");
    assert_eq!(fresh.signature.key, new_key);
    assert!(matches!(
        lease::receive(&a, &fresh, "r").unwrap(),
        Received::Accepted { .. }
    ));

    // C hears of both from A: the removal (old key) then the join (new key).
    ta.sync().unwrap();
    let got = tc.sync().unwrap();
    assert!(got.refused.is_empty(), "{:?}", got.refused);
    assert!(roster::key_removed(&c, &old_key).unwrap());
    assert!(roster::allows(&c, &new_key, Ability::HoldLeases).unwrap());

    // D joins after all that; a late copy of the removal note leaves B's new key alone.
    let (_dd, dhub) = hub();
    pair_desktop(&a, &dhub, "Laptop", &net);
    assert!(roster::allows(&dhub, &new_key, Ability::HoldLeases).unwrap());
    for n in roster::notes_to_send(&a).unwrap() {
        if matches!(&n, Note::Removed { removal } if removal.device == db) {
            roster::apply(&dhub, &n).unwrap();
        }
    }
    assert!(roster::allows(&dhub, &new_key, Ability::HoldLeases).unwrap());
    // And B itself shrugs off the note about its old key.
    for n in roster::notes_to_send(&a).unwrap() {
        if matches!(&n, Note::Removed { removal } if removal.device == db) {
            assert_eq!(roster::apply(&b, &n).unwrap(), roster::Applied::Known);
        }
    }
    let _ = da;
    drop(d);
}

#[test]
fn only_another_desktop_removes_and_a_desktop_that_joins_first_keeps_its_key() {
    let (_a, a) = hub();
    let (_b, b) = hub();
    let net = MemoryNet::new();
    // A desktop that has never paired keeps its key when it joins.
    let before = DeviceKey::load(&b).unwrap().id().to_owned();
    pair_desktop(&a, &b, "Windows PC", &net);
    assert_eq!(DeviceKey::load(&b).unwrap().id(), before);

    let key = DeviceKey::load(&a).unwrap();
    let me = a.device().unwrap();
    assert!(
        removal::remove(&a, &key, &me, now(), None)
            .unwrap_err()
            .contains("can't remove itself")
    );
    assert!(
        removal::remove(&a, &key, "p-nobody", now(), None)
            .unwrap_err()
            .contains("not a paired device")
    );
}

#[test]
fn rotating_the_key_lets_go_of_leases_it_signed_and_signs_entries_again() {
    let (d, clone) = repo();
    let (_a, a) = hub();
    let net = MemoryNet::new();
    let phone = Phone::new();
    pair_phone(&a, &net, &phone);
    let s = session(&a, &clone, "on-a");
    let l = grant(&a, &s, "y");
    let old = DeviceKey::load(&a).unwrap().id().to_owned();
    let new = device_key::rotate(&a).unwrap();
    assert_ne!(old, new);
    assert!(!lease::holds(&a, &l.id).unwrap());
    let key = DeviceKey::load(&a).unwrap();
    assert_eq!(key.id(), new);
    // A desktop joining now gets the phone's entry signed by the new key, and accepts it.
    let (_b, b) = hub();
    let answer = pair_desktop(&a, &b, "Windows PC", &net);
    let Answer::Welcome { roster: r, .. } = answer else {
        panic!()
    };
    assert!(r.iter().all(|e| e.by_key == new));
    assert!(
        roster::devices(&b)
            .unwrap()
            .iter()
            .any(|x| x.scope == Scope::Phone && !x.removed)
    );
    drop(d);
}

#[test]
fn removal_rewraps_under_the_fleet_key_and_the_kit_vouches_only_for_desktops_that_stay() {
    let (_a, a) = hub();
    let (_b, b) = hub();
    let (_c, c) = hub();
    let net = MemoryNet::new();
    pair_desktop(&a, &c, "Work MBP", &net);
    pair_desktop(&a, &b, "Windows PC", &net);
    let (da, db, dc) = (
        a.device().unwrap(),
        b.device().unwrap(),
        c.device().unwrap(),
    );
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tc = transport(&c).link(Box::new(net.link(&dc, Route::Direct)));
    let key = DeviceKey::load(&a).unwrap();
    // A makes the kit: the fleet key vouches for A, B and C.
    let made = crate::kit::make(&a, &key, now()).unwrap();
    let vouched = |s: &Store| -> Vec<String> {
        crate::kit::live(s)
            .unwrap()
            .unwrap()
            .vouches
            .into_iter()
            .map(|v| v.device)
            .collect()
    };
    assert!(vouched(&a).contains(&db));
    ta.sync().unwrap();
    tc.sync().unwrap();
    assert!(vouched(&c).contains(&db));

    // A removes B: the same kit, now vouching only for A and C, here and on C.
    let r = removal::remove(&a, &key, &db, now() + 2 * DAY, None).unwrap();
    assert_eq!(r.fleet, FleetStep::Revouched);
    let live = crate::kit::live(&a).unwrap().unwrap();
    assert_eq!(live.key, made.fleet.key, "the printed kit keeps working");
    assert_eq!(live.generation, made.fleet.generation);
    assert!(!vouched(&a).contains(&db));
    assert!(vouched(&a).contains(&dc));
    assert!(crate::kit::current(&a).unwrap().is_some());
    ta.sync().unwrap();
    let got = tc.sync().unwrap();
    assert!(got.refused.is_empty(), "{:?}", got.refused);
    assert!(!vouched(&c).contains(&db));
    assert!(vouched(&c).contains(&da));

    // C removes A, which holds the kit's seed: a new kit is needed.
    let ckey = DeviceKey::load(&c).unwrap();
    let r = removal::remove(&c, &ckey, &da, now() + 2 * DAY, None).unwrap();
    assert_eq!(r.fleet, FleetStep::NewKitNeeded);
}

#[test]
fn without_a_kit_removal_says_so_and_a_desktop_without_the_seed_leaves_it_to_the_one_with_it() {
    let (_a, a) = hub();
    let (_b, b) = hub();
    let (_c, c) = hub();
    let net = MemoryNet::new();
    pair_desktop(&a, &c, "Work MBP", &net);
    pair_desktop(&a, &b, "Windows PC", &net);
    let (da, db, dc) = (
        a.device().unwrap(),
        b.device().unwrap(),
        c.device().unwrap(),
    );
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tc = transport(&c).link(Box::new(net.link(&dc, Route::Direct)));
    let akey = DeviceKey::load(&a).unwrap();
    crate::kit::make(&a, &akey, now()).unwrap();
    ta.sync().unwrap();
    tc.sync().unwrap();
    // C has no seed: it removes B, and A renews the vouches when the note arrives.
    let ckey = DeviceKey::load(&c).unwrap();
    let r = removal::remove(&c, &ckey, &db, now(), None).unwrap();
    assert_eq!(r.fleet, FleetStep::HeldElsewhere);
    tc.sync().unwrap();
    let got = ta.sync().unwrap();
    assert!(got.refused.is_empty(), "{:?}", got.refused);
    let live = crate::kit::live(&a).unwrap().unwrap();
    assert!(live.vouches.iter().all(|v| v.device != db));

    // No kit anywhere: removal says so.
    let (_x, x) = hub();
    let (_y, y) = hub();
    pair_desktop(&x, &y, "PC", &net);
    let xkey = DeviceKey::load(&x).unwrap();
    let r = removal::remove(&x, &xkey, &y.device().unwrap(), now(), None).unwrap();
    assert_eq!(r.fleet, FleetStep::NoKit);
}
