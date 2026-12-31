//! The filing rules: where an agent files work it can't just do, where context and memories go,
//! and how it knows an item is done (SEA-178, docs/model/filing-rules.md).
//!
//! The rules, their shared examples and their check are written in the workspace project and
//! copied here byte for byte (`templates/rules/filing/`, pinned in its `pin.json`), so they work
//! for someone who has only this app.
//!
//! - **Create** places them in every new workspace ([`place`]), with settings that name that
//!   workspace's own folders.
//! - **A workspace that already exists** gets one proposal ([`look`]): the files in [`DIR`], a
//!   record of each one's fingerprint, and a marked pointer in its contract file.
//! - **Nothing is added over a workspace's own rules.** When a file agents read already speaks
//!   about any of this, the answer is [`State::MayClash`] with the lines, and there is no
//!   proposal. Settling a clash is a later step. This looks for words, not meaning, so it holds
//!   back more often than it has to.
//! - **An edited file is never written over**, by an update or by [`remove`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sy_write::{Change, Proposal};

use crate::{Content, Plan, PlanFile, Source};

/// Where the rules live in a workspace.
pub const DIR: &str = ".sy/rules/filing";
/// What was installed: the version, and each file's fingerprint.
pub const RECORD: &str = ".sy/rules/filing/installed.json";
/// The workspace's own names, which are never part of the shared rules.
pub const SETTINGS: &str = ".sy/rules/filing/filing-settings.json";
/// The purpose of these files in a plan, as the preview says it.
pub const PURPOSE: &str = "a starter default: Where work and memories go";

const RULES: &str = include_str!("../../../templates/rules/filing/filing-rules.json");
const FILES: [(&str, &str); 5] = [
    (
        "filing-cases.jsonl",
        include_str!("../../../templates/rules/filing/filing-cases.jsonl"),
    ),
    (
        "filing-check.py",
        include_str!("../../../templates/rules/filing/filing-check.py"),
    ),
    (
        "filing-check.tool.json",
        include_str!("../../../templates/rules/filing/filing-check.tool.json"),
    ),
    ("filing-rules.json", RULES),
    (
        "filing-rules.md",
        include_str!("../../../templates/rules/filing/filing-rules.md"),
    ),
];

const BEGIN: &str = "<!-- sy:begin filing-rules -->";
const END: &str = "<!-- sy:end filing-rules -->";

/// `installed.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    rules: String,
    version: String,
    /// Each file's fingerprint as it was written, by its name in [`DIR`].
    files: BTreeMap<String, String>,
    /// The file that holds the pointer.
    pointer: String,
    /// The settings' fingerprint, when they were written with the rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settings: Option<String>,
}

/// One line that already says something about where work or memories go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// How a workspace stands with the rules this app carries.
#[derive(Debug, Clone)]
pub enum State {
    /// It has this version.
    Current { version: String },
    /// It has a newer one, from another device.
    Newer { version: String },
    /// It keeps these rules itself, at this path.
    Own { path: String },
    /// Files agents read there already speak about this. Nothing is added.
    MayClash { said: Vec<Said> },
    /// Files this app installed were changed or removed since, so an update would lose that.
    Edited { version: String, files: Vec<String> },
    /// The rules can be added, or updated.
    Ready { proposal: Proposal },
}

