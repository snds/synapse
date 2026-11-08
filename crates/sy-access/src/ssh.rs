//! `sy ssh` (Stage 4, item 8): git's SSH command for the hosts the rules route. It asks the
//! access process which identity owns the repo, then runs the real `ssh` offering only that
//! identity's key, so the SSH agent can't sign you in as whichever account's key comes first.
//!
//! - **The key stays in your SSH agent** (the Bitwarden desktop agent for personal keys, a
//!   device-local one for employer keys, as the access plan says). The access process's folder
//!   holds only each identity's public key, `ssh/<identity>.pub`, which tells `ssh` which of the
//!   agent's keys to offer (`IdentitiesOnly`). No private key passes through here.
//! - **Your SSH config can't add other keys.** `ssh` runs with `-F none`; what the config says
//!   about reaching the host (its agent socket, a proxy, another host name or port, such as
//!   `ssh.github.com:443`) is read first with `ssh -G` and carried over. Its keys aren't.
//! - **Only what git passes** is taken: `-p`, `-4`, `-6`, `-o SendEnv=…`, the host, and one of
//!   git's own commands with the repo's path. Anything else is refused, so `sy ssh` is never a
//!   general way into a host.
//! - **Fails closed:** no process, a refusal, a missing key or an unreadable request runs nothing.

use std::path::{Path, PathBuf};

/// What git asked `ssh` to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitSsh {
    /// The options git passed, as given (`-p 22`, `-4`, `-o SendEnv=GIT_PROTOCOL`).
    pub options: Vec<String>,
    pub port: Option<String>,
    /// `git@github.com` or `github.com`.
    pub destination: String,
    /// git's command, `git-upload-pack 'snds/app.git'`, or None for git's `-G` probe.
    pub command: Option<String>,
}

/// git's commands over SSH.
const GIT_COMMANDS: [&str; 3] = ["git-upload-pack", "git-receive-pack", "git-upload-archive"];

/// Reads what git passed. git runs `<cmd> -G [-p port] host` once to learn it's OpenSSH, then
/// `<cmd> [options] host "git-upload-pack 'path'"`.
pub fn parse(args: &[String]) -> Result<GitSsh, String> {
    let mut options = vec![];
    let mut port = None;
    let mut probe = false;
    let mut it = args.iter();
    let mut rest = vec![];
    while let Some(a) = it.next() {
        match a.as_str() {
            "-G" => probe = true,
            "-4" | "-6" => options.push(a.clone()),
            "-p" => {
                let v = it.next().ok_or("-p needs a port")?;
                if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(format!("{v:?} isn't a port"));
                }
                port = Some(v.clone());
                options.extend(["-p".to_owned(), v.clone()]);
            }
            "-o" => {
                let v = it.next().ok_or("-o needs an option")?;
                // git passes SendEnv=GIT_PROTOCOL for protocol v2; nothing else is taken.
                if !v.starts_with("SendEnv=") || v.contains(char::is_whitespace) {
                    return Err(format!("sy ssh takes only what git passes, not -o {v}"));
                }
                options.extend(["-o".to_owned(), v.clone()]);
            }
            s if s.starts_with('-') => {
                return Err(format!("sy ssh takes only what git passes, not {s}"));
            }
            _ => {
                rest.push(a.clone());
                rest.extend(it.by_ref().cloned());
            }
        }
    }
    let mut rest = rest.into_iter();
    let destination = rest.next().ok_or("no host")?;
    if destination.is_empty()
        || destination.starts_with('-')
        || destination.contains(char::is_whitespace)
    {
        return Err(format!("{destination:?} isn't a host"));
    }
    let command: Vec<String> = rest.collect();
    match (probe, command.is_empty()) {
        (true, true) => Ok(GitSsh {
            options,
            port,
            destination,
            command: None,
        }),
        (true, false) => Err("-G takes no command".into()),
        (false, true) => Err("no command: sy ssh only carries git's own".into()),
        (false, false) => Ok(GitSsh {
            options,
            port,
            destination,
            command: Some(command.join(" ")),
        }),
    }
}

