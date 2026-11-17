//! The transport (Stage L item L5.9; plan 18 §6.5 "How devices reach each other"): one transport
//! behind the hub that carries live state between this machine's hub and the hubs of its other
//! devices.
//!
//! - **One order.** Each link has a [`Route`], tried in order for every peer: the local network or
//!   Tailscale directly ([`crate::links::Direct`]), then iroh between desktops (a seam: any
//!   [`Link`] with [`Route::Iroh`]), then the Synapse relay ([`crate::links::RelayLink`]; the relay
//!   server is L5.10). The first link that takes the frame wins.
//! - **Git when the rest are down** (LS11, exit test X15). The last route is a git remote
//!   ([`crate::gitdrop::GitDrop`]). Each hub leaves its latest frame for each peer on its own ref
//!   there. With the relay and the network down, claims and leases still reach the other devices
//!   through git.
//! - **Walls first.** What a frame carries passes the persona walls (D15) before it is sealed: the
//!   event batch through [`stream::outbound`], and leases and their releases by the same [`Walls`].
//!   An employer repository's state never leaves the machine. A git drop whose own remote isn't in
//!   the open class is never used.
//! - **Sealed end to end** ([`crate::seal`], LS12). Each frame is encrypted on this device for one
//!   other device before any link sees it. Links, the relay, Cloudflare and git remotes are
//!   untrusted transport.
//! - **A read view per device.** Events that arrive are checked ([`stream::accept`]) and kept per
//!   device (`remote_events`), with a cursor each. Every frame says how far its sender has read
//!   this hub's stream (`ack`), so the next frame starts there. A lost frame is simply sent again.
//! - **Leases travel signed.** Each live lease this hub granted goes with every frame and is checked
//!   by [`lease::receive`] on arrival. A lease that ended here goes as its id, so it ends on the
//!   other hubs too. A frame older than the last one read from that device changes no lease.
//! - **Advisory.** A transport that can't reach anyone fails nothing (D239). Sync reports it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::lease::{self, Lease, Received};
use crate::links::RelayKind;
use crate::registry::now;
use crate::roster;
use crate::seal::{self, LinkKey};
use crate::store::{Store, err};
use crate::stream::{self, SENDABLE, Sealed, Signer, StreamEvent, Walls};

/// The envelope format's version.
pub const VERSION: u32 = 1;
/// The newest entries kept in the read view, per device.
pub const KEEP_REMOTE: usize = 2_000;

/// How a frame reached, or will reach, another device. In the order they are tried.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ts_rs::TS,
)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "SyncRoute")]
pub enum Route {
    /// The local network or Tailscale, directly.
    Direct,
    /// iroh: peer to peer by public key, between desktops.
    Iroh,
    /// The Synapse relay, hosted or on a home server.
    Relay,
    /// A git remote, when nothing else reaches.
    Git,
}

impl Route {
    pub fn word(self) -> &'static str {
        match self {
            Route::Direct => "direct",
            Route::Iroh => "iroh",
            Route::Relay => "relay",
            Route::Git => "git",
        }
    }

    fn parse(s: &str) -> Option<Route> {
        [Route::Direct, Route::Iroh, Route::Relay, Route::Git]
            .into_iter()
            .find(|r| r.word() == s)
    }
}

/// One way to reach other devices. It carries sealed frames only and never sees inside one.
pub trait Link {
    fn route(&self) -> Route;
    /// Hands one frame to the device `to`. An error means it can't be reached this way now.
    fn send(&self, to: &str, frame: &[u8]) -> Result<(), String>;
    /// Hands one frame to `to` and asks for a push of `kind` to its phone (L5.14). Only the relay
    /// pushes; any other link just sends.
    fn send_notify(&self, to: &str, frame: &[u8], kind: &str) -> Result<(), String> {
        let _ = kind;
        self.send(to, frame)
    }
    /// The frames that arrived for this device since the last call.
    fn take(&self) -> Result<Vec<Vec<u8>>, String>;
    /// For a link that goes through a git remote: its git folder, so the persona walls can class
    /// where it goes.
    fn git_dir(&self) -> Option<PathBuf> {
        None
    }
    /// For the relay's link: which relay, hosted or on a home server.
    fn relay(&self) -> Option<RelayKind> {
        None
    }
}

