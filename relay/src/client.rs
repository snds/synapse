//! The relay's client: the HTTPS mailbox behind the hub's [`sy_hub::links::RelayLink`], the git
//! bundle store, and the calls that manage a workspace on a relay.
//!
//! - **It signs with the device key** through the hub's [`Signer`], so the key never leaves the
//!   hub and the client holds no secret.
//! - **It only carries sealed bytes.** Frames come sealed from the transport. Bundles are sealed
//!   here, part by part, with [`sy_hub::seal`] before they leave.
//! - **HTTPS only**, except a relay on this machine's loopback address (tests, and a home relay
//!   reached through a local tunnel).

use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sy_hub::links::Mailbox;
use sy_hub::seal::{self, LinkKey};
use sy_hub::stream::Signer;

use crate::proto::{
    self, About, Admit, BundleInfo, Challenge, Created, NewWorkspace, Problem, Remove, Settings,
    Subscription, Taken, Usage,
};

/// The plain bytes in one bundle part. Sealed and base64'd, a part stays under the frame cap.
pub const PART_BYTES: usize = 4 * 1024 * 1024;
/// The longest bundle name: a part's name adds `.<n>`.
pub const NAME_MAX: usize = 64;
/// The largest answer read from a relay.
const READ_MAX: u64 = 64 * 1024 * 1024;

/// A device's client for one relay.
pub struct Client {
    base: String,
    workspace: String,
    device: String,
    public: String,
    signer: Box<dyn Signer>,
    agent: ureq::Agent,
}

/// Whether `url` is a relay this client will talk to: HTTPS; or plain HTTP on loopback or, for a
/// home relay (L5.11), on the local network (a private address or a `.local` name). Plain HTTP is
/// safe for content, because frames are sealed and requests signed; it shows only metadata, and
/// only to the local network. `Ok(true)` means the address is on this machine or network, so no
/// proxy is used.
pub fn url_ok(url: &str) -> Result<bool, String> {
    if url.starts_with("https://") {
        return Ok(false);
    }
    let rest = url
        .strip_prefix("http://")
        .ok_or("a relay's address must start with https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.rsplit_once(':').map_or(host, |(h, _)| h),
    };
    let local = ["127.0.0.1", "localhost", "::1"].contains(&host)
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| proto::private_ip(&ip))
        || (host.len() > ".local".len()
            && host.to_ascii_lowercase().ends_with(".local")
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-.".contains(c)));
    if local {
        Ok(true)
    } else {
        Err("a relay's address must start with https://".to_owned())
    }
}

/// One part of a bundle, inside its seal.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PartHead {
    v: u32,
    name: String,
    part: usize,
    parts: usize,
    /// The whole bundle's SHA-256, hex: parts can't be mixed between bundles or dropped unseen.
    sha256: String,
}

