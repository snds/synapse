//! Fix-back (Stage 3 item 13, threat U7): the fixes you accepted go back to the original through
//! its own process, never around it.
//!
//! - **Whose workspace it is decides.** Your word comes first, then the workspace's own
//!   declaration (wsx's `06-context/profile.yaml` says `context: work` or `personal-solo`).
//!   Anything else is unresolved, and an unresolved workspace is treated as an employer's.
//! - **An employer's workspace gets nothing from here:** its fixes go through its own review.
//! - **Yours gets a branch** at the commit the import's snapshot was taken from, with one commit
//!   holding the fixes, for your review. It's made in a separate worktree, so your checkout and
//!   its uncommitted changes are never touched; your hooks run as they would for you; nothing is
//!   pushed.

use std::path::Path;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::snapshot::{git, is_git_top};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Owner {
    Personal,
    Employer,
}

impl Owner {
    pub fn parse(s: &str) -> Option<Owner> {
        match s {
            "personal" | "personal-solo" => Some(Owner::Personal),
            "employer" | "work" => Some(Owner::Employer),
            _ => None,
        }
    }
}

/// What a workspace says about itself, if anything.
pub fn declared(source: &Path) -> Option<Owner> {
    let text = std::fs::read_to_string(source.join("06-context/profile.yaml")).ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix("context:"))
        .map(|v| v.trim().trim_matches(['"', '\'']))
        .and_then(Owner::parse)
}

/// Whose workspace this is: your word, else its declaration. `None` is unresolved.
pub fn resolve(said: Option<Owner>, source: &Path) -> Option<Owner> {
    said.or_else(|| declared(source))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixBack {
    pub branch: String,
    /// The commit the branch starts from: the snapshot's.
    pub base: String,
    pub commit: String,
    pub files: Vec<String>,
    /// Always false: the branch stays on this computer for you to review and push.
    pub pushed: bool,
}

/// Runs git in `dir` with nothing to ask on a terminal; the error carries git's own words.
fn run(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        let why = String::from_utf8_lossy(&out.stderr);
        let said = String::from_utf8_lossy(&out.stdout);
        Err(format!(
            "git {}: {}",
            args.join(" "),
            format!("{why}{said}").trim()
        ))
    }
}

