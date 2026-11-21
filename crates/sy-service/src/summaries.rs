//! Summaries in the service (Stage L item L3.3; `sy_direct::summaries`): each folder's file and
//! its freshness for SY-32, a proposal that brings them up to date, and an agent's better words
//! through the bridge when a person asks.
//!
//! | Method | What it does |
//! |---|---|
//! | `summaries_list` | Every folder's freshness, the notes, and whether the check fails |
//! | `summaries_folder {folder}` | One folder's file and freshness (SY-32), or null |
//! | `summaries_propose {folders?}` | A saved proposal for the stale and missing summaries, or null |
//! | `summaries_ask {id, folder, items?}` | Starts the account's agent on the folder's summaries |
//! | `summaries_take {run}` | The run's answer as a saved proposal, with what was used and left out |
//!
//! The ask is kept beside its run (`bridge/runs/<id>/summaries-ask.json`), so its answer can be
//! taken after a restart. Nothing is written to the workspace except through a proposal.

use std::path::Path;

use serde_json::{Value, json};
use sy_direct::summaries::{self, agent};
use sy_index::{Index, IndexItem, ItemQuery};
use sy_write::store::Store;

use crate::bridge::{Bridge, RunState, RunView, Scope};

/// The ask's file in its run's folder.
pub const ASK_FILE: &str = "summaries-ask.json";

fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// The workspace's root, items and files, read from the one index.
pub fn snapshot(ix: &Index) -> Result<(std::path::PathBuf, Vec<IndexItem>, Vec<String>), String> {
    Ok((
        ix.root().to_path_buf(),
        ix.items(&ItemQuery::default()).map_err(|e| e.to_string())?,
        ix.paths().map_err(|e| e.to_string())?,
    ))
}

fn strings(params: &Value, name: &str) -> Option<Vec<String>> {
    params.get(name).and_then(Value::as_array).map(|a| {
        a.iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    })
}

fn param<'a>(params: &'a Value, name: &str) -> Result<&'a str, String> {
    params
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing parameter {name}"))
}

fn saved(store: Option<&Store>, p: Option<sy_write::Proposal>) -> Result<Value, String> {
    let Some(p) = p else {
        return Ok(Value::Null);
    };
    let store = store.ok_or("this service keeps no proposals")?;
    Ok(crate::api::saved_json(&store.save(&p, &now())?, true))
}

/// Starts `account`'s agent on the summaries of `folder` (`only` some of its items).
pub fn ask(
    bridge: &Bridge,
    account: &str,
    root: &Path,
    items: &[IndexItem],
    folder: &str,
    only: Option<&[String]>,
) -> Result<RunView, String> {
    let a = agent::ask(items, folder, only)?;
    let scope = Scope {
        item: Some(folder.to_owned()),
        label: Some("this folder's summaries".to_owned()),
    };
    let view = bridge.start(account, root, &a.prompt, scope)?;
    let file = run_dir(bridge, &view.id)?.join(ASK_FILE);
    let text = serde_json::to_string_pretty(&a).map_err(|e| e.to_string())?;
    std::fs::write(&file, text + "\n").map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(view)
}

fn run_dir(bridge: &Bridge, id: &str) -> Result<std::path::PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("{id:?} isn't a run id"));
    }
    Ok(bridge.dir.join("runs").join(id))
}

