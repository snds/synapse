//! What the tree-based adapters share: where a location is, a read-only git checkout in the cache,
//! the content hash of an item inside a tree, and a copy of it into a scratch folder.
//!
//! **Git is run defensively.** A checkout never runs the repository's hooks, never follows its
//! submodules, and writes symlinks as plain files, so a hostile repository can't point an item at
//! a file outside it. A location that starts with `-` is refused, so it can't pass as a git option.

use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::Context;

/// Where a location points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Where {
    /// A local folder that isn't a git repository: read in place.
    Folder(PathBuf),
    /// A git repository: a URL, `owner/repo` on GitHub (as its `https://` URL) or a local
    /// repository (as its path). It is read through a checkout in the cache.
    Git(String),
}

impl Where {
    /// Reads a location. A relative local path is taken from the workspace root.
    pub fn of(location: &str, cx: &Context) -> Result<Where, String> {
        let l = location.trim();
        if l.is_empty() {
            return Err("the location is empty".to_owned());
        }
        if l.starts_with('-') {
            return Err(format!("{l}: a location can't start with '-'"));
        }
        if l.starts_with("http://") {
            return Err(format!("{l}: only https:// addresses are read"));
        }
        if ["https://", "ssh://", "git@", "file://"]
            .iter()
            .any(|p| l.starts_with(p))
        {
            return Ok(Where::Git(l.to_owned()));
        }
        let local = local_path(l, cx);
        if local.is_dir() {
            return Ok(if local.join(".git").exists() {
                Where::Git(local.to_string_lossy().into_owned())
            } else {
                Where::Folder(local)
            });
        }
        if is_owner_repo(l) {
            return Ok(Where::Git(format!(
                "https://github.com/{}.git",
                l.trim_end_matches(".git")
            )));
        }
        Err(format!(
            "{l}: not a local folder, a git address, or owner/repo on GitHub"
        ))
    }
}

/// A local path, taken from the workspace root when relative.
pub fn local_path(location: &str, cx: &Context) -> PathBuf {
    let p = Path::new(location);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cx.workspace.join(p)
    }
}

/// `owner/repo`: two plain names joined by one slash.
pub fn is_owner_repo(s: &str) -> bool {
    let mut parts = s.split('/');
    let ok = |p: Option<&str>| {
        p.is_some_and(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
    };
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

/// A read-only checkout of a git repository, at the commit it was read at. It holds the cache
/// folder's lock while it lives, so nothing else moves the folder to another commit while it is
/// read. Keep it alive until the reading is done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkout {
    pub root: PathBuf,
    pub commit: String,
    pub held: Held,
}

/// The lock on one checkout folder in the cache (L2.3: the listener and a person's own `sy sources
/// list` may read one source at the same time). It is an exclusive file lock on a file beside the
/// folder, so it works across threads and across processes. It is let go when the last copy of
/// it is dropped.
#[derive(Debug, Clone)]
pub struct Held(#[allow(dead_code)] Arc<std::fs::File>);

impl PartialEq for Held {
    fn eq(&self, _: &Held) -> bool {
        true
    }
}

impl Eq for Held {}

impl Held {
    /// Waits for the lock on `dir`'s checkout, then holds it.
    pub fn take(dir: &Path) -> Result<Held, String> {
        let parent = dir.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("can't make the cache folder {}: {e}", parent.display()))?;
        let mut name = dir.file_name().unwrap_or_default().to_os_string();
        name.push(".lock");
        let path = parent.join(name);
        let f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| format!("can't open the cache lock {}: {e}", path.display()))?;
        f.lock()
            .map_err(|e| format!("can't lock the cache {}: {e}", path.display()))?;
        Ok(Held(Arc::new(f)))
    }
}

