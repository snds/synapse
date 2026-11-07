//! Item 13's tests: the gateway's entries placed in each app's MCP config, only ours touched,
//! undone byte for byte, and drift found.
use crate::surfaces::*;
use serde_json::{Value, json};
use std::path::PathBuf;

const SERVICES: [&str; 2] = ["linear", "github"];

fn services() -> Vec<String> {
    SERVICES.iter().map(|s| (*s).to_owned()).collect()
}

struct World {
    _d: tempfile::TempDir,
    access: PathBuf,
    sy: PathBuf,
    home: PathBuf,
}

fn world() -> World {
    let d = tempfile::tempdir().unwrap();
    let access = d.path().join("access");
    let home = d.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let sy = d.path().join("bin/sy");
    std::fs::create_dir_all(sy.parent().unwrap()).unwrap();
    std::fs::write(&sy, "#!/bin/sh\n").unwrap();
    World {
        _d: d,
        access,
        sy,
        home,
    }
}

fn claude_code(w: &World) -> Target {
    Target {
        apps: vec!["claude-code".into()],
        path: w.home.join(".claude.json"),
        key: "mcpServers".into(),
        shape: Shape::Typed,
    }
}

/// Like Claude Code's own file: app state around the servers, two-space indent, its own order.
const CLAUDE_JSON: &str = r#"{
  "numStartups": 42,
  "projects": {
    "/Users/me/app": {
      "mcpServers": {}
    }
  },
  "mcpServers": {
    "figma-desktop": {
      "type": "http",
      "url": "http://127.0.0.1:3845/mcp"
    }
  },
  "zebra": true
}
"#;

#[test]
fn entries_go_in_and_nothing_else_in_the_file_moves() {
    let w = world();
    let t = claude_code(&w);
    std::fs::write(&t.path, CLAUDE_JSON).unwrap();
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &services());
    assert_eq!(p.changes.len(), 1, "{p:?}");
    assert_eq!(p.changes[0].entries, ["linear-sy", "github-sy"]);
    apply(&w.access, &p, &w.sy, "2026-11-07T10:00:00Z").unwrap();
    let after = std::fs::read_to_string(&t.path).unwrap();
    let v: Value = serde_json::from_str(&after).unwrap();
    assert_eq!(
        v["mcpServers"]["linear-sy"],
        json!({"type": "stdio", "command": w.sy.display().to_string(), "args": ["mcp", "linear"]})
    );
    assert_eq!(
        v["mcpServers"]["figma-desktop"]["url"],
        "http://127.0.0.1:3845/mcp"
    );
    // Everything before the servers' last member, and everything after the servers, is untouched.
    let cut = CLAUDE_JSON.find("\n  },\n  \"zebra\"").unwrap();
    assert!(after.starts_with(&CLAUDE_JSON[..cut]), "{after}");
    assert!(after.ends_with(&CLAUDE_JSON[cut..]), "{after}");
    // The project's own empty servers object is a different one, and stays empty.
    assert_eq!(v["projects"]["/Users/me/app"]["mcpServers"], json!({}));
    // Planned again: nothing to do.
    let again = plan(&w.access, &[t], &w.sy, &services());
    assert!(again.changes.is_empty(), "{again:?}");
    assert_eq!(again.in_place, ["claude-code"]);
}

#[test]
fn someone_elses_entry_of_the_same_name_is_left_alone() {
    let w = world();
    let t = claude_code(&w);
    let mine = r#"{"mcpServers": {"linear-sy": {"command": "/somewhere/else", "args": []}}}"#;
    std::fs::write(&t.path, mine).unwrap();
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &services());
    assert!(
        p.skipped.iter().any(|s| s
            .why
            .contains("linear-sy is already there and isn't Synapse's")),
        "{p:?}"
    );
    assert_eq!(p.changes[0].entries, ["github-sy"]);
    apply(&w.access, &p, &w.sy, "2026-11-07T10:00:00Z").unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&t.path).unwrap()).unwrap();
    assert_eq!(v["mcpServers"]["linear-sy"]["command"], "/somewhere/else");
}

