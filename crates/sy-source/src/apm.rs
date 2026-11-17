//! The package-manifest adapter: APM's `apm.yml`, with `apm.lock.yaml` beside it when there is one.
//! A `package-manifest` source's location is the manifest, or the folder that holds it.
//!
//! - **Each APM dependency is an item** keyed as the manifest writes it, without its ref:
//!   `owner/repo`, or `owner/repo/path/inside` for one file or folder of a repository; a host other
//!   than GitHub goes first (`gitlab.com/owner/repo`). A whole package is a `plugin`; a single
//!   `.prompt.md` is a `command`, `.instructions.md` a `rule`, `.agent.md` or `.chatmode.md` an
//!   `agent`, and a folder under `skills/` a `skill`.
//! - **The lock pins them.** A dependency the lock lists gets its resolved commit and ref. The
//!   lock's `lockfile_version` must be 1; any other is this adapter's error (plan 18 T8).
//! - **An installed copy** under `apm_modules/` gives the item its hash, and a fetch copies it.
//!   Without one, a fetch checks out the dependency's repository at its pinned commit.
//! - **Each MCP dependency** is an item at `mcp/<name>`. It has no bytes here: the MCP registry
//!   adapter fetches servers.

use std::path::{Path, PathBuf};

use serde_json::Value;
use sy_model::sources::{ItemKind, Source};

use crate::tree::{self, Where, local_path, normalise};
use crate::{Connector, Context, Error, Fetched, Item, Listing, Remote};

pub struct Apm;

const FORMAT: &str = "apm";

/// The manifest's name.
pub const FILE: &str = "apm.yml";

/// The lock's names, in the order they are looked for.
pub const LOCKS: [&str; 2] = ["apm.lock.yaml", "apm.lock"];

/// Where APM installs dependencies, beside the manifest.
pub const MODULES: &str = "apm_modules";

/// One APM dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dep {
    /// The item's key: `[host/]owner/repo[/path]`.
    pub key: String,
    pub host: String,
    /// `owner/repo`.
    pub repo: String,
    /// The file or folder inside the repository, for a dependency on part of one.
    pub sub: Option<String>,
    pub git_ref: Option<String>,
}

/// Reads one dependency as the manifest writes it.
pub fn dep(spec: &Value) -> Result<Dep, String> {
    let (text, path, git_ref) = match spec {
        Value::String(s) => (s.clone(), None, None),
        Value::Object(o) => {
            let s = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
            let t = s("git")
                .or_else(|| s("url"))
                .or_else(|| s("repo"))
                .ok_or("a dependency with no git, url or repo")?;
            (t, s("path"), s("ref"))
        }
        other => return Err(format!("a dependency that isn't text: {other}")),
    };
    let t = text.trim();
    if t.starts_with('-') || t.starts_with("http://") || t.starts_with("git@") {
        return Err(format!("{t}: not an address this connector reads"));
    }
    let t = t.strip_prefix("https://").unwrap_or(t);
    // An alias (`owner/repo#ref@name`) only names the install; it isn't part of the address.
    let t = match t.rsplit_once('@') {
        Some((a, alias)) if !alias.contains('/') => a,
        _ => t,
    };
    let (t, hash_ref) = match t.split_once('#') {
        Some((a, r)) => (a, Some(r.to_owned())),
        None => (t, None),
    };
    let mut parts: Vec<&str> = t.split('/').filter(|p| !p.is_empty()).collect();
    let host = if parts.first().is_some_and(|p| p.contains('.')) {
        parts.remove(0).to_owned()
    } else {
        "github.com".to_owned()
    };
    if parts.len() < 2 {
        return Err(format!("{text}: not owner/repo"));
    }
    let repo = format!("{}/{}", parts[0], parts[1].trim_end_matches(".git"));
    let rest = parts[2..].join("/");
    let sub = match path.or((!rest.is_empty()).then_some(rest)) {
        Some(p) => Some(normalise(&p).ok_or_else(|| format!("{text}: its path climbs out"))?),
        None => None,
    }
    .filter(|p| p != ".");
    let mut key = if host == "github.com" {
        repo.clone()
    } else {
        format!("{host}/{repo}")
    };
    if let Some(s) = &sub {
        key = format!("{key}/{s}");
    }
    Ok(Dep {
        key,
        host,
        repo,
        sub,
        git_ref: git_ref.or(hash_ref),
    })
}