fn sha_hex(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

impl Client {
    /// A client for the relay at `url`, as `device`, whose ed25519 public key is `public` (base64)
    /// and whose signer is `signer`.
    pub fn new(
        url: &str,
        device: &str,
        public: &str,
        signer: Box<dyn Signer>,
    ) -> Result<Client, String> {
        let loopback = url_ok(url)?;
        if !proto::name_ok(device) {
            return Err(format!("{device}: not a device id"));
        }
        let mut cfg = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(30)));
        if loopback {
            cfg = cfg.proxy(None);
        }
        Ok(Client {
            base: url.trim_end_matches('/').to_owned(),
            workspace: String::new(),
            device: device.to_owned(),
            public: public.to_owned(),
            signer,
            agent: cfg.build().into(),
        })
    }

    /// The same client, in workspace `ws`.
    pub fn in_workspace(mut self, ws: &str) -> Client {
        ws.clone_into(&mut self.workspace);
        self
    }

    pub fn workspace(&self) -> &str {
        &self.workspace
    }

    pub fn device(&self) -> &str {
        &self.device
    }

    /// One call. Signed when `signed`. Returns the body, or `"<status>: <why>"`.
    fn call(&self, method: &str, path: &str, body: &[u8], signed: bool) -> Result<Vec<u8>, String> {
        self.call_in(&self.workspace, method, path, body, signed)
    }

    fn call_in(
        &self,
        ws: &str,
        method: &str,
        path: &str,
        body: &[u8],
        signed: bool,
    ) -> Result<Vec<u8>, String> {
        let url = format!("{}{path}", self.base);
        let mut heads: Vec<(&str, String)> = Vec::new();
        if signed {
            let c: Challenge =
                serde_json::from_slice(&self.call("POST", "/v1/challenge", b"", false)?)
                    .map_err(|e| format!("a challenge: {e}"))?;
            let msg = proto::auth_message(method, path, ws, &self.device, &c.challenge, body);
            heads.push((proto::H_SIGNATURE, self.signer.sign(&msg)?));
            heads.push((proto::H_CHALLENGE, c.challenge));
            heads.push((proto::H_DEVICE, self.device.clone()));
            if !ws.is_empty() {
                heads.push((proto::H_WORKSPACE, ws.to_owned()));
            }
        }
        let resp = match method {
            "GET" | "DELETE" => {
                let mut r = if method == "GET" {
                    self.agent.get(&url)
                } else {
                    self.agent.delete(&url)
                };
                for (k, v) in &heads {
                    r = r.header(*k, v);
                }
                r.call()
            }
            _ => {
                let mut r = self
                    .agent
                    .post(&url)
                    .header("Content-Type", "application/octet-stream");
                for (k, v) in &heads {
                    r = r.header(*k, v);
                }
                r.send(body)
            }
        };
        let mut resp = resp.map_err(|e| format!("the relay: {e}"))?;
        let status = resp.status().as_u16();
        let bytes = resp
            .body_mut()
            .with_config()
            .limit(READ_MAX)
            .read_to_vec()
            .map_err(|e| format!("the relay's answer: {e}"))?;
        if (200..300).contains(&status) {
            Ok(bytes)
        } else {
            let why = serde_json::from_slice::<Problem>(&bytes)
                .map_or_else(|_| "no reason given".to_owned(), |p| p.error);
            Err(format!("{status}: {why}"))
        }
    }

    fn json<T: for<'a> Deserialize<'a>>(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        signed: bool,
    ) -> Result<T, String> {
        serde_json::from_slice(&self.call(method, path, body, signed)?)
            .map_err(|e| format!("the relay's answer: {e}"))
    }

    fn to_json<T: Serialize>(v: &T) -> Result<Vec<u8>, String> {
        serde_json::to_vec(v).map_err(|e| e.to_string())
    }

    /// What the relay is, what it sees and its limits (LS19). No signature needed.
    pub fn about(&self) -> Result<About, String> {
        self.json("GET", "/v1/about", b"", false)
    }

    /// Makes a workspace on the relay with this device as its first member. Returns its id.
    pub fn create(&self, invite: Option<&str>) -> Result<String, String> {
        let body = Self::to_json(&NewWorkspace {
            device: self.device.clone(),
            key: self.public.clone(),
            invite: invite.map(str::to_owned),
        })?;
        let c: Created =
            serde_json::from_slice(&self.call_in("", "POST", "/v1/workspaces", &body, true)?)
                .map_err(|e| format!("the relay's answer: {e}"))?;
        Ok(c.workspace)
    }

    /// Lets another device into this workspace: its id and ed25519 public key (base64).
    pub fn admit(&self, device: &str, key: &str) -> Result<bool, String> {
        let body = Self::to_json(&Admit {
            device: device.to_owned(),
            key: key.to_owned(),
        })?;
        let v: serde_json::Value = self.json("POST", "/v1/admit", &body, true)?;
        Ok(v["added"] == true)
    }

    /// Takes a device out, with everything waiting to or from it.
    pub fn remove(&self, device: &str) -> Result<bool, String> {
        let body = Self::to_json(&Remove {
            device: device.to_owned(),
        })?;
        let v: serde_json::Value = self.json("POST", "/v1/remove", &body, true)?;
        Ok(v["removed"] == true)
    }

    /// Turns git bundles on or off for this workspace. Off drops the ones held (D257: off with a
    /// git remote).
    pub fn set_bundles(&self, on: bool) -> Result<Usage, String> {
        self.json(
            "POST",
            "/v1/settings",
            &Self::to_json(&Settings { bundles: on })?,
            true,
        )
    }

    pub fn usage(&self) -> Result<Usage, String> {
        self.json("GET", "/v1/usage", b"", true)
    }

    /// Leaves a sealed frame for `to`. With `notify`, the relay pushes a count of that kind to
    /// `to`'s phone.
    pub fn leave(&self, to: &str, frame: &[u8], notify: Option<&str>) -> Result<(), String> {
        let path = match notify {
            Some(k) => format!("/v1/mail/{to}?notify={k}"),
            None => format!("/v1/mail/{to}"),
        };
        self.call("POST", &path, frame, true).map(|_| ())
    }

    /// Takes every frame waiting for this device.
    pub fn take_all(&self) -> Result<Vec<Vec<u8>>, String> {
        let b64 = base64::engine::general_purpose::STANDARD;
        let mut out = Vec::new();
        loop {
            let t: Taken = self.json("POST", "/v1/take", b"", true)?;
            for f in t.frames {
                out.push(
                    b64.decode(f)
                        .map_err(|_| "the relay sent a malformed frame")?,
                );
            }
            if !t.more {
                return Ok(out);
            }
        }
    }

    /// Leaves one sealed object in the bundle store for `to`.
    pub fn put_bundle(&self, to: &str, name: &str, sealed: &[u8]) -> Result<(), String> {
        self.call("POST", &format!("/v1/bundles/{to}/{name}"), sealed, true)
            .map(|_| ())
    }

    /// The bundle objects waiting for this device.
    pub fn bundles(&self) -> Result<Vec<BundleInfo>, String> {
        self.json("GET", "/v1/bundles", b"", true)
    }

    pub fn get_bundle(&self, from: &str, name: &str) -> Result<Vec<u8>, String> {
        self.call("GET", &format!("/v1/bundles/{from}/{name}"), b"", true)
    }

    pub fn drop_bundle(&self, from: &str, name: &str) -> Result<bool, String> {
        let v: serde_json::Value =
            self.json("DELETE", &format!("/v1/bundles/{from}/{name}"), b"", true)?;
        Ok(v["removed"] == true)
    }

    /// Seals a git bundle (`git bundle create` output) for `to`, whose link key is `theirs`, and
    /// leaves it in parts named `<name>.<n>`. Returns how many parts.
    pub fn send_bundle(
        &self,
        key: &LinkKey,
        to: &str,
        theirs: &[u8; 32],
        name: &str,
        bundle: &[u8],
    ) -> Result<usize, String> {
        if !proto::name_ok(name) || name.len() > NAME_MAX {
            return Err(format!("{name}: not a bundle name"));
        }
        let sha = sha_hex(bundle);
        let chunks: Vec<&[u8]> = if bundle.is_empty() {
            vec![&[]]
        } else {
            bundle.chunks(PART_BYTES).collect()
        };
        for (i, chunk) in chunks.iter().enumerate() {
            let mut plain = Self::to_json(&PartHead {
                v: 1,
                name: name.to_owned(),
                part: i,
                parts: chunks.len(),
                sha256: sha.clone(),
            })?;
            plain.push(b'\n');
            plain.extend_from_slice(chunk);
            let sealed = seal::seal(key, &self.device, to, theirs, &plain)?;
            self.put_bundle(to, &format!("{name}.{i}"), &sealed)?;
        }
        Ok(chunks.len())
    }

    /// Fetches, opens and checks the bundle `name` from `from` (whose link key is `theirs`), then
    /// deletes its parts from the relay. None when nothing waits.
    pub fn fetch_bundle(
        &self,
        key: &LinkKey,
        from: &str,
        theirs: &[u8; 32],
        name: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let Some((out, parts)) = self.read_bundle(key, from, theirs, name)? else {
            return Ok(None);
        };
        for i in 0..parts {
            self.drop_bundle(from, &format!("{name}.{i}"))?;
        }
        Ok(Some(out))
    }

    /// As [`Client::fetch_bundle`], but leaves the parts on the relay, and says how many there
    /// were. A restore from the recovery kit (L5.15) reads its backup this way, so a second
    /// device can restore from it too.
    pub fn read_bundle(
        &self,
        key: &LinkKey,
        from: &str,
        theirs: &[u8; 32],
        name: &str,
    ) -> Result<Option<(Vec<u8>, usize)>, String> {
        let open = |part: &str| -> Result<(PartHead, Vec<u8>), String> {
            let sealed = self.get_bundle(from, part)?;
            let (sender, plain) = seal::open(key, &self.device, &sealed, |d| {
                (d == from).then_some(*theirs)
            })?;
            if sender != from {
                return Err("a bundle part from another device".to_owned());
            }
            let cut = plain
                .iter()
                .position(|b| *b == b'\n')
                .ok_or("a bundle part has no head")?;
            let head: PartHead =
                serde_json::from_slice(&plain[..cut]).map_err(|_| "a bundle part's head")?;
            Ok((head, plain[cut + 1..].to_vec()))
        };
        if !self
            .bundles()?
            .iter()
            .any(|b| b.from == from && b.name == format!("{name}.0"))
        {
            return Ok(None);
        }
        let (first, mut out) = open(&format!("{name}.0"))?;
        if first.name != name || first.part != 0 || first.parts == 0 {
            return Err("a bundle part doesn't match its name".to_owned());
        }
        for i in 1..first.parts {
            let (h, bytes) = open(&format!("{name}.{i}"))?;
            if h.name != name || h.part != i || h.parts != first.parts || h.sha256 != first.sha256 {
                return Err("bundle parts from different bundles".to_owned());
            }
            out.extend_from_slice(&bytes);
        }
        if sha_hex(&out) != first.sha256 {
            return Err("a bundle doesn't match its checksum".to_owned());
        }
        Ok(Some((out, first.parts)))
    }

    /// Registers this device's browser push subscription (the phone, L5.14).
    pub fn subscribe(&self, sub: &Subscription) -> Result<(), String> {
        self.call("POST", "/v1/push", &Self::to_json(sub)?, true)
            .map(|_| ())
    }

    pub fn unsubscribe(&self) -> Result<bool, String> {
        let v: serde_json::Value = self.json("DELETE", "/v1/push", b"", true)?;
        Ok(v["removed"] == true)
    }
}

