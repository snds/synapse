//! The router (Stage 1 item 4): for a request, the skills to load in order (foundations first),
//! the suggestions and after-work lenses, and the Layer 0 hint lines. It ports the workspace's
//! `skill-loadset.py` and `prompt_route.py` answer for answer: exit test E2 replays the routing
//! oracle (5,488 requests) and requires every field to be identical.
//!
//! The inputs are read once and kept in memory: the skill registry, the curated trigger routes,
//! the knowledge hints and the knowledge index's `Triggers:` lists. Not ported: the lexical
//! fallback, which is full-text search (the index's job), and the hooks' payload handling.
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, item 4.

pub mod baseline;
pub mod exceptions;
pub mod hubs;
pub mod integrations;
pub mod learned;
pub mod matching;
pub mod order;
pub mod review;
pub mod suite;
pub mod wsx;

pub use sy_model::words;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::marker::PhantomData;
use std::path::Path;
use std::sync::LazyLock;

use integrations::{Integrated, Known, Project};
use matching::{
    long_words, normalize, python_iter, python_str, spans, split_lines, term_matches,
    trigger_terms, word_count,
};
use order::{Caller, How, Order};
use regex::Regex;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const REGISTRY: &str = "03-skills/skills.registry.json";
const ROUTES: &str = "02-shared-references/trigger-routes.json";
const HINTS: &str = "02-shared-references/knowledge-hints.json";
const KNOWLEDGE: &str = "08-knowledge";

/// The hint tiers in the order Layer 0 checks them, with how many lines each may add.
const TIERS: [(&str, usize); 4] = [
    ("curated trigger", 8),
    ("knowledge hint", 4),
    ("registry trigger", 6),
    ("index trigger", 4),
];
/// Curated routes are hand-placed gates: longest-match suppression never removes them.
const CURATED: usize = 0;

/// Produce and ship language: a match adds the close-out line.
const PRODUCE_TERMS: [&str; 15] = [
    "implement this",
    "in figma",
    "build in figma",
    "component set",
    "library file",
    "stickersheet",
    "generate a library",
    "figma",
    "open a pr",
    "pull request",
    "fix ci",
    "qa this",
    "audit this screen",
    "close-out",
    "capability mint",
];
/// Work verbs: with no Layer 0 match, they make the miss visible.
const WORK_VERBS: [&str; 12] = [
    "make",
    "build",
    "fix",
    "add",
    "create",
    "generate",
    "implement",
    "update",
    "refactor",
    "design",
    "draw",
    "ship",
];
/// Ordinary English with a work verb in it that isn't a request to produce.
const MAKE_SKIP_PHRASES: [&str; 3] = ["make sure", "make sense", "make up for"];

const FOLLOWTHROUGH_CLOSE_OUT: &str = "- **after produce** → 03-skills/close-out/SKILL.md then 03-skills/self-improve/SKILL.md — run `python3 09-tools/close-out-dispatch.py --from-prompt \"…\" --run`; exit 0 is not verified for SKIP classes. Do not skip because the user did not name those skills.";
const FOLLOWTHROUGH_LAYER0_MISS: &str = "- **Layer 0 missed** → if this is new work, match 02-shared-references/trigger-routes.json and skill `triggers` before producing. Continuations already in-flight: stay on the baton. Do not announce this miss as the answer. Do not freestyle doctrine. CLI: `python3 09-tools/skill-loadset.py \"…\"` then `python3 09-tools/vault-retrieve.py \"…\"`; for a project's past, `python3 09-tools/project-recall.py <project> \"…\"`.";

/// The reference workspace's helper the follow-through lines name; its presence stands for all of
/// them (`skill-loadset.py`, `vault-retrieve.py`, `close-out-dispatch.py`, `project-recall.py`).
pub const REFERENCE_TOOL: &str = "09-tools/vault-retrieve.py";
/// The same lines for a workspace without those helpers (F6): skills and `sy`, nothing else.
const FOLLOWTHROUGH_CLOSE_OUT_PLAIN: &str = "- **after produce** → 03-skills/close-out/SKILL.md then 03-skills/self-improve/SKILL.md. Do not skip because the user did not name those skills.";
const FOLLOWTHROUGH_LAYER0_MISS_PLAIN: &str = "- **Layer 0 missed** → if this is new work, match skill `triggers` before producing (`sy route <workspace> \"…\"`). Continuations already in-flight: stay on the baton. Do not announce this miss as the answer. Do not freestyle doctrine.";

static HINT_TARGET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d{2}-[\w./-]+\.md").expect("valid pattern"));
static INDEX_ENTRY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^-\s+\[\[([^\]]+)\]\]").expect("valid pattern"));
static INDEX_TRIGGERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[Tt]riggers:\s*(.+)$").expect("valid pattern"));
static BACKTICKED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"`([^`]+)`").expect("valid pattern"));

/// What the request loads (AGENTS.md `load_set`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LoadSet {
    /// Skills whose triggers the request contains, in registry order.
    pub matched: Vec<String>,
    /// Their load chains merged: foundations first, each skill once.
    pub load: Vec<String>,
    /// The skill files to read, in load order.
    pub paths: Vec<String>,
    /// Related skills, shown and never loaded.
    pub suggest: Vec<String>,
    /// Lenses that check the work after it's produced.
    pub lenses: Vec<String>,
}