/// The version this app carries.
pub fn version() -> String {
    serde_json::from_str::<serde_json::Value>(RULES)
        .ok()
        .and_then(|v| v["version"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A text's fingerprint. Line endings don't count: git may change them on Windows.
fn print(text: &str) -> String {
    format!(
        "blake3:{}",
        blake3::hash(text.replace("\r\n", "\n").as_bytes()).to_hex()
    )
}

fn at(name: &str) -> String {
    format!("{DIR}/{name}")
}

fn numbers(version: &str) -> Vec<u64> {
    version.split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

fn pointer() -> String {
    format!(
        "{BEGIN}\n## Where work and memories go\n\nBefore you file work, or save context, a memory or a decision, read `{DIR}/filing-rules.md`.\n{END}\n"
    )
}

/// `text` with the pointer after everything else, in the file's own line ending.
fn with_pointer(text: &str, nl: &str) -> String {
    let block = pointer().replace('\n', nl);
    if text.is_empty() {
        block
    } else if text.ends_with(nl) {
        format!("{text}{nl}{block}")
    } else {
        format!("{text}{nl}{nl}{block}")
    }
}

/// `text` without the pointer and the blank line put before it. None when it isn't there exactly
/// as written.
fn without_pointer(text: &str, nl: &str) -> Option<String> {
    let block = pointer().replace('\n', nl);
    let (before, after) = text.split_once(&block)?;
    let before = match before.strip_suffix(&format!("{nl}{nl}")) {
        Some(b) if after.is_empty() => format!("{b}{nl}"),
        _ => before.to_owned(),
    };
    Some(before + after)
}

fn record(settings: Option<&str>, pointer: &str) -> String {
    let r = Record {
        rules: "filing-rules".to_owned(),
        version: version(),
        files: FILES
            .iter()
            .map(|(n, t)| ((*n).to_owned(), print(t)))
            .collect(),
        pointer: pointer.to_owned(),
        settings: settings.map(print),
    };
    serde_json::to_string_pretty(&r).unwrap_or_default() + "\n"
}

/// Puts the rules in a new workspace's plan, with settings that name its own folders.
pub fn place(plan: &mut Plan) {
    let has = |p: &str| plan.files.iter().any(|f| f.path == p);
    let lessons = if has("06-context/inbox/README.md") {
        "06-context/inbox/"
    } else {
        "08-knowledge/"
    };
    let settings = serde_json::to_string_pretty(&json!({
        "_about": "This workspace's own names for the filing rules. Yours to change.",
        "ruleset": "filing-rules",
        "ruleset_version": version(),
        "notes_files": ["README.md", "SESSION-STATE.md"],
        "projects_dir": "07-projects",
        "homes": {
            "project_state": "SESSION-STATE.md",
            "session": "06-context/session-log.md",
            "fact": "06-context/memory/",
            "decision": "06-context/decisions/",
            "preference": "04-preferences/user-preferences.md",
            "lesson": lessons,
        },
    }))
    .unwrap_or_default()
        + "\n";
    for f in plan.files.iter_mut().filter(|f| f.path == "AGENTS.md") {
        if let Content::Text { text } = &mut f.content {
            *text = with_pointer(text, "\n");
        }
    }
    let mut add = |path: String, text: String, reference: String| {
        plan.files.push(PlanFile {
            path,
            content: Content::Text { text },
            source: Source {
                kind: "template".to_owned(),
                reference,
            },
            purpose: Some(PURPOSE.to_owned()),
        });
    };
    for (name, text) in FILES {
        add(
            at(name),
            text.to_owned(),
            format!("templates/rules/filing/{name}"),
        );
    }
    add(
        RECORD.to_owned(),
        record(Some(&settings), "AGENTS.md"),
        "the filing rules' record".to_owned(),
    );
    add(
        SETTINGS.to_owned(),
        settings,
        "the filing rules' settings".to_owned(),
    );
}

/// A file's bytes, or none when it isn't there.
fn bytes(root: &Path, rel: &str) -> Result<Option<Vec<u8>>, String> {
    let path = sy_write::proposal::inside(root, rel).map_err(|e| e.to_string())?;
    match sy_model::text::read_capped(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{rel}: {e}")),
    }
}

fn change(root: &Path, rel: &str, text: &str) -> Result<Change, String> {
    Ok(Change::new(
        rel,
        bytes(root, rel)?.unwrap_or_default(),
        text.as_bytes().to_vec(),
    ))
}

/// Folders that hold no rules an agent follows here.
const SKIP: [&str; 7] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "_archive",
];

/// Every file in the workspace, by its path in it.
fn files(root: &Path) -> Vec<String> {
    ignore::WalkBuilder::new(root)
        .standard_filters(false)
        .filter_entry(|e| {
            e.depth() == 0
                || !(e.file_type().is_some_and(|t| t.is_dir())
                    && SKIP.contains(&e.file_name().to_string_lossy().as_ref()))
        })
        .sort_by_file_name(std::cmp::Ord::cmp)
        .build()
        .flatten()
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .filter_map(|e| {
            let rel = e.path().strip_prefix(root).ok()?;
            Some(rel.to_string_lossy().replace('\\', "/"))
        })
        .collect()
}

/// Whether an agent app reads this file as instructions.
fn instructs(path: &str) -> bool {
    let low = path.to_lowercase();
    let name = low.rsplit('/').next().unwrap_or(&low);
    matches!(
        name,
        "agents.md"
            | "agents.override.md"
            | "claude.md"
            | "claude.local.md"
            | "gemini.md"
            | "cursor.md"
            | "warp.md"
            | "conventions.md"
            | "contributing.md"
            | "llms.txt"
            | ".cursorrules"
            | ".windsurfrules"
            | ".clinerules"
            | "copilot-instructions.md"
    ) || [
        ".cursor/rules/",
        ".windsurf/rules/",
        ".claude/rules/",
        ".clinerules/",
        ".github/instructions/",
        ".sy/session-rules/",
    ]
    .iter()
    .any(|d| low.starts_with(d) || low.contains(&format!("/{d}")))
}

/// Words a rule about filing work, or about keeping context, would use.
static TOPIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(tickets?|issues?|bugs?|tasks?|to-?dos?|backlogs?|trackers?|kanban|jira|trello|asana|clickup|",
        r"memory|memories|remember|decisions?|preferences|session[ -]logs?|session[ -]state|handoffs?|hand off|",
        r"batons?|knowledge|learnings?|lessons?|changelog)\b|\bLinear\b|\bNotion\b"
    ))
    .unwrap()
});
/// A file named in a text: a link, a code span, an `@import` or a wikilink.
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\]\(([^)\s#]+)|`([^`\s]+)`|(?:^|\s)@([\w./-]+)|\[\[([^\]|#]+)").unwrap()
});

