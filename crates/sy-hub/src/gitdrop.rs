//! The git fallback for the transport (Stage L item L5.9; security review LS11, exit test X15):
//! when the network, iroh and the relay are all down, claims still reach the other devices through
//! git.
//!
//! - **One ref per sender and receiver.** Each hub leaves its latest sealed frame for each peer on
//!   `refs/sy/drop/<from>/<to>` in a git remote both can reach (the person's own remote, or the git
//!   bundle store on the relay, L5.10). Only `<from>` ever writes it, so nothing needs merging.
//! - **The latest frame is enough.** A frame always starts where the receiver last said it had
//!   read, and carries every live lease and every recent release, so the newest one replaces the
//!   rest. An older frame read again changes no lease (the transport numbers frames).
//! - **Sealed.** A frame is opaque to the remote, its host and anyone who clones it ([`crate::seal`]).
//! - **Walled.** The transport uses a drop only when the persona walls put the drop's own remote in
//!   the open class, so nothing of this machine's ever lands in an employer's remote (D15).
//! - **Its own folder.** The drop is a bare repository the hub owns (`drop.git` beside
//!   `hub.sqlite`). It touches no project and no workspace file, so no proposal is needed.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::store::Store;
use crate::transport::{Link, Route};

/// The drop's folder, inside the hub's.
pub const DROP: &str = "drop.git";
/// Where the frames live in it.
pub const REF_PREFIX: &str = "refs/sy/drop/";
/// The file a frame commit holds.
const FILE: &str = "frame";

/// The git link: a bare repository whose `origin` both devices reach.
pub struct GitDrop {
    me: String,
    dir: PathBuf,
}

impl GitDrop {
    /// The hub's own drop, carrying frames through `remote` (a URL or a path).
    pub fn for_store(store: &Store, remote: &str) -> Result<GitDrop, String> {
        GitDrop::open(&store.device()?, &store.dir().join(DROP), remote)
    }

    /// A drop in `dir`, made if missing, for the device `me`, with `remote` as its `origin`.
    pub fn open(me: &str, dir: &Path, remote: &str) -> Result<GitDrop, String> {
        if !name_ok(me) {
            return Err(format!("{me}: not a device id"));
        }
        if !dir.join("HEAD").exists() {
            std::fs::create_dir_all(dir).map_err(|e| format!("the git drop: {e}"))?;
            git(dir, &["init", "-q", "--bare"], &[], None)?;
        }
        if git(dir, &["remote", "get-url", "origin"], &[], None).is_ok() {
            git(dir, &["remote", "set-url", "origin", remote], &[], None)?;
        } else {
            git(dir, &["remote", "add", "origin", remote], &[], None)?;
        }
        Ok(GitDrop {
            me: me.to_owned(),
            dir: dir.to_path_buf(),
        })
    }

    /// The drop's folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

/// A device id is safe as a ref component: letters, digits, `-`, `_` and `.`, not leading `.`.
fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && !s.starts_with('.')
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

impl Link for GitDrop {
    fn route(&self) -> Route {
        Route::Git
    }

    fn send(&self, to: &str, frame: &[u8]) -> Result<(), String> {
        if !name_ok(to) {
            return Err(format!("{to}: not a device id"));
        }
        let d = &self.dir;
        let blob = git(d, &["hash-object", "-w", "--stdin"], &[], Some(frame))?;
        let tree = git(
            d,
            &["mktree"],
            &[],
            Some(format!("100644 blob {}\t{FILE}\n", blob.trim()).as_bytes()),
        )?;
        let email = format!("{}@hub.sy.invalid", self.me);
        let who = [
            ("GIT_AUTHOR_NAME", "sy-hub".to_owned()),
            ("GIT_AUTHOR_EMAIL", email.clone()),
            ("GIT_COMMITTER_NAME", "sy-hub".to_owned()),
            ("GIT_COMMITTER_EMAIL", email),
        ];
        let commit = git(
            d,
            &[
                "commit-tree",
                "--no-gpg-sign",
                tree.trim(),
                "-m",
                "sy-hub frame",
            ],
            &who,
            None,
        )?;
        let refname = format!("{REF_PREFIX}{}/{to}", self.me);
        git(d, &["update-ref", &refname, commit.trim()], &[], None)?;
        git(
            d,
            &["push", "-q", "origin", &format!("+{refname}:{refname}")],
            &[],
            None,
        )?;
        Ok(())
    }

    fn take(&self) -> Result<Vec<Vec<u8>>, String> {
        let d = &self.dir;
        git(
            d,
            &[
                "fetch",
                "-q",
                "--no-tags",
                "origin",
                &format!("+{REF_PREFIX}*:{REF_PREFIX}*"),
            ],
            &[],
            None,
        )?;
        let refs = git(
            d,
            &["for-each-ref", "--format=%(refname)", REF_PREFIX],
            &[],
            None,
        )?;
        let mine_out = format!("{REF_PREFIX}{}/", self.me);
        let mine_in = format!("/{}", self.me);
        let mut out = Vec::new();
        for r in refs.lines().map(str::trim) {
            if r.starts_with(&mine_out) || !r.ends_with(&mine_in) {
                continue;
            }
            if let Ok(f) = git(d, &["cat-file", "blob", &format!("{r}:{FILE}")], &[], None) {
                out.push(f.into_bytes());
            }
        }
        Ok(out)
    }

    fn git_dir(&self) -> Option<PathBuf> {
        Some(self.dir.clone())
    }
}

fn git(
    dir: &Path,
    args: &[&str],
    env: &[(&str, String)],
    input: Option<&[u8]>,
) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.arg(format!("--git-dir={}", dir.display())).args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    crate::run_git(cmd, args.first().copied().unwrap_or("git"), input)
}
