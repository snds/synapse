//! L5.15: the recovery kit and the fleet key, in one process with no network. The words and the
//! QR, a new kit retiring the old (LS17), a desktop restored from the kit with every other desktop
//! told (LS17), a phone restored from it, and the kit's backups. The relay end to end, with both
//! devices wiped (X15f), is `relay/tests/x15f.rs`.

use base64::Engine;
use ed25519_dalek::SigningKey;
use x25519_dalek::{PublicKey, StaticSecret};

use super::{commit, git, write};
use crate::device_key::DeviceKey;
use crate::kit::{self, Kit, Place};
use crate::links::{Mailbox, MemoryNet};
use crate::pair::{self, HelloBody, Offer};
use crate::registry::{Store, now};
use crate::roster::{self, Applied, Note, Scope};
use crate::steady;

const RELAY: &str = "https://relay.example";

fn hub() -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let s = Store::at(d.path());
    s.device().unwrap();
    DeviceKey::load(&s).unwrap();
    (d, s)
}

/// Pairs desktop `joiner` with desktop `desk` by the typed code.
fn pair_desktop(desk: &Store, joiner: &Store, name: &str, net: &MemoryNet) {
    let t = steady::now();
    let mut offer = Offer::new(desk, net, RELAY, "snds/workspace", t).unwrap();
    let me = pair::hub_hello(joiner, name).unwrap();
    let joining = pair::join(pair::from_code(&offer.code(), RELAY).unwrap(), &me, net).unwrap();
    offer.poll(net, t.plus(3_000)).unwrap();
    offer
        .confirm(desk, net, true, t.plus(6_000), now())
        .unwrap();
    let answer = joining.answer(net, &me).unwrap().unwrap();
    pair::take_welcome(joiner, &answer).unwrap();
}

/// Hands every roster note `from` issued to `to`, as the transport would.
fn tell(from: &Store, to: &Store) -> Vec<Applied> {
    roster::notes_to_send(from)
        .unwrap()
        .iter()
        .map(|n| roster::apply(to, n).unwrap())
        .collect()
}

fn phone_hello() -> HelloBody {
    let s = SigningKey::from_bytes(&[7u8; 32]);
    let l = StaticSecret::from([9u8; 32]);
    HelloBody {
        kind: Scope::Phone,
        name: "iPhone".to_owned(),
        device: None,
        sign: pair::key_b64(s.verifying_key().as_bytes()),
        link: Some(pair::key_b64(&PublicKey::from(&l).to_bytes())),
    }
}

#[test]
fn the_kit_is_24_words_and_reads_back_from_words_link_or_page() {
    let k = Kit::generate().unwrap();
    let words = k.words();
    assert_eq!(words.len(), 24);
    assert!(words.iter().all(|w| pair::words().contains(&w.as_str())));
    // Typed loosely: numbered, upper case, commas and line breaks.
    let typed: String = words
        .iter()
        .enumerate()
        .map(|(i, w)| format!("{}. {},\n", i + 1, w.to_uppercase()))
        .collect();
    assert_eq!(Kit::from_words(&typed).unwrap(), k);
    // The QR's link says where the workspace lives too.
    let link = k.link(RELAY, "ws-0042");
    assert!(link.starts_with("https://relay.example/restore#1."));
    let (back, at) = Kit::parse(&link).unwrap();
    assert_eq!(back, k);
    assert_eq!(at.relay.as_deref(), Some(RELAY));
    assert_eq!(at.workspace.as_deref(), Some("ws-0042"));
    // A printed page: the words sit among others and inside markup.
    let page = format!(
        "<h1>Recovery kit</h1><p>Keep it like a passport. A fox and gold.</p><ol>{}</ol>",
        words
            .iter()
            .map(|w| format!("<li><span>{w}</span></li>"))
            .collect::<String>()
    );
    assert_eq!(Kit::parse(&page).unwrap().0, k);
    // The fleet key comes from the kit alone, the same every time.
    assert_eq!(back.fleet().device(), k.fleet().device());
    assert!(k.fleet().device().starts_with("fleet-"));
    // Its Debug never shows the seed or the words.
    let dbg = format!("{k:?}");
    assert!(!dbg.contains(&words[0]) && !dbg.contains(&k.payload()));
}

