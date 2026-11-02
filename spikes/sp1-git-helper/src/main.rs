//! SP1 (Stage 4): a stand-in git credential helper. It answers three questions:
//! does git pass the repo path (`credential.useHttpPath`), which folder does the
//! helper start in, and can it read the calling repo's remotes fast enough (A3:
//! under 50 ms at the 95th percentile). It records what it saw, as JSON, to the
//! file named by SP1_LOG, and hands back a fake credential. Throwaway code.
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The repo's git directory, walking up from `dir`; a `.git` file (worktree,
/// submodule) points at the real one.
fn git_dir(mut dir: PathBuf) -> Option<PathBuf> {
    loop {
        let dot = dir.join(".git");
        if dot.is_dir() {
            return Some(dot);
        }
        if dot.is_file() {
            let text = std::fs::read_to_string(&dot).ok()?;
            let rel = text.strip_prefix("gitdir:")?.trim();
            let p = Path::new(rel);
            return Some(if p.is_absolute() {
                p.to_path_buf()
            } else {
                dir.join(p)
            });
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Remote URLs from the repo's own config, read as text (no git process).
/// A worktree's config lives in the common dir.
fn remotes(gitdir: &Path) -> Vec<String> {
    let common = std::fs::read_to_string(gitdir.join("commondir"))
        .map(|c| gitdir.join(c.trim()))
        .unwrap_or_else(|_| gitdir.to_path_buf());
    let Ok(text) = std::fs::read_to_string(common.join("config")) else {
        return vec![];
    };
    let mut out = vec![];
    let mut in_remote = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_remote = l.starts_with("[remote ");
        } else if in_remote
            && let Some(v) = l
                .strip_prefix("url")
                .map(str::trim_start)
                .and_then(|r| r.strip_prefix('='))
        {
            out.push(v.trim().to_owned());
        }
    }
    out
}

fn main() {
    let start = Instant::now();
    let op = std::env::args().nth(1).unwrap_or_default();
    let mut fields = vec![];
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line.is_empty() {
            break;
        }
        fields.push(line);
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    let gd = git_dir(cwd.clone());
    let urls = gd.as_deref().map(remotes).unwrap_or_default();
    let micros = start.elapsed().as_micros();
    if op == "get" {
        println!("username=sp1\npassword=not-a-secret");
    }
    if let Ok(log) = std::env::var("SP1_LOG") {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let list = |v: &[String]| {
            v.iter()
                .map(|x| format!("\"{}\"", esc(x)))
                .collect::<Vec<_>>()
                .join(",")
        };
        let line = format!(
            "{{\"op\":\"{}\",\"fields\":[{}],\"cwd\":\"{}\",\"git_dir\":\"{}\",\"remotes\":[{}],\"micros\":{}}}\n",
            esc(&op),
            list(&fields),
            esc(&cwd.display().to_string()),
            esc(&gd.map(|g| g.display().to_string()).unwrap_or_default()),
            list(&urls),
            micros
        );
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
}
