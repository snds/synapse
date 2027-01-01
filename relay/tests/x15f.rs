//! X15f (L5.15, LS17): a wiped phone and laptop get the workspace back from the printed recovery
//! kit alone. Offline, through a real relay on loopback: the laptop and phone are set up, the kit
//! is made and "printed", both devices are wiped (their folders deleted), and a new laptop and a
//! new phone come back with nothing but the kit's words and QR. The workspace returns through the
//! relay's sealed bundles, or through its own git remote. A retired kit is refused, and a desktop
//! still around is told of the restore. The real printed-kit check is a device check.

mod common;

use std::path::Path;
use std::process::Command;

use common::{Dev, dev, relay_with};
use sy_hub::device_key::DeviceKey;
use sy_hub::kit::{self, Kit};
use sy_hub::pair::{self, HelloBody, Offer};
use sy_hub::registry::now;
use sy_hub::roster::{self, Applied, Scope};
use sy_hub::steady;
use sy_relay::client::{Client, PairBox};
use sy_relay::recover::{self, Source};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A workspace with two commits; returns its HEAD.
fn workspace_repo(dir: &Path) -> String {
    std::fs::create_dir_all(dir.join("skills")).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("skills/figma-use.md"), "# figma-use\n").unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "first"]);
    std::fs::write(dir.join("AGENTS.md"), "# Agents\n").unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "second"]);
    git(dir, &["rev-parse", "HEAD"])
}

fn phone_hello(seed: u8) -> HelloBody {
    let s = ed25519_dalek::SigningKey::from_bytes(&[seed; 32]);
    let sign = pair::key_b64(s.verifying_key().as_bytes());
    HelloBody {
        kind: Scope::Phone,
        name: "iPhone".to_owned(),
        device: None,
        link: Some(pair::key_b64(&sy_hub::seal::peer_public(&sign).unwrap())),
        sign,
    }
}

/// The laptop as it was: its hub, a relay workspace, a paired phone, the kit made and enrolled,
/// and a backup left for the kit. Returns (relay workspace id, the paper kit, HEAD).
fn set_up(url: &str, laptop: &Dev, repo: &Path) -> (String, String, String) {
    let head = workspace_repo(repo);
    let ws = laptop.client(url).create(None).unwrap();
    let c = laptop.client(url).in_workspace(&ws);
    // A phone, paired the usual way.
    let mb = PairBox::new(url).unwrap();
    let t = steady::now();
    let mut offer = Offer::new(&laptop.store, &mb, url, "snds/workspace", t).unwrap();
    let me = phone_hello(3);
    let joining = pair::join(pair::parse_link(&offer.link()).unwrap(), &me, &mb).unwrap();
    offer.poll(&mb, t).unwrap();
    let phone = offer
        .confirm(&laptop.store, &mb, true, t, now())
        .unwrap()
        .unwrap();
    joining.answer(&mb, &me).unwrap().unwrap();
    c.admit(&phone.device, &phone.sign).unwrap();
    // The kit: made, its fleet key enrolled on the relay, a backup left for it.
    let key = DeviceKey::load(&laptop.store).unwrap();
    let made = kit::make(&laptop.store, &key, now()).unwrap();
    let fk = made.kit.fleet();
    recover::enroll(&c, &fk.device(), &fk.public_b64(), made.retired.as_deref()).unwrap();
    assert!(recover::backup(&c, &laptop.store, repo).unwrap() >= 1);
    // The printed page, as the person keeps it: the QR's link and the 24 words.
    let paper = format!(
        "Recovery kit\nQR: {}\nWords: {}\n",
        made.kit.link(url, &ws),
        made.kit.words().join(" ")
    );
    (ws, paper, head)
}

