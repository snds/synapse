//! What the router knows of a workspace's integrations: its `sources.lock`, and what this device
//! says about their parts (skill order spec, section 2). It turns both into what
//! [`crate::order::order`] reads.
//!
//! - **Every part is offered unless something says no:** it's off, parked, quarantined or removed
//!   in the lock; its copy isn't the one the person approved; or this device's file has it paused
//!   at the lock's version. A missing or unreadable file pauses nothing, so a cloud chat works.
//! - **A copy an integration brought in is never a workspace skill,** even while the integration is
//!   off, so a repository can't add a check or a ban by being copied.
//! - Only the parts a request could load are hashed.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sy_model::sources::integration::{self as model, PartKind, Projects, Strength, held};
use sy_model::sources::locked::Locked;
use sy_model::sources::{FILE, LockEntry, Mode, SourcesLock, content_hash};

use crate::learned::{Kind, Learned};
use crate::order::{Caller, CanAsk, Integration, Order, Part, Phrase};
use crate::words::{find, find_loose, forms, words};

/// Where the request was made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Project {
    /// A project, by id.
    Known(String),
    /// A chat outside projects.
    Outside,
    /// The caller can't say, so an integration counts as on only where it is on everywhere.
    #[default]
    Unknown,
}

/// What an app sends with a request to route. Anything left out counts as not known.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Asking {
    /// A project's id, or `outside` for a chat that isn't in one.
    pub project: Option<String>,
    pub chat: Option<String>,
    pub can_ask: CanAsk,
    /// Integration and phrase pairs this chat has corrected.
    pub set_aside: Vec<(String, String)>,
    /// The work is in an employer's repository, or one nobody could identify.
    pub employer: bool,
    /// The app enforces the limits of a clear risk, so it may have a locked part.
    pub limits: bool,
}

impl Asking {
    pub fn split(self) -> (Project, Caller) {
        let project = match self.project {
            Some(p) if p == "outside" => Project::Outside,
            Some(id) => Project::Known(id),
            None => Project::Unknown,
        };
        let caller = Caller {
            chat: self.chat,
            can_ask: self.can_ask,
            set_aside: self.set_aside,
            employer: self.employer,
            limits: self.limits,
            ..Caller::default()
        };
        (project, caller)
    }
}

/// One part of an integration the request loads, and where its files are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Loaded {
    /// `integration:part`, as the order names it.
    pub id: String,
    pub name: String,
    pub kind: String,
    /// The file or folder to read: from the workspace's root, or a full path when it's only on
    /// this device. None when it isn't here yet.
    pub path: Option<String>,
    /// Where to get the approved version from.
    pub from: String,
    /// It is a clear risk, added as a locked copy: the chat that reads it has limits.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

/// An order, with the integrations' parts it loads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Integrated {
    pub order: Order,
    pub parts: Vec<Loaded>,
    /// What an agent is told about it. The route's hints start with the same lines.
    pub lines: Vec<String>,
}

/// One line of the device's file (`usable-parts/<key>.json`).
#[derive(Debug, Clone, Deserialize)]
struct Line {
    source: Option<String>,
    item: Option<String>,
    integration: Option<String>,
    part: Option<String>,
    commit: Option<String>,
    version: Option<String>,
    hash: Option<String>,
    usable: bool,
    copy: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct DeviceFile {
    version: u32,
    parts: Vec<Line>,
}

/// A workspace's integrations, read once. The device's file is read for each request, because it
/// changes outside the workspace.
#[derive(Debug)]
pub struct Known {
    root: PathBuf,
    lock: SourcesLock,
    locked: Locked,
    /// This workspace's file and copies on this device.
    usable: PathBuf,
    copies: PathBuf,
    learned: PathBuf,
}

impl Known {
    /// Reads the lock, with this device's folder given. None when it has no integration.
    pub fn on_device(root: &Path, device: &Path, warnings: &mut Vec<String>) -> Option<Known> {
        let text = std::fs::read_to_string(root.join(FILE)).ok()?;
        let lock = match sy_model::sources::parse(&text) {
            Ok(l) => l,
            Err(e) => {
                warnings.push(e.to_string());
                return None;
            }
        };
        if lock.integrations.is_empty() {
            return None;
        }
        let key = sy_model::device::key(root);
        Some(Known {
            root: root.to_path_buf(),
            locked: Locked::read(root),
            lock,
            usable: device.join("usable-parts").join(format!("{key}.json")),
            copies: device.join("copies").join(&key),
            learned: device.join("routing-learned").join(format!("{key}.json")),
        })
    }

    fn entry(&self, p: &model::Part) -> Option<&LockEntry> {
        p.kind.item()?;
        let mut all = self.lock.entries.iter();
        all.find(|e| e.item.source == p.source && e.item.path == p.path)
    }