/// One Layer 0 hint: the trigger that matched and what it points to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Hit {
    pub trigger: String,
    pub hint: String,
}

/// The Layer 0 hint lines a hook injects before the work starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Hints {
    /// The lines, as `prompt_route.py` writes them, including "dropped" notes.
    pub lines: Vec<String>,
    pub hits: Vec<Hit>,
    /// How many different files the hints point to.
    pub unique: usize,
    /// Whether any tier matched at all.
    pub any_layer0: bool,
    /// The close-out line after produce language, or a visible miss for unmatched work.
    pub followthrough: Vec<String>,
}

/// Everything the router says about one request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Route {
    pub load_set: LoadSet,
    pub hints: Hints,
    /// What leads and what backs it up, when an integration is on for this request.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub integrated: Option<Integrated>,
}

/// A trigger as written, and as compared.
#[derive(Debug, Clone)]
struct Term {
    text: String,
    norm: String,
}

impl Term {
    fn new(text: String) -> Self {
        let norm = normalize(&text);
        Term { text, norm }
    }
}

#[derive(Debug)]
struct Skill {
    name: String,
    /// `foundation`, `hub`, `spoke` or `cross-cutting`, from the registry.
    tier: Option<String>,
    triggers: Vec<Term>,
    related: Vec<String>,
    governed_by: Vec<String>,
    /// Its registry-tier hint: the load chain as file paths.
    hint: String,
    /// Its `SKILL.md`, relative to the workspace.
    path: String,
}

/// One skill as the router holds it, for the routing suite ([`suite`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillView {
    pub name: String,
    pub tier: Option<String>,
    /// The triggers as written.
    pub triggers: Vec<String>,
    /// Its load chain, foundations first, ending with the skill (just the skill when none).
    pub chain: Vec<String>,
    pub related: Vec<String>,
    pub governed_by: Vec<String>,
    pub path: String,
}

/// A knowledge-index line with a `Triggers:` list, and the file it points to.
#[derive(Debug)]
struct IndexEntry {
    name: String,
    triggers: Vec<Term>,
    hint: String,
}

/// The routing inputs of one workspace, read once.
#[derive(Debug, Default)]
pub struct Router {
    skills: Vec<Skill>,
    by_name: HashMap<String, usize>,
    chains: HashMap<String, Vec<String>>,
    curated: Vec<(Term, String)>,
    knowledge_hints: Vec<(Term, String)>,
    index: Vec<IndexEntry>,
    skill_files: HashSet<String>,
    /// A wsx workspace routes by wsx's rules ([`wsx`]) instead.
    wsx: Option<Vec<wsx::WsxSkill>>,
    /// Its integrations, when it has any.
    known: Option<Known>,
    /// Inputs that couldn't be read. Each is treated as empty, as the Python routers do.
    pub warnings: Vec<String>,
    /// The workspace has the reference workspace's helper scripts in `09-tools/`, so the
    /// follow-through lines may name them (F6). A workspace without them gets lines that don't.
    pub reference_tools: bool,
}

/// A JSON object in file order. Routing answers depend on it (registry order decides which
/// skills take a tier's slots), and Python keeps it. A repeated key keeps its first place and
/// takes the last value, as a Python dict does.
#[derive(Debug)]
struct Ordered<V>(Vec<(String, V)>);

impl<V> Default for Ordered<V> {
    fn default() -> Self {
        Ordered(Vec::new())
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Ordered<V> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Entries<V>(PhantomData<V>);
        impl<'de, V: Deserialize<'de>> Visitor<'de> for Entries<V> {
            type Value = Ordered<V>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out: Vec<(String, V)> = Vec::new();
                let mut at: HashMap<String, usize> = HashMap::new();
                while let Some((k, v)) = map.next_entry::<String, V>()? {
                    match at.get(&k) {
                        Some(&i) => out[i].1 = v,
                        None => {
                            at.insert(k.clone(), out.len());
                            out.push((k, v));
                        }
                    }
                }
                Ok(Ordered(out))
            }
        }
        d.deserialize_map(Entries(PhantomData))
    }
}

#[derive(Deserialize, Default)]
struct RegistryFile {
    #[serde(default)]
    skills: Option<Ordered<Value>>,
    #[serde(default)]
    load_chains: Option<Ordered<Value>>,
}

#[derive(Deserialize, Default)]
struct RoutesFile {
    #[serde(default)]
    routes: Option<Ordered<Value>>,
    #[serde(default)]
    templates: Option<HashMap<String, Value>>,
}

#[derive(Deserialize, Default)]
struct HintsFile {
    #[serde(default)]
    hints: Option<Ordered<Value>>,
}

/// Reads one JSON input. A missing or unreadable file counts as empty, with a warning.
fn read_json<T: for<'de> Deserialize<'de> + Default>(
    root: &Path,
    rel: &str,
    warnings: &mut Vec<String>,
) -> T {
    let path = root.join(rel);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            warnings.push(format!("{rel}: {e}"));
            return T::default();
        }
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        warnings.push(format!("{rel}: {e}"));
        T::default()
    })
}

