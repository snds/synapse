//! Binding a harness's supply to one workspace (Stage H item 3).
//!
//! A selector names a role in the model; resolving turns it into the files that fill that role
//! here. Everything is read from the index (each file's type and parsed frontmatter, in every
//! dialect) and the router (knowledge hints and the knowledge index's triggers), so the same
//! harness lands on Sean's workspace, on a generated one and on an imported one.
//!
//! - **Skills** carry their place in frontmatter, at the top (Sean's workspace) or under
//!   `metadata` (model v1): `tier` (a generated workspace says `kind`), `hub`, `domain`, `area`,
//!   `prerequisites`, `triggers`.
//! - **An area finds its hub** by the model's domain areas, then a hub's own `area`, then a hub
//!   whose triggers or name carry the harness's area words (its `scope.terms`).
//! - **Every selector ends in one state:** resolved, a gap (the criterion is at risk and the brief
//!   says so), task-bound (`intent`) or project-bound (`values`). Nothing errors, and the output is
//!   sorted, so the same workspace and harness give the same resolution.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use sy_index::Index;
use sy_model::layout::Layout;
use sy_route::Router;

use crate::model::{Harness, Selector};

/// A skill as resolution sees it.
#[derive(Debug, Clone)]
pub(crate) struct Skill {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) tier: Option<String>,
    pub(crate) hub: Option<String>,
    pub(crate) domain: Option<String>,
    pub(crate) area: Option<String>,
    pub(crate) prerequisites: Vec<String>,
    pub(crate) words: Vec<String>,
    /// Its description, for matching a spoke's topic: a spoke's triggers name the request, its
    /// description often names the method ("OCR", "typography").
    pub(crate) about: String,
}

/// Any other node a selector can land on: knowledge, a framework, a reference.
#[derive(Debug, Clone)]
pub(crate) struct Doc {
    pub(crate) path: String,
    pub(crate) kind: String,
    pub(crate) words: Vec<String>,
    pub(crate) domains: Vec<String>,
    pub(crate) governs: Vec<String>,
    pub(crate) fresh: String,
}

/// One workspace, read once: its skills, other nodes, domain areas and router. Cloned by the
/// compiler to predict a plan's effect without writing anything.
#[derive(Clone)]
pub struct Workspace {
    pub(crate) root: PathBuf,
    pub(crate) layout: Layout,
    /// The workspace declares a model version (`workspace.json`), so every node needs a
    /// permanent ID and the model's schemas hold (as `sy check` decides it, D88).
    pub(crate) migrated: bool,
    pub(crate) skills: Vec<Skill>,
    pub(crate) docs: Vec<Doc>,
    pub(crate) areas: BTreeMap<String, String>,
    /// Every indexed file's size in bytes, for the brief's token estimates.
    pub(crate) sizes: BTreeMap<String, u64>,
    /// The index's content hash ([`sy_index::Index::content_hash`]): a plan's key.
    pub(crate) index_hash: String,
    /// The workspace's tools (`tool.json` manifests), for checks a built-in doesn't cover.
    pub(crate) tools: Vec<sy_check::tools::Tool>,
    /// Manifests that couldn't be read as tools, each with why (`path`, `reason`): listed by
    /// `sy harness intent` and `checks`, never dropped without a word.
    pub(crate) tool_problems: Vec<(String, String)>,
    pub(crate) router: Arc<Router>,
    /// Every link in the files' text, as (source, target as written): what Synapse's harness
    /// reads to see whether a removal leaves a link dangling (L1.4).
    pub(crate) links: Vec<(String, String)>,
}

/// What became of one selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Resolved,
    Gap,
    TaskBound,
    ProjectBound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Binding {
    pub selector: Selector,
    pub state: State,
    pub paths: Vec<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CriterionSupply {
    pub id: String,
    pub supply: Vec<Binding>,
}

/// A harness bound to one workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resolution {
    pub harness: String,
    pub version: u32,
    pub hash: String,
    /// The area's hub here, when there is one.
    pub hub: Option<String>,
    pub criteria: Vec<CriterionSupply>,
    pub resolved: usize,
    pub gaps: usize,
    pub task_bound: usize,
    pub project_bound: usize,
}