/// The kind a dependency names.
fn kind_of(d: &Dep, copy: Option<&Path>) -> ItemKind {
    let Some(sub) = &d.sub else {
        return ItemKind::Plugin;
    };
    if sub.ends_with(".prompt.md") {
        ItemKind::Command
    } else if sub.ends_with(".instructions.md") {
        ItemKind::Rule
    } else if sub.ends_with(".agent.md") || sub.ends_with(".chatmode.md") {
        ItemKind::Agent
    } else if copy.is_some_and(|c| c.join("SKILL.md").is_file())
        || sub.split('/').any(|p| p == "skills")
    {
        ItemKind::Skill
    } else {
        ItemKind::Plugin
    }
}

/// One pinned dependency in the lock.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pin {
    pub repo: String,
    pub sub: Option<String>,
    pub commit: Option<String>,
    pub git_ref: Option<String>,
    pub version: Option<String>,
}

/// Reads `apm.lock.yaml`. A `lockfile_version` other than 1 is this adapter's error.
pub fn parse_lock(text: &str) -> Result<Vec<Pin>, String> {
    let v: Value = serde_saphyr::from_str(text).map_err(|e| format!("the lock isn't YAML: {e}"))?;
    match v.get("lockfile_version") {
        None => {}
        Some(Value::String(s)) if s == "1" => {}
        Some(Value::Number(n)) if n.as_u64() == Some(1) => {}
        Some(other) => {
            return Err(format!(
                "lockfile_version {other} isn't one this connector reads (1)"
            ));
        }
    }
    let deps = v
        .get("dependencies")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(deps
        .iter()
        .filter_map(|d| {
            let s = |k: &str| d.get(k).and_then(Value::as_str).map(str::to_owned);
            let url = s("repo_url")?;
            let url = url.strip_prefix("https://").unwrap_or(&url);
            let parts: Vec<&str> = url.split('/').collect();
            let parts = if parts.first().is_some_and(|p| p.contains('.')) {
                &parts[1..]
            } else {
                &parts[..]
            };
            (parts.len() >= 2).then(|| Pin {
                repo: format!("{}/{}", parts[0], parts[1].trim_end_matches(".git")),
                sub: s("virtual_path").and_then(|p| normalise(&p)),
                commit: s("resolved_commit"),
                git_ref: s("resolved_ref"),
                version: s("version"),
            })
        })
        .collect())
}

/// The manifest file and its folder.
fn manifest(source: &Source, cx: &Context) -> Result<(PathBuf, PathBuf), Error> {
    let at = local_path(&source.location, cx);
    let file = if at.is_dir() { at.join(FILE) } else { at };
    if !file.is_file() {
        return Err(Error::new(
            FORMAT,
            format!("no manifest at {}", file.display()),
        ));
    }
    let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    Ok((file, dir))
}

