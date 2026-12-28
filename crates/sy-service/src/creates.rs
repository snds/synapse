//! Create, run by the service for the Create screen (Stage 3 item 9): a profile's workspace
//! shown as its files with the Create gate's verdict, then written into a new folder you pick.
//! The rules are [`sy_plan::create`]'s; the gate is every check on the result.

use std::path::Path;

use serde_json::{Value, json};
use sy_plan::create::{self, Spec};

/// Every critical or high issue the checks find in a written workspace.
fn gate(root: &Path) -> Result<Vec<sy_check::Issue>, String> {
    let mut ix = sy_index::Index::open_in_memory(root, sy_plan::dialect::layout("snds-workspace")?)
        .map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    Ok(sy_check::run(&ix)?
        .issues
        .into_iter()
        .filter(|i| i.severity <= sy_check::Severity::High)
        .collect())
}

fn spec(params: &Value) -> Result<Spec, String> {
    let v = params.get("spec").ok_or("create needs a spec")?;
    serde_json::from_value(v.clone()).map_err(|e| format!("the spec: {e}"))
}

/// Skip to a starter persona, or a blank workspace (L6.6; SY-80, SY-85, SY-86): the cards, and a
/// choice made into Create's spec with its files and the Create gate. Writing it is `create_write`
/// with that spec.
pub fn start(method: &str, params: &Value) -> Result<Value, String> {
    use sy_plan::start;
    let catalog = sy_source::catalog::Catalog::builtin().map_err(|e| e.join("; "))?;
    match method {
        "start_options" => serde_json::to_value(start::cards(&catalog)).map_err(|e| e.to_string()),
        "start_plan" => {
            let choice = params
                .get("start")
                .and_then(Value::as_str)
                .ok_or("start_plan needs a start: blank, or a persona's id")?;
            // The skeleton can be shown before the person gives a name; the spec to write needs one.
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|n| !n.is_empty());
            let person = start::Person {
                name: name.unwrap_or("You").to_owned(),
                handle: params
                    .get("handle")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            };
            let started = start::spec(&catalog, &start::Start::parse(choice), &person)?;
            let mut planned = call("create_plan", &json!({"spec": started.spec}))?;
            let date = chrono::Local::now().format("%Y-%m-%d").to_string();
            let plan = create::build(&started.spec, &date)?;
            planned["skeleton"] =
                serde_json::to_value(start::skeleton(&plan)).map_err(|e| e.to_string())?;
            planned["spec"] = serde_json::to_value(&started.spec).map_err(|e| e.to_string())?;
            planned["persona"] = json!(started.persona);
            planned["named"] = json!(name.is_some());
            planned["placements"] =
                serde_json::to_value(&started.placements).map_err(|e| e.to_string())?;
            Ok(planned)
        }
        other => Err(format!("no method {other}")),
    }
}

/// The connectors' context for reading catalog items: the app's source cache. No workspace is
/// open while one is made, so the context's workspace is a folder that never exists.
fn catalog_context() -> Result<sy_source::Context, String> {
    let cache = sy_source::Context::default_cache().ok_or("no cache folder on this computer")?;
    Ok(sy_source::Context::new(cache.join("no-workspace"), cache))
}

/// The catalog items the person kept: `keep`, a list of `{source, path}`.
fn kept(params: &Value) -> Result<Vec<sy_plan::preview::ItemKey>, String> {
    match params.get("keep") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("keep: {e}")),
    }
}

/// The notes on skills to write (`fits`), made safe again here: the app sends them back, so they
/// are read as any agent's answer is (D291). Only a skill being copied can have one.
fn fits(params: &Value, copies: &[sy_plan::start::Copy]) -> Result<Vec<sy_plan::fit::Fit>, String> {
    match params.get("fits") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(v) if v.is_array() => Ok(sy_plan::fit::parse(
            &v.to_string(),
            &skills(copies)
                .into_iter()
                .map(|(n, _)| n)
                .collect::<Vec<_>>(),
        )),
        Some(_) => Err("fits: a list of skills and their changes".to_owned()),
    }
}

