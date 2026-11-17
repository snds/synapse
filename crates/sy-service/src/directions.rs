//! Directions in the service (Stage L item L3.4; `sy_direct::directions`): one item's read path
//! for SY-31, the route files' check (X8) and a proposal that brings them up to date.
//!
//! | Method | What it does |
//! |---|---|
//! | `directions_item {item}` or `{request}` | The direction, the summaries its L0 and L1 steps read, and steps named but not there |
//! | `directions_check` | Every route file against the workspace now: stale directions, files that don't read, and whether the check fails |
//! | `directions_propose {folders?}` | A saved proposal for the route files, or null when nothing would change |
//!
//! Nothing is written to the workspace except through a proposal.

use std::path::Path;

use serde_json::{Value, json};
use sy_direct::directions::{self, Inputs, routes};
use sy_index::{FileRow, Index, IndexItem, ItemQuery};
use sy_write::store::Store;

fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// What directions are made from, read from the one index.
struct Read {
    root: std::path::PathBuf,
    items: Vec<IndexItem>,
    files: Vec<FileRow>,
    paths: Vec<String>,
}

fn read(ix: &Index) -> Result<Read, String> {
    Ok(Read {
        root: ix.root().to_path_buf(),
        items: ix.items(&ItemQuery::default()).map_err(|e| e.to_string())?,
        files: ix.files().map_err(|e| e.to_string())?,
        paths: ix.paths().map_err(|e| e.to_string())?,
    })
}

fn text<'a>(params: &'a Value, name: &str) -> Option<&'a str> {
    params
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// The directions' local-API methods (`directions_*`).
pub fn api(
    ix: &std::sync::Mutex<Index>,
    store: Option<&Store>,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    let r = read(&*ix.lock().map_err(|e| e.to_string())?)?;
    let router = sy_route::Router::load(&r.root);
    let inputs = || Inputs {
        root: Path::new(&r.root),
        items: &r.items,
        files: &r.files,
        router: &router,
    };
    match method {
        "directions_item" => {
            let d = match (text(params, "item"), text(params, "request")) {
                (Some(i), None) => directions::for_item(inputs(), i, &now())?,
                (None, Some(q)) => directions::for_request(inputs(), q, &now())?,
                _ => return Err("give an item or a request (one of them)".to_owned()),
            };
            serde_json::to_value(d).map_err(|e| e.to_string())
        }
        "directions_check" => {
            let v = routes::verify(&r.root, &r.paths);
            let fails = v.fails();
            let mut out = serde_json::to_value(v).map_err(|e| e.to_string())?;
            out["fails"] = json!(fails);
            Ok(out)
        }
        "directions_propose" => {
            let only: Option<Vec<String>> =
                params.get("folders").and_then(Value::as_array).map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                });
            let Some(p) = routes::propose(inputs(), &r.paths, only.as_deref(), &now())? else {
                return Ok(Value::Null);
            };
            let store = store.ok_or("this service keeps no proposals")?;
            Ok(crate::api::saved_json(&store.save(&p, &now())?, true))
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn sy_31_gets_an_items_directions_and_the_route_files_go_through_proposals() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().join("ws");
        write(
            &ws,
            "03-skills/skills.registry.json",
            r#"{"skills": {"base": {"tier": "foundation"}, "tidy": {"tier": "spoke"}}, "load_chains": {"tidy": ["base", "tidy"]}}"#,
        );
        write(
            &ws,
            "03-skills/base/SKILL.md",
            "---\nname: base\n---\n# Base\n",
        );
        write(
            &ws,
            "03-skills/tidy/SKILL.md",
            "---\nname: tidy\n---\n# Tidy\n",
        );
        let (dialect, _) = sy_index::Dialects::builtin().detect(&ws);
        let mut ix = Index::open_in_memory(&ws, dialect).unwrap();
        ix.refresh().unwrap();
        ix.sync_items(None).unwrap();
        let ix = std::sync::Mutex::new(ix);
        let store = Store::at(&tmp.path().join("proposals"));
        let call = |m: &str, p: Value| api(&ix, Some(&store), m, &p);

        let d = call("directions_item", json!({"item": "tidy"})).unwrap();
        assert_eq!(d["direction"]["item"]["path"], "03-skills/tidy");
        assert_eq!(
            d["direction"]["steps"][0]["path"],
            "03-skills/base/SKILL.md"
        );
        assert!(call("directions_item", json!({})).is_err());

        let c = call("directions_check", json!({})).unwrap();
        assert_eq!(c["fails"], false);
        let p = call("directions_propose", json!({})).unwrap();
        assert_eq!(
            p["files"],
            json!([
                "_directions/03-skills/base.json",
                "_directions/03-skills/tidy.json"
            ])
        );
        assert!(!ws.join("_directions").exists(), "saved, not written");
    }
}
