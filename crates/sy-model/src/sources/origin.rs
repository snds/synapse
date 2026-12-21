//! Where an adopted copy came from, written inside the copy itself (skill sources design,
//! 2026-12-21; the field names agreed with the Workspace project's skill field contract 3.0).
//!
//! `sources.lock` keeps the pin, but only Synapse reads it. So each copy also names its origin in
//! fields other tools already read, and a person who leaves Synapse or Warpcore keeps that link:
//!
//! | Kind | Where | Fields |
//! |---|---|---|
//! | Skill | `SKILL.md`'s Agent Skills `metadata` map | `source-repository`, `source-path`, `source-commit`; the licence in the standard top-level `license` |
//! | Plugin | `.claude-plugin/plugin.json` | the standard `repository`, `homepage`, `version`, `license` |
//! | Another kind, one Markdown file with front matter | its front matter, top level | the same three, and `license` |
//! | Another kind, a folder | a `.source.json` sidecar in the folder | the same three, and `license` |
//!
//! - **Never overwrites.** A field the upstream author already wrote is left as it is. A one-file
//!   item with no front matter gets nothing written; its origin stays in the lock and the exports.
//! - **The pin still matches** ([`candidate_hashes`]): the lines and keys added here are whole
//!   lines (or, in JSON, whole trailing pairs), so taking them back off gives the upstream bytes
//!   exactly. A copy matches its pin with them or without them.
//! - **Reading back** ([`read`]): the same fields, from any of the places above, for an existing
//!   workspace whose items came from elsewhere.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use super::{ItemKind, bytes_hash, folder_hash};

pub const REPOSITORY: &str = "source-repository";
pub const PATH: &str = "source-path";
pub const COMMIT: &str = "source-commit";
pub const LICENSE: &str = "license";
/// The sidecar for a folder item whose kind has no front matter to hold its origin.
pub const SIDECAR: &str = ".source.json";
/// Where a plugin's manifest is, in its folder.
pub const PLUGIN_JSON: &str = ".claude-plugin/plugin.json";

/// One copy's origin.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Origin {
    /// Where the source lives: an `https://` URL, or a git address. Never a local path, which
    /// only means something on one device.
    #[serde(rename = "source-repository", skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// The item's path inside that repository.
    #[serde(rename = "source-path", skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The commit it was copied at.
    #[serde(rename = "source-commit", skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Its SPDX licence; none when it has none (`NONE`) or it can't be read (`NOASSERTION`).
    #[serde(rename = "license", skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

/// A source location as a repository address other tools can open: an `https://` or git URL as
/// it is, GitHub's `owner/repo` shorthand as its URL, and none for a local path.
pub fn repository_of(location: &str) -> Option<String> {
    let l = location.trim().trim_end_matches('/');
    if l.starts_with("https://")
        || l.starts_with("http://")
        || l.starts_with("git@")
        || l.starts_with("ssh://")
    {
        return Some(l.to_owned());
    }
    let parts: Vec<&str> = l.split('/').collect();
    let plain = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    if parts.len() == 2 && parts.iter().all(|p| plain(p)) && !l.starts_with('.') {
        return Some(format!("https://github.com/{l}"));
    }
    None
}

impl Origin {
    /// The origin to write, or none when there is no repository to name.
    pub fn new(location: &str, path: &str, commit: Option<&str>, licence: &str) -> Option<Origin> {
        let repository = repository_of(location)?;
        Some(Origin {
            repository: Some(repository),
            path: Some(path.trim_matches('/').to_owned()).filter(|p| !p.is_empty() && p != "."),
            commit: commit.map(str::to_owned),
            license: license_value(licence),
        })
    }

    fn fields(&self) -> Vec<(&'static str, &str)> {
        [
            (REPOSITORY, self.repository.as_deref()),
            (PATH, self.path.as_deref()),
            (COMMIT, self.commit.as_deref()),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
        .collect()
    }
}

/// A lock licence as a `license` value: none for `NONE` and `NOASSERTION`.
pub fn license_value(licence: &str) -> Option<String> {
    let l = licence.trim();
    (!l.is_empty() && l != "NONE" && l != "NOASSERTION").then(|| l.to_owned())
}

/// A YAML scalar the way this module writes one: double-quoted, escaped as JSON.
fn quoted(v: &str) -> String {
    serde_json::to_string(v).expect("a string serializes")
}

/// The front matter's lines, and the index of its closing `---`, or none when the text has no
/// front matter block.
fn block(text: &str) -> Option<(Vec<&str>, usize)> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let first = lines.first()?;
    if first.trim_end() != "---" {
        return None;
    }
    let close = lines.iter().skip(1).position(|l| l.trim_end() == "---")? + 1;
    Some((lines, close))
}