/// `knowledge_dir.glob("*/<name>.md")`, first in sorted order, as the hint names it. Each folder
/// is asked for the file directly, as Python 3.13+ does, so the answer follows the file system's
/// own case rules.
fn knowledge_target(root: &Path, name: &str) -> String {
    let dir = root.join(KNOWLEDGE);
    let mut found: Vec<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let sub = e.file_name().to_string_lossy().into_owned();
            let file = dir.join(&sub).join(format!("{name}.md"));
            file.symlink_metadata()
                .is_ok()
                .then(|| format!("{KNOWLEDGE}/{sub}/{name}.md"))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .next()
        .unwrap_or_else(|| format!("{KNOWLEDGE} (entry [[{name}]] — see _INDEX.md)"))
}

fn knowledge_line(path: &str) -> String {
    format!("knowledge: read `{path}` before proceeding")
}

impl Router {
    /// Reads a workspace's routing inputs. Never fails: a missing input routes nothing and is
    /// listed in `warnings`.
    pub fn load(root: &Path) -> Router {
        Router::load_on(root, &sy_model::device::device_dir().unwrap_or_default())
    }

    /// [`Router::load`], with this device's folder given.
    pub fn load_on(root: &Path, device: &Path) -> Router {
        let raw: Option<Value> = std::fs::read(root.join(REGISTRY))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        if raw.as_ref().is_some_and(wsx::is_wsx_registry) {
            return Router::load_wsx(root);
        }
        let mut warnings = Vec::new();
        let registry: RegistryFile = read_json(root, REGISTRY, &mut warnings);
        let routes: RoutesFile = read_json(root, ROUTES, &mut warnings);
        let hints: HintsFile = read_json(root, HINTS, &mut warnings);

        let chains: HashMap<String, Vec<String>> = registry
            .load_chains
            .unwrap_or_default()
            .0
            .into_iter()
            .map(|(name, chain)| (name, python_iter(Some(&chain))))
            .collect();
        let chain_of = |name: &str| -> Vec<String> {
            match chains.get(name) {
                Some(c) if !c.is_empty() => c.clone(),
                _ => vec![name.to_owned()],
            }
        };

        let known = Known::on_device(root, device, &mut warnings);
        let mut skills = Vec::new();
        for (name, rec) in registry.skills.unwrap_or_default().0 {
            let path = rec
                .get("path")
                .and_then(Value::as_str)
                .map_or_else(|| format!("03-skills/{name}/SKILL.md"), str::to_owned);
            // A copy an integration brought in is its part, never a workspace skill.
            if known.as_ref().is_some_and(|k| k.owns(&path)) {
                continue;
            }
            let path_hint = chain_of(&name)
                .iter()
                .map(|n| format!("03-skills/{n}/SKILL.md"))
                .collect::<Vec<_>>()
                .join(" → ");
            skills.push(Skill {
                triggers: trigger_terms(rec.get("triggers"))
                    .into_iter()
                    .map(Term::new)
                    .collect(),
                related: python_iter(rec.get("related")),
                governed_by: python_iter(rec.get("governed_by")),
                hint: format!("skill `{name}` (load chain, foundation-first): {path_hint}"),
                tier: rec.get("tier").and_then(|v| v.as_str()).map(str::to_owned),
                path,
                name,
            });
        }
        let by_name = skills
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.clone(), i))
            .collect();

        let templates = routes.templates.unwrap_or_default();
        let curated = routes
            .routes
            .unwrap_or_default()
            .0
            .into_iter()
            .map(|(trigger, hint)| {
                let hint = python_str(&hint);
                let hint = match hint.strip_prefix('$').and_then(|k| templates.get(k)) {
                    Some(t) => python_str(t),
                    None => hint,
                };
                (Term::new(trigger), hint)
            })
            .collect();
        let knowledge_hints = hints
            .hints
            .unwrap_or_default()
            .0
            .into_iter()
            .map(|(kw, path)| (Term::new(kw), knowledge_line(&python_str(&path))))
            .collect();

        let index = match std::fs::read(root.join(KNOWLEDGE).join("_INDEX.md")) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let mut entries = Vec::new();
                for line in split_lines(&text) {
                    let Some(name) = INDEX_ENTRY.captures(line.trim()).map(|c| c[1].to_owned())
                    else {
                        continue;
                    };
                    let Some(list) = INDEX_TRIGGERS.captures(line) else {
                        continue;
                    };
                    let triggers = BACKTICKED
                        .captures_iter(&list[1])
                        .map(|c| Term::new(c[1].to_owned()))
                        .collect();
                    entries.push(IndexEntry {
                        name: name.clone(),
                        triggers,
                        hint: knowledge_line(&knowledge_target(root, &name)),
                    });
                }
                entries
            }
            Err(_) => Vec::new(),
        };

        let skill_files = std::fs::read_dir(root.join("03-skills"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join("SKILL.md").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();

        Router {
            skills,
            by_name,
            chains,
            curated,
            knowledge_hints,
            index,
            skill_files,
            wsx: None,
            known,
            warnings,
            reference_tools: root.join(REFERENCE_TOOL).is_file(),
        }
    }

    /// A wsx workspace: its skills from their own frontmatter, routed by wsx's rules.
    fn load_wsx(root: &Path) -> Router {
        let found = wsx::skills(root);
        let skills: Vec<Skill> = found
            .iter()
            .map(|w| Skill {
                name: w.name.clone(),
                triggers: w.triggers.iter().cloned().map(Term::new).collect(),
                related: Vec::new(),
                governed_by: Vec::new(),
                hint: format!("skill `{}`: {}", w.name, w.path),
                tier: Some(w.kind.clone()),
                path: w.path.clone(),
            })
            .collect();
        Router {
            by_name: skills
                .iter()
                .enumerate()
                .map(|(i, s)| (s.name.clone(), i))
                .collect(),
            skill_files: found.iter().map(|w| w.name.clone()).collect(),
            skills,
            wsx: Some(found),
            ..Router::default()
        }
    }

    /// Whether this workspace routes by wsx's rules.
    pub fn is_wsx(&self) -> bool {
        self.wsx.is_some()
    }

    /// A skill's tier, from the registry.
    pub fn tier(&self, name: &str) -> Option<&str> {
        self.by_name
            .get(name)
            .and_then(|&i| self.skills[i].tier.as_deref())
    }

    /// Every skill as the router holds it, in registry order.
    pub fn skill_views(&self) -> Vec<SkillView> {
        self.skills
            .iter()
            .map(|s| SkillView {
                name: s.name.clone(),
                tier: s.tier.clone(),
                triggers: s.triggers.iter().map(|t| t.text.clone()).collect(),
                chain: self.chain(&s.name),
                related: s.related.clone(),
                governed_by: s.governed_by.clone(),
                path: s.path.clone(),
            })
            .collect()
    }

    /// The curated routes: (trigger as written, hint).
    pub fn curated_terms(&self) -> Vec<(String, String)> {
        self.curated
            .iter()
            .map(|(t, h)| (t.text.clone(), h.clone()))
            .collect()
    }

    /// The knowledge index's entries with `Triggers:` lists: (entry name, its triggers).
    pub fn index_terms(&self) -> Vec<(String, Vec<String>)> {
        self.index
            .iter()
            .map(|e| {
                (
                    e.name.clone(),
                    e.triggers.iter().map(|t| t.text.clone()).collect(),
                )
            })
            .collect()
    }

    /// How many skills the registry lists.
    pub fn skill_count(&self) -> usize {
        self.skills.len()
    }

    /// Both answers for one request, from a caller that knows only the request.
    pub fn route(&self, utterance: &str) -> Route {
        self.route_for(utterance, &Project::Unknown, &Caller::default())
    }

    /// Both answers for one request. With no integration on here, they are the plain ones.
    pub fn route_for(&self, utterance: &str, project: &Project, caller: &Caller) -> Route {
        let plain = Route {
            load_set: self.load_set(utterance),
            hints: self.hints(utterance),
            integrated: None,
        };
        let Some(known) = &self.known else {
            return plain;
        };
        let (learned, caller) = known.learned(caller);
        let here = known.here(utterance, project, &caller, &learned);
        if here.is_empty() {
            return plain;
        }
        let skills: Vec<order::Skill> = self
            .skills
            .iter()
            .map(|s| order::Skill {
                name: s.name.clone(),
                triggers: s.triggers.iter().map(|t| t.norm.clone()).collect(),
                chain: self.chain(&s.name),
                foundation: s.tier.as_deref() == Some("foundation"),
                governed_by: s.governed_by.clone(),
                linked: false,
            })
            .collect();
        let order = order::order(utterance, &skills, &here, known.stack(), &caller);
        self.integrated(plain, known, order)
    }

    /// What a request says by name about the integrations here and the workspace's skills.
    pub fn said(&self, utterance: &str, project: &Project, caller: &Caller) -> Vec<order::Said> {
        let Some(known) = &self.known else {
            return Vec::new();
        };
        let (learned, caller) = known.learned(caller);
        let here = known.here(utterance, project, &caller, &learned);
        order::said(
            utterance,
            self.skills.iter().map(|s| s.name.as_str()),
            &here,
        )
    }

    /// The integration and phrase pairs in a request that would lead on their own.
    pub fn held(
        &self,
        utterance: &str,
        project: &Project,
        caller: &Caller,
    ) -> Vec<(String, String)> {
        let Some(known) = &self.known else {
            return Vec::new();
        };
        let (learned, caller) = known.learned(caller);
        let here = known.here(utterance, project, &caller, &learned);
        order::held(utterance, &here, &caller)
    }

    /// The plain answers, changed to follow an order.
    fn integrated(&self, plain: Route, known: &Known, order: Order) -> Route {
        let parts = known.loaded(&order);
        let mut set = plain.load_set;
        set.load.clone_from(&order.load);
        set.lenses.clone_from(&order.checks);
        set.paths = order
            .load
            .iter()
            .filter_map(|n| match parts.iter().find(|p| p.id == *n) {
                // Docs and tools are named in their own lines; a skill is a file to read.
                Some(p) => p.path.clone().filter(|_| p.kind == "skill"),
                None => (self.skill_files.contains(n) || self.by_name.contains_key(n))
                    .then(|| format!("03-skills/{n}/SKILL.md")),
            })
            .collect();
        // A backup is named beside its lead, so it isn't suggested as well.
        let named = |s: &String| !order.backup.contains(s) && !order.load.contains(s);
        set.suggest = self
            .related(&order.load)
            .into_iter()
            .filter(named)
            .collect();

        let mut hints = plain.hints;
        let is = |hint: &str, b: &String| hint.contains(&format!("03-skills/{b}/SKILL.md"));
        let own = |hint: &str| {
            let mut all = order.backup.iter();
            all.any(|b| hint.starts_with(&format!("skill `{b}`")))
        };
        // The registry's own hint would load the backup. A curated route always shows.
        hints.hits.retain(|h| !own(&h.hint));
        hints.lines.retain(|l| {
            let hint = l.split_once(" → ").map_or(l.as_str(), |(_, h)| h);
            !own(hint)
        });
        for l in &mut hints.lines {
            if order.backup.iter().any(|b| is(l, b)) {
                l.push_str(" (backup)");
            }
        }
        let lines = lead_lines(known, &order, &parts);
        if !order.leads.is_empty() && !hints.any_layer0 {
            hints.any_layer0 = true;
            hints.followthrough = Vec::new();
        }
        hints.lines.splice(0..0, lines.iter().cloned());
        Route {
            load_set: set,
            hints,
            integrated: Some(Integrated {
                order,
                parts,
                lines,
            }),
        }
    }

    /// The related skills of a load set that it doesn't load itself.
    fn related(&self, load: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for name in load {
            let Some(skill) = self.by_name.get(name).map(|&i| &self.skills[i]) else {
                continue;
            };
            for r in &skill.related {
                if !load.contains(r) && !out.contains(r) {
                    out.push(r.clone());
                }
            }
        }
        out
    }

    fn chain(&self, name: &str) -> Vec<String> {
        match self.chains.get(name) {
            Some(c) if !c.is_empty() => c.clone(),
            _ => vec![name.to_owned()],
        }
    }

    /// One skill's load chain as the registry precomputes it (ancestors, then the skill), or the
    /// skill alone when it has none. A harness's brief adds its hub's chain to the request's load
    /// set (Stage H, H1).
    pub fn load_chain(&self, name: &str) -> Vec<String> {
        self.chain(name)
    }

    /// A skill's `SKILL.md`, relative to the workspace, when the registry lists the skill. Directions
    /// (Stage L L3.4) turn a load chain's names into the files to read.
    pub fn skill_path(&self, name: &str) -> Option<&str> {
        self.by_name
            .get(name)
            .map(|&i| self.skills[i].path.as_str())
    }

    /// `skill-loadset.py`'s `load_set()`. No minimum length: a one-word request still loads.
    pub fn load_set(&self, utterance: &str) -> LoadSet {
        if let Some(w) = &self.wsx {
            return wsx::load_set(w, utterance);
        }
        let lowered = utterance.to_lowercase();
        let matched: Vec<String> = self
            .skills
            .iter()
            .filter(|s| s.triggers.iter().any(|t| term_matches(&t.norm, &lowered)))
            .map(|s| s.name.clone())
            .collect();

        let mut load = Vec::new();
        let mut in_load = HashSet::new();
        for name in &matched {
            for step in self.chain(name) {
                if in_load.insert(step.clone()) {
                    load.push(step);
                }
            }
        }

        let mut suggest = Vec::new();
        let mut suggested = HashSet::new();
        let mut lenses = Vec::new();
        let mut lensed = HashSet::new();
        for name in &load {
            let Some(skill) = self.by_name.get(name).map(|&i| &self.skills[i]) else {
                continue;
            };
            for rel in &skill.related {
                if !in_load.contains(rel) && suggested.insert(rel.clone()) {
                    suggest.push(rel.clone());
                }
            }
            for lens in &skill.governed_by {
                if lensed.insert(lens.clone()) {
                    lenses.push(lens.clone());
                }
            }
        }

        // D133: foundations first across chains. Each chain already puts its foundation first;
        // when two chains merge, one chain's foundation could follow the other's hub or spoke.
        // A stable partition keeps every chain's own order. Suggestions and lenses above keep the
        // merge order, so they answer as before.
        let load = foundations_first(&load, |s| self.tier(s) == Some("foundation"));
        let paths = load
            .iter()
            .filter(|n| self.skill_files.contains(*n) || self.by_name.contains_key(*n))
            .map(|n| format!("03-skills/{n}/SKILL.md"))
            .collect();
        LoadSet {
            matched,
            load,
            paths,
            suggest,
            lenses,
        }
    }

    /// Each tier's matches, before suppression and caps: (trigger as written, hint).
    fn tier_hits(&self, lowered: &str) -> [Vec<(String, String)>; 4] {
        let pairs = |list: &[(Term, String)]| -> Vec<(String, String)> {
            list.iter()
                .filter(|(t, _)| term_matches(&t.norm, lowered))
                .map(|(t, h)| (t.text.clone(), h.clone()))
                .collect()
        };
        let first_term = |triggers: &[Term]| -> Option<String> {
            triggers
                .iter()
                .find(|t| term_matches(&t.norm, lowered))
                .map(|t| t.text.clone())
        };
        let registry = self
            .skills
            .iter()
            .filter_map(|s| first_term(&s.triggers).map(|t| (t, s.hint.clone())))
            .collect();
        let index = self
            .index
            .iter()
            .filter_map(|e| first_term(&e.triggers).map(|t| (t, e.hint.clone())))
            .collect();
        [
            pairs(&self.curated),
            pairs(&self.knowledge_hints),
            registry,
            index,
        ]
    }

    /// `prompt_route.py`'s `collect()` and `followthrough_lines()`.
    /// Knowledge as the workspace's own indexes name it: every trigger phrase from the knowledge
    /// hints and from the knowledge index's `Triggers:` lists, each with the line that points at
    /// its file. Harness resolution (Stage H) matches its selectors' words against these.
    pub fn knowledge_terms(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .knowledge_hints
            .iter()
            .map(|(t, hint)| (t.text.clone(), hint.clone()))
            .collect();
        for e in &self.index {
            out.extend(e.triggers.iter().map(|t| (t.text.clone(), e.hint.clone())));
        }
        out
    }

    pub fn hints(&self, utterance: &str) -> Hints {
        // wsx's router injects no hint lines.
        if self.wsx.is_some() {
            return Hints::default();
        }
        let raw = utterance.trim();
        let mut out = Hints::default();
        if long_words(raw) >= 2 {
            let lowered = raw.to_lowercase();
            let tiers = suppress_contained(self.tier_hits(&lowered), &lowered);
            out.any_layer0 = tiers.iter().any(|hits| !hits.is_empty());
            let mut seen = HashSet::new();
            for ((tier, cap), hits) in TIERS.iter().zip(tiers) {
                let mut emitted = 0;
                let mut dropped = 0;
                for (trigger, hint) in hits {
                    let key = HINT_TARGET
                        .find(&hint)
                        .map_or(hint.as_str(), |m| m.as_str())
                        .to_owned();
                    if seen.contains(&key) {
                        continue;
                    }
                    if emitted >= *cap {
                        dropped += 1;
                        continue;
                    }
                    seen.insert(key);
                    out.lines.push(format!("- **`{trigger}`** → {hint}"));
                    out.hits.push(Hit { trigger, hint });
                    emitted += 1;
                }
                if dropped > 0 {
                    out.lines.push(format!(
                        "- _(+{dropped} more {tier} match(es) dropped — per-tier cap {cap})_"
                    ));
                }
            }
            out.unique = seen.len();
        }
        out.followthrough = followthrough(utterance, out.any_layer0, self.reference_tools);
        out
    }
}

