//! The plugin-marketplace adapter: Claude Code's `.claude-plugin/marketplace.json`, in a git
//! repository (read through a checkout) or a local folder (read in place).
//!
//! - **Each plugin is an item keyed by its name,** which is how Claude Code's settings and the
//!   migration into `sources.lock` key a plugin's switch. Its bytes are in its folder
//!   ([`Item::dir`]).
//! - **What a plugin holds is listed too,** tagged with the plugin and its category, so overlap
//!   (L2.7) sees the skills inside a plugin. A plugin that names its parts (`skills`, `commands`,
//!   `agents`) is read from those; otherwise its folder is scanned.
//! - **A plugin kept in another repository** (`github`, `url`, `git-subdir` sources) is listed
//!   with no hash and a [`Remote`]. Fetching it checks out that repository at its pinned commit.
//! - Anything else (an npm source, a path that leaves the marketplace) is left out with a note.

use std::path::{Path, PathBuf};

use serde_json::Value;
use sy_model::sources::{ItemKind, Source};

use crate::scan::{Meta, Options, frontmatter, scan};
use crate::tree::{self, Where, normalise};
use crate::{Connector, Context, Error, Fetched, Item, Listing, Remote};

pub struct Marketplace;

const FORMAT: &str = "marketplace";

/// Where Claude Code keeps a marketplace's list.
pub const FILE: &str = ".claude-plugin/marketplace.json";

/// The marketplace's tree: its root, the commit if it is in git, and the cache's lock on the
/// checkout, held while the tree is read.
fn open(
    source: &Source,
    cx: &Context,
) -> Result<(PathBuf, Option<String>, Option<tree::Held>), Error> {
    match Where::of(&source.location, cx).map_err(|e| Error::new(FORMAT, e))? {
        Where::Folder(p) => Ok((p, None, None)),
        Where::Git(url) => {
            let co = tree::checkout(&url, source.git_ref.as_deref(), cx)
                .map_err(|e| Error::new(FORMAT, e))?;
            Ok((co.root, Some(co.commit), Some(co.held)))
        }
    }
}

/// One plugin's entry, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// A folder in the marketplace's own tree.
    Here(String),
    /// Another repository.
    There(Remote),
}

/// A `marketplace.json`, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub version: Option<String>,
    /// Each plugin's entry, with where it is.
    pub plugins: Vec<(Value, Place)>,
    pub notes: Vec<String>,
}

/// Reads a `marketplace.json`: its version and each plugin's entry with where it is. Entries that
/// can't be placed are named in the notes. An unreadable file is this adapter's error.
pub fn parse(bytes: &[u8]) -> Result<Parsed, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("{FILE} isn't JSON: {e}"))?;
    let plugins = v
        .get("plugins")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{FILE} has no plugins list"))?;
    let root = v
        .get("metadata")
        .and_then(|m| m.get("pluginRoot"))
        .or_else(|| v.get("pluginRoot"))
        .and_then(Value::as_str);
    let version = v
        .get("metadata")
        .and_then(|m| m.get("version"))
        .or_else(|| v.get("version"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mut out = Vec::new();
    let mut notes = Vec::new();
    for (i, p) in plugins.iter().enumerate() {
        let Some(name) = p
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
        else {
            notes.push(format!("left out: plugin {} has no name", i + 1));
            continue;
        };
        match place(p.get("source"), root) {
            Ok(at) => out.push((p.clone(), at)),
            Err(why) => notes.push(format!("left out: plugin {name}: {why}")),
        }
    }
    Ok(Parsed {
        version,
        plugins: out,
        notes,
    })
}

fn place(source: Option<&Value>, root: Option<&str>) -> Result<Place, String> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    match source {
        Some(Value::String(rel)) => {
            let joined = match root {
                Some(r) if !rel.starts_with("./") && !rel.starts_with("../") => {
                    format!("{r}/{rel}")
                }
                _ => rel.clone(),
            };
            normalise(&joined)
                .map(Place::Here)
                .ok_or_else(|| format!("its source {rel} leaves the marketplace"))
        }
        Some(obj @ Value::Object(_)) => {
            let kind = s(obj, "source").unwrap_or_default();
            let url = match kind.as_str() {
                "github" => s(obj, "repo").map(|r| format!("https://github.com/{r}.git")),
                "url" | "git" | "git-subdir" => s(obj, "url"),
                other => {
                    return Err(format!(
                        "its source is {}, which no connector reads yet",
                        if other.is_empty() { "unnamed" } else { other }
                    ));
                }
            }
            .ok_or_else(|| format!("its {kind} source has no address"))?;
            if url.starts_with('-') || url.starts_with("http://") {
                return Err(format!("its address {url} isn't one a connector reads"));
            }
            let path = match s(obj, "path") {
                Some(p) => Some(normalise(&p).ok_or_else(|| format!("its path {p} climbs out"))?),
                None => None,
            }
            .filter(|p| p != ".");
            Ok(Place::There(Remote {
                url,
                path,
                git_ref: s(obj, "ref"),
                commit: s(obj, "sha").or_else(|| s(obj, "commit")),
                tree: None,
            }))
        }
        _ => Err("it has no source".to_owned()),
    }
}

fn join(dir: &str, rel: &str) -> Option<String> {
    if dir == "." {
        normalise(rel)
    } else {
        normalise(&format!("{dir}/{rel}"))
    }
}

