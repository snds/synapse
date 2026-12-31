//! Create (Stage 3 item 9, D101, D105): a new workspace from a profile, as a workspace plan the
//! writer puts into a new folder.
//!
//! - **The spec** is a person and what they asked for: name and handle, profile fields in `wsx`'s
//!   dotted form, skills (each at its domain's level), projects and notes. It's the shape of
//!   `corpus/t2/profiles.json`, so `wsx` and `sy create` make workspaces from the same inputs.
//! - **The workspace** is this workspace's numbered layout with generic templates
//!   (`templates/create/`): the contract (`AGENTS.md`), a pointer for each agent app, the skill
//!   rule, conventions, preferences, context, memory and decision homes, a baton per project, the
//!   knowledge index, and the pattern skills every workspace gets (session start and end,
//!   close-out, plan-ahead). Nothing personal from anyone else; the profile fills `{{…}}`.
//! - **Skills** without an agent are skeletons written at the person's level in that domain
//!   (`wsx`'s altitudes: a hobbyist's skill teaches, an expert's captures judgment), with writing
//!   prompts for an agent or the person to fill (item 10 writes them with an agent).
//! - **The learned defaults** are built in: every skill has triggers, descriptions within the
//!   Agent Skills spec, spokes name their hub, no cross-domain prerequisites, batons hold no
//!   grants, example links in fenced code, the personal file walled off in `.gitignore`.
//! - **The registry** (`03-skills/skills.registry.json`) is this workspace's shape, so the
//!   engine's router (load chains, hub first) answers for it.
//! - **Starter defaults** (L6.5): a spec's `defaults` names the starter defaults to place
//!   (`templates/defaults/`, [`crate::defaults`]), such as a starter persona's. The starter
//!   contract replaces `AGENTS.md`; skills join the registry; every placed file is stamped with
//!   its origin and its template is recorded as its source.
//! - **Catalog copies and the seed record** (L6.8): a spec's `adopted` lists catalog items to copy
//!   in, each with its `sources.lock` entry, and Create writes the lock. `workspace.json`'s `seed`
//!   records every file Create placed from a default or the catalog, with its origin, so
//!   `seed.provenance` can check them (docs/model/seed-provenance.md). Create always places and
//!   stamps the five pattern skills as Synapse defaults.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Content, Origin, Plan, PlanFile, Source, Workspace};

const AGENTS: &str = include_str!("../../../templates/create/AGENTS.md");
const ADAPTER: &str = include_str!("../../../templates/create/adapter.md");
const SKILL_AUTHORING: &str = include_str!("../../../templates/create/skill-authoring.md");
const CONVENTIONS: &str = include_str!("../../../templates/create/conventions.md");
const BATON: &str = include_str!("../../../templates/create/baton.md");
/// The pattern skills every workspace gets.
pub const PATTERN_SKILLS: [(&str, &str); 5] = [
    (
        "session-start",
        include_str!("../../../templates/create/skills/session-start.md"),
    ),
    (
        "session-end",
        include_str!("../../../templates/create/skills/session-end.md"),
    ),
    (
        "close-out",
        include_str!("../../../templates/create/skills/close-out.md"),
    ),
    (
        "plan-ahead",
        include_str!("../../../templates/create/skills/plan-ahead.md"),
    ),
    (
        "self-improve",
        include_str!("../../../templates/create/skills/self-improve.md"),
    ),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillSpec {
    pub name: String,
    /// `hub` or `spoke`.
    pub kind: String,
    #[serde(default)]
    pub hub: Option<String>,
    /// `hobbyist`, `intermediate`, `advanced` or `expert`, in this skill's domain.
    pub level: String,
    #[serde(default)]
    pub seniority: Option<String>,
    pub desc: String,
    /// Comma-separated.
    pub triggers: String,
    /// The heading, when the name's title case is wrong (F3). The name's, with known acronyms
    /// in capitals, otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteSpec {
    /// Under `08-knowledge/`.
    pub path: String,
    pub title: String,
    pub triggers: String,
    pub body: String,
}

/// A catalog item copied (or linked) into the new workspace (L6.8). The persona pick and the
/// write (L6.6, L6.7) fill these from a bundle's items: `sy_source::catalog::bundle`, with
/// `Provenance::lock_entry` making the entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adopted {
    /// Where the copy goes: a folder, or one file. None for a linked item, which is read in place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// The copy's files, by path under `place` (empty for a one-file item placed at `place`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<AdoptedFile>,
    /// Its `sources.lock` entry: source, commit, hash and licence. A copy's `path` is `place`.
    pub entry: sy_model::sources::LockEntry,
    /// Where its source is (`owner/repo` or a git URL), so the new workspace's `sources.lock` can
    /// name the source too: connected, and muted as every new source starts (LS3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdoptedFile {
    pub path: String,
    pub text: String,
}

impl Adopted {
    /// Each file's place in the workspace, with its text.
    fn placed(&self) -> Vec<(String, &str)> {
        let Some(place) = self.place.as_deref() else {
            return Vec::new();
        };
        self.files
            .iter()
            .map(|f| {
                let p = if f.path.is_empty() {
                    place.to_owned()
                } else {
                    format!("{}/{}", place.trim_end_matches('/'), f.path)
                };
                (p, f.text.as_str())
            })
            .collect()
    }

