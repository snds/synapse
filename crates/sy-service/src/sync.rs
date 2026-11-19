//! Sync and the relay, wired into the service (Stage L item L5.19; plan 18 §6.5; D256, D258, D270;
//! screens SY-71 and SY-72). Earlier items built each part and left the wiring here:
//!
//! - **The relay choice** (L5.11, D270). Settings picks Synapse's hosted relay or a home server
//!   (`relay_choose`); `sy_relay::link` finds it, links it and keeps `relay-link.json` in the hub's
//!   folder. From then on this desktop signs in by itself with its device key, each round, with no
//!   step for the person. Only when security needs it (a relay that changed, or this device isn't a
//!   member) does the state say so.
//! - **Pairing and removal through it** (L5.13, L5.18). Once linked, pairing's meeting place and
//!   removal's revoker are the relay's (`pairing::set_relay`, `pairing::set_revoker`), and a pairing
//!   hands the joining desktop this relay link (`Offer::with_relay_link`).
//! - **Every paired device is admitted** to the relay workspace (`Client::admit`), phones included.
//!   A device paired again with a new key has its old admission removed first (the relay keeps one
//!   key per device).
//! - **Sync on a schedule** ([`tick`], every [`TICK`]): the transport (L5.9) runs one round over the
//!   relay, walled by the access policy (`transport::walls`, D15). Phones get their frames in the
//!   same round (L5.14).
//! - **Phone asks** (L5.14): each proposal waiting for review is offered to the paired phones
//!   (`phone::offer`); one the phone approves is applied by the caller, as the app's Apply would.
//! - **The recovery kit on the relay** (L5.15): `recover::enroll` after a new kit, `recover::backup`
//!   every [`BACKUP_EVERY`], and `recover::serve_phones` each round.
//! - **What the relay sees and holds** (LS19): `/v1/about` and `/v1/usage`, kept for Settings.
//! - **Sign-in requests** (L5.16) and **server updates** (L5.12) for the Devices screens.
//!
//! Nothing here holds a secret: the device key stays in the hub and signs through `Signer`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sy_relay::client::{Client, PairBox};
use sy_relay::link::{self, LinkRecord, LinkState};
use sy_relay::proto::{About, Usage};
use sy_relay::signin::Waiting;
use sy_relay::updates::Updates;
use sy_session::device_key::DeviceKey;
use sy_session::links::RelayKind;
use sy_session::phone::{self, NewAsk};
use sy_session::registry::{Store, now};
use sy_session::removal::Revoke;
use sy_session::roster::{self, TrustedKey};
use sy_session::transport::TransportStatus;

/// How often the service syncs.
pub const TICK: Duration = Duration::from_secs(30);
/// How often this desktop leaves a backup of the workspace for the recovery kit.
pub const BACKUP_EVERY: u64 = 6 * 60 * 60;
/// How long a phone ask for a proposal may wait.
pub const ASK_WAIT_S: u64 = 24 * 60 * 60;
/// Where phone asks for proposals are remembered, in the hub's folder.
const ASKS_FILE: &str = "phone-proposal-asks.json";
/// The environment variable that names Synapse's hosted relay, until its address is settled.
pub const HOSTED_ENV: &str = "SY_HOSTED_RELAY";

/// What the last round saw, for the screens. Kept in memory; the screens never wait on the network.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Snapshot {
    /// `hosted`, `home`, or none when no relay is chosen.
    pub kind: Option<RelayKind>,
    pub url: Option<String>,
    pub workspace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked_at: Option<u64>,
    /// The sign-in's outcome: `linked`, `unreachable`, `needs-code`, `needs-trusted-device`,
    /// `relay-changed`, `several`, or `none`.
    pub state: String,
    /// When this device last signed in to it.
    pub verified_at: Option<u64>,
    pub about: Option<About>,
    pub usage: Option<Usage>,
    pub signin: Vec<Waiting>,
    pub updates: Option<Updates>,
    /// The last sync round.
    pub synced_at: Option<u64>,
    pub sent: usize,
    pub received: usize,
    pub refused: usize,
    /// Devices nothing reached last round.
    pub down: Vec<String>,
    /// Devices admitted to the relay last round.
    pub admitted: Vec<String>,
    pub backup_at: Option<u64>,
    /// The last thing that went wrong, in plain words.
    pub error: Option<String>,
}

