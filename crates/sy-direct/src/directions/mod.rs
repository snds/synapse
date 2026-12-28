//! Directions (Stage L item L3.4; plan 18 §5.2; D235): for a skill, tool, project or any workspace
//! item, what an agent should read, in what order, and how deep (`direction.schema.json`).
//!
//! - **Summaries keep it cheap.** A step an agent reads only for context (a skill that loads
//!   before the one asked about) is read at **L1** when its summary is fresh and cheaper than its
//!   file. The item itself, and any step without a fresh summary, is read in full.
//! - **Each step carries a hash** (`sha256:`, the one index's content hash). A file that moved or
//!   changed then fails [`routes::verify`] (the `directions.stale` check, X8) instead of sending an
//!   agent to the wrong place.
//! - **Two ways to read them.** [`for_item`] and [`for_request`] answer one question (the MCP
//!   `directions` tool, the chat's packer, SY-31). [`routes`] writes them into generated route
//!   files, one small file per item, that any surface reads with no Synapse running. Route files are
//!   written only through `sy-write` proposals.
//!
//! Reference: `docs/model/directions.md`.

pub mod routes;

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sy_index::{FileRow, IndexItem};
use sy_model::sources::{ItemKind, ItemRef, SourceKind};

use crate::summaries::{self, SummaryEntry};

/// About how many bytes make a token, as the chat's packer counts them.
pub const BYTES_PER_TOKEN: u64 = 4;

/// How far to read a step.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS,
)]
#[serde(rename_all = "lowercase")]
#[ts(export, rename = "DirectionDepth")]
pub enum Depth {
    /// The L0 line from the item's folder's summaries file.
    L0,
    /// The L1 overview from the item's folder's summaries file.
    L1,
    /// The whole file.
    #[default]
    Full,
}

/// One step of a direction: a file (or, at L0 and L1, an item whose summary is read) and the hash
/// it had when the direction was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "DirectionStep")]
pub struct Step {
    /// Relative to the workspace root. At L0 or L1 it is the item, read from its folder's
    /// `_summaries.json`; in full it is always a file.
    pub path: String,
    /// `sha256:` and 64 hex characters: the path's content hash when the direction was made.
    pub hash: String,
    #[serde(default)]
    pub depth: Depth,
    /// About how many tokens the step costs at that depth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// One item's ordered read path (`direction.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Direction {
    #[ts(type = "{ source: string; path: string; kind?: string; name?: string }")]
    pub item: ItemRef,
    pub steps: Vec<Step>,
    /// When it was made (RFC 3339).
    pub generated: String,
}

impl Direction {
    /// About how many tokens following it costs.
    pub fn tokens(&self) -> u64 {
        self.steps.iter().filter_map(|s| s.tokens).sum()
    }
}

/// A direction with the summaries its L0 and L1 steps read, for an answer that carries them
/// (the MCP tool, the packer, SY-31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ItemDirections {
    pub direction: Direction,
    /// The text each L0 or L1 step reads, by its path.
    pub summaries: BTreeMap<String, String>,
    /// Steps named (by a load chain) but not in the workspace.
    pub missing: Vec<String>,
}

/// What directions are made from, read once.
pub struct Inputs<'a> {
    pub root: &'a Path,
    /// The one index's items (only the workspace's are used).
    pub items: &'a [IndexItem],
    /// The index's files: for projects (a folder holding a file typed `project`) and plain paths.
    pub files: &'a [FileRow],
    /// The router's load chains.
    pub router: &'a sy_route::Router,
}

/// The kinds that get a direction in the route files (plan 18 §5.2: a tool, skill, harness or
/// project). Any item gets one from [`for_item`].
pub const ROUTED: [ItemKind; 3] = [ItemKind::Skill, ItemKind::Tool, ItemKind::Project];

fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(summaries::SELF, |(p, _)| p)
}

fn base(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(rel, |(_, b)| b)
}

/// A file's or folder's content hash on disk, as the index and `sources.lock` keep it.
pub fn hash_of(root: &Path, rel: &str) -> Option<String> {
    let path = sy_write::proposal::inside(root, rel).ok()?;
    sy_model::sources::content_hash(&path).ok()
}

fn file_tokens(root: &Path, rel: &str) -> u64 {
    std::fs::metadata(root.join(rel)).map_or(0, |m| m.len().div_ceil(BYTES_PER_TOKEN))
}

fn text_tokens(s: &str) -> u64 {
    (s.len() as u64).div_ceil(BYTES_PER_TOKEN)
}

/// A workspace project: a folder holding a file the layout types as a project (its baton or its
/// README).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub folder: String,
    /// Batons first, then the other project files, each in path order.
    pub files: Vec<String>,
}

