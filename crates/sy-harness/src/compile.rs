//! The harness compiler (docs/plan/10-harness-compiler.md; Stage H items 18–23).
//!
//! A role (a job, a role or a domain mix) says what a workspace must support. The compiler reads
//! it against the harness library and one workspace and writes a **supply plan**: what each of the
//! role's harnesses needs that the workspace lacks, and the cheapest fill for each need.
//!
//! - **Select:** the role's outputs pick harnesses from the library; an output with none is
//!   reported as uncovered, for a person to write one (D116).
//! - **Lower:** every supply gap the resolver reports becomes a requirement: a role in the model
//!   (a hub, spokes, a foundation, a framework, knowledge, a reference) with the criteria that need
//!   it. Gaps that ask for the same thing merge, so one hub serves every harness that wants it.
//! - **Fill, cheapest first** (D126): **wire** an existing node (a field added, nothing written
//!   new) when one already does the job; else **compose** a skill or framework, or **source**
//!   knowledge or a reference, as a draft. Wiring that changes what a node means is offered as an
//!   alternative, never chosen for the person.
//! - **Native drafts** (D127): every draft follows this workspace's own conventions, learned from
//!   its files (where each kind lives, its frontmatter keys and list style, shared values, the
//!   headings its siblings use, name prefixes), at the role's level in the domain. Drafts carry
//!   Create's outline marker, so `sy check` flags them until they're written, and a research brief
//!   for the reference track (D129): the engine itself makes no model or network calls.
//! - **Predict:** the plan is applied to a copy of the workspace in memory and every harness is
//!   resolved again, so the plan says what its supply resolution will be once accepted.
//!
//! Nothing here writes into the workspace (D128): the plan and its drafts go to review.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use sy_model::layout::Class;

use crate::model::{Harness, Level, Role, Selector};
use crate::resolve::{Doc, Skill, State, Workspace, hits, norm, resolve, score};

/// The skill registries the reference track may search for something to adopt. Trust rides with
/// each; nothing is fetched by the engine (D129).
const REGISTRIES: [(&str, &str); 4] = [
    ("anthropics/skills", "trusted anchor"),
    ("agentskills.io", "trusted anchor"),
    ("skills.sh", "unvetted: audit before adopting anything"),
    (
        "community repositories",
        "unvetted: audit before adopting anything",
    ),
];

/// The outline marker Create writes (sy-plan's author module and `skills.outline` look for it).
const OUTLINE: &str = "> **To be written.**";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SupplyPlan {
    pub role: RoleRef,
    /// The workspace's layout, by its name.
    pub layout: String,
    pub harnesses: Vec<HarnessSupply>,
    pub uncovered: Vec<Uncovered>,
    pub requirements: Vec<Requirement>,
    /// What the compiler learned about how this workspace writes each kind of node.
    pub conventions: BTreeMap<String, Convention>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoleRef {
    pub id: String,
    pub version: u32,
    pub hash: String,
}

/// Selectors that resolved and that were gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Count {
    pub resolved: usize,
    pub gaps: usize,
}

impl Count {
    /// Supply resolution, as in plan 09 §8.
    pub fn share(self) -> f64 {
        let bound = self.resolved + self.gaps;
        if bound == 0 {
            1.0
        } else {
            self.resolved as f64 / bound as f64
        }
    }
}

/// One harness the role needs, before and after the plan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HarnessSupply {
    pub id: String,
    pub weight: String,
    pub level: String,
    /// How the harness was picked: named by the role, or matched to an output by its words.
    pub picked: String,
    pub hub: Option<String>,
    pub before: Count,
    pub after: Count,
}

/// An output the role makes that no harness in the library covers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Uncovered {
    pub output: String,
    pub weight: String,
    pub terms: Vec<String>,
    pub note: String,
    /// A harness outline for the output, schema-valid, with one unbound criterion to write with
    /// the owner and propose (D116). None when the role named a harness id that isn't there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skeleton: Option<Harness>,
}

/// What a workspace needs so a role's harnesses can supply their criteria.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Requirement {
    pub id: String,
    /// `hub`, `foundation`, `spokes`, `framework`, `knowledge` or `reference`.
    pub node: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    pub words: Vec<String>,
    pub weight: String,
    pub level: String,
    pub needed_by: Vec<Need>,
    pub fill: Fill,
}

/// One criterion a requirement serves.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Need {
    pub harness: String,
    pub criterion: String,
    pub level: Level,
    pub statement: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fill {
    /// `wire`, `compose` or `source`.
    pub action: String,
    /// Field edits to existing files, applied when the plan is accepted.
    pub wires: Vec<Wire>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<Draft>,
    /// Wiring that would also fill the need but changes what a node means: the person's call.
    pub alternatives: Vec<Wire>,
    /// Existing nodes on the same words, to link from the draft or cite.
    pub nearby: Vec<Near>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub research: Option<Research>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wire {
    pub path: String,
    pub field: String,
    pub add: Vec<String>,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Draft {
    pub path: String,
    pub name: String,
    pub content: String,
    /// Keys the workspace's siblings carry that the compiler can't fill.
    pub unfilled: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Near {
    pub path: String,
    pub why: String,
}

/// The reference track's brief for one draft: done by an agent or a person, never the engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Research {
    pub questions: Vec<String>,
    pub seek: Vec<String>,
    pub registries: Vec<String>,
    pub done_when: Vec<String>,
}

/// How a workspace writes one kind of node, learned from its files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Convention {
    pub count: usize,
    /// Where a new one goes: `{name}`, `{slug}`, `{domain}` and `{n}` are filled per draft.
    pub path: Option<String>,
    /// Frontmatter keys most siblings carry, in their usual order.
    pub keys: Vec<String>,
    /// Keys under `metadata` (the Agent Skills spec's form), when the workspace nests them.
    pub nested: bool,
    /// `flow` (`[a, b]`), `block` (`- a` lines) or `comma` (`"a, b"`).
    pub lists: String,
    /// Values most siblings share, such as a spec version.
    pub constants: BTreeMap<String, String>,
    /// `##` headings most siblings use, in their usual order.
    pub headings: Vec<String>,
    /// A name prefix most siblings share, such as `lead-`.
    pub prefix: Option<String>,
}

/// The order requirements are listed and filled in: a hub before what hangs off it.
const NODES: [&str; 6] = [
    "hub",
    "foundation",
    "spokes",
    "framework",
    "knowledge",
    "reference",
];

/// A gap, lowered: the key it merges on, and what the requirement needs.
struct Gap {
    key: (String, String),
    node: &'static str,
    area: Option<String>,
    domain: Option<String>,
    /// The harness's own domain: where a draft goes when the selector names none.
    home: String,
    words: Vec<String>,
    /// The words that find the requirement's area hub (its own area's, not the harness's).
    hub_words: Vec<String>,
    /// For a hub: the request phrases that select the harness, so the hub routes the same asks.
    triggers: Vec<String>,
    topic: Vec<String>,
    governs: Option<String>,
    weight: String,
    level: (String, Option<String>),
    need: Need,
}

/// A planned node, added to the copy of the workspace that predicts the plan's effect.
enum Planned {
    Skill(Skill),
    Doc(Doc),
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// A slug cut to `max` characters at a word boundary.
fn clip(slug: &str, max: usize) -> String {
    if slug.len() <= max {
        return slug.to_owned();
    }
    let mut out = String::new();
    for w in slug.split('-') {
        if out.len() + w.len() + 1 > max {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(w);
    }
    out
}

fn title(name: &str) -> String {
    name.split(['-', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn sorted(words: &[String]) -> Vec<String> {
    let set: BTreeSet<String> = words.iter().map(|w| w.trim().to_lowercase()).collect();
    set.into_iter().filter(|w| !w.is_empty()).collect()
}

fn joined(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A path relative to another file's folder, for links in a draft.
fn rel(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let dir = &from[..from.len().saturating_sub(1)];
    let common = dir.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<&str> = vec![".."; dir.len() - common];
    parts.extend(&to[common..]);
    parts.join("/")
}

// ---------------------------------------------------------------------------------------------
// Conventions (D127)

/// One file's frontmatter and headings, as conventions see them.
struct Shape {
    name: String,
    keys: Vec<String>,
    meta: Vec<String>,
    values: BTreeMap<String, String>,
    lists: Option<&'static str>,
    headings: Vec<String>,
}

fn shape(ws: &Workspace, path: &str, name: &str) -> Shape {
    let raw = sy_model::text::read_to_string_capped(ws.root.join(path)).unwrap_or_default();
    let (fm, body) = sy_index::parse::split_frontmatter(&raw);
    let mut keys = Vec::new();
    let mut meta = Vec::new();
    let mut values = BTreeMap::new();
    let mut lists = None;
    let mut in_meta = false;
    let lines: Vec<&str> = fm.unwrap_or_default().lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let top = !line.starts_with([' ', '\t', '-']);
        let (indent, rest) = if top {
            (0, *line)
        } else {
            (line.len() - line.trim_start().len(), line.trim_start())
        };
        let Some((key, value)) = rest.split_once(':') else {
            continue;
        };
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            continue;
        }
        let value = value.trim();
        // A stamp says where one file came from, not how the workspace writes them: a draft that
        // copied it would claim an origin it doesn't have (L6.8, `seed.provenance`).
        if [
            sy_model::seed::ORIGIN_KEY,
            sy_model::seed::DEFAULT_KEY,
            sy_model::seed::LICENCE_KEY,
        ]
        .contains(&key)
        {
            continue;
        }
        if top {
            in_meta = key == "metadata";
            keys.push(key.to_owned());
        } else if in_meta && indent == 2 {
            meta.push(key.to_owned());
        } else {
            continue;
        }
        if matches!(key, "triggers" | "tags" | "aliases") && lists.is_none() {
            lists = if value.starts_with('[') {
                Some("flow")
            } else if value.is_empty()
                && lines
                    .get(i + 1)
                    .is_some_and(|n| n.trim_start().starts_with("- "))
            {
                Some("block")
            } else if !value.is_empty() {
                Some("comma")
            } else {
                None
            };
        }
        if !value.is_empty() && !value.starts_with(['[', '>', '|']) {
            values.insert(key.to_owned(), value.trim_matches(['"', '\'']).to_owned());
        }
    }
    let headings = body
        .lines()
        .filter_map(|l| l.strip_prefix("## "))
        .map(|h| h.trim().to_owned())
        .filter(|h| !h.is_empty())
        .collect();
    Shape {
        name: name.to_owned(),
        keys,
        meta,
        values,
        lists,
        headings,
    }
}

/// Items present in at least `share` of `lists`, ordered by their average position.
fn common(lists: &[Vec<String>], share: f64, min: usize) -> Vec<String> {
    let mut seen: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for list in lists {
        let mut once = BTreeSet::new();
        for (i, item) in list.iter().enumerate() {
            if once.insert(item.as_str()) {
                let e = seen.entry(item.as_str()).or_default();
                e.0 += 1;
                e.1 += i;
            }
        }
    }
    let need = ((lists.len() as f64) * share).ceil() as usize;
    let mut out: Vec<(usize, &str)> = seen
        .into_iter()
        .filter(|(_, (n, _))| *n >= need.max(min) && *n > 0)
        .map(|(k, (n, pos))| (pos * 100 / n, k))
        .collect();
    out.sort();
    out.into_iter().map(|(_, k)| k.to_owned()).collect()
}

/// The most frequent item, when it reaches `share` of `n`.
fn mode<'a>(items: impl Iterator<Item = &'a str>, n: usize, share: f64) -> Option<String> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for i in items {
        *count.entry(i).or_default() += 1;
    }
    let (best, c) = count
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))?;
    (n > 0 && c as f64 >= n as f64 * share).then(|| best.to_owned())
}

/// Keys the compiler fills itself, so they're never taken as shared constants.
const FILLED: [&str; 20] = [
    "id",
    "type",
    "number",
    "name",
    "description",
    "title",
    "triggers",
    "tags",
    "aliases",
    "tier",
    "kind",
    "hub",
    "domain",
    "area",
    "prerequisites",
    "created",
    "updated",
    "governs",
    "level",
    "seniority",
];

fn learn(shapes: &[Shape], path: Option<String>) -> Convention {
    let n = shapes.len();
    if n == 0 {
        return Convention {
            path,
            lists: "flow".to_owned(),
            ..Convention::default()
        };
    }
    let nested = shapes.iter().filter(|s| !s.meta.is_empty()).count() * 2 > n;
    let keys = common(
        &shapes
            .iter()
            .map(|s| {
                if nested {
                    s.meta.clone()
                } else {
                    s.keys.clone()
                }
            })
            .collect::<Vec<_>>(),
        0.5,
        1,
    );
    let mut constants = BTreeMap::new();
    for k in keys.iter().filter(|k| !FILLED.contains(&k.as_str())) {
        if let Some(v) = mode(
            shapes
                .iter()
                .filter_map(|s| s.values.get(k).map(String::as_str)),
            n,
            0.6,
        ) {
            constants.insert(k.clone(), v);
        }
    }
    let lists = mode(shapes.iter().filter_map(|s| s.lists), n, 0.0).unwrap_or_else(|| {
        if nested {
            "comma".to_owned()
        } else {
            "flow".to_owned()
        }
    });
    let headings = common(
        &shapes
            .iter()
            .map(|s| s.headings.clone())
            .collect::<Vec<_>>(),
        0.4,
        3,
    );
    let prefix = mode(
        shapes
            .iter()
            .filter_map(|s| s.name.split_once('-').map(|(p, _)| p)),
        n,
        0.5,
    )
    .map(|p| format!("{p}-"));
    Convention {
        count: n,
        path,
        keys,
        nested,
        lists,
        constants,
        headings,
        prefix,
    }
}

fn skill_kind(ws: &Workspace, s: &Skill) -> &'static str {
    if ws.is_hub(s) {
        "hub"
    } else if s.tier.as_deref() == Some("foundation") {
        "foundation"
    } else {
        "spoke"
    }
}