static SNAP: Mutex<Option<Snapshot>> = Mutex::new(None);
static WIRED: Mutex<Option<String>> = Mutex::new(None);
static BACKUP: Mutex<Option<u64>> = Mutex::new(None);
/// When the service last looked for a home server on its own.
static LOOKED: Mutex<Option<u64>> = Mutex::new(None);
/// How often, with no relay linked, the service looks for a home server on this network.
pub const LOOK_EVERY: u64 = 5 * 60;
/// In the hub's folder when the person forgot the relay: then the service never links one by itself.
const OFF_FILE: &str = "relay-off";

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn hub() -> Result<Store, String> {
    Store::default_dir()
        .map(Store::at)
        .ok_or_else(|| "no data folder for the hub".to_owned())
}

/// This device's client for the relay at `url`, signing with the hub's device key.
pub fn client(store: &Store, url: &str) -> Result<Client, String> {
    let key = DeviceKey::load(store)?;
    Client::new(url, &store.device()?, &key.public_b64(), Box::new(key))
}

/// Removal's side on the relay: a client made for each call, so nothing is held between them.
struct RelayRevoke {
    store: Store,
    url: String,
    workspace: String,
}

impl Revoke for RelayRevoke {
    fn revoke(&self, device: &str) -> Result<bool, String> {
        client(&self.store, &self.url)?
            .in_workspace(&self.workspace)
            .remove(device)
    }
}

/// Points pairing and removal at the linked relay. Done once per address.
fn wire(store: &Store, rec: &LinkRecord, url: &str) -> Result<(), String> {
    if lock(&WIRED).as_deref() == Some(url) {
        return Ok(());
    }
    crate::pairing::set_relay(crate::pairing::Relay {
        url: url.to_owned(),
        mailbox: Box::new(PairBox::new(url)?),
    });
    crate::pairing::set_revoker(Box::new(RelayRevoke {
        store: store.clone(),
        url: url.to_owned(),
        workspace: rec.workspace.clone(),
    }));
    *lock(&WIRED) = Some(url.to_owned());
    Ok(())
}

fn unwire() {
    crate::pairing::clear_relay();
    *lock(&WIRED) = None;
}

/// The relay link to hand a desktop that pairs with this one, when there is one.
pub fn link_for_pairing() -> Option<Value> {
    let store = hub().ok()?;
    let rec = link::load(store.dir()).ok()??;
    serde_json::to_value(rec).ok()
}

fn state_word(s: &LinkState) -> &'static str {
    match s {
        LinkState::Linked { .. } => "linked",
        LinkState::Unreachable => "unreachable",
        LinkState::NeedsCode { .. } => "needs-code",
        LinkState::NeedsTrustedDevice { .. } => "needs-trusted-device",
        LinkState::RelayChanged { .. } => "relay-changed",
        LinkState::Several { .. } => "several",
    }
}

/// The screens' view: the last round's snapshot, or the saved choice before the first round.
pub fn state(store: &Store) -> Result<Value, String> {
    let mut snap = lock(&SNAP).clone().unwrap_or_default();
    match link::load(store.dir())? {
        None => {
            snap = Snapshot {
                state: "none".to_owned(),
                ..Snapshot::default()
            };
        }
        Some(rec) => {
            snap.kind = Some(rec.kind);
            snap.workspace = Some(rec.workspace.clone());
            snap.linked_at = Some(rec.linked_at);
            if snap.url.is_none() {
                snap.url = rec.urls.first().cloned();
            }
            if snap.state.is_empty() || snap.state == "none" {
                snap.state = "unreachable".to_owned();
            }
        }
    }
    let mut v = serde_json::to_value(&snap).map_err(|e| e.to_string())?;
    v["hosted_url"] = json!(hosted_url());
    Ok(v)
}

