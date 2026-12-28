//! Ports of today's link and integrity validators, rule for rule, so `sy check` finds everything
//! they find (exit test E1):
//! - `09-tools/validate-integrity.py`: dangling wikilinks (`links.resolve`), `superseded_by` on a
//!   live file (`lifecycle.superseded`), unfilled scaffold tokens (`quality.scaffold`), stub
//!   marker lines (`quality.stub-marker`) and thin skill descriptions
//!   (`skills.thin-description`). Its name-equals-folder rule is part of `skills.spec`.
//! - `09-tools/validate-links.py`: the typed `## Related` block in skills, with dangling targets
//!   (`links.resolve`), missing reciprocals (`links.reciprocal`) and design and engineering
//!   spokes that reach no foundation (`skills.foundation-link`).
//! - `09-tools/vault_links.py`: links whose name two or more files share (`links.ambiguous`) and
//!   links to a heading or block mark their note doesn't have (`links.anchor`). Links are read and
//!   resolved by [`sy_index::links`], the same rules.
//! - `09-tools/build-registry.py`: hub, prerequisite, `governed_by` and `related` names that
//!   match no skill (`links.resolve`).
//!
//! A broken link inside a copy adopted from a source (a `mode: copy` entry in `sources.lock`) is
//! info that names the source, not an error: a copy keeps its pinned bytes, so it can't be fixed
//! here (D234). The person's own files' broken links stay errors.
//!
//! The Python tools read git's tracked files; this reads the index, which walks the same files
//! (it honors `.gitignore`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;
use sy_index::links::{self, Names, Resolved, aliases_in};

use crate::{Issue, Severity, Snapshot};

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

pub(crate) static SUPERSEDED: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^superseded_by:\s*(.+)$"));
static STUB_LINE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*[-*#>\s]*(TODO|TBD|FIXME|PLACEHOLDER|XXX)\b\s*[:.\-]?\s*$"));
static DESCRIPTION: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^description:\s*(.*)$"));
static BLOCK_MARK: LazyLock<Regex> = LazyLock::new(|| re(r"^[>|][-+]?$"));
static DESCRIPTION_BLOCK: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^description:\s*[>|][-+]?\s*\n((?:[ \t]+.*\n)+)"));
static RELATED_HEADING: LazyLock<Regex> = LazyLock::new(|| re(r"^##\s+Related\s*$"));
static NEXT_HEADING: LazyLock<Regex> = LazyLock::new(|| re(r"^##\s+\S"));
static RELATION: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*-\s*([a-z-]+)\s*(?:→|->|←|<-|↔|<->)\s*(.+)$"));
static RELATED_LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\[\[([^\]|]+?)(?:\|[^\]]+)?\]\]"));

const SCAFFOLD_TOKENS: [&str; 7] = [
    "<foundation>",
    "<parent-hub>",
    "<sibling-skill>",
    "<Tool>",
    "<TOOL>",
    "tp.file.title",
    "<% tp.",
];
const DESIGN_ENG_PREFIXES: [&str; 10] = [
    "uid-", "gd-", "ux-", "fe-", "be-", "type-", "motion-", "infod-", "ia-", "3d-",
];

fn reciprocal(rel: &str) -> Option<&'static str> {
    Some(match rel {
        "foundation" => "applies-in",
        "applies-in" => "foundation",
        "hub" => "spoke",
        "spoke" => "hub",
        "peer" => "peer",
        "governed-by" => "governs",
        "governs" => "governed-by",
        _ => return None,
    })
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `is_template()` in validate-integrity.py.
fn is_template(path: &str) -> bool {
    let n = file_name(path);
    n.starts_with("_template")
        || n == "_ADAPTER-TEMPLATE.md"
        || n == "skill.md"
        || n.ends_with("-template.md")
        || path.contains("templates/")
}

/// `excluded_from_scan()`: history, vendored packs and generated logs.
fn excluded(rel: &str) -> bool {
    rel.contains("/_archive/")
        || rel.starts_with("_archive/")
        || rel.ends_with("session-log.md")
        || rel.contains("node_modules/")
        || rel.contains("07-projects/18-bootstrap-generator/")
        || rel.starts_with("copilot/")
}