#[test]
fn x15f_a_wiped_laptop_and_phone_come_back_from_the_printed_kit_through_the_relay() {
    let (_d, relay) = relay_with(|_| {});
    let url = relay.url();
    let work = tempfile::tempdir().unwrap();
    let repo = work.path().join("workspace");
    let laptop = dev();
    let (ws, paper, head) = set_up(&url, &laptop, &repo);

    // Both are wiped: the laptop's hub and workspace, and the phone (its keys were only ever in
    // this test's memory).
    let old_laptop = laptop.id.clone();
    drop(laptop);
    std::fs::remove_dir_all(&repo).unwrap();
    assert!(!repo.exists());

    // A new laptop, with nothing but the paper. The words alone make the kit; the QR's link (or
    // the page) says where the workspace lives.
    let words = paper
        .lines()
        .find_map(|l| l.strip_prefix("Words: "))
        .unwrap();
    let from_words = Kit::from_words(words).unwrap();
    let (k, at) = Kit::parse(&paper).unwrap();
    assert_eq!(k, from_words);
    assert_eq!(at.relay.as_deref(), Some(url.as_str()));
    assert_eq!(at.workspace.as_deref(), Some(ws.as_str()));

    let laptop2 = dev();
    let dest = work.path().join("restored");
    let r = recover::restore(
        &url,
        &ws,
        &k,
        &laptop2.store,
        "MacBook",
        &dest,
        Source::Relay,
    )
    .unwrap();
    assert_eq!(r.backup_from.as_deref(), Some(old_laptop.as_str()));
    assert_eq!(git(&dest, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        std::fs::read_to_string(dest.join("skills/figma-use.md"))
            .unwrap()
            .replace("\r\n", "\n"),
        "# figma-use\n",
        "a clone ends lines the way this person's git does"
    );
    assert_eq!(r.entry.by, k.fleet().device());
    // The new laptop is a member now, signing in with its own key.
    let c2 = laptop2.client(&url).in_workspace(&ws);
    assert!(c2.take_all().unwrap().is_empty());
    assert!(c2.usage().unwrap().devices.contains(&laptop2.id));
    // It holds the kit again, and lists its own restore as a join.
    assert!(kit::status(&laptop2.store).unwrap().here);

    // A new phone, with the kit's QR: it asks through the meeting place, the laptop answers.
    let mb = PairBox::new(&url).unwrap();
    let (pk, _) = Kit::parse(&k.link(&url, &ws)).unwrap();
    let me = phone_hello(21);
    kit::phone_hello(&pk, &me, &mb).unwrap();
    let joined = recover::serve_phones(&c2, &laptop2.store, &mb).unwrap();
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].scope, Scope::Phone);
    assert_eq!(joined[0].sign, me.sign);
    let w = kit::phone_answer(&pk, &mb).unwrap().unwrap();
    assert_eq!(w.you.unwrap().device, joined[0].device);
    assert!(c2.usage().unwrap().devices.contains(&joined[0].device));
    // The relay never saw the words or the kit's bytes.
    assert_no_kit_on_disk(_d.path(), &k);
}

#[test]
fn x15f_the_workspace_can_come_back_through_its_own_git_remote() {
    let (_d, relay) = relay_with(|_| {});
    let url = relay.url();
    let work = tempfile::tempdir().unwrap();
    let repo = work.path().join("workspace");
    let laptop = dev();
    let (ws, paper, head) = set_up(&url, &laptop, &repo);
    // The workspace's own remote, which outlives the laptop.
    let remote = work.path().join("remote.git");
    git(
        work.path(),
        &[
            "clone",
            "-q",
            "--bare",
            repo.to_str().unwrap(),
            remote.to_str().unwrap(),
        ],
    );
    drop(laptop);
    std::fs::remove_dir_all(&repo).unwrap();

    let (k, _) = Kit::parse(&paper).unwrap();
    let laptop2 = dev();
    let dest = work.path().join("restored");
    let r = recover::restore(
        &url,
        &ws,
        &k,
        &laptop2.store,
        "MacBook",
        &dest,
        Source::Remote(remote.to_str().unwrap()),
    )
    .unwrap();
    assert!(r.backup_from.is_none());
    assert_eq!(git(&dest, &["rev-parse", "HEAD"]), head);
}

#[test]
fn ls17_a_new_kit_retires_the_old_one_at_the_relay() {
    let (_d, relay) = relay_with(|_| {});
    let url = relay.url();
    let work = tempfile::tempdir().unwrap();
    let repo = work.path().join("workspace");
    let laptop = dev();
    let (ws, paper, _) = set_up(&url, &laptop, &repo);
    let (old, _) = Kit::parse(&paper).unwrap();

    // Settings makes a new kit: the old fleet member leaves the relay with its bundles.
    let c = laptop.client(&url).in_workspace(&ws);
    let made = kit::make(
        &laptop.store,
        &DeviceKey::load(&laptop.store).unwrap(),
        now(),
    )
    .unwrap();
    assert_eq!(made.retired.as_deref(), Some(old.fleet().device().as_str()));
    let fk = made.kit.fleet();
    recover::enroll(&c, &fk.device(), &fk.public_b64(), made.retired.as_deref()).unwrap();
    let devices = c.usage().unwrap().devices;
    assert!(!devices.contains(&old.fleet().device()));
    assert!(devices.contains(&fk.device()));

    // Someone with the old printed kit gets nothing.
    let thief = dev();
    let e = recover::restore(
        &url,
        &ws,
        &old,
        &thief.store,
        "Not mine",
        &work.path().join("stolen"),
        Source::Relay,
    )
    .unwrap_err();
    assert!(e.contains("replaced by a newer kit"), "{e}");
    assert!(!work.path().join("stolen").exists());
    assert!(!c.usage().unwrap().devices.contains(&thief.id));
    // Nor can a phone restore with it: nobody reads its box any more.
    let mb = PairBox::new(&url).unwrap();
    kit::phone_hello(&old, &phone_hello(40), &mb).unwrap();
    assert!(
        recover::serve_phones(&c, &laptop.store, &mb)
            .unwrap()
            .is_empty()
    );

    // The new kit works.
    recover::backup(&c, &laptop.store, &repo).unwrap();
    let laptop2 = dev();
    recover::restore(
        &url,
        &ws,
        &made.kit,
        &laptop2.store,
        "MacBook",
        &work.path().join("restored"),
        Source::Relay,
    )
    .unwrap();
}

