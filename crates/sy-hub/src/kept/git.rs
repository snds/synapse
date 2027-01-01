//! Running git, and what a folder is to it: shared by everything in [`crate::kept`] and by the hub.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The repository a folder is in, as its shared git folder, and the worktree's top and branch.
pub fn locate(dir: &Path) -> Result<(String, String, Option<String>), String> {
    let common = git(dir, &["rev-parse", "--git-common-dir"])?;
    let common = Path::new(common.trim());
    let common = if common.is_absolute() {
        common.to_path_buf()
    } else {
        dir.join(common)
    };
    let common =
        std::fs::canonicalize(&common).map_err(|e| format!("{}: {e}", common.display()))?;
    let top = git(dir, &["rev-parse", "--show-toplevel"])?;
    let branch = git(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .ok()
        .map(|b| b.trim().to_owned())
        .filter(|b| !b.is_empty());
    Ok((for_git(&common), top.trim().to_owned(), branch))
}

/// A canonical path in the form git takes. On Windows `canonicalize` answers `\\?\C:\…`, and git
/// refuses that, so the repository would read as unknown and nothing about it would be shared.
pub fn for_git(p: &Path) -> String {
    let p = p.display().to_string();
    match p.strip_prefix(r"\\?\") {
        Some(drive) if drive.as_bytes().get(1) == Some(&b':') => drive.to_owned(),
        _ => p,
    }
}

/// Runs git in `dir`, read-only, with a time limit and no prompts.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    run_git(cmd, args.first().copied().unwrap_or("git"), None)
}

/// Runs a prepared git command with a time limit and no prompts, feeding it `input`. Its output is
/// read while it runs, so a long answer can't fill the pipe and stall it.
pub(crate) fn run_git(
    mut cmd: Command,
    what: &str,
    input: Option<&[u8]>,
) -> Result<String, String> {
    use std::io::{Read, Write};
    let mut child = cmd
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    let feed = match (input, child.stdin.take()) {
        (Some(bytes), Some(mut pipe)) => {
            let bytes = bytes.to_vec();
            Some(std::thread::spawn(move || {
                let _ = pipe.write_all(&bytes);
            }))
        }
        _ => None,
    };
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let limit = Duration::from_secs(20);
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "git {what}: no answer within {} s",
                limit.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if let Some(f) = feed {
        let _ = f.join();
    }
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();
    if status.success() {
        Ok(String::from_utf8_lossy(&out).into_owned())
    } else {
        Err(format!(
            "git {what}: {}",
            String::from_utf8_lossy(&err).trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_windows_path_loses_the_prefix_git_refuses() {
        let plain = |p: &str| for_git(Path::new(p));
        assert_eq!(plain(r"\\?\C:\work\ws"), r"C:\work\ws");
        assert_eq!(plain("/work/ws"), "/work/ws");
        // A network share has no shorter form that starts with a drive.
        assert_eq!(plain(r"\\?\UNC\nas\ws"), r"\\?\UNC\nas\ws");
    }
}
