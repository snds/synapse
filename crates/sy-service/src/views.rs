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
            Some(Project {
                path: f.path.clone(),
                title,
                fields: sy_check::facts::baton_fields(&text),
                modified,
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
