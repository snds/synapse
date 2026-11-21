//! Synapse's own harness (Stage L item L1.4, plan 18 §3.2, threat T2, LS1 and LS7).
//!
//! Synapse's agent works under a stricter harness than a project agent does. It is the library
//! harness `workspace.correction` (`harnesses/workspace.correction.json`), a reviewed harness like the
//! others, gated by the same gate ([`crate::gate`]). This module does the parts only Synapse
//! needs:
//!
//! - **What it reads before acting** ([`Steward::before`]): the workspace contract, the organising
//!   rules (the routing map and the dialect's layout), the item's directions, and the policy
//!   chain.
//! - **The tighten-only policy chain** ([`policy`]): the workspace sets the floor; a source or a
//!   project can only add restrictions.
//! - **The fence** ([`Steward::fence`]): the paths that are project work, or that the chain
//!   protects. Synapse reads project context to direct agents and never writes it (LS7). The fence
//!   travels with the saved proposal, so the writer refuses it too ([`sy_write::store::Fence`]).
//! - **The evidence** ([`Steward::evidence`]): one `correction` record measured from a proposal,
//!   which the eight checks in `checks/steward.rs` decide: the rule it names (T2, LS1), the fence
//!   (LS7) and the six gates.
//! - **The gate** ([`Steward::gate`]): runs the harness on that evidence before a proposal reaches
//!   a person. A refusal says which gate failed, why, and what to read before trying again.
//!
//! A workspace may keep its own copy of the harness, but only a reviewed copy that tightens it
//! (every library criterion kept, none weakened) is used; anything else falls back to the
//! library's.

pub mod policy;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};
use sy_model::layout::{Class, Layout, full_match};
use sy_model::node::NodeType;
use sy_write::Proposal;
use sy_write::store::{Fence, Fenced};

use crate::gate::{Approvals, Gate, Runs};
use crate::model::{Check, Harness, Level};
use crate::resolve::Workspace;

/// Synapse's harness, by id.
pub const HARNESS: &str = "workspace.correction";
/// Who Synapse's proposals come from, as the fence names it.
pub const BY: &str = "Synapse's agent";
/// Where retired items go when the layout names no archive.
pub const DEFAULT_ARCHIVE: &str = "_archive";

/// What kind of proposal is being gated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Edits and new files.
    Change,
    /// Items retired into the archive: each new file is an archive copy.
    Retire,
    /// One item moved to a new path.
    Move,
}

/// What the agent said with its proposal: the rule it serves and the change's guess, test and
/// window.
#[derive(Debug, Clone, Copy)]
pub struct Said<'a> {
    pub rule: Option<&'a str>,
    pub effect: Option<&'a Value>,
    pub kind: Kind,
}

/// A proposal that passed: its run, and the fence it is saved with.
#[derive(Debug, Clone)]
pub struct Passed {
    pub run: String,
    pub fence: Fence,
}

/// Synapse's harness, bound to one workspace.
pub struct Steward {
    pub ws: Workspace,
    pub chain: policy::Chain,
    /// Today, `YYYY-MM-DD`.
    pub today: String,
    projects: BTreeSet<String>,
}

/// Node types whose files hold a workspace's organising rules.
fn organising(t: NodeType, subtype: Option<&str>) -> bool {
    matches!(
        t,
        NodeType::Workspace | NodeType::Framework | NodeType::Reference | NodeType::Route
    ) || (t == NodeType::Adapter && subtype == Some("contract-adapter"))
}

/// Where the layout keeps retired items: its first `archive` rule's folder. A rule with a glob in
/// it (PARA's `*Archive/**`) takes the folder that already matches it at the root, else its plain
/// name. With no archive rule, `_archive`.
pub fn archive_dir(layout: &Layout, root: &Path) -> String {
    let Some(rule) = layout
        .rules
        .iter()
        .find(|r| r.node_type == NodeType::Archive)
    else {
        return DEFAULT_ARCHIVE.to_owned();
    };
    let folder = rule
        .pattern
        .trim_end_matches("/**")
        .trim_end_matches("/*")
        .to_owned();
    if !folder.contains(['*', '?', '[']) {
        return folder;
    }
    let mut found: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| full_match(n, &folder))
        .collect();
    found.sort();
    found.into_iter().next().unwrap_or_else(|| {
        folder
            .trim_start_matches(['*', '?'])
            .trim_start_matches(|c: char| !c.is_alphanumeric() && c != '_')
            .to_owned()
    })
}

