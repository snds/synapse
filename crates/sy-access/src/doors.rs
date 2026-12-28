//! The doors (Stage 4, item 8): how git and `gh` get a credential from the access process, so
//! the rules decide every time and the two can never disagree about which account to use.
//!
//! - **git's credential helper** (`sy git-credential get`): git passes the repo's path (with
//!   `credential.useHttpPath`, SP1) and runs the helper in the repo's top folder, so the request
//!   carries the target and every remote of the repo. A refusal answers `quit=1`, so git asks no
//!   other helper and doesn't fall back to a stored token: it fails with the reason.
//! - **The `gh` stand-in** (`sy gh`): it finds the repo from `-R`/`--repo` or the folder, asks,
//!   and runs the real `gh` with `GH_TOKEN` set in that one process only. `gh auth …`,
//!   `--version` and `--help` pass straight through, untouched. A refusal runs nothing.
//! - **Installing them** is item 11's: [`crate::install`] writes them with backups and puts every
//!   byte back on uninstall.
//!
//! - **`sy ssh`** ([`crate::ssh`]), **`sy run`** ([`crate::run`]) and the commit identity
//!   ([`crate::gitconfig`]) are the other doors.

use crate::signin::Secret;
use std::path::{Path, PathBuf};

/// What the access process answered: a username and token, or why not and what to do.
pub enum Answer {
    Release {
        identity: String,
        username: String,
        token: Secret,
    },
    Refuse {
        reason: String,
        fix: String,
    },
}

/// Asks the access process for a credential. Every failure on the way is a refusal (S12).
pub fn ask(data: &Path, client: &str, params: serde_json::Value) -> Answer {
    let refuse = |reason: String| Answer::Refuse {
        fix: crate::client::fix_for(&reason),
        reason,
    };
    #[cfg(unix)]
    {
        let mut v = match crate::client::Client::connect(data, client)
            .and_then(|mut c| c.call("credential", params))
        {
            Ok(v) => v,
            Err(e) => return refuse(e),
        };
        let token = match v.get_mut("password").map(serde_json::Value::take) {
            Some(serde_json::Value::String(mut s)) => {
                let t = Secret::new(s.as_bytes().to_vec());
                zeroize::Zeroize::zeroize(&mut s);
                Some(t)
            }
            _ => None,
        };
        let o = &v["outcome"];
        match (o["outcome"].as_str(), token, v["username"].as_str()) {
            (Some("release"), Some(token), Some(user)) => Answer::Release {
                identity: o["identity"].as_str().unwrap_or_default().to_owned(),
                username: user.to_owned(),
                token,
            },
            (Some("release"), _, _) => {
                refuse("the access process released an identity but sent no credential".into())
            }
            _ => Answer::Refuse {
                reason: o["reason"].as_str().unwrap_or("refused").to_owned(),
                fix: o["fix"].as_str().unwrap_or("").to_owned(),
            },
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (data, client, params);
        refuse("the access process isn't built for Windows yet (item 17)".into())
    }
}

/// The text with its first letter capitalised.
pub fn capitalised(s: &str) -> String {
    let mut f = s.to_owned();
    if let Some(c) = f.get(..1) {
        f.replace_range(..1, &c.to_uppercase());
    }
    f
}

/// "refused: x. Fix".
pub fn sentence(reason: &str, fix: &str) -> String {
    format!("refused: {reason}. {}", capitalised(fix))
}

fn params(
    target: serde_json::Value,
    remotes: &[String],
    surface: &str,
    data: &Path,
    cwd: &Path,
) -> serde_json::Value {
    crate::workspaces::with_folder(
        serde_json::json!({"target": target, "remotes": remotes, "surface": surface}),
        data,
        cwd,
    )
}

/// `sy git-credential <op>`: `input` is what git wrote on stdin. Returns (stdout, stderr).
/// `store` and `erase` do nothing: nothing is kept outside the access process, and a rejected
/// token is Watch's to report.
pub fn git_credential(op: &str, input: &str, cwd: &Path, data: &Path) -> (String, String) {
    if op != "get" {
        return (String::new(), String::new());
    }
    let field = |k: &str| {
        input
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .map(str::to_owned)
    };
    let quit = |why: String| ("quit=1\n".to_owned(), format!("sy: {why}\n"));
    let (Some(protocol), Some(host)) = (field("protocol"), field("host")) else {
        return quit("git didn't say which host".into());
    };
    if protocol != "https" {
        return quit(format!("only https is served, not {protocol}"));
    }
    let remotes = crate::policy::remotes_in(cwd).unwrap_or_default();
    // The repo: git's own path (useHttpPath), else this repo's remote on that host.
    let target = match field("path") {
        Some(p) => format!("https://{host}/{}", p.trim_start_matches('/')),
        None => match remotes.iter().find(|r| r.contains(&host)) {
            Some(r) => r.clone(),
            None => {
                return quit(format!(
                    "git didn't say which repo on {host}; set `git config --global credential.useHttpPath true`"
                ));
            }
        },
    };
    let p = params(
        serde_json::json!({"kind": "repo", "value": target}),
        &remotes,
        "terminal",
        data,
        cwd,
    );
    match ask(data, "git", p) {
        // The caller writes this to git and wipes it.
        Answer::Release {
            username, token, ..
        } => (
            format!("username={username}\npassword={}\n", token.expose()),
            String::new(),
        ),
        Answer::Refuse { reason, fix } => quit(sentence(&reason, &fix)),
    }
}

/// What a `gh` command is about: the repo it names, else none.
pub fn gh_repo(args: &[String]) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = if a == "-R" || a == "--repo" {
            it.next().cloned()
        } else {
            a.strip_prefix("--repo=")
                .or_else(|| a.strip_prefix("-R"))
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        };
        if let Some(v) = v {
            return Some(match v.matches('/').count() {
                1 => format!("https://github.com/{v}"),
                2 if !v.contains("://") => format!("https://{v}"),
                _ => v,
            });
        }
    }
    None
}

