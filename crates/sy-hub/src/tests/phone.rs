//! L5.14: the phone. A desktop hub and a simulated phone over an in-memory relay: the phone's view
//! is sealed for it and goes only by the relay; a new ask pushes only a kind; decisions are counted
//! only when signed by a phone's trusted key, with the ask's one-time value, before its deadline,
//! once (LS15); undoing a join from the phone. The shared test vector keeps the phone web app's
//! cryptography (`pwa/src/phone/`) byte for byte the same as this side's.

use base64::Engine;
use ed25519_dalek::{Signer as _, SigningKey};
use x25519_dalek::{PublicKey, StaticSecret};

use super::{repo, session};
use crate::device_key::{self, DeviceKey};
use crate::links::MemoryNet;
use crate::pair::{self, Answer, HelloBody, Offer};
use crate::phone::{self, Decision, Down, NewAsk, Up, Verdict};
use crate::registry::{Store, now};
use crate::roster::{self, Scope};
use crate::seal::{self, LinkKey};
use crate::steady;
use crate::stream::{self, ByRemotes, SENDABLE};
use crate::transport::{Route, Transport};

const RELAY: &str = "https://relay.example";

/// A phone, as the web app is: its own ed25519 and X25519 keys.
struct Phone {
    sign: SigningKey,
    link: [u8; 32],
    device: String,
    key: String,
}

impl Phone {
    fn new() -> Phone {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        getrandom::fill(&mut a).unwrap();
        getrandom::fill(&mut b).unwrap();
        Phone {
            sign: SigningKey::from_bytes(&a),
            link: b,
            device: String::new(),
            key: String::new(),
        }
    }

    fn hello(&self) -> HelloBody {
        HelloBody {
            kind: Scope::Phone,
            name: "iPhone".to_owned(),
            device: None,
            sign: pair::key_b64(self.sign.verifying_key().as_bytes()),
            link: Some(pair::key_b64(
                &PublicKey::from(&StaticSecret::from(self.link)).to_bytes(),
            )),
        }
    }

    fn link_key(&self) -> LinkKey {
        LinkKey::from_secret(self.link)
    }

    fn decision(&self, hub: &str, ask: &phone::PhoneAsk, verdict: Verdict) -> Decision {
        let mut d = Decision {
            v: phone::VERSION,
            hub: hub.to_owned(),
            ask: ask.id.clone(),
            nonce: ask.nonce.clone(),
            verdict,
            device: self.device.clone(),
            key: self.key.clone(),
            at: now(),
            sig: String::new(),
        };
        d.sig = base64::engine::general_purpose::STANDARD
            .encode(self.sign.sign(&d.signed_bytes()).to_bytes());
        d
    }

    /// Opens every frame left for this phone.
    fn take(&self, net: &MemoryNet, desk: &Store) -> Vec<Down> {
        let desk_link = LinkKey::load(desk).unwrap().public();
        let desk_dev = desk.device().unwrap();
        net_take(net, &self.device)
            .iter()
            .map(|f| {
                let (from, plain) = seal::open(&self.link_key(), &self.device, f, |d| {
                    (d == desk_dev).then_some(desk_link)
                })
                .unwrap();
                assert_eq!(from, desk_dev);
                serde_json::from_slice(&plain).unwrap()
            })
            .collect()
    }

    /// Leaves a sealed frame for the desk.
    fn send(&self, net: &MemoryNet, desk: &Store, up: &Up) {
        let desk_link = LinkKey::load(desk).unwrap().public();
        let f = seal::seal(
            &self.link_key(),
            &self.device,
            &desk.device().unwrap(),
            &desk_link,
            &serde_json::to_vec(up).unwrap(),
        )
        .unwrap();
        crate::links::Mailbox::put(net, &desk.device().unwrap(), &f).unwrap();
    }
}

fn net_take(net: &MemoryNet, me: &str) -> Vec<Vec<u8>> {
    crate::links::Mailbox::take(net, me).unwrap()
}

fn hub() -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let s = Store::at(d.path());
    s.device().unwrap();
    (d, s)
}

