//! What the clean-up scan (Stage L item L6.10, `sy_check::cleanup`) takes from the import's
//! engine: where the layout map puts each item, git's last change per path, and the settling of
//! a holding area's unsure items. The service and `sy cleanup` both use these.

use std::collections::BTreeMap;
use std::path::Path;

use sy_check::cleanup::{self, Scan, Settle, Unsure};
use sy_index::{Dialect, Dialects};
use sy_model::sources::ItemKind;

use crate::holding::{self, Evidence, Sort, Sorted, Verdict};

/// Where an item belongs, by its path and kind.
pub type Placer = Box<dyn Fn(&str, ItemKind) -> String>;

/// The layout map's placement for a workspace: an item's own path when its dialect types it as
/// its kind, else the first folder of that kind (the holding area's [`holding::place_for`]).
pub fn placer(root: &Path) -> Placer {
    let files = sy_source::workspace::files(root);
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    let (dialect, _) = Dialects::builtin().detect_files(&refs);
    Box::new(move |path: &str, kind: ItemKind| {
        let item = Sorted {
            path: path.to_owned(),
            kind,
            name: String::new(),
            hash: String::new(),
            verdict: Verdict::Live,
            headline: String::new(),
            evidence: Evidence::default(),
        };
        holding::place_for(&item, &dialect as &dyn Dialect)
    })
}

/// Each tracked path's last change, `YYYY-MM-DD`, when `root` is a git workspace. Read only.
pub fn changed(root: &Path) -> BTreeMap<String, String> {
    if crate::snapshot::is_git_top(root) {
        holding::last_changes(root)
    } else {
        BTreeMap::new()
    }
}

/// The scan's suggestion for each unsure item of a holding area's sort. An item an agent app
/// loaded within the window is left to the person.
pub fn settle(scan: &Scan, sort: &Sort) -> Vec<Settle> {
    let unsure: Vec<Unsure> = sort
        .items
        .iter()
        .filter(|i| i.verdict == Verdict::Unsure)
        .map(|i| Unsure {
            path: &i.path,
            loaded: i.evidence.loads.recent > 0,
        })
        .collect();
    cleanup::settle(scan, &unsure)
}
