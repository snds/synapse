//! Item 13's tests: the gateway's entries placed in each app's MCP config, only ours touched,
//! undone byte for byte, and drift found.
use crate::surfaces::*;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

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
        placement: None,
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
        placement: None,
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
        placement: None,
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
fn codex_tables_that_lost_their_markers_move_back_inside_the_block() {
    // Codex rewrote its config: our markers are gone, our table stayed (2026-11-22).
    let w = world();
    let t = Target {
        apps: vec!["codex".into()],
        path: w.home.join(".codex/config.toml"),
        key: "mcp_servers".into(),
        shape: Shape::CodexToml,
        placement: None,
    };
    std::fs::create_dir_all(t.path.parent().unwrap()).unwrap();
    let old_sy = "/Applications/Old.app/Contents/MacOS/sy";
    let before = format!(
        "model = \"gpt-5\"\n\n[mcp_servers.linear-sy]\ncommand = \"{old_sy}\"\nargs = [\n    \"mcp\",\n    \"linear\",\n]\n\n[mcp_servers.github-sy]\ncommand = \"/mine\"\nargs = []\n\n[shell_environment_policy]\ninherit = \"core\"\n"
    );
    std::fs::write(&t.path, &before).unwrap();
    let p = plan(&w.access, std::slice::from_ref(&t), &w.sy, &services());
    // linear-sy is ours and comes back; github-sy runs someone else's program and stays theirs.
    assert!(
        p.skipped.iter().any(|s| s.why.contains("github-sy")),
        "{p:?}"
    );
    assert!(
        !p.skipped.iter().any(|s| s.why.contains("linear-sy")),
        "{p:?}"
    );
    apply(&w.access, &p, &w.sy, "2026-11-22T10:00:00Z").unwrap();
    let text = std::fs::read_to_string(&t.path).unwrap();
    let v: toml::Table = toml::from_str(&text).unwrap();
    assert_eq!(
        v["mcp_servers"]["linear-sy"]["command"].as_str(),
        Some(w.sy.display().to_string().as_str())
    );
    assert_eq!(
        v["mcp_servers"]["github-sy"]["command"].as_str(),
        Some("/mine")
    );
    assert_eq!(
        v["shell_environment_policy"]["inherit"].as_str(),
        Some("core")
    );
    assert!(!text.contains(old_sy), "{text}");
    assert_eq!(text.matches("[mcp_servers.linear-sy]").count(), 1, "{text}");
    assert!(text.contains(TOML_BEGIN), "{text}");
}

