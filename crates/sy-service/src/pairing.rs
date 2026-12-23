//! Pairing in the service (Stage L item L5.13; plan 18 §6.5): the API behind screen SY-73, "Pair a
//! phone". The engine is `sy_hub::pair`; this keeps the one pairing in progress, with its secrets,
//! in this process's memory only, and talks to the relay's mailbox.
//!
//! - **Methods:** `pair_start` (a new code; any earlier one stops working), `pair_answer` (answers
//!   a sign-in request from the fallback sign-in page, L5.16), `pair_state` (reads
//!   the mailbox and says where it stands), `pair_confirm` (the person's "Matches" or "Don't
//!   match"), `pair_cancel`, `pair_undo` (a join, within its 24 hours), `devices` (the roster,
//!   the joins, each desktop's last sync and the devices still to revoke at the relay) and
//!   `device_remove` (L5.18, screen SY-70: removal at any time, `sy_hub::removal`).
//! - **Revoking at the relay** (L5.18). Removal takes the device out of the relay workspace
//!   through [`set_revoker`] (`sy_relay::client::Client`, which fills `sy_hub::removal::Revoke`).
//!   Whoever wires the relay into the service (L5.11's Settings) calls it beside [`set_relay`].
//!   Until then a removal is done everywhere else and the device waits in the hub's list; each
//!   `devices` call with a revoker set works through that list.
//! - **The relay.** Messages go through the relay's pairing meeting place
//!   (`sy_relay::client::PairBox`). Choosing the relay (L5.11, Settings) calls [`set_relay`]. Until
//!   then `pair_start` says no relay is set up.
//! - **Names.** This desktop is named by the system's device name (the profile), so the phone
//!   shows "Pair this phone with Voyager-2".

use std::sync::Mutex;

use serde_json::{Value, json};
use sy_session::device_key::DeviceKey;
use sy_session::links::Mailbox;
use sy_session::pair::Offer;
use sy_session::registry::{Store, now};
use sy_session::removal::{self, Revoke};
use sy_session::roster;
use sy_session::steady;

/// A relay: its address and its mailbox.
pub struct Relay {
    pub url: String,
    pub mailbox: Box<dyn Mailbox + Send>,
}

static RELAY: Mutex<Option<Relay>> = Mutex::new(None);
static LIVE: Mutex<Option<Offer>> = Mutex::new(None);
static REVOKER: Mutex<Option<Box<dyn Revoke + Send>>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Sets the relay pairing talks through: its address and its pairing mailbox.
pub fn set_relay(r: Relay) {
    *lock(&RELAY) = Some(r);
}

/// Stops pairing through a relay (Settings forgot it, L5.19).
pub fn clear_relay() {
    *lock(&RELAY) = None;
    *lock(&REVOKER) = None;
}

/// Runs `f` with the relay's pairing mailbox, when a relay is set up. The recovery kit (L5.15)
/// answers a phone restoring from it through the same meeting place.
pub(crate) fn with_mailbox<R>(f: impl FnOnce(&dyn Mailbox) -> R) -> Option<R> {
    lock(&RELAY).as_ref().map(|r| f(r.mailbox.as_ref()))
}

/// Sets what removal revokes a device at the relay with: the relay's client in this workspace.
pub fn set_revoker(r: Box<dyn Revoke + Send>) {
    *lock(&REVOKER) = Some(r);
}

fn store() -> Result<Store, String> {
    Store::default_dir()
        .map(Store::at)
        .ok_or_else(|| "no data folder for the hub".to_owned())
}

/// Starts a pairing on `store`: a new QR code and typed code. Any earlier pairing stops.
pub fn start(store: &Store, workspace: &str) -> Result<Value, String> {
    let relay = lock(&RELAY);
    let Some(r) = relay.as_ref() else {
        return Err("No relay is set up yet.".to_owned());
    };
    let key = DeviceKey::load(store)?;
    let name = crate::profile::current().device;
    if !name.trim().is_empty() {
        let name: String = name.chars().take(roster::NAME_MAX).collect();
        roster::set_name(store, &key, &name)?;
    }
    let t = steady::now();
    let mut offer = Offer::new(store, r.mailbox.as_ref(), &r.url, workspace, t)?;
    // A desktop that joins signs in to the same relay by itself (L5.11, D270).
    if let Some(link) = crate::sync::link_for_pairing() {
        offer = offer.with_relay_link(link);
    }
    let view = offer.view(t);
    *lock(&LIVE) = Some(offer);
    serde_json::to_value(view).map_err(|e| e.to_string())
}

