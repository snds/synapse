//! The file watcher: native events from each operating system through the `notify` crate,
//! gathered into batches.
//!
//! - **A batch closes** after a quiet spell with no new event, or a set time after its first event,
//!   so a burst (a `git checkout`, a sync) arrives as one batch.
//! - **Paths are workspace-relative,** with `/`. Anything under `.git`, and the writer's own
//!   dot-temp files, are left out.
//! - **When the system drops events,** the batch says so, and the index walks everything.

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
}

impl Default for Timing {
    fn default() -> Timing {
        Timing {
            quiet: Duration::from_millis(100),
            longest: Duration::from_millis(1000),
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
            loop {
                let left = timing.longest.saturating_sub(opened.elapsed());
                match rx.recv_timeout(timing.quiet.min(left)) {
                    Ok(e) => add(&mut batch, e),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                if opened.elapsed() >= timing.longest {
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
    }
}