/// A plugin's named parts (`skills`, `commands`, `agents`): each a path or a list of paths.
fn named_parts(entry: &Value) -> Vec<(ItemKind, String)> {
    let mut out = Vec::new();
    for (key, kind) in [
        ("skills", ItemKind::Skill),
        ("commands", ItemKind::Command),
        ("agents", ItemKind::Agent),
    ] {
        match entry.get(key) {
            Some(Value::String(p)) => out.push((kind, p.clone())),
            Some(Value::Array(a)) => out.extend(
                a.iter()
                    .filter_map(Value::as_str)
                    .map(|p| (kind, p.to_owned())),
            ),
            _ => {}
        }
    }
    out
}

impl Connector for Marketplace {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error> {
        let (root, commit, _held) = open(source, cx)?;
        let bytes = sy_model::text::read_capped(root.join(FILE))
            .map_err(|e| Error::new(FORMAT, format!("can't read {FILE}: {e}")))?;
        let Parsed {
            version,
            plugins,
            mut notes,
        } = parse(&bytes).map_err(|e| Error::new(FORMAT, e))?;
        let mut items = Vec::new();
        for (entry, at) in plugins {
            let name = entry["name"].as_str().unwrap_or_default().to_owned();
            let text = |k: &str| entry.get(k).and_then(Value::as_str).map(str::to_owned);
            let category = text("category");
            let mut item = Item::new(name.clone(), ItemKind::Plugin, name.clone());
            item.description = text("description");
            item.version = text("version");
            item.category = category.clone();
            match at {
                Place::There(remote) => {
                    item.remote = Some(remote);
                    items.push(item);
                }
                Place::Here(dir) => {
                    if !root.join(tree::safe_rel(&dir).unwrap_or_default()).is_dir() {
                        notes.push(format!("left out: plugin {name}: no folder at {dir}"));
                        continue;
                    }
                    match tree::hash(&root, &dir) {
                        Ok(h) => item.hash = Some(h),
                        Err(e) => {
                            notes.push(format!("left out: plugin {name}: {e}"));
                            continue;
                        }
                    }
                    item.dir = Some(dir.clone());
                    items.push(item);
                    let opts = Options {
                        plugin: Some(&name),
                        category: category.as_deref(),
                        plugins: false,
                    };
                    let named = named_parts(&entry);
                    if named.is_empty() {
                        let found = scan(&root, &dir, &opts);
                        items.extend(found.items);
                        notes.extend(found.notes);
                    }
                    for (kind, rel) in named {
                        let Some(p) = join(&dir, &rel) else {
                            notes.push(format!("left out: plugin {name}: {rel} climbs out"));
                            continue;
                        };
                        part(&root, &p, kind, &opts, &mut items, &mut notes);
                    }
                }
            }
        }
        Ok(Listing {
            source: source.id.clone(),
            kind: source.kind,
            format: FORMAT,
            commit,
            version,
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
        if let Some(r) = &item.remote {
            let url = match Where::of(&r.url, cx).map_err(|e| Error::new(FORMAT, e))? {
                Where::Git(u) => u,
                Where::Folder(p) => p.to_string_lossy().into_owned(),
            };
            let want = r.commit.as_deref().or(r.git_ref.as_deref());
            let co = tree::checkout(&url, want, cx).map_err(|e| Error::new(FORMAT, e))?;
            let at = r.path.as_deref().unwrap_or(".");
            let (path, hash) = tree::copy_item(&co.root, at, dest, &item.name)
                .map_err(|e| Error::new(FORMAT, e))?;
            return Ok(Fetched {
                path,
                hash,
                commit: Some(co.commit),
                version: item.version.clone(),
            });
        }
        let (root, commit, _held) = open(source, cx)?;
        let (path, hash) = tree::copy_item(&root, item.bytes_at(), dest, &item.name)
            .map_err(|e| Error::new(FORMAT, e))?;
        Ok(Fetched {
            path,
            hash,
            commit,
            version: item.version.clone(),
        })
    }
}

/// One named part of a plugin: a skill folder, a file, or a folder to scan.
fn part(
    root: &Path,
    rel: &str,
    kind: ItemKind,
    opts: &Options,
    items: &mut Vec<Item>,
    notes: &mut Vec<String>,
) {
    let at = root.join(tree::safe_rel(rel).unwrap_or_default());
    let plugin = opts.plugin.unwrap_or_default();
    if at.is_dir() && (kind != ItemKind::Skill || !at.join("SKILL.md").is_file()) {
        let found = scan(root, rel, opts);
        items.extend(found.items);
        notes.extend(found.notes);
        return;
    }
    if !at.exists() {
        notes.push(format!("left out: plugin {plugin}: nothing at {rel}"));
        return;
    }
    let meta = if kind == ItemKind::Skill {
        frontmatter(&at.join("SKILL.md"))
    } else if rel.ends_with(".md") {
        frontmatter(&at)
    } else {
        Meta::default()
    };
    let hash = match tree::hash(root, rel) {
        Ok(h) => h,
        Err(e) => {
            notes.push(format!("left out: {rel}: {e}"));
            return;
        }
    };
    let stem = Path::new(rel)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| rel.to_owned());
    let mut item = Item::new(rel, kind, meta.name.unwrap_or(stem));
    item.description = meta.description;
    item.hash = Some(hash);
    item.plugin = opts.plugin.map(str::to_owned);
    item.category = opts.category.map(str::to_owned);
    items.push(item);
}
