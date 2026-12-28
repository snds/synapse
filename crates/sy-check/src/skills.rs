//! The skill checks:
//! - `skills.spec`: the official Agent Skills validator's rules (`skills-ref` 0.1.0,
//!   `validator.py`), with two exceptions: `aliases` may stay at the top level (D52), and so may
//!   the fields Claude Code documents for a skill ([`CLAUDE_CODE`]), which catalog skills carry
//!   and whose bytes a copy keeps. The skill schema types them; any other key is refused.
//! - `skills.description-length`: descriptions of 1,024 characters or fewer.
//! - `chain.acyclic`: no cycles over the hard edges (prerequisites and hub), as
//!   `build-registry.py` checks.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;
use sy_index::FileRow;
use unicode_normalization::UnicodeNormalization;

use crate::{Issue, Severity, Snapshot};

/// The top-level fields the Agent Skills spec allows.
pub(crate) const ALLOWED: [&str; 6] = [
    "name",
    "description",
    "license",
    "allowed-tools",
    "metadata",
    "compatibility",
];
/// The top-level fields Claude Code documents for a skill (code.claude.com/docs/en/skills), and
/// `version`, which its plugins write. Copied catalog skills keep them where they are: a copy's
/// bytes are its pin's. `schemas/v1/skill.schema.json` gives each its type.
pub(crate) const CLAUDE_CODE: [&str; 15] = [
    "when_to_use",
    "argument-hint",
    "arguments",
    "disable-model-invocation",
    "user-invocable",
    "disallowed-tools",
    "model",
    "effort",
    "context",
    "agent",
    "background",
    "hooks",
    "paths",
    "shell",
    "version",
];
const MAX_NAME: usize = 64;
const MAX_DESCRIPTION: usize = 1024;
const MAX_COMPATIBILITY: usize = 500;

