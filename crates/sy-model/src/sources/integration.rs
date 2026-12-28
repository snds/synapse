//! Integrations: a repository a person added, as the lock keeps it (plan "GitHub repos as
//! integrations", 2026-12-27).
//!
//! - An [`Integration`] is one choice a person made: this repository, these parts of it, on here,
//!   with these permissions. Its files are adopted items like any others: their pins are lock
//!   entries, and the repositories they come from are sources.
//! - **A part that isn't a file** (a command-line tool, a package, a connection, docs) has no
//!   entry. Its pin is the commit it was read at, and the newest version its
//!   registry had that day.
//! - **Nothing unpicked reaches an agent.** An item in an integration's source that isn't one of
//!   its parts, or whose part is off, is off (`sy_index::sources`), so an update can't bring in a
//!   new skill by itself.
//! - **Projects are named by id,** never by title: the lock can be in a public repository.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{ItemKind, SourcesLock};

/// What an agent would use a part as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PartKind {
    Skill,
    Agent,
    Command,
    Rule,
    Docs,
    Examples,
    /// A command it can run.
    Tool,
    /// A package it can build with.
    Package,
    /// A live service or MCP server.
    Connection,
    Hook,
}

/// What using a part does, from least to most: the four permission groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    Reads,
    Changes,
    Runs,
    Sends,
}

impl PartKind {
    /// The part's kind as the schema writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            PartKind::Skill => "skill",
            PartKind::Agent => "agent",
            PartKind::Command => "command",
            PartKind::Rule => "rule",
            PartKind::Docs => "docs",
            PartKind::Examples => "examples",
            PartKind::Tool => "tool",
            PartKind::Package => "package",
            PartKind::Connection => "connection",
            PartKind::Hook => "hook",
        }
    }

    pub fn group(self) -> Group {
        match self {
            PartKind::Skill
            | PartKind::Agent
            | PartKind::Command
            | PartKind::Rule
            | PartKind::Docs
            | PartKind::Examples => Group::Reads,
            PartKind::Tool | PartKind::Package | PartKind::Hook => Group::Runs,
            // What a server does isn't known until it is asked, so it starts where it is asked first.
            PartKind::Connection => Group::Sends,
        }
    }

    /// The kind of item its files are adopted as. None for a part that is only pinned.
    pub fn item(self) -> Option<ItemKind> {
        match self {
            PartKind::Skill => Some(ItemKind::Skill),
            PartKind::Agent => Some(ItemKind::Agent),
            PartKind::Command => Some(ItemKind::Command),
            PartKind::Rule => Some(ItemKind::Rule),
            _ => None,
        }
    }
}

/// Whether an agent may use something without asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    Always,
    AskFirst,
    Never,
}

/// The permission for each group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    pub reads: Permission,
    pub changes: Permission,
    pub runs: Permission,
    pub sends: Permission,
}

impl Default for Permissions {
    fn default() -> Self {
        Permissions {
            reads: Permission::Always,
            changes: Permission::AskFirst,
            runs: Permission::AskFirst,
            sends: Permission::AskFirst,
        }
    }
}

impl Permissions {
    pub fn of(&self, group: Group) -> Permission {
        match group {
            Group::Reads => self.reads,
            Group::Changes => self.changes,
            Group::Runs => self.runs,
            Group::Sends => self.sends,
        }
    }
}

/// The projects it is on in: every one, none, or the ones picked, by id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Projects {
    Every(Every),
    Picked(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Every {
    All,
    None,
}

/// When an agent using it reviews, in the background, the work it was called for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Review {
    Off,
    #[default]
    OncePerProject,
    OncePerChat,
}

/// A part the person took out of use after its source changed (Sean, 2026-12-27). It is in the lock,
/// so every device and cloud chat follows it. Restoring a part takes the mark away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Held {
    /// Its copy stays, and nothing loads or runs it.
    Quarantined,
    /// Its copy is gone. The record stays, so a later version never comes back as a new part.
    Removed,
}

