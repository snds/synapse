//! Where things belong ([`crate::kept::home`]), and the project of the session in a folder.

use std::path::Path;

pub use crate::kept::home::*;
use crate::registry::{Store, locate};

/// The project a working folder is part of, or none: from the session registered there (its
/// work-list item's checklist), else as [`project_at`] finds it.
pub fn project_of(root: &Path, dir: &Path) -> Option<Belongs> {
    let (_, top, _) = locate(dir).ok()?;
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
    project_at(root, dir)
}
