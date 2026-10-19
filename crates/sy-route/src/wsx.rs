//! wsx's router (Stage 3 item 8, toward C12): what `wsx loadset`, and the
//! `09-tools/skill-loadset.py` every wsx workspace carries, answer, so the engine routes a wsx
//! workspace the way it routes itself.
//!
//! - **Skills:** each `<skills>/<folder>/SKILL.md`, folders in name order, where `<skills>` is
//!   `03-skills/` (the numbered layout) or `skills/` (the flat one).
//! - **Triggers:** the frontmatter's `triggers`, an inline list or a comma string, each trimmed and
//!   lowercased. The frontmatter is read by wsx's own YAML subset (`yamlio.py`), ported here with
//!   its quirks (an empty list item is `None`, which Python's `str` makes `"none"`).
//! - **Matching:** a trigger hits when it's a substring of the trimmed, lowercased request; no word
//!   boundaries, unlike this workspace's router. Hubs first, then the most hits, then the name; at
//!   most eight. No load chains, suggestions or lenses.
//!
//! A workspace routes this way when its `skills.registry.json` lists skills as an array, wsx's
//! shape, rather than the name-keyed object this workspace's registry uses.

use std::path::Path;

use serde_json::{Map, Value};

use crate::LoadSet;

/// How many skills one answer loads at most.
pub const LIMIT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsxSkill {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub triggers: Vec<String>,
}

/// Whether a registry is wsx's: `skills` is a list.
pub fn is_wsx_registry(registry: &Value) -> bool {
    registry.get("skills").is_some_and(Value::is_array)
}

/// The skills folder: numbered, or flat.
fn skills_dir(root: &Path) -> &'static str {
    if root.join("03-skills").is_dir() {
        "03-skills"
    } else {
        "skills"
    }
}