/// One part a person can switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// Its name in the integration, such as `skill-openui`. It stays the same across updates.
    pub id: String,
    pub kind: PartKind,
    pub name: String,
    pub on: bool,
    /// The source it is in.
    pub source: String,
    /// Its folder or file there. For a skill, agent, command or rule this is the item's key, and
    /// its pin is that item's entry.
    pub path: String,
    /// Where it is published: `npm:<name>` or `pypi:<name>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The commit it was read at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub licence: String,
    /// Its own permission, when it isn't its group's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<Permission>,
    /// The day the person kept this version: a local fork, offered no updates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
    /// Out of use, for a part with no lock entry. A part with one has it there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Held>,
}

/// One repository a person added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Integration {
    /// The id of the source it was added from.
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The day it was added, `YYYY-MM-DD`.
    pub added: String,
    pub on: bool,
    pub projects: Projects,
    /// On in chats outside projects.
    pub chats: bool,
    pub review: Review,
    pub permissions: Permissions,
    pub parts: Vec<Part>,
}

impl Integration {
    /// What an agent may do with this part.
    pub fn permission(&self, part: &Part) -> Permission {
        part.permission
            .unwrap_or_else(|| self.permissions.of(part.kind.group()))
    }

    /// Every source its parts are in, and its own.
    pub fn sources(&self) -> BTreeSet<&str> {
        let own = std::iter::once(self.id.as_str());
        own.chain(self.parts.iter().map(|p| p.source.as_str()))
            .collect()
    }
}

/// Whether the person took this part out of use: its entry says so, or its own record when it has
/// none.
pub fn held(lock: &SourcesLock, p: &Part) -> Option<Held> {
    let entry = p.kind.item().and_then(|_| {
        let mut all = lock.entries.iter();
        all.find(|e| e.item.source == p.source && e.item.path == p.path)
    });
    entry.and_then(|e| e.held).or(p.held)
}

/// Whether an item was adopted as part of an integration: its integration checks it, and asks
/// about its changes.
pub fn is_part(lock: &SourcesLock, source: &str, path: &str) -> bool {
    let mut parts = lock.integrations.iter().flat_map(|i| &i.parts);
    parts.any(|p| p.kind.item().is_some() && p.source == source && p.path == path)
}

/// Whether integrations leave this item on: none when they have no say, because none holds its
/// source, or it was adopted on its own. When two hold it, one that has it on is enough.
pub fn item_on(lock: &SourcesLock, source: &str, path: &str) -> Option<bool> {
    let mut holds = false;
    let mut picked = false;
    for i in &lock.integrations {
        holds |= i.sources().contains(source);
        for p in &i.parts {
            if p.kind.item().is_some() && p.source == source && p.path == path {
                picked = true;
                if i.on && p.on && held(lock, p).is_none() {
                    return Some(true);
                }
            }
        }
    }
    let adopted = || {
        let mut all = lock.entries.iter();
        all.any(|e| e.item.source == source && e.item.path == path && e.active())
    };
    (picked || (holds && !adopted())).then_some(false)
}

/// What a lock's integrations get wrong: two with one id, two parts with one id, or a source the
/// lock doesn't have.
pub(super) fn problems(lock: &SourcesLock) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (n, i) in lock.integrations.iter().enumerate() {
        let at = format!("integration {} ({})", n + 1, i.id);
        if !seen.insert(i.id.as_str()) {
            out.push(format!("{at}: another integration already has this id"));
        }
        if i.id == "workspace" {
            out.push(format!("{at}: that id stands for the workspace itself"));
        }
        for s in i.sources() {
            if lock.source(s).is_none() {
                out.push(format!("{at}: {s} isn't a connected source"));
            }
        }
        let mut parts = BTreeSet::new();
        for p in &i.parts {
            if !parts.insert(p.id.as_str()) {
                out.push(format!("{at}: two parts are named {}", p.id));
            }
        }
    }
    out
}