/// One lead as an agent reads it. An integration goes by its name and shows once, however many of
/// its parts step back; a skill goes by its own.
pub fn lead_line<'a>(l: &'a order::Lead, name: impl Fn(&'a str) -> &'a str) -> String {
    let mut backup: Vec<&str> = Vec::new();
    for b in &l.backup {
        let who = name(b.split_once(':').map_or(b.as_str(), |(i, _)| i));
        if !backup.contains(&who) {
            backup.push(who);
        }
    }
    let mut line = format!("\"{}\" → {} leads", l.phrase, name(&l.lead));
    if !backup.is_empty() {
        line.push_str(&format!("; backup: {}", backup.join(", ")));
    }
    line
}

/// What an agent is told about an order: who leads, what to read, whose bans still count, and what
/// may have been meant.
fn lead_lines(known: &Known, order: &Order, parts: &[integrations::Loaded]) -> Vec<String> {
    let title = |id: &str| -> String {
        match id.split_once(':') {
            Some((i, p)) => format!("{} {p}", known.name(i)),
            None => known.name(id).to_owned(),
        }
    };
    let owner = |id: &str| {
        known
            .name(id.split_once(':').map_or(id, |(i, _)| i))
            .to_owned()
    };
    let mut out = Vec::new();
    for l in &order.leads {
        out.push(format!("- {}", lead_line(l, |id| known.name(id))));
    }
    for p in parts {
        out.push(match &p.path {
            Some(at) => format!("- {} {} ({}): `{at}`", owner(&p.id), p.name, p.kind),
            None => format!(
                "- {} {} ({}) isn't on this device. Get {}. If that fails, use the backup and say so.",
                owner(&p.id),
                p.name,
                p.kind,
                p.from
            ),
        });
    }
    for b in &order.bans_from {
        out.push(format!(
            "- the bans in `03-skills/{b}/SKILL.md` still apply: read its bans section, or all of it when it has none"
        ));
    }
    for s in &order.suggest {
        out.push(format!(
            "- {} may help. Say \"use {}\" to load it.",
            title(s),
            title(s)
        ));
    }
    if let Some(a) = order.ask.as_ref().filter(|a| a.how == How::Line) {
        let who = title(&a.integrations[0]);
        out.push(format!(
            "- end the reply with this line: \"{}\" may mean {who}'s \"{}\". Say \"use {who}\" to switch.",
            a.term, a.phrase
        ));
    }
    out
}

