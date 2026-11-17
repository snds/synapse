//! L5.10: the relay. Mailboxes, sign-in by device key, only ciphertext, caps and rates (LS19),
//! Web Push carrying only a count, git bundles (D257), and two hubs syncing through it. All on
//! loopback, offline.

mod common;

use std::time::Duration;

use common::{Browser, FakePush, dev, relay_with, status, workspace};
use sy_hub::links::{Mailbox, RelayKind, RelayLink};
use sy_hub::registry::{self, Begin};
use sy_hub::stream::{ByRemotes, InterimKey, SENDABLE};
use sy_hub::transport::{self, Route, Transport};
use sy_relay::proto::PushNote;

#[test]
fn a_mailbox_carries_sealed_frames_and_only_its_own_device_takes_them() {
    let (_d, relay) = relay_with(|_| {});
    let (a, b, c) = (dev(), dev(), dev());
    let cs = workspace(&relay.url(), &[&a, &b, &c]);
    let (ca, cb, cc) = (&cs[0], &cs[1], &cs[2]);

    let f1 = a.seal_for(&b, b"first");
    let f2 = a.seal_for(&b, b"second");
    ca.leave(&b.id, &f1, None).unwrap();
    ca.leave(&b.id, &f2, None).unwrap();
    assert_eq!(ca.usage().unwrap().frames, 2);

    // C can't read B's mailbox: the relay gives each device only its own.
    assert!(cc.take_all().unwrap().is_empty());
    assert!(Mailbox::take(cc, &b.id).is_err());
    // B takes both, oldest first, and they're gone.
    let got = cb.take_all().unwrap();
    assert_eq!(got, vec![f1, f2]);
    assert_eq!(b.open(&a, &got[0]), b"first");
    assert!(cb.take_all().unwrap().is_empty());
    assert_eq!(ca.usage().unwrap().frames, 0);
}

#[test]
fn a_device_signs_in_with_its_key_over_a_fresh_challenge() {
    let (_d, relay) = relay_with(|c| c.challenge_secs = 1);
    let (a, b, stranger) = (dev(), dev(), dev());
    let cs = workspace(&relay.url(), &[&a, &b]);
    let ws = cs[0].workspace().to_owned();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .into();
    let url = relay.url();
    let challenge = || -> String {
        let mut r = agent
            .post(format!("{url}/v1/challenge"))
            .send_empty()
            .unwrap();
        let v: serde_json::Value =
            serde_json::from_slice(&r.body_mut().read_to_vec().unwrap()).unwrap();
        v["challenge"].as_str().unwrap().to_owned()
    };
    let signer = InterimKey::load(&b.store).unwrap();
    let take = |dev: &str, ch: &str, sig: &str| -> u16 {
        agent
            .post(format!("{url}/v1/take"))
            .header("Sy-Workspace", &ws)
            .header("Sy-Device", dev)
            .header("Sy-Challenge", ch)
            .header("Sy-Signature", sig)
            .send_empty()
            .unwrap()
            .status()
            .as_u16()
    };
    use sy_hub::stream::Signer;
    let sign = |ch: &str| {
        signer
            .sign(&sy_relay::proto::auth_message(
                "POST", "/v1/take", &ws, &b.id, ch, b"",
            ))
            .unwrap()
    };

    // A good signature works once.
    let ch = challenge();
    let sig = sign(&ch);
    assert_eq!(take(&b.id, &ch, &sig), 200);
    // Replayed: refused.
    assert_eq!(take(&b.id, &ch, &sig), 401);
    // A made-up challenge: refused.
    assert_eq!(take(&b.id, "made-up", &sign("made-up")), 401);
    // B's signature can't sign A in.
    let ch = challenge();
    assert_eq!(take(&a.id, &ch, &sign(&ch)), 401);
    // A signature over another path doesn't count.
    let ch = challenge();
    let other = signer
        .sign(&sy_relay::proto::auth_message(
            "POST",
            "/v1/usage",
            &ws,
            &b.id,
            &ch,
            b"",
        ))
        .unwrap();
    assert_eq!(take(&b.id, &ch, &other), 401);
    // An expired challenge: refused.
    let ch = challenge();
    std::thread::sleep(Duration::from_millis(1_100));
    assert_eq!(take(&b.id, &ch, &sign(&ch)), 401);

    // A device outside the workspace can't sign in to it, read it or leave anything in it.
    let outside = stranger.client(&url).in_workspace(&ws);
    assert_eq!(status(&outside.take_all().unwrap_err()), 401);
    let f = stranger.seal_for(&a, b"hello");
    assert_eq!(status(&outside.leave(&a.id, &f, None).unwrap_err()), 401);
    // Nor can anyone send to a device that isn't in the workspace.
    let f = a.seal_for(&stranger, b"hello");
    assert_eq!(
        status(&cs[0].leave(&stranger.id, &f, None).unwrap_err()),
        404
    );
}

