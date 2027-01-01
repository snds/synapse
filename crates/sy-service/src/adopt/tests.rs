//! The adopt gate through the service (L2.4): the saved proposal carries review context, an
//! `adopt` record and a fence that lets through only what the gate grants.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use serde_json::json;
use sy_model::sources::{FILE, Source, SourceKind, SourcesLock};

use super::*;

struct NoNet;

impl sy_source::Http for NoNet {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        Err(format!("{url}: no network in tests"))
    }
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=t@example.com",
            "-c",
            "user.name=T",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "git {args:?}");
}

struct World {
    _t: tempfile::TempDir,
    ws: PathBuf,
    cx: sy_source::Context,
    store: Store,
}

/// A workspace in Sean's layout (with a project folder) and a source repository holding a plugin
/// with a skill, a script, a hook and an MCP server.
fn world() -> World {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("up");
    write(
        &up,
        "LICENSE",
        "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n",
    );
    write(&up, ".claude-plugin/plugin.json", r#"{"name":"helper"}"#);
    write(
        &up,
        "skills/tdd/SKILL.md",
        "---\nname: tdd\n---\nTest first.\n",
    );
    write(&up, "skills/tdd/scripts/check.py", "print('ok')\n");
    write(
        &up,
        "hooks/hooks.json",
        r#"{"hooks":{"SessionStart":[{"command":"./init.sh"}]}}"#,
    );
    write(
        &up,
        ".mcp.json",
        r#"{"mcpServers":{"db":{"command":"db-mcp"}}}"#,
    );
    git(&up, &["init", "--quiet"]);
    git(&up, &["add", "-A"]);
    git(&up, &["commit", "--quiet", "-m", "first"]);

    let ws = t.path().join("ws");
    write(&ws, "AGENTS.md", "# Workspace\n");
    write(
        &ws,
        "03-skills/mine/SKILL.md",
        "---\nname: mine\n---\nMine.\n",
    );
    write(&ws, "06-context/CRITICAL_FACTS.md", "# Facts\n");
    write(&ws, "07-projects/01-app/README.md", "# App\n");
    let mut lock = SourcesLock::default();
    lock.sources.push(Source {
        id: "up".into(),
        kind: SourceKind::GitRepo,
        location: up.to_string_lossy().into_owned(),
        git_ref: None,
        enabled: true,
        muted: true,
        rank: 2,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    });
    std::fs::write(ws.join(FILE), lock.to_text()).unwrap();
    let cx = sy_source::Context::new(&ws, t.path().join("cache")).with_http(Arc::new(NoNet));
    let store = Store::at(&t.path().join("proposals"));
    World {
        _t: t,
        ws,
        cx,
        store,
    }
}

const NOW: &str = "2026-11-17T10:00:00+00:00";

#[test]
fn a_skill_with_a_script_lands_by_the_routing_map_and_is_saved_with_its_meta() {
    let w = world();
    let params = json!({"source": "up", "item": "skills/tdd"});
    let g = preview(&w.ws, &w.cx, &params).unwrap();
    assert_eq!(g["gate"]["place"], "03-skills/tdd");
    assert_eq!(g["gate"]["lands_as"], "skill");
    assert_eq!(g["gate"]["tools"][0]["id"], "script:scripts/check.py");
    let hash = g["gate"]["hash"].as_str().unwrap().to_owned();

    // Refused by default.
    let no = propose(
        &w.ws,
        &w.cx,
        &w.store,
        &json!({"source": "up", "item": "skills/tdd", "hash": hash}),
        NOW,
    )
    .unwrap_err();
    assert!(no.contains("script check.py"), "{no}");
    assert!(w.store.list().unwrap().is_empty(), "nothing saved");

    let yes = propose(
        &w.ws,
        &w.cx,
        &w.store,
        &json!({"source": "up", "item": "skills/tdd", "hash": hash,
                "consent": ["script:scripts/check.py"]}),
        NOW,
    )
    .unwrap();
    let id = yes["proposal"]["id"].as_str().unwrap();
    let saved = w.store.load(id).unwrap();
    let r = saved.record.as_ref().unwrap();
    assert_eq!(r.origin, "adopt");
    assert!(saved.review.is_some());
    assert_eq!(saved.fence.as_ref().unwrap().by, "The adopt gate");
    // The script is inside the adopted item, so the fence lets it through.
    let p = saved.proposal().unwrap();
    assert!(
        p.changes
            .iter()
            .any(|c| c.path == "03-skills/tdd/scripts/check.py")
    );
    assert_eq!(yes["entry"]["licence"], "MIT");
}

#[test]
fn an_agent_config_passes_the_fence_only_with_its_yes() {
    let w = world();
    let params = json!({"source": "up", "item": "."});
    let g = preview(&w.ws, &w.cx, &params).unwrap();
    let hash = g["gate"]["hash"].as_str().unwrap().to_owned();
    let all: Vec<String> = g["gate"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(all.contains(&"mcp:.mcp.json#db".to_owned()), "{all:?}");
    let yes = propose(
        &w.ws,
        &w.cx,
        &w.store,
        &json!({"source": "up", "item": ".", "hash": hash, "consent": all}),
        NOW,
    )
    .unwrap();
    let saved = w
        .store
        .load(yes["proposal"]["id"].as_str().unwrap())
        .unwrap();
    // `plugins/helper/.mcp.json` is an agent config the floor protects; the yes lets it through.
    let p = saved.proposal().unwrap();
    assert!(
        p.changes
            .iter()
            .any(|c| c.path == "plugins/helper/.mcp.json")
    );
    // Without the gate's grant, Synapse's own fence refuses it.
    let own = sy_harness::steward::Steward::open(&w.ws, layout_of(&w.ws).unwrap(), None, &[], NOW)
        .unwrap()
        .fence();
    assert!(own.check(["plugins/helper/.mcp.json"]).is_err());
}

#[test]
fn ls7_a_copy_placed_in_project_work_is_refused() {
    let w = world();
    let params = json!({"source": "up", "item": "skills/tdd", "place": "07-projects/01-app/tdd"});
    let g = preview(&w.ws, &w.cx, &params).unwrap();
    let hash = g["gate"]["hash"].as_str().unwrap().to_owned();
    let err = propose(
        &w.ws,
        &w.cx,
        &w.store,
        &json!({"source": "up", "item": "skills/tdd", "place": "07-projects/01-app/tdd",
                "hash": hash, "consent": ["script:scripts/check.py"]}),
        NOW,
    )
    .unwrap_err();
    assert!(err.contains("project"), "{err}");
    assert!(w.store.list().unwrap().is_empty());
}

/// L2.6: after the proposal is applied, `adopt_provenance` says where the item came from, and
/// `adopt_revert` takes it back: files, folders, lock entry, with a closing verdict on its row.
#[test]
fn provenance_then_revert_through_the_service() {
    let w = world();
    let before: Vec<_> = walk(&w.ws);
    let g = preview(&w.ws, &w.cx, &json!({"source": "up", "item": "skills/tdd"})).unwrap();
    let hash = g["gate"]["hash"].as_str().unwrap().to_owned();
    let yes = propose(
        &w.ws,
        &w.cx,
        &w.store,
        &json!({"source": "up", "item": "skills/tdd", "hash": hash,
                "consent": ["script:scripts/check.py"]}),
        NOW,
    )
    .unwrap();
    let mut saved = w
        .store
        .load(yes["proposal"]["id"].as_str().unwrap())
        .unwrap();
    let done = crate::reviewed::apply(&w.ws, &mut saved, std::time::Duration::ZERO).unwrap();
    saved.mark_applied(&done);
    w.store.update(&saved).unwrap();

    let one = provenance(&w.ws, &json!({"source": "up", "item": "skills/tdd"})).unwrap();
    let p = &one["provenance"];
    assert_eq!(p["licence"], "MIT");
    assert_eq!(p["path"], "03-skills/tdd");
    assert_eq!(p["pin"]["state"], "matches");
    assert_eq!(p["change"]["origin"], "adopt");
    assert_eq!(
        p["change"]["id"].as_str(),
        saved.record.as_ref().unwrap().ledger_id.as_deref()
    );
    let by_path = provenance(&w.ws, &json!({"path": "03-skills/tdd/scripts/check.py"})).unwrap();
    assert_eq!(by_path["provenance"], *p);
    let every = provenance(&w.ws, &json!({})).unwrap();
    assert_eq!(every["items"].as_array().unwrap().len(), 1);
    assert!(provenance(&w.ws, &json!({"source": "up"})).is_err());

    let undone = revert(
        &w.ws,
        &w.store,
        &json!({"source": "up", "item": "skills/tdd"}),
        "2026-11-17T11:00:00Z",
        Ok,
    )
    .unwrap();
    assert_eq!(undone.state, sy_write::store::State::Undone);
    assert_eq!(
        w.store.load(&undone.id).unwrap().state,
        sy_write::store::State::Undone
    );
    // The ledger (made by the adopt) keeps its row and verdict; everything else is as before.
    let ledger = std::fs::read_to_string(w.ws.join(sy_write::ledger::LEDGER)).unwrap();
    assert_eq!(ledger.lines().count(), 2, "{ledger}");
    let after: Vec<_> = walk(&w.ws)
        .into_iter()
        .filter(|(p, _)| p != sy_write::ledger::LEDGER)
        .collect();
    assert_eq!(after, before);
    assert!(
        provenance(&w.ws, &json!({"source": "up", "item": "skills/tdd"})).unwrap()["provenance"]
            .is_null()
    );
    // Nothing left to revert.
    assert!(
        revert(
            &w.ws,
            &w.store,
            &json!({"source": "up", "item": "skills/tdd"}),
            "t",
            Ok
        )
        .is_err()
    );
}

/// Every folder and file under `root`, sorted, with each file's bytes.
fn walk(root: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn go(root: &Path, dir: &Path, out: &mut Vec<(String, Option<Vec<u8>>)>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let rel = e
                .path()
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if e.file_type().unwrap().is_dir() {
                out.push((format!("{rel}/"), None));
                go(root, &e.path(), out);
            } else {
                out.push((rel, Some(std::fs::read(e.path()).unwrap())));
            }
        }
    }
    let mut out = Vec::new();
    go(root, root, &mut out);
    out.sort();
    out
}