/// D133: the foundations in a load set, then everything else, each group in its own order. Both
/// groups keep the relative order they had, so every chain's own order (foundation, hub, spoke)
/// still holds.
pub fn foundations_first(load: &[String], is_foundation: impl Fn(&str) -> bool) -> Vec<String> {
    let (mut first, rest): (Vec<String>, Vec<String>) =
        load.iter().cloned().partition(|s| is_foundation(s));
    first.extend(rest);
    first
}

/// Longest match wins: a one-word trigger whose every occurrence lies inside a matched multiword
/// trigger is dropped, so "zero vector" doesn't also fire a bare `vector`. Curated routes are
/// never dropped.
fn suppress_contained(
    tiers: [Vec<(String, String)>; 4],
    lowered: &str,
) -> [Vec<(String, String)>; 4] {
    let outer: Vec<(usize, usize)> = tiers
        .iter()
        .flatten()
        .filter(|(t, _)| word_count(t) > 1)
        .flat_map(|(t, _)| spans(&normalize(t), lowered))
        .collect();
    let contained = |term: &str| -> bool {
        let t = normalize(term);
        if word_count(&t) != 1 || outer.is_empty() {
            return false;
        }
        let own = spans(&t, lowered);
        !own.is_empty()
            && own
                .iter()
                .all(|&(s, e)| outer.iter().any(|&(a, b)| a <= s && e <= b))
    };
    let mut i = 0;
    tiers.map(|hits| {
        let keep_all = i == CURATED;
        i += 1;
        if keep_all {
            hits
        } else {
            hits.into_iter().filter(|(t, _)| !contained(t)).collect()
        }
    })
}

