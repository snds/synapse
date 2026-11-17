//! The scan: finds the items in a folder by the shapes agent apps use. The git, folder and
//! marketplace adapters share it.
//!
//! | Shape | Kind | Item |
//! |---|---|---|
//! | a folder holding `SKILL.md` | `skill` | the folder (nothing inside it is listed apart) |
//! | a folder holding `.claude-plugin/plugin.json` | `plugin` | the folder; what's inside is listed too, tagged with the plugin |
//! | `agents/*.md` | `agent` | the file |
//! | `commands/**/*.md` | `command` | the file |
//! | `hooks/hooks.json` | `hook` | the file |
//! | `.mcp.json` | `mcp-server` | the file |
//! | `.cursor/rules/**/*.mdc`, `rules/**/*.md` | `rule` | the file |
//! | `harnesses/*.json` | `harness` | the file, named by its file (the harness's id) |
//!
//! `README.md` files, `.git` and `node_modules` are never items. An item that can't be hashed
//! (it holds a symlink, say) is left out and named in the notes.

use std::path::Path;

use serde_json::Value;
use sy_model::sources::ItemKind;

use crate::Item;

/// The most entries one scan walks; a larger tree is cut short with a note.
pub const MAX_ENTRIES: usize = 50_000;

/// What a scan found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    pub items: Vec<Item>,
    pub notes: Vec<String>,
}

/// How a scan runs.
#[derive(Debug, Clone, Default)]
pub struct Options<'a> {
    /// The plugin every item belongs to, by name (a marketplace's plugin folder).
    pub plugin: Option<&'a str>,
    /// The category every item gets.
    pub category: Option<&'a str>,
    /// List plugin folders as items. A marketplace lists its plugins itself, so it turns this off.
    pub plugins: bool,
}

/// Scans `root/under` (`under` is `.` for the whole tree). Item paths are relative to `root`.
pub fn scan(root: &Path, under: &str, opts: &Options) -> Scan {
    let mut s = Scan::default();
    let mut budget = MAX_ENTRIES;
    let start = if under == "." { "" } else { under };
    dir(root, start, opts.plugin, opts, &mut s, &mut budget);
    if budget == 0 {
        s.notes.push(format!(
            "cut short: the source has more than {MAX_ENTRIES} files and folders"
        ));
    }
    s
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}/{name}")
    }
}

fn dot(rel: &str) -> &str {
    if rel.is_empty() { "." } else { rel }
}

fn dir(
    root: &Path,
    rel: &str,
    plugin: Option<&str>,
    opts: &Options,
    s: &mut Scan,
    budget: &mut usize,
) {
    let here = root.join(rel);
    if here.join("SKILL.md").is_file() {
        let fm = frontmatter(&here.join("SKILL.md"));
        let fallback = here
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "skill".to_owned());
        push(
            root,
            dot(rel),
            ItemKind::Skill,
            fm,
            &fallback,
            plugin,
            opts,
            s,
        );
        return;
    }
    let mut plugin = plugin.map(str::to_owned);
    let manifest = here.join(".claude-plugin").join("plugin.json");
    if opts.plugins && manifest.is_file() {
        let m = std::fs::read(&manifest)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let name = m
            .as_ref()
            .and_then(|v| v.get("name"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| here.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "plugin".to_owned());
        let mut fm = Meta {
            name: Some(name.clone()),
            ..Meta::default()
        };
        if let Some(v) = &m {
            fm.description = text(v, "description");
            fm.version = text(v, "version");
        }
        push(
            root,
            dot(rel),
            ItemKind::Plugin,
            fm,
            &name,
            plugin.as_deref(),
            opts,
            s,
        );
        plugin = Some(name);
    }
    let Ok(entries) = std::fs::read_dir(&here) else {
        s.notes
            .push(format!("left out: {} can't be read", dot(rel)));
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let name = e.file_name().to_string_lossy().into_owned();
        if name == ".git" || name == "node_modules" {
            continue;
        }
        let path = join(rel, &name);
        let Ok(t) = e.file_type() else { continue };
        if t.is_symlink() {
            if kind_of_file(&path).is_some() {
                s.notes.push(format!("left out: {path} is a symlink"));
            }
            continue;
        }
        if t.is_dir() {
            dir(root, &path, plugin.as_deref(), opts, s, budget);
        } else if let Some(kind) = kind_of_file(&path) {
            let fm = if name.ends_with(".md") || name.ends_with(".mdc") {
                frontmatter(&e.path())
            } else if kind == ItemKind::Harness {
                let (title, version) = sy_index::items::harness_words(&e.path());
                Meta {
                    name: None,
                    description: title,
                    version,
                }
            } else {
                Meta::default()
            };
            let stem = name
                .trim_end_matches(".mdc")
                .trim_end_matches(".md")
                .trim_end_matches(".json")
                .to_owned();
            let fallback = if kind == ItemKind::Hook || kind == ItemKind::McpServer {
                plugin.clone().unwrap_or(stem)
            } else {
                stem
            };
            push(root, &path, kind, fm, &fallback, plugin.as_deref(), opts, s);
        }
    }
}

/// The kind of a file item, from where it sits.
fn kind_of_file(path: &str) -> Option<ItemKind> {
    let parts: Vec<&str> = path.split('/').collect();
    let name = *parts.last()?;
    let parent = parts.len().checked_sub(2).map(|i| parts[i]);
    let under = |dir: &str| parts[..parts.len() - 1].contains(&dir);
    if name.eq_ignore_ascii_case("README.md") {
        return None;
    }
    if name == ".mcp.json" {
        return Some(ItemKind::McpServer);
    }
    if name == "hooks.json" && parent == Some("hooks") {
        return Some(ItemKind::Hook);
    }
    if name.ends_with(".md") && parent == Some("agents") {
        return Some(ItemKind::Agent);
    }
    if name.ends_with(".md") && under("commands") {
        return Some(ItemKind::Command);
    }
    if name.ends_with(".mdc") && path.contains(".cursor/rules/") {
        return Some(ItemKind::Rule);
    }
    if name.ends_with(".md") && under("rules") {
        return Some(ItemKind::Rule);
    }
    if name.ends_with(".json") && name.len() > ".json".len() && parent == Some("harnesses") {
        return Some(ItemKind::Harness);
    }
    None
}

/// What an item says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub name: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// A Markdown file's `name` and `description`, read the way the index reads frontmatter.
pub fn frontmatter(path: &Path) -> Meta {
    let Ok(t) = sy_model::text::read_to_string_capped(path) else {
        return Meta::default();
    };
    match sy_index::parse::frontmatter_of(&t) {
        sy_index::parse::Frontmatter::Ok(v) => Meta {
            name: text(&v, "name"),
            description: text(&v, "description"),
            version: text(&v, "version"),
        },
        _ => Meta::default(),
    }
}

#[allow(clippy::too_many_arguments)]
fn push(
    root: &Path,
    path: &str,
    kind: ItemKind,
    meta: Meta,
    fallback: &str,
    plugin: Option<&str>,
    opts: &Options,
    s: &mut Scan,
) {
    let hash = match crate::tree::hash(root, path) {
        Ok(h) => h,
        Err(e) => {
            s.notes.push(format!("left out: {path}: {e}"));
            return;
        }
    };
    let mut item = Item::new(path, kind, meta.name.unwrap_or_else(|| fallback.to_owned()));
    item.description = meta.description;
    item.version = meta.version;
    item.hash = Some(hash);
    item.plugin = plugin.map(str::to_owned);
    item.category = opts.category.map(str::to_owned);
    s.items.push(item);
}
