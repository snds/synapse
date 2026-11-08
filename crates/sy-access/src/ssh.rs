//! `sy ssh` (Stage 4, item 8): git's SSH command for the hosts the rules route. It asks the
//! access process which identity owns the repo, then runs the real `ssh` offering only that
//! identity's key, so the SSH agent can't sign you in as whichever account's key comes first.
//!
//! - **The key is in your SSH agent** (the Bitwarden desktop agent for personal keys, a
//!   device-local one for employer keys, as the access plan says), or kept in the access
//!   process's vault and added to the agent for a few minutes when `sy ssh` needs it (D209). The
//!   access process's folder holds each identity's public key, `ssh/<identity>.pub`, which tells
//!   `ssh` which of the agent's keys to offer (`IdentitiesOnly`). No private key passes through
//!   `sy` itself.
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
/// When that identity's private key is kept in the vault (D209), the access process first adds
/// it to the SSH agent at `agent` for a few minutes; a key in your own agent needs nothing.
pub fn key_for(
    g: &GitSsh,
    cwd: &Path,
    data: &Path,
    agent: Option<&str>,
) -> Result<(String, PathBuf), String> {
    let target = g.target()?;
    let remotes = crate::policy::remotes_in(cwd).unwrap_or_default();
    let params = serde_json::json!({
        "ask": {
            "target": {"kind": "repo", "value": target},
            "remotes": remotes,
            "surface": "terminal",
        },
        "agent": agent.unwrap_or_default(),
    });
    let answer = load(data, params)?;
    match answer["outcome"]["outcome"].as_str() {
        Some("release") => {
            let identity = answer["outcome"]["identity"]
                .as_str()
                .ok_or("the access process answered with something unreadable")?
                .to_owned();
            let key = key_path(data, &identity);
            if key.is_file() {
                Ok((identity, key))
            } else {
                Err(format!(
                    "{identity} has no SSH key here. Make one with sy-access ssh-key generate {identity}, or put the public key of one in your SSH agent at {}",
                    key.display()
                ))
            }
        }
        _ => {
            let reason = answer["outcome"]["reason"].as_str().unwrap_or("refused");
            let fix = answer["outcome"]["fix"].as_str().unwrap_or_default();
            Err(if fix.is_empty() {
                reason.to_owned()
            } else {
                format!("{reason}. {}", crate::doors::capitalised(fix))
            })
        }
    }
}

#[cfg(unix)]
fn load(data: &Path, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let mut c = crate::client::Client::connect(data, "ssh")?;
    c.call("ssh.load", params)
}

#[cfg(not(unix))]
fn load(_: &Path, _: serde_json::Value) -> Result<serde_json::Value, String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}

/// The agent `ssh` will use: `IdentityAgent` from `ssh -G`'s answer, else `SSH_AUTH_SOCK`.
pub fn agent_of(g_output: &str, env_sock: Option<&str>) -> Option<String> {
    let from_config = g_output.lines().find_map(|l| {
        let v = l.strip_prefix("identityagent ")?.trim();
        (!v.is_empty() && v != "none" && v != "SSH_AUTH_SOCK").then(|| v.to_owned())
    });
    from_config.or_else(|| env_sock.filter(|s| !s.is_empty()).map(str::to_owned))
}

/// The real `ssh` on PATH.
pub fn real_ssh(path_var: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path_var).find_map(|dir| {
        let exe = dir.join(if cfg!(windows) { "ssh.exe" } else { "ssh" });
        exe.is_file().then_some(exe)
    })
}

// ------------------------------------------------------------------ keys on the new storage (D209)
//
// An identity's SSH key can live in your own agent (D205: the access process keeps only its
// public key), or be generated or imported into the access process's vault (item 7, D209). A kept
// private key is sealed in the identity's class and never written to disk in plain. When `sy ssh`
// is about to use it, the access process adds it to your SSH agent for [`AGENT_LIFETIME_S`]
// seconds (`ssh-add -t`), read from its stdin, so the agent forgets it on its own.

/// How long a kept key stays in the agent after `sy ssh` asks for it.
pub const AGENT_LIFETIME_S: u32 = 300;

/// The vault entry that holds an identity's private key.
pub fn vault_name(identity: &str) -> String {
    format!("ssh:{identity}")
}

/// A public key line that `ssh` will take as an identity file: a known type and its base64 key.
pub fn public_ok(line: &str) -> bool {
    let mut parts = line.split_whitespace();
    let (Some(kind), Some(key)) = (parts.next(), parts.next()) else {
        return false;
    };
    let known = matches!(kind, "ssh-ed25519" | "ssh-rsa")
        || kind.starts_with("ecdsa-sha2-")
        || kind.starts_with("sk-ssh-ed25519@")
        || kind.starts_with("sk-ecdsa-sha2-");
    known
        && key.len() > 40
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
        && !line.contains('\n')
}

