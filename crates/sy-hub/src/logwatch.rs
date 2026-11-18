//! Log watching (Stage L item L5.3, plan 18 §6.2 and T5, security review LS8): the hub sees
//! sessions in agent apps that have no hooks, or whose hooks aren't installed, by looking at the
//! session logs those apps keep on this machine.
//!
//! **It takes identity, paths and timings, and nothing else.** From each log it keeps:
//!
//! - **identity:** the app, and the app's own session id;
//! - **the path** the session works in;
//! - **timings:** when the log was last written, and when the session began, when the log says.
//!
//! How that holds:
//!
//! - **Only fresh logs are opened.** A log not written in the last [`FRESH_S`] is looked at by its
//!   time alone and never opened.
//! - **Only the head is read**, at most [`HEAD_LINES`] lines and [`HEAD_BYTES`] bytes, and each line
//!   is read into a type that has only those fields. Every other field, the prompts and the replies
//!   among them, is skipped by the parser and never kept.
//! - **What is kept is checked.** An id is letters, digits and dashes. A path is absolute and is a
//!   folder on this machine. A time is a number. Anything else drops the log: free text from a log
//!   can't reach the hub's state.
//! - **Cursor's chat database is never opened.** Only its file time is read, and the folder from
//!   `workspace.json`.
//! - **Local only.** It reads this machine's own files and sends nothing. A log that is a link is
//!   skipped. What reaches the hub is the same record a hook makes.
//! - **Off per app.** [`switch`] turns an app off; an off app's logs aren't looked at. A settings
//!   file that can't be read turns every app off.
//!
//! The hub's registry takes it from there: a session the logs show is begun, or renewed, through
//! [`registry::begin`] and [`registry::heartbeat`], with the id its hook would use. So a session
//! seen both ways is one session.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::registry::{self, Begin, QUIET_S, Store, now};

/// The apps whose logs it reads.
pub const SURFACES: [&str; 3] = ["claude-code", "codex", "cursor"];
/// A log written within this long counts as a live session; older ones are never opened.
pub const FRESH_S: u64 = QUIET_S;
/// At most this many lines are read from the head of a log.
pub const HEAD_LINES: usize = 50;
/// At most this many bytes are read from a log, in all.
pub const HEAD_BYTES: u64 = 4 * 1024 * 1024;
/// The settings file, in the hub's folder.
pub const SETTINGS: &str = "logwatch.json";

/// Where each app keeps its session logs. `None` leaves that app out.
#[derive(Debug, Clone, Default)]
pub struct Roots {
    /// Claude Code: `~/.claude/projects/<folder>/<session>.jsonl`.
    pub claude_code: Option<PathBuf>,
    /// Codex: `~/.codex/sessions/YYYY/MM/DD/rollout-…-<session>.jsonl`.
    pub codex: Option<PathBuf>,
    /// Cursor: its `workspaceStorage` folder, one folder per open project.
    pub cursor: Option<PathBuf>,
}

impl Roots {
    /// The usual places on this machine, honouring `CLAUDE_CONFIG_DIR` and `CODEX_HOME`.
    pub fn for_this_machine() -> Roots {
        let base = directories::BaseDirs::new();
        let home = base.as_ref().map(|b| b.home_dir().to_path_buf());
        let env_dir = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Roots {
            claude_code: env_dir("CLAUDE_CONFIG_DIR")
                .or_else(|| home.as_ref().map(|h| h.join(".claude")))
                .map(|d| d.join("projects")),
            codex: env_dir("CODEX_HOME")
                .or_else(|| home.as_ref().map(|h| h.join(".codex")))
                .map(|d| d.join("sessions")),
            cursor: base.as_ref().map(|b| {
                b.config_dir()
                    .join("Cursor")
                    .join("User")
                    .join("workspaceStorage")
            }),
        }
    }

    fn of(&self, surface: &str) -> Option<&Path> {
        match surface {
            "claude-code" => self.claude_code.as_deref(),
            "codex" => self.codex.as_deref(),
            "cursor" => self.cursor.as_deref(),
            _ => None,
        }
    }
}

/// Which apps are switched off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub off: BTreeSet<String>,
}

impl Settings {
    pub fn on(&self, surface: &str) -> bool {
        !self.off.contains(surface)
    }