/// The official validator reads frontmatter with strictyaml, where every value is text.
fn as_text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.clone()),
        Value::Null => Some(String::new()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// `_validate_name`: 1–64 characters, lowercase letters, digits and single inner hyphens, the
/// same as the skill's folder.
fn name_problems(name: Option<&Value>, folder: &str) -> Vec<String> {
    let Some(name) = name else {
        return vec!["Missing required field in frontmatter: name.".to_owned()];
    };
    let Some(name) = as_text(Some(name)).filter(|n| !n.trim().is_empty()) else {
        return vec!["Field 'name' must be a non-empty string.".to_owned()];
    };
    let name: String = name.trim().nfkc().collect();
    let mut out = Vec::new();
    let len = name.chars().count();
    if len > MAX_NAME {
        out.push(format!(
            "Skill name '{name}' exceeds {MAX_NAME} character limit ({len} chars)."
        ));
    }
    if name != name.to_lowercase() {
        out.push(format!("Skill name '{name}' must be lowercase."));
    }
    if name.starts_with('-') || name.ends_with('-') {
        out.push("Skill name cannot start or end with a hyphen.".to_owned());
    }
    if name.contains("--") {
        out.push("Skill name cannot contain consecutive hyphens.".to_owned());
    }
    if !name.chars().all(|c| c.is_alphanumeric() || c == '-') {
        out.push(format!("Skill name '{name}' contains invalid characters. Only letters, digits, and hyphens are allowed."));
    }
    let folder_norm: String = folder.nfkc().collect();
    if folder_norm != name {
        out.push(format!(
            "Directory name '{folder}' must match skill name '{name}'."
        ));
    }
    out
}

/// `_validate_description`, without the length rule, which `skills.description-length` reports.
fn description_problems(description: Option<&Value>) -> Vec<String> {
    match description {
        None => vec!["Missing required field in frontmatter: description.".to_owned()],
        Some(d) if as_text(Some(d)).is_none_or(|t| t.trim().is_empty()) => {
            vec!["Field 'description' must be a non-empty string.".to_owned()]
        }
        Some(_) => Vec::new(),
    }
}

/// `_validate_compatibility`.
fn compatibility_problems(compatibility: Option<&Value>) -> Vec<String> {
    let Some(c) = compatibility else {
        return Vec::new();
    };
    match as_text(Some(c)) {
        None => vec!["Field 'compatibility' must be a string.".to_owned()],
        Some(t) if t.chars().count() > MAX_COMPATIBILITY => vec![format!(
            "Compatibility exceeds {MAX_COMPATIBILITY} character limit ({} chars).",
            t.chars().count()
        )],
        Some(_) => Vec::new(),
    }
}

/// True when the frontmatter text uses YAML flow style (`[a, b]`, `{k: v}`, or an unquoted
/// `[[wikilink]]`) anywhere outside a block scalar. strictyaml, and so the official validator,
/// rejects all of them.
pub(crate) fn uses_flow_style(frontmatter: &str) -> bool {
    let mut block_indent: Option<usize> = None;
    for line in frontmatter.lines() {
        let indent = line.len() - line.trim_start().len();
        let text = line.trim();
        if let Some(bi) = block_indent {
            if text.is_empty() || indent > bi {
                continue;
            }
            block_indent = None;
        }
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let mut s = text;
        while let Some(rest) = s.strip_prefix("- ") {
            s = rest.trim_start();
        }
        if s == "-" {
            continue;
        }
        let value = match s.find(": ") {
            Some(i) if !s.starts_with(['"', '\'']) => s[i + 2..].trim_start(),
            _ if s.ends_with(':') => "",
            _ => s,
        };
        if value.starts_with(['[', '{']) {
            return true;
        }
        let v = value.split(" #").next().unwrap_or(value).trim_end();
        if matches!(v.chars().next(), Some('|' | '>')) && v.len() <= 3 {
            block_indent = Some(indent);
        }
    }
    false
}

fn folder_of(path: &str) -> &str {
    path.trim_end_matches("/SKILL.md")
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

pub(crate) fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let skills: Vec<&FileRow> = snap
        .files
        .iter()
        .filter(|f| f.node_type.as_deref() == Some("skill") && f.path.ends_with("/SKILL.md"))
        .collect();
    let mut extra_fields: Vec<String> = Vec::new();
    let mut inline_lists: Vec<String> = Vec::new();
    for f in &skills {
        match f.fm_status.as_deref() {
            None => {
                issues.push(Issue::one(
                    "skills.spec",
                    Severity::High,
                    "frontmatter",
                    &f.path,
                    "SKILL.md must start with YAML frontmatter (---).".to_owned(),
                    "Add frontmatter with at least `name` and `description`.",
                    "edit",
                ));
                continue;
            }
            Some("invalid") => continue, // reported by structure.schema
            _ => {}
        }
        let Some(fm) = f.frontmatter.as_ref().and_then(Value::as_object) else {
            issues.push(Issue::one(
                "skills.spec",
                Severity::High,
                "frontmatter",
                &f.path,
                "SKILL.md frontmatter must be a YAML mapping.".to_owned(),
                "Rewrite it as `key: value` lines.",
                "edit",
            ));
            continue;
        };

        // Forms the v2 → v3 migration changes everywhere (D88 groups them before migration).
        let extra: Vec<&str> = fm
            .keys()
            .map(String::as_str)
            .filter(|k| !ALLOWED.contains(k) && !CLAUDE_CODE.contains(k) && *k != "aliases")
            .collect();
        let raw =
            sy_model::text::read_to_string_capped(snap.root.join(&f.path)).unwrap_or_default();
        // Create's outlines (Stage 3 item 9): a half-built skill shows, so it isn't shipped
        // by accident (wsx's lint contract). Medium: Create makes them, so its gate allows them.
        if raw.contains("> **To be written.**") {
            issues.push(Issue::one(
                "skills.outline",
                Severity::Medium,
                "quality",
                &f.path,
                "This skill is still an outline: its writing prompts aren't filled in yet.".to_owned(),
                "Write it: replace each _(…)_ prompt, or run `sy create write-skills` to have an agent write it at your level (add `--sources` to have it cite its sources).",
                "edit",
            ));
        }
        let inline = sy_index::parse::split_frontmatter(&raw)
            .0
            .is_some_and(uses_flow_style);
        if snap.migrated {
            if !extra.is_empty() {
                issues.push(Issue::one(
                    "skills.spec",
                    Severity::High,
                    "frontmatter",
                    &f.path,
                    format!(
                        "Unexpected top-level fields: {}. Custom fields go under `metadata`.",
                        extra.join(", ")
                    ),
                    "Move them under `metadata` as text.",
                    "mechanical",
                ));
            }
            if inline {
                issues.push(Issue::one("skills.spec", Severity::High, "frontmatter", &f.path,
                    "Inline lists (`[a, b]`) aren't allowed in skills; the official validator rejects them.".to_owned(),
                    "Write each list in block style (`- item`).", "mechanical"));
            }
        } else {
            if !extra.is_empty() {
                extra_fields.push(f.path.clone());
            }
            if inline {
                inline_lists.push(f.path.clone());
            }
        }

        // Real defects, before or after migration.
        let mut problems = name_problems(fm.get("name"), folder_of(&f.path));
        problems.extend(description_problems(fm.get("description")));
        problems.extend(compatibility_problems(fm.get("compatibility")));
        if !problems.is_empty() {
            issues.push(Issue::one(
                "skills.spec",
                Severity::High,
                "frontmatter",
                &f.path,
                problems.join(" "),
                "Fix the fields the message names.",
                "edit",
            ));
        }
        if let Some(d) = as_text(fm.get("description")) {
            let len = d.chars().count();
            if len > MAX_DESCRIPTION {
                issues.push(Issue::one("skills.description-length", Severity::High, "description-length", &f.path,
                    format!("The description is {len} characters; the Agent Skills spec allows {MAX_DESCRIPTION}."),
                    "Shorten it to what the skill is for and when to load it; move the detail to a \"When to use\" section in the body. Add no triggers: a phrase two skills share costs tokens.", "edit"));
            }
        }
    }
    let fix = "The v2 → v3 skill migration (model §13) moves custom fields under `metadata` and writes block lists.";
    if !extra_fields.is_empty() {
        issues.push(Issue::pending("skills.spec", &extra_fields,
            format!("Migration pending: {} custom fields at the top level, which the Agent Skills spec doesn't allow.", crate::counted(extra_fields.len(), "skill keeps", "skills keep")), fix));
    }
    if !inline_lists.is_empty() {
        issues.push(Issue::pending(
            "skills.spec",
            &inline_lists,
            format!(
                "Migration pending: {} inline lists, which the official validator rejects.",
                crate::counted(inline_lists.len(), "skill uses", "skills use")
            ),
            fix,
        ));
    }
    chain(snap, &skills, issues);
}

/// `chain.acyclic`: walks the hard edges (prerequisites, then the hub) depth-first in name
/// order, as `build-registry.py` does, and reports each cycle it meets.
fn chain(snap: &Snapshot, skills: &[&FileRow], issues: &mut Vec<Issue>) {
    let mut path_of: BTreeMap<String, &str> = BTreeMap::new();
    let mut name_at: HashMap<&str, String> = HashMap::new();
    for f in skills {
        let name = f
            .frontmatter
            .as_ref()
            .and_then(|fm| fm.get("name"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| folder_of(&f.path).to_owned());
        name_at.insert(f.path.as_str(), name.clone());
        path_of.insert(name, f.path.as_str());
    }
    let mut hard: HashMap<&str, Vec<String>> = HashMap::new();
    let mut hubs: HashMap<&str, String> = HashMap::new();
    for e in &snap.edges {
        let Some(name) = name_at.get(e.source.as_str()) else {
            continue;
        };
        match e.kind.as_str() {
            "prerequisite" => hard
                .entry(name.as_str())
                .or_default()
                .push(e.target.clone()),
            "hub" => {
                hubs.entry(name.as_str())
                    .or_insert_with(|| e.target.clone());
            }
            _ => {}
        }
    }
    for (name, hub) in hubs {
        let list = hard.entry(name).or_default();
        if hub != name && !list.contains(&hub) {
            list.push(hub);
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        White,
        Gray,
        Black,
    }
    let mut mark: HashMap<&str, Mark> = path_of.keys().map(|n| (n.as_str(), Mark::White)).collect();
    let mut stack: Vec<&str> = Vec::new();
    let mut cycles: Vec<Vec<String>> = Vec::new();

    fn visit<'a>(
        n: &'a str,
        hard: &'a HashMap<&str, Vec<String>>,
        mark: &mut HashMap<&'a str, Mark>,
        stack: &mut Vec<&'a str>,
        cycles: &mut Vec<Vec<String>>,
    ) {
        mark.insert(n, Mark::Gray);
        stack.push(n);
        for m in hard.get(n).into_iter().flatten() {
            match mark.get(m.as_str()).copied() {
                None => continue, // a missing skill: links.resolve reports it
                Some(Mark::Gray) => {
                    let start = stack.iter().position(|s| *s == m).unwrap_or(0);
                    let mut cyc: Vec<String> =
                        stack[start..].iter().map(|s| s.to_string()).collect();
                    cyc.push(m.clone());
                    cycles.push(cyc);
                }
                Some(Mark::White) => visit(m.as_str(), hard, mark, stack, cycles),
                Some(Mark::Black) => {}
            }
        }
        stack.pop();
        mark.insert(n, Mark::Black);
    }

    let names: Vec<&str> = path_of.keys().map(String::as_str).collect();
    for n in names {
        if mark.get(n) == Some(&Mark::White) {
            visit(n, &hard, &mut mark, &mut stack, &mut cycles);
        }
    }
    for cyc in cycles {
        let mut nodes: Vec<String> = cyc[..cyc.len() - 1]
            .iter()
            .filter_map(|n| path_of.get(n).map(|p| p.to_string()))
            .collect();
        nodes.dedup();
        issues.push(Issue {
            check: "chain.acyclic".to_owned(),
            severity: Severity::High,
            category: "broken-chain".to_owned(),
            count: nodes.len(),
            nodes,
            line: None,
            summary: format!("Dependency cycle: {}.", cyc.join(" → ")),
            fix: "Remove one hard edge (a prerequisite or the hub) in the cycle.".to_owned(),
            fix_kind: "edit".to_owned(),
        });
    }
}