/// Makes the branch: a worktree at `base`, `apply` makes the fixes in it and names the files it
/// changed, one commit, then the worktree goes and the branch stays.
pub fn fix_back(
    source: &Path,
    base: &str,
    owner: Option<Owner>,
    branch: &str,
    message: &str,
    apply: &dyn Fn(&Path) -> Result<Vec<String>, String>,
) -> Result<FixBack, String> {
    match owner {
        Some(Owner::Personal) => {}
        Some(Owner::Employer) => {
            return Err("an employer's workspace takes fixes only through its own review; nothing is sent from here".to_owned());
        }
        None => return Err("say whose workspace this is first: yours, or an employer's".to_owned()),
    }
    if !is_git_top(source) {
        return Err(format!(
            "{} isn't a git workspace, so there's no branch to make; copy the fixes by hand",
            source.display()
        ));
    }
    if git(
        source,
        &["rev-parse", "--verify", &format!("{base}^{{commit}}")],
    )
    .is_none()
    {
        return Err(format!("{base} isn't a commit in {}", source.display()));
    }
    if git(
        source,
        &["rev-parse", "--verify", &format!("refs/heads/{branch}")],
    )
    .is_some()
    {
        return Err(format!("the branch {branch} already exists"));
    }
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let wt = tmp.path().join("fix-back");
    let wt_s = wt.to_string_lossy().into_owned();
    run(source, &["worktree", "add", "--detach", &wt_s, base])?;
    let made = (|| -> Result<FixBack, String> {
        let files = apply(&wt)?;
        if files.is_empty() {
            return Err("none of the accepted findings has a fix to make".to_owned());
        }
        let mut add = vec!["add", "--"];
        add.extend(files.iter().map(String::as_str));
        run(&wt, &add)?;
        run(&wt, &["commit", "-m", message])?;
        let commit = run(&wt, &["rev-parse", "HEAD"])?;
        run(source, &["branch", branch, &commit])?;
        Ok(FixBack {
            branch: branch.to_owned(),
            base: base.to_owned(),
            commit,
            files,
            pushed: false,
        })
    })();
    let _ = run(source, &["worktree", "remove", "--force", &wt_s]);
    let _ = run(source, &["worktree", "prune"]);
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        for args in [
            vec!["init", "-q", "-b", "main"],
            vec!["config", "user.name", "Test Person"],
            vec!["config", "user.email", "test@example.invalid"],
            vec!["config", "commit.gpgsign", "false"],
        ] {
            run(r, &args).unwrap();
        }
        std::fs::write(r.join("note.md"), "---\ndraft: yes\n---\n# Note\n").unwrap();
        run(r, &["add", "."]).unwrap();
        run(r, &["commit", "-q", "-m", "first"]).unwrap();
        d
    }

    #[test]
    fn your_workspace_gets_a_branch_and_your_checkout_is_untouched() {
        let d = repo();
        let r = d.path();
        let base = run(r, &["rev-parse", "HEAD"]).unwrap();
        // Work in progress in your checkout stays as it was.
        std::fs::write(r.join("wip.md"), "half done\n").unwrap();
        let apply = |wt: &Path| -> Result<Vec<String>, String> {
            std::fs::write(wt.join("note.md"), "---\ndraft: \"yes\"\n---\n# Note\n")
                .map_err(|e| e.to_string())?;
            Ok(vec!["note.md".to_owned()])
        };
        let f = fix_back(
            r,
            &base,
            Some(Owner::Personal),
            "sy/fix-back-test",
            "Fixes from an import",
            &apply,
        )
        .unwrap();
        assert!(!f.pushed);
        assert_eq!(f.files, ["note.md"]);
        assert_eq!(
            run(r, &["rev-parse", "sy/fix-back-test^"]).unwrap(),
            base,
            "one commit on the snapshot's"
        );
        assert_eq!(
            run(r, &["show", "sy/fix-back-test:note.md"]).unwrap(),
            "---\ndraft: \"yes\"\n---\n# Note"
        );
        assert_eq!(
            std::fs::read_to_string(r.join("note.md")).unwrap(),
            "---\ndraft: yes\n---\n# Note\n",
            "the checkout is unchanged"
        );
        assert!(r.join("wip.md").exists());
        assert_eq!(
            run(r, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap(),
            "main"
        );
        assert_eq!(
            run(r, &["worktree", "list"]).unwrap().lines().count(),
            1,
            "the worktree is gone"
        );
        assert!(
            fix_back(
                r,
                &base,
                Some(Owner::Personal),
                "sy/fix-back-test",
                "again",
                &apply
            )
            .unwrap_err()
            .contains("already exists")
        );
    }

    #[test]
    fn an_employer_or_unresolved_workspace_gets_nothing() {
        let d = repo();
        let r = d.path();
        let base = run(r, &["rev-parse", "HEAD"]).unwrap();
        let apply = |_: &Path| -> Result<Vec<String>, String> { panic!("nothing is made") };
        assert!(
            fix_back(r, &base, Some(Owner::Employer), "b", "m", &apply)
                .unwrap_err()
                .contains("employer")
        );
        assert!(
            fix_back(r, &base, None, "b", "m", &apply)
                .unwrap_err()
                .contains("whose workspace")
        );
        assert_eq!(run(r, &["branch", "--list"]).unwrap().lines().count(), 1);
        // A wsx workspace says whose it is.
        std::fs::create_dir_all(r.join("06-context")).unwrap();
        std::fs::write(
            r.join("06-context/profile.yaml"),
            "schema_version: \"0.2\"\ncontext: work\n",
        )
        .unwrap();
        assert_eq!(resolve(None, r), Some(Owner::Employer));
        assert_eq!(
            resolve(Some(Owner::Personal), r),
            Some(Owner::Personal),
            "your word first"
        );
    }

    #[test]
    fn a_failed_fix_leaves_no_branch_and_no_worktree() {
        let d = repo();
        let r = d.path();
        let base = run(r, &["rev-parse", "HEAD"]).unwrap();
        let none = |_: &Path| -> Result<Vec<String>, String> { Ok(Vec::new()) };
        assert!(
            fix_back(r, &base, Some(Owner::Personal), "b", "m", &none)
                .unwrap_err()
                .contains("no")
        );
        assert!(git(r, &["rev-parse", "--verify", "refs/heads/b"]).is_none());
        assert_eq!(run(r, &["worktree", "list"]).unwrap().lines().count(), 1);
        let plain = tempfile::tempdir().unwrap();
        assert!(
            fix_back(plain.path(), &base, Some(Owner::Personal), "b", "m", &none)
                .unwrap_err()
                .contains("isn't a git workspace")
        );
    }
}