/// The workspace's projects, from the index's files.
pub fn projects(files: &[FileRow]) -> Vec<Project> {
    let mut by: BTreeMap<&str, (Vec<&str>, Vec<&str>)> = BTreeMap::new();
    for f in files
        .iter()
        .filter(|f| f.class != "excluded" && f.node_type.as_deref() == Some("project"))
    {
        let folder = parent(&f.path);
        if folder == summaries::SELF {
            continue;
        }
        let e = by.entry(folder).or_default();
        if f.subtype.as_deref() == Some("baton") {
            e.0.push(&f.path);
        } else {
            e.1.push(&f.path);
        }
    }
    by.into_iter()
        .map(|(folder, (mut batons, mut rest))| {
            batons.sort_unstable();
            rest.sort_unstable();
            Project {
                folder: folder.to_owned(),
                files: batons.into_iter().chain(rest).map(str::to_owned).collect(),
            }
        })
        .collect()
}

/// The workspace's items and summaries, ready to make directions.
pub struct Directory<'a> {
    pub inputs: Inputs<'a>,
    by_path: BTreeMap<&'a str, &'a IndexItem>,
    skills_by_name: BTreeMap<&'a str, &'a IndexItem>,
    projects: Vec<Project>,
    /// Each folder's summaries, read once.
    summaries: std::cell::RefCell<BTreeMap<String, BTreeMap<String, SummaryEntry>>>,
}

/// What [`Directory::resolve`] found for a name or path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target<'a> {
    Item(&'a IndexItem),
    Project(Project),
    /// An indexed file that isn't an item: it is its own one step.
    File(String),
}

impl<'a> Directory<'a> {
    pub fn new(inputs: Inputs<'a>) -> Directory<'a> {
        let ws = || {
            inputs
                .items
                .iter()
                .filter(|i| i.source_kind == SourceKind::Workspace)
        };
        let by_path = ws().map(|i| (i.path.as_str(), i)).collect();
        let mut skills_by_name = BTreeMap::new();
        for i in ws().filter(|i| i.kind == ItemKind::Skill) {
            skills_by_name.entry(i.name.as_str()).or_insert(i);
        }
        Directory {
            projects: projects(inputs.files),
            inputs,
            by_path,
            skills_by_name,
            summaries: Default::default(),
        }
    }

    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    /// The workspace items that get a direction in the route files, in path order: skills, tools
    /// and projects.
    pub fn routed(&self) -> Vec<Target<'a>> {
        let mut out: Vec<Target> = self
            .by_path
            .values()
            .filter(|i| ROUTED.contains(&i.kind))
            .map(|i| Target::Item(i))
            .collect();
        out.extend(self.projects.iter().cloned().map(Target::Project));
        out.sort_by(|a, b| target_path(a).cmp(target_path(b)));
        out
    }

