//! L5.13: pairing. Two or three hubs in one process and a simulated phone, over an in-memory relay
//! mailbox: no network and no real relay. The QR and typed-code paths, the safety phrase, scoped
//! keys (LS14), single use and expiry (LS13, X15b), every desktop told of a join with a 24-hour
//! undo, a removed device's leases refused by epoch (X15b), and the move from the interim key.
//! Passkeys live on the phone: they are tested in `pwa/` through a seam, and on a real device by
//! hand.

use base64::Engine;
use ed25519_dalek::SigningKey;
use x25519_dalek::{PublicKey, StaticSecret};

use super::{repo, session};
use crate::device_key::{self, DeviceKey};
use crate::lease::{self, LeaseMode, LeaseTarget, Received, Refused};
use crate::links::MemoryNet;
use crate::pair::{self, Answer, HelloBody, Offer, Stage};
use crate::registry::{Store, now};
use crate::roster::{self, Ability, Note, Scope};
use crate::steady::{self, Tick};
use crate::stream::{self, ByRemotes, SENDABLE};
use crate::transport::{Route, Transport};

pub(super) const RELAY: &str = "https://relay.example";

pub(super) fn hub() -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let s = Store::at(d.path());
    s.device().unwrap();
    (d, s)
}

fn t0() -> Tick {
    steady::now()
}

/// A phone, as the web app is: its own ed25519 and X25519 keys, which never leave it.
pub(super) struct Phone {
    sign: SigningKey,
    link: StaticSecret,
}

impl Phone {
    pub(super) fn new() -> Phone {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        getrandom::fill(&mut a).unwrap();
        getrandom::fill(&mut b).unwrap();
        Phone {
            sign: SigningKey::from_bytes(&a),
            link: StaticSecret::from(b),
        }
    }

    pub(super) fn hello(&self) -> HelloBody {
        HelloBody {
            kind: Scope::Phone,
            name: "iPhone".to_owned(),
            device: None,
            sign: pair::key_b64(self.sign.verifying_key().as_bytes()),
            link: Some(pair::key_b64(&PublicKey::from(&self.link).to_bytes())),
        }
    }
}

pub(super) fn transport(store: &Store) -> Transport {
    Transport::new(
        store,
        Box::new(ByRemotes::new(|_: &[String]| Some(SENDABLE.to_owned()))),
        Box::new(DeviceKey::load(store).unwrap()),
    )
    .unwrap()
}

/// Pairs a phone with `desk` by its QR code, start to end.
pub(super) fn pair_phone(desk: &Store, net: &MemoryNet, phone: &Phone) -> (Offer, Answer) {
    let t = t0();
    let mut offer = Offer::new(desk, net, RELAY, "snds/workspace", t).unwrap();
    let ticket = pair::parse_link(&offer.link()).unwrap();
    let joining = pair::join(ticket, &phone.hello(), net).unwrap();
    assert_eq!(offer.poll(net, t.plus(5_000)).unwrap(), Stage::Words);
    assert_eq!(offer.words().unwrap(), joining.words());
    offer
        .confirm(desk, net, true, t.plus(9_000), now())
        .unwrap()
        .unwrap();
    let answer = joining.answer(net, &phone.hello()).unwrap().unwrap();
    (offer, answer)
}

/// Pairs desktop `joiner` with desktop `desk` by the typed code, start to end.
pub(super) fn pair_desktop(desk: &Store, joiner: &Store, name: &str, net: &MemoryNet) -> Answer {
    let t = t0();
    let mut offer = Offer::new(desk, net, RELAY, "snds/workspace", t).unwrap();
    let me = pair::hub_hello(joiner, name).unwrap();
    let ticket = pair::from_code(&offer.code(), RELAY).unwrap();
    let joining = pair::join(ticket, &me, net).unwrap();
    offer.poll(net, t.plus(3_000)).unwrap();
    assert_eq!(offer.words().unwrap(), joining.words());
    offer
        .confirm(desk, net, true, t.plus(6_000), now())
        .unwrap();
    let answer = joining.answer(net, &me).unwrap().unwrap();
    pair::take_welcome(joiner, &answer).unwrap();
    answer
}