/// Each copied skill's name and its `SKILL.md`.
fn skills(copies: &[sy_plan::start::Copy]) -> Vec<(String, String)> {
    copies
        .iter()
        .filter_map(|c| {
            let name = c.place.as_deref()?.strip_prefix("03-skills/")?;
            let main = c.files.iter().find(|f| f.path == "SKILL.md")?;
            Some((name.trim_end_matches('/').to_owned(), main.text.clone()))
        })
        .collect()
}

/// What a fit reads for a setup: what the person said, and each skill it copies. None when they
/// said nothing about their work (a starter kit picked with only a name) or nothing is copied.
pub fn to_fit(params: &Value) -> Result<Option<ToFit>, String> {
    to_fit_in(params, &catalog_context()?)
}

/// What the person said, and each skill's name with its `SKILL.md`.
pub type ToFit = (
    std::collections::BTreeMap<String, String>,
    Vec<(String, String)>,
);

pub(crate) fn to_fit_in(params: &Value, cx: &sy_source::Context) -> Result<Option<ToFit>, String> {
    let Some(about) = sy_plan::fit::about(&spec(params)?.set) else {
        return Ok(None);
    };
    let catalog = sy_source::catalog::Catalog::builtin().map_err(|e| e.join("; "))?;
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let (copies, _) = sy_plan::preview::copies(&catalog, &kept(params)?, cx, &date)?;
    let only: Vec<_> = copies.into_iter().map(|(_, c)| c).collect();
    let skills = skills(&only);
    Ok((!skills.is_empty()).then_some((about, skills)))
}

/// The spec's plan with the kept catalog items, and those that fell back to links.
fn planned(
    params: &Value,
    cx: &sy_source::Context,
) -> Result<(sy_plan::Plan, sy_plan::preview::Preview), String> {
    use sy_plan::preview;
    let catalog = sy_source::catalog::Catalog::builtin().map_err(|e| e.join("; "))?;
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let spec = spec(params)?;
    let (copies, fallbacks) = preview::copies(&catalog, &kept(params)?, cx, &date)?;
    let only: Vec<_> = copies.iter().map(|(_, c)| c.clone()).collect();
    let plan = preview::build(&spec, &only, &date)?;
    let plan = sy_plan::fit::place(plan, &fits(params, &only)?, &spec.id)?;
    let shown = preview::preview(&plan, &copies, fallbacks);
    Ok((plan, shown))
}

/// Preview and write (L6.7; SY-87, SY-88), after a pick, a tailored setup or blank:
/// - `start_fetch {item}`: reads one catalog item at its pin into the cache (the network, once),
///   and says how it went, so the app shows progress and failures item by item.
/// - `start_preview {spec, keep, fits?}`: every file the write makes, grouped, with origins and licences,
///   the items that fell back to links, and the Create gate on a trial copy.
/// - `start_write {spec, keep, fits?, dest, git}`: the same plan written in one step through Create's
///   writer into a new empty folder, then a first commit and the gate.
pub fn preview(method: &str, params: &Value) -> Result<Value, String> {
    preview_in(method, params, &catalog_context()?)
}

fn preview_in(method: &str, params: &Value, cx: &sy_source::Context) -> Result<Value, String> {
    match method {
        "start_fetch" => {
            let catalog = sy_source::catalog::Catalog::builtin().map_err(|e| e.join("; "))?;
            let key = params.get("item").ok_or("start_fetch needs an item")?;
            let key = serde_json::from_value(key.clone()).map_err(|e| format!("item: {e}"))?;
            serde_json::to_value(sy_plan::preview::fetch(&catalog, &key, cx)?)
                .map_err(|e| e.to_string())
        }
        "start_preview" => {
            let (plan, shown) = planned(params, cx)?;
            let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
            let trial = tmp.path().join("workspace");
            sy_plan::write(&plan, None, &trial)?;
            let mut v = serde_json::to_value(&shown).map_err(|e| e.to_string())?;
            v["errors"] = serde_json::to_value(gate(&trial)?).map_err(|e| e.to_string())?;
            Ok(v)
        }
        "start_write" => {
            let dest = params
                .get("dest")
                .and_then(Value::as_str)
                .map(str::trim)
                .ok_or("pick a folder for the new workspace")?;
            let dest = Path::new(dest);
            if !dest.is_absolute() {
                return Err("pick a full path for the new workspace".to_owned());
            }
            let (plan, shown) = planned(params, cx)?;
            sy_plan::write(&plan, None, dest)?;
            remember(dest);
            let git = if params.get("git").and_then(Value::as_bool) == Some(false) {
                Value::Null
            } else {
                match create::git_init(dest) {
                    Ok(c) => json!({"commit": c}),
                    Err(e) => json!({"error": e}),
                }
            };
            Ok(json!({
                "dest": dest.display().to_string(),
                "files": plan.files.len(),
                "errors": gate(dest)?,
                "git": git,
                "fallbacks": shown.fallbacks,
            }))
        }
        other => Err(format!("no method {other}")),
    }
}

