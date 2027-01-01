//! Import A (Stage 3 item 3): a pinned, read-only snapshot of a source, beside it a manifest.
//! The source is only read, never written.
//!
//! - **A git workspace** is exported at a commit (`HEAD` unless one is named): its tracked files
//!   only, with no `.git` folder and no hooks, by `git archive` into the system's `tar`. Changes
//!   not yet committed aren't in it; the manifest says when there were some.
//! - **A folder without git** is copied as it is, except `.git` folders, nested repositories
//!   (folders with their own `.git`), which are separate projects, and what its own `.gitignore`
//!   files keep local (U5): a git source's snapshot never has those, since they're never
//!   committed, and a copy shouldn't either. The manifest counts them.
//! - **Links are copied as links, never followed** (U3); the plan later keeps those that stay
//!   inside and excludes the rest.
//! - **Read-only:** every file and folder of the snapshot loses its write permission.
//! - **A runaway source stops** at [`MAX_FILES`], and what was copied is removed.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

/// The most files a snapshot holds before it stops.
pub const MAX_FILES: usize = 200_000;

/// The manifest beside a snapshot, `<snapshot>.snapshot.json` (the shape T1 and T1b have).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The corpus set it belongs to, when it's one (`T1b`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
    pub source: String,
    /// The commit, for a git source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub taken: String,
    pub files: usize,
    pub markdown_files: usize,
    #[serde(default)]
    pub links: usize,
    /// A git source had changes not yet committed, which the snapshot leaves out.
    #[serde(default)]
    pub uncommitted_left_out: bool,
    /// Files a folder without git keeps local through its own `.gitignore`, left out (U5).
    #[serde(default)]
    pub ignored_left_out: usize,
    pub local_only: bool,
    pub note: String,
}

pub fn manifest_path(snapshot: &Path) -> PathBuf {
    let name = snapshot
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    snapshot.with_file_name(format!("{name}.snapshot.json"))
}

pub(crate) fn git(source: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(source)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Whether `source` is the top of a git work tree.
pub(crate) fn is_git_top(source: &Path) -> bool {
    let Some(top) = git(source, &["rev-parse", "--show-toplevel"]) else {
        return false;
    };
    match (std::fs::canonicalize(&top), std::fs::canonicalize(source)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Counts what a snapshot holds: (files, markdown files, links).
fn count(root: &Path) -> (usize, usize, usize) {
    let mut out = (0, 0, 0);
    for rel in crate::folder_files(root) {
        let p = root.join(&rel);
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.file_type().is_symlink() => out.2 += 1,
            Ok(_) => {
                out.0 += 1;
                if rel.ends_with(".md") {
                    out.1 += 1;
                }
            }
            Err(_) => {}
        }
    }
    out
}

/// What a folder without git shares: every path its own `.gitignore` files don't keep local
/// (U5). Only the folder's rules count: not the machine's global ignore file, not `.ignore`
/// files, nothing above the folder. Links aren't followed.
fn shared(from: &Path) -> std::collections::HashSet<PathBuf> {
    ignore::WalkBuilder::new(from)
        .hidden(false)
        .ignore(false)
        .parents(false)
        .git_global(false)
        .git_exclude(false)
        .git_ignore(true)
        .require_git(false)
        .follow_links(false)
        .build()
        .flatten()
        .map(ignore::DirEntry::into_path)
        .collect()
}

/// Files under a path, links counted and never followed.
fn files_under(p: &Path) -> usize {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::read_dir(p)
            .map(|es| es.flatten().map(|e| files_under(&e.path())).sum())
            .unwrap_or(0),
        Ok(_) => 1,
        Err(_) => 0,
    }
}

/// What copying a folder without git counts.
#[derive(Default)]
struct Copied {
    files: usize,
    ignored: usize,
}

/// Copies a folder without git, links as links, skipping `.git`, nested repositories and what the
/// folder's `.gitignore` keeps local (`shared`).
fn copy_tree(
    from: &Path,
    to: &Path,
    shared: &std::collections::HashSet<PathBuf>,
    n: &mut Copied,
) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let entries = std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
    for e in entries.flatten() {
        let name = e.file_name();
        let (src, dst) = (e.path(), to.join(&name));
        let t = e
            .file_type()
            .map_err(|err| format!("{}: {err}", src.display()))?;
        if name != ".git" && !shared.contains(&src) {
            n.ignored += files_under(&src);
            continue;
        }
        if t.is_symlink() {
            let target =
                std::fs::read_link(&src).map_err(|err| format!("{}: {err}", src.display()))?;
            #[cfg(unix)]
            std::os::unix::fs::symlink(&target, &dst)
                .map_err(|err| format!("{}: {err}", dst.display()))?;
            #[cfg(not(unix))]
            {
                let _ = target;
                return Err(format!(
                    "{}: links can't be copied on this system yet",
                    src.display()
                ));
            }
        } else if t.is_dir() {
            if name == ".git" || src.join(".git").exists() {
                continue;
            }
            copy_tree(&src, &dst, shared, n)?;
        } else if t.is_file() {
            n.files += 1;
            if n.files > MAX_FILES {
                return Err(format!(
                    "more than {MAX_FILES} files: is this the folder you meant?"
                ));
            }
            std::fs::copy(&src, &dst).map_err(|err| format!("{}: {err}", src.display()))?;
        }
    }
    Ok(())
}

