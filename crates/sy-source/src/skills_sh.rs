//! The skills.sh adapter: a `skill-index` source is a skills.sh lock file, the record the
//! `skills` command keeps of what it installed and where from. Its location is the lock file, or
//! the folder that holds it (`skills-lock.json` in a project, `.skill-lock.json` in `~/.agents`).
//!
//! - **The lock's versions 1 to 3 are read.** Each skill names its repository (`source`, with
//!   `sourceType` and `sourceUrl`), its folder there (`skillPath`), and git's hash of that folder
//!   (`skillFolderHash`). Any other version is this adapter's error: a format change fails here,
//!   not elsewhere (plan 18 T8).
//! - **Each skill is an item at `skills/<name>`.** When its installed copy is beside the lock
//!   (`skills/<name>` or `.agents/skills/<name>`), the item has that copy's hash and a fetch copies
//!   it. Otherwise the item has no hash, and a fetch checks out its repository.

use std::path::{Path, PathBuf};

use serde_json::Value;
use sy_model::sources::{ItemKind, Source};

use crate::tree::{self, Where, local_path, normalise};
use crate::{Connector, Context, Error, Fetched, Item, Listing, Remote};

pub struct SkillsSh;

const FORMAT: &str = "skills-sh";

/// The lock file names, in the order they are looked for in a folder.
pub const FILES: [&str; 2] = ["skills-lock.json", ".skill-lock.json"];

/// The lock versions this adapter reads.
pub const VERSIONS: std::ops::RangeInclusive<u64> = 1..=3;

/// One skill in the lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub remote: Option<Remote>,
}

/// Reads a lock: each skill with where its repository is. Skills it can't place are named in the
/// notes; an unreadable file or an unknown version is this adapter's error.
pub fn parse(bytes: &[u8]) -> Result<(u64, Vec<Entry>, Vec<String>), String> {
    let v: Value =
        serde_json::from_slice(bytes).map_err(|e| format!("the lock isn't JSON: {e}"))?;
    let version = v
        .get("version")
        .and_then(Value::as_u64)
        .ok_or("the lock has no version")?;
    if !VERSIONS.contains(&version) {
        return Err(format!(
            "lock version {version} isn't one this connector reads ({}–{})",
            VERSIONS.start(),
            VERSIONS.end()
        ));
    }
    let skills = v
        .get("skills")
        .and_then(Value::as_object)
        .ok_or("the lock has no skills map")?;
    let mut out = Vec::new();
    let mut notes = Vec::new();
    for (name, rec) in skills {
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
            notes.push(format!("left out: skill {name}: not a plain name"));
            continue;
        }
        let s = |k: &str| rec.get(k).and_then(Value::as_str).map(str::to_owned);
        let url = s("sourceUrl").or_else(|| match (s("sourceType").as_deref(), s("source")) {
            (Some("github") | None, Some(src)) if tree::is_owner_repo(&src) => {
                Some(format!("https://github.com/{src}.git"))
            }
            (_, src) => src,
        });
        let path = s("skillPath").and_then(|p| {
            let dir = Path::new(&p)
                .parent()
                .map(|d| d.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            normalise(&dir).filter(|d| d != ".")
        });
        let remote = url
            .filter(|u| !u.starts_with('-') && !u.starts_with("http://"))
            .map(|url| Remote {
                url,
                path,
                git_ref: s("ref"),
                commit: None,
                tree: s("skillFolderHash").or_else(|| s("computedHash")),
            });
        out.push(Entry {
            name: name.clone(),
            remote,
        });
    }
    Ok((version, out, notes))
}

/// The lock file, and the folder it is in.
fn lock_file(source: &Source, cx: &Context) -> Result<(PathBuf, PathBuf), Error> {
    let at = local_path(&source.location, cx);
    let file = if at.is_dir() {
        FILES
            .iter()
            .map(|f| at.join(f))
            .find(|p| p.is_file())
            .ok_or_else(|| {
                Error::new(
                    FORMAT,
                    format!("{} holds no {}", at.display(), FILES.join(" or ")),
                )
            })?
    } else {
        at
    };
    let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    Ok((file, dir))
}

/// The skill's installed copy beside the lock, if there is one.
fn installed(dir: &Path, name: &str) -> Option<(PathBuf, String)> {
    ["skills", ".agents/skills"]
        .iter()
        .map(|base| (dir.to_path_buf(), format!("{base}/{name}")))
        .find(|(d, rel)| d.join(rel).is_dir())
}

impl Connector for SkillsSh {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error> {
        let (file, dir) = lock_file(source, cx)?;
        let bytes = sy_model::text::read_capped(&file)
            .map_err(|e| Error::new(FORMAT, format!("{}: {e}", file.display())))?;
        let (version, entries, mut notes) = parse(&bytes).map_err(|e| Error::new(FORMAT, e))?;
        let mut items = Vec::new();
        for e in entries {
            let mut item = Item::new(format!("skills/{}", e.name), ItemKind::Skill, &e.name);
            if let Some((d, rel)) = installed(&dir, &e.name) {
                match tree::hash(&d, &rel) {
                    Ok(h) => {
                        item.hash = Some(h);
                        item.dir = (rel != item.path).then_some(rel);
                        let m = crate::scan::frontmatter(&d.join(item.bytes_at()).join("SKILL.md"));
                        item.description = m.description;
                    }
                    Err(err) => notes.push(format!("skill {}: its copy isn't read: {err}", e.name)),
                }
            }
            if item.hash.is_none() && e.remote.is_none() {
                notes.push(format!(
                    "left out: skill {}: no copy beside the lock and no repository",
                    e.name
                ));
                continue;
            }
            item.remote = e.remote;
            items.push(item);
        }
        Ok(Listing {
            source: source.id.clone(),
            kind: source.kind,
            format: FORMAT,
            commit: None,
            version: Some(version.to_string()),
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
        if item.hash.is_some() {
            let (_, dir) = lock_file(source, cx)?;
            let (path, hash) = tree::copy_item(&dir, item.bytes_at(), dest, &item.name)
                .map_err(|e| Error::new(FORMAT, e))?;
            return Ok(Fetched {
                path,
                hash,
                commit: None,
                version: None,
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
        let co =
            tree::checkout(&url, r.git_ref.as_deref(), cx).map_err(|e| Error::new(FORMAT, e))?;
        let (path, hash) =
            tree::copy_item(&co.root, r.path.as_deref().unwrap_or("."), dest, &item.name)
                .map_err(|e| Error::new(FORMAT, e))?;
        Ok(Fetched {
            path,
            hash,
            commit: Some(co.commit),
            version: None,
        })
    }
}