/// A written workspace joins the ones this device knows, so the workspace menu lists it with no
/// separate import. A failure to remember it doesn't undo the write; it is said on stderr.
fn remember(dest: &Path) {
    if cfg!(test) {
        return;
    }
    if let Err(e) = crate::workspaces::remember(dest) {
        eprintln!("sy-service: remembering {}: {e}", dest.display());
    }
}

pub fn call(method: &str, params: &Value) -> Result<Value, String> {
    let spec = spec(params)?;
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let plan = create::build(&spec, &date)?;
    let files: Vec<Value> = plan
        .files
        .iter()
        .map(|f| {
            let bytes = match &f.content {
                sy_plan::Content::Text { text } => text.len(),
                sy_plan::Content::Copy { .. } => 0,
            };
            json!({"path": f.path, "purpose": f.purpose, "bytes": bytes})
        })
        .collect();
    match method {
        "create_plan" => {
            // The gate on a trial copy, so the screen can say before writing whether it passes.
            let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
            let trial = tmp.path().join("workspace");
            sy_plan::write(&plan, None, &trial)?;
            Ok(json!({"files": files, "errors": gate(&trial)?}))
        }
        "create_write" => {
            let dest = params
                .get("dest")
                .and_then(Value::as_str)
                .ok_or("pick a folder for the new workspace")?;
            let dest = Path::new(dest);
            if !dest.is_absolute() {
                return Err("pick a full path for the new workspace".to_owned());
            }
            sy_plan::write(&plan, None, dest)?;
            remember(dest);
            // A git repository with a first commit, as wsx makes one, unless asked not to.
            let git = if params.get("git").and_then(Value::as_bool) == Some(false) {
                Value::Null
            } else {
                match create::git_init(dest) {
                    Ok(c) => json!({"commit": c}),
                    Err(e) => json!({"error": e}),
                }
            };
            Ok(
                json!({"dest": dest.display().to_string(), "files": files.len(), "errors": gate(dest)?, "git": git}),
            )
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_spec() -> Value {
        json!({
            "id": "test-person", "name": "Test Person", "handle": "test",
            "set": {"context": "personal-solo", "contexts.work.role": "Tester"},
            "skills": [{"name": "testing", "kind": "hub", "level": "expert", "desc": "Plans tests.", "triggers": "test plan, test cases"}],
            "projects": ["release"], "knowledge": []
        })
    }

    #[test]
    fn a_profile_is_planned_with_its_gate_then_written_into_a_new_folder_only() {
        let plan = call("create_plan", &json!({"spec": a_spec()})).unwrap();
        let paths: Vec<&str> = plan["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap())
            .collect();
        assert!(
            paths.contains(&"03-skills/testing/SKILL.md")
                && paths.contains(&"07-projects/release/SESSION-STATE.md")
        );
        assert_eq!(plan["errors"], json!([]));
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("new");
        let done = call(
            "create_write",
            &json!({"spec": a_spec(), "dest": dest.display().to_string(), "git": false}),
        )
        .unwrap();
        assert_eq!(done["errors"], json!([]));
        assert!(dest.join("AGENTS.md").is_file());
        // Never over a folder with something in it.
        assert!(
            call(
                "create_write",
                &json!({"spec": a_spec(), "dest": dest.display().to_string()})
            )
            .is_err()
        );
        assert!(
            call(
                "create_write",
                &json!({"spec": a_spec(), "dest": "relative"})
            )
            .unwrap_err()
            .contains("full path")
        );
        assert!(
            call("create_plan", &json!({"spec": {"id": "x"}}))
                .unwrap_err()
                .contains("the spec")
        );
    }

    #[test]
    fn the_skip_path_lists_nine_personas_and_plans_a_pick_or_blank_that_passes_the_gate() {
        let o = start("start_options", &json!({})).unwrap();
        assert_eq!(o["personas"].as_array().unwrap().len(), 9);
        let p = start(
            "start_plan",
            &json!({"start": "designer", "name": "Ada Lovelace"}),
        )
        .unwrap();
        assert_eq!(p["persona"], "designer");
        assert_eq!(p["errors"], json!([]));
        assert!(p["placements"].as_array().unwrap().len() > 5);
        assert!(
            p["spec"]["defaults"]
                .as_array()
                .unwrap()
                .contains(&json!("design-tokens"))
        );
        let b = start("start_plan", &json!({"start": "blank", "name": "Ada"})).unwrap();
        assert_eq!(b["persona"], Value::Null);
        assert_eq!(b["placements"], json!([]));
        assert_eq!(b["errors"], json!([]));
        assert_eq!(b["skeleton"][0]["path"], "AGENTS.md");
        // The spec it returns is what create_write takes.
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("blank");
        let done = call(
            "create_write",
            &json!({"spec": b["spec"], "dest": dest.display().to_string(), "git": false}),
        )
        .unwrap();
        assert_eq!(done["errors"], json!([]));
        let unnamed = start("start_plan", &json!({"start": "blank"})).unwrap();
        assert_eq!(unnamed["named"], false);
        assert_eq!(b["named"], true);
        assert!(start("start_plan", &json!({"start": "astronaut", "name": "A"})).is_err());
    }

    /// L6.7: the preview and the write, with no network. A linked item (a connector) needs no
    /// fetch; copies are covered offline in `sy_plan::preview`'s tests with local repositories.
    #[test]
    fn the_preview_groups_every_file_and_the_write_is_one_step_into_a_new_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let cx = sy_source::Context::new(tmp.path().join("no-workspace"), tmp.path().join("cache"));
        let b = start("start_plan", &json!({"start": "blank", "name": "Ada"})).unwrap();
        let fetch_link = json!({"source": "modelcontextprotocol-servers", "path": "src/fetch"});
        let f = preview_in("start_fetch", &json!({"item": fetch_link}), &cx).unwrap();
        assert_eq!(f["state"], "linked");
        assert!(
            preview_in(
                "start_fetch",
                &json!({"item": {"source": "x", "path": "../y"}}),
                &cx
            )
            .unwrap_err()
            .contains("isn't in the starter catalog")
        );

        let p = preview_in(
            "start_preview",
            &json!({"spec": b["spec"], "keep": [fetch_link]}),
            &cx,
        )
        .unwrap();
        assert_eq!(p["errors"], json!([]));
        assert_eq!(p["fallbacks"], json!([]));
        let groups: Vec<&str> = p["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["id"].as_str().unwrap())
            .collect();
        assert_eq!(groups, vec!["contract", "skills", "connectors"]);
        let rows: Vec<&Value> = p["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["rows"].as_array().unwrap())
            .collect();
        assert!(
            rows.iter()
                .any(|r| r["origin"] == "link" && r["path"] == "fetch")
        );
        assert!(rows.iter().any(|r| r["path"] == "sources.lock"));

        // Dropped: no lock, no link row.
        let dropped = preview_in(
            "start_preview",
            &json!({"spec": b["spec"], "keep": []}),
            &cx,
        )
        .unwrap();
        assert!(dropped["files"].as_u64() < p["files"].as_u64());

        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("ws");
        let done = preview_in(
            "start_write",
            &json!({"spec": b["spec"], "keep": [fetch_link], "dest": dest.display().to_string(), "git": false}),
            &cx,
        )
        .unwrap();
        assert_eq!(done["errors"], json!([]));
        assert_eq!(done["files"], p["files"]);
        assert!(dest.join("sources.lock").is_file());
        assert!(
            preview_in(
                "start_write",
                &json!({"spec": b["spec"], "dest": dest.display().to_string()}),
                &cx
            )
            .is_err(),
            "never over a folder with something in it"
        );
    }
}
