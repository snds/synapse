//! Commits a bulk fix's files to the workspace (Sean's app feedback, 2026-10-28: a bulk fix is
//! "made, committed and merged"). Only the files the fix wrote are committed, so anything else
//! you have staged or changed stays as it was. The commit lands on the branch the workspace has
//! checked out, which is what merged means for a workspace worked on one branch.

use std::path::Path;
use std::process::Command;

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git didn't run: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Commits `paths` (relative to `root`) with `message`, and answers the new commit's short hash.
pub fn commit(root: &Path, paths: &[String], message: &str) -> Result<String, String> {
    if paths.is_empty() {
        return Err("nothing was written, so there's nothing to commit".to_owned());
    }
    if git(root, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Ok("true") {
        return Err(
            "the workspace isn't a git repository, so the fixes are saved but not committed"
                .to_owned(),
        );
    }
    let mut add = vec!["add", "-A", "--"];
    add.extend(paths.iter().map(String::as_str));
    git(root, &add).map_err(|e| format!("the fixes are saved, but git couldn't add them: {e}"))?;
    let mut commit = vec!["commit", "-q", "--only", "-m", message, "--"];
    commit.extend(paths.iter().map(String::as_str));
    git(root, &commit).map_err(|e| format!("the fixes are saved, but not committed: {e}"))?;
    git(root, &["rev-parse", "--short", "HEAD"])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for args in [
            &["init", "-q"][..],
            &["config", "user.email", "t@example.com"],
            &["config", "user.name", "T"],
            &["config", "commit.gpgsign", "false"],
        ] {
            git(d.path(), args).unwrap();
        }
        std::fs::write(d.path().join("a.md"), "a\n").unwrap();
        std::fs::write(d.path().join("b.md"), "b\n").unwrap();
        git(d.path(), &["add", "."]).unwrap();
        git(d.path(), &["commit", "-q", "-m", "first"]).unwrap();
        d
    }

    #[test]
    fn only_the_fixed_files_are_committed() {
        let d = repo();
        std::fs::write(d.path().join("a.md"), "fixed\n").unwrap();
        // Your own staged change elsewhere stays staged and out of the commit.
        std::fs::write(d.path().join("b.md"), "mine\n").unwrap();
        git(d.path(), &["add", "b.md"]).unwrap();
        let sha = commit(d.path(), &["a.md".to_owned()], "Agent fixes for 1 file").unwrap();
        assert!(!sha.is_empty());
        let files = git(d.path(), &["show", "--name-only", "--format=", "HEAD"]).unwrap();
        assert_eq!(files, "a.md");
        let staged = git(d.path(), &["diff", "--cached", "--name-only"]).unwrap();
        assert_eq!(staged, "b.md");
    }

    #[test]
    fn a_folder_that_isnt_a_repository_says_so() {
        let d = tempfile::tempdir().unwrap();
        let e = commit(d.path(), &["a.md".to_owned()], "x").unwrap_err();
        assert!(e.contains("isn't a git repository"), "{e}");
    }
}
