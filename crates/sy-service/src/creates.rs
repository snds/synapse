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
}