#[test]
fn a_codex_table_running_another_program_under_our_name_stays_theirs() {
    let w = world();
    let t = Target {
        apps: vec!["codex".into()],
        path: w.home.join(".codex/config.toml"),
        key: "mcp_servers".into(),
        shape: Shape::CodexToml,
        placement: None,
    };
    std::fs::create_dir_all(t.path.parent().unwrap()).unwrap();
    let mine = "[mcp_servers.linear-sy]\ncommand = \"/usr/local/bin/linear-mcp\"\nargs = [\"mcp\", \"linear\"]\n";
    std::fs::write(&t.path, mine).unwrap();
    let p = plan(
        &w.access,
        std::slice::from_ref(&t),
        &w.sy,
        &["linear".to_owned()],
    );
    assert!(
        p.skipped.iter().any(|s| s.why.contains("linear-sy")),
        "{p:?}"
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
fn drift_finds_a_sy_rebuilt_since_it_was_registered() {
    use crate::daemon::{Registry, Role};
    let w = world();
    let t = claude_code(&w);
    std::fs::write(&t.path, CLAUDE_JSON).unwrap();
    let mut with_health = services();
    with_health.push(format!("{HEALTH}/x/workspace"));
    // An entry names `sy` by its real path, as the registry does.
    let sy = std::fs::canonicalize(&w.sy).unwrap();
    apply(
        &w.access,
        &plan(&w.access, &[t], &sy, &with_health),
        &sy,
        "2026-11-17T10:00:00Z",
    )
    .unwrap();
    // Never registered: that's the access process's to say when asked, not drift.
    assert!(drift(&w.access).is_empty());
    // Registered as it is: nothing to report.
    Registry::register(&w.access, &sy, Role::Helper).unwrap();
    assert!(drift(&w.access).is_empty(), "{:?}", drift(&w.access));
    // A rebuild changes the program, and so its SHA-256.
    std::fs::write(&sy, "a newer build").unwrap();
    let d = drift(&w.access);
    assert!(!d.is_empty());
    assert!(
        d.iter()
            .all(|x| x.how == "rebuilt-sy" && x.program.as_deref() == sy.to_str()),
        "{d:?}"
    );
    // Only the gateway's entries ask the access process; Health's server doesn't.
    assert!(d.iter().all(|x| x.entry != "sy-health"), "{d:?}");
    // Registered again by a person: the finding goes.
    Registry::register(&w.access, &sy, Role::Helper).unwrap();
    assert!(drift(&w.access).is_empty());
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
        placement: None,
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

// ---- project configs (D201) ----

fn git(root: &std::path::Path, args: &[&str]) -> String {
    let o = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn project(w: &World) -> PathBuf {
    let root = w.home.join("app");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q"]);
    git(
        &root,
        &["remote", "add", "origin", "https://github.com/snds/app.git"],
    );
    root
}

fn project_targets(root: &std::path::Path) -> Vec<Target> {
    vec![
        Target {
            apps: vec!["claude-code".into()],
            path: root.join(".mcp.json"),
            key: "mcpServers".into(),
            shape: Shape::Typed,
            placement: None,
        },
        Target {
            apps: vec!["cursor".into()],
            path: root.join(".cursor/mcp.json"),
            key: "mcpServers".into(),
            shape: Shape::Plain,
            placement: None,
        },
    ]
}

#[test]
fn a_project_config_git_tracks_is_left_alone() {
    let w = world();
    let root = project(&w);
    let t = project_targets(&root);
    std::fs::create_dir_all(root.join(".cursor")).unwrap();
    std::fs::write(&t[1].path, "{\"mcpServers\": {}}\n").unwrap();
    git(&root, &["add", ".cursor/mcp.json"]);
    let p = plan_project(&w.access, &root, &t, &w.sy, &["linear".into()]);
    assert_eq!(p.changes.len(), 1, "{p:?}");
    assert!(p.changes[0].path.ends_with(".mcp.json"));
    assert_eq!(p.skipped.len(), 1);
    assert!(
        p.skipped[0].why.contains("git tracks it"),
        "{:?}",
        p.skipped
    );
}

#[test]
fn a_project_config_we_write_stays_out_of_git_and_comes_out_cleanly() {
    let w = world();
    let root = project(&w);
    let ex = root.join(".git/info/exclude");
    let before_ex = std::fs::read_to_string(&ex).unwrap_or_default();
    let t = project_targets(&root);
    let p = plan_project(&w.access, &root, &t[..1], &w.sy, &["linear".into()]);
    let done = apply_project(&w.access, &root, &p, &w.sy, "2026-11-08T10:00:00Z").unwrap();
    assert_eq!(done.len(), 1);
    assert_eq!(
        done[0].project.as_deref(),
        Some(root.display().to_string().as_str())
    );
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&t[0].path).unwrap()).unwrap();
    assert_eq!(
        v["mcpServers"]["linear-sy"]["args"],
        json!(["mcp", "linear"])
    );
    let ex_text = std::fs::read_to_string(&ex).unwrap();
    assert!(ex_text.contains("\n/.mcp.json\n"), "{ex_text}");
    assert!(
        !git(&root, &["status", "--porcelain"]).contains(".mcp.json"),
        "git doesn't see it"
    );
    // Drift names the project, so Watch's fix places it there again.
    std::fs::write(&t[0].path, "{\"mcpServers\": {}}\n").unwrap();
    let d = drift(&w.access);
    assert_eq!(
        d[0].project.as_deref(),
        Some(root.display().to_string().as_str())
    );
    // Undo: the file goes (the install made it) once our entries are put back, and so does the line.
    let p = plan_project(&w.access, &root, &t[..1], &w.sy, &["linear".into()]);
    apply_project(&w.access, &root, &p, &w.sy, "2026-11-08T11:00:00Z").unwrap();
    let r = uninstall(&w.access);
    assert_eq!(r.deleted.len(), 1, "{r:?}");
    assert!(!t[0].path.exists());
    assert_eq!(std::fs::read_to_string(&ex).unwrap_or_default(), before_ex);
}

#[test]
fn a_config_git_already_ignores_gets_no_exclude_line() {
    let w = world();
    let root = project(&w);
    std::fs::write(root.join(".gitignore"), ".mcp.json\n").unwrap();
    let ex = root.join(".git/info/exclude");
    let before_ex = std::fs::read_to_string(&ex).unwrap_or_default();
    let t = project_targets(&root);
    let p = plan_project(&w.access, &root, &t[..1], &w.sy, &["linear".into()]);
    let done = apply_project(&w.access, &root, &p, &w.sy, "2026-11-08T10:00:00Z").unwrap();
    assert_eq!(done[0].excluded, None);
    assert_eq!(std::fs::read_to_string(&ex).unwrap_or_default(), before_ex);
}

#[test]
fn a_projects_services_are_the_ones_its_repos_routes_cover() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("services.toml"),
        "jira = \"https://jira.example/mcp\"\n",
    )
    .unwrap();
    let policy =
        crate::policy::Policy::parse(include_str!("../../../docs/stage-4/policy.example.toml"))
            .unwrap();
    let repo = |o: &str| crate::policy::RepoRef {
        host: "github.com".into(),
        owner: o.into(),
        name: "app".into(),
    };
    assert_eq!(
        services_for_repos(d.path(), &policy, &[repo("snds")], None),
        ["linear"]
    );
    assert_eq!(
        services_for_repos(d.path(), &policy, &[repo("acme-employer")], None),
        ["jira"]
    );
    assert!(services_for_repos(d.path(), &policy, &[repo("someone")], None).is_empty());
}