/// A lease as it travels, with its repository named so the other machine can find its own copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Carried {
    /// The repository's root commit: the same on every clone, and no name or path.
    repo: String,
    lease: Lease,
}

/// What a frame holds, once opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    v: u32,
    from: String,
    to: String,
    /// This frame's number from its sender to its receiver, rising.
    n: u64,
    /// How far the sender has read the receiver's stream.
    ack: u64,
    batch: Sealed,
    leases: Vec<Carried>,
    /// Leases the sender granted that have ended there.
    released: Vec<String>,
    /// Roster notes the sender issued: devices it paired and joins it undid (L5.13). Applied
    /// before the leases, so a removal's new epoch already counts for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    roster: Vec<roster::Note>,
}

/// What one sync did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SyncReport {
    /// Each paired device, and the route its frame took; none when nothing reached it.
    pub sent: Vec<(String, Option<Route>)>,
    /// Frames read: from which device, by which route, and what they changed here.
    pub received: Vec<Got>,
    /// Frames, leases or batches refused, in a sentence each.
    pub refused: Vec<String>,
    /// Links that couldn't be read or written, in a sentence each.
    pub down: Vec<String>,
    /// Each paired phone this round had something new for, and the route its frame took: only
    /// ever the relay (L5.14). A phone isn't a hub, so it is never in `sent`.
    pub phones: Vec<(String, Option<Route>)>,
    /// What the phones decided this round (L5.14, LS15). Refused decisions are in `refused`.
    pub decided: Vec<crate::phone::Decided>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Got {
    pub device: String,
    pub route: Route,
    /// New events in the read view.
    pub events: usize,
    /// Leases that now count here.
    pub leases: usize,
    /// Leases ended here because their holder's device ended them.
    pub released: usize,
    /// The batch started past this hub's cursor; the sender is told where to start again.
    pub gap: bool,
    /// Roster notes newly applied here: devices that joined or were removed.
    pub roster: usize,
}

/// A paired device as the transport sees it: what screen SY-71 shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PeerStatus {
    pub device: String,
    /// The route the last frame to it took; none when nothing reached it.
    pub route: Option<Route>,
    /// When a frame was last sent to it, in seconds since 1970.
    #[ts(type = "number | null")]
    pub sent_at: Option<u64>,
    /// The route its last frame came by.
    pub heard: Option<Route>,
    /// When a frame from it was last read.
    #[ts(type = "number | null")]
    pub seen_at: Option<u64>,
    /// How far this hub has read its stream.
    #[ts(type = "number")]
    pub read_through: u64,
    /// How far it has read this hub's stream.
    #[ts(type = "number")]
    pub acked: u64,
    /// Its last batch started past what was read here; the next frame mends it.
    pub gap: bool,
}

/// The transport as a whole, for screen SY-71.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TransportStatus {
    pub device: String,
    /// The routes set up, in the order they are tried.
    pub routes: Vec<Route>,
    /// The relay in use, hosted or on a home server; none when there is no relay link.
    pub relay: Option<RelayKind>,
    /// This hub's newest event number.
    #[ts(type = "number")]
    pub head: u64,
    pub peers: Vec<PeerStatus>,
}

/// The transport: this hub, its links in order, the walls and the signer.
pub struct Transport {
    store: Store,
    me: String,
    key: LinkKey,
    walls: Box<dyn Walls>,
    signer: Box<dyn Signer>,
    links: Vec<Box<dyn Link>>,
    repos: Vec<String>,
    roots: RefCell<BTreeMap<String, Option<String>>>,
}

impl Transport {
    /// A transport with no links yet. Its link key is the X25519 form of the hub's device key, the
    /// same key the [`Signer`] signs with.
    pub fn new(
        store: &Store,
        walls: Box<dyn Walls>,
        signer: Box<dyn Signer>,
    ) -> Result<Transport, String> {
        Ok(Transport {
            me: store.device()?,
            key: LinkKey::load(store)?,
            store: store.clone(),
            walls,
            signer,
            links: Vec::new(),
            repos: Vec::new(),
            roots: RefCell::new(BTreeMap::new()),
        })
    }

    /// Adds a link. Links are tried in route order; two of one route, in the order added.
    pub fn link(mut self, l: Box<dyn Link>) -> Transport {
        self.links.push(l);
        self.links.sort_by_key(|l| l.route());
        self
    }

