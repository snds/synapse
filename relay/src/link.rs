//! Linking a desktop to a relay (Stage L item L5.11; plan 18 §6.5; D258, D270).
//!
//! The person shouldn't see or do anything unless security needs it (D270). So:
//!
//! - **Finding it.** A home relay answers `GET /v1/link` (the beacon). The desktop looks at the
//!   addresses it already knows, any address the person pasted, and its own local network
//!   ([`lan_sweep`]). Once linked it also learns the relay's address from outside (a tunnel), so
//!   it reaches the relay away from home too.
//! - **Signing in** is the device key signing a fresh challenge, in the background ([`sign_in`]).
//!   No account, password or token. The relay's identity (its push key) is pinned at link time; a
//!   different relay at a known address is never signed in to silently.
//! - **The first link** happens by itself from the local network while a new home relay's
//!   first-start window is open. Otherwise it needs the relay's link code, from the server's log
//!   ([`LinkState::NeedsCode`]).
//! - **A relay that already belongs to the workspace** takes a new device only through pairing with
//!   a trusted device (L5.13), which admits its key. Then this device signs in like any other
//!   ([`LinkState::NeedsTrustedDevice`], [`adopt`]).
//!
//! What it keeps: one small file, [`RECORD`], in the hub's own folder. It holds addresses, the
//! relay's workspace id and the pinned relay identity. No secret: the device key stays in the hub.

use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sy_hub::links::{RelayKind, RelayLink};

use crate::client::{Client, url_ok};
use crate::proto::{self, LinkInfo};

/// The link record's file, in the hub's folder.
pub const RECORD: &str = "relay-link.json";
/// The port a home relay answers on unless told otherwise.
pub const PORT: u16 = 18787;
/// How long one look at an address may take.
const PROBE: Duration = Duration::from_secs(3);
/// How long the local-network sweep waits for each address's port to open.
const KNOCK: Duration = Duration::from_millis(400);

/// What a desktop keeps about the relay it uses: the choice in Settings (paid or self-hosted) and
/// how to reach it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkRecord {
    pub v: u32,
    /// `hosted` (Synapse's paid relay, D256) or `home` (the person's own container, D258).
    pub kind: RelayKind,
    /// Addresses to try, in order. The one that last worked comes first.
    pub urls: Vec<String>,
    /// The workspace's id on the relay.
    pub workspace: String,
    /// The relay's identity, pinned when linked: its push key, base64url.
    pub relay: String,
    /// When this device linked or was admitted, in seconds since 1970.
    pub linked_at: u64,
}

/// Where linking stands. Only [`LinkState::Linked`] needs nothing from the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum LinkState {
    /// Signed in. Nothing to show.
    Linked {
        url: String,
        workspace: String,
        kind: RelayKind,
    },
    /// No relay answered.
    Unreachable,
    /// A home relay that isn't linked yet, and this device can't link it by itself: it needs the
    /// link code from the server's log.
    NeedsCode { url: String },
    /// The relay belongs to a workspace this device isn't in yet, or this device was removed: a
    /// trusted device must pair it (L5.13).
    NeedsTrustedDevice { url: String },
    /// The relay at a saved address isn't the one this device linked.
    RelayChanged { url: String },
    /// More than one home relay that isn't linked yet answered: the person picks one.
    Several { urls: Vec<String> },
}

/// Makes this device's client for a relay address. The desktop passes one that signs with the
/// hub's device key.
pub type Connect<'a> = &'a dyn Fn(&str) -> Result<Client, String>;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The saved link, if any.
pub fn load(dir: &Path) -> Result<Option<LinkRecord>, String> {
    match std::fs::read(dir.join(RECORD)) {
        Ok(b) => serde_json::from_slice(&b)
            .map(Some)
            .map_err(|e| format!("{RECORD}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{RECORD}: {e}")),
    }
}

