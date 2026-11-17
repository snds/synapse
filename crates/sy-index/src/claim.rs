//! Finding the item a claim names (Stage L item L5.5; plan 18 §6.2, D238).
//!
//! A session claims a context item, not just a file: a skill, a rule, a knowledge entry. It names
//! the item the way a person would, and [`Index::claim_item`] finds it in the one index:
//!
//! 1. **by key**: the item's own key, such as a skill's folder `03-skills/figma-use`;
//! 2. **by file**: a file inside the item, such as `03-skills/figma-use/SKILL.md` or a file in
//!    its `references/` folder; the claim goes on the whole item;
//! 3. **by name**: the item's name, such as `figma-use`, ignoring case.
//!
//! Only the workspace's own items can be claimed: a claim is about files in the repository, and
//! other sources' items live somewhere else. The claim is then a lease on the item's key
//! (`sy_hub::lease::LeaseTarget::item`), and that lease covers the item's folder and every file in
//! it. Things the index doesn't hold as items (a baton, a plan item, a note) are claimed by their
//! path, as before.

use serde::Serialize;
use sy_model::sources::{ItemKind, SourceKind};

use crate::index::{Index, Result};
use crate::items::{IndexItem, ItemQuery};

/// How a claim's words found its item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FoundBy {
    /// The words are the item's key.
    Key,
    /// The words are a file inside the item.
    File,
    /// The words are the item's name.
    Name,
}

/// What [`Index::claim_item`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemMatch {
    /// One workspace item.
    Found { item: Box<IndexItem>, by: FoundBy },
    /// Several workspace items share the name: the claim has to use a key.
    Many(Vec<IndexItem>),
    /// No workspace item answers to the words.
    Missing,
}

impl Index {
    /// The workspace item a claim names, by its key, a file inside it, or its name (in that
    /// order). With `kind`, only an item of that kind is found by name; an item found by key or
    /// file is returned whatever its kind, so the caller can say it is another kind.
    pub fn claim_item(&self, words: &str, kind: Option<ItemKind>) -> Result<ItemMatch> {
        let words = words.trim();
        let key = words.trim_start_matches("./").trim_end_matches('/');
        if key.is_empty() {
            return Ok(ItemMatch::Missing);
        }
        if let Some(item) = self.item_for_file(key)? {
            // `item_for_file` falls back to the whole tree; only a claim on `.` means that.
            if item.path == key {
                return Ok(ItemMatch::Found {
                    item: Box::new(item),
                    by: FoundBy::Key,
                });
            }
            if item.path != "." {
                return Ok(ItemMatch::Found {
                    item: Box::new(item),
                    by: FoundBy::File,
                });
            }
        }
        let named: Vec<IndexItem> = self
            .items(&ItemQuery {
                kind,
                ..ItemQuery::default()
            })?
            .into_iter()
            .filter(|i| i.source_kind == SourceKind::Workspace)
            .filter(|i| i.name.eq_ignore_ascii_case(key))
            .collect();
        Ok(match named.len() {
            0 => ItemMatch::Missing,
            1 => ItemMatch::Found {
                item: Box::new(named.into_iter().next().expect("one")),
                by: FoundBy::Name,
            },
            _ => ItemMatch::Many(named),
        })
    }
}
