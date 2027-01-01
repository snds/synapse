//! Can this machine run the writing model well (D273 §4)? Total memory, and free disk on the
//! volume that holds the models folder.

use std::path::{Path, PathBuf};

use crate::ModelSpec;

/// 8 GB: under this the writing model isn't offered.
pub const MIN_MEMORY_BYTES: u64 = 8 * 1024 * 1024 * 1024;
/// Free disk the model must leave behind, on top of its own size.
pub const HEADROOM_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// What the machine has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resources {
    pub total_memory: u64,
    /// Free bytes on the volume that holds the models folder; `None` when no volume matched.
    pub free_disk: Option<u64>,
}

impl Resources {
    /// Read the machine. `path` is the models folder; it need not exist yet.
    pub fn read(path: &Path) -> Self {
        // Unreadable memory counts as none: the offer is optional, so a doubt is a no.
        let total_memory = sysinfo::System::new()
            .map(|mut sys| {
                sys.refresh_memory();
                sys.total_memory()
            })
            .unwrap_or(0);
        // Windows: a drive is `C:\` here, and `canonicalize` answers `\\?\C:\…`, which isn't under it.
        let target = existing_ancestor(path);
        let target = match target.to_str().and_then(|t| t.strip_prefix(r"\\?\")) {
            Some(plain) => PathBuf::from(plain),
            None => target,
        };
        let free_disk = sysinfo::Disks::new_with_refreshed_list()
            .ok()
            .and_then(|disks| {
                disks
                    .iter()
                    .filter(|d| target.starts_with(d.mount_point()))
                    .max_by_key(|d| d.mount_point().as_os_str().len())
                    .map(|d| d.available_space())
            });
        Self {
            total_memory,
            free_disk,
        }
    }

    /// True only at 8 GB of memory or more and free disk of the model's size plus 2 GB. An unknown
    /// free disk is a no: the offer is optional, a full disk is not.
    pub fn offer_writer(&self, spec: &ModelSpec) -> bool {
        self.total_memory >= MIN_MEMORY_BYTES
            && self
                .free_disk
                .is_some_and(|free| free >= spec.size.saturating_add(HEADROOM_BYTES))
    }
}

/// Should this machine be offered the writing model? Reads the default models folder.
pub fn offer_writer() -> bool {
    let Some(models) = crate::Models::open_default() else {
        return false;
    };
    Resources::read(models.dir()).offer_writer(&crate::writer())
}

/// The nearest folder that exists, made absolute, so it can be matched to a volume.
fn existing_ancestor(path: &Path) -> PathBuf {
    let mut p = path.to_path_buf();
    loop {
        if let Ok(c) = p.canonicalize() {
            return c;
        }
        if !p.pop() {
            return path.to_path_buf();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * 1024 * 1024;

    fn spec(size: u64) -> ModelSpec {
        ModelSpec {
            size,
            ..crate::writer()
        }
    }

    #[test]
    fn offered_at_eight_gb_and_enough_disk() {
        let r = Resources {
            total_memory: 8 * GB,
            free_disk: Some(3 * GB),
        };
        assert!(r.offer_writer(&spec(GB)));
    }

    #[test]
    fn not_offered_under_eight_gb() {
        let r = Resources {
            total_memory: 8 * GB - 1,
            free_disk: Some(100 * GB),
        };
        assert!(!r.offer_writer(&spec(GB)));
    }

    #[test]
    fn not_offered_without_two_gb_left_over() {
        let r = Resources {
            total_memory: 16 * GB,
            free_disk: Some(3 * GB - 1),
        };
        assert!(!r.offer_writer(&spec(GB)));
    }

    #[test]
    fn not_offered_when_the_disk_is_unknown() {
        let r = Resources {
            total_memory: 16 * GB,
            free_disk: None,
        };
        assert!(!r.offer_writer(&spec(GB)));
    }

    #[test]
    fn reads_this_machine() {
        let dir = tempfile::tempdir().unwrap();
        let r = Resources::read(&dir.path().join("not/made/yet"));
        assert!(r.total_memory > 0);
        assert!(r.free_disk.is_some_and(|f| f > 0));
    }
}