fn transport(store: &Store, net: &MemoryNet, routes: &[Route]) -> Transport {
    let mut t = Transport::new(
        store,
        Box::new(ByRemotes::new(|_: &[String]| Some(SENDABLE.to_owned()))),
        Box::new(DeviceKey::load(store).unwrap()),
    )
    .unwrap();
    for r in routes {
        t = t.link(Box::new(net.link(&store.device().unwrap(), *r)));
    }
    t
}

/// Pairs a phone with `desk` by its QR code, through a pairing mailbox of its own.
fn pair_phone(desk: &Store) -> Phone {
    let mut p = Phone::new();
    let pairing = MemoryNet::new();
    let t = steady::now();
    let mut offer = Offer::new(desk, &pairing, RELAY, "snds/workspace", t).unwrap();
    let joining = pair::join(
        pair::parse_link(&offer.link()).unwrap(),
        &p.hello(),
        &pairing,
    )
    .unwrap();
    offer.poll(&pairing, t.plus(2_000)).unwrap();
    offer
        .confirm(desk, &pairing, true, t.plus(4_000), now())
        .unwrap()
        .unwrap();
    let Answer::Welcome { you, .. } = joining.answer(&pairing, &p.hello()).unwrap().unwrap() else {
        panic!("declined")
    };
    p.device = you.device;
    p.key = you.key;
    p
}

fn ask(store: &Store, wait_s: u64) -> phone::PhoneAsk {
    phone::offer(
        store,
        &NewAsk {
            title: "Change the figma-use skill".to_owned(),
            summary: "Makes figma-use also load on \u{201c}in figma\u{201d}.".to_owned(),
            diff: Some(
                "--- a\n+++ b\n@@ -1 +1 @@\n-triggers: [figma]\n+triggers: [figma, in figma]\n"
                    .to_owned(),
            ),
            session: Some("cc-1".to_owned()),
            app: Some("Claude Code".to_owned()),
            project: Some("atlas".to_owned()),
            wait_s,
        },
    )
    .unwrap()
}

#[test]
fn a_phone_gets_its_view_sealed_by_the_relay_only_and_unchanged_views_are_not_sent_again() {
    let (_d, clone) = repo();
    let (_h, desk) = hub();
    session(&desk, &clone, "canary-session-7f3a");
    let phone = pair_phone(&desk);
    let net = MemoryNet::new();
    let t = transport(&desk, &net, &[Route::Direct, Route::Relay, Route::Git]);
    let r = t.sync().unwrap();
    assert!(r.sent.is_empty(), "a phone is never a hub peer: {r:?}");
    assert_eq!(r.phones, vec![(phone.device.clone(), Some(Route::Relay))]);
    // Only the relay link took it.
    let seen = net.captured();
    assert_eq!(seen.len(), 1);
    let downs = phone.take(&net, &desk);
    assert_eq!(downs.len(), 1);
    let d = &downs[0];
    assert_eq!(d.to, phone.device);
    assert_eq!(d.sessions.len(), 1);
    assert_eq!(d.sessions[0].id, "canary-session-7f3a");
    assert!(d.devices.iter().any(|x| x.this));
    assert!(d.roster.iter().any(|e| e.device == phone.device));
    // The batch is the hub's own, signed, from the start.
    assert_eq!(d.batch.after, 0);
    assert!(!d.batch.events.is_empty());
    // Nothing on the wire is readable.
    let text = String::from_utf8_lossy(&seen[0]);
    for s in ["canary-session-7f3a", "sessions", "batch", "roster"] {
        assert!(!text.contains(s), "{s} crossed in the clear");
    }
    // Nothing changed: nothing is sent.
    let r = t.sync().unwrap();
    assert!(r.phones.is_empty(), "{r:?}");
}