    /// Why Create refuses it, if it does: a copy needs a place, files, a commit and a licence that
    /// allows use; a link has none of the first two.
    fn refused(&self) -> Option<String> {
        use sy_model::sources::Mode;
        let e = &self.entry;
        let name = format!("{}/{}", e.item.source, e.item.path);
        if !sy_model::licence::allows_use(&e.licence) {
            return Some(format!(
                "{name}: its licence {} doesn't allow use",
                e.licence
            ));
        }
        match e.mode {
            Mode::Copy => {
                if self.place.is_none() || self.files.is_empty() || e.path != self.place {
                    return Some(format!(
                        "{name}: a copy needs a place, its files, and a lock entry whose path is that place"
                    ));
                }
                if e.commit.is_none() {
                    return Some(format!("{name}: a copy needs the commit it came from"));
                }
            }
            Mode::Link => {
                if self.place.is_some() || !self.files.is_empty() {
                    return Some(format!("{name}: a linked item has no place and no files"));
                }
            }
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    pub id: String,
    pub name: String,
    pub handle: String,
    /// Profile fields in `wsx`'s dotted form (`contexts.work.role`), lists inline (`[a, b]`).
    #[serde(default)]
    pub set: BTreeMap<String, String>,
    #[serde(default)]
    pub skills: Vec<SkillSpec>,
    #[serde(default)]
    pub projects: Vec<String>,
    /// Optional details per project, by name (F9): where its code lives, the conduct (context
    /// profile) that governs it, the persona that owns it, its status. They land in the project's
    /// `README.md` frontmatter, which the project schema reads.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub project_details: BTreeMap<String, ProjectDetails>,
    #[serde(default)]
    pub knowledge: Vec<NoteSpec>,
    /// Starter defaults to place, by id (`templates/defaults/defaults.json`): a starter persona's
    /// base and own defaults, for example. Empty for a plain Create.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defaults: Vec<String>,
    /// Catalog items to copy in or link, each with its `sources.lock` entry (L6.8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adopted: Vec<Adopted>,
}

/// A project's details in a spec (F9). Every field is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectDetails {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// `active` unless given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// A path or URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// The context profile, for example `centric-engineering` or `personal-solo`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conduct: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
}

/// A project's `README.md`: frontmatter the project schema accepts (`type`, `title`, `status`,
/// and whatever details the spec gives), then its goal. F1: without them a project folder named
/// like `07-projects/01-name/` is typed `project` and fails its own schema.
pub fn project_readme(name: &str, d: &ProjectDetails) -> String {
    // A numbered folder (`01-ledger-migration`) keeps its number out of the title.
    let bare = name
        .split_once('-')
        .filter(|(n, rest)| !rest.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        .map_or(name, |(_, rest)| rest);
    let title = d.title.clone().unwrap_or_else(|| self::title(bare));
    let mut fm = format!(
        "---\ntype: project\ntitle: {}\nstatus: {}\n",
        quoted(&title),
        quoted(d.status.as_deref().unwrap_or("active"))
    );
    for (k, v) in [
        ("repo", &d.repo),
        ("conduct", &d.conduct),
        ("persona", &d.persona),
    ] {
        if let Some(v) = v.as_deref().filter(|v| !v.trim().is_empty()) {
            fm.push_str(&format!("{k}: {}\n", quoted(v)));
        }
    }
    fm.push_str("---\n\n");
    let goal = d
        .goal
        .clone()
        .unwrap_or_else(|| "_The goal, in a sentence or two: to be written._".to_owned());
    format!("{fm}# {title}\n\n{goal}\n")
}

/// Top-level names a created workspace has, or may grow into, from the reference layout. The
/// reference's own machinery (its bootstrap folder, doctor, beacon, and adapters for apps Create
/// doesn't write) stays out of a new workspace's `workspace.json` (F7).
const CREATE_TOPS: &[&str] = &[
    "**",
    ".agents",
    ".claude",
    ".cursor",
    ".cursorignore",
    ".gemini",
    ".gitattributes",
    ".github",
    ".gitignore",
    ".obsidian",
    ".windsurf",
    "01-frameworks",
    "02-shared-references",
    "03-skills",
    "04-preferences",
    "06-context",
    "07-projects",
    "08-knowledge",
    "09-tools",
    "AGENTS.md",
    "CLAUDE.md",
    "CONVENTIONS.md",
    "GEMINI.md",
    "README.md",
    "_*.md",
    "_archive",
    "copilot",
    "llms.txt",
];

/// The layout a created workspace carries: the reference layout's rules for the folders above,
/// with harness and role files typed (F5). Synapse reads a workspace's harnesses from
/// `harnesses/`; a numbered folder works too. They're data files with a subtype until the model
/// has its own node types for them.
pub fn create_layout(reference: &Value) -> Value {
    let mut rules: Vec<Value> = vec![
        json!({"match": "harnesses/**/*.json", "type": "data", "subtype": "harness"}),
        json!({"match": "[0-9][0-9]-harnesses/**/*.json", "type": "data", "subtype": "harness"}),
        json!({"match": "roles/**/*.json", "type": "data", "subtype": "role"}),
        json!({"match": "[0-9][0-9]-roles/**/*.json", "type": "data", "subtype": "role"}),
        json!({"match": "harnesses/**/*.md", "type": "reference", "subtype": "harness"}),
        json!({"match": "[0-9][0-9]-harnesses/**/*.md", "type": "reference", "subtype": "harness"}),
        json!({"match": "roles/**/*.md", "type": "reference", "subtype": "role"}),
        json!({"match": "[0-9][0-9]-roles/**/*.md", "type": "reference", "subtype": "role"}),
    ];
    let keep = |r: &Value| {
        let m = r["match"].as_str().unwrap_or("");
        let top = m.split('/').next().unwrap_or("");
        CREATE_TOPS.contains(&top) && !rules.iter().any(|x| x["match"] == r["match"])
    };
    let kept: Vec<Value> = reference["layout"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| keep(r))
        .cloned()
        .collect();
    rules.extend(kept);
    json!({"layout": rules, "exclude": reference["exclude"]})
}

/// One spec, or every spec in a `{"profiles": […]}` file such as T2's.
pub fn specs(text: &str) -> Result<Vec<Spec>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    match v.get("profiles") {
        Some(p) => serde_json::from_value(p.clone()).map_err(|e| e.to_string()),
        None => serde_json::from_value(v)
            .map(|s| vec![s])
            .map_err(|e| e.to_string()),
    }
}

fn render(template: &str, vars: &[(&str, String)]) -> String {
    let mut out = template.to_owned();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    out
}

fn get<'a>(spec: &'a Spec, key: &str) -> Option<&'a str> {
    spec.set
        .get(key)
        .map(String::as_str)
        .filter(|v| !v.trim().is_empty())
}

