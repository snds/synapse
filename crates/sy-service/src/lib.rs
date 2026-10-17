//! The tray service's core (Stage 2 item 2, docs/stage-2/STAGE-2.md): the file watcher, the live
//! index and the scheduler. It has no user interface and no Tauri dependency: the app runs it in
//! its own process (D91, proposed), and it can move into a process of its own later.
//!
//! - [`watch`]: native file events, gathered into batches.
//! - [`live`]: a batch applied to the index, and what changed.
//! - [`schedule`]: tool runs on a schedule, paused when a tool's files change.

pub mod live;
pub mod schedule;
pub mod watch;

use std::sync::{Arc, Mutex};

use sy_index::Index;

/// The running service: the watcher, feeding the shared index. Dropping it stops the watcher.
pub struct Service {
    _watcher: watch::Watcher,
}

impl Service {
    /// Watches the index's workspace. Each batch updates the index, then `on_change` hears what
    /// changed (or why the update failed), on the watcher's thread.
    pub fn start(
        index: Arc<Mutex<Index>>,
        timing: watch::Timing,
        on_change: impl Fn(Result<live::Change, String>) + Send + 'static,
    ) -> Result<Service, String> {
        let root = index
            .lock()
            .map_err(|e| e.to_string())?
            .root()
            .to_path_buf();
        let watcher = watch::watch(&root, timing, move |batch| {
            let result = index
                .lock()
                .map_err(|e| e.to_string())
                .and_then(|mut ix| live::apply(&mut ix, &batch));
            on_change(result);
        })?;
        Ok(Service { _watcher: watcher })
    }
}
