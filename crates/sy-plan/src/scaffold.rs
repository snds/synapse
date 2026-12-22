//! One scaffold for new projects, skills and daily notes (Obsidian independence, item 5), so
//! making one needs no Obsidian, no Templater and no agent.
//!
//! - **The workspace's own templates** (`00-bootstrap/templates/`) are used as they are, with the
//!   five calls they make filled here: the date now (`YYYY-MM-DD` and `dddd`), the file's title,
//!   its folder, and a prompt. A call this doesn't know is refused by name, never left in a file.
//!   A workspace without templates gets the built-in ones (`templates/create/scaffold/`).
//! - **A project** gets the next number, its README, its baton and, where the workspace keeps an
//!   Active Projects list, a line there.
//! - **A skill** gets the template's frontmatter and sections, without the lines that only explain
//!   the template or name a placeholder, so nothing unfilled is left behind.
//! - **A daily note** carries the last one's open tasks. One that's already there is opened, never
//!   written over.
//!
//! Everything comes back as one proposal. Nothing is written here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use chrono::NaiveDateTime;
use regex::{Captures, Regex};
use sy_write::proposal::{Change, Proposal};

use crate::create::{SkillSpec, quoted, skill_file, title};
use crate::registry;

const DAILY: &str = include_str!("../../../templates/create/scaffold/daily-note.md");
const README: &str = include_str!("../../../templates/create/scaffold/project-readme.md");
const BATON: &str = include_str!("../../../templates/create/baton.md");
/// Where a workspace keeps its own templates.
const TEMPLATES: &str = "00-bootstrap/templates";
const PROJECTS: &str = "07-projects";
const SKILLS: &str = "03-skills";
const CONTEXT: &str = "06-context/project-context.md";
/// The workspace's own device list.
const DEVICES: &str = "02-shared-references/devices.json";
/// Where daily notes go when the workspace doesn't say.
const DAILY_FOLDER: &str = "05-artifacts/active/daily";

/// What to make.
#[derive(Debug, Clone)]
pub enum Kind {
    Project {
        title: String,
        summary: String,
        triggers: Vec<String>,
    },
    Skill {
        name: String,
        /// `foundation`, `hub`, `spoke` or `cross-cutting`.
        tier: String,
        hub: Option<String>,
        description: String,
        triggers: Vec<String>,
    },
    Daily,
}

/// Why nothing was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The template asks the person these; answer them and ask again.
    Asks(Vec<String>),
    /// What's wrong, with the field it's about first (`name: …`) when it's about one.
    Words(String),
}

impl From<String> for Refused {
    fn from(s: String) -> Refused {
        Refused::Words(s)
    }
}

fn no(words: impl Into<String>) -> Refused {
    Refused::Words(words.into())
}

#[derive(Debug)]
pub struct Made {
    /// The file to open.
    pub path: String,
    /// None when it's already there (today's note).
    pub proposal: Option<Proposal>,
}

/// What fills a template's calls.
struct Fill<'a> {
    now: NaiveDateTime,
    title: &'a str,
    folder: &'a str,
    answers: &'a BTreeMap<String, String>,
}

static CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<%[-_]?\s*(.*?)\s*[-_]?%>").unwrap());
static DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^tp\.date\.now\(\s*["'](.*?)["']\s*\)$"#).unwrap());
static PROMPT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^tp\.system\.prompt\(\s*["'](.*?)["']\s*\)$"#).unwrap());

impl Fill<'_> {
    /// The template with every call filled, or what it still needs.
    fn text(&self, template: &str) -> Result<String, Refused> {
        let mut asks = Vec::new();
        let mut unknown = None;
        let out = CALL.replace_all(template, |c: &Captures| {
            let call = &c[1];
            if let Some(d) = DATE.captures(call) {
                match &d[1] {
                    "YYYY-MM-DD" => return self.now.format("%Y-%m-%d").to_string(),
                    "dddd" => return self.now.format("%A").to_string(),
                    _ => {}
                }
            } else if let Some(q) = PROMPT.captures(call) {
                return match self.answers.get(&q[1]) {
                    Some(a) => a.clone(),
                    None => {
                        if !asks.contains(&q[1].to_owned()) {
                            asks.push(q[1].to_owned());
                        }
                        String::new()
                    }
                };
            }
            match call {
                "tp.file.title" => self.title.to_owned(),
                r#"tp.file.title.toLowerCase().replace(/ /g, "-")"# => {
                    self.title.to_lowercase().replace(' ', "-")
                }
                "tp.file.folder()" => self.folder.to_owned(),
                _ => {
                    unknown.get_or_insert_with(|| call.to_owned());
                    String::new()
                }
            }
        });
        if let Some(call) = unknown {
            return Err(no(format!(
                "The template asks for something that can't be filled here: {call}"
            )));
        }
        if !asks.is_empty() {
            return Err(Refused::Asks(asks));
        }
        Ok(out.into_owned())
    }
}

/// The workspace's own template, if it has one.
fn own(root: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(root.join(TEMPLATES).join(name))
        .ok()
        .map(|t| t.replace("\r\n", "\n"))
}

/// The answers, with the one a template asks that the app knows: which machine this is, by the name
/// the workspace's device list has for it.
pub fn machine(
    root: &Path,
    host: &str,
    mut answers: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let short = host.split('.').next().unwrap_or(host);
    let known = std::fs::read_to_string(root.join(DEVICES))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| {
            v["devices"]
                .as_array()?
                .iter()
                .filter_map(|d| d["hostnames"].as_array())
                .flatten()
                .filter_map(|h| h.as_str())
                .find(|h| h.eq_ignore_ascii_case(short))
                .map(str::to_owned)
        });
    let label = known.unwrap_or_else(|| short.to_owned());
    if label.is_empty() {
        return answers;
    }
    for name in ["daily-note.md", "project-readme.md", "skill.md"] {
        for call in CALL.captures_iter(&own(root, name).unwrap_or_default()) {
            if let Some(q) = PROMPT.captures(&call[1])
                && q[1].to_lowercase().starts_with("machine")
            {
                answers
                    .entry(q[1].to_owned())
                    .or_insert_with(|| label.clone());
            }
        }
    }
    answers
}

/// Plans making `kind` in the workspace at `root`. `answers` are the template prompts' answers.
pub fn plan(
    root: &Path,
    kind: &Kind,
    now: NaiveDateTime,
    answers: &BTreeMap<String, String>,
) -> Result<Made, Refused> {
    let fill = |title: &str, folder: &str, template: &str| {
        Fill {
            now,
            title,
            folder,
            answers,
        }
        .text(template)
    };
    match kind {
        Kind::Project {
            title,
            summary,
            triggers,
        } => project(root, title.trim(), summary.trim(), triggers, now, &fill),
        Kind::Skill {
            name,
            tier,
            hub,
            description,
            triggers,
        } => {
            let hub = hub.as_deref().map(str::trim).filter(|h| !h.is_empty());
            skill(root, name.trim(), tier, hub, description, triggers, &fill)
        }
        Kind::Daily => daily(root, now, &fill),
    }
}

/// `(title, folder, template)` to the filled text.
type Filler<'a> = &'a dyn Fn(&str, &str, &str) -> Result<String, Refused>;

fn new_file(path: &str, text: String) -> Change {
    Change::new(path, Vec::new(), text.into_bytes())
}

/// The name as a folder: lower case, words joined by hyphens.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') && c != '\'' && c != '’' {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// `key: …` in the frontmatter, set to `value`. A key the template doesn't have isn't added.
fn set(text: &str, key: &str, value: &str) -> String {
    let Some(end) = text.get(4..).and_then(|t| t.find("\n---")).map(|i| i + 5) else {
        return text.to_owned();
    };
    let mut head = String::new();
    let mut inside = false;
    for line in text[..end].split_inclusive('\n') {
        // The rest of a value that ran over several lines goes with it.
        if inside && (line.starts_with(' ') || line.starts_with("- ")) {
            continue;
        }
        inside = line.starts_with(&format!("{key}:"));
        if inside {
            head.push_str(&format!("{key}: {value}\n"));
        } else {
            head.push_str(line);
        }
    }
    head + &text[end..]
}

/// The numbered project folders: each folder's name.
fn projects(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root.join(PROJECTS))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with(['.', '_']))
        .collect();
    out.sort();
    out
}

fn numbered(folder: &str) -> Option<(u32, &str)> {
    let (n, rest) = folder.split_once('-')?;
    Some((n.parse().ok()?, rest))
}

