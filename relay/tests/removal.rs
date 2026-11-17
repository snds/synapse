//! L5.18 through a real relay on loopback: a desktop removes another. The relay takes it out of the
//! workspace with its mailbox, its bundles both ways and its backup for the recovery kit; the kit
//! then vouches only for the desktop that stays, and the removed one can neither sign in nor leave
//! a backup. With the relay down at first, the removal waits and is finished later.

mod common;

use std::path::Path;
use std::process::Command;

use common::{dev, relay_with};
use sy_hub::device_key::DeviceKey;
use sy_hub::kit;
use sy_hub::pair::{self, Offer};
use sy_hub::registry::now;
use sy_hub::removal::{self, FleetStep, RelayStep};
use sy_hub::roster::{self, Note};
use sy_hub::steady;
use sy_relay::client::PairBox;
use sy_relay::recover;

fn repo(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["commit", "-q", "--allow-empty", "-m", "first"],
    ] {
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
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn a_removed_desktop_is_revoked_at_the_relay_and_loses_its_kit_backup() {
    let (_d, relay) = relay_with(|_| {});
    let url = relay.url();
    let mac = dev();
    let pc = dev();
    let mb = PairBox::new(&url).unwrap();

    // The PC pairs with the Mac by the typed code.
    let t = steady::now();
    let mut offer = Offer::new(&mac.store, &mb, &url, "snds/workspace", t).unwrap();
    let me = pair::hub_hello(&pc.store, "Windows PC").unwrap();
    let joining = pair::join(pair::from_code(&offer.code(), &url).unwrap(), &me, &mb).unwrap();
    offer.poll(&mb, t).unwrap();
    offer.confirm(&mac.store, &mb, true, t, now()).unwrap();
    let answer = joining.answer(&mb, &me).unwrap().unwrap();
    pair::take_welcome(&pc.store, &answer).unwrap();

    // Both are in the relay workspace; the Mac makes the kit, and the PC hears of it.
    let ws = mac.client(&url).create(None).unwrap();
    let c = mac.client(&url).in_workspace(&ws);
    assert!(c.admit(&pc.id, &pc.public).unwrap());
    let key = DeviceKey::load(&mac.store).unwrap();
    let made = kit::make(&mac.store, &key, now()).unwrap();
    let fk = made.kit.fleet();
    recover::enroll(&c, &fk.device(), &fk.public_b64(), None).unwrap();
    roster::apply(
        &pc.store,
        &Note::Fleet {
            fleet: made.fleet.clone(),
        },
    )
    .unwrap();

    // The PC leaves a backup for the kit, and a frame for the Mac.
    let work = tempfile::tempdir().unwrap();
    repo(work.path());
    let pcc = pc.client(&url).in_workspace(&ws);
    assert!(recover::backup(&pcc, &pc.store, work.path()).unwrap() >= 1);
    pcc.leave(&mac.id, &pc.seal_for(&mac, b"hello"), None)
        .unwrap();
    let fleet = recover::fleet_client(&url, &ws, &made.kit).unwrap();
    assert!(fleet.bundles().unwrap().iter().any(|b| b.from == pc.id));

    // The relay is unreachable at first: the removal is done here, and waits for the relay.
    let gone = sy_relay::client::Client::new(
        "http://127.0.0.1:9",
        &mac.id,
        &mac.public,
        Box::new(DeviceKey::load(&mac.store).unwrap()),
    )
    .unwrap()
    .in_workspace(&ws);
    let r = removal::remove(&mac.store, &key, &pc.id, now(), Some(&gone)).unwrap();
    assert!(matches!(r.relay, RelayStep::Pending { .. }), "{r:?}");
    assert_eq!(r.fleet, FleetStep::Revouched);
    assert!(
        kit::live(&mac.store)
            .unwrap()
            .unwrap()
            .vouches
            .iter()
            .all(|v| v.device != pc.id)
    );
    assert_eq!(
        removal::pending_relay(&mac.store).unwrap(),
        vec![pc.id.clone()]
    );

    // The relay is back: the PC is taken out, with its backup and its frame.
    assert_eq!(
        removal::retry_relay(&mac.store, &c).unwrap(),
        vec![pc.id.clone()]
    );
    assert!(removal::pending_relay(&mac.store).unwrap().is_empty());
    assert!(fleet.bundles().unwrap().iter().all(|b| b.from != pc.id));
    assert!(c.take_all().unwrap().is_empty());
    // The PC can't sign in any more, so it can't leave another backup or frame.
    assert!(pcc.take_all().is_err());
    assert!(recover::backup(&pcc, &pc.store, work.path()).is_err());
}
