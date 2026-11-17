//! L5.16: the fallback sign-in page's "a device you already paired" (D260). A device that isn't
//! paired shows a sign-in request as a QR code; a desktop reads it and answers. From there it runs
//! as a typed code does: the four words on both screens, "Matches" on the desktop, a scoped key,
//! and every device told of the join with its 24-hour undo (LS16). Over an in-memory relay
//! mailbox.

use ed25519_dalek::SigningKey;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::device_key::DeviceKey;
use crate::links::{Mailbox, MemoryNet};
use crate::pair::{self, Answer, HelloBody, Offer, Request, Stage};
use crate::registry::{Store, now};
use crate::roster::{self, Ability, Scope};
use crate::steady;

const RELAY: &str = "https://relay.example";

fn hub() -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let s = Store::at(d.path());
    s.device().unwrap();
    (d, s)
}

fn phone() -> HelloBody {
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    getrandom::fill(&mut a).unwrap();
    getrandom::fill(&mut b).unwrap();
    HelloBody {
        kind: Scope::Phone,
        name: "iPhone".to_owned(),
        device: None,
        sign: pair::key_b64(SigningKey::from_bytes(&a).verifying_key().as_bytes()),
        link: Some(pair::key_b64(
            &PublicKey::from(&StaticSecret::from(b)).to_bytes(),
        )),
    }
}

#[test]
fn a_phone_signs_in_by_a_request_a_desktop_answers() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let me = phone();
    // The phone, not paired: a fresh request, shown as a QR code.
    let request = Request::generate(RELAY, "iPhone").unwrap();
    let link = request.link();
    assert!(link.starts_with("https://relay.example/signin#1."));

    // The desktop reads the QR and answers. Its offer has no code of its own to show.
    let t = steady::now();
    let read = pair::parse_request(&format!("Scanned: {link} ")).unwrap();
    assert_eq!(read, request);
    let mut offer = Offer::answering(&desk, &net, &read, "snds/workspace", t).unwrap();
    let view = offer.view(t);
    assert_eq!(view.stage, Stage::Waiting);
    assert!(view.link.is_none() && view.code.is_none());

    // The phone has been watching the meeting place: it finds the offer and answers.
    let joining = pair::join(request.ticket(), &me, &net).unwrap();
    assert_eq!(joining.ticket.workspace.as_deref(), Some("snds/workspace"));
    assert_eq!(offer.poll(&net, t.plus(2_000)).unwrap(), Stage::Words);
    assert_eq!(offer.words().unwrap(), joining.words());
    let entry = offer
        .confirm(&desk, &net, true, t.plus(4_000), now())
        .unwrap()
        .unwrap();
    let Some(Answer::Welcome { you, .. }) = joining.answer(&net, &me).unwrap() else {
        panic!("no welcome")
    };
    assert_eq!(*you, entry);
    assert_eq!(you.scope, Scope::Phone);
    assert!(roster::allows(&desk, &you.key, Ability::Approve).unwrap());
    assert!(!roster::allows(&desk, &you.key, Ability::AddDevices).unwrap());

    // LS16: every success alerts every device. The join is a roster note, listed with its undo,
    // that the transport carries to every other desktop and the phones' Devices screens.
    let j = roster::joins(&desk).unwrap();
    assert_eq!(j.len(), 1);
    assert_eq!(j[0].device, you.device);
    assert_eq!(j[0].undo_until, j[0].at + roster::UNDO_S);
    assert!(!roster::notes_to_send(&desk).unwrap().is_empty());
}

#[test]
fn ls16_a_request_grants_nothing_without_matches_and_works_once() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let request = Request::generate(RELAY, "iPhone").unwrap();
    let t = steady::now();
    let mut offer = Offer::answering(&desk, &net, &request, "w", t).unwrap();
    let me = phone();
    let joining = pair::join(request.ticket(), &me, &net).unwrap();
    // The phone's hello, sent again by someone who recorded it: only the first answer counts.
    let hello = net.captured().last().unwrap().clone();
    offer.poll(&net, t.plus(1_000)).unwrap();
    net.put(&pair::to_desktop(&request.id), &hello).unwrap();
    offer.poll(&net, t.plus(1_500)).unwrap();
    assert_eq!(offer.refused().len(), 1, "{:?}", offer.refused());
    // The words don't match on the phone's screen: declined, nothing shared.
    let before = roster::devices(&desk).unwrap().len();
    assert!(
        offer
            .confirm(&desk, &net, false, t.plus(2_000), now())
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        joining.answer(&net, &me).unwrap(),
        Some(Answer::Declined)
    ));
    assert_eq!(roster::devices(&desk).unwrap().len(), before);
    assert!(roster::joins(&desk).unwrap().is_empty());
}

