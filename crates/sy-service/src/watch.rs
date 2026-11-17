//! The file watcher: native events from each operating system through the `notify` crate,
//! gathered into batches.
//!
//! - **A batch closes** after a quiet spell with no new event, or a set time after its first event,
//!   so a burst (a `git checkout`, a sync) arrives as one batch.
//! - **Paths are workspace-relative,** with `/`. Anything under `.git`, and the writer's own
//!   dot-temp files, are left out.
//! - **When the system drops events,** the batch says so, and the index walks everything.
//! - **While git is writing** (its `index.lock` is there, as during a checkout, merge or rebase),
//!   a batch stays open until git is done, up to [`Timing::settle`], so one checkout is one batch
//!   (Stage L L3.1).
//! - **A nested repository's `.git` folder** is reported by itself (never what's inside it), so the
//!   index sees a boundary appear or go.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher as _};

/// When a batch closes.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Close after this long with no new event.
    pub quiet: Duration,
    /// Close this long after the batch's first event, however busy it is.
    pub longest: Duration,
    /// While git holds its index lock, stay open up to this long after the first event.
    pub settle: Duration,
}

impl Default for Timing {
    fn default() -> Timing {
        Timing {
            quiet: Duration::from_millis(100),
            longest: Duration::from_millis(1000),
            settle: Duration::from_secs(30),
        }
    }
}

/// Paths that changed together.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Batch {
    /// Workspace-relative, with `/`.
    pub paths: BTreeSet<String>,
    /// The system dropped events, or reported an error: walk everything.
    pub overflow: bool,
}

/// A running watcher. Dropping it stops watching.
pub struct Watcher {
    _inner: notify::RecommendedWatcher,
    _thread: JoinHandle<()>,
}

/// A path relative to the workspace, when it should be indexed at all.
fn relative(roots: &[PathBuf], path: &Path) -> Option<String> {
    let rel = roots.iter().find_map(|r| path.strip_prefix(r).ok())?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let name = parts.last()?;
    // A nested repository's own `.git` folder: a boundary appearing or going.
    if name == ".git" && parts.len() > 1 && !parts[..parts.len() - 1].iter().any(|p| p == ".git") {
        return Some(parts.join("/"));
    }
    if parts.iter().any(|p| p == ".git") || (name.starts_with('.') && name.ends_with(".sy-tmp")) {
        return None;
    }
    Some(parts.join("/"))
}

/// Starts watching `root` and every folder below it.
pub fn watch(
    root: &Path,
    timing: Timing,
    mut on_batch: impl FnMut(Batch) + Send + 'static,
) -> Result<Watcher, String> {
    // Events may name the canonical path (macOS reports /private/var for /var).
    let mut roots = vec![root.to_path_buf()];
    if let Ok(c) = root.canonicalize()
        && c != root
    {
        roots.push(c);
    }
    let lock = git_lock(root);
    let (tx, rx) = channel::<notify::Result<notify::Event>>();
    let mut inner = notify::recommended_watcher(move |e| {
        let _ = tx.send(e);
    })
    .map_err(|e| e.to_string())?;
    inner
        .watch(root, RecursiveMode::Recursive)
        .map_err(|e| format!("can't watch {}: {e}", root.display()))?;
    let thread = std::thread::spawn(move || {
        let add = |batch: &mut Batch, event: notify::Result<notify::Event>| match event {
            Ok(e) => {
                batch.overflow |= e.need_rescan();
                batch
                    .paths
                    .extend(e.paths.iter().filter_map(|p| relative(&roots, p)));
            }
            Err(_) => batch.overflow = true,
        };
        // The first event opens a batch; it closes when quiet, or when it's run long enough.
        while let Ok(first) = rx.recv() {
            let opened = Instant::now();
            let mut batch = Batch::default();
            add(&mut batch, first);
            // While git writes, the batch may run up to `settle`.
            let mut longest = timing.longest;
            loop {
                let left = longest.saturating_sub(opened.elapsed());
                let quiet = match rx.recv_timeout(timing.quiet.min(left)) {
                    Ok(e) => {
                        add(&mut batch, e);
                        false
                    }
                    Err(RecvTimeoutError::Timeout) => true,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                if quiet || opened.elapsed() >= longest {
                    if lock.as_ref().is_some_and(|l| l.exists()) && opened.elapsed() < timing.settle
                    {
                        longest = timing.settle;
                        continue;
                    }
                    break;
                }
            }
            if batch.overflow || !batch.paths.is_empty() {
                on_batch(batch);
            }
        }
    });
    Ok(Watcher {
        _inner: inner,
        _thread: thread,
    })
}

/// Where git keeps its index lock for the repository holding `root`, if any. A `.git` file (a
/// worktree or submodule) points to the real folder.
fn git_lock(root: &Path) -> Option<PathBuf> {
    let dot = root
        .ancestors()
        .map(|a| a.join(".git"))
        .find(|g| g.exists())?;
    if dot.is_dir() {
        return Some(dot.join("index.lock"));
    }
    let text = std::fs::read_to_string(&dot).ok()?;
    let dir = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
    let dir = Path::new(dir);
    let dir = if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        dot.parent()?.join(dir)
    };
    Some(dir.join("index.lock"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_relative_and_filtered() {
        let roots = [PathBuf::from("/ws")];
        assert_eq!(
            relative(&roots, Path::new("/ws/notes/a.md")).as_deref(),
            Some("notes/a.md")
        );
        assert_eq!(relative(&roots, Path::new("/ws/.git/index")), None);
        assert_eq!(relative(&roots, Path::new("/ws/notes/.a.md.sy-tmp")), None);
        assert_eq!(relative(&roots, Path::new("/elsewhere/a.md")), None);
        // A nested repository's `.git` folder is reported; nothing inside any `.git` is.
        assert_eq!(
            relative(&roots, Path::new("/ws/sub/.git")).as_deref(),
            Some("sub/.git")
        );
        assert_eq!(relative(&roots, Path::new("/ws/sub/.git/HEAD")), None);
        assert_eq!(relative(&roots, Path::new("/ws/.git")), None);
    }

    #[test]
    fn the_index_lock_is_found_for_a_repository_or_a_worktree() {
        let ws = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(ws.path().join("repo/.git")).unwrap();
        std::fs::create_dir_all(ws.path().join("repo/inner")).unwrap();
        assert_eq!(
            git_lock(&ws.path().join("repo/inner")),
            Some(ws.path().join("repo/.git/index.lock"))
        );
        std::fs::create_dir_all(ws.path().join("tree")).unwrap();
        std::fs::write(
            ws.path().join("tree/.git"),
            "gitdir: ../repo/.git/worktrees/tree\n",
        )
        .unwrap();
        assert_eq!(
            git_lock(&ws.path().join("tree")),
            Some(
                ws.path()
                    .join("tree/../repo/.git/worktrees/tree/index.lock")
            )
        );
    }
}