#[test]
fn uninstall_puts_the_file_back_byte_for_byte() {
    let w = world();
    let t = claude_code(&w);
    std::fs::write(&t.path, CLAUDE_JSON).unwrap();
    apply(
        &w.access,
        &plan(&w.access, std::slice::from_ref(&t), &w.sy, &services()),
        &w.sy,
        "2026-11-07T10:00:00Z",
    )
    .unwrap();
    let r = uninstall(&w.access);
    assert_eq!(r.restored, [t.path.display().to_string()]);
    assert_eq!(std::fs::read_to_string(&t.path).unwrap(), CLAUDE_JSON);
    assert!(load_records(&w.access).is_empty());
}

#[test]
fn when_the_app_rewrote_the_file_only_our_entries_come_out() {
    let w = world();
    let t = claude_code(&w);
    std::fs::write(&t.path, CLAUDE_JSON).unwrap();
    apply(
        &w.access,
        &plan(&w.access, std::slice::from_ref(&t), &w.sy, &services()),
        &w.sy,
        "2026-11-07T10:00:00Z",
    )
    .unwrap();
    // The app counts another start, and you edit github-sy by hand.
    let text = std::fs::read_to_string(&t.path)
        .unwrap()
        .replace("\"numStartups\": 42", "\"numStartups\": 43")
        .replace(
            "\"mcp\",\n        \"github\"",
            "\"mcp\",\n        \"github\",\n        \"--surface\",\n        \"x\"",
        );
    std::fs::write(&t.path, &text).unwrap();
    let r = uninstall(&w.access);
    assert_eq!(r.entries_removed, [t.path.display().to_string()], "{r:?}");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&t.path).unwrap()).unwrap();
    assert_eq!(v["numStartups"], 43, "the app's own change stays");
    assert!(v["mcpServers"].get("linear-sy").is_none());
    assert!(
        v["mcpServers"].get("github-sy").is_some(),
        "edited since: yours now"
    );
    assert!(v["mcpServers"].get("figma-desktop").is_some());
}

#[test]
fn a_file_the_install_made_is_deleted_and_an_empty_one_is_never_made() {
    let w = world();
    let t = Target {
        apps: vec!["cursor".into(), "cursor-cli".into()],
        path: w.home.join(".cursor/mcp.json"),
        key: "mcpServers".into(),
        shape: Shape::Plain,
    };
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &services());
    apply(&w.access, &p, &w.sy, "2026-11-07T10:00:00Z").unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&t.path).unwrap()).unwrap();
    assert!(
        v["mcpServers"]["linear-sy"].get("type").is_none(),
        "Cursor's shape has no type"
    );
    assert_eq!(uninstall(&w.access).deleted, [t.path.display().to_string()]);
    assert!(!t.path.exists());
    // No services routed: nothing to place, and no empty file made.
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &[]);
    assert!(p.changes.is_empty());
}

#[test]
fn a_config_that_isnt_plain_json_is_skipped() {
    let w = world();
    let t = claude_code(&w);
    let jsonc = "{\n  // mine\n  \"mcpServers\": {},\n}\n";
    std::fs::write(&t.path, jsonc).unwrap();
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &services());
    assert!(p.changes.is_empty());
    assert!(p.skipped[0].why.contains("isn't plain JSON"), "{p:?}");
    // An empty file, or one with no servers object, gets one.
    std::fs::write(&t.path, "{\"a\": 1}").unwrap();
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &services());
    apply(&w.access, &p, &w.sy, "2026-11-07T10:00:00Z").unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&t.path).unwrap()).unwrap();
    assert_eq!(v["a"], 1);
    assert!(v["mcpServers"]["github-sy"].is_object());
}

