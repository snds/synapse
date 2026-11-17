//! The local API's transport (D96, threat T10): who may connect, and how lines move.
//!
//! - **Mac and Linux:** a Unix socket in a folder only you can open (0700), the socket itself
//!   0600, and each connection's peer credentials must be your own user. A connection that fails
//!   is closed before a byte is read.
//! - **Windows:** a named pipe (`sy_os::pipe`, D92) whose access list names only you, which
//!   refuses remote clients, and whose first instance claims the name; each client process must
//!   run as you.
//! - **Request, then answer.** A connection answers each request before reading the next. Once it
//!   subscribes, it stops reading and only receives events. (A synchronous Windows pipe runs one
//!   read or write at a time, so a connection never reads and writes at once.)

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::api::{self, Session, Shared};

/// Where the socket lives, under the app's data folder. On Windows the pipe's name comes from it.
pub fn socket_path(data: &Path) -> PathBuf {
    data.join("run").join("service.sock")
}

/// The running API.
pub struct Server {
    pub path: PathBuf,
    subscribers: Arc<Mutex<Vec<Sender<String>>>>,
}

impl Server {
    /// Sends an event to every subscribed connection, dropping the ones that closed.
    pub fn broadcast(&self, kind: &str, data: Value) {
        let line = api::event(kind, data);
        if let Ok(mut subs) = self.subscribers.lock() {
            subs.retain(|s| s.send(line.clone()).is_ok());
        }
    }
}

/// Serves one connection: request, then answer, until it subscribes; then events only.
fn connection(
    shared: Arc<Shared>,
    subscribers: Arc<Mutex<Vec<Sender<String>>>>,
    peer_pid: Option<i32>,
    read: impl Read,
    mut write: impl Write,
) {
    let mut session = Session {
        peer_pid,
        ..Session::default()
    };
    let mut lines = BufReader::new(read).lines();
    while let Some(Ok(line)) = lines.next() {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = api::handle_line(&shared, &mut session, &line)
            && writeln!(write, "{answer}")
                .and_then(|()| write.flush())
                .is_err()
        {
            return;
        }
        if session.subscribed {
            let (tx, rx) = channel::<String>();
            if let Ok(mut subs) = subscribers.lock() {
                subs.push(tx);
            }
            for event in rx {
                if writeln!(write, "{event}")
                    .and_then(|()| write.flush())
                    .is_err()
                {
                    return;
                }
            }
            return;
        }
    }
}

#[cfg(unix)]
mod transport {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    use super::*;

    /// The connecting process runs as this user.
    fn same_user(stream: &UnixStream) -> bool {
        let me = nix::unistd::Uid::current();
        #[cfg(any(
            target_os = "macos",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd"
        ))]
        {
            nix::unistd::getpeereid(stream).is_ok_and(|(uid, _)| uid == me)
        }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
                .is_ok_and(|c| c.uid() == me.as_raw())
        }
    }

    /// The connecting process's id, for the guard's check that only the app answers (L1.6).
    fn peer_pid(stream: &UnixStream) -> Option<i32> {
        #[cfg(target_os = "macos")]
        {
            nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::LocalPeerPid).ok()
        }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
                .ok()
                .map(|c| c.pid())
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "android")))]
        {
            let _ = stream;
            None
        }
    }

    pub fn start(shared: Arc<Shared>, path: &Path) -> Result<Server, String> {
        let dir = path.parent().ok_or("no folder for the socket")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
        // A socket left by a copy that crashed. Only one copy runs (the service's lock), so
        // nothing is listening on it.
        let _ = std::fs::remove_file(path);
        let listener = UnixListener::bind(path).map_err(|e| format!("{}: {e}", path.display()))?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
        let subscribers: Arc<Mutex<Vec<Sender<String>>>> = Arc::default();
        let subs = subscribers.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if !same_user(&stream) {
                    continue; // dropped: closed before anything is read
                }
                let Ok(write) = stream.try_clone() else {
                    continue;
                };
                let pid = peer_pid(&stream);
                let (shared, subs) = (shared.clone(), subs.clone());
                std::thread::spawn(move || connection(shared, subs, pid, stream, write));
            }
        });
        Ok(Server {
            path: path.to_path_buf(),
            subscribers,
        })
    }

    pub type Stream = UnixStream;

    pub fn connect(path: &Path) -> Result<(Stream, Stream), String> {
        let s = UnixStream::connect(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let w = s.try_clone().map_err(|e| e.to_string())?;
        Ok((s, w))
    }
}