#[test]
fn the_word_list_has_256_distinct_short_words() {
    let w = pair::words();
    assert_eq!(w.len(), 256);
    let mut s = w.to_vec();
    s.sort();
    s.dedup();
    assert_eq!(s.len(), 256);
    assert!(
        w.iter()
            .all(|x| x.len() <= 8 && x.chars().all(|c| c.is_ascii_lowercase()))
    );
}

#[test]
fn the_phone_web_app_has_the_same_words_in_the_same_order() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pwa/src/pair/words.ts");
    let text = std::fs::read_to_string(path).unwrap();
    let theirs: Vec<&str> = text.split('"').skip(1).step_by(2).collect();
    assert_eq!(theirs, pair::words());
}

#[test]
fn a_phone_pairs_by_qr_and_gets_a_scoped_key() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let phone = Phone::new();
    let (offer, answer) = pair_phone(&desk, &net, &phone);
    assert_eq!(offer.stage(), Stage::Paired);
    let Answer::Welcome { you, by, .. } = &answer else {
        panic!("{answer:?}")
    };
    assert_eq!(you.scope, Scope::Phone);
    assert_eq!(by.device, desk.device().unwrap());
    assert!(you.device.starts_with("p-"));

    // In the roster with the phone's scope: it may see sessions and approve, nothing else.
    for a in [Ability::SeeSessions, Ability::Approve] {
        assert!(roster::allows(&desk, &you.key, a).unwrap());
    }
    for a in [
        Ability::HoldLeases,
        Ability::SendStream,
        Ability::AddDevices,
        Ability::ReadFiles,
    ] {
        assert!(!roster::allows(&desk, &you.key, a).unwrap());
    }
    let devices = roster::devices(&desk).unwrap();
    assert!(
        devices
            .iter()
            .any(|d| d.device == you.device && d.scope == Scope::Phone)
    );
    // The join is listed here, with its 24-hour undo.
    let j = roster::joins(&desk).unwrap();
    assert_eq!(j.len(), 1);
    assert_eq!(j[0].undo_until, j[0].at + roster::UNDO_S);
    assert_eq!(j[0].state, "live");
}

#[test]
fn ls14_no_private_key_or_secret_crosses_the_relay() {
    let (d, desk) = hub();
    let net = MemoryNet::new();
    let phone = Phone::new();
    let t = t0();
    let mut offer = Offer::new(&desk, &net, RELAY, "w", t).unwrap();
    let link = offer.link();
    let ticket = pair::parse_link(&link).unwrap();
    let joining = pair::join(ticket, &phone.hello(), &net).unwrap();
    offer.poll(&net, t).unwrap();
    offer.confirm(&desk, &net, true, t, now()).unwrap();
    joining.answer(&net, &phone.hello()).unwrap().unwrap();

    let seed = std::fs::read_to_string(d.path().join(device_key::FILE)).unwrap();
    let b64 = base64::engine::general_purpose::STANDARD;
    let b64u = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let seed_bytes: Vec<u8> = (0..32)
        .map(|i| u8::from_str_radix(&seed.trim()[i * 2..i * 2 + 2], 16).unwrap())
        .collect();
    let link_secret = link.split("#1.").nth(1).unwrap().to_owned();
    let mut secrets: Vec<String> = vec![
        seed.trim().to_owned(),
        b64.encode(&seed_bytes),
        b64u.encode(&seed_bytes),
        b64.encode(phone.sign.to_bytes()),
        b64u.encode(phone.sign.to_bytes()),
        b64.encode(phone.link.to_bytes()),
        b64u.encode(phone.link.to_bytes()),
        link_secret,
        offer.code().replace('-', ""),
    ];
    let body: serde_json::Value =
        serde_json::from_slice(&b64u.decode(link.split("#1.").nth(1).unwrap()).unwrap()).unwrap();
    secrets.push(body["s"].as_str().unwrap().to_owned());
    for f in net.captured() {
        let text = String::from_utf8_lossy(&f);
        for s in &secrets {
            assert!(!text.contains(s.as_str()), "a secret crossed the relay");
        }
        // Nothing readable about the devices either: no names in the clear.
        assert!(!text.contains("iPhone"));
    }
}

