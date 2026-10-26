//! The workspace's installers, read-only (D146): which exist, which version of the rules is
//! pinned on this device, and when the scheduled doctor last ran. Running an installer is a
//! person's act at a real terminal; this module only reports.
//!
//! The installers are `00-bootstrap/doctor/installers.py`, reached as
//! `workspace-doctor.sh --install-<name>[=ARG]`. They refuse without a terminal and a person, print
//! a diff per target and ask before writing. Synapse never answers for you and never works around
//! the refusal: it opens a terminal you type into.

use crate::Env;
use serde::Serialize;
use std::path::Path;
use std::process::Command;

pub const DOCTOR: &str = "00-bootstrap/doctor/workspace-doctor.sh";
pub const INSTALLERS: &str = "00-bootstrap/doctor/installers.py";

#[derive(Debug, Clone, Serialize)]
pub struct Setup {
    /// The workspace has the doctor and its installers.
    pub declared: bool,
    pub installers: Vec<String>,
    pub pin: Pin,
    /// When the scheduled doctor last wrote its state (`telemetry/install-state.json`).
    pub last_scheduled: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Pin {
    /// The commit the pinned library (`lib/current`) holds; the rules every hook heals from.
    pub pinned: Option<String>,
    /// The checkout's commit and branch.
    pub checkout: Option<String>,
    pub branch: Option<String>,
    /// The remote default branch's commit, as last fetched.
    pub main: Option<String>,
    /// The pinned commit is on the remote default branch.
    pub pinned_on_main: Option<bool>,
}

/// The installer names `installers.py` declares in its `NAMES` tuple, read as text, never run.
pub fn names(source: &str) -> Vec<String> {
    let Some(start) = source.find("NAMES = (") else {
        return vec![];
    };
    let rest = &source[start + "NAMES = (".len()..];
    let body = &rest[..rest.find(')').unwrap_or(rest.len())];
    body.split(',')
        .map(|s| s.trim().trim_matches(['"', '\'']))
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
        .map(str::to_owned)
        .collect()
}

/// An installer's argument (`--install-shims=claude`, `--install-mcp=HOST`): short and plain.
pub fn valid_arg(arg: &str) -> bool {
    (1..=64).contains(&arg.len())
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
}

/// The command a person runs for one installer, from the workspace root.
pub fn command(name: &str, action: &str, arg: Option<&str>) -> String {
    let arg = arg.map(|a| format!("={a}")).unwrap_or_default();
    format!("bash {DOCTOR} --{action}-{name}{arg}")
}

pub fn status(root: &Path, env: &Env) -> Setup {
    let declared = root.join(DOCTOR).is_file() && root.join(INSTALLERS).is_file();
    let installers = std::fs::read_to_string(root.join(INSTALLERS))
        .map(|t| names(&t))
        .unwrap_or_default();
    let cfg = env
        .home
        .as_ref()
        .map(|h| h.join(".config").join("snds-workspace"));
    let pinned = cfg
        .as_ref()
        .and_then(|c| std::fs::read_link(c.join("lib").join("current")).ok())
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    let last_scheduled = cfg
        .as_ref()
        .and_then(|c| std::fs::read_to_string(c.join("telemetry").join("install-state.json")).ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| {
            v.get("generated_at")
                .and_then(|g| g.as_str())
                .map(str::to_owned)
        });
    let git = |args: &[&str]| -> Option<String> {
        let out = Command::new(&env.git)
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    let main = git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        "refs/remotes/origin/HEAD",
    ])
    .or_else(|| {
        git(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "refs/remotes/origin/main",
        ])
    });
    let pinned_on_main = match (&pinned, &main) {
        (Some(p), Some(m)) => Command::new(&env.git)
            .arg("-C")
            .arg(root)
            .args(["merge-base", "--is-ancestor", p, m])
            .status()
            .ok()
            .and_then(|s| s.code())
            .and_then(|c| match c {
                0 => Some(true),
                1 => Some(false),
                _ => None,
            }),
        _ => None,
    };
    Setup {
        declared,
        installers,
        pin: Pin {
            checkout: git(&["rev-parse", "HEAD"]),
            branch: git(&["branch", "--show-current"]),
            main,
            pinned_on_main,
            pinned,
        },
        last_scheduled,
    }
}