/// With no relay linked, looks for a home server on this network every few minutes and links it
/// by itself when it's in its first-start window (D270: linking stays invisible). Never after the
/// person forgot the relay; a server that needs its code, or several, waits for the person.
fn look_for_home(store: &Store) {
    let dir = store.dir();
    if dir.join(OFF_FILE).exists() {
        return;
    }
    let at = now();
    {
        let mut last = lock(&LOOKED);
        if last.is_some_and(|t| at < t + LOOK_EVERY) {
            return;
        }
        *last = Some(at);
    }
    let Some(ip) = link::local_ipv4() else { return };
    let candidates = link::lan_sweep(ip, link::PORT);
    if candidates.is_empty() {
        return;
    }
    let connect = |u: &str| client(store, u);
    match link::connect_home(dir, &candidates, None, &connect) {
        Ok(LinkState::Linked { url, .. }) => {
            log(
                dir,
                &format!("sync: linked the home server at {url} by itself"),
            );
            if let Ok(Some(rec)) = link::load(dir) {
                let _ = wire(store, &rec, &url);
            }
            let mut snap = lock(&SNAP).clone().unwrap_or_default();
            snap.state = "linked".to_owned();
            snap.url = Some(url);
            snap.verified_at = Some(now());
            *lock(&SNAP) = Some(snap);
        }
        Ok(other) => log(
            dir,
            &format!(
                "sync: found a home server; it waits for you ({})",
                state_word(&other)
            ),
        ),
        Err(e) => log(dir, &format!("sync: looking for a home server: {e}")),
    }
}

/// Why a saved relay wasn't reached, in plain words, for the log and the screens' details.
fn why_unreachable(rec: &LinkRecord, connect: &dyn Fn(&str) -> Result<Client, String>) -> String {
    let Some(url) = rec.urls.first() else {
        return "no address saved".to_owned();
    };
    if let Err(e) = link::probe(url) {
        return format!("{url} didn't answer: {e}");
    }
    match connect(url) {
        Err(e) => format!("{url} answered, but this device couldn't sign in: {e}"),
        Ok(c) => match c.in_workspace(&rec.workspace).usage() {
            Ok(_) => format!("{url} answered on a second try"),
            Err(e) => format!("{url} answered, but refused this device: {e}"),
        },
    }
}

/// One line in the service's log, `service.log` in the hub's folder (on a Mac,
/// `~/Library/Application Support/design.snds.sy/sessions/`), so what went wrong in the
/// background can be read later. Tests' hubs are their own folders, so a test never writes to
/// the real log. The file starts over past 1 MB.
pub fn log(dir: &Path, line: &str) {
    eprintln!("sy-service: {line}");
    let path = dir.join("service.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        use std::io::Write;
        let _ = writeln!(f, "{} {line}", now());
    }
}

/// Synapse's hosted relay's address, when this build knows it.
pub fn hosted_url() -> Option<String> {
    std::env::var(HOSTED_ENV)
        .ok()
        .filter(|u| sy_relay::client::url_ok(u).is_ok())
}