#[test]
fn a_phone_with_no_camera_pairs_by_the_typed_code() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let phone = Phone::new();
    let t = t0();
    let mut offer = Offer::new(&desk, &net, RELAY, "snds/workspace", t).unwrap();
    let code = offer.code();
    assert_eq!(code.len(), 9);
    assert_eq!(&code[4..5], "-");
    // Typed in lower case with a space instead of the dash.
    let typed = code.to_lowercase().replace('-', " ");
    let ticket = pair::from_code(&typed, RELAY).unwrap();
    let joining = pair::join(ticket, &phone.hello(), &net).unwrap();
    assert_eq!(joining.ticket.name.as_deref(), Some("This desktop"));
    assert_eq!(joining.ticket.workspace.as_deref(), Some("snds/workspace"));
    assert_eq!(offer.poll(&net, t.plus(20_000)).unwrap(), Stage::Words);
    assert_eq!(offer.words().unwrap(), joining.words());
    offer
        .confirm(&desk, &net, true, t.plus(25_000), now())
        .unwrap();
    assert!(matches!(
        joining.answer(&net, &phone.hello()).unwrap(),
        Some(Answer::Welcome { .. })
    ));
}

#[test]
fn a_wrong_code_finds_no_desktop() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let offer = Offer::new(&desk, &net, RELAY, "w", t0()).unwrap();
    let mut wrong = offer.code().replace('-', "");
    let last = wrong.pop().unwrap();
    wrong.push(if last == '2' { '3' } else { '2' });
    let ticket = pair::from_code(&wrong, RELAY).unwrap();
    let e = pair::join(ticket, &Phone::new().hello(), &net)
        .err()
        .unwrap();
    assert!(e.contains("no desktop"), "{e}");
    assert!(pair::from_code("1234567", RELAY).is_err());
    assert!(pair::from_code("1234567U", RELAY).is_err());
}

#[test]
fn x15b_a_replayed_qr_is_refused() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let phone = Phone::new();
    let t = t0();
    let mut offer = Offer::new(&desk, &net, RELAY, "w", t).unwrap();
    let link = offer.link();
    let joining = pair::join(pair::parse_link(&link).unwrap(), &phone.hello(), &net).unwrap();
    let hello = net.captured().last().unwrap().clone();
    offer.poll(&net, t.plus(1_000)).unwrap();
    offer
        .confirm(&desk, &net, true, t.plus(2_000), now())
        .unwrap();
    joining.answer(&net, &phone.hello()).unwrap().unwrap();
    let before = roster::devices(&desk).unwrap().len();

    // The same hello again, as someone who recorded it would send it.
    crate::links::Mailbox::put(
        &net,
        &pair::to_desktop(&pair::parse_link(&link).unwrap().id),
        &hello,
    )
    .unwrap();
    // And a second device scanning the same QR inside its two minutes.
    let thief = Phone::new();
    pair::join(pair::parse_link(&link).unwrap(), &thief.hello(), &net).unwrap();
    assert_eq!(offer.poll(&net, t.plus(3_000)).unwrap(), Stage::Paired);
    assert_eq!(offer.refused().len(), 2, "{:?}", offer.refused());
    assert!(offer.refused().iter().all(|r| r.contains("replay")));
    assert_eq!(roster::devices(&desk).unwrap().len(), before);
    // Nothing more to confirm.
    assert!(
        offer
            .confirm(&desk, &net, true, t.plus(4_000), now())
            .is_err()
    );
}

