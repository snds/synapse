//! Import into this workspace (Stage 3 item 11, D99): bring another workspace, or parts of it,
//! into the one you have, as one mechanical merge you review and apply whole.
//!
//! - **Placement** follows each file's type and where it sits: a skill's folder goes to the skills
//!   folder, knowledge keeps its path under the knowledge folder, a project its folder under the
//!   projects folder, memory, frameworks and shared references to theirs. Loose notes and docs
//!   become one project named for the source. The source's contract, context, adapters, settings,
//!   tools, code and the rest stay with it.
//! - **Clashes:** identical bytes are skipped. A different file at the same place keeps yours by
//!   default; its frontmatter lists (triggers, aliases, tags…) take the other's new values. You can
//!   pick replace instead, or keep both (theirs beside yours, `<name>.from-<source>.<ext>`; not for
//!   a skill, whose name must match its folder).
//! - **Near-duplicates** (a skill with another name but the same description, a note with the same
//!   title elsewhere) wait in the inbox with the mechanical default, for an agent or you to judge.
//! - **Links:** a relative markdown link to a file that moves is rewritten to its new place;
//!   wikilinks resolve by name and are left alone.
//! - **The sanitize gate:** a file naming a denied term is held back, and so is one that looks like
//!   it holds a password, key or token (W7).
//! - **Batons** over the size limit are split by the service's own fix (D98, D100) once the merge
//!   settles, losslessly.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sy_index::{FileRow, Index};

use crate::scan::Deny;

/// The kinds of list a frontmatter's union takes in.
const LIST_KEYS: [&str; 6] = [
    "triggers",
    "aliases",
    "tags",
    "related",
    "governed_by",
    "prerequisites",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    /// New here: written.
    Add,
    /// The same bytes are already here.
    SkipIdentical,
    /// Yours stays, unchanged.
    KeepYours,
    /// Yours stays, with the other's new list values.
    Union,
    /// Theirs replaces yours.
    Replace,
    /// Theirs goes beside yours.
    KeepBoth,
    /// Not brought in: its type stays with the source.
    Leave,
    /// Held back by the sanitize gate.
    Held,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Where it is in the source.
    pub from: String,
    /// Where it goes here, for anything brought in.
    pub to: Option<String>,
    pub node_type: Option<String>,
    pub action: Action,
    /// The actions you may pick instead.
    pub choices: Vec<Action>,
    pub reason: String,
    /// A near-duplicate waiting for judgment.
    #[serde(default)]
    pub inbox: bool,
    /// For keep-both: where theirs goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergePlan {
    pub source: String,
    pub source_dialect: String,
    pub target: String,
    /// The source's short name, for the project its loose notes become and keep-both names.
    pub slug: String,
    pub items: Vec<Item>,
    pub counts: BTreeMap<String, usize>,
}

/// The target's folders, numbered or flat.
struct Roots {
    skills: &'static str,
    knowledge: &'static str,
    projects: &'static str,
    memory: &'static str,
    frameworks: &'static str,
    references: &'static str,
}

fn roots(target_dialect: &str) -> Roots {
    if target_dialect == "wsx-flat" {
        Roots {
            skills: "skills",
            knowledge: "knowledge",
            projects: "projects",
            memory: "context/memory",
            frameworks: "frameworks",
            references: "references",
        }
    } else {
        Roots {
            skills: "03-skills",
            knowledge: "08-knowledge",
            projects: "07-projects",
            memory: "06-context/memory",
            frameworks: "01-frameworks",
            references: "02-shared-references",
        }
    }
}

/// The part of `path` after its first segment named one of `names`.
fn under<'a>(path: &'a str, names: &[&str]) -> Option<&'a str> {
    let mut at = 0;
    for seg in path.split('/') {
        let next = at + seg.len() + 1;
        if names.contains(&seg) && next <= path.len() {
            return Some(&path[next..]);
        }
        at = next;
        if at > path.len() {
            break;
        }
    }
    None
}

/// The skill folder a skill file sits in, and the path within it.
fn skill_parts(path: &str) -> Option<(&str, &str)> {
    let parts: Vec<&str> = path.split('/').collect();
    let at = parts.iter().position(|p| *p == "SKILL.md");
    match at {
        Some(i) if i >= 1 => Some((parts[i - 1], "SKILL.md")),
        _ => None,
    }
}

/// A short name: lowercase letters, digits and hyphens.
pub fn slug(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() {
        "imported".to_owned()
    } else {
        s
    }
}

