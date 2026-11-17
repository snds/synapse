//! Review context (plan 12, D136): what a reviewer needs beside a proposal's diff, or why it
//! needs nothing.
//!
//! Sean, 2026-10-23: a change put up for review should bring the lateral context it needs to be
//! judged, and the system should know when it needs none. This reads the changes themselves:
//!
//! - **No context needed:** every change is a generated file, formatting only, or a small edit
//!   that touches no routing field and removes no heading. The reason says which.
//! - **Context:** a routing field changes (triggers, hub, area, prerequisites, tier, aliases,
//!   name), a heading or a file goes away, or the change is large. Then it gathers only the parts
//!   that bear on that: the routing impact (who else owns an added trigger, whether it fires on
//!   everyday sentences, which of the owner's cases a removed trigger stops reaching), what points
//!   at a removed heading or file, the decision notes that name the skill, and recent commits to
//!   the same file.
//!
//! Nothing here writes. Each part is capped, most relevant first.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::process::Command;

use serde::Serialize;
use serde_json::Value;

use crate::Router;
use crate::hubs::{markdown_files, slug};
use crate::matching::{normalize, term_matches};
use crate::suite::{self, frontmatter};

/// Frontmatter keys that change what loads.
const ROUTING_KEYS: [&str; 7] = [
    "triggers",
    "hub",
    "area",
    "prerequisites",
    "tier",
    "aliases",
    "name",
];
/// Files a generator writes: their change is the generator's, checked by its `--check`.
pub const GENERATED: [&str; 5] = [
    "skills.registry.json",
    "trigger-routes.md",
    "trigger-routes-digest.md",
    "skill-areas.md",
    "history/README.md",
];
/// Changed lines at or under this, with nothing else to flag, are a small edit.
const SMALL: usize = 3;
/// Items per part.
const CAP: usize = 6;

/// One change, as a proposal holds it.
#[derive(Debug, Clone, Copy)]
pub struct Edit<'a> {
    pub path: &'a str,
    pub before: &'a [u8],
    pub after: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub title: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewContext {
    pub needed: bool,
    /// Why context is or isn't needed, in one line.
    pub reason: String,
    pub parts: Vec<Part>,
}

/// What one change does, read from its before and after.
#[derive(Debug, Default)]
struct Shape {
    created: bool,
    deleted: bool,
    generated: bool,
    formatting_only: bool,
    changed_lines: usize,
    routing_keys: Vec<String>,
    removed_headings: Vec<String>,
    added_triggers: Vec<String>,
    removed_triggers: Vec<String>,
    /// The skill a `03-skills/<name>/SKILL.md` path names.
    skill: Option<String>,
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn triggers(fm: &serde_json::Map<String, Value>) -> BTreeSet<String> {
    match fm.get("triggers") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(normalize).collect(),
        Some(Value::String(s)) => s
            .split(',')
            .map(normalize)
            .filter(|t| !t.is_empty())
            .collect(),
        _ => BTreeSet::new(),
    }
}

fn headings(t: &str) -> Vec<String> {
    let mut fence = false;
    let mut out = Vec::new();
    for line in t.lines() {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        if !fence && line.starts_with('#') {
            out.push(line.trim_start_matches('#').trim().to_owned());
        }
    }
    out
}

/// Lines removed plus lines added, as multisets (order-blind, which is enough to size a change).
fn changed_lines(before: &str, after: &str) -> usize {
    let mut count: HashMap<&str, i64> = HashMap::new();
    for l in before.lines() {
        *count.entry(l).or_default() += 1;
    }
    for l in after.lines() {
        *count.entry(l).or_default() -= 1;
    }
    count.values().map(|v| v.unsigned_abs() as usize).sum()
}