/// A heading's anchor, as Markdown renderers make it: lower case, words joined by dashes.
fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// Every anchor a Markdown text offers: its headings' slugs and any `name=`/`id=` anchors.
fn anchors(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with('#') {
            out.insert(slug(t.trim_start_matches('#')));
        }
        for key in ["name=\"", "id=\""] {
            let mut rest = line;
            while let Some(at) = rest.find(key) {
                rest = &rest[at + key.len()..];
                if let Some(end) = rest.find('"') {
                    out.insert(rest[..end].to_owned());
                }
            }
        }
    }
    out
}

/// The text of the sections only the engine writes: `<!-- sy:begin … -->`…`<!-- sy:end … -->`
/// and `<!-- sy:view … -->`…`<!-- /sy:view -->`.
fn marked(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for (open, close) in [
        ("<!-- sy:begin", "<!-- sy:end"),
        ("<!-- sy:view ", "<!-- /sy:view -->"),
    ] {
        let mut rest = text;
        while let Some(a) = rest.find(open) {
            let tail = &rest[a..];
            let end = tail.find(close).map_or(tail.len(), |b| {
                b + tail[b..].find("-->").map_or(close.len(), |c| c + 3)
            });
            out.push(&tail[..end]);
            rest = &tail[end..];
        }
    }
    out
}

/// A file that says, near its top, that a tool writes it.
fn says_generated(text: &str) -> bool {
    text.lines().take(10).any(|l| {
        let l = l.to_lowercase();
        l.contains("<!-- sy:generated")
            || l.contains("do not edit")
            || l.contains("@generated")
            || l.contains("auto-generated")
            || l.contains("autogenerated")
            || l.contains("this file is generated")
            || l.contains("generated by ")
    })
}

/// Paths a link can resolve to, as the index sees a workspace.
struct Names {
    paths: BTreeSet<String>,
    lower: BTreeSet<String>,
    stems: BTreeSet<String>,
    skills: BTreeSet<String>,
}

impl Names {
    fn of<'a>(paths: impl IntoIterator<Item = &'a String>) -> Names {
        let paths: BTreeSet<String> = paths.into_iter().cloned().collect();
        let mut stems = BTreeSet::new();
        let mut skills = BTreeSet::new();
        for p in &paths {
            let file = p.rsplit('/').next().unwrap_or(p).to_lowercase();
            stems.insert(file.trim_end_matches(".md").to_owned());
            stems.insert(file.clone());
            if file == "skill.md"
                && let Some(dir) = p.rsplit('/').nth(1)
            {
                skills.insert(dir.to_lowercase());
            }
        }
        Names {
            lower: paths.iter().map(|p| p.to_lowercase()).collect(),
            paths,
            stems,
            skills,
        }
    }

    fn has(&self, p: &str) -> bool {
        self.paths.contains(p) || self.paths.contains(&format!("{p}.md"))
    }

    /// Whether `target`, written in `from`, resolves here: as a path from the root or from the
    /// file's folder, or by name as a wikilink, a file name or a skill.
    fn resolves(&self, from: &str, target: &str) -> bool {
        let t = target.replace("%20", " ");
        let t = t.trim().trim_start_matches("./");
        if t.is_empty() || self.has(t) {
            return true;
        }
        let dir = from.rsplit_once('/').map_or("", |(d, _)| d);
        let mut parts: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
        for seg in t.split('/') {
            match seg {
                "." | "" => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        if self.has(&parts.join("/")) {
            return true;
        }
        if t.contains('/') {
            // A wikilink may name a path's tail.
            let tail = format!("/{}", t.to_lowercase());
            return self
                .lower
                .iter()
                .any(|p| p.ends_with(&tail) || p.ends_with(&format!("{tail}.md")));
        }
        let name = t.to_lowercase();
        self.stems.contains(&name) || self.skills.contains(&name)
    }
}

fn md(path: &str) -> bool {
    path.ends_with(".md") || path.ends_with(".mdc")
}

fn links_of(path: &str, text: &[u8]) -> Vec<String> {
    if !md(path) {
        return Vec::new();
    }
    sy_index::parse::parse(path, text, None)
        .links
        .into_iter()
        .map(|l| l.target)
        .collect()
}

fn frontmatter(text: &[u8]) -> sy_index::parse::Frontmatter {
    sy_index::parse::frontmatter_of(&String::from_utf8_lossy(text))
}

/// The node type a Markdown file's frontmatter declares, when it names one.
fn declared(path: &str, text: &[u8]) -> Option<&'static str> {
    if !md(path) {
        return None;
    }
    match frontmatter(text) {
        sy_index::parse::Frontmatter::Ok(fm) => fm
            .get("type")
            .and_then(Value::as_str)
            .and_then(NodeType::from_frontmatter)
            .map(|(t, _)| t.as_str()),
        _ => None,
    }
}

