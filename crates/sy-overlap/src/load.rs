//! Reading candidates: turn a connector's item and its text into a [`Candidate`], or read a whole
//! local folder with the connectors' own scan (`sy_source::scan`).
//!
//! The overlap detector never reads the network. A git source is compared from its read-only
//! checkout, or from items fetched into a scratch folder (`sy_source::fetch`).

use std::path::Path;

use serde_json::Value;
use sy_index::sources::Listed;
use sy_model::sources::ItemKind;
use sy_source::Item;
use sy_source::scan::{Options, scan};

use crate::Candidate;

/// The file that holds an item's text, inside the item's bytes: `SKILL.md` for a skill folder,
/// the file itself for a Markdown item. None for items with no Markdown text (hooks, MCP servers).
pub fn text_file(item: &Item) -> Option<String> {
    let at = item.bytes_at();
    match item.kind {
        ItemKind::Skill => Some(if at == "." {
            "SKILL.md".to_owned()
        } else {
            format!("{at}/SKILL.md")
        }),
        _ if at.ends_with(".md") || at.ends_with(".mdc") => Some(at.to_owned()),
        _ => None,
    }
}

/// A candidate from a listed item and its text (frontmatter and body). With no text, it is
/// compared on its name and description alone.
pub fn candidate(source: &str, item: &Item, text: Option<&str>) -> Candidate {
    let (front, body) = match text {
        Some(t) => {
            let (yaml, body) = sy_index::parse::split_frontmatter(t);
            let front = yaml.and_then(|_| match sy_index::parse::frontmatter_of(t) {
                sy_index::parse::Frontmatter::Ok(v) => Some(v),
                _ => None,
            });
            (front, body.to_owned())
        }
        None => (None, String::new()),
    };
    let triggers = front
        .as_ref()
        .and_then(|v| v.get("triggers"))
        .map(|v| match v {
            Value::Array(a) => a
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            Value::String(s) => s.split(',').map(|p| p.trim().to_owned()).collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default();
    Candidate {
        source: source.to_owned(),
        path: item.path.clone(),
        kind: item.kind,
        name: item.name.clone(),
        description: item.description.clone(),
        triggers,
        body,
    }
}

/// One local folder, read as a source.
#[derive(Debug, Clone, Default)]
pub struct Folder {
    pub candidates: Vec<Candidate>,
    /// What the index of sources needs for each item.
    pub listed: Vec<Listed>,
    pub notes: Vec<String>,
}

/// Reads every item in a local folder, the way the folder connector lists it, with its text.
pub fn folder(source: &str, root: &Path) -> Folder {
    let found = scan(
        root,
        ".",
        &Options {
            plugins: true,
            ..Options::default()
        },
    );
    let mut out = Folder {
        notes: found.notes,
        ..Folder::default()
    };
    for item in &found.items {
        let text = text_file(item).and_then(|f| {
            match sy_model::text::read_to_string_capped(root.join(&f)) {
                Ok(t) => Some(t),
                Err(e) => {
                    out.notes.push(format!("{source}/{}: {e}", item.path));
                    None
                }
            }
        });
        out.candidates
            .push(candidate(source, item, text.as_deref()));
        out.listed.push(sy_source::switches::listed(item));
    }
    out
}