/// True when the request asks for work, not "make sure" English.
fn has_work_verb(lowered: &str) -> bool {
    if WORK_VERBS
        .iter()
        .filter(|v| **v != "make")
        .any(|v| term_matches(v, lowered))
    {
        return true;
    }
    if !term_matches("make", lowered) {
        return false;
    }
    let mut stripped = lowered.to_owned();
    for phrase in MAKE_SKIP_PHRASES {
        stripped = stripped.replace(phrase, " ");
    }
    term_matches("make", &stripped)
}

/// `followthrough_lines()`: after produce language (or work with a Layer 0 match), the close-out
/// line; for work with no match, a visible miss.
fn followthrough(utterance: &str, any_layer0: bool, reference_tools: bool) -> Vec<String> {
    let (close_out, miss) = if reference_tools {
        (FOLLOWTHROUGH_CLOSE_OUT, FOLLOWTHROUGH_LAYER0_MISS)
    } else {
        (
            FOLLOWTHROUGH_CLOSE_OUT_PLAIN,
            FOLLOWTHROUGH_LAYER0_MISS_PLAIN,
        )
    };
    let lowered = utterance.to_lowercase();
    let produce = PRODUCE_TERMS.iter().any(|t| term_matches(t, &lowered));
    let work = has_work_verb(&lowered);
    if produce || (any_layer0 && work) {
        vec![close_out.to_owned()]
    } else if work && !any_layer0 {
        vec![miss.to_owned()]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    /// The Python router's own fixture workspace, plus a knowledge index and load chains.
    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        write(
            r,
            REGISTRY,
            r#"{
              "skills": {
                "fixture-audit": {"triggers": ["audit"], "governed_by": ["qa"]},
                "fixture-linear-algebra": {"triggers": ["vector"], "related": ["fixture-audit", "geometry"],
                                           "governed_by": ["qa", "a11y-visual"]},
                "fixture-broken": {"triggers": "a, b, c"}
              },
              "load_chains": {
                "fixture-audit": ["fixture-audit"],
                "fixture-linear-algebra": ["math-foundations", "fixture-linear-algebra"]
              }
            }"#,
        );
        write(
            r,
            ROUTES,
            r#"{
              "templates": {"gate": "load `03-skills/qa/SKILL.md` before output"},
              "routes": {
                "zero vector": "read `08-knowledge/fixture/zero-vector.md`",
                "harness": "load `03-skills/fixture-harness/SKILL.md`",
                "quality gate": "$gate"
              }
            }"#,
        );
        write(
            r,
            HINTS,
            r#"{"hints": {"harness audit": "08-knowledge/fixture/harness-audit.md"}}"#,
        );
        write(
            r,
            "08-knowledge/_INDEX.md",
            "# Index\n\n- [[null-space]] — what a matrix sends to zero. Triggers: `null space`, `kernel`\n\
             - [[orphan]] — no file. Triggers: `orphan entry`\n- [[no-triggers]] — none here\n",
        );
        write(r, "08-knowledge/math/null-space.md", "# Null space\n");
        write(
            r,
            "03-skills/fixture-audit/SKILL.md",
            "---\nname: fixture-audit\n---\n",
        );
        dir
    }

    fn text(router: &Router, utterance: &str) -> String {
        router.hints(utterance).lines.join("\n")
    }

    #[test]
    fn longest_match_wins_but_curated_routes_stay() {
        let ws = fixture();
        let r = Router::load(ws.path());
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);

        let t = text(&r, "review the zero vector plan and the harness");
        assert!(t.contains("zero-vector.md"), "{t}");
        assert!(
            !t.contains("fixture-linear-algebra"),
            "contained `vector` is dropped: {t}"
        );

        let t = text(&r, "the zero vector is a vector with every component zero");
        assert!(
            t.contains("fixture-linear-algebra") && t.contains("zero-vector.md"),
            "{t}"
        );

        let t = text(&r, "vector math for the harness");
        assert!(t.contains("fixture-linear-algebra"), "{t}");

        let t = text(&r, "run the harness audit on this plan");
        assert!(
            t.contains("harness-audit.md") && t.contains("fixture-harness"),
            "{t}"
        );
        assert!(
            !t.contains("fixture-audit"),
            "registry `audit` is inside `harness audit`: {t}"
        );

        let t = text(&r, "audit the vector plan");
        assert!(t.contains("fixture-audit"), "{t}");
    }

    #[test]
    fn short_requests_load_skills_but_get_no_hints() {
        let ws = fixture();
        let r = Router::load(ws.path());
        let route = r.route("audit");
        assert_eq!(route.load_set.matched, ["fixture-audit"]);
        assert!(route.hints.lines.is_empty() && !route.hints.any_layer0);
    }

    #[test]
    fn load_sets_merge_chains_foundations_first() {
        let ws = fixture();
        let r = Router::load(ws.path());
        let ls = r.load_set("audit the vector maths");
        assert_eq!(ls.matched, ["fixture-audit", "fixture-linear-algebra"]);
        assert_eq!(
            ls.load,
            [
                "fixture-audit",
                "math-foundations",
                "fixture-linear-algebra"
            ]
        );
        assert_eq!(
            ls.suggest,
            ["geometry"],
            "a related skill already loading isn't suggested"
        );
        assert_eq!(ls.lenses, ["qa", "a11y-visual"]);
        assert_eq!(
            ls.paths,
            [
                "03-skills/fixture-audit/SKILL.md",
                "03-skills/fixture-linear-algebra/SKILL.md"
            ],
            "math-foundations has no file and no registry entry"
        );
    }

    #[test]
    fn a_trigger_string_never_matches_letters() {
        let ws = fixture();
        let r = Router::load(ws.path());
        assert!(r.load_set("a b c and more words here").matched.is_empty());
    }

    #[test]
    fn knowledge_index_and_templates() {
        let ws = fixture();
        let r = Router::load(ws.path());
        let h = r.hints("what is the kernel of this matrix");
        assert_eq!(
            h.hits,
            [Hit {
                trigger: "kernel".into(),
                hint: "knowledge: read `08-knowledge/math/null-space.md` before proceeding".into()
            }]
        );
        let h = r.hints("an orphan entry somewhere");
        assert_eq!(
            h.hits[0].hint,
            "knowledge: read `08-knowledge (entry [[orphan]] — see _INDEX.md)` before proceeding"
        );
        let h = r.hints("passes the quality gate today");
        assert_eq!(h.hits[0].hint, "load `03-skills/qa/SKILL.md` before output");
    }

    #[test]
    fn tiers_are_capped_and_targets_counted_once() {
        let dir = tempfile::tempdir().unwrap();
        let skills: Vec<String> = (0..8)
            .map(|i| format!(r#""s{i}": {{"triggers": ["widget"]}}"#))
            .collect();
        write(
            dir.path(),
            REGISTRY,
            &format!(r#"{{"skills": {{{}}}}}"#, skills.join(",")),
        );
        write(
            dir.path(),
            ROUTES,
            r#"{"routes": {"blue widget": "read `08-knowledge/a/blue.md`", "widget care": "see `08-knowledge/a/blue.md`"}}"#,
        );
        let r = Router::load(dir.path());
        let h = r.hints("blue widget care manual");
        assert_eq!(h.hits.len(), 1, "two routes to one file make one line");
        assert_eq!(h.unique, 1);
        assert_eq!(
            h.lines.len(),
            1,
            "`widget` sits inside both routes: {:?}",
            h.lines
        );

        let h = r.hints("the widget manual");
        assert_eq!(h.hits.len(), 6);
        assert_eq!(
            h.lines.last().unwrap(),
            "- _(+2 more registry trigger match(es) dropped — per-tier cap 6)_"
        );
        assert_eq!(h.unique, 6);
    }

    #[test]
    fn followthrough_after_work() {
        let ws = fixture();
        write(ws.path(), REFERENCE_TOOL, "");
        let r = Router::load(ws.path());
        assert_eq!(
            r.hints("build the vector library").followthrough,
            [FOLLOWTHROUGH_CLOSE_OUT]
        );
        assert_eq!(
            r.hints("build a birdhouse for the garden").followthrough,
            [FOLLOWTHROUGH_LAYER0_MISS]
        );
        assert!(
            r.hints("make sure the garden looks right")
                .followthrough
                .is_empty()
        );
        assert_eq!(
            r.hints("put it in figma").followthrough,
            [FOLLOWTHROUGH_CLOSE_OUT]
        );
        assert!(r.hints("what time is it in tokyo").followthrough.is_empty());
    }

    #[test]
    fn without_the_reference_helpers_the_followthrough_names_none_of_them() {
        // F6: a created workspace has no 09-tools/ scripts, so the lines can't send agents there.
        let ws = fixture();
        let r = Router::load(ws.path());
        let ft = |u: &str| r.hints(u).followthrough;
        assert_eq!(
            ft("build the vector library"),
            [FOLLOWTHROUGH_CLOSE_OUT_PLAIN]
        );
        assert_eq!(
            ft("build a birdhouse for the garden"),
            [FOLLOWTHROUGH_LAYER0_MISS_PLAIN]
        );
        for line in [
            FOLLOWTHROUGH_CLOSE_OUT_PLAIN,
            FOLLOWTHROUGH_LAYER0_MISS_PLAIN,
        ] {
            assert!(
                !line.contains("09-tools") && !line.contains("python3"),
                "{line}"
            );
        }
    }

    #[test]
    fn a_missing_workspace_routes_nothing_and_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let r = Router::load(dir.path());
        assert_eq!(r.warnings.len(), 3);
        assert_eq!(
            r.route("audit the vector plan").load_set,
            LoadSet::default()
        );
    }
}
