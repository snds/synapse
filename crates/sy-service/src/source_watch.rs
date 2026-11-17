//! Watching the sources read in place (Stage L item L3.2; plan 18 §5.1: "the tray service watches
//! every enabled source").
//!
//! The workspace has its own watcher and the live parser. Every other source is kept current in
//! the one index by its listings. A source read in place on this machine (a local folder that
//! isn't a repository, or a local skills.sh lock or `apm.yml`) can change at any moment, so it gets
//! a watcher too: each batch of changes re-lists that source and stores the listing.
//!
//! Sources read through a checkout in the cache, or over the network, only change when they are
//! listed again. That is the listener's schedule (L2.3), not a watcher's.
//!
//! The listing itself is the caller's (`sy_source::list`), passed in as `relist`, so this crate
//! needs no connector. Listing happens outside the index's lock; only storing the result holds it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use sy_index::{Index, ItemsChange, SourceListing};

use crate::watch;

/// The running watchers, one per source folder. Dropping it stops them.
pub struct SourceWatch {
    _watchers: Vec<watch::Watcher>,
}

/// Lists one source again, by its id.
pub type Relist = dyn Fn(&str) -> Result<SourceListing, String> + Send + Sync;

/// Hears what each re-listing did: the source's id, and the items it changed or why it failed.
pub type Heard = dyn Fn(&str, Result<ItemsChange, String>) + Send + Sync;

impl SourceWatch {
    /// Watches each `(source id, folder)`. A folder that can't be watched is named in the second
    /// part of the answer, and the rest still start.
    pub fn start(
        index: Arc<Mutex<Index>>,
        folders: Vec<(String, PathBuf)>,
        timing: watch::Timing,
        relist: Arc<Relist>,
        heard: Arc<Heard>,
    ) -> (SourceWatch, Vec<String>) {
        let mut watchers = Vec::new();
        let mut failed = Vec::new();
        for (id, folder) in folders {
            let (ix, relist, heard) = (index.clone(), relist.clone(), heard.clone());
            let source = id.clone();
            let w = watch::watch(&folder, timing, move |_batch| {
                let result = relist_into(&ix, &source, relist.as_ref());
                heard(&source, result);
            });
            match w {
                Ok(w) => watchers.push(w),
                Err(e) => failed.push(format!("{id}: {e}")),
            }
        }
        (
            SourceWatch {
                _watchers: watchers,
            },
            failed,
        )
    }
}

/// Lists one source and stores the listing; on failure the index keeps its last listing, with
/// the error.
pub fn relist_into(
    index: &Mutex<Index>,
    source: &str,
    relist: &Relist,
) -> Result<ItemsChange, String> {
    let listed = relist(source);
    let mut ix = index.lock().map_err(|e| e.to_string())?;
    match listed {
        Ok(l) => ix.put_listing(&l).map_err(|e| e.to_string()),
        Err(e) => {
            ix.listing_failed(source, &e).map_err(|e| e.to_string())?;
            Err(e)
        }
    }
}