/// Where a source file goes here, or why it stays.
fn place(
    f: &FileRow,
    skill_dirs: &BTreeMap<String, String>,
    r: &Roots,
    slug: &str,
) -> Result<String, String> {
    let t = f.node_type.as_deref().unwrap_or("");
    let p = f.path.as_str();
    let sub = f.subtype.as_deref().unwrap_or("");
    match t {
        "skill" if sub == "command" || sub == "agent" => Err(format!(
            "a Claude Code {sub} isn't a skill folder; an agent can make it one"
        )),
        "skill" | "skill-resource" => {
            // The skill folder this file belongs to: the nearest one with a SKILL.md.
            let dir = skill_dirs
                .iter()
                .filter(|(d, _)| p.starts_with(&format!("{d}/")))
                .max_by_key(|(d, _)| d.len());
            match dir {
                Some((d, name)) => Ok(format!("{}/{}/{}", r.skills, name, &p[d.len() + 1..])),
                None => Err("a skill file outside any skill folder".to_owned()),
            }
        }
        "knowledge" => match under(p, &["08-knowledge", "knowledge"]) {
            Some(rest) if !rest.starts_with('_') && !rest.is_empty() => {
                Ok(format!("{}/{rest}", r.knowledge))
            }
            _ => Err("the source's knowledge index; this workspace keeps its own".to_owned()),
        },
        "project" | "note" if under(p, &["07-projects", "projects"]).is_some() => {
            let rest = under(p, &["07-projects", "projects"]).unwrap_or_default();
            if rest.starts_with('_') || !rest.contains('/') {
                return Err("the source's project index; this workspace keeps its own".to_owned());
            }
            Ok(format!("{}/{rest}", r.projects))
        }
        "memory" => {
            let name = p.rsplit('/').next().unwrap_or(p);
            if name.eq_ignore_ascii_case("MEMORY.md") || name.starts_with('_') {
                return Err(
                    "the source's memory index or template; this workspace keeps its own"
                        .to_owned(),
                );
            }
            Ok(format!("{}/{name}", r.memory))
        }
        "framework" => Ok(format!(
            "{}/{}",
            r.frameworks,
            p.rsplit('/').next().unwrap_or(p)
        )),
        "reference" => match under(p, &["02-shared-references", "references", "docs"]) {
            Some(rest) => Ok(if p.starts_with("docs/") {
                format!("{}/{slug}/docs/{rest}", r.projects)
            } else {
                format!("{}/{rest}", r.references)
            }),
            None => Err("the source's own README and references describe it, not you".to_owned()),
        },
        "note" => Ok(format!("{}/{slug}/notes/{p}", r.projects)),
        "" => Err("no layout rule types it".to_owned()),
        other => Err(format!("the source's own {other} stays with it")),
    }
}

static MD_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\]\(([^)\s]+)\)").expect("valid pattern"));

/// `a/b/../c` as `a/c`; `None` when it climbs out of the root.
fn normalize(path: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            s => out.push(s),
        }
    }
    Some(out.join("/"))
}

/// The relative path from `from_dir` to `to`.
fn relative(from_dir: &str, to: &str) -> String {
    let a: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<&str> = to.split('/').collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<&str> = std::iter::repeat_n("..", a.len() - common).collect();
    parts.extend(&b[common..]);
    parts.join("/")
}

fn dir_of(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |(d, _)| d)
}

/// A brought file's text with its relative links to moved files pointing at their new places.
pub fn rewrite_links(text: &str, from: &str, to: &str, moved: &BTreeMap<String, String>) -> String {
    let mut in_fence = false;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if in_fence {
            out.push_str(line);
            continue;
        }
        let fixed = MD_LINK.replace_all(line, |c: &regex::Captures| {
            let target = &c[1];
            if target.contains("://")
                || target.starts_with('#')
                || target.starts_with('/')
                || target.starts_with("mailto:")
            {
                return c[0].to_owned();
            }
            let (path, anchor) = target
                .split_once('#')
                .map_or((target, None), |(p, a)| (p, Some(a)));
            let Some(abs) = normalize(&format!("{}/{}", dir_of(from), path)) else {
                return c[0].to_owned();
            };
            match moved.get(&abs) {
                Some(new) => {
                    let rel = relative(dir_of(to), new);
                    format!(
                        "]({rel}{})",
                        anchor.map(|a| format!("#{a}")).unwrap_or_default()
                    )
                }
                None => c[0].to_owned(),
            }
        });
        out.push_str(&fixed);
    }
    out
}

fn fm(text: &str) -> Option<serde_json::Map<String, Value>> {
    match sy_index::parse::frontmatter_of(text) {
        sy_index::parse::Frontmatter::Ok(Value::Object(m)) => Some(m),
        _ => None,
    }
}