#[test]
fn a_new_ask_pushes_only_a_kind_and_the_details_are_sealed() {
    let (_h, desk) = hub();
    let phone = pair_phone(&desk);
    let net = MemoryNet::new();
    let t = transport(&desk, &net, &[Route::Relay]);
    t.sync().unwrap();
    assert!(net.notified().is_empty(), "no ask yet, no push");
    let a = ask(&desk, 600);
    t.sync().unwrap();
    assert_eq!(
        net.notified(),
        vec![(phone.device.clone(), "approval".to_owned())]
    );
    let downs = phone.take(&net, &desk);
    let last = downs.last().unwrap();
    let got = last.asks.iter().find(|x| x.id == a.id).unwrap();
    assert_eq!(got.nonce, a.nonce);
    assert!(got.diff.as_deref().unwrap().contains("in figma"));
    for f in net.captured() {
        let text = String::from_utf8_lossy(&f);
        assert!(!text.contains("figma") && !text.contains(&a.nonce));
    }
    // Told once: the next change doesn't push again for the same ask.
    phone::resend(&desk, &phone.device).unwrap();
    t.sync().unwrap();
    assert_eq!(net.notified().len(), 1);
}

#[test]
fn ls15_an_approval_counts_once_with_its_value_before_its_deadline_and_signed_by_the_phone() {
    let (_h, desk) = hub();
    let me = desk.device().unwrap();
    let phone = pair_phone(&desk);
    let a = ask(&desk, 600);
    let at = now();

    // Unsigned.
    let mut d = phone.decision(&me, &a, Verdict::Approve);
    d.sig = String::new();
    assert!(
        phone::decide(&desk, &d, at)
            .unwrap_err()
            .contains("isn't signed")
    );
    // Forged: signed by another key, or changed after signing.
    let mut d = phone.decision(&me, &a, Verdict::Approve);
    d.sig = base64::engine::general_purpose::STANDARD.encode(
        SigningKey::from_bytes(&[9u8; 32])
            .sign(&d.signed_bytes())
            .to_bytes(),
    );
    assert!(
        phone::decide(&desk, &d, at)
            .unwrap_err()
            .contains("doesn't match")
    );
    let mut d = phone.decision(&me, &a, Verdict::Decline);
    d.verdict = Verdict::Approve;
    assert!(
        phone::decide(&desk, &d, at)
            .unwrap_err()
            .contains("doesn't match")
    );
    // A key that isn't trusted, or trusted for another device.
    let mut d = phone.decision(&me, &a, Verdict::Approve);
    d.key = "p-nobody-00000000".to_owned();
    assert!(
        phone::decide(&desk, &d, at)
            .unwrap_err()
            .contains("isn't trusted")
    );
    // Another one-time value.
    let mut other = a.clone();
    other.nonce = "AAAAAAAAAAAAAAAAAAAAAA".to_owned();
    let d = phone.decision(&me, &other, Verdict::Approve);
    assert!(
        phone::decide(&desk, &d, at)
            .unwrap_err()
            .contains("one-time value")
    );
    // For another hub.
    let d = phone.decision("d-elsewhere", &a, Verdict::Approve);
    assert!(
        phone::decide(&desk, &d, at)
            .unwrap_err()
            .contains("another hub")
    );
    // Nothing above changed it.
    assert_eq!(
        phone::outcome(&desk, &a.id).unwrap().as_deref(),
        Some("waiting")
    );

    // The real one counts.
    let d = phone.decision(&me, &a, Verdict::Approve);
    let done = phone::decide(&desk, &d, at).unwrap();
    assert_eq!(done.verdict, Verdict::Approve);
    assert_eq!(
        phone::outcome(&desk, &a.id).unwrap().as_deref(),
        Some("approved")
    );
    // Reused: the same decision again, or a decline after it.
    assert!(
        phone::decide(&desk, &d, at)
            .unwrap_err()
            .contains("decided already")
    );
    let d2 = phone.decision(&me, &a, Verdict::Decline);
    assert!(
        phone::decide(&desk, &d2, at)
            .unwrap_err()
            .contains("decided already")
    );
    assert_eq!(
        phone::outcome(&desk, &a.id).unwrap().as_deref(),
        Some("approved")
    );

    // Late: after the deadline, by this hub's clock.
    let b = ask(&desk, 60);
    let d = phone.decision(&me, &b, Verdict::Approve);
    assert!(
        phone::decide(&desk, &d, b.deadline + 1)
            .unwrap_err()
            .contains("too late")
    );
    assert_eq!(
        phone::outcome(&desk, &b.id).unwrap().as_deref(),
        Some("expired")
    );
    assert!(
        phone::decide(&desk, &d, b.deadline)
            .unwrap_err()
            .contains("decided already")
    );
}