/// `'snds/app.git'` → `snds/app.git`, undoing git's quoting (`'` is written `'\''`).
fn unquote(s: &str) -> Option<String> {
    let inner = s.strip_prefix('\'')?.strip_suffix('\'')?;
    // Any `'` that isn't part of git's `'\''` means it wasn't git's quoting.
    (!inner.replace("'\\''", "").contains('\'')).then(|| inner.replace("'\\''", "'"))
}

impl GitSsh {
    /// The repo git is reaching, as an `ssh://` URL the rules read.
    pub fn target(&self) -> Result<String, String> {
        let cmd = self.command.as_deref().ok_or("git's probe names no repo")?;
        let (program, arg) = cmd.split_once(' ').ok_or("git named no repo")?;
        if !GIT_COMMANDS.contains(&program) {
            return Err(format!(
                "sy ssh only carries git's own commands, not {program}"
            ));
        }
        let path = unquote(arg.trim()).ok_or_else(|| format!("{arg} isn't a quoted path"))?;
        let path = path.trim_start_matches('/');
        if path.is_empty() || path.starts_with('~') {
            return Err(format!("{path:?} isn't a repo path the rules can read"));
        }
        let port = self
            .port
            .as_deref()
            .map(|p| format!(":{p}"))
            .unwrap_or_default();
        Ok(format!("ssh://{}{port}/{path}", self.destination))
    }
}

/// Where an identity's public key goes.
pub fn key_path(access: &Path, identity: &str) -> PathBuf {
    access.join("ssh").join(format!("{identity}.pub"))
}

/// `-o` options carried from `ssh -G`'s answer: how to reach the host, never which key.
pub fn carried(g_output: &str, port_given: bool) -> Vec<String> {
    let mut out = vec![];
    for line in g_output.lines() {
        let Some((k, v)) = line.split_once(' ') else {
            continue;
        };
        let v = v.trim();
        if v.is_empty() || v == "none" {
            continue;
        }
        let opt = match k {
            // ssh reads an -o value like a config line, so a path with spaces is quoted.
            "identityagent" => format!("IdentityAgent=\"{v}\""),
            // ProxyCommand runs to the end of the line, as written.
            "proxycommand" => format!("ProxyCommand={v}"),
            "proxyjump" => format!("ProxyJump={v}"),
            "hostname" => format!("Hostname={v}"),
            "hostkeyalias" => format!("HostKeyAlias={v}"),
            "port" if !port_given => format!("Port={v}"),
            _ => continue,
        };
        out.extend(["-o".to_owned(), opt]);
    }
    out
}

/// The real `ssh`'s arguments: only `key` offered, the config's keys left out.
pub fn command(g: &GitSsh, key: &Path, carried: &[String]) -> Vec<String> {
    let mut a: Vec<String> = vec![
        "-F".into(),
        "none".into(),
        "-o".into(),
        "IdentitiesOnly=yes".into(),
        "-o".into(),
        format!("IdentityFile=\"{}\"", key.display()),
    ];
    a.extend(carried.iter().cloned());
    a.extend(g.options.iter().cloned());
    a.push(g.destination.clone());
    if let Some(c) = &g.command {
        a.push(c.clone());
    }
    a
}

/// The identity the access process gives this repo, and its public key. Err is the refusal.
pub fn key_for(g: &GitSsh, cwd: &Path, data: &Path) -> Result<(String, PathBuf), String> {
    let target = g.target()?;
    let remotes = crate::policy::remotes_in(cwd).unwrap_or_default();
    let d = crate::client::decide(
        data,
        "ssh",
        serde_json::json!({
            "target": {"kind": "repo", "value": target},
            "remotes": remotes,
            "surface": "terminal",
        }),
    );
    match d.outcome {
        crate::engine::Outcome::Release { identity, .. } => {
            let key = key_path(data, &identity);
            if key.is_file() {
                Ok((identity, key))
            } else {
                Err(format!(
                    "{identity} has no SSH key here. Put its public key at {} (the private key stays in your SSH agent)",
                    key.display()
                ))
            }
        }
        crate::engine::Outcome::Refuse { reason, fix, .. } => {
            Err(format!("{reason}. {}", crate::doors::capitalised(&fix)))
        }
    }
}

/// The real `ssh` on PATH.
pub fn real_ssh(path_var: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path_var).find_map(|dir| {
        let exe = dir.join(if cfg!(windows) { "ssh.exe" } else { "ssh" });
        exe.is_file().then_some(exe)
    })
}