/// The files an agent reads as instructions, and the text files those name.
fn read_by_agents(root: &Path, all: &[String]) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = all.iter().filter(|p| instructs(p)).cloned().collect();
    let mut named = BTreeSet::new();
    for from in &out {
        let Ok(b) = sy_model::text::read_capped(root.join(from)) else {
            continue;
        };
        let text = String::from_utf8_lossy(&b).into_owned();
        let folder = from.rsplit_once('/').map_or("", |(d, _)| d);
        for c in NAMED.captures_iter(&text) {
            let Some(m) = c.iter().skip(1).flatten().next() else {
                continue;
            };
            let name = m.as_str().trim_start_matches("./").trim_end_matches('.');
            let beside = normal(&Path::new(folder).join(name));
            let wiki = c.get(4).map(|_| format!("{name}.md"));
            named.extend(
                all.iter()
                    .filter(|p| [".md", ".mdc", ".txt"].iter().any(|e| p.ends_with(e)))
                    .filter(|p| {
                        *p == name
                            || Path::new(p) == beside
                            || (wiki.is_some() && p.rsplit('/').next() == wiki.as_deref())
                    })
                    .cloned(),
            );
        }
    }
    out.extend(named);
    out
}

/// A relative path with its `.` and `..` worked out.
fn normal(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(n) => out.push(n),
            _ => {}
        }
    }
    out
}

