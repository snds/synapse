//! Where things belong (plan 14 §12.3): the checkouts a project names, the file an ask's reference
//! points at, and the project a working folder is part of.
//!
//! - **A project** is its baton's path in the workspace, as Projects names it.
//! - **Its checkouts** are the repository folders its baton and README mention by path.
//! - **A reference** is read from beside the asks file, then the workspace root, then each
//!   checkout. A path that climbs out (`..`) or starts at `/` is never read.
//! - **A working folder's project** comes from the session registered there (its work-list item's
//!   checklist), else from the baton that names a checkout of the same repository, else none.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::registry::{Store, locate};

/// The baton's file name.
pub const BATON: &str = "SESSION-STATE.md";

/// Repository folders a text mentions by path: `/…/Projects/<repo>` or `~/Projects/<repo>` that
/// hold a `.git`.
pub fn checkouts(text: &str) -> BTreeSet<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let mut out = BTreeSet::new();
    for word in
        text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '`' | ',' | ';' | '"'))
    {
        let word = word.trim_end_matches(['.', ':']);
        let path = if let Some(rest) = word.strip_prefix("~/") {
            home.as_ref().map(|h| h.join(rest))
        } else if word.starts_with('/') {
            Some(PathBuf::from(word))
        } else {
            None
        };
        let Some(path) = path else { continue };
        // The repository folder: the Projects folder's direct child.
        let mut acc = PathBuf::new();
        let mut parent_is_projects = false;
        let mut found = None;
        for c in path.components() {
            acc.push(c);
            if parent_is_projects {
                found = Some(acc.clone());
                break;
            }
            parent_is_projects = c.as_os_str() == "Projects";
        }
        if let Some(dir) = found.filter(|d| d.join(".git").exists()) {
            out.insert(dir);
        }
    }
    out
}

/// The checkouts a project's baton and README name.
pub fn project_checkouts(root: &Path, baton: &str) -> Vec<PathBuf> {
    let dir = baton.rsplit_once('/').map_or("", |(d, _)| d);
    let mut text = std::fs::read_to_string(root.join(baton)).unwrap_or_default();
    if let Ok(readme) = std::fs::read_to_string(root.join(dir).join("README.md")) {
        text.push('\n');
        text.push_str(&readme);
    }
    checkouts(&text).into_iter().collect()
}

/// A relative path that stays where it's put: no `..`, no root, no drive.
fn safe(rel: &str) -> bool {
    !rel.is_empty()
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// Where a reference's file was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// `workspace` or `checkout`.
    pub place: String,
    /// Its path: in the workspace, or in the checkout.
    pub file: String,
    /// The checkout's folder, for `checkout`.
    pub dir: Option<PathBuf>,
}

/// Finds a reference's file: beside the asks file (`asks_from`, a workspace path), at the
/// workspace root, then in each checkout. `checkout:<path>` looks only in the checkouts.
pub fn find_ref(root: &Path, asks_from: &str, checkouts: &[PathBuf], file: &str) -> Option<Found> {
    let (only_checkout, file) = match file.strip_prefix("checkout:") {
        Some(f) => (true, f.trim_start_matches('/')),
        None => (false, file),
    };
    if !safe(file) {
        return None;
    }
    if !only_checkout {
        let beside = asks_from
            .rsplit_once('/')
            .map_or(file.to_owned(), |(d, _)| format!("{d}/{file}"));
        for rel in [beside, file.to_owned()] {
            if root.join(&rel).is_file() {
                return Some(Found {
                    place: "workspace".into(),
                    file: rel,
                    dir: None,
                });
            }
        }
    }
    checkouts
        .iter()
        .find(|d| d.join(file).is_file())
        .map(|d| Found {
            place: "checkout".into(),
            file: file.to_owned(),
            dir: Some(d.clone()),
        })
}

/// The text of a file [`find_ref`] found.
pub fn read_found(root: &Path, f: &Found) -> Option<String> {
    let base = f.dir.as_deref().unwrap_or(root);
    std::fs::read_to_string(base.join(&f.file)).ok()
}

/// Every baton in the workspace, a few folders deep, skipping hidden folders and archives.
pub fn batons(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in read.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let p = e.path();
            if p.is_dir() {
                if depth < 3
                    && !name.starts_with('.')
                    && !name.contains("archive")
                    && name != "node_modules"
                {
                    stack.push((p, depth + 1));
                }
            } else if name == BATON
                && let Ok(rel) = p.strip_prefix(root)
            {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

/// The project a run or session is for, and the work-list item when a session names one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Belongs {
    /// The project's baton path.
    pub project: String,
    pub item: Option<String>,
}

/// The project a working folder is part of, or none.
pub fn project_of(root: &Path, dir: &Path) -> Option<Belongs> {
    let (repo, top, _) = locate(dir).ok()?;
    if let Some(r) = Store::default_dir().and_then(|d| Store::at(d).read().ok()) {
        let from_session = r
            .sessions
            .iter()
            .filter(|s| s.ended.is_none() && s.worktree == top)
            .filter_map(|s| {
                let file = s.work.as_deref()?.strip_prefix("checklist:")?;
                let project = match file.rsplit_once('/') {
                    Some((d, _)) => format!("{d}/{BATON}"),
                    None => BATON.to_owned(),
                };
                Some(Belongs {
                    project,
                    item: s.item.clone(),
                })
            })
            .find(|b| root.join(&b.project).is_file());
        if from_session.is_some() {
            return from_session;
        }
    }
    let mut matches = batons(root).into_iter().filter(|b| {
        project_checkouts(root, b)
            .iter()
            .any(|c| locate(c).is_ok_and(|k| k.0 == repo))
    });
    let first = matches.next()?;
    // Two projects naming the same repository: the folder alone can't say which.
    matches.next().is_none().then_some(Belongs {
        project: first,
        item: None,
    })
}