    fn all_off() -> Settings {
        Settings {
            off: SURFACES.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

/// The settings in the hub's folder. None saved: every app on. A file that can't be read: every
/// app off, so a damaged file never widens what is read.
pub fn settings(store: &Store) -> Settings {
    match std::fs::read_to_string(store.dir().join(SETTINGS)) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| Settings::all_off()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(_) => Settings::all_off(),
    }
}

/// Turns log watching on or off for one app, and returns the settings now saved.
pub fn switch(store: &Store, surface: &str, on: bool) -> Result<Settings, String> {
    if !SURFACES.contains(&surface) {
        return Err(format!(
            "{surface}: log watching knows {}",
            SURFACES.join(", ")
        ));
    }
    let mut s = settings(store);
    if on {
        s.off.remove(surface);
    } else {
        s.off.insert(surface.to_owned());
    }
    std::fs::create_dir_all(store.dir()).map_err(|e| format!("{}: {e}", store.dir().display()))?;
    let path = store.dir().join(SETTINGS);
    let tmp = store.dir().join(format!("{SETTINGS}.tmp"));
    let text = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(s)
}

/// A session a log shows: identity, path and timings only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    /// `claude-code`, `codex` or `cursor`.
    pub surface: String,
    /// The hub's id for it: `cc-<id>` and `cx-<id>`, the same ones the app's hook uses (so a
    /// session seen both ways is one session), or `cursor-<folder hash>`, one per Cursor folder,
    /// since Cursor's files name no chat.
    pub id: String,
    /// The folder it works in.
    pub dir: PathBuf,
    /// When it began, in seconds since 1970, when the log says.
    pub started: Option<u64>,
    /// When its log was last written.
    pub last: u64,
}

/// The sessions the logs show as live at `now`, from the apps switched on.
pub fn seen(roots: &Roots, settings: &Settings, now: u64) -> Vec<Seen> {
    let mut out = Vec::new();
    for surface in SURFACES {
        if !settings.on(surface) {
            continue;
        }
        let Some(root) = roots.of(surface) else {
            continue;
        };
        match surface {
            "claude-code" => claude_code(root, now, &mut out),
            "codex" => codex(root, now, &mut out),
            _ => cursor(root, now, &mut out),
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// What one look did with a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub surface: String,
    pub id: String,
    /// `begun`, `renewed`, `unchanged` or `skipped`.
    pub action: String,
    /// For `skipped` and `unchanged`: why, in a few words.
    pub why: Option<String>,
}

/// What one look found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Look {
    /// The apps switched off.
    pub off: Vec<String>,
    pub outcomes: Vec<Outcome>,
}

/// Looks at the logs once and brings the registry up to date: a session it doesn't have is begun;
/// one whose log was written since its last heartbeat is renewed; one that ended is begun again only
/// when its log was written after it ended. Sessions are never ended here: the registry's own
/// timers let a silent one go quiet, then lost.
pub fn look(store: &Store, roots: &Roots) -> Result<Look, String> {
    let s = settings(store);
    let at = now();
    let found = seen(roots, &s, at);
    let mut out = Look {
        off: SURFACES
            .iter()
            .filter(|x| !s.on(x))
            .map(|x| (*x).to_owned())
            .collect(),
        outcomes: Vec::new(),
    };
    if found.is_empty() {
        return Ok(out);
    }
    let r = store.read()?;
    for f in found {
        let outcome = |action: &str, why: Option<&str>| Outcome {
            surface: f.surface.clone(),
            id: f.id.clone(),
            action: action.to_owned(),
            why: why.map(str::to_owned),
        };
        let o = match r.session(&f.id) {
            Some(x) if x.ended.is_some_and(|e| f.last <= e) => {
                outcome("unchanged", Some("ended, and its log is no newer"))
            }
            Some(x) if x.ended.is_none() && f.last <= x.heartbeat => {
                outcome("unchanged", Some("no newer than its last heartbeat"))
            }
            Some(x) if x.ended.is_none() => match registry::heartbeat(store, &f.id, false) {
                Ok(_) => outcome("renewed", None),
                Err(e) => outcome("skipped", Some(&e)),
            },
            _ => match registry::begin(
                store,
                &Begin {
                    id: Some(f.id.clone()),
                    dir: f.dir.clone(),
                    surface: f.surface.clone(),
                    agent: agent_of(&f.surface).to_owned(),
                    ..Begin::default()
                },
            ) {
                Ok(_) => outcome("begun", None),
                Err(_) => outcome("skipped", Some("its folder isn't in a git repository")),
            },
        };
        out.outcomes.push(o);
    }
    Ok(out)
}

fn agent_of(surface: &str) -> &'static str {
    match surface {
        "claude-code" => "claude",
        "codex" => "codex",
        _ => "cursor",
    }
}

// --- Claude Code -------------------------------------------------------------------------------

/// The fields read from a Claude Code log line. Everything else (the message, the summary, tool
/// output) is skipped by the parser.
#[derive(Deserialize)]
struct ClaudeLine {
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
    cwd: Option<String>,
    timestamp: Option<String>,
}

fn claude_code(root: &Path, now: u64, out: &mut Vec<Seen>) {
    for project in dirs(root) {
        for file in files(&project) {
            if file.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let Some(last) = fresh(&file, now) else {
                continue;
            };
            let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !is_id(stem) {
                continue;
            }
            let (mut dir, mut started) = (None, None);
            for_head(&file, |line| {
                let Ok(l) = serde_json::from_slice::<ClaudeLine>(line) else {
                    return true;
                };
                // A line from another session (a fork's history) says nothing about this one.
                if l.session_id.as_deref().is_some_and(|s| s != stem) {
                    return true;
                }
                if started.is_none() {
                    started = l.timestamp.as_deref().and_then(parse_iso);
                }
                dir = l.cwd.as_deref().and_then(folder);
                dir.is_none()
            });
            if let Some(dir) = dir {
                out.push(Seen {
                    surface: "claude-code".to_owned(),
                    id: format!("cc-{}", stem.chars().take(36).collect::<String>()),
                    dir,
                    started,
                    last,
                });
            }
        }
    }
}

// --- Codex -------------------------------------------------------------------------------------

/// The first line of a Codex rollout: `{"type":"session_meta","payload":{…}}`. Only these fields
/// are read; the instructions and everything after the first line are not.
#[derive(Deserialize)]
struct CodexLine {
    #[serde(rename = "type")]
    kind: Option<String>,
    payload: Option<CodexMeta>,
}

#[derive(Deserialize)]
struct CodexMeta {
    id: Option<String>,
    cwd: Option<String>,
    timestamp: Option<String>,
}

fn codex(root: &Path, now: u64, out: &mut Vec<Seen>) {
    // sessions/YYYY/MM/DD/rollout-*.jsonl
    for y in dirs(root) {
        for m in dirs(&y) {
            for d in dirs(&m) {
                for file in files(&d) {
                    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
                        continue;
                    }
                    let Some(last) = fresh(&file, now) else {
                        continue;
                    };
                    let mut meta = None;
                    for_head(&file, |line| {
                        if let Ok(CodexLine {
                            kind: Some(k),
                            payload: Some(p),
                        }) = serde_json::from_slice::<CodexLine>(line)
                            && k == "session_meta"
                        {
                            meta = Some(p);
                        }
                        false
                    });
                    let Some(p) = meta else { continue };
                    let (Some(id), Some(dir)) =
                        (p.id.filter(|i| is_id(i)), p.cwd.as_deref().and_then(folder))
                    else {
                        continue;
                    };
                    out.push(Seen {
                        surface: "codex".to_owned(),
                        id: format!("cx-{id}"),
                        dir,
                        started: p.timestamp.as_deref().and_then(parse_iso),
                        last,
                    });
                }
            }
        }
    }
}

