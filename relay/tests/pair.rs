//! L5.13 through a real relay on loopback: a desktop pairs a phone and another desktop by the
//! relay's pairing meeting place, then admits each to its relay workspace. The relay keeps only
//! pairing's sealed shapes, and nothing readable.

mod common;

use common::{dev, relay_with, status};
use sy_hub::links::Mailbox;
use sy_hub::links::RelayKind;
use sy_hub::pair::{self, Answer, HelloBody, Offer, Stage};
use sy_hub::registry::now;
use sy_hub::roster::Scope;
use sy_hub::steady;
use sy_relay::client::PairBox;
use sy_relay::link;

#[test]
fn a_phone_and_a_desktop_pair_through_the_relay_and_join_its_workspace() {
    let (_d, relay) = relay_with(|_| {});
    let url = relay.url();
    let desk = dev();
    let pc = dev();
    let mb = PairBox::new(&url).unwrap();

    // The phone, by the QR code.
    let t = steady::now();
    let mut offer = Offer::new(&desk.store, &mb, &url, "snds/workspace", t).unwrap();
    let phone_key = dev();
    let me = HelloBody {
        kind: Scope::Phone,
        name: "iPhone".to_owned(),
        device: None,
        sign: phone_key.public.clone(),
        link: None,
    };
    let joining = pair::join(pair::parse_link(&offer.link()).unwrap(), &me, &mb).unwrap();
    assert_eq!(offer.poll(&mb, t).unwrap(), Stage::Words);
    assert_eq!(offer.words().unwrap(), joining.words());
    let phone = offer
        .confirm(&desk.store, &mb, true, t, now())
        .unwrap()
        .unwrap();
    assert!(matches!(
        joining.answer(&mb, &me).unwrap(),
        Some(Answer::Welcome { .. })
    ));

    // The desktop's relay workspace and its link record (L5.11), which pairing hands on.
    let ws = desk.client(&url).create(None).unwrap();
    let rec = link::LinkRecord {
        v: 1,
        kind: RelayKind::Home,
        urls: vec![url.clone()],
        workspace: ws.clone(),
        relay: relay.push_key().to_owned(),
        linked_at: 0,
    };

    // The Windows PC, by the typed code.
    let mut offer = Offer::new(&desk.store, &mb, &url, "snds/workspace", t)
        .unwrap()
        .with_relay_link(serde_json::to_value(&rec).unwrap());
    let me_pc = pair::hub_hello(&pc.store, "Windows PC").unwrap();
    let joining = pair::join(pair::from_code(&offer.code(), &url).unwrap(), &me_pc, &mb).unwrap();
    offer.poll(&mb, t).unwrap();
    offer.confirm(&desk.store, &mb, true, t, now()).unwrap();
    let answer = joining.answer(&mb, &me_pc).unwrap().unwrap();
    assert!(pair::take_welcome(&pc.store, &answer).unwrap() >= 1);

    // The desktop lets both into its relay workspace with the keys pairing gave it.
    let c = desk.client(&url).in_workspace(&ws);
    assert!(c.admit(&phone.device, &phone.sign).unwrap());
    assert!(c.admit(&pc.id, &pc.public).unwrap());

    // The PC keeps the link it was handed, and signs in to the same relay by itself.
    let Answer::Welcome { relay_link, .. } = answer else {
        panic!()
    };
    let got: link::LinkRecord = serde_json::from_value(relay_link.unwrap()).unwrap();
    link::adopt(pc.dir.path(), got).unwrap();
    let kept = link::load(pc.dir.path()).unwrap().unwrap();
    assert_eq!(kept.workspace, ws);
    assert!(
        pc.client(&kept.urls[0])
            .in_workspace(&kept.workspace)
            .take_all()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_meeting_place_keeps_only_sealed_pairing_messages() {
    let (_d, relay) = relay_with(|_| {});
    let mb = PairBox::new(&relay.url()).unwrap();
    let name = "pair-AAAAAAAAAAAAAAAAAAAAAA-d";
    for bad in [
        &b"hello in the clear"[..],
        br#"{"t":"hello","v":1,"e":"x","n":"y","b":"z"}"#,
        br#"{"t":"hello","v":1,"e":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","n":"AAAAAAAAAAAAAAAA","b":"AAAAAAAAAAAAAAAAAAAAAA","name":"iPhone"}"#,
    ] {
        let e = mb.put(name, bad).unwrap_err();
        assert_eq!(status(&e), 400, "{e}");
    }
    // A name that isn't pairing's is no call at all.
    assert_eq!(status(&mb.put("d-someone", b"{}").unwrap_err()), 404);
    // A cancel is fine; at most 8 wait under one name; taking empties it.
    let cancel = br#"{"t":"cancel","v":1}"#;
    for _ in 0..8 {
        mb.put(name, cancel).unwrap();
    }
    assert_eq!(status(&mb.put(name, cancel).unwrap_err()), 507);
    assert_eq!(mb.take(name).unwrap().len(), 8);
    assert!(mb.take(name).unwrap().is_empty());
}