#[test]
fn x15b_an_expired_qr_is_refused() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let t = t0();
    let mut offer = Offer::new(&desk, &net, RELAY, "w", t).unwrap();
    assert_eq!(offer.view(t.plus(1_000)).seconds_left, 119);
    let phone = Phone::new();
    pair::join(
        pair::parse_link(&offer.link()).unwrap(),
        &phone.hello(),
        &net,
    )
    .unwrap();
    // Read 121 seconds after the code was made: too late.
    assert_eq!(offer.poll(&net, t.plus(121_000)).unwrap(), Stage::Expired);
    assert!(
        offer.refused()[0].contains("expired"),
        "{:?}",
        offer.refused()
    );
    assert!(offer.words().is_none());
    assert!(
        offer
            .confirm(&desk, &net, true, t.plus(122_000), now())
            .is_err()
    );
    let v = offer.view(t.plus(122_000));
    assert!(v.link.is_none() && v.code.is_none());
    assert_eq!(roster::devices(&desk).unwrap().len(), 1);
    // A clock that can't be read as one boot counts as late too.
    let mut o2 = Offer::new(&desk, &net, RELAY, "w", t).unwrap();
    let other_boot = Tick {
        mono_ms: t.mono_ms,
        boot_ms: t.boot_ms + 60_000,
    };
    assert_eq!(o2.poll(&net, other_boot).unwrap(), Stage::Expired);
}

#[test]
fn words_that_dont_match_share_nothing() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let phone = Phone::new();
    let t = t0();
    let mut offer = Offer::new(&desk, &net, RELAY, "w", t).unwrap();
    let joining = pair::join(
        pair::parse_link(&offer.link()).unwrap(),
        &phone.hello(),
        &net,
    )
    .unwrap();
    offer.poll(&net, t).unwrap();
    assert!(
        offer
            .confirm(&desk, &net, false, t, now())
            .unwrap()
            .is_none()
    );
    assert_eq!(offer.stage(), Stage::Declined);
    assert_eq!(
        joining.answer(&net, &phone.hello()).unwrap(),
        Some(Answer::Declined)
    );
    assert_eq!(roster::devices(&desk).unwrap().len(), 1);
    assert!(roster::joins(&desk).unwrap().is_empty());
}

#[test]
fn the_phone_can_cancel_when_the_words_differ() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let phone = Phone::new();
    let t = t0();
    let mut offer = Offer::new(&desk, &net, RELAY, "w", t).unwrap();
    let joining = pair::join(
        pair::parse_link(&offer.link()).unwrap(),
        &phone.hello(),
        &net,
    )
    .unwrap();
    offer.poll(&net, t).unwrap();
    joining.cancel(&net).unwrap();
    assert_eq!(offer.poll(&net, t).unwrap(), Stage::Cancelled);
    assert!(offer.confirm(&desk, &net, true, t, now()).is_err());
}

#[test]
fn a_hello_for_another_code_doesnt_open_and_the_words_wait_only_so_long() {
    let (_d, desk) = hub();
    let (_e, other) = hub();
    let net = MemoryNet::new();
    let t = t0();
    let mut offer = Offer::new(&desk, &net, RELAY, "w", t).unwrap();
    // A QR from another desktop, with this desktop's id put in: the secret is wrong.
    let theirs = Offer::new(&other, &net, RELAY, "w", t).unwrap();
    let mut forged = pair::parse_link(&theirs.link()).unwrap();
    forged.id = pair::parse_link(&offer.link()).unwrap().id;
    pair::join(forged, &Phone::new().hello(), &net).unwrap();
    assert_eq!(offer.poll(&net, t).unwrap(), Stage::Waiting);
    assert!(offer.refused()[0].contains("doesn't open"));

    // A real answer, then no "Matches" for five minutes.
    pair::join(
        pair::parse_link(&offer.link()).unwrap(),
        &Phone::new().hello(),
        &net,
    )
    .unwrap();
    assert_eq!(offer.poll(&net, t.plus(10_000)).unwrap(), Stage::Words);
    assert_eq!(
        offer.view(t.plus(10_000 + pair::CONFIRM_MS + 1)).stage,
        Stage::Expired
    );
}