fn list_of(v: &Value, key: &str) -> Vec<Value> {
    v.get("dependencies")
        .and_then(|d| d.get(key))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

impl Connector for Apm {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error> {
        let (file, dir) = manifest(source, cx)?;
        let text = sy_model::text::read_to_string_capped(&file)
            .map_err(|e| Error::new(FORMAT, format!("{FILE}: {e}")))?;
        let v: Value = serde_saphyr::from_str(&text)
            .map_err(|e| Error::new(FORMAT, format!("{FILE} isn't YAML: {e}")))?;
        if !v.is_object() {
            return Err(Error::new(FORMAT, format!("{FILE} isn't a map")));
        }
        let pins = match LOCKS.iter().map(|l| dir.join(l)).find(|p| p.is_file()) {
            Some(lock) => {
                let t = sy_model::text::read_to_string_capped(&lock)
                    .map_err(|e| Error::new(FORMAT, format!("{}: {e}", lock.display())))?;
                parse_lock(&t).map_err(|e| Error::new(FORMAT, e))?
            }
            None => Vec::new(),
        };
        let mut items = Vec::new();
        let mut notes = Vec::new();
        for spec in list_of(&v, "apm") {
            let d = match dep(&spec) {
                Ok(d) => d,
                Err(e) => {
                    notes.push(format!("left out: {e}"));
                    continue;
                }
            };
            let rel = match &d.sub {
                Some(s) => format!("{MODULES}/{}/{s}", d.repo),
                None => format!("{MODULES}/{}", d.repo),
            };
            let copy = tree::safe_rel(&rel)
                .map(|r| dir.join(r))
                .filter(|p| p.exists());
            let name = d
                .sub
                .as_deref()
                .and_then(|s| s.rsplit('/').next())
                .unwrap_or_else(|| d.repo.rsplit('/').next().unwrap_or(&d.repo))
                .to_owned();
            let mut item = Item::new(&d.key, kind_of(&d, copy.as_deref()), name);
            if copy.is_some() {
                match tree::hash(&dir, &rel) {
                    Ok(h) => {
                        item.hash = Some(h);
                        item.dir = Some(rel);
                    }
                    Err(e) => notes.push(format!("{}: its installed copy isn't read: {e}", d.key)),
                }
            }
            let pin = pins
                .iter()
                .find(|p| p.repo == d.repo && p.sub == d.sub)
                .cloned()
                .unwrap_or_default();
            item.version = pin.version;
            item.remote = Some(Remote {
                url: format!("https://{}/{}.git", d.host, d.repo),
                path: d.sub.clone(),
                git_ref: pin.git_ref.or(d.git_ref),
                commit: pin.commit,
                tree: None,
            });
            items.push(item);
        }
        for spec in list_of(&v, "mcp") {
            let name = match &spec {
                Value::String(s) => Some(s.clone()),
                Value::Object(o) => o.get("name").and_then(Value::as_str).map(str::to_owned),
                _ => None,
            };
            match name.filter(|n| !n.is_empty() && !n.starts_with(['/', '~', '.'])) {
                Some(n) => items.push(Item::new(format!("mcp/{n}"), ItemKind::McpServer, n)),
                None => notes.push(format!("left out: an MCP dependency with no name ({spec})")),
            }
        }
        Ok(Listing {
            source: source.id.clone(),
            kind: source.kind,
            format: FORMAT,
            commit: None,
            version: v.get("version").and_then(Value::as_str).map(str::to_owned),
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
        if item.kind == ItemKind::McpServer {
            return Err(Error::new(
                FORMAT,
                format!(
                    "{} is an MCP server; connect the MCP registry to fetch it",
                    item.path
                ),
            ));
        }
        if item.hash.is_some() {
            let (_, dir) = manifest(source, cx)?;
            let (path, hash) = tree::copy_item(&dir, item.bytes_at(), dest, &item.name)
                .map_err(|e| Error::new(FORMAT, e))?;
            return Ok(Fetched {
                path,
                hash,
                commit: item.remote.as_ref().and_then(|r| r.commit.clone()),
                version: item.version.clone(),
            });
        }
        let r = item
            .remote
            .as_ref()
            .ok_or_else(|| Error::new(FORMAT, format!("{} has nothing to fetch", item.path)))?;
        let url = match Where::of(&r.url, cx).map_err(|e| Error::new(FORMAT, e))? {
            Where::Git(u) => u,
            Where::Folder(p) => p.to_string_lossy().into_owned(),
        };
        let want = r.commit.as_deref().or(r.git_ref.as_deref());
        let co = tree::checkout(&url, want, cx).map_err(|e| Error::new(FORMAT, e))?;
        let (path, hash) =
            tree::copy_item(&co.root, r.path.as_deref().unwrap_or("."), dest, &item.name)
                .map_err(|e| Error::new(FORMAT, e))?;
        Ok(Fetched {
            path,
            hash,
            commit: Some(co.commit),
            version: item.version.clone(),
        })
    }
}
