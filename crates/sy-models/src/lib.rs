//! The local model files (Stage L item L6.12, decisions D273 and D274).
//!
//! This crate owns the files, not the running of them. It answers four questions:
//!
//! - **Can this machine run the writing model?** [`Resources`] reads total memory and the free
//!   disk where the models folder lives; [`offer_writer`] says yes only at 8 GB of memory or more
//!   and enough disk for the model plus 2 GB.
//! - **Where do the files live?** [`Models`] is the `models/` folder in the app's data folder, with
//!   a `state.json` that records each model's status.
//! - **How does a model get here?** [`Models::download`] fetches one fixed address, resumes a
//!   broken download, checks the SHA-256 the app was built with, and only then moves the file into
//!   place. A wrong hash deletes the file.
//! - **When does it go?** [`should_remove`] says when the writing model removes itself: once the
//!   interview is done and a connected agent app has run a session, or after 30 days unused.
//!   [`Models::remove`] deletes the file and records why, for the one-line notice (SY-95).
//!
//! No inference here, and no UI.

mod download;
mod removal;
mod resources;
mod spec;
mod state;

pub use download::{DownloadError, Progress};
pub use removal::{Removal, RemovalReason, UNUSED_DAYS, should_remove};
pub use resources::{HEADROOM_BYTES, MIN_MEMORY_BYTES, Resources, offer_writer};
pub use spec::{ModelSpec, WRITER_ID, writer};
pub use state::{ModelRecord, State, Status};

use std::io;
use std::path::{Path, PathBuf};

/// The models folder and its state file.
#[derive(Debug, Clone)]
pub struct Models {
    dir: PathBuf,
}

impl Models {
    /// `models/` in the app's data folder (the same folder `sy-service` keeps its settings in).
    pub fn open_default() -> Option<Self> {
        let data = directories::ProjectDirs::from("design", "snds", "sy")?
            .data_local_dir()
            .to_path_buf();
        Some(Self::at(data.join("models")))
    }

    /// A models folder at a given path (tests, and a data folder set elsewhere).
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where a model's finished file lives.
    pub fn file_path(&self, spec: &ModelSpec) -> PathBuf {
        self.dir.join(&spec.file_name)
    }

    /// Where a download in progress lives until its hash checks out.
    pub fn partial_path(&self, spec: &ModelSpec) -> PathBuf {
        self.dir.join(format!("{}.part", spec.file_name))
    }

    pub fn state_path(&self) -> PathBuf {
        self.dir.join("state.json")
    }

    /// The state file; an empty state when there is none yet.
    pub fn load_state(&self) -> io::Result<State> {
        State::load(&self.state_path())
    }

    pub fn save_state(&self, state: &State) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        state.save(&self.state_path())
    }

    /// One model's record, `absent` when the state file doesn't name it.
    pub fn record(&self, id: &str) -> io::Result<ModelRecord> {
        Ok(self.load_state()?.get(id))
    }

    fn update(&self, id: &str, f: impl FnOnce(&mut ModelRecord)) -> io::Result<ModelRecord> {
        let mut state = self.load_state()?;
        let rec = state.models.entry(id.to_owned()).or_default();
        f(rec);
        let out = rec.clone();
        self.save_state(&state)?;
        Ok(out)
    }

    /// Record that a model was just used, which restarts its 30 days.
    pub fn mark_used(&self, id: &str, now: chrono::DateTime<chrono::Utc>) -> io::Result<()> {
        self.update(id, |rec| rec.last_used = Some(now)).map(|_| ())
    }

    /// Delete a model's file (and any partial download) and record why, for the one-line notice.
    /// Returns what was recorded. Removing a model that isn't there still records the reason.
    pub fn remove(
        &self,
        spec: &ModelSpec,
        reason: RemovalReason,
        now: chrono::DateTime<chrono::Utc>,
    ) -> io::Result<Removal> {
        for path in [self.file_path(spec), self.partial_path(spec)] {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        let removal = Removal { at: now, reason };
        self.update(&spec.id, |rec| {
            *rec = ModelRecord {
                removed: Some(removal.clone()),
                ..ModelRecord::default()
            };
        })?;
        Ok(removal)
    }
}