/// Answers a sign-in request (L5.16, D260): the QR code a device that isn't paired shows on the
/// fallback sign-in page, read here (scanned or pasted), or one the relay handed on after single
/// sign-on. From here it runs as a pairing does: `pair_state` shows the four words, and
/// `pair_confirm` is the person's "Matches". Any earlier pairing stops.
pub fn answer(store: &Store, link: &str, workspace: &str) -> Result<Value, String> {
    let relay = lock(&RELAY);
    let Some(r) = relay.as_ref() else {
        return Err("No relay is set up yet.".to_owned());
    };
    let request = sy_session::pair::parse_request(link)?;
    if request.relay.trim_end_matches('/') != r.url.trim_end_matches('/') {
        return Err("This sign-in is for another relay.".to_owned());
    }
    let t = steady::now();
    let mut offer = Offer::answering(store, r.mailbox.as_ref(), &request, workspace, t)?;
    let view = offer.view(t);
    *lock(&LIVE) = Some(offer);
    serde_json::to_value(view).map_err(|e| e.to_string())
}

/// The pairing in progress, after reading the mailbox; null when there is none.
pub fn state() -> Result<Value, String> {
    let mut live = lock(&LIVE);
    let Some(offer) = live.as_mut() else {
        return Ok(Value::Null);
    };
    let t = steady::now();
    if let Some(r) = lock(&RELAY).as_ref() {
        offer.poll(r.mailbox.as_ref(), t)?;
    }
    serde_json::to_value(offer.view(t)).map_err(|e| e.to_string())
}

/// The person's answer to the words, on `store`.
pub fn confirm(store: &Store, matches: bool) -> Result<Value, String> {
    let mut live = lock(&LIVE);
    let offer = live.as_mut().ok_or("no pairing in progress")?;
    let relay = lock(&RELAY);
    let r = relay.as_ref().ok_or("No relay is set up yet.")?;
    let t = steady::now();
    offer.confirm(store, r.mailbox.as_ref(), matches, t, now())?;
    serde_json::to_value(offer.view(t)).map_err(|e| e.to_string())
}

/// Stops the pairing in progress.
pub fn cancel() -> Value {
    if let Some(o) = lock(&LIVE).as_mut() {
        o.cancel();
    }
    *lock(&LIVE) = None;
    json!(true)
}

/// Undoes a join within its 24 hours.
pub fn undo(store: &Store, device: &str) -> Result<Value, String> {
    let key = DeviceKey::load(store)?;
    let epoch = roster::undo(store, &key, device, now())?;
    Ok(json!({"epoch": epoch}))
}

/// The roster and the joins, each desktop's last sync and the devices still to revoke at the
/// relay, for the Devices screens. With a revoker set, the waiting ones are tried again first.
pub fn devices(store: &Store) -> Result<Value, String> {
    if let Some(r) = lock(&REVOKER).as_ref() {
        let _ = removal::retry_relay(store, r.as_ref());
    }
    Ok(json!({
        "devices": roster::devices(store)?,
        "joins": roster::joins(store)?,
        "peers": sy_session::transport::peers(store)?,
        "relay_pending": removal::pending_relay(store)?,
        // A phone's last sync: when this desktop last sent it its view (L5.19).
        "phones_sent": sy_session::phone::last_sent(store)?,
    }))
}

/// The devices this workspace syncs with, for another app's glance (G13): (name, is a phone, is
/// this one). Removed devices are left out; none when there is no hub yet.
pub fn device_names() -> Vec<(String, bool, bool)> {
    let Ok(store) = store() else {
        return Vec::new();
    };
    named(
        roster::devices(&store).unwrap_or_default(),
        &crate::profile::current().device,
    )
}

