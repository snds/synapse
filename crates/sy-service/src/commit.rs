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
    commit_prepared(root, paths, message, &|| Ok(()))
}

/// The paths git shows as changed or new right now (`git status --porcelain`).
fn dirty(root: &Path) -> Result<std::collections::BTreeSet<String>, String> {
    let out = git(
        root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    Ok(out
        .split('\0')
        .filter(|e| e.len() > 3)
        .map(|e| e[3..].to_owned())
        .collect())
}

/// [`commit`], after `prepare` (the workspace's trusted `before-commit` runs, D191) has brought
/// its generated files up to date. The commit takes `paths` and exactly the files `prepare`
/// changed or made: a file you had already changed yourself is never swept in.
pub fn commit_prepared(
    root: &Path,
    paths: &[String],
    message: &str,
    prepare: &dyn Fn() -> Result<(), String>,
) -> Result<String, String> {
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
    let unstage = |all: &[String]| {
        let mut reset = vec!["reset", "-q", "--"];
        reset.extend(all.iter().map(String::as_str));
        git(root, &reset).is_ok()
    };
    let before = dirty(root).unwrap_or_default();
    if let Err(e) = prepare() {
        let unstaged = unstage(paths);
        return Err(format!(
            "the fixes are in the files but not committed{}: {e}",
            if unstaged {
                " (and not left staged)"
            } else {
                "; they're still staged"
            }
        ));
    }
    let made: Vec<String> = dirty(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| !before.contains(p) && !paths.contains(p))
        .collect();
    let mut all: Vec<String> = paths.to_vec();
    if !made.is_empty() {
        let mut add = vec!["add", "-A", "--"];
        add.extend(made.iter().map(String::as_str));
        git(root, &add).map_err(|e| format!("git couldn't add what the workspace rebuilt: {e}"))?;
        all.extend(made);
    }
    let mut commit = vec!["commit", "-q", "--only", "-m", message, "--"];
    commit.extend(all.iter().map(String::as_str));
    if let Err(e) = git(root, &commit) {
        // A refused commit (a workspace's own hook, say) must not leave the files staged: staged
        // and uncommitted, they block every later merge and pull. The fixes stay in the files.
        let unstaged = unstage(&all);
        return Err(format!(
            "the fixes are in the files but not committed{}: {e}",
            if unstaged {
                " (and not left staged)"
            } else {
                "; they're still staged"
            }
        ));
    }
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
    fn a_refused_commit_leaves_nothing_staged() {
        // The workspace's own pre-commit hook refuses (as its H1 lane did on 2026-11-06, when the
        // generated registry was stale): the fix stays in the file, unstaged, so later merges work.
        let d = repo();
        let hooks = d.path().join(".git/hooks");
        std::fs::write(
            hooks.join("pre-commit"),
            "#!/bin/sh\necho 'blocked [H1] stale' >&2\nexit 1\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                hooks.join("pre-commit"),
                std::fs::Permissions::from_mode(0o755),
            )
            .unwrap();
        }
        std::fs::write(d.path().join("a.md"), "fixed\n").unwrap();
        let e = commit(d.path(), &["a.md".to_owned()], "Agent fixes").unwrap_err();
        assert!(
            e.contains("not committed (and not left staged)") && e.contains("blocked [H1]"),
            "{e}"
        );
        assert_eq!(
            git(d.path(), &["diff", "--cached", "--name-only"]).unwrap(),
            "",
            "nothing staged"
        );
        assert_eq!(
            std::fs::read_to_string(d.path().join("a.md")).unwrap(),
            "fixed\n",
            "the fix is kept"
        );
    }

    #[test]
    fn what_the_workspace_rebuilds_rides_along_and_your_own_edits_dont() {
        // D191: the workspace's before-commit run rebuilds a generated file (as its registry
        // rebuild does); the commit takes the fix and that file, never a file you'd changed.
        let d = repo();
        std::fs::write(d.path().join("a.md"), "fixed\n").unwrap();
        std::fs::write(d.path().join("b.md"), "mine, unstaged\n").unwrap();
        let root = d.path().to_path_buf();
        let sha = commit_prepared(d.path(), &["a.md".to_owned()], "Agent fixes", &|| {
            std::fs::write(root.join("registry.json"), "{\"rebuilt\": true}\n")
                .map_err(|e| e.to_string())
        })
        .unwrap();
        assert!(!sha.is_empty());
        let files = git(d.path(), &["show", "--name-only", "--format=", "HEAD"]).unwrap();
        assert_eq!(files, "a.md\nregistry.json");
        assert_eq!(git(d.path(), &["status", "--porcelain"]).unwrap(), "M b.md");
        // A step that fails leaves nothing staged, and says why.
        std::fs::write(d.path().join("a.md"), "fixed again\n").unwrap();
        let e = commit_prepared(d.path(), &["a.md".to_owned()], "Agent fixes", &|| {
            Err("nightly couldn't prepare the commit".to_owned())
        })
        .unwrap_err();
        assert!(
            e.contains("not left staged") && e.contains("nightly"),
            "{e}"
        );
        assert_eq!(
            git(d.path(), &["diff", "--cached", "--name-only"]).unwrap(),
            ""
        );
    }

    #[test]
    fn a_folder_that_isnt_a_repository_says_so() {
        let d = tempfile::tempdir().unwrap();
        let e = commit(d.path(), &["a.md".to_owned()], "x").unwrap_err();
        assert!(e.contains("isn't a git repository"), "{e}");
    }
}