fn ending(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn key_of(line: &str) -> Option<&str> {
    let l = line.trim_end_matches(['\r', '\n']);
    let (k, _) = l.split_once(':')?;
    Some(k)
}

/// True when a top-level key is in the front matter lines `fm`.
fn has_top(fm: &[&str], key: &str) -> bool {
    fm.iter().any(|l| key_of(l) == Some(key))
}

/// The `metadata:` map's line index and its children's indent, when it is a block map.
fn metadata_at(fm: &[&str]) -> Option<(usize, String, Vec<usize>)> {
    let at = fm.iter().position(|l| l.trim_end() == "metadata:")?;
    let mut kids = Vec::new();
    let mut indent = None;
    for (i, l) in fm.iter().enumerate().skip(at + 1) {
        let body = l.trim_end_matches(['\r', '\n']);
        if body.trim().is_empty() {
            continue;
        }
        let lead = body.len() - body.trim_start().len();
        if lead == 0 {
            break;
        }
        indent.get_or_insert_with(|| body[..lead].to_owned());
        kids.push(i);
    }
    Some((at, indent.unwrap_or_else(|| "  ".to_owned()), kids))
}

/// `text` with its origin written into its front matter: under `metadata` when `in_metadata`
/// (a skill), else at the top level. None when it has no front matter, or nothing was missing.
pub fn stamp_front_matter(text: &str, o: &Origin, in_metadata: bool) -> Option<String> {
    let (lines, close) = block(text)?;
    let nl = ending(text);
    let fm = &lines[1..close];
    let mut out: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
    let mut before_close: Vec<String> = Vec::new();
    let mut changed = false;
    if let Some(l) = &o.license
        && !has_top(fm, LICENSE)
    {
        before_close.push(format!("{LICENSE}: {}{nl}", quoted(l)));
        changed = true;
    }
    if in_metadata {
        match metadata_at(fm) {
            Some((at, indent, kids)) => {
                let present: Vec<&str> = kids
                    .iter()
                    .filter_map(|i| key_of(fm[*i]).map(str::trim))
                    .collect();
                let add: Vec<String> = o
                    .fields()
                    .into_iter()
                    .filter(|(k, _)| !present.contains(k))
                    .map(|(k, v)| format!("{indent}{k}: {}{nl}", quoted(v)))
                    .collect();
                if !add.is_empty() {
                    changed = true;
                    // `at` counts from the first front matter line; `out` has the opening `---`.
                    let pos = at + 2;
                    for (n, l) in add.into_iter().enumerate() {
                        out.insert(pos + n, l);
                    }
                }
            }
            None if fm.iter().any(|l| key_of(l) == Some("metadata")) => {
                // An inline map (`metadata: {}`): leave it to the person.
            }
            None => {
                let add: Vec<String> = o
                    .fields()
                    .into_iter()
                    .map(|(k, v)| format!("  {k}: {}{nl}", quoted(v)))
                    .collect();
                if !add.is_empty() {
                    changed = true;
                    before_close.push(format!("metadata:{nl}"));
                    before_close.extend(add);
                }
            }
        }
    } else {
        for (k, v) in o.fields() {
            if !has_top(fm, k) {
                before_close.push(format!("{k}: {}{nl}", quoted(v)));
                changed = true;
            }
        }
    }
    if !changed {
        return None;
    }
    let close_now = out
        .iter()
        .skip(1)
        .position(|l| l.trim_end() == "---")
        .map(|p| p + 1)?;
    for (n, l) in before_close.into_iter().enumerate() {
        out.insert(close_now + n, l);
    }
    Some(out.concat())
}

/// A JSON object's text with the missing keys appended as trailing pairs, keeping every byte
/// before them and the whitespace before the closing brace. None when it isn't an object or
/// nothing was missing.
pub fn stamp_json(text: &str, pairs: &[(&str, &str)]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let obj = v.as_object()?;
    let close = text.rfind('}')?;
    let body_end = text[..close].trim_end().len();
    let nl = ending(text);
    let indent = text[..close]
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('"'))
        .map_or("  ", |l| &l[..l.len() - l.trim_start().len()])
        .to_owned();
    let mut add = String::new();
    let empty = obj.is_empty();
    for (k, val) in pairs {
        if obj.contains_key(*k) {
            continue;
        }
        let sep = if empty && add.is_empty() { "" } else { "," };
        add.push_str(&format!("{sep}{nl}{indent}{}: {}", quoted(k), quoted(val)));
    }
    if add.is_empty() {
        return None;
    }
    Some(format!("{}{add}{}", &text[..body_end], &text[body_end..]))
}

/// The sidecar's text for a folder item.
pub fn sidecar(o: &Origin) -> Vec<u8> {
    let mut s = serde_json::to_string_pretty(o).expect("an origin serializes");
    s.push('\n');
    s.into_bytes()
}

