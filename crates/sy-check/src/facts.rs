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

/// The byte range of a Live handoff bullet's value (after `**Label**:` and its spaces, to the end
/// of the line), for an update in place.
pub fn baton_value_span(text: &str, key: &str) -> Option<(usize, usize)> {
    let mut inside: Option<usize> = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let line = line.trim_end_matches(['\n', '\r']);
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
        if label_key(label) != key {
            continue;
        }
        let value_at = line.len() - value.len();
        let after_colon = value.strip_prefix(':').unwrap_or(value);
        let lead = after_colon.len() - after_colon.trim_start().len();
        let a = start + value_at + (value.len() - after_colon.len()) + lead;
        let b = start + line.trim_end().len();
        return Some((a, b.max(a)));
    }
    None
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
        let text = sy_model::text::read_to_string_capped(snap.root.join(&file.path))
            .map_err(|e| e.to_string())?;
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
        if let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join(&path))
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

/// Values to render with instead of the ones on disk, keyed by (node ID, field without its
/// `baton.` prefix): how a view shows a fact's new value before the change is written.
pub type Overrides = BTreeMap<(String, String), String>;

/// One node's value for a template field: `path`, `id`, `title`, `baton.<field>` (the baton
/// beside the node), or a frontmatter field.
fn node_field(snap: &Snapshot, f: &FileRow, field: &str, overrides: &Overrides) -> String {
    if let Some(id) = &f.id {
        let key = field.strip_prefix("baton.").unwrap_or(field);
        if let Some(v) = overrides.get(&(id.clone(), key.to_owned())) {
            return v.clone();
        }
    }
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
                return sy_model::text::read_to_string_capped(snap.root.join(baton))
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

fn matches_where(f: &FileRow, wanted: &BTreeMap<String, Value>, overrides: &Overrides) -> bool {
    wanted.iter().all(|(k, want)| {
        let over =
            f.id.as_ref()
                .and_then(|id| overrides.get(&(id.clone(), k.clone())))
                .map(|v| Value::String(v.clone()));
        let have = over
            .as_ref()
            .or_else(|| f.frontmatter.as_ref().and_then(|fm| dotted(fm, k)));
        match (have, want) {
            (Some(h), Value::Array(options)) => options.contains(h),
            (Some(h), w) => h == w,
            (None, _) => false,
        }
    })
}

/// A view's lines, rendered from its definition.
pub fn render(snap: &Snapshot, def: &ViewDef) -> String {
    render_with(snap, def, &Overrides::new())
}

/// A view's lines with some values replaced (see [`Overrides`]).
pub fn render_with(snap: &Snapshot, def: &ViewDef, overrides: &Overrides) -> String {
    let mut nodes: Vec<&FileRow> = snap
        .files
        .iter()
        .filter(|f| {
            f.node_type.as_deref() == Some(def.source.node_type.as_str())
                && matches_where(f, &def.source.r#where, overrides)
        })
        .collect();
    nodes.sort_by(|a, b| {
        for key in &def.sort {
            let (desc, field) = key
                .strip_prefix('-')
                .map_or((false, key.as_str()), |k| (true, k));
            let ord =
                node_field(snap, a, field, overrides).cmp(&node_field(snap, b, field, overrides));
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
                    node_field(snap, f, &c[1], overrides)
                })
                .into_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A view's body against its rendered lines, whatever line ending the file uses.
pub fn view_matches(inner: &str, want: &str) -> bool {
    inner
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim_matches('\n')
        == want
}

/// The view definitions, with an issue when `views.json` can't be read.
pub fn load_views(snap: &Snapshot, issues: &mut Vec<Issue>) -> BTreeMap<String, ViewDef> {
    let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join("views.json")) else {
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
        let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join(&f.path)) else {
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
                        if !view_matches(inner, &want) {
                            issues.push(Issue::one("facts.view-current", Severity::High, "contradiction", &f.path,
                                format!("Line {}: the view {id} differs from what views.json renders (a hand edit, or a source changed).", r.line),
                                "Regenerate the view, or keep the edit as an override (the writer asks which).", "mechanical"));
                        }
                    }
                    // The engine renders these itself, from the project's work list and asks.
                    None if sy_model::markers::ENGINE_VIEWS.contains(&id.as_str()) => {}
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
    /// (path, occurrences): mentions in history, which fact changes never update (model §7.3):
    /// session and archive nodes, decision memories, `## History` sections and `sy:pinned`
    /// regions.
    pub history: Vec<(String, usize)>,
}

/// Splits text into what's live and its `## History` sections: from a `## History` heading to the
/// next heading of level 1 or 2.
fn history_sections(text: &str) -> (String, String) {
    let (mut live, mut past) = (String::new(), String::new());
    let mut in_history = false;
    for line in text.split_inclusive('\n') {
        let heading = line.trim_end();
        if heading.starts_with("# ") || heading.starts_with("## ") {
            in_history =
                heading.starts_with("## ") && heading[3..].trim().eq_ignore_ascii_case("history");
        }
        if in_history {
            past.push_str(line);
        } else {
            live.push_str(line);
        }
    }
    (live, past)
}

/// True when a view uses `field`: its template shows it (`{field}`, or `{baton.field}` for a
/// baton field), or it selects or sorts by it.
fn uses_field(def: &ViewDef, field: &str) -> bool {
    let key = field.strip_prefix("baton.").unwrap_or(field);
    let baton = format!("baton.{key}");
    def.template.contains(&format!("{{{field}}}"))
        || def.template.contains(&format!("{{{baton}}}"))
        || def.source.r#where.contains_key(field)
        || def
            .sort
            .iter()
            .any(|s| [field, baton.as_str()].contains(&s.trim_start_matches('-')))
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
        history: vec![],
    };
    let value = home.value.trim();
    for f in snap.files.iter().filter(|f| f.path.ends_with(".md")) {
        let Ok(text) = sy_model::text::read_to_string_capped(snap.root.join(&f.path)) else {
            continue;
        };
        let (regions, _) = markers::scan(&text);
        let mut outside = text.clone();
        let mut pinned = String::new();
        for r in regions.iter().rev() {
            match &r.kind {
                Kind::Fact { node: n, field: fl } if n == node && fl == field => {
                    let inner = text[r.inner.0..r.inner.1].to_owned();
                    out.slots
                        .push((f.path.clone(), r.line, inner.clone(), inner == home.value));
                }
                Kind::Pinned => pinned.push_str(&text[r.inner.0..r.inner.1]),
                Kind::View { id } => {
                    if let Some(def) = views.get(id)
                        && Some(def.source.node_type.as_str()) == node_type.as_deref()
                        && uses_field(def, field)
                    {
                        out.views.push((f.path.clone(), r.line, id.clone()));
                    }
                }
                _ => {}
            }
            outside.replace_range(r.whole.0..r.whole.1, "");
        }
        if value.chars().count() >= 3 && f.path != home.path {
            let whole_node = matches!(f.node_type.as_deref(), Some("session" | "archive"))
                || f.subtype.as_deref() == Some("decision");
            let (live, past) = if whole_node {
                (String::new(), outside)
            } else {
                history_sections(&outside)
            };
            let n = live.matches(value).count();
            if n > 0 {
                out.mentions.push((f.path.clone(), n));
            }
            let h = past.matches(value).count() + pinned.matches(value).count();
            if h > 0 {
                out.history.push((f.path.clone(), h));
            }
        }
    }
    out.slots.sort();
    out.views.sort();
    out.mentions
        .sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out.history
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
        let (a, b) = baton_value_span(t, "next_action").unwrap();
        assert_eq!(&t[a..b], "ship it.");
        let crlf = t.replace('\n', "\r\n");
        let (a, b) = baton_value_span(&crlf, "tldr").unwrap();
        assert_eq!(&crlf[a..b], "short.");
        assert!(baton_value_span(t, "machine").is_none());
        assert!(view_matches("\r\n- a\r\n- b\r\n", "- a\n- b"));
    }
}
