//! The facts engine (model v1 §7, Stage 1 item 7): a fact is `<node-id>.<field>`, with one home.
//! - **Homes:** a JSON node's field, a Markdown node's frontmatter field, or a labeled bullet in a
//!   baton's Live handoff section (D57; `- **Next action**: …` is `next_action`).
//! - **Slots** (`sy:fact`) show one value inline; **views** (`sy:view`) are blocks rendered from
//!   `views.json`.
//! - **Checks:** `facts.drift` (a slot that differs from its home), `facts.view-current` (a view
//!   that differs from its definition) and `facts.markers` (markers that break the grammar).
//! - **Impact review:** for a fact, its home, every slot and view that shows it, and the files
//!   that mention its value in plain text.
//!
//! Updates go through the writer as proposals (item 8); nothing here writes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sy_index::FileRow;
use sy_model::markers::{self, Kind};

use crate::{Issue, Severity, Snapshot};

/// Where a fact's value lives, and what it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resolved {
    pub path: String,
    /// `json`, `frontmatter` or `baton`.
    pub home: &'static str,
    pub value: String,
}

/// A baton label as a field name: `Next action` is `next_action`.
pub fn label_key(label: &str) -> String {
    let l = label.trim().to_lowercase();
    match l.as_str() {
        "tl;dr (for future agent)" | "tl;dr" => return "tldr".to_owned(),
        "in-flight / do-not-touch" => return "in_flight".to_owned(),
        _ => {}
    }
    let mut out = String::new();
    for c in l.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

/// The labeled bullets of a baton's Live handoff section, as fields.
pub fn baton_fields(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut inside: Option<usize> = None;
    for line in text.lines() {
        let level = line.chars().take_while(|&c| c == '#').count();
        if level > 0 && line[level..].starts_with(' ') {
            if line.to_lowercase().contains("live handoff") {
                inside = Some(level);
                continue;
            }
            if inside.is_some_and(|l| level <= l) {
                inside = None;
            }
        }
        if inside.is_none() {
            continue;
        }
        let Some(rest) = line.strip_prefix("- **") else {
            continue;
        };
        let Some((label, value)) = rest.split_once("**") else {
            continue;
        };
        let value = value.strip_prefix(':').unwrap_or(value).trim();
        out.insert(label_key(label), value.to_owned());
    }
    out
}

fn as_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Bool(_) | Value::Number(_) => v.to_string(),
        other => other.to_string(),
    }
}

fn dotted<'a>(v: &'a Value, field: &str) -> Option<&'a Value> {
    field.split('.').try_fold(v, |v, k| v.get(k))
}

/// The value of `<node-id>.<field>`, from its home.
pub fn resolve(snap: &Snapshot, node: &str, field: &str) -> Result<Resolved, String> {
    // Only typed files are nodes; an untyped file that copies an ID (a schema example, a fixture)
    // isn't a home.
    let owners: Vec<&FileRow> = snap
        .files
        .iter()
        .filter(|f| f.class == "typed" && f.id.as_deref() == Some(node))
        .collect();
    let file = match owners.as_slice() {
        [one] => *one,
        [] => return Err(format!("no node has the ID {node}")),
        many => return Err(format!("{} nodes share the ID {node}", many.len())),
    };
    if file.path.ends_with(".json") {
        let text =
            std::fs::read_to_string(snap.root.join(&file.path)).map_err(|e| e.to_string())?;
        let json: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        return dotted(&json, field)
            .map(|v| Resolved {
                path: file.path.clone(),
                home: "json",
                value: as_text(v),
            })
            .ok_or_else(|| format!("{} has no field {field}", file.path));
    }
    if let Some(v) = file.frontmatter.as_ref().and_then(|fm| dotted(fm, field)) {
        return Ok(Resolved {
            path: file.path.clone(),
            home: "frontmatter",
            value: as_text(v),
        });
    }
    // A baton field: in the node's own Live handoff section, or in the baton beside it (a
    // project's README carries its ID; its SESSION-STATE.md carries the baton, D57).
    let key = field.strip_prefix("baton.").unwrap_or(field);
    let dir = file.path.rsplit_once('/').map_or("", |(d, _)| d);
    let beside = if dir.is_empty() {
        "SESSION-STATE.md".to_owned()
    } else {
        format!("{dir}/SESSION-STATE.md")
    };
    for path in [file.path.clone(), beside] {
        if let Ok(text) = std::fs::read_to_string(snap.root.join(&path))
            && let Some(value) = baton_fields(&text).remove(key)
        {
            return Ok(Resolved {
                path,
                home: "baton",
                value,
            });
        }
    }
    Err(format!("{} has no field {field}", file.path))
}

