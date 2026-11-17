//! The workspace adapter: the person's own workspace as a source (plan 18 §4.2, "files in git").
//! Its location is the workspace root, written `.` in `sources.lock`.
//!
//! The files are classified by the workspace's dialect, as the index classifies them (L0.3), so a
//! layered, PARA or Zettelkasten workspace each lists its own way. The walk is the index's: it
//! keeps `.gitignore`, never enters `.git`, and never walks into a nested repository.
//!
//! | Classified as | Item |
//! |---|---|
//! | `skill`, a `SKILL.md` | its folder, kind `skill` (the folder's other files belong to it) |
//! | `skill`, any other file not inside a skill folder | the file, kind `skill` |
//! | `framework`, `knowledge`, `memory`, `reference`, `tool`, `plugin` | the file, kind `framework`, `knowledge`, `knowledge`, `reference`, `tool`, `plugin` |
//!
//! Everything else (projects, batons, sessions, navigation, data) isn't a source item.

use std::path::{Path, PathBuf};

use sy_index::Dialects;
use sy_index::items::{ListedItem, workspace_items, workspace_listed};
use sy_model::layout::Class;
use sy_model::node::NodeType;
use sy_model::sources::Source;

use crate::tree::{self, local_path};
use crate::{Connector, Context, Error, Fetched, Item, Listing};

pub struct Workspace;

const FORMAT: &str = "workspace";

fn root(source: &Source, cx: &Context) -> Result<PathBuf, Error> {
    let r = local_path(&source.location, cx);
    if r.is_dir() {
        Ok(r)
    } else {
        Err(Error::new(
            FORMAT,
            format!("the workspace {} isn't a folder", r.display()),
        ))
    }
}

/// Every file the index would read, `/`-separated and relative to `root`.
pub fn files(root: &Path) -> Vec<String> {
    let base = root.to_path_buf();
    let mut out: Vec<String> = ignore::WalkBuilder::new(root)
        .hidden(false)
        .filter_entry(move |e| {
            if e.file_name() == ".git" {
                return false;
            }
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            !(is_dir && e.depth() > 0 && e.path().join(".git").exists() && e.path() != base)
        })
        .build()
        .flatten()
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .filter_map(|e| {
            let rel = e.path().strip_prefix(root).ok()?;
            Some(rel.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    out.sort();
    out
}

/// A listed item as the index holds it, as a connector's item.
fn from_listed(l: ListedItem) -> Item {
    let mut i = Item::new(l.path, l.kind, l.name);
    i.description = l.description;
    i.hash = l.hash;
    i.version = l.version;
    i.category = l.category;
    i.plugin = l.plugin;
    i.dir = l.dir;
    i
}

impl Connector for Workspace {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error> {
        let root = root(source, cx)?;
        let all = files(&root);
        let refs: Vec<&str> = all.iter().map(String::as_str).collect();
        let (dialect, _) = Dialects::builtin().detect_files(&refs);
        let typed: Vec<(&str, Option<NodeType>)> = refs
            .iter()
            .map(|f| match dialect.classify(f) {
                Class::Typed { node_type, .. } => (*f, Some(node_type)),
                _ => (*f, None),
            })
            .collect();
        // The rules that make items of files are the index's own (L3.2), so the two agree.
        let mut items = Vec::new();
        let mut notes = vec![format!("read as the {} dialect", dialect.id())];
        for w in workspace_items(&typed) {
            let fm = if w.file.ends_with(".md") {
                sy_model::text::read_to_string_capped(root.join(&w.file))
                    .ok()
                    .and_then(|t| match sy_index::parse::frontmatter_of(&t) {
                        sy_index::parse::Frontmatter::Ok(v) => Some(v),
                        _ => None,
                    })
            } else {
                None
            };
            match workspace_listed(&root, &w, fm.as_ref()) {
                Ok(l) => items.push(from_listed(l)),
                Err(e) => notes.push(format!("left out: {}: {e}", w.path)),
            }
        }
        Ok(Listing {
            source: source.id.clone(),
            kind: source.kind,
            format: FORMAT,
            commit: tree::head_commit(&root),
            version: None,
            items,
            notes,
        })
    }

    fn fetch(
        &self,
        source: &Source,
        item: &Item,
        cx: &Context,
        dest: &Path,
    ) -> Result<Fetched, Error> {
        let root = root(source, cx)?;
        let (path, hash) = tree::copy_item(&root, item.bytes_at(), dest, &item.name)
            .map_err(|e| Error::new(FORMAT, e))?;
        Ok(Fetched {
            path,
            hash,
            commit: tree::head_commit(&root),
            version: None,
        })
    }
}
