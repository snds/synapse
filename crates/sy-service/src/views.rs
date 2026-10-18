//! What the screens show, read from the index (Stage 2 items 6–8): the project batons for Home and
//! Projects, the skills for Domains & skills, and the load simulator's route with its token cost.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use sy_index::Index;

/// One project's baton (D57): its Live handoff fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Project {
    /// The baton's path.
    pub path: String,
    /// The project's title: its README's, else the baton's first heading.
    pub title: String,
    /// Live handoff fields by key: `current_focus`, `next_action`, `open_decisions`…
    pub fields: BTreeMap<String, String>,
    /// When the baton last changed, in seconds since 1970.
    #[ts(type = "number")]
    pub modified: u64,
    /// The context profile the baton declares, such as `personal-solo`.
    pub profile: Option<String>,
    /// The persona it belongs to: the profile's first part, such as `personal` (F9).
    pub persona: Option<String>,
}

/// A baton's path, checked: a `SESSION-STATE.md` the index knows, so no other file is read.
pub fn baton(ix: &Index, path: &str) -> Result<String, String> {
    let known = ix
        .files()
        .map_err(|e| e.to_string())?
        .into_iter()
        .any(|f| f.path == path);
    if known && (path == "SESSION-STATE.md" || path.ends_with("/SESSION-STATE.md")) {
        Ok(path.to_owned())
    } else {
        Err(format!("{path}: not a baton in this workspace"))
    }
}

fn first_heading(text: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix("# "))
        .map(|h| h.trim().to_owned())
}

/// Every baton in the workspace, most recently changed first.
pub fn projects(ix: &Index) -> Result<Vec<Project>, String> {
    let root = ix.root().to_path_buf();
    let files = ix.files().map_err(|e| e.to_string())?;
    let titles: BTreeMap<&str, &str> = files
        .iter()
        .filter(|f| f.path.ends_with("README.md"))
        .filter_map(|f| {
            let dir = f.path.rsplit_once('/').map_or("", |(d, _)| d);
            f.title.as_deref().map(|t| (dir, t))
        })
        .collect();
    let mut out: Vec<Project> = files
        .iter()
        .filter(|f| f.path == "SESSION-STATE.md" || f.path.ends_with("/SESSION-STATE.md"))
        .filter_map(|f| {
            let text = sy_model::text::read_to_string_capped(root.join(&f.path)).ok()?;
            let modified = std::fs::metadata(root.join(&f.path))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            let dir = f.path.rsplit_once('/').map_or("", |(d, _)| d);
            let title = titles
                .get(dir)
                .map(|t| (*t).to_owned())
                .or_else(|| first_heading(&text))
                .unwrap_or_else(|| dir.rsplit('/').next().unwrap_or(dir).to_owned());
            let declared = crate::project::persona_of(&text);
            Some(Project {
                path: f.path.clone(),
                title,
                fields: sy_check::facts::baton_fields(&text),
                modified,
                profile: declared.as_ref().map(|d| d.0.clone()),
                persona: declared.map(|d| d.1),
            })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
    Ok(out)
}

/// One skill, as Domains & skills lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Skill {
    pub path: String,
    pub name: String,
    pub description: String,
    pub tier: Option<String>,
    pub hub: Option<String>,
    pub domain: Option<String>,
    pub triggers: usize,
}

/// A frontmatter field, at the top level (today's form) or under `metadata` (model v1).
fn field<'a>(fm: &'a Value, key: &str) -> Option<&'a Value> {
    fm.get(key)
        .or_else(|| fm.get("metadata").and_then(|m| m.get(key)))
}

fn text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => a.first().and_then(Value::as_str).map(str::to_owned),
        _ => None,
    }
}

