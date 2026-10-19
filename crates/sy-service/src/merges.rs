//! Import into this workspace (Stage 3 item 11, D99), run by the service for the screen of the same
//! name: a read-only snapshot of the source, the merge plan against the workspace the service
//! watches ([`sy_plan::merge`]), then one proposal, saved and applied whole, which undo puts back.
//!
//! Each merge lives in `merges/<id>/` in the app's data folder: the snapshot and `plan.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sy_plan::merge::{self, Action, MergePlan};

pub struct Merges {
    root: PathBuf,
}

impl Default for Merges {
    fn default() -> Self {
        Merges::new(
            crate::settings::data_dir()
                .unwrap_or_else(std::env::temp_dir)
                .join("merges"),
        )
    }
}

impl std::fmt::Debug for Merges {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Merges").field("root", &self.root).finish()
    }
}

/// A path with its links resolved through its nearest parent that exists.
fn resolved(p: &Path) -> PathBuf {
    p.ancestors()
        .find_map(|a| a.canonicalize().ok().map(|real| (a, real)))
        .map_or_else(
            || p.to_path_buf(),
            |(a, real)| real.join(p.strip_prefix(a).unwrap_or(Path::new(""))),
        )
}

impl Merges {
    pub fn new(root: PathBuf) -> Merges {
        Merges { root }
    }

    fn dir(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(format!("no merge named {id}"));
        }
        Ok(self.root.join(id))
    }

    /// Snapshots `source` and plans its merge into `target`.
    pub fn plan(&self, source: &Path, target: &Path) -> Result<(String, MergePlan), String> {
        let (s, t) = (resolved(source), resolved(target));
        if !s.is_dir() {
            return Err(format!("{} isn't a folder", source.display()));
        }
        if s == t || s.starts_with(&t) || t.starts_with(&s) {
            return Err("pick a folder that isn't this workspace or inside it".to_owned());
        }
        let stamp = chrono::Local::now();
        let base = format!("merge-{}", stamp.format("%Y%m%d-%H%M%S"));
        let id = (0..100)
            .map(|n| {
                if n == 0 {
                    base.clone()
                } else {
                    format!("{base}-{n}")
                }
            })
            .find(|id| !self.root.join(id).exists())
            .ok_or("too many merges this second")?;
        let dir = self.dir(&id)?;
        let (snap, _) =
            sy_plan::snapshot::take(&s, &dir.join("snapshot"), None, None, &stamp.to_rfc3339())?;
        let source_dialect = sy_plan::dialect::detect(&snap).dialect;
        let target_dialect = sy_plan::dialect::detect(&t).dialect;
        let deny = sy_plan::scan::deny_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| sy_plan::scan::Deny::parse(&text));
        let name = s
            .file_name()
            .map_or("imported".to_owned(), |n| n.to_string_lossy().into_owned());
        let plan = merge::plan(
            &snap,
            &source_dialect,
            &t,
            &target_dialect,
            &name,
            deny.as_ref(),
        )?;
        std::fs::write(
            dir.join("plan.json"),
            serde_json::to_string_pretty(&plan).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        Ok((id, plan))
    }

    pub fn get(&self, id: &str) -> Result<MergePlan, String> {
        let p = self.dir(id)?.join("plan.json");
        let t = std::fs::read_to_string(p).map_err(|_| format!("no merge named {id}"))?;
        serde_json::from_str(&t).map_err(|e| e.to_string())
    }

    /// The merge as one proposal, with your choices over the plan's defaults.
    pub fn proposal(
        &self,
        id: &str,
        choices: &BTreeMap<String, Action>,
    ) -> Result<sy_write::Proposal, String> {
        let plan = self.get(id)?;
        let writes = merge::writes(&plan, choices)?;
        if writes.is_empty() {
            return Err(
                "nothing to bring in: every file is identical, kept, left or held".to_owned(),
            );
        }
        let name = Path::new(&plan.source)
            .file_name()
            .map_or(plan.slug.clone(), |n| {
                n.to_string_lossy()
                    .trim_end_matches(|c: char| c != '@')
                    .trim_end_matches('@')
                    .to_owned()
            });
        Ok(sy_write::Proposal {
            title: format!(
                "Import {} into this workspace",
                if name.is_empty() { &plan.slug } else { &name }
            ),
            why: format!(
                "Import into this workspace (D99), merge {id}: {} files brought in",
                writes.len()
            ),
            changes: writes
                .into_iter()
                .map(|w| sy_write::Change::new(&w.path, w.before, w.after))
                .collect(),
        })
    }
}