fn project(
    root: &Path,
    name: &str,
    summary: &str,
    triggers: &[String],
    now: NaiveDateTime,
    fill: Filler,
) -> Result<Made, Refused> {
    let short = slug(name);
    if short.is_empty() {
        return Err(no("name: Give the project a name."));
    }
    let there = projects(root);
    if let Some(p) = there
        .iter()
        .find(|p| **p == short || numbered(p).is_some_and(|(_, rest)| rest == short))
    {
        return Err(no(format!("name: There's already a project at {p}.")));
    }
    let next = there
        .iter()
        .filter_map(|p| numbered(p))
        .map(|(n, _)| n + 1)
        .max()
        .unwrap_or(0);
    let folder = format!("{next:02}-{short}");
    let at = format!("{PROJECTS}/{folder}");
    let date = now.format("%Y-%m-%d").to_string();

    // The template titles a project by its folder; the name the person typed reads better.
    let mut readme = fill(
        name,
        name,
        &own(root, "project-readme.md").unwrap_or_else(|| README.to_owned()),
    )?;
    readme = set(&readme, "title", &quoted(name));
    let summary = if summary.is_empty() {
        "The goal, in a sentence or two."
    } else {
        summary
    };
    readme = readme
        .replace("One-line description of the project.", summary)
        .replace("Planning / Active / Paused / Archived", "Planning");
    if !triggers.is_empty() {
        let list: Vec<String> = triggers.iter().map(|t| quoted(t)).collect();
        readme = set(&readme, "triggers", &format!("[{}]", list.join(", ")));
        let bullets: String = triggers.iter().map(|t| format!("- {t}\n")).collect();
        if let Some(i) = readme.find("\n## Trigger words\n")
            && let Some(j) = readme[i..].find("\n- \n")
        {
            readme.replace_range(i + j + 1..i + j + 4, &bullets);
        }
    }
    let baton = BATON
        .replace("{{project}}", name)
        .replace("{{date}}", &date);

    let mut changes = vec![
        new_file(&format!("{at}/README.md"), readme),
        new_file(&format!("{at}/SESSION-STATE.md"), baton),
    ];
    if let Ok(context) = std::fs::read_to_string(root.join(CONTEXT))
        && let Some(after) = listed(&context, name, summary, &at, &date)
    {
        changes.push(Change::new(
            CONTEXT,
            context.into_bytes(),
            after.into_bytes(),
        ));
    }
    Ok(Made {
        path: format!("{at}/README.md"),
        proposal: Some(Proposal {
            title: format!("New project: {name}"),
            why: "Asked for in the app.".to_owned(),
            changes,
        }),
    })
}

/// The context file with the project first in its Active Projects list. None when it has no list.
fn listed(context: &str, name: &str, summary: &str, at: &str, date: &str) -> Option<String> {
    let head = context.find("\n## Active Projects\n")? + "\n## Active Projects\n".len();
    let end = context[head..]
        .find("\n## ")
        .map_or(context.len(), |i| head + i + 1);
    let line = format!(
        "- **{name} ({date}, new):** {summary} Live state → [handoff](../{at}/SESSION-STATE.md).\n"
    );
    let place = context[head..end].find("\n- ").map(|i| head + i + 1);
    Some(match place {
        Some(i) => format!("{}{line}{}", &context[..i], &context[i..]),
        None => {
            let body = context[..end].trim_end();
            let rest = &context[end..];
            let gap = if rest.is_empty() { "" } else { "\n" };
            format!("{body}\n\n{line}{gap}{rest}")
        }
    })
}

fn skill(
    root: &Path,
    name: &str,
    tier: &str,
    hub: Option<&str>,
    description: &str,
    triggers: &[String],
    fill: Filler,
) -> Result<Made, Refused> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name.split('-').all(|w| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        });
    if !ok {
        return Err(no("name: Use lower-case words joined by hyphens."));
    }
    if !["foundation", "hub", "spoke", "cross-cutting"].contains(&tier) {
        return Err(no(format!("There's no skill tier called {tier}.")));
    }
    let entries = registry::scan(root)?;
    let at = format!("{SKILLS}/{name}/SKILL.md");
    if entries.iter().any(|e| e.name == name) || root.join(SKILLS).join(name).exists() {
        return Err(no(format!("name: There's already a skill called {name}.")));
    }
    if let Some(h) = hub.filter(|h| !entries.iter().any(|e| e.name == *h)) {
        return Err(no(format!("hub: There's no skill called {h}.")));
    }
    if tier == "spoke" && hub.is_none() {
        return Err(no("hub: A spoke needs the hub it loads after."));
    }
    for t in triggers {
        let owner = entries
            .iter()
            .find(|e| e.triggers.iter().any(|x| x.eq_ignore_ascii_case(t)));
        if let Some(e) = owner {
            return Err(no(format!("triggers: “{t}” already loads {}.", e.name)));
        }
    }
    let words = title(name);
    let when = if triggers.is_empty() {
        name.replace('-', " ")
    } else {
        triggers.join(", ")
    };
    let description = match description.split_whitespace().collect::<Vec<_>>().join(" ") {
        d if d.is_empty() => format!("{words}. Use for {when}."),
        d => d,
    };
    let mut hub_change = None;
    let text = match own(root, "skill.md") {
        Some(template) => {
            let filled = fill(&words, name, &template)?;
            hub_change = hub.and_then(|h| linked_back(root, h, name));
            fitted(&filled, tier, hub, &description, &when)
        }
        None => {
            let text = skill_file(&SkillSpec {
                name: name.to_owned(),
                kind: tier.to_owned(),
                hub: hub.map(str::to_owned),
                level: "advanced".to_owned(),
                seniority: None,
                desc: description,
                triggers: when,
                title: None,
            });
            let written = if hub.is_some() { "spoke" } else { "hub" };
            text.replacen(
                &format!("  tier: {written}\n"),
                &format!("  tier: {tier}\n"),
                1,
            )
        }
    };
    let mut changes = vec![new_file(&at, text.clone())];
    changes.extend(hub_change);
    // A registry the app writes takes the new skill along; another tool's is that tool's to build.
    if let Some(change) = registry::with(root, name, &text)? {
        changes.push(change);
    }
    Ok(Made {
        path: at,
        proposal: Some(Proposal {
            title: format!("New skill: {name}"),
            why: "Asked for in the app.".to_owned(),
            changes,
        }),
    })
}