#[test]
fn a_server_that_reaches_a_routed_service_directly_is_named() {
    let w = world();
    let t = claude_code(&w);
    std::fs::write(
        &t.path,
        r#"{"mcpServers": {"linear": {"type": "http", "url": "https://MCP.linear.app/mcp"}, "other": {"url": "https://example.com/mcp"}}}"#,
    )
    .unwrap();
    let d = direct(
        std::slice::from_ref(&t),
        &[("linear".into(), "https://mcp.linear.app/mcp".into())],
    );
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].why
            .starts_with("linear reaches mcp.linear.app directly"),
        "{}",
        d[0].why
    );
}

// ---- persona-aware placement (item 14, D204) ----

#[test]
fn two_installs_of_one_app_each_get_only_their_personas_services() {
    let w = world();
    let policy =
        crate::policy::Policy::parse(include_str!("../../../docs/stage-4/policy.example.toml"))
            .unwrap();
    let classes = service_classes(&policy);
    let place = |dir: &str, inst: &str, persona: &str, class: &str| Target {
        apps: vec!["claude-desktop".into()],
        path: w.home.join(dir).join("claude_desktop_config.json"),
        key: "mcpServers".into(),
        shape: Shape::Plain,
        placement: Some(Placement {
            instance: inst.into(),
            persona: persona.into(),
            class: class.into(),
        }),
    };
    let home = place("Claude", "claude-desktop@home", "home", "personal");
    let work = place("Claude-Work", "claude-desktop@work", "work", "employer");
    let shared = claude_code(&w);
    let services: Vec<String> = vec!["jira".into(), "linear".into(), format!("{HEALTH}/ws")];
    let p = plan_placed(
        &w.access,
        &[home.clone(), work.clone(), shared.clone()],
        &w.sy,
        &services,
        &classes,
    );
    let entries = |t: &Target| {
        p.changes
            .iter()
            .find(|c| Path::new(&c.path) == t.path)
            .map(|c| c.entries.clone())
            .unwrap_or_default()
    };
    assert_eq!(entries(&home), ["linear-sy", "sy-health"]);
    assert_eq!(entries(&work), ["jira-sy", "sy-health"]);
    assert_eq!(
        entries(&shared),
        ["jira-sy", "linear-sy", "sy-health"],
        "an app with no instances is every persona's"
    );
    let done = apply(&w.access, &p, &w.sy, "2026-11-08T10:00:00Z").unwrap();
    let work_rec = done
        .iter()
        .find(|r| Path::new(&r.path) == work.path)
        .unwrap();
    assert_eq!(
        work_rec.placement.as_ref().map(|p| p.instance.as_str()),
        Some("claude-desktop@work")
    );
    assert!(!work_rec.entries.contains_key("linear-sy"));
    // Placed again, nothing changes; undone, each file goes.
    assert!(
        plan_placed(&w.access, &[home, work, shared], &w.sy, &services, &classes)
            .changes
            .is_empty()
    );
    assert_eq!(uninstall(&w.access).deleted.len(), 3);
}