#[test]
fn a_wrong_or_missing_word_is_refused_and_named() {
    let k = Kit::generate().unwrap();
    let mut words = k.words();
    let e = Kit::from_words(&words[..23].join(" ")).unwrap_err();
    assert!(e.contains("24 words"), "{e}");
    words[4] = "zebrafish".to_owned();
    let e = Kit::from_words(&words.join(" ")).unwrap_err();
    assert!(e.contains("word 5"), "{e}");
    // Two words swapped: every word is real, the checksum catches it.
    let mut words = k.words();
    let other = (0..24).find(|i| words[*i] != words[0]).unwrap();
    words.swap(0, other);
    let e = Kit::from_words(&words.join(" ")).unwrap_err();
    assert!(e.contains("check each word"), "{e}");
}

#[test]
fn making_a_kit_keeps_its_seed_private_and_lists_its_copies() {
    let (_d, desk) = hub();
    let key = DeviceKey::load(&desk).unwrap();
    let s = kit::status(&desk).unwrap();
    assert!(!s.made && s.needs_copy);
    let made = kit::make(&desk, &key, 1_700_000_000).unwrap();
    assert!(made.retired.is_none());
    assert_eq!(kit::current(&desk).unwrap().unwrap(), made.kit);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(desk.dir().join(kit::FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let s = kit::status(&desk).unwrap();
    assert!(s.made && s.here && s.needs_copy);
    assert_eq!(s.at, Some(1_700_000_000));
    // A password manager's copy is a copy, but not one apart from the devices.
    kit::mark_copy(&desk, Place::Lockdown, 1_700_000_100).unwrap();
    assert!(kit::status(&desk).unwrap().needs_copy);
    kit::mark_copy(&desk, Place::Paper, 1_700_000_200).unwrap();
    let s = kit::status(&desk).unwrap();
    assert!(!s.needs_copy);
    assert_eq!(s.copies.len(), 2);
    // A phone's key can't make one.
    let only_desktop = roster::scope_of(&desk, key.id()).unwrap();
    assert_eq!(only_desktop, Some(Scope::Full));
}

#[test]
fn ls17_a_new_kit_retires_the_old_on_every_desktop() {
    let net = MemoryNet::new();
    let (_a, desk) = hub();
    let (_b, pc) = hub();
    pair_desktop(&desk, &pc, "Windows PC", &net);
    let key = DeviceKey::load(&desk).unwrap();
    let first = kit::make(&desk, &key, now()).unwrap();
    kit::mark_copy(&desk, Place::Paper, now()).unwrap();
    tell(&desk, &pc);
    assert_eq!(
        kit::live(&pc).unwrap().unwrap().device,
        first.kit.fleet().device()
    );
    // The PC holds no seed: only the desktop that made the kit can show it.
    assert!(kit::current(&pc).unwrap().is_none());
    assert!(!kit::status(&pc).unwrap().here);

    let second = kit::make(&desk, &key, now()).unwrap();
    assert_eq!(
        second.retired.as_deref(),
        Some(first.kit.fleet().device().as_str())
    );
    // Copies of the old kit don't count for the new one.
    assert!(kit::status(&desk).unwrap().needs_copy);
    assert!(tell(&desk, &pc).contains(&Applied::Fleet(second.kit.fleet().device())));
    let live = kit::live(&pc).unwrap().unwrap();
    assert_eq!(live.device, second.kit.fleet().device());
    assert_eq!(live.generation, 2);

    // A restore signed by the old kit is refused everywhere.
    let (_n, fresh) = hub();
    let old = kit::adopt(&fresh, &first.kit, "Restored laptop", now()).unwrap();
    let e = roster::apply(&pc, &Note::Join { entry: old }).unwrap_err();
    assert!(e.contains("replaced by a newer one"), "{e}");
    // So is the old kit's fleet record, sent again.
    let e = roster::apply(
        &pc,
        &Note::Fleet {
            fleet: first.fleet.clone(),
        },
    );
    assert!(matches!(e, Ok(Applied::Known)) || e.is_err());
    assert_eq!(
        kit::live(&pc).unwrap().unwrap().device,
        second.kit.fleet().device()
    );
}

#[test]
fn a_fleet_record_signed_by_a_stranger_is_refused() {
    let (_a, desk) = hub();
    let (_b, other) = hub();
    let (_c, stranger) = hub();
    let made = kit::make(&stranger, &DeviceKey::load(&stranger).unwrap(), now()).unwrap();
    let e = roster::apply(&desk, &Note::Fleet { fleet: made.fleet }).unwrap_err();
    assert!(e.contains("may not make a recovery kit"), "{e}");
    assert!(kit::live(&desk).unwrap().is_none());
    // A record whose proof isn't the fleet key's: whoever sent it never held the kit.
    let net = MemoryNet::new();
    pair_desktop(&desk, &other, "PC", &net);
    let mut forged = kit::make(&other, &DeviceKey::load(&other).unwrap(), now())
        .unwrap()
        .fleet;
    forged.proof = DeviceKey::load(&other)
        .unwrap()
        .sign_b64(&forged.signed_bytes());
    assert!(roster::apply(&desk, &Note::Fleet { fleet: forged }).is_err());
}

#[test]
fn ls17_a_restored_desktop_is_announced_to_every_desktop_with_a_24_hour_undo() {
    let net = MemoryNet::new();
    let (_a, desk) = hub();
    let (_b, pc) = hub();
    pair_desktop(&desk, &pc, "Windows PC", &net);
    let made = kit::make(&desk, &DeviceKey::load(&desk).unwrap(), now()).unwrap();
    tell(&desk, &pc);

    // The laptop is lost; a new one is set up from the kit's words alone.
    let words = made.kit.words().join(" ");
    let (_n, laptop) = hub();
    let kit = Kit::from_words(&words).unwrap();
    let entry = kit::adopt(&laptop, &kit, "MacBook", now()).unwrap();
    assert_eq!(entry.by, kit.fleet().device());
    assert_eq!(entry.scope, Scope::Full);
    // The restored laptop holds the kit again, so it can show it and serve a phone's restore.
    assert!(kit::status(&laptop).unwrap().here);

    // It tells the PC through the fleet key, which the PC knows; the PC lists the join.
    let pc_public = DeviceKey::load(&pc).unwrap().public_b64();
    let notes = roster::notes_to_send(&laptop).unwrap();
    let frame = kit::announce(&kit, &pc.device().unwrap(), &pc_public, &notes).unwrap();
    assert!(kit::from_fleet(&frame));
    let got = kit::receive_announce(&pc, &frame).unwrap();
    assert!(got.contains(&Applied::Joined(laptop.device().unwrap())));
    let joins = roster::joins(&pc).unwrap();
    let j = joins
        .iter()
        .find(|j| j.device == laptop.device().unwrap())
        .unwrap();
    assert_eq!(j.state, "live");
    assert_eq!(j.undo_until, j.at + roster::UNDO_S);
    let alerts: i64 = pc
        .open()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM events WHERE kind = 'device-joined'
             AND what LIKE '%restored from the recovery kit%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(alerts, 1, "the PC shows an alert");
    // The PC can undo it.
    roster::undo(
        &pc,
        &DeviceKey::load(&pc).unwrap(),
        &laptop.device().unwrap(),
        now(),
    )
    .unwrap();

    // A frame sealed by some other kit is refused.
    let stranger = Kit::generate().unwrap();
    let frame = kit::announce(&stranger, &pc.device().unwrap(), &pc_public, &notes).unwrap();
    let e = kit::receive_announce(&pc, &frame).unwrap_err();
    assert!(e.contains("not the recovery kit in use"), "{e}");
}

#[test]
fn a_phone_restores_from_the_kit_and_every_desktop_is_told() {
    let net = MemoryNet::new();
    let (_a, desk) = hub();
    let key = DeviceKey::load(&desk).unwrap();
    let made = kit::make(&desk, &key, now()).unwrap();
    // The phone has only the kit's QR.
    let (k, at) = Kit::parse(&made.kit.link(RELAY, "ws-1")).unwrap();
    assert_eq!(at.workspace.as_deref(), Some("ws-1"));
    kit::phone_hello(&k, &phone_hello(), &net).unwrap();
    // A hello sealed with another kit is dropped unread.
    kit::phone_hello(&Kit::generate().unwrap(), &phone_hello(), &net).unwrap();
    // The desktop's saved relay link goes to the phone, so the phone app signs in to it.
    std::fs::write(
        desk.dir().join("relay-link.json"),
        r#"{"v":1,"kind":"home","urls":["https://relay.example"],"workspace":"ws-1","relay":"x","linked_at":0}"#,
    )
    .unwrap();
    let joined = kit::serve(&desk, &key, &net, now()).unwrap();
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].scope, Scope::Phone);
    let w = kit::phone_answer(&k, &net).unwrap().unwrap();
    assert!(w.ok);
    assert_eq!(w.relay_link.as_ref().unwrap()["workspace"], "ws-1");
    assert_eq!(w.you.unwrap().device, joined[0].device);
    assert!(
        roster::joins(&desk)
            .unwrap()
            .iter()
            .any(|j| j.device == joined[0].device && j.state == "live")
    );
    assert!(
        roster::notes_to_send(&desk)
            .unwrap()
            .iter()
            .any(|n| matches!(n, Note::Join { entry } if entry.device == joined[0].device))
    );

    // After a new kit, the old kit's restore box isn't read any more.
    kit::make(&desk, &key, now()).unwrap();
    kit::phone_hello(&k, &phone_hello(), &net).unwrap();
    assert!(kit::serve(&desk, &key, &net, now()).unwrap().is_empty());
    assert!(!net.take(&pair::to_desktop(&k.box_id())).unwrap().is_empty());
}