#[test]
fn a_removed_device_can_no_longer_read_or_send_and_its_mail_is_gone() {
    let (_d, relay) = relay_with(|_| {});
    let (a, b) = (dev(), dev());
    let cs = workspace(&relay.url(), &[&a, &b]);
    cs[0].leave(&b.id, &a.seal_for(&b, b"x"), None).unwrap();
    assert!(cs[0].remove(&b.id).unwrap());
    assert_eq!(status(&cs[1].take_all().unwrap_err()), 401);
    assert_eq!(cs[0].usage().unwrap().frames, 0);
    assert_eq!(cs[0].usage().unwrap().devices, vec![a.id.clone()]);
    // Admitted again with another key: only a fresh admit changes a key.
    let other = dev();
    assert_eq!(
        status(&cs[0].admit(&a.id, &other.public).unwrap_err()),
        409,
        "a member's key can't be swapped"
    );
}

/// LS19: the relay holds only ciphertext. Anything that isn't a sealed frame from the sender to
/// the mailbox it's left in is refused, and nothing of it is kept.
#[test]
fn the_relay_refuses_anything_that_isnt_a_sealed_frame() {
    let (_d, relay) = relay_with(|_| {});
    let (a, b, c) = (dev(), dev(), dev());
    let cs = workspace(&relay.url(), &[&a, &b, &c]);
    let good = a.seal_for(&b, b"ok");
    let mut w: serde_json::Value = serde_json::from_slice(&good).unwrap();
    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "plain text",
            b"my prompt: refactor the billing module".to_vec(),
        ),
        ("plain JSON", br#"{"prompt":"secret"}"#.to_vec()),
    ];
    let mut extra = w.clone();
    extra["note"] = serde_json::json!("readable text");
    cases.push(("an extra field", serde_json::to_vec(&extra).unwrap()));
    let mut short = w.clone();
    short["body"] = serde_json::json!("aGVsbG8=");
    cases.push((
        "a body too short to be sealed",
        serde_json::to_vec(&short).unwrap(),
    ));
    let mut not_b64 = w.clone();
    not_b64["body"] = serde_json::json!("this is not base64 but readable words!!");
    cases.push(("a readable body", serde_json::to_vec(&not_b64).unwrap()));
    // A frame that claims another sender, or another receiver.
    let from_c = c.seal_for(&b, b"x");
    cases.push(("another sender's frame", from_c));
    w["to"] = serde_json::json!(c.id);
    cases.push((
        "a frame for another mailbox",
        serde_json::to_vec(&w).unwrap(),
    ));
    for (what, body) in cases {
        let e = cs[0].leave(&b.id, &body, None).unwrap_err();
        assert_eq!(status(&e), 400, "{what}: {e}");
    }
    assert_eq!(cs[0].usage().unwrap().bytes, 0, "nothing refused was kept");
    cs[0].leave(&b.id, &good, None).unwrap();
}