/// The private key a file holds and its public line, through `ssh-keygen -y` with no passphrase.
/// A key with a passphrase is refused: it can't be added to the agent unattended, so it stays in
/// your own agent and only its public key is imported.
pub fn read_private(path: &Path) -> Result<(crate::signin::Secret, String), String> {
    let out = std::process::Command::new("ssh-keygen")
        .args(["-y", "-P", "", "-f"])
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("ssh-keygen didn't run: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{} isn't a private key without a passphrase. Keep a key with a passphrase in your SSH agent, and import its public key with --public",
            path.display()
        ));
    }
    let public = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if !public_ok(&public) {
        return Err("ssh-keygen gave something that isn't a public key".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((crate::signin::Secret::new(bytes), public))
}

/// A new ed25519 key for `identity`, made by `ssh-keygen` in `scratch` (a folder only you can
/// open), read, then overwritten and removed.
pub fn generate(scratch: &Path, identity: &str) -> Result<(crate::signin::Secret, String), String> {
    crate::daemon::private_dir(scratch)?;
    let key = scratch.join("key");
    let _ = std::fs::remove_file(&key);
    let _ = std::fs::remove_file(scratch.join("key.pub"));
    let status = std::process::Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C"])
        .arg(format!("{identity} (sy-access)"))
        .arg("-f")
        .arg(&key)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("ssh-keygen didn't run: {e}"))?;
    let read = if status.success() {
        read_private(&key)
    } else {
        Err("ssh-keygen couldn't make the key".into())
    };
    // Overwrite before removing, so the plain key doesn't linger in the file's old blocks.
    if let Ok(m) = std::fs::metadata(&key) {
        let _ = std::fs::write(&key, vec![0u8; usize::try_from(m.len()).unwrap_or(0)]);
    }
    let _ = std::fs::remove_file(&key);
    let _ = std::fs::remove_file(scratch.join("key.pub"));
    let _ = std::fs::remove_dir(scratch);
    read
}

/// Writes an identity's public key where `sy ssh` looks for it.
pub fn write_public(access: &Path, identity: &str, public: &str) -> Result<PathBuf, String> {
    if !public_ok(public) {
        return Err("that isn't an SSH public key".into());
    }
    let p = key_path(access, identity);
    crate::daemon::private_dir(p.parent().unwrap_or(access))?;
    std::fs::write(&p, format!("{}\n", public.trim()))
        .map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

/// The agent socket to add a key to: a socket owned by you, given by its full path.
pub fn agent_ok(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path);
    if !p.is_absolute() {
        return Err("the SSH agent's socket must be a full path".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{FileTypeExt, MetadataExt};
        let m = std::fs::metadata(&p).map_err(|e| format!("{path}: {e}"))?;
        if !m.file_type().is_socket() {
            return Err(format!("{path} isn't a socket"));
        }
        if m.uid() != nix::unistd::Uid::current().as_raw() {
            return Err(format!("{path} isn't yours"));
        }
    }
    Ok(p)
}

/// Adds `private` to the agent at `agent` for `lifetime_s` seconds, from `ssh-add`'s stdin.
pub fn add_to_agent(
    agent: &Path,
    private: &crate::signin::Secret,
    lifetime_s: u32,
) -> Result<(), String> {
    use std::io::Write;
    let mut child = std::process::Command::new("ssh-add")
        .args(["-q", "-t", &lifetime_s.to_string(), "-"])
        .env("SSH_AUTH_SOCK", agent)
        .env_remove("SSH_ASKPASS")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("ssh-add didn't run: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let mut key = private.expose().as_bytes().to_vec();
        if key.last() != Some(&b'\n') {
            key.push(b'\n');
        }
        let wrote = stdin.write_all(&key);
        zeroize::Zeroize::zeroize(&mut key);
        wrote.map_err(|e| format!("ssh-add: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("ssh-add: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "the SSH agent didn't take the key ({}). An agent that holds only its own keys (such as a password manager's) can't; point IdentityAgent at the system agent for this host",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// The GitHub login in `ssh -T git@github.com`'s greeting ("Hi <login>! You've successfully
/// authenticated"), for checking a key signs in as the identity's own account (S11).
pub fn github_login(greeting: &str) -> Option<String> {
    let rest = greeting
        .lines()
        .find_map(|l| l.trim().strip_prefix("Hi "))?;
    let (login, after) = rest.split_once('!')?;
    (after.contains("successfully authenticated")
        && !login.is_empty()
        && login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    .then(|| login.to_owned())
}