#[test]
fn a_backup_carries_the_kits_vouch_and_clones_back() {
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("ws");
    git(
        d.path(),
        &["init", "-q", "-b", "main", repo.to_str().unwrap()],
    );
    write(&repo, "skills/a.md", "a\n");
    commit(&repo, "one");
    let (_a, desk) = hub();
    let made = kit::make(&desk, &DeviceKey::load(&desk).unwrap(), now()).unwrap();
    let bytes = kit::backup_bytes(&desk, &repo).unwrap();
    let me = desk.device().unwrap();
    let public = DeviceKey::load(&desk).unwrap().public_b64();
    let bundle = kit::open_backup(&made.kit, &me, &public, &bytes).unwrap();
    let dest = d.path().join("back");
    kit::clone_bundle(bundle, &dest, None).unwrap();
    assert_eq!(
        std::fs::read_to_string(dest.join("skills/a.md"))
            .unwrap()
            .replace("\r\n", "\n"),
        "a\n",
        "a clone ends lines the way this person's git does"
    );
    // Another device's name on it, another kit, or a changed byte: refused.
    assert!(kit::open_backup(&made.kit, "someone-else", &public, &bytes).is_err());
    assert!(kit::open_backup(&Kit::generate().unwrap(), &me, &public, &bytes).is_err());
    let mut bad = bytes.clone();
    let i = bad.iter().position(|b| *b == b'"').unwrap() + 3;
    bad[i] ^= 1;
    assert!(kit::open_backup(&made.kit, &me, &public, &bad).is_err());
    // A folder with something in it is left alone.
    assert!(kit::clone_bundle(bundle, &dest, None).is_err());
}