#[test]
fn ls15_a_desktop_key_is_not_a_phone_and_a_removed_phone_may_not_approve() {
    let (_h, desk) = hub();
    let me = desk.device().unwrap();
    let phone = pair_phone(&desk);
    let a = ask(&desk, 600);
    // The phone is undone within its 24 hours: its key stops counting.
    roster::undo(
        &desk,
        &DeviceKey::load(&desk).unwrap(),
        &phone.device,
        now(),
    )
    .unwrap();
    let d = phone.decision(&me, &a, Verdict::Approve);
    assert!(
        phone::decide(&desk, &d, now())
            .unwrap_err()
            .contains("isn't trusted")
    );
    assert_eq!(
        phone::outcome(&desk, &a.id).unwrap().as_deref(),
        Some("waiting")
    );
}

#[test]
fn decisions_come_back_through_the_relay_and_late_or_replayed_frames_change_nothing() {
    let (_h, desk) = hub();
    let me = desk.device().unwrap();
    let phone = pair_phone(&desk);
    let net = MemoryNet::new();
    let t = transport(&desk, &net, &[Route::Relay]);
    let a = ask(&desk, 600);
    t.sync().unwrap();
    let down = phone.take(&net, &desk).pop().unwrap();
    let up = Up {
        v: phone::VERSION,
        from: phone.device.clone(),
        to: me.clone(),
        n: 1,
        read: down.batch.through,
        decisions: vec![phone.decision(&me, &a, Verdict::Decline)],
    };
    phone.send(&net, &desk, &up);
    let r = t.sync().unwrap();
    assert_eq!(r.decided.len(), 1, "{r:?}");
    assert_eq!(r.decided[0].verdict, Verdict::Decline);
    // The phone hears it as decided.
    let down = phone.take(&net, &desk).pop().unwrap();
    assert_eq!(
        down.asks.iter().find(|x| x.id == a.id).unwrap().state,
        "declined"
    );
    assert_eq!(down.ack, 1);
    // The same frame replayed: refused, nothing changes.
    phone.send(&net, &desk, &up);
    let r = t.sync().unwrap();
    assert!(r.decided.is_empty());
    assert!(
        r.refused.iter().any(|e| e.contains("decided already")),
        "{r:?}"
    );
    // A decision inside a phone's frame for another device is refused.
    let b = ask(&desk, 600);
    let mut forged = phone.decision(&me, &b, Verdict::Approve);
    forged.device = "p-someone-else".to_owned();
    phone.send(
        &net,
        &desk,
        &Up {
            n: 2,
            decisions: vec![forged],
            ..up.clone()
        },
    );
    let r = t.sync().unwrap();
    assert!(r.decided.is_empty());
    assert_eq!(
        phone::outcome(&desk, &b.id).unwrap().as_deref(),
        Some("waiting")
    );
}

#[test]
fn a_join_can_be_undone_from_the_phone_within_its_24_hours() {
    let (_h, desk) = hub();
    let me = desk.device().unwrap();
    let phone = pair_phone(&desk);
    // A second phone joins; the first sees it as something to undo.
    let other = pair_phone(&desk);
    let net = MemoryNet::new();
    let t = transport(&desk, &net, &[Route::Relay]);
    t.sync().unwrap();
    let down = phone.take(&net, &desk).pop().unwrap();
    let j = down
        .asks
        .iter()
        .find(|x| x.kind == phone::UNDO_JOIN && x.device.as_deref() == Some(other.device.as_str()))
        .unwrap()
        .clone();
    let d = phone.decision(&me, &j, Verdict::Approve);
    phone::decide(&desk, &d, now()).unwrap();
    let removed = roster::devices(&desk)
        .unwrap()
        .into_iter()
        .find(|x| x.device == other.device)
        .unwrap();
    assert!(removed.removed);
    // The undone phone gets nothing more.
    assert!(
        phone::phones(&desk)
            .unwrap()
            .iter()
            .all(|p| p.device != other.device)
    );
}