/// An inline list's items: `[a, b]` as `a`, `b`.
fn items(v: &str) -> Vec<String> {
    v.trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|x| x.trim().trim_matches(['"', '\'']).to_owned())
        .filter(|x| !x.is_empty())
        .collect()
}

/// The profile as `wsx` writes `profile.yaml` (its YAML subset: nested maps, inline lists).
pub fn profile_yaml(spec: &Spec) -> String {
    #[derive(Default)]
    struct Node {
        value: Option<String>,
        kids: BTreeMap<String, Node>,
    }
    let mut root = Node::default();
    let mut put = |path: &str, value: String| {
        let mut at = &mut root;
        for part in path.split('.') {
            at = at.kids.entry(part.to_owned()).or_default();
        }
        at.value = Some(value);
    };
    put("schema_version", "\"0.2\"".to_owned());
    put("identity.name", spec.name.clone());
    put("identity.handle", spec.handle.clone());
    for (k, v) in &spec.set {
        put(k, v.clone());
    }
    fn dump(n: &Node, indent: usize, out: &mut String) {
        for (k, kid) in &n.kids {
            match &kid.value {
                Some(v) if kid.kids.is_empty() => {
                    out.push_str(&format!("{}{k}: {v}\n", " ".repeat(indent)))
                }
                _ => {
                    out.push_str(&format!("{}{k}:\n", " ".repeat(indent)));
                    dump(kid, indent + 2, out);
                }
            }
        }
    }
    let mut out = String::new();
    dump(&root, 0, &mut out);
    out
}

/// The writing frame for a skill at a level: `wsx`'s altitudes.
pub fn altitude(
    level: &str,
    seniority: Option<&str>,
) -> (String, &'static str, Vec<(&'static str, &'static str)>) {
    let sen = seniority
        .map(|s| format!(", {s}-level"))
        .unwrap_or_default();
    let (note, how, mut extras): (String, &str, Vec<(&str, &str)>) = match level {
        "hobbyist" => (
            format!(
                "Written for a **hobbyist**{sen}: someone learning this for love of it. Teach: define the terms, explain why, take it a step at a time."
            ),
            "the basics done right: the key terms, the reasons, and a safe way to do it, with the usual beginner mistakes named",
            vec![(
                "Foundations to learn",
                "the few ideas worth learning first, each with why it matters and where to go deeper",
            )],
        ),
        "advanced" => (
            format!("Written for an **advanced**{sen} practitioner: fluent, sharpening the edges."),
            "the techniques that aren't obvious: the trade-offs, the corner cases and the quality bar",
            vec![(
                "Trade-offs and when to break the rules",
                "the calls where the textbook answer is wrong, and how they decide",
            )],
        ),
        "expert" => (
            format!(
                "Written for an **expert**{sen} with deep fluency and opinions of their own. Don't explain the basics: capture their judgment, the hard calls and where even good practitioners slip."
            ),
            "their own judgment and method: the calls only experience settles, briefly",
            vec![(
                "Judgment calls and edge cases",
                "the hard decisions only experience settles: what they weigh, and how",
            )],
        ),
        _ => (
            format!(
                "Written for an **intermediate**{sen} practitioner: the basics are known; this is about doing it well."
            ),
            "the procedure and the judgment that separate competent from good",
            Vec::new(),
        ),
    };
    if level == "expert" && seniority.is_some() {
        extras.push((
            "Setting the bar",
            "how they review others' work and raise the standard in this domain",
        ));
    }
    (note, how, extras)
}

/// Words a slug writes in lower case that read as capitals in a title (F3): "pm-gap-analysis"
/// is "PM Gap Analysis", not "Pm Gap Analysis".
const ACRONYMS: &[&str] = &[
    "ai", "api", "apis", "aws", "ci", "cd", "cli", "cms", "crm", "css", "csv", "db", "dx", "erp",
    "faq", "gcp", "gdpr", "hr", "html", "http", "ios", "it", "json", "kpi", "llm", "ml", "mcp",
    "okr", "os", "pdf", "plm", "pm", "pr", "qa", "rfc", "sdk", "seo", "sla", "sql", "sre", "ui",
    "ux", "url", "vp",
];