/// LS19: a cap per workspace, per frame, per mailbox and per bundle part.
#[test]
fn quotas_cap_each_workspace_frame_mailbox_and_bundle() {
    let (_d, relay) = relay_with(|c| {
        c.workspace_bytes = 4_000;
        c.frame_bytes = 1_500;
        c.bundle_bytes = 2_500;
        c.mailbox_frames = 3;
    });
    let (a, b, c) = (dev(), dev(), dev());
    let cs = workspace(&relay.url(), &[&a, &b, &c]);
    let about = cs[0].about().unwrap();
    assert_eq!(about.limits.workspace_bytes, 4_000);

    // A frame over the frame cap.
    let big = a.seal_for(&b, &[7u8; 1_200]);
    assert!(big.len() > 1_500);
    assert_eq!(status(&cs[0].leave(&b.id, &big, None).unwrap_err()), 413);
    // The mailbox holds three frames, then refuses.
    let small = || a.seal_for(&b, b"tick");
    for _ in 0..3 {
        cs[0].leave(&b.id, &small(), None).unwrap();
    }
    let e = cs[0].leave(&b.id, &small(), None).unwrap_err();
    assert_eq!(status(&e), 507, "{e}");
    assert!(e.contains("mailbox"));
    // Other mailboxes still work, until the workspace's cap.
    let mid = || a.seal_for(&c, &[1u8; 700]);
    let mut left = 0;
    let e = loop {
        match cs[0].leave(&c.id, &mid(), None) {
            Ok(()) => left += 1,
            Err(e) => break e,
        }
    };
    assert!(left >= 1);
    assert_eq!(status(&e), 507, "{e}");
    assert!(e.contains("size cap"));
    let u = cs[0].usage().unwrap();
    assert!(u.bytes <= u.cap, "{u:?}");
    // Taking frees room.
    cs[2].take_all().unwrap();
    cs[0].leave(&c.id, &mid(), None).unwrap();
    cs[2].take_all().unwrap();
    cs[1].take_all().unwrap();

    // A bundle part over its cap; bundles count against the workspace's cap too.
    let part = a.seal_for(&b, &[2u8; 1_000]);
    cs[0].put_bundle(&b.id, "main.0", &part).unwrap();
    let huge = a.seal_for(&b, &[2u8; 2_000]);
    assert_eq!(
        status(&cs[0].put_bundle(&b.id, "main.1", &huge).unwrap_err()),
        413
    );
    // Replacing a bundle doesn't count the old one twice.
    for _ in 0..5 {
        cs[0].put_bundle(&b.id, "main.0", &part).unwrap();
    }
    assert_eq!(cs[0].usage().unwrap().bundles, 1);
    let e = loop {
        match cs[0].put_bundle(&b.id, &format!("x{}", rand_name()), &part) {
            Ok(()) => {}
            Err(e) => break e,
        }
    };
    assert_eq!(status(&e), 507, "{e}");
}