// --- Cursor ------------------------------------------------------------------------------------

/// `workspace.json` in a Cursor workspace-storage folder: the project folder, as a `file://` URI.
#[derive(Deserialize)]
struct CursorWorkspace {
    folder: Option<String>,
}

fn cursor(root: &Path, now: u64, out: &mut Vec<Seen>) {
    for ws in dirs(root) {
        let Some(hash) = ws.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_id(hash) {
            continue;
        }
        // Its chats live in state.vscdb. Only the file's time is read; the database is never opened.
        let Some(last) = ["state.vscdb", "state.vscdb-wal"]
            .iter()
            .filter_map(|f| fresh(&ws.join(f), now))
            .max()
        else {
            continue;
        };
        let Some(text) = small(&ws.join("workspace.json"), 64 * 1024) else {
            continue;
        };
        let Some(dir) = serde_json::from_slice::<CursorWorkspace>(&text)
            .ok()
            .and_then(|w| w.folder)
            .as_deref()
            .and_then(file_uri)
            .as_deref()
            .and_then(folder)
        else {
            continue;
        };
        out.push(Seen {
            surface: "cursor".to_owned(),
            id: format!("cursor-{hash}"),
            dir,
            started: None,
            last,
        });
    }
}

// --- Reading carefully -------------------------------------------------------------------------