#[test]
fn codex_gets_one_marked_block_and_its_own_tables_stay() {
    let w = world();
    let t = Target {
        apps: vec!["codex".into()],
        path: w.home.join(".codex/config.toml"),
        key: "mcp_servers".into(),
        shape: Shape::CodexToml,
    };
    std::fs::create_dir_all(t.path.parent().unwrap()).unwrap();
    let mine = "model = \"gpt-5\"\n\n[mcp_servers.github-sy]\ncommand = \"/mine\"\nargs = []\n";
    std::fs::write(&t.path, mine).unwrap();
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &services());
    assert!(
        p.skipped.iter().any(|s| s.why.contains("github-sy")),
        "{p:?}"
    );
    apply(&w.access, &p, &w.sy, "2026-11-07T10:00:00Z").unwrap();
    let text = std::fs::read_to_string(&t.path).unwrap();
    assert!(text.starts_with(mine), "{text}");
    let v: toml::Table = toml::from_str(&text).unwrap();
    assert_eq!(
        v["mcp_servers"]["linear-sy"]["args"][1].as_str(),
        Some("linear")
    );
    assert_eq!(
        v["mcp_servers"]["github-sy"]["command"].as_str(),
        Some("/mine")
    );
    assert!(drift(&w.access).is_empty(), "{:?}", drift(&w.access));
    // The model setting changes after: uninstall takes out only the block.
    std::fs::write(&t.path, text.replace("gpt-5", "gpt-6")).unwrap();
    uninstall(&w.access);
    assert_eq!(
        std::fs::read_to_string(&t.path).unwrap(),
        mine.replace("gpt-5", "gpt-6")
    );
}

#[test]
fn drift_finds_entries_gone_edited_or_running_an_old_sy() {
    let w = world();
    let t = claude_code(&w);
    std::fs::write(&t.path, CLAUDE_JSON).unwrap();
    apply(
        &w.access,
        &plan(&w.access, std::slice::from_ref(&t), &w.sy, &services()),
        &w.sy,
        "2026-11-07T10:00:00Z",
    )
    .unwrap();
    assert!(drift(&w.access).is_empty());
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&t.path).unwrap()).unwrap();
    v["mcpServers"].as_object_mut().unwrap().remove("linear-sy");
    v["mcpServers"]["github-sy"]["args"] = json!(["mcp", "jira"]);
    std::fs::write(&t.path, serde_json::to_string(&v).unwrap()).unwrap();
    let d = drift(&w.access);
    let how = |e: &str| d.iter().find(|x| x.entry == e).map(|x| x.how.clone());
    assert_eq!(how("linear-sy").as_deref(), Some("missing"));
    assert_eq!(how("github-sy").as_deref(), Some("edited"));
    // Put back, but the sy it runs is gone (moved, or rebuilt elsewhere).
    std::fs::write(&t.path, CLAUDE_JSON).unwrap();
    apply(
        &w.access,
        &plan(&w.access, &[t], &w.sy, &services()),
        &w.sy,
        "2026-11-07T11:00:00Z",
    )
    .unwrap();
    std::fs::remove_file(&w.sy).unwrap();
    assert!(drift(&w.access).iter().all(|x| x.how == "old-sy"));
}

#[test]
fn the_health_server_is_placed_beside_the_gateway_s() {
    let w = world();
    let t = claude_code(&w);
    std::fs::write(&t.path, CLAUDE_JSON).unwrap();
    let health = format!("{HEALTH}/Users/me/workspace");
    let services = vec!["linear".to_owned(), health.clone()];
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &services);
    assert_eq!(p.changes[0].entries, ["linear-sy", "sy-health"]);
    apply(&w.access, &p, &w.sy, "2026-11-07T10:00:00Z").unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&t.path).unwrap()).unwrap();
    assert_eq!(
        v["mcpServers"]["sy-health"]["args"],
        json!(["health", "mcp", "/Users/me/workspace"])
    );
    assert!(drift(&w.access).is_empty(), "{:?}", drift(&w.access));
    // Codex gets the same, in its own format.
    let codex = Target {
        apps: vec!["codex".into()],
        path: w.home.join(".codex/config.toml"),
        key: "mcp_servers".into(),
        shape: Shape::CodexToml,
    };
    let p = plan(&w.access, std::slice::from_ref(&codex), &w.sy, &[health]);
    apply(&w.access, &p, &w.sy, "2026-11-07T10:00:00Z").unwrap();
    let toml: toml::Table = toml::from_str(&std::fs::read_to_string(&codex.path).unwrap()).unwrap();
    assert_eq!(
        toml["mcp_servers"]["sy-health"]["args"][2].as_str(),
        Some("/Users/me/workspace")
    );
    assert!(drift(&w.access).is_empty());
}