/// Saves the link: written beside, then moved into place, so it's never half written.
pub fn save(dir: &Path, rec: &LinkRecord) -> Result<(), String> {
    for u in &rec.urls {
        url_ok(u)?;
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{RECORD}.tmp"));
    let body = serde_json::to_vec_pretty(rec).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| format!("{RECORD}: {e}"))?;
    std::fs::rename(&tmp, dir.join(RECORD)).map_err(|e| format!("{RECORD}: {e}"))
}

/// Forgets the link (Settings switching relays, or unlinking). True if there was one.
pub fn forget(dir: &Path) -> Result<bool, String> {
    match std::fs::remove_file(dir.join(RECORD)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{RECORD}: {e}")),
    }
}

/// Saves a link that pairing delivered (L5.13): a trusted device admitted this one and passed on
/// the relay's addresses, workspace and identity. From then on this device signs in by itself.
pub fn adopt(dir: &Path, mut rec: LinkRecord) -> Result<(), String> {
    rec.v = 1;
    if rec.urls.is_empty() || !proto::name_ok(&rec.workspace) || rec.relay.is_empty() {
        return Err("a relay link needs an address, a workspace and the relay's identity".into());
    }
    if rec.linked_at == 0 {
        rec.linked_at = now();
    }
    save(dir, &rec)
}

/// Looks at one address: `GET /v1/link`.
pub fn probe(url: &str) -> Result<LinkInfo, String> {
    let local = url_ok(url)?;
    let mut cfg = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(PROBE));
    if local {
        cfg = cfg.proxy(None);
    }
    let agent: ureq::Agent = cfg.build().into();
    let mut resp = agent
        .get(&format!("{}/v1/link", url.trim_end_matches('/')))
        .call()
        .map_err(|e| format!("{url}: {e}"))?;
    if resp.status().as_u16() != 200 {
        return Err(format!("{url}: not a Synapse relay"));
    }
    let body = resp
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))?;
    let info: LinkInfo =
        serde_json::from_slice(&body).map_err(|_| format!("{url}: not a Synapse relay"))?;
    if info.v != proto::VERSION || !["home", "hosted"].contains(&info.kind.as_str()) {
        return Err(format!("{url}: a relay this version doesn't know"));
    }
    Ok(info)
}

/// Looks at every address at once. Returns the ones that are relays, in the order given.
pub fn find(candidates: &[String]) -> Vec<(String, LinkInfo)> {
    let mut seen = std::collections::BTreeSet::new();
    let list: Vec<String> = candidates
        .iter()
        .map(|u| u.trim_end_matches('/').to_owned())
        .filter(|u| seen.insert(u.clone()))
        .collect();
    let mut out: Vec<Option<(String, LinkInfo)>> = vec![None; list.len()];
    for (chunk, slots) in list.chunks(32).zip(out.chunks_mut(32)) {
        std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|u| s.spawn(move || probe(u).ok().map(|i| (u.clone(), i))))
                .collect();
            for (h, slot) in handles.into_iter().zip(slots.iter_mut()) {
                *slot = h.join().ok().flatten();
            }
        });
    }
    out.into_iter().flatten().collect()
}

/// This computer's address on its local network, if it has one. Sends nothing: connecting a UDP
/// socket only picks the route.
pub fn local_ipv4() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if ip.is_private() => Some(ip),
        _ => None,
    }
}

/// The relay addresses worth a look on this computer's local network: every address in its /24
/// whose `port` opens. Only private networks are swept.
pub fn lan_sweep(me: Ipv4Addr, port: u16) -> Vec<String> {
    if !me.is_private() {
        return Vec::new();
    }
    let [a, b, c, own] = me.octets();
    let hosts: Vec<u8> = (1..=254).filter(|h| *h != own).collect();
    let mut open = Vec::new();
    for chunk in hosts.chunks(64) {
        std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|h| {
                    let at = SocketAddr::from((Ipv4Addr::new(a, b, c, *h), port));
                    s.spawn(move || TcpStream::connect_timeout(&at, KNOCK).is_ok().then_some(at))
                })
                .collect();
            for h in handles {
                if let Ok(Some(at)) = h.join() {
                    open.push(format!("http://{at}"));
                }
            }
        });
    }
    open
}