/// Every skill in the index, by path.
pub fn skills(ix: &Index) -> Result<Vec<Skill>, String> {
    let files = ix.files().map_err(|e| e.to_string())?;
    Ok(files
        .iter()
        .filter(|f| f.node_type.as_deref() == Some("skill"))
        .map(|f| {
            let fm = f.frontmatter.clone().unwrap_or(Value::Null);
            let folder = f.path.rsplit('/').nth(1).unwrap_or("").to_owned();
            let triggers = match field(&fm, "triggers") {
                Some(Value::Array(a)) => a.len(),
                Some(Value::String(s)) => s.split(',').filter(|t| !t.trim().is_empty()).count(),
                _ => 0,
            };
            Skill {
                path: f.path.clone(),
                name: text(fm.get("name")).unwrap_or(folder),
                description: text(fm.get("description")).unwrap_or_default(),
                tier: text(field(&fm, "tier")),
                hub: text(field(&fm, "hub")),
                domain: text(field(&fm, "domain")),
                triggers,
            }
        })
        .collect())
}

/// One file, as the Library's tree lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Entry {
    pub path: String,
    pub title: Option<String>,
    pub node_type: Option<String>,
    /// `typed`, `excluded` or `unknown`.
    pub class: String,
    #[ts(type = "number")]
    pub size: u64,
}

/// Every indexed file, by path.
pub fn entries(ix: &Index) -> Result<Vec<Entry>, String> {
    Ok(ix
        .files()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|f| Entry {
            path: f.path,
            title: f.title,
            node_type: f.node_type,
            class: f.class,
            size: f.size,
        })
        .collect())
}

/// A file that links to another, or names it in a frontmatter field.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Backlink {
    pub source: String,
    /// `link`, `embed`, or a frontmatter edge kind such as `hub`.
    pub kind: String,
    /// The field or link that declares it.
    pub origin: String,
}

/// `a/b/../c` → `a/c`; None when it climbs out of the workspace.
fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// The names a link can use for a file: its path with or without `.md`, its base name, its
/// skill folder for a `SKILL.md`, and its node ID.
fn names_of(rel: &str, id: Option<&str>) -> Vec<String> {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    let mut names = vec![rel.to_owned(), file.to_owned()];
    if let Some(stem) = file.strip_suffix(".md") {
        names.push(stem.to_owned());
        names.push(rel.trim_end_matches(".md").to_owned());
    }
    if file == "SKILL.md"
        && let Some(folder) = rel.rsplit('/').nth(1)
    {
        names.push(folder.to_owned());
    }
    names.extend(id.map(str::to_owned));
    names
}

/// Every file that links to `rel` or names it in a field, by source.
pub fn backlinks(ix: &Index, rel: &str) -> Result<Vec<Backlink>, String> {
    let files = ix.files().map_err(|e| e.to_string())?;
    let id = files
        .iter()
        .find(|f| f.path == rel)
        .and_then(|f| f.id.clone());
    let names = names_of(rel, id.as_deref());
    let mut out: Vec<Backlink> = ix
        .edges()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|e| e.source != rel)
        .filter(|e| {
            let t = e.target.trim_start_matches("./");
            if names.iter().any(|n| n == t) {
                return true;
            }
            // A relative Markdown link, from the source's folder.
            let dir = e.source.rsplit_once('/').map_or("", |(d, _)| d);
            normalize(&format!("{dir}/{t}")).is_some_and(|p| p == rel || format!("{p}.md") == rel)
        })
        .map(|e| Backlink {
            source: e.source,
            kind: e.kind,
            origin: e.origin,
        })
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// One node of the graph (item 10): a typed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct GraphNode {
    /// The file's path, which is also its key in the graph.
    pub path: String,
    pub label: String,
    pub node_type: Option<String>,
    pub tier: Option<String>,
    /// The domain from the frontmatter; else none, and the graph uses the top folder.
    pub domain: Option<String>,
    pub area: Option<String>,
    /// The hub's path, for a spoke.
    pub hub: Option<String>,
    /// When the file last changed, in seconds since 1970.
    #[ts(type = "number")]
    pub modified: u64,
    /// The checks' issues that name this file.
    pub issues: usize,
}

