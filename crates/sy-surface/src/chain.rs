//! What an agent app loads in a folder, in the order it loads it (pi-desktop teardown, "What the
//! agent loads" chain). It answers "why didn't the agent follow my rule?" without opening files:
//! a file it never reads, a file another one replaces, or a file cut off at the app's size limit.
//!
//! - **The order:** the app's own (user-level) rules files first, then each folder from the
//!   workspace root down to the chosen folder, in the catalog's order within a folder.
//! - **Replaced files:** `NAME.override.md` beside `NAME.md` is read instead of it (Codex's rule),
//!   so the plain file is listed as replaced and costs nothing.
//! - **Imports:** a `CLAUDE.md` line that is only `@path` pulls that file in (Claude Code's
//!   rule). Each import is listed under its file. A file already in the chain is counted once.
//! - **Budgets:** a read with `limit_bytes` in the catalog loads at most that much; the rest is
//!   cut, and the entry says how much loaded of how much. With `limit_shared` the limit covers
//!   all of those files together, root first, so the deepest folders are the ones cut (Codex's
//!   `project_doc_max_bytes`).
//!
//! Like the rest of this crate it only reads: sizes, and a rules file's text to find its imports.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::{Catalog, Env, Read, here};

/// A file a rules file imports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct RulesImport {
    /// As written after the `@`.
    pub path: String,
    /// None when it isn't there.
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
    /// Already counted earlier in the chain, so it adds nothing here.
    pub counted: bool,
}

/// One rules file in the chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LoadedFile {
    /// `user` for the app's own files, `folder` for the workspace's.
    pub level: String,
    /// The folder it sits in, from the workspace root (`.` for the root). Empty for `user`.
    pub folder: String,
    /// The catalog's path for a user file; the path from the root for a folder file.
    pub path: String,
    #[ts(type = "number")]
    pub bytes: u64,
    /// The app's size limit for this file, when the catalog knows one.
    #[ts(type = "number | null")]
    pub limit_bytes: Option<u64>,
    /// What the app reads of it: all of it, up to its limit, or nothing when replaced or counted.
    #[ts(type = "number")]
    pub loaded_bytes: u64,
    /// Over its limit, so the end is never read.
    pub cut: bool,
    /// The limit is shared with the app's other files of this kind in the chain.
    pub limit_shared: bool,
    /// The file read instead of this one.
    pub replaced_by: Option<String>,
    /// Already counted earlier in the chain (an import of an earlier file).
    pub counted: bool,
    pub imports: Vec<RulesImport>,
}

/// The whole chain for one app and one folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LoadChain {
    pub surface: String,
    pub label: String,
    /// The folder asked about, from the workspace root.
    pub folder: String,
    pub files: Vec<LoadedFile>,
    /// Everything the app reads, imports included, each file once.
    #[ts(type = "number")]
    pub loaded_bytes: u64,
    /// How many files are cut off at their limit.
    pub cut: usize,
}

/// A rules file the app reads: markdown, a file (not a folder or a settings screen).
fn is_rules_file(r: &Read) -> bool {
    r.accepts.iter().any(|a| a == "rules")
        && r.format == "markdown"
        && !r.path.ends_with('/')
        && !r.path.contains('→')
        && here(&r.os)
}

/// The folder asked about, as plain parts under the root. `..`, a root or a drive is refused.
fn parts(folder: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for c in Path::new(folder).components() {
        match c {
            Component::Normal(p) => out.push(p.to_string_lossy().into_owned()),
            Component::CurDir => {}
            _ => return Err(format!("{folder} isn't a folder inside the workspace")),
        }
    }
    Ok(out)
}

fn size(p: &Path) -> Option<u64> {
    std::fs::metadata(p)
        .ok()
        .filter(std::fs::Metadata::is_file)
        .map(|m| m.len())
}

/// `NAME.md` → `NAME.override.md`.
fn override_of(name: &str) -> Option<String> {
    name.strip_suffix(".md")
        .filter(|s| !s.ends_with(".override"))
        .map(|s| format!("{s}.override.md"))
}

/// The `@path` lines of a `CLAUDE.md`, resolved beside it (or under home for `~/`).
fn imports_of(file: &Path, env: &Env) -> Vec<(String, PathBuf)> {
    if file.file_name().and_then(|n| n.to_str()) != Some("CLAUDE.md") {
        return Vec::new();
    }
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let dir = file.parent().unwrap_or(Path::new(""));
    let mut fence = false;
    text.lines()
        .filter_map(|line| {
            let t = line.trim();
            if t.starts_with("```") {
                fence = !fence;
                return None;
            }
            let p = t
                .strip_prefix('@')
                .filter(|p| !fence && !p.is_empty() && !p.contains(char::is_whitespace))?;
            let at = if p.starts_with('~') {
                env.expand(p)
            } else {
                dir.join(p)
            };
            Some((p.to_owned(), at))
        })
        .collect()
}