#[cfg(windows)]
mod transport {
    use std::fs::File;
    use std::time::{Duration, Instant};

    use super::*;

    /// The pipe's name: one per user, from the data folder's path.
    pub fn pipe_name(path: &Path) -> String {
        let key = blake3::hash(path.as_os_str().as_encoded_bytes()).to_hex();
        format!(r"\\.\pipe\design.snds.sy-{}", &key[..16])
    }

    pub fn start(shared: Arc<Shared>, path: &Path) -> Result<Server, String> {
        let name = pipe_name(path);
        // The first instance claims the name, so nothing else can pose as the service.
        let mut pipe = sy_os::pipe::create(&name, true).map_err(|e| format!("{name}: {e}"))?;
        let subscribers: Arc<Mutex<Vec<Sender<String>>>> = Arc::default();
        let subs = subscribers.clone();
        std::thread::spawn(move || {
            loop {
                let checked = sy_os::pipe::accept(&pipe);
                // Another instance is ready before this one is served.
                let next = match sy_os::pipe::create(&name, false) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("sy-service: {name}: {e}");
                        return;
                    }
                };
                let served = std::mem::replace(&mut pipe, next);
                if matches!(checked, Ok(true))
                    && let Ok(write) = served.try_clone()
                {
                    let (shared, subs) = (shared.clone(), subs.clone());
                    std::thread::spawn(move || connection(shared, subs, None, served, write));
                }
            }
        });
        Ok(Server {
            path: path.to_path_buf(),
            subscribers,
        })
    }

    pub type Stream = File;

    /// Opens the pipe, waiting briefly while every instance is busy or the service is starting.
    pub fn connect(path: &Path) -> Result<(Stream, Stream), String> {
        let name = pipe_name(path);
        let start = Instant::now();
        loop {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&name)
            {
                Ok(f) => {
                    let w = f.try_clone().map_err(|e| e.to_string())?;
                    return Ok((f, w));
                }
                // 231: all instances are busy.
                Err(e)
                    if e.raw_os_error() == Some(231)
                        && start.elapsed() < Duration::from_secs(2) =>
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => return Err(format!("{name}: {e}")),
            }
        }
    }
}

/// Starts serving the API at `path`.
pub fn start(shared: Arc<Shared>, path: &Path) -> Result<Server, String> {
    transport::start(shared, path)
}

/// A client of the API: the app, the CLI, tests.
pub struct Client {
    reader: BufReader<transport::Stream>,
    writer: transport::Stream,
    next: u64,
}

impl Client {
    /// Connects and says hello.
    pub fn connect(path: &Path, client: &str) -> Result<Client, String> {
        let (r, w) = transport::connect(path)?;
        let mut c = Client {
            reader: BufReader::new(r),
            writer: w,
            next: 0,
        };
        c.call("hello", json!({"api": api::VERSION, "client": client}))?;
        Ok(c)
    }

    /// One request, and its answer.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.writer, "{line}")
            .and_then(|()| self.writer.flush())
            .map_err(|e| e.to_string())?;
        loop {
            let mut buf = String::new();
            if self.reader.read_line(&mut buf).map_err(|e| e.to_string())? == 0 {
                return Err("the service closed the connection".into());
            }
            let msg: Value = serde_json::from_str(&buf).map_err(|e| e.to_string())?;
            if msg["id"] != json!(id) {
                continue;
            }
            if let Some(e) = msg.get("error") {
                return Err(e["message"].as_str().unwrap_or("error").to_owned());
            }
            return Ok(msg["result"].clone());
        }
    }

    /// Subscribes, then hands each event (kind, data) to `on_event` until the connection closes.
    /// The connection carries only events from then on.
    pub fn events(mut self, mut on_event: impl FnMut(&str, &Value)) -> Result<(), String> {
        self.call("subscribe", Value::Null)?;
        loop {
            let mut buf = String::new();
            if self.reader.read_line(&mut buf).map_err(|e| e.to_string())? == 0 {
                return Ok(());
            }
            let msg: Value = serde_json::from_str(&buf).map_err(|e| e.to_string())?;
            if msg["method"] == "event" {
                let p = &msg["params"];
                on_event(p["kind"].as_str().unwrap_or(""), &p["data"]);
            }
        }
    }
}
