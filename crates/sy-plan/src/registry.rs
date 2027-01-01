//! `03-skills/skills.registry.json` rebuilt from each skill's frontmatter (F4, the work-workspace
//! test of 2026-11-23). Create writes the registry once; before this, editing a skill's triggers
//! left the registry stale and the router kept the old ones with no warning.
//!
//! A skill that names no triggers and has no hub, as one copied from a library does, gets phrases
//! from its own name and description here, and its file is left as it came ([`crate::phrases`]).
//!
//! The registry here is Create's shape: `skills` (name → triggers, tier, description, hub) and
//! `load_chains` (name → hub then the skill). A workspace whose registry names its own generator
//! (`generated_from`, as the reference workspace's does) is left to that generator.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Map, Value, json};
use sy_write::proposal::Change;

pub const REGISTRY: &str = "03-skills/skills.registry.json";

/// One skill as the registry records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub triggers: Vec<String>,
    pub tier: String,
    pub hub: Option<String>,
    pub description: String,
}

/// Triggers as Create writes them (one comma-separated string) or as a YAML list.
fn list(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => s
            .split(',')
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .collect(),
        Value::Array(a) => a
            .iter()
            .filter_map(Value::as_str)
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// A skill's entry from its `SKILL.md`: the Agent Skills fields on top, the rest under `metadata`
/// (or on top, for a skill written by hand). None when the file has no readable frontmatter.
pub fn entry(folder: &str, text: &str) -> Option<Entry> {
    let sy_index::parse::Frontmatter::Ok(fm) = sy_index::parse::frontmatter_of(text) else {
        return None;
    };
    let meta = |k: &str| {
        fm.get("metadata")
            .and_then(|m| {
                // A key with its workspace's prefix (`x.tier`) is that key.
                m.get(k).or_else(|| {
                    let named = |n: &str| n.rsplit_once('.').is_some_and(|(_, last)| last == k);
                    m.as_object()?
                        .iter()
                        .find(|(n, _)| named(n))
                        .map(|(_, v)| v)
                })
            })
            .or_else(|| fm.get(k))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let text_of = |v: Value| v.as_str().map(str::to_owned);
    let name = text_of(fm.get("name").cloned().unwrap_or(Value::Null))
        .unwrap_or_else(|| folder.to_owned());
    // `hub: "true"` says the skill is a hub; it names no parent (as the index reads it).
    let hub = Some(meta("hub"))
        .filter(|h| !sy_index::parse::is_flag(h))
        .and_then(text_of)
        .filter(|h| !h.is_empty() && *h != name);
    Some(Entry {
        triggers: list(&meta("triggers")),
        tier: text_of(meta("tier"))
            .unwrap_or_else(|| if hub.is_some() { "spoke" } else { "hub" }.to_owned()),
        description: text_of(fm.get("description").cloned().unwrap_or(Value::Null))
            .unwrap_or_default(),
        hub,
        name,
    })
}

/// The entries with trigger phrases for each skill that has none and no hub to lead to it (most
/// skills copied from a library): made from its own words ([`crate::phrases`]). Triggers a person
/// or a skill wrote are never changed, and win: a phrase one skill has is given to no other. In
/// name order, so the answer is the same whatever order the entries come in.
pub(crate) fn findable(entries: &[Entry]) -> Vec<Entry> {
    let mut taken: BTreeSet<String> = entries
        .iter()
        .flat_map(|e| e.triggers.iter().map(|t| t.to_lowercase()))
        .collect();
    let mut out = entries.to_vec();
    let mut bare: Vec<&mut Entry> = out
        .iter_mut()
        .filter(|e| e.triggers.is_empty() && e.hub.is_none())
        .collect();
    bare.sort_by(|a, b| a.name.cmp(&b.name));
    for e in bare {
        e.triggers = crate::phrases::from_own_words(&e.name, &e.description, &taken);
        taken.extend(e.triggers.iter().cloned());
    }
    out
}

/// A skill's line in the skills index.
pub(crate) fn index_line(e: &Entry) -> String {
    format!(
        "- [{0}]({0}/SKILL.md) — {1}\n",
        e.name,
        one_line(&e.description)
    )
}

/// A skill's line in the paste pack: the phrases that call for it, when it has any.
pub(crate) fn pack_line(e: &Entry) -> String {
    let phrases = if e.triggers.is_empty() {
        String::new()
    } else {
        format!(" ({})", e.triggers.join(", "))
    };
    format!("- **{}**{phrases}: {}\n", e.name, one_line(&e.description))
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The registry for these entries, in their order. A skill with no triggers and no hub gets
/// phrases from its own words.
pub fn render(entries: &[Entry]) -> Value {
    let mut skills = Map::new();
    let mut chains = Map::new();
    for e in &findable(entries) {
        let mut rec = json!({"triggers": e.triggers, "tier": e.tier, "description": e.description});
        let chain = match &e.hub {
            Some(h) => {
                rec["hub"] = json!(h);
                vec![h.clone(), e.name.clone()]
            }
            None => vec![e.name.clone()],
        };
        skills.insert(e.name.clone(), rec);
        chains.insert(e.name.clone(), json!(chain));
    }
    json!({"skills": skills, "load_chains": chains})
}

/// The registry text, as Create writes it.
pub fn text(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default() + "\n"
}

/// Reads every `03-skills/<folder>/SKILL.md` under `root`, in folder order.
pub fn scan(root: &Path) -> Result<Vec<Entry>, String> {
    let dir = root.join("03-skills");
    let mut folders: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter(|e| e.path().join("SKILL.md").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    let mut out = Vec::new();
    for f in folders {
        let p = dir.join(&f).join("SKILL.md");
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        if let Some(e) = entry(&f, &text) {
            out.push(e);
        }
    }
    Ok(out)
}

/// The registry with one more skill, for the proposal that adds it. None when there's no registry,
/// or another tool builds it.
pub fn with(root: &Path, folder: &str, text: &str) -> Result<Option<Change>, String> {
    let Ok(old) = std::fs::read(root.join(REGISTRY)) else {
        return Ok(None);
    };
    if matches!(plan(root)?, Plan::NotOurs(_)) {
        return Ok(None);
    }
    let mut entries = scan(root)?;
    entries.extend(entry(folder, text));
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    let new = self::text(&render(&entries)).into_bytes();
    Ok(Some(Change::new(REGISTRY, old, new)))
}

/// What rebuilding would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// The registry already matches the skills.
    Current,
    /// The new text, and the skills whose records change (added, removed or edited).
    Stale { text: String, changed: Vec<String> },
    /// Another generator owns this registry.
    NotOurs(String),
}

/// Compares the registry with the skills' frontmatter.
pub fn plan(root: &Path) -> Result<Plan, String> {
    let old: Option<Value> = std::fs::read_to_string(root.join(REGISTRY))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    // Only Create's shape is rebuilt here: `skills` and `load_chains` and nothing else. A wsx
    // registry or a generator's own fields mean another tool owns the file.
    if let Some(o) = old.as_ref().and_then(Value::as_object)
        && o.get("generated_from").is_none()
        && o.keys().any(|k| k != "skills" && k != "load_chains")
    {
        return Ok(Plan::NotOurs(format!(
            "{REGISTRY} isn't in the shape Synapse writes (it has {}); the tool that made it rebuilds it",
            o.keys().cloned().collect::<Vec<_>>().join(", ")
        )));
    }
    if let Some(g) = old.as_ref().and_then(|o| o.get("generated_from")) {
        return Ok(Plan::NotOurs(format!(
            "{REGISTRY} is built by the workspace's own generator ({}); run that instead",
            g.as_str().map_or_else(|| g.to_string(), str::to_owned)
        )));
    }
    let new = render(&scan(root)?);
    let records = |v: Option<&Value>| -> Map<String, Value> {
        v.and_then(|v| v.get("skills"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let (was, now) = (records(old.as_ref()), records(Some(&new)));
    let mut changed: Vec<String> = now
        .iter()
        .filter(|(k, v)| was.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .chain(was.keys().filter(|k| !now.contains_key(*k)).cloned())
        .collect();
    changed.sort();
    changed.dedup();
    let chains_differ = old.as_ref().and_then(|o| o.get("load_chains")) != new.get("load_chains");
    if changed.is_empty() && !chains_differ && old.is_some() {
        return Ok(Plan::Current);
    }
    Ok(Plan::Stale {
        text: text(&new),
        changed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let skill = |name: &str, fm: &str| {
            let p = d.path().join(format!("03-skills/{name}/SKILL.md"));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, format!("---\nname: {name}\n{fm}---\n\n# x\n")).unwrap();
        };
        skill(
            "lead-qa",
            "description: \"Quality.\"\nmetadata:\n  tier: hub\n  triggers: \"qa, testing\"\n",
        );
        skill(
            "qa-review",
            "description: Reviews.\nmetadata:\n  hub: lead-qa\n  triggers: [review, regression]\n",
        );
        d
    }

    #[test]
    fn f4_builds_from_frontmatter_then_reports_current_then_stale_after_an_edit() {
        let d = ws();
        let Plan::Stale { text, .. } = plan(d.path()).unwrap() else {
            panic!("no registry yet is stale")
        };
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            v["skills"]["qa-review"]["triggers"],
            json!(["review", "regression"])
        );
        assert_eq!(v["skills"]["qa-review"]["tier"], "spoke");
        assert_eq!(
            v["load_chains"]["qa-review"],
            json!(["lead-qa", "qa-review"])
        );
        std::fs::write(d.path().join(REGISTRY), &text).unwrap();
        assert_eq!(plan(d.path()).unwrap(), Plan::Current);
        let p = d.path().join("03-skills/lead-qa/SKILL.md");
        let t = std::fs::read_to_string(&p)
            .unwrap()
            .replace("qa, testing", "qa, testing, test plan");
        std::fs::write(&p, t).unwrap();
        let Plan::Stale { changed, .. } = plan(d.path()).unwrap() else {
            panic!("an edited trigger makes it stale")
        };
        assert_eq!(changed, ["lead-qa"]);
    }

    #[test]
    fn a_hub_flag_is_not_a_parent_skill() {
        for flag in ["\"true\"", "\"false\"", "\"True\"", "true"] {
            for fm in [
                format!("hub: {flag}\n"),
                format!("metadata:\n  hub: {flag}\n"),
            ] {
                let text = format!("---\nname: lead-qa\ndescription: Quality.\n{fm}---\n");
                let e = entry("lead-qa", &text).unwrap();
                assert_eq!((e.hub.as_deref(), e.tier.as_str()), (None, "hub"), "{fm}");
                let v = render(&[e]);
                assert_eq!(v["load_chains"]["lead-qa"], json!(["lead-qa"]), "{fm}");
            }
        }
        let text = "---\nname: qa-review\nmetadata:\n  hub: \"lead-qa\"\n---\n";
        let e = entry("qa-review", text).unwrap();
        assert_eq!(
            (e.hub.as_deref(), e.tier.as_str()),
            (Some("lead-qa"), "spoke")
        );
    }

    #[test]
    fn a_skill_with_no_triggers_and_no_hub_gets_phrases_nobody_else_has() {
        let e = |name: &str, hub: Option<&str>, triggers: &[&str]| Entry {
            name: name.to_owned(),
            triggers: triggers.iter().map(|t| (*t).to_owned()).collect(),
            tier: "cross-cutting".to_owned(),
            hub: hub.map(str::to_owned),
            description: "Trigger with \"close the books\".".to_owned(),
        };
        let mut entries = vec![
            e("month-end", None, &[]),
            e("close-month", None, &[]),
            e("tokens", None, &["Month End"]),
            e("token-audit", Some("tokens"), &[]),
        ];
        let v = render(&entries);
        let of = |n: &str| v["skills"][n]["triggers"].clone();
        assert_eq!(of("close-month"), json!(["close month", "close the books"]));
        // Its name is another skill's trigger, and the quoted phrase went to the first by name.
        assert_eq!(of("month-end"), json!([]));
        assert_eq!(of("tokens"), json!(["Month End"]));
        // Its hub leads to it.
        assert_eq!(of("token-audit"), json!([]));
        entries.reverse();
        assert_eq!(render(&entries), v);
    }

    #[test]
    fn a_registry_another_tool_made_is_left_to_it() {
        let d = ws();
        std::fs::write(
            d.path().join(REGISTRY),
            r#"{"generated_from": "09-tools/build-registry.py", "skills": {}}"#,
        )
        .unwrap();
        assert!(matches!(plan(d.path()).unwrap(), Plan::NotOurs(_)));
        std::fs::write(d.path().join(REGISTRY), r#"{"version": 2, "skills": []}"#).unwrap();
        assert!(matches!(plan(d.path()).unwrap(), Plan::NotOurs(_)));
    }

    #[test]
    fn a_created_workspace_starts_with_a_current_registry() {
        let spec: crate::create::Spec = serde_json::from_value(json!({
            "id": "t", "name": "Test Person", "handle": "tp",
            "skills": [
                {"name": "lead-qa", "kind": "hub", "level": "advanced", "desc": "Quality, said \"well\".", "triggers": "qa, testing"},
                {"name": "qa-review", "kind": "spoke", "hub": "lead-qa", "level": "advanced", "desc": "Reviews.", "triggers": "review"}
            ]
        }))
        .unwrap();
        let plan_files = crate::create::build(&spec, "2026-11-23").unwrap();
        let d = tempfile::tempdir().unwrap();
        for f in &plan_files.files {
            if let crate::Content::Text { text } = &f.content {
                let p = d.path().join(&f.path);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, text).unwrap();
            }
        }
        assert_eq!(plan(d.path()).unwrap(), Plan::Current);
    }
}