    /// Whether a workspace file belongs to a part an integration copied in.
    pub fn owns(&self, path: &str) -> bool {
        let parts = self.lock.integrations.iter().flat_map(|i| &i.parts);
        let copies = parts.filter_map(|p| self.entry(p)?.path.as_deref());
        copies.into_iter().any(|c| {
            let rest = path.strip_prefix(c.trim_end_matches('/'));
            rest.is_some_and(|r| r.is_empty() || r.starts_with('/'))
        })
    }

    /// The stack, top first.
    pub fn stack(&self) -> &[Vec<String>] {
        &self.lock.stack
    }

    /// An integration's name, by id.
    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        let mut all = self.lock.integrations.iter();
        all.find(|i| i.id == id).map_or(id, |i| i.name.as_str())
    }

    fn live(&self, source: &str) -> bool {
        let s = self.lock.source(source);
        s.is_some_and(|s| s.enabled && !s.muted)
    }

    fn on(&self, i: &model::Integration, project: &Project) -> bool {
        let every = i.projects == Projects::Every(model::Every::All);
        let here = match project {
            Project::Outside => i.chats,
            Project::Unknown => i.chats && every,
            Project::Known(id) => match &i.projects {
                Projects::Every(_) => every,
                Projects::Picked(ids) => ids.contains(id),
            },
        };
        i.on && here && self.live(&i.id)
    }

    fn lines(&self) -> Vec<Line> {
        let text = std::fs::read_to_string(&self.usable).unwrap_or_default();
        let file: DeviceFile = serde_json::from_str(&text).unwrap_or_default();
        if file.version == 1 {
            file.parts
        } else {
            Vec::new()
        }
    }