/// Writes the origin into an item's files, keyed by their path in the item (a one-file item is
/// the empty key), as adopting copies them. Returns what it wrote, in words, or none.
pub fn stamp(
    kind: ItemKind,
    files: &mut BTreeMap<String, Vec<u8>>,
    o: &Origin,
) -> Option<&'static str> {
    let text = |files: &BTreeMap<String, Vec<u8>>, k: &str| {
        files
            .get(k)
            .and_then(|b| std::str::from_utf8(b).ok())
            .map(str::to_owned)
    };
    if kind == ItemKind::Plugin && files.contains_key(PLUGIN_JSON) {
        let t = text(files, PLUGIN_JSON)?;
        let repo = o.repository.as_deref()?;
        let mut pairs = vec![("repository", repo)];
        let home = repo.strip_suffix(".git").unwrap_or(repo).to_owned();
        let home = home.starts_with("https://").then_some(home);
        if let Some(h) = &home {
            pairs.push(("homepage", h.as_str()));
        }
        if let Some(l) = &o.license {
            pairs.push(("license", l.as_str()));
        }
        let s = stamp_json(&t, &pairs)?;
        files.insert(PLUGIN_JSON.to_owned(), s.into_bytes());
        return Some("plugin.json");
    }
    let main = if kind == ItemKind::Skill {
        "SKILL.md"
    } else {
        ""
    };
    if files.contains_key(main)
        && (main == "SKILL.md" || files.len() == 1)
        && let Some(t) = text(files, main)
        && let Some(s) = stamp_front_matter(&t, o, kind == ItemKind::Skill)
    {
        files.insert(main.to_owned(), s.into_bytes());
        return Some("front matter");
    }
    // A folder whose main file can't hold it gets a sidecar; a lone file gets nothing.
    let folder = !files.contains_key("");
    if folder && !files.contains_key(SIDECAR) && block_free(files, main) {
        files.insert(SIDECAR.to_owned(), sidecar(o));
        return Some("sidecar");
    }
    None
}

/// True when the item's main file has no front matter to hold the origin (so a sidecar is right),
/// or the item has no main file.
fn block_free(files: &BTreeMap<String, Vec<u8>>, main: &str) -> bool {
    match files.get(main).and_then(|b| std::str::from_utf8(b).ok()) {
        Some(t) => block(t).is_none(),
        None => true,
    }
}

/// Removes, from front matter, the lines [`stamp_front_matter`] could have added: every
/// double-quoted `source-repository`, `source-path` and `source-commit` line; the `license` line when
/// `licence` names it exactly as written here; and, when `drop_metadata`, a `metadata:` line left
/// with no children.
fn unstamp_front_matter(
    text: &str,
    licence: Option<&str>,
    drop_license: bool,
    drop_metadata: bool,
) -> Option<String> {
    let (lines, close) = block(text)?;
    let ours = [REPOSITORY, PATH, COMMIT];
    let license_line = licence.map(|l| format!("{LICENSE}: {}", quoted(l)));
    let mut kept: Vec<&str> = Vec::new();
    let mut touched = false;
    for (i, l) in lines.iter().enumerate() {
        let inside = i > 0 && i < close;
        let body = l.trim_end_matches(['\r', '\n']);
        // Only a value written the way this module writes one, double-quoted, is taken off: an
        // upstream author's own plain `source-path: theirs` stays.
        let written_here = body
            .split_once(':')
            .is_some_and(|(k, v)| ours.contains(&k.trim()) && v.trim_start().starts_with('"'));
        if inside && written_here {
            touched = true;
            continue;
        }
        if inside && drop_license && license_line.as_deref() == Some(body) {
            touched = true;
            continue;
        }
        kept.push(l);
    }
    if drop_metadata {
        let at = kept.iter().position(|l| l.trim_end() == "metadata:");
        if let Some(at) = at {
            let next = kept.get(at + 1).map(|l| l.trim_end_matches(['\r', '\n']));
            let empty =
                next.is_none_or(|n| n == "---" || (!n.is_empty() && !n.starts_with([' ', '\t'])));
            if empty {
                kept.remove(at);
                touched = true;
            }
        }
    }
    touched.then(|| kept.concat())
}