/// The relay as the hub's mailbox: [`sy_hub::links::RelayLink`] carries the transport's sealed
/// frames through it.
/// Device removal's relay step (L5.18): [`Client::remove`].
impl sy_hub::removal::Revoke for Client {
    fn revoke(&self, device: &str) -> Result<bool, String> {
        self.remove(device)
    }
}

impl Mailbox for Client {
    fn put(&self, to: &str, frame: &[u8]) -> Result<(), String> {
        self.leave(to, frame, None)
    }

    fn put_notify(&self, to: &str, frame: &[u8], kind: &str) -> Result<(), String> {
        self.leave(to, frame, Some(kind))
    }

    fn take(&self, me: &str) -> Result<Vec<Vec<u8>>, String> {
        if me != self.device {
            return Err("a mailbox is read only by its own device".to_owned());
        }
        self.take_all()
    }
}

/// Pairing's mailbox on a relay (L5.13): the meeting place for two devices that don't know each
/// other's keys yet. It signs nothing; what it carries is sealed by pairing itself
/// ([`sy_hub::pair`]), and the names are ones only the two devices can work out.
pub struct PairBox {
    base: String,
    agent: ureq::Agent,
}

impl PairBox {
    pub fn new(url: &str) -> Result<PairBox, String> {
        let loopback = url_ok(url)?;
        let mut cfg = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(20)));
        if loopback {
            cfg = cfg.proxy(None);
        }
        Ok(PairBox {
            base: url.trim_end_matches('/').to_owned(),
            agent: cfg.build().into(),
        })
    }

    fn post(&self, path: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let mut r = self
            .agent
            .post(format!("{}{path}", self.base))
            .header("Content-Type", "application/octet-stream")
            .send(body)
            .map_err(|e| format!("the relay: {e}"))?;
        let status = r.status().as_u16();
        let bytes = r
            .body_mut()
            .with_config()
            .limit(READ_MAX)
            .read_to_vec()
            .map_err(|e| format!("the relay's answer: {e}"))?;
        if status >= 300 {
            let why = serde_json::from_slice::<Problem>(&bytes)
                .map_or_else(|_| "no reason given".to_owned(), |p| p.error);
            return Err(format!("{status}: {why}"));
        }
        Ok(bytes)
    }
}