fn list(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect(),
        Some(Value::String(s)) => s
            .split(',')
            .map(|x| x.trim().to_owned())
            .filter(|x| !x.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Yours with the other's new list values, or `None` when theirs adds nothing.
pub fn union(yours: &str, theirs: &str) -> Option<String> {
    let (Some(a), Some(b)) = (fm(yours), fm(theirs)) else {
        return None;
    };
    let mut text = yours.to_owned();
    let ending = if yours.contains("\r\n") { "\r\n" } else { "\n" };
    let mut changed = false;
    for key in LIST_KEYS {
        let mine = list(a.get(key));
        let new: Vec<String> = list(b.get(key))
            .into_iter()
            .filter(|x| !mine.contains(x))
            .collect();
        if new.is_empty() || (mine.is_empty() && !a.contains_key(key) && b.get(key).is_none()) {
            continue;
        }
        let mut all = mine;
        all.extend(new);
        text = sy_write::frontmatter::set(
            &text,
            key,
            &sy_write::frontmatter::FmValue::List(all),
            ending,
        )
        .ok()?;
        changed = true;
    }
    changed.then_some(text)
}

fn description(text: &str) -> Option<String> {
    fm(text)?.get("description")?.as_str().map(|d| {
        d.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    })
}

fn title(text: &str) -> Option<String> {
    if let Some(t) =
        fm(text).and_then(|m| m.get("title").and_then(|v| v.as_str().map(str::to_owned)))
    {
        return Some(t.trim().to_lowercase());
    }
    text.lines()
        .find_map(|l| l.strip_prefix("# "))
        .map(|t| t.trim().to_lowercase())
}

/// `<stem>.from-<slug>.<ext>` beside `to`.
fn beside(to: &str, slug: &str) -> String {
    let (dir, name) = to.rsplit_once('/').map_or(("", to), |(d, n)| (d, n));
    let named = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem}.from-{slug}.{ext}"),
        _ => format!("{name}.from-{slug}"),
    };
    if dir.is_empty() {
        named
    } else {
        format!("{dir}/{named}")
    }
}

fn index(root: &Path, dialect: &str) -> Result<Vec<FileRow>, String> {
    let mut ix =
        Index::open_in_memory(root, crate::dialect::layout(dialect)?).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    ix.files().map_err(|e| e.to_string())
}

/// The merge of `source` (a snapshot) into `target`, item by item, with each default.
pub fn plan(
    source: &Path,
    source_dialect: &str,
    target: &Path,
    target_dialect: &str,
    name: &str,
    deny: Option<&Deny>,
) -> Result<MergePlan, String> {
    let r = roots(target_dialect);
    let slug = slug(name);
    let files = index(source, source_dialect)?;
    // Skill folders and their names: the folder of each SKILL.md.
    let skill_dirs: BTreeMap<String, String> = files
        .iter()
        .filter(|f| f.node_type.as_deref() == Some("skill"))
        .filter_map(|f| {
            skill_parts(&f.path).map(|(name, _)| (dir_of(&f.path).to_owned(), name.to_owned()))
        })
        .collect();
    // What the target already has, for near-duplicates.
    let mine = index(target, target_dialect)?;
    let read = |root: &Path, p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();
    let my_descriptions: BTreeMap<String, String> = mine
        .iter()
        .filter(|f| f.node_type.as_deref() == Some("skill") && f.path.ends_with("SKILL.md"))
        .filter_map(|f| description(&read(target, &f.path)).map(|d| (d, f.path.clone())))
        .collect();
    let my_titles: BTreeMap<String, String> = mine
        .iter()
        .filter(|f| {
            matches!(
                f.node_type.as_deref(),
                Some("knowledge" | "note" | "memory")
            )
        })
        .filter_map(|f| title(&read(target, &f.path)).map(|t| (t, f.path.clone())))
        .collect();

    let mut items = Vec::new();
    for f in files.iter().filter(|f| f.class == "typed") {
        let to = match place(f, &skill_dirs, &r, &slug) {
            Ok(to) => to,
            Err(why) => {
                items.push(Item {
                    from: f.path.clone(),
                    to: None,
                    node_type: f.node_type.clone(),
                    action: Action::Leave,
                    choices: vec![],
                    reason: why,
                    inbox: false,
                    beside: None,
                });
                continue;
            }
        };
        let theirs = std::fs::read(source.join(&f.path)).unwrap_or_default();
        let text = String::from_utf8_lossy(&theirs).into_owned();
        let denied = deny.map(|d| d.hits(&text)).unwrap_or_default();
        let held = if denied.is_empty() {
            sy_source::adopt::tools::secret(&text).map(|(line, what)| {
                format!("line {line} looks like {what}; take it out, then import again")
            })
        } else {
            Some(format!("it names a denied term ({})", denied.join(", ")))
        };
        if let Some(reason) = held {
            items.push(Item {
                from: f.path.clone(),
                to: Some(to),
                node_type: f.node_type.clone(),
                action: Action::Held,
                choices: vec![],
                reason,
                inbox: false,
                beside: None,
            });
            continue;
        }
        let is_skill = f.node_type.as_deref() == Some("skill");
        let mut item = Item {
            from: f.path.clone(),
            to: Some(to.clone()),
            node_type: f.node_type.clone(),
            action: Action::Add,
            choices: vec![],
            reason: String::new(),
            inbox: false,
            beside: None,
        };
        match std::fs::read(target.join(&to)) {
            Err(_) => {
                item.reason = "new here".to_owned();
                // Near-duplicates: the same description under another name, or the same title.
                let near = if is_skill {
                    description(&text).and_then(|d| my_descriptions.get(&d))
                } else {
                    title(&text).and_then(|t| my_titles.get(&t))
                };
                if let Some(other) = near.filter(|o| **o != to) {
                    item.inbox = true;
                    item.reason = format!(
                        "new here, but it looks like {other}; added, for an agent or you to judge"
                    );
                }
                item.choices = vec![Action::Add, Action::Leave];
            }
            Ok(yours) if yours == theirs => {
                item.action = Action::SkipIdentical;
                item.reason = "the same bytes are already here".to_owned();
            }
            Ok(yours) => {
                let yours = String::from_utf8_lossy(&yours).into_owned();
                let unioned = union(&yours, &text).is_some();
                item.action = if unioned {
                    Action::Union
                } else {
                    Action::KeepYours
                };
                item.reason = if unioned {
                    "yours stays, with the other's new list values".to_owned()
                } else {
                    "a different file is here; yours stays".to_owned()
                };
                item.choices = if is_skill {
                    vec![Action::KeepYours, Action::Replace]
                } else {
                    vec![Action::KeepYours, Action::Replace, Action::KeepBoth]
                };
                if unioned {
                    item.choices.insert(0, Action::Union);
                }
                if !is_skill {
                    item.beside = Some(beside(&to, &slug));
                }
            }
        }
        items.push(item);
    }
    let mut counts = BTreeMap::new();
    for i in &items {
        let k = serde_json::to_value(i.action)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        *counts.entry(k).or_insert(0) += 1;
        if i.inbox {
            *counts.entry("inbox".to_owned()).or_insert(0) += 1;
        }
    }
    Ok(MergePlan {
        source: source.display().to_string(),
        source_dialect: source_dialect.to_owned(),
        target: target.display().to_string(),
        slug,
        items,
        counts,
    })
}