/// Removes write permission from everything in a snapshot, deepest first.
fn make_read_only(root: &Path) -> Result<(), String> {
    fn walk(p: &Path) -> Result<(), String> {
        let meta = std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if meta.file_type().is_symlink() {
            return Ok(());
        }
        if meta.is_dir() {
            for e in std::fs::read_dir(p)
                .map_err(|e| format!("{}: {e}", p.display()))?
                .flatten()
            {
                walk(&e.path())?;
            }
        }
        let mut perms = meta.permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(p, perms).map_err(|e| format!("{}: {e}", p.display()))
    }
    walk(root)
}

/// Puts write permission back so a snapshot can be removed (after a failure, or by the tests).
pub fn make_writable(root: &Path) {
    fn walk(p: &Path) {
        let Ok(meta) = std::fs::symlink_metadata(p) else {
            return;
        };
        if meta.file_type().is_symlink() {
            return;
        }
        let mut perms = meta.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(p, perms);
        if meta.is_dir()
            && let Ok(entries) = std::fs::read_dir(p)
        {
            for e in entries.flatten() {
                walk(&e.path());
            }
        }
    }
    walk(root);
}

/// A path with links resolved, through its nearest folder that exists: a folder not made yet can
/// still be found to sit inside another (macOS's temporary folders are behind a link).
fn resolved(p: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut at = p;
    while !at.exists() {
        match (at.file_name(), at.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name.to_owned());
                at = parent;
            }
            _ => break,
        }
    }
    let mut out = std::fs::canonicalize(at).unwrap_or_else(|_| at.to_path_buf());
    for name in rest.iter().rev() {
        out.push(name);
    }
    out
}