impl Mailbox for PairBox {
    fn put(&self, to: &str, frame: &[u8]) -> Result<(), String> {
        self.post(&format!("/v1/pair/{to}"), frame).map(|_| ())
    }

    fn take(&self, me: &str) -> Result<Vec<Vec<u8>>, String> {
        let b = self.post(&format!("/v1/pair/{me}/take"), b"")?;
        let list: Vec<String> =
            serde_json::from_slice(&b).map_err(|e| format!("the relay's answer: {e}"))?;
        let b64 = base64::engine::general_purpose::STANDARD;
        list.iter()
            .map(|s| {
                b64.decode(s)
                    .map_err(|e| format!("the relay's answer: {e}"))
            })
            .collect()
    }
}

/// The update helper's calls on a home relay (L5.12, SY-72): what its server apps run, "Check for
/// updates", "Restart to update" and "Roll back". Any member device may call them.
impl Client {
    /// Every server app the relay updates, and where each stands.
    pub fn updates(&self) -> Result<crate::updates::Updates, String> {
        self.json("GET", "/v1/updates", b"", true)
    }

    /// "Check for updates" for `app`.
    pub fn check_updates(&self, app: &str) -> Result<crate::updates::AppStatus, String> {
        self.json("POST", &format!("/v1/updates/{app}/check"), b"", true)
    }