/// Removes trailing pairs [`stamp_json`] could have added: up to `n` of the last pairs whose keys
/// are among `keys`.
fn unstamp_json(text: &str, keys: &[&str], n: usize) -> Option<String> {
    let close = text.rfind('}')?;
    let tail = text[close..].to_owned();
    let mut body = text[..close].to_owned();
    let ws = body.len() - body.trim_end().len();
    let gap = body[body.len() - ws..].to_owned();
    body.truncate(body.len() - ws);
    // The last pair: `,<ws>"key": "value"` (or the first, with no comma).
    let re = regex::Regex::new(r#"(,?)\s*"((?:[^"\\]|\\.)*)"\s*:\s*"(?:[^"\\]|\\.)*"$"#).ok()?;
    for _ in 0..n {
        let m = re.captures(&body)?;
        let key: String = serde_json::from_str(&format!("\"{}\"", &m[2])).ok()?;
        if !keys.contains(&key.as_str()) {
            return None;
        }
        let start = m.get(0)?.start();
        body.truncate(start);
    }
    Some(format!("{body}{gap}{tail}"))
}

/// Every set of files the copy could have been before its origin was written: the copy itself,
/// and each way of taking the origin back off. The caller hashes each.
pub fn unstamped(
    files: &BTreeMap<String, Vec<u8>>,
    licence: &str,
) -> Vec<BTreeMap<String, Vec<u8>>> {
    let licence = license_value(licence);
    let mut out = vec![files.clone()];
    let mut push = |f: BTreeMap<String, Vec<u8>>| {
        if !out.contains(&f) {
            out.push(f);
        }
    };
    if files.contains_key(SIDECAR) {
        let mut f = files.clone();
        f.remove(SIDECAR);
        push(f);
    }
    for (k, b) in files {
        let Ok(t) = std::str::from_utf8(b) else {
            continue;
        };
        if k == PLUGIN_JSON {
            for n in 1..=3 {
                if let Some(u) = unstamp_json(t, &["repository", "homepage", "license"], n) {
                    let mut f = files.clone();
                    f.insert(k.clone(), u.into_bytes());
                    push(f);
                }
            }
        } else if k.is_empty() || k.ends_with(".md") {
            for drop_license in [false, true] {
                for drop_metadata in [false, true] {
                    if let Some(u) =
                        unstamp_front_matter(t, licence.as_deref(), drop_license, drop_metadata)
                    {
                        let mut f = files.clone();
                        f.insert(k.clone(), u.into_bytes());
                        push(f);
                    }
                }
            }
        }
    }
    out
}

/// The hash of a set of item files: a one-file item's bytes, else the folder hash.
pub fn hash_of(files: &BTreeMap<String, Vec<u8>>) -> String {
    match files.get("") {
        Some(b) if files.len() == 1 => bytes_hash(b),
        _ => {
            let refs: Vec<(&str, &[u8])> = files
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_slice()))
                .collect();
            folder_hash(&refs)
        }
    }
}

/// Reads an item's files from disk, keyed as [`stamp`] keys them.
pub fn files_at(path: &Path) -> std::io::Result<BTreeMap<String, Vec<u8>>> {
    let meta = std::fs::symlink_metadata(path)?;
    let mut out = BTreeMap::new();
    if meta.is_file() {
        out.insert(String::new(), crate::text::read_capped(path)?);
        return Ok(out);
    }
    let mut rels = Vec::new();
    super::walk(path, "", &mut rels)?;
    for r in rels {
        let b = crate::text::read_capped(path.join(&r))?;
        out.insert(r, b);
    }
    Ok(out)
}

/// The origin an item names for itself: from a skill's `metadata`, a file's front matter, a
/// plugin's `plugin.json`, or a sidecar. None when it names no repository.
pub fn read(files: &BTreeMap<String, Vec<u8>>) -> Option<Origin> {
    let text = |k: &str| files.get(k).and_then(|b| std::str::from_utf8(b).ok());
    if let Some(t) = text(SIDECAR)
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(t)
    {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_owned);
        let o = Origin {
            repository: s(REPOSITORY),
            path: s(PATH),
            commit: s(COMMIT),
            license: s(LICENSE),
        };
        if o.repository.is_some() {
            return Some(o);
        }
    }
    if let Some(t) = text(PLUGIN_JSON)
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(t)
    {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_owned);
        let repository = s("repository").or_else(|| {
            v.get("repository")
                .and_then(|r| r.get("url"))
                .and_then(|x| x.as_str())
                .map(str::to_owned)
        });
        if repository.is_some() {
            return Some(Origin {
                repository,
                path: None,
                commit: None,
                license: s("license"),
            });
        }
    }
    let main = text("SKILL.md").or_else(|| text(""))?;
    let (lines, close) = block(main)?;
    let mut o = Origin::default();
    for l in &lines[1..close] {
        let Some((k, v)) = l.trim_end_matches(['\r', '\n']).split_once(':') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        let v = serde_json::from_str::<String>(v)
            .unwrap_or_else(|_| v.trim_matches(['\'', '"']).to_owned());
        let top = !l.starts_with([' ', '\t']);
        match k {
            REPOSITORY => o.repository = Some(v),
            PATH => o.path = Some(v),
            COMMIT => o.commit = Some(v),
            LICENSE if top => o.license = Some(v),
            _ => {}
        }
    }
    o.repository.is_some().then_some(o)
}

#[cfg(test)]
mod tests;