/// The folders in `dir`, not following links.
fn dirs(dir: &Path) -> Vec<PathBuf> {
    entries(dir, true)
}

/// The plain files in `dir`, not following links.
fn files(dir: &Path) -> Vec<PathBuf> {
    entries(dir, false)
}

fn entries(dir: &Path, folders: bool) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| {
            e.file_type()
                .is_ok_and(|t| if folders { t.is_dir() } else { t.is_file() })
        })
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

/// The file's last write, when it is a plain file (not a link) written within [`FRESH_S`].
fn fresh(file: &Path, now: u64) -> Option<u64> {
    let m = std::fs::symlink_metadata(file).ok()?;
    if !m.file_type().is_file() {
        return None;
    }
    let t = m
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    (now.saturating_sub(t) <= FRESH_S).then_some(t.min(now))
}

/// Calls `f` on each of the first [`HEAD_LINES`] lines, within [`HEAD_BYTES`], until it returns
/// false. A line longer than what's left is skipped, not cut.
fn for_head(file: &Path, mut f: impl FnMut(&[u8]) -> bool) {
    let Ok(h) = std::fs::File::open(file) else {
        return;
    };
    let mut r = BufReader::new(h.take(HEAD_BYTES));
    let mut line = Vec::new();
    for _ in 0..HEAD_LINES {
        line.clear();
        match r.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if line.last() != Some(&b'\n') {
            // Cut off by the byte limit, or a line still being written.
            return;
        }
        if !f(&line) {
            return;
        }
    }
}

/// A small file's bytes, or none when it's bigger than `max` or a link.
fn small(file: &Path, max: u64) -> Option<Vec<u8>> {
    let m = std::fs::symlink_metadata(file).ok()?;
    if !m.file_type().is_file() || m.len() > max {
        return None;
    }
    std::fs::read(file).ok()
}

/// An app's session id: 1 to 64 letters, digits and dashes.
fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A folder on this machine, named by an absolute path: the only text from a log the hub keeps.
fn folder(s: &str) -> Option<PathBuf> {
    if s.is_empty() || s.len() > 4096 || s.contains(['\n', '\r', '\0']) {
        return None;
    }
    let p = PathBuf::from(s);
    (p.is_absolute() && p.is_dir()).then_some(p)
}

/// The path in a `file://` URI, percent-decoded. `file:///c%3A/x` is `c:/x`.
fn file_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let path = String::from_utf8(out).ok()?;
    let b = path.as_bytes();
    if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
        return Some(path[1..].to_owned());
    }
    Some(path)
}

/// `YYYY-MM-DDTHH:MM:SS[.fff](Z|±HH:MM)` as seconds since 1970.
pub fn parse_iso(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> { s.get(r)?.parse().ok() };
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, se) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let mut rest = &s[19..];
    if let Some(r) = rest.strip_prefix('.') {
        rest = r.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = match rest {
        "" | "Z" => 0,
        o if o.len() == 6 && (o.starts_with('+') || o.starts_with('-')) && &o[3..4] == ":" => {
            let v = o[1..3].parse::<i64>().ok()? * 3600 + o[4..6].parse::<i64>().ok()? * 60;
            if o.starts_with('+') { v } else { -v }
        }
        _ => return None,
    };
    // Civil date to days (Howard Hinnant's algorithm).
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + mi * 60 + se - offset).ok()
}

#[cfg(test)]
#[path = "logwatch_tests.rs"]
mod tests;