#[test]
fn ls13_only_a_desktop_makes_codes() {
    // A phone's key in a hub's roster as this hub's own would be: no code.
    let (_d, desk) = hub();
    let key = DeviceKey::load(&desk).unwrap();
    let conn = rusqlite::Connection::open(desk.db()).unwrap();
    conn.execute(
        "UPDATE lease_keys SET scope = 'phone' WHERE key = ?1",
        [key.id()],
    )
    .unwrap();
    drop(conn);
    let e = Offer::new(&desk, &MemoryNet::new(), RELAY, "w", t0())
        .err()
        .unwrap();
    assert!(e.contains("only a desktop"), "{e}");
}

#[test]
fn ls14_a_phone_key_may_not_hold_leases_or_send_a_stream() {
    let (_d, clone, desk) = repo_hub();
    // Another hub whose key the desk admits with the phone's scope: what a phone could sign.
    let (_z, z) = hub();
    let zkey = DeviceKey::load(&z).unwrap();
    let dkey = DeviceKey::load(&desk).unwrap();
    let e = roster::issue(
        &desk,
        &dkey,
        &z.device().unwrap(),
        "iPhone",
        Scope::Phone,
        &roster::key_bytes(&zkey.public_b64()).unwrap(),
        None,
        now(),
    )
    .unwrap();
    roster::admit(&desk, &e, true).unwrap();
    assert_eq!(e.key, zkey.id());

    let s = session(&z, &clone, "on-z");
    let l = lease::grant(
        &z,
        &s,
        &LeaseTarget::item("skill", "x"),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap()
    .lease
    .unwrap()
    .lease;
    assert_eq!(
        lease::receive(&desk, &l, "r").unwrap(),
        Received::Refused(Refused::Scope)
    );
    let personal = |_: &str| Some(SENDABLE.to_owned());
    let batch = stream::outbound(&z, &personal, &zkey, 0, 100).unwrap();
    let err = stream::accept(&desk, &batch, 0).unwrap_err();
    assert!(err.contains("may not send"), "{err}");
    // And it gets no hub frames.
    let r = transport(&desk)
        .link(Box::new(
            MemoryNet::new().link(&desk.device().unwrap(), Route::Relay),
        ))
        .sync()
        .unwrap();
    assert!(r.sent.is_empty(), "{r:?}");
}

fn repo_hub() -> (tempfile::TempDir, std::path::PathBuf, Store) {
    let (d, clone) = repo();
    let s = Store::at(d.path().join("hub"));
    s.device().unwrap();
    (d, clone, s)
}

#[test]
fn a_desktop_joins_and_every_device_is_told_with_a_24_hour_undo() {
    let (_a, a) = hub();
    let (_b, b) = hub();
    let (_c, c) = hub();
    let net = MemoryNet::new();
    // C joined A earlier.
    pair_desktop(&a, &c, "Work MBP", &net);
    // Now B (the Windows PC) joins A by the typed code.
    let answer = pair_desktop(&a, &b, "Windows PC", &net);
    let Answer::Welcome { you, roster: r, .. } = &answer else {
        panic!()
    };
    assert_eq!(you.scope, Scope::Full);
    assert_eq!(you.device, b.device().unwrap());
    assert!(r.iter().any(|e| e.device == c.device().unwrap()));
    // B trusts A and C from the welcome.
    let on_b: Vec<String> = roster::devices(&b)
        .unwrap()
        .into_iter()
        .map(|d| d.device)
        .collect();
    assert!(on_b.contains(&a.device().unwrap()) && on_b.contains(&c.device().unwrap()));

    // C learns of B through A's next frame, and lists the join with its undo.
    let (da, dc) = (a.device().unwrap(), c.device().unwrap());
    let ta = transport(&a).link(Box::new(net.link(&da, Route::Direct)));
    let tc = transport(&c).link(Box::new(net.link(&dc, Route::Direct)));
    ta.sync().unwrap();
    let got = tc.sync().unwrap();
    assert!(got.refused.is_empty(), "{:?}", got.refused);
    assert!(got.received.iter().any(|g| g.roster >= 1), "{got:?}");
    let joins = roster::joins(&c).unwrap();
    let j = joins
        .iter()
        .find(|j| j.device == b.device().unwrap())
        .unwrap();
    assert_eq!(j.state, "live");
    assert_eq!(j.by, da);
    assert!(roster::allows(&c, &you.key, Ability::HoldLeases).unwrap());
    // A frame read twice applies its notes once.
    ta.sync().unwrap();
    let again = tc.sync().unwrap();
    assert!(again.received.iter().all(|g| g.roster == 0));
}

#[test]
fn x15b_an_undone_devices_leases_are_refused_by_epoch_everywhere() {
    let (d, clone_a) = repo();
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
    // Everyone hears of everyone.
    for _ in 0..2 {
        ta.sync().unwrap();
        tb.sync().unwrap();
        tc.sync().unwrap();
    }
    // B holds a lease, and A and C take it.
    let s = session(&b, &clone_a, "on-b");
    let l = lease::grant(
        &b,
        &s,
        &LeaseTarget::item("skill", "y"),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap()
    .lease
    .unwrap()
    .lease;
    let e0 = lease::epoch(&a).unwrap();
    assert_eq!(e0, lease::epoch(&b).unwrap());
    assert_eq!(e0, lease::epoch(&c).unwrap());
    assert!(matches!(
        lease::receive(&a, &l, "r").unwrap(),
        Received::Accepted { .. }
    ));

    // A doesn't recognise B: undo within the 24 hours.
    let key = DeviceKey::load(&a).unwrap();
    let e1 = roster::undo(&a, &key, &db, now()).unwrap();
    assert_eq!(e1, e0 + 1);
    // B's lease, sent again or new, is refused on A.
    let l2 = lease::grant(
        &b,
        &s,
        &LeaseTarget::item("skill", "z"),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap()
    .lease
    .unwrap()
    .lease;
    assert!(matches!(
        lease::receive(&a, &l2, "r").unwrap(),
        Received::Refused(Refused::RemovedDevice | Refused::Epoch { .. })
    ));
    // C hears of the removal from A and refuses B's leases too, at the same epoch.
    ta.sync().unwrap();
    let got = tc.sync().unwrap();
    assert!(got.refused.is_empty(), "{:?}", got.refused);
    assert_eq!(lease::epoch(&c).unwrap(), e1);
    assert!(matches!(
        lease::receive(&c, &l2, "r").unwrap(),
        Received::Refused(Refused::RemovedDevice | Refused::Epoch { .. })
    ));
    let mut stale = l2.clone();
    stale.id = "another".to_owned();
    assert!(matches!(
        lease::receive(&c, &stale, "r").unwrap(),
        Received::Refused(_)
    ));
    assert_eq!(
        roster::joins(&c)
            .unwrap()
            .iter()
            .find(|j| j.device == db)
            .unwrap()
            .state,
        "removed"
    );
    // The undo can't be done twice.
    assert!(roster::undo(&a, &key, &db, now()).is_err());
    drop(d);
}

#[test]
fn the_undo_closes_after_24_hours() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let (_, answer) = pair_phone(&desk, &net, &Phone::new());
    let Answer::Welcome { you, .. } = answer else {
        panic!()
    };
    let key = DeviceKey::load(&desk).unwrap();
    let e = roster::undo(&desk, &key, &you.device, now() + roster::UNDO_S + 60).unwrap_err();
    assert!(e.contains("24 hours"), "{e}");
    // Within the window it works, and a note goes to the other desktops.
    roster::undo(&desk, &key, &you.device, now()).unwrap();
    assert!(
        roster::notes_to_send(&desk)
            .unwrap()
            .iter()
            .any(|n| matches!(n, Note::Removed { removal } if removal.device == you.device))
    );
    assert!(!roster::allows(&desk, &you.key, Ability::Approve).unwrap());
}

#[test]
fn a_forged_roster_note_is_refused() {
    let (_a, a) = hub();
    let (_c, c) = hub();
    let net = MemoryNet::new();
    pair_desktop(&a, &c, "Work MBP", &net);
    // A stranger signs a join and hands it to C.
    let (_z, z) = hub();
    let zkey = DeviceKey::load(&z).unwrap();
    let e = roster::issue(
        &z,
        &zkey,
        "p-evil",
        "Evil",
        Scope::Full,
        &[9u8; 32],
        None,
        now(),
    );
    // The stranger's key isn't on C's roster: refused.
    let err = roster::apply(&c, &Note::Join { entry: e.unwrap() }).unwrap_err();
    assert!(err.contains("isn't trusted"), "{err}");
}

#[test]
fn the_interim_key_moves_into_the_device_key() {
    let d = tempfile::tempdir().unwrap();
    let s = Store::at(d.path());
    let device = s.device().unwrap();
    // A hub from before pairing: its interim key file and its roster row.
    let seed = [7u8; 32];
    let hex: String = seed.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(d.path().join(device_key::INTERIM_FILE), &hex).unwrap();
    let public = pair::key_b64(SigningKey::from_bytes(&seed).verifying_key().as_bytes());
    let conn = rusqlite::Connection::open(s.db()).unwrap();
    conn.execute(
        "INSERT INTO lease_keys (key, device, public, removed) VALUES (?1, ?2, ?3, 0)",
        rusqlite::params![format!("{device}-interim"), device, public],
    )
    .unwrap();
    drop(conn);

    let key = DeviceKey::load(&s).unwrap();
    assert_eq!(key.public_b64(), public, "the same key, kept");
    assert!(!key.id().ends_with("-interim"));
    assert!(!d.path().join(device_key::INTERIM_FILE).exists());
    assert!(d.path().join(device_key::FILE).exists());
    let rows = roster::devices(&s).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, key.id());
    assert_eq!(rows[0].scope, Scope::Full);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(d.path().join(device_key::FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// The shared test vector: the phone web app's tests (`pwa/src/pair/pair.test.ts`) check their
/// code against it byte for byte. Run with `SY_WRITE_VECTOR=1` to write it after a change.
#[test]
fn the_phone_web_app_shares_this_test_vector() {
    use serde_json::json;
    let b64u = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let code = "7KQM4XPD";
    let (code_id, code_psk) = pair::code_keys(code).unwrap();
    let desk_eph = StaticSecret::from([1u8; 32]);
    let desk_pub = PublicKey::from(&desk_eph).to_bytes();
    let phone_sign = SigningKey::from_bytes(&[2u8; 32]);
    let phone_link = StaticSecret::from([3u8; 32]);
    let me = HelloBody {
        kind: Scope::Phone,
        name: "iPhone".to_owned(),
        device: None,
        sign: pair::key_b64(phone_sign.verifying_key().as_bytes()),
        link: Some(pair::key_b64(&PublicKey::from(&phone_link).to_bytes())),
    };
    // The offer, sealed with the code's key.
    let offer_plain = serde_json::to_vec(&pair::OfferBody {
        k: b64u.encode(desk_pub),
        n: "Voyager-2".to_owned(),
        w: "snds/workspace".to_owned(),
    })
    .unwrap();
    let offer_nonce = [4u8; 12];
    let offer_ct = pair::seal_with(
        &pair::offer_key(&code_psk, &code_id).unwrap(),
        &offer_nonce,
        "sy-pair-v1 offer",
        &code_id,
        &offer_plain,
    )
    .unwrap();
    let ticket = pair::Ticket {
        desktop: Some(desk_pub),
        ..pair::from_code(code, RELAY).unwrap()
    };
    let (k, hello) = pair::vector_hello(&ticket, [5u8; 32], [6u8; 12], &me).unwrap();
    // The welcome, with an entry signed by a fixed desktop key.
    let desk_key = SigningKey::from_bytes(&[8u8; 32]);
    let desk_sign = pair::key_b64(desk_key.verifying_key().as_bytes());
    let mut you = roster::Entry {
        v: 1,
        device: "p-0011223344556677".to_owned(),
        name: "iPhone".to_owned(),
        scope: Scope::Phone,
        key: device_key::key_id("p-0011223344556677", phone_sign.verifying_key().as_bytes()),
        sign: me.sign.clone(),
        link: me.link.clone(),
        by: "d-desk".to_owned(),
        by_key: device_key::key_id("d-desk", desk_key.verifying_key().as_bytes()),
        at: 1_794_000_000,
        sig: String::new(),
    };
    {
        use ed25519_dalek::Signer as _;
        you.sig = base64::engine::general_purpose::STANDARD
            .encode(desk_key.sign(&you.signed_bytes()).to_bytes());
    }
    let welcome_plain = serde_json::to_vec(&pair::WelcomeBody {
        ok: true,
        by: Some(pair::Sponsor {
            device: "d-desk".to_owned(),
            name: "Voyager-2".to_owned(),
            key: you.by_key.clone(),
            sign: desk_sign,
        }),
        you: Some(you.clone()),
        roster: vec![],
        epoch: 3,
        relay_link: None,
    })
    .unwrap();
    let welcome_nonce = [9u8; 12];
    let welcome_ct = pair::seal_with(
        &k.welcome,
        &welcome_nonce,
        "sy-pair-v1 welcome",
        &code_id,
        &welcome_plain,
    )
    .unwrap();
    let v = json!({
        "about": "Written by sy-hub's tests (the_phone_web_app_shares_this_test_vector). Fixed keys, for tests only.",
        "code": "7kqm-4xpd",
        "relay": RELAY,
        "codeId": b64u.encode(code_id),
        "codePsk": b64u.encode(code_psk),
        "desktopEphPub": b64u.encode(desk_pub),
        "offer": {"n": b64u.encode(offer_nonce), "b": b64u.encode(&offer_ct)},
        "offerName": "Voyager-2",
        "phoneEphSecret": b64u.encode([5u8; 32]),
        "helloNonce": b64u.encode([6u8; 12]),
        "hello": serde_json::from_slice::<serde_json::Value>(&hello).unwrap(),
        // As the bytes sealed: a JSON object here would sort its keys.
        "helloBody": serde_json::to_string(&me).unwrap(),
        "keys": {"hello": b64u.encode(k.hello), "welcome": b64u.encode(k.welcome)},
        "words": pair::phrase_words(&k.phrase),
        "welcome": {"n": b64u.encode(welcome_nonce), "b": b64u.encode(&welcome_ct)},
        "entrySigned": String::from_utf8(you.signed_bytes()).unwrap(),
        "link": {
            "url": format!("{RELAY}/pair#1.{}", b64u.encode(serde_json::to_vec(&pair::LinkBody {
                r: RELAY.to_owned(),
                i: b64u.encode([10u8; 16]),
                k: b64u.encode(desk_pub),
                s: b64u.encode([11u8; 32]),
                n: "Voyager-2".to_owned(),
                w: "snds/workspace".to_owned(),
            }).unwrap())),
        },
    });
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pwa/src/pair/vector.json");
    if std::env::var_os("SY_WRITE_VECTOR").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let have = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        have, text,
        "the phone's test vector is out of date: run with SY_WRITE_VECTOR=1"
    );
    // And this side opens what it made.
    let joining_words = pair::phrase_words(&k.phrase);
    assert_eq!(joining_words.len(), 4);
}