#[test]
fn an_ask_is_checked_before_it_is_offered() {
    let (_h, desk) = hub();
    let bad = |f: &dyn Fn(&mut NewAsk)| {
        let mut a = NewAsk {
            title: "t".to_owned(),
            summary: "s".to_owned(),
            wait_s: 60,
            ..NewAsk::default()
        };
        f(&mut a);
        phone::offer(&desk, &a).unwrap_err()
    };
    assert!(bad(&|a| a.title = String::new()).contains("title"));
    assert!(bad(&|a| a.summary = "x\u{7}".to_owned()).contains("summary"));
    assert!(bad(&|a| a.wait_s = 0).contains("waits"));
    assert!(bad(&|a| a.wait_s = phone::DEADLINE_MAX_S + 1).contains("waits"));
    assert!(bad(&|a| a.diff = Some("x".repeat(phone::DIFF_MAX + 1))).contains("diff"));
}

/// The shared test vector: the phone web app's tests (`pwa/src/phone/phone.test.ts`) check their
/// code against it byte for byte. Run with `SY_WRITE_VECTOR=1` to write it after a change.
#[test]
fn the_phone_web_app_shares_this_test_vector() {
    use serde_json::json;
    let b64 = base64::engine::general_purpose::STANDARD;
    let b64u = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let hub_sign = SigningKey::from_bytes(&[5u8; 32]);
    let hub_key = LinkKey::from_signing(&hub_sign);
    let hub_dev = "d-desk";
    let hub_key_id = device_key::key_id(hub_dev, hub_sign.verifying_key().as_bytes());
    let phone_sign = SigningKey::from_bytes(&[6u8; 32]);
    let phone_link_secret = [7u8; 32];
    let phone_link = LinkKey::from_secret(phone_link_secret);
    let phone_dev = "p-0011223344556677";
    let phone_key_id = device_key::key_id(phone_dev, phone_sign.verifying_key().as_bytes());

    // A batch, signed by the hub.
    let ev = |seq: u64, kind: &str, what: &str| stream::StreamEvent {
        device: hub_dev.to_owned(),
        seq,
        at: 1_794_000_000 + seq,
        time: crate::ledger::iso(1_794_000_000 + seq),
        repo: "/Users/x/atlas/.git".to_owned(),
        kind: kind.to_owned(),
        family: stream::family(kind).to_owned(),
        session: Some("cc-1".to_owned()),
        what: what.to_owned(),
        data: None,
    };
    let mut batch = stream::Sealed {
        v: stream::VERSION,
        device: hub_dev.to_owned(),
        after: 3,
        through: 6,
        events: vec![
            ev(4, "begin", "cc-1 began in atlas on main"),
            ev(5, "claim", "cc-1 claimed paths skills/figma-use/SKILL.md"),
            ev(
                6,
                "paused",
                "cc-2 paused on skills/figma-use/SKILL.md: “quoted” é",
            ),
        ],
        signature: crate::lease::LeaseSignature {
            alg: "ed25519".to_owned(),
            key: hub_key_id.clone(),
            sig: String::new(),
        },
    };
    batch.events[1].data = Some(
        [("path".to_owned(), "skills/figma-use/SKILL.md".to_owned())]
            .into_iter()
            .collect(),
    );
    let batch_signed = stream::signed_bytes(&batch).unwrap();
    batch.signature.sig = b64.encode(hub_sign.sign(&batch_signed).to_bytes());

    let a = phone::PhoneAsk {
        id: "pa-0102030405060708".to_owned(),
        nonce: b64u.encode([11u8; 16]),
        kind: phone::APPROVAL.to_owned(),
        title: "Change the figma-use skill".to_owned(),
        summary: "Makes figma-use also load on “in figma”.".to_owned(),
        diff: Some("--- a/SKILL.md\n+++ b/SKILL.md\n@@ -1,2 +1,2 @@\n name: figma-use\n-triggers: [figma]\n+triggers: [figma, in figma]\n".to_owned()),
        session: Some("cc-1".to_owned()),
        app: Some("Claude Code".to_owned()),
        project: Some("atlas".to_owned()),
        device: None,
        asked: 1_794_000_100,
        deadline: 1_794_001_000,
        state: "waiting".to_owned(),
    };
    let down = Down {
        v: phone::VERSION,
        from: hub_dev.to_owned(),
        to: phone_dev.to_owned(),
        n: 9,
        name: "Voyager-2".to_owned(),
        at: 1_794_000_200,
        ack: 0,
        batch: batch.clone(),
        sessions: vec![phone::SessionLine {
            id: "cc-1".to_owned(),
            surface: "claude-code".to_owned(),
            title: Some("Tighten figma-use triggers".to_owned()),
            project: "atlas".to_owned(),
            state: "active".to_owned(),
            paused: false,
            claimed: vec!["skills/figma-use/SKILL.md".to_owned()],
            started: 1_794_000_004,
            ended: None,
        }],
        asks: vec![a.clone()],
        devices: vec![],
        roster: vec![],
    };
    let down_plain = serde_json::to_string(&down).unwrap();
    let down_frame = seal::seal_fixed(
        &hub_key,
        hub_dev,
        phone_dev,
        &phone_link.public(),
        down_plain.as_bytes(),
        [12u8; 32],
        [13u8; 24],
    )
    .unwrap();
    // The phone opens it.
    let (from, plain) = seal::open(&phone_link, phone_dev, &down_frame, |d| {
        (d == hub_dev).then_some(hub_key.public())
    })
    .unwrap();
    assert_eq!(
        (from.as_str(), plain.as_slice()),
        (hub_dev, down_plain.as_bytes())
    );

    // The phone's answer, signed and sealed for the hub.
    let mut decision = Decision {
        v: phone::VERSION,
        hub: hub_dev.to_owned(),
        ask: a.id.clone(),
        nonce: a.nonce.clone(),
        verdict: Verdict::Approve,
        device: phone_dev.to_owned(),
        key: phone_key_id.clone(),
        at: 1_794_000_300,
        sig: String::new(),
    };
    decision.sig = b64.encode(phone_sign.sign(&decision.signed_bytes()).to_bytes());
    let up = Up {
        v: phone::VERSION,
        from: phone_dev.to_owned(),
        to: hub_dev.to_owned(),
        n: 1,
        read: 6,
        decisions: vec![decision.clone()],
    };
    let up_plain = serde_json::to_string(&up).unwrap();
    let up_frame = seal::seal_fixed(
        &phone_link,
        phone_dev,
        hub_dev,
        &hub_key.public(),
        up_plain.as_bytes(),
        [14u8; 32],
        [15u8; 24],
    )
    .unwrap();
    let (_, opened) = seal::open(&hub_key, hub_dev, &up_frame, |d| {
        (d == phone_dev).then_some(phone_link.public())
    })
    .unwrap();
    assert_eq!(opened, up_plain.as_bytes());

    let v = json!({
        "about": "Written by sy-hub's tests (tests::phone::the_phone_web_app_shares_this_test_vector). Fixed keys, for tests only.",
        "hub": {
            "device": hub_dev,
            "key": hub_key_id,
            "sign": b64.encode(hub_sign.verifying_key().as_bytes()),
            "link": b64.encode(hub_key.public()),
        },
        "phone": {
            "device": phone_dev,
            "key": phone_key_id,
            "signSeed": b64u.encode([6u8; 32]),
            "sign": b64.encode(phone_sign.verifying_key().as_bytes()),
            "linkSecret": b64u.encode(phone_link_secret),
            "link": b64.encode(phone_link.public()),
        },
        "batchSigned": String::from_utf8(batch_signed).unwrap(),
        "down": {
            "plain": down_plain,
            "frame": String::from_utf8(down_frame).unwrap(),
        },
        "decisionSigned": String::from_utf8(decision.signed_bytes()).unwrap(),
        "decisionSig": decision.sig,
        "up": {
            "plain": up_plain,
            "eph": b64u.encode([14u8; 32]),
            "nonce": b64u.encode([15u8; 24]),
            "frame": String::from_utf8(up_frame).unwrap(),
        },
    });
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pwa/src/phone/vector.json");
    if std::env::var_os("SY_WRITE_VECTOR").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let have = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        have, text,
        "the phone's test vector is out of date: run with SY_WRITE_VECTOR=1"
    );
    // The vector's own shapes stay what the relay accepts.
    let w: seal::Wire = serde_json::from_str(v["down"]["frame"].as_str().unwrap()).unwrap();
    assert_eq!(b64.decode(&w.nonce).unwrap().len(), 24);
}
