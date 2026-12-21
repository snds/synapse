//! Exporting `sources.lock` into the files other tools already read (skill sources design,
//! 2026-12-21). Only Synapse reads `sources.lock`, so these keep a person's sources working in the
//! skills CLI, Claude Code, and APM, with Synapse or without it:
//!
//! | Format | File | Lists |
//! |---|---|---|
//! | [`Format::SkillsLock`] | `skills-lock.json` | each skill, in the skills CLI's project lock (version 2) |
//! | [`Format::Marketplace`] | `.claude-plugin/marketplace.json` | each plugin, as a Claude Code marketplace entry pinned to its commit |
//! | [`Format::Apm`] | `apm.yml` | each item, as an APM dependency pinned to its commit |
//!
//! - **One proposal.** An export writes nothing until a person applies it, like every other change
//!   to the workspace. It runs on demand, and always as part of a disconnect, so the items keep a
//!   record outside Synapse.
//! - **Additive.** A file that already exists keeps everything in it. An item it already lists
//!   is left as it is, even when its pin differs: the file's owner decides that. A file is only
//!   created when it has something to list.
//! - **Only active items.** Parked, archived and deleted items are left out, since each tool would
//!   load them again. Detached items stay in: their origin is what lets another tool update them.
//! - **Origin** comes from the copy itself ([`sy_model::sources::origin::read`]) or, for an item of
//!   a git repository source, from the source and its path. An item with neither is left out and
//!   named in [`Report::left_out`] ("origin unknown").
//! - **The skills CLI's hash** (`computedHash`) is over the pinned upstream bytes, recovered from
//!   the copy by taking the origin fields back off ([`LockEntry::pinned_files`]), with the CLI's
//!   own algorithm ([`skills_cli_hash`]). A linked item, or a copy changed since it was adopted,
//!   gets an empty hash, which the CLI itself writes when it can't vouch for the bytes.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sy_model::sources::origin::{self, Origin};
use sy_model::sources::{ItemKind, LockEntry, Mode, Source, SourceKind, SourcesLock};
use sy_write::{Change, Proposal};

/// The skills CLI's project lock.
pub const SKILLS_LOCK: &str = "skills-lock.json";
/// The project lock version the skills CLI writes.
pub const SKILLS_LOCK_VERSION: u64 = 2;
/// Claude Code's marketplace list.
pub const MARKETPLACE: &str = crate::marketplace::FILE;
/// APM's manifest.
pub const APM: &str = crate::apm::FILE;

/// One export target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Format {
    SkillsLock,
    Marketplace,
    Apm,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::SkillsLock, Format::Marketplace, Format::Apm];

    pub fn parse(s: &str) -> Option<Format> {
        match s {
            "skills-lock" | SKILLS_LOCK => Some(Format::SkillsLock),
            "marketplace" | MARKETPLACE => Some(Format::Marketplace),
            "apm" | APM => Some(Format::Apm),
            _ => None,
        }
    }

    pub fn file(self) -> &'static str {
        match self {
            Format::SkillsLock => SKILLS_LOCK,
            Format::Marketplace => MARKETPLACE,
            Format::Apm => APM,
        }
    }

    /// The kinds this format lists.
    fn lists(self, kind: ItemKind) -> bool {
        match self {
            Format::SkillsLock => kind == ItemKind::Skill,
            Format::Marketplace => kind == ItemKind::Plugin,
            // APM installs whole packages and single primitives; MCP servers are its own list,
            // keyed by registry name, which a lock entry doesn't keep.
            Format::Apm => kind != ItemKind::McpServer,
        }
    }
}

/// One item an export left out, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Left {
    pub item: String,
    pub file: &'static str,
    pub why: String,
}

/// What an export would write.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    /// Each file it writes, with the items it adds there.
    pub added: Vec<(&'static str, Vec<String>)>,
    pub left_out: Vec<Left>,
}

/// An export, ready to propose.
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    /// None when every file already lists everything.
    pub proposal: Option<Proposal>,
    pub report: Report,
}

/// The proposal that writes `formats` from the lock.
pub fn export(root: &Path, lock: &SourcesLock, formats: &[Format]) -> Result<Plan, String> {
    let (changes, report) = changes(root, lock, &[], formats)?;
    let proposal = (!changes.is_empty()).then(|| {
        let files: Vec<&str> = report.added.iter().map(|(f, _)| *f).collect();
        Proposal {
            title: format!("Export sources to {}", files.join(", ")),
            why: "Lists adopted items, pinned to their commits, in the files other tools read, so they keep working with Synapse or without it.".to_owned(),
            changes,
        }
    });
    Ok(Plan { proposal, report })
}

