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
//! - **What to install** ([`plan`]): printed for you to run; item 11's installer will write it
//!   with backups and a byte-for-byte uninstall.
//!
//! `sy ssh` waits for per-identity keys, which come with secure storage (item 6).

use crate::signin::Secret;
use std::path::{Path, PathBuf};

/// What the access process answered: a username and token, or why not and what to do.
pub enum Answer {
    Release { username: String, token: Secret },
    Refuse { reason: String, fix: String },
}

/// Asks the access process for a credential. Every failure on the way is a refusal (S12).
pub fn ask(data: &Path, client: &str, params: serde_json::Value) -> Answer {
    let refuse = |reason: String| {
        Answer::Refuse {
        reason,
        fix: "start it with `sy-access serve`, or turn on starting at login (`sy-access autostart on`)".into(),
    }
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

/// "x. fix" with the fix's first letter capitalised.
fn sentence(reason: &str, fix: &str) -> String {
    let mut f = fix.to_owned();
    if let Some(c) = f.get(..1) {
        f.replace_range(..1, &c.to_uppercase());
    }
    format!("refused: {reason}. {f}")
}

fn params(target: serde_json::Value, remotes: &[String], surface: &str) -> serde_json::Value {
    serde_json::json!({"target": target, "remotes": remotes, "surface": surface})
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
    );
    match ask(data, "git", p) {
        // The caller writes this to git and wipes it.
        Answer::Release { username, token } => (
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
    match ask(data, "gh", params(target, &remotes, "terminal")) {
        Answer::Release { token, .. } => Ok(Some(token)),
        Answer::Refuse { reason, fix } => Err(format!("sy: {}", sentence(&reason, &fix))),
    }
}

/// What installing the doors changes, as commands for you to run. Nothing here writes anything.
pub fn plan(sy: &Path, shim_dir: &Path) -> String {
    let sy = sy.display();
    let shim = shim_dir.display();
    format!(
        r#"# 1. Let the access process know `sy` is a helper (again after each rebuild of sy):
sy-access register helper "{sy}"

# 2. git asks `sy` for github.com, with the repo's path, and nothing else (the empty line clears
#    other helpers for github.com, such as the keychain's or gh's own):
git config --global credential.https://github.com.useHttpPath true
git config --global --replace-all credential.https://github.com.helper ""
git config --global --add credential.https://github.com.helper "!'{sy}' git-credential"

# 3. The gh stand-in, first on PATH (SP5: in ~/.zshenv for non-interactive shells, and again at
#    the end of ~/.zshrc, because macOS reorders PATH for login shells):
mkdir -p "{shim}"
printf '#!/bin/sh\nexec "%s" gh --shim-dir "%s" -- "$@"\n' "{sy}" "{shim}" > "{shim}/gh"
chmod +x "{shim}/gh"
printf '\n# >>> sy-doors >>>\nexport PATH="%s:$PATH"\n# <<< sy-doors <<<\n' "{shim}" | tee -a ~/.zshenv >> ~/.zshrc

# To undo: remove the two `sy-doors` blocks, `git config --global --unset-all
# credential.https://github.com.helper`, and run `gh auth setup-git` to give git back to gh.
# Then open a new terminal."#
    )
}