/// Settings' choice (L5.11, D270): `hosted` or `home`. A home relay is looked for at `url`, the
/// saved addresses and the local network; `code` is its link code when one is needed.
pub fn choose(
    store: &Store,
    kind: &str,
    url: Option<&str>,
    code: Option<&str>,
    invite: Option<&str>,
) -> Result<Value, String> {
    let dir = store.dir();
    let _ = std::fs::remove_file(dir.join(OFF_FILE));
    let connect = |u: &str| client(store, u);
    let want = match kind {
        "hosted" => RelayKind::Hosted,
        "home" => RelayKind::Home,
        _ => return Err("choose hosted or home".to_owned()),
    };
    // Switching relays forgets the other one's link first.
    if link::load(dir)?.is_some_and(|r| r.kind != want) {
        link::forget(dir)?;
        unwire();
    }
    let st = match want {
        RelayKind::Hosted => {
            let u = url
                .map(str::to_owned)
                .or_else(hosted_url)
                .ok_or("Synapse's hosted relay isn't open yet. Use your own server for now.")?;
            link::connect_hosted(dir, &u, invite, &connect)?
        }
        RelayKind::Home => {
            // What the person pasted or scanned: an address, its link code, or both.
            let mut candidates: Vec<String> = Vec::new();
            let mut code = code.map(str::to_owned);
            if let Some(u) = url.filter(|u| !u.trim().is_empty()) {
                let pasted = link::parse_pasted(u);
                candidates.extend(pasted.url);
                if code.is_none() {
                    code = pasted.code;
                }
            }
            if candidates.is_empty()
                && let Some(ip) = link::local_ipv4()
            {
                candidates.extend(link::lan_sweep(ip, link::PORT));
            }
            link::connect_home(dir, &candidates, code.as_deref(), &connect)?
        }
    };
    if let LinkState::Linked { url, .. } = &st
        && let Some(rec) = link::load(dir)?
    {
        wire(store, &rec, url)?;
        let mut snap = lock(&SNAP).clone().unwrap_or_default();
        snap.state = "linked".to_owned();
        snap.url = Some(url.clone());
        snap.verified_at = Some(now());
        *lock(&SNAP) = Some(snap);
    }
    let mut v = serde_json::to_value(&st).map_err(|e| e.to_string())?;
    v["state"] = json!(state_word(&st));
    Ok(v)
}

/// Stops using the relay: forgets the link. The relay keeps nothing readable.
pub fn forget(store: &Store) -> Result<Value, String> {
    let had = link::forget(store.dir())?;
    std::fs::write(store.dir().join(OFF_FILE), "").map_err(|e| e.to_string())?;
    unwire();
    *lock(&SNAP) = None;
    Ok(json!(had))
}

/// Admits every trusted device whose key the relay doesn't have yet (L5.13, phones included). A
/// device whose key changed (paired again) has its old admission removed first.
pub fn admit(
    member: &dyn Admit,
    trusted: &[TrustedKey],
    usage: &Usage,
    me: &str,
) -> Result<Vec<String>, String> {
    let have: BTreeMap<&str, &str> = usage
        .keys
        .iter()
        .map(|k| (k.device.as_str(), k.key.as_str()))
        .collect();
    let mut done = Vec::new();
    for t in trusted {
        if t.device == me || t.device.starts_with("fleet-") {
            continue;
        }
        match have.get(t.device.as_str()) {
            Some(k) if *k == t.public => continue,
            Some(_) => {
                member.remove(&t.device)?;
            }
            None => {}
        }
        member.admit(&t.device, &t.public)?;
        done.push(t.device.clone());
    }
    Ok(done)
}

/// The relay calls admission needs: a seam, so tests run with no network.
pub trait Admit {
    fn admit(&self, device: &str, public: &str) -> Result<bool, String>;
    fn remove(&self, device: &str) -> Result<bool, String>;
}

impl Admit for Client {
    fn admit(&self, device: &str, public: &str) -> Result<bool, String> {
        Client::admit(self, device, public)
    }
    fn remove(&self, device: &str) -> Result<bool, String> {
        Client::remove(self, device)
    }
}

/// Which proposal each phone ask stands for.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Asks {
    #[serde(default)]
    by_proposal: BTreeMap<String, String>,
}