#[test]
fn ls17_a_restore_alerts_the_desktops_still_around() {
    let (_d, relay) = relay_with(|_| {});
    let url = relay.url();
    let work = tempfile::tempdir().unwrap();
    let repo = work.path().join("workspace");
    let laptop = dev();
    let pc = dev();
    // The PC pairs with the laptop by the typed code before anything is lost.
    let mb = PairBox::new(&url).unwrap();
    let t = steady::now();
    let mut offer = Offer::new(&laptop.store, &mb, &url, "snds/workspace", t).unwrap();
    let me = pair::hub_hello(&pc.store, "Windows PC").unwrap();
    let joining = pair::join(pair::from_code(&offer.code(), &url).unwrap(), &me, &mb).unwrap();
    offer.poll(&mb, t).unwrap();
    offer.confirm(&laptop.store, &mb, true, t, now()).unwrap();
    pair::take_welcome(&pc.store, &joining.answer(&mb, &me).unwrap().unwrap()).unwrap();

    let (ws, paper, _) = set_up(&url, &laptop, &repo);
    let c = laptop.client(&url).in_workspace(&ws);
    c.admit(&pc.id, &pc.public).unwrap();
    // The PC learns the kit's fleet key from the laptop's notes, as the transport carries them.
    for n in roster::notes_to_send(&laptop.store).unwrap() {
        roster::apply(&pc.store, &n).unwrap();
    }
    assert!(kit::live(&pc.store).unwrap().is_some());

    // Only the laptop is lost.
    let lost = laptop.id.clone();
    drop(laptop);
    let (k, _) = Kit::parse(&paper).unwrap();
    let laptop2 = dev();
    let r = recover::restore(
        &url,
        &ws,
        &k,
        &laptop2.store,
        "MacBook",
        &work.path().join("restored"),
        Source::Relay,
    )
    .unwrap();
    // Every desktop member is told: the PC, and the lost laptop's mailbox, in case it turns up.
    assert!(r.told.contains(&pc.id));
    assert!(r.told.contains(&lost));
    assert!(!r.told.iter().any(|d| d.starts_with("p-")));

    // The PC reads its mailbox: the restore, sealed by the fleet key, is listed with its undo.
    let pcc: Client = pc.client(&url).in_workspace(&ws);
    let frames = pcc.take_all().unwrap();
    assert_eq!(frames.len(), 1);
    assert!(kit::from_fleet(&frames[0]));
    let got = kit::receive_announce(&pc.store, &frames[0]).unwrap();
    assert!(got.contains(&Applied::Joined(laptop2.id.clone())));
    let join = roster::joins(&pc.store)
        .unwrap()
        .into_iter()
        .find(|j| j.device == laptop2.id)
        .unwrap();
    assert_eq!(join.state, "live");
    assert_eq!(join.undo_until, join.at + roster::UNDO_S);
}

/// Nothing the relay keeps holds the kit's bytes, its payload or any of its words in a row.
fn assert_no_kit_on_disk(dir: &Path, k: &Kit) {
    let payload = k.payload();
    let phrase = k.words()[..4].join(" ");
    let mut stack = vec![dir.to_path_buf()];
    while let Some(p) = stack.pop() {
        for e in std::fs::read_dir(&p).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                let bytes = std::fs::read(e.path()).unwrap();
                let text = String::from_utf8_lossy(&bytes);
                assert!(!text.contains(&payload), "{:?} holds the kit", e.path());
                assert!(!text.contains(&phrase), "{:?} holds the words", e.path());
            }
        }
    }
}
