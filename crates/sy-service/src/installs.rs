//! The Surface installer, run by the service for Settings → Agent apps (Stage 3 item 12): the
//! writes for one app shown first, then made only as reviewed, each with an install record in the
//! app's data folder (`installs/<app>.json`, backups beside it), and taken out again on request.
//! The writing rules are [`sy_surface::install`]'s.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sy_surface::install::{self, SkillRef};

use crate::api::Shared;

/// Where install records live: the app's data folder, never a workspace.
pub fn dir() -> PathBuf {
    crate::settings::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("installs")
}

/// The workspace's skills by name, for the ones you picked.
fn skills(shared: &Shared, names: &[String]) -> Result<Vec<SkillRef>, String> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let ix = shared.index.lock().map_err(|e| e.to_string())?;
    let files = ix.files().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for n in names {
        let f = files
            .iter()
            .filter(|f| f.node_type.as_deref() == Some("skill") && f.path.ends_with("/SKILL.md"))
            .find(|f| {
                f.frontmatter
                    .as_ref()
                    .and_then(|m| m.get("name"))
                    .and_then(Value::as_str)
                    == Some(n.as_str())
            })
            .ok_or_else(|| format!("no skill named {n} in this workspace"))?;
        let description = f
            .frontmatter
            .as_ref()
            .and_then(|m| m.get("description"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let persona = f
            .frontmatter
            .as_ref()
            .and_then(|m| m.get("persona"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        out.push(SkillRef {
            name: n.clone(),
            description,
            path: f.path.clone(),
            persona,
        });
    }
    Ok(out)
}

fn names(params: &Value, key: &str) -> Vec<String> {
    params
        .get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Plans, installs, uninstalls or lists, with records in `records_dir` and paths under `env`'s home.
pub fn run(
    shared: &Shared,
    method: &str,
    params: &Value,
    env: &sy_surface::Env,
    records_dir: &Path,
    access: Option<&Path>,
) -> Result<Value, String> {
    let catalog = sy_surface::catalog()?;
    let surface = params.get("surface").and_then(Value::as_str);
    let root = shared
        .index
        .lock()
        .map_err(|e| e.to_string())?
        .root()
        .to_path_buf();
    // Each install of an app, tied to its persona (item 14, D203): `surface` may name one
    // (`claude-desktop@work`).
    let instances = match access {
        Some(a) => sy_surface::instances::load(a, &catalog, Some(&root))?,
        None => vec![],
    };
    let instance = match surface {
        Some(s) if s.contains('@') => Some(
            sy_surface::instances::find(&instances, s)
                .ok_or_else(|| format!("no install {s} in instances.toml"))?,
        ),
        _ => None,
    };
    match method {
        "surface_records" => {
            let ids: Vec<String> = match surface {
                Some(s) => vec![s.to_owned()],
                None => catalog
                    .surfaces
                    .iter()
                    .map(|s| s.id.clone())
                    .chain(instances.iter().map(|i| i.id.clone()))
                    .collect(),
            };
            let mut out = serde_json::Map::new();
            for id in ids {
                let records = install::load_records(records_dir, &id);
                if records.is_empty() {
                    continue;
                }
                let reach: Vec<Value> = install::reach(&records)
                    .into_iter()
                    .map(|(p, s)| json!({"path": p, "state": s}))
                    .collect();
                out.insert(id, json!({"records": records, "reach": reach}));
            }
            Ok(Value::Object(out))
        }
        _ => {
            let surface = surface.ok_or("which app? (surface)")?;
            let records = install::load_records(records_dir, surface);
            match method {
                "surface_plan" => {
                    let p = install::plan_for(
                        &catalog,
                        surface,
                        instance,
                        env,
                        &root,
                        &skills(shared, &names(params, "skills"))?,
                        &records,
                    )?;
                    let writes: Vec<Value> = p
                        .writes
                        .iter()
                        .map(|w| json!({"path": w.path, "mode": w.mode, "content": w.content, "shown": w.shown, "exists": w.before.is_some()}))
                        .collect();
                    Ok(
                        json!({"surface": p.surface, "label": p.label, "writes": writes, "skipped": p.skipped}),
                    )
                }
                "surface_install" => {
                    let p = install::plan_for(
                        &catalog,
                        surface,
                        instance,
                        env,
                        &root,
                        &skills(shared, &names(params, "skills"))?,
                        &records,
                    )?;
                    // One review: only exactly the writes the screen showed.
                    let mut reviewed = names(params, "reviewed");
                    let mut planned: Vec<String> =
                        p.writes.iter().map(|w| w.path.clone()).collect();
                    reviewed.sort();
                    planned.sort();
                    if reviewed != planned {
                        return Err(
                            "the writes changed since you reviewed them; review them again"
                                .to_owned(),
                        );
                    }
                    if p.writes.is_empty() {
                        return Err("nothing to write: it's all in place".to_owned());
                    }
                    let now =
                        chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                    let made = install::apply(&p, &records_dir.join("backups"), &now)?;
                    let mut all = records;
                    all.retain(|r| !made.iter().any(|m| m.path == r.path));
                    all.extend(made.iter().cloned());
                    install::save_records(records_dir, surface, &all)?;
                    let reach: Vec<Value> = install::reach(&all)
                        .into_iter()
                        .map(|(p, s)| json!({"path": p, "state": s}))
                        .collect();
                    Ok(json!({"records": all, "reach": reach}))
                }
                "surface_uninstall" => {
                    let removed = install::uninstall(&records);
                    // What's undone or yours now is no longer the installer's.
                    install::save_records(records_dir, surface, &[])?;
                    serde_json::to_value(removed).map_err(|e| e.to_string())
                }
                other => Err(format!("no method {other}")),
            }
        }
    }
}

/// The API's entry: this computer's home, the app's records.
pub fn call(shared: &Shared, method: &str, params: &Value) -> Result<Value, String> {
    run(
        shared,
        method,
        params,
        &sy_surface::Env::here(false),
        &dir(),
        sy_access::daemon::data_dir().as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn an_app_is_connected_as_reviewed_and_disconnected_back_to_how_it_was() {
        let ws = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::write(ws.path().join("AGENTS.md"), "# Contract\n").unwrap();
        std::fs::create_dir_all(ws.path().join("03-skills/research")).unwrap();
        std::fs::write(
            ws.path().join("03-skills/research/SKILL.md"),
            "---\nname: research\ndescription: Plans studies.\n---\n# R\n",
        )
        .unwrap();
        std::fs::create_dir_all(home.path().join(".claude")).unwrap();
        let mine = "# My rules\n";
        std::fs::write(home.path().join(".claude/CLAUDE.md"), mine).unwrap();
        let layout = sy_model::layout::Layout::from_json(crate::settings::DEFAULT_LAYOUT).unwrap();
        let mut ix = sy_index::Index::open_in_memory(ws.path(), layout).unwrap();
        ix.refresh().unwrap();
        let shared = Shared::new(Arc::new(Mutex::new(ix)));
        let env = sy_surface::Env {
            home: home.path().to_path_buf(),
            var: Box::new(|_| None),
            path: Vec::new(),
            endpoints: false,
        };
        let records = data.path().join("installs");
        let call = |m: &str, p: Value| run(&shared, m, &p, &env, &records, None);

        let plan = call(
            "surface_plan",
            json!({"surface": "claude-code", "skills": ["research"]}),
        )
        .unwrap();
        let paths: Vec<String> = plan["writes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["path"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(paths.len(), 2, "{plan}");
        assert!(
            call(
                "surface_plan",
                json!({"surface": "claude-code", "skills": ["nope"]})
            )
            .unwrap_err()
            .contains("no skill named nope")
        );
        // Only what was reviewed.
        assert!(
            call(
                "surface_install",
                json!({"surface": "claude-code", "skills": ["research"], "reviewed": [paths[0]]})
            )
            .unwrap_err()
            .contains("review them again")
        );
        let done = call(
            "surface_install",
            json!({"surface": "claude-code", "skills": ["research"], "reviewed": paths}),
        )
        .unwrap();
        assert_eq!(done["records"].as_array().unwrap().len(), 2);
        assert!(
            done["reach"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["state"] == "in place")
        );
        let listed = call("surface_records", json!({})).unwrap();
        assert!(listed["claude-code"]["records"].is_array());

        let removed = call("surface_uninstall", json!({"surface": "claude-code"})).unwrap();
        assert_eq!(
            removed["restored"].as_array().unwrap().len(),
            1,
            "{removed}"
        );
        assert_eq!(
            std::fs::read_to_string(home.path().join(".claude/CLAUDE.md")).unwrap(),
            mine
        );
        assert!(!home.path().join(".claude/skills/research").exists());
        assert!(
            call("surface_records", json!({}))
                .unwrap()
                .as_object()
                .unwrap()
                .is_empty()
        );
    }
}