/// A run as it stands, or as its record kept it after a restart.
fn finished_run(bridge: &Bridge, id: &str) -> Result<RunView, String> {
    let dir = run_dir(bridge, id)?;
    let view = match bridge.run(id) {
        Some(v) => v,
        None => std::fs::read_to_string(dir.join("run.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .ok_or_else(|| format!("no run {id}"))?,
    };
    match view.state {
        RunState::Done => Ok(view),
        RunState::Running => Err("the agent is still working".to_owned()),
        _ => Err("the agent ended without an answer".to_owned()),
    }
}

/// Turns run `id`'s answer into a proposal for its folder's summaries.
pub fn take(
    bridge: &Bridge,
    id: &str,
    root: &Path,
    items: &[IndexItem],
) -> Result<agent::Taken, String> {
    let file = run_dir(bridge, id)?.join(ASK_FILE);
    let a: agent::Ask = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or_else(|| format!("run {id} wasn't asked for summaries"))?;
    let run = finished_run(bridge, id)?;
    let answer = run.answer.unwrap_or_default();
    agent::take(root, items, &a, &answer, &now())
}

/// The summaries' local-API methods (`summaries_*`).
pub fn api(
    ix: &std::sync::Mutex<Index>,
    store: Option<&Store>,
    bridge: impl Fn() -> Result<&'static Bridge, String>,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    let (root, items, files) = snapshot(&*ix.lock().map_err(|e| e.to_string())?)?;
    match method {
        "summaries_list" => {
            let s = summaries::survey(&root, &items, &files);
            Ok(json!({"folders": s.folders, "notes": s.notes, "fails": s.fails()}))
        }
        "summaries_folder" => {
            let f = summaries::folder(&root, &items, param(params, "folder")?);
            serde_json::to_value(f).map_err(|e| e.to_string())
        }
        "summaries_propose" => {
            let only = strings(params, "folders");
            let p = summaries::propose(&root, &items, &files, only.as_deref(), &now())?;
            saved(store, p)
        }
        "summaries_ask" => {
            let only = strings(params, "items");
            let v = ask(
                bridge()?,
                param(params, "id")?,
                &root,
                &items,
                param(params, "folder")?,
                only.as_deref(),
            )?;
            serde_json::to_value(v).map_err(|e| e.to_string())
        }
        "summaries_take" => {
            let t = take(bridge()?, param(params, "run")?, &root, &items)?;
            Ok(json!({"proposal": saved(store, t.proposal)?, "used": t.used, "notes": t.notes}))
        }
        other => Err(format!("no method {other}")),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::bridge::{Account, Kind};

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn index(root: &Path) -> Index {
        let (dialect, _) = sy_index::Dialects::builtin().detect(root);
        let mut ix = Index::open_in_memory(root, dialect).unwrap();
        ix.refresh().unwrap();
        ix.sync_items(None).unwrap();
        ix
    }

    /// A fake Claude Code: records its prompt, then answers with `answer` as its result.
    fn fake_claude(bin: &Path, seen: &Path, answer: &Value) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let out = bin.join("claude-out.jsonl");
        let lines = [
            json!({"type": "system", "subtype": "init", "session_id": "s1", "tools": ["mcp__sy__read"]}),
            json!({"type": "result", "subtype": "success", "is_error": false,
                   "result": answer.to_string(), "session_id": "s1"}),
        ];
        std::fs::write(
            &out,
            lines
                .iter()
                .map(|l| l.to_string() + "\n")
                .collect::<String>(),
        )
        .unwrap();
        let p = bin.join("claude");
        std::fs::write(
            &p,
            format!(
                "#!/bin/sh\ncat > '{}'\ncat '{}'\n",
                seen.join("stdin").display(),
                out.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn wait(b: &Bridge, id: &str) -> RunView {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            let v = b.run(id).unwrap();
            if v.ended.is_some() {
                return v;
            }
            assert!(Instant::now() < until, "the run didn't end: {v:?}");
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    #[test]
    fn a_person_asks_their_agent_and_reviews_its_words_as_a_proposal() {
        let tmp = tempfile::tempdir().unwrap();
        let [ws, data, bin, seen] = ["ws", "data", "bin", "seen"].map(|d| tmp.path().join(d));
        for d in [&ws, &data, &bin, &seen] {
            std::fs::create_dir_all(d).unwrap();
        }
        write(&ws, "08-knowledge/color.md", "# Color\n\nContrast first.\n");
        write(&ws, "08-knowledge/tokens.md", "# Tokens\n\nNamed values.\n");
        // Enough of the layered shape for its dialect to be recognised.
        write(&ws, "03-skills/qa/SKILL.md", "---\nname: qa\n---\n# QA\n");
        write(&ws, "01-frameworks/06-qa.md", "# QA\n");
        write(&ws, "06-context/CRITICAL_FACTS.md", "# Facts\n");
        write(&ws, "07-projects/app/SESSION-STATE.md", "# Baton\n");
        let answer = json!({"summaries": [
            {"item": "color.md", "l0": "How colours are picked: contrast first.",
             "l1": "Covers contrast ratios and when to check them."},
            {"item": "../../escape.md", "l0": "x", "l1": "y"}
        ]});
        let program = fake_claude(&bin, &seen, &answer);
        let bridge: &'static Bridge = Box::leak(Box::new(Bridge::new(
            data.join("bridge"),
            PathBuf::from("/opt/sy/sy-service"),
            vec![("PATH".into(), "/usr/bin:/bin".into())],
        )));
        bridge
            .connect(Account {
                id: "claude-code@usual".into(),
                kind: Kind::ClaudeCode,
                program: Some(program.display().to_string()),
                command: vec![],
                folder: None,
                identity: None,
                model: None,
                endpoint: None,
                signed_in_as: None,
            })
            .unwrap();
        let ix = std::sync::Mutex::new(index(&ws));
        let store = Store::at(&data.join("proposals"));
        let call = |m: &str, p: Value| api(&ix, Some(&store), || Ok(bridge), m, &p);

        let v = call(
            "summaries_ask",
            json!({"id": "claude-code@usual", "folder": "08-knowledge", "items": ["color.md"]}),
        )
        .unwrap();
        let id = v["id"].as_str().unwrap().to_owned();
        assert_eq!(v["scope"]["item"], "08-knowledge");
        let done = wait(bridge, &id);
        assert_eq!(done.state, RunState::Done, "{done:?}");
        let prompt = std::fs::read_to_string(seen.join("stdin")).unwrap();
        assert!(prompt.contains("`color.md`: the knowledge at `08-knowledge/color.md`"));

        let t = call("summaries_take", json!({"run": id})).unwrap();
        assert_eq!(t["used"], json!(["color.md"]));
        assert!(
            t["notes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n.as_str().unwrap().contains("wasn't asked")),
            "{t}"
        );
        let saved = &t["proposal"];
        assert_eq!(saved["state"], "proposed", "{saved}");
        // Nothing is written until the person applies it.
        assert!(!ws.join("08-knowledge/_summaries.json").exists());
        let p = store
            .load(saved["id"].as_str().unwrap())
            .unwrap()
            .proposal()
            .unwrap();
        sy_write::apply(&ws, &p, Duration::ZERO).unwrap();
        let text = std::fs::read_to_string(ws.join("08-knowledge/_summaries.json")).unwrap();
        assert!(text.contains("How colours are picked: contrast first."));
        assert!(!text.contains("escape"));

        // Now fresh: the folder's view says so, and the check passes.
        ix.lock().unwrap().refresh().unwrap();
        let f = call("summaries_folder", json!({"folder": "08-knowledge"})).unwrap();
        assert_eq!(f["fresh"], 3, "{f}");
        let l = call("summaries_list", json!({})).unwrap();
        assert_eq!(l["fails"], false);
        let none = call("summaries_propose", json!({"folders": ["08-knowledge"]})).unwrap();
        assert_eq!(none, Value::Null, "a fresh folder isn't written again");
        let others = call("summaries_propose", json!({})).unwrap();
        assert_eq!(
            others["files"],
            json!(["01-frameworks/_summaries.json", "03-skills/_summaries.json"])
        );

        // A run that wasn't a summaries ask, or a made-up id, is refused.
        assert!(call("summaries_take", json!({"run": "../x"})).is_err());
        assert!(call("summaries_take", json!({"run": "nope"})).is_err());
    }
}
