//! The transport's links (Stage L item L5.9; plan 18 §6.5): each one way to hand a sealed frame to
//! another device. A link never sees inside a frame ([`crate::seal`]).
//!
//! - [`Direct`]: the local network or Tailscale, over TCP. A peer's addresses come in order, its
//!   local address first and its Tailscale address next. Finding them (pairing, L5.13, or a scan)
//!   is not this link's job.
//! - **iroh** between desktops: a seam only. Any [`Link`] whose route is [`Route::Iroh`] slots in
//!   between the direct link and the relay. The iroh crate is not added yet (see `transport.md`).
//! - [`RelayLink`]: the Synapse relay, hosted or on a home server, through a [`Mailbox`]. The relay
//!   server and its wire protocol are L5.10; it fills the seam with an HTTPS mailbox.
//! - [`MemoryNet`]: frames handed over in memory, for tests and for hubs in one process. It also
//!   records every frame that crossed, as a relay operator would see them.
//!
//! The git fallback is its own module, [`crate::gitdrop`].

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::seal::FRAME_MAX;
use crate::transport::{Link, Route};

/// The most frames a link holds for this device before it drops new ones.
pub const INBOX_MAX: usize = 1_024;
/// The most bytes a link holds for this device before it drops new frames: anyone on the network
/// can knock on the direct link, so what waits to be opened is bounded.
pub const INBOX_BYTES: usize = 64 * 1024 * 1024;
const CONNECT: Duration = Duration::from_millis(1_000);
const IO: Duration = Duration::from_millis(3_000);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

// ---- In memory.

#[derive(Default)]
struct Net {
    boxes: BTreeMap<String, Vec<Vec<u8>>>,
    down: bool,
    lose: usize,
    seen: Vec<Vec<u8>>,
    /// The pushes asked for: to whom, and the kind word (L5.14).
    notified: Vec<(String, String)>,
}

/// Frames handed over in memory between hubs in one process. Clones share one network.
#[derive(Clone, Default)]
pub struct MemoryNet {
    net: Arc<Mutex<Net>>,
}

impl MemoryNet {
    pub fn new() -> MemoryNet {
        MemoryNet::default()
    }

    /// A link on this network for the device `me`, standing in for `route`.
    pub fn link(&self, me: &str, route: Route) -> MemoryLink {
        MemoryLink {
            net: self.clone(),
            me: me.to_owned(),
            route,
        }
    }

    /// Takes the network down, or brings it back. Down, it neither takes nor gives frames; what it
    /// held waits.
    pub fn set_down(&self, down: bool) {
        lock(&self.net).down = down;
    }

    /// Loses the next `n` frames sent, as a bad network would.
    pub fn lose_next(&self, n: usize) {
        lock(&self.net).lose = n;
    }

    /// The pushes senders asked for, in order: to whom and the kind word, as a relay would send them.
    pub fn notified(&self) -> Vec<(String, String)> {
        lock(&self.net).notified.clone()
    }

    /// Every frame that crossed this network, in order: what its operator could see.
    pub fn captured(&self) -> Vec<Vec<u8>> {
        lock(&self.net).seen.clone()
    }

    fn put(&self, to: &str, frame: &[u8]) -> Result<(), String> {
        let mut n = lock(&self.net);
        if n.down {
            return Err("the network is down".to_owned());
        }
        n.seen.push(frame.to_vec());
        if n.lose > 0 {
            n.lose -= 1;
            return Ok(());
        }
        let b = n.boxes.entry(to.to_owned()).or_default();
        if b.len() < INBOX_MAX {
            b.push(frame.to_vec());
        }
        Ok(())
    }

    fn take_for(&self, me: &str) -> Result<Vec<Vec<u8>>, String> {
        let mut n = lock(&self.net);
        if n.down {
            return Err("the network is down".to_owned());
        }
        Ok(n.boxes.remove(me).unwrap_or_default())
    }
}

/// One device's link on a [`MemoryNet`].
pub struct MemoryLink {
    net: MemoryNet,
    me: String,
    route: Route,
}

impl Link for MemoryLink {
    fn route(&self) -> Route {
        self.route
    }

    fn send(&self, to: &str, frame: &[u8]) -> Result<(), String> {
        self.net.put(to, frame)
    }

    fn send_notify(&self, to: &str, frame: &[u8], kind: &str) -> Result<(), String> {
        if self.route == Route::Relay {
            Mailbox::put_notify(&self.net, to, frame, kind)
        } else {
            self.net.put(to, frame)
        }
    }

    fn take(&self) -> Result<Vec<Vec<u8>>, String> {
        self.net.take_for(&self.me)
    }
}

// ---- The relay's client side.

/// Which relay: Synapse's hosted one (D256) or the person's own home-server container (D258).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum RelayKind {
    Hosted,
    Home,
}

/// A store-and-forward mailbox on a relay: what the relay's client needs from it. TODO(L5.10):
/// the relay server defines the wire protocol and fills this with an HTTPS client. It only ever
/// receives sealed frames, so it holds no secret and sees no content.
pub trait Mailbox {
    /// Leaves a frame for `to`.
    fn put(&self, to: &str, frame: &[u8]) -> Result<(), String>;
    /// Takes every frame left for `me`.
    fn take(&self, me: &str) -> Result<Vec<Vec<u8>>, String>;
    /// Leaves a frame for `to` and asks the relay to push `to`'s phone a count of `kind` (L5.14:
    /// `approval`). The push says only the kind and a count. A mailbox with no push just leaves it.
    fn put_notify(&self, to: &str, frame: &[u8], kind: &str) -> Result<(), String> {
        let _ = kind;
        self.put(to, frame)
    }
}

