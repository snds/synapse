//! Which class each workspace on this device is (D278): the folder's half of a decision.
//!
//! A workspace is a folder with one class (`personal`, `employer`, or one the policy adds). The
//! person sets it, and it decides which accounts serve requests from inside the folder, which
//! name commits there carry, and whether its repositories may leave this device.
//!
//! - **The record is the device's, not the folder's.** It lives in the access process's folder
//!   (`workspaces.json`). A folder that only *says* it's an employer workspace gets nothing: the
//!   service copies what `workspace.json` says once, when it first meets the workspace.
//! - **A remote still wins** ([`crate::engine::decide_in`]): of a repo's class and its
//!   workspace's, the stricter one holds.
//! - **Fails closed.** A record file that doesn't read is an error, never "no workspaces".

use crate::policy::{OPEN_CLASS, is_slug};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How changes land in a workspace.
pub const DIRECT: &str = "direct-commit";
pub const REVIEW: &str = "branch-pr-review";

/// One workspace this device knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub path: PathBuf,
    pub class: String,
    /// [`DIRECT`] or [`REVIEW`].
    pub conduct: String,
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    workspaces: Vec<Workspace>,
}

/// How changes land when nobody chose: straight in for the open class, by review for any other.
pub fn default_conduct(class: &str) -> &'static str {
    if class == OPEN_CLASS { DIRECT } else { REVIEW }
}

pub fn file(access: &Path) -> PathBuf {
    access.join("workspaces.json")
}

/// The folder as the disk names it, so a link and its target are one workspace.
fn real(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Every workspace recorded on this device. No file yet: none.
pub fn load(access: &Path) -> Result<Vec<Workspace>, String> {
    let f = file(access);
    let text = match std::fs::read_to_string(&f) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("{}: {e}", f.display())),
    };
    serde_json::from_str::<File>(&text)
        .map(|f| f.workspaces)
        .map_err(|e| format!("{} doesn't read: {e}", f.display()))
}

fn save(access: &Path, workspaces: Vec<Workspace>) -> Result<(), String> {
    crate::daemon::private_dir(access)?;
    let text = serde_json::to_string_pretty(&File { workspaces }).map_err(|e| e.to_string())?;
    let f = file(access);
    let tmp = f.with_extension("sy-tmp");
    std::fs::write(&tmp, text + "\n").map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &f).map_err(|e| format!("{}: {e}", f.display()))
}

/// The record for exactly this folder.
pub fn get(access: &Path, folder: &Path) -> Result<Option<Workspace>, String> {
    let at = real(folder);
    Ok(load(access)?.into_iter().find(|w| w.path == at))
}

/// Records a workspace's class and how changes land there, in place of what was recorded.
pub fn set(access: &Path, folder: &Path, class: &str, conduct: &str) -> Result<Workspace, String> {
    if !is_slug(class) {
        return Err(format!("{class:?} isn't a class"));
    }
    if conduct != DIRECT && conduct != REVIEW {
        return Err(format!("{conduct:?} isn't {DIRECT} or {REVIEW}"));
    }
    let mut all = load(access)?;
    let w = Workspace {
        path: real(folder),
        class: class.to_owned(),
        conduct: conduct.to_owned(),
    };
    match all.iter_mut().find(|x| x.path == w.path) {
        Some(x) if *x == w => return Ok(w),
        Some(x) => *x = w.clone(),
        None => all.push(w.clone()),
    }
    save(access, all)?;
    Ok(w)
}

/// Drops a workspace's record. The folder itself is left alone.
pub fn remove(access: &Path, folder: &Path) -> Result<(), String> {
    let at = real(folder);
    let mut all = load(access)?;
    let n = all.len();
    all.retain(|w| w.path != at && w.path != folder);
    if all.len() == n {
        return Ok(());
    }
    save(access, all)
}

/// The nearest workspace that holds `folder`, if any.
pub fn holding(access: &Path, folder: &Path) -> Result<Option<Workspace>, String> {
    let at = real(folder);
    Ok(load(access)?
        .into_iter()
        .filter(|w| at.starts_with(&w.path))
        .max_by_key(|w| w.path.components().count()))
}

/// The class of the workspace that holds `folder`. `Ok(None)`: it's in none.
pub fn class_of(access: &Path, folder: &Path) -> Result<Option<String>, String> {
    Ok(holding(access, folder)?.map(|w| w.class))
}

/// The folder to name in a request to the access process: only one inside a workspace, so an
/// access process from before workspaces had a class still answers every other request. A record
/// file that doesn't read is sent too, for the access process to refuse and say why.
pub fn folder_for_request(access: &Path, folder: &Path) -> Option<String> {
    match holding(access, folder) {
        Ok(None) => None,
        _ => Some(folder.display().to_string()),
    }
}

/// Adds `folder` to a request's params when it matters ([`folder_for_request`]).
pub fn with_folder(
    mut params: serde_json::Value,
    access: &Path,
    folder: &Path,
) -> serde_json::Value {
    if let Some(f) = folder_for_request(access, folder) {
        params["folder"] = serde_json::Value::String(f);
    }
    params
}