/// `views.json`, the view definitions (`schemas/v1/views.schema.json`).
#[derive(Debug, Clone, Deserialize)]
pub struct ViewFile {
    pub views: Vec<ViewDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ViewDef {
    pub id: String,
    pub source: ViewSource,
    #[serde(default)]
    pub sort: Vec<String>,
    pub template: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ViewSource {
    #[serde(rename = "type")]
    pub node_type: String,
    #[serde(default)]
    pub r#where: BTreeMap<String, Value>,
}

/// One node's value for a template field: `path`, `id`, `title`, `baton.<field>` (the baton
/// beside the node), or a frontmatter field.
fn node_field(snap: &Snapshot, f: &FileRow, field: &str) -> String {
    match field {
        "path" => f.path.clone(),
        "id" => f.id.clone().unwrap_or_default(),
        "title" => f.title.clone().unwrap_or_default(),
        _ => {
            if let Some(key) = field.strip_prefix("baton.") {
                let dir = f.path.rsplit_once('/').map_or("", |(d, _)| d);
                let baton = if dir.is_empty() {
                    "SESSION-STATE.md".to_owned()
                } else {
                    format!("{dir}/SESSION-STATE.md")
                };
                return std::fs::read_to_string(snap.root.join(baton))
                    .map(|t| baton_fields(&t).remove(key).unwrap_or_default())
                    .unwrap_or_default();
            }
            f.frontmatter
                .as_ref()
                .and_then(|fm| dotted(fm, field))
                .map(as_text)
                .unwrap_or_default()
        }
    }
}

fn matches_where(f: &FileRow, wanted: &BTreeMap<String, Value>) -> bool {
    wanted.iter().all(|(k, want)| {
        let have = f.frontmatter.as_ref().and_then(|fm| dotted(fm, k));
        match (have, want) {
            (Some(h), Value::Array(options)) => options.contains(h),
            (Some(h), w) => h == w,
            (None, _) => false,
        }
    })
}

/// A view's lines, rendered from its definition.
pub fn render(snap: &Snapshot, def: &ViewDef) -> String {
    let mut nodes: Vec<&FileRow> = snap
        .files
        .iter()
        .filter(|f| {
            f.node_type.as_deref() == Some(def.source.node_type.as_str())
                && matches_where(f, &def.source.r#where)
        })
        .collect();
    nodes.sort_by(|a, b| {
        for key in &def.sort {
            let (desc, field) = key
                .strip_prefix('-')
                .map_or((false, key.as_str()), |k| (true, k));
            let ord = node_field(snap, a, field).cmp(&node_field(snap, b, field));
            let ord = if desc { ord.reverse() } else { ord };
            if ord.is_ne() {
                return ord;
            }
        }
        a.path.cmp(&b.path)
    });
    let placeholder = regex::Regex::new(r"\{([a-z_][a-z0-9_.]*)\}").expect("valid pattern");
    nodes
        .iter()
        .map(|f| {
            placeholder
                .replace_all(&def.template, |c: &regex::Captures| {
                    node_field(snap, f, &c[1])
                })
                .into_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn load_views(snap: &Snapshot, issues: &mut Vec<Issue>) -> BTreeMap<String, ViewDef> {
    let Ok(text) = std::fs::read_to_string(snap.root.join("views.json")) else {
        return BTreeMap::new();
    };
    match serde_json::from_str::<ViewFile>(&text) {
        Ok(v) => v.views.into_iter().map(|d| (d.id.clone(), d)).collect(),
        Err(e) => {
            issues.push(Issue::one(
                "structure.schema",
                Severity::High,
                "frontmatter",
                "views.json",
                format!("views.json can't be read: {e}"),
                "Fix it to match views.schema.json.",
                "edit",
            ));
            BTreeMap::new()
        }
    }
}

/// `facts.markers`, `facts.drift` and `facts.view-current` over every Markdown file.
pub(crate) fn check(snap: &Snapshot, issues: &mut Vec<Issue>) {
    let views = load_views(snap, issues);
    for f in snap.files.iter().filter(|f| f.path.ends_with(".md")) {
        let Ok(text) = std::fs::read_to_string(snap.root.join(&f.path)) else {
            continue;
        };
        if !text.contains("sy:") {
            continue;
        }
        let (regions, problems) = markers::scan(&text);
        for p in problems {
            issues.push(Issue::one(
                "facts.markers",
                Severity::High,
                "frontmatter",
                &f.path,
                format!("Line {}: {}", p.line, p.message),
                "Fix the marker (model §7.1).",
                "edit",
            ));
        }
        let skill = f.node_type.as_deref() == Some("skill");
        if skill && !regions.is_empty() {
            issues.push(Issue::one("facts.markers", Severity::Low, "frontmatter", &f.path,
                "Markers in a skill body: skills are exported to other apps, which show them as text.".to_owned(),
                "Keep facts out of skills, or link to the note that holds them.", "edit"));
        }
        let pinned: Vec<(usize, usize)> = regions
            .iter()
            .filter(|r| r.kind == Kind::Pinned)
            .map(|r| r.whole)
            .collect();
        for r in &regions {
            if pinned.iter().any(|&(a, b)| a < r.whole.0 && r.whole.1 <= b) {
                continue; // history never changes
            }
            let inner = &text[r.inner.0..r.inner.1];
            match &r.kind {
                Kind::Fact { node, field } => match resolve(snap, node, field) {
                    Ok(home) if home.value != inner => issues.push(Issue::one("facts.drift", Severity::Medium, "contradiction", &f.path,
                        format!("Line {}: the slot for {node}.{field} says {inner:?}; its home ({}) says {:?}.", r.line, home.path, home.value),
                        "Update the slot from its home (a proposal through the writer).", "mechanical")),
                    Ok(_) => {}
                    Err(why) => issues.push(Issue::one("facts.drift", Severity::High, "dangling-link", &f.path,
                        format!("Line {}: the slot names {node}.{field}, but {why}.", r.line),
                        "Point the slot at an existing fact, or remove it.", "edit")),
                },
                Kind::View { id } => match views.get(id) {
                    Some(def) => {
                        let want = render(snap, def);
                        if inner.trim_matches('\n') != want {
                            issues.push(Issue::one("facts.view-current", Severity::High, "contradiction", &f.path,
                                format!("Line {}: the view {id} differs from what views.json renders (a hand edit, or a source changed).", r.line),
                                "Regenerate the view, or keep the edit as an override (the writer asks which).", "mechanical"));
                        }
                    }
                    None => issues.push(Issue::one("facts.view-current", Severity::High, "dangling-link", &f.path,
                        format!("Line {}: views.json defines no view {id}.", r.line),
                        "Add the definition, or remove the view's markers.", "edit")),
                },
                Kind::Sealed { .. } | Kind::Pinned => {}
            }
        }
    }
}

/// Where a fact shows up.
#[derive(Debug, Clone, Serialize)]
pub struct Impact {
    pub fact: String,
    pub home: Resolved,
    /// (path, line, the slot's text, matches the home).
    pub slots: Vec<(String, usize, String, bool)>,
    /// (path, line, view id): views whose template reads this field from this node's type.
    pub views: Vec<(String, usize, String)>,
    /// (path, occurrences): plain-text mentions of the value, outside slots and views.
    pub mentions: Vec<(String, usize)>,
}

/// The impact review for one fact: what a change to it would touch.
pub fn impact(snap: &Snapshot, node: &str, field: &str) -> Result<Impact, String> {
    let home = resolve(snap, node, field)?;
    let node_type = snap
        .files
        .iter()
        .find(|f| f.class == "typed" && f.id.as_deref() == Some(node))
        .and_then(|f| f.node_type.clone());
    let mut scratch = Vec::new();
    let views = load_views(snap, &mut scratch);
    let mut out = Impact {
        fact: format!("{node}.{field}"),
        home: home.clone(),
        slots: vec![],
        views: vec![],
        mentions: vec![],
    };
    let value = home.value.trim();
    for f in snap.files.iter().filter(|f| f.path.ends_with(".md")) {
        let Ok(text) = std::fs::read_to_string(snap.root.join(&f.path)) else {
            continue;
        };
        let (regions, _) = markers::scan(&text);
        let mut outside = text.clone();
        for r in regions.iter().rev() {
            match &r.kind {
                Kind::Fact { node: n, field: fl } if n == node && fl == field => {
                    let inner = text[r.inner.0..r.inner.1].to_owned();
                    out.slots
                        .push((f.path.clone(), r.line, inner.clone(), inner == home.value));
                }
                Kind::View { id } => {
                    if let Some(def) = views.get(id)
                        && Some(def.source.node_type.as_str()) == node_type.as_deref()
                        && def.template.contains(&format!("{{{field}}}"))
                    {
                        out.views.push((f.path.clone(), r.line, id.clone()));
                    }
                }
                _ => {}
            }
            outside.replace_range(r.whole.0..r.whole.1, "");
        }
        if value.chars().count() >= 3 && f.path != home.path {
            let n = outside.matches(value).count();
            if n > 0 {
                out.mentions.push((f.path.clone(), n));
            }
        }
    }
    out.slots.sort();
    out.views.sort();
    out.mentions
        .sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baton_labels_become_fields() {
        let t = "# P\n\n### 🤝 Live handoff (the baton)\n\n- **TL;DR (for future agent)**: short.\n- **Next action**: ship it.\n- **In-flight / do-not-touch**: none.\n\n### Environment\n- **Machine**: x\n";
        let f = baton_fields(t);
        assert_eq!(f.get("next_action").map(String::as_str), Some("ship it."));
        assert_eq!(f.get("tldr").map(String::as_str), Some("short."));
        assert_eq!(f.get("in_flight").map(String::as_str), Some("none."));
        assert!(
            !f.contains_key("machine"),
            "outside the Live handoff section"
        );
        assert_eq!(label_key("Current focus"), "current_focus");
    }
}
