//! Stage L item L5.19: the relay wired into the service, end to end on loopback (offline). Settings
//! links a home relay with its link code; a sync round admits the paired phone to the relay
//! workspace, reads what the relay holds, and puts the relay route in the transport; pairing goes
//! through it; forgetting it stops that. A process of its own, because the relay and the pairing in
//! progress are the service's globals.

use serde_json::json;
use sy_relay::link;
use sy_relay::server::{Config, Relay};
use sy_service::sync;
use sy_session::device_key::DeviceKey;
use sy_session::links::RelayKind;
use sy_session::registry::{Store, now};
use sy_session::roster::{self, Scope};

fn pair_a_phone(s: &Store) {
    let other = tempfile::tempdir().unwrap();
    let o = Store::at(other.path());
    o.device().unwrap();
    let public = roster::key_bytes(&DeviceKey::load(&o).unwrap().public_b64()).unwrap();
    let key = DeviceKey::load(s).unwrap();
    let link = sy_session::seal::LinkKey::load(&o).unwrap().public();
    let e = roster::issue(
        s,
        &key,
        "p-01",
        "iPhone",
        Scope::Phone,
        &public,
        Some(&link),
        now(),
    )
    .unwrap();
    roster::apply(s, &roster::Note::Join { entry: e }).unwrap();
}

#[test]
fn a_home_relay_is_linked_once_and_every_round_admits_the_paired_devices() {
    let rd = tempfile::tempdir().unwrap();
    let relay = Relay::start(Config {
        data: rd.path().to_path_buf(),
        listen: std::net::SocketAddr::from(([127, 0, 0, 1], 0)),
        hosted: false,
        threads: 4,
        ..Config::default()
    })
    .unwrap();
    let code = relay.link_code().unwrap().to_owned();
    let d = tempfile::tempdir().unwrap();
    let s = Store::at(d.path());
    s.device().unwrap();
    assert_eq!(sync::state(&s).unwrap()["state"], "none");

    // From afar without the code: the code is needed, and nothing is saved.
    let v = sync::choose(&s, "home", Some(&relay.url()), None, None).unwrap();
    assert_eq!(v["state"], "needs-code");
    assert!(link::load(d.path()).unwrap().is_none());
    // Pasted with its code: linked, and nothing more to do.
    let pasted = format!("{}#code={code}", relay.url());
    let v = sync::choose(&s, "home", Some(&pasted), None, None).unwrap();
    assert_eq!(v["state"], "linked", "{v}");
    let v = sync::state(&s).unwrap();
    assert_eq!(v["state"], "linked");
    assert_eq!(v["kind"], "home");

    // Pairing now goes through the relay (it no longer says no relay is set up).
    let started = sy_service::pairing::start(&s, "w").unwrap();
    assert_eq!(started["stage"], "waiting");
    sy_service::pairing::cancel();

    // A phone pairs; the next round admits it to the relay workspace and reads what it holds.
    pair_a_phone(&s);
    sync::tick(&s, None, d.path(), None);
    let v = sync::state(&s).unwrap();
    assert_eq!(v["state"], "linked");
    assert_eq!(v["admitted"], json!(["p-01"]), "{}", v["error"]);
    assert!(
        v["usage"]["devices"]
            .as_array()
            .unwrap()
            .contains(&json!("p-01"))
    );
    assert_eq!(v["about"]["kind"], "home");
    assert!(v["verified_at"].as_u64().is_some());
    // The round after admits nothing new.
    sync::tick(&s, None, d.path(), None);
    assert_eq!(sync::state(&s).unwrap()["admitted"], json!([]));

    // The transport has the relay route, from a home server.
    let t = sync::transport_status(&s, d.path()).unwrap();
    assert_eq!(t.relay, Some(RelayKind::Home));

    // Forgetting it stops pairing through it.
    assert_eq!(sync::forget(&s).unwrap(), json!(true));
    assert!(
        sy_service::pairing::start(&s, "w")
            .unwrap_err()
            .contains("No relay")
    );
    assert_eq!(sync::state(&s).unwrap()["state"], "none");
}
