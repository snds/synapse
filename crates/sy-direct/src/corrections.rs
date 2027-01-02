//! Directions after a course correction (Stage L item L3.7; plan 18 §3.3; D245).
//!
//! A correction that moves, adds or edits files leaves some directions pointing at the old
//! paths or the old bytes. The `directions.stale` check (X8) catches them at the next parse; this
//! keeps them from going stale in the first place. Once a correction is applied, [`follow_up`]
//! reads the workspace as it is now and proposes the route files of the folders the correction
//! touched, as one linked proposal for a person to accept.
//!
//! Which folders: every folder above a touched path (an item's direction lives in its parent's
//! route file, and a moved item lands in a new one), and every folder whose route file has a
//! direction stepping on a touched path. Folders the correction didn't reach are left alone, even
//! where a direction is stale for another reason, so the follow-up stays about the correction.

use std::collections::BTreeSet;
use std::path::Path;

use sy_index::{Dialects, Index, ItemQuery};
use sy_write::Proposal;
use sy_write::store::{Meta, Review, Saved, State, Store};

use crate::directions::{Inputs, routes};

/// Every folder above `rel`, nearest first, ending at the root (`.`).
fn ancestors(rel: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = rel;
    while let Some((parent, _)) = at.rsplit_once('/') {
        out.push(parent.to_owned());
        at = parent;
    }
    out.push(".".to_owned());
    out
}

/// The folders whose route files a correction touching `touched` may change. `files` is the
/// workspace's file list, where the route files are found.
pub fn folders(root: &Path, files: &[String], touched: &[String]) -> Vec<String> {
    let mut out: BTreeSet<String> = touched.iter().flat_map(|t| ancestors(t)).collect();
    let hit = |p: &str| {
        touched
            .iter()
            .any(|t| p == t || p.starts_with(&format!("{t}/")) || t.starts_with(&format!("{p}/")))
    };
    let (read, _) = routes::read_all(root, files);
    for (rel, directions) in read {
        if directions
            .iter()
            .any(|d| hit(&d.item.path) || d.steps.iter().any(|s| hit(&s.path)))
        {
            // A per-item route file names its item; a first-shape one names its folder.
            let folder = match routes::item_of_file(&rel) {
                Some(item) => item.rsplit_once('/').map_or(".", |(p, _)| p),
                None => routes::folder_of_file(&rel).unwrap_or("."),
            };
            out.insert(folder.to_owned());
        }
    }
    out.into_iter().collect()
}

/// The proposal that brings the directions in line after a correction: the route files of the
/// folders it touched, made from the workspace as it is now. None when nothing would change.
/// `title` is the correction's, for the reviewer.
pub fn follow_up(
    inputs: Inputs,
    files: &[String],
    touched: &[String],
    title: &str,
    now: &str,
) -> Result<Option<Proposal>, String> {
    let only = folders(inputs.root, files, touched);
    let Some(mut p) = routes::propose(inputs, files, Some(&only), now)? else {
        return Ok(None);
    };
    p.title = format!("Update the directions after: {title}");
    p.why = format!(
        "The course correction \"{title}\" moved or changed files, so the directions that lead to them are made again from where they are now. Without this, the directions.stale check fails and agents could be sent to the old paths."
    );
    Ok(Some(p))
}

/// [`follow_up`], reading the workspace fresh from disk with its own dialect: what the app and
/// `sy apply` call right after a correction is applied.
pub fn follow_up_at(
    root: &Path,
    touched: &[String],
    title: &str,
    now: &str,
) -> Result<Option<Proposal>, String> {
    let (dialect, _) = Dialects::builtin().detect(root);
    let mut ix = Index::open_in_memory(root, dialect).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    ix.sync_items(None).map_err(|e| e.to_string())?;
    let items = ix.items(&ItemQuery::default()).map_err(|e| e.to_string())?;
    let rows = ix.files().map_err(|e| e.to_string())?;
    let paths = ix.paths().map_err(|e| e.to_string())?;
    let router = sy_route::Router::load(root);
    follow_up(
        Inputs {
            root,
            items: &items,
            files: &rows,
            router: &router,
        },
        &paths,
        touched,
        title,
        now,
    )
}

/// After a correction is applied: the proposal that brings its directions in line, saved in
/// `store` and linked to it (`follows`), or none when nothing would change or `correction` isn't
/// an applied correction. It carries the correction's fence and a review context saying what it
/// is; it has no record of its own, since the correction's row already judges the change.
pub fn save_follow_up(
    store: &Store,
    root: &Path,
    correction: &Saved,
    now: &str,
) -> Result<Option<Saved>, String> {
    if !sy_write::correction::is_correction(correction) || correction.state != State::Applied {
        return Ok(None);
    }
    let touched = sy_write::correction::touched(correction);
    let Some(p) = follow_up_at(root, &touched, &correction.title, now)? else {
        return Ok(None);
    };
    let meta = Meta {
        fence: correction.fence.clone(),
        review: Some(Review {
            needed: false,
            reason: format!(
                "Generated route files, made again after the correction {}; the directions check proves them",
                correction.id
            ),
            parts: serde_json::json!([]),
        }),
        record: None,
        notice: None,
        asked: None,
    };
    let mut saved = store.save_with(&p, now, &meta)?;
    saved.follows = Some(correction.id.clone());
    store.update(&saved)?;
    Ok(Some(saved))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ancestors_end_at_the_root() {
        assert_eq!(
            ancestors("03-skills/tidy/SKILL.md"),
            ["03-skills/tidy", "03-skills", "."]
        );
        assert_eq!(ancestors("AGENTS.md"), ["."]);
    }
}
