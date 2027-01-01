//! The git commit guard (Stage L item L5.6, D239, D266): the hard stop for apps whose hooks can't
//! pause a write.
//!
//! `sy setup git <repo>` places one marked block in the repository's `pre-commit` and `commit-msg`
//! hooks. Each block runs `sy sessions guard …`:
//!
//! - **pre-commit:** the committing session's staged files are checked as writes. A file whose
//!   writes are paused for that session stops the commit, with who continues and why.
//! - **commit-msg:** each `Sy-Lease` trailer is fenced (L5.4). A stale one (a late commit from an
//!   old holder) stops the commit.
//!
//! The hooks live in the repository's shared hooks folder, so every worktree gets them. Like the
//! app hooks (L5.2), the blocks are written by the Surface installer ([`crate::install`]): a plan
//! first, a record and a backup for each file, and an uninstall that puts each file back byte for
//! byte while it is as Synapse left it. The records are `marked-block` with content `hooks`.
//!
//! - **It fails open (LS11).** When `sy` is gone the block does nothing; when the hub can't answer,
//!   the guard lets the commit through.
//! - **A hook file Synapse can't safely add to** is left alone with the reason: one that isn't a
//!   shell script, or a hooks folder another tool manages (`core.hooksPath`). The plan then shows the
//!   line to add by hand.
//! - The block goes right after the script's first line, so an `exit` further down can't skip it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::install::{InstallPlan, Planned, Skipped};

/// The hooks the guard goes in.
pub const HOOKS: [&str; 2] = ["pre-commit", "commit-msg"];
const BEGIN: &str =
    "# sy:begin guard (Synapse's commit check; `sy setup git <repo> --uninstall` removes it)";
const END: &str = "# sy:end guard";
/// What a hook file Synapse makes starts with.
const SHEBANG: &str = "#!/bin/sh\n";
/// The surface name the guard's install records are kept under.
pub const RECORDS: &str = "git-guard";