fn archived(rel: &str) -> bool {
    rel.contains("/_archive/") || rel.starts_with("_archive/")
}

/// The description a thin-description rule measures: the inline value, or a block scalar's
/// indented body.
fn description_text(text: &str) -> String {
    let inline = DESCRIPTION
        .captures(text)
        .map(|m| m[1].trim().to_owned())
        .unwrap_or_default();
    if (inline.is_empty() || BLOCK_MARK.is_match(&inline))
        && let Some(b) = DESCRIPTION_BLOCK.captures(text)
    {
        return b[1].to_owned();
    }
    inline
}

fn related_block(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut capturing = false;
    for line in sy_model::text::split_lines(text) {
        if RELATED_HEADING.is_match(line) {
            capturing = true;
            continue;
        }
        if capturing && NEXT_HEADING.is_match(line) {
            break;
        }
        if capturing {
            out.push(line);
        }
    }
    out
}

fn relations(text: &str) -> Vec<(String, String)> {
    related_block(text)
        .into_iter()
        .filter_map(|line| RELATION.captures(line))
        .flat_map(|m| {
            let rel = m[1].to_owned();
            RELATED_LINK
                .captures_iter(&m[2])
                .map(|t| (rel.clone(), t[1].trim().to_owned()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The copies adopted from sources: each `mode: copy` entry's place in the workspace (a folder or
/// a file) and the source it came from, as a person reads it (`source path@commit`).
pub(crate) fn adopted_copies(root: &std::path::Path) -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(root.join(sy_model::sources::FILE)) else {
        return Vec::new();
    };
    // An unreadable lock is reported by `sources.lock`; nothing is a copy until it reads.
    let Ok(lock) = sy_model::sources::parse(&text) else {
        return Vec::new();
    };
    lock.entries
        .iter()
        .filter(|e| e.mode == sy_model::sources::Mode::Copy)
        .filter_map(|e| {
            let place = e.path.as_deref()?.trim_end_matches('/').to_owned();
            let at = e
                .commit
                .as_deref()
                .or(e.version.as_deref())
                .map(|c| format!("@{}", c.chars().take(12).collect::<String>()))
                .unwrap_or_default();
            Some((place, format!("{} {}{at}", e.item.source, e.item.path)))
        })
        .collect()
}

/// The source a file was copied from, when it sits in an adopted copy.
pub(crate) fn copied_from<'a>(copies: &'a [(String, String)], rel: &str) -> Option<&'a str> {
    copies
        .iter()
        .find(|(place, _)| {
            rel == place
                || rel
                    .strip_prefix(place.as_str())
                    .is_some_and(|r| r.starts_with('/'))
        })
        .map(|(_, from)| from.as_str())
}

/// A `links.resolve` finding: an error in the person's own file, info in an adopted copy.
fn dangling(
    copies: &[(String, String)],
    severity: Severity,
    rel: &str,
    summary: String,
    fix: &str,
) -> Issue {
    match copied_from(copies, rel) {
        Some(from) => issue(
            "links.resolve",
            Severity::Info,
            "dangling-link",
            rel,
            format!("{summary} It's in a copy of {from}, kept as pinned, so it isn't fixed here."),
            "Leave it, or ask the source to fix it; add a note by that name if you want the link to work.",
            "decide",
        ),
        None => issue(
            "links.resolve",
            severity,
            "dangling-link",
            rel,
            summary,
            fix,
            "edit",
        ),
    }
}

/// A link the person settles: info in an adopted copy, as [`dangling`] is.
fn link_choice(
    copies: &[(String, String)],
    check: &str,
    severity: Severity,
    rel: &str,
    summary: String,
    fix: &str,
) -> Issue {
    let severity = match copied_from(copies, rel) {
        Some(_) => Severity::Info,
        None => severity,
    };
    issue(
        check,
        severity,
        "dangling-link",
        rel,
        summary,
        fix,
        "decide",
    )
}

/// The first few paths, and how many more.
fn listed(paths: &[String]) -> String {
    const SHOWN: usize = 4;
    let first = paths[..paths.len().min(SHOWN)].join(", ");
    match paths.len().saturating_sub(SHOWN) {
        0 => first,
        more => format!("{first} and {more} more"),
    }
}

fn issue(
    check: &str,
    severity: Severity,
    category: &str,
    path: &str,
    summary: String,
    fix: &str,
    fix_kind: &str,
) -> Issue {
    Issue::one(check, severity, category, path, summary, fix, fix_kind)
}

pub(crate) fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let copies = adopted_copies(&snap.root);
    // Every markdown file's text, read once (lossy, as the Python tools read it).
    let texts: BTreeMap<&str, String> = snap
        .files
        .iter()
        .filter(|f| f.path.ends_with(".md"))
        .filter_map(|f| {
            let bytes = sy_model::text::read_capped(snap.root.join(&f.path)).ok()?;
            Some((
                f.path.as_str(),
                String::from_utf8_lossy(&bytes).into_owned(),
            ))
        })
        .collect();

    // `addressable_names()`: aliases, skill folders, and every other file's base name, over git's
    // tracked files when there are any (the Python tools' view), else the index's.
    let indexed: Vec<&str> = snap.files.iter().map(|f| f.path.as_str()).collect();
    let all: Vec<&str> = match &snap.tracked {
        Some(t) => t.iter().map(String::as_str).collect(),
        None => indexed.clone(),
    };
    let mut names = Names::default();
    for path in &all {
        let aliases = if !path.ends_with(".md") {
            Vec::new()
        } else if let Some(text) = texts.get(path) {
            aliases_in(text)
        } else {
            sy_model::text::read_capped(snap.root.join(path))
                .map(|b| aliases_in(&String::from_utf8_lossy(&b)))
                .unwrap_or_default()
        };
        names.add(path, aliases);
    }
    // A linked note's text, for its headings and block marks.
    let mut others: HashMap<String, String> = HashMap::new();

    for (rel, text) in &texts {
        let template = is_template(rel);
        if let Some(m) = SUPERSEDED.captures(text).filter(|_| !template) {
            if !archived(rel) {
                issues.push(issue(
                    "lifecycle.superseded",
                    Severity::High,
                    "stale",
                    rel,
                    "Marked `superseded_by` but still live, outside _archive/.".to_owned(),
                    "Archive it with provenance (AGENTS.md, mutation policy).",
                    "retire",
                ));
            }
            let val = m[1].trim().trim_matches(['"', '\'']);
            let target = val.trim_matches(['[', ']']);
            let target = target.split('|').next().unwrap_or(target).trim();
            if !target.is_empty()
                && target.to_lowercase() != "none"
                && !target.starts_with("http")
                && !names.has_name(target)
                && !snap.root.join(target).exists()
            {
                issues.push(issue(
                    "lifecycle.superseded",
                    Severity::Medium,
                    "dangling-link",
                    rel,
                    format!("The `superseded_by` target `{target}` isn't found."),
                    "Point it at the file that replaced this one.",
                    "edit",
                ));
            }
        }
        if excluded(rel) || template {
            continue;
        }

        // One issue per target and problem, at its first line.
        let mut seen = BTreeSet::new();
        for link in links::wikilinks(text) {
            let target = &link.target;
            if target.is_empty() {
                continue;
            }
            let (key, found) = match names.resolve(target, rel) {
                Resolved::Broken => (
                    target.clone(),
                    dangling(
                        &copies,
                        Severity::High,
                        rel,
                        format!("[[{target}]] doesn't resolve to any file, alias or skill."),
                        "Point the link at the file's new name, or remove it.",
                    ),
                ),
                Resolved::Ambiguous(files) => (
                    target.clone(),
                    link_choice(
                        &copies,
                        "links.ambiguous",
                        Severity::Medium,
                        rel,
                        format!(
                            "[[{target}]] could be {} files: {}.",
                            files.len(),
                            listed(&files)
                        ),
                        "Write the path of the one you mean, such as [[folder/name]].",
                    ),
                ),
                Resolved::One(to) => {
                    let mark = match (&link.heading, &link.block) {
                        (Some(h), _) => h.clone(),
                        (None, Some(b)) => format!("^{b}"),
                        (None, None) => continue,
                    };
                    let there = match texts.get(to.as_str()) {
                        Some(t) => t,
                        None => others.entry(to.clone()).or_insert_with(|| {
                            sy_model::text::read_capped(snap.root.join(&to))
                                .map(|b| String::from_utf8_lossy(&b).into_owned())
                                .unwrap_or_default()
                        }),
                    };
                    let (has, what) = match &link.block {
                        Some(b) => (links::has_block(there, b), "block mark"),
                        None => (links::has_heading(there, &mark), "heading"),
                    };
                    if has {
                        continue;
                    }
                    (
                        format!("{target}#{mark}"),
                        link_choice(
                            &copies,
                            "links.anchor",
                            Severity::Low,
                            rel,
                            format!("[[{target}#{mark}]] names a {what} that {to} doesn't have."),
                            "Use the name it has now, or link to the whole note.",
                        ),
                    )
                }
            };
            if seen.insert(key) {
                issues.push(found.at(link.line));
            }
        }

        let authored = ["03-skills/", "01-frameworks/", "02-shared-references/"]
            .iter()
            .any(|p| rel.starts_with(p));
        if !authored {
            continue;
        }
        if let Some(token) = SCAFFOLD_TOKENS.iter().find(|t| text.contains(**t)) {
            issues.push(issue(
                "quality.scaffold",
                Severity::High,
                "quality",
                rel,
                format!("An unfilled template token, `{token}`."),
                "Fill it in, or remove the line.",
                "edit",
            ));
        }
        if let Some(line) = sy_model::text::split_lines(text)
            .into_iter()
            .find(|l| STUB_LINE.is_match(l))
        {
            issues.push(issue(
                "quality.stub-marker",
                Severity::Low,
                "quality",
                rel,
                format!("A stub-marker line: `{}`.", line.trim()),
                "Write the missing part, or remove the marker.",
                "edit",
            ));
        }
        if file_name(rel) == "SKILL.md" && description_text(text).trim().chars().count() < 40 {
            issues.push(issue(
                "skills.thin-description",
                Severity::Low,
                "quality",
                rel,
                "The description is under 40 characters, too thin to route on.".to_owned(),
                "Say what the skill does and when to use it.",
                "edit",
            ));
        }
    }

    related(&texts, &copies, issues);
    skill_edges(snap, &copies, issues);
}

/// validate-links.py over the top-level skills' `## Related` blocks.
fn related(texts: &BTreeMap<&str, String>, copies: &[(String, String)], issues: &mut Vec<Issue>) {
    struct Skill {
        path: String,
        rels: Vec<(String, String)>,
    }
    let mut skills: BTreeMap<String, Skill> = BTreeMap::new();
    let mut alias_to: HashMap<String, String> = HashMap::new();
    for (rel, text) in texts {
        let parts: Vec<&str> = rel.split('/').collect();
        if parts.len() != 3 || parts[0] != "03-skills" || parts[2] != "SKILL.md" {
            continue;
        }
        let dir = parts[1].to_owned();
        let mut aliases = aliases_in(text);
        aliases.push(dir.clone());
        for a in aliases {
            alias_to.insert(a, dir.clone());
        }
        skills.insert(
            dir,
            Skill {
                path: rel.to_string(),
                rels: relations(text),
            },
        );
    }
    for (name, skill) in &skills {
        for (rel, target) in &skill.rels {
            let Some(target_name) = alias_to.get(target) else {
                issues.push(dangling(
                    copies,
                    Severity::High,
                    &skill.path,
                    format!("`{rel} → [[{target}]]` in Related names no skill."),
                    "Point it at an existing skill or alias.",
                ));
                continue;
            };
            let Some(inverse) = reciprocal(rel) else {
                continue;
            };
            let back = &skills[target_name].rels;
            if !back
                .iter()
                .any(|(r, t)| r == inverse && alias_to.get(t) == Some(name))
            {
                issues.push(issue("links.reciprocal", Severity::High, "broken-chain", &skill.path,
                    format!("`{rel} → [[{target}]]` isn't reciprocated: {target} should declare `{inverse} → [[{name}]]`."),
                    "Add the inverse relation to the other skill's Related block.", "edit"));
            }
        }
    }
    for (name, skill) in &skills {
        if DESIGN_ENG_PREFIXES.iter().any(|p| name.starts_with(p))
            && !skill.rels.is_empty()
            && !skill
                .rels
                .iter()
                .any(|(r, _)| r == "foundation" || r == "hub")
        {
            issues.push(issue("skills.foundation-link", Severity::Low, "broken-chain", &skill.path,
                "A design or engineering spoke whose Related block reaches no foundation (no `foundation →` or `hub →`).".to_owned(),
                "Add the foundation it builds on.", "edit"));
        }
    }
}

/// build-registry.py's dangling references: names in a top-level skill's hub, prerequisites,
/// `governed_by` and `related` that match no skill.
fn skill_edges(snap: &Snapshot, copies: &[(String, String)], issues: &mut Vec<Issue>) {
    let mut name_of: HashMap<&str, String> = HashMap::new();
    for f in &snap.files {
        let parts: Vec<&str> = f.path.split('/').collect();
        if parts.len() != 3 || parts[0] != "03-skills" || parts[2] != "SKILL.md" {
            continue;
        }
        let name = f
            .frontmatter
            .as_ref()
            .and_then(|fm| fm.get("name"))
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
            .unwrap_or(parts[1])
            .to_owned();
        name_of.insert(f.path.as_str(), name);
    }
    let names: HashSet<&String> = name_of.values().collect();
    let mut reported: BTreeSet<(String, String, String)> = BTreeSet::new();
    for e in &snap.edges {
        if !name_of.contains_key(e.source.as_str()) || names.contains(&e.target) {
            continue;
        }
        let (severity, label) = match e.kind.as_str() {
            "hub" | "prerequisite" => (Severity::High, "prerequisite/hub"),
            "governed_by" => (Severity::High, "governed_by"),
            "related" => (Severity::Medium, "related"),
            _ => continue,
        };
        if reported.insert((e.source.clone(), label.to_owned(), e.target.clone())) {
            issues.push(dangling(
                copies,
                severity,
                &e.source,
                format!("The {label} skill `{}` doesn't exist.", e.target),
                "Name an existing skill, or remove the reference.",
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_follow_python() {
        assert!(
            is_template("00-bootstrap/templates/x.md")
                && is_template("x/_template-a.md")
                && is_template("y/skill.md")
        );
        assert!(
            excluded("a/_archive/b.md")
                && excluded("06-context/session-log.md")
                && !excluded("06-context/sessions/x.md")
        );
    }

    #[test]
    fn thin_descriptions_measure_block_bodies() {
        assert_eq!(description_text("description: short\n").trim(), "short");
        let block = "description: >\n  a long folded description that goes on\n  and on\nname: x\n";
        assert!(description_text(block).trim().len() >= 40);
        assert_eq!(description_text("name: x\n"), "");
    }

    #[test]
    fn stub_lines_only_when_alone() {
        assert!(STUB_LINE.is_match("TODO"));
        assert!(STUB_LINE.is_match("- TBD:"));
        assert!(STUB_LINE.is_match("## FIXME"));
        assert!(!STUB_LINE.is_match("no TODO hacks in production"));
    }

    #[test]
    fn related_relations_parse_like_python() {
        let t = "# S\n## Related\n- foundation → [[design-foundations]]\n- peer <-> [[a|A]], [[b]]\n## Next\n- hub → [[x]]\n";
        assert_eq!(
            relations(t),
            [
                ("foundation".to_owned(), "design-foundations".to_owned()),
                ("peer".to_owned(), "a".to_owned()),
                ("peer".to_owned(), "b".to_owned())
            ]
        );
    }
}