/// One row per device, by a name a person knows. This device has none in the roster until its first
/// pairing, so it goes by `here`, the computer's own name. An id is never shown as a name.
fn named(devices: Vec<roster::Device>, here: &str) -> Vec<(String, bool, bool)> {
    let mut seen = std::collections::HashSet::new();
    devices
        .into_iter()
        // A device may hold more than one key.
        .filter(|d| !d.removed && seen.insert(d.device.clone()))
        .map(|d| {
            let phone = d.scope == roster::Scope::Phone;
            let name = d.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| {
                match (d.this, here.trim()) {
                    (true, "") => "This computer",
                    (true, here) => here,
                    (false, _) if phone => "Phone",
                    (false, _) => "Another computer",
                }
                .to_owned()
            });
            (name, phone, d.this)
        })
        .collect()
}

/// Removes a device from every device (L5.18): its key stops working everywhere, its leases are
/// dropped, the relay takes it out, and the recovery kit stops vouching for it.
pub fn remove(store: &Store, device: &str) -> Result<Value, String> {
    let key = DeviceKey::load(store)?;
    let revoker = lock(&REVOKER);
    let relay = revoker.as_ref().map(|r| r.as_ref() as &dyn Revoke);
    let done = removal::remove(store, &key, device, now(), relay)?;
    serde_json::to_value(done).map_err(|e| e.to_string())
}