    /// This device's line for a part, at the version in the lock.
    fn line<'a>(&self, lines: &'a [Line], i: &str, p: &model::Part) -> Option<&'a Line> {
        let same = |a: &Option<String>, b: &Option<String>| a.is_some() && a == b;
        lines.iter().find(|l| match self.entry(p) {
            Some(e) => {
                let at = same(&l.commit, &e.commit)
                    || (e.commit.is_none() && same(&l.version, &e.version));
                l.source.as_ref() == Some(&p.source)
                    && l.item.as_ref() == Some(&p.path)
                    && at
                    && l.hash.as_ref() == Some(&e.hash)
            }
            None => {
                l.integration.as_deref() == Some(i)
                    && l.part.as_ref() == Some(&p.id)
                    && (same(&l.commit, &p.commit)
                        || (p.commit.is_none() && same(&l.version, &p.version)))
            }
        })
    }

    /// This device's own copy, when it is where the engine puts them.
    fn copy(&self, line: Option<&Line>) -> Option<PathBuf> {
        let at = Path::new(line?.copy.as_deref()?).canonicalize().ok()?;
        at.starts_with(self.copies.canonicalize().ok()?)
            .then_some(at)
    }

    /// Whether a part can be used here. Its files are hashed only when `check` says so.
    fn usable(&self, i: &str, p: &model::Part, lines: &[Line], check: bool, limits: bool) -> bool {
        let entry = self.entry(p);
        let locked = self.locked.is_locked(&self.lock, i, p);
        let taken = locked || p.kind.item().is_none() || entry.is_some_and(LockEntry::active);
        let line = self.line(lines, i, p);
        if !p.on
            || p.kind == PartKind::Hook
            || !taken
            || (held(&self.lock, p).is_some() && !(locked && limits))
            || !self.live(&p.source)
            || line.is_some_and(|l| !l.usable)
        {
            return false;
        }
        // A locked copy is only used once it is here and proven unchanged.
        if locked && self.copy(line).is_none() {
            return false;
        }
        let Some(e) = entry.filter(|_| check || locked) else {
            return true;
        };
        let (at, want) = match e.mode {
            Mode::Copy => (
                e.path.as_ref().map(|at| self.root.join(at)),
                e.copy_hash.as_ref(),
            ),
            Mode::Link => (self.copy(line), Some(&e.hash)),
        };
        match (at.filter(|a| a.exists()), want) {
            (Some(at), Some(want)) => content_hash(&at).is_ok_and(|h| h == *want),
            // A copy that isn't here is fetched, and one with no hash can't be checked.
            _ => true,
        }
    }

    /// What this device learned, as it holds for this caller's chat.
    pub fn learned(&self, caller: &Caller) -> (Learned, Caller) {
        let l = Learned::read(&self.learned);
        let mut c = caller.clone();
        let back = l.confirmed(Kind::StepBack);
        c.stepped_back
            .extend(back.map(|b| (b.item.clone(), b.phrase.clone())));
        c.answers.extend(l.answers(c.chat.as_deref()));
        c.asked |= l.asked_in(c.chat.as_deref());
        (l, c)
    }

    /// The integrations that are on here, with the parts that can be used.
    pub fn here(
        &self,
        request: &str,
        project: &Project,
        caller: &Caller,
        learned: &Learned,
    ) -> Vec<Integration> {
        let on: Vec<&model::Integration> = self
            .lock
            .integrations
            .iter()
            .filter(|i| self.on(i, project))
            .collect();
        if on.is_empty() {
            return Vec::new();
        }
        let lines = self.lines();
        on.into_iter()
            .map(|i| {
                let i = &with_learned(i, learned);
                let near = mentioned(i, request, caller);
                let parts = i.parts.iter();
                Integration {
                    id: i.id.clone(),
                    lead_when_fits: i.lead_when_fits,
                    names: i
                        .names
                        .iter()
                        .map(|n| (n.text.clone(), n.parts.clone()))
                        .collect(),
                    everyday: i.name_is_everyday_word,
                    phrases: i.phrases.iter().map(phrase).collect(),
                    not_for: i.not_for.clone(),
                    covers: i.covers.clone(),
                    parts: parts
                        .filter(|p| {
                            self.usable(&i.id, p, &lines, near.contains(&p.id), caller.limits)
                        })
                        .map(|p| Part {
                            id: p.id.clone(),
                            skill: p.kind == PartKind::Skill,
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// Where the parts an order loads are.
    pub fn loaded(&self, order: &Order) -> Vec<Loaded> {
        let lines = self.lines();
        let ids: HashSet<&str> = order.load.iter().map(String::as_str).collect();
        let mut out = Vec::new();
        for i in &self.lock.integrations {
            for p in &i.parts {
                let id = format!("{}:{}", i.id, p.id);
                if !ids.contains(id.as_str()) {
                    continue;
                }
                let entry = self.entry(p);
                let path = match entry.and_then(|e| e.path.as_ref()) {
                    Some(at) => {
                        let full = self.root.join(at);
                        let skill = full.join("SKILL.md").is_file();
                        let at = at.trim_end_matches('/');
                        full.exists().then(|| match skill {
                            true => format!("{at}/SKILL.md"),
                            false => at.to_owned(),
                        })
                    }
                    None => self.copy(self.line(&lines, &i.id, p)).map(|at| {
                        let skill = at.join("SKILL.md");
                        let at = if skill.is_file() { skill } else { at };
                        at.to_string_lossy().into_owned()
                    }),
                };
                let source = self.lock.source(&p.source);
                let at = p.commit.as_deref().or(p.version.as_deref()).unwrap_or("?");
                out.push(Loaded {
                    locked: self.locked.is_locked(&self.lock, &i.id, p),
                    id,
                    name: p.name.clone(),
                    kind: p.kind.as_str().to_owned(),
                    path,
                    from: format!(
                        "{}@{at}:{}",
                        source.map_or(p.source.as_str(), |s| s.location.as_str()),
                        p.path
                    ),
                });
            }
        }
        out.sort_by_key(|l| order.load.iter().position(|x| *x == l.id));
        out
    }
}

/// An integration with the phrases it learned. One it already has keeps the person's settings.
fn with_learned(i: &model::Integration, learned: &Learned) -> model::Integration {
    let mut out = i.clone();
    for c in learned
        .confirmed(Kind::AddPhrase)
        .filter(|c| c.item == i.id)
    {
        if out
            .phrases
            .iter()
            .any(|p| forms(&p.text) == forms(&c.phrase))
        {
            continue;
        }
        out.phrases.push(model::Phrase {
            text: c.phrase.clone(),
            strength: Strength::Strong,
            origin: model::Origin::Learned,
            parts: c.parts.clone(),
            stands_for: None,
        });
    }
    out
}

fn phrase(p: &model::Phrase) -> Phrase {
    Phrase {
        text: p.text.clone(),
        strong: p.strength == Strength::Strong,
        by_hand: p.origin == model::Origin::Person,
        parts: p.parts.clone(),
        stands_for: p.stands_for.clone(),
    }
}

/// The parts a request could load: those of each name and phrase in it, or nearly in it.
fn mentioned(i: &model::Integration, request: &str, caller: &Caller) -> BTreeSet<String> {
    let r = words(request);
    let near = |text: &str| {
        let p = forms(text);
        !find(&p, &r).is_empty() || !find_loose(&p, &r).is_empty()
    };
    let mut out = BTreeSet::new();
    for n in i.names.iter().filter(|n| near(&n.text)) {
        out.extend(n.parts.iter().cloned());
    }
    for p in &i.phrases {
        let of = p.stands_for.as_deref().unwrap_or(&p.text);
        let taught = caller.answers.iter().any(|a| {
            let means = a.means.as_ref();
            means.is_some_and(|(id, m)| *id == i.id && forms(m) == forms(of)) && near(&a.term)
        });
        if taught || near(&p.text) {
            let main = i
                .phrases
                .iter()
                .filter(|m| m.stands_for.is_none() && forms(&m.text) == forms(of));
            out.extend(main.flat_map(|m| m.parts.iter().cloned()));
        }
    }
    out
}

#[cfg(test)]
mod tests;