/// The cache folder that holds the checkout of `url` at `git_ref`.
pub fn checkout_dir(url: &str, git_ref: Option<&str>, cx: &Context) -> PathBuf {
    let key = {
        let mut h = Sha256::new();
        h.update(url.as_bytes());
        h.update([0u8]);
        h.update(git_ref.unwrap_or("").as_bytes());
        h.finalize()
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    cx.cache.join("git").join(key)
}

/// Brings the cache's checkout of `url` up to `git_ref` (the remote's default branch when none):
/// it fetches the one commit, checks it out detached, and removes anything else in the folder.
pub fn checkout(url: &str, git_ref: Option<&str>, cx: &Context) -> Result<Checkout, String> {
    if url.starts_with('-') || git_ref.is_some_and(|r| r.starts_with('-')) {
        return Err(format!("{url}: a location or ref can't start with '-'"));
    }
    let dir = checkout_dir(url, git_ref, cx);
    // One reader at a time per folder: a second list of the same source waits here rather than
    // moving the folder under the first (L2.1 left the cache unlocked).
    let held = Held::take(&dir)?;
    if !dir.join(".git").is_dir() {
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("can't make the cache folder {}: {e}", dir.display()))?;
        git(&dir, &["init", "--quiet"])?;
        git(&dir, &["remote", "add", "origin", url])?;
    }
    let want = git_ref.unwrap_or("HEAD");
    // This piece of work put the folder at this commit already. Anyone else who reads it puts it
    // at the same one, and what is taken from it is checked against its hash.
    let kept = cx.kept.as_ref().filter(|_| is_commit(want));
    if kept.is_some_and(|k| crate::open(&k.clean).contains(&dir)) {
        return Ok(Checkout {
            root: dir,
            commit: want.to_owned(),
            held,
        });
    }
    let done = |dir: &PathBuf| {
        if let Some(k) = kept {
            crate::open(&k.clean).insert(dir.clone());
        }
    };
    // A full commit never changes: when the folder already holds it, it is read with no network
    // (L6.7: a catalog item read again at its pin, for the preview and then the write).
    if is_commit(want) && git(&dir, &["rev-parse", "HEAD"]).is_ok_and(|h| h == want) {
        git(
            &dir,
            &["checkout", "--quiet", "--force", "--detach", "HEAD"],
        )?;
        git(&dir, &["clean", "-ffdxq"])?;
        done(&dir);
        return Ok(Checkout {
            root: dir,
            commit: want.to_owned(),
            held,
        });
    }
    git(
        &dir,
        &[
            "fetch",
            "--quiet",
            "--no-tags",
            "--depth",
            "1",
            "--no-recurse-submodules",
            "origin",
            want,
        ],
    )
    .map_err(|e| format!("couldn't fetch {url} at {want}: {e}"))?;
    git(
        &dir,
        &["checkout", "--quiet", "--force", "--detach", "FETCH_HEAD"],
    )?;
    git(&dir, &["clean", "-ffdxq"])?;
    let commit = git(&dir, &["rev-parse", "HEAD"])?;
    done(&dir);
    Ok(Checkout {
        root: dir,
        commit,
        held,
    })
}

/// Empties the cache of one checkout, for a repository that was only read. It waits for whoever is
/// reading it.
pub fn forget(url: &str, git_ref: Option<&str>, cx: &Context) {
    let dir = checkout_dir(url, git_ref, cx);
    if let Ok(_held) = Held::take(&dir) {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A full commit id: 40 (SHA-1) or 64 (SHA-256) lowercase hex digits.
pub fn is_commit(r: &str) -> bool {
    matches!(r.len(), 40 | 64) && r.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Runs git in `dir` with the safety settings on, and returns its trimmed output.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.symlinks=false",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "protocol.ext.allow=never",
            "-c",
            "submodule.recurse=false",
            "-c",
            "advice.detachedHead=false",
        ])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("can't run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().last().unwrap_or("git failed").trim().to_owned())
    }
}

/// The commit a folder's own repository is at, if it is one.
pub fn head_commit(dir: &Path) -> Option<String> {
    dir.join(".git").exists().then_some(())?;
    git(dir, &["rev-parse", "HEAD"]).ok()
}

/// The address a local repository was cloned from, if it has one.
pub fn origin(dir: &Path) -> Option<String> {
    git(dir, &["remote", "get-url", "origin"]).ok()
}

/// A `/`-separated path inside a tree, as a relative path with plain parts only, or `.` for the
/// root. Anything that could climb out (`..`, an absolute path, a drive) is refused.
pub fn safe_rel(rel: &str) -> Option<PathBuf> {
    if rel == "." {
        return Some(PathBuf::new());
    }
    if rel.is_empty() || rel.contains('\\') {
        return None;
    }
    let p = Path::new(rel);
    p.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then(|| p.to_path_buf())
}

/// Joins a source-relative path onto a folder, the way a format writes it (`./x`, `x/`, `x`).
/// None when it would leave the folder.
pub fn normalise(rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            p => parts.push(p),
        }
    }
    if rel.starts_with('/') || rel.contains('\\') {
        return None;
    }
    Some(if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    })
}