fn shape(e: &Edit) -> Shape {
    let (b, a) = (text(e.before), text(e.after));
    let mut s = Shape {
        created: e.before.is_empty() && !e.after.is_empty(),
        deleted: !e.before.is_empty() && e.after.is_empty(),
        generated: GENERATED.iter().any(|g| e.path.ends_with(g)),
        formatting_only: b != a && b.split_whitespace().eq(a.split_whitespace()),
        changed_lines: changed_lines(&b, &a),
        ..Shape::default()
    };
    if let Some(rest) = e.path.strip_prefix("03-skills/")
        && let Some((name, "SKILL.md")) = rest.split_once('/')
    {
        s.skill = Some(name.to_owned());
        let (fb, _) = frontmatter(&b);
        let (fa, _) = frontmatter(&a);
        s.routing_keys = ROUTING_KEYS
            .iter()
            .filter(|k| fb.get(**k) != fa.get(**k))
            .map(|k| (*k).to_owned())
            .collect();
        let (tb, ta) = (triggers(&fb), triggers(&fa));
        s.added_triggers = ta.difference(&tb).cloned().collect();
        s.removed_triggers = tb.difference(&ta).cloned().collect();
    }
    let after_heads: BTreeSet<String> = headings(&a).into_iter().collect();
    s.removed_headings = headings(&b)
        .into_iter()
        .filter(|h| !after_heads.contains(h))
        .collect();
    s
}

/// The judgment: does this set of changes need context, and why (or why not)?
fn judge(shapes: &[(&Edit, Shape)]) -> (bool, String) {
    let mut why: Vec<String> = Vec::new();
    for (e, s) in shapes {
        if s.generated || s.formatting_only {
            continue;
        }
        if !s.routing_keys.is_empty() {
            why.push(format!(
                "routing fields change in {} ({})",
                e.path,
                s.routing_keys.join(", ")
            ));
        } else if s.deleted {
            why.push(format!("{} is removed", e.path));
        } else if !s.removed_headings.is_empty() {
            why.push(format!("{} loses a heading others may point at", e.path));
        } else if s.changed_lines > SMALL && !s.created {
            why.push(format!("{} changes {} lines", e.path, s.changed_lines));
        }
    }
    if why.is_empty() {
        let kinds: BTreeSet<&str> = shapes
            .iter()
            .map(|(_, s)| {
                if s.generated {
                    "regenerated files"
                } else if s.formatting_only {
                    "formatting only"
                } else if s.created {
                    "new files that nothing points at yet"
                } else {
                    "small edits that touch no routing field and remove no heading"
                }
            })
            .collect();
        let kinds: Vec<&str> = kinds.into_iter().collect();
        (false, format!("no context needed: {}", kinds.join("; ")))
    } else {
        (true, why.join("; "))
    }
}