    /// An item named by its path (or a file inside a skill, or a project's file), a skill's name,
    /// or any indexed file.
    pub fn resolve(&self, name: &str) -> Option<Target<'a>> {
        let rel = name.trim().trim_end_matches('/');
        if rel.is_empty() {
            return None;
        }
        if let Some(i) = self.by_path.get(rel) {
            return Some(Target::Item(i));
        }
        if let Some(p) = self
            .projects
            .iter()
            .find(|p| p.folder == rel || p.files.iter().any(|f| f == rel))
        {
            return Some(Target::Project(p.clone()));
        }
        if let Some(i) = self.skills_by_name.get(rel) {
            return Some(Target::Item(i));
        }
        // A file inside a skill (its SKILL.md, say) is the skill.
        let mut p = parent(rel);
        while p != summaries::SELF {
            if let Some(i) = self.by_path.get(p).filter(|i| i.kind == ItemKind::Skill) {
                if rel == format!("{p}/SKILL.md") {
                    return Some(Target::Item(i));
                }
                break;
            }
            p = parent(p);
        }
        self.inputs
            .files
            .iter()
            .find(|f| f.path == rel && f.class != "excluded")
            .map(|f| Target::File(f.path.clone()))
    }

    /// The item's fresh summary, when it has one: its entry in its folder's file, written from
    /// the hash the item has now.
    fn summary(&self, item: &IndexItem) -> Option<SummaryEntry> {
        let hash = item.hash.as_deref()?;
        let folder = parent(&item.path);
        let mut cache = self.summaries.borrow_mut();
        let entries = cache.entry(folder.to_owned()).or_insert_with(|| {
            summaries::read(self.inputs.root, folder)
                .ok()
                .flatten()
                .map(|(f, _)| {
                    f.summaries
                        .into_iter()
                        .map(|e| (e.item.clone(), e))
                        .collect()
                })
                .unwrap_or_default()
        });
        entries
            .get(base(&item.path))
            .filter(|e| e.source_hash == hash)
            .cloned()
    }

    /// The file a skill is read from: its `SKILL.md`.
    fn skill_file(&self, item: &IndexItem) -> String {
        format!("{}/SKILL.md", item.path)
    }

    /// The skill a load chain names: by the registry's path for it, else by its name.
    fn skill_named(&self, name: &str) -> Option<&'a IndexItem> {
        self.inputs
            .router
            .skill_path(name)
            .and_then(|p| self.by_path.get(parent(p)).copied())
            .or_else(|| self.skills_by_name.get(name).copied())
    }

    /// A step that reads a whole file, or none when it isn't in the workspace.
    fn full(&self, rel: &str, why: &str) -> Option<Step> {
        let root = self.inputs.root;
        if !root.join(rel).is_file() {
            return None;
        }
        Some(Step {
            path: rel.to_owned(),
            hash: hash_of(root, rel)?,
            depth: Depth::Full,
            tokens: Some(file_tokens(root, rel)),
            why: Some(why.to_owned()),
        })
    }

    /// The person's note on a skill, read right after its `SKILL.md` (SEA-155, D291); none when
    /// they have none.
    fn note(&self, skill_file: &str) -> Option<Step> {
        self.full(
            &sy_model::skill_note::of(skill_file)?,
            "how that skill should work here: it wins where the two differ",
        )
    }

    /// A step read only for context: the cheaper of the item's L1 (when its summary is fresh) and
    /// its file in full. A file no larger than its summary as read (the text under the item's
    /// path) is read whole, since the summary would cost more and say less. The text an L1 step
    /// reads goes in `summaries`.
    fn context(
        &self,
        item: &IndexItem,
        why: &str,
        summaries: &mut BTreeMap<String, String>,
    ) -> Option<Step> {
        let file = if item.kind == ItemKind::Skill {
            self.skill_file(item)
        } else {
            item.path.clone()
        };
        let whole = self.full(&file, why);
        if let (Some(s), Some(hash)) = (self.summary(item), item.hash.as_ref()) {
            let text = format!("L0: {}\nL1: {}", s.l0, s.l1);
            let tokens = text_tokens(&text);
            // As read, a summary comes under its item's path (in the answer's and the route
            // file's `summaries`), so that counts toward it too.
            let read = text_tokens(&item.path) + tokens;
            if whole
                .as_ref()
                .is_some_and(|w| w.tokens.unwrap_or(u64::MAX) <= read)
            {
                return whole;
            }
            summaries.insert(item.path.clone(), text);
            return Some(Step {
                path: item.path.clone(),
                hash: hash.clone(),
                depth: Depth::L1,
                tokens: Some(tokens),
                why: Some(why.to_owned()),
            });
        }
        whole
    }

    /// One skill's load chain as steps: what loads before it at L1, then the skill in full.
    fn skill_steps(
        &self,
        item: &IndexItem,
        out: &mut Vec<Step>,
        summaries: &mut BTreeMap<String, String>,
        missing: &mut Vec<String>,
    ) {
        let router = self.inputs.router;
        for name in router.load_chain(&item.name) {
            if name == item.name {
                continue;
            }
            match self
                .skill_named(&name)
                .and_then(|a| self.context(a, "loads before it", summaries))
            {
                Some(s) => out.push(s),
                None => missing.push(name),
            }
        }
        match self.full(&self.skill_file(item), "the skill itself") {
            Some(s) => out.push(s),
            None => missing.push(self.skill_file(item)),
        }
        out.extend(self.note(&self.skill_file(item)));
    }

    /// The direction for one target, made at `now`.
    pub fn direction(&self, target: &Target, now: &str) -> ItemDirections {
        let mut steps = Vec::new();
        let mut summaries = BTreeMap::new();
        let mut missing = Vec::new();
        let item = match target {
            Target::Item(i) => {
                if i.kind == ItemKind::Skill {
                    self.skill_steps(i, &mut steps, &mut summaries, &mut missing);
                } else {
                    match self.full(&i.path, "the item itself") {
                        Some(s) => steps.push(s),
                        None => missing.push(i.path.clone()),
                    }
                }
                ItemRef {
                    source: i.source.clone(),
                    path: i.path.clone(),
                    kind: Some(i.kind),
                    name: Some(i.name.clone()),
                }
            }
            Target::Project(p) => {
                for (n, f) in p.files.iter().enumerate() {
                    let why = if n == 0 {
                        "where the project stands: start here"
                    } else {
                        "what the project is"
                    };
                    steps.extend(self.full(f, why));
                }
                ItemRef {
                    source: "workspace".to_owned(),
                    path: p.folder.clone(),
                    kind: Some(ItemKind::Project),
                    name: Some(base(&p.folder).to_owned()),
                }
            }
            Target::File(f) => {
                steps.extend(self.full(f, "the item itself"));
                ItemRef {
                    source: "workspace".to_owned(),
                    path: f.clone(),
                    kind: None,
                    name: None,
                }
            }
        };
        dedup(&mut steps);
        ItemDirections {
            direction: Direction {
                item,
                steps,
                generated: now.to_owned(),
            },
            summaries,
            missing,
        }
    }
}