/// The content hash of the item at `rel` in the tree at `root`, as `sources.lock` pins it. The
/// root itself (`.`) leaves out the repository's own `.git` folder, which is never part of an
/// item, so the hash equals that of a copy made by [`copy_item`].
pub fn hash(root: &Path, rel: &str) -> std::io::Result<String> {
    let Some(r) = safe_rel(rel) else {
        return Err(std::io::Error::other(format!("{rel}: not a plain path")));
    };
    if rel != "." {
        return sy_model::sources::content_hash(&root.join(r));
    }
    // The folder rule from `content_hash`, without the top `.git`; shared with the index (L3.2).
    sy_index::items::item_hash(root, ".")
}

/// Copies the item at `rel` in `root` into `dest/<leaf>`, never over anything already there.
/// Returns the copy and its content hash. A symlink anywhere in the item stops the copy, and a
/// partial copy is removed.
pub fn copy_item(
    root: &Path,
    rel: &str,
    dest: &Path,
    leaf: &str,
) -> Result<(PathBuf, String), String> {
    let r = safe_rel(rel).ok_or_else(|| format!("{rel}: not a plain path inside the source"))?;
    // The root has no name of its own, so it takes `leaf`; anything else keeps its own name.
    let leaf = if rel == "." {
        Some(crate::slug(leaf)).filter(|s| !s.is_empty())
    } else {
        Path::new(rel)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    }
    .unwrap_or_else(|| "item".to_owned());
    let src = root.join(r);
    let target = dest.join(&leaf);
    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(format!(
            "{} already exists; a fetch never writes over anything",
            target.display()
        ));
    }
    let meta = std::fs::symlink_metadata(&src).map_err(|e| format!("{rel}: {e}"))?;
    let done = if meta.file_type().is_symlink() {
        Err(format!("{rel} is a symlink; an item can't be one"))
    } else if meta.is_file() {
        copy_file(&src, &target)
    } else {
        copy_dir(&src, &target, rel == ".")
    };
    let hashed = done
        .and_then(|()| sy_model::sources::content_hash(&target).map_err(|e| format!("{rel}: {e}")));
    match hashed {
        Ok(h) => Ok((target, h)),
        Err(e) => {
            remove(&target);
            Err(e)
        }
    }
}

/// Writes bytes as a new file in `dest`, never over anything already there.
pub fn write_new(dest: &Path, leaf: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let target = dest.join(leaf);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|e| format!("{}: {e}", target.display()))?;
    f.write_all(bytes)
        .map_err(|e| format!("{}: {e}", target.display()))?;
    Ok(target)
}

fn copy_file(src: &Path, to: &Path) -> Result<(), String> {
    let bytes = sy_model::text::read_capped(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let dir = to.parent().unwrap_or(Path::new("."));
    let leaf = to
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    write_new(dir, &leaf, &bytes).map(|_| ())
}

fn copy_dir(src: &Path, to: &Path, top: bool) -> Result<(), String> {
    std::fs::create_dir(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let entries = std::fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))?;
    for e in entries {
        let e = e.map_err(|e| e.to_string())?;
        if top && e.file_name() == ".git" {
            continue;
        }
        let t = e.file_type().map_err(|e| e.to_string())?;
        let next = to.join(e.file_name());
        if t.is_symlink() {
            return Err(format!(
                "{} is a symlink; an item can't contain one",
                e.path().display()
            ));
        } else if t.is_dir() {
            copy_dir(&e.path(), &next, false)?;
        } else {
            copy_file(&e.path(), &next)?;
        }
    }
    Ok(())
}

/// Gives or takes the right to write to a copy and everything in it. A link is left alone.
pub(crate) fn writable(path: &Path, yes: bool) {
    let Ok(m) = std::fs::symlink_metadata(path) else {
        return;
    };
    if m.file_type().is_symlink() {
        return;
    }
    let set = || {
        let mut may = m.permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = may.mode();
            may.set_mode(if yes { mode | 0o200 } else { mode & !0o222 });
        }
        #[cfg(not(unix))]
        may.set_readonly(!yes);
        let _ = std::fs::set_permissions(path, may);
    };
    if yes {
        set();
    }
    if m.is_dir() {
        for e in std::fs::read_dir(path).into_iter().flatten().flatten() {
            writable(&e.path(), yes);
        }
    }
    if !yes {
        set();
    }
}

/// Removes a copy, file or folder. Used only on what a fetch made.
pub fn remove(path: &Path) {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => {
            if std::fs::remove_dir_all(path).is_err() {
                // A locked copy: its folders can't be written to.
                writable(path, true);
                let _ = std::fs::remove_dir_all(path);
            }
        }
        Ok(_) => {
            let _ = std::fs::remove_file(path);
        }
        Err(_) => {}
    }
}