/// One edge: a link in the text, or a relation in the frontmatter, between two typed files.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    /// `link`, `embed`, or a frontmatter edge kind such as `hub` or `prerequisite`.
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    /// Edges whose target names no typed file (dangling links are the checks' business).
    pub unresolved: usize,
}

/// The workspace as a graph: typed files, and the links and relations between them, each target
/// resolved to a file by the names a link can use.
pub fn graph(ix: &Index, issues: &[sy_check::Issue]) -> Result<Graph, String> {
    let root = ix.root().to_path_buf();
    let files: Vec<_> = ix
        .files()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|f| f.class == "typed")
        .collect();
    // Every name a file answers to; the first file to claim a name keeps it.
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for f in &files {
        for n in names_of(&f.path, f.id.as_deref()) {
            names.entry(n).or_insert_with(|| f.path.clone());
        }
    }
    let resolve = |source: &str, target: &str| -> Option<String> {
        let t = target.trim_start_matches("./");
        if let Some(p) = names.get(t) {
            return Some(p.clone());
        }
        let dir = source.rsplit_once('/').map_or("", |(d, _)| d);
        let p = normalize(&format!("{dir}/{t}"))?;
        names
            .get(&p)
            .or_else(|| names.get(&format!("{p}.md")))
            .cloned()
    };
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for i in issues {
        for n in &i.nodes {
            *counts.entry(n.as_str()).or_default() += 1;
        }
    }
    let nodes = files
        .iter()
        .map(|f| {
            let fm = f.frontmatter.clone().unwrap_or(Value::Null);
            let modified = std::fs::metadata(root.join(&f.path))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            GraphNode {
                path: f.path.clone(),
                label: text(fm.get("name"))
                    .or_else(|| f.title.clone())
                    .unwrap_or_else(|| f.path.rsplit('/').next().unwrap_or(&f.path).to_owned()),
                node_type: f.node_type.clone(),
                tier: text(field(&fm, "tier")),
                domain: text(field(&fm, "domain")),
                area: text(field(&fm, "area")),
                hub: text(field(&fm, "hub")).and_then(|h| resolve(&f.path, &h)),
                modified,
                issues: counts.get(f.path.as_str()).copied().unwrap_or(0),
            }
        })
        .collect();
    let mut unresolved = 0;
    let mut edges: Vec<GraphEdge> = Vec::new();
    for e in ix.edges().map_err(|e| e.to_string())? {
        match resolve(&e.source, &e.target) {
            Some(target) if target != e.source && names.contains_key(&e.source) => {
                edges.push(GraphEdge {
                    source: e.source,
                    target,
                    kind: e.kind,
                });
            }
            Some(_) => {}
            None => unresolved += 1,
        }
    }
    edges.sort();
    edges.dedup();
    Ok(Graph {
        nodes,
        edges,
        unresolved,
    })
}

/// `workspace-harness.py`'s estimate without `tiktoken`: bytes / 4, rounded as Python rounds
/// (an exact half goes to the even number).
pub fn est_tokens(bytes: usize) -> usize {
    let (q, r) = (bytes / 4, bytes % 4);
    match r {
        0 | 1 => q,
        3 => q + 1,
        _ => q + (q % 2),
    }
}