/// Builds the review context for a proposal's changes against the workspace they apply to.
pub fn context(root: &Path, edits: &[Edit]) -> ReviewContext {
    let shapes: Vec<(&Edit, Shape)> = edits.iter().map(|e| (e, shape(e))).collect();
    let (needed, reason) = judge(&shapes);
    let mut parts = Vec::new();
    if !needed {
        return ReviewContext {
            needed,
            reason,
            parts,
        };
    }

    // Routing impact.
    let routing: Vec<&(&Edit, Shape)> = shapes
        .iter()
        .filter(|(_, s)| !s.routing_keys.is_empty())
        .collect();
    if !routing.is_empty() {
        let router = Router::load(root);
        let views = router.skill_views();
        let cases = std::fs::read_to_string(root.join(suite::CASES))
            .ok()
            .and_then(|t| suite::read_cases(&t).ok())
            .unwrap_or_default();
        let noise: Vec<&str> = suite::NOISE
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        let mut items = Vec::new();
        for (e, s) in &routing {
            let name = s.skill.as_deref().unwrap_or(e.path);
            for t in &s.added_triggers {
                let owners: Vec<&str> = views
                    .iter()
                    .filter(|v| v.name != name && v.triggers.iter().any(|x| normalize(x) == *t))
                    .map(|v| v.name.as_str())
                    .collect();
                if !owners.is_empty() {
                    items.push(format!(
                        "`{t}` (added to {name}) is already a trigger of {}",
                        owners.join(", ")
                    ));
                }
                if let Some(u) = noise.iter().find(|u| term_matches(t, &u.to_lowercase())) {
                    items.push(format!(
                        "`{t}` (added to {name}) fires on an everyday sentence: \u{201c}{u}\u{201d}"
                    ));
                }
            }
            if !s.removed_triggers.is_empty() {
                let after: Vec<String> = {
                    let (fa, _) = frontmatter(&text(e.after));
                    triggers(&fa).into_iter().collect()
                };
                for c in cases
                    .iter()
                    .filter(|c| c.expect_skills.iter().any(|x| x == name))
                {
                    let lowered = c.utterance.to_lowercase();
                    let reached_by_removed =
                        s.removed_triggers.iter().any(|t| term_matches(t, &lowered));
                    let still = after.iter().any(|t| term_matches(t, &lowered));
                    if reached_by_removed && !still {
                        items.push(format!(
                            "routing case `{}` stops reaching {name}: \u{201c}{}\u{201d}",
                            c.id, c.utterance
                        ));
                    }
                }
                if after.is_empty() {
                    items.push(format!("{name} is left with no trigger of its own: reached only through its hub's prose"));
                }
            }
            for k in &s.routing_keys {
                if !matches!(k.as_str(), "triggers") {
                    items.push(format!("{name}: `{k}` changes, so its load chain or area changes once the registry is rebuilt"));
                }
            }
        }
        if items.is_empty() {
            items.push("trigger changes collide with no other skill, fire on no everyday sentence and drop none of the owner's cases".to_owned());
        }
        items.truncate(CAP);
        parts.push(Part {
            title: "Routing impact".to_owned(),
            items,
        });
    }

    // What points at removed headings or files, and the notes that govern the skills changed.
    let pointing: Vec<&(&Edit, Shape)> = shapes
        .iter()
        .filter(|(_, s)| s.deleted || !s.removed_headings.is_empty())
        .collect();
    let named: Vec<&str> = shapes
        .iter()
        .filter_map(|(_, s)| s.skill.as_deref())
        .collect();
    if !pointing.is_empty() || !named.is_empty() {
        let notes = markdown_files(root);
        let changed: BTreeSet<&str> = edits.iter().map(|e| e.path).collect();
        let mut referrers = Vec::new();
        for (e, s) in &pointing {
            let stem = s.skill.clone().unwrap_or_else(|| {
                Path::new(e.path)
                    .file_stem()
                    .map(|x| x.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
            for (rel, t) in &notes {
                if changed.contains(rel.as_str()) {
                    continue;
                }
                let lower = t.to_lowercase();
                let links_file = lower.contains(&format!("[[{}", stem.to_lowercase()))
                    || lower.contains(&e.path.to_lowercase());
                let hit = if s.deleted {
                    links_file.then(|| format!("{rel} links to {}", e.path))
                } else {
                    s.removed_headings
                        .iter()
                        .find(|h| links_file && lower.contains(&format!("#{}", slug(h))))
                        .map(|h| format!("{rel} links to \u{201c}{h}\u{201d} in {}", e.path))
                };
                if let Some(h) = hit {
                    referrers.push(h);
                }
            }
        }
        if !referrers.is_empty() {
            referrers.truncate(CAP);
            parts.push(Part {
                title: "What points at removed text".to_owned(),
                items: referrers,
            });
        }
        let mut governing = Vec::new();
        for (rel, t) in &notes {
            let lower = t.to_lowercase();
            let decision = rel.contains("decision") || lower.contains("\ntype: decision");
            if decision
                && named.iter().any(|n| {
                    lower.contains(&format!("[[{n}]]")) || lower.contains(&format!("`{n}`"))
                })
            {
                governing.push(rel.clone());
            }
        }
        if !governing.is_empty() {
            governing.truncate(CAP);
            parts.push(Part {
                title: "Decisions that name it".to_owned(),
                items: governing,
            });
        }
    }

    // Recent commits to the same files (a git workspace only).
    let mut recent = Vec::new();
    for (e, s) in &shapes {
        if s.generated || s.created {
            continue;
        }
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "log",
                "-3",
                "--since=14.days",
                "--date=short",
                "--format=%h %ad %s",
                "--",
                e.path,
            ])
            .output();
        if let Ok(o) = out
            && o.status.success()
        {
            for line in String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|l| !l.is_empty())
            {
                recent.push(format!("{}: {line}", e.path));
            }
        }
    }
    if !recent.is_empty() {
        recent.truncate(CAP);
        parts.push(Part {
            title: "Recent commits to these files".to_owned(),
            items: recent,
        });
    }
    ReviewContext {
        needed,
        reason,
        parts,
    }
}