fn key(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// One existing file's entry, with its imports, counting each file once across the chain.
fn entry(
    read: &Read,
    at: &Path,
    level: &str,
    folder: &str,
    path: String,
    env: &Env,
    seen: &mut HashSet<PathBuf>,
) -> Option<LoadedFile> {
    let bytes = size(at)?;
    let counted = !seen.insert(key(at));
    let limit = read.limit_bytes;
    let loaded = if counted {
        0
    } else {
        limit.map_or(bytes, |l| bytes.min(l))
    };
    let imports = if counted {
        Vec::new()
    } else {
        imports_of(at, env)
            .into_iter()
            .map(|(path, p)| {
                let bytes = size(&p);
                let counted = bytes.is_some() && !seen.insert(key(&p));
                RulesImport {
                    path,
                    bytes,
                    counted,
                }
            })
            .collect()
    };
    Some(LoadedFile {
        level: level.to_owned(),
        folder: folder.to_owned(),
        path,
        bytes,
        limit_bytes: limit,
        loaded_bytes: loaded,
        cut: !counted && limit.is_some_and(|l| bytes > l),
        limit_shared: read.limit_shared,
        replaced_by: None,
        counted,
        imports,
    })
}

/// Marks each `NAME.md` that has a `NAME.override.md` beside it in the same group.
fn apply_overrides(group: &mut [LoadedFile]) {
    let names: HashSet<String> = group.iter().map(|l| l.path.clone()).collect();
    for l in group.iter_mut() {
        let (dir, name) = match l.path.rsplit_once('/') {
            Some((d, n)) => (format!("{d}/"), n.to_owned()),
            None => (String::new(), l.path.clone()),
        };
        if let Some(o) = override_of(&name).map(|o| format!("{dir}{o}"))
            && names.contains(&o)
        {
            l.replaced_by = Some(o);
            l.loaded_bytes = 0;
            l.cut = false;
            l.imports.clear();
        }
    }
}

/// What `surface` loads when it starts in `folder` (a path from `root`).
pub fn chain(
    catalog: &Catalog,
    env: &Env,
    surface: &str,
    root: &Path,
    folder: &str,
) -> Result<LoadChain, String> {
    let s = catalog
        .surfaces
        .iter()
        .find(|s| s.id == surface)
        .ok_or_else(|| format!("No agent app called {surface}"))?;
    let parts = parts(folder)?;
    let reads: Vec<&Read> = s.reads.iter().filter(|r| is_rules_file(r)).collect();
    let mut seen = HashSet::new();
    let mut files = Vec::new();

    let mut user: Vec<LoadedFile> = reads
        .iter()
        .filter(|r| r.level == "user")
        .filter_map(|r| {
            entry(
                r,
                &env.expand(&r.path),
                "user",
                "",
                r.path.clone(),
                env,
                &mut seen,
            )
        })
        .collect();
    apply_overrides(&mut user);
    files.extend(user);

    let mut dir = root.to_path_buf();
    for depth in 0..=parts.len() {
        if depth > 0 {
            dir.push(&parts[depth - 1]);
        }
        let rel = if depth == 0 {
            ".".to_owned()
        } else {
            parts[..depth].join("/")
        };
        let mut group: Vec<LoadedFile> = reads
            .iter()
            .filter(|r| r.level == "project")
            .filter_map(|r| {
                let shown = if depth == 0 {
                    r.path.clone()
                } else {
                    format!("{rel}/{}", r.path)
                };
                entry(r, &dir.join(&r.path), "folder", &rel, shown, env, &mut seen)
            })
            .collect();
        apply_overrides(&mut group);
        files.extend(group);
    }

    // A shared limit is spent root first, on what each file would otherwise load.
    let mut left: Option<u64> = None;
    for f in files
        .iter_mut()
        .filter(|f| f.limit_shared && f.loaded_bytes > 0)
    {
        let room = *left.get_or_insert(f.limit_bytes.unwrap_or(u64::MAX));
        let take = f.bytes.min(room);
        f.loaded_bytes = take;
        f.cut = f.bytes > room;
        left = Some(room - take);
    }

    let loaded_bytes = files
        .iter()
        .map(|f| {
            f.loaded_bytes
                + f.imports
                    .iter()
                    .filter(|i| !i.counted)
                    .filter_map(|i| i.bytes)
                    .sum::<u64>()
        })
        .sum();
    let cut = files.iter().filter(|f| f.cut).count();
    Ok(LoadChain {
        surface: s.id.clone(),
        label: s.label.clone(),
        folder: if parts.is_empty() {
            ".".to_owned()
        } else {
            parts.join("/")
        },
        files,
        loaded_bytes,
        cut,
    })
}