pub(crate) fn title(name: &str) -> String {
    name.split('-')
        .map(|w| {
            if ACRONYMS.contains(&w) {
                return w.to_uppercase();
            }
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Quoted for YAML, on one line.
pub(crate) fn quoted(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("\"{}\"", one.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A skill's file: frontmatter, then a skeleton at its level for an agent or the person to fill.
pub fn skill_file(s: &SkillSpec) -> String {
    let mut triggers: Vec<String> = s
        .triggers
        .split(',')
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    if triggers.is_empty() {
        triggers.push(s.name.replace('-', " "));
    }
    // What it does and when to use it: the when, from its triggers, where the description lacks one.
    let mut desc: String = s.desc.split_whitespace().collect::<Vec<_>>().join(" ");
    if !desc.to_lowercase().contains("use ") {
        let when = match triggers.as_slice() {
            [one] => one.clone(),
            [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
            [] => String::new(),
        };
        desc = format!(
            "{} Use for {when}.",
            desc.trim_end_matches('.').to_owned() + "."
        );
    }
    if desc.chars().count() > 1024 {
        desc = desc.chars().take(1023).collect::<String>() + "…";
    }
    let hub = s.hub.clone().filter(|h| !h.is_empty() && *h != s.name);
    let tier = if hub.is_some() { "spoke" } else { "hub" };
    // The Agent Skills spec: name and description on top, the rest under metadata as text (D51).
    let mut fm = format!(
        "---\nname: {}\ndescription: {}\nmetadata:\n  tier: {tier}\n",
        s.name,
        quoted(&desc)
    );
    if let Some(h) = &hub {
        fm.push_str(&format!("  hub: {h}\n"));
    }
    fm.push_str(&format!("  level: {}\n", s.level));
    if let Some(sen) = &s.seniority {
        fm.push_str(&format!("  seniority: {sen}\n"));
    }
    fm.push_str(&format!(
        "  triggers: {}\n---\n\n",
        quoted(&triggers.join(", "))
    ));
    let (note, how, extras) = altitude(&s.level, s.seniority.as_deref());
    let mut body = format!(
        "# {}\n\n> **To be written.** Replace each _(…)_ prompt with the real thing; the frontmatter stays the source of the name, description and triggers.\n>\n> **Level:** {note}\n\n",
        s.title.clone().unwrap_or_else(|| title(&s.name))
    );
    if hub.is_none() {
        body.push_str(&format!(
            "## What this covers\n\n{desc}\n\nLoad this skill when the work touches this domain, then the spoke that fits the task.\n\n## Spokes\n\n_(each spoke, with one line on when to use it)_\n\n## Standards for the whole domain\n\n_(the quality bar that holds whichever spoke is in use)_\n\n"
        ));
    } else {
        body.push_str(&format!(
            "## When to use this\n\n{desc}\n\n_(the moments and tasks that should load it, and what it doesn't cover)_\n\n## How to do it well\n\n_(write {how})_\n\n## A worked example\n\n_(one example from start to finish: what came in, the decision, what went out)_\n\n"
        ));
    }
    for (h, p) in extras {
        body.push_str(&format!("## {h}\n\n_({p})_\n\n"));
    }
    body.push_str(
        "## Mistakes to avoid\n\n_(the specific mistakes to stop making)_\n\n## Related\n\n",
    );
    if let Some(h) = &hub {
        body.push_str(&format!("- **Hub:** [{h}](../{h}/SKILL.md)\n"));
    }
    body.push_str("- **All skills:** [the index](../_INDEX.md)\n");
    fm + &body
}

/// Name, triggers, tier, hub and description from a skill file this module wrote (or a pattern).
fn skill_meta(text: &str) -> (String, Vec<String>, String, Option<String>, String) {
    let field = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}: ")))
            .map(str::to_owned)
    };
    let meta = |k: &str| field(&format!("  {k}")).map(|v| v.trim_matches('"').to_owned());
    let name = field("name").unwrap_or_default();
    let triggers = meta("triggers")
        .map(|t| {
            t.split(',')
                .map(|x| x.trim().to_owned())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let tier = meta("tier").unwrap_or_else(|| "spoke".to_owned());
    let hub = meta("hub");
    let desc = field("description")
        .unwrap_or_default()
        .trim_matches('"')
        .replace("\\\"", "\"");
    (name, triggers, tier, hub, desc)
}

/// A permanent ID for a path in a profile's workspace: the same every time, in the model's alphabet.
pub fn node_id(seed: &str, path: &str) -> String {
    let h = blake3::hash(format!("{seed}\0{path}").as_bytes());
    let alphabet = sy_model::id::ALPHABET.as_bytes();
    let tail: String = h
        .as_bytes()
        .iter()
        .take(8)
        .map(|b| alphabet[(*b as usize) % alphabet.len()] as char)
        .collect();
    format!("n-{tail}")
}

/// A markdown text with its permanent ID: under a skill's `metadata`, else first in its
/// frontmatter, else in a new frontmatter block. The model owns the rule, so the drift audit
/// (L2.5) can undo it exactly when it compares an adopted copy with its pin.
fn with_id(text: &str, id: &str) -> String {
    sy_model::id::with_id(text, id)
}

fn file(path: &str, text: String, purpose: &str) -> PlanFile {
    PlanFile {
        path: path.to_owned(),
        content: Content::Text { text },
        source: Source {
            kind: "create".to_owned(),
            reference: purpose.to_owned(),
        },
        purpose: Some(purpose.to_owned()),
    }
}

/// The contract: Create's own, or the starter contract when it's chosen, with the workspace's
/// section in it when that's chosen.
fn contract(
    spec: &Spec,
    vars: &[(&str, String)],
    chosen: &[&crate::defaults::StarterDefault],
) -> String {
    let has = |id: &str| chosen.iter().any(|d| d.id == id);
    let section = if has("contract-section") {
        crate::defaults::template("contract-section/section.md")
            .map(|t| render(t, vars))
            .unwrap_or_default()
    } else {
        String::new()
    };
    if !has("starter-contract") {
        let base = render(AGENTS, vars);
        return if section.is_empty() {
            base
        } else {
            format!("{}\n\n{section}", base.trim_end())
        };
    }
    let mut folders: Vec<String> = Vec::new();
    for d in chosen {
        for f in &d.folders {
            let row = format!("| `{}` | {} |", f.path, f.means);
            if !folders
                .iter()
                .any(|r| r.starts_with(&format!("| `{}` |", f.path)))
            {
                folders.push(row);
            }
        }
    }
    let gates: Vec<String> = chosen
        .iter()
        .filter_map(|d| d.before_done.as_ref().map(|b| format!("- {b}")))
        .collect();
    let methods: Vec<String> = chosen
        .iter()
        .filter(|d| d.part == "method")
        .map(|d| format!("`{}`", d.id))
        .collect();
    let mut checks = String::new();
    if !methods.is_empty() {
        checks.push_str(&format!(
            "Work here follows one method: {}. Its skill says how.\n\n",
            methods.join(" and ")
        ));
    }
    if gates.is_empty() {
        checks.push_str("Check the work against what was asked. Say plainly what you checked and what you didn't.");
    } else {
        checks.push_str("Run each check that fits the work, and say what it found:\n\n");
        checks.push_str(&gates.join("\n"));
    }
    let tone = get(spec, "preferences.tone").unwrap_or_default().to_owned();
    let role = get(spec, "contexts.work.role")
        .unwrap_or("not written down yet")
        .to_owned();
    let mut v: Vec<(&str, String)> = vars.to_vec();
    v.extend([
        ("role", role),
        ("tone", tone),
        ("folders", folders.join("\n")),
        ("checks", checks),
        ("workspace_section", section),
    ]);
    let text = crate::defaults::template("starter-contract/AGENTS.md")
        .map(|t| render(t, &v))
        .unwrap_or_default();
    // No blank runs where a part was empty.
    let mut out = String::new();
    for line in text.lines() {
        if line.is_empty() && out.ends_with("\n\n") {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_owned() + "\n"
}

/// The workspace a spec asks for, as a plan.
pub fn build(spec: &Spec, date: &str) -> Result<Plan, String> {
    let first = spec
        .name
        .split_whitespace()
        .next()
        .unwrap_or(&spec.name)
        .to_owned();
    let walled = get(spec, "lifecycle.separation").is_none_or(|s| s == "walled");
    let work = get(spec, "context") == Some("work");
    let personal_interests = get(spec, "contexts.personal.interests")
        .map(items)
        .unwrap_or_default();
    let walls = if work {
        "This is a work workspace: everything in it belongs to the work. Code goes through the employer's own review (a branch and a pull request); never push to a default branch, and nothing here goes to a personal tool or account.".to_owned()
    } else if walled {
        "Work and personal stay apart. `06-context/personal.md` is personal and stays on this computer (it's in `.gitignore`); never copy from it into work files, and never bring work content into personal ones.".to_owned()
    } else {
        "Work and personal share this workspace. Keep anything an employer owns out of personal files, and the reverse.".to_owned()
    };
    // F8: a project workspace (a team's or a repo's) is worded as one, not as a person's notes.
    let project_kind = get(spec, "workspace.kind") == Some("project");
    let whose = if project_kind {
        format!(
            "the {} workspace",
            get(spec, "workspace.name").unwrap_or(&spec.name)
        )
    } else {
        format!("{}'s workspace", spec.name)
    };
    let meaning = if project_kind {
        "When anyone working here says \"the workspace\", it means this folder.".to_owned()
    } else {
        format!(
            "When {first} says \"my workspace\", \"my notes\" or \"my brain\", it means this folder."
        )
    };
    let mut heading = whose.clone();
    if let Some(c) = heading.get(..1) {
        heading = c.to_uppercase() + &heading[1..];
    }
    let vars: Vec<(&str, String)> = vec![
        ("name", spec.name.clone()),
        ("whose", whose.clone()),
        ("meaning", meaning),
        ("first", first.clone()),
        ("date", date.to_owned()),
        ("walls", walls),
    ];
    // The pattern skills are in every workspace, so they're always placed as defaults (L6.8).
    let mut asked = spec.defaults.clone();
    asked.extend(PATTERN_SKILLS.iter().map(|(n, _)| (*n).to_owned()));
    let chosen = crate::defaults::resolve(&asked)?;
    if let Some(why) = spec.adopted.iter().find_map(Adopted::refused) {
        return Err(why);
    }
    let mut files: Vec<PlanFile> = Vec::new();
    let mut add = |path: &str, text: String, purpose: &str| files.push(file(path, text, purpose));

    add("AGENTS.md", contract(spec, &vars, &chosen), "the contract");
    for (path, app) in [
        ("CLAUDE.md", "Claude"),
        ("GEMINI.md", "Gemini"),
        (".github/copilot-instructions.md", "GitHub Copilot"),
        (".windsurf/rules/00-workspace.md", "Windsurf"),
    ] {
        let mut v = vars.clone();
        v.push(("app", app.to_owned()));
        add(path, render(ADAPTER, &v), "an agent app's pointer");
    }
    let mut cursor = vars.clone();
    cursor.push(("app", "Cursor".to_owned()));
    add(
        ".cursor/rules/00-workspace.mdc",
        format!(
            "---\ndescription: The workspace's contract\nalwaysApply: true\n---\n\n{}",
            render(ADAPTER, &cursor)
        ),
        "an agent app's pointer",
    );
    add(
        "llms.txt",
        format!("# {heading}\n\n> The contract is `AGENTS.md`: read it first.\n"),
        "the machine entry",
    );
    let projects_list = if spec.projects.is_empty() {
        "None yet.".to_owned()
    } else {
        spec.projects
            .iter()
            .map(|p| format!("- [{p}](07-projects/{p}/README.md)"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    add(
        "README.md",
        format!(
            "# {heading}\n\nNotes, skills, projects and what's been learned, in plain files any AI agent can work from. Agents start with [AGENTS.md](AGENTS.md).\n\n| Folder | What's there |\n|---|---|\n| `01-frameworks/` | How things are done here |\n| `03-skills/` | Skills, one folder each |\n| `04-preferences/` | How {first} likes to work |\n| `06-context/` | Hot facts, memory, decisions and the session log |\n| `07-projects/` | One folder per project, each with its baton |\n| `08-knowledge/` | What's been learned |\n\n## Projects\n\n{projects_list}\n",
        ),
        "the front page",
    );
    add(
        "01-frameworks/skill-authoring.md",
        SKILL_AUTHORING.to_owned(),
        "the skill rule",
    );
    let tone = get(spec, "preferences.tone").unwrap_or("Plain and direct: the answer first.");
    let banned = get(spec, "preferences.banned")
        .map(items)
        .unwrap_or_default();
    let mut prefs = format!(
        "# How {first} likes to work\n\n## Voice\n\n- {tone}\n- Answer first. One idea per sentence. Ordinary words; explain a term the first time it's used.\n"
    );
    if let Some(a) = get(spec, "preferences.audience") {
        prefs.push_str(&format!("- Written for: {a}.\n"));
    }
    prefs.push_str("\n## Never do these\n\n");
    if banned.is_empty() {
        prefs.push_str("- Pad an answer, or bury it under a preamble.\n");
    }
    for b in &banned {
        prefs.push_str(&format!("- {b}\n"));
    }
    add("04-preferences/user-preferences.md", prefs, "preferences");
    let role = get(spec, "contexts.work.role").unwrap_or("not given");
    let mut facts = format!(
        "# Critical facts\n\n_The few facts that matter every session. Keep it short._\n\n- **Who:** {} ({}).\n- **Role:** {role}.\n- **Workspace:** {}.\n- **Created:** {date}.\n",
        spec.name,
        spec.handle,
        if work {
            "work"
        } else if walled {
            "personal and work, walled apart"
        } else {
            "personal and work, shared"
        }
    );
    if let Some(s) = get(spec, "contexts.work.summary") {
        facts.push_str(&format!("- **Work:** {s}\n"));
    }
    add("06-context/CRITICAL_FACTS.md", facts, "the hot facts");
    add("06-context/profile.yaml", profile_yaml(spec), "the profile");
    add(
        "06-context/conventions.md",
        CONVENTIONS.to_owned(),
        "conventions",
    );
    add(
        "06-context/session-log.md",
        format!(
            "# Session log\n\n_Newest first. Read the top only._\n\n- **{date}** — The workspace was created.\n"
        ),
        "the session log",
    );
    add(
        "06-context/project-context.md",
        format!("# Projects\n\n_Each project's state is its baton._\n\n{projects_list}\n")
            .replace("](07-projects/", "](../07-projects/"),
        "the project list",
    );
    add(
        "06-context/memory/MEMORY.md",
        "# Memory\n\n_One line per fact file in this folder._\n".to_owned(),
        "the memory index",
    );
    // The change ledger (plan 16, D187): empty, so the first change self-improve records has a
    // home, and `sy check` validates every line against the change-effect schema.
    add(
        "06-context/change-ledger.jsonl",
        String::new(),
        "the change ledger",
    );
    add("06-context/decisions/README.md", "# Decisions\n\n_One file per decision: what was decided, why, and what else was considered._\n".to_owned(), "the decisions home");
    if !personal_interests.is_empty() || get(spec, "contexts.personal.private").is_some() {
        let mut p = "# Personal\n\n_Personal context. It stays on this computer._\n\n".to_owned();
        if !personal_interests.is_empty() {
            p.push_str("## Interests\n\n");
            for i in &personal_interests {
                p.push_str(&format!("- {i}\n"));
            }
        }
        add("06-context/personal.md", p, "personal context");
    }
    let mut ignore =
        "# Per-device and private files\n.DS_Store\n.obsidian/workspace*.json\n.obsidian/cache\n"
            .to_owned();
    if walled && !work {
        ignore.push_str(
            "# Personal context stays on this computer (walled)\n06-context/personal.md\n",
        );
    }
    add(".gitignore", ignore, "what git leaves out");

    for p in &spec.projects {
        let mut v = vars.clone();
        v.push(("project", p.clone()));
        add(
            &format!("07-projects/{p}/SESSION-STATE.md"),
            render(BATON, &v),
            "a project's baton",
        );
        add(
            &format!("07-projects/{p}/README.md"),
            project_readme(
                p,
                spec.project_details
                    .get(p)
                    .unwrap_or(&ProjectDetails::default()),
            ),
            "a project's front page",
        );
    }

    // Knowledge, and its index with each entry's triggers.
    let mut index = "# Knowledge\n\n_One line per entry, with its triggers, so an agent can choose without opening everything._\n\n".to_owned();
    for k in &spec.knowledge {
        let triggers: Vec<String> = k
            .triggers
            .split(',')
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .collect();
        add(
            &format!("08-knowledge/{}", k.path),
            format!(
                "---\ntitle: {}\ntriggers: [{}]\n---\n\n# {}\n\n## For future agent\n\n- **TL;DR:** {}\n- **As of:** {date} (dated)\n",
                quoted(&k.title),
                triggers.join(", "),
                k.title,
                k.body
            ),
            "knowledge",
        );
        let stem = k
            .path
            .rsplit('/')
            .next()
            .unwrap_or(&k.path)
            .trim_end_matches(".md");
        index.push_str(&format!(
            "- [[{stem}]] — {}. Triggers: {}\n",
            k.title.trim_end_matches('.'),
            triggers
                .iter()
                .map(|t| format!("`{t}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    add("08-knowledge/_INDEX.md", index, "the knowledge index");

    // Skills: the patterns, then the person's, then the index and the registry.
    let mut skill_texts: Vec<(String, String)> = PATTERN_SKILLS
        .iter()
        .map(|(n, t)| ((*n).to_owned(), (*t).to_owned()))
        .collect();
    // The starter defaults' skills, beside the patterns.
    let mut placed: Vec<(String, String)> = Vec::new();
    for d in &chosen {
        for f in &d.files {
            let (Some(t), Some(place)) = (&f.template, &f.place) else {
                continue;
            };
            if place == "AGENTS.md" {
                continue; // the starter contract: written by `contract` above
            }
            let text = crate::defaults::template(t)
                .ok_or_else(|| format!("starter default {}: no template {t}", d.id))?;
            match place
                .strip_prefix("03-skills/")
                .and_then(|p| p.strip_suffix("/SKILL.md"))
            {
                Some(name) => skill_texts.push((name.to_owned(), render(text, &vars))),
                None => placed.push((place.clone(), render(text, &vars))),
            }
        }
    }
    // Catalog copies: a skill at the top of its folder joins the registry like any other.
    let mut copied: Vec<(String, String, String)> = Vec::new();
    for a in &spec.adopted {
        let reference = format!(
            "catalog: {}/{}@{}",
            a.entry.item.source,
            a.entry.item.path,
            a.entry.commit.as_deref().unwrap_or("")
        );
        for (path, text) in a.placed() {
            match path
                .strip_prefix("03-skills/")
                .and_then(|p| p.strip_suffix("/SKILL.md"))
                .filter(|n| !n.contains('/'))
            {
                Some(name) => {
                    if skill_meta(text).0 != name {
                        return Err(format!(
                            "{reference}: its SKILL.md isn't named {name}, the folder it goes in"
                        ));
                    }
                    skill_texts.push((name.to_owned(), text.to_owned()));
                }
                None => copied.push((path, text.to_owned(), reference.clone())),
            }
        }
    }
    for s in &spec.skills {
        if PATTERN_SKILLS.iter().any(|(n, _)| *n == s.name) {
            return Err(format!(
                "{} is one of the pattern skills every workspace has; pick another name",
                s.name
            ));
        }
        if chosen.iter().any(|d| {
            d.files
                .iter()
                .any(|f| f.place.as_deref() == Some(&format!("03-skills/{}/SKILL.md", s.name)))
        }) {
            return Err(format!(
                "{} is one of the starter defaults' skills; pick another name",
                s.name
            ));
        }
        if let Some(h) = &s.hub
            && h != &s.name
            && !spec.skills.iter().any(|x| x.name == *h)
        {
            return Err(format!("{}'s hub {h} isn't one of the skills", s.name));
        }
        skill_texts.push((s.name.clone(), skill_file(s)));
    }
    let mut registry_skills = serde_json::Map::new();
    let mut chains = serde_json::Map::new();
    let mut skills_index = "# Skills\n\n_Each skill's folder has its `SKILL.md`; its `triggers` say when to load it._\n\n".to_owned();
    for (name, text) in &skill_texts {
        let (n, triggers, tier, hub, desc) = skill_meta(text);
        debug_assert_eq!(&n, name);
        let mut rec = json!({"triggers": triggers, "tier": tier, "description": desc});
        let chain = match &hub {
            Some(h) => {
                rec["hub"] = json!(h);
                vec![h.clone(), name.clone()]
            }
            None => vec![name.clone()],
        };
        registry_skills.insert(name.clone(), rec);
        chains.insert(name.clone(), json!(chain));
        skills_index.push_str(&format!("- [{name}]({name}/SKILL.md) — {desc}\n"));
        add(
            &format!("03-skills/{name}/SKILL.md"),
            text.clone(),
            "a skill",
        );
    }
    add(
        "03-skills/_INDEX.md",
        skills_index.clone(),
        "the skills index",
    );
    // For a chat that can't read files: the essentials to paste in (wsx's context pack).
    let mut pack = format!(
        "# {heading}, for a chat that can't read files\n\nPaste this at the start of the chat. It's the short version of `AGENTS.md`.\n\n## How to work with {first}\n\n- Answer first. One idea per sentence. Ordinary words.\n",
    );
    if let Some(t) = get(spec, "preferences.tone") {
        pack.push_str(&format!("- {t}\n"));
    }
    pack.push_str(&format!("\n## Who\n\n- {}, {role}.\n", spec.name));
    pack.push_str("\n## Skills, and the phrases that call for each\n\n");
    for (name, text) in &skill_texts {
        let (_, triggers, _, _, desc) = skill_meta(text);
        pack.push_str(&format!("- **{name}** ({}): {desc}\n", triggers.join(", ")));
    }
    if !spec.projects.is_empty() {
        pack.push_str("\n## Projects\n\n");
        for p in &spec.projects {
            pack.push_str(&format!("- {p}\n"));
        }
    }
    add(".agents/context-pack.md", pack, "the paste pack");
    add(
        "03-skills/skills.registry.json",
        serde_json::to_string_pretty(&json!({"skills": registry_skills, "load_chains": chains}))
            .map_err(|e| e.to_string())?
            + "\n",
        "the skills registry, generated",
    );
    for (path, text) in placed {
        add(&path, text, "a starter default");
    }
    for (path, text, reference) in copied {
        files.push(PlanFile {
            path,
            content: Content::Text { text },
            source: Source {
                kind: "import".to_owned(),
                reference,
            },
            purpose: Some("a catalog copy".to_owned()),
        });
    }
    if !spec.adopted.is_empty() {
        // Each source a copy came from, once: connected on the day the workspace is made and
        // muted, as every new source starts (LS3), so the drift audit and the Sources place know
        // it, and nothing from it reaches an agent until the person turns it on.
        let mut sources: Vec<sy_model::sources::Source> = Vec::new();
        for a in &spec.adopted {
            let Some(location) = a.location.as_deref() else {
                continue;
            };
            if sources.iter().any(|s| s.id == a.entry.item.source) {
                continue;
            }
            sources.push(sy_model::sources::Source {
                id: a.entry.item.source.clone(),
                kind: sy_model::sources::SourceKind::GitRepo,
                location: location.to_owned(),
                git_ref: None,
                enabled: true,
                muted: true,
                rank: 0,
                rank_by_kind: None,
                categories: None,
                items: None,
                listener: None,
                connected: Some(date.to_owned()),
                note: None,
            });
        }
        sources.sort_by(|a, b| a.id.cmp(&b.id));
        for (i, s) in sources.iter_mut().enumerate() {
            s.rank = u32::try_from(i + 1).unwrap_or(u32::MAX);
        }
        let lock = sy_model::sources::SourcesLock {
            sources,
            entries: spec.adopted.iter().map(|a| a.entry.clone()).collect(),
            ..Default::default()
        };
        files.push(file(
            sy_model::sources::FILE,
            lock.sorted().to_text(),
            "where the copied items came from",
        ));
    }

    // Every starter default's files carry its stamp, and their source is the template.
    for d in &chosen {
        for f in &d.files {
            let Some(target) = f.target() else { continue };
            let Some(pf) = files.iter_mut().find(|x| x.path == target) else {
                return Err(format!(
                    "starter default {}: nothing was written at {target}",
                    d.id
                ));
            };
            if let Content::Text { text } = &mut pf.content {
                if crate::defaults::is_stamped(text) {
                    continue;
                }
                *text = crate::defaults::stamp(target, text, &d.id);
            }
            pf.source = Source {
                kind: "template".to_owned(),
                reference: match (&f.template, &f.create) {
                    (Some(t), _) => format!("templates/defaults/{t}"),
                    (None, Some(c)) => format!("create: {c}"),
                    (None, None) => d.id.clone(),
                },
            };
            pf.purpose = Some(format!("a starter default: {}", d.name));
        }
    }

    // Catalog skills were written as skills above; give them their catalog source.
    for a in &spec.adopted {
        for (path, _) in a.placed() {
            if let Some(pf) = files.iter_mut().find(|x| x.path == path) {
                pf.source = Source {
                    kind: "import".to_owned(),
                    reference: format!(
                        "catalog: {}/{}@{}",
                        a.entry.item.source,
                        a.entry.item.path,
                        a.entry.commit.as_deref().unwrap_or("")
                    ),
                };
                pf.purpose = Some("a catalog copy".to_owned());
            }
        }
    }
    let seed = seed_record(&chosen, &spec.adopted, date);

    // Permanent IDs from the first write: every note but an app's pointer, the same every time
    // for the same profile and path (so Create is deterministic), and a workspace.json declaring
    // model v1, so the workspace is checked as migrated (D88).
    for f in files.iter_mut() {
        let pointer = matches!(
            f.purpose.as_deref(),
            Some("an agent app's pointer" | "the machine entry")
        );
        if let Content::Text { text } = &mut f.content
            && f.path.ends_with(".md")
            && !pointer
        {
            *text = with_id(text, &node_id(&spec.id, &f.path));
        }
    }
    let layout: Value = serde_json::from_str(include_str!(
        "../../../docs/model/dialects/snds-workspace.layout.json"
    ))
    .map_err(|e| e.to_string())?;
    let layout = create_layout(&layout);
    let manifest = json!({
        "model_version": sy_model::MODEL_VERSION,
        "id": node_id(&spec.id, "workspace.json"),
        "name": heading,
        "class": if work { "employer" } else { "personal" },
        "conduct": if work { "branch-pr-review" } else { "direct-commit" },
        "default_persona": if work { "work" } else { "personal" },
        "layout": layout["layout"],
        "exclude": layout["exclude"],
        "seed": seed,
    });
    files.push(file(
        "workspace.json",
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())? + "\n",
        "the workspace's model and layout",
    ));

    let mut plan = Plan {
        plan: crate::FORMAT,
        workspace: Workspace {
            name: heading.clone(),
            dialect: "snds-workspace".to_owned(),
        },
        origin: Origin {
            kind: "create".to_owned(),
            from: spec.id.clone(),
            commit: None,
        },
        files,
        nodes: Vec::new(),
        edges: Vec::new(),
        adapters: Vec::new(),
        links: Vec::new(),
        excluded: Vec::new(),
    };
    // After the IDs: the filing rules are copied as they are, and their check compares them.
    crate::filing::place(&mut plan);
    let problems = crate::validate(&plan);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(crate::normalize(plan))
}

/// `workspace.json`'s seed record: every file placed from a default or the catalog, with its
/// origin, sorted by path. A file two defaults write (the contract) keeps the first, as its stamp
/// does.
fn seed_record(
    chosen: &[&crate::defaults::StarterDefault],
    adopted: &[Adopted],
    date: &str,
) -> sy_model::seed::Seed {
    use sy_model::seed::{ORIGIN_CATALOG, ORIGIN_DEFAULT, Seed, SeedFile};
    let mut files: BTreeMap<String, SeedFile> = BTreeMap::new();
    for d in chosen {
        for f in &d.files {
            let Some(target) = f.target() else { continue };
            files.entry(target.to_owned()).or_insert_with(|| SeedFile {
                path: target.to_owned(),
                origin: ORIGIN_DEFAULT.to_owned(),
                default: Some(d.id.clone()),
            });
        }
    }
    for a in adopted {
        for (path, _) in a.placed() {
            files.entry(path.clone()).or_insert(SeedFile {
                path,
                origin: ORIGIN_CATALOG.to_owned(),
                default: None,
            });
        }
    }
    Seed {
        by: "create".to_owned(),
        date: date.to_owned(),
        files: files.into_values().collect(),
    }
}

/// Makes a new workspace a git repository with a first commit, as `wsx init` does. Returns the
/// commit, or why there isn't one (git missing, or no name and email to commit as).
pub fn git_init(dest: &std::path::Path) -> Result<String, String> {
    let git = |args: &[&str]| -> Result<String, String> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dest)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
        }
    };
    git(&["init", "-q", "-b", "main"])?;
    git(&["add", "-A"])?;
    git(&["commit", "-q", "-m", "A new workspace, made by sy create"]).map_err(|e| {
        format!("the repository is made, but the first commit needs your git name and email (git config user.name and user.email): {e}")
    })?;
    git(&["rev-parse", "HEAD"])
}

#[cfg(test)]
#[path = "create_tests.rs"]
mod tests;