/// Every skill, as `wsx`'s `core.iter_skills` walks them.
pub fn skills(root: &Path) -> Vec<WsxSkill> {
    let dir = skills_dir(root);
    let mut folders: Vec<String> = std::fs::read_dir(root.join(dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir() && e.path().join("SKILL.md").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    folders
        .into_iter()
        .filter_map(|name| {
            let path = format!("{dir}/{name}/SKILL.md");
            let text = std::fs::read_to_string(root.join(&path)).ok()?;
            let fm = frontmatter(&text);
            let kind = match fm.get("kind") {
                None | Some(Value::Null) | Some(Value::Bool(false)) => "spoke".to_owned(),
                Some(Value::String(s)) if s.is_empty() => "spoke".to_owned(),
                Some(Value::Number(n)) if n.as_f64() == Some(0.0) => "spoke".to_owned(),
                Some(v) => py_str(v),
            };
            Some(WsxSkill {
                triggers: triggers(&fm),
                name,
                path,
                kind,
            })
        })
        .collect()
}

/// A skill's triggers, as `core.skill_triggers` normalizes them.
fn triggers(fm: &Map<String, Value>) -> Vec<String> {
    match fm.get("triggers") {
        Some(Value::Array(items)) => items
            .iter()
            .map(|x| py_str(x).trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect(),
        Some(Value::String(s)) => s
            .split(',')
            .map(|x| x.trim().to_lowercase())
            .filter(|x| !x.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Python's `str()` of a parsed scalar.
fn py_str(v: &Value) -> String {
    match v {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The frontmatter, as `core.parse_frontmatter` finds it: after a leading `---`, up to the
/// next line that starts with `---`.
fn frontmatter(text: &str) -> Map<String, Value> {
    if !text.starts_with("---") {
        return Map::new();
    }
    match text.get(3..).and_then(|rest| rest.find("\n---")) {
        Some(end) => match loads(text[3..3 + end].trim_matches('\n')) {
            Value::Object(m) => m,
            _ => Map::new(),
        },
        None => Map::new(),
    }
}

fn parse_scalar(s: &str) -> Value {
    let s = s.trim();
    if s.is_empty() || s == "~" || s.eq_ignore_ascii_case("null") {
        return Value::Null;
    }
    let b = s.as_bytes();
    if s.len() >= 2 && b[0] == b[s.len() - 1] && (b[0] == b'\'' || b[0] == b'"') {
        return Value::String(s[1..s.len() - 1].to_owned());
    }
    match s.to_lowercase().as_str() {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        _ => {}
    }
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit());
    let body = s.strip_prefix('-').unwrap_or(s);
    if digits(body)
        && let Ok(n) = s.parse::<i64>()
    {
        return Value::from(n);
    }
    if let Some((a, c)) = body.split_once('.')
        && digits(a)
        && digits(c)
        && let Ok(f) = s.parse::<f64>()
    {
        return Value::from(f);
    }
    Value::String(s.to_owned())
}

fn parse_flow_list(s: &str) -> Value {
    let inner = s.trim();
    let inner = inner
        .get(1..inner.len().saturating_sub(1))
        .unwrap_or("")
        .trim();
    if inner.is_empty() {
        return Value::Array(Vec::new());
    }
    Value::Array(inner.split(',').map(parse_scalar).collect())
}

/// `yamlio.loads`: nested mappings by indentation, scalars and inline lists.
fn loads(text: &str) -> Value {
    // Each container is a path of keys from the root; the stack holds (indent, path).
    let mut root = Map::new();
    let mut stack: Vec<(isize, Vec<String>)> = vec![(-1, Vec::new())];
    for raw in text.lines() {
        if raw.trim().is_empty() || raw.trim_start().starts_with('#') {
            continue;
        }
        let indent = (raw.len() - raw.trim_start_matches(' ').len()) as isize;
        while stack.len() > 1 && indent <= stack[stack.len() - 1].0 {
            stack.pop();
        }
        let line = raw.trim();
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let (key, val) = (key.trim().to_owned(), val.trim());
        let parent_path = stack[stack.len() - 1].1.clone();
        let Some(parent) = container(&mut root, &parent_path) else {
            continue;
        };
        if val.is_empty() {
            parent.insert(key.clone(), Value::Object(Map::new()));
            let mut path = parent_path;
            path.push(key);
            stack.push((indent, path));
        } else if val.starts_with('[') {
            parent.insert(key, parse_flow_list(val));
        } else {
            parent.insert(key, parse_scalar(val));
        }
    }
    Value::Object(root)
}

fn container<'a>(
    root: &'a mut Map<String, Value>,
    path: &[String],
) -> Option<&'a mut Map<String, Value>> {
    let mut at = root;
    for k in path {
        at = at.get_mut(k)?.as_object_mut()?;
    }
    Some(at)
}

/// What wsx loads for a request.
pub fn load_set(skills: &[WsxSkill], utterance: &str) -> LoadSet {
    let text = utterance.trim().to_lowercase();
    let mut scored: Vec<(&WsxSkill, usize)> = if text.is_empty() {
        Vec::new()
    } else {
        skills
            .iter()
            .filter_map(|s| {
                let n = s
                    .triggers
                    .iter()
                    .filter(|t| !t.is_empty() && text.contains(t.as_str()))
                    .count();
                (n > 0).then_some((s, n))
            })
            .collect()
    };
    scored.sort_by(|(a, an), (b, bn)| {
        let hub = |s: &WsxSkill| if s.kind == "hub" { 0 } else { 1 };
        hub(a)
            .cmp(&hub(b))
            .then(bn.cmp(an))
            .then(a.name.cmp(&b.name))
    });
    scored.truncate(LIMIT);
    let names: Vec<String> = scored.iter().map(|(s, _)| s.name.clone()).collect();
    LoadSet {
        matched: names.clone(),
        load: names,
        paths: scored.iter().map(|(s, _)| s.path.clone()).collect(),
        suggest: Vec::new(),
        lenses: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_yaml_subset_reads_as_wsx_reads_it() {
        let fm = frontmatter(
            "---\nname: a\ntriggers: [User Research, \"plan, study\", ]\nkind: hub\nlevel: 3\nnested:\n  child: x\n---\nbody",
        );
        assert_eq!(fm["kind"], "hub");
        assert_eq!(fm["level"], 3);
        assert_eq!(fm["nested"]["child"], "x");
        // A quoted comma still splits (yamlio splits on every comma), and the empty item is None.
        assert_eq!(
            triggers(&fm),
            ["user research", "\"plan", "study\"", "none"]
        );
        let comma = frontmatter("---\ntriggers: alpha, Beta ,\n---\n");
        assert_eq!(triggers(&comma), ["alpha", "beta"]);
        assert!(frontmatter("no frontmatter").is_empty());
        assert_eq!(parse_scalar("-1.5"), Value::from(-1.5));
        assert_eq!(parse_scalar("'q'"), Value::from("q"));
        assert_eq!(parse_scalar("~"), Value::Null);
    }

    #[test]
    fn hubs_come_first_then_hits_then_names_and_eight_at_most() {
        let sk = |name: &str, kind: &str, t: &[&str]| WsxSkill {
            name: name.to_owned(),
            path: format!("03-skills/{name}/SKILL.md"),
            kind: kind.to_owned(),
            triggers: t.iter().map(|s| (*s).to_owned()).collect(),
        };
        let skills = vec![
            sk("b-spoke", "spoke", &["research", "plan"]),
            sk("a-spoke", "spoke", &["research"]),
            sk("z-hub", "hub", &["study"]),
        ];
        let ls = load_set(&skills, "  Research PLAN for a study ");
        assert_eq!(ls.load, ["z-hub", "b-spoke", "a-spoke"]);
        assert_eq!(ls.paths[0], "03-skills/z-hub/SKILL.md");
        // Substrings count: "ux" is inside "linux".
        let ux = vec![sk("ux", "hub", &["ux"])];
        assert_eq!(load_set(&ux, "a linux box").load, ["ux"]);
        assert!(load_set(&ux, "   ").load.is_empty());
        let many: Vec<WsxSkill> = (0..12)
            .map(|i| sk(&format!("s{i:02}"), "spoke", &["x"]))
            .collect();
        assert_eq!(load_set(&many, "x").load.len(), LIMIT);
    }
}