/// What a person pasted or scanned: a relay's address, its link code, or both, as
/// `https://relay.example.com#code=ABCD-EFGH-…`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pasted {
    pub url: Option<String>,
    pub code: Option<String>,
}

pub fn parse_pasted(text: &str) -> Pasted {
    let text = text.trim();
    let (addr, frag) = text.split_once('#').unwrap_or((text, ""));
    let code = frag
        .split('&')
        .find_map(|kv| kv.strip_prefix("code="))
        .map(proto::link_code_norm)
        .filter(|c| c.len() >= 8);
    let looks_like_code = !addr.contains(['.', ':', '/'])
        && addr.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && proto::link_code_norm(addr).len() >= 8;
    if looks_like_code {
        return Pasted {
            url: None,
            code: Some(proto::link_code_norm(addr)),
        };
    }
    let url = if addr.is_empty() {
        None
    } else if addr.contains("://") {
        Some(addr.trim_end_matches('/').to_owned())
    } else {
        // A bare host: plain HTTP only where that's allowed (the local network), else HTTPS.
        let bare = addr.trim_end_matches('/');
        let with_port = if bare.contains(':') {
            bare.to_owned()
        } else {
            format!("{bare}:{PORT}")
        };
        let plain = format!("http://{with_port}");
        Some(if url_ok(&plain).is_ok() {
            plain
        } else {
            format!("https://{bare}")
        })
    };
    Pasted {
        url: url.filter(|u| url_ok(u).is_ok()),
        code,
    }
}

fn status(e: &str) -> Option<u16> {
    e.split(':').next()?.trim().parse().ok()
}

/// Signs in to the saved relay in the background: the device key signs a fresh challenge. Tries
/// each saved address in turn, and moves the one that worked to the front.
pub fn sign_in(dir: &Path, rec: &LinkRecord, connect: Connect) -> LinkState {
    for url in &rec.urls {
        let Ok(info) = probe(url) else { continue };
        if info.relay != rec.relay {
            return LinkState::RelayChanged { url: url.clone() };
        }
        let Ok(client) = connect(url) else { continue };
        match client.in_workspace(&rec.workspace).usage() {
            Ok(_) => {
                let mut next = rec.clone();
                next.urls.retain(|u| u != url);
                next.urls.insert(0, url.clone());
                if let Some(p) = info.public_url.filter(|p| url_ok(p).is_ok())
                    && !next.urls.contains(&p)
                {
                    next.urls.push(p);
                }
                if next != *rec {
                    let _ = save(dir, &next);
                }
                return LinkState::Linked {
                    url: url.clone(),
                    workspace: rec.workspace.clone(),
                    kind: rec.kind,
                };
            }
            // Not a member: never admitted, or removed. A spent challenge is also a 401, but
            // says so, and is only tried again.
            Err(e) if status(&e) == Some(401) && e.contains("not a member") => {
                return LinkState::NeedsTrustedDevice { url: url.clone() };
            }
            Err(_) => {}
        }
    }
    LinkState::Unreachable
}

/// Links a home relay that `probe` found at `url`. With no code, only from the local network while
/// its first-start window is open. This device's workspace becomes the relay's only one.
pub fn link_home(
    dir: &Path,
    url: &str,
    info: &LinkInfo,
    code: Option<&str>,
    connect: Connect,
) -> Result<LinkState, String> {
    if info.kind != "home" {
        return Err("that is Synapse's hosted relay, not a home relay".to_owned());
    }
    if info.linked {
        return Ok(LinkState::NeedsTrustedDevice {
            url: url.to_owned(),
        });
    }
    if !info.nearby && code.is_none() {
        return Ok(LinkState::NeedsCode {
            url: url.to_owned(),
        });
    }
    let workspace = match connect(url)?.create(code) {
        Ok(ws) => ws,
        Err(e) if status(&e) == Some(403) => {
            return Ok(LinkState::NeedsCode {
                url: url.to_owned(),
            });
        }
        Err(e) if status(&e) == Some(409) => {
            return Ok(LinkState::NeedsTrustedDevice {
                url: url.to_owned(),
            });
        }
        Err(e) => return Err(e),
    };
    let mut urls = vec![url.trim_end_matches('/').to_owned()];
    if let Some(p) = info.public_url.as_ref().filter(|p| url_ok(p).is_ok())
        && !urls.contains(p)
    {
        urls.push(p.clone());
    }
    save(
        dir,
        &LinkRecord {
            v: 1,
            kind: RelayKind::Home,
            urls,
            workspace: workspace.clone(),
            relay: info.relay.clone(),
            linked_at: now(),
        },
    )?;
    Ok(LinkState::Linked {
        url: url.trim_end_matches('/').to_owned(),
        workspace,
        kind: RelayKind::Home,
    })
}