/// The file changes an export makes, for a caller that adds them to its own proposal (a
/// disconnect). `gone` are sources no longer in `lock` whose items are still exported, so their
/// origin can still be read from them.
pub fn changes(
    root: &Path,
    lock: &SourcesLock,
    gone: &[Source],
    formats: &[Format],
) -> Result<(Vec<Change>, Report), String> {
    let mut report = Report::default();
    let mut out = Vec::new();
    for &f in formats {
        let mut items = Vec::new();
        for e in lock
            .entries
            .iter()
            .filter(|e| e.active() && f.lists(e.kind))
        {
            let source = lock
                .source(&e.item.source)
                .or_else(|| gone.iter().find(|s| s.id == e.item.source));
            match origin_of(root, source, e) {
                Some(o) => items.push(Item::new(root, e, o, source)),
                None => report.left_out.push(Left {
                    item: e.item.path.clone(),
                    file: f.file(),
                    why: "origin unknown".to_owned(),
                }),
            }
        }
        let path = root.join(f.file());
        let before = match std::fs::symlink_metadata(&path) {
            Ok(_) => Some(
                sy_model::text::read_to_string_capped(&path)
                    .map_err(|e| format!("{}: {e}", f.file()))?,
            ),
            Err(_) => None,
        };
        if items.is_empty() && before.is_none() {
            continue;
        }
        let name = workspace_name(root);
        let (after, added, left) = match f {
            Format::SkillsLock => skills_lock(before.as_deref(), &items),
            Format::Marketplace => marketplace(before.as_deref(), &items, &name),
            Format::Apm => apm(before.as_deref(), &items, &name),
        };
        report
            .left_out
            .extend(left.into_iter().map(|(item, why)| Left {
                item,
                file: f.file(),
                why,
            }));
        if let Some(after) = after
            && Some(after.as_str()) != before.as_deref()
        {
            out.push(Change::new(
                f.file(),
                before.unwrap_or_default().into_bytes(),
                after.into_bytes(),
            ));
            report.added.push((f.file(), added));
        }
    }
    Ok((out, report))
}

/// An item's origin: what its copy names, else its git repository source and its path there.
pub fn origin_of(root: &Path, source: Option<&Source>, e: &LockEntry) -> Option<Origin> {
    if e.mode == Mode::Copy
        && let Some(p) = &e.path
        && let Ok(files) = origin::files_at(&root.join(p))
        && let Some(mut o) = origin::read(&files)
    {
        if o.commit.is_none() {
            o.commit = e.commit.clone();
        }
        return Some(o);
    }
    let s = source.filter(|s| s.kind == SourceKind::GitRepo)?;
    Origin::new(&s.location, &e.item.path, e.commit.as_deref(), &e.licence)
}

/// One item to export.
struct Item {
    key: String,
    name: String,
    /// `owner/repo` when the repository is on GitHub.
    github: Option<String>,
    url: String,
    path: Option<String>,
    commit: Option<String>,
    git_ref: Option<String>,
    /// The skills CLI's hash of its pinned bytes, when they can be read.
    skill_hash: Option<String>,
}

impl Item {
    fn new(root: &Path, e: &LockEntry, o: Origin, source: Option<&Source>) -> Item {
        let url = o.repository.clone().unwrap_or_default();
        let skill_hash = (e.kind == ItemKind::Skill)
            .then(|| e.pinned_files(root).ok().flatten())
            .flatten()
            .map(|f| skills_cli_hash(&f));
        Item {
            key: e.item.path.clone(),
            name: sy_write::lifecycle::name_of(e),
            github: github_repo(&url),
            url,
            path: o.path.filter(|p| !p.is_empty() && p != "."),
            commit: o.commit.filter(|c| is_sha(c)),
            git_ref: source.and_then(|s| s.git_ref.clone()),
            skill_hash,
        }
    }

    /// A git address the other tools can fetch: `https://` or SSH, never plain `http://`.
    fn fetchable(&self) -> Result<(), String> {
        if self.url.starts_with("https://")
            || self.url.starts_with("git@")
            || self.url.starts_with("ssh://")
        {
            Ok(())
        } else {
            Err(format!("{}: not an https or ssh address", self.url))
        }
    }
}

