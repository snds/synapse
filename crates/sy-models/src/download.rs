//! The pinned download: one fixed address, resumed with a `Range` request, checked against the
//! SHA-256 built into the app, written to `<file>.part` and renamed into place only once it checks
//! out. A wrong hash deletes the partial file.

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::ops::ControlFlow;
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::{ModelRecord, ModelSpec, Models, Status};

const CHUNK: usize = 64 * 1024;

/// How far a download has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
}

#[derive(Debug)]
pub enum DownloadError {
    /// The app was built without this model's hash: it is never fetched unchecked.
    NotPinned,
    /// The address isn't `https` (only a loopback address may be plain `http`).
    NotHttps(String),
    /// The connection failed or broke. What arrived is kept, and the next try resumes.
    Network(String),
    /// The server answered with something other than the file.
    Status(u16),
    /// The server sent more than the model's size. The partial file is deleted.
    TooLarge,
    /// The connection ended before the whole file arrived. What arrived is kept.
    Incomplete {
        got: u64,
        expected: u64,
    },
    /// The file isn't the one the app was built for. It is deleted.
    HashMismatch {
        expected: String,
        got: String,
    },
    /// The progress callback asked to stop. What arrived is kept.
    Stopped,
    Io(io::Error),
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPinned => write!(f, "this build has no checked hash for the model yet"),
            Self::NotHttps(url) => write!(f, "refused a download that isn't https: {url}"),
            Self::Network(e) => write!(f, "the download broke off: {e}"),
            Self::Status(code) => write!(f, "the server answered {code} instead of the file"),
            Self::TooLarge => write!(f, "the server sent more than the model's size"),
            Self::Incomplete { got, expected } => {
                write!(f, "the download stopped at {got} of {expected} bytes")
            }
            Self::HashMismatch { .. } => write!(
                f,
                "the downloaded file isn't the one this app was built for, so it was deleted"
            ),
            Self::Stopped => write!(f, "the download was stopped"),
            Self::Io(e) => write!(f, "couldn't write the model file: {e}"),
        }
    }
}

impl std::error::Error for DownloadError {}

impl From<io::Error> for DownloadError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl Models {
    /// Download a model, or finish one that broke off. `progress` is called after each chunk; it
    /// returns `ControlFlow::Break(())` to stop (what arrived is kept for the next try).
    ///
    /// A model already ready is returned as it is, without touching the network.
    pub fn download(
        &self,
        spec: &ModelSpec,
        progress: &mut dyn FnMut(Progress) -> ControlFlow<()>,
    ) -> Result<ModelRecord, DownloadError> {
        if !spec.is_pinned() {
            return Err(DownloadError::NotPinned);
        }
        let loopback = check_address(&spec.url)?;
        std::fs::create_dir_all(self.dir())?;

        let rec = self.record(&spec.id)?;
        if rec.status == Status::Ready && self.file_path(spec).is_file() {
            return Ok(rec);
        }

        let part = self.partial_path(spec);
        let have = file_len(&part);
        self.update(&spec.id, |rec| {
            rec.status = Status::Downloading;
            rec.bytes = have;
            rec.error = None;
        })?;

        match fetch(spec, &part, loopback, progress) {
            Ok(sha) => {
                let file = self.file_path(spec);
                std::fs::rename(&part, &file)?;
                let now = chrono::Utc::now();
                Ok(self.update(&spec.id, |rec| {
                    *rec = ModelRecord {
                        status: Status::Ready,
                        bytes: spec.size,
                        sha256: Some(sha),
                        downloaded_at: Some(now),
                        last_used: Some(now),
                        error: None,
                        removed: rec.removed.take(),
                    };
                })?)
            }
            Err(e) => {
                let bytes = file_len(&part);
                let status = match e {
                    DownloadError::Stopped => Status::Absent,
                    _ => Status::Failed,
                };
                let message = match e {
                    DownloadError::Stopped => None,
                    _ => Some(e.to_string()),
                };
                self.update(&spec.id, |rec| {
                    rec.status = status;
                    rec.bytes = bytes;
                    rec.error = message;
                })?;
                Err(e)
            }
        }
    }
}

/// `https` anywhere; plain `http` only to this machine. Returns whether it is this machine.
fn check_address(url: &str) -> Result<bool, DownloadError> {
    if url.starts_with("https://") {
        return Ok(false);
    }
    let host = url
        .strip_prefix("http://")
        .and_then(|rest| rest.split('/').next())
        .map(|authority| match authority.rsplit_once(':') {
            Some((h, port)) if port.bytes().all(|b| b.is_ascii_digit()) => h,
            _ => authority,
        });
    match host {
        Some("127.0.0.1" | "localhost" | "[::1]") => Ok(true),
        _ => Err(DownloadError::NotHttps(url.to_owned())),
    }
}

fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// Bring `part` up to the whole file and check it. Returns the checked hash, lower-case hex.
fn fetch(
    spec: &ModelSpec,
    part: &Path,
    loopback: bool,
    progress: &mut dyn FnMut(Progress) -> ControlFlow<()>,
) -> Result<String, DownloadError> {
    let mut have = file_len(part);
    if have > spec.size {
        std::fs::remove_file(part)?;
        have = 0;
    }
    let mut hasher = Sha256::new();
    if have > 0 {
        hash_file(part, &mut hasher)?;
    }

    // Two tries at most: a server that refuses the range (416, or a range starting elsewhere)
    // gets one fresh request for the whole file.
    let mut tries = 0;
    while have < spec.size {
        tries += 1;
        let agent = agent(loopback);
        let mut req = agent.get(&spec.url);
        if have > 0 {
            req = req.header("Range", format!("bytes={have}-"));
        }
        let resp = req
            .call()
            .map_err(|e| DownloadError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let starts_at = match status {
            200 => 0,
            206 => range_start(&resp).unwrap_or(u64::MAX),
            416 => u64::MAX,
            code => return Err(DownloadError::Status(code)),
        };
        if starts_at != have {
            if starts_at == 0 {
                // The whole file again: start over.
                have = 0;
                hasher = Sha256::new();
            } else if tries < 2 {
                std::fs::remove_file(part)?;
                have = 0;
                hasher = Sha256::new();
                continue;
            } else {
                return Err(DownloadError::Status(status));
            }
        }

        let mut out = OpenOptions::new()
            .create(true)
            .write(true)
            .append(have > 0)
            .truncate(have == 0)
            .open(part)?;
        let mut body = resp.into_body().into_reader();
        let mut buf = vec![0u8; CHUNK];
        loop {
            let n = match body.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    out.sync_all()?;
                    return Err(DownloadError::Network(e.to_string()));
                }
            };
            if have + n as u64 > spec.size {
                drop(out);
                std::fs::remove_file(part)?;
                return Err(DownloadError::TooLarge);
            }
            out.write_all(&buf[..n])?;
            hasher.update(&buf[..n]);
            have += n as u64;
            if progress(Progress {
                done: have,
                total: spec.size,
            })
            .is_break()
            {
                out.sync_all()?;
                return Err(DownloadError::Stopped);
            }
        }
        out.sync_all()?;
        if have < spec.size {
            return Err(DownloadError::Incomplete {
                got: have,
                expected: spec.size,
            });
        }
    }

    let got = hex(&hasher.finalize());
    if !got.eq_ignore_ascii_case(&spec.sha256) {
        std::fs::remove_file(part)?;
        return Err(DownloadError::HashMismatch {
            expected: spec.sha256.to_ascii_lowercase(),
            got,
        });
    }
    Ok(got)
}

fn agent(loopback: bool) -> ureq::Agent {
    let cfg = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .https_only(!loopback)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .user_agent(concat!("synapse-models/", env!("CARGO_PKG_VERSION")));
    // A proxy never sees a download to this machine.
    let cfg = if loopback { cfg.proxy(None) } else { cfg };
    cfg.build().into()
}

/// The first byte of a `Content-Range: bytes <start>-<end>/<total>` answer.
fn range_start(resp: &ureq::http::Response<ureq::Body>) -> Option<u64> {
    let v = resp.headers().get("content-range")?.to_str().ok()?;
    v.strip_prefix("bytes ")?
        .split('-')
        .next()?
        .trim()
        .parse()
        .ok()
}

fn hash_file(path: &Path, hasher: &mut Sha256) -> io::Result<()> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        hasher.update(&buf[..n]);
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_this_machine() {
        assert!(!check_address("https://example.com/m.gguf").unwrap());
        assert!(check_address("http://127.0.0.1:8080/m").unwrap());
        assert!(check_address("http://localhost/m").unwrap());
        assert!(check_address("http://[::1]:9/m").unwrap());
        assert!(check_address("http://example.com/m").is_err());
        assert!(check_address("http://127.0.0.1.evil.com/m").is_err());
        assert!(check_address("ftp://127.0.0.1/m").is_err());
    }
}