/// Takes a snapshot of `source` into `into/<name>@<commit or time>`. `stamp` is the time, for the
/// manifest (RFC 3339) and, for a folder without git, the snapshot's name.
pub fn take(
    source: &Path,
    into: &Path,
    name: Option<&str>,
    rev: Option<&str>,
    stamp: &str,
) -> Result<(PathBuf, Manifest), String> {
    let source = std::fs::canonicalize(source).map_err(|e| format!("{}: {e}", source.display()))?;
    let base = name.map(str::to_owned).unwrap_or_else(|| {
        source.file_name().map_or_else(
            || "workspace".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
    });
    let git_source = is_git_top(&source);
    let (dest, commit, dirty) = if git_source {
        let rev = rev.unwrap_or("HEAD");
        let full = git(
            &source,
            &["rev-parse", "--verify", &format!("{rev}^{{commit}}")],
        )
        .ok_or_else(|| format!("{rev} isn't a commit in {}", source.display()))?;
        let short: String = full.chars().take(7).collect();
        let dirty = git(&source, &["status", "--porcelain"]).is_some_and(|s| !s.is_empty());
        (into.join(format!("{base}@{short}")), Some(full), dirty)
    } else {
        if rev.is_some() {
            return Err(format!(
                "{} isn't a git workspace, so it has no commits to pick",
                source.display()
            ));
        }
        let when: String = stamp
            .chars()
            .filter(char::is_ascii_digit)
            .take(14)
            .collect();
        (into.join(format!("{base}@{when}")), None, false)
    };
    if dest.exists() {
        return Err(format!("{} exists already", dest.display()));
    }
    if resolved(&dest).starts_with(&source) {
        return Err("the snapshot can't go inside its source".to_owned());
    }
    std::fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let mut copied = Copied::default();
    let made = if let Some(full) = &commit {
        export_git(&source, full, &dest)
    } else {
        copy_tree(&source, &dest, &shared(&source), &mut copied)
    };
    let made = made.and_then(|()| {
        let (files, md, links) = count(&dest);
        if files > MAX_FILES {
            return Err(format!(
                "more than {MAX_FILES} files: is this the folder you meant?"
            ));
        }
        Ok((files, md, links))
    });
    let (files, markdown_files, links) = match made {
        Ok(c) => c,
        Err(e) => {
            make_writable(&dest);
            let _ = std::fs::remove_dir_all(&dest);
            return Err(e);
        }
    };
    make_read_only(&dest)?;
    let manifest = Manifest {
        set: None,
        source: source.display().to_string(),
        commit,
        taken: stamp.to_owned(),
        files,
        markdown_files,
        links,
        uncommitted_left_out: dirty,
        ignored_left_out: copied.ignored,
        local_only: true,
        note: "Read-only snapshot for an import. It stays on this computer: never push or share it, or copy it into a repo.".to_owned(),
    };
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    std::fs::write(manifest_path(&dest), text + "\n").map_err(|e| e.to_string())?;
    Ok((dest, manifest))
}

/// `git archive <commit>` unpacked by the system's `tar` into `dest`.
fn export_git(source: &Path, commit: &str, dest: &Path) -> Result<(), String> {
    let mut archive = Command::new("git")
        .arg("-C")
        .arg(source)
        // The bytes as they were committed, with no CRLF added on Windows.
        .args(["-c", "core.autocrlf=false", "-c", "core.eol=lf"])
        .args(["archive", "--format=tar", commit])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("can't run git: {e}"))?;
    let stdout = archive.stdout.take().ok_or("git archive gave no output")?;
    let untar = Command::new("tar")
        .args(["-x", "-f", "-", "-C"])
        .arg(dest)
        .stdin(stdout)
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("can't run tar: {e}"))?;
    let archived = archive.wait_with_output().map_err(|e| e.to_string())?;
    if !archived.status.success() {
        return Err(format!(
            "git archive failed: {}",
            String::from_utf8_lossy(&archived.stderr).trim()
        ));
    }
    if !untar.status.success() {
        return Err(format!(
            "tar failed: {}",
            String::from_utf8_lossy(&untar.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            ok.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&ok.stderr)
        );
    }

    #[test]
    fn a_git_source_is_snapshotted_at_its_commit_read_only() {
        let src = tempfile::tempdir().unwrap();
        let s = src.path();
        run(s, &["init", "-q"]);
        std::fs::create_dir_all(s.join("notes")).unwrap();
        std::fs::write(s.join("notes/a.md"), "a\n").unwrap();
        std::fs::write(s.join("data.json"), "{}\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("notes/a.md", s.join("alias.md")).unwrap();
        run(s, &["add", "-A"]);
        run(
            s,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-qm",
                "seed",
            ],
        );
        std::fs::write(s.join("notes/uncommitted.md"), "not in the snapshot\n").unwrap();
        let out = tempfile::tempdir().unwrap();
        let (dest, m) = take(s, out.path(), Some("src"), None, "2026-10-18T20:00:00Z").unwrap();
        assert!(
            dest.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("src@")
        );
        assert_eq!((m.files, m.markdown_files), (2, 1));
        #[cfg(unix)]
        assert_eq!(m.links, 1);
        assert!(m.uncommitted_left_out, "the change not committed is noted");
        assert!(!dest.join("notes/uncommitted.md").exists());
        assert!(!dest.join(".git").exists());
        assert!(
            std::fs::metadata(dest.join("notes/a.md"))
                .unwrap()
                .permissions()
                .readonly()
        );
        assert!(
            std::fs::write(dest.join("notes/a.md"), "x").is_err(),
            "read-only"
        );
        let back: Manifest =
            serde_json::from_str(&std::fs::read_to_string(manifest_path(&dest)).unwrap()).unwrap();
        assert_eq!(back, m);
        assert!(
            take(s, out.path(), Some("src"), None, "later")
                .unwrap_err()
                .contains("exists already")
        );
        assert!(
            take(s, out.path(), Some("other"), Some("no-such-rev"), "x")
                .unwrap_err()
                .contains("isn't a commit")
        );
        make_writable(&dest);
    }

    #[test]
    fn a_folders_own_gitignore_keeps_files_out() {
        // U5: a walled workspace's personal file, and a build folder, kept local by the source's
        // own .gitignore. A rule above the source, like a home folder's, doesn't count.
        let outer = tempfile::tempdir().unwrap();
        std::fs::write(outer.path().join(".gitignore"), "*.md\n").unwrap();
        let s = outer.path().join("ws");
        for (rel, text) in [
            (".gitignore", "06-context/personal.md\nbuild/\n"),
            ("AGENTS.md", "# Contract\n"),
            ("06-context/personal.md", "private\n"),
            ("06-context/work.md", "shared\n"),
            ("build/a.bin", "x"),
            ("build/deep/b.bin", "y"),
        ] {
            std::fs::create_dir_all(s.join(rel).parent().unwrap()).unwrap();
            std::fs::write(s.join(rel), text).unwrap();
        }
        let out = tempfile::tempdir().unwrap();
        let (dest, m) = take(&s, out.path(), Some("ws"), None, "2026-10-19T20:00:00Z").unwrap();
        assert!(!dest.join("06-context/personal.md").exists(), "kept local");
        assert!(!dest.join("build").exists());
        assert!(
            dest.join("06-context/work.md").exists() && dest.join("AGENTS.md").exists(),
            "only the source's own rules count"
        );
        assert!(dest.join(".gitignore").exists());
        assert_eq!(
            (m.files, m.ignored_left_out),
            (3, 3),
            "copied: .gitignore, AGENTS.md, work.md"
        );
        make_writable(&dest);
    }

    #[test]
    fn a_folder_is_copied_without_git_or_nested_repositories() {
        let src = tempfile::tempdir().unwrap();
        let s = src.path();
        std::fs::create_dir_all(s.join("notes")).unwrap();
        std::fs::write(s.join("notes/a.md"), "a\n").unwrap();
        std::fs::create_dir_all(s.join("nested/.git")).unwrap();
        std::fs::write(s.join("nested/code.rs"), "fn main() {}\n").unwrap();
        let out = tempfile::tempdir().unwrap();
        let (dest, m) = take(s, out.path(), Some("vault"), None, "2026-10-18T20:00:00Z").unwrap();
        assert!(
            dest.file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("@20261018200000")
        );
        assert_eq!(m.files, 1);
        assert!(m.commit.is_none());
        assert!(
            !dest.join("nested").exists(),
            "a nested repository is its own project"
        );
        assert!(
            take(s, out.path(), Some("v2"), Some("HEAD"), "x")
                .unwrap_err()
                .contains("isn't a git workspace")
        );
        assert!(
            take(s, &s.join("inside"), None, None, "2026")
                .unwrap_err()
                .contains("inside its source")
        );
        make_writable(&dest);
    }
}