/// Learns how this workspace writes each kind of node.
pub fn conventions(ws: &Workspace) -> BTreeMap<String, Convention> {
    let mut out = BTreeMap::new();
    let skill_path = mode(
        ws.skills
            .iter()
            .filter_map(|s| {
                let p = s.path.replacen(&format!("/{}/", s.name), "/{name}/", 1);
                (p != s.path).then_some(p)
            })
            .collect::<Vec<_>>()
            .iter()
            .map(String::as_str),
        ws.skills.len(),
        0.3,
    );
    for kind in ["hub", "foundation", "spoke"] {
        let shapes: Vec<Shape> = ws
            .skills
            .iter()
            .filter(|s| skill_kind(ws, s) == kind)
            .map(|s| shape(ws, &s.path, &s.name))
            .collect();
        out.insert(kind.to_owned(), learn(&shapes, skill_path.clone()));
    }
    // A kind with no examples writes like its nearest sibling: a foundation like a hub, a hub
    // like a spoke, a spoke like a hub. Only its name prefix stays its own.
    for (kind, from) in [
        ("hub", "spoke"),
        ("spoke", "hub"),
        ("foundation", "hub"),
        ("foundation", "spoke"),
    ] {
        if out[kind].count == 0 && out[from].count > 0 {
            let mut c = out[from].clone();
            c.count = 0;
            c.prefix = None;
            c.headings.clear();
            out.insert(kind.to_owned(), c);
        }
    }
    for kind in ["framework", "knowledge", "reference"] {
        let docs: Vec<&Doc> = ws.docs.iter().filter(|d| d.kind == kind).collect();
        let paths: Vec<String> = docs
            .iter()
            .map(|d| {
                let parts: Vec<&str> = d.path.split('/').collect();
                let parent = parts[..parts.len() - 1].join("/");
                let numbered = parts.last().is_some_and(|f| {
                    f.len() > 3
                        && f.as_bytes()[..2].iter().all(u8::is_ascii_digit)
                        && &f[2..3] == "-"
                });
                match kind {
                    "knowledge" if parts.len() >= 3 => {
                        format!("{}/{{domain}}/{{slug}}.md", parts[0])
                    }
                    "framework" if numbered => format!("{parent}/{{n}}-{{slug}}.md"),
                    _ if parent.is_empty() => "{slug}.md".to_owned(),
                    _ => format!("{parent}/{{slug}}.md"),
                }
            })
            .collect();
        let path = mode(paths.iter().map(String::as_str), paths.len(), 0.0);
        let shapes: Vec<Shape> = docs
            .iter()
            .map(|d| {
                let stem = Path::new(&d.path)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                shape(ws, &d.path, &stem)
            })
            .collect();
        let mut c = learn(&shapes, path);
        c.prefix = None;
        out.insert(kind.to_owned(), c);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Rendering drafts

enum Val {
    Text(String),
    List(Vec<String>),
    /// Written as is: a number.
    Raw(String),
}

fn yaml_text(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let plain = !one.is_empty()
        && one
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
        && !one.starts_with(['-', ' '])
        && !matches!(one.as_str(), "true" | "false" | "null" | "yes" | "no")
        // A number would be read as one ("2.0" is a version, not a float).
        && one.parse::<f64>().is_err();
    if plain {
        one
    } else {
        format!("\"{}\"", one.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Frontmatter in the workspace's own form: its key order, nesting and list style.
fn frontmatter(conv: &Convention, values: Vec<(&str, Val)>) -> (String, Vec<String>) {
    let mut vals: BTreeMap<&str, Val> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for (k, v) in values {
        order.push(k.to_owned());
        vals.insert(k, v);
    }
    let mut keys: Vec<String> = conv
        .keys
        .iter()
        .filter(|k| vals.contains_key(k.as_str()) || conv.constants.contains_key(*k))
        .cloned()
        .collect();
    for k in &order {
        if !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    let unfilled: Vec<String> = conv
        .keys
        .iter()
        .filter(|k| {
            !vals.contains_key(k.as_str()) && !conv.constants.contains_key(*k) && *k != "metadata"
        })
        .cloned()
        .collect();
    let value = |k: &str, comma: bool| -> String {
        match vals.get(k) {
            Some(Val::Text(t)) => yaml_text(t),
            Some(Val::Raw(r)) => r.clone(),
            Some(Val::List(items)) if comma => yaml_text(&items.join(", ")),
            Some(Val::List(items)) => match conv.lists.as_str() {
                "comma" => yaml_text(&items.join(", ")),
                "block" => items
                    .iter()
                    .map(|i| format!("\n  - {}", yaml_text(i)))
                    .collect::<String>(),
                _ => format!(
                    "[{}]",
                    items
                        .iter()
                        .map(|i| yaml_text(i))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            },
            None => yaml_text(conv.constants.get(k).map(String::as_str).unwrap_or("")),
        }
    };
    let mut out = String::from("---\n");
    if conv.nested {
        // The Agent Skills spec: name and description on top, the rest under metadata as text.
        for k in ["name", "description"] {
            if vals.contains_key(k) {
                out.push_str(&format!("{k}: {}\n", value(k, false)));
            }
        }
        out.push_str("metadata:\n");
        for k in keys
            .iter()
            .filter(|k| !matches!(k.as_str(), "name" | "description"))
        {
            out.push_str(&format!("  {k}: {}\n", value(k, true)));
        }
    } else {
        for k in &keys {
            let v = value(k, false);
            let sep = if v.starts_with('\n') { "" } else { " " };
            out.push_str(&format!("{k}:{sep}{v}\n"));
        }
    }
    out.push_str("---\n");
    (out, unfilled)
}

/// Default sections per kind, when the workspace's siblings share none of their own.
fn default_sections(kind: &str, how: &str) -> Vec<(String, String)> {
    let s = |h: &str, p: &str| (h.to_owned(), p.to_owned());
    match kind {
        "hub" => vec![
            s(
                "What this covers",
                "the area this hub owns, and where its edges are",
            ),
            s("Spokes", "each spoke, with one line on when to use it"),
            s(
                "Standards for the whole area",
                "the quality bar that holds whichever spoke is in use",
            ),
        ],
        "foundation" => vec![
            s(
                "The ideas everything here builds on",
                "the few ideas every skill in the area assumes, each with why it matters",
            ),
            s("Mistakes to avoid", "the specific mistakes to stop making"),
        ],
        "spoke" => vec![
            s(
                "When to use this",
                "the moments and tasks that should load it, and what it doesn't cover",
            ),
            s("How to do it well", &format!("write {how}")),
            s(
                "A worked example",
                "one example from start to finish: what came in, the decision, what went out",
            ),
            s("Mistakes to avoid", "the specific mistakes to stop making"),
        ],
        "framework" => vec![
            s("What it governs", "the work this framework applies to"),
            s("The rules", "each rule, numbered, testable as written"),
            s(
                "How it's checked",
                "for each rule, the check or the person that decides it",
            ),
        ],
        "knowledge" => vec![
            s(
                "Summary",
                "the finding in two or three sentences, as of its date",
            ),
            s("Findings", "each claim with its source"),
            s(
                "Confidence and limits",
                "how sure, and what would change it",
            ),
        ],
        _ => vec![
            s(
                "The standard",
                "what it is, who maintains it, its version and date",
            ),
            s(
                "What it requires",
                "the requirements that bear on the criteria above",
            ),
        ],
    }
}

struct DraftSpec<'a> {
    kind: &'a str,
    path: String,
    name: String,
    heading: String,
    fm: Vec<(&'a str, Val)>,
    level: (String, Option<String>),
    needs: &'a [Need],
    nearby: &'a [Near],
    spokes_prompt: Option<String>,
    hub_link: Option<String>,
}

fn render(conv: &Convention, d: DraftSpec, role: &Role) -> Draft {
    render_for(conv, d, &format!("the {} role", role.title))
}

/// [`render`], for whoever the draft is for: a role, or a gathering from local knowledge (L1.7).
/// A draft with no criteria to meet has no "What this must make possible" section.
fn render_for(conv: &Convention, d: DraftSpec, by: &str) -> Draft {
    let (fm, unfilled) = frontmatter(conv, d.fm);
    let (note, how, extras) = sy_plan::create::altitude(&d.level.0, d.level.1.as_deref());
    let mut body = format!(
        "\n# {}\n\n{OUTLINE} Drafted by the harness compiler for {by}. Replace each _(…)_ prompt with the real thing; the frontmatter stays the source of the name, description and triggers.\n>\n> **Level:** {note}\n\n",
        d.heading
    );
    if !d.needs.is_empty() {
        body.push_str("## What this must make possible\n\nHarnesses gate work on these criteria; this is what an agent reads to meet them.\n\n");
    }
    for n in d.needs {
        let level = match n.level {
            Level::Must => "must",
            Level::MustNot => "must not",
            Level::Should => "should",
        };
        body.push_str(&format!(
            "- **{} {} ({level}):** {}\n",
            n.harness, n.criterion, n.statement
        ));
    }
    if !d.needs.is_empty() {
        body.push('\n');
    }
    let learned: Vec<(String, String)> = conv
        .headings
        .iter()
        .filter(|h| {
            let n = norm(h);
            !n.contains("source") && !n.contains("related") && !n.contains("see also")
        })
        .map(|h| {
            (
                h.clone(),
                format!(
                    "as this workspace's other {} write this section",
                    plural(d.kind)
                ),
            )
        })
        .collect();
    // The siblings' own headings first; the defaults fill in when they share fewer than three.
    let mut sections = learned;
    if sections.len() < 3 {
        for (h, p) in default_sections(d.kind, how) {
            if !sections.iter().any(|(x, _)| norm(x) == norm(&h)) {
                sections.push((h, p));
            }
        }
    }
    if let Some(p) = &d.spokes_prompt {
        match sections.iter_mut().find(|(h, _)| norm(h).contains("spoke")) {
            Some(s) => s.1 = p.clone(),
            None => sections.push(("Spokes".to_owned(), p.clone())),
        }
    }
    if matches!(d.kind, "hub" | "foundation" | "spoke") {
        for (h, p) in extras {
            if !sections.iter().any(|(x, _)| x == h) {
                sections.push((h.to_owned(), p.to_owned()));
            }
        }
    }
    for (h, p) in sections {
        body.push_str(&format!("## {h}\n\n_({p})_\n\n"));
    }
    body.push_str("## Related\n\n");
    if let Some(h) = &d.hub_link {
        body.push_str(&format!("- **Hub:** {h}\n"));
    }
    for n in d.nearby {
        let name = Path::new(&n.path)
            .parent()
            .filter(|_| n.path.ends_with("/SKILL.md"))
            .and_then(|p| p.file_name())
            .or_else(|| Path::new(&n.path).file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        body.push_str(&format!(
            "- [{name}]({}) — {}\n",
            rel(&d.path, &n.path),
            n.why
        ));
    }
    if d.hub_link.is_none() && d.nearby.is_empty() {
        body.push_str("_(the nodes this one leans on, linked)_\n");
    }
    body.push_str(&format!(
        "\n## Sources & further reading\n\n_(the references the research brief finds, each with its title, publisher, date and link; a composed {} that cites nothing is unfinished)_\n",
        d.kind
    ));
    Draft {
        path: d.path,
        name: d.name,
        content: fm + &body,
        unfilled,
    }
}

// ---------------------------------------------------------------------------------------------
// Compiling

/// Places a draft: the convention's path, or the first fallback the layout types as `node_type`.
fn place(
    ws: &Workspace,
    pattern: Option<&str>,
    fallbacks: &[&str],
    node_type: &str,
    fill: &dyn Fn(&str) -> String,
    taken: &BTreeSet<String>,
) -> Option<String> {
    let typed = |p: &str| matches!(ws.layout.classify(p), Class::Typed { node_type: t, .. } if t.as_str() == node_type);
    let candidates = pattern.into_iter().chain(fallbacks.iter().copied());
    for pat in candidates {
        let base = fill(pat);
        if !typed(&base) {
            continue;
        }
        let mut path = base.clone();
        let mut n = 2;
        while taken.contains(&path) || ws.root.join(&path).exists() {
            path = base.replacen(".md", &format!("-{n}.md"), 1);
            if path.ends_with("/SKILL.md") {
                // A skill's name is its folder.
                path = base.replacen("/SKILL.md", &format!("-{n}/SKILL.md"), 1);
            }
            n += 1;
        }
        return Some(path);
    }
    None
}

/// How strongly a skill carries the words: a hit in its triggers, aliases or name counts two, a
/// hit only in its description one (descriptions are loose prose).
fn strength(s: &Skill, words: &[String]) -> (usize, Vec<String>) {
    let mut n = 0;
    let mut hit = Vec::new();
    for w in words {
        if hits(&s.words, w) {
            n += 2;
            hit.push(w.clone());
        } else if hits(std::slice::from_ref(&s.about), w) {
            n += 1;
            hit.push(w.clone());
        }
    }
    (n, hit)
}

/// Enough of the words to act on: two, or every one when there are fewer.
fn enough(hit: usize, words: &[String]) -> bool {
    hit >= words.len().clamp(1, 2)
}

fn near(ws: &Workspace, words: &[String], skip: &BTreeSet<String>) -> Vec<Near> {
    let mut found: Vec<(usize, String, Vec<String>)> = Vec::new();
    for s in &ws.skills {
        let (n, h) = strength(s, words);
        if n >= 2 && enough(h.len(), words) && !skip.contains(&s.path) {
            found.push((n, s.path.clone(), h));
        }
    }
    for d in &ws.docs {
        let h: Vec<String> = words
            .iter()
            .filter(|w| hits(&d.words, w))
            .cloned()
            .collect();
        if !h.is_empty() && !skip.contains(&d.path) {
            found.push((h.len() * 2, d.path.clone(), h));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found
        .into_iter()
        .take(6)
        .map(|(_, path, h)| Near {
            path,
            why: format!("carries: {}", h.join(", ")),
        })
        .collect()
}

fn research(node: &str, area: Option<&str>, level: &str, needs: &[Need]) -> Research {
    let mut questions: Vec<String> = needs
        .iter()
        .map(|n| {
            format!(
                "What do the leading standards and practitioners say about this: {}",
                n.statement
            )
        })
        .collect();
    if node == "hub"
        && let Some(a) = area
    {
        questions.insert(
            0,
            format!(
                "What does {level}-level {a} practice cover, which methods does it route to, and what bar does it hold?"
            ),
        );
    }
    let seek: Vec<String> = match node {
        "knowledge" => vec![
            "primary sources, each with its date",
            "recent reviews of the evidence",
        ],
        "reference" => vec!["the normative standard itself, with its version and date"],
        "framework" => vec!["established operating models or quality frameworks for the area"],
        _ => vec![
            "canonical texts on the method",
            "guidance from the area's professional bodies or standards groups",
            "a leading practitioner's published method",
        ],
    }
    .into_iter()
    .map(str::to_owned)
    .collect();
    let registries = if matches!(node, "hub" | "spokes" | "foundation") {
        REGISTRIES
            .iter()
            .map(|(id, trust)| format!("{id} ({trust})"))
            .collect()
    } else {
        Vec::new()
    };
    Research {
        questions,
        seek,
        registries,
        done_when: vec![
            "every source has a title, publisher, date and a link that resolves".to_owned(),
            "no quote over 15 words; everything else in the workspace's own words".to_owned(),
            "anything adopted from a registry keeps its licence and is pinned to a hash".to_owned(),
            "every _(…)_ prompt in the draft is replaced".to_owned(),
        ],
    }
}

/// Lowers one gap selector into what it asks for.
fn lower(h: &Harness, sel: &Selector, need: Need, weight: &str, role: &Role) -> Option<Gap> {
    let own = |area: &str, terms: &[String]| -> Vec<String> {
        let mut w = if area == h.scope.area {
            h.scope.terms.clone()
        } else {
            terms.to_vec()
        };
        w.push(area.to_owned());
        sorted(&w)
    };
    let level = |area: &str| role.level_for(&h.scope.domain, area);
    let base = |key: (String, String), node: &'static str| Gap {
        key,
        node,
        area: None,
        domain: None,
        home: h.scope.domain.clone(),
        words: Vec::new(),
        hub_words: Vec::new(),
        triggers: Vec::new(),
        topic: Vec::new(),
        governs: None,
        weight: weight.to_owned(),
        level: level(&h.scope.area),
        need: need.clone(),
    };
    Some(match sel {
        Selector::Hub { area, terms } => Gap {
            area: Some(area.clone()),
            domain: Some(h.scope.domain.clone()),
            words: own(area, terms),
            hub_words: own(area, terms),
            triggers: if *area == h.scope.area {
                h.scope.triggers.clone()
            } else {
                Vec::new()
            },
            level: level(area),
            ..base(("hub".into(), area.clone()), "hub")
        },
        Selector::Foundation { area, terms } => Gap {
            area: Some(area.clone()),
            domain: Some(h.scope.domain.clone()),
            words: own(area, terms),
            hub_words: own(area, terms),
            level: level(area),
            ..base(("foundation".into(), area.clone()), "foundation")
        },
        Selector::Spokes { area, topic, terms } => Gap {
            area: Some(area.clone()),
            domain: Some(h.scope.domain.clone()),
            words: sorted(topic),
            hub_words: own(area, terms),
            topic: topic.clone(),
            level: level(area),
            ..base(
                (
                    "spokes".into(),
                    format!("{area}:{}", sorted(topic).join(",")),
                ),
                "spokes",
            )
        },
        Selector::Framework { governs, terms } => {
            let mut w = terms.clone();
            w.push(governs.clone());
            Gap {
                domain: Some(h.scope.domain.clone()),
                words: sorted(&w),
                governs: Some(governs.clone()),
                ..base(("framework".into(), governs.clone()), "framework")
            }
        }
        Selector::Knowledge { domain, triggers } => Gap {
            domain: domain.clone(),
            words: sorted(triggers),
            ..base(
                (
                    "knowledge".into(),
                    format!(
                        "{}:{}",
                        domain.clone().unwrap_or_default(),
                        sorted(triggers).join(",")
                    ),
                ),
                "knowledge",
            )
        },
        Selector::Reference { topic } => Gap {
            words: sorted(topic),
            ..base(("reference".into(), sorted(topic).join(",")), "reference")
        },
        Selector::Intent(_) | Selector::Values { .. } => return None,
    })
}

/// A harness outline for an output no harness covers: the output's id and words, its area's hub
/// as supply, and one unbound criterion that says it's still to be written. Checked against the
/// schema, so a proposal of it is a valid harness from the start.
fn skeleton(role: &Role, output: &str, terms: &[String]) -> Option<Harness> {
    use crate::model::{Check, Criterion, Modes, Policy, Scope};
    let (area, tail) = output.split_once('.')?;
    let domain = role
        .domains
        .iter()
        .find(|d| d.areas.iter().any(|a| a == area) || d.domain == area)
        .or(role.domains.first())
        .map(|d| d.domain.clone())?;
    let h = Harness {
        id: output.to_owned(),
        kind: "harness".to_owned(),
        version: 1,
        title: format!("A {}", tail.replace('-', " ")),
        summary: Some(format!(
            "Outline drafted by the harness compiler for the {} role: write its criteria with the owner, then propose it.",
            role.title
        )),
        scope: Scope {
            domain,
            area: area.to_owned(),
            output: tail.to_owned(),
            kind: None,
            triggers: terms.to_vec(),
            terms: terms.to_vec(),
        },
        criteria: vec![Criterion {
            id: "c1".to_owned(),
            level: Level::Must,
            statement: format!(
                "To be written: what must be true of a good {} before it counts as done.",
                tail.replace('-', " ")
            ),
            why: None,
            supply: vec![Selector::Hub {
                area: area.to_owned(),
                terms: terms.to_vec(),
            }],
            check: Check::Unbound {
                note:
                    "An outline: write the criteria with the owner and propose the harness (D116)."
                        .to_owned(),
            },
            evidence: Vec::new(),
        }],
        policy: Policy {
            retry_cap: 3,
            escape: "blocked:needs-person".to_owned(),
            modes: Modes {
                explore: "report".to_owned(),
                ship: "block".to_owned(),
            },
            proposals_per_day: Some(5),
        },
        amendments: Vec::new(),
    };
    Harness::parse(&serde_json::to_string(&h).ok()?).ok()
}

/// Harnesses the role needs: those it names, then a library harness matched to an output by its
/// words. Core before supporting, each once.
fn select<'a>(
    role: &Role,
    library: &'a [Harness],
) -> (Vec<(&'a Harness, String, String)>, Vec<Uncovered>) {
    let mut picked: Vec<(&Harness, String, String)> = Vec::new();
    let mut uncovered = Vec::new();
    let mut entries: Vec<_> = role.produces.iter().collect();
    entries.sort_by_key(|p| p.weight != "core");
    for p in entries {
        let found = match (&p.harness, &p.output) {
            (Some(id), _) => library
                .iter()
                .find(|h| &h.id == id)
                .map(|h| (h, "named by the role".to_owned())),
            (None, Some(out)) => library
                .iter()
                .find(|h| &h.id == out)
                .map(|h| (h, "its id matches the output".to_owned()))
                .or_else(|| {
                    let words: Vec<String> = p.terms.iter().map(|t| norm(t)).collect();
                    library
                        .iter()
                        .map(|h| {
                            let mut hw: Vec<String> =
                                h.scope.terms.iter().map(|t| norm(t)).collect();
                            hw.extend(h.scope.triggers.iter().map(|t| norm(t)));
                            (score(&hw, &words), h)
                        })
                        .filter(|(n, _)| *n >= 2)
                        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.id.cmp(&a.1.id)))
                        .map(|(_, h)| (h, "matched to the output by its words".to_owned()))
                }),
            _ => None,
        };
        match found {
            Some((h, how)) => {
                if !picked.iter().any(|(x, _, _)| x.id == h.id) {
                    picked.push((h, p.weight.clone(), how));
                }
            }
            None => uncovered.push(Uncovered {
                output: p.harness.clone().or(p.output.clone()).unwrap_or_default(),
                weight: p.weight.clone(),
                terms: p.terms.clone(),
                note: if p.harness.is_some() {
                    "the role names a harness the library doesn't have".to_owned()
                } else {
                    "no harness covers this output yet: an outline is drafted to write and propose (D116)"
                        .to_owned()
                },
                skeleton: p
                    .output
                    .as_deref()
                    .and_then(|out| skeleton(role, out, &p.terms)),
            }),
        }
    }
    (picked, uncovered)
}

/// Compiles a role's supply plan for one workspace. `date` stamps drafts (`created`, `updated`).
pub fn compile(role: &Role, library: &[Harness], ws: &Workspace, date: &str) -> SupplyPlan {
    let (picked, uncovered) = select(role, library);
    let conv = conventions(ws);

    // Lower every gap, merging those that ask for the same thing.
    let mut merged: BTreeMap<(String, String), (Gap, BTreeSet<Need>)> = BTreeMap::new();
    let mut add = |g: Gap| {
        let need = g.need.clone();
        let e = merged
            .entry(g.key.clone())
            .or_insert_with(|| (g, BTreeSet::new()));
        e.1.insert(need);
    };
    for (h, weight, _) in &picked {
        let r = resolve(h, ws);
        for (c, cs) in h.criteria.iter().zip(&r.criteria) {
            let need = Need {
                harness: h.id.clone(),
                criterion: c.id.clone(),
                level: c.level,
                statement: c.statement.clone(),
            };
            for b in cs.supply.iter().filter(|b| b.state == State::Gap) {
                if let Some(g) = lower(h, &b.selector, need.clone(), weight, role) {
                    // Spokes or a foundation with no hub need the hub first.
                    let area = g.area.clone();
                    let node = g.node;
                    let hub_words = g.hub_words.clone();
                    add(g);
                    if let (Some(a), "spokes" | "foundation") = (area, node)
                        && ws.hub_for(&a, &h.scope.domain, &hub_words).is_none()
                    {
                        let terms = match &b.selector {
                            Selector::Spokes { terms, .. } | Selector::Foundation { terms, .. } => {
                                terms.clone()
                            }
                            _ => Vec::new(),
                        };
                        if let Some(hub) = lower(
                            h,
                            &Selector::Hub { area: a, terms },
                            need.clone(),
                            weight,
                            role,
                        ) {
                            add(hub);
                        }
                    }
                }
            }
        }
    }
    let mut gaps: Vec<(Gap, Vec<Need>)> = merged
        .into_values()
        .map(|(mut g, needs)| {
            // A merged requirement is core when any harness it serves is.
            if needs.iter().any(|n| {
                picked
                    .iter()
                    .any(|(h, w, _)| h.id == n.harness && w == "core")
            }) {
                g.weight = "core".to_owned();
            }
            (g, needs.into_iter().collect())
        })
        .collect();
    gaps.sort_by(|a, b| {
        (a.0.weight != "core")
            .cmp(&(b.0.weight != "core"))
            .then(
                NODES
                    .iter()
                    .position(|n| *n == a.0.node)
                    .cmp(&NODES.iter().position(|n| *n == b.0.node)),
            )
            .then(a.0.key.cmp(&b.0.key))
    });

    // Hub names first: the existing hub, or the one a draft will add, so spokes can name it.
    let hub_conv = &conv["hub"];
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut hubs: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
    for (g, _) in gaps.iter().filter(|(g, _)| g.node == "hub") {
        let area = g.area.clone().unwrap_or_default();
        let prefix = hub_conv
            .prefix
            .clone()
            .unwrap_or_else(|| "lead-".to_owned());
        // A hub named for the area (`lead-accessibility-architect` for accessibility) is the
        // area's hub already in all but its label: adopting the area changes no route.
        let named = ws
            .skills
            .iter()
            .filter(|s| ws.is_hub(s) && s.area.is_none() && hits(&[norm(&s.name)], &area))
            .min_by(|a, b| a.name.len().cmp(&b.name.len()).then(a.name.cmp(&b.name)));
        match named {
            Some(s) => hubs.insert(area.clone(), (s.name.clone(), Some(s.path.clone()))),
            None => hubs.insert(area.clone(), (format!("{prefix}{}", slug(&area)), None)),
        };
    }
    let foundation_of: BTreeMap<String, String> = gaps
        .iter()
        .filter(|(g, _)| g.node == "foundation")
        .filter_map(|(g, _)| {
            let area = g.area.clone()?;
            let prefix = conv["foundation"]
                .prefix
                .clone()
                .unwrap_or_else(|| "foundations-".to_owned());
            Some((area.clone(), format!("{prefix}{}", slug(&area))))
        })
        .collect();

    let mut next_framework = ws
        .docs
        .iter()
        .filter(|d| d.kind == "framework")
        .filter_map(|d| {
            Path::new(&d.path)
                .file_name()
                .and_then(|f| f.to_str())
                .and_then(|f| f.get(..2))
                .and_then(|n| n.parse::<u32>().ok())
        })
        .max()
        .unwrap_or(0)
        + 1;
    let mut overlay = ws.clone();
    let mut planned: Vec<Planned> = Vec::new();
    let mut requirements = Vec::new();
    for (i, (g, needs)) in gaps.iter().enumerate() {
        let area = g.area.clone().unwrap_or_default();
        let domain = g.domain.clone().unwrap_or_else(|| "general".to_owned());
        let existing_hub = ws
            .hub_for(&area, &domain, &g.hub_words)
            .map(|s| (s.name.clone(), s.path.clone()));
        let hub_name = existing_hub
            .as_ref()
            .map(|(n, _)| n.clone())
            .or_else(|| hubs.get(&area).map(|(n, _)| n.clone()));
        let mut fill = Fill {
            action: "compose".to_owned(),
            wires: Vec::new(),
            draft: None,
            alternatives: Vec::new(),
            nearby: Vec::new(),
            research: None,
            note: None,
        };
        let mut skip: BTreeSet<String> = BTreeSet::new();
        let skill_fill = |name: &str| {
            let name = name.to_owned();
            move |pat: &str| pat.replace("{name}", &name)
        };
        match g.node {
            "hub" => {
                if let (name, Some(path)) = hubs[&area].clone() {
                    fill.action = "wire".to_owned();
                    fill.wires.push(Wire {
                        path: path.clone(),
                        field: "area".to_owned(),
                        add: vec![area.clone()],
                        why: format!("{name} is named for the {area} area; adopting it as the area's hub changes no route"),
                    });
                    skip.insert(path);
                    fill.nearby = near(ws, &g.words, &skip);
                } else {
                    // A hub of another domain whose words carry the area could take the area on,
                    // but that changes what it means: offered, not chosen.
                    let mut cands: Vec<(usize, &Skill)> = ws
                        .skills
                        .iter()
                        .filter(|s| ws.is_hub(s))
                        .map(|s| (score(&s.words, &g.words), s))
                        .filter(|(n, _)| enough(*n, &g.words))
                        .collect();
                    cands.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
                    for (_, s) in cands.into_iter().take(2) {
                        fill.alternatives.push(Wire {
                        path: s.path.clone(),
                        field: "area".to_owned(),
                        add: vec![area.clone()],
                        why: format!(
                            "{} already routes some {area} asks; adopting the area makes it the {area} hub",
                            s.name
                        ),
                    });
                        skip.insert(s.path.clone());
                    }
                    let name = hubs[&area].0.clone();
                    let path = place(
                        ws,
                        hub_conv.path.as_deref(),
                        &[
                            "03-skills/{name}/SKILL.md",
                            ".claude/skills/{name}/SKILL.md",
                            "skills/{name}/SKILL.md",
                        ],
                        "skill",
                        &skill_fill(&name),
                        &taken,
                    );
                    fill.nearby = near(ws, &g.words, &skip);
                    let spokes: Vec<String> = gaps
                        .iter()
                        .filter(|(o, _)| o.node == "spokes" && o.area.as_deref() == Some(&area))
                        .map(|(o, _)| spoke_name(ws, &name, &area, &o.topic))
                        .collect();
                    let existing: Vec<String> = fill
                        .nearby
                        .iter()
                        .filter(|n| n.path.ends_with("/SKILL.md"))
                        .map(|n| n.path.clone())
                        .collect();
                    let mut prompt = String::from("each spoke, with one line on when to use it");
                    if !spokes.is_empty() {
                        prompt.push_str(&format!("; planned: {}", spokes.join(", ")));
                    }
                    if !existing.is_empty() {
                        prompt.push_str(
                            "; and route to the existing skills under Related where they serve",
                        );
                    }
                    let triggers = if g.triggers.is_empty() {
                        g.words.clone()
                    } else {
                        g.triggers.clone()
                    };
                    let desc = format!(
                        "Leads {area} work: {}. Use for {}.",
                        joined(&g.words),
                        joined(&triggers)
                    );
                    let mut fm: Vec<(&str, Val)> = vec![
                        ("name", Val::Text(name.clone())),
                        ("description", Val::Text(desc.clone())),
                        ("aliases", Val::List(vec![name.clone()])),
                        ("tier", Val::Text("hub".into())),
                        ("domain", Val::Text(domain.clone())),
                        ("area", Val::Text(area.clone())),
                        ("triggers", Val::List(triggers.clone())),
                    ];
                    let prereq: Vec<String> =
                        foundation_of.get(&area).cloned().into_iter().collect();
                    if !prereq.is_empty() || hub_conv.keys.iter().any(|k| k == "prerequisites") {
                        fm.push(("prerequisites", Val::List(prereq.clone())));
                    }
                    fm.extend(level_fields(hub_conv, &g.level));
                    fm.extend(dates(hub_conv, date));
                    fm.extend(identity(
                        ws,
                        hub_conv,
                        role,
                        path.as_deref().unwrap_or_default(),
                    ));
                    if let Some(path) = path {
                        taken.insert(path.clone());
                        fill.draft = Some(render(
                            hub_conv,
                            DraftSpec {
                                kind: "hub",
                                path: path.clone(),
                                name: name.clone(),
                                heading: title(&name),
                                fm,
                                level: g.level.clone(),
                                needs,
                                nearby: &fill.nearby,
                                spokes_prompt: Some(prompt),
                                hub_link: None,
                            },
                            role,
                        ));
                        planned.push(Planned::Skill(Skill {
                            path,
                            name: name.clone(),
                            tier: Some("hub".into()),
                            hub: None,
                            domain: Some(domain.clone()),
                            area: Some(area.clone()),
                            prerequisites: prereq,
                            words: triggers
                                .iter()
                                .map(|t| norm(t))
                                .chain([norm(&name)])
                                .collect(),
                            about: norm(&desc),
                        }));
                    } else {
                        fill.note = Some("no folder in this layout holds skills".into());
                    }
                    fill.research = Some(research("hub", Some(&area), &g.level.0, needs));
                }
            }
            "foundation" => {
                let found: Vec<&Skill> = ws
                    .skills
                    .iter()
                    .filter(|s| {
                        s.tier.as_deref() == Some("foundation") && score(&s.words, &g.words) > 0
                    })
                    .collect();
                if let (Some((hub, hub_path)), Some(f)) = (&existing_hub, found.first()) {
                    fill.action = "wire".into();
                    fill.wires.push(Wire {
                        path: hub_path.clone(),
                        field: "prerequisites".into(),
                        add: vec![f.name.clone()],
                        why: format!(
                            "{} is a foundation on these words; {hub} doesn't load it yet",
                            f.name
                        ),
                    });
                } else {
                    let name = foundation_of[&area].clone();
                    let conv_f = &conv["foundation"];
                    let path = place(
                        ws,
                        conv_f.path.as_deref().or(hub_conv.path.as_deref()),
                        &[
                            "03-skills/{name}/SKILL.md",
                            ".claude/skills/{name}/SKILL.md",
                            "skills/{name}/SKILL.md",
                        ],
                        "skill",
                        &skill_fill(&name),
                        &taken,
                    );
                    if let Some((hub, hub_path)) = &existing_hub {
                        fill.wires.push(Wire {
                            path: hub_path.clone(),
                            field: "prerequisites".into(),
                            add: vec![name.clone()],
                            why: format!("{hub} loads the new foundation first"),
                        });
                    }
                    let desc = format!(
                        "The ideas every {area} skill builds on: {}. Use for {}.",
                        joined(&g.words),
                        joined(&g.words)
                    );
                    let mut fm: Vec<(&str, Val)> = vec![
                        ("name", Val::Text(name.clone())),
                        ("description", Val::Text(desc.clone())),
                        ("aliases", Val::List(vec![name.clone()])),
                        ("tier", Val::Text("foundation".into())),
                        ("domain", Val::Text(domain.clone())),
                        ("area", Val::Text(area.clone())),
                        ("triggers", Val::List(g.words.clone())),
                    ];
                    fm.extend(level_fields(conv_f, &g.level));
                    fm.extend(dates(conv_f, date));
                    fm.extend(identity(
                        ws,
                        conv_f,
                        role,
                        path.as_deref().unwrap_or_default(),
                    ));
                    fill.nearby = near(ws, &g.words, &skip);
                    if let Some(path) = path {
                        taken.insert(path.clone());
                        fill.draft = Some(render(
                            conv_f,
                            DraftSpec {
                                kind: "foundation",
                                path: path.clone(),
                                name: name.clone(),
                                heading: title(&name),
                                fm,
                                level: g.level.clone(),
                                needs,
                                nearby: &fill.nearby,
                                spokes_prompt: None,
                                hub_link: None,
                            },
                            role,
                        ));
                        planned.push(Planned::Skill(Skill {
                            path,
                            name: name.clone(),
                            tier: Some("foundation".into()),
                            hub: None,
                            domain: Some(domain.clone()),
                            area: Some(area.clone()),
                            prerequisites: Vec::new(),
                            words: g.words.iter().map(|t| norm(t)).collect(),
                            about: norm(&desc),
                        }));
                    }
                    fill.research = Some(research("foundation", Some(&area), &g.level.0, needs));
                }
            }
            "spokes" => {
                let hub = hub_name
                    .clone()
                    .unwrap_or_else(|| format!("lead-{}", slug(&area)));
                // Skills on the topic under another hub could move here: offered, not chosen.
                let mut cands: Vec<(usize, &Skill)> = ws
                    .skills
                    .iter()
                    .filter(|s| s.hub.as_deref() != Some(&hub) && !ws.is_hub(s))
                    .map(|s| (score(&s.words, &g.topic), s))
                    .filter(|(n, _)| *n > 0)
                    .collect();
                cands.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
                for (_, s) in cands.into_iter().take(3) {
                    fill.alternatives.push(Wire {
                        path: s.path.clone(),
                        field: "hub".into(),
                        add: vec![hub.clone()],
                        why: format!(
                            "{} covers the topic under {}; moving it changes that hub's routing",
                            s.name,
                            s.hub.clone().unwrap_or_else(|| "no hub".into())
                        ),
                    });
                    skip.insert(s.path.clone());
                }
                let name = spoke_name(ws, &hub, &area, &g.topic);
                let conv_s = &conv["spoke"];
                let path = place(
                    ws,
                    conv_s.path.as_deref(),
                    &[
                        "03-skills/{name}/SKILL.md",
                        ".claude/skills/{name}/SKILL.md",
                        "skills/{name}/SKILL.md",
                    ],
                    "skill",
                    &skill_fill(&name),
                    &taken,
                );
                let desc = format!(
                    "{} for {area} work, so that {}. Use for {}.",
                    title(&g.topic.first().cloned().unwrap_or_default()),
                    lower_first(&needs[0].statement).trim_end_matches('.'),
                    joined(&g.topic)
                );
                let mut fm: Vec<(&str, Val)> = vec![
                    ("name", Val::Text(name.clone())),
                    ("description", Val::Text(desc.clone())),
                    ("aliases", Val::List(vec![name.clone()])),
                    ("tier", Val::Text("spoke".into())),
                    ("domain", Val::Text(domain.clone())),
                    ("area", Val::Text(area.clone())),
                    ("hub", Val::Text(hub.clone())),
                    ("triggers", Val::List(g.topic.clone())),
                ];
                if conv_s.keys.iter().any(|k| k == "prerequisites") {
                    fm.push(("prerequisites", Val::List(vec![hub.clone()])));
                }
                fm.extend(level_fields(conv_s, &g.level));
                fm.extend(dates(conv_s, date));
                fm.extend(identity(
                    ws,
                    conv_s,
                    role,
                    path.as_deref().unwrap_or_default(),
                ));
                fill.nearby = near(ws, &g.words, &skip);
                if let Some(path) = path {
                    taken.insert(path.clone());
                    let hub_path = existing_hub.as_ref().map(|(_, p)| p.clone()).or_else(|| {
                        gaps.iter()
                            .position(|(o, _)| o.node == "hub" && o.area.as_deref() == Some(&area))
                            .and_then(|_| {
                                hub_conv.path.as_deref().map(|p| p.replace("{name}", &hub))
                            })
                    });
                    let hub_link = hub_path.map(|p| format!("[{hub}]({})", rel(&path, &p)));
                    fill.draft = Some(render(
                        conv_s,
                        DraftSpec {
                            kind: "spoke",
                            path: path.clone(),
                            name: name.clone(),
                            heading: title(&name),
                            fm,
                            level: g.level.clone(),
                            needs,
                            nearby: &fill.nearby,
                            spokes_prompt: None,
                            hub_link,
                        },
                        role,
                    ));
                    planned.push(Planned::Skill(Skill {
                        path,
                        name: name.clone(),
                        tier: Some("spoke".into()),
                        hub: Some(hub.clone()),
                        domain: Some(domain.clone()),
                        area: Some(area.clone()),
                        prerequisites: vec![hub.clone()],
                        words: g
                            .topic
                            .iter()
                            .map(|t| norm(t))
                            .chain([norm(&name)])
                            .collect(),
                        about: norm(&desc),
                    }));
                }
                fill.research = Some(research("spokes", Some(&area), &g.level.0, needs));
            }
            "framework" => {
                let governs = g.governs.clone().unwrap_or_default();
                let conv_f = &conv["framework"];
                let n = next_framework;
                next_framework += 1;
                let s = format!("{}-operating-model", slug(&governs));
                let fill_path =
                    |pat: &str| pat.replace("{n}", &format!("{n:02}")).replace("{slug}", &s);
                let path = place(
                    ws,
                    conv_f.path.as_deref(),
                    &["01-frameworks/{n}-{slug}.md", "frameworks/{slug}.md"],
                    "framework",
                    &fill_path,
                    &taken,
                );
                let heading = format!("{} operating model", title(&governs));
                let mut fm: Vec<(&str, Val)> = vec![
                    ("title", Val::Text(heading.clone())),
                    ("governs", Val::List(vec![governs.clone()])),
                    ("tags", Val::List(g.words.clone())),
                ];
                // The model's framework node carries its type and number (model v1).
                if ws.migrated || conv_f.keys.iter().any(|k| k == "number") {
                    fm.insert(0, ("type", Val::Text("framework".into())));
                    fm.insert(1, ("number", Val::Raw(n.to_string())));
                }
                fm.extend(dates(conv_f, date));
                fm.extend(identity(
                    ws,
                    conv_f,
                    role,
                    path.as_deref().unwrap_or_default(),
                ));
                fill.nearby = near(ws, &g.words, &skip);
                if let Some(path) = path {
                    taken.insert(path.clone());
                    fill.draft = Some(render(
                        conv_f,
                        DraftSpec {
                            kind: "framework",
                            path: path.clone(),
                            name: s.clone(),
                            heading: heading.clone(),
                            fm,
                            level: g.level.clone(),
                            needs,
                            nearby: &fill.nearby,
                            spokes_prompt: None,
                            hub_link: None,
                        },
                        role,
                    ));
                    planned.push(Planned::Doc(Doc {
                        path,
                        kind: "framework".into(),
                        words: g
                            .words
                            .iter()
                            .map(|w| norm(w))
                            .chain([norm(&heading)])
                            .collect(),
                        domains: vec![norm(&domain)],
                        governs: vec![norm(&governs)],
                        fresh: date.to_owned(),
                    }));
                }
                fill.research = Some(research("framework", None, &g.level.0, needs));
            }
            "knowledge" | "reference" => {
                let kind = g.node;
                // Knowledge on the words, outside the domain the selector asks for: tag it.
                let tagged = g.domain.as_ref().and_then(|want| {
                    ws.docs
                        .iter()
                        .filter(|d| d.kind == kind && enough(score(&d.words, &g.words), &g.words))
                        .filter(|d| !d.domains.iter().any(|x| x == &norm(want)))
                        .max_by(|a, b| {
                            score(&a.words, &g.words)
                                .cmp(&score(&b.words, &g.words))
                                .then(b.path.cmp(&a.path))
                        })
                        .map(|d| (d.path.clone(), want.clone()))
                });
                if let Some((path, want)) = tagged {
                    fill.action = "wire".into();
                    fill.wires.push(Wire {
                        path: path.clone(),
                        field: "tags".into(),
                        add: vec![want.clone()],
                        why: format!("it's on these words but not tagged {want}"),
                    });
                    skip.insert(path);
                    fill.nearby = near(ws, &g.words, &skip);
                } else {
                    fill.action = "source".into();
                    let conv_k = &conv[kind];
                    let s = slug(&g.words.join(" "));
                    let s = clip(&s, 48);
                    let dom = slug(g.domain.as_deref().unwrap_or(&g.home));
                    let fill_path = |pat: &str| pat.replace("{slug}", &s).replace("{domain}", &dom);
                    let fallbacks: &[&str] = if kind == "knowledge" {
                        &[
                            "08-knowledge/{domain}/{slug}.md",
                            "knowledge/{domain}/{slug}.md",
                            "knowledge/{slug}.md",
                        ]
                    } else {
                        &[
                            "02-shared-references/{slug}.md",
                            "references/{slug}.md",
                            "docs/{slug}.md",
                        ]
                    };
                    let path = place(
                        ws,
                        conv_k.path.as_deref(),
                        fallbacks,
                        kind,
                        &fill_path,
                        &taken,
                    );
                    let heading = title(&g.words.join(" "));
                    let mut tags = g.words.clone();
                    if let Some(d) = &g.domain {
                        tags.insert(0, d.clone());
                    }
                    let mut fm: Vec<(&str, Val)> = vec![
                        ("title", Val::Text(heading.clone())),
                        ("tags", Val::List(sorted(&tags))),
                        ("triggers", Val::List(g.words.clone())),
                        ("status", Val::Text("draft".into())),
                        ("confidence", Val::Text("low".into())),
                    ];
                    if let Some(d) = &g.domain {
                        fm.push(("domain", Val::Text(d.clone())));
                    }
                    fm.extend(dates(conv_k, date));
                    fm.extend(identity(
                        ws,
                        conv_k,
                        role,
                        path.as_deref().unwrap_or_default(),
                    ));
                    fill.nearby = near(ws, &g.words, &skip);
                    if conv_k.keys.iter().any(|k| k == "related_skills") {
                        fm.push(("related_skills", Val::List(skill_names(&fill.nearby))));
                    }
                    if let Some(path) = path {
                        taken.insert(path.clone());
                        fill.draft = Some(render(
                            conv_k,
                            DraftSpec {
                                kind,
                                path: path.clone(),
                                name: s.clone(),
                                heading: heading.clone(),
                                fm,
                                level: g.level.clone(),
                                needs,
                                nearby: &fill.nearby,
                                spokes_prompt: None,
                                hub_link: None,
                            },
                            role,
                        ));
                        let mut domains: Vec<String> =
                            sorted(&tags).iter().map(|t| norm(t)).collect();
                        domains.push(norm(&dom));
                        planned.push(Planned::Doc(Doc {
                            path,
                            kind: kind.into(),
                            words: g
                                .words
                                .iter()
                                .map(|w| norm(w))
                                .chain([norm(&heading), norm(&s)])
                                .collect(),
                            domains,
                            governs: Vec::new(),
                            fresh: date.to_owned(),
                        }));
                    } else {
                        fill.note = Some(format!("no folder in this layout holds {kind}"));
                    }
                    fill.research = Some(research(kind, None, &g.level.0, needs));
                }
            }
            _ => {}
        }
        // Accepted wires change the copy the prediction runs on.
        for w in &fill.wires {
            apply(&mut overlay, w);
        }
        requirements.push(Requirement {
            id: format!("r{}", i + 1),
            node: g.node.to_owned(),
            area: g.area.clone(),
            domain: g.domain.clone(),
            words: g.words.clone(),
            weight: g.weight.clone(),
            level: g.level.0.clone(),
            needed_by: needs.clone(),
            fill,
        });
    }
    for p in planned {
        match p {
            Planned::Skill(s) => overlay.skills.push(s),
            Planned::Doc(d) => overlay.docs.push(d),
        }
    }
    overlay.skills.sort_by(|a, b| a.name.cmp(&b.name));
    overlay.docs.sort_by(|a, b| a.path.cmp(&b.path));

    let harnesses = picked
        .iter()
        .map(|(h, weight, how)| {
            let before = resolve(h, ws);
            let after = resolve(h, &overlay);
            HarnessSupply {
                id: h.id.clone(),
                weight: weight.clone(),
                level: role.level_for(&h.scope.domain, &h.scope.area).0,
                picked: how.clone(),
                hub: before.hub.clone().or(after.hub.clone()),
                before: Count {
                    resolved: before.resolved,
                    gaps: before.gaps,
                },
                after: Count {
                    resolved: after.resolved,
                    gaps: after.gaps,
                },
            }
        })
        .collect();
    SupplyPlan {
        role: RoleRef {
            id: role.id.clone(),
            version: role.version,
            hash: role.hash(),
        },
        layout: ws.layout.name.clone(),
        harnesses,
        uncovered,
        requirements,
        conventions: conv,
    }
}

/// The skill names among nearby nodes (a skill's name is its folder).
fn skill_names(nearby: &[Near]) -> Vec<String> {
    nearby
        .iter()
        .filter(|n| n.path.ends_with("/SKILL.md"))
        .filter_map(|n| Path::new(&n.path).parent()?.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .collect()
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// A spoke's name: the prefix its hub's spokes share, else the area's.
fn spoke_name(ws: &Workspace, hub: &str, area: &str, topic: &[String]) -> String {
    let siblings: Vec<&str> = ws
        .skills
        .iter()
        .filter(|s| s.hub.as_deref() == Some(hub) && s.name != hub)
        .map(|s| s.name.as_str())
        .collect();
    let prefix = mode(
        siblings
            .iter()
            .filter_map(|n| n.split_once('-').map(|(p, _)| p)),
        siblings.len(),
        0.5,
    )
    .map(|p| format!("{p}-"))
    // No spokes yet: the hub's own prefix (`ds-advisor` → `ds-`), unless it's the generic one
    // every hub here shares (`lead-`), then the area's.
    .or_else(|| {
        let own = hub.split_once('-').map(|(p, _)| format!("{p}-"))?;
        let hubs: Vec<&str> = ws
            .skills
            .iter()
            .filter(|s| ws.is_hub(s))
            .map(|s| s.name.as_str())
            .collect();
        let shared = hubs.iter().filter(|n| n.starts_with(&own)).count();
        (shared * 4 < hubs.len().max(1)).then_some(own)
    })
    .unwrap_or_else(|| format!("{}-", slug(area)));
    format!(
        "{prefix}{}",
        slug(topic.first().map(String::as_str).unwrap_or("topic"))
    )
}

/// The role's level, where the workspace records levels on skills.
fn level_fields<'a>(conv: &Convention, level: &(String, Option<String>)) -> Vec<(&'a str, Val)> {
    let mut out = Vec::new();
    if conv.keys.iter().any(|k| k == "level") || conv.nested {
        out.push(("level", Val::Text(level.0.clone())));
        if let Some(s) = &level.1 {
            out.push(("seniority", Val::Text(s.clone())));
        }
    }
    out
}

/// A permanent ID, where the workspace's nodes carry them (model v1, or siblings that do): the
/// same path and role give the same ID, in the model's alphabet.
fn identity<'a>(ws: &Workspace, conv: &Convention, role: &Role, path: &str) -> Vec<(&'a str, Val)> {
    if ws.migrated || conv.keys.iter().any(|k| k == "id") {
        vec![("id", Val::Text(sy_plan::create::node_id(&role.id, path)))]
    } else {
        Vec::new()
    }
}

/// `created` and `updated`, where the workspace's siblings carry them.
fn dates<'a>(conv: &Convention, date: &str) -> Vec<(&'a str, Val)> {
    ["created", "updated"]
        .into_iter()
        .filter(|k| conv.keys.iter().any(|x| x == k))
        .map(|k| (k, Val::Text(date.to_owned())))
        .collect()
}

fn apply(ws: &mut Workspace, w: &Wire) {
    if let Some(s) = ws.skills.iter_mut().find(|s| s.path == w.path) {
        match w.field.as_str() {
            "area" => s.area = w.add.first().cloned(),
            "hub" => s.hub = w.add.first().cloned(),
            "prerequisites" => s.prerequisites.extend(w.add.iter().cloned()),
            "triggers" => s.words.extend(w.add.iter().map(|t| norm(t))),
            _ => {}
        }
    }
    if let Some(d) = ws.docs.iter_mut().find(|d| d.path == w.path) {
        match w.field.as_str() {
            "tags" => {
                d.domains.extend(w.add.iter().map(|t| norm(t)));
                d.words.extend(w.add.iter().map(|t| norm(t)));
            }
            "governs" => d.governs.extend(w.add.iter().map(|t| norm(t))),
            "triggers" => d.words.extend(w.add.iter().map(|t| norm(t))),
            _ => {}
        }
    }
}

fn plural(kind: &str) -> &'static str {
    match kind {
        "hub" => "hubs",
        "foundation" => "foundations",
        "spoke" => "spokes",
        "framework" => "frameworks",
        "knowledge" => "knowledge notes",
        _ => "references",
    }
}

// ---------------------------------------------------------------------------------------------
// Drafting on a topic (Stage L item L1.7)

/// What a gathering from local knowledge drafts: a knowledge note, or a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TopicKind {
    Note,
    Skill,
}

/// Words too common to say what a topic is about.
const FILLER: [&str; 24] = [
    "a", "an", "the", "of", "for", "about", "and", "or", "to", "in", "on", "my", "our", "i", "we",
    "how", "what", "with", "do", "does", "is", "are", "know", "already",
];

/// A topic's words, in order, lowercased, without filler, at most six.
pub fn topic_words(topic: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in topic
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| !w.is_empty() && !FILLER.contains(&w.as_str()))
    {
        if !out.contains(&w) && out.len() < 6 {
            out.push(w);
        }
    }
    out
}

/// A draft on a topic from what the workspace already knows (Stage L item L1.7, plan 18 §3.1):
/// the compiler's draft step with no role or harness behind it. A note is a knowledge note; a
/// skill is a spoke with no hub picked yet. It follows this workspace's conventions (D127) and
/// goes where they put new ones; `domain` fills a knowledge path's `{domain}`. Like every draft
/// it carries the outline marker until it is written. None when the topic has no words or the
/// layout types nowhere for the kind.
pub fn topic_draft(
    ws: &Workspace,
    kind: TopicKind,
    topic: &str,
    domain: &str,
    date: &str,
) -> Option<Draft> {
    let words = topic_words(topic);
    if words.is_empty() {
        return None;
    }
    let conv = conventions(ws);
    let level = ("advanced".to_owned(), None);
    let s = clip(&slug(&words.join(" ")), 48);
    let nearby = near(ws, &words, &BTreeSet::new());
    let id = |conv: &Convention, path: &str| -> Vec<(&'static str, Val)> {
        if ws.migrated || conv.keys.iter().any(|k| k == "id") {
            vec![("id", Val::Text(sy_plan::create::node_id("gather", path)))]
        } else {
            Vec::new()
        }
    };
    let by = "a gathering from this workspace's own knowledge";
    match kind {
        TopicKind::Note => {
            let c = &conv["knowledge"];
            let dom = slug(domain);
            let dom = if dom.is_empty() {
                "general".to_owned()
            } else {
                dom
            };
            let fill = |pat: &str| pat.replace("{slug}", &s).replace("{domain}", &dom);
            let path = place(
                ws,
                c.path.as_deref(),
                &[
                    "08-knowledge/{domain}/{slug}.md",
                    "knowledge/{domain}/{slug}.md",
                    "knowledge/{slug}.md",
                ],
                "knowledge",
                &fill,
                &BTreeSet::new(),
            )?;
            let heading = title(&words.join(" "));
            let mut tags = words.clone();
            tags.insert(0, dom.clone());
            let mut fm: Vec<(&str, Val)> = vec![
                ("title", Val::Text(heading.clone())),
                ("tags", Val::List(sorted(&tags))),
                ("triggers", Val::List(words.clone())),
                ("status", Val::Text("draft".into())),
                ("domain", Val::Text(dom.clone())),
            ];
            fm.extend(dates(c, date));
            fm.extend(id(c, &path));
            if c.keys.iter().any(|k| k == "related_skills") {
                fm.push(("related_skills", Val::List(skill_names(&nearby))));
            }
            Some(render_for(
                c,
                DraftSpec {
                    kind: "knowledge",
                    path,
                    name: s.clone(),
                    heading,
                    fm,
                    level,
                    needs: &[],
                    nearby: &nearby,
                    spokes_prompt: None,
                    hub_link: None,
                },
                by,
            ))
        }
        TopicKind::Skill => {
            let c = &conv["spoke"];
            let name = format!("{}{s}", c.prefix.clone().unwrap_or_default());
            let fill = |pat: &str| pat.replace("{name}", &name);
            let path = place(
                ws,
                c.path.as_deref(),
                &[
                    "03-skills/{name}/SKILL.md",
                    ".claude/skills/{name}/SKILL.md",
                    "skills/{name}/SKILL.md",
                ],
                "skill",
                &fill,
                &BTreeSet::new(),
            )?;
            // A skill's name is its folder: a taken name got a number.
            let name = Path::new(&path)
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or(name);
            let desc = format!(
                "What this workspace already knows about {}, as steps to follow. Use for {}.",
                words.join(" "),
                joined(&words)
            );
            let mut fm: Vec<(&str, Val)> = vec![
                ("name", Val::Text(name.clone())),
                ("description", Val::Text(desc)),
                ("aliases", Val::List(vec![name.clone()])),
                ("tier", Val::Text("spoke".into())),
                ("triggers", Val::List(words.clone())),
            ];
            fm.extend(level_fields(c, &level));
            fm.extend(dates(c, date));
            fm.extend(id(c, &path));
            Some(render_for(
                c,
                DraftSpec {
                    kind: "spoke",
                    path,
                    name: name.clone(),
                    heading: title(&name),
                    fm,
                    level,
                    needs: &[],
                    nearby: &nearby,
                    spokes_prompt: None,
                    hub_link: None,
                },
                by,
            ))
        }
    }
}

/// A file's text with one wire applied: the values added to its frontmatter field, in the form
/// the field already has (a flow list, a comma string, a block list or a scalar), at the top or
/// under `metadata`. A field it lacks is added where the file keeps its fields, as a flow list
/// (or comma text under `metadata`). Text with no frontmatter gets one. Values already there are
/// left alone, so applying a wire twice changes nothing.
pub fn wire_text(text: &str, w: &Wire) -> String {
    let (fm, body) = match text.strip_prefix("---\n").and_then(|r| {
        r.find("\n---\n")
            .map(|i| (&r[..i + 1], &r[i + "\n---\n".len()..]))
    }) {
        Some(parts) => parts,
        None => ("", text),
    };
    let mut lines: Vec<String> = fm.lines().map(str::to_owned).collect();
    let nested = lines.iter().any(|l| l == "metadata:")
        && !lines
            .iter()
            .any(|l| l.starts_with(&format!("{}:", w.field)));
    let key = if nested {
        format!("  {}:", w.field)
    } else {
        format!("{}:", w.field)
    };
    let indent = if nested { "  " } else { "" };
    let merge = |have: Vec<String>| -> Vec<String> {
        let mut out = have;
        for a in &w.add {
            if !out.iter().any(|x| x == a) {
                out.push(a.clone());
            }
        }
        out
    };
    let split = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|x| x.trim().trim_matches(['"', '\'']).to_owned())
            .filter(|x| !x.is_empty())
            .collect()
    };
    if let Some(i) = lines.iter().position(|l| l.starts_with(&key)) {
        let value = lines[i][key.len()..].trim().to_owned();
        if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            let items = merge(split(inner));
            lines[i] = format!("{key} [{}]", items.join(", "));
        } else if value.is_empty() {
            // A block list: the item lines after the key.
            let mut j = i + 1;
            let mut have = Vec::new();
            while j < lines.len() && lines[j].trim_start().starts_with("- ") {
                have.push(
                    lines[j].trim_start()[2..]
                        .trim()
                        .trim_matches(['"', '\''])
                        .to_owned(),
                );
                j += 1;
            }
            let items = merge(have.clone());
            let new: Vec<String> = items[have.len()..]
                .iter()
                .map(|a| format!("{indent}  - {a}"))
                .collect();
            lines.splice(j..j, new);
        } else if value.starts_with('"') || value.contains(',') || nested {
            let items = merge(split(value.trim_matches('"')));
            lines[i] = format!("{key} \"{}\"", items.join(", "));
        } else {
            // A scalar field takes the first value.
            lines[i] = format!("{key} {}", w.add.first().cloned().unwrap_or_default());
        }
    } else if nested {
        let at = lines
            .iter()
            .position(|l| l == "metadata:")
            .map(|m| {
                let mut e = m + 1;
                while e < lines.len() && lines[e].starts_with("  ") {
                    e += 1;
                }
                e
            })
            .unwrap_or(lines.len());
        lines.insert(at, format!("{key} \"{}\"", w.add.join(", ")));
    } else if matches!(w.field.as_str(), "area" | "hub") {
        lines.push(format!(
            "{key} {}",
            w.add.first().cloned().unwrap_or_default()
        ));
    } else {
        lines.push(format!("{key} [{}]", w.add.join(", ")));
    }
    format!("---\n{}\n---\n{body}", lines.join("\n"))
}