    /// "Restart to update" for `app`. It runs on the server; [`Client::updates`] shows how it went.
    pub fn update_app(&self, app: &str) -> Result<crate::updates::AppStatus, String> {
        self.json("POST", &format!("/v1/updates/{app}/update"), b"", true)
    }

    /// "Roll back" `app` to the version the server kept.
    pub fn roll_back_app(&self, app: &str) -> Result<crate::updates::AppStatus, String> {
        self.json("POST", &format!("/v1/updates/{app}/rollback"), b"", true)
    }
}

/// The fallback sign-in page's calls (L5.16, D260).
impl Client {
    /// Sign-in requests waiting for this workspace's desktops: from single sign-on, or handed on
    /// by a paired device. Each one's link goes to `sy_hub::pair::Offer::answering`.
    pub fn signin_requests(&self) -> Result<Vec<crate::signin::Waiting>, String> {
        self.json("POST", "/v1/signin/requests", b"", true)
    }

    /// Hands on a sign-in request this device scanned, for the workspace's desktops.
    pub fn signin_ask(&self, link: &str) -> Result<(), String> {
        let body = Client::to_json(&crate::signin::Ask {
            link: link.to_owned(),
        })?;
        self.call("POST", "/v1/signin/ask", &body, true).map(|_| ())
    }

    /// Signed in as a recovery kit's fleet key: whether the kit is the live one here. The
    /// workspace may be left empty; the relay finds the fleet key's own.
    pub fn signin_kit(&self) -> Result<crate::signin::KitOk, String> {
        self.json("POST", "/v1/signin/kit", b"", true)
    }
}
