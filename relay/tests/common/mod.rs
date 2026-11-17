//! Shared test parts: a relay on loopback, devices with real hub keys, a fake push service and a
//! traffic capture. Everything runs offline on 127.0.0.1.

#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sy_hub::lease;
use sy_hub::registry::Store;
use sy_hub::seal::{self, LinkKey};
use sy_hub::stream::InterimKey;
use sy_relay::client::Client;
use sy_relay::server::{Config, Relay};

pub fn config(dir: &Path) -> Config {
    Config {
        data: dir.to_path_buf(),
        listen: SocketAddr::from(([127, 0, 0, 1], 0)),
        push_hosts: vec!["127.0.0.1".to_owned()],
        push_insecure: true,
        threads: 4,
        ..Config::default()
    }
}

pub fn relay_with(f: impl FnOnce(&mut Config)) -> (tempfile::TempDir, Relay) {
    let d = tempfile::tempdir().unwrap();
    let mut c = config(d.path());
    f(&mut c);
    (d, Relay::start(c).unwrap())
}

/// A device: a hub with its own key, as the hub makes it.
pub struct Dev {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub id: String,
    pub public: String,
}

pub fn dev() -> Dev {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path());
    let id = store.device().unwrap();
    let (_, public) = lease::device_key(&store).unwrap();
    Dev {
        dir,
        store,
        id,
        public,
    }
}

impl Dev {
    pub fn client(&self, url: &str) -> Client {
        Client::new(
            url,
            &self.id,
            &self.public,
            Box::new(InterimKey::load(&self.store).unwrap()),
        )
        .unwrap()
    }

    pub fn link_key(&self) -> LinkKey {
        LinkKey::load(&self.store).unwrap()
    }

    pub fn link_public(&self) -> [u8; 32] {
        seal::peer_public(&self.public).unwrap()
    }

    /// The device's private key seed, as the hub keeps it on disk.
    pub fn secret_hex(&self) -> String {
        std::fs::read_to_string(self.dir.path().join(sy_hub::device_key::FILE))
            .unwrap()
            .trim()
            .to_owned()
    }

    /// Seals `plain` for `to`.
    pub fn seal_for(&self, to: &Dev, plain: &[u8]) -> Vec<u8> {
        seal::seal(&self.link_key(), &self.id, &to.id, &to.link_public(), plain).unwrap()
    }

    pub fn open(&self, from: &Dev, frame: &[u8]) -> Vec<u8> {
        let p = from.link_public();
        seal::open(&self.link_key(), &self.id, frame, |d| {
            (d == from.id).then_some(p)
        })
        .unwrap()
        .1
    }
}

/// A workspace on `url` with `devs[0]` as its maker and every other device admitted. Returns each
/// device's client in it.
pub fn workspace(url: &str, devs: &[&Dev]) -> Vec<Client> {
    let ws = devs[0].client(url).create(None).unwrap();
    let first = devs[0].client(url).in_workspace(&ws);
    for d in &devs[1..] {
        assert!(first.admit(&d.id, &d.public).unwrap());
    }
    devs.iter()
        .map(|d| d.client(url).in_workspace(&ws))
        .collect()
}

pub fn status(e: &str) -> u16 {
    e.split(':').next().unwrap().parse().unwrap_or(0)
}

// ---- A fake push service.

#[derive(Debug, Clone)]
pub struct Pushed {
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Pushed {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// A push service on loopback that records every push and answers `status`.
pub struct FakePush {
    pub addr: SocketAddr,
    pub got: Arc<Mutex<Vec<Pushed>>>,
    pub status: Arc<AtomicU16>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl FakePush {
    pub fn start() -> FakePush {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = server.server_addr().to_ip().unwrap();
        let got: Arc<Mutex<Vec<Pushed>>> = Arc::default();
        let status = Arc::new(AtomicU16::new(201));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (got, status, stop) = (got.clone(), status.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    if let Ok(Some(mut req)) = server.recv_timeout(Duration::from_millis(50)) {
                        let mut body = Vec::new();
                        req.as_reader().read_to_end(&mut body).unwrap();
                        got.lock().unwrap().push(Pushed {
                            path: req.url().to_owned(),
                            headers: req
                                .headers()
                                .iter()
                                .map(|h| (h.field.to_string(), h.value.to_string()))
                                .collect(),
                            body,
                        });
                        let code = status.load(Ordering::Relaxed);
                        let _ = req.respond(tiny_http::Response::empty(code));
                    }
                }
            })
        };
        FakePush {
            addr,
            got,
            status,
            stop,
            thread: Some(thread),
        }
    }

    /// Waits up to two seconds for `n` pushes.
    pub fn wait_for(&self, n: usize) -> Vec<Pushed> {
        for _ in 0..200 {
            if self.got.lock().unwrap().len() >= n {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.got.lock().unwrap().clone()
    }
}

impl Drop for FakePush {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A browser's push subscription keys.
pub struct Browser {
    pub secret: p256::SecretKey,
    pub auth: [u8; 16],
}

impl Browser {
    pub fn new() -> Browser {
        let mut auth = [0u8; 16];
        getrandom::fill(&mut auth).unwrap();
        Browser {
            secret: sy_relay::push::new_secret().unwrap(),
            auth,
        }
    }

    pub fn subscription(&self, endpoint: &str) -> sy_relay::proto::Subscription {
        use base64::Engine;
        let b = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        sy_relay::proto::Subscription {
            endpoint: endpoint.to_owned(),
            p256dh: b.encode(sy_relay::push::public_bytes(&self.secret.public_key())),
            auth: b.encode(self.auth),
        }
    }

    pub fn read(&self, p: &Pushed) -> Vec<u8> {
        sy_relay::push::decrypt(&self.secret, &self.auth, &p.body).unwrap()
    }
}

// ---- A traffic capture: a TCP relay in front of a server that keeps every byte both ways.

pub struct Capture {
    pub addr: SocketAddr,
    pub bytes: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
}

impl Capture {
    pub fn front(target: SocketAddr) -> Capture {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        l.set_nonblocking(true).unwrap();
        let bytes: Arc<Mutex<Vec<u8>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        {
            let (bytes, stop) = (bytes.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match l.accept() {
                        Ok((inbound, _)) => {
                            inbound.set_nonblocking(false).unwrap();
                            let outbound = TcpStream::connect(target).unwrap();
                            pipe(
                                inbound.try_clone().unwrap(),
                                outbound.try_clone().unwrap(),
                                &bytes,
                            );
                            pipe(outbound, inbound, &bytes);
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(5)),
                    }
                }
            });
        }
        Capture { addr, bytes, stop }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn seen(&self) -> Vec<u8> {
        self.bytes.lock().unwrap().clone()
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn pipe(mut from: TcpStream, mut to: TcpStream, log: &Arc<Mutex<Vec<u8>>>) {
    let log = log.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 16 * 1024];
        loop {
            match from.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let _ = to.shutdown(std::net::Shutdown::Write);
                    return;
                }
                Ok(n) => {
                    log.lock().unwrap().extend_from_slice(&buf[..n]);
                    if to.write_all(&buf[..n]).is_err() {
                        return;
                    }
                }
            }
        }
    });
}

// ---- git.

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}