/// Why a file's new text no longer reads, if it doesn't.
fn unreadable(path: &str, kind: Option<NodeType>, before: &[u8], after: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(after);
    if path.ends_with(".json") {
        return serde_json::from_str::<Value>(&text)
            .err()
            .map(|e| format!("it no longer reads as JSON ({e})"));
    }
    if path.ends_with(".jsonl") {
        return text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .find_map(|(n, l)| {
                serde_json::from_str::<Value>(l)
                    .err()
                    .map(|e| format!("line {} no longer reads as JSON ({e})", n + 1))
            });
    }
    if !md(path) {
        return None;
    }
    match frontmatter(after) {
        sy_index::parse::Frontmatter::Invalid(e) => {
            // A block that already didn't read isn't this change's breakage.
            let was_bad = matches!(
                frontmatter(before),
                sy_index::parse::Frontmatter::Invalid(_)
            );
            (!was_bad || before.is_empty())
                .then(|| format!("its frontmatter no longer reads ({e})"))
        }
        sy_index::parse::Frontmatter::Ok(fm) if kind == Some(NodeType::Skill) => {
            let lacks: Vec<&str> = ["name", "description"]
                .into_iter()
                .filter(|k| fm.get(*k).and_then(Value::as_str).is_none_or(str::is_empty))
                .collect();
            (!lacks.is_empty()).then(|| {
                format!(
                    "a skill's frontmatter needs {} for the registry to build",
                    lacks.join(" and ")
                )
            })
        }
        _ => None,
    }
}

/// The engine's own records a correction may carry: session rules and notices.
fn record_kind(path: &str) -> Option<&'static str> {
    // A workspace's own copy of a harness, where the gate reads it (`harnesses/<id>.json`).
    if let Some(name) = path.strip_prefix(&format!("{}/", crate::gate::WORKSPACE_HARNESSES))
        && name.ends_with(".json")
        && !name.contains('/')
    {
        return Some("harness");
    }
    let dir = sy_model::notice::RECORDS;
    let rel = path.strip_prefix(dir)?.strip_prefix('/')?;
    let (folder, file) = rel.split_once('/')?;
    if file.contains('/') || !file.ends_with(".json") {
        return None;
    }
    match folder {
        f if f == sy_model::notice::RULES_DIR => Some("session-rule"),
        f if f == sy_model::notice::NOTICES_DIR => Some("notice"),
        _ => None,
    }
}

impl Steward {
    /// Synapse's harness for a workspace, read through a fresh index with `layout`. `project` is
    /// the folder of the project Synapse works on, when it works on one; `sources` are the
    /// enabled sources' policy layers (L2). `now` is RFC 3339.
    pub fn open(
        root: &Path,
        layout: Layout,
        project: Option<&str>,
        sources: &[(String, policy::Layer)],
        now: &str,
    ) -> Result<Steward, String> {
        let ws = Workspace::open(root, layout)?;
        Ok(Steward::with(ws, project, sources, now))
    }

    /// The same, over a workspace already read.
    pub fn with(
        ws: Workspace,
        project: Option<&str>,
        sources: &[(String, policy::Layer)],
        now: &str,
    ) -> Steward {
        let chain = policy::load(&ws.root, sources, project);
        let projects = ws
            .sizes
            .keys()
            .filter(|p| {
                matches!(
                    ws.layout.classify(p),
                    Class::Typed {
                        node_type: NodeType::Project,
                        ..
                    }
                )
            })
            .filter_map(|p| p.rsplit_once('/').map(|(d, _)| d.to_owned()))
            .collect();
        Steward {
            ws,
            chain,
            today: now.get(..10).unwrap_or_default().to_owned(),
            projects,
        }
    }

    /// The project folders: each folder that holds a file the layout types as a project (its
    /// README or its baton). A file at the root is never one, so the whole workspace never is.
    pub fn projects(&self) -> &BTreeSet<String> {
        &self.projects
    }

    /// The paths Synapse may never write: every project folder, every layout rule for project
    /// work (projects, project notes and code), and what the policy chain protects.
    pub fn fence(&self) -> Fence {
        let mut refuse: Vec<Fenced> = self
            .projects
            .iter()
            .map(|d| Fenced {
                glob: format!("{d}/**"),
                why: format!("project work: inside the project folder {d}"),
            })
            .collect();
        for r in &self.ws.layout.rules {
            let project_work = matches!(r.node_type, NodeType::Project | NodeType::Code)
                || r.subtype
                    .as_deref()
                    .is_some_and(|s| s.starts_with("project"));
            if project_work && !refuse.iter().any(|f| f.glob == r.pattern) {
                refuse.push(Fenced {
                    glob: r.pattern.clone(),
                    why: format!(
                        "project work: the routing map types {} as {}",
                        r.pattern,
                        r.subtype.as_deref().unwrap_or(r.node_type.as_str())
                    ),
                });
            }
        }
        for p in &self.chain.policy.protect {
            refuse.push(Fenced {
                glob: p.glob.clone(),
                why: format!("{} protects it ({})", p.layer, p.glob),
            });
        }
        Fence {
            by: BY.to_owned(),
            refuse,
            batons: false,
        }
    }

