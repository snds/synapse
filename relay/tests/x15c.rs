//! Exit test X15c (security review LS12, LS19): nothing on plan 18 §6.5's "never sent in the
//! clear" list crosses the relay unencrypted.
//!
//! Two desktops and a phone use a relay on loopback. A capture sits in front of the relay and
//! another in front of the push service, and each keeps every byte that crosses, both ways. Canaries
//! are planted in each kind of content on the list that reaches the relay today:
//!
//! - **device keys:** each device's private key, as the hub keeps it;
//! - **file contents and diffs:** a git bundle of a repository whose file and commit carry one;
//! - **prompts and transcripts:** a session's id, its claim and its lease, through the real
//!   transport, and a transcript frame;
//! - **approval payloads:** an approval sent to the phone with a push.
//!
//! Then no capture, and nothing the relay keeps on disk, holds any canary in any encoding, while
//! each device still opens what was meant for it. Pairing secrets (L5.13), recovery kits (L5.15),
//! and persona credentials and LiteLLM keys (never synced) don't cross a relay yet; anything that
//! later does must be added here.

mod common;

use std::path::Path;

use base64::Engine;
use common::{Browser, Capture, Dev, FakePush, dev, git, relay_with};
use sy_hub::lease::{self, LeaseMode, LeaseTarget};
use sy_hub::links::{RelayKind, RelayLink};
use sy_hub::registry::{self, Begin};
use sy_hub::seal;
use sy_hub::stream::{ByRemotes, InterimKey, SENDABLE};
use sy_hub::transport::{self, Route, Transport};
use sy_relay::client::Client;
use sy_relay::proto::PushNote;

const CANARY: &str = "canary-x15c-9d41-never-in-the-clear";

fn by_any(_: &[String]) -> Option<String> {
    Some(SENDABLE.to_owned())
}

fn transport_for(d: &Dev, c: Client) -> Transport {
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

/// Every way `needle` could show in `hay`: as is, in hex, and in base64 (standard and URL-safe)
/// at each of the three byte alignments.
fn leaks(hay: &[u8], needle: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(hay);
    let mut forms = vec![
        ("plain", String::from_utf8_lossy(needle).into_owned()),
        ("hex", needle.iter().map(|b| format!("{b:02x}")).collect()),
    ];
    for (name, eng) in [
        ("base64", base64::engine::general_purpose::STANDARD),
        (
            "base64url",
            base64::engine::general_purpose::URL_SAFE_NO_PAD,
        ),
    ] {
        for k in 0..3 {
            let mut padded = vec![0u8; k];
            padded.extend_from_slice(needle);
            let enc = eng.encode(&padded);
            let start = if k == 0 { 0 } else { 4 };
            let core = enc[start..enc.len() - 4].to_owned();
            forms.push((name, core));
        }
    }
    forms
        .into_iter()
        .find(|(_, f)| f.len() >= 8 && text.contains(f.as_str()))
        .map(|(how, _)| how.to_owned())
}

fn repo_with_canary(dir: &Path) -> Vec<u8> {
    git(dir, &["init", "-q"]);
    std::fs::write(dir.join("notes.md"), format!("first draft {CANARY}\n")).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "seed"]);
    // A diff whose lines carry the canary too.
    std::fs::write(
        dir.join("notes.md"),
        format!("second draft {CANARY}-diff\n"),
    )
    .unwrap();
    git(
        dir,
        &["commit", "-q", "-am", &format!("edit {CANARY}-message")],
    );
    let out = dir.join("all.bundle");
    // Uncompressed, so the file and the diff are readable in the bundle itself.
    git(
        dir,
        &[
            "-c",
            "pack.compression=0",
            "-c",
            "core.compression=0",
            "bundle",
            "create",
            "-q",
            out.to_str().unwrap(),
            "--all",
        ],
    );
    std::fs::read(out).unwrap()
}