/// Commands `gh` runs without any token from here: signing in and out, and asking about itself.
pub fn gh_passes_through(args: &[String]) -> bool {
    match args
        .iter()
        .find(|a| !a.starts_with('-'))
        .map(String::as_str)
    {
        None => true,
        Some("auth" | "help" | "version" | "completion" | "config") => true,
        _ => args
            .iter()
            .any(|a| a == "--version" || a == "--help" || a == "-h"),
    }
}

/// The real `gh` on PATH, skipping the stand-in's own folder.
pub fn real_gh(path_var: &std::ffi::OsStr, shim_dir: Option<&Path>) -> Option<PathBuf> {
    let skip = shim_dir.and_then(|d| std::fs::canonicalize(d).ok());
    std::env::split_paths(path_var).find_map(|dir| {
        if skip.is_some() && std::fs::canonicalize(&dir).ok() == skip {
            return None;
        }
        let exe = dir.join(if cfg!(windows) { "gh.exe" } else { "gh" });
        exe.is_file().then_some(exe)
    })
}

/// The `gh` the access process asks for tokens, as a full path. Started at login by launchd, it
/// gets a bare PATH (`/usr/bin:/bin:/usr/sbin:/sbin`) that has no Homebrew, so `gh` alone isn't
/// found and every GitHub identity reads as signed out. Looks on `path_var`, then in Homebrew's
/// and the usual install folders, skipping the access process's own stand-in (`shim_dir`, which
/// would ask the access process back). Falls back to `gh`.
pub fn gh_for_process(path_var: &std::ffi::OsStr, shim_dir: Option<&Path>) -> PathBuf {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(path_var).collect();
    for d in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
        let d = PathBuf::from(d);
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    let joined = std::env::join_paths(dirs).unwrap_or_default();
    real_gh(&joined, shim_dir).unwrap_or_else(|| PathBuf::from("gh"))
}

/// `sy gh …`: (the program to run, the token to set as `GH_TOKEN`), or the refusal to print.
pub fn gh_shim(args: &[String], cwd: &Path, data: &Path) -> Result<Option<Secret>, String> {
    if gh_passes_through(args) {
        return Ok(None);
    }
    let remotes = crate::policy::remotes_in(cwd).unwrap_or_default();
    let target = match gh_repo(args) {
        Some(url) => serde_json::json!({"kind": "repo", "value": url}),
        None => match remotes.iter().find(|r| r.contains("github.com")) {
            Some(r) => serde_json::json!({"kind": "repo", "value": r}),
            None => serde_json::json!({"kind": "default"}),
        },
    };
    match ask(data, "gh", params(target, &remotes, "terminal", data, cwd)) {
        Answer::Release { token, .. } => Ok(Some(token)),
        Answer::Refuse { reason, fix } => Err(format!("sy: {}", sentence(&reason, &fix))),
    }
}