/// The lines in files agents read that already speak about where work or memories go.
fn said(root: &Path, all: &[String]) -> Result<Vec<Said>, String> {
    let mut out = Vec::new();
    for path in read_by_agents(root, all) {
        // Not knowing what a file says isn't knowing that it says nothing.
        let b =
            sy_model::text::read_capped(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
        let mut ours = false;
        for (i, line) in String::from_utf8_lossy(&b).lines().enumerate() {
            // The pointer itself, in a copy that came without the rules.
            ours = (ours || line == BEGIN) && line != END;
            if !ours && line != END && TOPIC.is_match(line) {
                out.push(Said {
                    path: path.clone(),
                    line: i + 1,
                    text: line.trim().chars().take(200).collect(),
                });
            }
        }
    }
    Ok(out)
}

/// Where the workspace keeps these rules itself, if it does.
fn own(root: &Path, all: &[String]) -> Option<String> {
    all.iter()
        .filter(|p| p.ends_with("filing-rules.json") && !p.starts_with(DIR))
        .find(|p| {
            sy_model::text::read_capped(root.join(p))
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .is_some_and(|v| v["id"] == "filing-rules")
        })
        .cloned()
}

fn installed(root: &Path) -> Result<Option<Record>, String> {
    bytes(root, RECORD)?
        .map(|b| serde_json::from_slice(&b).map_err(|e| format!("{RECORD}: {e}")))
        .transpose()
}

/// Whether the file at `rel` still has the fingerprint `was`.
fn untouched(root: &Path, rel: &str, was: &str) -> Result<bool, String> {
    Ok(bytes(root, rel)?.is_some_and(|b| print(&String::from_utf8_lossy(&b)) == was))
}

/// The file the pointer goes in: the contract, or the one app file a workspace has instead.
fn pointer_file(all: &[String]) -> &'static str {
    ["AGENTS.md", "CLAUDE.md", "GEMINI.md"]
        .into_iter()
        .find(|n| all.iter().any(|p| p == n))
        .unwrap_or("AGENTS.md")
}

/// How the workspace stands, and the proposal when the rules can be added or updated. Reads only.
pub fn look(root: &Path) -> Result<State, String> {
    let all = files(root);
    match installed(root)? {
        Some(r) => update(root, &r),
        None => match own(root, &all) {
            Some(path) => Ok(State::Own { path }),
            None => add(root, &all),
        },
    }
}

fn add(root: &Path, all: &[String]) -> Result<State, String> {
    let taken: Vec<String> = all.iter().filter(|p| p.starts_with(DIR)).cloned().collect();
    if !taken.is_empty() {
        return Err(format!(
            "{DIR} already holds files with no record of where they came from: {}",
            taken.join(", ")
        ));
    }
    let said = said(root, all)?;
    if !said.is_empty() {
        return Ok(State::MayClash { said });
    }
    let file = pointer_file(all);
    let before = bytes(root, file)?.unwrap_or_default();
    let (text, enc) = sy_write::encoding::decode(&before).map_err(|e| format!("{file}: {e}"))?;
    let after = if text.contains(BEGIN) {
        before.clone()
    } else {
        sy_write::encoding::encode(&with_pointer(&text, enc.ending), enc)
    };
    let mut changes = vec![Change::new(file, before, after)];
    for (name, text) in FILES {
        changes.push(change(root, &at(name), text)?);
    }
    changes.push(change(root, RECORD, &record(None, file))?);
    Ok(State::Ready {
        proposal: Proposal {
            title: "Add rules for where work and memories go".to_owned(),
            why: format!(
                "Agents will know where to file work they can't do now, where to save what they learn, and how to tell when an item is done. Nothing agents read here covers this yet. {file} gets a short pointer; the rest goes in {DIR}."
            ),
            changes,
        },
    })
}