/// The load simulator: a request's route, with each loaded file's token estimate and the total.
pub fn simulate(router: &sy_route::Router, root: &std::path::Path, request: &str) -> Value {
    let route = router.route(request);
    let files: Vec<Value> = route
        .load_set
        .paths
        .iter()
        .map(|p| {
            let bytes = std::fs::metadata(root.join(p)).map_or(0, |m| m.len() as usize);
            serde_json::json!({"path": p, "tokens": est_tokens(bytes)})
        })
        .collect();
    let total: usize = files
        .iter()
        .filter_map(|f| f["tokens"].as_u64())
        .sum::<u64>() as usize;
    serde_json::json!({"route": route, "files": files, "tokens": total, "estimator": "bytes/4"})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_round_as_python_does() {
        // Python: round(n / 4) with ties to even.
        for (bytes, want) in [
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 1),
            (4, 1),
            (6, 2),
            (10, 2),
            (14, 4),
            (4000, 1000),
        ] {
            assert_eq!(est_tokens(bytes), want, "{bytes}");
        }
    }

    #[test]
    fn batons_and_skills_from_the_index() {
        let ws = tempfile::tempdir().unwrap();
        let r = ws.path();
        let write = |rel: &str, t: &str| {
            let p = r.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        write(
            "07-projects/01-a/README.md",
            "---\ntitle: Alpha\n---\n# Alpha\n",
        );
        write(
            "07-projects/01-a/SESSION-STATE.md",
            "# A\n\n### Live handoff\n- **Next action**: ship it.\n",
        );
        write(
            "03-skills/good/SKILL.md",
            "---\nname: good\ndescription: Does a thing.\ntier: hub\ntriggers: [a, b]\n---\n",
        );
        write(
            "03-skills/v1/SKILL.md",
            "---\nname: v1\ndescription: Newer.\nmetadata:\n  tier: spoke\n  hub: good\n---\n",
        );
        write("notes/n.md", "See [[good]] and [[elsewhere]].\n");
        write(
            "notes/m.md",
            "See [the skill](../03-skills/good/SKILL.md).\n",
        );
        write(
            "07-projects/01-a/plan.md",
            "Uses [the skill](../../03-skills/good/SKILL.md) and [[nowhere]].\n",
        );
        let layout = sy_model::layout::Layout::from_json(crate::settings::DEFAULT_LAYOUT).unwrap();
        let mut ix = Index::open_in_memory(r, layout).unwrap();
        ix.refresh().unwrap();
        let p = projects(&ix).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].title, "Alpha");
        assert_eq!(p[0].fields["next_action"], "ship it.");
        let back = backlinks(&ix, "03-skills/good/SKILL.md").unwrap();
        let has = |src: &str, kind: &str| back.iter().any(|b| b.source == src && b.kind == kind);
        assert!(has("03-skills/v1/SKILL.md", "hub"), "{back:?}");
        assert!(has("notes/n.md", "link"), "a wikilink");
        assert!(has("notes/m.md", "link"), "a relative link");
        assert!(back.iter().all(|b| b.source != "03-skills/good/SKILL.md"));
        assert!(backlinks(&ix, "notes/n.md").unwrap().is_empty());
        let g = graph(&ix, &[]).unwrap();
        let has = |a: &str, b: &str, k: &str| {
            g.edges
                .iter()
                .any(|e| e.source == a && e.target == b && e.kind == k)
        };
        assert!(
            has("03-skills/v1/SKILL.md", "03-skills/good/SKILL.md", "hub"),
            "{:?}",
            g.edges
        );
        assert!(
            has(
                "07-projects/01-a/plan.md",
                "03-skills/good/SKILL.md",
                "link"
            ),
            "a relative link, from a typed file"
        );
        assert!(
            g.edges.iter().all(|e| !e.source.starts_with("notes/")),
            "untyped files aren't nodes"
        );
        assert!(g.unresolved >= 1, "[[nowhere]] names no file");
        let v1 = g
            .nodes
            .iter()
            .find(|n| n.path == "03-skills/v1/SKILL.md")
            .unwrap();
        assert_eq!(
            (v1.label.as_str(), v1.tier.as_deref(), v1.hub.as_deref()),
            ("v1", Some("spoke"), Some("03-skills/good/SKILL.md"))
        );
        let e = entries(&ix).unwrap();
        assert!(e.iter().any(|f| f.path == "03-skills/good/SKILL.md"));
        let s = skills(&ix).unwrap();
        let good = s.iter().find(|k| k.name == "good").unwrap();
        assert_eq!((good.tier.as_deref(), good.triggers), (Some("hub"), 2));
        let v1 = s.iter().find(|k| k.name == "v1").unwrap();
        assert_eq!(
            (v1.tier.as_deref(), v1.hub.as_deref()),
            (Some("spoke"), Some("good"))
        );
    }
}