/// A word for `sh`, which git runs hooks with on Windows too: single quotes keep every `\` and `$`.
fn sh_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-:+@%".contains(c))
    {
        return s.to_owned();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The command line one hook runs. Git's own variables are taken out first, so `sy` reads every
/// worktree of the repository, not only the one being committed.
pub fn line(hook: &str, sy: &Path, store: Option<&Path>) -> String {
    let sy = sh_quote(&sy.display().to_string());
    let store = store
        .map(|s| format!(" --store {}", sh_quote(&s.display().to_string())))
        .unwrap_or_default();
    let clean = "env -u GIT_DIR -u GIT_INDEX_FILE -u GIT_WORK_TREE -u GIT_PREFIX";
    match hook {
        "pre-commit" => format!(
            "if [ -x {sy} ]; then git diff --cached --name-only -z | {clean} {sy} sessions guard pre-commit --staged-z{store} || exit 1; fi"
        ),
        _ => format!(
            "if [ -x {sy} ]; then {clean} {sy} sessions guard commit-msg \"$1\"{store} || exit 1; fi"
        ),
    }
}

/// The marked block for one hook.
pub fn block(hook: &str, sy: &Path, store: Option<&Path>) -> String {
    format!("{BEGIN}\n{}\n{END}\n", line(hook, sy, store))
}

/// Where the block is in a hook file: from its first line to the end of its last.
pub fn block_span(text: &str) -> Option<(usize, usize)> {
    let start = text.find(BEGIN)?;
    let rel = text[start..].find(END)?;
    let mut end = start + rel + END.len();
    if text[end..].starts_with('\n') {
        end += 1;
    }
    Some((start, end))
}

/// Whether a hook file's first line runs it with a POSIX shell, so a line of `sh` can go in.
fn is_shell(text: &str) -> bool {
    let first = text.lines().next().unwrap_or("");
    let Some(rest) = first.strip_prefix("#!") else {
        return false;
    };
    let mut words = rest.split_whitespace();
    let prog = words.next().unwrap_or("");
    let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_owned();
    let shell = if name(prog) == "env" {
        words.find(|w| !w.starts_with('-')).map(name)
    } else {
        Some(name(prog))
    };
    matches!(
        shell.as_deref(),
        Some("sh" | "bash" | "dash" | "zsh" | "ksh" | "ash")
    )
}

/// The hook file with the block in place: replaced where it is, else right after the first line.
/// A new file is a `sh` script holding the block alone.
pub fn with_block(text: &str, block: &str) -> Result<String, String> {
    if let Some((a, b)) = block_span(text) {
        return Ok(format!("{}{block}{}", &text[..a], &text[b..]));
    }
    if text.is_empty() {
        return Ok(format!("{SHEBANG}{block}"));
    }
    if !is_shell(text) {
        return Err("it isn't a shell script, so Synapse can't add a line to it".to_owned());
    }
    let cut = text.find('\n').map_or(text.len(), |i| i + 1);
    let head = &text[..cut];
    let sep = if head.ends_with('\n') { "" } else { "\n" };
    Ok(format!("{head}{sep}{block}{}", &text[cut..]))
}

/// The hook file with the block taken out.
pub fn without_block(text: &str) -> String {
    match block_span(text) {
        Some((a, b)) => format!("{}{}", &text[..a], &text[b..]),
        None => text.to_owned(),
    }
}

/// Whether what's left after taking the block out is only the first line Synapse wrote.
pub fn nothing_else(text: &str) -> bool {
    text == SHEBANG || text.trim().is_empty()
}

/// The folder git runs this repository's hooks from, and whether another tool set it
/// (`core.hooksPath`).
pub fn hooks_dir(repo: &Path) -> Result<(PathBuf, bool), String> {
    let git = |args: &[&str]| -> Result<String, String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_WORK_TREE")
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        } else {
            Err(format!(
                "{}: not a git repository ({})",
                repo.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    };
    let dir = git(&["rev-parse", "--path-format=absolute", "--git-path", "hooks"])?;
    let managed = git(&["config", "--get", "core.hooksPath"]).is_ok_and(|v| !v.is_empty());
    Ok((PathBuf::from(dir), managed))
}

/// Plans the guard's blocks for the repository at `repo`. Writes nothing;
/// [`crate::install::apply`] writes the plan.
pub fn plan(repo: &Path, sy: &Path, store: Option<&Path>) -> Result<InstallPlan, String> {
    let (dir, managed) = hooks_dir(repo)?;
    let mut plan = InstallPlan {
        surface: RECORDS.to_owned(),
        label: "Git commit guard".to_owned(),
        persona: None,
        writes: Vec::new(),
        skipped: Vec::new(),
    };
    for hook in HOOKS {
        let path = dir.join(hook);
        let b = block(hook, sy, store);
        if managed {
            plan.skipped.push(Skipped {
                path: path.display().to_string(),
                why: format!(
                    "core.hooksPath is set, so another tool manages these hooks; add this line to its {hook} hook: {}",
                    line(hook, sy, store)
                ),
            });
            continue;
        }
        let before = std::fs::read(&path).ok();
        let text = before
            .as_deref()
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default();
        match with_block(&text, &b) {
            Err(e) => plan.skipped.push(Skipped {
                path: path.display().to_string(),
                why: format!(
                    "{e}; left alone. Add this line to it by hand: {}",
                    line(hook, sy, store)
                ),
            }),
            Ok(after) if before.as_deref() == Some(after.as_bytes()) => {
                plan.skipped.push(Skipped {
                    path: path.display().to_string(),
                    why: "already in place".to_owned(),
                });
            }
            Ok(after) => plan.writes.push(Planned {
                path: path.display().to_string(),
                level: "project".to_owned(),
                mode: "marked-block".to_owned(),
                content: vec!["hooks".to_owned()],
                before,
                after: after.into_bytes(),
                shown: b,
            }),
        }
    }
    Ok(plan)
}

/// Whether a record is one of the guard's: a marked block of hooks.
pub fn is_guard(r: &crate::install::Record) -> bool {
    r.mode == "marked-block" && r.content.iter().any(|c| c == "hooks")
}

#[cfg(test)]
#[path = "guard_tests.rs"]
mod tests;
