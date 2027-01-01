//! Shared by this crate's integration tests.

use std::path::{Path, PathBuf};

/// The real path of a test folder, in the form git takes. On Windows `canonicalize` answers with a
/// `\\?\` prefix, and git refuses that.
pub fn real(p: &Path) -> PathBuf {
    let p = p.canonicalize().unwrap();
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => p,
    }
}