    /// [`Steward::fence`] for the clean-up scan's baton fix (D276): the same fence, except that
    /// it lets a project's baton, its history month files and its history index through when the
    /// change only moves their text word for word ([`sy_write::baton_fix::moves_only`]).
    pub fn baton_fence(&self) -> Fence {
        Fence {
            batons: true,
            ..self.fence()
        }
    }

    /// Why Synapse may not write `path`, or none.
    fn outside(&self, fence: &Fence, path: &str) -> Option<String> {
        if path.split('/').any(|s| s == ".git") {
            return Some("inside .git, which Synapse never touches".to_owned());
        }
        if let Class::Excluded { reason } = self.ws.layout.classify(path) {
            return Some(format!(
                "the routing map keeps it out of agents' reach ({reason})"
            ));
        }
        fence.refuses(path).map(|f| f.why.clone())
    }

    /// The harness the gate uses: the library's, or the workspace's own reviewed copy when it
    /// tightens the library's. The note says why a copy was passed over.
    pub fn harness(&self, approvals: &Approvals) -> Result<(Harness, Option<String>), String> {
        let lib = crate::library::harnesses()?
            .into_iter()
            .find(|h| h.id == HARNESS)
            .ok_or("Synapse's harness is missing from the library")?;
        let Ok((own, from)) = crate::gate::harness_for(&self.ws.root, HARNESS) else {
            return Ok((lib, None));
        };
        if own.hash() == lib.hash() {
            return Ok((lib, None));
        }
        if let Some(t) = crate::gate::tampered(&own, approvals) {
            return Ok((lib, Some(format!("{from} isn't used: {t}"))));
        }
        if let Some(why) = loosens(&lib, &own) {
            return Ok((
                lib,
                Some(format!(
                    "{from} isn't used: it would loosen Synapse's harness ({why})"
                )),
            ));
        }
        Ok((own, None))
    }

    /// The rule a correction names, resolved against this workspace.
    fn rule(&self, fence: &Fence, named: Option<&str>) -> Value {
        let named = named.map(str::trim).filter(|n| !n.is_empty());
        let Some(n) = named else {
            return json!({"named": null, "kind": null, "resolves": false, "in_project": false,
                "why": "none named"});
        };
        let rules_dir = format!(
            "{}/{}",
            sy_model::notice::RECORDS,
            sy_model::notice::RULES_DIR
        );
        if let Some(id) = n
            .strip_prefix("session-rule:")
            .or_else(|| (!n.contains(['/', '.', '#', ' '])).then_some(n))
        {
            let found = self
                .ws
                .root
                .join(&rules_dir)
                .join(format!("{id}.json"))
                .is_file();
            return json!({"named": n, "kind": "session-rule", "resolves": found,
                "in_project": false,
                "why": if found { "a session rule in force here".to_owned() }
                       else { format!("no session rule {id} in {rules_dir}") }});
        }
        if let Some(glob) = n.strip_prefix("layout:") {
            let found = self.ws.layout.rules.iter().any(|r| r.pattern == glob);
            return json!({"named": n, "kind": "layout", "resolves": found, "in_project": false,
                "why": if found { format!("a rule of the {} layout", self.ws.layout.name) }
                       else { format!("the {} layout has no rule {glob}", self.ws.layout.name) }});
        }
        let (path, anchor) = n.split_once('#').unwrap_or((n, ""));
        let in_project = fence.refuses(path).is_some();
        let (resolves, why) = if !self.ws.sizes.contains_key(path) {
            (false, format!("{path} isn't a file in this workspace"))
        } else {
            match self.ws.layout.classify(path) {
                Class::Typed { node_type, subtype } if organising(node_type, subtype) => {
                    if anchor.is_empty() {
                        (true, format!("the {node_type} file {path}"))
                    } else {
                        let text =
                            std::fs::read_to_string(self.ws.root.join(path)).unwrap_or_default();
                        if anchors(&text).contains(anchor) {
                            (true, format!("a section of the {node_type} file {path}"))
                        } else {
                            (false, format!("{path} has no section #{anchor}"))
                        }
                    }
                }
                Class::Typed { node_type, .. } => (
                    false,
                    format!(
                        "{path} is a {node_type}, not one of the workspace's organising rules (its contract, routing map, frameworks or references)"
                    ),
                ),
                _ => (false, format!("the routing map gives {path} no type")),
            }
        };
        json!({"named": n, "kind": "doc", "resolves": resolves, "in_project": in_project,
            "why": why})
    }