/// The hub's own `## Related` list with the new spoke in it: those links go both ways. None when
/// the hub keeps no such list.
fn linked_back(root: &Path, hub: &str, spoke: &str) -> Option<Change> {
    let path = format!("{SKILLS}/{hub}/SKILL.md");
    let text = std::fs::read_to_string(root.join(&path)).ok()?;
    let head = text.find("\n## Related\n")? + "\n## Related\n".len();
    let end = text[head..]
        .find("\n## ")
        .map_or(text.len(), |i| head + i + 1);
    // After the last spoke, else after the list's last line.
    let (mut spokes, mut last) = (None, None);
    let mut i = head;
    for line in text[head..end].split_inclusive('\n') {
        i += line.len();
        if line.starts_with("- spoke") {
            spokes = Some(i);
        }
        if line.starts_with("- ") {
            last = Some(i);
        }
    }
    let at = spokes.or(last)?;
    let gap = if text[..at].ends_with('\n') { "" } else { "\n" };
    let after = format!("{}{gap}- spoke → [[{spoke}]]\n{}", &text[..at], &text[at..]);
    Some(Change::new(&path, text.into_bytes(), after.into_bytes()))
}

/// A placeholder a template leaves for its reader: `<parent-hub>`, or a link to an example.
static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<[a-z][a-z0-9 -]*>|\[\[|\[[a-z], [a-z]\]").unwrap());
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->\n?").unwrap());

/// The skill template with this skill's values, and only the lines that hold for it.
fn fitted(text: &str, tier: &str, hub: Option<&str>, description: &str, triggers: &str) -> String {
    let (front, body) = match text.get(4..).and_then(|t| t.find("\n---\n")) {
        Some(i) => text.split_at(i + 4 + 5),
        None => ("", text),
    };
    let mut head = String::new();
    for line in set(front, "description", &quoted(description)).split_inclusive('\n') {
        let key = line
            .trim()
            .split_once(':')
            .map_or("", |(k, _)| k.rsplit('.').next().unwrap_or(k));
        let value = match key {
            "tier" => Some(tier),
            "triggers" => Some(triggers),
            "hub" | "prerequisites" => hub,
            _ => {
                head.push_str(line);
                continue;
            }
        };
        if let (Some(value), Some((k, _))) = (value, line.split_once(':')) {
            head.push_str(&format!("{k}: {}\n", quoted(value)));
        }
    }

    let body = COMMENT.replace_all(body, "");
    let mut out = String::new();
    for (i, part) in format!("\n{body}").split("\n## ").enumerate() {
        let (heading, rest) = part.split_once('\n').unwrap_or((part, ""));
        // The template's own name (`# Title`) and nothing of its notes on how to use it.
        if i == 0 {
            if let Some(h) = part.lines().find(|l| l.starts_with("# ")) {
                out.push_str(&format!("\n{h}\n"));
            }
            continue;
        }
        let mut kept: Vec<String> = Vec::new();
        for para in rest.split("\n\n") {
            let plain: Vec<&str> = para
                .lines()
                .filter(|l| !l.starts_with('>') && !l.starts_with("- "))
                .collect();
            let sentences: Vec<String> = sentences(&plain.join(" "))
                .into_iter()
                .filter(|s| !PLACEHOLDER.is_match(s))
                .collect();
            if !sentences.is_empty() {
                kept.push(sentences.join(" "));
            }
        }
        if heading.trim() == "Related" {
            kept.extend(hub.map(|h| format!("- hub → [[{h}]]")));
        }
        if !kept.is_empty() {
            out.push_str(&format!(
                "\n## {}\n\n{}\n",
                heading.trim(),
                kept.join("\n\n")
            ));
        }
    }
    head + &out
}

/// Prose, a sentence at a time: a stop, then a space and a capital.
fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    let bytes: Vec<(usize, char)> = text.char_indices().collect();
    for w in bytes.windows(3) {
        let ends = matches!(w[0].1, '.' | '?' | '!' | '"') && w[1].1 == ' ';
        let closed = w[0].1 != '"' || text[..w[0].0].ends_with(['.', '?', '!']);
        if ends && closed && w[2].1.is_uppercase() {
            out.push(text[from..w[1].0].trim().to_owned());
            from = w[2].0;
        }
    }
    out.push(text[from..].trim().to_owned());
    out.retain(|s| !s.is_empty());
    out
}

/// Where the workspace keeps daily notes: Obsidian's own setting when there is one.
fn daily_folder(root: &Path) -> String {
    std::fs::read_to_string(root.join(".obsidian/daily-notes.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["folder"].as_str().map(|f| f.trim_matches('/').to_owned()))
        .filter(|f| !f.is_empty() && sy_write::proposal::inside(root, f).is_ok())
        .unwrap_or_else(|| DAILY_FOLDER.to_owned())
}

/// The newest daily note before `today`, in its folder or a year's folder inside it.
fn last_daily(folder: &Path, today: &str) -> Option<String> {
    let names = |dir: &Path| -> Vec<std::path::PathBuf> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect()
    };
    let is_date = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok();
    let mut notes: BTreeMap<String, std::path::PathBuf> = BTreeMap::new();
    for p in names(folder) {
        let inner = if p.is_dir() { names(&p) } else { vec![p] };
        for p in inner {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            if p.extension().is_some_and(|e| e == "md") && is_date(stem) && stem < today {
                notes.insert(stem.to_owned(), p.clone());
            }
        }
    }
    std::fs::read_to_string(notes.pop_last()?.1).ok()
}

/// The open tasks under a note's `## Tasks`, once each, with any lines nested below them.
fn open_tasks(note: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    let mut taking = false;
    for line in note.lines() {
        if line.starts_with("## ") {
            inside = line.trim_end() == "## Tasks";
            taking = false;
        } else if inside {
            if let Some(task) = line.strip_prefix("- [ ]") {
                taking = !task.trim().is_empty() && seen.insert(task.trim().to_owned());
                if taking {
                    out.push(line.trim_end().to_owned());
                }
            } else if taking && line.starts_with([' ', '\t']) && !line.trim().is_empty() {
                out.push(line.trim_end().to_owned());
            } else {
                taking = false;
            }
        }
    }
    out
}

fn daily(root: &Path, now: NaiveDateTime, fill: Filler) -> Result<Made, Refused> {
    let today = now.format("%Y-%m-%d").to_string();
    let folder = daily_folder(root);
    let path = format!("{folder}/{}/{today}.md", now.format("%Y"));
    // One made in Obsidian sits straight in the folder.
    for at in [path.clone(), format!("{folder}/{today}.md")] {
        if root.join(&at).exists() {
            return Ok(Made {
                path: at,
                proposal: None,
            });
        }
    }
    let year = now.format("%Y").to_string();
    let mut text = fill(
        &today,
        &year,
        &own(root, "daily-note.md").unwrap_or_else(|| DAILY.to_owned()),
    )?;
    let tasks = last_daily(&root.join(&folder), &today)
        .map(|n| open_tasks(&n))
        .unwrap_or_default();
    if !tasks.is_empty() {
        let head = "### Carried forward\n";
        if let Some(i) = text.find(head).map(|i| i + head.len()) {
            let blank = text[i..].strip_prefix("- [ ]").map_or(0, |rest| {
                "- [ ]".len() + rest.find('\n').map_or(rest.len(), |n| n + 1)
            });
            text.replace_range(i..i + blank, &(tasks.join("\n") + "\n"));
        }
    }
    Ok(Made {
        path: path.clone(),
        proposal: Some(Proposal {
            title: format!("Daily note for {today}"),
            why: "Asked for in the app.".to_owned(),
            changes: vec![new_file(&path, text)],
        }),
    })
}

#[cfg(test)]
#[path = "scaffold_tests.rs"]
mod tests;
