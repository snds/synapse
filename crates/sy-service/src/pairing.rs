//! Pairing in the service (Stage L item L5.13; plan 18 §6.5): the API behind screen SY-73, "Pair a
//! phone". The engine is `sy_hub::pair`; this keeps the one pairing in progress, with its secrets,
//! in this process's memory only, and talks to the relay's mailbox.
//!
//! - **Methods:** `pair_start` (a new code; any earlier one stops working), `pair_state` (reads
//!   the mailbox and says where it stands), `pair_confirm` (the person's "Matches" or "Don't
//!   match"), `pair_cancel`, `pair_undo` (a join, within its 24 hours) and `devices` (the roster
//!   and the joins).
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
use sy_session::roster;
use sy_session::steady;

/// A relay: its address and its mailbox.
pub struct Relay {
    pub url: String,
    pub mailbox: Box<dyn Mailbox + Send>,
}

static RELAY: Mutex<Option<Relay>> = Mutex::new(None);
static LIVE: Mutex<Option<Offer>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Sets the relay pairing talks through: its address and its pairing mailbox.
pub fn set_relay(r: Relay) {
    *lock(&RELAY) = Some(r);
}

/// Runs `f` with the relay's pairing mailbox, when a relay is set up. The recovery kit (L5.15)
/// answers a phone restoring from it through the same meeting place.
pub(crate) fn with_mailbox<R>(f: impl FnOnce(&dyn Mailbox) -> R) -> Option<R> {
    lock(&RELAY).as_ref().map(|r| f(r.mailbox.as_ref()))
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

/// The roster and the joins, for the Devices screens.
pub fn devices(store: &Store) -> Result<Value, String> {
    Ok(json!({
        "devices": roster::devices(store)?,
        "joins": roster::joins(store)?,
    }))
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
    }

    fn ed25519_pub() -> [u8; 32] {
        // Any device's public key will do: another hub's.
        let d = tempfile::tempdir().unwrap();
        let other = Store::at(d.path());
        other.device().unwrap();
        roster::key_bytes(&DeviceKey::load(&other).unwrap().public_b64()).unwrap()
    }
}
