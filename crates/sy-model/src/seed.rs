//! The seed record (Stage L item L6.8; plan 18a §5; D252; security review LS20): what Create put
//! into a new workspace that came from somewhere other than the person's own answers, and where
//! each file came from.
//!
//! - **Where:** `workspace.json`, field `seed` (`workspace.schema.json`). Create writes it once,
//!   with the workspace. Nothing else adds to it, so a file the person writes later is never in it.
//! - **What:** one entry per placed file: its path and its origin. The origin is
//!   [`ORIGIN_DEFAULT`] (a Synapse default, with the default's id) or [`ORIGIN_CATALOG`] (a copy
//!   from a public catalog source, pinned in `sources.lock`). These are the only two origins
//!   18a §5 allows.
//! - **The stamp in the file.** A default's markdown file also carries the origin in its
//!   frontmatter: top-level `origin`, `default` and `license`, or for a skill `license` at the top
//!   and `origin` and `default` under `metadata` (the Agent Skills spec keeps custom fields there).
//!   Templates carry no stamp, so a note made from one doesn't copy it.
//! - **Who reads it:** the `seed.provenance` check (`sy-check`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A Synapse default: written fresh for this repository (`templates/defaults/`, D252).
pub const ORIGIN_DEFAULT: &str = "starter-default";
/// A copy of a public catalog item, pinned in the workspace's `sources.lock`.
pub const ORIGIN_CATALOG: &str = "catalog";
/// The licence every Synapse default carries: CC0-1.0, a public-domain dedication.
pub const DEFAULTS_LICENCE: &str = "CC0-1.0";

/// The frontmatter key a stamp keeps the origin in.
pub const ORIGIN_KEY: &str = "origin";
/// The frontmatter key naming the default a stamped file came from.
pub const DEFAULT_KEY: &str = "default";
/// The frontmatter key for the licence (the Agent Skills spec's spelling).
pub const LICENCE_KEY: &str = "license";

/// `workspace.json`'s `seed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seed {
    /// What made the workspace: `create`.
    pub by: String,
    /// The day it was made, `YYYY-MM-DD`.
    pub date: String,
    /// Every placed file with an origin, sorted by path.
    pub files: Vec<SeedFile>,
}

/// One placed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedFile {
    pub path: String,
    /// [`ORIGIN_DEFAULT`] or [`ORIGIN_CATALOG`].
    pub origin: String,
    /// The default's id, for [`ORIGIN_DEFAULT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

impl Seed {
    /// The entry for a path.
    pub fn file(&self, path: &str) -> Option<&SeedFile> {
        self.files.iter().find(|f| f.path == path)
    }
}

/// The seed record in a `workspace.json` text: `Ok(None)` when it has none (a workspace that
/// wasn't made by Create, or was made before the record existed).
pub fn from_manifest(text: &str) -> Result<Option<Seed>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("workspace.json: {e}"))?;
    match v.get("seed") {
        None => Ok(None),
        Some(s) => serde_json::from_value(s.clone())
            .map(Some)
            .map_err(|e| format!("workspace.json seed: {e}")),
    }
}

/// A frontmatter field of a stamp: top-level, or under `metadata` (a skill's).
fn stamped<'a>(fm: &'a Value, key: &str) -> Option<&'a str> {
    fm.get(key)
        .or_else(|| fm.get("metadata").and_then(|m| m.get(key)))
        .and_then(Value::as_str)
}

/// The origin a file's frontmatter claims.
pub fn stamped_origin(fm: &Value) -> Option<&str> {
    stamped(fm, ORIGIN_KEY)
}

/// The default a file's frontmatter names.
pub fn stamped_default(fm: &Value) -> Option<&str> {
    stamped(fm, DEFAULT_KEY)
}

/// The licence a file's frontmatter names (top-level only, as the Agent Skills spec has it).
pub fn stamped_licence(fm: &Value) -> Option<&str> {
    fm.get(LICENCE_KEY).and_then(Value::as_str)
}

/// True when a lock entry placed at `placed` (a file or a folder) holds the file at `path`.
pub fn covers(placed: &str, path: &str) -> bool {
    let placed = placed.trim_end_matches('/');
    path == placed
        || path
            .strip_prefix(placed)
            .is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_manifest_without_a_seed_has_none() {
        assert_eq!(from_manifest(r#"{"model_version":"1.0"}"#), Ok(None));
        let s = from_manifest(
            r#"{"seed":{"by":"create","date":"2026-11-16","files":[{"path":"a.md","origin":"catalog"}]}}"#,
        )
        .unwrap()
        .unwrap();
        assert_eq!(s.file("a.md").unwrap().origin, ORIGIN_CATALOG);
        assert!(from_manifest(r#"{"seed":{"by":"create"}}"#).is_err());
    }

    #[test]
    fn a_stamp_is_read_at_the_top_or_under_metadata() {
        let note = json!({"origin": "starter-default", "default": "para", "license": "CC0-1.0"});
        assert_eq!(stamped_origin(&note), Some(ORIGIN_DEFAULT));
        assert_eq!(stamped_default(&note), Some("para"));
        assert_eq!(stamped_licence(&note), Some(DEFAULTS_LICENCE));
        let skill = json!({"license": "CC0-1.0", "metadata": {"origin": "starter-default", "default": "done-gate"}});
        assert_eq!(stamped_origin(&skill), Some(ORIGIN_DEFAULT));
        assert_eq!(stamped_default(&skill), Some("done-gate"));
        assert_eq!(stamped_origin(&json!({})), None);
    }

    #[test]
    fn a_folder_covers_its_files() {
        assert!(covers("03-skills/pdf", "03-skills/pdf/SKILL.md"));
        assert!(covers("03-skills/pdf/", "03-skills/pdf/SKILL.md"));
        assert!(covers("03-skills/pdf/SKILL.md", "03-skills/pdf/SKILL.md"));
        assert!(!covers("03-skills/pdf", "03-skills/pdfx/SKILL.md"));
    }
}