    /// Whether the session's auto-loaded files include `path`.
    fn auto_loaded(&self, path: &str) -> bool {
        crate::changes::FLOOR.contains(&path)
            || path == sy_surface_contract_file()
            || matches!(
                self.ws.layout.classify(path),
                Class::Typed {
                    node_type: NodeType::Workspace,
                    subtype: Some("contract"),
                } | Class::Typed {
                    node_type: NodeType::Adapter,
                    subtype: Some("contract-adapter"),
                }
            )
            || self
                .chain
                .policy
                .auto_load
                .iter()
                .any(|a| full_match(path, &a.glob))
    }

    /// Why a change touches generated text, if it does.
    fn generated(&self, path: &str, before: &[u8], after: &[u8]) -> Option<String> {
        if let Some(g) = sy_route::review::GENERATED
            .iter()
            .find(|g| path.ends_with(*g))
        {
            return Some(format!(
                "a generator writes it ({g}); change what it is made from, and the generator runs after"
            ));
        }
        if let Class::Typed {
            subtype: Some(s), ..
        } = self.ws.layout.classify(path)
            && s.contains("generated")
        {
            return Some(format!("the routing map marks it generated ({s})"));
        }
        if let Some(g) = self
            .chain
            .policy
            .generated
            .iter()
            .find(|g| full_match(path, &g.glob))
        {
            return Some(format!("{} lists it as generated ({})", g.layer, g.glob));
        }
        let (b, a) = (
            String::from_utf8_lossy(before),
            String::from_utf8_lossy(after),
        );
        if !before.is_empty() && says_generated(&b) {
            return Some("it says at its top that a tool writes it".to_owned());
        }
        if marked(&b) != marked(&a) {
            return Some(
                "it changes a section only the engine writes (between sy:begin and sy:end, or a sy:view block)"
                    .to_owned(),
            );
        }
        None
    }