fn update(root: &Path, r: &Record) -> Result<State, String> {
    let ours = version();
    match numbers(&r.version).cmp(&numbers(&ours)) {
        std::cmp::Ordering::Equal => {
            return Ok(State::Current {
                version: r.version.clone(),
            });
        }
        std::cmp::Ordering::Greater => {
            return Ok(State::Newer {
                version: r.version.clone(),
            });
        }
        std::cmp::Ordering::Less => {}
    }
    let mut edited = Vec::new();
    for (name, was) in &r.files {
        if !untouched(root, &at(name), was)? {
            edited.push(at(name));
        }
    }
    // A file this version adds, where the workspace already has one of its own.
    for (name, _) in FILES {
        if !r.files.contains_key(name) && bytes(root, &at(name))?.is_some() {
            edited.push(at(name));
        }
    }
    if !edited.is_empty() {
        return Ok(State::Edited {
            version: r.version.clone(),
            files: edited,
        });
    }
    let mut changes = Vec::new();
    for (name, text) in FILES {
        changes.push(change(root, &at(name), text)?);
    }
    for name in r.files.keys() {
        if !FILES.iter().any(|(n, _)| n == name) {
            changes.push(Change::remove(
                &at(name),
                bytes(root, &at(name))?.unwrap_or_default(),
            ));
        }
    }
    // Settings written with the rules, and not changed since, follow the version. Changed ones are
    // the person's: the check then asks them to look at what's new.
    let mut settings = None;
    if let Some(was) = &r.settings
        && untouched(root, SETTINGS, was)?
    {
        let now = String::from_utf8_lossy(&bytes(root, SETTINGS)?.unwrap_or_default()).replace(
            &format!("\"ruleset_version\": \"{}\"", r.version),
            &format!("\"ruleset_version\": \"{ours}\""),
        );
        changes.push(change(root, SETTINGS, &now)?);
        settings = Some(now);
    }
    changes.push(change(
        root,
        RECORD,
        &record(settings.as_deref(), &r.pointer),
    )?);
    Ok(State::Ready {
        proposal: Proposal {
            title: "Update the rules for where work and memories go".to_owned(),
            why: format!("From version {} to {ours}.", r.version),
            changes,
        },
    })
}

/// The proposal that takes out what was installed, and the files left because they were changed
/// since. None when nothing is installed.
pub fn remove(root: &Path) -> Result<Option<(Proposal, Vec<String>)>, String> {
    let Some(r) = installed(root)? else {
        return Ok(None);
    };
    let mut changes = Vec::new();
    let mut left = Vec::new();
    let settings = r.settings.iter().map(|h| (SETTINGS.to_owned(), h));
    for (rel, was) in r.files.iter().map(|(n, h)| (at(n), h)).chain(settings) {
        match bytes(root, &rel)? {
            None => {}
            Some(b) if untouched(root, &rel, was)? => changes.push(Change::remove(&rel, b)),
            Some(_) => left.push(rel),
        }
    }
    if r.settings.is_none() && bytes(root, SETTINGS)?.is_some() {
        left.push(SETTINGS.to_owned());
    }
    if let Some(b) = bytes(root, &r.pointer)? {
        let (text, enc) =
            sy_write::encoding::decode(&b).map_err(|e| format!("{}: {e}", r.pointer))?;
        match without_pointer(&text, enc.ending) {
            // The file held nothing else: it was made for the pointer.
            Some(t) if t.is_empty() => changes.push(Change::remove(&r.pointer, b)),
            Some(t) => changes.push(Change::new(
                &r.pointer,
                b,
                sy_write::encoding::encode(&t, enc),
            )),
            None if text.contains(BEGIN) => left.push(r.pointer.clone()),
            None => {}
        }
    }
    changes.push(Change::remove(
        RECORD,
        bytes(root, RECORD)?.unwrap_or_default(),
    ));
    Ok(Some((
        Proposal {
            title: "Remove the rules for where work and memories go".to_owned(),
            why: "Takes out only what was added with them.".to_owned(),
            changes,
        },
        left,
    )))
}

#[cfg(test)]
#[path = "filing_tests.rs"]
mod tests;