fn rand_name() -> String {
    let mut b = [0u8; 6];
    getrandom::fill(&mut b).unwrap();
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn requests_are_rate_limited_per_address() {
    let (_d, relay) = relay_with(|c| c.requests_per_minute = 6);
    let a = dev();
    let ca = a.client(&relay.url());
    let mut refused = None;
    for _ in 0..10 {
        if let Err(e) = ca.about() {
            refused = Some(e);
            break;
        }
    }
    assert_eq!(status(&refused.expect("the rate held")), 429);
}

#[test]
fn new_workspaces_are_limited_and_can_need_an_invite() {
    let (_d, relay) = relay_with(|c| {
        c.invite = Some("join-me".to_owned());
        c.creates_per_hour = 2;
    });
    let a = dev();
    let ca = a.client(&relay.url());
    assert!(ca.about().unwrap().invite);
    assert_eq!(status(&ca.create(None).unwrap_err()), 403);
    assert_eq!(status(&ca.create(Some("wrong")).unwrap_err()), 403);
    ca.create(Some("join-me")).unwrap();
    ca.create(Some("join-me")).unwrap();
    assert_eq!(status(&ca.create(Some("join-me")).unwrap_err()), 429);
}

/// LS19: what the relay sees, stated plainly, for Settings to show.
#[test]
fn the_relay_states_what_it_sees_and_keeps() {
    let (_d, hosted) = relay_with(|_| {});
    let (_e, home) = relay_with(|c| c.hosted = false);
    let a = dev();
    let h = a.client(&hosted.url()).about().unwrap();
    assert_eq!(h.kind, "hosted");
    assert!(h.sees.iter().any(
        |s| s.contains("which device leaves something for which, when")
            || s.contains("Which device leaves something for which, when")
    ));
    assert!(h.never_sees.iter().any(|s| s.contains("private key")));
    assert_eq!(h.push_key, hosted.push_key());
    assert_eq!(a.client(&home.url()).about().unwrap().kind, "home");
}

#[test]
fn a_push_says_only_a_kind_and_a_count_encrypted_for_the_phone() {
    let push = FakePush::start();
    let (_d, relay) = relay_with(|c| c.push_subject = "mailto:ops@example.invalid".to_owned());
    let (desk, phone) = (dev(), dev());
    let cs = workspace(&relay.url(), &[&desk, &phone]);
    let browser = Browser::new();
    let endpoint = format!("http://{}/push/abc123", push.addr);
    cs[1].subscribe(&browser.subscription(&endpoint)).unwrap();

    // A frame with no notify sends no push.
    cs[0]
        .leave(&phone.id, &desk.seal_for(&phone, b"state"), None)
        .unwrap();
    // Two approvals.
    let approval = br#"{"approve":"merge PR 42 into main","nonce":"n1"}"#;
    cs[0]
        .leave(
            &phone.id,
            &desk.seal_for(&phone, approval),
            Some("approval"),
        )
        .unwrap();
    cs[0]
        .leave(
            &phone.id,
            &desk.seal_for(&phone, approval),
            Some("approval"),
        )
        .unwrap();
    let got = push.wait_for(2);
    assert_eq!(got.len(), 2, "{got:?}");
    for (i, p) in got.iter().enumerate() {
        assert_eq!(p.path, "/push/abc123");
        assert_eq!(p.header("Content-Encoding"), Some("aes128gcm"));
        assert!(p.header("TTL").is_some());
        // The VAPID token is the relay's, for this push service, signed.
        let k = sy_relay::push::verify_vapid(
            p.header("Authorization").unwrap(),
            &format!("http://{}", push.addr),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        )
        .unwrap();
        assert_eq!(k, relay.push_key());
        // The push service sees only ciphertext; the phone reads a kind and a count.
        assert!(!String::from_utf8_lossy(&p.body).contains("approval"));
        let note: PushNote = serde_json::from_slice(&browser.read(p)).unwrap();
        assert_eq!(
            note,
            PushNote {
                v: 1,
                kind: "approval".to_owned(),
                count: i as u64 + 1
            }
        );
    }
    // Any other word is refused.
    let e = cs[0]
        .leave(&phone.id, &desk.seal_for(&phone, b"x"), Some("merge-pr-42"))
        .unwrap_err();
    assert_eq!(status(&e), 400);

    // A push service that says the subscription is gone: the relay forgets it.
    push.status.store(410, std::sync::atomic::Ordering::Relaxed);
    cs[0]
        .leave(&phone.id, &desk.seal_for(&phone, b"x"), Some("session"))
        .unwrap();
    push.wait_for(3);
    std::thread::sleep(Duration::from_millis(200));
    assert!(!cs[1].unsubscribe().unwrap(), "already forgotten");
}

#[test]
fn a_push_address_must_be_a_known_push_service() {
    let (_d, relay) = relay_with(|c| {
        c.push_insecure = false;
        c.push_hosts = sy_relay::push::PUSH_HOSTS
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
    });
    let (desk, phone) = (dev(), dev());
    let cs = workspace(&relay.url(), &[&desk, &phone]);
    let b = Browser::new();
    for bad in [
        "http://127.0.0.1:9/push",
        "https://169.254.169.254/latest",
        "https://relay.internal/x",
    ] {
        assert_eq!(
            status(&cs[1].subscribe(&b.subscription(bad)).unwrap_err()),
            400,
            "{bad}"
        );
    }
    cs[1]
        .subscribe(&b.subscription("https://fcm.googleapis.com/fcm/send/abc"))
        .unwrap();
}

/// D257: sealed git bundles, in parts, for a device that's never online with the sender. Off with
/// a git remote.
#[test]
fn git_bundles_travel_sealed_in_parts_and_turn_off_with_a_git_remote() {
    let (_d, relay) = relay_with(|c| c.workspace_bytes = 64 * 1024 * 1024);
    let (a, b) = (dev(), dev());
    let cs = workspace(&relay.url(), &[&a, &b]);
    // A bundle larger than one part: 9 MB of varied bytes.
    let mut bundle = Vec::with_capacity(9 * 1024 * 1024);
    let mut x: u32 = 1;
    while bundle.len() < 9 * 1024 * 1024 {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        bundle.extend_from_slice(&x.to_le_bytes());
    }
    let parts = cs[0]
        .send_bundle(&a.link_key(), &b.id, &b.link_public(), "main", &bundle)
        .unwrap();
    assert_eq!(parts, 3);
    assert_eq!(cs[1].bundles().unwrap().len(), 3);
    let got = cs[1]
        .fetch_bundle(&b.link_key(), &a.id, &a.link_public(), "main")
        .unwrap()
        .unwrap();
    assert_eq!(got, bundle);
    assert!(
        cs[1].bundles().unwrap().is_empty(),
        "taken parts are deleted"
    );
    assert!(
        cs[1]
            .fetch_bundle(&b.link_key(), &a.id, &a.link_public(), "main")
            .unwrap()
            .is_none()
    );

    // A part swapped in from another bundle is caught.
    cs[0]
        .send_bundle(
            &a.link_key(),
            &b.id,
            &b.link_public(),
            "one",
            &[1u8; 5_000_000],
        )
        .unwrap();
    cs[0]
        .send_bundle(
            &a.link_key(),
            &b.id,
            &b.link_public(),
            "two",
            &[2u8; 5_000_000],
        )
        .unwrap();
    let swapped = cs[1].get_bundle(&a.id, "two.1").unwrap();
    cs[0].drop_bundle(&b.id, "one.1").ok();
    // Only the sender can put parts; it re-sends "two.1" under "one.1" (a relay could too).
    cs[0].put_bundle(&b.id, "one.1", &swapped).unwrap();
    assert!(
        cs[1]
            .fetch_bundle(&b.link_key(), &a.id, &a.link_public(), "one")
            .is_err()
    );

    // With a git remote the workspace turns bundles off: held ones go, new ones are refused.
    let u = cs[0].set_bundles(false).unwrap();
    assert!(!u.bundles_on);
    assert_eq!(u.bundles, 0);
    let e = cs[0]
        .send_bundle(&a.link_key(), &b.id, &b.link_public(), "main", b"x")
        .unwrap_err();
    assert_eq!(status(&e), 403);
    // A relay can turn them off for everyone.
    let (_e, none) = relay_with(|c| c.bundles = false);
    let cs = workspace(&none.url(), &[&a, &b]);
    assert!(!cs[0].about().unwrap().bundles);
    assert_eq!(
        status(
            &cs[0]
                .put_bundle(&b.id, "x", &a.seal_for(&b, b"x"))
                .unwrap_err()
        ),
        403
    );
}

/// The relay fills the hub's mailbox seam: two hubs sync a claim through it.
#[test]
fn two_hubs_sync_through_the_relay() {
    let (_d, relay) = relay_with(|_| {});
    let (a, b) = (dev(), dev());
    for (x, y) in [(&a, &b), (&b, &a)] {
        let (key, public) = sy_hub::lease::device_key(&x.store).unwrap();
        sy_hub::lease::trust(&y.store, &x.id, &key, &public).unwrap();
    }
    let cs = workspace(&relay.url(), &[&a, &b]);
    let mut cs = cs.into_iter();
    let ta = transport_for(&a, cs.next().unwrap());
    let tb = transport_for(&b, cs.next().unwrap());

    let repo = tempfile::tempdir().unwrap();
    common::git(repo.path(), &["init", "-q"]);
    std::fs::write(repo.path().join("a.txt"), "a\n").unwrap();
    common::git(repo.path(), &["add", "."]);
    common::git(repo.path(), &["commit", "-q", "-m", "seed"]);
    let s = registry::begin(
        &a.store,
        &Begin {
            id: Some("on-a".to_owned()),
            dir: repo.path().to_path_buf(),
            surface: "test".to_owned(),
            agent: "t".to_owned(),
            ..Begin::default()
        },
    )
    .unwrap()
    .id;
    registry::claim(&a.store, &s, "paths", &["a.txt".to_owned()]).unwrap();
    let r = ta.sync().unwrap();
    assert_eq!(r.sent, vec![(b.id.clone(), Some(Route::Relay))], "{r:?}");
    let got = tb.sync().unwrap();
    assert!(
        got.received
            .iter()
            .any(|g| g.device == a.id && g.route == Route::Relay),
        "{got:?}"
    );
    let view = transport::view(&b.store, &a.id, 0, 100).unwrap();
    assert!(
        view.iter()
            .any(|e| e.kind == "claim" && e.session.as_deref() == Some(&s))
    );
    assert_eq!(ta.status().unwrap().relay, Some(RelayKind::Hosted));
}

fn by_any(_: &[String]) -> Option<String> {
    Some(SENDABLE.to_owned())
}

pub fn transport_for(d: &common::Dev, c: sy_relay::client::Client) -> Transport {
    Transport::new(
        &d.store,
        Box::new(ByRemotes::new(by_any)),
        Box::new(InterimKey::load(&d.store).unwrap()),
    )
    .unwrap()
    .link(Box::new(RelayLink::new(
        &d.id,
        RelayKind::Hosted,
        Box::new(c),
    )))
}