#[test]
fn x15c_nothing_never_in_the_clear_crosses_the_relay_unencrypted() {
    let fake_push = FakePush::start();
    let push_cap = Capture::front(fake_push.addr);
    let (data, relay) = relay_with(|_| {});
    let cap = Capture::front(relay.address());
    let url = cap.url();
    let (a, b, phone) = (dev(), dev(), dev());
    for x in [&a, &b, &phone] {
        for y in [&a, &b, &phone] {
            if x.id != y.id {
                let (key, public) = lease::device_key(&x.store).unwrap();
                lease::trust(&y.store, &x.id, &key, &public).unwrap();
            }
        }
    }
    let cs = common::workspace(&url, &[&a, &b, &phone]);
    let mut it = cs.into_iter();
    let (ca, cb, cp) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());

    // The phone subscribes to push, through the capture in front of the push service.
    let browser = Browser::new();
    cp.subscribe(&browser.subscription(&format!("http://{}/push/phone", push_cap.addr)))
        .unwrap();

    // Prompts and transcripts: a session named for the canary, its claim and its lease, carried by
    // the real transport.
    let work = tempfile::tempdir().unwrap();
    let named = work.path().join(CANARY);
    std::fs::create_dir_all(&named).unwrap();
    git(&named, &["init", "-q"]);
    std::fs::write(named.join("a.txt"), "a\n").unwrap();
    git(&named, &["add", "."]);
    git(&named, &["commit", "-q", "-m", "seed"]);
    let session_id = format!("{CANARY}-session");
    let s = registry::begin(
        &a.store,
        &Begin {
            id: Some(session_id.clone()),
            dir: named.clone(),
            surface: "test".to_owned(),
            agent: "t".to_owned(),
            ..Begin::default()
        },
    )
    .unwrap()
    .id;
    registry::claim(&a.store, &s, "paths", &[format!("{CANARY}.md")]).unwrap();
    lease::grant(
        &a.store,
        &s,
        &LeaseTarget::item("skill", &format!("03-skills/{CANARY}/SKILL.md")),
        LeaseMode::Exclusive,
        300,
    )
    .unwrap();
    let ta = transport_for(&a, ca);
    let r = ta.sync().unwrap();
    assert!(
        r.sent.iter().all(|(_, route)| *route == Some(Route::Relay)),
        "{r:?}"
    );
    let ca = a.client(&url).in_workspace(cb.workspace());

    // A transcript, sealed like any frame.
    let transcript = format!("user: {CANARY}-prompt\nassistant: {CANARY}-answer");
    ca.leave(&b.id, &a.seal_for(&b, transcript.as_bytes()), None)
        .unwrap();
    // An approval for the phone, with a push.
    let approval = format!(r#"{{"approve":"{CANARY}-approval","nonce":"n1","deadline":300}}"#);
    ca.leave(
        &phone.id,
        &a.seal_for(&phone, approval.as_bytes()),
        Some("approval"),
    )
    .unwrap();
    // File contents and diffs: a git bundle, sealed in parts.
    let repo = tempfile::tempdir().unwrap();
    let bundle = repo_with_canary(repo.path());
    ca.send_bundle(&a.link_key(), &b.id, &b.link_public(), "main", &bundle)
        .unwrap();

    // The receivers get it all, and only they can open it.
    let tb = transport_for(&b, cb);
    let got = tb.sync().unwrap();
    assert!(
        got.received
            .iter()
            .any(|g| g.device == a.id && g.route == Route::Relay),
        "{got:?}"
    );
    let view = transport::view(&b.store, &a.id, 0, 100).unwrap();
    assert!(view.iter().any(|e| e.session.as_deref() == Some(&s)));
    let cb = b.client(&url).in_workspace(ca.workspace());
    let fetched = cb
        .fetch_bundle(&b.link_key(), &a.id, &a.link_public(), "main")
        .unwrap()
        .unwrap();
    assert_eq!(fetched, bundle);
    let frames = cp.take_all().unwrap();
    // The phone has the hubs' transport frames and A's approval.
    assert!(frames.iter().any(|f| {
        seal::peek(f).is_some_and(|(from, _)| from == a.id)
            && phone.open(&a, f) == approval.as_bytes()
    }));
    let pushes = fake_push.wait_for(1);
    assert_eq!(pushes.len(), 1);
    let note: PushNote = serde_json::from_slice(&browser.read(&pushes[0])).unwrap();
    assert_eq!(
        note,
        PushNote {
            v: 1,
            kind: "approval".to_owned(),
            count: 1
        }
    );

    // The scan finds what it looks for: in the clear, in hex and in base64 at any alignment.
    let b64 = base64::engine::general_purpose::STANDARD;
    for plain in [
        format!("first draft {CANARY}"),
        format!("second draft {CANARY}-diff"),
    ] {
        assert!(leaks(&bundle, plain.as_bytes()).is_some(), "{plain}");
    }
    for k in 0..3 {
        let mut shifted = vec![b'x'; k];
        shifted.extend_from_slice(transcript.as_bytes());
        assert!(leaks(b64.encode(&shifted).as_bytes(), transcript.as_bytes()).is_some());
    }

    // Now the captures, and what the relay keeps on disk.
    drop(relay);
    let relay_traffic = cap.seen();
    let push_traffic = push_cap.seen();
    assert!(
        relay_traffic.len() > bundle.len(),
        "the capture saw the traffic"
    );
    assert!(
        String::from_utf8_lossy(&relay_traffic).contains("\"eph\""),
        "sealed frames crossed it"
    );
    assert!(!push_traffic.is_empty());
    let mut at_rest = Vec::new();
    for f in std::fs::read_dir(data.path()).unwrap() {
        at_rest.extend(std::fs::read(f.unwrap().path()).unwrap());
    }
    let canaries: Vec<(&str, Vec<u8>)> = vec![
        ("the canary", CANARY.as_bytes().to_vec()),
        ("the session id", session_id.as_bytes().to_vec()),
        ("a field name of the frame", b"\"leases\"".to_vec()),
        ("the transcript", transcript.as_bytes().to_vec()),
        ("the approval", approval.as_bytes().to_vec()),
        ("the bundle's header", b"# v2 git bundle".to_vec()),
        ("a device's private key", a.secret_hex().into_bytes()),
        ("a device's private key", b.secret_hex().into_bytes()),
        ("a device's private key", phone.secret_hex().into_bytes()),
    ];
    let raw_keys: Vec<Vec<u8>> = [&a, &b, &phone]
        .iter()
        .map(|d| {
            let h = d.secret_hex();
            (0..h.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
                .collect()
        })
        .collect();
    for (place, bytes) in [
        ("relay traffic", &relay_traffic),
        ("push traffic", &push_traffic),
        ("the relay's disk", &at_rest),
    ] {
        for (what, needle) in &canaries {
            assert_eq!(leaks(bytes, needle), None, "{what} is readable in {place}");
        }
        for k in &raw_keys {
            assert!(
                !bytes.windows(k.len()).any(|w| w == k.as_slice()),
                "a raw private key is in {place}"
            );
            assert_eq!(leaks(bytes, k), None, "a private key is in {place}");
        }
    }
    // The push service sees no kind word or count either: only the phone does.
    assert_eq!(leaks(&push_traffic, b"approval"), None);
    // What the relay can read is only who talks to whom: device ids in frame headers and paths.
    assert!(String::from_utf8_lossy(&relay_traffic).contains(&a.id));
}
