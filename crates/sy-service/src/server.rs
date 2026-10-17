//! The local API's transport (D96): who may connect, and how lines move.
//!
//! - **Mac and Linux:** a Unix socket in a folder only you can open (0700), the socket itself
//!   0600, and each connection's peer credentials must be your own user. Anything else is closed
//!   before a byte is read.
//! - **Windows:** a named pipe whose access list names only you and which refuses remote clients,
//!   with each client process checked; its calls live in `sy-os` (D92).
//! - **Each connection has one writer,** fed by a channel, so answers and pushed events never
//!   interleave inside a line.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::api::{self, Session, Shared};

/// Where the socket lives, under the app's data folder.
pub fn socket_path(data: &Path) -> PathBuf {
    data.join("run").join("service.sock")
}

/// The running API. Dropping it leaves the listener thread to end with the program.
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

/// Serves one connection: reads requests, answers them, and registers it for events once it
/// subscribes.
fn connection<S: std::io::Read + Write + Send + 'static>(
    shared: Arc<Shared>,
    subscribers: Arc<Mutex<Vec<Sender<String>>>>,
    read: S,
    mut write: S,
) {
    let (tx, rx) = channel::<String>();
    std::thread::spawn(move || {
        for line in rx {
            if writeln!(write, "{line}")
                .and_then(|()| write.flush())
                .is_err()
            {
                break;
            }
        }
    });
    let mut session = Session::default();
    for line in BufReader::new(read).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let was = session.subscribed;
        if let Some(answer) = api::handle_line(&shared, &mut session, &line)
            && tx.send(answer).is_err()
        {
            break;
        }
        if session.subscribed
            && !was
            && let Ok(mut subs) = subscribers.lock()
        {
            subs.push(tx.clone());
        }
    }
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    use super::*;

    /// The connecting process runs as this user.
    pub fn same_user(stream: &UnixStream) -> bool {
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
                let (shared, subs) = (shared.clone(), subs.clone());
                std::thread::spawn(move || connection(shared, subs, stream, write));
            }
        });
        Ok(Server {
            path: path.to_path_buf(),
            subscribers,
        })
    }

    pub fn connect(path: &Path) -> Result<(UnixStream, UnixStream), String> {
        let s = UnixStream::connect(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let w = s.try_clone().map_err(|e| e.to_string())?;
        Ok((s, w))
    }
}

/// Starts serving the API at `path`.
pub fn start(shared: Arc<Shared>, path: &Path) -> Result<Server, String> {
    #[cfg(unix)]
    return unix::start(shared, path);
    #[cfg(not(unix))]
    {
        let _ = (shared, path);
        Err("the local API's named pipe comes with sy-os (Stage 2 item 4)".into())
    }
}

/// A client of the API: the app, the CLI, tests.
pub struct Client {
    reader: BufReader<Box<dyn std::io::Read + Send>>,
    writer: Box<dyn Write + Send>,
    next: u64,
}

impl Client {
    /// Connects and says hello.
    pub fn connect(path: &Path, client: &str) -> Result<Client, String> {
        #[cfg(unix)]
        let (r, w) = unix::connect(path)?;
        #[cfg(not(unix))]
        let (r, w): (std::fs::File, std::fs::File) = {
            let _ = path;
            return Err("the local API's named pipe comes with sy-os (Stage 2 item 4)".into());
        };
        let mut c = Client {
            reader: BufReader::new(Box::new(r)),
            writer: Box::new(w),
            next: 0,
        };
        c.call("hello", json!({"api": api::VERSION, "client": client}))?;
        Ok(c)
    }

    /// One request, and its answer. Events that arrive meanwhile are skipped.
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
