//! 1Password's `op` and Bitwarden's `bw` (also Vaultwarden's), run as the person.
//!
//! - **Found where they are.** An app opened from the Finder gets a short `PATH`, so the usual
//!   install folders are searched too.
//! - **Checks change nothing:** `op account list` and `bw status`.
//! - **The kit goes in through standard input.** The arguments are fixed words; the item, with
//!   the kit in concealed fields, is written into the program's input pipe and the pipe closed.
//!   `op item create` takes a piped item as its template; `bw create item` reads its encoded item
//!   from input when none is given. Nothing is added to the program's environment, and its output
//!   (which may repeat the item) goes nowhere. Its error text is shown only if it doesn't repeat
//!   the kit.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine;
use serde::Serialize;
use zeroize::Zeroizing;

use super::{KitSecret, Label, Reach};

/// Folders an installer puts these programs in, beyond `PATH`.
fn usual_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let local = PathBuf::from(local);
            dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
            dirs.push(local.join("Programs").join("Bitwarden CLI"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            dirs.push(PathBuf::from(pf).join("1Password CLI"));
        }
    } else {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/snap/bin"));
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(&home).join(".local").join("bin"));
            dirs.push(PathBuf::from(home).join(".npm-global").join("bin"));
        }
    }
    dirs
}

/// Where `name` is installed: on `PATH`, then in the usual folders.
pub fn locate(name: &str) -> Option<PathBuf> {
    locate_in(name, std::env::var_os("PATH"), &usual_dirs())
}

/// [`locate`], with the search given.
pub fn locate_in(name: &str, path: Option<OsString>, extra: &[PathBuf]) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let dirs = path
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default();
    dirs.iter()
        .chain(extra)
        .map(|d| d.join(&file))
        .find(|p| runnable(p))
}

fn runnable(p: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(p) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// What a finished run gave: its exit, its output (for checks only) and its error text.
struct Ran {
    ok: bool,
    out: Zeroizing<Vec<u8>>,
    err: String,
}

/// Runs `exe args`, writes `input` into its standard input, and waits up to `wait`. With
/// `keep_out` false its output goes nowhere.
fn run(
    exe: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    keep_out: bool,
    wait: Duration,
) -> Result<Ran, String> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if keep_out {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
    let out = child.stdout.take().map(|mut o| {
        std::thread::spawn(move || {
            let mut buf = Zeroizing::new(Vec::new());
            let _ = o.read_to_end(&mut buf);
            buf
        })
    });
    let err = child.stderr.take().map(|e| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = e.take(16 * 1024).read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        })
    });
    if let (Some(bytes), Some(mut pipe)) = (input, child.stdin.take()) {
        // A program that quits before reading gets a broken pipe here; its exit says why.
        let _ = pipe.write_all(bytes);
        drop(pipe);
    }
    let status = wait_for(&mut child, wait)?;
    Ok(Ran {
        ok: status,
        out: out
            .and_then(|t| t.join().ok())
            .unwrap_or_else(|| Zeroizing::new(Vec::new())),
        err: err.and_then(|t| t.join().ok()).unwrap_or_default(),
    })
}

fn wait_for(child: &mut Child, wait: Duration) -> Result<bool, String> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return Ok(s.success()),
            Ok(None) if start.elapsed() > wait => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("It took too long, so it was stopped.".to_owned());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// The first line of a program's error text, unless it repeats the kit.
fn said(kit: Option<&KitSecret>, err: &str) -> String {
    let line = err.lines().map(str::trim).find(|l| !l.is_empty());
    let line = line
        .unwrap_or("no message")
        .chars()
        .take(300)
        .collect::<String>();
    match kit {
        Some(k) => k.redact(&line),
        None => line,
    }
}

// ---- 1Password

/// Whether `op` has an account to save into. Read-only.
pub fn op_reach(op: &Path, wait: Duration) -> Reach {
    match run(
        op,
        &["account", "list", "--format", "json"],
        None,
        true,
        wait,
    ) {
        Ok(r) if r.ok => {
            let accounts: serde_json::Value =
                serde_json::from_slice(&r.out).unwrap_or(serde_json::Value::Null);
            if accounts.as_array().is_some_and(|a| !a.is_empty()) {
                Reach::Ready
            } else {
                Reach::SignedOut
            }
        }
        _ => Reach::SignedOut,
    }
}

#[derive(Serialize)]
struct OpField<'a> {
    id: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    purpose: Option<&'a str>,
    label: &'a str,
    value: &'a str,
}

#[derive(Serialize)]
struct OpItem<'a> {
    title: &'a str,
    category: &'a str,
    tags: [&'a str; 1],
    fields: Vec<OpField<'a>>,
}