    /// Repositories on this machine, as their shared git folders, that leases from other devices
    /// may be about. The hub's own sessions and leases are always looked at too.
    pub fn repos(mut self, dirs: impl IntoIterator<Item = String>) -> Transport {
        self.repos.extend(dirs);
        self
    }

    /// The routes in use, in order. A git drop whose remote isn't in the open class is left out.
    pub fn routes(&self) -> Vec<Route> {
        self.usable().map(|l| l.route()).collect()
    }

    fn usable(&self) -> impl Iterator<Item = &Box<dyn Link>> {
        self.links.iter().filter(|l| match l.git_dir() {
            Some(d) => self.sendable(&d.display().to_string()),
            None => true,
        })
    }

    fn sendable(&self, repo: &str) -> bool {
        self.walls.class_of(repo).as_deref() == Some(SENDABLE)
    }

    /// One round: reads what arrived on every link, then sends each paired device one frame by the
    /// first link that takes it. Never fails for a link that is down; the report says so.
    pub fn sync(&self) -> Result<SyncReport, String> {
        let peers = roster(&self.store)?;
        let mut report = SyncReport::default();
        for l in self.usable() {
            match l.take() {
                Ok(frames) => {
                    for f in frames {
                        // A phone's frame: how far it has read, and its decisions (L5.14).
                        if let Some(p) = crate::phone::from_phone(&self.store, &f)? {
                            match crate::phone::receive(&self.store, &self.key, &self.me, &p, &f) {
                                Ok((done, refused)) => {
                                    report.decided.extend(done);
                                    report.refused.extend(refused);
                                }
                                Err(e) => report
                                    .refused
                                    .push(format!("a frame from {}: {e}", p.device)),
                            }
                            continue;
                        }
                        match self.receive(&peers, &f, l.route(), &mut report.refused) {
                            Ok(Some(g)) => report.received.push(g),
                            Ok(None) => {}
                            Err(e) => report.refused.push(e),
                        }
                    }
                }
                Err(e) => report.down.push(format!("{}: {e}", l.route().word())),
            }
        }
        for (device, public) in &peers {
            let frame = match self.frame_for(device, public) {
                Ok(f) => f,
                Err(e) => {
                    report.refused.push(format!("a frame for {device}: {e}"));
                    report.sent.push((device.clone(), None));
                    continue;
                }
            };
            let mut went = None;
            for l in self.usable() {
                match l.send(device, &frame) {
                    Ok(()) => {
                        went = Some(l.route());
                        break;
                    }
                    Err(e) => report
                        .down
                        .push(format!("{} to {device}: {e}", l.route().word())),
                }
            }
            let conn = self.store.open()?;
            conn.execute(
                "UPDATE peers SET route = ?2, sent_at = CASE WHEN ?2 IS NULL THEN sent_at ELSE ?3 END
                 WHERE device = ?1",
                params![device, went.map(Route::word), now() as i64],
            )
            .map_err(err)?;
            report.sent.push((device.clone(), went));
        }
        self.phones(&mut report)?;
        Ok(report)
    }

    /// Each paired phone gets this hub's view when it changed, by the relay only (L5.14): a phone
    /// has no direct route, and its frames never go into a git remote.
    fn phones(&self, report: &mut SyncReport) -> Result<(), String> {
        for p in crate::phone::phones(&self.store)? {
            let made = crate::phone::down_frame(
                &self.store,
                &self.key,
                &self.me,
                &p,
                self.walls.as_ref(),
                self.signer.as_ref(),
            );
            let (frame, notify) = match made {
                Ok(Some(f)) => f,
                Ok(None) => continue,
                Err(e) => {
                    report
                        .refused
                        .push(format!("a frame for {}: {e}", p.device));
                    continue;
                }
            };
            let mut went = None;
            for l in self.usable().filter(|l| l.route() == Route::Relay) {
                let sent = if notify {
                    l.send_notify(&p.device, &frame, crate::phone::PUSH_KIND)
                } else {
                    l.send(&p.device, &frame)
                };
                match sent {
                    Ok(()) => {
                        went = Some(Route::Relay);
                        break;
                    }
                    Err(e) => report.down.push(format!("relay to {}: {e}", p.device)),
                }
            }
            if went.is_some() {
                if notify {
                    crate::phone::notified(&self.store)?;
                }
                let conn = self.store.open()?;
                conn.execute(
                    "UPDATE peers SET route = 'relay', sent_at = ?2 WHERE device = ?1",
                    params![p.device, now() as i64],
                )
                .map_err(err)?;
            } else {
                // Nothing reached it: send the view again next round.
                crate::phone::resend(&self.store, &p.device)?;
            }
            report.phones.push((p.device, went));
        }
        Ok(())
    }