/// The workspace path a target answers to: an item's path, a project's folder or a file.
pub fn target_path<'b>(t: &'b Target) -> &'b str {
    match t {
        Target::Item(i) => &i.path,
        Target::Project(p) => &p.folder,
        Target::File(f) => f,
    }
}

/// Each path once, at its first place.
fn dedup(steps: &mut Vec<Step>) {
    let mut seen = std::collections::BTreeSet::new();
    steps.retain(|s| seen.insert(s.path.clone()));
}

/// `directions(item)`: an item's path, a skill's name, a project or any indexed file. None when
/// nothing in the workspace answers to it.
pub fn for_item(inputs: Inputs, item: &str, now: &str) -> Result<ItemDirections, String> {
    let d = Directory::new(inputs);
    let target = d
        .resolve(item)
        .ok_or_else(|| format!("No directions for {item}: nothing in the workspace answers it"))?;
    let out = d.direction(&target, now);
    if out.direction.steps.is_empty() {
        return Err(format!(
            "No directions for {item}: none of its files is in the workspace"
        ));
    }
    Ok(out)
}

/// A step for an integration's part whose copy is kept on this device, outside the workspace. The
/// router found it by its hash, so it's read where it is.
fn copy_step(at: &str, why: &str) -> Option<Step> {
    let path = Path::new(at);
    if !path.is_absolute() || !path.is_file() {
        return None;
    }
    Some(Step {
        path: at.to_owned(),
        hash: sy_model::sources::content_hash(path).ok()?,
        depth: Depth::Full,
        tokens: Some(file_tokens(Path::new(""), at)),
        why: Some(why.to_owned()),
    })
}

/// `directions(request)`: the skills a request loads, foundations first. A skill the request
/// matched is read in full; one that only loads before it is read at L1 when its summary is fresh
/// and cheaper than its file.
pub fn for_request(inputs: Inputs, request: &str, now: &str) -> Result<ItemDirections, String> {
    let route = inputs.router.route(request);
    let set = route.load_set;
    let parts = route.integrated.map_or_else(Vec::new, |i| i.parts);
    let d = Directory::new(inputs);
    let mut steps = Vec::new();
    let mut summaries = BTreeMap::new();
    let mut missing = Vec::new();
    for name in &set.load {
        // An integration's part is read where its copy is. Tools and docs have no file to read.
        if let Some(p) = parts.iter().find(|p| p.id == *name) {
            let why = "its integration fits the request";
            let at = p.path.as_deref().filter(|_| p.kind == "skill");
            match at.and_then(|at| d.full(at, why).or_else(|| copy_step(at, why))) {
                Some(s) => steps.push(s),
                None => missing.push(at.unwrap_or(&p.from).to_owned()),
            }
            continue;
        }
        let own = format!("03-skills/{name}/SKILL.md");
        let Some(path) = set.paths.iter().find(|p| **p == own) else {
            continue;
        };
        let matched = set.matched.contains(name);
        let step = match d.skill_named(name) {
            Some(i) if matched => d.full(&d.skill_file(i), "the request loads it"),
            Some(i) => d.context(i, "loads before what the request loads", &mut summaries),
            None => d.full(path, "the request loads it"),
        };
        match step {
            Some(s) => steps.push(s),
            None => missing.push(path.clone()),
        }
        // A skill that only loads before it may be read as a summary; its note is for doing the
        // work, so it comes with the skills the request matched.
        if matched {
            steps.extend(d.note(path));
        }
    }
    dedup(&mut steps);
    if steps.is_empty() {
        return Err(format!(
            "No directions for {request}: nothing in the workspace answers it"
        ));
    }
    Ok(ItemDirections {
        direction: Direction {
            item: ItemRef {
                source: "workspace".to_owned(),
                path: summaries::SELF.to_owned(),
                kind: None,
                name: Some(request.to_owned()),
            },
            steps,
            generated: now.to_owned(),
        },
        summaries,
        missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_kept_on_this_device_is_read_where_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("SKILL.md");
        std::fs::write(&at, "# OpenUI\n").unwrap();
        let step = copy_step(&at.display().to_string(), "fits").unwrap();
        assert_eq!(step.depth, Depth::Full);
        assert!(!step.hash.is_empty() && step.tokens > Some(0));
        assert!(copy_step("SKILL.md", "fits").is_none());
        assert!(copy_step(&dir.path().join("gone.md").display().to_string(), "fits").is_none());
    }
}