/// `owner/repo` for a GitHub repository URL.
fn github_repo(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("git@github.com:"))?;
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let parts: Vec<&str> = rest.split('/').collect();
    (parts.len() == 2 && parts.iter().all(|p| !p.is_empty())).then(|| rest.to_owned())
}

/// A full lowercase 40-character commit.
fn is_sha(c: &str) -> bool {
    c.len() == 40 && c.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A name in the letters the skills CLI and Claude Code accept: lowercase letters, digits, `.`,
/// `_` and `-`, starting and ending with a letter or digit.
fn plain_name(s: &str) -> Option<String> {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let t = out.trim_matches(|c| c == '-' || c == '.' || c == '_');
    (!t.is_empty() && !t.contains("..")).then(|| t.to_owned())
}

fn workspace_name(root: &Path) -> String {
    root.file_name()
        .and_then(|n| n.to_str())
        .and_then(plain_name)
        .unwrap_or_else(|| "workspace".to_owned())
}

/// The skills CLI's `computedHash` of a skill folder: SHA-256 over its files sorted by path, each
/// as its path, a NUL, its length in decimal, a NUL, and its bytes, with CRLF read as LF in a file
/// with no NUL byte. It leaves out `metadata.json` and `.git`, `__pycache__` and
/// `__pypackages__` folders, as the CLI does.
pub fn skills_cli_hash(files: &BTreeMap<String, Vec<u8>>) -> String {
    let excluded = |path: &str| {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        parts.iter().enumerate().any(|(i, p)| {
            *p == "metadata.json"
                || (i + 1 < parts.len() && matches!(*p, ".git" | "__pycache__" | "__pypackages__"))
        })
    };
    let mut entries: Vec<(&str, std::borrow::Cow<[u8]>)> = files
        .iter()
        .filter(|(k, _)| !excluded(k))
        .map(|(k, v)| {
            // A one-file item is keyed "" by the origin reader; the CLI calls it SKILL.md.
            let k = if k.is_empty() { "SKILL.md" } else { k.as_str() };
            let content = if v.contains(&0) || !v.windows(2).any(|w| w == b"\r\n") {
                std::borrow::Cow::Borrowed(v.as_slice())
            } else {
                let mut o = Vec::with_capacity(v.len());
                let mut i = 0;
                while i < v.len() {
                    if v[i] == b'\r' && v.get(i + 1) == Some(&b'\n') {
                        i += 1;
                        continue;
                    }
                    o.push(v[i]);
                    i += 1;
                }
                std::borrow::Cow::Owned(o)
            };
            (k, content)
        })
        .collect();
    entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut h = Sha256::new();
    for (path, content) in entries {
        h.update(path.as_bytes());
        h.update([0]);
        h.update(content.len().to_string().as_bytes());
        h.update([0]);
        h.update(&content);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

type Merged = (Option<String>, Vec<String>, Vec<(String, String)>);

/// JSON the way the skills CLI and Claude Code write it: keys sorted, two-space indent, a final
/// newline.
fn json_text(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("a value serializes");
    s.push('\n');
    s
}

fn skills_lock(before: Option<&str>, items: &[Item]) -> Merged {
    let mut left = Vec::new();
    let mut doc = match before {
        None => json!({ "version": SKILLS_LOCK_VERSION, "skills": {} }),
        Some(t) => match serde_json::from_str::<Value>(t) {
            Ok(v)
                if v.get("version").and_then(Value::as_u64) == Some(SKILLS_LOCK_VERSION)
                    && v.get("skills").is_some_and(Value::is_object) =>
            {
                v
            }
            Ok(v) => {
                let why = match v.get("version").and_then(Value::as_u64) {
                    Some(n) if n != SKILLS_LOCK_VERSION => format!(
                        "{SKILLS_LOCK} is version {n}, not {SKILLS_LOCK_VERSION}; it is left as it is"
                    ),
                    _ => format!("{SKILLS_LOCK} has no skills map; it is left as it is"),
                };
                return (None, Vec::new(), all_left(items, &why));
            }
            Err(e) => {
                let why = format!("{SKILLS_LOCK} isn't JSON ({e}); it is left as it is");
                return (None, Vec::new(), all_left(items, &why));
            }
        },
    };
    let skills = doc["skills"].as_object_mut().expect("checked above");
    let mut added = Vec::new();
    for it in items {
        if let Err(why) = it.fetchable() {
            left.push((it.key.clone(), why));
            continue;
        }
        let Some(name) = plain_name(&it.name) else {
            left.push((
                it.key.clone(),
                format!("{}: not a name the CLI takes", it.name),
            ));
            continue;
        };
        if skills.contains_key(&name) {
            left.push((
                it.key.clone(),
                format!("{SKILLS_LOCK} already lists {name}"),
            ));
            continue;
        }
        let mut rec = Map::new();
        let source_type = match (&it.github, it.url.contains("gitlab.com")) {
            (Some(_), _) => "github",
            (None, true) => "gitlab",
            (None, false) => "git",
        };
        rec.insert(
            "source".into(),
            Value::String(it.github.clone().unwrap_or_else(|| it.url.clone())),
        );
        if source_type != "github" {
            rec.insert("sourceUrl".into(), Value::String(it.url.clone()));
        }
        if let Some(r) = &it.git_ref {
            rec.insert("ref".into(), Value::String(r.clone()));
        }
        if let Some(c) = &it.commit {
            rec.insert("commit".into(), Value::String(c.clone()));
        }
        let skill_path = match &it.path {
            Some(p) => format!("{p}/SKILL.md"),
            None => "SKILL.md".to_owned(),
        };
        rec.insert("skillPath".into(), Value::String(skill_path));
        rec.insert("sourceType".into(), Value::String(source_type.into()));
        rec.insert(
            "computedHash".into(),
            Value::String(it.skill_hash.clone().unwrap_or_default()),
        );
        skills.insert(name.clone(), Value::Object(rec));
        added.push(it.key.clone());
    }
    match before {
        Some(t) if added.is_empty() => (Some(t.to_owned()), added, left),
        _ => (Some(json_text(&doc)), added, left),
    }
}

fn marketplace(before: Option<&str>, items: &[Item], workspace: &str) -> Merged {
    let mut left = Vec::new();
    let mut doc = match before {
        None => json!({
            "name": workspace,
            "owner": { "name": workspace },
            "description": "Plugins adopted into this workspace, pinned to their commits.",
            "plugins": [],
        }),
        Some(t) => match serde_json::from_str::<Value>(t) {
            Ok(v) if v.get("plugins").is_some_and(Value::is_array) => v,
            _ => {
                let why = format!("{MARKETPLACE} has no plugins list; it is left as it is");
                return (None, Vec::new(), all_left(items, &why));
            }
        },
    };
    let plugins = doc["plugins"].as_array_mut().expect("checked above");
    let mut added = Vec::new();
    let mut new = Vec::new();
    for it in items {
        if let Err(why) = it.fetchable() {
            left.push((it.key.clone(), why));
            continue;
        }
        let Some(name) = plain_name(&it.name) else {
            left.push((it.key.clone(), format!("{}: not a plugin name", it.name)));
            continue;
        };
        if plugins
            .iter()
            .any(|p| p.get("name").and_then(Value::as_str) == Some(name.as_str()))
        {
            left.push((
                it.key.clone(),
                format!("{MARKETPLACE} already lists {name}"),
            ));
            continue;
        }
        let mut src = Map::new();
        match (&it.github, &it.path) {
            (Some(repo), None) => {
                src.insert("source".into(), "github".into());
                src.insert("repo".into(), Value::String(repo.clone()));
            }
            (None, None) => {
                src.insert("source".into(), "url".into());
                src.insert("url".into(), Value::String(it.url.clone()));
            }
            (_, Some(path)) => {
                src.insert("source".into(), "git-subdir".into());
                src.insert(
                    "url".into(),
                    Value::String(it.github.clone().unwrap_or_else(|| it.url.clone())),
                );
                src.insert("path".into(), Value::String(path.clone()));
            }
        }
        if let Some(r) = &it.git_ref {
            src.insert("ref".into(), Value::String(r.clone()));
        }
        if let Some(c) = &it.commit {
            src.insert("sha".into(), Value::String(c.clone()));
        }
        let entry = json!({ "name": name, "source": Value::Object(src) });
        plugins.push(entry.clone());
        new.push(entry);
        added.push(it.key.clone());
    }
    match before {
        None => (Some(json_text(&doc)), added, left),
        Some(t) if new.is_empty() => (Some(t.to_owned()), added, left),
        // An existing file keeps its own order and spacing: the new entries go in as text at the
        // end of its plugins list.
        Some(t) => match append_to_array(t, "plugins", &new) {
            Some(after) => (Some(after), added, left),
            None => (Some(json_text(&doc)), added, left),
        },
    }
}

/// Appends `values` to the top-level array `key` of a JSON text, as text before its closing `]`,
/// leaving the rest of the file byte for byte. None when the array can't be found.
fn append_to_array(text: &str, key: &str, values: &[Value]) -> Option<String> {
    let b = text.as_bytes();
    let (mut depth, mut i, mut in_str) = (0i32, 0usize, false);
    let mut open = None;
    let quoted_key = format!("\"{key}\"");
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            if depth == 1 && text[i..].starts_with(&quoted_key) {
                let rest = text[i + quoted_key.len()..].trim_start();
                if let Some(r) = rest.strip_prefix(':')
                    && r.trim_start().starts_with('[')
                {
                    open = Some(text.len() - r.trim_start().len());
                    break;
                }
            }
            in_str = true;
        } else if c == b'{' || c == b'[' {
            depth += 1;
        } else if c == b'}' || c == b']' {
            depth -= 1;
        }
        i += 1;
    }
    let open = open?;
    // Find the matching `]`.
    let (mut depth, mut j, mut in_str) = (0i32, open, false);
    let close = loop {
        let c = *b.get(j)?;
        if in_str {
            if c == b'\\' {
                j += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'[' || c == b'{' {
            depth += 1;
        } else if c == b']' || c == b'}' {
            depth -= 1;
            if depth == 0 {
                break j;
            }
        }
        j += 1;
    };
    let inner = &text[open + 1..close];
    let empty = inner.trim().is_empty();
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    // Indent new entries like the array's first line, else two deeper than the key's line.
    let line_start = text[..open].rfind('\n').map_or(0, |p| p + 1);
    let key_indent = text[line_start..].len() - text[line_start..].trim_start().len();
    let item_indent = inner
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .filter(|_| !empty)
        .unwrap_or(key_indent + 2);
    let pad = " ".repeat(item_indent);
    let rendered: Vec<String> = values
        .iter()
        .map(|v| {
            let s = serde_json::to_string_pretty(v).expect("a value serializes");
            s.lines()
                .map(|l| format!("{pad}{l}"))
                .collect::<Vec<_>>()
                .join(nl)
        })
        .collect();
    let joined = rendered.join(&format!(",{nl}"));
    let mut out = String::with_capacity(text.len() + joined.len() + 8);
    if empty {
        out.push_str(&text[..open + 1]);
        out.push_str(nl);
        out.push_str(&joined);
        out.push_str(nl);
        out.push_str(&" ".repeat(key_indent));
        out.push_str(&text[close..]);
    } else {
        // After the last value, before the whitespace that precedes `]`.
        let last = open + 1 + inner.trim_end().len();
        out.push_str(&text[..last]);
        out.push(',');
        out.push_str(nl);
        out.push_str(&joined);
        out.push_str(&text[last..]);
    }
    Some(out)
}

/// An APM dependency as `apm.yml` writes it: `[host/]owner/repo[/path]#commit`.
fn apm_spec(it: &Item) -> Result<String, String> {
    let rest = it
        .url
        .strip_prefix("https://")
        .ok_or_else(|| format!("{}: APM reads https addresses", it.url))?
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let rest = rest.strip_prefix("github.com/").unwrap_or(rest);
    let mut spec = rest.to_owned();
    if let Some(p) = &it.path {
        spec = format!("{spec}/{p}");
    }
    if let Some(r) = it.commit.as_ref().or(it.git_ref.as_ref()) {
        spec = format!("{spec}#{r}");
    }
    Ok(spec)
}

/// The dependency keys a manifest already lists, as [`crate::apm::dep`] keys them.
fn apm_keys(v: &Value) -> Vec<String> {
    v.get("dependencies")
        .and_then(|d| d.get("apm"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|s| crate::apm::dep(s).ok())
                .map(|d| d.key)
                .collect()
        })
        .unwrap_or_default()
}

fn apm(before: Option<&str>, items: &[Item], workspace: &str) -> Merged {
    let mut left = Vec::new();
    let parsed = match before {
        None => None,
        Some(t) => match serde_saphyr::from_str::<Value>(t) {
            Ok(v) if v.is_object() => Some(v),
            _ => {
                let why = format!("{APM} isn't a YAML map; it is left as it is");
                return (None, Vec::new(), all_left(items, &why));
            }
        },
    };
    let have = parsed.as_ref().map(apm_keys).unwrap_or_default();
    let mut specs = Vec::new();
    let mut added = Vec::new();
    for it in items {
        let spec = match apm_spec(it) {
            Ok(s) => s,
            Err(why) => {
                left.push((it.key.clone(), why));
                continue;
            }
        };
        let key = crate::apm::dep(&Value::String(spec.clone()))
            .map(|d| d.key)
            .unwrap_or_default();
        if have.contains(&key) {
            left.push((it.key.clone(), format!("{APM} already lists {key}")));
            continue;
        }
        specs.push(spec);
        added.push(it.key.clone());
    }
    let Some(text) = before else {
        let mut t = format!("name: {workspace}\nversion: 1.0.0\ndependencies:\n  apm:\n");
        for s in &specs {
            t.push_str(&format!("    - {}\n", yaml_quoted(s)));
        }
        return (Some(t), added, left);
    };
    if specs.is_empty() {
        return (Some(text.to_owned()), added, left);
    }
    match insert_apm(text, &specs) {
        Some(t) => (Some(t), added, left),
        None => {
            let why = format!(
                "{APM} writes its dependencies in a way this export doesn't edit; add it by hand"
            );
            for k in added {
                left.push((k, why.clone()));
            }
            (None, Vec::new(), left)
        }
    }
}

fn yaml_quoted(s: &str) -> String {
    serde_json::to_string(s).expect("a string serializes")
}

/// Adds `specs` to a manifest's `dependencies.apm` list as whole lines, keeping every other line
/// and comment as it is. None when the manifest writes the list in flow style (`apm: [...]`).
fn insert_apm(text: &str, specs: &[String]) -> Option<String> {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let is_key = |l: &str, k: &str| {
        let t = l.trim_start();
        t.strip_prefix(k)
            .and_then(|r| r.strip_prefix(':'))
            .is_some_and(|r| r.trim().is_empty() || r.trim_start().starts_with('#'))
    };
    let item_lines = |indent: usize| -> Vec<String> {
        specs
            .iter()
            .map(|s| format!("{}- {}", " ".repeat(indent), yaml_quoted(s)))
            .collect()
    };
    let deps = lines
        .iter()
        .position(|l| indent(l) == 0 && is_key(l, "dependencies"));
    let Some(d) = deps else {
        if lines
            .iter()
            .any(|l| indent(l) == 0 && l.starts_with("dependencies:"))
        {
            return None;
        }
        lines.push("dependencies:".into());
        lines.push("  apm:".into());
        lines.extend(item_lines(4));
        return Some(lines.join(nl) + nl);
    };
    // The block under `dependencies:` runs until the next line at indent 0.
    let end = lines[d + 1..]
        .iter()
        .position(|l| !l.trim().is_empty() && indent(l) == 0)
        .map_or(lines.len(), |p| d + 1 + p);
    let apm_at = (d + 1..end).find(|&i| is_key(&lines[i], "apm"));
    let Some(a) = apm_at else {
        if (d + 1..end).any(|i| lines[i].trim_start().starts_with("apm:")) {
            return None;
        }
        let child = (d + 1..end)
            .map(|i| &lines[i])
            .find(|l| !l.trim().is_empty())
            .map_or(2, |l| indent(l));
        let mut block = vec![format!("{}apm:", " ".repeat(child))];
        block.extend(item_lines(child + 2));
        lines.splice(d + 1..d + 1, block);
        return Some(lines.join(nl) + nl);
    };
    let key_indent = indent(&lines[a]);
    // The list items under `apm:`: lines indented deeper than the key, or `- ` at the key's own
    // indent (YAML allows both).
    let mut last = a;
    let mut item_indent = None;
    for (i, l) in lines.iter().enumerate().take(end).skip(a + 1) {
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        let n = indent(l);
        if n > key_indent || (n == key_indent && l.trim_start().starts_with("- ")) {
            if l.trim_start().starts_with("- ") && item_indent.is_none() {
                item_indent = Some(n);
            }
            last = i;
        } else {
            break;
        }
    }
    let at = item_indent.unwrap_or(key_indent + 2);
    lines.splice(last + 1..last + 1, item_lines(at));
    Some(lines.join(nl) + nl)
}

fn all_left(items: &[Item], why: &str) -> Vec<(String, String)> {
    items
        .iter()
        .map(|i| (i.key.clone(), why.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests;