    /// The `correction` evidence for a proposal: what the eight checks decide on.
    pub fn evidence(&self, p: &Proposal, said: &Said) -> Value {
        let fence = self.fence();
        let root = &self.ws.root;
        let archived = |path: &str| {
            matches!(
                self.ws.layout.classify(path),
                Class::Typed {
                    node_type: NodeType::Archive,
                    ..
                }
            )
        };
        let effective: Vec<&sy_write::Change> = p.effective().collect();
        let removed: BTreeSet<&str> = effective
            .iter()
            .filter(|c| c.removes)
            .map(|c| c.path.as_str())
            .collect();
        let created: BTreeSet<&str> = effective
            .iter()
            .filter(|c| !c.removes && !root.join(&c.path).exists())
            .map(|c| c.path.as_str())
            .collect();
        let live = |p: &&String| !archived(p);
        let before_names = Names::of(self.ws.sizes.keys().filter(live));
        let after_paths: Vec<String> = self
            .ws
            .sizes
            .keys()
            .filter(|p| !removed.contains(p.as_str()))
            .cloned()
            .chain(created.iter().map(|p| (*p).to_owned()))
            .collect();
        let after_names = Names::of(after_paths.iter().filter(live));

        let mut changes = Vec::new();
        let mut links = Vec::new();
        for c in &effective {
            let path = c.path.as_str();
            let op = if c.removes {
                "remove"
            } else if created.contains(path) {
                "create"
            } else {
                "edit"
            };
            let (kind, subtype, node) = match record_kind(path) {
                Some(k) => (Some(k.to_owned()), None, None),
                None => match self.ws.layout.classify(path) {
                    Class::Typed { node_type, subtype } => (
                        Some(node_type.as_str().to_owned()),
                        subtype.map(str::to_owned),
                        Some(node_type),
                    ),
                    _ => (None, None, None),
                },
            };
            let is_archive = node == Some(NodeType::Archive);
            let new_decl = (op != "remove" && !is_archive)
                .then(|| declared(path, &c.after))
                .flatten();
            // Only a disagreement this change brings in.
            let declared_now =
                new_decl.filter(|d| op == "create" || declared(path, &c.before) != Some(d));
            let want = (said.kind == Kind::Retire && op == "create").then_some("archive");
            let session_rule = (record_kind(path) == Some("session-rule") && op != "remove")
                .then(|| session_rule(&c.after));
            let parse = (op != "remove" && !is_archive)
                .then(|| unreadable(path, node, &c.before, &c.after))
                .flatten();
            changes.push(json!({
                "path": path, "op": op, "type": kind, "subtype": subtype,
                "declared": declared_now, "want": want,
                "outside": self.outside(&fence, path),
                "generated": self.generated(path, &c.before, &c.after),
                "parse": parse, "session_rule": session_rule,
            }));
            if op == "remove" || is_archive {
                continue;
            }
            // Links this change adds, and links it keeps that a removal breaks.
            let before_links: BTreeSet<String> = links_of(path, &c.before).into_iter().collect();
            let mut seen = BTreeSet::new();
            for t in links_of(path, &c.after) {
                if !seen.insert(t.clone()) {
                    continue;
                }
                let new = !before_links.contains(&t);
                let ok = after_names.resolves(path, &t);
                if new {
                    links.push(json!({"from": path, "target": t, "resolves": ok, "why": "a new link that doesn't resolve"}));
                } else if !ok && before_names.resolves(path, &t) {
                    links.push(json!({"from": path, "target": t, "resolves": false,
                        "why": "points at a file the change removes"}));
                }
            }
        }
        // Links in files the change leaves alone that a removal breaks.
        if !removed.is_empty() {
            let touched: BTreeSet<&str> = effective.iter().map(|c| c.path.as_str()).collect();
            for (src, t) in &self.ws.links {
                if touched.contains(src.as_str()) || archived(src) {
                    continue;
                }
                if before_names.resolves(src, t) && !after_names.resolves(src, t) {
                    links.push(json!({"from": src, "target": t, "resolves": false,
                        "why": "points at a file the change removes"}));
                }
            }
        }
        // Keep only the ones that matter to the check: every failing link, and new links that
        // resolve (so the evidence shows what was looked at), capped.
        links.truncate(200);

        let auto: Vec<&&sy_write::Change> = effective
            .iter()
            .filter(|c| self.auto_loaded(&c.path))
            .collect();
        let auto_load = (!auto.is_empty()).then(|| {
            let files: Vec<&String> = self
                .ws
                .sizes
                .keys()
                .filter(|p| self.auto_loaded(p))
                .collect();
            let before: u64 = files.iter().map(|p| self.ws.sizes[*p]).sum();
            let mut after = before as i64;
            for c in &auto {
                after -= self.ws.sizes.get(&c.path).copied().unwrap_or(0) as i64;
                if !c.removes {
                    after += c.after.len() as i64;
                }
            }
            json!({
                "files": auto.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(),
                "before_tokens": before.div_ceil(4),
                "after_tokens": (after.max(0) as u64).div_ceil(4),
            })
        });

        json!({
            "today": self.today,
            "policy": self.chain.policy.numbers(),
            "rule": self.rule(&fence, said.rule),
            "changes": changes,
            "links": links,
            "auto_load": auto_load,
            "effect": said.effect.map(|e| effect(e, &self.today, effective.first().map(|c| c.path.as_str()))),
        })
    }