/// The item `op item create` reads from its input: a secure note with the words and the link in
/// concealed fields.
pub(crate) fn op_item(kit: &KitSecret, label: &Label) -> Zeroizing<Vec<u8>> {
    let item = OpItem {
        title: &label.title,
        category: "SECURE_NOTE",
        tags: ["recovery kit"],
        fields: vec![
            OpField {
                id: "notesPlain",
                kind: "STRING",
                purpose: Some("NOTES"),
                label: "notesPlain",
                value: &label.note,
            },
            OpField {
                id: "words",
                kind: "CONCEALED",
                purpose: None,
                label: "24 words",
                value: kit.words(),
            },
            OpField {
                id: "link",
                kind: "CONCEALED",
                purpose: None,
                label: "Restore link",
                value: kit.link(),
            },
            OpField {
                id: "fleet",
                kind: "STRING",
                purpose: None,
                label: "Fleet key",
                value: &kit.fleet,
            },
        ],
    };
    let mut buf = Zeroizing::new(Vec::with_capacity(4096));
    // Writing into a Vec can't fail.
    let _ = serde_json::to_writer(&mut *buf, &item);
    buf
}

/// Saves the kit in 1Password: `op item create`, the item on its input. 1Password's own prompt
/// (Touch ID, Windows Hello) may show first.
pub fn op_save(op: &Path, kit: &KitSecret, label: &Label, wait: Duration) -> Result<(), String> {
    let item = op_item(kit, label);
    let r = run(
        op,
        &["item", "create", "--format", "json"],
        Some(&item),
        false,
        wait,
    )?;
    if r.ok {
        Ok(())
    } else {
        Err(format!(
            "1Password didn't save it: {}",
            said(Some(kit), &r.err)
        ))
    }
}

// ---- Bitwarden and Vaultwarden

/// `bw status`: unlocked, locked or signed out. Read-only.
pub fn bw_reach(bw: &Path, wait: Duration) -> Reach {
    match run(bw, &["status", "--nointeraction"], None, true, wait) {
        Ok(r) if r.ok => {
            let v: serde_json::Value =
                serde_json::from_slice(&r.out).unwrap_or(serde_json::Value::Null);
            match v["status"].as_str() {
                Some("unlocked") => Reach::Ready,
                Some("locked") => Reach::Locked,
                _ => Reach::SignedOut,
            }
        }
        _ => Reach::SignedOut,
    }
}

#[derive(Serialize)]
struct BwField<'a> {
    name: &'a str,
    value: &'a str,
    /// 0 text, 1 hidden.
    #[serde(rename = "type")]
    kind: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BwNote {
    #[serde(rename = "type")]
    kind: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BwItem<'a> {
    /// 2: a secure note.
    #[serde(rename = "type")]
    kind: u8,
    name: &'a str,
    notes: &'a str,
    secure_note: BwNote,
    fields: Vec<BwField<'a>>,
    /// 1: ask for the master password again before showing it.
    reprompt: u8,
    favorite: bool,
}

/// The item `bw create item` reads from its input: base64 of the item's JSON, as `bw encode`
/// makes it.
pub(crate) fn bw_item(kit: &KitSecret, label: &Label) -> Zeroizing<Vec<u8>> {
    let item = BwItem {
        kind: 2,
        name: &label.title,
        notes: &label.note,
        secure_note: BwNote { kind: 0 },
        fields: vec![
            BwField {
                name: "24 words",
                value: kit.words(),
                kind: 1,
            },
            BwField {
                name: "Restore link",
                value: kit.link(),
                kind: 1,
            },
            BwField {
                name: "Fleet key",
                value: &kit.fleet,
                kind: 0,
            },
        ],
        reprompt: 1,
        favorite: false,
    };
    let mut json = Zeroizing::new(Vec::with_capacity(4096));
    let _ = serde_json::to_writer(&mut *json, &item);
    let mut out = Zeroizing::new(Vec::with_capacity(json.len() * 4 / 3 + 4));
    out.resize(base64::encoded_len(json.len(), true).unwrap_or(0), 0);
    let n = base64::engine::general_purpose::STANDARD
        .encode_slice(&*json, &mut out)
        .unwrap_or(0);
    out.truncate(n);
    out
}

/// Saves the kit in Bitwarden or Vaultwarden: `bw create item`, the encoded item on its input.
/// `bw` must be unlocked already; nothing here asks for the master password.
pub fn bw_save(bw: &Path, kit: &KitSecret, label: &Label, wait: Duration) -> Result<(), String> {
    let item = bw_item(kit, label);
    let r = run(
        bw,
        &["create", "item", "--nointeraction"],
        Some(&item),
        false,
        wait,
    )?;
    if r.ok {
        Ok(())
    } else {
        Err(format!(
            "Bitwarden didn't save it: {}",
            said(Some(kit), &r.err)
        ))
    }
}