/// The API's methods, on the hub's own store.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
    match method {
        "pair_start" => {
            let w = params
                .get("workspace")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            start(&store()?, &w)
        }
        "pair_answer" => {
            let link = params
                .get("link")
                .and_then(Value::as_str)
                .ok_or("give the sign-in link")?;
            let w = params
                .get("workspace")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            answer(&store()?, link, &w)
        }
        "pair_state" => state(),
        "pair_confirm" => {
            let m = params
                .get("matches")
                .and_then(Value::as_bool)
                .ok_or("say whether the words match")?;
            confirm(&store()?, m)
        }
        "pair_cancel" => Ok(cancel()),
        "pair_undo" => {
            let d = params
                .get("device")
                .and_then(Value::as_str)
                .ok_or("name the device")?;
            undo(&store()?, d)
        }
        "devices" => devices(&store()?),
        "device_remove" => {
            let d = params
                .get("device")
                .and_then(Value::as_str)
                .ok_or("name the device")?;
            remove(&store()?, d)
        }
        _ => Err(format!("{method}: not a pairing method")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sy_session::links::MemoryNet;
    use sy_session::pair::{self, HelloBody};
    use sy_session::roster::Scope;

    #[test]
    fn a_device_goes_by_a_name_never_its_id() {
        let d = |device: &str, name: Option<&str>, phone: bool, this: bool| roster::Device {
            device: device.to_owned(),
            name: name.map(str::to_owned),
            scope: if phone {
                roster::Scope::Phone
            } else {
                roster::Scope::Full
            },
            key: format!("{device}#1"),
            removed: false,
            this,
            added_at: None,
            added_by: None,
        };
        let row = |n: &str, phone, this| (n.to_owned(), phone, this);
        // Never paired: the roster has this device's id and no name.
        let alone = vec![d("d-fb698d61", None, false, true)];
        assert_eq!(
            named(alone.clone(), "Voyager"),
            [row("Voyager", false, true)]
        );
        assert_eq!(named(alone, " "), [row("This computer", false, true)]);
        let all = vec![
            d("d-1", Some("Studio"), false, true),
            d("d-1", Some("Studio"), false, true),
            d("d-2", None, false, false),
            d("d-3", None, true, false),
        ];
        assert_eq!(
            named(all, "Voyager"),
            [
                row("Studio", false, true),
                row("Another computer", false, false),
                row("Phone", true, false)
            ]
        );
    }

    #[test]
    fn the_screen_pairs_a_phone_through_the_api() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path());
        s.device().unwrap();
        // No relay: a plain answer, nothing made.
        *lock(&RELAY) = None;
        assert!(start(&s, "w").unwrap_err().contains("No relay"));

        let net = MemoryNet::new();
        set_relay(Relay {
            url: "https://relay.example".to_owned(),
            mailbox: Box::new(net.clone()),
        });
        let v = start(&s, "snds/workspace").unwrap();
        assert_eq!(v["stage"], "waiting");
        let link = v["link"].as_str().unwrap().to_owned();
        assert!(link.starts_with("https://relay.example/pair#1."));
        assert_eq!(v["code"].as_str().unwrap().len(), 9);

        // A phone answers.
        let me = HelloBody {
            kind: Scope::Phone,
            name: "iPhone".to_owned(),
            device: None,
            sign: pair::key_b64(&ed25519_pub()),
            link: None,
        };
        let joining = pair::join(pair::parse_link(&link).unwrap(), &me, &net).unwrap();
        let v = state().unwrap();
        assert_eq!(v["stage"], "words");
        let words: Vec<String> = serde_json::from_value(v["words"].clone()).unwrap();
        assert_eq!(words, joining.words());
        assert!(v["link"].is_null(), "a used code isn't shown again");

        let v = confirm(&s, true).unwrap();
        assert_eq!(v["stage"], "paired");
        let devices = devices(&s).unwrap();
        assert_eq!(devices["joins"][0]["scope"], "phone");
        assert!(joining.answer(&net, &me).unwrap().is_some());
        assert_eq!(cancel(), json!(true));
        assert!(state().unwrap().is_null());

        // L5.16: a device on the fallback sign-in page shows a request; this desktop answers it.
        // (In this one test: the relay and the pairing in progress are this process's globals.)
        let request = pair::Request::generate("https://relay.example", "Pixel").unwrap();
        let elsewhere = pair::Request::generate("https://other.example", "Pixel").unwrap();
        assert!(
            call("pair_answer", &json!({"link": elsewhere.link()}))
                .unwrap_err()
                .contains("another relay")
        );
        assert!(call("pair_answer", &json!({"link": "nope"})).is_err());
        let v = answer(&s, &request.link(), "snds/workspace").unwrap();
        assert_eq!(v["stage"], "waiting");
        assert!(v["link"].is_null() && v["code"].is_null());
        let joining = pair::join(request.ticket(), &me, &net).unwrap();
        let v = state().unwrap();
        assert_eq!(v["stage"], "words");
        let words: Vec<String> = serde_json::from_value(v["words"].clone()).unwrap();
        assert_eq!(words, joining.words());
        assert_eq!(confirm(&s, true).unwrap()["stage"], "paired");
        assert!(joining.answer(&net, &me).unwrap().is_some());
        cancel();
    }

    #[test]
    fn the_devices_screen_removes_a_phone_and_the_relay_is_told_once_it_is_set() {
        struct Relay(std::sync::Arc<Mutex<Vec<String>>>);
        impl Revoke for Relay {
            fn revoke(&self, device: &str) -> Result<bool, String> {
                self.0.lock().unwrap().push(device.to_owned());
                Ok(true)
            }
        }
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path());
        s.device().unwrap();
        let key = DeviceKey::load(&s).unwrap();
        let phone = ed25519_pub();
        let e = roster::issue(
            &s,
            &key,
            "p-01",
            "iPhone",
            Scope::Phone,
            &phone,
            None,
            now(),
        )
        .unwrap();
        // As a note from this desktop itself: the phone joins the roster.
        roster::apply(&s, &roster::Note::Join { entry: e }).unwrap();
        assert_eq!(roster::live_keys(&s, "p-01").unwrap().len(), 1);
        *lock(&REVOKER) = None;
        let v = remove(&s, "p-01").unwrap();
        assert_eq!(v["relay"]["state"], "pending");
        let v = devices(&s).unwrap();
        assert_eq!(v["relay_pending"][0], "p-01");
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        set_revoker(Box::new(Relay(seen.clone())));
        let v = devices(&s).unwrap();
        assert!(v["relay_pending"].as_array().unwrap().is_empty());
        assert_eq!(*seen.lock().unwrap(), vec!["p-01".to_owned()]);
        *lock(&REVOKER) = None;
    }

    fn ed25519_pub() -> [u8; 32] {
        // Any device's public key will do: another hub's.
        let d = tempfile::tempdir().unwrap();
        let other = Store::at(d.path());
        other.device().unwrap();
        roster::key_bytes(&DeviceKey::load(&other).unwrap().public_b64()).unwrap()
    }
}
