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

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sy_index::Dialects;
use sy_model::layout::Class;
use sy_model::node::NodeType;
use sy_model::sources::{ItemKind, Source};

use crate::scan::frontmatter;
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

fn kind_of(t: NodeType) -> Option<ItemKind> {
    Some(match t {
        NodeType::Skill => ItemKind::Skill,
        NodeType::Framework => ItemKind::Framework,
        NodeType::Knowledge | NodeType::Memory => ItemKind::Knowledge,
        NodeType::Reference => ItemKind::Reference,
        NodeType::Tool => ItemKind::Tool,
        NodeType::Plugin => ItemKind::Plugin,
        _ => return None,
    })
}

fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(".", |(p, _)| p)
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
        let skill_dirs: BTreeSet<&str> = all
            .iter()
            .filter(|f| f.ends_with("/SKILL.md") || *f == "SKILL.md")
            .map(|f| parent(f))
            .collect();
        let inside_skill = |f: &str| {
            let mut p = parent(f);
            loop {
                if skill_dirs.contains(p) {
                    return true;
                }
                if p == "." {
                    return false;
                }
                p = parent(p);
            }
        };
        let mut items = Vec::new();
        let mut notes = vec![format!("read as the {} dialect", dialect.id())];
        for f in &all {
            let Class::Typed { node_type, .. } = dialect.classify(f) else {
                continue;
            };
            let Some(kind) = kind_of(node_type) else {
                continue;
            };
            let is_skill_file = f.ends_with("/SKILL.md") || f == "SKILL.md";
            let path = if is_skill_file {
                parent(f).to_owned()
            } else if inside_skill(f) {
                continue;
            } else {
                f.clone()
            };
            let hash = match tree::hash(&root, &path) {
                Ok(h) => h,
                Err(e) => {
                    notes.push(format!("left out: {path}: {e}"));
                    continue;
                }
            };
            let meta = if f.ends_with(".md") {
                frontmatter(&root.join(f))
            } else {
                Default::default()
            };
            let stem = Path::new(if is_skill_file { &path } else { f })
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone());
            let kind = if is_skill_file { ItemKind::Skill } else { kind };
            let mut item = Item::new(path, kind, meta.name.unwrap_or(stem));
            item.description = meta.description;
            item.version = meta.version;
            item.hash = Some(hash);
            items.push(item);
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