/// One file to write: its place here, what's there now (empty for a new file) and what goes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    pub path: String,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

/// The writes a plan makes, with your choices (by source path) over its defaults. Links to moved
/// files are rewritten in everything brought in.
pub fn writes(plan: &MergePlan, choices: &BTreeMap<String, Action>) -> Result<Vec<Write>, String> {
    let source = Path::new(&plan.source);
    let target = Path::new(&plan.target);
    let chosen = |i: &Item| -> Result<Action, String> {
        match choices.get(&i.from) {
            None => Ok(i.action),
            Some(a) if *a == i.action || i.choices.contains(a) => Ok(*a),
            Some(a) => Err(format!("{}: {a:?} isn't one of its choices", i.from)),
        }
    };
    // Where each brought file lands, for the links.
    let mut moved: BTreeMap<String, String> = BTreeMap::new();
    for i in &plan.items {
        let to = match (chosen(i)?, &i.to, &i.beside) {
            (Action::Add | Action::Replace | Action::SkipIdentical, Some(to), _) => to.clone(),
            (Action::KeepBoth, _, Some(b)) => b.clone(),
            (Action::KeepYours | Action::Union, Some(to), _) => to.clone(),
            _ => continue,
        };
        moved.insert(i.from.clone(), to);
    }
    let mut out = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for i in &plan.items {
        let action = chosen(i)?;
        let dest = match (action, &i.to, &i.beside) {
            (Action::Add | Action::Replace | Action::Union, Some(to), _) => to.clone(),
            (Action::KeepBoth, _, Some(b)) => b.clone(),
            _ => continue,
        };
        if !seen.insert(dest.clone()) {
            return Err(format!("two files would go to {dest}"));
        }
        let theirs = std::fs::read(source.join(&i.from)).map_err(|e| format!("{}: {e}", i.from))?;
        let before = std::fs::read(target.join(&dest)).unwrap_or_default();
        let after = match action {
            Action::Union => {
                let yours = String::from_utf8_lossy(&before).into_owned();
                union(&yours, &String::from_utf8_lossy(&theirs))
                    .map(String::into_bytes)
                    .unwrap_or_else(|| before.clone())
            }
            _ => match String::from_utf8(theirs.clone()) {
                Ok(text) => rewrite_links(&text, &i.from, &dest, &moved).into_bytes(),
                Err(_) => theirs,
            },
        };
        if after != before {
            out.push(Write {
                path: dest,
                before,
                after,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