impl ReviewContext {
    /// The context as lines for a terminal, above a diff.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!("Review context: {}", self.reason)];
        for p in &self.parts {
            out.push(format!("  {}:", p.title));
            out.extend(p.items.iter().map(|i| format!("    · {i}")));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit<'a>(path: &'a str, before: &'a str, after: &'a str) -> Edit<'a> {
        Edit {
            path,
            before: before.as_bytes(),
            after: after.as_bytes(),
        }
    }

    #[test]
    fn small_generated_and_formatting_changes_need_none() {
        let dir = tempfile::tempdir().unwrap();
        let typo = edit(
            "notes/a.md",
            "# A\n\nThe cat sat.\n",
            "# A\n\nThe cat sits.\n",
        );
        let c = context(dir.path(), &[typo]);
        assert!(!c.needed && c.reason.contains("small edits"), "{c:?}");
        let regen = edit("03-skills/skills.registry.json", "{}", "{\"skills\": {}}");
        let spaces = edit("notes/b.md", "One  two\n", "One two\n");
        let c = context(dir.path(), &[regen, spaces]);
        assert!(
            !c.needed && c.reason.contains("regenerated") && c.reason.contains("formatting"),
            "{c:?}"
        );
    }

    #[test]
    fn a_routing_change_brings_its_impact() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("03-skills")).unwrap();
        std::fs::create_dir_all(r.join("02-shared-references")).unwrap();
        std::fs::write(
            r.join("03-skills/skills.registry.json"),
            r#"{"skills": {"glaze": {"tier": "spoke", "triggers": ["kiln"]}, "fire": {"tier": "spoke", "triggers": ["kiln schedule"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            r.join(suite::CASES),
            r#"{"id": "cone", "utterance": "What cone for this kiln glaze?", "expect_skills": ["glaze"]}"#,
        )
        .unwrap();
        let before = "---\nname: glaze\ntriggers: [kiln]\n---\n\n# Glaze\n";
        let after = "---\nname: glaze\ntriggers: [kiln schedule, lunch]\n---\n\n# Glaze\n";
        let c = context(r, &[edit("03-skills/glaze/SKILL.md", before, after)]);
        assert!(
            c.needed && c.reason.contains("routing fields change"),
            "{c:?}"
        );
        let items = &c
            .parts
            .iter()
            .find(|p| p.title == "Routing impact")
            .unwrap()
            .items;
        assert!(
            items
                .iter()
                .any(|i| i.contains("already a trigger of fire")),
            "{items:?}"
        );
        assert!(
            items
                .iter()
                .any(|i| i.contains("`lunch`") && i.contains("everyday")),
            "{items:?}"
        );
        assert!(
            items
                .iter()
                .any(|i| i.contains("routing case `cone` stops reaching glaze")),
            "{items:?}"
        );
    }

    #[test]
    fn a_removed_heading_shows_what_points_at_it() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("notes")).unwrap();
        std::fs::write(r.join("notes/index.md"), "See [[guide#firing-schedule]].\n").unwrap();
        let before = "# Guide\n\n## Firing schedule\n\nSlow.\n";
        let after = "# Guide\n";
        let c = context(r, &[edit("notes/guide.md", before, after)]);
        assert!(c.needed, "{c:?}");
        let p = c
            .parts
            .iter()
            .find(|p| p.title == "What points at removed text")
            .unwrap();
        assert_eq!(
            p.items,
            ["notes/index.md links to \u{201c}Firing schedule\u{201d} in notes/guide.md"]
        );
    }
}