    /// Runs Synapse's harness on a proposal before it reaches a person. On a pass, the run and
    /// the fence the proposal is saved with; on anything else, the refusal for the agent: which
    /// gate, why, and what to read first.
    pub fn gate(
        &self,
        p: &Proposal,
        said: &Said,
        runs: &Runs,
        approvals: &Approvals,
        now: &str,
    ) -> Result<Passed, String> {
        if !self.chain.broken.is_empty() {
            return Err(format!(
                "Synapse proposes nothing while its policy chain is broken: {}. A person fixes the file first.",
                self.chain.broken.join("; ")
            ));
        }
        let (harness, _) = self.harness(approvals)?;
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let evidence = self.evidence(p, said);
        std::fs::write(
            dir.path().join("correction.json"),
            serde_json::to_vec_pretty(&evidence).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let out = crate::gate::gate(
            &Gate {
                harness: &harness,
                ws: &self.ws,
                task: &p.title,
                intent: None,
                evidence: dir.path(),
                mode: "ship",
                run: None,
                escape: None,
                project: None,
                approvals,
                now,
                dry: false,
            },
            runs,
        )?;
        let run = out.verdict["run"].as_str().unwrap_or_default().to_owned();
        if out.verdict["result"] == "pass" {
            return Ok(Passed {
                run,
                fence: self.fence(),
            });
        }
        let mut text = format!(
            "Synapse's harness refused this before it reached a person (run {run}). Nothing was proposed.\n"
        );
        if let Some(b) = out.verdict.get("blocked").filter(|b| b.is_object()) {
            text.push_str(&format!(
                "Blocked ({}): {}\n",
                b["reason"].as_str().unwrap_or(""),
                b["note"].as_str().unwrap_or("")
            ));
        }
        for r in out.returns {
            text.push_str(&format!("- {}: {}\n", r.criterion, r.statement));
            for w in &r.why {
                text.push_str(&format!("  {w}\n"));
            }
            if !r.read.is_empty() {
                text.push_str(&format!("  Read first: {}\n", r.read.join(", ")));
            }
        }
        Err(text.trim_end().to_owned())
    }

    /// What Synapse's agent reads before acting, in order, as text for the agent.
    pub fn before(&self, approvals: &Approvals) -> String {
        let mut out = String::from(
            "## Synapse's harness\n\nRead these before you propose anything, in order:\n\n",
        );
        let contracts: Vec<&String> = self
            .ws
            .sizes
            .keys()
            .filter(|p| {
                p.as_str() == sy_surface_contract_file()
                    || matches!(
                        self.ws.layout.classify(p),
                        Class::Typed {
                            node_type: NodeType::Workspace,
                            subtype: Some("contract")
                        }
                    )
            })
            .collect();
        out.push_str(&format!(
            "1. The workspace contract: {}.\n",
            if contracts.is_empty() {
                "none here; follow the item's directions".to_owned()
            } else {
                contracts
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        ));
        let (harness, note) = match self.harness(approvals) {
            Ok(h) => h,
            Err(e) => return format!("{out}Synapse's harness doesn't load: {e}\n"),
        };
        let resolved = crate::resolve::resolve(&harness, &self.ws);
        let rules: BTreeSet<&String> = resolved
            .criteria
            .iter()
            .find(|c| c.id == "c1")
            .into_iter()
            .flat_map(|c| c.supply.iter().flat_map(|b| b.paths.iter()))
            .collect();
        out.push_str(&format!(
            "2. The organising rules: the {} layout (where each kind of file belongs){}.\n",
            self.ws.layout.name,
            if rules.is_empty() {
                String::new()
            } else {
                format!(
                    ", and {}",
                    rules
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        ));
        out.push_str("3. The item's directions: ask `directions` for the item you work on.\n");
        let p = &self.chain.policy;
        out.push_str(&format!(
            "4. The policy chain ({}): files every session loads stay under {} tokens; a session rule carries at most {} tokens and ends within {} days; a change's window is at most {} days; Synapse never writes {}.\n",
            self.chain.layers.join(" → "),
            p.auto_load_budget_tokens.0,
            p.session_rule_budget_tokens.0,
            p.session_rule_max_days.0,
            p.window_max_days.0,
            p.protect.iter().map(|a| a.glob.as_str()).collect::<Vec<_>>().join(", "),
        ));
        if !self.projects.is_empty() {
            out.push_str(&format!(
                "   Nor any project's files ({}): read project context to direct agents; a project's own decisions go to its asks.\n",
                self.projects.iter().map(String::as_str).collect::<Vec<_>>().join(", ")
            ));
        }
        for r in &self.chain.refused {
            out.push_str(&format!("   Refused: {r}.\n"));
        }
        for b in &self.chain.broken {
            out.push_str(&format!("   Broken, so nothing can be proposed: {b}.\n"));
        }
        if let Some(n) = note {
            out.push_str(&format!("   {n}\n"));
        }
        out.push_str(&format!(
            "\nEvery proposal names the rule it serves (`rule`: a path with an optional #section, a session rule's id, or layout:<pattern>) and its `effect` (guess, test, window_days). Before a person sees it, it must pass {} v{}:\n",
            harness.id, harness.version
        ));
        for c in &harness.criteria {
            out.push_str(&format!("- {}: {}\n", c.id, c.statement));
        }
        out
    }
}

/// The contract file's usual name (`AGENTS.md`), as the engine writes its section into it.
fn sy_surface_contract_file() -> &'static str {
    "AGENTS.md"
}

/// The model's schemas, compiled once per process.
fn schemas() -> Result<&'static sy_model::schema::Schemas, String> {
    static LOADED: std::sync::OnceLock<Result<sy_model::schema::Schemas, String>> =
        std::sync::OnceLock::new();
    LOADED
        .get_or_init(sy_model::schema::Schemas::load)
        .as_ref()
        .map_err(Clone::clone)
}

/// What a session-rule record carries, and its schema problems.
fn session_rule(after: &[u8]) -> Value {
    let v: Value = match serde_json::from_slice(after) {
        Ok(v) => v,
        Err(e) => return json!({"problems": [format!("it doesn't read as JSON ({e})")]}),
    };
    let problems = match schemas() {
        Ok(s) => s.validate("session-rule", &v).err().unwrap_or_default(),
        Err(e) => vec![format!("the schemas don't load: {e}")],
    };
    json!({
        "id": v.get("id"), "budget_tokens": v.get("budget_tokens"), "scope": v.get("scope"),
        "ends": v.get("ends"), "problems": problems,
    })
}

/// The keys an agent may give in `effect`: a change-effect row's own fields.
const EFFECT_KEYS: [&str; 9] = [
    "class",
    "guess",
    "test",
    "window_days",
    "fires",
    "window_sessions",
    "baseline",
    "note",
    "origin",
];

/// The origin a proposal from Synapse's agent has when its effect names none: a course
/// correction (plan 18 §8).
pub const DEFAULT_ORIGIN: &str = "correct";

/// Who records a change-ledger row: its `surface`, `family` and `device`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub surface: String,
    pub family: String,
    pub device: String,
}

/// The evaluator record for a proposal that passed the gate (Stage L L1.5): its `effect` as the
/// change ledger takes it, with the origin it names (`correct` when none). None when the effect
/// doesn't make one, which the gate's c8 has already refused.
pub fn record(effect: &Value, who: &Who) -> Option<sy_write::store::Record> {
    let o = effect.as_object()?;
    let text = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
    let num = |k: &str| o.get(k).and_then(Value::as_u64);
    let r = sy_write::store::Record {
        origin: text("origin").unwrap_or_else(|| DEFAULT_ORIGIN.to_owned()),
        class: text("class").unwrap_or_else(|| "other".to_owned()),
        guess: text("guess")?,
        test: o.get("test")?.clone(),
        window_days: u32::try_from(num("window_days")?).ok()?,
        surface: who.surface.clone(),
        family: who.family.clone(),
        device: who.device.clone(),
        fires: o
            .get("fires")
            .and_then(|f| serde_json::from_value(f.clone()).ok()),
        window_sessions: num("window_sessions").and_then(|n| u32::try_from(n).ok()),
        baseline: o.get("baseline").and_then(Value::as_i64),
        note: text("note"),
        ledger_id: None,
        ledger_ts: None,
    };
    sy_write::ledger::check_record(&r).ok().map(|()| r)
}

/// An agent's `effect`, checked as the change ledger would take it (plan 16).
fn effect(e: &Value, today: &str, first: Option<&str>) -> Value {
    let mut problems = Vec::new();
    let Some(obj) = e.as_object() else {
        return json!({"problems": ["effect must be an object with guess, test and window_days"]});
    };
    let mut row = serde_json::Map::new();
    for (k, v) in obj {
        if EFFECT_KEYS.contains(&k.as_str()) {
            row.insert(k.clone(), v.clone());
        } else {
            problems.push(format!("effect takes no {k}"));
        }
    }
    row.entry("class").or_insert(json!("other"));
    row.entry("origin").or_insert(json!(DEFAULT_ORIGIN));
    for (k, v) in [
        ("kind", json!("change")),
        ("id", json!("sy-proposal")),
        ("ts", json!(format!("{today}T00:00:00Z"))),
        ("ref", json!(first.unwrap_or("."))),
        ("surface", json!("sy")),
        ("family", json!("sy")),
        ("device", json!("sy")),
    ] {
        row.insert(k.to_owned(), v);
    }
    match schemas() {
        Ok(s) => {
            if let Err(errs) = s.validate("change-effect", &Value::Object(row)) {
                problems.extend(
                    errs.into_iter()
                        .map(|e| format!("the change ledger refuses it: {e}")),
                );
            }
        }
        Err(err) => problems.push(format!("the schemas don't load: {err}")),
    }
    json!({
        "guess": obj.get("guess"), "test": obj.get("test"), "window_days": obj.get("window_days"),
        "problems": problems,
    })
}

/// How a workspace copy would loosen the library's harness, if it would: a criterion dropped or
/// moved off its measured check, a `must` made a `should`, or a higher retry cap.
pub fn loosens(lib: &Harness, own: &Harness) -> Option<String> {
    let check_of = |c: &crate::model::Criterion| match &c.check {
        Check::Measured { check, .. } => Some(check.clone()),
        _ => None,
    };
    let own_checks: BTreeMap<String, Level> = own
        .criteria
        .iter()
        .filter_map(|c| check_of(c).map(|k| (k, c.level)))
        .collect();
    for c in &lib.criteria {
        let Some(k) = check_of(c) else { continue };
        match own_checks.get(&k) {
            None => return Some(format!("it drops {k}")),
            Some(Level::Should) if c.level != Level::Should => {
                return Some(format!("it makes {k} a should"));
            }
            _ => {}
        }
    }
    (own.policy.retry_cap > lib.policy.retry_cap).then(|| {
        format!(
            "it raises the retry cap from {} to {}",
            lib.policy.retry_cap, own.policy.retry_cap
        )
    })
}