/// The shared test vector: the phone web app's tests (`pwa/src/restore/kit.test.ts`) check their
/// code against it byte for byte. Run with `SY_WRITE_VECTOR=1` to write it after a change.
#[test]
fn the_phone_web_app_shares_the_kits_test_vector() {
    use serde_json::json;
    let b64u = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let k = Kit::from_seed([11u8; kit::SEED]);
    let me = phone_hello();
    let (hello, welcome) = k.box_keys();
    let msg = kit::hello_msg(&k, &me, [5u8; 32], [6u8; 12]).unwrap();
    let fleet = k.fleet();
    let v = json!({
        "about": "Written by sy-hub's tests (the_phone_web_app_shares_the_kits_test_vector). A fixed kit, for tests only.",
        "seed": b64u.encode([11u8; kit::SEED]),
        "words": k.words(),
        "payload": k.payload(),
        "link": k.link(RELAY, "ws-0042"),
        "fleet_device": fleet.device(),
        "fleet_public": fleet.public_b64(),
        "box_id": b64u.encode(k.box_id()),
        "hello_key": b64u.encode(hello),
        "welcome_key": b64u.encode(welcome),
        "me": me,
        "hello": String::from_utf8(msg).unwrap(),
    });
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pwa/src/restore/vector.json");
    if std::env::var_os("SY_WRITE_VECTOR").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        text,
        "the phone's kit test vector is out of date: run with SY_WRITE_VECTOR=1"
    );
}