/// The whole flow for a home relay, run in the background when the app starts or Settings picks
/// "self-hosted". `candidates` are addresses to look at besides the saved ones: what the person
/// pasted, and [`lan_sweep`]'s. `code` is a link code the person gave.
pub fn connect_home(
    dir: &Path,
    candidates: &[String],
    code: Option<&str>,
    connect: Connect,
) -> Result<LinkState, String> {
    let saved = load(dir)?.filter(|r| r.kind == RelayKind::Home);
    if let Some(rec) = &saved {
        let s = sign_in(dir, rec, connect);
        if s != LinkState::Unreachable {
            return Ok(s);
        }
    }
    let found: Vec<(String, LinkInfo)> = find(candidates)
        .into_iter()
        .filter(|(_, i)| i.kind == "home")
        .collect();
    if let Some(rec) = &saved {
        // The relay moved (a new address on the network): the same identity at a new address.
        if let Some((url, _)) = found.iter().find(|(_, i)| i.relay == rec.relay) {
            let mut moved = rec.clone();
            moved.urls.retain(|u| u != url);
            moved.urls.insert(0, url.clone());
            let s = sign_in(dir, &moved, connect);
            if matches!(s, LinkState::Linked { .. }) {
                save(dir, &moved)?;
            }
            return Ok(s);
        }
        return Ok(LinkState::Unreachable);
    }
    let open: Vec<&(String, LinkInfo)> = found.iter().filter(|(_, i)| !i.linked).collect();
    match open.as_slice() {
        [] => Ok(found.first().map_or(LinkState::Unreachable, |(url, _)| {
            LinkState::NeedsTrustedDevice { url: url.clone() }
        })),
        [(url, info)] => link_home(dir, url, info, code, connect),
        several => Ok(LinkState::Several {
            urls: several.iter().map(|(u, _)| u.clone()).collect(),
        }),
    }
}

/// Settings' other choice: Synapse's paid relay (D256). The first device makes the workspace there;
/// every other device joins through pairing and [`adopt`].
pub fn connect_hosted(
    dir: &Path,
    url: &str,
    invite: Option<&str>,
    connect: Connect,
) -> Result<LinkState, String> {
    if let Some(rec) = load(dir)?.filter(|r| r.kind == RelayKind::Hosted) {
        return Ok(sign_in(dir, &rec, connect));
    }
    let info = probe(url)?;
    if info.kind != "hosted" {
        return Err("that is a home relay, not Synapse's hosted one".to_owned());
    }
    let workspace = connect(url)?.create(invite)?;
    save(
        dir,
        &LinkRecord {
            v: 1,
            kind: RelayKind::Hosted,
            urls: vec![url.trim_end_matches('/').to_owned()],
            workspace: workspace.clone(),
            relay: info.relay,
            linked_at: now(),
        },
    )?;
    Ok(LinkState::Linked {
        url: url.trim_end_matches('/').to_owned(),
        workspace,
        kind: RelayKind::Hosted,
    })
}

/// The transport's relay route for a linked relay: [`RelayLink`] over this device's client.
pub fn relay_link(rec: &LinkRecord, url: &str, connect: Connect) -> Result<RelayLink, String> {
    let client = connect(url)?.in_workspace(&rec.workspace);
    let me = client.device().to_owned();
    Ok(RelayLink::new(&me, rec.kind, Box::new(client)))
}