#[test]
fn an_unanswered_request_expires_like_a_code() {
    let (_d, desk) = hub();
    let net = MemoryNet::new();
    let request = Request::generate(RELAY, "iPhone").unwrap();
    let t = steady::now();
    let mut offer = Offer::answering(&desk, &net, &request, "w", t).unwrap();
    // The phone answers after the two minutes.
    pair::join(request.ticket(), &phone(), &net).unwrap();
    assert_eq!(
        offer.poll(&net, t.plus(pair::TTL_MS + 1_000)).unwrap(),
        Stage::Expired
    );
    assert!(offer.refused()[0].contains("expired"));
}

#[test]
fn ls13_only_a_desktop_answers_a_request() {
    let (_d, desk) = hub();
    let key = DeviceKey::load(&desk).unwrap();
    let conn = rusqlite::Connection::open(desk.db()).unwrap();
    conn.execute(
        "UPDATE lease_keys SET scope = 'phone' WHERE key = ?1",
        [key.id()],
    )
    .unwrap();
    drop(conn);
    let request = Request::generate(RELAY, "iPhone").unwrap();
    let e = Offer::answering(&desk, &MemoryNet::new(), &request, "w", steady::now())
        .err()
        .unwrap();
    assert!(e.contains("only a desktop"), "{e}");
}

#[test]
fn a_damaged_or_odd_request_is_refused() {
    let good = Request::generate(RELAY, "iPhone").unwrap().link();
    assert!(pair::parse_request("https://relay.example/pair#1.abc").is_err());
    assert!(pair::parse_request(&good.replace("#1.", "#1.x")).is_err());
    let b64u = |s: &str| {
        use base64::Engine;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s)
    };
    let id = b64u("0123456789abcdef");
    let psk = b64u("0123456789abcdef0123456789abcdef");
    for body in [
        format!(r#"{{"r":"ftp://x","i":"{id}","s":"{psk}","n":"iPhone"}}"#),
        format!(r#"{{"r":"https://x","i":"{id}","s":"{psk}","n":""}}"#),
        format!(r#"{{"r":"https://x","i":"{id}","s":"{psk}","n":"a\nb"}}"#),
        format!(r#"{{"r":"https://x","i":"short","s":"{psk}","n":"iPhone"}}"#),
        format!(r#"{{"r":"https://x","i":"{id}","s":"{psk}","n":"iPhone","extra":1}}"#),
    ] {
        let link = format!("https://x/signin#1.{}", b64u(&body));
        assert!(pair::parse_request(&link).is_err(), "{body}");
    }
    // Nothing secret crosses: the meeting place sees only sealed bytes.
    let net = MemoryNet::new();
    let (_d, desk) = hub();
    let r = Request::generate(RELAY, "iPhone").unwrap();
    Offer::answering(&desk, &net, &r, "w", steady::now()).unwrap();
    let secret = r.link().split("#1.").nth(1).unwrap().to_owned();
    for f in net.captured() {
        let text = String::from_utf8_lossy(&f);
        assert!(!text.contains(&secret) && !text.contains("snds"));
    }
}

/// The phone web app reads and makes sign-in links as this crate does (`pwa/src/signin/`).
/// Run with `SY_WRITE_VECTOR=1` to write it after a change.
#[test]
fn the_phone_web_app_shares_the_sign_in_test_vector() {
    let r = Request {
        relay: RELAY.to_owned(),
        id: [7; 16],
        psk: [9; 32],
        name: "iPhone".to_owned(),
    };
    use base64::Engine;
    let b64u = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let v = serde_json::json!({
        "about": "Written by sy-hub's tests (the_phone_web_app_shares_the_sign_in_test_vector). For tests only.",
        "relay": RELAY,
        "id": b64u.encode([7u8; 16]),
        "psk": b64u.encode([9u8; 32]),
        "name": "iPhone",
        "link": r.link(),
        "to_desktop": pair::to_desktop(&r.id),
        "to_joiner": pair::to_joiner(&r.id),
    });
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pwa/src/signin/vector.json");
    if std::env::var_os("SY_WRITE_VECTOR").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let have = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        have, text,
        "the phone's sign-in test vector is out of date: run with SY_WRITE_VECTOR=1"
    );
    assert_eq!(pair::parse_request(&r.link()).unwrap(), r);
}