impl Resolution {
    /// The share of workspace-bound selectors that resolved (plan 09 §8, "supply resolution").
    pub fn supply_resolution(&self) -> f64 {
        let bound = self.resolved + self.gaps;
        if bound == 0 {
            1.0
        } else {
            self.resolved as f64 / bound as f64
        }
    }
}

static PATH_IN_HINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d{2}-[\w./-]+\.md").expect("valid pattern"));

/// A field at the top of the frontmatter, or under `metadata`.
fn field<'a>(fm: &'a Value, key: &str) -> Option<&'a Value> {
    fm.get(key)
        .or_else(|| fm.get("metadata").and_then(|m| m.get(key)))
        .filter(|v| !v.is_null())
}

fn text(fm: &Value, key: &str) -> Option<String> {
    field(fm, key)
        .and_then(Value::as_str)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// A list field written as a list or as a comma string.
fn list(fm: &Value, key: &str) -> Vec<String> {
    match field(fm, key) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(|s| s.trim().to_owned())
            .collect(),
        Some(Value::String(s)) => s
            .trim_matches(|c| c == '[' || c == ']')
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Lower case, words only, a plural's final `s` dropped: "Design Tokens" and "design token" match.
pub(crate) fn norm(phrase: &str) -> String {
    phrase
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
                &w[..w.len() - 1]
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a term is one of the phrases, or sits inside one as whole words.
pub(crate) fn hits(words: &[String], term: &str) -> bool {
    let t = format!(" {} ", norm(term));
    t.trim() != "" && words.iter().any(|w| format!(" {} ", w).contains(&t))
}

pub(crate) fn score(words: &[String], terms: &[String]) -> usize {
    terms.iter().filter(|t| hits(words, t)).count()
}

impl Workspace {
    /// The workspace's tools (`tool.json` manifests).
    pub fn tools(&self) -> &[sy_check::tools::Tool] {
        &self.tools
    }

    /// Manifests that couldn't be read as tools, as (`path`, `reason`).
    pub fn tool_problems(&self) -> &[(String, String)] {
        &self.tool_problems
    }

    /// Reads a workspace through a fresh in-memory index with `layout`.
    pub fn open(root: &Path, layout: Layout) -> Result<Workspace, String> {
        let mut ix = Index::open_in_memory(root, layout.clone()).map_err(|e| e.to_string())?;
        ix.refresh().map_err(|e| e.to_string())?;
        let mut skills = Vec::new();
        let mut docs = Vec::new();
        let mut areas = BTreeMap::new();
        let mut sizes = BTreeMap::new();
        let index_hash = ix.content_hash().map_err(|e| e.to_string())?;
        let (tools, tool_problems) = match (
            sy_check::Snapshot::read(&ix),
            sy_model::schema::Schemas::load(),
        ) {
            (Ok(snap), Ok(schemas)) => {
                let (tools, issues) = sy_check::tools::discover(&snap, &schemas);
                let problems = issues
                    .into_iter()
                    .flat_map(|i| {
                        let why = i.summary;
                        i.nodes.into_iter().map(move |n| (n, why.clone()))
                    })
                    .collect();
                (tools, problems)
            }
            (Err(e), _) => (
                Vec::new(),
                vec![(
                    "*".to_owned(),
                    format!("can't read the workspace's files: {e}"),
                )],
            ),
            (_, Err(e)) => (
                Vec::new(),
                vec![(
                    "*".to_owned(),
                    format!("the built-in schemas don't load: {e}"),
                )],
            ),
        };
        for f in ix.files().map_err(|e| e.to_string())? {
            sizes.insert(f.path.clone(), f.size);
            let Some(kind) = f.node_type.clone() else {
                continue;
            };
            let fm = f.frontmatter.clone().unwrap_or(Value::Null);
            match kind.as_str() {
                "skill" => {
                    let name = text(&fm, "name").unwrap_or_else(|| {
                        Path::new(&f.path)
                            .parent()
                            .and_then(|p| p.file_name())
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    });
                    let mut words: Vec<String> = list(&fm, "triggers")
                        .iter()
                        .chain(list(&fm, "aliases").iter())
                        .map(|w| norm(w))
                        .collect();
                    words.push(norm(&name));
                    skills.push(Skill {
                        path: f.path.clone(),
                        tier: text(&fm, "tier").or_else(|| text(&fm, "kind")),
                        hub: text(&fm, "hub"),
                        domain: text(&fm, "domain"),
                        area: text(&fm, "area"),
                        prerequisites: list(&fm, "prerequisites"),
                        words,
                        about: norm(&text(&fm, "description").unwrap_or_default()),
                        name,
                    });
                }
                "domain" => {
                    if let Some(Value::Array(list)) = fm.get("areas") {
                        for a in list {
                            if let (Some(id), Some(hub)) = (
                                a.get("id").and_then(Value::as_str),
                                a.get("hub").and_then(Value::as_str),
                            ) {
                                areas.insert(id.to_owned(), hub.to_owned());
                            }
                        }
                    }
                }
                "knowledge" | "framework" | "reference" => {
                    let folder = Path::new(&f.path)
                        .parent()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let stem = Path::new(&f.path)
                        .file_stem()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let mut words: Vec<String> = ["triggers", "trigger_words", "tags", "aliases"]
                        .iter()
                        .flat_map(|k| list(&fm, k))
                        .map(|w| norm(&w))
                        .collect();
                    words.push(norm(&stem));
                    if let Some(t) = f.title.as_deref().or(text(&fm, "title").as_deref()) {
                        words.push(norm(t));
                    }
                    let mut domains: Vec<String> =
                        text(&fm, "domain").into_iter().map(|d| norm(&d)).collect();
                    domains.push(norm(&folder));
                    domains.extend(list(&fm, "tags").iter().map(|t| norm(t)));
                    docs.push(Doc {
                        path: f.path.clone(),
                        kind,
                        words,
                        domains,
                        governs: list(&fm, "governs").iter().map(|g| norm(g)).collect(),
                        fresh: ["updated", "as_of", "created"]
                            .iter()
                            .find_map(|k| text(&fm, k))
                            .unwrap_or_default(),
                    });
                }
                _ => {}
            }
        }
        skills.sort_by(|a, b| a.name.cmp(&b.name));
        docs.sort_by(|a, b| a.path.cmp(&b.path));
        let links = ix
            .edges()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|e| e.kind == "link" || e.kind == "embed")
            .map(|e| (e.source, e.target))
            .collect();
        let migrated = std::fs::read_to_string(root.join("workspace.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .is_some_and(|v| v.get("model_version").is_some());
        Ok(Workspace {
            root: root.to_path_buf(),
            layout,
            migrated,
            skills,
            docs,
            areas,
            sizes,
            index_hash,
            tools,
            tool_problems,
            router: Arc::new(Router::load(root)),
            links,
        })
    }

    pub(crate) fn skill(&self, name: &str) -> Option<&Skill> {
        self.skills.iter().find(|s| s.name == name)
    }

    pub(crate) fn is_hub(&self, s: &Skill) -> bool {
        s.tier.as_deref() == Some("hub")
            || self
                .skills
                .iter()
                .any(|o| o.name != s.name && o.hub.as_deref() == Some(&s.name))
    }

    /// The area's hub: the model's domain areas, then a hub's own `area`, then the hub whose
    /// triggers or name carry the most area words (in the harness's domain when the hub says one).
    pub(crate) fn hub_for(&self, area: &str, domain: &str, terms: &[String]) -> Option<&Skill> {
        if let Some(name) = self.areas.get(area) {
            return self.skill(name);
        }
        if let Some(s) = self
            .skills
            .iter()
            .find(|s| s.area.as_deref() == Some(area) && self.is_hub(s))
        {
            return Some(s);
        }
        let mut words = terms.to_vec();
        words.push(area.to_owned());
        self.skills
            .iter()
            .filter(|s| self.is_hub(s) && s.domain.as_deref().is_none_or(|d| d == domain))
            .map(|s| {
                (
                    score(&s.words, &words),
                    s.domain.as_deref() == Some(domain),
                    s,
                )
            })
            .filter(|(n, _, _)| *n > 0)
            .max_by(|a, b| {
                a.0.cmp(&b.0)
                    .then(a.1.cmp(&b.1))
                    .then(b.2.name.cmp(&a.2.name))
            })
            .map(|(_, _, s)| s)
    }

    /// The foundations a hub loads first: those in its prerequisite chain, then its domain's.
    fn foundations(&self, hub: &Skill) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut order = Vec::new();
        let mut stack: Vec<String> = hub.prerequisites.iter().rev().cloned().collect();
        while let Some(name) = stack.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if let Some(s) = self.skill(&name) {
                if s.tier.as_deref() == Some("foundation") {
                    order.push(s.path.clone());
                }
                stack.extend(s.prerequisites.iter().rev().cloned());
            }
        }
        if let Some(d) = hub.domain.as_deref() {
            for s in self.skills.iter().filter(|s| {
                s.tier.as_deref() == Some("foundation") && s.domain.as_deref() == Some(d)
            }) {
                if !order.contains(&s.path) {
                    order.push(s.path.clone());
                }
            }
        }
        order
    }

    /// Knowledge with these triggers: the entries' own triggers and tags, and the triggers the
    /// workspace's knowledge hints and index give them, freshest first.
    fn knowledge(&self, domain: Option<&str>, triggers: &[String]) -> Vec<String> {
        let mut found: BTreeSet<String> = self
            .docs
            .iter()
            .filter(|d| d.kind == "knowledge" && score(&d.words, triggers) > 0)
            .map(|d| d.path.clone())
            .collect();
        for (trigger, hint) in self.router.knowledge_terms() {
            // A selector word inside the index's trigger, or a two-word trigger inside the word.
            let t = norm(&trigger);
            let matched = triggers.iter().any(|w| {
                hits(std::slice::from_ref(&t), w) || (t.contains(' ') && hits(&[norm(w)], &trigger))
            });
            if !matched {
                continue;
            }
            for m in PATH_IN_HINT.find_iter(&hint) {
                if self
                    .docs
                    .iter()
                    .any(|d| d.path == m.as_str() && d.kind == "knowledge")
                {
                    found.insert(m.as_str().to_owned());
                }
            }
        }
        let mut docs: Vec<&Doc> = self
            .docs
            .iter()
            .filter(|d| found.contains(&d.path))
            .filter(|d| domain.is_none_or(|want| d.domains.iter().any(|x| x == &norm(want))))
            .collect();
        docs.sort_by(|a, b| b.fresh.cmp(&a.fresh).then(a.path.cmp(&b.path)));
        docs.into_iter().map(|d| d.path.clone()).collect()
    }

    fn docs_of(&self, kind: &str, terms: &[String], governs: Option<&str>) -> Vec<String> {
        let declared: Vec<String> = governs
            .map(|g| {
                self.docs
                    .iter()
                    .filter(|d| d.kind == kind && d.governs.contains(&norm(g)))
                    .map(|d| d.path.clone())
                    .collect()
            })
            .unwrap_or_default();
        if !declared.is_empty() {
            return declared;
        }
        let mut words = terms.to_vec();
        if let Some(g) = governs {
            words.push(g.to_owned());
        }
        self.docs
            .iter()
            .filter(|d| d.kind == kind && score(&d.words, &words) > 0)
            .map(|d| d.path.clone())
            .collect()
    }
}

fn bound(selector: &Selector, paths: Vec<String>, found: &str, missing: &str) -> Binding {
    let state = if paths.is_empty() {
        State::Gap
    } else {
        State::Resolved
    };
    let note = if paths.is_empty() {
        missing.to_owned()
    } else {
        found.to_owned()
    };
    Binding {
        selector: selector.clone(),
        state,
        paths,
        note,
    }
}

/// Binds every selector in `h` to `ws`.
pub fn resolve(h: &Harness, ws: &Workspace) -> Resolution {
    let terms = &h.scope.terms;
    // The harness's own area uses its scope's words; another area brings its own.
    let hub_of = |area: &str, own: &[String]| {
        let words = if area == h.scope.area {
            terms.as_slice()
        } else {
            own
        };
        ws.hub_for(area, &h.scope.domain, words)
    };
    let mut criteria = Vec::new();
    for c in &h.criteria {
        let mut supply = Vec::new();
        for sel in &c.supply {
            let b = match sel {
                Selector::Foundation { area, terms: own } => match hub_of(area, own) {
                    Some(hub) => bound(
                        sel,
                        ws.foundations(hub),
                        &format!("loaded first by {}", hub.name),
                        &format!("{} loads no foundation here", hub.name),
                    ),
                    None => bound(
                        sel,
                        Vec::new(),
                        "",
                        &format!("no hub for the {area} area here"),
                    ),
                },
                Selector::Hub { area, terms: own } => match hub_of(area, own) {
                    Some(hub) => bound(
                        sel,
                        vec![hub.path.clone()],
                        &format!("the {area} area's hub"),
                        "",
                    ),
                    None => bound(
                        sel,
                        Vec::new(),
                        "",
                        &format!("no hub for the {area} area here"),
                    ),
                },
                Selector::Spokes {
                    area,
                    topic,
                    terms: own,
                } => match hub_of(area, own) {
                    Some(hub) => {
                        let paths = ws
                            .skills
                            .iter()
                            .filter(|s| {
                                s.name != hub.name
                                    && s.hub.as_deref() == Some(&hub.name)
                                    && (score(&s.words, topic) > 0
                                        || score(std::slice::from_ref(&s.about), topic) > 0)
                            })
                            .map(|s| s.path.clone())
                            .collect();
                        bound(
                            sel,
                            paths,
                            &format!("{}'s spokes on the topic", hub.name),
                            &format!("no spoke of {} on the topic", hub.name),
                        )
                    }
                    None => bound(
                        sel,
                        Vec::new(),
                        "",
                        &format!("no hub for the {area} area here"),
                    ),
                },
                Selector::Framework { governs, terms } => bound(
                    sel,
                    ws.docs_of("framework", terms, Some(governs)),
                    "the governing framework",
                    &format!("no framework governs {governs} here"),
                ),
                Selector::Knowledge { domain, triggers } => bound(
                    sel,
                    ws.knowledge(domain.as_deref(), triggers),
                    "matched knowledge, freshest first",
                    "no knowledge with these triggers here",
                ),
                Selector::Reference { topic } => bound(
                    sel,
                    ws.docs_of("reference", topic, None),
                    "the reference on the topic",
                    "no reference on the topic here",
                ),
                Selector::Intent(_) => Binding {
                    selector: sel.clone(),
                    state: State::TaskBound,
                    paths: Vec::new(),
                    note: "bound per task: the task's approved intent or plan".to_owned(),
                },
                Selector::Values { kind } => Binding {
                    selector: sel.clone(),
                    state: State::ProjectBound,
                    paths: Vec::new(),
                    note: format!("bound per project: the project's {kind}"),
                },
            };
            supply.push(b);
        }
        criteria.push(CriterionSupply {
            id: c.id.clone(),
            supply,
        });
    }
    let all: Vec<&Binding> = criteria.iter().flat_map(|c| c.supply.iter()).collect();
    let count = |s: State| all.iter().filter(|b| b.state == s).count();
    Resolution {
        harness: h.id.clone(),
        version: h.version,
        hash: h.hash(),
        hub: ws
            .hub_for(&h.scope.area, &h.scope.domain, terms)
            .map(|s| s.path.clone()),
        resolved: count(State::Resolved),
        gaps: count(State::Gap),
        task_bound: count(State::TaskBound),
        project_bound: count(State::ProjectBound),
        criteria,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_match_whole_and_singular() {
        let w = vec![norm("Design Tokens"), norm("lead-ui-designer")];
        assert!(hits(&w, "design token"));
        assert!(hits(&w, "ui"));
        assert!(!hits(&w, "design system"), "a partial phrase isn't a match");
        assert!(!hits(&w, "u"), "a letter inside a word isn't a match");
        assert_eq!(norm("Glass"), "glass", "a double s stays");
    }
}