fn load_asks(store: &Store) -> Asks {
    std::fs::read(store.dir().join(ASKS_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_asks(store: &Store, a: &Asks) -> Result<(), String> {
    let tmp = store.dir().join(format!("{ASKS_FILE}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec(a).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, store.dir().join(ASKS_FILE)).map_err(|e| e.to_string())
}

/// Offers each proposal waiting for review to the paired phones, once, and returns the ones a phone
/// approved since, for the caller to apply. A declined or expired ask is forgotten; the proposal
/// still waits in the app.
pub fn phone_asks(
    store: &Store,
    proposals: &sy_write::store::Store,
) -> Result<Vec<String>, String> {
    let mut asks = load_asks(store);
    let mut approved = Vec::new();
    let mut changed = false;
    // How each earlier ask ended.
    for (prop, ask) in asks.by_proposal.clone() {
        match phone::outcome(store, &ask)?.as_deref() {
            Some("waiting") => {}
            Some("approved") => {
                approved.push(prop.clone());
                asks.by_proposal.remove(&prop);
                changed = true;
            }
            _ => {
                asks.by_proposal.remove(&prop);
                changed = true;
            }
        }
    }
    if !phone::phones(store)?.is_empty() {
        for p in proposals.list()? {
            if p.state != sy_write::store::State::Proposed
                || asks.by_proposal.contains_key(&p.id)
                || approved.contains(&p.id)
            {
                continue;
            }
            let files: Vec<&str> = p.changes.iter().map(|c| c.path.as_str()).collect();
            let title: String = p.title.chars().take(80).collect();
            let summary = format!(
                "{} Changes {}.",
                p.why.trim(),
                if files.is_empty() {
                    "no files".to_owned()
                } else {
                    files.join(", ")
                }
            );
            let summary: String = summary.chars().take(400).collect();
            match phone::offer(
                store,
                &NewAsk {
                    title,
                    summary,
                    wait_s: ASK_WAIT_S,
                    ..NewAsk::default()
                },
            ) {
                Ok(a) => {
                    asks.by_proposal.insert(p.id.clone(), a.id);
                    changed = true;
                }
                Err(e) => eprintln!("sy-service: a phone ask for {}: {e}", p.id),
            }
        }
    }
    if changed {
        save_asks(store, &asks)?;
    }
    Ok(approved)
}

/// The workspace's repositories the transport may find leases about: the live sessions'.
fn repos(store: &Store) -> Vec<String> {
    let mut r: Vec<String> = store
        .read()
        .map(|r| r.sessions.into_iter().map(|s| s.repo).collect())
        .unwrap_or_default();
    r.sort();
    r.dedup();
    r
}

/// The transport as SY-71 shows it: the routes in use and each paired device's last frame. With no
/// relay linked, only the routes with nothing in them.
pub fn transport_status(store: &Store, access: &Path) -> Result<TransportStatus, String> {
    let t = crate::transport::transport(store, access)?;
    let t = match link::load(store.dir())? {
        Some(rec) => match rec.urls.first() {
            Some(u) => t.link(Box::new(link::relay_link(&rec, u, &|x: &str| {
                client(store, x)
            })?)),
            None => t,
        },
        None => t,
    };
    t.status()
}

/// What one round asks the caller to do: the proposals a phone approved.
#[derive(Debug, Default)]
pub struct Round {
    pub approved: Vec<String>,
}

/// One round: sign in, admit, sync, serve the kit's phones, back up when due, and refresh the
/// snapshot. Never fails: what went wrong is in the snapshot's `error`. With no relay, nothing.
pub fn tick(
    store: &Store,
    root: Option<&Path>,
    access: &Path,
    proposals: Option<&sy_write::store::Store>,
) -> Round {
    let mut round = Round::default();
    let dir = store.dir().to_path_buf();
    let connect = |u: &str| client(store, u);
    let rec = match link::load(&dir) {
        Ok(Some(rec)) => rec,
        Ok(None) => {
            look_for_home(store);
            return round;
        }
        Err(_) => return round,
    };
    let st = link::sign_in(&dir, &rec, &connect);
    let mut snap = lock(&SNAP).clone().unwrap_or_default();
    snap.kind = Some(rec.kind);
    snap.workspace = Some(rec.workspace.clone());
    snap.linked_at = Some(rec.linked_at);
    snap.state = state_word(&st).to_owned();
    snap.error = None;
    let LinkState::Linked { url, .. } = st else {
        if st == LinkState::Unreachable {
            let why = why_unreachable(&rec, &connect);
            log(&dir, &format!("sync: the relay wasn't reached: {why}"));
            snap.error = Some(why);
        }
        snap.url = rec.urls.first().cloned();
        *lock(&SNAP) = Some(snap);
        return round;
    };
    snap.url = Some(url.clone());
    snap.verified_at = Some(now());
    let rec = link::load(&dir).ok().flatten().unwrap_or(rec);
    let fail = |e: String| {
        log(&dir, &format!("sync: {e}"));
        e
    };
    let mut errors = Vec::new();
    if let Err(e) = wire(store, &rec, &url) {
        errors.push(fail(e));
    }
    let member = match client(store, &url) {
        Ok(c) => c.in_workspace(&rec.workspace),
        Err(e) => {
            snap.error = Some(e);
            *lock(&SNAP) = Some(snap);
            return round;
        }
    };
    // Admit every paired device (L5.13), then read what the relay holds (LS19).
    match member.usage() {
        Ok(u) => {
            let me = store.device().unwrap_or_default();
            match roster::trusted_keys(store).and_then(|t| admit(&member, &t, &u, &me)) {
                Ok(done) => snap.admitted = done,
                Err(e) => errors.push(fail(e)),
            }
            snap.usage = member.usage().ok().or(Some(u));
        }
        Err(e) => errors.push(fail(e)),
    }
    snap.about = member.about().ok();
    snap.signin = member.signin_requests().unwrap_or_default();
    snap.updates = if rec.kind == RelayKind::Home {
        member.updates().ok()
    } else {
        None
    };
    // Phone asks go before the round, so they travel in it.
    if let Some(p) = proposals {
        match phone_asks(store, p) {
            Ok(a) => round.approved = a,
            Err(e) => errors.push(fail(e)),
        }
    }
    // One sync round over the relay, walled by the access policy (D15).
    let synced = crate::transport::transport(store, access).and_then(|t| {
        let l = link::relay_link(&rec, &url, &connect)?;
        t.link(Box::new(l)).repos(repos(store)).sync()
    });
    match synced {
        Ok(r) => {
            snap.synced_at = Some(now());
            snap.sent = r.sent.iter().filter(|(_, x)| x.is_some()).count()
                + r.phones.iter().filter(|(_, x)| x.is_some()).count();
            snap.received = r.received.len();
            snap.refused = r.refused.len();
            snap.down = r.down;
        }
        Err(e) => errors.push(fail(e)),
    }
    // A phone's approvals may have come in this round.
    if let Some(p) = proposals {
        match phone_asks(store, p) {
            Ok(a) => round.approved.extend(a),
            Err(e) => errors.push(fail(e)),
        }
    }
    // The recovery kit (L5.15): phones restoring from it, and a backup when due.
    if sy_session::kit::live(store).ok().flatten().is_some() {
        if let Ok(pb) = PairBox::new(&url)
            && let Err(e) = sy_relay::recover::serve_phones(&member, store, &pb)
        {
            errors.push(fail(e));
        }
        let due = lock(&BACKUP).is_none_or(|t| now().saturating_sub(t) >= BACKUP_EVERY);
        if due && let Some(root) = root.filter(|r| r.join(".git").exists()) {
            match sy_relay::recover::backup(&member, store, root) {
                Ok(_) => {
                    *lock(&BACKUP) = Some(now());
                    snap.backup_at = Some(now());
                }
                Err(e) => errors.push(fail(e)),
            }
        }
    }
    snap.error = errors.into_iter().next();
    *lock(&SNAP) = Some(snap);
    round
}

/// After a new recovery kit (L5.15): its fleet key joins the relay workspace and the retired kit's
/// leaves, so the old kit is refused at sign-in. With no relay linked, nothing (it is done at the
/// first round after linking, as every trusted key is admitted).
pub fn after_kit(fleet_device: &str, fleet_public: &str, retired: Option<&str>) {
    let Ok(store) = hub() else { return };
    let Ok(Some(rec)) = link::load(store.dir()) else {
        return;
    };
    let Some(url) = rec.urls.first() else { return };
    match client(&store, url) {
        Ok(c) => {
            let c = c.in_workspace(&rec.workspace);
            if let Err(e) = sy_relay::recover::enroll(&c, fleet_device, fleet_public, retired) {
                log(store.dir(), &format!("the recovery kit on the relay: {e}"));
            }
        }
        Err(e) => log(store.dir(), &format!("the recovery kit on the relay: {e}")),
    }
}

/// A member client for the linked relay, for the calls a person starts.
fn member(store: &Store) -> Result<(Client, LinkRecord), String> {
    let rec = link::load(store.dir())?.ok_or("No relay is set up yet.")?;
    let url = lock(&SNAP)
        .as_ref()
        .and_then(|s| s.url.clone())
        .or_else(|| rec.urls.first().cloned())
        .ok_or("No relay is set up yet.")?;
    Ok((client(store, &url)?.in_workspace(&rec.workspace), rec))
}

/// The API's methods.
pub fn call(method: &str, params: &Value, access: &Path) -> Result<Value, String> {
    let s = |k: &str| {
        params
            .get(k)
            .and_then(Value::as_str)
            .filter(|v| !v.trim().is_empty())
    };
    let store = hub()?;
    match method {
        "relay_state" => state(&store),
        "relay_choose" => choose(
            &store,
            s("kind").ok_or("choose hosted or home")?,
            s("url"),
            s("code"),
            s("invite"),
        ),
        "relay_forget" => forget(&store),
        "relay_bundles" => {
            let on = params
                .get("on")
                .and_then(Value::as_bool)
                .ok_or("say on or off")?;
            let (c, _) = member(&store)?;
            let u = c.set_bundles(on)?;
            if let Some(snap) = lock(&SNAP).as_mut() {
                snap.usage = Some(u.clone());
            }
            serde_json::to_value(u).map_err(|e| e.to_string())
        }
        "transport_status" => {
            serde_json::to_value(transport_status(&store, access)?).map_err(|e| e.to_string())
        }
        "server_check" | "server_update" | "server_rollback" => {
            let app = s("app").ok_or("name the app")?;
            let (c, rec) = member(&store)?;
            if rec.kind != RelayKind::Home {
                return Err("Only your own server updates apps.".to_owned());
            }
            let st = match method {
                "server_check" => c.check_updates(app)?,
                "server_update" => c.update_app(app)?,
                _ => c.roll_back_app(app)?,
            };
            if let Some(snap) = lock(&SNAP).as_mut()
                && let Some(u) = snap.updates.as_mut()
            {
                match u.apps.iter_mut().find(|a| a.app == st.app) {
                    Some(a) => *a = st.clone(),
                    None => u.apps.push(st.clone()),
                }
            }
            serde_json::to_value(st).map_err(|e| e.to_string())
        }
        _ => Err(format!("{method}: not a sync method")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use sy_relay::proto::MemberKey;
    use sy_session::roster::Scope;

    #[derive(Default)]
    struct Fake {
        calls: RefCell<Vec<String>>,
    }

    impl Admit for Fake {
        fn admit(&self, device: &str, public: &str) -> Result<bool, String> {
            self.calls
                .borrow_mut()
                .push(format!("admit {device} {public}"));
            Ok(true)
        }
        fn remove(&self, device: &str) -> Result<bool, String> {
            self.calls.borrow_mut().push(format!("remove {device}"));
            Ok(true)
        }
    }

    fn key(device: &str, scope: Scope, public: &str) -> TrustedKey {
        TrustedKey {
            device: device.to_owned(),
            scope,
            key: format!("{device}-k"),
            public: public.to_owned(),
        }
    }

    fn usage(keys: &[(&str, &str)]) -> Usage {
        Usage {
            bytes: 0,
            cap: 1,
            frames: 0,
            bundles: 0,
            bundles_on: false,
            devices: keys.iter().map(|(d, _)| (*d).to_owned()).collect(),
            keys: keys
                .iter()
                .map(|(d, k)| MemberKey {
                    device: (*d).to_owned(),
                    key: (*k).to_owned(),
                })
                .collect(),
        }
    }

    #[test]
    fn every_paired_device_is_admitted_once_and_a_new_key_replaces_the_old() {
        let f = Fake::default();
        let trusted = [
            key("d-me", Scope::Full, "ME"),
            key("d-work", Scope::Full, "WORK"),
            key("p-phone", Scope::Phone, "PHONE2"),
            key("fleet-1", Scope::Full, "FLEET"),
        ];
        // The relay has this desktop, the work laptop as it is, and the phone's old key.
        let u = usage(&[("d-me", "ME"), ("d-work", "WORK"), ("p-phone", "PHONE1")]);
        let done = admit(&f, &trusted, &u, "d-me").unwrap();
        assert_eq!(done, vec!["p-phone".to_owned()]);
        assert_eq!(
            *f.calls.borrow(),
            vec![
                "remove p-phone".to_owned(),
                "admit p-phone PHONE2".to_owned()
            ]
        );
        // Once in, nothing more.
        let f = Fake::default();
        let u = usage(&[("d-me", "ME"), ("d-work", "WORK"), ("p-phone", "PHONE2")]);
        assert!(admit(&f, &trusted, &u, "d-me").unwrap().is_empty());
        assert!(f.calls.borrow().is_empty());
    }

    #[test]
    fn with_no_relay_the_state_says_none_and_a_round_does_nothing() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path());
        s.device().unwrap();
        let v = state(&s).unwrap();
        assert_eq!(v["state"], "none");
        let r = tick(&s, None, d.path(), None);
        assert!(r.approved.is_empty());
        // The transport has no routes yet: nothing is linked.
        let t = transport_status(&s, d.path()).unwrap();
        assert!(t.routes.is_empty());
        assert!(t.relay.is_none());
        assert!(link_for_pairing().is_none() || std::env::var("HOME").is_ok());
    }

    #[test]
    fn a_saved_link_shows_before_the_first_round_and_names_its_route() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path());
        s.device().unwrap();
        link::save(
            d.path(),
            &LinkRecord {
                v: 1,
                kind: RelayKind::Home,
                urls: vec!["http://127.0.0.1:9".to_owned()],
                workspace: "w-test".to_owned(),
                relay: "relay-id".to_owned(),
                linked_at: 5,
            },
        )
        .unwrap();
        let v = state(&s).unwrap();
        assert_eq!(v["kind"], "home");
        assert_eq!(v["workspace"], "w-test");
        assert_eq!(v["url"], "http://127.0.0.1:9");
        let t = transport_status(&s, d.path()).unwrap();
        assert_eq!(t.relay, Some(RelayKind::Home));
        assert_eq!(t.routes.len(), 1);
    }

    #[test]
    fn a_waiting_proposal_is_offered_to_the_phone_once() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path().join("hub"));
        s.device().unwrap();
        let props = sy_write::store::Store::at(&d.path().join("proposals"));
        // No phone paired: nothing is offered.
        let root = d.path().join("ws");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.md"), "one\n").unwrap();
        let p = sy_write::Proposal {
            title: "Fix a.md".into(),
            why: "Says two.".into(),
            changes: vec![sy_write::Change::new(
                "a.md",
                b"one\n".to_vec(),
                b"two\n".to_vec(),
            )],
        };
        let saved = props.save(&p, "2026-11-17T10:00:00+00:00").unwrap();
        assert!(phone_asks(&s, &props).unwrap().is_empty());
        assert!(phone::asks(&s).unwrap().is_empty());
        // A phone pairs: the proposal becomes one ask, once.
        pair_a_phone(&s);
        assert!(phone_asks(&s, &props).unwrap().is_empty());
        assert!(phone_asks(&s, &props).unwrap().is_empty());
        let asks = phone::asks(&s).unwrap();
        let mine: Vec<_> = asks.iter().filter(|a| a.title == "Fix a.md").collect();
        assert_eq!(mine.len(), 1);
        assert!(mine[0].summary.contains("a.md"));
        let _ = saved;
    }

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
        assert_eq!(phone::phones(s).unwrap().len(), 1);
    }
}