    /// The transport's state, for screen SY-71.
    pub fn status(&self) -> Result<TransportStatus, String> {
        Ok(TransportStatus {
            device: self.me.clone(),
            routes: self.routes(),
            relay: self.usable().find_map(|l| l.relay()),
            head: stream::head(&self.store)?,
            peers: peers(&self.store)?,
        })
    }

    /// The frame for one paired device, sealed for it.
    fn frame_for(&self, device: &str, public_b64: &str) -> Result<Vec<u8>, String> {
        let theirs = seal::peer_public(public_b64)?;
        let conn = self.store.open()?;
        ensure_peer(&conn, device)?;
        let (acked, read_through): (i64, i64) = conn
            .query_row(
                "SELECT acked, read_through FROM peers WHERE device = ?1",
                [device],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        // One counter for every frame this hub sends, kept apart from any one peer's row, so it
        // rises even after a peer is forgotten and paired again.
        conn.execute(
            "INSERT OR IGNORE INTO meta (key, value) VALUES ('frame_n', '0')",
            [],
        )
        .map_err(err)?;
        let n: i64 = conn
            .query_row(
                "UPDATE meta SET value = CAST(value AS INTEGER) + 1 WHERE key = 'frame_n'
                 RETURNING CAST(value AS INTEGER)",
                [],
                |r| r.get(0),
            )
            .map_err(err)?;
        drop(conn);
        let batch = stream::outbound(
            &self.store,
            self.walls.as_ref(),
            self.signer.as_ref(),
            acked as u64,
            stream::PAGE,
        )?;
        let mut leases = Vec::new();
        let mut released = Vec::new();
        for v in lease::list(&self.store)? {
            if !v.local || !self.sendable(&v.repo) {
                continue;
            }
            if lease::is_live(v.state) {
                let Some(repo) = self.root(&v.repo) else {
                    continue;
                };
                let mut l = v.lease;
                l.state = None;
                leases.push(Carried { repo, lease: l });
            } else {
                released.push(v.lease.id);
            }
        }
        let env = Envelope {
            v: VERSION,
            from: self.me.clone(),
            to: device.to_owned(),
            n: n as u64,
            ack: read_through as u64,
            batch,
            leases,
            released,
            roster: roster::notes_to_send(&self.store)?,
        };
        let plain = serde_json::to_vec(&env).map_err(|e| e.to_string())?;
        seal::seal(&self.key, &self.me, device, &theirs, &plain)
    }

    /// Opens and applies one frame. `Ok(None)` for a frame that isn't for this hub.
    fn receive(
        &self,
        peers: &BTreeMap<String, String>,
        frame: &[u8],
        route: Route,
        refused: &mut Vec<String>,
    ) -> Result<Option<Got>, String> {
        if seal::peek(frame).is_some_and(|(_, to)| to != self.me) {
            return Ok(None);
        }
        // A desktop restored from the recovery kit tells the others through the fleet key, which
        // they know, before they know its own key (L5.15).
        if crate::kit::from_fleet(frame) {
            let from = seal::peek(frame).map(|(f, _)| f).unwrap_or_default();
            let applied = crate::kit::receive_announce(&self.store, frame)?;
            let roster = applied
                .iter()
                .filter(|a| !matches!(a, roster::Applied::Known))
                .count();
            return Ok((roster > 0).then_some(Got {
                device: from,
                route,
                events: 0,
                leases: 0,
                released: 0,
                gap: false,
                roster,
            }));
        }
        let (from, plain) = seal::open(&self.key, &self.me, frame, |d| {
            peers.get(d).and_then(|p| seal::peer_public(p).ok())
        })?;
        let env: Envelope =
            serde_json::from_slice(&plain).map_err(|e| format!("a frame from {from}: {e}"))?;
        if env.v != VERSION || env.from != from || env.to != self.me || env.batch.device != from {
            return Err(format!("a frame from {from} doesn't match its envelope"));
        }
        // The batch is checked in full, whatever the cursor, before anything in it counts.
        let events = stream::accept(&self.store, &env.batch, env.batch.after)
            .map_err(|e| format!("a batch from {from}: {e}"))?;
        let mut conn = self.store.open()?;
        ensure_peer(&conn, &from)?;
        let (cursor, got_n): (i64, i64) = conn
            .query_row(
                "SELECT read_through, got_n FROM peers WHERE device = ?1",
                [&from],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        let cursor = cursor as u64;
        let mut got = Got {
            device: from.clone(),
            route,
            events: 0,
            leases: 0,
            released: 0,
            gap: false,
            roster: 0,
        };
        let tx = conn.transaction().map_err(err)?;
        if env.batch.after > cursor {
            got.gap = true;
        } else if env.batch.through > cursor {
            for e in events.iter().filter(|e| e.seq > cursor) {
                tx.execute(
                    "INSERT OR IGNORE INTO remote_events (device, seq, at, json) VALUES (?1, ?2, ?3, ?4)",
                    params![
                        from,
                        e.seq as i64,
                        e.at as i64,
                        serde_json::to_string(e).map_err(|e| e.to_string())?
                    ],
                )
                .map_err(err)?;
                got.events += 1;
            }
            tx.execute(
                "UPDATE peers SET read_through = ?2 WHERE device = ?1",
                params![from, env.batch.through as i64],
            )
            .map_err(err)?;
            tx.execute(
                "DELETE FROM remote_events WHERE device = ?1 AND seq <= (
                   SELECT seq FROM remote_events WHERE device = ?1
                   ORDER BY seq DESC LIMIT 1 OFFSET ?2)",
                params![from, KEEP_REMOTE as i64],
            )
            .map_err(err)?;
        }
        let fresh = env.n > got_n as u64;
        if fresh {
            tx.execute(
                "UPDATE peers SET got_n = ?2, acked = ?3, gap = ?4, heard = ?5, seen_at = ?6
                 WHERE device = ?1",
                params![
                    from,
                    env.n as i64,
                    env.ack as i64,
                    got.gap,
                    route.word(),
                    now() as i64
                ],
            )
            .map_err(err)?;
        }
        tx.commit().map_err(err)?;
        drop(conn);
        for n in &env.roster {
            match roster::apply(&self.store, n) {
                Ok(roster::Applied::Known) => {}
                Ok(_) => got.roster += 1,
                Err(e) => refused.push(format!("a roster note from {from}: {e}")),
            }
        }
        if !fresh {
            // An older frame than one already read (a git drop left behind): its events were
            // checked by number; its leases could undo a release, so they are skipped.
            return Ok((got.events > 0 || got.roster > 0).then_some(got));
        }
        for c in &env.leases {
            if c.lease.holder.device != from {
                refused.push(format!(
                    "a lease {} came from {from} but names {}",
                    c.lease.id, c.lease.holder.device
                ));
                continue;
            }
            if lease::seen(&self.store, &c.lease.id)? {
                continue;
            }
            let repo = self
                .local_repo(&c.repo)?
                .unwrap_or_else(|| format!("{}@{from}", c.repo));
            match lease::receive(&self.store, &c.lease, &repo)? {
                Received::Accepted { .. } => got.leases += 1,
                Received::Again => {}
                Received::Refused(why) => refused.push(format!(
                    "a lease {} from {from}: {}",
                    c.lease.id,
                    why.words()
                )),
            }
        }
        for id in &env.released {
            if lease::ended_remote(&self.store, &from, id)? {
                got.released += 1;
            }
        }
        Ok(Some(got))
    }

    /// A repository's root commit: the same on every clone of it. Remembered per run.
    fn root(&self, repo: &str) -> Option<String> {
        if let Some(r) = self.roots.borrow().get(repo) {
            return r.clone();
        }
        let r = root_commit(Path::new(repo));
        self.roots.borrow_mut().insert(repo.to_owned(), r.clone());
        r
    }

    /// The repository on this machine with this root commit, if this hub knows one.
    fn local_repo(&self, root: &str) -> Result<Option<String>, String> {
        let mut known = self.repos.clone();
        let conn = self.store.open()?;
        for sql in [
            "SELECT DISTINCT repo FROM sessions",
            "SELECT DISTINCT repo FROM leases WHERE device = (SELECT value FROM meta WHERE key = 'device')",
        ] {
            let mut stmt = conn.prepare(sql).map_err(err)?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(err)?;
            known.extend(rows);
        }
        known.sort();
        known.dedup();
        Ok(known
            .into_iter()
            .find(|r| self.root(r).as_deref() == Some(root)))
    }
}

/// The trusted desktops other than this one, each with its newest public key (base64). A phone
/// (a scoped key) isn't a hub: it gets no hub frames (L5.14 gives it its own view).
fn roster(store: &Store) -> Result<BTreeMap<String, String>, String> {
    let conn = store.open()?;
    let me = store.device()?;
    let mut stmt = conn
        .prepare(
            "SELECT device, public FROM lease_keys WHERE removed = 0 AND scope = 'full' ORDER BY rowid",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(rows.into_iter().filter(|(d, _)| *d != me).collect())
}

fn ensure_peer(conn: &rusqlite::Connection, device: &str) -> Result<(), String> {
    conn.execute("INSERT OR IGNORE INTO peers (device) VALUES (?1)", [device])
        .map_err(err)?;
    Ok(())
}

/// The first commit of a repository's history (the smallest when there are several).
fn root_commit(git_dir: &Path) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg(format!("--git-dir={}", git_dir.display())).args([
        "rev-list",
        "--max-parents=0",
        "HEAD",
    ]);
    let out = crate::run_git(cmd, "rev-list", None).ok()?;
    out.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .min()
        .map(str::to_owned)
}

/// Every paired device this hub has a cursor for, and how sync with it stands.
pub fn peers(store: &Store) -> Result<Vec<PeerStatus>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    let trusted = roster(store)?;
    let conn = store.open()?;
    let mut stmt = conn
        .prepare(
            "SELECT device, route, sent_at, heard, seen_at, read_through, acked, gap FROM peers
             ORDER BY device",
        )
        .map_err(err)?;
    let mut out: Vec<PeerStatus> = stmt
        .query_map([], |r| {
            Ok(PeerStatus {
                device: r.get(0)?,
                route: r
                    .get::<_, Option<String>>(1)?
                    .and_then(|s| Route::parse(&s)),
                sent_at: r.get::<_, Option<i64>>(2)?.map(|n| n as u64),
                heard: r
                    .get::<_, Option<String>>(3)?
                    .and_then(|s| Route::parse(&s)),
                seen_at: r.get::<_, Option<i64>>(4)?.map(|n| n as u64),
                read_through: r.get::<_, i64>(5)? as u64,
                acked: r.get::<_, i64>(6)? as u64,
                gap: r.get::<_, i64>(7)? != 0,
            })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    out.retain(|p| trusted.contains_key(&p.device));
    for d in trusted.keys() {
        if !out.iter().any(|p| &p.device == d) {
            out.push(PeerStatus {
                device: d.clone(),
                route: None,
                sent_at: None,
                heard: None,
                seen_at: None,
                read_through: 0,
                acked: 0,
                gap: false,
            });
        }
    }
    out.sort_by(|a, b| a.device.cmp(&b.device));
    Ok(out)
}

/// The read view of another device's stream: its events after `after`, oldest first, up to
/// `limit`.
pub fn view(
    store: &Store,
    device: &str,
    after: u64,
    limit: usize,
) -> Result<Vec<StreamEvent>, String> {
    if !store.db().exists() {
        return Ok(Vec::new());
    }
    let conn = store.open()?;
    let mut stmt = conn
        .prepare(
            "SELECT json FROM remote_events WHERE device = ?1 AND seq > ?2 ORDER BY seq LIMIT ?3",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map(
            params![device, after as i64, limit.clamp(1, stream::PAGE) as i64],
            |r| r.get::<_, String>(0),
        )
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.into_iter()
        .map(|j| serde_json::from_str(&j).map_err(|e| format!("the read view: {e}")))
        .collect()
}

/// Forgets a device's cursors and read view (pairing again from nothing, or removal).
pub fn forget(store: &Store, device: &str) -> Result<(), String> {
    let conn = store.open()?;
    conn.execute("DELETE FROM peers WHERE device = ?1", [device])
        .map_err(err)?;
    conn.execute("DELETE FROM remote_events WHERE device = ?1", [device])
        .map_err(err)?;
    Ok(())
}