impl Mailbox for MemoryNet {
    fn put(&self, to: &str, frame: &[u8]) -> Result<(), String> {
        MemoryNet::put(self, to, frame)
    }

    fn take(&self, me: &str) -> Result<Vec<Vec<u8>>, String> {
        self.take_for(me)
    }

    fn put_notify(&self, to: &str, frame: &[u8], kind: &str) -> Result<(), String> {
        MemoryNet::put(self, to, frame)?;
        lock(&self.net)
            .notified
            .push((to.to_owned(), kind.to_owned()));
        Ok(())
    }
}

/// The link through a relay.
pub struct RelayLink {
    me: String,
    kind: RelayKind,
    mailbox: Box<dyn Mailbox>,
}

impl RelayLink {
    pub fn new(me: &str, kind: RelayKind, mailbox: Box<dyn Mailbox>) -> RelayLink {
        RelayLink {
            me: me.to_owned(),
            kind,
            mailbox,
        }
    }

    pub fn kind(&self) -> RelayKind {
        self.kind
    }
}

impl Link for RelayLink {
    fn route(&self) -> Route {
        Route::Relay
    }

    fn send(&self, to: &str, frame: &[u8]) -> Result<(), String> {
        self.mailbox.put(to, frame)
    }

    fn send_notify(&self, to: &str, frame: &[u8], kind: &str) -> Result<(), String> {
        self.mailbox.put_notify(to, frame, kind)
    }

    fn take(&self) -> Result<Vec<Vec<u8>>, String> {
        self.mailbox.take(&self.me)
    }

    fn relay(&self) -> Option<RelayKind> {
        Some(self.kind)
    }
}

// ---- Directly: the local network or Tailscale.

/// The direct link: a TCP listener for frames from peers, and each peer's addresses to reach it.
/// Each frame goes as a 4-byte length and the frame; the receiver answers one byte when it has it.
pub struct Direct {
    addr: SocketAddr,
    book: Mutex<BTreeMap<String, Vec<SocketAddr>>>,
    inbox: Arc<Mutex<Vec<Vec<u8>>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Direct {
    /// Listens on `bind` (port 0 picks a free one).
    pub fn listen(bind: SocketAddr) -> Result<Direct, String> {
        let listener = TcpListener::bind(bind).map_err(|e| format!("listen on {bind}: {e}"))?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("listen on {bind}: {e}"))?;
        let inbox: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (inbox, stop) = (inbox.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((s, _)) => {
                            if let Some(f) = read_frame(s) {
                                let mut b = lock(&inbox);
                                let held: usize = b.iter().map(Vec::len).sum();
                                if b.len() < INBOX_MAX && held + f.len() <= INBOX_BYTES {
                                    b.push(f);
                                }
                            }
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(15)),
                    }
                }
            })
        };
        Ok(Direct {
            addr,
            book: Mutex::default(),
            inbox,
            stop,
            thread: Some(thread),
        })
    }

    /// Where this link listens.
    pub fn address(&self) -> SocketAddr {
        self.addr
    }

    /// A peer's addresses, tried in this order: its local network address first, then Tailscale.
    pub fn add_peer(&self, device: &str, addrs: &[SocketAddr]) {
        lock(&self.book).insert(device.to_owned(), addrs.to_vec());
    }
}

impl Drop for Direct {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn read_frame(mut s: TcpStream) -> Option<Vec<u8>> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(IO)).ok()?;
    s.set_write_timeout(Some(IO)).ok()?;
    let mut len = [0u8; 4];
    s.read_exact(&mut len).ok()?;
    let len = u32::from_be_bytes(len) as usize;
    if len == 0 || len > FRAME_MAX {
        return None;
    }
    let mut buf = vec![0u8; len];
    s.read_exact(&mut buf).ok()?;
    s.write_all(&[1]).ok()?;
    Some(buf)
}

fn write_frame(addr: &SocketAddr, frame: &[u8]) -> Result<(), String> {
    let mut s = TcpStream::connect_timeout(addr, CONNECT).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(IO)).map_err(|e| e.to_string())?;
    s.set_write_timeout(Some(IO)).map_err(|e| e.to_string())?;
    let len = u32::try_from(frame.len()).map_err(|_| "a frame is too large".to_owned())?;
    s.write_all(&len.to_be_bytes())
        .and_then(|_| s.write_all(frame))
        .map_err(|e| e.to_string())?;
    let mut ok = [0u8; 1];
    s.read_exact(&mut ok).map_err(|e| e.to_string())?;
    if ok[0] == 1 {
        Ok(())
    } else {
        Err("the peer didn't take the frame".to_owned())
    }
}

impl Link for Direct {
    fn route(&self) -> Route {
        Route::Direct
    }

    fn send(&self, to: &str, frame: &[u8]) -> Result<(), String> {
        let addrs = lock(&self.book).get(to).cloned().unwrap_or_default();
        if addrs.is_empty() {
            return Err("no address known".to_owned());
        }
        let mut last = String::new();
        for a in &addrs {
            match write_frame(a, frame) {
                Ok(()) => return Ok(()),
                Err(e) => last = format!("{a}: {e}"),
            }
        }
        Err(last)
    }

    fn take(&self) -> Result<Vec<Vec<u8>>, String> {
        Ok(std::mem::take(&mut *lock(&self.inbox)))
    }
}
