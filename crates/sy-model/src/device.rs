//! What this device keeps for a workspace, outside it.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The folder both this engine and the workspace's own tools keep device files in.
pub fn device_dir() -> Option<PathBuf> {
    let home = std::env::home_dir().filter(|h| !h.as_os_str().is_empty())?;
    Some(home.join(".config").join("snds-workspace"))
}

/// The key of a workspace's files on this device: the first 16 hex characters of the SHA-256 of
/// its folder's full path. A git worktree has its main checkout's key.
pub fn key(workspace: &Path) -> String {
    let main = main_checkout(workspace).unwrap_or_else(|| workspace.to_path_buf());
    let full = main.canonicalize().unwrap_or(main);
    short_key(&full.to_string_lossy())
}

/// [`key`], for a path that is already full.
pub fn short_key(text: &str) -> String {
    let d = Sha256::digest(text.as_bytes());
    d.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// The main checkout of a git worktree: its `.git` is a file that names a folder inside the main
/// one's.
fn main_checkout(workspace: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(workspace.join(".git")).ok()?;
    let dir = workspace.join(text.strip_prefix("gitdir:")?.trim());
    let trees = dir.parent()?;
    let git = trees.parent()?;
    let is_worktree = trees.file_name()? == "worktrees" && git.file_name()? == ".git";
    is_worktree.then(|| git.parent().map(Path::to_path_buf))?
}
